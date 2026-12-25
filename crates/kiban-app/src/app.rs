use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};

use chrono::Utc;
use egui::{Color32, RichText, Ui, WidgetText};
use egui_tiles::{Behavior, TileId, Tiles, Tree, UiResponse};
use kiban_chess::ChessMatchState;
use kiban_engine::{discover_local_engines, LocalEngineSession};
use kiban_protocol::client::epoch_millis_now;
use kiban_protocol::{
    run_pkce_oauth_flow, AccountStreamEvent, KibanHttpClient, NormalizedGameStreamEvent,
    TvStreamEvent,
};
use kiban_render::{
    draw_chess_board, draw_shogi_board, ChessBoardInput, ShogiBoardInput, SvgAssetCache,
};
use kiban_shogi::ShogiMatchState;
use kiban_storage::{CredentialStore, Database, SavedGameRecord, UiPreferences};
use kiban_types::{
    AiChallengeRequest, ChessPieceStyle, ClockSnapshot, EngineProfile, EngineProtocol, GameKind,
    GameStatus, PlayerInfo, PlayerSide, PuzzleRecord, SeekRequest, ServerKind, ShogiPieceStyle,
    SoundCue,
};
use tokio::runtime::Runtime;
use tokio_util::sync::CancellationToken;

use crate::audio::AudioEngine;
use crate::state::{
    AppEvent, BoardState, GameSession, KibanPane, PuzzleState, ServerAccountState, SessionOrigin,
};

pub struct KibanApp {
    rt: Runtime,
    http: KibanHttpClient,
    creds: CredentialStore,
    db: Option<Database>,
    prefs: UiPreferences,
    audio: AudioEngine,
    svg_cache: SvgAssetCache,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,

    lichess: ServerAccountState,
    lishogi: ServerAccountState,
    engines: Vec<EngineProfile>,
    new_engine_name: String,
    new_engine_path: String,
    new_engine_proto: EngineProtocol,

    next_session_id: u64,
    sessions: BTreeMap<u64, GameSession>,
    tree: Tree<KibanPane>,
    puzzles: PuzzleState,
    show_settings: bool,
    show_history_modal: bool,
    toast_msg: Option<(String, u64)>,
}

