use serde::{Deserialize, Serialize};

/// Supported online servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ServerKind {
    Lichess,
    Lishogi,
}

impl ServerKind {
    pub fn base_url(self) -> &'static str {
        match self {
            ServerKind::Lichess => "https://lichess.org",
            ServerKind::Lishogi => "https://lishogi.org",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ServerKind::Lichess => "Lichess",
            ServerKind::Lishogi => "Lishogi",
        }
    }

    pub fn game_kind(self) -> GameKind {
        match self {
            ServerKind::Lichess => GameKind::Chess,
            ServerKind::Lishogi => GameKind::Shogi,
        }
    }

    pub fn token_create_url(self) -> &'static str {
        match self {
            ServerKind::Lichess => "https://lichess.org/account/oauth/token/create?scopes[]=board:play&scopes[]=challenge:read&scopes[]=challenge:write&scopes[]=puzzle:read&description=Kiban+Desktop",
            ServerKind::Lishogi => "https://lishogi.org/account/oauth/token/create?scopes[]=board:play&scopes[]=challenge:read&scopes[]=challenge:write&scopes[]=puzzle:read&description=Kiban+Desktop",
        }
    }

    /// Validates Board API public lobby seek clocks before hitting the network.
    ///
    /// - Lichess: Rapid / Classical / Correspondence (estimated total >= 480s).
    /// - Lishogi (`modules/game/src/main/Game.scala`): Rated >= 15 min, Casual >= 5 min.
    pub fn is_seek_clock_allowed(
        self,
        initial_secs: u32,
        increment_secs: u32,
        byoyomi_secs: u32,
        rated: bool,
    ) -> Result<(), &'static str> {
        let estimated = initial_secs
            .saturating_add(increment_secs.saturating_mul(40))
            .saturating_add(byoyomi_secs.saturating_mul(20));

        match self {
            ServerKind::Lichess => {
                if estimated >= 480 {
                    Ok(())
                } else {
                    Err("Lichess Board API requiere Rapid, Classical o Correspondence (estimado >= 8 min) para Seeks públicos. Usá Desafío directo o IA para Blitz.")
                }
            }
            ServerKind::Lishogi => {
                let min_secs = if rated { 15 * 60 } else { 5 * 60 };
                if estimated >= min_secs {
                    Ok(())
                } else if rated {
                    Err("Lishogi Board API exige >= 15 min estimados para partidas Rated.")
                } else {
                    Err("Lishogi Board API exige >= 5 min estimados para partidas Casual.")
                }
            }
        }
    }
}

/// Core board game family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameKind {
    Chess,
    Shogi,
}

impl GameKind {
    pub fn label(self) -> &'static str {
        match self {
            GameKind::Chess => "Ajedrez",
            GameKind::Shogi => "Shogi",
        }
    }
}

/// Unified player side across Chess and Shogi.
///
/// - Chess: `First` = White (moves first), `Second` = Black.
/// - Shogi: `First` = Sente (先手, moves first), `Second` = Gote (後手).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerSide {
    First,
    Second,
}

impl PlayerSide {
    pub fn opposite(self) -> Self {
        match self {
            PlayerSide::First => PlayerSide::Second,
            PlayerSide::Second => PlayerSide::First,
        }
    }

    pub fn label(self, game: GameKind) -> &'static str {
        match (game, self) {
            (GameKind::Chess, PlayerSide::First) => "Blancas",
            (GameKind::Chess, PlayerSide::Second) => "Negras",
            (GameKind::Shogi, PlayerSide::First) => "Sente (先手)",
            (GameKind::Shogi, PlayerSide::Second) => "Gote (後手)",
        }
    }
}

/// Piece theme selection for Chess boards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ChessPieceStyle {
    #[default]
    Cburnett,
    Staunty,
    Maestro,
    Merida,
    Horsey,
}

impl ChessPieceStyle {
    pub const ALL: [ChessPieceStyle; 5] = [
        ChessPieceStyle::Cburnett,
        ChessPieceStyle::Staunty,
        ChessPieceStyle::Maestro,
        ChessPieceStyle::Merida,
        ChessPieceStyle::Horsey,
    ];

    pub fn dir_name(self) -> &'static str {
        match self {
            ChessPieceStyle::Cburnett => "cburnett",
            ChessPieceStyle::Staunty => "staunty",
            ChessPieceStyle::Maestro => "maestro",
            ChessPieceStyle::Merida => "merida",
            ChessPieceStyle::Horsey => "horsey",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ChessPieceStyle::Cburnett => "CBurnett",
            ChessPieceStyle::Staunty => "Staunty",
            ChessPieceStyle::Maestro => "Maestro",
            ChessPieceStyle::Merida => "Merida",
            ChessPieceStyle::Horsey => "Horsey",
        }
    }
}

