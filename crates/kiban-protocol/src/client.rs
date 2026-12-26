use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use kiban_chess::{ChessMatchState, ChessSquare};
use kiban_shogi::ShogiMatchState;
use kiban_types::{AiChallengeRequest, PlayerInfo, PuzzleRecord, SeekRequest, ServerKind};
use reqwest::{Client, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::stream::{
    parse_account_event_line, parse_game_stream_line, parse_tv_feed_line, AccountStreamEvent,
    NormalizedGameStreamEvent, TvStreamEvent,
};

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("API rejected request ({status}): {body}")]
    ApiStatus { status: u16, body: String },
    #[error("rate limited (HTTP 429): retry in {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    #[error("OAuth2 error: {0}")]
    OAuth(String),
    #[error("JSON parse error: {0}")]
    Parse(String),
    #[error("Board API time control rule: {0}")]
    TimeControlRejected(&'static str),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OngoingGame {
    pub game_id: String,
    pub full_id: String,
    pub server: ServerKind,
    pub opponent: String,
    pub fen_or_sfen: String,
    pub is_my_turn: bool,
    pub color: String,
}

#[derive(Default)]
struct RateLimitState {
    lichess_until: Option<Instant>,
    lishogi_until: Option<Instant>,
}

/// Async HTTP + NDJSON Board API client shared by both Lichess and Lishogi sessions.
#[derive(Clone)]
pub struct KibanHttpClient {
    http: Client,
    rate_limits: Arc<Mutex<RateLimitState>>,
}

