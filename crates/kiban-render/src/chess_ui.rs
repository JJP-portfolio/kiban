use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiban_chess::{ChessMatchState, ChessMoveCandidate, ChessPiece, ChessRole, ChessSquare};
use kiban_types::{ChessBoardSurface, ChessPieceStyle, PlayerSide};

use crate::annotations::{
    paint_annotation_arrow, paint_move_hint, paint_square_mark_fill, paint_square_mark_ring,
    AnnotationBrush, BoardAnnotations, MoveHintStyle,
};
use crate::assets::{quantize_sprite_px, SvgAssetCache};
use crate::theme::HydePalette;

const MOVE_ANIM_SECS: f64 = 0.115;

/// Input state for rendering an interactive 8x8 Chess board with 0ms Chessground feel.
pub struct ChessBoardInput<'a> {
    pub state: &'a ChessMatchState,
    pub view_ply: usize,
    pub orientation: PlayerSide,
    pub style: ChessPieceStyle,
    pub surface: ChessBoardSurface,
    pub palette: &'a HydePalette,
    pub interactive: bool,
    pub allow_premove: bool,
    pub selected: &'a mut Option<ChessSquare>,
    pub premove: &'a mut Option<(ChessSquare, ChessSquare)>,
    pub pending_promotion: &'a mut Option<(ChessSquare, ChessSquare)>,
    pub annotations: &'a mut BoardAnnotations<ChessSquare>,
}