/// Surface texture/theme selection for Chess boards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ChessBoardSurface {
    #[default]
    MapleWood,
    DarkWalnut,
    LichessBrown,
    HydeOlive,
    HydeFlat,
}

impl ChessBoardSurface {
    pub const ALL: [ChessBoardSurface; 5] = [
        ChessBoardSurface::MapleWood,
        ChessBoardSurface::DarkWalnut,
        ChessBoardSurface::LichessBrown,
        ChessBoardSurface::HydeOlive,
        ChessBoardSurface::HydeFlat,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ChessBoardSurface::MapleWood => "Madera Arce",
            ChessBoardSurface::DarkWalnut => "Nogal Oscuro",
            ChessBoardSurface::LichessBrown => "Clásico Lichess",
            ChessBoardSurface::HydeOlive => "Oliva HyDE",
            ChessBoardSurface::HydeFlat => "Plano HyDE",
        }
    }

    pub fn texture_name(self) -> Option<&'static str> {
        match self {
            ChessBoardSurface::MapleWood => Some("chess_maple"),
            ChessBoardSurface::DarkWalnut => Some("chess_wood"),
            ChessBoardSurface::HydeOlive => Some("chess_olive"),
            ChessBoardSurface::LichessBrown | ChessBoardSurface::HydeFlat => None,
        }
    }
}

/// Piece theme selection for Shogi boards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ShogiPieceStyle {
    #[default]
    #[serde(alias = "TwoKanji")]
    TwoKanjiWood,
    OneKanji,
    TwoKanjiClean,
    International,
}

impl ShogiPieceStyle {
    pub fn dir_name(self) -> &'static str {
        match self {
            ShogiPieceStyle::TwoKanjiWood => "2kanji_wood",
            ShogiPieceStyle::TwoKanjiClean => "2kanji",
            ShogiPieceStyle::OneKanji => "1kanji",
            ShogiPieceStyle::International => "international",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ShogiPieceStyle::TwoKanjiWood => "2-Kanji Madera",
            ShogiPieceStyle::OneKanji => "1-Kanji",
            ShogiPieceStyle::TwoKanjiClean => "2-Kanji Claro",
            ShogiPieceStyle::International => "Internacional",
        }
    }

    pub const ALL: [ShogiPieceStyle; 4] = [
        ShogiPieceStyle::TwoKanjiWood,
        ShogiPieceStyle::OneKanji,
        ShogiPieceStyle::TwoKanjiClean,
        ShogiPieceStyle::International,
    ];
}

/// Theme preference synchronized with HyDE / Wallbash or built-in curated palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThemePreference {
    #[default]
    AutoHyde,
    GruvboxRetro,
    CatppuccinMocha,
    TokyoNight,
    RosePine,
    NordicBlue,
}

impl ThemePreference {
    pub const ALL: [ThemePreference; 6] = [
        ThemePreference::AutoHyde,
        ThemePreference::GruvboxRetro,
        ThemePreference::CatppuccinMocha,
        ThemePreference::TokyoNight,
        ThemePreference::RosePine,
        ThemePreference::NordicBlue,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemePreference::AutoHyde => "HyDE (Auto)",
            ThemePreference::GruvboxRetro => "Gruvbox Retro",
            ThemePreference::CatppuccinMocha => "Catppuccin Mocha",
            ThemePreference::TokyoNight => "Tokyo Night",
            ThemePreference::RosePine => "Rosé Pine",
            ThemePreference::NordicBlue => "Nordic Blue",
        }
    }

    pub fn from_cli_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "hyde" | "auto-hyde" => Some(Self::AutoHyde),
            "gruvbox" | "gruvbox-retro" => Some(Self::GruvboxRetro),
            "catppuccin" | "catppuccin-mocha" | "mocha" => Some(Self::CatppuccinMocha),
            "tokyonight" | "tokyo-night" | "tokyo" => Some(Self::TokyoNight),
            "rosepine" | "rose-pine" | "rose" => Some(Self::RosePine),
            "nordic" | "nordic-blue" | "nord" => Some(Self::NordicBlue),
            _ => None,
        }
    }
}

/// Preferred side for seeks and AI challenges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ColorChoice {
    #[default]
    Random,
    First,
    Second,
}

