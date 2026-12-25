use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiban_chess::{ChessMatchState, ChessRole, ChessSquare};
use kiban_types::{ChessPieceStyle, PlayerSide};

use crate::assets::SvgAssetCache;

/// Input state for rendering an interactive 8x8 Chess board.
pub struct ChessBoardInput<'a> {
    pub state: &'a ChessMatchState,
    pub view_ply: usize,
    pub orientation: PlayerSide,
    pub style: ChessPieceStyle,
    pub interactive: bool,
    pub selected: &'a mut Option<ChessSquare>,
    pub pending_promotion: &'a mut Option<(ChessSquare, ChessSquare)>,
    pub arrows: &'a mut Vec<(ChessSquare, ChessSquare)>,
    pub arrow_drag_start: &'a mut Option<ChessSquare>,
}

/// Action emitted when the player completes a legal Chess move on the board.
#[derive(Debug, Clone)]
pub struct ChessBoardOutput {
    pub submitted_uci: Option<String>,
}

pub fn draw_chess_board(
    ui: &mut Ui,
    cache: &mut SvgAssetCache,
    input: ChessBoardInput<'_>,
) -> ChessBoardOutput {
    let mut output = ChessBoardOutput {
        submitted_uci: None,
    };
    let available = ui.available_size();
    let side_px = available.x.min(available.y).max(240.0);
    let sq_px = side_px / 8.0;
    let (board_rect, response) =
        ui.allocate_exact_size(Vec2::splat(side_px), Sense::click_and_drag());
    let painter = ui.painter_at(board_rect);

    let light_sq = Color32::from_rgb(240, 217, 181);
    let dark_sq = Color32::from_rgb(181, 136, 99);
    let last_light = Color32::from_rgb(205, 210, 106);
    let last_dark = Color32::from_rgb(170, 162, 58);
    let sel_color = Color32::from_rgba_unmultiplied(20, 85, 30, 128);

    let last_mv = input.state.last_move_at(input.view_ply);
    let check_sq = input.state.king_square_in_check(input.view_ply);
    let is_live = input.view_ply == input.state.ply_count();
    let legal_targets = if input.interactive && is_live {
        input
            .selected
            .map(|s| input.state.legal_targets_from(s))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let sprite_px = (sq_px as u32).clamp(32, 160);

    for row in 0..8u8 {
        for col in 0..8u8 {
            let (file, rank) = match input.orientation {
                PlayerSide::First => (col, 7 - row),
                PlayerSide::Second => (7 - col, row),
            };
            let sq = ChessSquare::new(file, rank).expect("0..8");
            let rect = Rect::from_min_size(
                Pos2::new(
                    board_rect.left() + col as f32 * sq_px,
                    board_rect.top() + row as f32 * sq_px,
                ),
                Vec2::splat(sq_px),
            );
            let is_light = (file + rank) % 2 == 1;
            let is_last = last_mv.is_some_and(|(f, t)| f == sq || t == sq);
            let bg = match (is_light, is_last) {
                (true, false) => light_sq,
                (false, false) => dark_sq,
                (true, true) => last_light,
                (false, true) => last_dark,
            };
            painter.rect_filled(rect, 0.0, bg);

            if *input.selected == Some(sq) {
                painter.rect_filled(rect, 0.0, sel_color);
            }
            if check_sq == Some(sq) {
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(220, 40, 40, 140));
            }

            // Rank & file edge labels
            let label_color = if is_light { dark_sq } else { light_sq };
            if col == 0 {
                painter.text(
                    rect.left_top() + Vec2::new(3.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    (b'1' + rank) as char,
                    egui::FontId::proportional((sq_px * 0.18).max(10.0)),
                    label_color,
                );
            }
            if row == 7 {
                painter.text(
                    rect.right_bottom() - Vec2::new(3.0, 1.0),
                    egui::Align2::RIGHT_BOTTOM,
                    (b'a' + file) as char,
                    egui::FontId::proportional((sq_px * 0.18).max(10.0)),
                    label_color,
                );
            }

            // Piece SVG texture
            if let Some(piece) = input.state.piece_at(sq, input.view_ply) {
                let key = piece.asset_key();
                if let Some(tex) = cache.get_chess_texture(ui.ctx(), input.style, &key, sprite_px) {
                    painter.image(
                        tex.id(),
                        rect.shrink(sq_px * 0.04),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }

            // Legal move hints
            if let Some(cand) = legal_targets.iter().find(|c| c.to == sq) {
                if cand.is_capture {
                    painter.rect_stroke(
                        rect.shrink(sq_px * 0.06),
                        sq_px * 0.15,
                        Stroke::new(3.0, Color32::from_rgba_unmultiplied(20, 110, 40, 180)),
                        StrokeKind::Inside,
                    );
                } else {
                    painter.circle_filled(
                        rect.center(),
                        sq_px * 0.16,
                        Color32::from_rgba_unmultiplied(20, 110, 40, 150),
                    );
                }
            }
        }
    }

    // Draw planning arrows (right-click drag)
    let sq_center = |sq: ChessSquare| -> Pos2 {
        let (col, row) = match input.orientation {
            PlayerSide::First => (sq.file, 7 - sq.rank),
            PlayerSide::Second => (7 - sq.file, sq.rank),
        };
        Pos2::new(
            board_rect.left() + (col as f32 + 0.5) * sq_px,
            board_rect.top() + (row as f32 + 0.5) * sq_px,
        )
    };
    for &(from, to) in input.arrows.iter() {
        draw_arrow(
            &painter,
            sq_center(from),
            sq_center(to),
            Color32::from_rgba_unmultiplied(230, 130, 20, 190),
            sq_px * 0.12,
        );
    }

    let pos_to_sq = |pos: Pos2| -> Option<ChessSquare> {
        if !board_rect.contains(pos) {
            return None;
        }
        let col = ((pos.x - board_rect.left()) / sq_px) as u8;
        let row = ((pos.y - board_rect.top()) / sq_px) as u8;
        if col >= 8 || row >= 8 {
            return None;
        }
        let (file, rank) = match input.orientation {
            PlayerSide::First => (col, 7 - row),
            PlayerSide::Second => (7 - col, row),
        };
        ChessSquare::new(file, rank)
    };

    // Right-click arrow gestures
    if response.drag_started_by(egui::PointerButton::Secondary) {
        *input.arrow_drag_start = response.interact_pointer_pos().and_then(pos_to_sq);
    }
    if response.drag_stopped_by(egui::PointerButton::Secondary) {
        if let (Some(start), Some(end)) = (
            input.arrow_drag_start.take(),
            response.interact_pointer_pos().and_then(pos_to_sq),
        ) {
            if start == end {
                input.arrows.clear();
            } else if let Some(idx) = input.arrows.iter().position(|a| *a == (start, end)) {
                input.arrows.remove(idx);
            } else {
                input.arrows.push((start, end));
            }
        }
    }

    // Left-click move interaction
    if input.interactive && is_live && input.pending_promotion.is_none() && response.clicked() {
        if let Some(clicked) = response.interact_pointer_pos().and_then(pos_to_sq) {
            input.arrows.clear();
            if let Some(from) = *input.selected {
                if let Some(cand) = legal_targets.iter().find(|c| c.to == clicked) {
                    if cand.requires_promotion {
                        *input.pending_promotion = Some((from, clicked));
                    } else if let Ok(uci) = input.state.validate_move_uci(from, clicked, None) {
                        output.submitted_uci = Some(uci);
                    }
                    *input.selected = None;
                } else if input
                    .state
                    .piece_at(clicked, input.view_ply)
                    .is_some_and(|p| p.side == input.state.turn())
                {
                    *input.selected = Some(clicked);
                } else {
                    *input.selected = None;
                }
            } else if input
                .state
                .piece_at(clicked, input.view_ply)
                .is_some_and(|p| p.side == input.state.turn())
            {
                *input.selected = Some(clicked);
            }
        }
    }

    // Promotion modal overlay
    if let Some((from, to)) = *input.pending_promotion {
        egui::Window::new("Promoción")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.label("Elegí la pieza de coronación:");
                ui.horizontal(|ui| {
                    for (role, lbl) in [
                        (ChessRole::Queen, "Dama (Q)"),
                        (ChessRole::Rook, "Torre (R)"),
                        (ChessRole::Bishop, "Alfil (B)"),
                        (ChessRole::Knight, "Caballo (N)"),
                    ] {
                        if ui.button(lbl).clicked() {
                            if let Ok(uci) = input.state.validate_move_uci(from, to, Some(role)) {
                                output.submitted_uci = Some(uci);
                            }
                            *input.pending_promotion = None;
                        }
                    }
                    if ui.button("Cancelar").clicked() {
                        *input.pending_promotion = None;
                    }
                });
            });
    }

    output
}

fn draw_arrow(painter: &egui::Painter, from: Pos2, to: Pos2, color: Color32, width: f32) {
    let dir = (to - from).normalized();
    let head = to - dir * width * 1.8;
    painter.line_segment([from, head], Stroke::new(width, color));
    let perp = Vec2::new(-dir.y, dir.x);
    let left = head + perp * width * 1.3;
    let right = head - perp * width * 1.3;
    painter.add(egui::Shape::convex_polygon(
        vec![to, left, right],
        color,
        Stroke::NONE,
    ));
}
