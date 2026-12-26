use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};

use chrono::Utc;
use egui::{CornerRadius, Key, RichText, Stroke, Ui, Vec2};
use kiban_chess::{ChessMatchState, ChessOutcome, ChessSquare};
use kiban_engine::{discover_local_engines, LocalEngineSession};
use kiban_protocol::client::epoch_millis_now;
use kiban_protocol::{
    run_pkce_oauth_flow, AccountStreamEvent, KibanHttpClient, NormalizedGameStreamEvent,
    TvStreamEvent,
};
use kiban_render::{
    apply_hyde_theme_to_egui, draw_chess_board, draw_shogi_board, icon_button, install_hyde_fonts,
    AnnotationBrush, BoardAnnotations, ChessBoardInput, HydePalette, HydeThemeWatcher,
    ShogiAnnotationAnchor, ShogiBoardInput, SvgAssetCache, UiIcon,
};
use kiban_shogi::{ShogiMatchState, ShogiOutcome, ShogiPieceKind, ShogiSquare};
use kiban_storage::{CredentialStore, Database, SavedGameRecord, UiPreferences};
use kiban_types::{
    AiChallengeRequest, ChessBoardSurface, ChessPieceStyle, ClockSnapshot, ColorChoice,
    EngineProfile, EngineProtocol, GameKind, GameStatus, PlayerInfo, PlayerSide, PuzzleRecord,
    QuickPoolPreset, SeekRequest, ServerKind, ShogiPieceStyle, SoundCue, ThemePreference,
};
use tokio::runtime::Runtime;
use tokio_util::sync::CancellationToken;

use crate::audio::AudioEngine;
use crate::state::{
    AppEvent, BoardState, GameSession, LastModeRecipe, PendingOnlineIntent, PuzzleState,
    ServerAccountState, SessionOrigin, WindowStage,
};
use crate::ui_components::{
    draw_game_switcher_pill, draw_matchmaking_radar, draw_player_clock_card, draw_quick_pool_card,
    draw_secondary_mode_card, draw_two_column_move_table,
};
use crate::LaunchOptions;

const AI_TIME_PRESETS: [(&str, u32, u32, u32); 4] = [
    ("3 + 0", 180, 0, 0),
    ("5 + 3", 300, 3, 0),
    ("10 + 0", 600, 0, 0),
    ("Sin reloj", 0, 0, 0),
];

pub struct KibanApp {
    rt: Runtime,
    http: KibanHttpClient,
    creds: CredentialStore,
    db: Option<Database>,
    prefs: UiPreferences,
    palette: HydePalette,
    theme_watcher: HydeThemeWatcher,
    audio: AudioEngine,
    svg_cache: SvgAssetCache,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,

    active_game: GameKind,
    stage: WindowStage,
    active_session: Option<GameSession>,
    pending_intent: Option<PendingOnlineIntent>,
    last_recipe: Option<LastModeRecipe>,
    show_ai_panel: bool,
    show_custom_panel: bool,

    lichess: ServerAccountState,
    lishogi: ServerAccountState,
    engines: Vec<EngineProfile>,
    new_engine_name: String,
    new_engine_path: String,
    new_engine_proto: EngineProtocol,

    next_session_id: u64,
    puzzles: PuzzleState,
    show_settings: bool,
    connect_prompt: Option<ServerKind>,
    show_history_modal: bool,
    toast_msg: Option<(String, u64)>,
}

impl KibanApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: LaunchOptions) -> Self {
        let rt = Runtime::new().expect("tokio runtime builds cleanly");
        let http = KibanHttpClient::new();
        let creds = CredentialStore::default();
        let db = Database::open_default().ok();
        let mut prefs = db
            .as_ref()
            .map(Database::load_preferences)
            .unwrap_or_default();
        if let Some(theme_ov) = launch.theme_override {
            prefs.theme = theme_ov;
        }
        let active_game = launch
            .initial_game
            .or(prefs.default_game)
            .unwrap_or(GameKind::Chess);

        let palette = HydePalette::from_preference(prefs.theme);
        let theme_watcher = HydeThemeWatcher::new(prefs.theme);
        install_hyde_fonts(&cc.egui_ctx);
        apply_hyde_theme_to_egui(&cc.egui_ctx, &palette);

        let mut svg_cache = SvgAssetCache::default();
        svg_cache.prewarm(&cc.egui_ctx, prefs.chess_style, prefs.shogi_style);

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

        let mut app = Self {
            rt,
            http,
            creds,
            db,
            prefs,
            palette,
            theme_watcher,
            audio,
            svg_cache,
            tx,
            rx,
            active_game,
            stage: WindowStage::ModeSelect,
            active_session: None,
            pending_intent: None,
            last_recipe: None,
            show_ai_panel: false,
            show_custom_panel: false,
            lichess: ServerAccountState::new_defaults(ServerKind::Lichess),
            lishogi: ServerAccountState::new_defaults(ServerKind::Lishogi),
            engines,
            new_engine_name: String::new(),
            new_engine_path: String::new(),
            new_engine_proto: EngineProtocol::Uci,
            next_session_id: 1,
            puzzles: PuzzleState {
                list: puzzle_list,
                active_idx: 0,
                board: None,
                orientation: PlayerSide::First,
                step_idx: 0,
                feedback: "Elegí un problema táctico para empezar.".into(),
            },
            show_settings: false,
            connect_prompt: None,
            show_history_modal: false,
            toast_msg: None,
        };
        app.load_puzzle_for_game(active_game);

        if launch.qa_demo_board {
            app.open_local_game(active_game, None);
            let demo_moves: &[&str] = match active_game {
                GameKind::Chess => &[
                    "e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "g8f6", "f3g5", "d7d5", "e4d5",
                ],
                GameKind::Shogi => &["7g7f", "3c3d", "8h2b+", "3a2b", "B*5e"],
            };
            if let Some(sess) = app.active_session.as_mut() {
                for &mv in demo_moves {
                    let _ = apply_move_to_board(&mut sess.board, mv);
                }
                sess.view_ply = sess.board.ply_count();
                sess.clock = ClockSnapshot {
                    first_ms: 582_000,
                    second_ms: 571_000,
                    byoyomi_ms: if active_game == GameKind::Shogi {
                        30_000
                    } else {
                        0
                    },
                    active_side: Some(sess.board.turn()),
                    captured_at_ms: epoch_millis_now(),
                    ..Default::default()
                };
                if launch.qa_demo_annotations {
                    match &mut sess.board {
                        BoardState::Chess { annotations, .. } => {
                            let d5 = ChessSquare::new(3, 4).unwrap();
                            let f7 = ChessSquare::new(5, 6).unwrap();
                            let g5 = ChessSquare::new(6, 4).unwrap();
                            let c4 = ChessSquare::new(2, 3).unwrap();
                            let d1 = ChessSquare::new(3, 0).unwrap();
                            let h5 = ChessSquare::new(7, 4).unwrap();
                            let c6 = ChessSquare::new(2, 5).unwrap();
                            annotations.toggle_square(d5, AnnotationBrush::Green);
                            annotations.toggle_square(f7, AnnotationBrush::Red);
                            annotations.toggle_arrow(g5, f7, AnnotationBrush::Red);
                            annotations.toggle_arrow(c4, f7, AnnotationBrush::Amber);
                            annotations.toggle_arrow(d1, h5, AnnotationBrush::Blue);
                            annotations.inspected = Some(c6);
                        }
                        BoardState::Shogi { annotations, .. } => {
                            let s5e = ShogiAnnotationAnchor::Board(ShogiSquare::new(5, 5).unwrap());
                            let s2b = ShogiAnnotationAnchor::Board(ShogiSquare::new(2, 2).unwrap());
                            let s7c = ShogiAnnotationAnchor::Board(ShogiSquare::new(7, 3).unwrap());
                            let s3f = ShogiAnnotationAnchor::Board(ShogiSquare::new(3, 6).unwrap());
                            let h_bishop = ShogiAnnotationAnchor::Hand(
                                PlayerSide::Second,
                                ShogiPieceKind::Bishop,
                            );
                            annotations.toggle_square(s5e, AnnotationBrush::Green);
                            annotations.toggle_square(s2b, AnnotationBrush::Red);
                            annotations.toggle_arrow(s5e, s7c, AnnotationBrush::Red);
                            annotations.toggle_arrow(h_bishop, s3f, AnnotationBrush::Blue);
                            annotations.inspected = Some(s2b);
                        }
                    }
                }
            }
        }

        for server in [ServerKind::Lichess, ServerKind::Lishogi] {
            if let Some(tok) = app.creds.load_token(server) {
                app.verify_and_connect_token(server, tok, false);
            }
        }