impl ColorChoice {
    pub const ALL: [ColorChoice; 3] =
        [ColorChoice::Random, ColorChoice::First, ColorChoice::Second];

    pub fn label(self, game: GameKind) -> &'static str {
        match (game, self) {
            (_, ColorChoice::Random) => "Aleatorio",
            (GameKind::Chess, ColorChoice::First) => "Blancas",
            (GameKind::Chess, ColorChoice::Second) => "Negras",
            (GameKind::Shogi, ColorChoice::First) => "Sente ☗",
            (GameKind::Shogi, ColorChoice::Second) => "Gote ☖",
        }
    }

    /// Returns the exact API string expected by Lichess (`white`/`black`) and Lishogi (`sente`/`gote`).
    pub fn api_color_str(self, server: ServerKind) -> &'static str {
        match (server, self) {
            (_, ColorChoice::Random) => "random",
            (ServerKind::Lichess, ColorChoice::First) => "white",
            (ServerKind::Lichess, ColorChoice::Second) => "black",
            (ServerKind::Lishogi, ColorChoice::First) => "sente",
            (ServerKind::Lishogi, ColorChoice::Second) => "gote",
        }
    }
}

/// One-click matchmaking preset guaranteed to satisfy Board API clock rules (Casual & Rated).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickPoolPreset {
    pub clock_label: &'static str,
    pub subtitle: &'static str,
    pub time_minutes: u32,
    pub increment_secs: u32,
    pub byoyomi_secs: u32,
}

impl QuickPoolPreset {
    pub const CHESS_POOLS: [QuickPoolPreset; 6] = [
        QuickPoolPreset {
            clock_label: "10 + 0",
            subtitle: "Rápida",
            time_minutes: 10,
            increment_secs: 0,
            byoyomi_secs: 0,
        },
        QuickPoolPreset {
            clock_label: "10 + 5",
            subtitle: "Rápida",
            time_minutes: 10,
            increment_secs: 5,
            byoyomi_secs: 0,
        },
        QuickPoolPreset {
            clock_label: "15 + 10",
            subtitle: "Rápida",
            time_minutes: 15,
            increment_secs: 10,
            byoyomi_secs: 0,
        },
        QuickPoolPreset {
            clock_label: "20 + 0",
            subtitle: "Clásica",
            time_minutes: 20,
            increment_secs: 0,
            byoyomi_secs: 0,
        },
        QuickPoolPreset {
            clock_label: "30 + 0",
            subtitle: "Clásica",
            time_minutes: 30,
            increment_secs: 0,
            byoyomi_secs: 0,
        },
        QuickPoolPreset {
            clock_label: "30 + 20",
            subtitle: "Clásica",
            time_minutes: 30,
            increment_secs: 20,
            byoyomi_secs: 0,
        },
    ];

    pub const SHOGI_POOLS: [QuickPoolPreset; 6] = [
        QuickPoolPreset {
            clock_label: "5 + 0 · 30s",
            subtitle: "Byoyomi Rápida",
            time_minutes: 5,
            increment_secs: 0,
            byoyomi_secs: 30,
        },
        QuickPoolPreset {
            clock_label: "10 + 0 · 30s",
            subtitle: "Byoyomi",
            time_minutes: 10,
            increment_secs: 0,
            byoyomi_secs: 30,
        },
        QuickPoolPreset {
            clock_label: "10 + 0 · 60s",
            subtitle: "Byoyomi Estándar",
            time_minutes: 10,
            increment_secs: 0,
            byoyomi_secs: 60,
        },
        QuickPoolPreset {
            clock_label: "15 + 0 · 30s",
            subtitle: "Byoyomi Clásica",
            time_minutes: 15,
            increment_secs: 0,
            byoyomi_secs: 30,
        },
        QuickPoolPreset {
            clock_label: "15 + 10",
            subtitle: "Fischer",
            time_minutes: 15,
            increment_secs: 10,
            byoyomi_secs: 0,
        },
        QuickPoolPreset {
            clock_label: "30 + 0 · 60s",
            subtitle: "Torneo",
            time_minutes: 30,
            increment_secs: 0,
            byoyomi_secs: 60,
        },
    ];

    pub fn pools_for(game: GameKind) -> &'static [QuickPoolPreset; 6] {
        match game {
            GameKind::Chess => &Self::CHESS_POOLS,
            GameKind::Shogi => &Self::SHOGI_POOLS,
        }
    }
}

/// Static clock configuration for a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ClockConfig {
    pub initial_ms: u64,
    pub increment_ms: u64,
    pub byoyomi_ms: u64,
    pub periods: u8,
}

