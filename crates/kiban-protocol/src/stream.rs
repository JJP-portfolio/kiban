use kiban_types::{
    ChallengeSummary, ChatMessage, ClockConfig, ClockSnapshot, GameStatus, PlayerInfo, PlayerSide,
    ServerKind,
};
use serde_json::Value;

/// Normalized event from `GET /api/stream/event`.
#[derive(Debug, Clone)]
pub enum AccountStreamEvent {
    GameStart { game_id: String, server: ServerKind },
    GameFinish { game_id: String, server: ServerKind },
    Challenge(ChallengeSummary),
    ChallengeCanceled { id: String },
    ChallengeDeclined { id: String },
    Heartbeat,
    Other,
}

/// Normalized event from `GET /api/board/game/stream/{id}`.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum NormalizedGameStreamEvent {
    GameFull {
        game_id: String,
        server: ServerKind,
        rated: bool,
        variant_key: String,
        first_player: PlayerInfo,
        second_player: PlayerInfo,
        initial_pos: String,
        clock_config: ClockConfig,
        state: NormalizedGameState,
    },
    GameState(NormalizedGameState),
    ChatLine(ChatMessage),
    OpponentGone {
        gone: bool,
        claim_win_in_seconds: Option<u32>,
    },
    Heartbeat,
    Other,
}

/// Normalized dynamic state of an active game (immune to Lishogi `sente`/`btime` quirks).
#[derive(Debug, Clone)]
pub struct NormalizedGameState {
    pub moves: Vec<String>,
    pub clock: ClockSnapshot,
    pub first_draw_offer: bool,
    pub second_draw_offer: bool,
    pub status: GameStatus,
    pub winner: Option<PlayerSide>,
    pub rematch_id: Option<String>,
}

/// Normalized Live TV feed event from `GET /api/tv/feed`.
#[derive(Debug, Clone)]
pub enum TvStreamEvent {
    Featured {
        game_id: String,
        pos: String,
        first_name: String,
        second_name: String,
        first_rating: Option<u32>,
        second_rating: Option<u32>,
    },
    Move {
        pos: String,
        last_move: Option<String>,
        first_secs: Option<u64>,
        second_secs: Option<u64>,
    },
    Heartbeat,
}

fn parse_player(v: Option<&Value>, fallback: &str) -> PlayerInfo {
    let Some(obj) = v else {
        return PlayerInfo {
            name: fallback.to_owned(),
            ..Default::default()
        };
    };
    let ai_level = obj.get("aiLevel").and_then(Value::as_u64).map(|n| n as u8);
    let id = obj.get("id").and_then(Value::as_str).map(ToOwned::to_owned);
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| ai_level.map(|lvl| format!("IA Nivel {lvl}")))
        .unwrap_or_else(|| fallback.to_owned());
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let rating = obj.get("rating").and_then(Value::as_u64).map(|r| r as u32);
    PlayerInfo {
        id,
        name,
        title,
        rating,
        ai_level,
    }
}

fn parse_winner(server: ServerKind, v: Option<&Value>) -> Option<PlayerSide> {
    let raw = v.and_then(Value::as_str)?;
    match (server, raw) {
        (_, "sente" | "first") => Some(PlayerSide::First),
        (_, "gote" | "second") => Some(PlayerSide::Second),
        (ServerKind::Lichess, "white") => Some(PlayerSide::First),
        (ServerKind::Lichess, "black") => Some(PlayerSide::Second),
        // In Lishogi BotJsonView, winnerColor may serialize as "sente"/"gote" or legacy "white"/"black"
        (ServerKind::Lishogi, "white") => Some(PlayerSide::First),
        (ServerKind::Lishogi, "black") => Some(PlayerSide::Second),
        _ => None,
    }
}

