use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use kiban_render::HydePalette;
use kiban_types::{ClockSnapshot, GameKind, PlayerSide, QuickPoolPreset};

use crate::state::{BoardState, GameSession};

/// Segmented game selector pill (`Ajedrez` | `Shogi`) styled to HyDE tokens.
pub fn draw_game_switcher_pill(
    ui: &mut Ui,
    p: &HydePalette,
    active: GameKind,
    width: f32,
    height: f32,
) -> Option<GameKind> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let r = CornerRadius::same(p.corner_radius.saturating_add(2));

    painter.rect_filled(rect, r, p.bg_extreme);
    painter.rect_stroke(
        rect,
        r,
        Stroke::new(1.0, p.border_subtle),
        StrokeKind::Inside,
    );

    let pad = 3.0;
    let half_w = (rect.width() - pad * 3.0) * 0.5;
    let chess_rect = Rect::from_min_size(
        Pos2::new(rect.left() + pad, rect.top() + pad),
        Vec2::new(half_w, rect.height() - pad * 2.0),
    );
    let shogi_rect = Rect::from_min_size(
        Pos2::new(chess_rect.right() + pad, rect.top() + pad),
        Vec2::new(half_w, rect.height() - pad * 2.0),
    );

    let mut chosen = None;
    for (kind, sub_rect, label) in [
        (GameKind::Chess, chess_rect, "♔  Ajedrez"),
        (GameKind::Shogi, shogi_rect, "玉  Shogi"),
    ] {
        let resp = ui.interact(
            sub_rect,
            ui.scope_id().with(("game_pill", kind as u8, height as u32)),
            Sense::click(),
        );
        let is_active = active == kind;
        let fill = if is_active {
            p.accent_primary
        } else if resp.hovered() {
            p.bg_card_hover
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(sub_rect, CornerRadius::same(p.corner_radius), fill);
        let text_col = if is_active { p.accent_fg } else { p.fg_muted };
        painter.text(
            sub_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional((height * 0.40).clamp(13.0, 17.0)),
            text_col,
        );
        if resp.clicked() && !is_active {
            chosen = Some(kind);
        }
    }
    chosen
}

/// Large one-click quick pairing card inspired by Lichess/Lishogi pools.
pub fn draw_quick_pool_card(
    ui: &mut Ui,
    p: &HydePalette,
    preset: QuickPoolPreset,
    shortcut_idx: usize,
    rated: bool,
    card_size: Vec2,
) -> bool {
    let size = Vec2::new(card_size.x.max(120.0), card_size.y.max(88.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter_at(rect);
    let r = CornerRadius::same(p.corner_radius.saturating_add(2));

    let fill = if resp.is_pointer_button_down_on() {
        p.bg_extreme
    } else if resp.hovered() {
        p.bg_card_hover
    } else {
        p.bg_card
    };
    let stroke_col = if resp.hovered() {
        p.border_active
    } else {
        p.border_subtle
    };
    let stroke_w = if resp.hovered() { 1.75 } else { 1.0 };

    painter.rect_filled(rect, r, fill);
    painter.rect_stroke(
        rect,
        r,
        Stroke::new(stroke_w, stroke_col),
        StrokeKind::Inside,
    );

    // Subtle hotkey badge in top-right corner
    painter.text(
        Pos2::new(rect.right() - 10.0, rect.top() + 8.0),
        Align2::RIGHT_TOP,
        shortcut_idx.to_string(),
        FontId::monospace(11.0),
        p.fg_muted.gamma_multiply(0.75),
    );

    // Primary tabular clock numeral
    let font_sz = if preset.clock_label.len() > 10 {
        20.0
    } else {
        24.0
    };
    painter.text(
        Pos2::new(rect.center().x, rect.center().y - 10.0),
        Align2::CENTER_CENTER,
        preset.clock_label,
        FontId::monospace(font_sz),
        p.fg_primary,
    );

    // Calm subtitle with rated/casual state
    let mode_txt = if rated { "Puntuada" } else { "Amistosa" };
    painter.text(
        Pos2::new(rect.center().x, rect.center().y + 18.0),
        Align2::CENTER_CENTER,
        format!("{} · {mode_txt}", preset.subtitle),
        FontId::proportional(12.5),
        p.fg_muted,
    );

    if resp.hovered() {
        let bar = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.bottom() - 5.0),
            Vec2::new(rect.width() * 0.34, 3.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), p.accent_primary);
    }

    resp.clicked()
}