/// Snapshot of remaining clock times normalized to `PlayerSide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ClockSnapshot {
    pub first_ms: u64,
    pub second_ms: u64,
    pub first_inc_ms: u64,
    pub second_inc_ms: u64,
    pub byoyomi_ms: u64,
    pub active_side: Option<PlayerSide>,
    pub captured_at_ms: u64,
}

impl ClockSnapshot {
    /// Returns live `(remaining_main_ms, in_byoyomi)` for the requested side at `now_ms`.
    pub fn live_remaining(self, side: PlayerSide, now_ms: u64) -> (u64, bool) {
        let base = match side {
            PlayerSide::First => self.first_ms,
            PlayerSide::Second => self.second_ms,
        };
        let elapsed = if self.active_side == Some(side) {
            now_ms.saturating_sub(self.captured_at_ms)
        } else {
            0
        };
        let rem = base.saturating_sub(elapsed);
        if self.byoyomi_ms > 0 && rem == 0 {
            let over = elapsed.saturating_sub(base);
            let byo_rem = self.byoyomi_ms.saturating_sub(over);
            (byo_rem, true)
        } else {
            (rem, false)
        }
    }

    /// Formats a clock value cleanly as `MM:SS`, `H:MM:SS`, or `BYO XXs`.
    pub fn format_time(ms: u64, in_byoyomi: bool) -> String {
        let total_secs = ms.div_ceil(1000);
        if in_byoyomi {
            return format!("BYO {total_secs:02}s");
        }
        let hours = total_secs / 3600;
        let mins = (total_secs % 3600) / 60;
        let secs = total_secs % 60;
        if hours > 0 {
            format!("{hours}:{mins:02}:{secs:02}")
        } else {
            format!("{mins:02}:{secs:02}")
        }
    }
}

/// Player metadata from server streams or local sessions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PlayerInfo {
    pub id: Option<String>,
    pub name: String,
    pub title: Option<String>,
    pub rating: Option<u32>,
    pub ai_level: Option<u8>,
}

/// Normalized game termination/progress status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GameStatus {
    Created,
    #[default]
    Started,
    Aborted,
    Mate,
    Resign,
    Stalemate,
    Timeout,
    Draw,
    OutOfTime,
    Cheat,
    NoStart,
    UnknownFinish,
}

impl GameStatus {
    pub fn from_api_str(s: &str) -> Self {
        match s {
            "created" => GameStatus::Created,
            "started" => GameStatus::Started,
            "aborted" => GameStatus::Aborted,
            "mate" | "checkmate" => GameStatus::Mate,
            "resign" => GameStatus::Resign,
            "stalemate" => GameStatus::Stalemate,
            "timeout" => GameStatus::Timeout,
            "draw" => GameStatus::Draw,
            "outoftime" => GameStatus::OutOfTime,
            "cheat" => GameStatus::Cheat,
            "nostart" => GameStatus::NoStart,
            _ => GameStatus::UnknownFinish,
        }
    }

    pub fn is_finished(self) -> bool {
        !matches!(self, GameStatus::Created | GameStatus::Started)
    }

    pub fn display_es(self) -> &'static str {
        match self {
            GameStatus::Created => "Creada",
            GameStatus::Started => "En juego",
            GameStatus::Aborted => "Abortada",
            GameStatus::Mate => "Jaque mate",
            GameStatus::Resign => "Rendición",
            GameStatus::Stalemate => "Ahogado",
            GameStatus::Timeout => "Tiempo agotado",
            GameStatus::Draw => "Tablas",
            GameStatus::OutOfTime => "Sin tiempo",
            GameStatus::Cheat => "Anulada",
            GameStatus::NoStart => "Sin iniciar",
            GameStatus::UnknownFinish => "Finalizada",
        }
    }
}

/// Chat line normalized from either server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub room: String,
    pub username: String,
    pub text: String,
}

/// Incoming or outgoing challenge summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeSummary {
    pub id: String,
    pub server: ServerKind,
    pub challenger: String,
    pub challenger_rating: Option<u32>,
    pub rated: bool,
    pub time_control: String,
    pub variant: String,
}

/// Request payload for `POST /api/board/seek`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeekRequest {
    pub server: ServerKind,
    pub rated: bool,
    pub time_minutes: u32,
    pub increment_secs: u32,
    pub byoyomi_secs: u32,
    pub color: String,
}