impl KibanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_cjk_fallback_fonts(&cc.egui_ctx);
        let rt = Runtime::new().expect("tokio runtime builds cleanly");
        let http = KibanHttpClient::new();
        let creds = CredentialStore::default();
        let db = Database::open_default().ok();
        let prefs = db
            .as_ref()
            .map(Database::load_preferences)
            .unwrap_or_default();
        let audio = AudioEngine::new();
        let (tx, rx) = mpsc::channel();

        let mut engines = discover_local_engines();
        if let Some(ref database) = db {
            for saved in database.list_engines().unwrap_or_default() {
                if !engines.iter().any(|e| e.path == saved.path) {
                    engines.push(saved);
                }
            }
        }

        let mut puzzle_list: Vec<PuzzleRecord> = Vec::new();
        if let Some(ref database) = db {
            puzzle_list.extend(database.list_puzzles(GameKind::Chess).unwrap_or_default());
            puzzle_list.extend(database.list_puzzles(GameKind::Shogi).unwrap_or_default());
        }

        let mut tiles = Tiles::default();
        let lobby_id = tiles.insert_pane(KibanPane::Lobby);
        let tree = Tree::new(egui::Id::unique("kiban_workspace"), lobby_id, tiles);

        let mut app = Self {
            rt,
            http,
            creds,
            db,
            prefs,
            audio,
            svg_cache: SvgAssetCache::default(),
            tx,
            rx,
            lichess: ServerAccountState::new_defaults(ServerKind::Lichess),
            lishogi: ServerAccountState::new_defaults(ServerKind::Lishogi),
            engines,
            new_engine_name: String::new(),
            new_engine_path: String::new(),
            new_engine_proto: EngineProtocol::Uci,
            next_session_id: 1,
            sessions: BTreeMap::new(),
            tree,
            puzzles: PuzzleState {
                list: puzzle_list,
                active_idx: 0,
                board: None,
                step_idx: 0,
                feedback: "Seleccioná un puzzle o cargá el diario de Lichess/Lishogi.".into(),
            },
            show_settings: false,
            show_history_modal: false,
            toast_msg: None,
        };
        app.load_puzzle_at(0);

        // Auto-reconnect saved tokens from OS keyring / 0600 fallback
        for server in [ServerKind::Lichess, ServerKind::Lishogi] {
            if let Some(tok) = app.creds.load_token(server) {
                app.verify_and_connect_token(server, tok, false);
            }
        }

        app
    }

    fn server_state(&self, server: ServerKind) -> &ServerAccountState {
        match server {
            ServerKind::Lichess => &self.lichess,
            ServerKind::Lishogi => &self.lishogi,
        }
    }

    fn server_state_mut(&mut self, server: ServerKind) -> &mut ServerAccountState {
        match server {
            ServerKind::Lichess => &mut self.lichess,
            ServerKind::Lishogi => &mut self.lishogi,
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = Some((msg.into(), epoch_millis_now() + 5_000));
    }

    fn save_prefs(&self) {
        if let Some(ref db) = self.db {
            let _ = db.save_preferences(&self.prefs);
        }
    }

    fn verify_and_connect_token(&mut self, server: ServerKind, token: String, save: bool) {
        let trimmed = token.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let st = self.server_state_mut(server);
        st.status_msg = "Verificando token...".into();
        let http = self.http.clone();
        let tx = self.tx.clone();
        if save {
            let _ = self.creds.save_token(server, &trimmed);
        }
        self.rt.spawn(async move {
            match http.get_account(server, &trimmed).await {
                Ok(user) => {
                    let _ = tx.send(AppEvent::AuthResult {
                        server,
                        token: Some(trimmed.clone()),
                        result: Ok(user),
                    });
                    if let Ok(games) = http.get_ongoing_games(server, &trimmed).await {
                        let _ = tx.send(AppEvent::OngoingGames { server, games });
                    }
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::AuthResult {
                        server,
                        token: None,
                        result: Err(e.to_string()),
                    });
                }
            }
        });
    }

    fn start_oauth_pkce(&mut self, server: ServerKind) {
        let st = self.server_state_mut(server);
        st.status_msg = "Abriendo navegador para OAuth2 PKCE...".into();
        let http = self.http.clone();
        let tx = self.tx.clone();
        let creds = self.creds.clone();
        self.rt.spawn(async move {
            match run_pkce_oauth_flow(server, http.raw_client(), true).await {
                Ok(token) => {
                    let _ = creds.save_token(server, &token);
                    match http.get_account(server, &token).await {
                        Ok(user) => {
                            let _ = tx.send(AppEvent::AuthResult {
                                server,
                                token: Some(token.clone()),
                                result: Ok(user),
                            });
                            if let Ok(games) = http.get_ongoing_games(server, &token).await {
                                let _ = tx.send(AppEvent::OngoingGames { server, games });
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::AuthResult {
                                server,
                                token: None,
                                result: Err(e.to_string()),
                            });
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::AuthResult {
                        server,
                        token: None,
                        result: Err(e.to_string()),
                    });
                }
            }
        });
    }

    fn logout_server(&mut self, server: ServerKind) {
        let taken_tok = {
            let st = self.server_state_mut(server);
            if let Some(cancel) = st.event_cancel.take() {
                cancel.cancel();
            }
            if let Some(cancel) = st.seek_cancel.take() {
                cancel.cancel();
            }
            let tok = st.token.take();
            st.connected = false;
            st.user = None;
            st.seek_active = false;
            st.ongoing_games.clear();
            st.incoming_challenges.clear();
            st.status_msg = "Desconectado".into();
            tok
        };
        if let Some(tok) = taken_tok {
            let http = self.http.clone();
            self.rt.spawn(async move {
                let _ = http.revoke_token(server, &tok).await;
            });
        }
        let _ = self.creds.delete_token(server);
    }

    fn start_event_stream(&mut self, server: ServerKind, token: String) {
        let st = self.server_state_mut(server);
        if let Some(old) = st.event_cancel.take() {
            old.cancel();
        }
        let cancel = CancellationToken::new();
        st.event_cancel = Some(cancel.clone());
        let http = self.http.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let _ = http
                .stream_account_events(server, &token, cancel, |event| {
                    let _ = tx.send(AppEvent::AccountStream { server, event });
                })
                .await;
        });
    }

    fn open_local_game(
        &mut self,
        game: GameKind,
        engine: Option<EngineProfile>,
        split_side: bool,
    ) -> TileId {
        let id = self.next_session_id;
        self.next_session_id += 1;
        let board = match game {
            GameKind::Chess => BoardState::Chess {
                match_state: ChessMatchState::new_startpos(),
                selected: None,
                pending_promotion: None,
                arrows: Vec::new(),
                arrow_drag_start: None,
            },
            GameKind::Shogi => BoardState::Shogi {
                match_state: ShogiMatchState::new_startpos(),
                selected: None,
                pending_promotion: None,
            },
        };
        let (title, origin, second_name) = match engine {
            Some(eng) => {
                let name = eng.name.clone();
                (
                    format!("{} vs {}", game.label(), name),
                    SessionOrigin::LocalEngine {
                        engine: eng,
                        human_side: PlayerSide::First,
                    },
                    name,
                )
            }
            None => (
                format!("{} Local #{id}", game.label()),
                SessionOrigin::LocalHotseat,
                "Jugador 2".to_owned(),
            ),
        };
        let session = GameSession {
            id,
            title,
            origin,
            board,
            view_ply: 0,
            orientation: PlayerSide::First,
            first_player: PlayerInfo {
                name: "Jugador 1".into(),
                ..Default::default()
            },
            second_player: PlayerInfo {
                name: second_name,
                ..Default::default()
            },
            clock: ClockSnapshot::default(),
            status: GameStatus::Started,
            winner: None,
            first_draw_offer: false,
            second_draw_offer: false,
            chat: Vec::new(),
            chat_draft: String::new(),
            status_banner: "Partida local lista".into(),
            engine_eval: None,
            engine_busy: false,
            stream_cancel: None,
        };
        self.sessions.insert(id, session);
        self.insert_pane(KibanPane::Game(id), split_side)
    }

    fn open_dual_view(&mut self) {
        let chess_tile = self.open_local_game(GameKind::Chess, None, false);
        let shogi_tile = self.open_local_game(GameKind::Shogi, None, true);
        let _ = (chess_tile, shogi_tile);
        self.toast("Vista dual abierta: Ajedrez y Shogi lado a lado.");
    }

    fn open_online_game(&mut self, server: ServerKind, game_id: String) {
        if let Some((&existing_id, _)) = self.sessions.iter().find(|(_, s)| match &s.origin {
            SessionOrigin::Online {
                server: sv,
                game_id: gid,
                ..
            } => *sv == server && *gid == game_id,
            _ => false,
        }) {
            self.toast(format!(
                "La partida {game_id} ya está abierta (tab #{existing_id})."
            ));
            return;
        }
        let Some(token) = self.server_state(server).token.clone() else {
            self.toast(format!(
                "Conectá tu cuenta de {} primero.",
                server.display_name()
            ));
            return;
        };
        let id = self.next_session_id;
        self.next_session_id += 1;
        let board = match server.game_kind() {
            GameKind::Chess => BoardState::Chess {
                match_state: ChessMatchState::new_startpos(),
                selected: None,
                pending_promotion: None,
                arrows: Vec::new(),
                arrow_drag_start: None,
            },
            GameKind::Shogi => BoardState::Shogi {
                match_state: ShogiMatchState::new_startpos(),
                selected: None,
                pending_promotion: None,
            },
        };
        let cancel = CancellationToken::new();
        let session = GameSession {
            id,
            title: format!("{} · {game_id}", server.display_name()),
            origin: SessionOrigin::Online {
                server,
                game_id: game_id.clone(),
                my_side: None,
            },
            board,
            view_ply: 0,
            orientation: PlayerSide::First,
            first_player: PlayerInfo {
                name: "...".into(),
                ..Default::default()
            },
            second_player: PlayerInfo {
                name: "...".into(),
                ..Default::default()
            },
            clock: ClockSnapshot::default(),
            status: GameStatus::Started,
            winner: None,
            first_draw_offer: false,
            second_draw_offer: false,
            chat: Vec::new(),
            chat_draft: String::new(),
            status_banner: "Conectando stream NDJSON...".into(),
            engine_eval: None,
            engine_busy: false,
            stream_cancel: Some(cancel.clone()),
        };
        self.sessions.insert(id, session);
        self.insert_pane(KibanPane::Game(id), !self.sessions.is_empty());

        let http = self.http.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = http
                .stream_game(server, &token, &game_id, cancel, |event| {
                    let _ = tx.send(AppEvent::GameStream {
                        session_id: id,
                        event,
                    });
                })
                .await;
            let _ = tx.send(AppEvent::GameStreamClosed {
                session_id: id,
                error: res.err().map(|e| e.to_string()),
            });
        });
    }

    fn open_tv_feed(&mut self, server: ServerKind) {
        let id = self.next_session_id;
        self.next_session_id += 1;
        let board = match server.game_kind() {
            GameKind::Chess => BoardState::Chess {
                match_state: ChessMatchState::new_startpos(),
                selected: None,
                pending_promotion: None,
                arrows: Vec::new(),
                arrow_drag_start: None,
            },
            GameKind::Shogi => BoardState::Shogi {
                match_state: ShogiMatchState::new_startpos(),
                selected: None,
                pending_promotion: None,
            },
        };
        let cancel = CancellationToken::new();
        let session = GameSession {
            id,
            title: format!("TV {}", server.display_name()),
            origin: SessionOrigin::LiveTv {
                server,
                game_id: String::new(),
            },
            board,
            view_ply: 0,
            orientation: PlayerSide::First,
            first_player: PlayerInfo {
                name: "Esperando TV...".into(),
                ..Default::default()
            },
            second_player: PlayerInfo {
                name: "...".into(),
                ..Default::default()
            },
            clock: ClockSnapshot::default(),
            status: GameStatus::Started,
            winner: None,
            first_draw_offer: false,
            second_draw_offer: false,
            chat: Vec::new(),
            chat_draft: String::new(),
            status_banner: "Conectando a TV en vivo (sin login)...".into(),
            engine_eval: None,
            engine_busy: false,
            stream_cancel: Some(cancel.clone()),
        };
        self.sessions.insert(id, session);
        self.insert_pane(KibanPane::Game(id), true);

        let http = self.http.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let _ = http
                .stream_tv_feed(server, cancel, |event| {
                    let _ = tx.send(AppEvent::TvStream {
                        session_id: id,
                        event,
                    });
                })
                .await;
        });
    }

    fn insert_pane(&mut self, pane: KibanPane, try_split: bool) -> TileId {
        let new_id = self.tree.tiles.insert_pane(pane);
        if let Some(root) = self.tree.root() {
            if try_split {
                let new_root = self.tree.tiles.insert_horizontal_tile(vec![root, new_id]);
                self.tree.root = Some(new_root);
            } else if let Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(tabs))) =
                self.tree.tiles.get_mut(root)
            {
                tabs.add_child(new_id);
                tabs.set_active(new_id);
            } else {
                let new_root = self.tree.tiles.insert_tab_tile(vec![root, new_id]);
                self.tree.root = Some(new_root);
            }
        } else {
            self.tree.root = Some(new_id);
        }
        new_id
    }

    fn request_engine_move(&mut self, session_id: u64) {
        let Some(sess) = self.sessions.get_mut(&session_id) else {
            return;
        };
        let proto = match sess.board.game_kind() {
            GameKind::Chess => EngineProtocol::Uci,
            GameKind::Shogi => EngineProtocol::Usi,
        };
        let engine_opt = match &sess.origin {
            SessionOrigin::LocalEngine { engine, .. } => Some(engine.clone()),
            _ => self.engines.iter().find(|e| e.protocol == proto).cloned(),
        };
        let Some(engine) = engine_opt else {
            sess.status_banner = format!(
                "No se detectó motor {:?} instalado. Configuralo en Cuentas/Motores.",
                proto
            );
            return;
        };
        sess.engine_busy = true;
        sess.status_banner = format!("Pensando ({})...", engine.name);
        let initial_pos = sess.board.initial_pos().to_owned();
        let moves = sess.board.moves().to_vec();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let mut proc = LocalEngineSession::spawn(&engine)
                    .await
                    .map_err(|e| e.to_string())?;
                let sr = proc
                    .search_movetime(&initial_pos, &moves, 750)
                    .await
                    .map_err(|e| e.to_string())?;
                proc.quit().await;
                let eval_str = sr.eval.score_mate.map(|m| format!("Mate {m}")).or_else(|| {
                    sr.eval
                        .score_cp
                        .map(|cp| format!("{:+.2}", cp as f32 / 100.0))
                });
                Ok::<_, String>((sr.bestmove, eval_str))
            }
            .await;
            let _ = tx.send(AppEvent::EngineMove {
                session_id,
                result: res,
            });
        });
    }

    fn apply_local_or_send_move(&mut self, session_id: u64, mv_str: String) {
        let origin = match self.sessions.get(&session_id) {
            Some(s) => s.origin.clone(),
            None => return,
        };
        match origin {
            SessionOrigin::Online {
                server, game_id, ..
            } => {
                if let Some(tok) = self.server_state(server).token.clone() {
                    if let Some(sess) = self.sessions.get_mut(&session_id) {
                        sess.status_banner = format!("Enviando {mv_str}...");
                    }
                    let http = self.http.clone();
                    let tx = self.tx.clone();
                    self.rt.spawn(async move {
                        let res = http.make_move(server, &tok, &game_id, &mv_str, false).await;
                        let _ = tx.send(AppEvent::MoveResult {
                            session_id,
                            mv: mv_str,
                            error: res.err().map(|e| e.to_string()),
                        });
                    });
                }
            }
            SessionOrigin::LocalHotseat | SessionOrigin::LocalEngine { .. } => {
                let Some(sess) = self.sessions.get_mut(&session_id) else {
                    return;
                };
                let applied = apply_move_to_board(&mut sess.board, &mv_str);
                match applied {
                    Ok(cue) => {
                        sess.view_ply = sess.board.ply_count();
                        sess.status_banner = format!("Última jugada: {mv_str}");
                        self.audio.play(cue, self.prefs.muted);
                        self.save_session_if_finished(session_id);
                        if let Some(s) = self.sessions.get(&session_id) {
                            if let SessionOrigin::LocalEngine { human_side, .. } = s.origin {
                                if s.board.turn() != human_side && s.status == GameStatus::Started {
                                    self.request_engine_move(session_id);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        sess.status_banner = format!("Jugada inválida: {e}");
                    }
                }
            }
            SessionOrigin::LiveTv { .. } => {}
        }
    }

    fn save_session_if_finished(&mut self, session_id: u64) {
        let Some(sess) = self.sessions.get(&session_id) else {
            return;
        };
        let notation = match &sess.board {
            BoardState::Chess { match_state, .. } => match_state.to_pgn(
                &sess.first_player.name,
                &sess.second_player.name,
                &sess.title,
            ),
            BoardState::Shogi { match_state, .. } => {
                match_state.to_kif(&sess.first_player.name, &sess.second_player.name)
            }
        };
        if let Some(ref db) = self.db {
            let _ = db.save_game(&SavedGameRecord {
                id: format!("session-{}", sess.id),
                game: sess.board.game_kind(),
                source: sess.title.clone(),
                first_player: sess.first_player.name.clone(),
                second_player: sess.second_player.name.clone(),
                initial_pos: sess.board.initial_pos().to_owned(),
                moves_str: sess.board.moves().join(" "),
                notation_export: notation,
                created_at: Utc::now().to_rfc3339(),
            });
        }
    }

    fn load_puzzle_at(&mut self, idx: usize) {
        if let Some(p) = self.puzzles.list.get(idx) {
            self.puzzles.active_idx = idx;
            self.puzzles.step_idx = 0;
            self.puzzles.feedback = format!("{} — tu turno", p.title);
            self.puzzles.board = match p.game {
                GameKind::Chess => {
                    ChessMatchState::from_fen(&p.initial_pos)
                        .ok()
                        .map(|m| BoardState::Chess {
                            match_state: m,
                            selected: None,
                            pending_promotion: None,
                            arrows: Vec::new(),
                            arrow_drag_start: None,
                        })
                }
                GameKind::Shogi => {
                    ShogiMatchState::from_sfen(&p.initial_pos)
                        .ok()
                        .map(|m| BoardState::Shogi {
                            match_state: m,
                            selected: None,
                            pending_promotion: None,
                        })
                }
            };
        }
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::Toast(msg) => self.toast(msg),
                AppEvent::AuthResult {
                    server,
                    token,
                    result,
                } => match result {
                    Ok(user) => {
                        let name = user.name.clone();
                        let st = self.server_state_mut(server);
                        st.connected = true;
                        st.user = Some(user);
                        st.token = token.clone();
                        st.status_msg = format!("Conectado como {name}");
                        if let Some(tok) = token {
                            self.start_event_stream(server, tok);
                        }
                        self.toast(format!("{} conectado: {name}", server.display_name()));
                    }
                    Err(e) => {
                        let st = self.server_state_mut(server);
                        st.connected = false;
                        st.status_msg = format!("Error: {e}");
                        self.toast(format!("Error auth {}: {e}", server.display_name()));
                    }
                },
                AppEvent::OngoingGames { server, games } => {
                    self.server_state_mut(server).ongoing_games = games;
                }
                AppEvent::AccountStream { server, event } => match event {
                    AccountStreamEvent::GameStart {
                        game_id,
                        server: sv,
                    } => {
                        let st = self.server_state_mut(sv);
                        st.seek_active = false;
                        st.seek_cancel = None;
                        self.audio.play(SoundCue::Notify, self.prefs.muted);
                        self.open_online_game(sv, game_id);
                    }
                    AccountStreamEvent::Challenge(ch) => {
                        let st = self.server_state_mut(server);
                        if !st.incoming_challenges.iter().any(|x| x.id == ch.id) {
                            st.incoming_challenges.push(ch);
                        }
                        self.audio.play(SoundCue::Notify, self.prefs.muted);
                    }
                    AccountStreamEvent::ChallengeCanceled { id }
                    | AccountStreamEvent::ChallengeDeclined { id } => {
                        self.server_state_mut(server)
                            .incoming_challenges
                            .retain(|c| c.id != id);
                    }
                    AccountStreamEvent::GameFinish { game_id, .. } => {
                        self.toast(format!(
                            "Partida {game_id} finalizada en {}",
                            server.display_name()
                        ));
                    }
                    _ => {}
                },
                AppEvent::SeekFinished { server, error } => {
                    let st = self.server_state_mut(server);
                    st.seek_active = false;
                    st.seek_cancel = None;
                    if let Some(err) = error {
                        st.status_msg = err.clone();
                        self.toast(err);
                    }
                }
                AppEvent::GameStream { session_id, event } => {
                    self.handle_game_stream_event(session_id, event);
                }
                AppEvent::GameStreamClosed { session_id, error } => {
                    if let Some(sess) = self.sessions.get_mut(&session_id) {
                        if let Some(err) = error {
                            sess.status_banner = format!("Stream cerrado: {err}");
                        }
                    }
                }
                AppEvent::TvStream { session_id, event } => {
                    self.handle_tv_event(session_id, event);
                }
                AppEvent::MoveResult {
                    session_id,
                    mv,
                    error,
                } => {
                    if let Some(sess) = self.sessions.get_mut(&session_id) {
                        if let Some(err) = error {
                            sess.status_banner = format!("Error al enviar {mv}: {err}");
                        } else {
                            sess.status_banner = format!("Jugada enviada: {mv}");
                        }
                    }
                }
                AppEvent::EngineMove { session_id, result } => {
                    if let Some(sess) = self.sessions.get_mut(&session_id) {
                        sess.engine_busy = false;
                        match result {
                            Ok((mv, eval_opt)) => {
                                sess.engine_eval = eval_opt;
                                if let SessionOrigin::LocalEngine { .. } = sess.origin {
                                    if mv != "resign" {
                                        if let Ok(cue) = apply_move_to_board(&mut sess.board, &mv) {
                                            sess.view_ply = sess.board.ply_count();
                                            sess.status_banner = format!("Motor jugó: {mv}");
                                            self.audio.play(cue, self.prefs.muted);
                                        }
                                    } else {
                                        sess.status = GameStatus::Resign;
                                        sess.status_banner = "El motor se rindió".into();
                                    }
                                } else {
                                    sess.status_banner = format!("Sugerencia motor: {mv}");
                                }
                            }
                            Err(err) => {
                                sess.status_banner = format!("Error motor: {err}");
                            }
                        }
                    }
                }
                AppEvent::DailyPuzzle { result } => match result {
                    Ok(puzzle) => {
                        self.puzzles.list.push(puzzle);
                        let idx = self.puzzles.list.len() - 1;
                        self.load_puzzle_at(idx);
                    }
                    Err(e) => self.toast(format!("No se pudo cargar puzzle diario: {e}")),
                },
            }
        }
    }

    fn handle_game_stream_event(&mut self, session_id: u64, ev: NormalizedGameStreamEvent) {
        let online_server = self.sessions.get(&session_id).and_then(|s| match s.origin {
            SessionOrigin::Online { server, .. } => Some(server),
            _ => None,
        });
        let my_user_id = online_server.and_then(|server| {
            self.server_state(server)
                .user
                .as_ref()
                .and_then(|u| u.id.clone())
        });
        let Some(sess) = self.sessions.get_mut(&session_id) else {
            return;
        };
        match ev {
            NormalizedGameStreamEvent::GameFull {
                first_player,
                second_player,
                initial_pos,
                state,
                ..
            } => {
                if let SessionOrigin::Online { my_side, .. } = &mut sess.origin {
                    if let Some(ref uid) = my_user_id {
                        if first_player.id.as_deref() == Some(uid.as_str()) {
                            *my_side = Some(PlayerSide::First);
                            sess.orientation = PlayerSide::First;
                        } else if second_player.id.as_deref() == Some(uid.as_str()) {
                            *my_side = Some(PlayerSide::Second);
                            sess.orientation = PlayerSide::Second;
                        }
                    }
                }
                sess.first_player = first_player;
                sess.second_player = second_player;
                sess.clock = state.clock;
                sess.status = state.status;
                sess.winner = state.winner;
                sess.first_draw_offer = state.first_draw_offer;
                sess.second_draw_offer = state.second_draw_offer;
                let moves_str = state.moves.join(" ");
                rebuild_board_from_stream(&mut sess.board, &initial_pos, &moves_str);
                sess.view_ply = sess.board.ply_count();
                sess.status_banner = format!("Estado: {}", sess.status.display_es());
            }
            NormalizedGameStreamEvent::GameState(state) => {
                let prev_ply = sess.board.ply_count();
                let init = sess.board.initial_pos().to_owned();
                let moves_str = state.moves.join(" ");
                rebuild_board_from_stream(&mut sess.board, &init, &moves_str);
                let new_ply = sess.board.ply_count();
                if sess.view_ply == prev_ply {
                    sess.view_ply = new_ply;
                }
                if new_ply > prev_ply {
                    let cue = match &sess.board {
                        BoardState::Chess { match_state, .. } => {
                            if match_state.is_check_at(new_ply) {
                                SoundCue::ChessCheck
                            } else if match_state.last_was_capture() {
                                SoundCue::ChessCapture
                            } else {
                                SoundCue::ChessMove
                            }
                        }
                        BoardState::Shogi { match_state, .. } => {
                            if match_state.last_was_capture() {
                                SoundCue::ShogiCapture
                            } else {
                                SoundCue::ShogiMove
                            }
                        }
                    };
                    self.audio.play(cue, self.prefs.muted);
                }
                sess.clock = state.clock;
                sess.status = state.status;
                sess.winner = state.winner;
                sess.first_draw_offer = state.first_draw_offer;
                sess.second_draw_offer = state.second_draw_offer;
                sess.status_banner = format!("Estado: {}", sess.status.display_es());
                if sess.status.is_finished() {
                    self.save_session_if_finished(session_id);
                }
            }
            NormalizedGameStreamEvent::ChatLine(msg) => {
                sess.chat.push(msg);
            }
            NormalizedGameStreamEvent::OpponentGone {
                gone: true,
                claim_win_in_seconds,
            } => {
                sess.status_banner = format!(
                    "Rival desconectado (reclamar en {}s)",
                    claim_win_in_seconds.unwrap_or(0)
                );
            }
            _ => {}
        }
    }

    fn handle_tv_event(&mut self, session_id: u64, ev: TvStreamEvent) {
        let Some(sess) = self.sessions.get_mut(&session_id) else {
            return;
        };
        match ev {
            TvStreamEvent::Featured {
                game_id,
                pos,
                first_name,
                second_name,
                first_rating,
                second_rating,
            } => {
                let server_label = match &mut sess.origin {
                    SessionOrigin::LiveTv {
                        server,
                        game_id: gid,
                    } => {
                        *gid = game_id.clone();
                        server.display_name()
                    }
                    _ => "TV",
                };
                sess.first_player = PlayerInfo {
                    name: first_name,
                    rating: first_rating,
                    ..Default::default()
                };
                sess.second_player = PlayerInfo {
                    name: second_name,
                    rating: second_rating,
                    ..Default::default()
                };
                rebuild_board_from_stream(&mut sess.board, &pos, "");
                sess.view_ply = 0;
                sess.status_banner = format!("{server_label} en vivo: {game_id}");
            }
            TvStreamEvent::Move {
                pos,
                last_move,
                first_secs,
                second_secs,
            } => {
                if !pos.is_empty() {
                    rebuild_board_from_stream(&mut sess.board, &pos, "");
                    sess.view_ply = 0;
                }
                if let (Some(f), Some(s)) = (first_secs, second_secs) {
                    sess.clock = ClockSnapshot {
                        first_ms: f * 1000,
                        second_ms: s * 1000,
                        active_side: Some(sess.board.turn()),
                        captured_at_ms: epoch_millis_now(),
                        ..Default::default()
                    };
                }
                if let Some(lm) = last_move {
                    sess.status_banner = format!("TV jugada: {lm}");
                }
            }
            TvStreamEvent::Heartbeat => {}
        }
    }
}

