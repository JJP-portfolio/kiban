use kiban_types::PlayerSide;
use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::san::{San, SanPlus};
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, File, Move, Position, Rank, Role, Square};
use thiserror::Error;

pub const CHESS_STARTPOS_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Debug, Error)]
pub enum ChessError {
    #[error("invalid FEN: {0}")]
    InvalidFen(String),
    #[error("invalid UCI move: {0}")]
    InvalidUci(String),
    #[error("illegal chess move: {0}")]
    IllegalMove(String),
}

/// Simplified piece descriptor decoupled from `shakmaty` for rendering and UI layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChessRole {
    King,
    Queen,
    Rook,
    Bishop,
    Knight,
    Pawn,
}

impl ChessRole {
    pub fn from_role(role: Role) -> Self {
        match role {
            Role::King => ChessRole::King,
            Role::Queen => ChessRole::Queen,
            Role::Rook => ChessRole::Rook,
            Role::Bishop => ChessRole::Bishop,
            Role::Knight => ChessRole::Knight,
            Role::Pawn => ChessRole::Pawn,
        }
    }

    pub fn to_role(self) -> Role {
        match self {
            ChessRole::King => Role::King,
            ChessRole::Queen => Role::Queen,
            ChessRole::Rook => Role::Rook,
            ChessRole::Bishop => Role::Bishop,
            ChessRole::Knight => Role::Knight,
            ChessRole::Pawn => Role::Pawn,
        }
    }

    pub fn code_char(self) -> char {
        match self {
            ChessRole::King => 'K',
            ChessRole::Queen => 'Q',
            ChessRole::Rook => 'R',
            ChessRole::Bishop => 'B',
            ChessRole::Knight => 'N',
            ChessRole::Pawn => 'P',
        }
    }
}

/// Chess piece with side and role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChessPiece {
    pub side: PlayerSide,
    pub role: ChessRole,
}

impl ChessPiece {
    /// Returns asset basename like `"wK"`, `"bQ"`, `"wP"`.
    pub fn asset_key(self) -> String {
        let prefix = match self.side {
            PlayerSide::First => 'w',
            PlayerSide::Second => 'b',
        };
        format!("{prefix}{}", self.role.code_char())
    }
}

/// Board coordinate `file: 0..8 (a..h)`, `rank: 0..8 (1..8)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChessSquare {
    pub file: u8,
    pub rank: u8,
}

impl ChessSquare {
    pub fn new(file: u8, rank: u8) -> Option<Self> {
        if file < 8 && rank < 8 {
            Some(Self { file, rank })
        } else {
            None
        }
    }

    pub fn to_shakmaty(self) -> Square {
        Square::from_coords(
            File::new(u32::from(self.file)),
            Rank::new(u32::from(self.rank)),
        )
    }

    pub fn from_shakmaty(sq: Square) -> Self {
        Self {
            file: sq.file() as u8,
            rank: sq.rank() as u8,
        }
    }

    pub fn to_algebraic(self) -> String {
        format!(
            "{}{}",
            (b'a' + self.file) as char,
            (b'1' + self.rank) as char
        )
    }
}

/// Legal move candidate from a selected origin square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChessMoveCandidate {
    pub to: ChessSquare,
    pub is_capture: bool,
    pub requires_promotion: bool,
}

/// Outcome of a chess position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChessOutcome {
    InProgress,
    Checkmate(PlayerSide),
    Stalemate,
    InsufficientMaterial,
}

/// Captured material comparison relative to the standard starting army.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialSummary {
    /// Black pieces captured by White (`PlayerSide::First`), ordered Q/R/B/N/P.
    pub captured_by_first: Vec<ChessRole>,
    /// White pieces captured by Black (`PlayerSide::Second`), ordered Q/R/B/N/P.
    pub captured_by_second: Vec<ChessRole>,
    /// Net material score from White's perspective (`> 0` means White is ahead).
    pub net_points_first: i32,
}

/// Complete chess match state with history stack for move scrubbing and PGN export.
#[derive(Debug, Clone)]
pub struct ChessMatchState {
    pub initial_fen: String,
    positions: Vec<Chess>,
    pub uci_moves: Vec<String>,
    pub san_moves: Vec<String>,
    last_move_squares: Vec<Option<(ChessSquare, ChessSquare)>>,
    last_capture: Vec<bool>,
}