        app
    }

    fn active_server(&self) -> ServerKind {
        match self.active_game {
            GameKind::Chess => ServerKind::Lichess,
            GameKind::Shogi => ServerKind::Lishogi,
        }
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
        self.toast_msg = Some((msg.into(), epoch_millis_now() + 4_500));
    }

    fn save_prefs(&self) {
        if let Some(ref db) = self.db {
            let _ = db.save_preferences(&self.prefs);
        }
    }

    fn switch_game(&mut self, game: GameKind, ctx: &egui::Context) {
        if self.active_game == game {
            return;
        }
        self.active_game = game;
        self.prefs.default_game = Some(game);
        self.save_prefs();
        self.show_ai_panel = false;
        self.show_custom_panel = false;
        self.load_puzzle_for_game(game);
        let title = match game {
            GameKind::Chess => "Kiban · Ajedrez",
            GameKind::Shogi => "Kiban · Shogi",
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_owned()));
    }

    fn spawn_sibling_window(&mut self) {
        let target_flag = match self.active_game {
            GameKind::Chess => "--shogi",
            GameKind::Shogi => "--chess",
        };
        match std::env::current_exe() {
            Ok(exe) => {
                if let Err(e) = Command::new(exe).arg(target_flag).spawn() {
                    self.toast(format!("No se pudo abrir segunda ventana: {e}"));
                }
            }
            Err(e) => self.toast(format!("No se pudo localizar ejecutable: {e}")),
        }
    }

    fn cancel_active_seek(&mut self, server: ServerKind) {
        let st = self.server_state_mut(server);
        if let Some(c) = st.seek_cancel.take() {
            c.cancel();
        }
        st.seek_active = false;
        if matches!(self.stage, WindowStage::Matchmaking { .. }) {
            self.stage = WindowStage::ModeSelect;
        }
    }

    fn start_quick_seek(&mut self, preset: QuickPoolPreset) {
        let server = self.active_server();
        let (rated, color_choice) = {
            let st = self.server_state(server);
            (st.seek_rated, st.seek_color)
        };
        let req = SeekRequest {
            server,
            rated,
            time_minutes: preset.time_minutes,
            increment_secs: preset.increment_secs,
            byoyomi_secs: preset.byoyomi_secs,
            color: color_choice.api_color_str(server).to_owned(),
        };
        let subtitle = format!(
            "{} · {} · {}",
            preset.subtitle,
            if rated { "Puntuada" } else { "Amistosa" },
            color_choice.label(self.active_game)
        );
        self.execute_or_queue_seek(req, preset.clock_label.to_owned(), subtitle);
    }

    fn execute_or_queue_seek(&mut self, req: SeekRequest, preset_label: String, subtitle: String) {
        let server = req.server;
        let Some(token) = self.server_state(server).token.clone() else {
            self.pending_intent = Some(PendingOnlineIntent::QuickSeek {
                req,
                preset_label,
                subtitle,
            });
            self.connect_prompt = Some(server);
            return;
        };

        self.cancel_active_seek(server);
        let cancel = CancellationToken::new();
        {
            let st = self.server_state_mut(server);
            st.seek_active = true;
            st.seek_cancel = Some(cancel.clone());
        }
        self.last_recipe = Some(LastModeRecipe::QuickSeek {
            req: req.clone(),
            preset_label: preset_label.clone(),
            subtitle: subtitle.clone(),
        });
        self.stage = WindowStage::Matchmaking {
            server,
            preset_label,
            subtitle,
            started_at_ms: epoch_millis_now(),
        };

        let http = self.http.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = http.run_seek(&token, &req, cancel).await;
            let _ = tx.send(AppEvent::SeekFinished {
                server,
                error: res.err().map(|e| e.to_string()),
            });
        });
    }

    fn execute_or_queue_server_ai(&mut self, req: AiChallengeRequest) {
        let server = req.server;
        let Some(token) = self.server_state(server).token.clone() else {
            self.pending_intent = Some(PendingOnlineIntent::ServerAi(req));
            self.connect_prompt = Some(server);
            return;
        };
        self.last_recipe = Some(LastModeRecipe::ServerAi(req.clone()));
        self.toast(format!(
            "Iniciando partida contra IA en {}...",
            server.display_name()
        ));
        let http = self.http.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match http.challenge_ai(&token, &req).await {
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

    fn replay_last_recipe(&mut self) {
        let Some(recipe) = self.last_recipe.clone() else {
            self.stage = WindowStage::ModeSelect;
            return;
        };
        match recipe {
            LastModeRecipe::QuickSeek {
                req,
                preset_label,
                subtitle,
            } => {
                self.active_game = req.server.game_kind();
                self.execute_or_queue_seek(req, preset_label, subtitle);
            }
            LastModeRecipe::ServerAi(req) => {
                self.active_game = req.server.game_kind();
                self.execute_or_queue_server_ai(req);
            }
            LastModeRecipe::LocalEngine { game, engine } => {
                self.open_local_game(game, Some(engine));
            }
            LastModeRecipe::LocalHotseat { game } => {
                self.open_local_game(game, None);
            }
        }
    }

    fn verify_and_connect_token(&mut self, server: ServerKind, token: String, save: bool) {
        let trimmed = token.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let st = self.server_state_mut(server);
        st.status_msg = "Verificando conexión...".into();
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
        st.status_msg = "Abriendo navegador para autorizar...".into();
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

    fn open_local_game(&mut self, game: GameKind, engine: Option<EngineProfile>) {
        self.active_game = game;
        let id = self.next_session_id;
        self.next_session_id += 1;
        let board = new_board_state(game);
        let (title, origin, second_name) = match engine {
            Some(eng) => {
                self.last_recipe = Some(LastModeRecipe::LocalEngine {
                    game,
                    engine: eng.clone(),
                });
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
            None => {
                self.last_recipe = Some(LastModeRecipe::LocalHotseat { game });
                (
                    format!("{} · 2 jugadores", game.label()),
                    SessionOrigin::LocalHotseat,
                    "Jugador 2".to_owned(),
                )
            }
        };
        self.active_session = Some(GameSession {
            id,
            title,
            origin,
            board,
            optimistic_backup: None,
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
            status_banner: "Tu turno".into(),
            engine_eval: None,
            engine_busy: false,
            confirm_resign: false,
            confirm_leave_online: false,
            stream_cancel: None,
        });
        self.stage = WindowStage::Arena;
    }

    fn open_online_game(&mut self, server: ServerKind, game_id: String) {
        let Some(token) = self.server_state(server).token.clone() else {
            self.connect_prompt = Some(server);
            return;
        };
        self.active_game = server.game_kind();
        let id = self.next_session_id;
        self.next_session_id += 1;
        let cancel = CancellationToken::new();
        self.active_session = Some(GameSession {
            id,
            title: format!("{} · {}", server.display_name(), game_id),
            origin: SessionOrigin::Online {
                server,
                game_id: game_id.clone(),
                my_side: None,
            },
            board: new_board_state(server.game_kind()),
            optimistic_backup: None,
            view_ply: 0,
            orientation: PlayerSide::First,
            first_player: PlayerInfo {
                name: "Cargando...".into(),
                ..Default::default()
            },
            second_player: PlayerInfo {
                name: "Cargando...".into(),
                ..Default::default()
            },
            clock: ClockSnapshot::default(),
            status: GameStatus::Started,
            winner: None,
            first_draw_offer: false,
            second_draw_offer: false,
            chat: Vec::new(),
            chat_draft: String::new(),
            status_banner: "Conectando partida...".into(),
            engine_eval: None,
            engine_busy: false,
            confirm_resign: false,
            confirm_leave_online: false,
            stream_cancel: Some(cancel.clone()),
        });
        self.stage = WindowStage::Arena;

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
        self.active_game = server.game_kind();
        let id = self.next_session_id;
        self.next_session_id += 1;
        let cancel = CancellationToken::new();
        self.active_session = Some(GameSession {
            id,
            title: format!("En vivo · {}", server.display_name()),
            origin: SessionOrigin::LiveTv {
                server,
                game_id: String::new(),
            },
            board: new_board_state(server.game_kind()),
            optimistic_backup: None,
            view_ply: 0,
            orientation: PlayerSide::First,
            first_player: PlayerInfo {
                name: "Esperando partida...".into(),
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
            status_banner: "Partida destacada en vivo".into(),
            engine_eval: None,
            engine_busy: false,
            confirm_resign: false,
            confirm_leave_online: false,
            stream_cancel: Some(cancel.clone()),
        });
        self.stage = WindowStage::Arena;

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

    fn request_engine_move(&mut self) {
        let Some(sess) = self.active_session.as_mut() else {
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
            sess.status_banner = "No hay motor local configurado. Agregalo en Ajustes.".into();
            return;
        };
        let session_id = sess.id;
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

    fn apply_local_or_send_move(&mut self, mv_str: String) {
        let Some((session_id, origin)) = self
            .active_session
            .as_ref()
            .map(|s| (s.id, s.origin.clone()))
        else {
            return;
        };
        match origin {
            SessionOrigin::Online {
                server, game_id, ..
            } => {
                if let Some(tok) = self.server_state(server).token.clone() {
                    // Optimistic 0.0ms local move + instant RAM audio (rolls back on server error)
                    let mut immediate_cue = None;
                    if let Some(sess) = self.active_session.as_mut() {
                        sess.optimistic_backup = Some(sess.board.clone());
                        if let Ok(cue) = apply_move_to_board(&mut sess.board, &mv_str) {
                            sess.view_ply = sess.board.ply_count();
                            sess.clock.active_side = Some(sess.board.turn());
                            sess.clock.captured_at_ms = epoch_millis_now();
                            sess.status_banner = format!("Última: {mv_str}");
                            immediate_cue = Some(cue);
                        } else {
                            sess.optimistic_backup = None;
                        }
                    }
                    if let Some(cue) = immediate_cue {
                        self.audio.play(cue, self.prefs.muted);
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
                let mut finish_cue = None;
                let applied = self
                    .active_session
                    .as_mut()
                    .map(|s| apply_move_to_board(&mut s.board, &mv_str));
                if let Some(Ok(cue)) = applied {
                    let trigger_engine = if let Some(sess) = self.active_session.as_mut() {
                        sess.view_ply = sess.board.ply_count();
                        sess.status_banner = format!("Última: {mv_str}");
                        finish_cue = update_local_outcome(sess);
                        matches!(
                            sess.origin,
                            SessionOrigin::LocalEngine { human_side, .. }
                                if sess.board.turn() != human_side && sess.status == GameStatus::Started
                        )
                    } else {
                        false
                    };
                    self.audio.play(cue, self.prefs.muted);
                    if let Some(fc) = finish_cue {
                        self.audio.play(fc, self.prefs.muted);
                    }
                    self.save_active_session();
                    if trigger_engine {
                        self.request_engine_move();
                    }
                } else if let Some(Err(e)) = applied {
                    if let Some(sess) = self.active_session.as_mut() {
                        sess.status_banner = format!("Jugada inválida: {e}");
                    }
                }
            }
            SessionOrigin::LiveTv { .. } => {}
        }
    }

    fn save_active_session(&mut self) {
        let Some(sess) = self.active_session.as_ref() else {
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

    fn load_puzzle_for_game(&mut self, game: GameKind) {
        if let Some(idx) = self.puzzles.list.iter().position(|p| p.game == game) {
            self.load_puzzle_at(idx);
        } else if !self.puzzles.list.is_empty() {
            self.load_puzzle_at(0);
        }
    }

    fn load_puzzle_at(&mut self, idx: usize) {
        if let Some(p) = self.puzzles.list.get(idx) {
            self.puzzles.active_idx = idx;
            self.puzzles.step_idx = 0;
            self.puzzles.board = match p.game {
                GameKind::Chess => {
                    ChessMatchState::from_fen(&p.initial_pos)
                        .ok()
                        .map(|m| BoardState::Chess {
                            match_state: m,
                            selected: None,
                            premove: None,
                            pending_promotion: None,
                            annotations: BoardAnnotations::default(),
                        })
                }
                GameKind::Shogi => {
                    ShogiMatchState::from_sfen(&p.initial_pos)
                        .ok()
                        .map(|m| BoardState::Shogi {
                            match_state: m,
                            selected: None,
                            pending_promotion: None,
                            annotations: BoardAnnotations::default(),
                        })
                }
            };
            self.puzzles.orientation = self
                .puzzles
                .board
                .as_ref()
                .map(BoardState::turn)
                .unwrap_or(PlayerSide::First);
            self.puzzles.feedback = if self.puzzles.board.is_some() {
                format!("{} — tu turno", p.title)
            } else {
                format!("No se pudo cargar la posición de '{}'.", p.title)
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
                        if self.connect_prompt == Some(server) {
                            self.connect_prompt = None;
                        }
                        self.toast(format!("{} conectado: {name}", server.display_name()));

                        let should_run = match &self.pending_intent {
                            Some(PendingOnlineIntent::QuickSeek { req, .. }) => {
                                req.server == server
                            }
                            Some(PendingOnlineIntent::ServerAi(req)) => req.server == server,
                            None => false,
                        };
                        if should_run {
                            if let Some(intent) = self.pending_intent.take() {
                                match intent {
                                    PendingOnlineIntent::QuickSeek {
                                        req,
                                        preset_label,
                                        subtitle,
                                    } => {
                                        self.execute_or_queue_seek(req, preset_label, subtitle);
                                    }
                                    PendingOnlineIntent::ServerAi(req) => {
                                        self.execute_or_queue_server_ai(req);
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let st = self.server_state_mut(server);
                        st.connected = false;
                        st.status_msg = format!("Error: {e}");
                        self.toast(format!(
                            "No se pudo conectar {}: {e}",
                            server.display_name()
                        ));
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
                        if matches!(
                            self.stage,
                            WindowStage::Matchmaking { server: sv, .. } if sv == server
                        ) {
                            self.stage = WindowStage::ModeSelect;
                        }
                    }
                }
                AppEvent::GameStream { session_id, event } => {
                    self.handle_game_stream_event(session_id, event);
                }
                AppEvent::GameStreamClosed { session_id, error } => {
                    if let Some(sess) = self.active_session.as_mut() {
                        if sess.id == session_id {
                            if let Some(err) = error {
                                sess.status_banner = format!("Conexión cerrada: {err}");
                            }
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
                    let mut rolled_back = false;
                    if let Some(sess) = self.active_session.as_mut() {
                        if sess.id == session_id {
                            if let Some(err) = error {
                                if let Some(backup) = sess.optimistic_backup.take() {
                                    sess.board = backup;
                                    sess.view_ply = sess.board.ply_count();
                                    rolled_back = true;
                                }
                                sess.status_banner = format!("Jugada rechazada ({mv}): {err}");
                            }
                        }
                    }
                    if rolled_back {
                        self.audio.play(SoundCue::Notify, self.prefs.muted);
                        self.toast(format!("El servidor rechazó {mv}"));
                    }
                }
                AppEvent::EngineMove { session_id, result } => {
                    let mut cue_opt = None;
                    let mut finish_cue = None;
                    if let Some(sess) = self.active_session.as_mut() {
                        if sess.id == session_id {
                            sess.engine_busy = false;
                            match result {
                                Ok((mv, eval_opt)) => {
                                    sess.engine_eval = eval_opt;
                                    if matches!(sess.origin, SessionOrigin::LocalEngine { .. }) {
                                        if mv == "resign" {
                                            sess.status = GameStatus::Resign;
                                            sess.status_banner = "El motor se rindió".into();
                                            finish_cue = Some(match sess.board.game_kind() {
                                                GameKind::Chess => SoundCue::ChessVictory,
                                                GameKind::Shogi => SoundCue::ShogiVictory,
                                            });
                                        } else if let Ok(cue) =
                                            apply_move_to_board(&mut sess.board, &mv)
                                        {
                                            sess.view_ply = sess.board.ply_count();
                                            sess.status_banner = format!("Motor jugó: {mv}");
                                            cue_opt = Some(cue);
                                            finish_cue = update_local_outcome(sess);
                                        }
                                    } else {
                                        sess.status_banner = format!("Sugerencia: {mv}");
                                    }
                                }
                                Err(err) => {
                                    sess.status_banner = format!("Error motor: {err}");
                                }
                            }
                        }
                    }
                    if let Some(cue) = cue_opt {
                        self.audio.play(cue, self.prefs.muted);
                    }
                    if let Some(fc) = finish_cue {
                        self.audio.play(fc, self.prefs.muted);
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
        let online_server = self.active_session.as_ref().and_then(|s| {
            if s.id != session_id {
                return None;
            }
            match s.origin {
                SessionOrigin::Online { server, .. } => Some(server),
                _ => None,
            }
        });
        let my_user_id = online_server.and_then(|server| {
            self.server_state(server)
                .user
                .as_ref()
                .and_then(|u| u.id.clone())
        });
        let mut play_cue: Option<SoundCue> = None;
        let mut finish_cue: Option<SoundCue> = None;
        let mut finished = false;
        let mut trigger_premove: Option<String> = None;

        if let Some(sess) = self.active_session.as_mut() {
            if sess.id != session_id {
                return;
            }
            let was_finished = sess.status.is_finished();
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
                    sess.optimistic_backup = None;
                    rebuild_board_from_stream(
                        &mut sess.board,
                        &initial_pos,
                        &state.moves.join(" "),
                    );
                    sess.view_ply = sess.board.ply_count();
                    sess.status_banner = sess.status.display_es().to_owned();
                }
                NormalizedGameStreamEvent::GameState(state) => {
                    // Check if this stream event simply confirms our optimistic 0ms move
                    let matches_local = sess.board.moves() == state.moves.as_slice();
                    if matches_local {
                        sess.optimistic_backup = None;
                    } else {
                        let prev_ply = sess.board.ply_count();
                        let init = sess.board.initial_pos().to_owned();
                        sess.optimistic_backup = None;
                        rebuild_board_from_stream(&mut sess.board, &init, &state.moves.join(" "));
                        let new_ply = sess.board.ply_count();
                        if sess.view_ply == prev_ply {
                            sess.view_ply = new_ply;
                        }
                        if new_ply > prev_ply {
                            play_cue = Some(match &sess.board {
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
                            });
                            // Auto-fire queued Chess premove if it's now our turn
                            if let (
                                SessionOrigin::Online {
                                    my_side: Some(ms), ..
                                },
                                BoardState::Chess {
                                    match_state,
                                    premove,
                                    ..
                                },
                            ) = (&sess.origin, &mut sess.board)
                            {
                                if match_state.turn() == *ms && !state.status.is_finished() {
                                    if let Some((from, to)) = premove.take() {
                                        if let Ok(uci) =
                                            match_state.validate_move_uci(from, to, None)
                                        {
                                            trigger_premove = Some(uci);
                                        }
                                    }
                                }
                            }
                        }
                    }

                    sess.clock = state.clock;
                    sess.status = state.status;
                    sess.winner = state.winner;
                    sess.first_draw_offer = state.first_draw_offer;
                    sess.second_draw_offer = state.second_draw_offer;
                    sess.status_banner = sess.status.display_es().to_owned();
                    finished = sess.status.is_finished();
                    if finished && !was_finished {
                        let my_side = match sess.origin {
                            SessionOrigin::Online { my_side, .. } => my_side,
                            _ => None,
                        };
                        let won = my_side.is_some() && my_side == sess.winner;
                        finish_cue = Some(match (sess.board.game_kind(), won) {
                            (GameKind::Chess, true) => SoundCue::ChessVictory,
                            (GameKind::Chess, false) => SoundCue::ChessDefeat,
                            (GameKind::Shogi, true) => SoundCue::ShogiVictory,
                            (GameKind::Shogi, false) => SoundCue::ShogiDefeat,
                        });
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
                        "Rival desconectado ({}s)",
                        claim_win_in_seconds.unwrap_or(0)
                    );
                }
                _ => {}
            }
        }
        if let Some(cue) = play_cue {
            self.audio.play(cue, self.prefs.muted);
        }
        if let Some(fc) = finish_cue {
            self.audio.play(fc, self.prefs.muted);
        }
        if finished {
            self.save_active_session();
        }
        if let Some(pm) = trigger_premove {
            self.apply_local_or_send_move(pm);
        }
    }

    fn handle_tv_event(&mut self, session_id: u64, ev: TvStreamEvent) {
        let Some(sess) = self.active_session.as_mut() else {
            return;
        };
        if sess.id != session_id {
            return;
        }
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
                sess.status_banner = format!("{server_label} en vivo");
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
                    sess.status_banner = format!("En vivo · {lm}");
                }
            }
            TvStreamEvent::Heartbeat => {}
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || self.show_settings || self.connect_prompt.is_some() {
            return;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::N)) {
            self.spawn_sibling_window();
            return;
        }

        match &self.stage {
            WindowStage::ModeSelect => {
                if ctx.input(|i| i.key_pressed(Key::Tab)) {
                    self.switch_game(
                        match self.active_game {
                            GameKind::Chess => GameKind::Shogi,
                            GameKind::Shogi => GameKind::Chess,
                        },
                        ctx,
                    );
                }
                let keys = [
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                ];
                let pools = QuickPoolPreset::pools_for(self.active_game);
                for (idx, k) in keys.into_iter().enumerate() {
                    if ctx.input(|i| i.key_pressed(k)) {
                        self.start_quick_seek(pools[idx]);
                        break;
                    }
                }
            }
            WindowStage::Matchmaking { server, .. } => {
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    let sv = *server;
                    self.cancel_active_seek(sv);
                }
            }
            WindowStage::Arena => {
                if ctx.input(|i| i.key_pressed(Key::F)) {
                    if let Some(sess) = self.active_session.as_mut() {
                        sess.orientation = sess.orientation.opposite();
                    }
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                    if let Some(sess) = self.active_session.as_mut() {
                        sess.view_ply = sess.view_ply.saturating_sub(1);
                    }
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                    if let Some(sess) = self.active_session.as_mut() {
                        sess.view_ply = (sess.view_ply + 1).min(sess.board.ply_count());
                    }
                }
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    let back_home = if let Some(sess) = self.active_session.as_mut() {
                        let cleared = match &mut sess.board {
                            BoardState::Chess {
                                selected,
                                premove,
                                pending_promotion,
                                annotations,
                                ..
                            } => {
                                let had_ann = !annotations.is_empty();
                                annotations.clear();
                                pending_promotion.take().is_some()
                                    || selected.take().is_some()
                                    || premove.take().is_some()
                                    || had_ann
                            }
                            BoardState::Shogi {
                                selected,
                                pending_promotion,
                                annotations,
                                ..
                            } => {
                                let had_ann = !annotations.is_empty();
                                annotations.clear();
                                pending_promotion.take().is_some()
                                    || selected.take().is_some()
                                    || had_ann
                            }
                        };
                        !cleared
                            && (sess.status.is_finished()
                                || !matches!(sess.origin, SessionOrigin::Online { .. }))
                    } else {
                        true
                    };
                    if back_home {
                        self.stage = WindowStage::ModeSelect;
                    }
                }
            }
            WindowStage::Puzzles => {
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    let cleared = self.puzzles.board.as_mut().is_some_and(|b| {
                        let had = b.has_annotations();
                        b.clear_annotations();
                        had
                    });
                    if !cleared {
                        self.stage = WindowStage::ModeSelect;
                    }
                }
            }
        }
    }
}

impl eframe::App for KibanApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_events();

        if let Some(new_palette) = self.theme_watcher.poll_reload(self.prefs.theme) {
            self.palette = new_palette;
            apply_hyde_theme_to_egui(&ctx, &self.palette);
        }

        self.handle_shortcuts(&ctx);

        let wait_ms = if matches!(self.stage, WindowStage::Matchmaking { .. }) {
            33
        } else if matches!(self.stage, WindowStage::Arena) {
            200
        } else {
            500
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(wait_ms));

        self.draw_top_bar(ui, &ctx);

        let now = epoch_millis_now();
        if let Some((ref msg, until)) = self.toast_msg.clone() {
            if now < until {
                egui::Panel::bottom("kiban_toast")
                    .frame(
                        egui::Frame::NONE
                            .fill(self.palette.bg_surface)
                            .inner_margin(egui::Margin::symmetric(16, 6)),
                    )
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(13.0).color(self.palette.warning));
                    });
            } else {
                self.toast_msg = None;
            }
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_base)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ui, |ui| match self.stage.clone() {
                WindowStage::ModeSelect => self.draw_mode_select(ui, &ctx),
                WindowStage::Matchmaking {
                    server,
                    preset_label,
                    subtitle,
                    started_at_ms,
                } => {
                    let elapsed = now.saturating_sub(started_at_ms) / 1000;
                    ui.add_space((ui.available_height() * 0.14).max(16.0));
                    if draw_matchmaking_radar(
                        ui,
                        &mut self.svg_cache,
                        &self.palette,
                        self.prefs.chess_style,
                        self.prefs.shogi_style,
                        server.game_kind(),
                        &preset_label,
                        &subtitle,
                        elapsed,
                    ) {
                        self.cancel_active_seek(server);
                    }
                }
                WindowStage::Arena => self.draw_arena(ui),
                WindowStage::Puzzles => self.draw_puzzles(ui),
            });

        if let Some(sv) = self.connect_prompt {
            self.draw_quick_connect_modal(&ctx, sv);
        }
        if self.show_settings {
            self.draw_settings_modal(&ctx);
        }
        if self.show_history_modal {
            self.draw_history_modal(&ctx);
        }
    }
}

impl KibanApp {
    fn draw_top_bar(&mut self, ui: &mut Ui, _ctx: &egui::Context) {
        let p = self.palette.clone();
        egui::Panel::top("kiban_top_bar")
            .exact_size(48.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .inner_margin(egui::Margin::symmetric(14, 7)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if matches!(self.stage, WindowStage::ModeSelect) {
                        ui.label(
                            RichText::new("Kiban 棋盤")
                                .size(17.0)
                                .strong()
                                .color(p.fg_primary),
                        );
                        ui.add_space(6.0);
                        if ui.available_width() > 540.0 {
                            egui::Frame::NONE
                                .fill(p.bg_card)
                                .corner_radius(CornerRadius::same(p.corner_radius))
                                .inner_margin(egui::Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    let badge = if p.theme_name.starts_with("HyDE") {
                                        p.theme_name.clone()
                                    } else {
                                        format!("HyDE · {}", p.theme_name)
                                    };
                                    ui.label(RichText::new(badge).size(11.5).color(p.fg_muted));
                                });
                        }
                    } else {
                        if icon_button(
                            ui,
                            UiIcon::BackArrow,
                            Some("Modos"),
                            Vec2::new(88.0, 32.0),
                            p.fg_primary,
                        )
                        .clicked()
                        {
                            match self.stage.clone() {
                                WindowStage::Matchmaking { server, .. } => {
                                    self.cancel_active_seek(server);
                                }
                                WindowStage::Arena => {
                                    let needs_confirm =
                                        self.active_session.as_ref().is_some_and(|s| {
                                            matches!(s.origin, SessionOrigin::Online { .. })
                                                && !s.status.is_finished()
                                        });
                                    if needs_confirm {
                                        if let Some(sess) = self.active_session.as_mut() {
                                            if sess.confirm_leave_online {
                                                self.stage = WindowStage::ModeSelect;
                                                sess.confirm_leave_online = false;
                                            } else {
                                                sess.confirm_leave_online = true;
                                                self.toast("Volvé a tocar 'Modos' para salir (la partida sigue en el servidor).");
                                            }
                                        }
                                    } else {
                                        self.stage = WindowStage::ModeSelect;
                                    }
                                }
                                _ => self.stage = WindowStage::ModeSelect,
                            }
                        }
                        if let Some(ref sess) = self.active_session {
                            if matches!(self.stage, WindowStage::Arena) {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(&sess.title)
                                        .size(13.5)
                                        .strong()
                                        .color(p.fg_primary),
                                );
                            }
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            UiIcon::SettingsGear,
                            Some("Ajustes"),
                            Vec2::new(88.0, 32.0),
                            p.fg_primary,
                        )
                        .clicked()
                        {
                            self.show_settings = true;
                        }

                        if matches!(self.stage, WindowStage::ModeSelect) {
                            let sibling_lbl = match self.active_game {
                                GameKind::Chess => "Shogi",
                                GameKind::Shogi => "Ajedrez",
                            };
                            if icon_button(
                                ui,
                                UiIcon::PlusWindow,
                                Some(sibling_lbl),
                                Vec2::new(82.0, 32.0),
                                p.fg_primary,
                            )
                            .on_hover_text(
                                "Abrir segunda ventana nativa para mosaico en Hyprland (Ctrl+N)",
                            )
                            .clicked()
                            {
                                self.spawn_sibling_window();
                            }

                            let server = self.active_server();
                            let st = self.server_state(server);
                            let (dot, dot_col, label) = if st.connected {
                                let name =
                                    st.user.as_ref().map(|u| u.name.as_str()).unwrap_or("OK");
                                ("●", p.success, name.to_owned())
                            } else {
                                (
                                    "○",
                                    p.fg_muted,
                                    format!("Conectar {}", server.display_name()),
                                )
                            };
                            let text = RichText::new(format!("{dot} {label}"))
                                .size(12.5)
                                .color(if st.connected { p.fg_primary } else { dot_col });
                            if ui
                                .add(egui::Button::new(text).min_size(Vec2::new(108.0, 32.0)))
                                .clicked()
                            {
                                if st.connected {
                                    self.show_settings = true;
                                } else {
                                    self.connect_prompt = Some(server);
                                }
                            }
                        } else {
                            let sound_icon = if self.prefs.muted {
                                UiIcon::SoundMuted
                            } else {
                                UiIcon::SoundOn
                            };
                            if icon_button(
                                ui,
                                sound_icon,
                                None,
                                Vec2::new(36.0, 32.0),
                                p.fg_primary,
                            )
                            .on_hover_text("Silenciar / activar sonido")
                            .clicked()
                            {
                                self.prefs.muted = !self.prefs.muted;
                                self.save_prefs();
                            }
                            if self.active_game == GameKind::Shogi {
                                egui::ComboBox::from_id_salt("bar_shogi_style")
                                    .width(126.0)
                                    .selected_text(self.prefs.shogi_style.label())
                                    .show_ui(ui, |ui| {
                                        for st in ShogiPieceStyle::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.prefs.shogi_style,
                                                    st,
                                                    st.label(),
                                                )
                                                .changed()
                                            {
                                                self.save_prefs();
                                            }
                                        }
                                    });
                            } else {
                                egui::ComboBox::from_id_salt("bar_chess_surface")
                                    .width(114.0)
                                    .selected_text(self.prefs.chess_surface.label())
                                    .show_ui(ui, |ui| {
                                        for sf in ChessBoardSurface::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.prefs.chess_surface,
                                                    sf,
                                                    sf.label(),
                                                )
                                                .changed()
                                            {
                                                self.save_prefs();
                                            }
                                        }
                                    });
                                egui::ComboBox::from_id_salt("bar_chess_style")
                                    .width(92.0)
                                    .selected_text(self.prefs.chess_style.label())
                                    .show_ui(ui, |ui| {
                                        for st in ChessPieceStyle::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.prefs.chess_style,
                                                    st,
                                                    st.label(),
                                                )
                                                .changed()
                                            {
                                                self.save_prefs();
                                            }
                                        }
                                    });
                            }
                        }
                    });
                });
            });
    }

    fn draw_mode_select(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = self.palette.clone();
        let server = self.active_server();
        let game = self.active_game;
        let avail_w = ui.available_width();
        let content_w = (avail_w - 24.0).clamp(480.0, 900.0);

        let mut pick_preset: Option<QuickPoolPreset> = None;
        let mut resume_game: Option<String> = None;
        let mut accept_ch: Option<String> = None;
        let mut decline_ch: Option<String> = None;
        let mut open_ai_req: Option<AiChallengeRequest> = None;
        let mut open_local_engine: Option<EngineProfile> = None;
        let mut start_hotseat = false;
        let mut open_puzzles = false;
        let mut open_tv = false;
        let mut send_challenge: Option<String> = None;
        let mut launch_custom_seek: Option<SeekRequest> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(content_w);

                let (ongoing, incoming) = {
                    let st = self.server_state(server);
                    (st.ongoing_games.clone(), st.incoming_challenges.clone())
                };
                for g in &ongoing {
                    egui::Frame::NONE
                        .fill(p.bg_card)
                        .stroke(Stroke::new(1.5, p.border_active))
                        .corner_radius(CornerRadius::same(p.corner_radius + 1))
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Partida activa vs {}", g.opponent))
                                        .strong()
                                        .color(p.fg_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Volver al tablero")
                                                        .color(p.accent_fg),
                                                )
                                                .fill(p.accent_primary),
                                            )
                                            .clicked()
                                        {
                                            resume_game = Some(g.game_id.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
                for ch in &incoming {
                    egui::Frame::NONE
                        .fill(p.bg_card)
                        .stroke(Stroke::new(1.5, p.warning))
                        .corner_radius(CornerRadius::same(p.corner_radius + 1))
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Desafío de {} ({})",
                                        ch.challenger, ch.time_control
                                    ))
                                    .strong()
                                    .color(p.fg_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Rechazar").clicked() {
                                            decline_ch = Some(ch.id.clone());
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Aceptar").color(p.accent_fg),
                                                )
                                                .fill(p.accent_primary),
                                            )
                                            .clicked()
                                        {
                                            accept_ch = Some(ch.id.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }

                ui.add_space(10.0);
                if let Some(next_game) = draw_game_switcher_pill(
                    ui,
                    &mut self.svg_cache,
                    &p,
                    self.prefs.chess_style,
                    self.prefs.shogi_style,
                    game,
                    340.0_f32.min(content_w),
                    48.0,
                ) {
                    self.switch_game(next_game, ctx);
                }
                ui.add_space(18.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Emparejamiento rápido")
                            .size(21.0)
                            .strong()
                            .color(p.fg_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let st = self.server_state_mut(server);
                        egui::ComboBox::from_id_salt("color_pick")
                            .width(108.0)
                            .selected_text(st.seek_color.label(game))
                            .show_ui(ui, |ui| {
                                for c in ColorChoice::ALL {
                                    ui.selectable_value(&mut st.seek_color, c, c.label(game));
                                }
                            });
                        ui.checkbox(&mut st.seek_rated, "Puntuada");
                    });
                });
                ui.add_space(8.0);

                let cols = if content_w < 600.0 { 2 } else { 3 };
                let gap = 14.0;
                let card_w = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let card_h = if content_w < 600.0 { 92.0 } else { 108.0 };
                let rated = self.server_state(server).seek_rated;
                let pools = QuickPoolPreset::pools_for(game);
                for row_slice in pools.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (j, &preset) in row_slice.iter().enumerate() {
                            let idx = row_slice.as_ptr() as usize;
                            let base = pools.as_ptr() as usize;
                            let offset = (idx - base) / std::mem::size_of::<QuickPoolPreset>();
                            let shortcut = offset + j + 1;
                            if draw_quick_pool_card(
                                ui,
                                &p,
                                preset,
                                shortcut,
                                rated,
                                Vec2::new(card_w, card_h),
                            ) {
                                pick_preset = Some(preset);
                            }
                        }
                    });
                    ui.add_space(gap);
                }

                ui.add_space(8.0);

                let sec_cols = if content_w < 640.0 { 2 } else { 4 };
                let sec_gap = 12.0;
                let sec_w = (content_w - sec_gap * (sec_cols as f32 - 1.0)) / sec_cols as f32;
                let sec_items: [(UiIcon, &str, &str, bool); 4] = [
                    (
                        UiIcon::BotCpu,
                        "Contra la máquina",
                        "Niveles 1–8 o local",
                        self.show_ai_panel,
                    ),
                    (
                        UiIcon::LocalTwoPlayers,
                        "2 jugadores",
                        "Mismo escritorio",
                        false,
                    ),
                    (UiIcon::PuzzleStar, "Puzzles", "Táctica diaria", false),
                    (UiIcon::LiveTv, "En vivo", "Partidas destacadas", false),
                ];
                for (r_idx, chunk) in sec_items.chunks(sec_cols).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = sec_gap;
                        for (c_idx, &(icon, title, sub, active)) in chunk.iter().enumerate() {
                            let item_idx = r_idx * sec_cols + c_idx;
                            if draw_secondary_mode_card(
                                ui,
                                &p,
                                icon,
                                title,
                                sub,
                                active,
                                Vec2::new(sec_w, 74.0),
                            ) {
                                match item_idx {
                                    0 => self.show_ai_panel = !self.show_ai_panel,
                                    1 => start_hotseat = true,
                                    2 => open_puzzles = true,
                                    _ => open_tv = true,
                                }
                            }
                        }
                    });
                    ui.add_space(10.0);
                }

                if self.show_ai_panel {
                    let proto = match game {
                        GameKind::Chess => EngineProtocol::Uci,
                        GameKind::Shogi => EngineProtocol::Usi,
                    };
                    let matching_engines: Vec<EngineProfile> = self
                        .engines
                        .iter()
                        .filter(|e| e.protocol == proto)
                        .cloned()
                        .collect();

                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.2, p.border_active))
                        .corner_radius(CornerRadius::same(p.corner_radius + 1))
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(content_w - 32.0);
                            let st = self.server_state_mut(server);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Fuerza IA:").strong().color(p.fg_primary));
                                ui.add(egui::Slider::new(&mut st.ai_level, 1..=8));
                                ui.separator();
                                ui.label("Tiempo:");
                                for (idx, (lbl, _, _, _)) in AI_TIME_PRESETS.iter().enumerate() {
                                    ui.selectable_value(&mut st.ai_time_idx, idx, *lbl);
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                let (_, t_sec, inc_sec, byo_base) =
                                    AI_TIME_PRESETS[st.ai_time_idx.min(3)];
                                let byo_sec = if server == ServerKind::Lishogi && t_sec > 0 {
                                    byo_base.max(30)
                                } else {
                                    0
                                };
                                let online_lbl =
                                    format!("Jugar contra IA de {}", server.display_name());
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(online_lbl).color(p.accent_fg),
                                        )
                                        .fill(p.accent_primary)
                                        .min_size(Vec2::new(200.0, 36.0)),
                                    )
                                    .clicked()
                                {
                                    open_ai_req = Some(AiChallengeRequest {
                                        server,
                                        level: st.ai_level,
                                        time_secs: t_sec,
                                        increment_secs: inc_sec,
                                        byoyomi_secs: byo_sec,
                                        color: st.seek_color.api_color_str(server).to_owned(),
                                    });
                                }
                                for eng in matching_engines {
                                    if ui
                                        .add(
                                            egui::Button::new(format!("Motor local: {}", eng.name))
                                                .min_size(Vec2::new(150.0, 36.0)),
                                        )
                                        .clicked()
                                    {
                                        open_local_engine = Some(eng);
                                    }
                                }
                            });
                        });
                    ui.add_space(10.0);
                }

                let toggle_lbl = if self.show_custom_panel {
                    "▾  Ocultar reloj personalizado y desafío directo"
                } else {
                    "▸  Personalizar reloj o desafiar a un amigo"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(toggle_lbl).size(12.5).color(p.fg_muted))
                            .fill(p.bg_extreme)
                            .min_size(Vec2::new(content_w, 34.0)),
                    )
                    .clicked()
                {
                    self.show_custom_panel = !self.show_custom_panel;
                }
                if self.show_custom_panel {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(p.corner_radius))
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(content_w - 32.0);
                            let st = self.server_state_mut(server);
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Min:");
                                ui.add(egui::DragValue::new(&mut st.seek_time_min).range(1..=180));
                                ui.label("Inc (s):");
                                ui.add(egui::DragValue::new(&mut st.seek_inc_sec).range(0..=60));
                                if server == ServerKind::Lishogi {
                                    ui.label("Byoyomi (s):");
                                    ui.add(
                                        egui::DragValue::new(&mut st.seek_byo_sec).range(0..=120),
                                    );
                                }
                                match server.is_seek_clock_allowed(
                                    st.seek_time_min * 60,
                                    st.seek_inc_sec,
                                    st.seek_byo_sec,
                                    st.seek_rated,
                                ) {
                                    Ok(()) => {
                                        if ui.button("Emparejar con este reloj").clicked() {
                                            launch_custom_seek = Some(SeekRequest {
                                                server,
                                                rated: st.seek_rated,
                                                time_minutes: st.seek_time_min,
                                                increment_secs: st.seek_inc_sec,
                                                byoyomi_secs: st.seek_byo_sec,
                                                color: st
                                                    .seek_color
                                                    .api_color_str(server)
                                                    .to_owned(),
                                            });
                                        }
                                    }
                                    Err(msg) => {
                                        ui.label(RichText::new(msg).small().color(p.danger));
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Retar usuario:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut st.challenge_target)
                                        .desired_width(180.0),
                                );
                                if ui
                                    .add_enabled(
                                        !st.challenge_target.trim().is_empty(),
                                        egui::Button::new("Enviar desafío"),
                                    )
                                    .clicked()
                                {
                                    send_challenge = Some(st.challenge_target.trim().to_owned());
                                }
                            });
                        });
                }

                ui.add_space(12.0);
                ui.label(
                    RichText::new(
                        "Atajos: 1–6 emparejar · Tab cambiar juego · Ctrl+N segunda ventana",
                    )
                    .size(11.5)
                    .color(p.fg_muted),
                );
            });
        });

        if let Some(preset) = pick_preset {
            self.start_quick_seek(preset);
        }
        if let Some(req) = launch_custom_seek {
            let lbl = if req.byoyomi_secs > 0 {
                format!(
                    "{} + {} · {}s",
                    req.time_minutes, req.increment_secs, req.byoyomi_secs
                )
            } else {
                format!("{} + {}", req.time_minutes, req.increment_secs)
            };
            self.execute_or_queue_seek(req, lbl, "Reloj personalizado".into());
        }
        if let Some(req) = open_ai_req {
            self.execute_or_queue_server_ai(req);
        }
        if let Some(eng) = open_local_engine {
            self.open_local_game(game, Some(eng));
        }
        if start_hotseat {
            self.open_local_game(game, None);
        }
        if open_puzzles {
            self.load_puzzle_for_game(game);
            self.stage = WindowStage::Puzzles;
        }
        if open_tv {
            self.open_tv_feed(server);
        }
        if let Some(gid) = resume_game {
            self.open_online_game(server, gid);
        }
        if let Some(target) = send_challenge {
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
                            let _ = tx.send(AppEvent::Toast(format!("Desafío enviado a {target}")));
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::Toast(format!("Error desafío: {e}")));
                        }
                    }
                });
            } else {
                self.connect_prompt = Some(server);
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

    fn draw_arena(&mut self, ui: &mut Ui) {
        let p = self.palette.clone();
        let mut submitted_mv: Option<String> = None;
        let mut do_engine_hint = false;
        let mut do_copy_text: Option<String> = None;
        let mut send_chat_msg: Option<(ServerKind, String, String)> = None;
        let mut action_cmd: Option<(ServerKind, String, &'static str)> = None;
        let mut want_rematch = false;
        let mut want_modes = false;
        let now_ms = epoch_millis_now();
        let chess_style = self.prefs.chess_style;
        let chess_surface = self.prefs.chess_surface;
        let shogi_style = self.prefs.shogi_style;
        let show_guide = self.prefs.show_shogi_move_guide;

        let Some(sess) = self.active_session.as_mut() else {
            self.stage = WindowStage::ModeSelect;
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
        let allow_premove = is_online && !sess.status.is_finished() && !interactive;

        let compact = ui.available_width() < 760.0;
        if compact {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let top_side = sess.orientation.opposite();
                let bot_side = sess.orientation;
                draw_player_clock_card(
                    ui,
                    &mut self.svg_cache,
                    &p,
                    chess_style,
                    sess,
                    top_side,
                    now_ms,
                );
                ui.add_space(6.0);
                ui.allocate_ui(
                    Vec2::new(ui.available_width(), ui.available_width().min(480.0)),
                    |ui| {
                        submitted_mv = render_board_widget(
                            ui,
                            &mut self.svg_cache,
                            &p,
                            &mut sess.board,
                            sess.view_ply,
                            sess.orientation,
                            chess_style,
                            chess_surface,
                            shogi_style,
                            show_guide,
                            interactive,
                            allow_premove,
                        );
                    },
                );
                ui.add_space(6.0);
                draw_player_clock_card(
                    ui,
                    &mut self.svg_cache,
                    &p,
                    chess_style,
                    sess,
                    bot_side,
                    now_ms,
                );
                ui.add_space(8.0);
                draw_arena_controls(
                    ui,
                    &p,
                    sess,
                    is_online,
                    &mut do_engine_hint,
                    &mut do_copy_text,
                    &mut action_cmd,
                    &mut want_rematch,
                    &mut want_modes,
                    &mut send_chat_msg,
                    120.0,
                );
            });
        } else {
            let sidebar_w = 316.0;
            let board_w = (ui.available_width() - sidebar_w - 20.0).max(360.0);
            let full_h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.allocate_ui(Vec2::new(board_w, full_h), |ui| {
                    submitted_mv = render_board_widget(
                        ui,
                        &mut self.svg_cache,
                        &p,
                        &mut sess.board,
                        sess.view_ply,
                        sess.orientation,
                        chess_style,
                        chess_surface,
                        shogi_style,
                        show_guide,
                        interactive,
                        allow_premove,
                    );
                });

                ui.add_space(8.0);

                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .corner_radius(CornerRadius::same(p.corner_radius))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(sidebar_w - 24.0);
                            ui.set_min_height((full_h - 24.0).max(240.0));
                            let top_side = sess.orientation.opposite();
                            let bot_side = sess.orientation;

                            draw_player_clock_card(
                                ui,
                                &mut self.svg_cache,
                                &p,
                                chess_style,
                                sess,
                                top_side,
                                now_ms,
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(&sess.status_banner)
                                    .size(12.5)
                                    .color(p.fg_muted),
                            );
                            if let Some(ref eval) = sess.engine_eval {
                                ui.label(
                                    RichText::new(format!("Evaluación: {eval}"))
                                        .monospace()
                                        .strong()
                                        .color(p.border_active),
                                );
                            }
                            ui.add_space(6.0);

                            let moves_h = (full_h - if is_online { 440.0 } else { 330.0 })
                                .clamp(120.0, 340.0);
                            draw_two_column_move_table(ui, &p, sess, moves_h);
                            ui.add_space(8.0);

                            draw_player_clock_card(
                                ui,
                                &mut self.svg_cache,
                                &p,
                                chess_style,
                                sess,
                                bot_side,
                                now_ms,
                            );
                            ui.add_space(10.0);

                            draw_arena_controls(
                                ui,
                                &p,
                                sess,
                                is_online,
                                &mut do_engine_hint,
                                &mut do_copy_text,
                                &mut action_cmd,
                                &mut want_rematch,
                                &mut want_modes,
                                &mut send_chat_msg,
                                96.0,
                            );
                        });
                    });
            });
        }

        if let Some(txt) = do_copy_text {
            ui.ctx().copy_text(txt);
            self.toast("Copiado al portapapeles.");
        }
        if let Some(mv) = submitted_mv {
            self.apply_local_or_send_move(mv);
        }
        if do_engine_hint {
            self.request_engine_move();
        }
        if want_rematch {
            self.replay_last_recipe();
        }
        if want_modes {
            self.stage = WindowStage::ModeSelect;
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

    fn draw_puzzles(&mut self, ui: &mut Ui) {
        let p = self.palette.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Puzzles tácticos")
                    .size(20.0)
                    .strong()
                    .color(p.fg_primary),
            );
            if ui.button("Diario Lichess").clicked() {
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
            if ui.button("Diario Lishogi").clicked() {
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
            for (i, pz) in self.puzzles.list.iter().enumerate() {
                if ui
                    .selectable_label(i == self.puzzles.active_idx, &pz.title)
                    .clicked()
                {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.load_puzzle_at(i);
        }
        ui.label(
            RichText::new(&self.puzzles.feedback)
                .strong()
                .color(p.border_active),
        );
        ui.add_space(6.0);

        let solution = self
            .puzzles
            .list
            .get(self.puzzles.active_idx)
            .map(|pz| pz.solution_moves.clone())
            .unwrap_or_default();
        let expected = solution.get(self.puzzles.step_idx).cloned();

        let mut attempt: Option<String> = None;
        if let Some(ref mut board) = self.puzzles.board {
            attempt = render_board_widget(
                ui,
                &mut self.svg_cache,
                &p,
                board,
                board.ply_count(),
                self.puzzles.orientation,
                self.prefs.chess_style,
                self.prefs.chess_surface,
                self.prefs.shogi_style,
                self.prefs.show_shogi_move_guide,
                true,
                false,
            );
        }
        if let Some(mv) = attempt {
            if expected.as_deref() == Some(mv.as_str()) {
                let mut solved = false;
                if let Some(ref mut b) = self.puzzles.board {
                    let _ = apply_move_to_board(b, &mv);
                    self.puzzles.step_idx += 1;
                    // Auto-play forced opponent reply in multi-move puzzles
                    if self.puzzles.step_idx < solution.len() {
                        let reply = &solution[self.puzzles.step_idx];
                        if apply_move_to_board(b, reply).is_ok() {
                            self.puzzles.step_idx += 1;
                        }
                    }
                    solved = self.puzzles.step_idx >= solution.len();
                }
                if solved {
                    self.puzzles.feedback = "¡Puzzle resuelto! ✓".into();
                    let cue = match self.active_game {
                        GameKind::Chess => SoundCue::ChessVictory,
                        GameKind::Shogi => SoundCue::ShogiVictory,
                    };
                    self.audio.play(cue, self.prefs.muted);
                } else {
                    self.puzzles.feedback = format!("¡Bien! Jugaste {mv} — seguí buscando");
                    self.audio.play(SoundCue::Notify, self.prefs.muted);
                }
            } else {
                self.puzzles.feedback = format!(
                    "No es esa ({mv}). Pista: {}",
                    expected
                        .unwrap_or_default()
                        .chars()
                        .take(2)
                        .collect::<String>()
                );
            }
        }
    }

    fn draw_quick_connect_modal(&mut self, ctx: &egui::Context, server: ServerKind) {
        let p = self.palette.clone();
        let mut open = true;
        let mut action_oauth = false;
        let mut action_verify: Option<String> = None;

        egui::Window::new(format!("Conectar con {}", server.display_name()))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(440.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Conectá tu cuenta una sola vez para emparejarte automáticamente.",
                    )
                    .color(p.fg_muted),
                );
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "Autorizar con {} (1 clic)",
                                server.display_name()
                            ))
                            .size(14.5)
                            .color(p.accent_fg),
                        )
                        .fill(p.accent_primary)
                        .min_size(Vec2::new(ui.available_width(), 42.0)),
                    )
                    .clicked()
                {
                    action_oauth = true;
                }
                ui.add_space(10.0);
                ui.separator();
                ui.label(
                    RichText::new("O pegá tu token personal:")
                        .small()
                        .color(p.fg_muted),
                );
                let st = self.server_state_mut(server);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut st.token_draft)
                            .password(true)
                            .desired_width(250.0),
                    );
                    if ui.button("Conectar").clicked() && !st.token_draft.trim().is_empty() {
                        action_verify = Some(st.token_draft.clone());
                        st.token_draft.clear();
                    }
                });
                ui.hyperlink_to("Crear token en el navegador", server.token_create_url());
                if !st.status_msg.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&st.status_msg).small().color(p.warning));
                }
            });

        if !open {
            self.connect_prompt = None;
            self.pending_intent = None;
        }
        if action_oauth {
            self.start_oauth_pkce(server);
        }
        if let Some(tok) = action_verify {
            self.verify_and_connect_token(server, tok, true);
        }
    }

    fn draw_settings_modal(&mut self, ctx: &egui::Context) {
        let p = self.palette.clone();
        let mut open = self.show_settings;
        let mut action_verify: Option<(ServerKind, String)> = None;
        let mut action_oauth: Option<ServerKind> = None;
        let mut action_logout: Option<ServerKind> = None;

        egui::Window::new("Ajustes · HyDE, Cuentas y Motores")
            .open(&mut open)
            .resizable(true)
            .default_width(600.0)
            .show(ctx, |ui| {
                ui.heading("Apariencia e integración HyDE");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Tema:");
                    egui::ComboBox::from_id_salt("settings_theme")
                        .selected_text(self.prefs.theme.label())
                        .show_ui(ui, |ui| {
                            for th in ThemePreference::ALL {
                                if ui
                                    .selectable_value(&mut self.prefs.theme, th, th.label())
                                    .changed()
                                {
                                    self.palette = HydePalette::from_preference(self.prefs.theme);
                                    apply_hyde_theme_to_egui(ctx, &self.palette);
                                    self.save_prefs();
                                }
                            }
                        });
                    if ui
                        .checkbox(
                            &mut self.prefs.show_shogi_move_guide,
                            "Guía movimientos Shogi",
                        )
                        .changed()
                    {
                        self.save_prefs();
                    }
                    if ui
                        .checkbox(&mut self.prefs.muted, "Silenciar sonido")
                        .changed()
                    {
                        self.save_prefs();
                    }
                    if ui.button("Historial de partidas").clicked() {
                        self.show_history_modal = true;
                    }
                });
                ui.label(
                    RichText::new(format!("Activo: {}", p.theme_name))
                        .small()
                        .color(p.fg_muted),
                );
                ui.add_space(10.0);
                ui.separator();

                ui.heading("Cuentas online");
                for server in [ServerKind::Lichess, ServerKind::Lishogi] {
                    egui::Frame::NONE
                        .fill(p.bg_card)
                        .corner_radius(CornerRadius::same(p.corner_radius))
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            let st = self.server_state_mut(server);
                            ui.horizontal(|ui| {
                                ui.strong(server.display_name());
                                ui.label(
                                    RichText::new(if st.connected {
                                        st.status_msg.as_str()
                                    } else {
                                        "Sin conectar"
                                    })
                                    .small()
                                    .color(if st.connected { p.success } else { p.fg_muted }),
                                );
                            });
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Autorizar (OAuth)").clicked() {
                                    action_oauth = Some(server);
                                }
                                ui.hyperlink_to("Crear token", server.token_create_url());
                                if st.connected && ui.button("Desconectar").clicked() {
                                    action_logout = Some(server);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut st.token_draft)
                                        .password(true)
                                        .hint_text("Pegar token personal...")
                                        .desired_width(280.0),
                                );
                                if ui.button("Guardar").clicked()
                                    && !st.token_draft.trim().is_empty()
                                {
                                    action_verify = Some((server, st.token_draft.clone()));
                                    st.token_draft.clear();
                                }
                            });
                        });
                    ui.add_space(6.0);
                }

                ui.separator();
                ui.heading("Motores locales");
                for eng in &self.engines {
                    ui.label(format!(
                        "• {} ({:?}) — {}",
                        eng.name, eng.protocol, eng.path
                    ));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_engine_name)
                            .hint_text("Nombre")
                            .desired_width(120.0),
                    );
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
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_engine_path)
                            .hint_text("/ruta/al/motor")
                            .desired_width(240.0),
                    );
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
        egui::Window::new("Historial de partidas")
            .open(&mut open)
            .default_width(540.0)
            .show(ctx, |ui| {
                if games.is_empty() {
                    ui.label("Todavía no hay partidas guardadas.");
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

fn update_local_outcome(sess: &mut GameSession) -> Option<SoundCue> {
    match &sess.board {
        BoardState::Chess { match_state, .. } => match match_state.outcome() {
            ChessOutcome::InProgress => None,
            ChessOutcome::Checkmate(winner) => {
                sess.status = GameStatus::Mate;
                sess.winner = Some(winner);
                sess.status_banner =
                    format!("¡Jaque mate! Ganan {}", winner.label(GameKind::Chess));
                let human_won = match sess.origin {
                    SessionOrigin::LocalEngine { human_side, .. } => winner == human_side,
                    _ => true,
                };
                Some(if human_won {
                    SoundCue::ChessVictory
                } else {
                    SoundCue::ChessDefeat
                })
            }
            ChessOutcome::Stalemate => {
                sess.status = GameStatus::Stalemate;
                sess.status_banner = "Tablas por ahogado".into();
                Some(SoundCue::Notify)
            }
            ChessOutcome::InsufficientMaterial => {
                sess.status = GameStatus::Draw;
                sess.status_banner = "Tablas por material insuficiente".into();
                Some(SoundCue::Notify)
            }
        },
        BoardState::Shogi { match_state, .. } => match match_state.outcome() {
            ShogiOutcome::InProgress => None,
            ShogiOutcome::Checkmate(winner) => {
                sess.status = GameStatus::Mate;
                sess.winner = Some(winner);
                sess.status_banner = format!("¡Tsumi! Gana {}", winner.label(GameKind::Shogi));
                let human_won = match sess.origin {
                    SessionOrigin::LocalEngine { human_side, .. } => winner == human_side,
                    _ => true,
                };
                Some(if human_won {
                    SoundCue::ShogiVictory
                } else {
                    SoundCue::ShogiDefeat
                })
            }
            ShogiOutcome::Repetition => {
                sess.status = GameStatus::Draw;
                sess.status_banner = "Tablas por repetición (Sennichite)".into();
                Some(SoundCue::Notify)
            }
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn render_board_widget(
    ui: &mut Ui,
    cache: &mut SvgAssetCache,
    palette: &HydePalette,
    board: &mut BoardState,
    view_ply: usize,
    orientation: PlayerSide,
    chess_style: ChessPieceStyle,
    chess_surface: ChessBoardSurface,
    shogi_style: ShogiPieceStyle,
    show_guide: bool,
    interactive: bool,
    allow_premove: bool,
) -> Option<String> {
    match board {
        BoardState::Chess {
            match_state,
            selected,
            premove,
            pending_promotion,
            annotations,
        } => {
            draw_chess_board(
                ui,
                cache,
                ChessBoardInput {
                    state: match_state,
                    view_ply,
                    orientation,
                    style: chess_style,
                    surface: chess_surface,
                    palette,
                    interactive,
                    allow_premove,
                    selected,
                    premove,
                    pending_promotion,
                    annotations,
                },
            )
            .submitted_uci
        }
        BoardState::Shogi {
            match_state,
            selected,
            pending_promotion,
            annotations,
        } => {
            draw_shogi_board(
                ui,
                cache,
                ShogiBoardInput {
                    state: match_state,
                    view_ply,
                    orientation,
                    style: shogi_style,
                    palette,
                    show_move_guide: show_guide,
                    interactive,
                    selected,
                    pending_promotion,
                    annotations,
                },
            )
            .submitted_usi
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_arena_controls(
    ui: &mut Ui,
    p: &HydePalette,
    sess: &mut GameSession,
    is_online: bool,
    do_engine_hint: &mut bool,
    do_copy_text: &mut Option<String>,
    action_cmd: &mut Option<(ServerKind, String, &'static str)>,
    want_rematch: &mut bool,
    want_modes: &mut bool,
    send_chat_msg: &mut Option<(ServerKind, String, String)>,
    chat_height: f32,
) {
    // Crisp vector playback & flip bar (zero tofu!)
    ui.horizontal(|ui| {
        if icon_button(
            ui,
            UiIcon::FlipBoard,
            None,
            Vec2::new(36.0, 32.0),
            p.fg_primary,
        )
        .on_hover_text("Girar tablero (F)")
        .clicked()
        {
            sess.orientation = sess.orientation.opposite();
        }
        if icon_button(
            ui,
            UiIcon::FirstPly,
            None,
            Vec2::new(34.0, 32.0),
            p.fg_primary,
        )
        .clicked()
        {
            sess.view_ply = 0;
        }
        if icon_button(
            ui,
            UiIcon::PrevPly,
            None,
            Vec2::new(34.0, 32.0),
            p.fg_primary,
        )
        .clicked()
        {
            sess.view_ply = sess.view_ply.saturating_sub(1);
        }
        if icon_button(
            ui,
            UiIcon::NextPly,
            None,
            Vec2::new(34.0, 32.0),
            p.fg_primary,
        )
        .clicked()
        {
            sess.view_ply = (sess.view_ply + 1).min(sess.board.ply_count());
        }
        if icon_button(
            ui,
            UiIcon::LastPly,
            None,
            Vec2::new(34.0, 32.0),
            p.fg_primary,
        )
        .clicked()
        {
            sess.view_ply = sess.board.ply_count();
        }
        let clear_col = if sess.board.has_annotations() {
            p.warning
        } else {
            p.fg_muted
        };
        if icon_button(
            ui,
            UiIcon::ClearMarks,
            None,
            Vec2::new(34.0, 32.0),
            clear_col,
        )
        .on_hover_text(
            "Limpiar casillas y flechas (Esc)\nClic der: casilla / flecha · Shift: rojo · Alt: azul",
        )
        .clicked()
        {
            sess.board.clear_annotations();
        }
    });

    if sess.status.is_finished() {
        ui.add_space(6.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new("Nuevo emparejamiento")
                        .strong()
                        .color(p.accent_fg),
                )
                .fill(p.accent_primary)
                .min_size(Vec2::new(ui.available_width(), 38.0)),
            )
            .clicked()
        {
            *want_rematch = true;
        }
        if ui
            .add(egui::Button::new("Cambiar modo").min_size(Vec2::new(ui.available_width(), 34.0)))
            .clicked()
        {
            *want_modes = true;
        }
    } else if let SessionOrigin::Online {
        server, game_id, ..
    } = &sess.origin
    {
        ui.horizontal_wrapped(|ui| {
            if sess.board.ply_count() < 2 && ui.button("Abortar").clicked() {
                *action_cmd = Some((*server, game_id.clone(), "abort"));
            }
            if icon_button(
                ui,
                UiIcon::Handshake,
                Some("Tablas"),
                Vec2::new(82.0, 32.0),
                p.fg_primary,
            )
            .clicked()
            {
                *action_cmd = Some((*server, game_id.clone(), "draw/yes"));
            }
            let resign_col = if sess.confirm_resign {
                p.danger
            } else {
                p.fg_primary
            };
            let resign_lbl = if sess.confirm_resign {
                "¿Confirmar?"
            } else {
                "Rendirse"
            };
            if icon_button(
                ui,
                UiIcon::Flag,
                Some(resign_lbl),
                Vec2::new(92.0, 32.0),
                resign_col,
            )
            .clicked()
            {
                if sess.confirm_resign {
                    *action_cmd = Some((*server, game_id.clone(), "resign"));
                    sess.confirm_resign = false;
                } else {
                    sess.confirm_resign = true;
                }
            }
        });
    } else if !is_online {
        ui.horizontal_wrapped(|ui| {
            if icon_button(
                ui,
                UiIcon::SparkHint,
                Some("Pista"),
                Vec2::new(78.0, 32.0),
                p.fg_primary,
            )
            .clicked()
            {
                *do_engine_hint = true;
            }
            if icon_button(
                ui,
                UiIcon::Copy,
                Some("PGN/KIF"),
                Vec2::new(94.0, 32.0),
                p.fg_primary,
            )
            .clicked()
            {
                *do_copy_text = Some(match &sess.board {
                    BoardState::Chess { match_state, .. } => match_state.to_pgn(
                        &sess.first_player.name,
                        &sess.second_player.name,
                        &sess.title,
                    ),
                    BoardState::Shogi { match_state, .. } => {
                        match_state.to_kif(&sess.first_player.name, &sess.second_player.name)
                    }
                });
            }
        });
    }

    if let SessionOrigin::Online {
        server, game_id, ..
    } = &sess.origin
    {
        ui.add_space(6.0);
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(format!("chat_{}", sess.id))
            .max_height(chat_height)
            .show(ui, |ui| {
                for m in &sess.chat {
                    ui.label(
                        RichText::new(format!("{}: {}", m.username, m.text))
                            .size(12.0)
                            .color(p.fg_primary),
                    );
                }
            });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut sess.chat_draft)
                    .hint_text("Mensaje...")
                    .desired_width(ui.available_width() - 68.0),
            );
            if ui.button("Enviar").clicked() && !sess.chat_draft.trim().is_empty() {
                *send_chat_msg =
                    Some((*server, game_id.clone(), sess.chat_draft.trim().to_owned()));
                sess.chat_draft.clear();
            }
        });
    }
}

fn new_board_state(game: GameKind) -> BoardState {
    match game {
        GameKind::Chess => BoardState::Chess {
            match_state: ChessMatchState::new_startpos(),
            selected: None,
            premove: None,
            pending_promotion: None,
            annotations: BoardAnnotations::default(),
        },
        GameKind::Shogi => BoardState::Shogi {
            match_state: ShogiMatchState::new_startpos(),
            selected: None,
            pending_promotion: None,
            annotations: BoardAnnotations::default(),
        },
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
            ..
        } => {
            if let Ok(rebuilt) = ShogiMatchState::from_sfen_and_usi(initial_pos, moves_str) {
                *match_state = rebuilt;
                *selected = None;
                *pending_promotion = None;
            }
        }
    }
}