fn apply_move_to_board(board: &mut BoardState, mv: &str) -> Result<SoundCue, String> {
    match board {
        BoardState::Chess { match_state, .. } => {
            match_state.apply_uci(mv).map_err(|e| e.to_string())?;
            if match_state.is_check_at(match_state.ply_count()) {
                Ok(SoundCue::ChessCheck)
            } else if match_state.last_was_capture() {
                Ok(SoundCue::ChessCapture)
            } else {
                Ok(SoundCue::ChessMove)
            }
        }
        BoardState::Shogi { match_state, .. } => {
            match_state.apply_usi(mv).map_err(|e| e.to_string())?;
            if match_state.last_was_capture() {
                Ok(SoundCue::ShogiCapture)
            } else {
                Ok(SoundCue::ShogiMove)
            }
        }
    }
}

fn rebuild_board_from_stream(board: &mut BoardState, initial_pos: &str, moves_str: &str) {
    match board {
        BoardState::Chess {
            match_state,
            selected,
            pending_promotion,
            ..
        } => {
            if let Ok(rebuilt) = ChessMatchState::from_fen_and_uci(initial_pos, moves_str) {
                *match_state = rebuilt;
                *selected = None;
                *pending_promotion = None;
            }
        }
        BoardState::Shogi {
            match_state,
            selected,
            pending_promotion,
        } => {
            if let Ok(rebuilt) = ShogiMatchState::from_sfen_and_usi(initial_pos, moves_str) {
                *match_state = rebuilt;
                *selected = None;
                *pending_promotion = None;
            }
        }
    }
}