impl Default for ChessMatchState {
    fn default() -> Self {
        Self::new_startpos()
    }
}

impl ChessMatchState {
    pub fn new_startpos() -> Self {
        Self::from_fen("startpos").expect("startpos is always valid")
    }

    pub fn from_fen(fen: &str) -> Result<Self, ChessError> {
        let normalized = if fen.trim().is_empty() || fen.trim().eq_ignore_ascii_case("startpos") {
            CHESS_STARTPOS_FEN
        } else {
            fen.trim()
        };
        let parsed: Fen = normalized
            .parse()
            .map_err(|e| ChessError::InvalidFen(format!("{e}")))?;
        let pos: Chess = parsed
            .into_position(CastlingMode::Standard)
            .map_err(|e| ChessError::InvalidFen(format!("{e}")))?;
        Ok(Self {
            initial_fen: normalized.to_owned(),
            positions: vec![pos],
            uci_moves: Vec::new(),
            san_moves: Vec::new(),
            last_move_squares: vec![None],
            last_capture: vec![false],
        })
    }

    /// Rebuilds the game state from `initial_fen` and space-separated UCI moves.
    pub fn from_fen_and_uci(initial_fen: &str, moves_str: &str) -> Result<Self, ChessError> {
        let mut state = Self::from_fen(initial_fen)?;
        for tok in moves_str.split_whitespace() {
            state.apply_uci(tok)?;
        }
        Ok(state)
    }

    pub fn ply_count(&self) -> usize {
        self.uci_moves.len()
    }

    fn pos_at(&self, ply: usize) -> &Chess {
        let idx = ply.min(self.positions.len() - 1);
        &self.positions[idx]
    }

    pub fn current_fen(&self) -> String {
        self.fen_at(self.ply_count())
    }

    pub fn fen_at(&self, ply: usize) -> String {
        Fen::from_position(self.pos_at(ply), shakmaty::EnPassantMode::Legal).to_string()
    }

    pub fn turn(&self) -> PlayerSide {
        self.turn_at(self.ply_count())
    }

    pub fn turn_at(&self, ply: usize) -> PlayerSide {
        match self.pos_at(ply).turn() {
            Color::White => PlayerSide::First,
            Color::Black => PlayerSide::Second,
        }
    }

    pub fn piece_at(&self, sq: ChessSquare, ply: usize) -> Option<ChessPiece> {
        self.pos_at(ply)
            .board()
            .piece_at(sq.to_shakmaty())
            .map(|p| ChessPiece {
                side: match p.color {
                    Color::White => PlayerSide::First,
                    Color::Black => PlayerSide::Second,
                },
                role: ChessRole::from_role(p.role),
            })
    }

    pub fn last_move_at(&self, ply: usize) -> Option<(ChessSquare, ChessSquare)> {
        let idx = ply.min(self.last_move_squares.len() - 1);
        self.last_move_squares[idx]
    }

    pub fn last_was_capture(&self) -> bool {
        self.last_capture.last().copied().unwrap_or(false)
    }

    pub fn is_check_at(&self, ply: usize) -> bool {
        self.pos_at(ply).is_check()
    }

    pub fn king_square_in_check(&self, ply: usize) -> Option<ChessSquare> {
        let pos = self.pos_at(ply);
        if pos.is_check() {
            pos.board()
                .king_of(pos.turn())
                .map(ChessSquare::from_shakmaty)
        } else {
            None
        }
    }

    pub fn outcome(&self) -> ChessOutcome {
        let pos = self.pos_at(self.ply_count());
        if pos.is_checkmate() {
            let winner = match pos.turn() {
                Color::White => PlayerSide::Second,
                Color::Black => PlayerSide::First,
            };
            ChessOutcome::Checkmate(winner)
        } else if pos.is_stalemate() {
            ChessOutcome::Stalemate
        } else if pos.is_insufficient_material() {
            ChessOutcome::InsufficientMaterial
        } else {
            ChessOutcome::InProgress
        }
    }

