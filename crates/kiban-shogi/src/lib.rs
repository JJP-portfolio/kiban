use kiban_types::PlayerSide;
use serde::{Deserialize, Serialize};
use shogi_core::{
    Color, Hand, LegalityChecker, Move, PartialPosition, Piece, PieceKind, Position,
    PositionStatus, Square, ToUsi,
};
use shogi_legality_lite::LiteLegalityChecker;
use shogi_usi_parser::FromUsi;
use thiserror::Error;

pub const SHOGI_STARTPOS_SFEN: &str =
    "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

#[derive(Debug, Error)]
pub enum ShogiError {
    #[error("invalid SFEN: {0}")]
    InvalidSfen(String),
    #[error("invalid USI move: {0}")]
    InvalidUsi(String),
    #[error("illegal shogi move: {0}")]
    IllegalMove(String),
}

/// Shogi piece kind independent of `shogi_core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShogiPieceKind {
    Pawn,
    Lance,
    Knight,
    Silver,
    Gold,
    Bishop,
    Rook,
    King,
    ProPawn,
    ProLance,
    ProKnight,
    ProSilver,
    ProBishop,
    ProRook,
}

impl ShogiPieceKind {
    pub const HAND_ORDER: [ShogiPieceKind; 7] = [
        ShogiPieceKind::Rook,
        ShogiPieceKind::Bishop,
        ShogiPieceKind::Gold,
        ShogiPieceKind::Silver,
        ShogiPieceKind::Knight,
        ShogiPieceKind::Lance,
        ShogiPieceKind::Pawn,
    ];

    pub fn from_core(pk: PieceKind) -> Self {
        match pk {
            PieceKind::Pawn => Self::Pawn,
            PieceKind::Lance => Self::Lance,
            PieceKind::Knight => Self::Knight,
            PieceKind::Silver => Self::Silver,
            PieceKind::Gold => Self::Gold,
            PieceKind::Bishop => Self::Bishop,
            PieceKind::Rook => Self::Rook,
            PieceKind::King => Self::King,
            PieceKind::ProPawn => Self::ProPawn,
            PieceKind::ProLance => Self::ProLance,
            PieceKind::ProKnight => Self::ProKnight,
            PieceKind::ProSilver => Self::ProSilver,
            PieceKind::ProBishop => Self::ProBishop,
            PieceKind::ProRook => Self::ProRook,
        }
    }

    pub fn to_core(self) -> PieceKind {
        match self {
            Self::Pawn => PieceKind::Pawn,
            Self::Lance => PieceKind::Lance,
            Self::Knight => PieceKind::Knight,
            Self::Silver => PieceKind::Silver,
            Self::Gold => PieceKind::Gold,
            Self::Bishop => PieceKind::Bishop,
            Self::Rook => PieceKind::Rook,
            Self::King => PieceKind::King,
            Self::ProPawn => PieceKind::ProPawn,
            Self::ProLance => PieceKind::ProLance,
            Self::ProKnight => PieceKind::ProKnight,
            Self::ProSilver => PieceKind::ProSilver,
            Self::ProBishop => PieceKind::ProBishop,
            Self::ProRook => PieceKind::ProRook,
        }
    }