fn normalize_state(
    server: ServerKind,
    st: &Value,
    clock_byo_fallback_ms: u64,
    now_ms: u64,
) -> NormalizedGameState {
    let moves_str = st.get("moves").and_then(Value::as_str).unwrap_or("");
    let moves: Vec<String> = moves_str
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect();

    // Critical verified asymmetry:
    // Lichess: white (First) -> wtime/winc/wdraw; black (Second) -> btime/binc/bdraw.
    // Lishogi (BotJsonView.scala): sente (First) -> btime/binc/sdraw; gote (Second) -> wtime/winc/gdraw + byo.
    let (first_ms, second_ms, first_inc_ms, second_inc_ms, byoyomi_ms, first_draw, second_draw) =
        match server {
            ServerKind::Lichess => (
                st.get("wtime").and_then(Value::as_u64).unwrap_or(0),
                st.get("btime").and_then(Value::as_u64).unwrap_or(0),
                st.get("winc").and_then(Value::as_u64).unwrap_or(0),
                st.get("binc").and_then(Value::as_u64).unwrap_or(0),
                0,
                st.get("wdraw").and_then(Value::as_bool).unwrap_or(false),
                st.get("bdraw").and_then(Value::as_bool).unwrap_or(false),
            ),
            ServerKind::Lishogi => (
                st.get("btime").and_then(Value::as_u64).unwrap_or(0),
                st.get("wtime").and_then(Value::as_u64).unwrap_or(0),
                st.get("binc").and_then(Value::as_u64).unwrap_or(0),
                st.get("winc").and_then(Value::as_u64).unwrap_or(0),
                st.get("byo")
                    .and_then(Value::as_u64)
                    .unwrap_or(clock_byo_fallback_ms),
                st.get("sdraw").and_then(Value::as_bool).unwrap_or(false),
                st.get("gdraw").and_then(Value::as_bool).unwrap_or(false),
            ),
        };

    let status = st
        .get("status")
        .and_then(Value::as_str)
        .map(GameStatus::from_api_str)
        .unwrap_or(GameStatus::Started);

    let active_side = if status.is_finished() {
        None
    } else if moves.len().is_multiple_of(2) {
        Some(PlayerSide::First)
    } else {
        Some(PlayerSide::Second)
    };

    let winner = parse_winner(server, st.get("winner"));
    let rematch_id = st
        .get("rematch")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    NormalizedGameState {
        moves,
        clock: ClockSnapshot {
            first_ms,
            second_ms,
            first_inc_ms,
            second_inc_ms,
            byoyomi_ms,
            active_side,
            captured_at_ms: now_ms,
        },
        first_draw_offer: first_draw,
        second_draw_offer: second_draw,
        status,
        winner,
        rematch_id,
    }
}