impl Default for KibanHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl KibanHttpClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("KibanDesktop/0.1 (+https://github.com/JJP-portfolio/kiban)")
            .connect_timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest rustls client builds cleanly");
        Self {
            http,
            rate_limits: Arc::new(Mutex::new(RateLimitState::default())),
        }
    }

    pub fn raw_client(&self) -> &Client {
        &self.http
    }

    async fn ensure_not_rate_limited(&self, server: ServerKind) -> Result<(), ProtocolError> {
        let guard = self.rate_limits.lock().await;
        let until = match server {
            ServerKind::Lichess => guard.lichess_until,
            ServerKind::Lishogi => guard.lishogi_until,
        };
        if let Some(deadline) = until {
            let now = Instant::now();
            if deadline > now {
                return Err(ProtocolError::RateLimited {
                    retry_after_secs: (deadline - now).as_secs().max(1),
                });
            }
        }
        Ok(())
    }

    async fn mark_rate_limited(&self, server: ServerKind) {
        let mut guard = self.rate_limits.lock().await;
        let deadline = Instant::now() + Duration::from_secs(60);
        match server {
            ServerKind::Lichess => guard.lichess_until = Some(deadline),
            ServerKind::Lishogi => guard.lishogi_until = Some(deadline),
        }
    }

    async fn send_checked(
        &self,
        server: ServerKind,
        builder: RequestBuilder,
    ) -> Result<reqwest::Response, ProtocolError> {
        self.ensure_not_rate_limited(server).await?;
        let resp = builder
            .send()
            .await
            .map_err(|e| ProtocolError::Http(e.to_string()))?;
        if resp.status() == StatusCode::TOO_MANY_REQUESTS {
            self.mark_rate_limited(server).await;
            return Err(ProtocolError::RateLimited {
                retry_after_secs: 60,
            });
        }
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ProtocolError::ApiStatus { status, body });
        }
        Ok(resp)
    }

    pub async fn get_account(
        &self,
        server: ServerKind,
        token: &str,
    ) -> Result<PlayerInfo, ProtocolError> {
        let url = format!("{}/api/account", server.base_url());
        let resp = self
            .send_checked(server, self.http.get(url).bearer_auth(token))
            .await?;
        let v: Value = resp
            .json()
            .await
            .map_err(|e| ProtocolError::Parse(e.to_string()))?;
        Ok(PlayerInfo {
            id: v.get("id").and_then(Value::as_str).map(ToOwned::to_owned),
            name: v
                .get("username")
                .or_else(|| v.get("id"))
                .and_then(Value::as_str)
                .unwrap_or("Usuario")
                .to_owned(),
            title: v
                .get("title")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            rating: None,
            ai_level: None,
        })
    }

    pub async fn get_ongoing_games(
        &self,
        server: ServerKind,
        token: &str,
    ) -> Result<Vec<OngoingGame>, ProtocolError> {
        let url = format!("{}/api/account/playing", server.base_url());
        let resp = self
            .send_checked(server, self.http.get(url).bearer_auth(token))
            .await?;
        let v: Value = resp
            .json()
            .await
            .map_err(|e| ProtocolError::Parse(e.to_string()))?;
        let arr = v
            .get("nowPlaying")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(arr
            .into_iter()
            .map(|g| OngoingGame {
                game_id: g
                    .get("gameId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                full_id: g
                    .get("fullId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                server,
                opponent: g
                    .get("opponent")
                    .and_then(|o| o.get("username"))
                    .and_then(Value::as_str)
                    .unwrap_or("Rival")
                    .to_owned(),
                fen_or_sfen: g
                    .get("sfen")
                    .or_else(|| g.get("fen"))
                    .and_then(Value::as_str)
                    .unwrap_or("startpos")
                    .to_owned(),
                is_my_turn: g.get("isMyTurn").and_then(Value::as_bool).unwrap_or(false),
                color: g
                    .get("color")
                    .and_then(Value::as_str)
                    .unwrap_or("white")
                    .to_owned(),
            })
            .collect())
    }

    pub async fn challenge_ai(
        &self,
        token: &str,
        req: &AiChallengeRequest,
    ) -> Result<String, ProtocolError> {
        let url = format!("{}/api/challenge/ai", req.server.base_url());
        let mut form: Vec<(&str, String)> = vec![
            ("level", req.level.clamp(1, 8).to_string()),
            ("color", req.color.clone()),
        ];
        if req.time_secs > 0 {
            form.push(("clock.limit", req.time_secs.to_string()));
            form.push(("clock.increment", req.increment_secs.to_string()));
            if req.server == ServerKind::Lishogi && req.byoyomi_secs > 0 {
                form.push(("clock.byoyomi", req.byoyomi_secs.to_string()));
            }
        }
        let resp = self
            .send_checked(
                req.server,
                self.http.post(url).bearer_auth(token).form(&form),
            )
            .await?;
        let v: Value = resp
            .json()
            .await
            .map_err(|e| ProtocolError::Parse(e.to_string()))?;
        v.get("id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| ProtocolError::Parse("missing game id in AI challenge response".into()))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn challenge_user(
        &self,
        server: ServerKind,
        token: &str,
        username: &str,
        rated: bool,
        time_secs: u32,
        inc_secs: u32,
        byo_secs: u32,
    ) -> Result<(), ProtocolError> {
        let url = format!("{}/api/challenge/{}", server.base_url(), username.trim());
        let mut form: Vec<(&str, String)> = vec![
            ("rated", rated.to_string()),
            ("clock.limit", time_secs.to_string()),
            ("clock.increment", inc_secs.to_string()),
        ];
        if server == ServerKind::Lishogi && byo_secs > 0 {
            form.push(("clock.byoyomi", byo_secs.to_string()));
        }
        let _ = self
            .send_checked(server, self.http.post(url).bearer_auth(token).form(&form))
            .await?;
        Ok(())
    }

    pub async fn accept_challenge(
        &self,
        server: ServerKind,
        token: &str,
        challenge_id: &str,
    ) -> Result<(), ProtocolError> {
        let url = format!("{}/api/challenge/{challenge_id}/accept", server.base_url());
        let _ = self
            .send_checked(server, self.http.post(url).bearer_auth(token))
            .await?;
        Ok(())
    }

    pub async fn decline_challenge(
        &self,
        server: ServerKind,
        token: &str,
        challenge_id: &str,
    ) -> Result<(), ProtocolError> {
        let url = format!("{}/api/challenge/{challenge_id}/decline", server.base_url());
        let _ = self
            .send_checked(server, self.http.post(url).bearer_auth(token))
            .await?;
        Ok(())
    }

    /// Holds an open Board API seek until a match is paired (arrives on `/api/stream/event`) or cancelled.
    pub async fn run_seek(
        &self,
        token: &str,
        req: &SeekRequest,
        cancel: CancellationToken,
    ) -> Result<(), ProtocolError> {
        req.server
            .is_seek_clock_allowed(
                req.time_minutes * 60,
                req.increment_secs,
                req.byoyomi_secs,
                req.rated,
            )
            .map_err(ProtocolError::TimeControlRejected)?;

        let url = format!("{}/api/board/seek", req.server.base_url());
        let mut form: Vec<(&str, String)> = vec![
            ("rated", req.rated.to_string()),
            ("time", req.time_minutes.to_string()),
            ("increment", req.increment_secs.to_string()),
            ("color", req.color.clone()),
        ];
        if req.server == ServerKind::Lishogi && req.byoyomi_secs > 0 {
            form.push(("byoyomi", req.byoyomi_secs.to_string()));
        }
        let resp = self
            .send_checked(
                req.server,
                self.http.post(url).bearer_auth(token).form(&form),
            )
            .await?;
        let mut stream = resp.bytes_stream();
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return Ok(()),
                chunk = stream.next() => {
                    match chunk {
                        Some(Ok(_)) => continue,
                        Some(Err(e)) => return Err(ProtocolError::Http(e.to_string())),
                        None => return Ok(()),
                    }
                }
            }
        }
    }

    pub async fn make_move(
        &self,
        server: ServerKind,
        token: &str,
        game_id: &str,
        uci_or_usi: &str,
        offering_draw: bool,
    ) -> Result<(), ProtocolError> {
        let mut url = format!(
            "{}/api/board/game/{game_id}/move/{uci_or_usi}",
            server.base_url()
        );
        if offering_draw {
            url.push_str("?offeringDraw=true");
        }
        let _ = self
            .send_checked(server, self.http.post(url).bearer_auth(token))
            .await?;
        Ok(())
    }

    pub async fn send_chat(
        &self,
        server: ServerKind,
        token: &str,
        game_id: &str,
        text: &str,
    ) -> Result<(), ProtocolError> {
        let url = format!("{}/api/board/game/{game_id}/chat", server.base_url());
        let form = [("room", "player"), ("text", text)];
        let _ = self
            .send_checked(server, self.http.post(url).bearer_auth(token).form(&form))
            .await?;
        Ok(())
    }

    pub async fn game_action(
        &self,
        server: ServerKind,
        token: &str,
        game_id: &str,
        action: &str,
    ) -> Result<(), ProtocolError> {
        let url = format!("{}/api/board/game/{game_id}/{action}", server.base_url());
        let _ = self
            .send_checked(server, self.http.post(url).bearer_auth(token))
            .await?;
        Ok(())
    }

    pub async fn revoke_token(&self, server: ServerKind, token: &str) -> Result<(), ProtocolError> {
        let url = format!("{}/api/token", server.base_url());
        let _ = self
            .send_checked(server, self.http.delete(url).bearer_auth(token))
            .await?;
        Ok(())
    }

    pub async fn get_daily_puzzle(
        &self,
        server: ServerKind,
    ) -> Result<PuzzleRecord, ProtocolError> {
        let url = format!("{}/api/puzzle/daily", server.base_url());
        let resp = self.send_checked(server, self.http.get(url)).await?;
        let v: Value = resp
            .json()
            .await
            .map_err(|e| ProtocolError::Parse(e.to_string()))?;
        parse_daily_puzzle_json(server, &v)
    }

    pub async fn stream_account_events<F>(
        &self,
        server: ServerKind,
        token: &str,
        cancel: CancellationToken,
        mut on_event: F,
    ) -> Result<(), ProtocolError>
    where
        F: FnMut(AccountStreamEvent) + Send,
    {
        let url = format!("{}/api/stream/event", server.base_url());
        let resp = self
            .send_checked(server, self.http.get(url).bearer_auth(token))
            .await?;
        consume_ndjson_lines(resp, cancel, |line| {
            on_event(parse_account_event_line(server, line));
        })
        .await
    }

    pub async fn stream_game<F>(
        &self,
        server: ServerKind,
        token: &str,
        game_id: &str,
        cancel: CancellationToken,
        mut on_event: F,
    ) -> Result<(), ProtocolError>
    where
        F: FnMut(NormalizedGameStreamEvent) + Send,
    {
        let url = format!("{}/api/board/game/stream/{game_id}", server.base_url());
        let resp = self
            .send_checked(server, self.http.get(url).bearer_auth(token))
            .await?;
        let mut byo_fallback = 0u64;
        consume_ndjson_lines(resp, cancel, |line| {
            let ev = parse_game_stream_line(server, line, epoch_millis_now(), byo_fallback);
            if let NormalizedGameStreamEvent::GameFull { clock_config, .. } = &ev {
                byo_fallback = clock_config.byoyomi_ms;
            }
            on_event(ev);
        })
        .await
    }

    pub async fn stream_tv_feed<F>(
        &self,
        server: ServerKind,
        cancel: CancellationToken,
        mut on_event: F,
    ) -> Result<(), ProtocolError>
    where
        F: FnMut(TvStreamEvent) + Send,
    {
        let url = format!("{}/api/tv/feed", server.base_url());
        let resp = self.send_checked(server, self.http.get(url)).await?;
        consume_ndjson_lines(resp, cancel, |line| {
            on_event(parse_tv_feed_line(server, line));
        })
        .await
    }
}

