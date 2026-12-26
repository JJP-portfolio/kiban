use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiban_shogi::{
    PromotionRule, ShogiMatchState, ShogiMoveCandidate, ShogiPiece, ShogiPieceKind, ShogiSquare,
};
use kiban_types::{PlayerSide, ShogiPieceStyle};

use crate::annotations::{
    paint_annotation_arrow, paint_move_hint, paint_square_mark_fill, paint_square_mark_ring,
    AnnotationBrush, BoardAnnotations, MoveHintStyle,
};
use crate::assets::{quantize_sprite_px, SvgAssetCache};
use crate::theme::HydePalette;

const MOVE_ANIM_SECS: f64 = 0.115;

/// Active player selection on either the 9x9 board or a Komadai drop tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShogiSelection {
    Board(ShogiSquare),
    Hand(ShogiPieceKind),
}

/// Anchor for Shogi right-click marks and arrows (board squares AND Komadai hand slots).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShogiAnnotationAnchor {
    Board(ShogiSquare),
    Hand(PlayerSide, ShogiPieceKind),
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
    pub annotations: &'a mut BoardAnnotations<ShogiAnnotationAnchor>,
}

#[derive(Debug, Clone)]
pub struct ShogiBoardOutput {
    pub submitted_usi: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct ShogiEphemeral {
    drag_sel: Option<ShogiSelection>,
    drag_down: bool,
    right_drag: Option<(ShogiAnnotationAnchor, AnnotationBrush)>,
    last_drag_drop_ply: Option<usize>,
    last_seen_ply: Option<usize>,
    anim: Option<(ShogiPiece, ShogiSquare, ShogiSquare, f64)>,
    cached_key: Option<(usize, ShogiSelection)>,
    cached_normal: Vec<ShogiMoveCandidate>,
    cached_drops: Vec<ShogiSquare>,
    cached_inspect_key: Option<(usize, ShogiAnnotationAnchor)>,
    cached_inspect_normal: Vec<ShogiMoveCandidate>,
    cached_inspect_drops: Vec<ShogiSquare>,
}

struct KomadaiTrayHit {
    picked_primary: Option<ShogiPieceKind>,
    clicked_inspect: Option<ShogiPieceKind>,
}

pub fn draw_shogi_board(
    ui: &mut Ui,
    cache: &mut SvgAssetCache,
    input: ShogiBoardInput<'_>,
) -> ShogiBoardOutput {
    let mut output = ShogiBoardOutput {
        submitted_usi: None,
    };
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let board_id = ui.scope_id().with("kiban_shogi_board_v3");

    let is_live = input.view_ply == input.state.ply_count();
    let top_side = input.orientation.opposite();
    let bottom_side = input.orientation;

    let avail = ui.available_size();
    let tray_h = 48.0;
    let gap = 8.0;
    let frame_pad = if avail.x >= 520.0 { 16.0 } else { 12.0 };
    let board_side = (avail.x - frame_pad * 2.0 - 16.0)
        .min(avail.y - tray_h * 2.0 - gap * 2.0 - frame_pad * 2.0 - 8.0)
        .max(240.0);
    let total_w = board_side + frame_pad * 2.0;
    let total_h = tray_h * 2.0 + gap * 2.0 + board_side + frame_pad * 2.0;
    let offset_x = ((avail.x - total_w) * 0.5).max(0.0);
    let offset_y = ((avail.y - total_h) * 0.5).max(0.0);

    let cell_w = board_side / 9.0;
    let cell_h = board_side / 9.0;
    let sprite_px = quantize_sprite_px(cell_w, ctx.pixels_per_point());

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

    let top_counts = input.state.hand_counts(top_side, input.view_ply);
    let bot_counts = input.state.hand_counts(bottom_side, input.view_ply);
    let top_slots = compute_komadai_slots(top_tray_rect, &top_counts);
    let bot_slots = compute_komadai_slots(bot_tray_rect, &bot_counts);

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
    let sq_to_rect = |sq: ShogiSquare| -> Rect {
        let (col, row) = match input.orientation {
            PlayerSide::First => (9 - sq.file, sq.rank - 1),
            PlayerSide::Second => (sq.file - 1, 9 - sq.rank),
        };
        Rect::from_min_size(
            Pos2::new(
                board_rect.left() + col as f32 * cell_w,
                board_rect.top() + row as f32 * cell_h,
            ),
            Vec2::new(cell_w, cell_h),
        )
    };
    let pos_to_sq = |pos: Pos2| -> Option<ShogiSquare> {
        if !board_rect.contains(pos) {
            return None;
        }
        let col = ((pos.x - board_rect.left()) / cell_w) as u8;
        let row = ((pos.y - board_rect.top()) / cell_h) as u8;
        grid_to_sq(col, row)
    };
    let pos_to_anchor = |pos: Pos2| -> Option<ShogiAnnotationAnchor> {
        if let Some(sq) = pos_to_sq(pos) {
            return Some(ShogiAnnotationAnchor::Board(sq));
        }
        for &(kind, rect) in &top_slots {
            if rect.contains(pos) {
                return Some(ShogiAnnotationAnchor::Hand(top_side, kind));
            }
        }
        for &(kind, rect) in &bot_slots {
            if rect.contains(pos) {
                return Some(ShogiAnnotationAnchor::Hand(bottom_side, kind));
            }
        }
        None
    };
    let anchor_to_rect = |anchor: ShogiAnnotationAnchor| -> Option<Rect> {
        match anchor {
            ShogiAnnotationAnchor::Board(sq) => Some(sq_to_rect(sq)),
            ShogiAnnotationAnchor::Hand(side, kind) => {
                let slots = if side == top_side {
                    &top_slots
                } else {
                    &bot_slots
                };
                slots.iter().find(|&&(k, _)| k == kind).map(|&(_, r)| r)
            }
        }
    };

    let mut eph: ShogiEphemeral = ctx
        .data_mut(|d| d.get_temp::<ShogiEphemeral>(board_id))
        .unwrap_or_default();

    // Update slide animation & clear stale annotations when ply actually changes (not on first mount)
    if eph.last_seen_ply != Some(input.view_ply) {
        if let Some(prev) = eph.last_seen_ply {
            if is_live && input.view_ply == prev.saturating_add(1) {
                if eph.last_drag_drop_ply == Some(input.view_ply) {
                    eph.anim = None;
                } else if let Some((Some(from), to)) = input.state.last_move_at(input.view_ply) {
                    if let Some(piece) = input.state.piece_at(to, input.view_ply) {
                        eph.anim = Some((piece, from, to, now));
                    }
                }
            } else {
                eph.anim = None;
            }
            input.annotations.clear();
        }
        eph.last_seen_ply = Some(input.view_ply);
        eph.cached_key = None;
        eph.cached_inspect_key = None;
    }

    // Legal move cache (eliminates expensive per-frame `LiteLegalityChecker` sweeps!)
    if input.interactive && is_live {
        if let Some(sel) = *input.selected {
            if eph.cached_key != Some((input.view_ply, sel)) {
                match sel {
                    ShogiSelection::Board(sq) => {
                        eph.cached_normal = input.state.legal_targets_from(sq);
                        eph.cached_drops.clear();
                    }
                    ShogiSelection::Hand(kind) => {
                        eph.cached_normal.clear();
                        eph.cached_drops = input.state.legal_drop_squares(kind);
                    }
                }
                eph.cached_key = Some((input.view_ply, sel));
            }
        } else {
            eph.cached_normal.clear();
            eph.cached_drops.clear();
            eph.cached_key = None;
        }
    }

    let (
        pointer_pos,
        primary_pressed,
        primary_down,
        primary_released,
        secondary_pressed,
        secondary_press_mods,
        secondary_down,
        secondary_released,
        secondary_release_mods,
        modifiers,
    ) = ctx.input(|i| {
        let mut press_mods = None;
        let mut rel_mods = None;
        for ev in &i.events {
            if let egui::Event::PointerButton {
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers,
                ..
            } = ev
            {
                if *pressed {
                    press_mods = Some(*modifiers);
                } else {
                    rel_mods = Some(*modifiers);
                }
            }
        }
        (
            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            i.pointer.button_pressed(egui::PointerButton::Primary),
            i.pointer.primary_down(),
            i.pointer.button_released(egui::PointerButton::Primary),
            i.pointer.button_pressed(egui::PointerButton::Secondary),
            press_mods.unwrap_or(i.modifiers),
            i.pointer.button_down(egui::PointerButton::Secondary),
            i.pointer.button_released(egui::PointerButton::Secondary),
            rel_mods.unwrap_or(i.modifiers),
            i.modifiers,
        )
    });

    // Right-click marks, arrows (including Komadai -> board drops!), and move/drop inspection
    if input.pending_promotion.is_none() {
        if secondary_pressed {
            eph.drag_sel = None;
            eph.drag_down = false;
            *input.selected = None;
            if let Some(orig) = pointer_pos.and_then(pos_to_anchor) {
                eph.right_drag =
                    Some((orig, AnnotationBrush::from_modifiers(secondary_press_mods)));
                ctx.request_repaint();
            }
        }
        if eph.right_drag.is_some() && secondary_down {
            ctx.request_repaint();
        }
        if secondary_released {
            if let Some((orig, init_brush)) = eph.right_drag.take() {
                let has_mod = secondary_release_mods.shift
                    || secondary_release_mods.ctrl
                    || secondary_release_mods.command
                    || secondary_release_mods.alt;
                let brush = if has_mod {
                    AnnotationBrush::from_modifiers(secondary_release_mods)
                } else {
                    init_brush
                };
                if let Some(dest) = pointer_pos.and_then(pos_to_anchor) {
                    if dest == orig {
                        let turned_on = input.annotations.toggle_square(orig, brush);
                        let has_piece = match orig {
                            ShogiAnnotationAnchor::Board(sq) => {
                                input.state.piece_at(sq, input.view_ply).is_some()
                            }
                            ShogiAnnotationAnchor::Hand(_, _) => true,
                        };
                        if turned_on && has_piece {
                            input.annotations.inspected = Some(orig);
                        } else {
                            input.annotations.inspected = None;
                        }
                    } else {
                        input.annotations.toggle_arrow(orig, dest, brush);
                        input.annotations.inspected = None;
                    }
                }
                ctx.request_repaint();
            }
        }
    }

    // Draw top Komadai tray and capture primary hand selections / inspections
    let allow_top_hand = input.interactive && is_live && top_side == input.state.turn();
    let top_hit = draw_komadai_tray(
        ui,
        top_tray_rect,
        cache,
        &top_counts,
        &top_slots,
        input.style,
        input.palette,
        top_side,
        allow_top_hand,
        *input.selected,
        pointer_pos,
        primary_pressed && input.pending_promotion.is_none(),
    );
    if let Some(picked_kind) = top_hit.picked_primary {
        input.annotations.clear_drawings();
        input.annotations.inspected = None;
        if *input.selected == Some(ShogiSelection::Hand(picked_kind)) {
            *input.selected = None;
        } else {
            *input.selected = Some(ShogiSelection::Hand(picked_kind));
            eph.drag_sel = Some(ShogiSelection::Hand(picked_kind));
            eph.drag_down = true;
            eph.cached_key = None;
            ctx.request_repaint();
        }
    } else if let Some(inspect_kind) = top_hit.clicked_inspect {
        input.annotations.clear_drawings();
        *input.selected = None;
        let anchor = ShogiAnnotationAnchor::Hand(top_side, inspect_kind);
        input.annotations.inspected = if input.annotations.inspected == Some(anchor) {
            None
        } else {
            Some(anchor)
        };
        ctx.request_repaint();
    }

    // 0ms mousedown-first board interaction
    let _ = ui.interact(board_rect, board_id, Sense::click_and_drag());
    if input.pending_promotion.is_none() {
        if primary_pressed {
            if let Some(clicked) = pointer_pos.and_then(pos_to_sq) {
                input.annotations.clear_drawings();
                if input.interactive && is_live {
                    match *input.selected {
                        Some(ShogiSelection::Hand(kind)) => {
                            if eph.cached_drops.contains(&clicked) {
                                if let Some(ch) = kind.usi_drop_char() {
                                    output.submitted_usi =
                                        Some(format!("{ch}*{}", clicked.to_usi()));
                                }
                                *input.selected = None;
                                input.annotations.inspected = None;
                                eph.drag_sel = None;
                                eph.drag_down = false;
                                ctx.request_repaint();
                            } else if input
                                .state
                                .piece_at(clicked, input.view_ply)
                                .is_some_and(|p| p.side == input.state.turn())
                            {
                                *input.selected = Some(ShogiSelection::Board(clicked));
                                input.annotations.inspected = None;
                                eph.drag_sel = Some(ShogiSelection::Board(clicked));
                                eph.drag_down = true;
                                eph.cached_key = None;
                                ctx.request_repaint();
                            } else if input.state.piece_at(clicked, input.view_ply).is_some() {
                                *input.selected = None;
                                let anchor = ShogiAnnotationAnchor::Board(clicked);
                                input.annotations.inspected =
                                    if input.annotations.inspected == Some(anchor) {
                                        None
                                    } else {
                                        Some(anchor)
                                    };
                                ctx.request_repaint();
                            } else {
                                *input.selected = None;
                                input.annotations.inspected = None;
                            }
                        }
                        Some(ShogiSelection::Board(from)) => {
                            if let Some(cand) = eph.cached_normal.iter().find(|c| c.to == clicked) {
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
                                input.annotations.inspected = None;
                                eph.drag_sel = None;
                                eph.drag_down = false;
                                ctx.request_repaint();
                            } else if input
                                .state
                                .piece_at(clicked, input.view_ply)
                                .is_some_and(|p| p.side == input.state.turn())
                            {
                                *input.selected = Some(ShogiSelection::Board(clicked));
                                input.annotations.inspected = None;
                                eph.drag_sel = Some(ShogiSelection::Board(clicked));
                                eph.drag_down = true;
                                eph.cached_key = None;
                                ctx.request_repaint();
                            } else if input.state.piece_at(clicked, input.view_ply).is_some() {
                                *input.selected = None;
                                let anchor = ShogiAnnotationAnchor::Board(clicked);
                                input.annotations.inspected =
                                    if input.annotations.inspected == Some(anchor) {
                                        None
                                    } else {
                                        Some(anchor)
                                    };
                                ctx.request_repaint();
                            } else {
                                *input.selected = None;
                                input.annotations.inspected = None;
                            }
                        }
                        None => {
                            if input
                                .state
                                .piece_at(clicked, input.view_ply)
                                .is_some_and(|p| p.side == input.state.turn())
                            {
                                *input.selected = Some(ShogiSelection::Board(clicked));
                                input.annotations.inspected = None;
                                eph.drag_sel = Some(ShogiSelection::Board(clicked));
                                eph.drag_down = true;
                                eph.cached_key = None;
                                ctx.request_repaint();
                            } else if input.state.piece_at(clicked, input.view_ply).is_some() {
                                let anchor = ShogiAnnotationAnchor::Board(clicked);
                                input.annotations.inspected =
                                    if input.annotations.inspected == Some(anchor) {
                                        None
                                    } else {
                                        Some(anchor)
                                    };
                                ctx.request_repaint();
                            } else {
                                input.annotations.inspected = None;
                            }
                        }
                    }
                } else {
                    // Historical ply or non-interactive Live TV: left-click any piece to inspect
                    if input.state.piece_at(clicked, input.view_ply).is_some() {
                        let anchor = ShogiAnnotationAnchor::Board(clicked);
                        input.annotations.inspected = if input.annotations.inspected == Some(anchor)
                        {
                            None
                        } else {
                            Some(anchor)
                        };
                    } else {
                        input.annotations.inspected = None;
                    }
                    ctx.request_repaint();
                }
            }
        }

        if input.interactive && is_live && primary_released {
            if let (Some(sel), Some(drop_sq)) = (eph.drag_sel, pointer_pos.and_then(pos_to_sq)) {
                match sel {
                    ShogiSelection::Board(from) if drop_sq != from => {
                        let targets = if eph.cached_key == Some((input.view_ply, sel)) {
                            eph.cached_normal.clone()
                        } else {
                            input.state.legal_targets_from(from)
                        };
                        if let Some(cand) = targets.iter().find(|c| c.to == drop_sq) {
                            match cand.promotion {
                                PromotionRule::Forbidden => {
                                    eph.last_drag_drop_ply = Some(input.view_ply + 1);
                                    output.submitted_usi =
                                        Some(format!("{}{}", from.to_usi(), drop_sq.to_usi()));
                                }
                                PromotionRule::Mandatory => {
                                    eph.last_drag_drop_ply = Some(input.view_ply + 1);
                                    output.submitted_usi =
                                        Some(format!("{}{}+", from.to_usi(), drop_sq.to_usi()));
                                }
                                PromotionRule::Optional => {
                                    *input.pending_promotion = Some((from, drop_sq));
                                }
                            }
                            *input.selected = None;
                            input.annotations.inspected = None;
                        }
                    }
                    ShogiSelection::Hand(kind) => {
                        let drops = if eph.cached_key == Some((input.view_ply, sel)) {
                            eph.cached_drops.clone()
                        } else {
                            input.state.legal_drop_squares(kind)
                        };
                        if drops.contains(&drop_sq) {
                            if let Some(ch) = kind.usi_drop_char() {
                                eph.last_drag_drop_ply = Some(input.view_ply + 1);
                                output.submitted_usi = Some(format!("{ch}*{}", drop_sq.to_usi()));
                            }
                            *input.selected = None;
                            input.annotations.inspected = None;
                        }
                    }
                    _ => {}
                }
            }
            eph.drag_sel = None;
            eph.drag_down = false;
        }
    }

    let is_dragging = eph.drag_down && primary_down && eph.drag_sel.is_some();
    if is_dragging {
        ctx.request_repaint();
    }

    // Resolve live right-drag preview
    let hover_anchor = pointer_pos.and_then(pos_to_anchor);
    let live_right = eph.right_drag.map(|(orig, init_brush)| {
        let has_mod = modifiers.shift || modifiers.ctrl || modifiers.command || modifiers.alt;
        let brush = if has_mod {
            AnnotationBrush::from_modifiers(modifiers)
        } else {
            init_brush
        };
        (orig, hover_anchor, brush)
    });
    let preview_endpoints = live_right
        .and_then(|(o, d_opt, _)| d_opt.map(|d| (o, d)))
        .filter(|(o, d)| o != d);

    // Resolve active inspected piece / hand drops when no own movable selection is active
    let active_inspect = if !(input.interactive && is_live && input.selected.is_some()) {
        eph.right_drag
            .map(|(o, _)| o)
            .or(input.annotations.inspected)
    } else {
        None
    };

    if let Some(anchor) = active_inspect {
        if eph.cached_inspect_key != Some((input.view_ply, anchor)) {
            match anchor {
                ShogiAnnotationAnchor::Board(sq) => {
                    eph.cached_inspect_normal = input.state.possible_targets_at(sq, input.view_ply);
                    eph.cached_inspect_drops.clear();
                }
                ShogiAnnotationAnchor::Hand(side, kind) => {
                    eph.cached_inspect_normal.clear();
                    eph.cached_inspect_drops =
                        input.state.possible_drops_at(side, kind, input.view_ply);
                }
            }
            eph.cached_inspect_key = Some((input.view_ply, anchor));
        }
    } else {
        eph.cached_inspect_normal.clear();
        eph.cached_inspect_drops.clear();
        eph.cached_inspect_key = None;
    }

    let painter = ui.painter_at(board_frame_rect.expand(2.0));
    painter.rect_filled(
        board_frame_rect,
        input.palette.corner_radius as f32 + 2.0,
        input.palette.shogi_frame,
    );
    painter.rect_stroke(
        board_frame_rect,
        input.palette.corner_radius as f32 + 2.0,
        Stroke::new(1.5, input.palette.border_subtle),
        StrokeKind::Inside,
    );

    // Authentic Kaya wood texture from Lishogi
    if let Some(kaya_tex) = cache.get_board_texture(&ctx, "shogi_kaya1") {
        painter.image(
            kaya_tex.id(),
            board_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.rect_filled(board_rect, 2.0, input.palette.shogi_wood);
    }

    let line_color = Color32::from_rgba_unmultiplied(54, 34, 14, 210);
    let last_hi = Color32::from_rgba_unmultiplied(238, 180, 40, 118);
    let sel_hi = Color32::from_rgba_unmultiplied(28, 118, 60, 115);
    let inspect_hi = Color32::from_rgba_unmultiplied(212, 124, 34, 72);
    let last_mv = input.state.last_move_at(input.view_ply);

    // Movement guide works for either selected own piece or right-click/inspected piece
    let guide_sq = match *input.selected {
        Some(ShogiSelection::Board(sq)) if input.interactive && is_live => Some(sq),
        _ => match active_inspect {
            Some(ShogiAnnotationAnchor::Board(sq)) => Some(sq),
            _ => None,
        },
    };
    let guide_squares = if input.show_move_guide {
        guide_sq
            .and_then(|sq| {
                input
                    .state
                    .piece_at(sq, input.view_ply)
                    .map(|p| compute_guide_squares(sq, p))
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let active_anim = eph.anim.and_then(|(piece, from, to, start)| {
        let elapsed = now - start;
        if elapsed < MOVE_ANIM_SECS {
            let t = (elapsed / MOVE_ANIM_SECS).clamp(0.0, 1.0) as f32;
            let eased = 1.0 - (1.0 - t).powi(3);
            ctx.request_repaint();
            Some((piece, from, to, eased))
        } else {
            None
        }
    });
    if active_anim.is_none() {
        eph.anim = None;
    }

    let hover_sq = pointer_pos.and_then(pos_to_sq);

    // Pass 1: squares, guides, fills, pieces, bezel coords
    for row in 0..9u8 {
        for col in 0..9u8 {
            let sq = grid_to_sq(col, row).expect("0..9");
            let sq_anchor = ShogiAnnotationAnchor::Board(sq);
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
            if active_inspect == Some(sq_anchor) {
                painter.rect_filled(rect, 0.0, inspect_hi);
            }
            if let Some(mark) = input
                .annotations
                .squares
                .iter()
                .find(|m| m.key == sq_anchor)
            {
                let pending_erase = live_right.is_some_and(|(o, d, b)| {
                    o == sq_anchor && d == Some(sq_anchor) && b == mark.brush
                });
                paint_square_mark_fill(&painter, rect, mark.brush, false, pending_erase);
            } else if let Some((o, d, b)) = live_right {
                if o == sq_anchor && d == Some(sq_anchor) {
                    paint_square_mark_fill(&painter, rect, b, true, false);
                }
            }
            if guide_squares.contains(&sq) {
                painter.rect_filled(
                    rect.shrink(3.0),
                    4.0,
                    Color32::from_rgba_unmultiplied(40, 118, 210, 42),
                );
            }
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0, line_color), StrokeKind::Inside);

            if !active_anim.is_some_and(|(_, _, to, _)| to == sq) {
                if let Some(piece) = input.state.piece_at(sq, input.view_ply) {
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
                    if let Some(tex) = cache.get_shogi_texture(&ctx, input.style, &key, sprite_px) {
                        let is_drag_src =
                            is_dragging && eph.drag_sel == Some(ShogiSelection::Board(sq));
                        let tint = if is_drag_src {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 80)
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
            }

            if row == 0 {
                painter.text(
                    Pos2::new(rect.center().x, board_rect.top() - frame_pad * 0.5),
                    egui::Align2::CENTER_CENTER,
                    sq.file.to_string(),
                    egui::FontId::monospace((frame_pad * 0.68).clamp(9.0, 11.5)),
                    Color32::from_rgb(232, 214, 184),
                );
            }
            if col == 8 {
                painter.text(
                    Pos2::new(board_rect.right() + frame_pad * 0.5, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    ShogiSquare::rank_kanji(sq.rank),
                    egui::FontId::proportional((frame_pad * 0.68).clamp(9.0, 11.5)),
                    Color32::from_rgb(232, 214, 184),
                );
            }
        }
    }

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

    // Slide animation
    if let Some((piece, from, to, eased)) = active_anim {
        let cur_c = sq_to_rect(from).center()
            + (sq_to_rect(to).center() - sq_to_rect(from).center()) * eased;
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
        if let Some(tex) = cache.get_shogi_texture(&ctx, input.style, &key, sprite_px) {
            painter.image(
                tex.id(),
                Rect::from_center_size(cur_c, Vec2::splat(cell_w * 0.92)),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    // Move & drop hints drawn crisply above pieces
    if input.interactive && is_live && input.selected.is_some() {
        for cand in &eph.cached_normal {
            paint_move_hint(
                &painter,
                sq_to_rect(cand.to),
                cand.is_capture,
                hover_sq == Some(cand.to),
                MoveHintStyle::LegalOwn,
            );
        }
        for &sq in &eph.cached_drops {
            painter.circle_filled(
                sq_to_rect(sq).center(),
                cell_w * 0.135,
                Color32::from_rgba_unmultiplied(30, 95, 195, 175),
            );
        }
    } else if let Some(anchor) = active_inspect {
        let side = match anchor {
            ShogiAnnotationAnchor::Board(sq) => {
                input.state.piece_at(sq, input.view_ply).map(|p| p.side)
            }
            ShogiAnnotationAnchor::Hand(s, _) => Some(s),
        };
        let hint_style = if side == Some(input.orientation) {
            MoveHintStyle::InspectedOwn
        } else {
            MoveHintStyle::InspectedOpponent
        };
        for cand in &eph.cached_inspect_normal {
            paint_move_hint(
                &painter,
                sq_to_rect(cand.to),
                cand.is_capture,
                false,
                hint_style,
            );
        }
        let drop_col = match hint_style {
            MoveHintStyle::InspectedOwn => Color32::from_rgba_unmultiplied(28, 128, 178, 155),
            _ => Color32::from_rgba_unmultiplied(212, 64, 36, 150),
        };
        for &sq in &eph.cached_inspect_drops {
            painter.circle_filled(sq_to_rect(sq).center(), cell_w * 0.125, drop_col);
        }
    }

    // Bottom Komadai tray
    let allow_bot_hand = input.interactive && is_live && bottom_side == input.state.turn();
    let bot_hit = draw_komadai_tray(
        ui,
        bot_tray_rect,
        cache,
        &bot_counts,
        &bot_slots,
        input.style,
        input.palette,
        bottom_side,
        allow_bot_hand,
        *input.selected,
        pointer_pos,
        primary_pressed && input.pending_promotion.is_none(),
    );
    if let Some(picked_kind) = bot_hit.picked_primary {
        input.annotations.clear_drawings();
        input.annotations.inspected = None;
        if *input.selected == Some(ShogiSelection::Hand(picked_kind)) {
            *input.selected = None;
        } else {
            *input.selected = Some(ShogiSelection::Hand(picked_kind));
            eph.drag_sel = Some(ShogiSelection::Hand(picked_kind));
            eph.drag_down = true;
            eph.cached_key = None;
            ctx.request_repaint();
        }
    } else if let Some(inspect_kind) = bot_hit.clicked_inspect {
        input.annotations.clear_drawings();
        *input.selected = None;
        let anchor = ShogiAnnotationAnchor::Hand(bottom_side, inspect_kind);
        input.annotations.inspected = if input.annotations.inspected == Some(anchor) {
            None
        } else {
            Some(anchor)
        };
        ctx.request_repaint();
    }

    // Unclipped annotation overlay spanning board AND both Komadai trays (Hand -> Board arrows!)
    let overlay_painter = ui.painter_at(outer_rect);
    for mark in &input.annotations.squares {
        if let Some(rect) = anchor_to_rect(mark.key) {
            let pending_erase = live_right
                .is_some_and(|(o, d, b)| o == mark.key && d == Some(mark.key) && b == mark.brush);
            paint_square_mark_ring(&overlay_painter, rect, mark.brush, false, pending_erase);
        }
    }
    if let Some((o, d, b)) = live_right {
        if d == Some(o) && !input.annotations.is_pending_erase(o, o, b) {
            if let Some(rect) = anchor_to_rect(o) {
                paint_square_mark_ring(&overlay_painter, rect, b, true, false);
            }
        }
    }

    for arrow in &input.annotations.arrows {
        if let (Some(from_r), Some(to_r)) = (anchor_to_rect(arrow.from), anchor_to_rect(arrow.to)) {
            let pending_erase = live_right.is_some_and(|(o, d, b)| {
                o == arrow.from && d == Some(arrow.to) && b == arrow.brush
            });
            let shorten = input
                .annotations
                .arrow_dest_count(arrow.to, preview_endpoints)
                > 1;
            paint_annotation_arrow(
                &overlay_painter,
                from_r.center(),
                to_r.center(),
                cell_w,
                arrow.brush,
                false,
                pending_erase,
                shorten,
            );
        }
    }
    if let Some((o, d_opt, b)) = live_right {
        if let Some(from_r) = anchor_to_rect(o) {
            match d_opt {
                Some(d) if d != o && !input.annotations.is_pending_erase(o, d, b) => {
                    if let Some(to_r) = anchor_to_rect(d) {
                        let shorten = input.annotations.arrow_dest_count(d, Some((o, d))) > 1;
                        paint_annotation_arrow(
                            &overlay_painter,
                            from_r.center(),
                            to_r.center(),
                            cell_w,
                            b,
                            true,
                            false,
                            shorten,
                        );
                    }
                }
                None => {
                    if let Some(pos) = pointer_pos {
                        paint_annotation_arrow(
                            &overlay_painter,
                            from_r.center(),
                            pos,
                            cell_w,
                            b,
                            true,
                            false,
                            false,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    // Drag ghost with lifted shadow (both board piece & Komadai drop!)
    if is_dragging {
        if let (Some(sel), Some(pos)) = (eph.drag_sel, pointer_pos) {
            let piece_key = match sel {
                ShogiSelection::Board(sq) => input.state.piece_at(sq, input.view_ply).map(|p| {
                    let ds = if input.orientation == PlayerSide::First {
                        p.side
                    } else {
                        p.side.opposite()
                    };
                    ShogiPiece {
                        side: ds,
                        kind: p.kind,
                    }
                    .asset_key()
                }),
                ShogiSelection::Hand(kind) => Some(
                    ShogiPiece {
                        side: PlayerSide::First,
                        kind,
                    }
                    .asset_key(),
                ),
            };
            if let Some(key) = piece_key {
                if let Some(tex) = cache.get_shogi_texture(&ctx, input.style, &key, sprite_px) {
                    let lift_rect = Rect::from_center_size(pos, Vec2::splat(cell_w * 1.10));
                    let top_painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::unique("shogi_drag_ghost"),
                    ));
                    top_painter.image(
                        tex.id(),
                        lift_rect.translate(Vec2::new(4.0, 6.0)),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 82),
                    );
                    top_painter.image(
                        tex.id(),
                        lift_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        }
    }

    // Inline visual Promotion picker with unpromoted vs promoted SVGs (`成 | 不成`)
    if let Some((from, to)) = *input.pending_promotion {
        let top_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("shogi_promo_overlay"),
        ));
        top_painter.rect_filled(
            board_rect,
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 115),
        );
        let base_piece = input
            .state
            .piece_at(from, input.view_ply)
            .unwrap_or(ShogiPiece {
                side: input.state.turn(),
                kind: ShogiPieceKind::Pawn,
            });
        let promoted_kind = promote_kind(base_piece.kind);
        let target_rect = sq_to_rect(to);
        let slot_keep = target_rect;
        let slot_promo = target_rect.translate(Vec2::new(
            0.0,
            if target_rect.top() - board_rect.top() < cell_h * 4.0 {
                cell_h
            } else {
                -cell_h
            },
        ));
        let mut inside = false;
        for (slot, is_promo, kind) in [
            (slot_promo, true, promoted_kind),
            (slot_keep, false, base_piece.kind),
        ] {
            let hov = pointer_pos.is_some_and(|p| slot.contains(p));
            top_painter.circle_filled(
                slot.center(),
                cell_w * 0.48,
                if hov {
                    input.palette.warning
                } else {
                    Color32::from_rgb(232, 224, 206)
                },
            );
            top_painter.circle_stroke(
                slot.center(),
                cell_w * 0.48,
                Stroke::new(2.0, Color32::from_rgb(64, 42, 20)),
            );
            let p_key = ShogiPiece {
                side: PlayerSide::First,
                kind,
            }
            .asset_key();
            if let Some(tex) = cache.get_shogi_texture(&ctx, input.style, &p_key, sprite_px) {
                top_painter.image(
                    tex.id(),
                    slot.shrink(cell_w * 0.08),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            if hov {
                inside = true;
                if primary_pressed {
                    output.submitted_usi = Some(if is_promo {
                        format!("{}{}+", from.to_usi(), to.to_usi())
                    } else {
                        format!("{}{}", from.to_usi(), to.to_usi())
                    });
                    *input.pending_promotion = None;
                }
            }
        }
        if primary_pressed && !inside {
            *input.pending_promotion = None;
        }
    }

    ctx.data_mut(|d| d.insert_temp(board_id, eph));
    output
}

fn promote_kind(k: ShogiPieceKind) -> ShogiPieceKind {
    match k {
        ShogiPieceKind::Pawn => ShogiPieceKind::ProPawn,
        ShogiPieceKind::Lance => ShogiPieceKind::ProLance,
        ShogiPieceKind::Knight => ShogiPieceKind::ProKnight,
        ShogiPieceKind::Silver => ShogiPieceKind::ProSilver,
        ShogiPieceKind::Bishop => ShogiPieceKind::ProBishop,
        ShogiPieceKind::Rook => ShogiPieceKind::ProRook,
        other => other,
    }
}

fn compute_komadai_slots(
    tray_rect: Rect,
    counts: &[(ShogiPieceKind, u8)],
) -> Vec<(ShogiPieceKind, Rect)> {
    let mut cursor_x = tray_rect.left() + 92.0;
    let icon_sz = (tray_rect.height() - 8.0).clamp(28.0, 40.0);
    let mut slots = Vec::with_capacity(counts.len());
    for &(kind, count) in counts {
        let slot_w = if count > 1 {
            icon_sz + 22.0
        } else {
            icon_sz + 6.0
        };
        let slot_rect = Rect::from_min_size(
            Pos2::new(cursor_x, tray_rect.center().y - icon_sz * 0.5),
            Vec2::new(slot_w, icon_sz),
        );
        slots.push((kind, slot_rect));
        cursor_x += slot_w + 6.0;
    }
    slots
}

#[allow(clippy::too_many_arguments)]
fn draw_komadai_tray(
    ui: &mut Ui,
    tray_rect: Rect,
    cache: &mut SvgAssetCache,
    counts: &[(ShogiPieceKind, u8)],
    slots: &[(ShogiPieceKind, Rect)],
    style: ShogiPieceStyle,
    palette: &HydePalette,
    side: PlayerSide,
    clickable: bool,
    selected: Option<ShogiSelection>,
    pointer_pos: Option<Pos2>,
    primary_pressed: bool,
) -> KomadaiTrayHit {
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
            1.2,
            if clickable {
                palette.border_active.gamma_multiply(0.7)
            } else {
                palette.border_subtle
            },
        ),
        StrokeKind::Inside,
    );

    painter.text(
        Pos2::new(tray_rect.left() + 12.0, tray_rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        Color32::from_rgb(240, 222, 186),
    );

    if counts.is_empty() {
        painter.text(
            Pos2::new(tray_rect.left() + 92.0, tray_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Sin capturas",
            egui::FontId::proportional(12.0),
            Color32::from_rgb(176, 158, 134),
        );
        return KomadaiTrayHit {
            picked_primary: None,
            clicked_inspect: None,
        };
    }

    let mut picked_primary = None;
    let mut clicked_inspect = None;
    let icon_sz = (tray_rect.height() - 8.0).clamp(28.0, 40.0);
    for (&(kind, count), &(_, slot_rect)) in counts.iter().zip(slots.iter()) {
        let is_sel = clickable && selected == Some(ShogiSelection::Hand(kind));
        let hovered = pointer_pos.is_some_and(|p| slot_rect.contains(p));
        if is_sel || hovered {
            painter.rect_filled(
                slot_rect,
                4.0,
                Color32::from_rgba_unmultiplied(
                    palette.accent_primary.r(),
                    palette.accent_primary.g(),
                    palette.accent_primary.b(),
                    if is_sel {
                        135
                    } else if clickable {
                        70
                    } else {
                        44
                    },
                ),
            );
        }

        let key = ShogiPiece {
            side: PlayerSide::First,
            kind,
        }
        .asset_key();
        let img_rect =
            Rect::from_min_size(slot_rect.min + Vec2::new(2.0, 0.0), Vec2::splat(icon_sz));
        if let Some(tex) = cache.get_shogi_texture(ui.ctx(), style, &key, 64) {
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

        if hovered && primary_pressed {
            if clickable {
                picked_primary = Some(kind);
            } else {
                clicked_inspect = Some(kind);
            }
        }
    }
    KomadaiTrayHit {
        picked_primary,
        clicked_inspect,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_click_marks_square_and_draws_komadai_drop_arrow() {
        let ctx = egui::Context::default();
        let mut cache = SvgAssetCache::default();
        // Gote has captured a Bishop in hand and it is Gote's turn (ply 5)
        let state = ShogiMatchState::from_sfen_and_usi("startpos", "7g7f 3c3d 8h2b+ 3a2b B*5e")
            .expect("valid opening");
        let palette = HydePalette::gruvbox_retro();
        let mut selected = None;
        let mut pending_promotion = None;
        let mut annotations = BoardAnnotations::default();

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 720.0));
        let tray_h = 48.0;
        let gap = 8.0;
        let frame_pad = 16.0;
        let board_side: f32 = (720.0_f32 - frame_pad * 2.0 - 16.0)
            .min(720.0_f32 - tray_h * 2.0 - gap * 2.0 - frame_pad * 2.0 - 8.0);
        let total_w = board_side + frame_pad * 2.0;
        let total_h = tray_h * 2.0 + gap * 2.0 + board_side + frame_pad * 2.0;
        let start_x = (720.0 - total_w) * 0.5;
        let start_y = (720.0 - total_h) * 0.5;
        let board_left = start_x + frame_pad;
        let board_top = start_y + tray_h + gap + frame_pad;
        let cell = board_side / 9.0;

        let top_tray_rect =
            Rect::from_min_size(Pos2::new(start_x, start_y), Vec2::new(total_w, tray_h));
        let top_counts = state.hand_counts(PlayerSide::Second, state.ply_count());
        let top_slots = compute_komadai_slots(top_tray_rect, &top_counts);
        let hand_bishop_pos = top_slots[0].1.center();
        let sq_5e = Pos2::new(board_left + 4.5 * cell, board_top + 4.5 * cell);
        let sq_3f = Pos2::new(board_left + 6.5 * cell, board_top + 5.5 * cell);

        let mut run = |events, ann: &mut BoardAnnotations<ShogiAnnotationAnchor>| {
            let raw = egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let _ = draw_shogi_board(
                    ui,
                    &mut cache,
                    ShogiBoardInput {
                        state: &state,
                        view_ply: state.ply_count(),
                        orientation: PlayerSide::First,
                        style: ShogiPieceStyle::TwoKanjiWood,
                        palette: &palette,
                        show_move_guide: true,
                        interactive: true,
                        selected: &mut selected,
                        pending_promotion: &mut pending_promotion,
                        annotations: ann,
                    },
                );
            });
            out.textures_delta.clear();
        };

        // Warm layout
        run(vec![], &mut annotations);

        // Right-click on opponent's Bishop on 5e -> marks square & inspects moves
        run(
            vec![
                egui::Event::PointerMoved(sq_5e),
                egui::Event::PointerButton {
                    pos: sq_5e,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut annotations,
        );
        run(
            vec![egui::Event::PointerButton {
                pos: sq_5e,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut annotations,
        );
        assert_eq!(annotations.squares.len(), 1);
        assert_eq!(
            annotations.squares[0].key,
            ShogiAnnotationAnchor::Board(ShogiSquare::new(5, 5).unwrap())
        );
        assert_eq!(
            annotations.inspected,
            Some(ShogiAnnotationAnchor::Board(
                ShogiSquare::new(5, 5).unwrap()
            ))
        );

        // Right-drag from Gote Komadai Bishop -> 3f with Alt draws Blue drop arrow!
        run(
            vec![
                egui::Event::PointerMoved(hand_bishop_pos),
                egui::Event::PointerButton {
                    pos: hand_bishop_pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::ALT,
                },
            ],
            &mut annotations,
        );
        run(
            vec![
                egui::Event::PointerMoved(sq_3f),
                egui::Event::PointerButton {
                    pos: sq_3f,
                    button: egui::PointerButton::Secondary,
                    pressed: false,
                    modifiers: egui::Modifiers::ALT,
                },
            ],
            &mut annotations,
        );
        assert_eq!(annotations.arrows.len(), 1);
        assert_eq!(
            annotations.arrows[0].from,
            ShogiAnnotationAnchor::Hand(PlayerSide::Second, ShogiPieceKind::Bishop)
        );
        assert_eq!(
            annotations.arrows[0].to,
            ShogiAnnotationAnchor::Board(ShogiSquare::new(3, 6).unwrap())
        );
        assert_eq!(annotations.arrows[0].brush, AnnotationBrush::Blue);
    }
}