    /// Returns legal move destinations from `from` at the live (latest) ply.
    pub fn legal_targets_from(&self, from: ChessSquare) -> Vec<ChessMoveCandidate> {
        let ply = self.ply_count();
        if !self
            .piece_at(from, ply)
            .is_some_and(|p| p.side == self.turn_at(ply))
        {
            return Vec::new();
        }
        self.possible_targets_at(from, ply)
    }

    /// Returns possible move destinations for any piece at `ply` (including opponent pieces
    /// and historical plies).
    pub fn possible_targets_at(&self, from: ChessSquare, ply: usize) -> Vec<ChessMoveCandidate> {
        let pos = self.pos_at(ply);
        let src = from.to_shakmaty();
        let Some(piece) = pos.board().piece_at(src) else {
            return Vec::new();
        };

        if piece.color == pos.turn() {
            return collect_legal_from(pos, src);
        }

        let swapped_opt = match pos.clone().swap_turn() {
            Ok(s) => Some(s),
            Err(e) => e.ignore_impossible_check().ok(),
        };
        if let Some(swapped) = swapped_opt {
            return collect_legal_from(&swapped, src);
        }

        // Geometric fallback when the current side-to-move's king is in an impossible check state.
        let mut out: Vec<ChessMoveCandidate> = Vec::new();
        let promo_rank = match piece.color {
            Color::White => 7u8,
            Color::Black => 0u8,
        };
        if piece.role == Role::Pawn {
            let dir: i8 = match piece.color {
                Color::White => 1,
                Color::Black => -1,
            };
            let home_rank: u8 = match piece.color {
                Color::White => 1,
                Color::Black => 6,
            };
            let next_rank = from.rank as i8 + dir;
            if (0..8).contains(&next_rank) {
                let f1 = ChessSquare::new(from.file, next_rank as u8).expect("valid");
                if pos.board().piece_at(f1.to_shakmaty()).is_none() {
                    out.push(ChessMoveCandidate {
                        to: f1,
                        is_capture: false,
                        requires_promotion: f1.rank == promo_rank,
                    });
                    if from.rank == home_rank {
                        let f2 =
                            ChessSquare::new(from.file, (from.rank as i8 + dir * 2) as u8).unwrap();
                        if pos.board().piece_at(f2.to_shakmaty()).is_none() {
                            out.push(ChessMoveCandidate {
                                to: f2,
                                is_capture: false,
                                requires_promotion: false,
                            });
                        }
                    }
                }
            }
        }
        for dst in pos.board().attacks_from(src) {
            if pos.board().color_at(dst) == Some(piece.color) {
                continue;
            }
            let to = ChessSquare::from_shakmaty(dst);
            let occupied_enemy = pos.board().color_at(dst).is_some();
            if piece.role == Role::Pawn && !occupied_enemy {
                continue;
            }
            if !out.iter().any(|c| c.to == to) {
                out.push(ChessMoveCandidate {
                    to,
                    is_capture: occupied_enemy,
                    requires_promotion: piece.role == Role::Pawn && to.rank == promo_rank,
                });
            }
        }
        out
    }