impl eframe::App for KibanApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.drain_events();
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(250));

        // Top unified toolbar
        egui::Panel::top("kiban_top_bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Kiban 棋盤")
                        .strong()
                        .size(18.0)
                        .color(Color32::from_rgb(245, 190, 90)),
                );
                ui.separator();

                for server in [ServerKind::Lichess, ServerKind::Lishogi] {
                    let st = self.server_state(server);
                    let (dot, color) = if st.connected {
                        ("●", Color32::from_rgb(74, 222, 128))
                    } else {
                        ("○", Color32::from_rgb(160, 160, 160))
                    };
                    let txt = if let Some(ref u) = st.user {
                        format!("{dot} {}: {}", server.display_name(), u.name)
                    } else {
                        format!("{dot} {}", server.display_name())
                    };
                    if ui.button(RichText::new(txt).color(color)).clicked() {
                        self.show_settings = true;
                    }
                }

                ui.separator();
                if ui.button("+ Ajedrez Local").clicked() {
                    self.open_local_game(GameKind::Chess, None, false);
                }
                if ui.button("+ Shogi Local").clicked() {
                    self.open_local_game(GameKind::Shogi, None, false);
                }
                if ui.button("+ Vista Dual").clicked() {
                    self.open_dual_view();
                }
                if ui.button("TV Lichess").clicked() {
                    self.open_tv_feed(ServerKind::Lichess);
                }
                if ui.button("TV Lishogi").clicked() {
                    self.open_tv_feed(ServerKind::Lishogi);
                }
                if ui.button("Puzzles").clicked() {
                    self.insert_pane(KibanPane::Puzzles, false);
                }

                ui.separator();
                egui::ComboBox::from_id_salt("shogi_style_combo")
                    .selected_text(format!("Shogi: {}", self.prefs.shogi_style.label()))
                    .show_ui(ui, |ui| {
                        for st in ShogiPieceStyle::ALL {
                            if ui
                                .selectable_value(&mut self.prefs.shogi_style, st, st.label())
                                .changed()
                            {
                                self.save_prefs();
                            }
                        }
                    });
                egui::ComboBox::from_id_salt("chess_style_combo")
                    .selected_text(format!("Chess: {}", self.prefs.chess_style.label()))
                    .show_ui(ui, |ui| {
                        for st in [ChessPieceStyle::Cburnett, ChessPieceStyle::Merida] {
                            if ui
                                .selectable_value(&mut self.prefs.chess_style, st, st.label())
                                .changed()
                            {
                                self.save_prefs();
                            }
                        }
                    });
                if ui
                    .checkbox(&mut self.prefs.show_shogi_move_guide, "Guía Shogi")
                    .changed()
                {
                    self.save_prefs();
                }
                if ui.checkbox(&mut self.prefs.muted, "Mute").changed() {
                    self.save_prefs();
                }
                if ui.button("Historial").clicked() {
                    self.show_history_modal = true;
                }
                if ui.button("Cuentas / Motores").clicked() {
                    self.show_settings = true;
                }
            });
        });

        // Optional toast bar
        let now = epoch_millis_now();
        if let Some((ref msg, until)) = self.toast_msg.clone() {
            if now < until {
                egui::Panel::bottom("kiban_toast").show(ui, |ui| {
                    ui.label(RichText::new(msg).color(Color32::from_rgb(250, 204, 21)));
                });
            } else {
                self.toast_msg = None;
            }
        }

        // Main docking workspace (egui_tiles)
        let mut tree =
            std::mem::replace(&mut self.tree, Tree::empty(egui::Id::unique("kiban_tmp")));
        let mut behavior = KibanTileBehavior { app: self };
        egui::CentralPanel::default().show(ui, |ui| {
            tree.ui(&mut behavior, ui);
        });
        self.tree = tree;

        // Settings / Accounts / Local Engines modal
        if self.show_settings {
            self.draw_settings_modal(&ctx);
        }
        if self.show_history_modal {
            self.draw_history_modal(&ctx);
        }
    }
}