/// Secondary mode tile (`Contra la máquina`, `2 jugadores`, `Puzzles`, `En vivo`).
pub fn draw_secondary_mode_card(
    ui: &mut Ui,
    p: &HydePalette,
    glyph: &str,
    title: &str,
    subtitle: &str,
    active: bool,
    size: Vec2,
) -> bool {
    let sz = Vec2::new(size.x.max(120.0), size.y.max(70.0));
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());
    let painter = ui.painter_at(rect);
    let r = CornerRadius::same(p.corner_radius.saturating_add(1));

    let fill = if active || resp.hovered() {
        p.bg_card_hover
    } else {
        p.bg_surface
    };
    let border = if active || resp.hovered() {
        p.border_active
    } else {
        p.border_subtle
    };
    painter.rect_filled(rect, r, fill);
    painter.rect_stroke(
        rect,
        r,
        Stroke::new(if active { 1.6 } else { 1.0 }, border),
        StrokeKind::Inside,
    );

    let badge_center = Pos2::new(rect.left() + 26.0, rect.center().y);
    painter.circle_filled(
        badge_center,
        15.0,
        if active {
            p.accent_primary
        } else {
            p.accent_primary.gamma_multiply(0.22)
        },
    );
    painter.text(
        badge_center,
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(15.0),
        if active { p.accent_fg } else { p.border_active },
    );

    painter.text(
        Pos2::new(rect.left() + 50.0, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.0),
        p.fg_primary,
    );
    painter.text(
        Pos2::new(rect.left() + 50.0, rect.center().y + 11.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.5),
        p.fg_muted,
    );

    resp.clicked()
}

/// Animated concentric matchmaking radar inside the same window.
pub fn draw_matchmaking_radar(
    ui: &mut Ui,
    p: &HydePalette,
    game: GameKind,
    preset_label: &str,
    subtitle: &str,
    elapsed_secs: u64,
) -> bool {
    let time = ui.input(|i| i.time) as f32;
    let mut cancelled = false;

    ui.vertical_centered(|ui| {
        let card_w = (ui.available_width() - 32.0).clamp(320.0, 520.0);
        egui::Frame::NONE
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.5, p.border_active))
            .corner_radius(CornerRadius::same(p.corner_radius.saturating_add(4)))
            .inner_margin(egui::Margin::symmetric(28, 28))
            .show(ui, |ui| {
                ui.set_width(card_w - 56.0);
                ui.vertical_centered(|ui| {
                    let (radar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(220.0, 170.0), Sense::hover());
                    let painter = ui.painter_at(radar_rect);
                    let center = radar_rect.center();

                    for i in 0..3 {
                        let phase = (time * 0.65 + i as f32 * 0.33).fract();
                        let radius = 18.0 + phase * 68.0;
                        let alpha = ((1.0 - phase) * 200.0) as u8;
                        let col = if i % 2 == 0 {
                            Color32::from_rgba_unmultiplied(
                                p.border_active.r(),
                                p.border_active.g(),
                                p.border_active.b(),
                                alpha,
                            )
                        } else {
                            Color32::from_rgba_unmultiplied(
                                p.accent_primary.r(),
                                p.accent_primary.g(),
                                p.accent_primary.b(),
                                alpha,
                            )
                        };
                        painter.circle_stroke(center, radius, Stroke::new(2.2, col));
                    }

                    painter.circle_filled(center, 22.0, p.accent_primary);
                    painter.text(
                        center,
                        Align2::CENTER_CENTER,
                        if game == GameKind::Chess {
                            "♔"
                        } else {
                            "玉"
                        },
                        FontId::proportional(20.0),
                        p.accent_fg,
                    );

                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Buscando rival...")
                            .size(22.0)
                            .strong()
                            .color(p.fg_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("{} · {}", game.label(), preset_label))
                            .monospace()
                            .size(16.0)
                            .color(p.border_active),
                    );
                    ui.label(egui::RichText::new(subtitle).size(13.0).color(p.fg_muted));
                    ui.add_space(10.0);
                    let mins = elapsed_secs / 60;
                    let secs = elapsed_secs % 60;
                    ui.label(
                        egui::RichText::new(format!("{mins:02}:{secs:02}"))
                            .monospace()
                            .size(20.0)
                            .color(p.warning),
                    );
                    ui.add_space(16.0);

                    let cancel_btn = egui::Button::new(
                        egui::RichText::new("Cancelar búsqueda  (Esc)")
                            .size(14.0)
                            .color(p.fg_primary),
                    )
                    .fill(p.bg_card_hover)
                    .stroke(Stroke::new(1.2, p.danger))
                    .min_size(Vec2::new(220.0, 40.0));
                    if ui.add(cancel_btn).clicked() {
                        cancelled = true;
                    }
                });
            });
    });

    cancelled
}

