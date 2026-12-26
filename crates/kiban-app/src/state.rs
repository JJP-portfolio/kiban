use kiban_chess::{ChessMatchState, ChessSquare};
use kiban_protocol::{AccountStreamEvent, NormalizedGameStreamEvent, OngoingGame, TvStreamEvent};
use kiban_render::{BoardAnnotations, ShogiAnnotationAnchor, ShogiSelection};
use kiban_shogi::{ShogiMatchState, ShogiSquare};
use kiban_types::{
    AiChallengeRequest, ChallengeSummary, ChatMessage, ClockSnapshot, ColorChoice, EngineProfile,
    GameKind, GameStatus, PlayerInfo, PlayerSide, PuzzleRecord, SeekRequest, ServerKind,
};
use tokio_util::sync::CancellationToken;

/// Single-window UI stage machine (`ModeSelect -> Matchmaking -> Arena | Puzzles`).
#[derive(Debug, Clone)]
pub enum WindowStage {
    ModeSelect,
    Matchmaking {
        server: ServerKind,
        preset_label: String,
        subtitle: String,
        started_at_ms: u64,
    },
    Arena,
    Puzzles,
}

/// Deferred online action automatically executed once authentication succeeds.
#[derive(Debug, Clone)]
pub enum PendingOnlineIntent {
    QuickSeek {
        req: SeekRequest,
        preset_label: String,
        subtitle: String,
    },
    ServerAi(AiChallengeRequest),
}

/// Recipe used to launch the latest match so players can re-queue in 1 click.
#[derive(Debug, Clone)]
pub enum LastModeRecipe {
    QuickSeek {
        req: SeekRequest,
        preset_label: String,
        subtitle: String,
    },
    ServerAi(AiChallengeRequest),
    LocalEngine {
        game: GameKind,
        engine: EngineProfile,
    },
    LocalHotseat {
        game: GameKind,
    },
}

/// Origin/mode of the active board session.
#[derive(Debug, Clone)]
pub enum SessionOrigin {
    LocalHotseat,
    LocalEngine {
        engine: EngineProfile,
        human_side: PlayerSide,
    },
    Online {
        server: ServerKind,
        game_id: String,
        my_side: Option<PlayerSide>,
    },
    LiveTv {
        server: ServerKind,
        game_id: String,
    },
}

/// Board variant state for the active session.
#[derive(Clone)]
pub enum BoardState {
    Chess {
        match_state: ChessMatchState,
        selected: Option<ChessSquare>,
        premove: Option<(ChessSquare, ChessSquare)>,
        pending_promotion: Option<(ChessSquare, ChessSquare)>,
        annotations: BoardAnnotations<ChessSquare>,
    },
    Shogi {
        match_state: ShogiMatchState,
        selected: Option<ShogiSelection>,
        pending_promotion: Option<(ShogiSquare, ShogiSquare)>,
        annotations: BoardAnnotations<ShogiAnnotationAnchor>,
    },
}

impl BoardState {
    pub fn game_kind(&self) -> GameKind {
        match self {
            BoardState::Chess { .. } => GameKind::Chess,
            BoardState::Shogi { .. } => GameKind::Shogi,
        }
    }

    pub fn ply_count(&self) -> usize {
        match self {
            BoardState::Chess { match_state, .. } => match_state.ply_count(),
            BoardState::Shogi { match_state, .. } => match_state.ply_count(),
        }
    }

    pub fn turn(&self) -> PlayerSide {
        match self {
            BoardState::Chess { match_state, .. } => match_state.turn(),
            BoardState::Shogi { match_state, .. } => match_state.turn(),
        }
    }

    pub fn initial_pos(&self) -> &str {
        match self {
            BoardState::Chess { match_state, .. } => &match_state.initial_fen,
            BoardState::Shogi { match_state, .. } => &match_state.initial_sfen,
        }
    }

    pub fn moves(&self) -> &[String] {
        match self {
            BoardState::Chess { match_state, .. } => &match_state.uci_moves,
            BoardState::Shogi { match_state, .. } => &match_state.usi_moves,
        }
    }

    pub fn has_annotations(&self) -> bool {
        match self {
            BoardState::Chess { annotations, .. } => !annotations.is_empty(),
            BoardState::Shogi { annotations, .. } => !annotations.is_empty(),
        }
    }