pub fn parse_account_event_line(server: ServerKind, line: &str) -> AccountStreamEvent {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return AccountStreamEvent::Heartbeat;
    }
    let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
        return AccountStreamEvent::Other;
    };
    match v.get("type").and_then(Value::as_str) {
        Some("gameStart") => {
            let id = v
                .get("game")
                .and_then(|g| g.get("gameId").or_else(|| g.get("id")))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            match id {
                Some(game_id) => AccountStreamEvent::GameStart { game_id, server },
                None => AccountStreamEvent::Other,
            }
        }
        Some("gameFinish") => {
            let id = v
                .get("game")
                .and_then(|g| g.get("gameId").or_else(|| g.get("id")))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            match id {
                Some(game_id) => AccountStreamEvent::GameFinish { game_id, server },
                None => AccountStreamEvent::Other,
            }
        }
        Some("challenge") => {
            let Some(ch) = v.get("challenge") else {
                return AccountStreamEvent::Other;
            };
            let id = ch
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let challenger_obj = ch.get("challenger");
            let challenger = challenger_obj
                .and_then(|c| c.get("name").or_else(|| c.get("id")))
                .and_then(Value::as_str)
                .unwrap_or("Desconocido")
                .to_owned();
            let challenger_rating = challenger_obj
                .and_then(|c| c.get("rating"))
                .and_then(Value::as_u64)
                .map(|r| r as u32);
            let rated = ch.get("rated").and_then(Value::as_bool).unwrap_or(false);
            let variant = ch
                .get("variant")
                .and_then(|var| var.get("name").or_else(|| var.get("key")))
                .and_then(Value::as_str)
                .unwrap_or("Standard")
                .to_owned();
            let time_control = ch
                .get("timeControl")
                .and_then(|tc| tc.get("show"))
                .and_then(Value::as_str)
                .unwrap_or("Correspondence")
                .to_owned();
            AccountStreamEvent::Challenge(ChallengeSummary {
                id,
                server,
                challenger,
                challenger_rating,
                rated,
                time_control,
                variant,
            })
        }
        Some("challengeCanceled") => {
            let id = v
                .get("challenge")
                .and_then(|c| c.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            AccountStreamEvent::ChallengeCanceled { id }
        }
        Some("challengeDeclined") => {
            let id = v
                .get("challenge")
                .and_then(|c| c.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            AccountStreamEvent::ChallengeDeclined { id }
        }
        _ => AccountStreamEvent::Other,
    }
}

pub fn parse_game_stream_line(
    server: ServerKind,
    line: &str,
    now_ms: u64,
    clock_byo_fallback_ms: u64,
) -> NormalizedGameStreamEvent {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return NormalizedGameStreamEvent::Heartbeat;
    }
    let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
        return NormalizedGameStreamEvent::Other;
    };
    match v.get("type").and_then(Value::as_str) {
        Some("gameFull") => {
            let game_id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let rated = v.get("rated").and_then(Value::as_bool).unwrap_or(false);
            let variant_key = v
                .get("variant")
                .and_then(|var| var.get("key"))
                .and_then(Value::as_str)
                .unwrap_or("standard")
                .to_owned();

            let (first_player, second_player, initial_pos) = match server {
                ServerKind::Lichess => (
                    parse_player(v.get("white"), "Blancas"),
                    parse_player(v.get("black"), "Negras"),
                    v.get("initialFen")
                        .and_then(Value::as_str)
                        .unwrap_or("startpos")
                        .to_owned(),
                ),
                ServerKind::Lishogi => (
                    parse_player(v.get("sente").or_else(|| v.get("white")), "Sente"),
                    parse_player(v.get("gote").or_else(|| v.get("black")), "Gote"),
                    v.get("initialSfen")
                        .or_else(|| v.get("initialFen"))
                        .and_then(Value::as_str)
                        .unwrap_or("startpos")
                        .to_owned(),
                ),
            };

            let clock_config = v
                .get("clock")
                .map(|c| ClockConfig {
                    initial_ms: c.get("initial").and_then(Value::as_u64).unwrap_or(0),
                    increment_ms: c.get("increment").and_then(Value::as_u64).unwrap_or(0),
                    byoyomi_ms: c.get("byoyomi").and_then(Value::as_u64).unwrap_or(0),
                    periods: c.get("periods").and_then(Value::as_u64).unwrap_or(0) as u8,
                })
                .unwrap_or_default();

            let state_val = v.get("state").unwrap_or(&Value::Null);
            let state = normalize_state(server, state_val, clock_config.byoyomi_ms, now_ms);

            NormalizedGameStreamEvent::GameFull {
                game_id,
                server,
                rated,
                variant_key,
                first_player,
                second_player,
                initial_pos,
                clock_config,
                state,
            }
        }
        Some("gameState") => NormalizedGameStreamEvent::GameState(normalize_state(
            server,
            &v,
            clock_byo_fallback_ms,
            now_ms,
        )),
        Some("chatLine") => NormalizedGameStreamEvent::ChatLine(ChatMessage {
            room: v
                .get("room")
                .and_then(Value::as_str)
                .unwrap_or("player")
                .to_owned(),
            username: v
                .get("username")
                .and_then(Value::as_str)
                .unwrap_or("Sistema")
                .to_owned(),
            text: v
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        }),
        Some("opponentGone") => NormalizedGameStreamEvent::OpponentGone {
            gone: v.get("gone").and_then(Value::as_bool).unwrap_or(false),
            claim_win_in_seconds: v
                .get("claimWinInSeconds")
                .and_then(Value::as_u64)
                .map(|s| s as u32),
        },
        _ => NormalizedGameStreamEvent::Other,
    }
}