/// Clean tabular clock card highlighting active turn and Byoyomi/low time.
pub fn draw_player_clock_card(
    ui: &mut Ui,
    p: &HydePalette,
    sess: &GameSession,
    side: PlayerSide,
    now_ms: u64,
) {
    let player = match side {
        PlayerSide::First => &sess.first_player,
        PlayerSide::Second => &sess.second_player,
    };
    let (rem_ms, in_byo) = sess.clock.live_remaining(side, now_ms);
    let has_clock =
        sess.clock.first_ms > 0 || sess.clock.second_ms > 0 || sess.clock.byoyomi_ms > 0;
    let is_turn = sess.clock.active_side == Some(side) && !sess.status.is_finished();
    let is_low = has_clock && (in_byo || rem_ms < 30_000);
    let clock_str = if !has_clock {
        "∞".to_owned()
    } else {
        ClockSnapshot::format_time(rem_ms, in_byo)
    };

    let bg = if is_turn {
        if is_low {
            p.danger
        } else {
            p.accent_primary
        }
    } else {
        p.bg_card
    };
    let fg = if is_turn {
        if is_low {
            Color32::WHITE
        } else {
            p.accent_fg
        }
    } else {
        p.fg_primary
    };
    let sub_fg = if is_turn {
        fg.gamma_multiply(0.85)
    } else {
        p.fg_muted
    };

    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(
            if is_turn { 1.5 } else { 1.0 },
            if is_turn {
                p.border_active
            } else {
                p.border_subtle
            },
        ))
        .corner_radius(CornerRadius::same(p.corner_radius))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        egui::RichText::new(side.label(sess.board.game_kind()))
                            .size(11.5)
                            .color(sub_fg),
                    );
                    let r = player.rating.map(|n| format!("  {n}")).unwrap_or_default();
                    ui.label(
                        egui::RichText::new(format!("{}{r}", player.name))
                            .size(14.5)
                            .strong()
                            .color(fg),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(clock_str)
                            .monospace()
                            .size(22.0)
                            .strong()
                            .color(fg),
                    );
                });
            });
        });
}

/// Two-column move list (`1.  e4   e5` or `1.  7g7f   3c3d`) with clickable plies.
pub fn draw_two_column_move_table(
    ui: &mut Ui,
    p: &HydePalette,
    sess: &mut GameSession,
    max_height: f32,
) {
    let labels: Vec<String> = match &sess.board {
        BoardState::Chess { match_state, .. } => match_state.san_moves.clone(),
        BoardState::Shogi { match_state, .. } => match_state.usi_moves.clone(),
    };
    egui::Frame::NONE
        .fill(p.bg_extreme)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(p.corner_radius))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(format!("moves_tbl_{}", sess.id))
                .max_height(max_height)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if labels.is_empty() {
                        ui.label(
                            egui::RichText::new("Sin jugadas todavía")
                                .size(12.5)
                                .color(p.fg_muted),
                        );
                        return;
                    }
                    let total_rows = labels.len().div_ceil(2);
                    for row in 0..total_rows {
                        let first_idx = row * 2;
                        let second_idx = first_idx + 1;
                        let row_bg = if row % 2 == 1 {
                            p.bg_card.gamma_multiply(0.55)
                        } else {
                            Color32::TRANSPARENT
                        };
                        egui::Frame::NONE
                            .fill(row_bg)
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(4, 2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [28.0, 20.0],
                                        egui::Label::new(
                                            egui::RichText::new(format!("{}.", row + 1))
                                                .monospace()
                                                .size(12.0)
                                                .color(p.fg_muted),
                                        ),
                                    );
                                    for idx in [first_idx, second_idx] {
                                        if let Some(lbl) = labels.get(idx) {
                                            let is_cur = sess.view_ply == idx + 1;
                                            let txt = egui::RichText::new(lbl)
                                                .monospace()
                                                .size(13.0)
                                                .color(if is_cur {
                                                    p.accent_fg
                                                } else {
                                                    p.fg_primary
                                                });
                                            let btn = egui::Button::new(txt)
                                                .fill(if is_cur {
                                                    p.accent_primary
                                                } else {
                                                    Color32::TRANSPARENT
                                                })
                                                .frame(is_cur)
                                                .min_size(Vec2::new(82.0, 22.0));
                                            if ui.add(btn).clicked() {
                                                sess.view_ply = idx + 1;
                                            }
                                        }
                                    }
                                });
                            });
                    }
                });
        });
}