    pub fn clear_annotations(&mut self) {
        match self {
            BoardState::Chess { annotations, .. } => annotations.clear(),
            BoardState::Shogi { annotations, .. } => annotations.clear(),
        }
    }
}

/// Complete state of the active game displayed in `WindowStage::Arena`.
pub struct GameSession {
    pub id: u64,
    pub title: String,
    pub origin: SessionOrigin,
    pub board: BoardState,
    /// Rollback snapshot held during optimistic online move execution (0ms local feel).
    pub optimistic_backup: Option<BoardState>,
    pub view_ply: usize,
    pub orientation: PlayerSide,
    pub first_player: PlayerInfo,
    pub second_player: PlayerInfo,
    pub clock: ClockSnapshot,
    pub status: GameStatus,
    pub winner: Option<PlayerSide>,
    pub first_draw_offer: bool,
    pub second_draw_offer: bool,
    pub chat: Vec<ChatMessage>,
    pub chat_draft: String,
    pub status_banner: String,
    pub engine_eval: Option<String>,
    pub engine_busy: bool,
    pub confirm_resign: bool,
    pub confirm_leave_online: bool,
    pub stream_cancel: Option<CancellationToken>,
}

impl Drop for GameSession {
    fn drop(&mut self) {
        if let Some(cancel) = self.stream_cancel.take() {
            cancel.cancel();
        }
    }
}

/// Live connection state for one remote server (Lichess or Lishogi).
#[derive(Default)]
pub struct ServerAccountState {
    pub token: Option<String>,
    pub user: Option<PlayerInfo>,
    pub connected: bool,
    pub ongoing_games: Vec<OngoingGame>,
    pub incoming_challenges: Vec<ChallengeSummary>,
    pub status_msg: String,
    pub token_draft: String,
    pub challenge_target: String,
    pub seek_active: bool,
    pub seek_cancel: Option<CancellationToken>,
    pub event_cancel: Option<CancellationToken>,
    pub seek_time_min: u32,
    pub seek_inc_sec: u32,
    pub seek_byo_sec: u32,
    pub seek_rated: bool,
    pub seek_color: ColorChoice,
    pub ai_level: u8,
    pub ai_time_idx: usize,
}

impl ServerAccountState {
    pub fn new_defaults(server: ServerKind) -> Self {
        match server {
            ServerKind::Lichess => Self {
                seek_time_min: 10,
                seek_inc_sec: 0,
                seek_byo_sec: 0,
                seek_rated: false,
                seek_color: ColorChoice::Random,
                ai_level: 3,
                ai_time_idx: 2,
                ..Default::default()
            },
            ServerKind::Lishogi => Self {
                seek_time_min: 10,
                seek_inc_sec: 0,
                seek_byo_sec: 30,
                seek_rated: false,
                seek_color: ColorChoice::Random,
                ai_level: 3,
                ai_time_idx: 2,
                ..Default::default()
            },
        }
    }
}

/// Asynchronous messages pushed from Tokio tasks back into the `egui` UI loop.
#[allow(clippy::large_enum_variant)]
pub enum AppEvent {
    Toast(String),
    AuthResult {
        server: ServerKind,
        token: Option<String>,
        result: Result<PlayerInfo, String>,
    },
    OngoingGames {
        server: ServerKind,
        games: Vec<OngoingGame>,
    },
    AccountStream {
        server: ServerKind,
        event: AccountStreamEvent,
    },
    SeekFinished {
        server: ServerKind,
        error: Option<String>,
    },
    GameStream {
        session_id: u64,
        event: NormalizedGameStreamEvent,
    },
    GameStreamClosed {
        session_id: u64,
        error: Option<String>,
    },
    TvStream {
        session_id: u64,
        event: TvStreamEvent,
    },
    MoveResult {
        session_id: u64,
        mv: String,
        error: Option<String>,
    },
    EngineMove {
        session_id: u64,
        result: Result<(String, Option<String>), String>,
    },
    DailyPuzzle {
        result: Result<PuzzleRecord, String>,
    },
}

/// State of the interactive Puzzles view.
pub struct PuzzleState {
    pub list: Vec<PuzzleRecord>,
    pub active_idx: usize,
    pub board: Option<BoardState>,
    pub orientation: PlayerSide,
    pub step_idx: usize,
    pub feedback: String,
}