async fn consume_ndjson_lines<F>(
    resp: reqwest::Response,
    cancel: CancellationToken,
    mut on_line: F,
) -> Result<(), ProtocolError>
where
    F: FnMut(&str) + Send,
{
    let mut bytes_stream = resp.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            item = bytes_stream.next() => {
                match item {
                    Some(Ok(chunk)) => {
                        buffer.extend_from_slice(&chunk);
                        while let Some(pos) = buffer.iter().position(|&b| b == b'\n') {
                            let line_bytes: Vec<u8> = buffer.drain(..=pos).collect();
                            if let Ok(line) = std::str::from_utf8(&line_bytes) {
                                on_line(line);
                            }
                        }
                    }
                    Some(Err(e)) => return Err(ProtocolError::Http(e.to_string())),
                    None => {
                        if !buffer.is_empty() {
                            if let Ok(line) = std::str::from_utf8(&buffer) {
                                on_line(line);
                            }
                        }
                        return Ok(());
                    }
                }
            }
        }
    }
}

/// Parses Lichess (`game.pgn` -> exact FEN) and Lishogi (`puzzle.initialSfen` + `initialUsi`) daily puzzles.
pub fn parse_daily_puzzle_json(
    server: ServerKind,
    v: &Value,
) -> Result<PuzzleRecord, ProtocolError> {
    let puz = v.get("puzzle").unwrap_or(&Value::Null);
    let game = v.get("game").unwrap_or(&Value::Null);

    let id = puz
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("daily")
        .to_owned();
    let rating = puz.get("rating").and_then(Value::as_u64).map(|r| r as u32);
    let solution_moves: Vec<String> = puz
        .get("solution")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let initial_pos = match server {
        ServerKind::Lichess => {
            if let Some(fen) = game.get("fen").and_then(Value::as_str) {
                fen.to_owned()
            } else if let Some(pgn) = game.get("pgn").and_then(Value::as_str) {
                let first_sol = solution_moves.first().map(String::as_str);
                let init_ply = puz
                    .get("initialPly")
                    .and_then(Value::as_u64)
                    .map(|p| p as usize + 1);
                let try_ply = init_ply.and_then(|limit| {
                    ChessMatchState::from_san_sequence_up_to_ply("startpos", pgn, Some(limit)).ok()
                });
                let chosen = match (try_ply, first_sol) {
                    (Some(st), Some(mv)) if is_uci_legal_in_chess(&st, mv) => st,
                    _ => ChessMatchState::from_san_sequence("startpos", pgn)
                        .map_err(|e| ProtocolError::Parse(format!("Lichess puzzle PGN: {e}")))?,
                };
                chosen.current_fen()
            } else {
                return Err(ProtocolError::Parse(
                    "Lichess daily puzzle missing game.fen and game.pgn".into(),
                ));
            }
        }
        ServerKind::Lishogi => {
            let raw_sfen = puz
                .get("initialSfen")
                .or_else(|| game.get("sfen"))
                .or_else(|| v.get("sfen"))
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    ProtocolError::Parse("Lishogi daily puzzle missing initialSfen".into())
                })?;
            let mut st = ShogiMatchState::from_sfen(raw_sfen)
                .map_err(|e| ProtocolError::Parse(format!("Lishogi puzzle SFEN: {e}")))?;
            if let Some(init_usi) = puz.get("initialUsi").and_then(Value::as_str) {
                if !init_usi.trim().is_empty() {
                    let _ = st.apply_usi(init_usi);
                }
            }
            st.current_sfen()
        }
    };

    Ok(PuzzleRecord {
        id,
        game: server.game_kind(),
        title: format!("Puzzle Diario {}", server.display_name()),
        initial_pos,
        solution_moves,
        rating,
        source: server.display_name().to_owned(),
    })
}

