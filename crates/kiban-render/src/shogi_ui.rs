use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiban_shogi::{PromotionRule, ShogiMatchState, ShogiPiece, ShogiPieceKind, ShogiSquare};
use kiban_types::{PlayerSide, ShogiPieceStyle};

use crate::assets::SvgAssetCache;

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
    let board_side = (avail.x - 24.0)
        .min(avail.y - tray_h * 2.0 - 28.0)
        .max(240.0);
    let cell_w = board_side / 9.0;
    let cell_h = board_side / 9.0;
    let sprite_px = (cell_w as u32).clamp(28, 140);

    ui.vertical(|ui| {
        // Top Komadai (opponent)
        let allow_top_hand_click = input.interactive && is_live && top_side == input.state.turn();
        draw_komadai_tray(
            ui,
            cache,
            input.state,
            input.view_ply,
            input.style,
            top_side,
            tray_h,
            allow_top_hand_click,
            input.selected,
        );

        ui.add_space(6.0);

        let (board_rect, response) =
            ui.allocate_exact_size(Vec2::splat(board_side), Sense::click());
        let painter = ui.painter_at(board_rect);

        // Traditional Kaya wood board surface
        let wood_bg = Color32::from_rgb(232, 198, 134);
        let wood_border = Color32::from_rgb(104, 68, 32);
        let line_color = Color32::from_rgb(65, 42, 20);
        let last_hi = Color32::from_rgba_unmultiplied(238, 180, 40, 130);
        let sel_hi = Color32::from_rgba_unmultiplied(40, 130, 70, 125);

        painter.rect_filled(board_rect, 2.0, wood_bg);
        painter.rect_stroke(
            board_rect,
            2.0,
            Stroke::new(2.0, wood_border),
            StrokeKind::Inside,
        );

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

        let sq_to_grid = |sq: ShogiSquare| -> (u8, u8) {
            match input.orientation {
                PlayerSide::First => (9 - sq.file, sq.rank - 1),
                PlayerSide::Second => (sq.file - 1, 9 - sq.rank),
            }
        };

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

        // Optional movement guide for currently selected board piece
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

                // Grid lines
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, line_color), StrokeKind::Inside);

                // Piece SVG (relative orientation flips Gote pieces when board is flipped)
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
                    if let Some(tex) =
                        cache.get_shogi_texture(ui.ctx(), input.style, &key, sprite_px)
                    {
                        painter.image(
                            tex.id(),
                            rect.shrink(cell_w * 0.04),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }

                // Legal normal target hints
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

                // Legal drop hints
                if legal_drops.contains(&sq) {
                    painter.circle_filled(
                        rect.center(),
                        cell_w * 0.12,
                        Color32::from_rgba_unmultiplied(30, 95, 195, 165),
                    );
                }

                // File & rank labels along top/right edges
                if row == 0 {
                    painter.text(
                        rect.center_top() + Vec2::new(0.0, 1.0),
                        egui::Align2::CENTER_TOP,
                        sq.file.to_string(),
                        egui::FontId::proportional((cell_w * 0.18).max(9.0)),
                        Color32::from_rgb(90, 56, 24),
                    );
                }
                if col == 8 {
                    painter.text(
                        rect.right_center() - Vec2::new(2.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        ShogiSquare::rank_kanji(sq.rank),
                        egui::FontId::proportional((cell_w * 0.18).max(9.0)),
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

        // Board click handling
        if input.interactive && is_live && input.pending_promotion.is_none() && response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let col = ((pos.x - board_rect.left()) / cell_w) as u8;
                let row = ((pos.y - board_rect.top()) / cell_h) as u8;
                if let Some(clicked) = grid_to_sq(col, row) {
                    match *input.selected {
                        Some(ShogiSelection::Hand(kind)) => {
                            if legal_drops.contains(&clicked) {
                                if let Some(ch) = kind.usi_drop_char() {
                                    output.submitted_usi =
                                        Some(format!("{ch}*{}", clicked.to_usi()));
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
        }

        let _ = sq_to_grid; // kept for symmetry clarity

        ui.add_space(6.0);

        // Bottom Komadai (current player orientation)
        let allow_hand_click = input.interactive && is_live && bottom_side == input.state.turn();
        draw_komadai_tray(
            ui,
            cache,
            input.state,
            input.view_ply,
            input.style,
            bottom_side,
            tray_h,
            allow_hand_click,
            input.selected,
        );
    });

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
                    if ui.button("Mantener sin promover").clicked() {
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
    cache: &mut SvgAssetCache,
    state: &ShogiMatchState,
    view_ply: usize,
    style: ShogiPieceStyle,
    side: PlayerSide,
    height: f32,
    clickable: bool,
    selected: &mut Option<ShogiSelection>,
) {
    let counts = state.hand_counts(side, view_ply);
    let label = match side {
        PlayerSide::First => "駒台 先手",
        PlayerSide::Second => "駒台 後手",
    };
    egui::Frame::NONE
        .fill(Color32::from_rgb(72, 50, 32))
        .stroke(Stroke::new(1.0, Color32::from_rgb(138, 98, 56)))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_min_height(height - 8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .color(Color32::from_rgb(245, 224, 180))
                        .strong(),
                );
                if counts.is_empty() {
                    ui.label(
                        egui::RichText::new("(vacío)")
                            .color(Color32::from_rgb(190, 170, 140))
                            .small(),
                    );
                }
                for (kind, count) in counts {
                    let is_sel = clickable && *selected == Some(ShogiSelection::Hand(kind));
                    let piece = ShogiPiece {
                        side: PlayerSide::First,
                        kind,
                    };
                    let key = piece.asset_key();
                    let resp = ui.horizontal(|ui| {
                        let btn_size = Vec2::splat(height - 12.0);
                        let (r, rresp) = ui.allocate_exact_size(
                            btn_size,
                            if clickable {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        if is_sel {
                            ui.painter().rect_filled(
                                r,
                                3.0,
                                Color32::from_rgba_unmultiplied(60, 180, 90, 120),
                            );
                        }
                        if let Some(tex) = cache.get_shogi_texture(ui.ctx(), style, &key, 48) {
                            ui.painter().image(
                                tex.id(),
                                r,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        if count > 1 {
                            ui.label(
                                egui::RichText::new(format!("×{count}"))
                                    .color(Color32::WHITE)
                                    .strong(),
                            );
                        }
                        rresp
                    });
                    if clickable && resp.inner.clicked() {
                        if is_sel {
                            *selected = None;
                        } else {
                            *selected = Some(ShogiSelection::Hand(kind));
                        }
                    }
                }
            });
        });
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