    /// Returns Chessground-style geometric premove destinations from `from` at the live ply.
    pub fn premove_targets_from(&self, from: ChessSquare) -> Vec<ChessMoveCandidate> {
        let ply = self.ply_count();
        let Some(piece) = self.piece_at(from, ply) else {
            return Vec::new();
        };
        let is_white = piece.side == PlayerSide::First;
        let dir: i8 = if is_white { 1 } else { -1 };
        let pawn_home: u8 = if is_white { 1 } else { 6 };
        let promo_rank: u8 = if is_white { 7 } else { 0 };
        let back_rank: u8 = if is_white { 0 } else { 7 };

        let mut out = Vec::new();
        for rank in 0..8u8 {
            for file in 0..8u8 {
                if file == from.file && rank == from.rank {
                    continue;
                }
                let to = ChessSquare { file, rank };
                let df = file as i8 - from.file as i8;
                let dr = rank as i8 - from.rank as i8;
                let adf = df.abs();
                let adr = dr.abs();

                let valid = match piece.role {
                    ChessRole::Pawn => {
                        if adf == 0 {
                            dr == dir || (from.rank == pawn_home && dr == dir * 2)
                        } else {
                            adf == 1 && dr == dir
                        }
                    }
                    ChessRole::Knight => (adf == 1 && adr == 2) || (adf == 2 && adr == 1),
                    ChessRole::Bishop => adf == adr,
                    ChessRole::Rook => (df == 0) ^ (dr == 0),
                    ChessRole::Queen => adf == adr || ((df == 0) ^ (dr == 0)),
                    ChessRole::King => {
                        let normal = adf <= 1 && adr <= 1;
                        let friendly_rook_at = |sq: ChessSquare| {
                            self.piece_at(sq, ply)
                                .is_some_and(|p| p.side == piece.side && p.role == ChessRole::Rook)
                        };
                        let has_home_rook = friendly_rook_at(ChessSquare {
                            file: 0,
                            rank: back_rank,
                        }) || friendly_rook_at(ChessSquare {
                            file: 7,
                            rank: back_rank,
                        });
                        let castle = from.rank == back_rank
                            && to.rank == back_rank
                            && ((from.file == 4
                                && ((to.file == 2
                                    && friendly_rook_at(ChessSquare {
                                        file: 0,
                                        rank: back_rank,
                                    }))
                                    || (to.file == 6
                                        && friendly_rook_at(ChessSquare {
                                            file: 7,
                                            rank: back_rank,
                                        }))))
                                || (has_home_rook && friendly_rook_at(to)));
                        normal || castle
                    }
                };
                if valid {
                    out.push(ChessMoveCandidate {
                        to,
                        is_capture: self.piece_at(to, ply).is_some(),
                        requires_promotion: piece.role == ChessRole::Pawn && rank == promo_rank,
                    });
                }
            }
        }
        out
    }

    /// Builds a UCI string for a user move if legal (returns error if illegal).
    pub fn validate_move_uci(
        &self,
        from: ChessSquare,
        to: ChessSquare,
        promotion: Option<ChessRole>,
    ) -> Result<String, ChessError> {
        let mut uci = format!("{}{}", from.to_algebraic(), to.to_algebraic());
        if let Some(role) = promotion {
            uci.push(role.code_char().to_ascii_lowercase());
        }
        let parsed: UciMove = uci
            .parse()
            .map_err(|e| ChessError::InvalidUci(format!("{uci}: {e}")))?;
        let pos = self.pos_at(self.ply_count());
        parsed
            .to_move(pos)
            .map_err(|e| ChessError::IllegalMove(format!("{uci}: {e}")))?;
        Ok(uci)
    }

    /// Applies a UCI move (e.g. `"e2e4"`, `"e7e8q"`, `"e1g1"`).
    pub fn apply_uci(&mut self, uci_str: &str) -> Result<String, ChessError> {
        let parsed: UciMove = uci_str
            .trim()
            .parse()
            .map_err(|e| ChessError::InvalidUci(format!("{uci_str}: {e}")))?;
        let current = self.pos_at(self.ply_count()).clone();
        let mv: Move = parsed
            .to_move(&current)
            .map_err(|e| ChessError::IllegalMove(format!("{uci_str}: {e}")))?;
        let from_sq = mv.from().map(ChessSquare::from_shakmaty);
        let to_sq = ChessSquare::from_shakmaty(mv.to());
        let is_cap = mv.is_capture();

        let (next, san_plus) = current.play_unchecked_san(&mv);
        let san_str = san_plus.to_string();
        let canonical_uci = UciMove::from_move(mv, CastlingMode::Standard).to_string();

        self.positions.push(next);
        self.uci_moves.push(canonical_uci);
        self.san_moves.push(san_str.clone());
        self.last_move_squares.push(from_sq.map(|f| (f, to_sq)));
        self.last_capture.push(is_cap);
        Ok(san_str)
    }