    pub fn csa_code(self, side: PlayerSide) -> &'static str {
        match self {
            Self::Pawn => "FU",
            Self::Lance => "KY",
            Self::Knight => "KE",
            Self::Silver => "GI",
            Self::Gold => "KI",
            Self::Bishop => "KA",
            Self::Rook => "HI",
            Self::King => match side {
                PlayerSide::First => "OU",
                PlayerSide::Second => "GY",
            },
            Self::ProPawn => "TO",
            Self::ProLance => "NY",
            Self::ProKnight => "NK",
            Self::ProSilver => "NG",
            Self::ProBishop => "UM",
            Self::ProRook => "RY",
        }
    }

    pub fn usi_drop_char(self) -> Option<char> {
        match self {
            Self::Pawn => Some('P'),
            Self::Lance => Some('L'),
            Self::Knight => Some('N'),
            Self::Silver => Some('S'),
            Self::Gold => Some('G'),
            Self::Bishop => Some('B'),
            Self::Rook => Some('R'),
            _ => None,
        }
    }

    pub fn can_promote(self) -> bool {
        matches!(
            self,
            Self::Pawn | Self::Lance | Self::Knight | Self::Silver | Self::Bishop | Self::Rook
        )
    }

    pub fn kanji_short(self) -> &'static str {
        match self {
            Self::Pawn => "歩",
            Self::Lance => "香",
            Self::Knight => "桂",
            Self::Silver => "銀",
            Self::Gold => "金",
            Self::Bishop => "角",
            Self::Rook => "飛",
            Self::King => "玉",
            Self::ProPawn => "と",
            Self::ProLance => "成香",
            Self::ProKnight => "成桂",
            Self::ProSilver => "成銀",
            Self::ProBishop => "馬",
            Self::ProRook => "龍",
        }
    }

    /// Relative step directions `(d_col_right_to_left, d_rank_up)` from the owner's perspective.
    /// Negative `dr` means forward toward the opponent.
    pub fn movement_guide(self) -> MovementGuide {
        match self {
            Self::Pawn => MovementGuide {
                steps: &[(0, -1)],
                slides: &[],
            },
            Self::Lance => MovementGuide {
                steps: &[],
                slides: &[(0, -1)],
            },
            Self::Knight => MovementGuide {
                steps: &[(-1, -2), (1, -2)],
                slides: &[],
            },
            Self::Silver => MovementGuide {
                steps: &[(-1, -1), (0, -1), (1, -1), (-1, 1), (1, 1)],
                slides: &[],
            },
            Self::Gold | Self::ProPawn | Self::ProLance | Self::ProKnight | Self::ProSilver => {
                MovementGuide {
                    steps: &[(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (0, 1)],
                    slides: &[],
                }
            }
            Self::Bishop => MovementGuide {
                steps: &[],
                slides: &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
            },
            Self::Rook => MovementGuide {
                steps: &[],
                slides: &[(0, -1), (0, 1), (-1, 0), (1, 0)],
            },
            Self::King => MovementGuide {
                steps: &[
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ],
                slides: &[],
            },
            Self::ProBishop => MovementGuide {
                steps: &[(0, -1), (0, 1), (-1, 0), (1, 0)],
                slides: &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
            },
            Self::ProRook => MovementGuide {
                steps: &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
                slides: &[(0, -1), (0, 1), (-1, 0), (1, 0)],
            },
        }
    }
}

/// Vector guide used by `kiban-render` to draw optional legal-direction indicators.
#[derive(Debug, Clone, Copy)]
pub struct MovementGuide {
    pub steps: &'static [(i8, i8)],
    pub slides: &'static [(i8, i8)],
}

/// Shogi piece placed on the 9x9 board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShogiPiece {
    pub side: PlayerSide,
    pub kind: ShogiPieceKind,
}

impl ShogiPiece {
    /// Returns asset basename like `"0FU"` (Sente pointing up) or `"1RY"` (Gote pointing down).
    pub fn asset_key(self) -> String {
        let prefix = match self.side {
            PlayerSide::First => '0',
            PlayerSide::Second => '1',
        };
        format!("{prefix}{}", self.kind.csa_code(self.side))
    }
}

/// Shogi board coordinate: `file` in `1..=9` (right-to-left), `rank` in `1..=9` (`a`..`i` top-to-bottom).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShogiSquare {
    pub file: u8,
    pub rank: u8,
}

impl ShogiSquare {
    pub fn new(file: u8, rank: u8) -> Option<Self> {
        if (1..=9).contains(&file) && (1..=9).contains(&rank) {
            Some(Self { file, rank })
        } else {
            None
        }
    }

    pub fn to_core(self) -> Square {
        Square::new(self.file, self.rank).expect("validated 1..=9")
    }

    pub fn from_core(sq: Square) -> Self {
        Self {
            file: sq.file(),
            rank: sq.rank(),
        }
    }

    pub fn to_usi(self) -> String {
        let rank_ch = (b'a' + (self.rank - 1)) as char;
        format!("{}{}", self.file, rank_ch)
    }