fn is_uci_legal_in_chess(st: &ChessMatchState, uci: &str) -> bool {
    let bytes = uci.as_bytes();
    if bytes.len() < 4 {
        return false;
    }
    let Some(from) = ChessSquare::new(bytes[0].wrapping_sub(b'a'), bytes[1].wrapping_sub(b'1'))
    else {
        return false;
    };
    let Some(to) = ChessSquare::new(bytes[2].wrapping_sub(b'a'), bytes[3].wrapping_sub(b'1'))
    else {
        return false;
    };
    let mut copy = st.clone();
    let _ = (from, to);
    copy.apply_uci(uci).is_ok()
}

pub fn epoch_millis_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rate_limit_blocks_server_for_cooldown() {
        let client = KibanHttpClient::new();
        client.mark_rate_limited(ServerKind::Lichess).await;
        let err = client
            .ensure_not_rate_limited(ServerKind::Lichess)
            .await
            .unwrap_err();
        assert!(matches!(err, ProtocolError::RateLimited { .. }));
        // Lishogi must remain unaffected!
        assert!(client
            .ensure_not_rate_limited(ServerKind::Lishogi)
            .await
            .is_ok());
    }

    #[test]
    fn parse_lichess_daily_puzzle_converts_pgn_to_valid_fen() {
        let json: Value = serde_json::from_str(
            r#"{
                "game": {
                    "id": "wpKO78RW",
                    "pgn": "e4 e6 d4 d5 exd5 Qxd5 Nc3 Bb4 Bd2 Bxc3 Bxc3 Nf6 Nf3 Nc6 Be2 Ne4 O-O Nxc3 bxc3 O-O Qd3 Ne7 Ne5 Ng6 c4 Qd6 c5 Nxe5 cxd6 Nxd3 Bxd3 cxd6 Rab1 b6 Be4 Rb8 c3 d5 Bd3 Bd7 Rfe1 a5 Re3 f6 Rh3 h6 Re1 e5 Rh4 e4 Bc2 f5 Bb3 Be6 Re3 f4 Re2 Rbc8 Rc2 Ra8 Re2 a4 Bc2 b5 f3 e3 g3 fxg3 hxg3 Rxf3 Kg2 Raf8 Rf4 Rf2+"
                },
                "puzzle": {
                    "id": "hXNHy",
                    "rating": 1728,
                    "solution": ["e2f2", "e3f2", "c2h7", "g8h7", "f4f8"]
                }
            }"#,
        )
        .unwrap();
        let rec = parse_daily_puzzle_json(ServerKind::Lichess, &json).unwrap();
        assert_eq!(rec.id, "hXNHy");
        assert!(rec.initial_pos.contains(" w "));
        let mut st = ChessMatchState::from_fen(&rec.initial_pos).unwrap();
        assert!(st.apply_uci(&rec.solution_moves[0]).is_ok());
    }

    #[test]
    fn parse_lishogi_daily_puzzle_applies_initial_sfen_and_initial_usi() {
        let json: Value = serde_json::from_str(
            r#"{
                "game": { "sfen": "4k4/9/4P4/9/9/9/9/9/4K4 b G 1" },
                "puzzle": {
                    "id": "shg01",
                    "rating": 1200,
                    "initialSfen": "4k4/9/9/4P4/9/9/9/9/4K4 b G 1",
                    "initialUsi": "5d5c",
                    "solution": ["G*5b"]
                }
            }"#,
        )
        .unwrap();
        let rec = parse_daily_puzzle_json(ServerKind::Lishogi, &json).unwrap();
        assert_eq!(rec.id, "shg01");
        assert!(rec.initial_pos.contains("4P4"));
        let st = ShogiMatchState::from_sfen(&rec.initial_pos).unwrap();
        // After Sente played 5d5c it's Gote's turn in this synthetic test fixture
        assert_eq!(st.turn(), kiban_types::PlayerSide::Second);
    }
}