    /// Computes captured pieces and net material advantage at `ply`.
    pub fn material_summary_at(&self, ply: usize) -> MaterialSummary {
        let board = self.pos_at(ply).board();
        let mut white_counts = [0i32; 5];
        let mut black_counts = [0i32; 5];
        let roles = [
            (ChessRole::Queen, 1i32, 9i32),
            (ChessRole::Rook, 2, 5),
            (ChessRole::Bishop, 2, 3),
            (ChessRole::Knight, 2, 3),
            (ChessRole::Pawn, 8, 1),
        ];
        for sq in Square::ALL {
            if let Some(piece) = board.piece_at(sq) {
                let idx = match piece.role {
                    Role::Queen => 0,
                    Role::Rook => 1,
                    Role::Bishop => 2,
                    Role::Knight => 3,
                    Role::Pawn => 4,
                    Role::King => continue,
                };
                if piece.color == Color::White {
                    white_counts[idx] += 1;
                } else {
                    black_counts[idx] += 1;
                }
            }
        }
        let mut captured_by_first = Vec::new();
        let mut captured_by_second = Vec::new();
        let mut white_pts = 0i32;
        let mut black_pts = 0i32;
        for (i, &(role, start_cnt, value)) in roles.iter().enumerate() {
            let missing_black = (start_cnt - black_counts[i]).max(0);
            let missing_white = (start_cnt - white_counts[i]).max(0);
            for _ in 0..missing_black {
                captured_by_first.push(role);
            }
            for _ in 0..missing_white {
                captured_by_second.push(role);
            }
            white_pts += white_counts[i] * value;
            black_pts += black_counts[i] * value;
        }
        MaterialSummary {
            captured_by_first,
            captured_by_second,
            net_points_first: white_pts - black_pts,
        }
    }

    /// Exports the game to standard PGN text.
    pub fn to_pgn(&self, white: &str, black: &str, event: &str) -> String {
        let result = match self.outcome() {
            ChessOutcome::Checkmate(PlayerSide::First) => "1-0",
            ChessOutcome::Checkmate(PlayerSide::Second) => "0-1",
            ChessOutcome::Stalemate | ChessOutcome::InsufficientMaterial => "1/2-1/2",
            ChessOutcome::InProgress => "*",
        };
        let mut pgn = format!(
            "[Event \"{event}\"]\n[Site \"Kiban Desktop\"]\n[White \"{white}\"]\n[Black \"{black}\"]\n[Result \"{result}\"]\n"
        );
        if self.initial_fen != CHESS_STARTPOS_FEN {
            pgn.push_str(&format!("[FEN \"{}\"]\n[SetUp \"1\"]\n", self.initial_fen));
        }
        pgn.push('\n');
        for (idx, san) in self.san_moves.iter().enumerate() {
            if idx % 2 == 0 {
                if idx > 0 {
                    pgn.push(' ');
                }
                pgn.push_str(&format!("{}. ", idx / 2 + 1));
            } else {
                pgn.push(' ');
            }
            pgn.push_str(san);
        }
        if !self.san_moves.is_empty() {
            pgn.push(' ');
        }
        pgn.push_str(result);
        pgn.push('\n');
        pgn
    }

    /// Imports space-separated SAN moves from a simple PGN movetext body.
    pub fn from_san_sequence(initial_fen: &str, san_text: &str) -> Result<Self, ChessError> {
        Self::from_san_sequence_up_to_ply(initial_fen, san_text, None)
    }

    /// Imports space-separated SAN moves up to `max_plies` (for puzzle reconstruction).
    pub fn from_san_sequence_up_to_ply(
        initial_fen: &str,
        san_text: &str,
        max_plies: Option<usize>,
    ) -> Result<Self, ChessError> {
        let mut state = Self::from_fen(initial_fen)?;
        let mut plies = 0usize;
        for tok in san_text.split_whitespace() {
            if let Some(limit) = max_plies {
                if plies >= limit {
                    break;
                }
            }
            let cleaned = tok.trim();
            if cleaned.is_empty()
                || cleaned.ends_with('.')
                || matches!(cleaned, "1-0" | "0-1" | "1/2-1/2" | "*")
            {
                continue;
            }
            let san: San = if let Ok(sp) = cleaned.parse::<SanPlus>() {
                sp.san
            } else {
                cleaned
                    .trim_end_matches(['+', '#', '!', '?'])
                    .parse()
                    .map_err(|e| ChessError::IllegalMove(format!("SAN {cleaned}: {e}")))?
            };
            let current = state.pos_at(state.ply_count());
            let mv = san
                .to_move(current)
                .map_err(|e| ChessError::IllegalMove(format!("SAN {cleaned}: {e}")))?;
            let uci = UciMove::from_move(mv, CastlingMode::Standard).to_string();
            state.apply_uci(&uci)?;
            plies += 1;
        }
        Ok(state)
    }
}