    pub fn rank_kanji(rank: u8) -> &'static str {
        match rank {
            1 => "一",
            2 => "二",
            3 => "三",
            4 => "四",
            5 => "五",
            6 => "六",
            7 => "七",
            8 => "八",
            9 => "九",
            _ => "?",
        }
    }
}

/// Promotion legality for a specific board move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromotionRule {
    Forbidden,
    Optional,
    Mandatory,
}

/// Outcome of a Shogi match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShogiOutcome {
    InProgress,
    Checkmate(PlayerSide),
    Repetition,
}

/// Legal destination summary for a normal move from a square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShogiMoveCandidate {
    pub to: ShogiSquare,
    pub is_capture: bool,
    pub promotion: PromotionRule,
}

fn side_to_color(side: PlayerSide) -> Color {
    match side {
        PlayerSide::First => Color::Black,  // Sente
        PlayerSide::Second => Color::White, // Gote
    }
}

fn color_to_side(color: Color) -> PlayerSide {
    match color {
        Color::Black => PlayerSide::First,  // Sente
        Color::White => PlayerSide::Second, // Gote
    }
}

/// Determines whether a move from `from` to `to` with `kind` by `side` can/must promote.
pub fn promotion_status(
    from: ShogiSquare,
    to: ShogiSquare,
    kind: ShogiPieceKind,
    side: PlayerSide,
) -> PromotionRule {
    if !kind.can_promote() {
        return PromotionRule::Forbidden;
    }
    let in_zone = match side {
        PlayerSide::First => from.rank <= 3 || to.rank <= 3,
        PlayerSide::Second => from.rank >= 7 || to.rank >= 7,
    };
    if !in_zone {
        return PromotionRule::Forbidden;
    }
    let mandatory = match (side, kind) {
        (PlayerSide::First, ShogiPieceKind::Pawn | ShogiPieceKind::Lance) => to.rank == 1,
        (PlayerSide::First, ShogiPieceKind::Knight) => to.rank <= 2,
        (PlayerSide::Second, ShogiPieceKind::Pawn | ShogiPieceKind::Lance) => to.rank == 9,
        (PlayerSide::Second, ShogiPieceKind::Knight) => to.rank >= 8,
        _ => false,
    };
    if mandatory {
        PromotionRule::Mandatory
    } else {
        PromotionRule::Optional
    }
}

/// Complete Shogi match state backed by `shogi_core` and `shogi_legality_lite`.
#[derive(Debug, Clone)]
pub struct ShogiMatchState {
    pub initial_sfen: String,
    positions: Vec<PartialPosition>,
    pub usi_moves: Vec<String>,
    last_move_to: Vec<Option<(Option<ShogiSquare>, ShogiSquare)>>,
    last_capture: Vec<bool>,
}

impl Default for ShogiMatchState {
    fn default() -> Self {
        Self::new_startpos()
    }
}

impl ShogiMatchState {
    pub fn new_startpos() -> Self {
        Self::from_sfen("startpos").expect("startpos is always valid")
    }

    pub fn from_sfen(sfen: &str) -> Result<Self, ShogiError> {
        let trimmed = sfen.trim();
        let (canonical, partial) = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("startpos")
        {
            (SHOGI_STARTPOS_SFEN.to_owned(), PartialPosition::startpos())
        } else {
            let without_prefix = trimmed.strip_prefix("sfen ").unwrap_or(trimmed).trim();
            let usi_str = format!("sfen {without_prefix}");
            let p = PartialPosition::from_usi(&usi_str)
                .map_err(|e| ShogiError::InvalidSfen(format!("{trimmed}: {e:?}")))?;
            (without_prefix.to_owned(), p)
        };
        Ok(Self {
            initial_sfen: canonical,
            positions: vec![partial],
            usi_moves: Vec::new(),
            last_move_to: vec![None],
            last_capture: vec![false],
        })
    }

    pub fn from_sfen_and_usi(initial_sfen: &str, moves_str: &str) -> Result<Self, ShogiError> {
        let mut state = Self::from_sfen(initial_sfen)?;
        for tok in moves_str.split_whitespace() {
            state.apply_usi(tok)?;
        }
        Ok(state)
    }

    pub fn ply_count(&self) -> usize {
        self.usi_moves.len()
    }

