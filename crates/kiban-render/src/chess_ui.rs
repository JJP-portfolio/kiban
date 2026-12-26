use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiban_chess::{ChessMatchState, ChessRole, ChessSquare};
use kiban_types::{ChessPieceStyle, PlayerSide};

use crate::assets::SvgAssetCache;
use crate::theme::HydePalette;

/// Input state for rendering an interactive 8x8 Chess board (Click-to-Move + Drag-and-Drop).
pub struct ChessBoardInput<'a> {
    pub state: &'a ChessMatchState,
    pub view_ply: usize,
    pub orientation: PlayerSide,
    pub style: ChessPieceStyle,
    pub palette: &'a HydePalette,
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
    let frame_pad = 8.0;
    let side_px = (available.x.min(available.y) - frame_pad * 2.0 - 8.0).max(240.0);
    let sq_px = side_px / 8.0;

    let offset_x = ((available.x - (side_px + frame_pad * 2.0)) * 0.5).max(0.0);
    let offset_y = ((available.y - (side_px + frame_pad * 2.0)) * 0.5).max(0.0);
    let (outer_rect, _) =
        ui.allocate_exact_size(available.max(Vec2::splat(side_px)), Sense::hover());
    let board_origin = Pos2::new(
        outer_rect.left() + offset_x + frame_pad,
        outer_rect.top() + offset_y + frame_pad,
    );
    let board_rect = Rect::from_min_size(board_origin, Vec2::splat(side_px));
    let response = ui.interact(
        board_rect,
        ui.scope_id().with("kiban_chess_board"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(outer_rect);

    // Outer tactile HyDE-harmonized frame
    let frame_rect = board_rect.expand(frame_pad);
    painter.rect_filled(
        frame_rect,
        input.palette.corner_radius as f32,
        input.palette.chess_frame,
    );
    painter.rect_stroke(
        frame_rect,
        input.palette.corner_radius as f32,
        Stroke::new(1.5, input.palette.border_subtle),
        StrokeKind::Inside,
    );

    let light_sq = input.palette.chess_light;
    let dark_sq = input.palette.chess_dark;
    let last_light = Color32::from_rgb(205, 206, 118);
    let last_dark = Color32::from_rgb(166, 162, 74);
    let sel_color = Color32::from_rgba_unmultiplied(
        input.palette.accent_primary.r(),
        input.palette.accent_primary.g(),
        input.palette.accent_primary.b(),
        140,
    );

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

    let dragging_primary = input.interactive
        && is_live
        && input.pending_promotion.is_none()
        && response.dragged_by(egui::PointerButton::Primary);
    let dragged_from = if dragging_primary {
        *input.selected
    } else {
        None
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
                painter.rect_filled(
                    rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(
                        input.palette.danger.r(),
                        input.palette.danger.g(),
                        input.palette.danger.b(),
                        155,
                    ),
                );
            }

            let label_color = if is_light { dark_sq } else { light_sq };
            if col == 0 {
                painter.text(
                    rect.left_top() + Vec2::new(3.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    (b'1' + rank) as char,
                    egui::FontId::monospace((sq_px * 0.17).max(10.0)),
                    label_color,
                );
            }
            if row == 7 {
                painter.text(
                    rect.right_bottom() - Vec2::new(3.0, 1.0),
                    egui::Align2::RIGHT_BOTTOM,
                    (b'a' + file) as char,
                    egui::FontId::monospace((sq_px * 0.17).max(10.0)),
                    label_color,
                );
            }

            if let Some(piece) = input.state.piece_at(sq, input.view_ply) {
                let key = piece.asset_key();
                if let Some(tex) = cache.get_chess_texture(ui.ctx(), input.style, &key, sprite_px) {
                    let tint = if dragged_from == Some(sq) {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 95)
                    } else {
                        Color32::WHITE
                    };
                    painter.image(
                        tex.id(),
                        rect.shrink(sq_px * 0.04),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }
            }

            if let Some(cand) = legal_targets.iter().find(|c| c.to == sq) {
                let hint = Color32::from_rgba_unmultiplied(
                    input.palette.accent_primary.r(),
                    input.palette.accent_primary.g(),
                    input.palette.accent_primary.b(),
                    195,
                );
                if cand.is_capture {
                    painter.rect_stroke(
                        rect.shrink(sq_px * 0.06),
                        sq_px * 0.18,
                        Stroke::new(3.5, hint),
                        StrokeKind::Inside,
                    );
                } else {
                    painter.circle_filled(rect.center(), sq_px * 0.15, hint);
                }
            }
        }
    }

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
            Color32::from_rgba_unmultiplied(
                input.palette.warning.r(),
                input.palette.warning.g(),
                input.palette.warning.b(),
                195,
            ),
            sq_px * 0.11,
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

    // Primary Drag-and-Drop start
    if input.interactive
        && is_live
        && input.pending_promotion.is_none()
        && response.drag_started_by(egui::PointerButton::Primary)
    {
        if let Some(start) = ui
            .ctx()
            .input(|i| i.pointer.press_origin())
            .and_then(pos_to_sq)
        {
            if input
                .state
                .piece_at(start, input.view_ply)
                .is_some_and(|p| p.side == input.state.turn())
            {
                input.arrows.clear();
                *input.selected = Some(start);
            }
        }
    }

    // Floating sprite following pointer during drag
    if let (Some(from_sq), Some(pointer_pos)) = (dragged_from, ui.ctx().pointer_interact_pos()) {
        if let Some(piece) = input.state.piece_at(from_sq, input.view_ply) {
            let key = piece.asset_key();
            if let Some(tex) = cache.get_chess_texture(ui.ctx(), input.style, &key, sprite_px) {
                let float_rect = Rect::from_center_size(pointer_pos, Vec2::splat(sq_px * 1.08));
                ui.ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::unique("chess_drag_ghost"),
                    ))
                    .image(
                        tex.id(),
                        float_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
            }
        }
    }

    // Primary Drag-and-Drop drop
    if input.interactive
        && is_live
        && input.pending_promotion.is_none()
        && response.drag_stopped_by(egui::PointerButton::Primary)
    {
        if let (Some(from), Some(drop_sq)) = (
            *input.selected,
            response.interact_pointer_pos().and_then(pos_to_sq),
        ) {
            if drop_sq != from {
                let drop_targets = input.state.legal_targets_from(from);
                if let Some(cand) = drop_targets.iter().find(|c| c.to == drop_sq) {
                    if cand.requires_promotion {
                        *input.pending_promotion = Some((from, drop_sq));
                    } else if let Ok(uci) = input.state.validate_move_uci(from, drop_sq, None) {
                        output.submitted_uci = Some(uci);
                    }
                    *input.selected = None;
                } else if input
                    .state
                    .piece_at(drop_sq, input.view_ply)
                    .is_some_and(|p| p.side == input.state.turn())
                {
                    *input.selected = Some(drop_sq);
                } else {
                    *input.selected = None;
                }
            }
        }
    }

    // Left-click move interaction (preserved seamlessly alongside drag)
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
        egui::Window::new("Coronación")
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