/// Request payload for `POST /api/challenge/ai`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChallengeRequest {
    pub server: ServerKind,
    pub level: u8,
    pub time_secs: u32,
    pub increment_secs: u32,
    pub byoyomi_secs: u32,
    pub color: String,
}

/// Sound cue emitted by game events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundCue {
    ChessMove,
    ChessCapture,
    ChessCheck,
    ChessLowTime,
    ChessVictory,
    ChessDefeat,
    ShogiMove,
    ShogiCapture,
    ShogiByoyomi,
    ShogiVictory,
    ShogiDefeat,
    Notify,
}

/// Local engine protocol family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EngineProtocol {
    Uci,
    Usi,
}

/// Configured local engine binary profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineProfile {
    pub id: Option<i64>,
    pub name: String,
    pub protocol: EngineProtocol,
    pub path: String,
}

/// Offline or online tactical puzzle record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleRecord {
    pub id: String,
    pub game: GameKind,
    pub title: String,
    pub initial_pos: String,
    pub solution_moves: Vec<String>,
    pub rating: Option<u32>,
    pub source: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lichess_seek_guardrail() {
        assert!(ServerKind::Lichess
            .is_seek_clock_allowed(600, 0, 0, true)
            .is_ok());
        assert!(ServerKind::Lichess
            .is_seek_clock_allowed(300, 5, 0, true)
            .is_ok()); // 300 + 200 = 500 >= 480
        assert!(ServerKind::Lichess
            .is_seek_clock_allowed(180, 0, 0, false)
            .is_err());
    }

    #[test]
    fn lishogi_seek_guardrail_matches_game_scala() {
        assert!(ServerKind::Lishogi
            .is_seek_clock_allowed(900, 0, 0, true)
            .is_ok());
        assert!(ServerKind::Lishogi
            .is_seek_clock_allowed(600, 0, 0, true)
            .is_err());
        assert!(ServerKind::Lishogi
            .is_seek_clock_allowed(300, 0, 0, false)
            .is_ok());
        assert!(ServerKind::Lishogi
            .is_seek_clock_allowed(180, 0, 0, false)
            .is_err());
        // With 30s byoyomi: 300 + 600 = 900 >= 15 min rated
        assert!(ServerKind::Lishogi
            .is_seek_clock_allowed(300, 0, 30, true)
            .is_ok());
    }

    #[test]
    fn clock_byoyomi_countdown() {
        let snap = ClockSnapshot {
            first_ms: 2_000,
            second_ms: 60_000,
            first_inc_ms: 0,
            second_inc_ms: 0,
            byoyomi_ms: 30_000,
            active_side: Some(PlayerSide::First),
            captured_at_ms: 1000,
        };
        let (rem, in_byo) = snap.live_remaining(PlayerSide::First, 2_500);
        assert_eq!(rem, 500);
        assert!(!in_byo);

        let (rem2, in_byo2) = snap.live_remaining(PlayerSide::First, 6_000);
        assert_eq!(rem2, 27_000);
        assert!(in_byo2);
        assert_eq!(ClockSnapshot::format_time(rem2, in_byo2), "BYO 27s");
    }

    #[test]
    fn all_quick_pools_satisfy_board_api_casual_and_rated() {
        for (game, server) in [
            (GameKind::Chess, ServerKind::Lichess),
            (GameKind::Shogi, ServerKind::Lishogi),
        ] {
            for pool in QuickPoolPreset::pools_for(game) {
                for rated in [false, true] {
                    assert!(
                        server
                            .is_seek_clock_allowed(
                                pool.time_minutes * 60,
                                pool.increment_secs,
                                pool.byoyomi_secs,
                                rated
                            )
                            .is_ok(),
                        "pool '{}' failed for {:?} rated={rated}",
                        pool.clock_label,
                        server
                    );
                }
            }
        }
    }

    #[test]
    fn color_choice_maps_correctly_per_server() {
        assert_eq!(
            ColorChoice::Random.api_color_str(ServerKind::Lichess),
            "random"
        );
        assert_eq!(
            ColorChoice::First.api_color_str(ServerKind::Lichess),
            "white"
        );
        assert_eq!(
            ColorChoice::Second.api_color_str(ServerKind::Lichess),
            "black"
        );
        assert_eq!(
            ColorChoice::Random.api_color_str(ServerKind::Lishogi),
            "random"
        );
        assert_eq!(
            ColorChoice::First.api_color_str(ServerKind::Lishogi),
            "sente"
        );
        assert_eq!(
            ColorChoice::Second.api_color_str(ServerKind::Lishogi),
            "gote"
        );
    }
}