    fn pos_at(&self, ply: usize) -> &PartialPosition {
        let idx = ply.min(self.positions.len() - 1);
        &self.positions[idx]
    }

    pub fn current_sfen(&self) -> String {
        self.sfen_at(self.ply_count())
    }

    pub fn sfen_at(&self, ply: usize) -> String {
        self.pos_at(ply).to_sfen_owned()
    }

    pub fn turn(&self) -> PlayerSide {
        self.turn_at(self.ply_count())
    }

    pub fn turn_at(&self, ply: usize) -> PlayerSide {
        color_to_side(self.pos_at(ply).side_to_move())
    }

    pub fn piece_at(&self, sq: ShogiSquare, ply: usize) -> Option<ShogiPiece> {
        self.pos_at(ply).piece_at(sq.to_core()).map(|p| {
            let (pk, c) = p.to_parts();
            ShogiPiece {
                side: color_to_side(c),
                kind: ShogiPieceKind::from_core(pk),
            }
        })
    }

    pub fn hand_counts(&self, side: PlayerSide, ply: usize) -> Vec<(ShogiPieceKind, u8)> {
        let color = side_to_color(side);
        let hand: Hand = self.pos_at(ply).hand_of_a_player(color);
        ShogiPieceKind::HAND_ORDER
            .iter()
            .filter_map(|&kind| {
                let c = hand.count(kind.to_core()).unwrap_or(0);
                if c > 0 {
                    Some((kind, c))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn last_move_at(&self, ply: usize) -> Option<(Option<ShogiSquare>, ShogiSquare)> {
        let idx = ply.min(self.last_move_to.len() - 1);
        self.last_move_to[idx]
    }

    pub fn last_was_capture(&self) -> bool {
        self.last_capture.last().copied().unwrap_or(false)
    }

    pub fn outcome(&self) -> ShogiOutcome {
        let mut full = Position::arbitrary_position(self.positions[0].clone());
        for u in &self.usi_moves {
            if let Ok(mv) = Move::from_usi(u) {
                let _ = full.make_move(mv);
            }
        }
        let checker = LiteLegalityChecker;
        match checker.status(&full) {
            PositionStatus::InProgress | PositionStatus::Invalid => ShogiOutcome::InProgress,
            PositionStatus::BlackWins => ShogiOutcome::Checkmate(PlayerSide::First),
            PositionStatus::WhiteWins => ShogiOutcome::Checkmate(PlayerSide::Second),
            PositionStatus::Draw => ShogiOutcome::Repetition,
        }
    }

    /// Returns legal normal move destinations from `from` (checked via `LiteLegalityChecker`).
    pub fn legal_targets_from(&self, from: ShogiSquare) -> Vec<ShogiMoveCandidate> {
        let ply = self.ply_count();
        if !self
            .piece_at(from, ply)
            .is_some_and(|p| p.side == self.turn_at(ply))
        {
            return Vec::new();
        }
        self.possible_targets_at(from, ply)
    }

    /// Returns possible normal move destinations for any piece at `ply` (including opponent pieces
    /// and historical plies).
    pub fn possible_targets_at(&self, from: ShogiSquare, ply: usize) -> Vec<ShogiMoveCandidate> {
        let base_pos = self.pos_at(ply);
        let Some(piece) = base_pos.piece_at(from.to_core()) else {
            return Vec::new();
        };
        let (pk, piece_color) = piece.to_parts();
        let core_from = from.to_core();
        let kind = ShogiPieceKind::from_core(pk);
        let side = color_to_side(piece_color);

        let mut cloned;
        let eval_pos = if base_pos.side_to_move() == piece_color {
            base_pos
        } else {
            cloned = base_pos.clone();
            cloned.side_to_move_set(piece_color);
            &cloned
        };

        let checker = LiteLegalityChecker;
        let all_legal = checker.all_legal_moves_partial(eval_pos);
        let mut out: Vec<ShogiMoveCandidate> = Vec::new();
        for mv in all_legal {
            if let Move::Normal { from: mf, to, .. } = mv {
                if mf == core_from {
                    let dst = ShogiSquare::from_core(to);
                    if !out.iter().any(|cand| cand.to == dst) {
                        out.push(ShogiMoveCandidate {
                            to: dst,
                            is_capture: eval_pos.piece_at(to).is_some(),
                            promotion: promotion_status(from, dst, kind, side),
                        });
                    }
                }
            }
        }

        // Fallback when inspecting the non-active side while the active king is in check.
        if out.is_empty() && base_pos.side_to_move() != piece_color {
            let guide = kind.movement_guide();
            let dir_mul: i8 = match side {
                PlayerSide::First => 1,
                PlayerSide::Second => -1,
            };
            for &(df, dr) in guide.steps {
                let nf = from.file as i8 + df * dir_mul;
                let nr = from.rank as i8 + dr * dir_mul;
                if let Some(dst) = (1..=9)
                    .contains(&nf)
                    .then(|| ShogiSquare::new(nf as u8, nr as u8))
                    .flatten()
                {
                    let occ = base_pos.piece_at(dst.to_core());
                    if occ.is_some_and(|p| p.to_parts().1 == piece_color) {
                        continue;
                    }
                    out.push(ShogiMoveCandidate {
                        to: dst,
                        is_capture: occ.is_some(),
                        promotion: promotion_status(from, dst, kind, side),
                    });
                }
            }
            for &(df, dr) in guide.slides {
                let mut nf = from.file as i8 + df * dir_mul;
                let mut nr = from.rank as i8 + dr * dir_mul;
                while (1..=9).contains(&nf) && (1..=9).contains(&nr) {
                    let dst = ShogiSquare {
                        file: nf as u8,
                        rank: nr as u8,
                    };
                    let occ = base_pos.piece_at(dst.to_core());
                    if occ.is_some_and(|p| p.to_parts().1 == piece_color) {
                        break;
                    }
                    out.push(ShogiMoveCandidate {
                        to: dst,
                        is_capture: occ.is_some(),
                        promotion: promotion_status(from, dst, kind, side),
                    });
                    if occ.is_some() {
                        break;
                    }
                    nf += df * dir_mul;
                    nr += dr * dir_mul;
                }
            }
        }
        out
    }

    /// Returns legal drop squares for a hand piece (`Nifu`, `Uchifuzume`, dead ranks, and check evasion enforced).
    pub fn legal_drop_squares(&self, kind: ShogiPieceKind) -> Vec<ShogiSquare> {
        let ply = self.ply_count();
        self.possible_drops_at(self.turn_at(ply), kind, ply)
    }

    /// Returns possible drop squares for `side`'s hand piece `kind` at `ply` (including opponent
    /// hand pieces and historical plies).
    pub fn possible_drops_at(
        &self,
        side: PlayerSide,
        kind: ShogiPieceKind,
        ply: usize,
    ) -> Vec<ShogiSquare> {
        let base_pos = self.pos_at(ply);
        let color = side_to_color(side);
        if base_pos
            .hand_of_a_player(color)
            .count(kind.to_core())
            .unwrap_or(0)
            == 0
        {
            return Vec::new();
        }
        let mut cloned;
        let eval_pos = if base_pos.side_to_move() == color {
            base_pos
        } else {
            cloned = base_pos.clone();
            cloned.side_to_move_set(color);
            &cloned
        };
        let piece = Piece::new(kind.to_core(), color);
        let checker = LiteLegalityChecker;
        let mut out: Vec<ShogiSquare> = checker
            .all_legal_moves_partial(eval_pos)
            .into_iter()
            .filter_map(|mv| match mv {
                Move::Drop { piece: mp, to } if mp == piece => Some(ShogiSquare::from_core(to)),
                _ => None,
            })
            .collect();

        // Fallback when inspecting the non-active side while the active king is in check.
        if out.is_empty() && base_pos.side_to_move() != color {
            for file in 1..=9u8 {
                if kind == ShogiPieceKind::Pawn {
                    let has_friendly_pawn = (1..=9u8).any(|r| {
                        base_pos
                            .piece_at(ShogiSquare { file, rank: r }.to_core())
                            .is_some_and(|p| p.to_parts() == (PieceKind::Pawn, color))
                    });
                    if has_friendly_pawn {
                        continue;
                    }
                }
                for rank in 1..=9u8 {
                    let dead_rank = match (side, kind) {
                        (PlayerSide::First, ShogiPieceKind::Pawn | ShogiPieceKind::Lance) => {
                            rank == 1
                        }
                        (PlayerSide::First, ShogiPieceKind::Knight) => rank <= 2,
                        (PlayerSide::Second, ShogiPieceKind::Pawn | ShogiPieceKind::Lance) => {
                            rank == 9
                        }
                        (PlayerSide::Second, ShogiPieceKind::Knight) => rank >= 8,
                        _ => false,
                    };
                    if dead_rank {
                        continue;
                    }
                    let sq = ShogiSquare { file, rank };
                    if base_pos.piece_at(sq.to_core()).is_none() {
                        out.push(sq);
                    }
                }
            }
        }
        out
    }

    /// Applies a USI move (`"7g7f"`, `"8h2b+"`, `"P*5e"`) with full legality checking.
    pub fn apply_usi(&mut self, usi_str: &str) -> Result<(), ShogiError> {
        let trimmed = usi_str.trim();
        let mv = Move::from_usi(trimmed)
            .map_err(|e| ShogiError::InvalidUsi(format!("{trimmed}: {e:?}")))?;
        let mut next = self.pos_at(self.ply_count()).clone();
        let checker = LiteLegalityChecker;
        checker
            .is_legal_partial(&next, mv)
            .map_err(|e| ShogiError::IllegalMove(format!("{trimmed}: {e:?}")))?;

        let (from_sq, to_sq, is_cap) = match mv {
            Move::Normal { from, to, .. } => (
                Some(ShogiSquare::from_core(from)),
                ShogiSquare::from_core(to),
                next.piece_at(to).is_some(),
            ),
            Move::Drop { to, .. } => (None, ShogiSquare::from_core(to), false),
        };

        next.make_move(mv)
            .ok_or_else(|| ShogiError::IllegalMove(format!("engine rejected {trimmed}")))?;

        self.positions.push(next);
        self.usi_moves.push(mv.to_usi_owned());
        self.last_move_to.push(Some((from_sq, to_sq)));
        self.last_capture.push(is_cap);
        Ok(())
    }

    /// Exports the game to human-readable KIF notation.
    pub fn to_kif(&self, sente: &str, gote: &str) -> String {
        let mut out = format!(
            "# ---- Kiban Desktop KIF ----\n先手：{sente}\n後手：{gote}\n手数----指手---------消費時間--\n"
        );
        for (i, usi) in self.usi_moves.iter().enumerate() {
            let num = i + 1;
            let mv_label = self.format_kif_move(i, usi);
            out.push_str(&format!("{num:>4} {mv_label:<14} ( 0:00/00:00:00)\n"));
        }
        out
    }

    fn format_kif_move(&self, ply: usize, usi: &str) -> String {
        let Ok(mv) = Move::from_usi(usi) else {
            return usi.to_owned();
        };
        let to = ShogiSquare::from_core(mv.to());
        let fw_file = fullwidth_digit(to.file);
        let rk_kanji = ShogiSquare::rank_kanji(to.rank);
        match mv {
            Move::Drop { piece, .. } => {
                let kind = ShogiPieceKind::from_core(piece.to_parts().0);
                format!("{fw_file}{rk_kanji}{}打", kind.kanji_short())
            }
            Move::Normal { from, promote, .. } => {
                let fr = ShogiSquare::from_core(from);
                let kind_lbl = self
                    .piece_at(fr, ply)
                    .map(|p| p.kind.kanji_short())
                    .unwrap_or("駒");
                let promo = if promote { "成" } else { "" };
                format!(
                    "{fw_file}{rk_kanji}{kind_lbl}{promo}({}{})",
                    fr.file, fr.rank
                )
            }
        }
    }
}

fn fullwidth_digit(d: u8) -> char {
    match d {
        1 => '１',
        2 => '２',
        3 => '３',
        4 => '４',
        5 => '５',
        6 => '６',
        7 => '７',
        8 => '８',
        9 => '９',
        _ => '?',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startpos_sfen_and_opening_exchange_with_drop() {
        let mut game = ShogiMatchState::new_startpos();
        assert_eq!(game.current_sfen(), SHOGI_STARTPOS_SFEN);
        for mv in ["7g7f", "3c3d", "8h2b+", "3a2b", "B*5e"] {
            game.apply_usi(mv).expect("legal shogi move");
        }
        let sfen = game.current_sfen();
        assert!(sfen.contains('B'));
        let kif = game.to_kif("Sente", "Gote");
        assert!(kif.contains("先手：Sente"));
        assert!(kif.contains("角打"));
    }

    #[test]
    fn nifu_double_pawn_drop_is_rejected() {
        // Sente already has a pawn on file 7 (7g), so P*7e must be illegal
        let mut game = ShogiMatchState::from_sfen("4k4/9/9/9/9/9/2P6/9/4K4 b P 1").unwrap();
        let legal_drops = game.legal_drop_squares(ShogiPieceKind::Pawn);
        assert!(!legal_drops.contains(&ShogiSquare::new(7, 5).unwrap()));
        assert!(game.apply_usi("P*7e").is_err());
    }

    #[test]
    fn uchifuzume_pawn_drop_mate_is_rejected() {
        // Classic Uchifuzume shape: Gote king trapped at 5a by Sente gold at 5c / rooks? Use simple boxed king at 1a with Sente gold 2b
        let game = ShogiMatchState::from_sfen("k8/1G7/9/9/9/9/9/9/4K4 b P 1").unwrap();
        let drops = game.legal_drop_squares(ShogiPieceKind::Pawn);
        // Dropping P*9b delivers immediate checkmate to king at 9a (defended by gold at 8b) -> forbidden!
        assert!(!drops.contains(&ShogiSquare::new(9, 2).unwrap()));
    }

    #[test]
    fn promotion_optional_vs_mandatory() {
        let from_4d = ShogiSquare::new(4, 4).unwrap();
        let to_4c = ShogiSquare::new(4, 3).unwrap();
        assert_eq!(
            promotion_status(from_4d, to_4c, ShogiPieceKind::Pawn, PlayerSide::First),
            PromotionRule::Optional
        );
        let from_4b = ShogiSquare::new(4, 2).unwrap();
        let to_4a = ShogiSquare::new(4, 1).unwrap();
        assert_eq!(
            promotion_status(from_4b, to_4a, ShogiPieceKind::Pawn, PlayerSide::First),
            PromotionRule::Mandatory
        );
        let from_2d = ShogiSquare::new(2, 4).unwrap();
        let to_3b = ShogiSquare::new(3, 2).unwrap();
        assert_eq!(
            promotion_status(from_2d, to_3b, ShogiPieceKind::Knight, PlayerSide::First),
            PromotionRule::Mandatory
        );
        assert_eq!(
            promotion_status(from_4d, to_4c, ShogiPieceKind::Gold, PlayerSide::First),
            PromotionRule::Forbidden
        );
    }

    #[test]
    fn possible_targets_and_drops_work_for_opponent_and_historical_ply() {
        let game = ShogiMatchState::from_sfen_and_usi("startpos", "7g7f 3c3d 8h2b+ 3a2b B*5e")
            .expect("valid opening");
        // Now it's Gote's turn; inspect Sente's Bishop on 5e (opponent of side-to-move)
        let b5e = ShogiSquare::new(5, 5).unwrap();
        let targets = game.possible_targets_at(b5e, game.ply_count());
        assert!(targets
            .iter()
            .any(|c| c.to == ShogiSquare::new(2, 2).unwrap() && c.is_capture)); // 2b capture
        assert!(targets
            .iter()
            .any(|c| c.to == ShogiSquare::new(7, 3).unwrap() && c.is_capture)); // 7c pawn capture (blocks 8b)

        // Also test inspecting Gote's Bishop in hand at current ply
        let drops =
            game.possible_drops_at(PlayerSide::Second, ShogiPieceKind::Bishop, game.ply_count());
        assert!(drops.contains(&ShogiSquare::new(3, 6).unwrap()));
        assert!(!drops.contains(&ShogiSquare::new(5, 5).unwrap())); // occupied

        // Historical ply 0: inspect Gote pawn 3c
        let p3c = ShogiSquare::new(3, 3).unwrap();
        let hist = game.possible_targets_at(p3c, 0);
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].to, ShogiSquare::new(3, 4).unwrap());
    }
}