struct KibanTileBehavior<'a> {
    app: &'a mut KibanApp,
}

impl<'a> Behavior<KibanPane> for KibanTileBehavior<'a> {
    fn tab_title_for_pane(&mut self, pane: &KibanPane) -> WidgetText {
        match pane {
            KibanPane::Lobby => "Lobby · Lichess & Lishogi".into(),
            KibanPane::Puzzles => "Puzzles".into(),
            KibanPane::Game(id) => self
                .app
                .sessions
                .get(id)
                .map(|s| s.title.clone())
                .unwrap_or_else(|| format!("Tablero #{id}"))
                .into(),
        }
    }

    fn is_tab_closable(&self, _tiles: &Tiles<KibanPane>, tile_id: TileId) -> bool {
        !matches!(
            _tiles.get(tile_id),
            Some(egui_tiles::Tile::Pane(KibanPane::Lobby))
        )
    }

    fn pane_ui(&mut self, ui: &mut Ui, _tile_id: TileId, pane: &mut KibanPane) -> UiResponse {
        match pane {
            KibanPane::Lobby => self.app.draw_lobby_pane(ui),
            KibanPane::Puzzles => self.app.draw_puzzles_pane(ui),
            KibanPane::Game(id) => self.app.draw_game_pane(ui, *id),
        }
        UiResponse::None
    }
}