pub fn parse_tv_feed_line(server: ServerKind, line: &str) -> TvStreamEvent {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return TvStreamEvent::Heartbeat;
    }
    let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
        return TvStreamEvent::Heartbeat;
    };
    let t = v.get("t").and_then(Value::as_str).unwrap_or("");
    let Some(d) = v.get("d") else {
        return TvStreamEvent::Heartbeat;
    };
    match t {
        "featured" => {
            let game_id = d.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
            let pos = d
                .get("sfen")
                .or_else(|| d.get("fen"))
                .and_then(Value::as_str)
                .unwrap_or("startpos")
                .to_owned();
            let players = d.get("players").and_then(Value::as_array);
            let first = players.and_then(|arr| arr.first());
            let second = players.and_then(|arr| arr.get(1));
            let name_of = |pv: Option<&Value>, fb: &str| {
                pv.and_then(|p| p.get("user"))
                    .and_then(|u| u.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or(fb)
                    .to_owned()
            };
            let rating_of = |pv: Option<&Value>| {
                pv.and_then(|p| p.get("rating"))
                    .and_then(Value::as_u64)
                    .map(|r| r as u32)
            };
            TvStreamEvent::Featured {
                game_id,
                pos,
                first_name: name_of(first, "Player 1"),
                second_name: name_of(second, "Player 2"),
                first_rating: rating_of(first),
                second_rating: rating_of(second),
            }
        }
        "fen" | "sfen" => {
            let pos = d
                .get("sfen")
                .or_else(|| d.get("fen"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let last_move = d.get("lm").and_then(Value::as_str).map(ToOwned::to_owned);
            let (first_secs, second_secs) = match server {
                ServerKind::Lichess => (
                    d.get("wc").and_then(Value::as_u64),
                    d.get("bc").and_then(Value::as_u64),
                ),
                ServerKind::Lishogi => (
                    d.get("bc").or_else(|| d.get("wc")).and_then(Value::as_u64),
                    d.get("wc").or_else(|| d.get("bc")).and_then(Value::as_u64),
                ),
            };
            TvStreamEvent::Move {
                pos,
                last_move,
                first_secs,
                second_secs,
            }
        }
        _ => TvStreamEvent::Heartbeat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lichess_game_full_and_state_fixture() {
        let full = r#"{"id":"umaa1cYl","variant":{"key":"standard","name":"Standard"},"rated":false,"white":{"id":"kenneth","name":"Kenneth","rating":716},"black":{"id":"salma","name":"Salma","rating":752},"initialFen":"startpos","clock":{"initial":300000,"increment":0},"type":"gameFull","state":{"type":"gameState","moves":"e2e4","wtime":295000,"btime":299000,"winc":0,"binc":0,"status":"started"}}"#;
        match parse_game_stream_line(ServerKind::Lichess, full, 1000, 0) {
            NormalizedGameStreamEvent::GameFull {
                first_player,
                second_player,
                state,
                ..
            } => {
                assert_eq!(first_player.name, "Kenneth");
                assert_eq!(second_player.name, "Salma");
                assert_eq!(state.clock.first_ms, 295_000);
                assert_eq!(state.clock.second_ms, 299_000);
                assert_eq!(state.clock.active_side, Some(PlayerSide::Second));
                assert_eq!(state.moves, vec!["e2e4"]);
            }
            other => panic!("expected GameFull, got {other:?}"),
        }
    }

    #[test]
    fn lishogi_sente_reads_btime_and_byoyomi_correctly() {
        // Exact schema verified from forks/lishogi/modules/bot/src/main/BotJsonView.scala
        let full = r#"{"type":"gameFull","id":"abc12345","variant":{"key":"standard","name":"Standard"},"clock":{"initial":900000,"increment":0,"byoyomi":30000,"periods":1},"rated":false,"sente":{"id":"sente_user","name":"SentePro"},"gote":{"id":"gote_user","name":"GotePro"},"white":{"id":"sente_user","name":"SentePro"},"black":{"id":"gote_user","name":"GotePro"},"initialSfen":"startpos","state":{"type":"gameState","moves":"7g7f 3c3d 8h2b+ 3a2b B*5e","btime":840000,"wtime":810000,"binc":0,"winc":0,"byo":30000,"sdraw":true,"gdraw":false,"status":"started"}}"#;
        match parse_game_stream_line(ServerKind::Lishogi, full, 5000, 0) {
            NormalizedGameStreamEvent::GameFull {
                first_player,
                second_player,
                clock_config,
                state,
                ..
            } => {
                assert_eq!(first_player.name, "SentePro");
                assert_eq!(second_player.name, "GotePro");
                assert_eq!(clock_config.byoyomi_ms, 30_000);
                // Sente (First) MUST read btime (840s) and sdraw (true)!
                assert_eq!(state.clock.first_ms, 840_000);
                assert_eq!(state.clock.second_ms, 810_000);
                assert_eq!(state.clock.byoyomi_ms, 30_000);
                assert!(state.first_draw_offer);
                assert!(!state.second_draw_offer);
                assert_eq!(state.moves.len(), 5);
                assert_eq!(state.moves[4], "B*5e");
            }
            other => panic!("expected GameFull, got {other:?}"),
        }
    }

    #[test]
    fn empty_ndjson_line_is_heartbeat() {
        assert!(matches!(
            parse_game_stream_line(ServerKind::Lichess, "   \r\n", 0, 0),
            NormalizedGameStreamEvent::Heartbeat
        ));
        assert!(matches!(
            parse_account_event_line(ServerKind::Lishogi, ""),
            AccountStreamEvent::Heartbeat
        ));
    }

    #[test]
    fn tv_feed_parses_featured_and_move() {
        let feat = r#"{"t":"featured","d":{"id":"mXuxtXDA","players":[{"color":"white","user":{"name":"GM1"},"rating":2900},{"color":"black","user":{"name":"GM2"},"rating":2850}],"fen":"startpos"}}"#;
        match parse_tv_feed_line(ServerKind::Lichess, feat) {
            TvStreamEvent::Featured {
                game_id,
                first_name,
                second_name,
                ..
            } => {
                assert_eq!(game_id, "mXuxtXDA");
                assert_eq!(first_name, "GM1");
                assert_eq!(second_name, "GM2");
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