/// Action emitted when the player completes a legal Chess move on the board.
#[derive(Debug, Clone)]
pub struct ChessBoardOutput {
    pub submitted_uci: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct ChessEphemeral {
    drag_origin: Option<ChessSquare>,
    drag_pointer_down: bool,
    right_drag: Option<(ChessSquare, AnnotationBrush)>,
    last_drag_drop_ply: Option<usize>,
    last_seen_ply: Option<usize>,
    anim: Option<(ChessPiece, ChessSquare, ChessSquare, f64)>,
    cached_legal_key: Option<(usize, ChessSquare)>,
    cached_legal: Vec<ChessMoveCandidate>,
    cached_inspect_key: Option<(usize, ChessSquare, bool)>,
    cached_inspect: Vec<ChessMoveCandidate>,
}

pub fn draw_chess_board(
    ui: &mut Ui,
    cache: &mut SvgAssetCache,
    input: ChessBoardInput<'_>,
) -> ChessBoardOutput {
    let mut output = ChessBoardOutput {
        submitted_uci: None,
    };
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let board_id = ui.scope_id().with("kiban_chess_board_v3");

    let available = ui.available_size();
    let frame_pad = if available.x >= 520.0 { 12.0 } else { 8.0 };
    let side_px = (available.x.min(available.y) - frame_pad * 2.0 - 8.0).max(240.0);
    let sq_px = side_px / 8.0;

    let offset_x = ((available.x - (side_px + frame_pad * 2.0)) * 0.5).max(0.0);
    let offset_y = ((available.y - (side_px + frame_pad * 2.0)) * 0.5).max(0.0);
    let (outer_rect, _) = ui.allocate_exact_size(
        Vec2::new(
            available.x.max(side_px + frame_pad * 2.0),
            available.y.max(side_px + frame_pad * 2.0),
        ),
        Sense::hover(),
    );
    let board_origin = Pos2::new(
        outer_rect.left() + offset_x + frame_pad,
        outer_rect.top() + offset_y + frame_pad,
    );
    let board_rect = Rect::from_min_size(board_origin, Vec2::splat(side_px));
    let _ = ui.interact(board_rect, board_id, Sense::click_and_drag());
    let painter = ui.painter_at(outer_rect);

    let sq_to_rect = |sq: ChessSquare| -> Rect {
        let (col, row) = match input.orientation {
            PlayerSide::First => (sq.file, 7 - sq.rank),
            PlayerSide::Second => (7 - sq.file, sq.rank),
        };
        Rect::from_min_size(
            Pos2::new(
                board_rect.left() + col as f32 * sq_px,
                board_rect.top() + row as f32 * sq_px,
            ),
            Vec2::splat(sq_px),
        )
    };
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

    let is_live = input.view_ply == input.state.ply_count();
    let mut eph: ChessEphemeral = ctx
        .data_mut(|d| d.get_temp::<ChessEphemeral>(board_id))
        .unwrap_or_default();

    // Update slide animation & clear stale annotations when ply actually changes (not on first mount)
    if eph.last_seen_ply != Some(input.view_ply) {
        if let Some(prev) = eph.last_seen_ply {
            if is_live && input.view_ply == prev.saturating_add(1) {
                if eph.last_drag_drop_ply == Some(input.view_ply) {
                    eph.anim = None;
                } else if let Some((from, to)) = input.state.last_move_at(input.view_ply) {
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
        eph.cached_legal_key = None;
        eph.cached_inspect_key = None;
    }

    // Legal targets cache (avoids recomputing every frame)
    let legal_targets: Vec<ChessMoveCandidate> = if input.interactive && is_live {
        if let Some(sel) = *input.selected {
            if eph.cached_legal_key != Some((input.view_ply, sel)) {
                eph.cached_legal = input.state.legal_targets_from(sel);
                eph.cached_legal_key = Some((input.view_ply, sel));
            }
            eph.cached_legal.clone()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // 0.0ms mousedown-first pointer machine (matches Lichess chessground responsiveness)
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

    if input.pending_promotion.is_none() {
        // Right-click marks, colored arrows, and piece move inspection
        if secondary_pressed {
            eph.drag_origin = None;
            eph.drag_pointer_down = false;
            *input.selected = None;
            if pointer_pos.is_some_and(|p| board_rect.contains(p)) {
                *input.premove = None;
            }
            if let Some(orig) = pointer_pos.and_then(pos_to_sq) {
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
                if let Some(dest) = pointer_pos.and_then(pos_to_sq) {
                    if dest == orig {
                        let turned_on = input.annotations.toggle_square(orig, brush);
                        if turned_on && input.state.piece_at(orig, input.view_ply).is_some() {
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

        // Primary press (0ms response — selects, executes, or inspects non-movable pieces)
        if primary_pressed {
            if let Some(pressed_sq) = pointer_pos.and_then(pos_to_sq) {
                input.annotations.clear_drawings();
                if is_live && input.interactive {
                    if let Some(from) = *input.selected {
                        if let Some(cand) = legal_targets.iter().find(|c| c.to == pressed_sq) {
                            if cand.requires_promotion {
                                *input.pending_promotion = Some((from, pressed_sq));
                            } else if let Ok(uci) =
                                input.state.validate_move_uci(from, pressed_sq, None)
                            {
                                output.submitted_uci = Some(uci);
                            }
                            *input.selected = None;
                            input.annotations.inspected = None;
                            eph.drag_origin = None;
                            eph.drag_pointer_down = false;
                            ctx.request_repaint();
                        } else if input
                            .state
                            .piece_at(pressed_sq, input.view_ply)
                            .is_some_and(|p| p.side == input.state.turn())
                        {
                            *input.selected = Some(pressed_sq);
                            input.annotations.inspected = None;
                            eph.drag_origin = Some(pressed_sq);
                            eph.drag_pointer_down = true;
                            ctx.request_repaint();
                        } else if input.state.piece_at(pressed_sq, input.view_ply).is_some() {
                            *input.selected = None;
                            eph.drag_origin = None;
                            eph.drag_pointer_down = false;
                            input.annotations.inspected =
                                if input.annotations.inspected == Some(pressed_sq) {
                                    None
                                } else {
                                    Some(pressed_sq)
                                };
                            ctx.request_repaint();
                        } else {
                            *input.selected = None;
                            input.annotations.inspected = None;
                            eph.drag_origin = None;
                            eph.drag_pointer_down = false;
                        }
                    } else if input
                        .state
                        .piece_at(pressed_sq, input.view_ply)
                        .is_some_and(|p| p.side == input.state.turn())
                    {
                        *input.selected = Some(pressed_sq);
                        input.annotations.inspected = None;
                        eph.drag_origin = Some(pressed_sq);
                        eph.drag_pointer_down = true;
                        ctx.request_repaint();
                    } else if input.state.piece_at(pressed_sq, input.view_ply).is_some() {
                        *input.selected = None;
                        input.annotations.inspected =
                            if input.annotations.inspected == Some(pressed_sq) {
                                None
                            } else {
                                Some(pressed_sq)
                            };
                        ctx.request_repaint();
                    } else {
                        input.annotations.inspected = None;
                    }
                } else if is_live && input.allow_premove {
                    let my_side = input.state.turn().opposite();
                    if let Some(from) = *input.selected {
                        if eph.cached_inspect_key != Some((input.view_ply, from, true)) {
                            eph.cached_inspect = input.state.premove_targets_from(from);
                            eph.cached_inspect_key = Some((input.view_ply, from, true));
                        }
                        if pressed_sq != from
                            && eph.cached_inspect.iter().any(|c| c.to == pressed_sq)
                        {
                            *input.premove = Some((from, pressed_sq));
                            *input.selected = None;
                            input.annotations.inspected = None;
                            eph.drag_origin = None;
                        } else if input
                            .state
                            .piece_at(pressed_sq, input.view_ply)
                            .is_some_and(|p| p.side == my_side)
                        {
                            if pressed_sq == from {
                                *input.selected = None;
                                eph.drag_origin = None;
                            } else {
                                *input.selected = Some(pressed_sq);
                                eph.drag_origin = Some(pressed_sq);
                                eph.drag_pointer_down = true;
                            }
                            input.annotations.inspected = None;
                        } else if input.state.piece_at(pressed_sq, input.view_ply).is_some() {
                            *input.selected = None;
                            eph.drag_origin = None;
                            input.annotations.inspected =
                                if input.annotations.inspected == Some(pressed_sq) {
                                    None
                                } else {
                                    Some(pressed_sq)
                                };
                        } else {
                            *input.selected = None;
                            eph.drag_origin = None;
                            input.annotations.inspected = None;
                        }
                    } else if input
                        .state
                        .piece_at(pressed_sq, input.view_ply)
                        .is_some_and(|p| p.side == my_side)
                    {
                        *input.selected = Some(pressed_sq);
                        input.annotations.inspected = None;
                        eph.drag_origin = Some(pressed_sq);
                        eph.drag_pointer_down = true;
                    } else if input.state.piece_at(pressed_sq, input.view_ply).is_some() {
                        input.annotations.inspected =
                            if input.annotations.inspected == Some(pressed_sq) {
                                None
                            } else {
                                Some(pressed_sq)
                            };
                    } else {
                        input.annotations.inspected = None;
                    }
                    ctx.request_repaint();
                } else {
                    // Historical ply or Live TV: left-click any piece to inspect possible moves
                    if input.state.piece_at(pressed_sq, input.view_ply).is_some() {
                        input.annotations.inspected =
                            if input.annotations.inspected == Some(pressed_sq) {
                                None
                            } else {
                                Some(pressed_sq)
                            };
                    } else {
                        input.annotations.inspected = None;
                    }
                    ctx.request_repaint();
                }
            } else {
                *input.selected = None;
                eph.drag_origin = None;
                eph.drag_pointer_down = false;
            }
        }

        // Primary release (executes drag-and-drop move when released on another legal square)
        if primary_released {
            if let (Some(from), Some(drop_sq)) = (eph.drag_origin, pointer_pos.and_then(pos_to_sq))
            {
                if drop_sq != from {
                    if is_live && input.interactive {
                        let targets = if eph.cached_legal_key == Some((input.view_ply, from)) {
                            eph.cached_legal.clone()
                        } else {
                            input.state.legal_targets_from(from)
                        };
                        if let Some(cand) = targets.iter().find(|c| c.to == drop_sq) {
                            if cand.requires_promotion {
                                *input.pending_promotion = Some((from, drop_sq));
                            } else if let Ok(uci) =
                                input.state.validate_move_uci(from, drop_sq, None)
                            {
                                eph.last_drag_drop_ply = Some(input.view_ply + 1);
                                output.submitted_uci = Some(uci);
                            }
                            *input.selected = None;
                            input.annotations.inspected = None;
                        } else if input
                            .state
                            .piece_at(drop_sq, input.view_ply)
                            .is_some_and(|p| p.side == input.state.turn())
                        {
                            *input.selected = Some(drop_sq);
                        } else {
                            *input.selected = None;
                        }
                    } else if is_live && input.allow_premove {
                        let targets =
                            if eph.cached_inspect_key == Some((input.view_ply, from, true)) {
                                eph.cached_inspect.clone()
                            } else {
                                input.state.premove_targets_from(from)
                            };
                        if targets.iter().any(|c| c.to == drop_sq) {
                            *input.premove = Some((from, drop_sq));
                            *input.selected = None;
                        }
                    }
                }
            }
            eph.drag_origin = None;
            eph.drag_pointer_down = false;
        }
    }

    let is_dragging = eph.drag_pointer_down && primary_down && eph.drag_origin.is_some();
    if is_dragging {
        ctx.request_repaint();
    }

    // Resolve active move hints (legal own > premove > right-hold / inspected piece)
    let active_hints: (Vec<ChessMoveCandidate>, MoveHintStyle, Option<ChessSquare>) =
        if is_live && input.interactive && input.selected.is_some() {
            (legal_targets.clone(), MoveHintStyle::LegalOwn, None)
        } else if is_live && input.allow_premove && input.selected.is_some() {
            let sel = input.selected.unwrap();
            if eph.cached_inspect_key != Some((input.view_ply, sel, true)) {
                eph.cached_inspect = input.state.premove_targets_from(sel);
                eph.cached_inspect_key = Some((input.view_ply, sel, true));
            }
            (eph.cached_inspect.clone(), MoveHintStyle::Premove, None)
        } else if let Some(inspect_sq) = eph
            .right_drag
            .map(|(o, _)| o)
            .or(input.annotations.inspected)
        {
            if let Some(piece) = input.state.piece_at(inspect_sq, input.view_ply) {
                if eph.cached_inspect_key != Some((input.view_ply, inspect_sq, false)) {
                    eph.cached_inspect =
                        input.state.possible_targets_at(inspect_sq, input.view_ply);
                    eph.cached_inspect_key = Some((input.view_ply, inspect_sq, false));
                }
                let style = if piece.side == input.orientation {
                    MoveHintStyle::InspectedOwn
                } else {
                    MoveHintStyle::InspectedOpponent
                };
                (eph.cached_inspect.clone(), style, Some(inspect_sq))
            } else {
                (Vec::new(), MoveHintStyle::InspectedOwn, None)
            }
        } else {
            (Vec::new(), MoveHintStyle::LegalOwn, None)
        };

    // Live right-drag preview state
    let hover_sq = pointer_pos.and_then(pos_to_sq);
    let live_right = eph.right_drag.map(|(orig, init_brush)| {
        let has_mod = modifiers.shift || modifiers.ctrl || modifiers.command || modifiers.alt;
        let brush = if has_mod {
            AnnotationBrush::from_modifiers(modifiers)
        } else {
            init_brush
        };
        (orig, hover_sq.unwrap_or(orig), brush)
    });
    let preview_endpoints = live_right
        .filter(|(o, d, _)| o != d)
        .map(|(o, d, _)| (o, d));

    // Outer tactile wood frame + subtle inner bevel shadow
    let frame_rect = board_rect.expand(frame_pad);
    let frame_fill = match input.surface {
        ChessBoardSurface::MapleWood => Color32::from_rgb(76, 52, 34),
        ChessBoardSurface::DarkWalnut => Color32::from_rgb(46, 33, 24),
        ChessBoardSurface::LichessBrown => Color32::from_rgb(66, 48, 34),
        ChessBoardSurface::HydeOlive => Color32::from_rgb(42, 50, 34),
        ChessBoardSurface::HydeFlat => input.palette.chess_frame,
    };
    painter.rect_filled(
        frame_rect,
        input.palette.corner_radius as f32 + 2.0,
        frame_fill,
    );
    painter.rect_stroke(
        frame_rect,
        input.palette.corner_radius as f32 + 2.0,
        Stroke::new(1.5, input.palette.border_subtle),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        board_rect.expand(1.5),
        1.0,
        Stroke::new(2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95)),
        StrokeKind::Inside,
    );

    // Optional real wood PNG texture underlay
    let board_tex = input
        .surface
        .texture_name()
        .and_then(|name| cache.get_board_texture(&ctx, name));
    if let Some(ref tex) = board_tex {
        painter.image(
            tex.id(),
            board_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    let (light_sq, dark_sq) = match input.surface {
        ChessBoardSurface::LichessBrown => (
            Color32::from_rgb(240, 217, 181),
            Color32::from_rgb(181, 136, 99),
        ),
        ChessBoardSurface::HydeFlat => (input.palette.chess_light, input.palette.chess_dark),
        _ if board_tex.is_some() => (Color32::TRANSPARENT, Color32::TRANSPARENT),
        _ => (
            Color32::from_rgb(240, 217, 181),
            Color32::from_rgb(181, 136, 99),
        ),
    };
    let last_mv = input.state.last_move_at(input.view_ply);
    let check_sq = input.state.king_square_in_check(input.view_ply);

    let last_move_overlay = Color32::from_rgba_unmultiplied(155, 199, 0, 108);
    let sel_overlay = Color32::from_rgba_unmultiplied(20, 85, 30, 118);
    let premove_overlay = Color32::from_rgba_unmultiplied(32, 58, 148, 128);
    let inspect_overlay = Color32::from_rgba_unmultiplied(212, 124, 34, 72);

    let pixels_per_point = ctx.pixels_per_point();
    let sprite_px = quantize_sprite_px(sq_px, pixels_per_point);

    // Active animation progress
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

    // Pass 1: squares, highlights, subtle mark fills, radial check glow, coordinates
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
            let sq_fill = if is_light { light_sq } else { dark_sq };
            if sq_fill.a() > 0 {
                painter.rect_filled(rect, 0.0, sq_fill);
            }

            if last_mv.is_some_and(|(f, t)| f == sq || t == sq) {
                painter.rect_filled(rect, 0.0, last_move_overlay);
            }
            if input.premove.is_some_and(|(f, t)| f == sq || t == sq) {
                painter.rect_filled(rect, 0.0, premove_overlay);
            }
            if *input.selected == Some(sq) {
                painter.rect_filled(rect, 0.0, sel_overlay);
            }
            if active_hints.2 == Some(sq) {
                painter.rect_filled(rect, 0.0, inspect_overlay);
            }
            if let Some(mark) = input.annotations.squares.iter().find(|m| m.key == sq) {
                let pending_erase =
                    live_right.is_some_and(|(o, d, b)| o == d && o == sq && b == mark.brush);
                paint_square_mark_fill(&painter, rect, mark.brush, false, pending_erase);
            } else if let Some((o, d, b)) = live_right {
                if o == d && o == sq {
                    paint_square_mark_fill(&painter, rect, b, true, false);
                }
            }
            if check_sq == Some(sq) {
                let center = rect.center();
                for (rad_mul, alpha) in [(0.52f32, 42u8), (0.42, 72), (0.31, 108), (0.20, 140)] {
                    painter.circle_filled(
                        center,
                        sq_px * rad_mul,
                        Color32::from_rgba_unmultiplied(230, 24, 24, alpha),
                    );
                }
            }

            if is_dragging && hover_sq == Some(sq) {
                painter.rect_stroke(
                    rect.shrink(1.5),
                    0.0,
                    Stroke::new(2.5, Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
                    StrokeKind::Inside,
                );
            }

            // Crisp edge labels
            let label_col = if is_light {
                Color32::from_rgba_unmultiplied(54, 42, 28, 200)
            } else {
                Color32::from_rgba_unmultiplied(248, 242, 230, 210)
            };
            if col == 0 {
                painter.text(
                    rect.left_top() + Vec2::new(3.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    (b'1' + rank) as char,
                    egui::FontId::monospace((sq_px * 0.165).clamp(9.5, 13.0)),
                    label_col,
                );
            }
            if row == 7 {
                painter.text(
                    rect.right_bottom() - Vec2::new(3.0, 1.0),
                    egui::Align2::RIGHT_BOTTOM,
                    (b'a' + file) as char,
                    egui::FontId::monospace((sq_px * 0.165).clamp(9.5, 13.0)),
                    label_col,
                );
            }
        }
    }

    // Pass 2: pieces (skipping animated destination and dimming dragged source)
    for row in 0..8u8 {
        for col in 0..8u8 {
            let (file, rank) = match input.orientation {
                PlayerSide::First => (col, 7 - row),
                PlayerSide::Second => (7 - col, row),
            };
            let sq = ChessSquare::new(file, rank).expect("0..8");
            if active_anim.is_some_and(|(_, _, to, _)| to == sq) {
                continue;
            }
            if let Some(piece) = input.state.piece_at(sq, input.view_ply) {
                let rect = sq_to_rect(sq);
                let key = piece.asset_key();
                if let Some(tex) = cache.get_chess_texture(&ctx, input.style, &key, sprite_px) {
                    let is_dragged_src = is_dragging && eph.drag_origin == Some(sq);
                    let tint = if is_dragged_src {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 78)
                    } else {
                        Color32::WHITE
                    };
                    painter.image(
                        tex.id(),
                        rect.shrink(sq_px * 0.03),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }
            }
        }
    }

    // Sliding piece animation
    if let Some((piece, from, to, eased)) = active_anim {
        let from_c = sq_to_rect(from).center();
        let to_c = sq_to_rect(to).center();
        let cur_c = from_c + (to_c - from_c) * eased;
        let rect = Rect::from_center_size(cur_c, Vec2::splat(sq_px * 0.94));
        if let Some(tex) = cache.get_chess_texture(&ctx, input.style, &piece.asset_key(), sprite_px)
        {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    // Pass 3 (above pieces): move/premove/inspect hints, square rings, and crisp arrows
    for cand in &active_hints.0 {
        paint_move_hint(
            &painter,
            sq_to_rect(cand.to),
            cand.is_capture,
            hover_sq == Some(cand.to),
            active_hints.1,
        );
    }

    for mark in &input.annotations.squares {
        let pending_erase =
            live_right.is_some_and(|(o, d, b)| o == d && o == mark.key && b == mark.brush);
        paint_square_mark_ring(
            &painter,
            sq_to_rect(mark.key),
            mark.brush,
            false,
            pending_erase,
        );
    }
    if let Some((o, d, b)) = live_right {
        if o == d && !input.annotations.is_pending_erase(o, o, b) {
            paint_square_mark_ring(&painter, sq_to_rect(o), b, true, false);
        }
    }

    for arrow in &input.annotations.arrows {
        let pending_erase = live_right
            .is_some_and(|(o, d, b)| o == arrow.from && d == arrow.to && b == arrow.brush);
        let shorten = input
            .annotations
            .arrow_dest_count(arrow.to, preview_endpoints)
            > 1;
        paint_annotation_arrow(
            &painter,
            sq_to_rect(arrow.from).center(),
            sq_to_rect(arrow.to).center(),
            sq_px,
            arrow.brush,
            false,
            pending_erase,
            shorten,
        );
    }
    if let Some((o, d, b)) = live_right {
        if o != d && !input.annotations.is_pending_erase(o, d, b) {
            let shorten = input.annotations.arrow_dest_count(d, Some((o, d))) > 1;
            paint_annotation_arrow(
                &painter,
                sq_to_rect(o).center(),
                sq_to_rect(d).center(),
                sq_px,
                b,
                true,
                false,
                shorten,
            );
        }
    }

    // Floating dragged piece with lifted shadow
    if is_dragging {
        if let (Some(from_sq), Some(pos)) = (eph.drag_origin, pointer_pos) {
            if let Some(piece) = input.state.piece_at(from_sq, input.view_ply) {
                if let Some(tex) =
                    cache.get_chess_texture(&ctx, input.style, &piece.asset_key(), sprite_px)
                {
                    let lift_rect = Rect::from_center_size(pos, Vec2::splat(sq_px * 1.12));
                    let shadow_rect = lift_rect.translate(Vec2::new(4.0, 7.0));
                    let top_painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::unique("chess_drag_ghost"),
                    ));
                    top_painter.image(
                        tex.id(),
                        shadow_rect,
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

    // Inline Chessground-style Promotion Column using real SVG piece sprites
    if let Some((from, to)) = *input.pending_promotion {
        let top_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("chess_promo_overlay"),
        ));
        top_painter.rect_filled(
            board_rect,
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 115),
        );
        let side = input.state.turn();
        let target_rect = sq_to_rect(to);
        let downward = (target_rect.top() - board_rect.top()) < sq_px * 4.0;
        let dir = if downward { 1.0 } else { -1.0 };
        let roles = [
            ChessRole::Queen,
            ChessRole::Knight,
            ChessRole::Rook,
            ChessRole::Bishop,
        ];
        let mut clicked_role = None;
        let mut clicked_inside = false;

        for (i, role) in roles.into_iter().enumerate() {
            let slot_rect = target_rect.translate(Vec2::new(0.0, dir * sq_px * (i as f32)));
            let hovered = pointer_pos.is_some_and(|p| slot_rect.contains(p));
            top_painter.circle_filled(
                slot_rect.center(),
                sq_px * 0.48,
                if hovered {
                    input.palette.warning
                } else {
                    Color32::from_rgb(232, 224, 206)
                },
            );
            top_painter.circle_stroke(
                slot_rect.center(),
                sq_px * 0.48,
                Stroke::new(2.0, Color32::from_rgb(48, 36, 26)),
            );
            let piece = ChessPiece { side, role };
            if let Some(tex) =
                cache.get_chess_texture(&ctx, input.style, &piece.asset_key(), sprite_px)
            {
                top_painter.image(
                    tex.id(),
                    slot_rect.shrink(sq_px * 0.08),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            if hovered {
                clicked_inside = true;
                if primary_pressed {
                    clicked_role = Some(role);
                }
            }
        }
        if let Some(role) = clicked_role {
            if let Ok(uci) = input.state.validate_move_uci(from, to, Some(role)) {
                output.submitted_uci = Some(uci);
            }
            *input.pending_promotion = None;
        } else if primary_pressed && !clicked_inside {
            *input.pending_promotion = None;
        }
    }

    ctx.data_mut(|d| d.insert_temp(board_id, eph));
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chess_mousedown_selects_and_executes_move_at_zero_ms() {
        let ctx = egui::Context::default();
        let mut cache = SvgAssetCache::default();
        let state = ChessMatchState::new_startpos();
        let palette = HydePalette::gruvbox_retro();
        let mut selected = None;
        let mut premove = None;
        let mut pending_promotion = None;
        let mut annotations = BoardAnnotations::default();

        let make_input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 640.0))),
            events,
            ..Default::default()
        };

        // Frame 1: warm layout so board geometry is established
        let mut out1 = ctx.run_ui(make_input(vec![]), |ui| {
            let _ = draw_chess_board(
                ui,
                &mut cache,
                ChessBoardInput {
                    state: &state,
                    view_ply: 0,
                    orientation: PlayerSide::First,
                    style: ChessPieceStyle::Cburnett,
                    surface: ChessBoardSurface::LichessBrown,
                    palette: &palette,
                    interactive: true,
                    allow_premove: false,
                    selected: &mut selected,
                    premove: &mut premove,
                    pending_promotion: &mut pending_promotion,
                    annotations: &mut annotations,
                },
            );
        });
        out1.textures_delta.clear();

        // Compute e2 and e4 coordinates inside 640x640 with frame_pad=12, side=608 (sq=76)
        let sq_px = (640.0 - 24.0 - 8.0) / 8.0;
        let origin = 16.0;
        let e2 = Pos2::new(origin + 4.5 * sq_px, origin + 6.5 * sq_px);
        let e4 = Pos2::new(origin + 4.5 * sq_px, origin + 4.5 * sq_px);

        // Frame 2: mousedown on e2 selects e2 IMMEDIATELY (no release needed)
        let mut out2 = ctx.run_ui(
            make_input(vec![
                egui::Event::PointerMoved(e2),
                egui::Event::PointerButton {
                    pos: e2,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]),
            |ui| {
                let _ = draw_chess_board(
                    ui,
                    &mut cache,
                    ChessBoardInput {
                        state: &state,
                        view_ply: 0,
                        orientation: PlayerSide::First,
                        style: ChessPieceStyle::Cburnett,
                        surface: ChessBoardSurface::LichessBrown,
                        palette: &palette,
                        interactive: true,
                        allow_premove: false,
                        selected: &mut selected,
                        premove: &mut premove,
                        pending_promotion: &mut pending_promotion,
                        annotations: &mut annotations,
                    },
                );
            },
        );
        out2.textures_delta.clear();
        assert_eq!(selected, Some(ChessSquare::new(4, 1).unwrap()));

        // Frame 3: release on e2 keeps selection, then mousedown on e4 emits e2e4 AT 0ms!
        let mut out3 = ctx.run_ui(
            make_input(vec![egui::Event::PointerButton {
                pos: e2,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }]),
            |ui| {
                let _ = draw_chess_board(
                    ui,
                    &mut cache,
                    ChessBoardInput {
                        state: &state,
                        view_ply: 0,
                        orientation: PlayerSide::First,
                        style: ChessPieceStyle::Cburnett,
                        surface: ChessBoardSurface::LichessBrown,
                        palette: &palette,
                        interactive: true,
                        allow_premove: false,
                        selected: &mut selected,
                        premove: &mut premove,
                        pending_promotion: &mut pending_promotion,
                        annotations: &mut annotations,
                    },
                );
            },
        );
        out3.textures_delta.clear();

        let mut submitted = None;
        let mut out4 = ctx.run_ui(
            make_input(vec![
                egui::Event::PointerMoved(e4),
                egui::Event::PointerButton {
                    pos: e4,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]),
            |ui| {
                submitted = draw_chess_board(
                    ui,
                    &mut cache,
                    ChessBoardInput {
                        state: &state,
                        view_ply: 0,
                        orientation: PlayerSide::First,
                        style: ChessPieceStyle::Cburnett,
                        surface: ChessBoardSurface::LichessBrown,
                        palette: &palette,
                        interactive: true,
                        allow_premove: false,
                        selected: &mut selected,
                        premove: &mut premove,
                        pending_promotion: &mut pending_promotion,
                        annotations: &mut annotations,
                    },
                )
                .submitted_uci;
            },
        );
        out4.textures_delta.clear();
        assert_eq!(submitted.as_deref(), Some("e2e4"));
    }

    #[test]
    fn right_click_marks_square_inspects_moves_and_right_drag_draws_arrow() {
        let ctx = egui::Context::default();
        let mut cache = SvgAssetCache::default();
        let state = ChessMatchState::new_startpos();
        let palette = HydePalette::gruvbox_retro();
        let mut selected = None;
        let mut premove = None;
        let mut pending_promotion = None;
        let mut annotations = BoardAnnotations::default();

        let make_input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 640.0))),
            events,
            ..Default::default()
        };

        let sq_px = (640.0 - 24.0 - 8.0) / 8.0;
        let origin = 16.0;
        let b8 = Pos2::new(origin + 1.5 * sq_px, origin + 0.5 * sq_px);
        let c6 = Pos2::new(origin + 2.5 * sq_px, origin + 2.5 * sq_px);
        let d4 = Pos2::new(origin + 3.5 * sq_px, origin + 4.5 * sq_px);

        let mut run = |events, ann: &mut BoardAnnotations<ChessSquare>| {
            let mut out = ctx.run_ui(make_input(events), |ui| {
                let _ = draw_chess_board(
                    ui,
                    &mut cache,
                    ChessBoardInput {
                        state: &state,
                        view_ply: 0,
                        orientation: PlayerSide::First,
                        style: ChessPieceStyle::Cburnett,
                        surface: ChessBoardSurface::LichessBrown,
                        palette: &palette,
                        interactive: true,
                        allow_premove: false,
                        selected: &mut selected,
                        premove: &mut premove,
                        pending_promotion: &mut pending_promotion,
                        annotations: ann,
                    },
                );
            });
            out.textures_delta.clear();
        };

        // Warm frame
        run(vec![], &mut annotations);

        // Right-click on opponent's knight (b8): marks square Green & inspects possible moves
        run(
            vec![
                egui::Event::PointerMoved(b8),
                egui::Event::PointerButton {
                    pos: b8,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut annotations,
        );
        run(
            vec![egui::Event::PointerButton {
                pos: b8,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut annotations,
        );
        assert_eq!(annotations.squares.len(), 1);
        assert_eq!(annotations.squares[0].key, ChessSquare::new(1, 7).unwrap());
        assert_eq!(annotations.squares[0].brush, AnnotationBrush::Green);
        assert_eq!(annotations.inspected, Some(ChessSquare::new(1, 7).unwrap()));

        // Right-drag b8 -> c6 with Shift draws Red arrow and clears inspected
        run(
            vec![
                egui::Event::PointerMoved(b8),
                egui::Event::PointerButton {
                    pos: b8,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::SHIFT,
                },
            ],
            &mut annotations,
        );
        run(
            vec![
                egui::Event::PointerMoved(c6),
                egui::Event::PointerButton {
                    pos: c6,
                    button: egui::PointerButton::Secondary,
                    pressed: false,
                    modifiers: egui::Modifiers::SHIFT,
                },
            ],
            &mut annotations,
        );
        assert_eq!(annotations.arrows.len(), 1);
        assert_eq!(annotations.arrows[0].from, ChessSquare::new(1, 7).unwrap());
        assert_eq!(annotations.arrows[0].to, ChessSquare::new(2, 5).unwrap());
        assert_eq!(annotations.arrows[0].brush, AnnotationBrush::Red);
        assert_eq!(annotations.inspected, None);

        // Left-click on empty square d4 clears drawings cleanly
        run(
            vec![
                egui::Event::PointerMoved(d4),
                egui::Event::PointerButton {
                    pos: d4,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut annotations,
        );
        assert!(annotations.squares.is_empty());
        assert!(annotations.arrows.is_empty());
    }
}
