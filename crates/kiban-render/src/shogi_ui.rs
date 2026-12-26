use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiban_shogi::{PromotionRule, ShogiMatchState, ShogiPiece, ShogiPieceKind, ShogiSquare};
use kiban_types::{PlayerSide, ShogiPieceStyle};

use crate::assets::SvgAssetCache;
use crate::theme::HydePalette;

/// Active player selection on either the 9x9 board or a Komadai drop tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShogiSelection {
    Board(ShogiSquare),
    Hand(ShogiPieceKind),
}

pub struct ShogiBoardInput<'a> {
    pub state: &'a ShogiMatchState,
    pub view_ply: usize,
    pub orientation: PlayerSide,
    pub style: ShogiPieceStyle,
    pub palette: &'a HydePalette,
    pub show_move_guide: bool,
    pub interactive: bool,
    pub selected: &'a mut Option<ShogiSelection>,
    pub pending_promotion: &'a mut Option<(ShogiSquare, ShogiSquare)>,
}

#[derive(Debug, Clone)]
pub struct ShogiBoardOutput {
    pub submitted_usi: Option<String>,
}

pub fn draw_shogi_board(
    ui: &mut Ui,
    cache: &mut SvgAssetCache,
    input: ShogiBoardInput<'_>,
) -> ShogiBoardOutput {
    let mut output = ShogiBoardOutput {
        submitted_usi: None,
    };
    let is_live = input.view_ply == input.state.ply_count();
    let top_side = input.orientation.opposite();
    let bottom_side = input.orientation;

    let avail = ui.available_size();
    let tray_h = 46.0;
    let gap = 8.0;
    let frame_pad = 8.0;
    let board_side = (avail.x - frame_pad * 2.0 - 16.0)
        .min(avail.y - tray_h * 2.0 - gap * 2.0 - frame_pad * 2.0 - 8.0)
        .max(240.0);
    let total_w = board_side + frame_pad * 2.0;
    let total_h = tray_h * 2.0 + gap * 2.0 + board_side + frame_pad * 2.0;
    let offset_x = ((avail.x - total_w) * 0.5).max(0.0);
    let offset_y = ((avail.y - total_h) * 0.5).max(0.0);

    let cell_w = board_side / 9.0;
    let cell_h = board_side / 9.0;
    let sprite_px = (cell_w as u32).clamp(28, 140);

    let (outer_rect, _) = ui.allocate_exact_size(
        Vec2::new(avail.x.max(total_w), avail.y.max(total_h)),
        Sense::hover(),
    );
    let start_x = outer_rect.left() + offset_x;
    let start_y = outer_rect.top() + offset_y;

    let top_tray_rect =
        Rect::from_min_size(Pos2::new(start_x, start_y), Vec2::new(total_w, tray_h));
    let board_frame_rect = Rect::from_min_size(
        Pos2::new(start_x, start_y + tray_h + gap),
        Vec2::splat(total_w),
    );
    let board_rect = board_frame_rect.shrink(frame_pad);
    let bot_tray_rect = Rect::from_min_size(
        Pos2::new(start_x, board_frame_rect.bottom() + gap),
        Vec2::new(total_w, tray_h),
    );

    let allow_top_hand_click = input.interactive && is_live && top_side == input.state.turn();
    draw_komadai_tray(
        ui,
        top_tray_rect,
        cache,
        input.state,
        input.view_ply,
        input.style,
        input.palette,
        top_side,
        allow_top_hand_click,
        input.selected,
    );

    let response = ui.interact(
        board_rect,
        ui.scope_id().with("kiban_shogi_board"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(board_frame_rect.expand(2.0));

    // Traditional Kaya wood board surface framed harmoniously with HyDE
    let wood_bg = input.palette.shogi_wood;
    let wood_border = input.palette.shogi_frame;
    let line_color = Color32::from_rgb(65, 42, 20);
    let last_hi = Color32::from_rgba_unmultiplied(238, 180, 40, 130);
    let sel_hi = Color32::from_rgba_unmultiplied(
        input.palette.accent_primary.r(),
        input.palette.accent_primary.g(),
        input.palette.accent_primary.b(),
        130,
    );

    painter.rect_filled(
        board_frame_rect,
        input.palette.corner_radius as f32,
        wood_border,
    );
    painter.rect_stroke(
        board_frame_rect,
        input.palette.corner_radius as f32,
        Stroke::new(1.5, input.palette.border_subtle),
        StrokeKind::Inside,
    );
    painter.rect_filled(board_rect, 2.0, wood_bg);

    let grid_to_sq = |col: u8, row: u8| -> Option<ShogiSquare> {
        if col >= 9 || row >= 9 {
            return None;
        }
        let (file, rank) = match input.orientation {
            PlayerSide::First => (9 - col, row + 1),
            PlayerSide::Second => (col + 1, 9 - row),
        };
        ShogiSquare::new(file, rank)
    };
    let pos_to_sq = |pos: Pos2| -> Option<ShogiSquare> {
        if !board_rect.contains(pos) {
            return None;
        }
        let col = ((pos.x - board_rect.left()) / cell_w) as u8;
        let row = ((pos.y - board_rect.top()) / cell_h) as u8;
        grid_to_sq(col, row)
    };

    // Primary Drag start on board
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
                *input.selected = Some(ShogiSelection::Board(start));
            }
        }
    }

    let legal_normal = if input.interactive && is_live {
        match *input.selected {
            Some(ShogiSelection::Board(sq)) => input.state.legal_targets_from(sq),
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let legal_drops = if input.interactive && is_live {
        match *input.selected {
            Some(ShogiSelection::Hand(kind)) => input.state.legal_drop_squares(kind),
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };

    let last_mv = input.state.last_move_at(input.view_ply);
    let dragging_primary = input.interactive
        && is_live
        && input.pending_promotion.is_none()
        && ui.ctx().input(|i| i.pointer.primary_down())
        && input.selected.is_some();
    let dragged_board_sq = if dragging_primary && response.dragged_by(egui::PointerButton::Primary)
    {
        match *input.selected {
            Some(ShogiSelection::Board(sq)) => Some(sq),
            _ => None,
        }
    } else {
        None
    };

    let guide_squares = if input.show_move_guide {
        if let Some(ShogiSelection::Board(sel_sq)) = *input.selected {
            if let Some(piece) = input.state.piece_at(sel_sq, input.view_ply) {
                compute_guide_squares(sel_sq, piece)
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // Cells & highlights
    for row in 0..9u8 {
        for col in 0..9u8 {
            let sq = grid_to_sq(col, row).expect("0..9");
            let rect = Rect::from_min_size(
                Pos2::new(
                    board_rect.left() + col as f32 * cell_w,
                    board_rect.top() + row as f32 * cell_h,
                ),
                Vec2::new(cell_w, cell_h),
            );
            if let Some((from_opt, to_sq)) = last_mv {
                if to_sq == sq || from_opt == Some(sq) {
                    painter.rect_filled(rect, 0.0, last_hi);
                }
            }
            if *input.selected == Some(ShogiSelection::Board(sq)) {
                painter.rect_filled(rect, 0.0, sel_hi);
            }
            if guide_squares.contains(&sq) {
                painter.rect_filled(
                    rect.shrink(3.0),
                    4.0,
                    Color32::from_rgba_unmultiplied(40, 120, 210, 48),
                );
            }

            painter.rect_stroke(rect, 0.0, Stroke::new(1.0, line_color), StrokeKind::Inside);

            if let Some(piece) = input.state.piece_at(sq, input.view_ply) {
                let display_side = if input.orientation == PlayerSide::First {
                    piece.side
                } else {
                    piece.side.opposite()
                };
                let display_piece = ShogiPiece {
                    side: display_side,
                    kind: piece.kind,
                };
                let key = display_piece.asset_key();
                if let Some(tex) = cache.get_shogi_texture(ui.ctx(), input.style, &key, sprite_px) {
                    let tint = if dragged_board_sq == Some(sq) {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 95)
                    } else {
                        Color32::WHITE
                    };
                    painter.image(
                        tex.id(),
                        rect.shrink(cell_w * 0.04),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }
            }

            if let Some(cand) = legal_normal.iter().find(|c| c.to == sq) {
                if cand.is_capture {
                    painter.rect_stroke(
                        rect.shrink(3.0),
                        4.0,
                        Stroke::new(2.5, Color32::from_rgba_unmultiplied(180, 35, 35, 200)),
                        StrokeKind::Inside,
                    );
                } else {
                    painter.circle_filled(
                        rect.center(),
                        cell_w * 0.14,
                        Color32::from_rgba_unmultiplied(24, 110, 48, 175),
                    );
                }
            }

            if legal_drops.contains(&sq) {
                painter.circle_filled(
                    rect.center(),
                    cell_w * 0.12,
                    Color32::from_rgba_unmultiplied(30, 95, 195, 165),
                );
            }

            if row == 0 {
                painter.text(
                    rect.center_top() + Vec2::new(0.0, 1.0),
                    egui::Align2::CENTER_TOP,
                    sq.file.to_string(),
                    egui::FontId::monospace((cell_w * 0.17).max(9.0)),
                    Color32::from_rgb(90, 56, 24),
                );
            }
            if col == 8 {
                painter.text(
                    rect.right_center() - Vec2::new(2.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    ShogiSquare::rank_kanji(sq.rank),
                    egui::FontId::proportional((cell_w * 0.17).max(9.0)),
                    Color32::from_rgb(90, 56, 24),
                );
            }
        }
    }

    // Hoshi star dots delimiting promotion zones
    for &(hc, hr) in &[(3.0f32, 3.0f32), (6.0, 3.0), (3.0, 6.0), (6.0, 6.0)] {
        painter.circle_filled(
            Pos2::new(
                board_rect.left() + hc * cell_w,
                board_rect.top() + hr * cell_h,
            ),
            (cell_w * 0.06).max(2.5),
            line_color,
        );
    }

    // Floating sprite while dragging a board piece
    if let (Some(sel_sq), Some(pointer_pos)) = (dragged_board_sq, ui.ctx().pointer_interact_pos()) {
        if let Some(piece) = input.state.piece_at(sel_sq, input.view_ply) {
            let display_side = if input.orientation == PlayerSide::First {
                piece.side
            } else {
                piece.side.opposite()
            };
            let key = ShogiPiece {
                side: display_side,
                kind: piece.kind,
            }
            .asset_key();
            if let Some(tex) = cache.get_shogi_texture(ui.ctx(), input.style, &key, sprite_px) {
                let float_rect = Rect::from_center_size(pointer_pos, Vec2::splat(cell_w * 1.08));
                ui.ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::unique("shogi_drag_ghost"),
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

    // Drag-and-Drop release (supports both board->board and Komadai->board)
    let pointer_released = ui.ctx().input(|i| i.pointer.primary_released());
    if input.interactive
        && is_live
        && input.pending_promotion.is_none()
        && (response.drag_stopped_by(egui::PointerButton::Primary) || pointer_released)
    {
        if let Some(drop_sq) = ui.ctx().pointer_interact_pos().and_then(pos_to_sq) {
            match *input.selected {
                Some(ShogiSelection::Board(from)) if drop_sq != from => {
                    let targets = input.state.legal_targets_from(from);
                    if let Some(cand) = targets.iter().find(|c| c.to == drop_sq) {
                        match cand.promotion {
                            PromotionRule::Forbidden => {
                                output.submitted_usi =
                                    Some(format!("{}{}", from.to_usi(), drop_sq.to_usi()));
                            }
                            PromotionRule::Mandatory => {
                                output.submitted_usi =
                                    Some(format!("{}{}+", from.to_usi(), drop_sq.to_usi()));
                            }
                            PromotionRule::Optional => {
                                *input.pending_promotion = Some((from, drop_sq));
                            }
                        }
                        *input.selected = None;
                    }
                }
                Some(ShogiSelection::Hand(kind)) => {
                    let drops = input.state.legal_drop_squares(kind);
                    if drops.contains(&drop_sq) {
                        if let Some(ch) = kind.usi_drop_char() {
                            output.submitted_usi = Some(format!("{ch}*{}", drop_sq.to_usi()));
                        }
                        *input.selected = None;
                    }
                }
                _ => {}
            }
        }
    }

    // Board click-to-move handling
    if input.interactive && is_live && input.pending_promotion.is_none() && response.clicked() {
        if let Some(clicked) = response.interact_pointer_pos().and_then(pos_to_sq) {
            match *input.selected {
                Some(ShogiSelection::Hand(kind)) => {
                    if legal_drops.contains(&clicked) {
                        if let Some(ch) = kind.usi_drop_char() {
                            output.submitted_usi = Some(format!("{ch}*{}", clicked.to_usi()));
                        }
                        *input.selected = None;
                    } else if input
                        .state
                        .piece_at(clicked, input.view_ply)
                        .is_some_and(|p| p.side == input.state.turn())
                    {
                        *input.selected = Some(ShogiSelection::Board(clicked));
                    } else {
                        *input.selected = None;
                    }
                }
                Some(ShogiSelection::Board(from)) => {
                    if let Some(cand) = legal_normal.iter().find(|c| c.to == clicked) {
                        match cand.promotion {
                            PromotionRule::Forbidden => {
                                output.submitted_usi =
                                    Some(format!("{}{}", from.to_usi(), clicked.to_usi()));
                            }
                            PromotionRule::Mandatory => {
                                output.submitted_usi =
                                    Some(format!("{}{}+", from.to_usi(), clicked.to_usi()));
                            }
                            PromotionRule::Optional => {
                                *input.pending_promotion = Some((from, clicked));
                            }
                        }
                        *input.selected = None;
                    } else if input
                        .state
                        .piece_at(clicked, input.view_ply)
                        .is_some_and(|p| p.side == input.state.turn())
                    {
                        *input.selected = Some(ShogiSelection::Board(clicked));
                    } else {
                        *input.selected = None;
                    }
                }
                None => {
                    if input
                        .state
                        .piece_at(clicked, input.view_ply)
                        .is_some_and(|p| p.side == input.state.turn())
                    {
                        *input.selected = Some(ShogiSelection::Board(clicked));
                    }
                }
            }
        }
    }

    let allow_hand_click = input.interactive && is_live && bottom_side == input.state.turn();
    draw_komadai_tray(
        ui,
        bot_tray_rect,
        cache,
        input.state,
        input.view_ply,
        input.style,
        input.palette,
        bottom_side,
        allow_hand_click,
        input.selected,
    );

    // Optional promotion chooser modal
    if let Some((from, to)) = *input.pending_promotion {
        egui::Window::new("Promoción (成)")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.label("¿Deseás promover esta pieza?");
                ui.horizontal(|ui| {
                    if ui.button("Promover (+)").clicked() {
                        output.submitted_usi = Some(format!("{}{}+", from.to_usi(), to.to_usi()));
                        *input.pending_promotion = None;
                    }
                    if ui.button("Sin promover").clicked() {
                        output.submitted_usi = Some(format!("{}{}", from.to_usi(), to.to_usi()));
                        *input.pending_promotion = None;
                    }
                    if ui.button("Cancelar").clicked() {
                        *input.pending_promotion = None;
                    }
                });
            });
    }

    output
}

#[allow(clippy::too_many_arguments)]
fn draw_komadai_tray(
    ui: &mut Ui,
    tray_rect: Rect,
    cache: &mut SvgAssetCache,
    state: &ShogiMatchState,
    view_ply: usize,
    style: ShogiPieceStyle,
    palette: &HydePalette,
    side: PlayerSide,
    clickable: bool,
    selected: &mut Option<ShogiSelection>,
) {
    let counts = state.hand_counts(side, view_ply);
    let label = match side {
        PlayerSide::First => "先手 駒台",
        PlayerSide::Second => "後手 駒台",
    };
    let painter = ui.painter_at(tray_rect);
    painter.rect_filled(tray_rect, palette.corner_radius as f32, palette.komadai_bg);
    painter.rect_stroke(
        tray_rect,
        palette.corner_radius as f32,
        Stroke::new(
            1.0,
            if clickable {
                palette.border_active.gamma_multiply(0.6)
            } else {
                palette.border_subtle
            },
        ),
        StrokeKind::Inside,
    );

    let label_pos = Pos2::new(tray_rect.left() + 12.0, tray_rect.center().y);
    painter.text(
        label_pos,
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        Color32::from_rgb(240, 222, 186),
    );

    let mut cursor_x = tray_rect.left() + 92.0;
    if counts.is_empty() {
        painter.text(
            Pos2::new(cursor_x, tray_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Sin capturas",
            egui::FontId::proportional(12.0),
            Color32::from_rgb(176, 158, 134),
        );
        return;
    }

    let icon_sz = (tray_rect.height() - 10.0).clamp(26.0, 38.0);
    for (kind, count) in counts {
        let is_sel = clickable && *selected == Some(ShogiSelection::Hand(kind));
        let slot_w = if count > 1 {
            icon_sz + 22.0
        } else {
            icon_sz + 6.0
        };
        let slot_rect = Rect::from_min_size(
            Pos2::new(cursor_x, tray_rect.center().y - icon_sz * 0.5),
            Vec2::new(slot_w, icon_sz),
        );
        let resp = ui.interact(
            slot_rect,
            ui.scope_id().with(("komadai", side, kind as u8)),
            if clickable {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        if is_sel || (clickable && resp.hovered()) {
            painter.rect_filled(
                slot_rect,
                4.0,
                Color32::from_rgba_unmultiplied(
                    palette.accent_primary.r(),
                    palette.accent_primary.g(),
                    palette.accent_primary.b(),
                    if is_sel { 135 } else { 70 },
                ),
            );
        }

        let piece = ShogiPiece {
            side: PlayerSide::First,
            kind,
        };
        let key = piece.asset_key();
        let img_rect =
            Rect::from_min_size(slot_rect.min + Vec2::new(2.0, 0.0), Vec2::splat(icon_sz));
        if let Some(tex) = cache.get_shogi_texture(ui.ctx(), style, &key, 48) {
            painter.image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        if count > 1 {
            painter.text(
                Pos2::new(img_rect.right() + 2.0, slot_rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("×{count}"),
                egui::FontId::monospace(12.5),
                Color32::WHITE,
            );
        }

        if clickable && resp.drag_started_by(egui::PointerButton::Primary) {
            *selected = Some(ShogiSelection::Hand(kind));
        }
        if clickable && resp.clicked() {
            if is_sel {
                *selected = None;
            } else {
                *selected = Some(ShogiSelection::Hand(kind));
            }
        }
        cursor_x += slot_w + 6.0;
    }
}

fn compute_guide_squares(origin: ShogiSquare, piece: ShogiPiece) -> Vec<ShogiSquare> {
    let guide = piece.kind.movement_guide();
    let dir_mul: i8 = match piece.side {
        PlayerSide::First => 1,
        PlayerSide::Second => -1,
    };
    let mut out = Vec::new();
    for &(df, dr) in guide.steps {
        let nf = origin.file as i8 + df * dir_mul;
        let nr = origin.rank as i8 + dr * dir_mul;
        if (1..=9).contains(&nf) && (1..=9).contains(&nr) {
            out.push(ShogiSquare {
                file: nf as u8,
                rank: nr as u8,
            });
        }
    }
    for &(df, dr) in guide.slides {
        let mut nf = origin.file as i8 + df * dir_mul;
        let mut nr = origin.rank as i8 + dr * dir_mul;
        while (1..=9).contains(&nf) && (1..=9).contains(&nr) {
            out.push(ShogiSquare {
                file: nf as u8,
                rank: nr as u8,
            });
            nf += df * dir_mul;
            nr += dr * dir_mul;
        }
    }
    out
}