impl KibanApp {
    fn draw_lobby_pane(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Lobby Unificado — Lichess (Ajedrez) & Lishogi (Shogi)");
            ui.label("Conectá ambas cuentas simultáneamente o jugá offline / contra motores locales UCI/USI.");
            ui.add_space(10.0);

            ui.columns(2, |cols| {
                self.draw_server_card(&mut cols[0], ServerKind::Lichess);
                self.draw_server_card(&mut cols[1], ServerKind::Lishogi);
            });

            ui.add_space(16.0);
            ui.separator();
            ui.heading("Partidas Locales & Motores UCI/USI");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ajedrez Local (Humano vs Humano)").clicked() {
                    self.open_local_game(GameKind::Chess, None, false);
                }
                if ui.button("Shogi Local (Humano vs Humano)").clicked() {
                    self.open_local_game(GameKind::Shogi, None, false);
                }
                if ui.button("Abrir Vista Dual (Ajedrez + Shogi)").clicked() {
                    self.open_dual_view();
                }
                let engines = self.engines.clone();
                for eng in engines {
                    let kind = match eng.protocol {
                        EngineProtocol::Uci => GameKind::Chess,
                        EngineProtocol::Usi => GameKind::Shogi,
                    };
                    if ui.button(format!("vs {}", eng.name)).clicked() {
                        self.open_local_game(kind, Some(eng), false);
                    }
                }
            });
        });
    }

    fn draw_server_card(&mut self, ui: &mut Ui, server: ServerKind) {
        let mut launch_game: Option<String> = None;
        let mut accept_ch: Option<String> = None;
        let mut decline_ch: Option<String> = None;
        let mut start_seek_req: Option<SeekRequest> = None;
        let mut cancel_seek = false;
        let mut start_ai_req: Option<AiChallengeRequest> = None;
        let mut challenge_user_name: Option<String> = None;
        let mut open_auth = false;

        egui::Frame::group(ui.style()).show(ui, |ui| {
            let st = self.server_state_mut(server);
            ui.heading(format!(
                "{} ({})",
                server.display_name(),
                server.game_kind().label()
            ));
            if st.connected {
                if let Some(ref u) = st.user {
                    ui.label(
                        RichText::new(format!("Conectado como {}", u.name))
                            .color(Color32::from_rgb(74, 222, 128)),
                    );
                }
            } else {
                ui.label("Sin autenticar (Board API requiere OAuth2 PKCE o Token).");
                if ui
                    .button(format!("Conectar {}", server.display_name()))
                    .clicked()
                {
                    open_auth = true;
                }
            }

            ui.add_space(6.0);
            ui.strong("Buscar rival (Board API Seek)");
            ui.horizontal(|ui| {
                ui.label("Min:");
                ui.add(egui::DragValue::new(&mut st.seek_time_min).range(1..=180));
                ui.label("+Inc:");
                ui.add(egui::DragValue::new(&mut st.seek_inc_sec).range(0..=60));
                if server == ServerKind::Lishogi {
                    ui.label("Byo:");
                    ui.add(egui::DragValue::new(&mut st.seek_byo_sec).range(0..=120));
                }
                ui.checkbox(&mut st.seek_rated, "Rated");
            });

            match server.is_seek_clock_allowed(
                st.seek_time_min * 60,
                st.seek_inc_sec,
                st.seek_byo_sec,
                st.seek_rated,
            ) {
                Ok(()) => {
                    if st.seek_active {
                        if ui.button("Cancelar Seek activo").clicked() {
                            cancel_seek = true;
                        }
                    } else if ui
                        .add_enabled(st.connected, egui::Button::new("Publicar Seek"))
                        .clicked()
                    {
                        start_seek_req = Some(SeekRequest {
                            server,
                            rated: st.seek_rated,
                            time_minutes: st.seek_time_min,
                            increment_secs: st.seek_inc_sec,
                            byoyomi_secs: st.seek_byo_sec,
                            color: "random".into(),
                        });
                    }
                }
                Err(reason) => {
                    ui.label(
                        RichText::new(reason)
                            .small()
                            .color(Color32::from_rgb(248, 113, 113)),
                    );
                }
            }

            ui.add_space(6.0);
            ui.strong("Jugar contra IA del servidor");
            ui.horizontal(|ui| {
                ui.label("Nivel:");
                ui.add(egui::Slider::new(&mut st.ai_level, 1..=8));
                if ui
                    .add_enabled(st.connected, egui::Button::new("Desafiar IA"))
                    .clicked()
                {
                    start_ai_req = Some(AiChallengeRequest {
                        server,
                        level: st.ai_level,
                        time_secs: st.ai_time_min * 60,
                        increment_secs: st.ai_inc_sec,
                        byoyomi_secs: st.ai_byo_sec,
                        color: "random".into(),
                    });
                }
            });

            ui.add_space(6.0);
            ui.strong("Desafiar usuario");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut st.challenge_target);
                if ui
                    .add_enabled(
                        st.connected && !st.challenge_target.trim().is_empty(),
                        egui::Button::new("Enviar"),
                    )
                    .clicked()
                {
                    challenge_user_name = Some(st.challenge_target.trim().to_owned());
                }
            });

            if !st.ongoing_games.is_empty() {
                ui.add_space(6.0);
                ui.strong("Partidas en curso");
                for g in &st.ongoing_games {
                    ui.horizontal(|ui| {
                        ui.label(format!("vs {} ({})", g.opponent, g.game_id));
                        if ui.button("Abrir").clicked() {
                            launch_game = Some(g.game_id.clone());
                        }
                    });
                }
            }

            if !st.incoming_challenges.is_empty() {
                ui.add_space(6.0);
                ui.strong("Desafíos entrantes");
                for ch in &st.incoming_challenges {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} ({})", ch.challenger, ch.time_control));
                        if ui.button("Aceptar").clicked() {
                            accept_ch = Some(ch.id.clone());
                        }
                        if ui.button("Rechazar").clicked() {
                            decline_ch = Some(ch.id.clone());
                        }
                    });
                }
            }
        });

        if open_auth {
            self.show_settings = true;
        }
        if let Some(gid) = launch_game {
            self.open_online_game(server, gid);
        }
        if cancel_seek {
            let st = self.server_state_mut(server);
            if let Some(c) = st.seek_cancel.take() {
                c.cancel();
            }
            st.seek_active = false;
        }
        if let Some(req) = start_seek_req {
            if let Some(tok) = self.server_state(server).token.clone() {
                let cancel = CancellationToken::new();
                let st = self.server_state_mut(server);
                st.seek_active = true;
                st.seek_cancel = Some(cancel.clone());
                let http = self.http.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let res = http.run_seek(&tok, &req, cancel).await;
                    let _ = tx.send(AppEvent::SeekFinished {
                        server,
                        error: res.err().map(|e| e.to_string()),
                    });
                });
            }
        }
        if let Some(req) = start_ai_req {
            if let Some(tok) = self.server_state(server).token.clone() {
                let http = self.http.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    match http.challenge_ai(&tok, &req).await {
                        Ok(gid) => {
                            let _ = tx.send(AppEvent::AccountStream {
                                server,
                                event: AccountStreamEvent::GameStart {
                                    game_id: gid,
                                    server,
                                },
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::Toast(format!("Error IA: {e}")));
                        }
                    }
                });
            }
        }
        if let Some(target) = challenge_user_name {
            if let Some(tok) = self.server_state(server).token.clone() {
                let st = self.server_state(server);
                let (rated, t, i, b) = (
                    st.seek_rated,
                    st.seek_time_min * 60,
                    st.seek_inc_sec,
                    st.seek_byo_sec,
                );
                let http = self.http.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    match http
                        .challenge_user(server, &tok, &target, rated, t, i, b)
                        .await
                    {
                        Ok(()) => {
                            let _ = tx.send(AppEvent::Toast(format!(
                                "Desafío enviado a {target} en {}",
                                server.display_name()
                            )));
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::Toast(format!("Error desafío: {e}")));
                        }
                    }
                });
            }
        }
        if let Some(cid) = accept_ch {
            if let Some(tok) = self.server_state(server).token.clone() {
                let http = self.http.clone();
                self.rt.spawn(async move {
                    let _ = http.accept_challenge(server, &tok, &cid).await;
                });
            }
        }
        if let Some(cid) = decline_ch {
            if let Some(tok) = self.server_state(server).token.clone() {
                let http = self.http.clone();
                self.rt.spawn(async move {
                    let _ = http.decline_challenge(server, &tok, &cid).await;
                });
            }
        }
    }

    fn draw_game_pane(&mut self, ui: &mut Ui, session_id: u64) {
        let mut submitted_mv: Option<String> = None;
        let mut do_engine_hint = false;
        let mut do_copy_text: Option<String> = None;
        let mut send_chat_msg: Option<(ServerKind, String, String)> = None;
        let mut action_cmd: Option<(ServerKind, String, &'static str)> = None;
        let now_ms = epoch_millis_now();

        let Some(sess) = self.sessions.get_mut(&session_id) else {
            ui.label("Sesión cerrada.");
            return;
        };

        let is_online = matches!(sess.origin, SessionOrigin::Online { .. });
        let is_tv = matches!(sess.origin, SessionOrigin::LiveTv { .. });
        let interactive = !is_tv
            && !sess.status.is_finished()
            && match &sess.origin {
                SessionOrigin::Online { my_side, .. } => {
                    my_side.is_some_and(|s| s == sess.board.turn())
                }
                SessionOrigin::LocalEngine { human_side, .. } => {
                    sess.board.turn() == *human_side && !sess.engine_busy
                }
                SessionOrigin::LocalHotseat => true,
                SessionOrigin::LiveTv { .. } => false,
            };

        let chess_style = self.prefs.chess_style;
        let shogi_style = self.prefs.shogi_style;
        let show_guide = self.prefs.show_shogi_move_guide;

        ui.horizontal_top(|ui| {
            // Left: interactive board
            ui.allocate_ui(
                egui::vec2(
                    (ui.available_width() - 290.0).max(320.0),
                    ui.available_height(),
                ),
                |ui| match &mut sess.board {
                    BoardState::Chess {
                        match_state,
                        selected,
                        pending_promotion,
                        arrows,
                        arrow_drag_start,
                    } => {
                        let out = draw_chess_board(
                            ui,
                            &mut self.svg_cache,
                            ChessBoardInput {
                                state: match_state,
                                view_ply: sess.view_ply,
                                orientation: sess.orientation,
                                style: chess_style,
                                interactive,
                                selected,
                                pending_promotion,
                                arrows,
                                arrow_drag_start,
                            },
                        );
                        submitted_mv = out.submitted_uci;
                    }
                    BoardState::Shogi {
                        match_state,
                        selected,
                        pending_promotion,
                    } => {
                        let out = draw_shogi_board(
                            ui,
                            &mut self.svg_cache,
                            ShogiBoardInput {
                                state: match_state,
                                view_ply: sess.view_ply,
                                orientation: sess.orientation,
                                style: shogi_style,
                                show_move_guide: show_guide,
                                interactive,
                                selected,
                                pending_promotion,
                            },
                        );
                        submitted_mv = out.submitted_usi;
                    }
                },
            );

            ui.separator();

            // Right sidebar: clocks, controls, moves, export, chat
            ui.vertical(|ui| {
                ui.set_width(270.0);
                let top_side = sess.orientation.opposite();
                let bot_side = sess.orientation;
                draw_player_clock_card(ui, sess, top_side, now_ms);
                ui.add_space(4.0);
                ui.label(RichText::new(&sess.status_banner).small().italics());
                if let Some(ref eval) = sess.engine_eval {
                    ui.label(RichText::new(format!("Eval motor: {eval}")).strong());
                }
                ui.add_space(4.0);
                draw_player_clock_card(ui, sess, bot_side, now_ms);

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Girar").clicked() {
                        sess.orientation = sess.orientation.opposite();
                    }
                    if ui.button("|<").clicked() {
                        sess.view_ply = 0;
                    }
                    if ui.button("<").clicked() {
                        sess.view_ply = sess.view_ply.saturating_sub(1);
                    }
                    if ui.button(">").clicked() {
                        sess.view_ply = (sess.view_ply + 1).min(sess.board.ply_count());
                    }
                    if ui.button(">|").clicked() {
                        sess.view_ply = sess.board.ply_count();
                    }
                    if !is_online && ui.button("Motor local").clicked() {
                        do_engine_hint = true;
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copiar FEN/SFEN").clicked() {
                        let txt = match &sess.board {
                            BoardState::Chess { match_state, .. } => {
                                match_state.fen_at(sess.view_ply)
                            }
                            BoardState::Shogi { match_state, .. } => {
                                match_state.sfen_at(sess.view_ply)
                            }
                        };
                        do_copy_text = Some(txt);
                    }
                    if ui.button("Copiar PGN/KIF").clicked() {
                        let txt = match &sess.board {
                            BoardState::Chess { match_state, .. } => match_state.to_pgn(
                                &sess.first_player.name,
                                &sess.second_player.name,
                                &sess.title,
                            ),
                            BoardState::Shogi { match_state, .. } => match_state
                                .to_kif(&sess.first_player.name, &sess.second_player.name),
                        };
                        do_copy_text = Some(txt);
                    }
                });

                if let SessionOrigin::Online {
                    server, game_id, ..
                } = &sess.origin
                {
                    ui.horizontal(|ui| {
                        if ui.button("Abortar").clicked() {
                            action_cmd = Some((*server, game_id.clone(), "abort"));
                        }
                        if ui.button("Tablas").clicked() {
                            action_cmd = Some((*server, game_id.clone(), "draw/yes"));
                        }
                        if ui.button("Rendirse").clicked() {
                            action_cmd = Some((*server, game_id.clone(), "resign"));
                        }
                    });
                }

                ui.separator();
                ui.strong("Historial de jugadas");
                egui::ScrollArea::vertical()
                    .id_salt(format!("moves_{session_id}"))
                    .max_height(180.0)
                    .show(ui, |ui| {
                        let labels: Vec<String> = match &sess.board {
                            BoardState::Chess { match_state, .. } => match_state.san_moves.clone(),
                            BoardState::Shogi { match_state, .. } => match_state.usi_moves.clone(),
                        };
                        for (idx, mv_lbl) in labels.iter().enumerate() {
                            let is_cur = sess.view_ply == idx + 1;
                            if ui
                                .selectable_label(is_cur, format!("{}. {}", idx + 1, mv_lbl))
                                .clicked()
                            {
                                sess.view_ply = idx + 1;
                            }
                        }
                    });

                if let SessionOrigin::Online {
                    server, game_id, ..
                } = &sess.origin
                {
                    ui.separator();
                    ui.strong("Chat");
                    egui::ScrollArea::vertical()
                        .id_salt(format!("chat_{session_id}"))
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for m in &sess.chat {
                                ui.label(format!("{}: {}", m.username, m.text));
                            }
                        });
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut sess.chat_draft);
                        if ui.button("Enviar").clicked() && !sess.chat_draft.trim().is_empty() {
                            send_chat_msg =
                                Some((*server, game_id.clone(), sess.chat_draft.trim().to_owned()));
                            sess.chat_draft.clear();
                        }
                    });
                }
            });
        });

        if let Some(txt) = do_copy_text {
            ui.ctx().copy_text(txt);
            self.toast("Copiado al portapapeles.");
        }
        if let Some(mv) = submitted_mv {
            self.apply_local_or_send_move(session_id, mv);
        }
        if do_engine_hint {
            self.request_engine_move(session_id);
        }
        if let Some((server, game_id, text)) = send_chat_msg {
            if let Some(tok) = self.server_state(server).token.clone() {
                let http = self.http.clone();
                self.rt.spawn(async move {
                    let _ = http.send_chat(server, &tok, &game_id, &text).await;
                });
            }
        }
        if let Some((server, game_id, action)) = action_cmd {
            if let Some(tok) = self.server_state(server).token.clone() {
                let http = self.http.clone();
                self.rt.spawn(async move {
                    let _ = http.game_action(server, &tok, &game_id, action).await;
                });
            }
        }
    }

    fn draw_puzzles_pane(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Puzzles Offline & Diarios");
            if ui.button("Cargar Diario Lichess").clicked() {
                let http = self.http.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let _ = tx.send(AppEvent::DailyPuzzle {
                        result: http
                            .get_daily_puzzle(ServerKind::Lichess)
                            .await
                            .map_err(|e| e.to_string()),
                    });
                });
            }
            if ui.button("Cargar Diario Lishogi").clicked() {
                let http = self.http.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let _ = tx.send(AppEvent::DailyPuzzle {
                        result: http
                            .get_daily_puzzle(ServerKind::Lishogi)
                            .await
                            .map_err(|e| e.to_string()),
                    });
                });
            }
        });
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (i, p) in self.puzzles.list.iter().enumerate() {
                if ui
                    .selectable_label(i == self.puzzles.active_idx, &p.title)
                    .clicked()
                {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.load_puzzle_at(i);
        }
        ui.label(RichText::new(&self.puzzles.feedback).strong());

        let expected = self
            .puzzles
            .list
            .get(self.puzzles.active_idx)
            .and_then(|p| p.solution_moves.get(self.puzzles.step_idx))
            .cloned();

        let mut attempt: Option<String> = None;
        if let Some(ref mut board) = self.puzzles.board {
            match board {
                BoardState::Chess {
                    match_state,
                    selected,
                    pending_promotion,
                    arrows,
                    arrow_drag_start,
                } => {
                    attempt = draw_chess_board(
                        ui,
                        &mut self.svg_cache,
                        ChessBoardInput {
                            state: match_state,
                            view_ply: match_state.ply_count(),
                            orientation: PlayerSide::First,
                            style: self.prefs.chess_style,
                            interactive: true,
                            selected,
                            pending_promotion,
                            arrows,
                            arrow_drag_start,
                        },
                    )
                    .submitted_uci;
                }
                BoardState::Shogi {
                    match_state,
                    selected,
                    pending_promotion,
                } => {
                    attempt = draw_shogi_board(
                        ui,
                        &mut self.svg_cache,
                        ShogiBoardInput {
                            state: match_state,
                            view_ply: match_state.ply_count(),
                            orientation: PlayerSide::First,
                            style: self.prefs.shogi_style,
                            show_move_guide: self.prefs.show_shogi_move_guide,
                            interactive: true,
                            selected,
                            pending_promotion,
                        },
                    )
                    .submitted_usi;
                }
            }
        }
        if let Some(mv) = attempt {
            if expected.as_deref() == Some(mv.as_str()) {
                if let Some(ref mut b) = self.puzzles.board {
                    let _ = apply_move_to_board(b, &mv);
                }
                self.puzzles.step_idx += 1;
                self.puzzles.feedback = format!("¡Correcto! Jugaste {mv} ✓");
                self.audio.play(SoundCue::Notify, self.prefs.muted);
            } else {
                self.puzzles.feedback = format!(
                    "Incorrecto ({mv}). Pista: empieza con {}",
                    expected
                        .unwrap_or_default()
                        .chars()
                        .take(2)
                        .collect::<String>()
                );
            }
        }
    }

    fn draw_settings_modal(&mut self, ctx: &egui::Context) {
        let mut open = self.show_settings;
        let mut action_verify: Option<(ServerKind, String)> = None;
        let mut action_oauth: Option<ServerKind> = None;
        let mut action_logout: Option<ServerKind> = None;

        egui::Window::new("Cuentas (Lichess & Lishogi) y Motores Locales")
            .open(&mut open)
            .resizable(true)
            .default_width(640.0)
            .show(ctx, |ui| {
                for server in [ServerKind::Lichess, ServerKind::Lishogi] {
                    ui.group(|ui| {
                        let st = self.server_state_mut(server);
                        ui.heading(server.display_name());
                        ui.label(format!("Estado: {}", st.status_msg));
                        ui.horizontal(|ui| {
                            if ui.button("Conectar con OAuth2 PKCE").clicked() {
                                action_oauth = Some(server);
                            }
                            ui.hyperlink_to("Crear Token PAT", server.token_create_url());
                            if st.connected && ui.button("Cerrar sesión").clicked() {
                                action_logout = Some(server);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Personal Access Token:");
                            ui.add(
                                egui::TextEdit::singleline(&mut st.token_draft)
                                    .password(true)
                                    .desired_width(260.0),
                            );
                            if ui.button("Guardar y conectar").clicked() {
                                action_verify = Some((server, st.token_draft.clone()));
                                st.token_draft.clear();
                            }
                        });
                    });
                    ui.add_space(6.0);
                }

                ui.separator();
                ui.heading("Motores Locales UCI / USI");
                for eng in &self.engines {
                    ui.label(format!(
                        "• {} ({:?}) — {}",
                        eng.name, eng.protocol, eng.path
                    ));
                }
                ui.horizontal(|ui| {
                    ui.label("Nombre:");
                    ui.text_edit_singleline(&mut self.new_engine_name);
                    egui::ComboBox::from_id_salt("new_eng_proto")
                        .selected_text(format!("{:?}", self.new_engine_proto))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.new_engine_proto,
                                EngineProtocol::Uci,
                                "UCI",
                            );
                            ui.selectable_value(
                                &mut self.new_engine_proto,
                                EngineProtocol::Usi,
                                "USI",
                            );
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Ruta binario:");
                    ui.text_edit_singleline(&mut self.new_engine_path);
                    if ui.button("Agregar").clicked() && !self.new_engine_path.trim().is_empty() {
                        let eng = EngineProfile {
                            id: None,
                            name: if self.new_engine_name.trim().is_empty() {
                                self.new_engine_path.trim().to_owned()
                            } else {
                                self.new_engine_name.trim().to_owned()
                            },
                            protocol: self.new_engine_proto,
                            path: self.new_engine_path.trim().to_owned(),
                        };
                        if let Some(ref db) = self.db {
                            let _ = db.upsert_engine(&eng);
                        }
                        self.engines.push(eng);
                        self.new_engine_name.clear();
                        self.new_engine_path.clear();
                    }
                });
            });

        self.show_settings = open;
        if let Some((sv, tok)) = action_verify {
            self.verify_and_connect_token(sv, tok, true);
        }
        if let Some(sv) = action_oauth {
            self.start_oauth_pkce(sv);
        }
        if let Some(sv) = action_logout {
            self.logout_server(sv);
        }
    }

    fn draw_history_modal(&mut self, ctx: &egui::Context) {
        let mut open = self.show_history_modal;
        let games = self
            .db
            .as_ref()
            .and_then(|d| d.list_saved_games(50).ok())
            .unwrap_or_default();
        egui::Window::new("Historial Local (SQLite · PGN / KIF)")
            .open(&mut open)
            .default_width(560.0)
            .show(ctx, |ui| {
                if games.is_empty() {
                    ui.label("Todavía no hay partidas guardadas en SQLite.");
                }
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        for g in &games {
                            ui.group(|ui| {
                                ui.label(format!(
                                    "[{}] {} — {} vs {}",
                                    g.game.label(),
                                    g.source,
                                    g.first_player,
                                    g.second_player
                                ));
                                ui.label(RichText::new(&g.created_at).small());
                                if ui.button("Copiar PGN / KIF").clicked() {
                                    ui.ctx().copy_text(g.notation_export.clone());
                                }
                            });
                        }
                    });
            });
        self.show_history_modal = open;
    }
}