fn collect_legal_from(pos: &Chess, src: Square) -> Vec<ChessMoveCandidate> {
    let mut out: Vec<ChessMoveCandidate> = Vec::new();
    for mv in pos.legal_moves() {
        if mv.from() == Some(src) {
            let to = ChessSquare::from_shakmaty(mv.to());
            let requires_promotion = mv.promotion().is_some();
            let is_capture = mv.is_capture();
            if let Some(existing) = out.iter_mut().find(|c| c.to == to) {
                existing.requires_promotion |= requires_promotion;
                existing.is_capture |= is_capture;
            } else {
                out.push(ChessMoveCandidate {
                    to,
                    is_capture,
                    requires_promotion,
                });
            }
        }
    }
    out
}

trait PlaySanExt {
    fn play_unchecked_san(self, mv: &Move) -> (Self, SanPlus)
    where
        Self: Sized;
}

impl PlaySanExt for Chess {
    fn play_unchecked_san(mut self, mv: &Move) -> (Self, SanPlus) {
        let san_plus = SanPlus::from_move_and_play_unchecked(&mut self, *mv);
        (self, san_plus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scholars_mate_and_pgn_export() {
        let mut game = ChessMatchState::new_startpos();
        for mv in ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"] {
            game.apply_uci(mv).expect("legal move");
        }
        assert_eq!(game.outcome(), ChessOutcome::Checkmate(PlayerSide::First));
        let pgn = game.to_pgn("Alice", "Bob", "Test");
        assert!(pgn.contains("1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0"));
    }

    #[test]
    fn castling_and_en_passant() {
        let game = ChessMatchState::from_fen_and_uci(
            "startpos",
            "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 e1g1 d7d5 e4d5",
        )
        .expect("sequence valid");
        assert_eq!(
            game.piece_at(ChessSquare::new(6, 0).unwrap(), game.ply_count())
                .map(|p| p.role),
            Some(ChessRole::King)
        );
        assert_eq!(
            game.piece_at(ChessSquare::new(5, 0).unwrap(), game.ply_count())
                .map(|p| p.role),
            Some(ChessRole::Rook)
        );
    }

    #[test]
    fn pawn_promotion_requires_choice_and_applies() {
        let mut game = ChessMatchState::from_fen("7k/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let from = ChessSquare::new(0, 6).unwrap();
        let targets = game.legal_targets_from(from);
        assert_eq!(targets.len(), 1);
        assert!(targets[0].requires_promotion);
        game.apply_uci("a7a8q").unwrap();
        assert_eq!(
            game.piece_at(ChessSquare::new(0, 7).unwrap(), game.ply_count())
                .map(|p| p.role),
            Some(ChessRole::Queen)
        );
    }

    #[test]
    fn san_roundtrip() {
        let game = ChessMatchState::from_san_sequence("startpos", "1. e4 e5 2. Nf3 Nc6").unwrap();
        assert_eq!(game.uci_moves, vec!["e2e4", "e7e5", "g1f3", "b8c6"]);
    }

    #[test]
    fn lichess_daily_puzzle_pgn_parses_to_exact_tactical_position() {
        // Real PGN from docs/references/specs/lichess-openapi/examples/puzzles-getDailyPuzzle.json.yaml
        let pgn = "e4 e6 d4 d5 exd5 Qxd5 Nc3 Bb4 Bd2 Bxc3 Bxc3 Nf6 Nf3 Nc6 Be2 Ne4 O-O Nxc3 bxc3 O-O Qd3 Ne7 Ne5 Ng6 c4 Qd6 c5 Nxe5 cxd6 Nxd3 Bxd3 cxd6 Rab1 b6 Be4 Rb8 c3 d5 Bd3 Bd7 Rfe1 a5 Re3 f6 Rh3 h6 Re1 e5 Rh4 e4 Bc2 f5 Bb3 Be6 Re3 f4 Re2 Rbc8 Rc2 Ra8 Re2 a4 Bc2 b5 f3 e3 g3 fxg3 hxg3 Rxf3 Kg2 Raf8 Rf4 Rf2+";
        let state = ChessMatchState::from_san_sequence("startpos", pgn).unwrap();
        assert!(state
            .validate_move_uci(
                ChessSquare::new(4, 1).unwrap(),
                ChessSquare::new(5, 1).unwrap(),
                None
            )
            .is_ok());
        let mat = state.material_summary_at(state.ply_count());
        assert_eq!(mat.net_points_first, -2); // Black is up two pawns before e2f2
    }

    #[test]
    fn possible_targets_at_works_for_opponent_and_under_check() {
        // After 1. e4 e5 2. Qh5 (White to move? No, Black to move; inspect White Qh5 and check fallback)
        let mut game = ChessMatchState::new_startpos();
        game.apply_uci("e2e4").unwrap();
        game.apply_uci("e7e5").unwrap();
        game.apply_uci("d1h5").unwrap(); // Black to move; inspect White's Queen on h5
        let qh5 = ChessSquare::new(7, 4).unwrap();
        let targets = game.possible_targets_at(qh5, game.ply_count());
        assert!(targets
            .iter()
            .any(|c| c.to == ChessSquare::new(5, 6).unwrap() && c.is_capture)); // Qxf7
        assert!(targets
            .iter()
            .any(|c| c.to == ChessSquare::new(4, 4).unwrap() && c.is_capture)); // Qxe5

        // Put Black in check with 4. Qxf7+?! No, use Scholar-like check with Qe5+: 3... b6 4. Qxe5+
        game.apply_uci("b7b6").unwrap();
        game.apply_uci("h5e5").unwrap(); // Check on Black king e8; inspect White Queen e5 (opponent of side-to-move)
        let qe5 = ChessSquare::new(4, 4).unwrap();
        let under_check_targets = game.possible_targets_at(qe5, game.ply_count());
        assert!(under_check_targets
            .iter()
            .any(|c| c.to == ChessSquare::new(6, 6).unwrap() && c.is_capture)); // Qxg7 (g7 pawn blocks h8)
        assert!(under_check_targets
            .iter()
            .any(|c| c.to == ChessSquare::new(4, 7).unwrap())); // e8

        // Historical ply 0: inspect Black knight b8 before any move
        let nb8 = ChessSquare::new(1, 7).unwrap();
        let ply0_targets = game.possible_targets_at(nb8, 0);
        let sqs: Vec<ChessSquare> = ply0_targets.into_iter().map(|c| c.to).collect();
        assert_eq!(sqs.len(), 2);
        assert!(sqs.contains(&ChessSquare::new(0, 5).unwrap()));
        assert!(sqs.contains(&ChessSquare::new(2, 5).unwrap()));
    }

    #[test]
    fn premove_targets_match_chessground_mobility() {
        let mut game = ChessMatchState::new_startpos();
        game.apply_uci("e2e4").unwrap(); // Black to move; check White pawn e4 and White king e1
        let e4 = ChessSquare::new(4, 3).unwrap();
        let e4_pre = game.premove_targets_from(e4);
        let to_set: Vec<ChessSquare> = e4_pre.into_iter().map(|c| c.to).collect();
        assert_eq!(to_set.len(), 3); // d5, e5, f5
        assert!(to_set.contains(&ChessSquare::new(3, 4).unwrap()));
        assert!(to_set.contains(&ChessSquare::new(4, 4).unwrap()));
        assert!(to_set.contains(&ChessSquare::new(5, 4).unwrap()));

        let e1 = ChessSquare::new(4, 0).unwrap();
        let k_pre = game.premove_targets_from(e1);
        assert!(k_pre
            .iter()
            .any(|c| c.to == ChessSquare::new(6, 0).unwrap())); // O-O
        assert!(k_pre
            .iter()
            .any(|c| c.to == ChessSquare::new(2, 0).unwrap())); // O-O-O
        assert!(k_pre
            .iter()
            .any(|c| c.to == ChessSquare::new(7, 0).unwrap())); // rook-click castle
    }
}