fn draw_player_clock_card(ui: &mut Ui, sess: &GameSession, side: PlayerSide, now_ms: u64) {
    let player = match side {
        PlayerSide::First => &sess.first_player,
        PlayerSide::Second => &sess.second_player,
    };
    let (rem_ms, in_byo) = sess.clock.live_remaining(side, now_ms);
    let is_turn = sess.clock.active_side == Some(side) && !sess.status.is_finished();
    let clock_str =
        if sess.clock.first_ms == 0 && sess.clock.second_ms == 0 && sess.clock.byoyomi_ms == 0 {
            "--:--".to_owned()
        } else {
            ClockSnapshot::format_time(rem_ms, in_byo)
        };
    let bg = if is_turn {
        if in_byo {
            Color32::from_rgb(153, 27, 27)
        } else {
            Color32::from_rgb(30, 64, 175)
        }
    } else {
        Color32::from_rgb(39, 44, 54)
    };
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(side.label(sess.board.game_kind()))
                            .small()
                            .color(Color32::from_rgb(203, 213, 225)),
                    );
                    let r = player.rating.map(|n| format!(" ({n})")).unwrap_or_default();
                    ui.label(
                        RichText::new(format!("{}{r}", player.name))
                            .strong()
                            .color(Color32::WHITE),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(clock_str)
                            .monospace()
                            .size(20.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                });
            });
        });
}

fn install_cjk_fallback_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        "/home/sanodesu/.local/share/fonts/NotoSansCJK/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "noto_cjk".to_owned(),
                egui::FontData::from_owned(bytes).into(),
            );
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                fam.push("noto_cjk".to_owned());
            }
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                fam.push("noto_cjk".to_owned());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}
