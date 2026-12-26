use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

/// Pure vector UI icons drawn via `egui::Painter` so zero glyphs can ever render as `[□]` tofu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiIcon {
    ChessKnight,
    ShogiKoma,
    BotCpu,
    LocalTwoPlayers,
    PuzzleStar,
    LiveTv,
    SettingsGear,
    SoundOn,
    SoundMuted,
    FlipBoard,
    BackArrow,
    PlusWindow,
    FirstPly,
    PrevPly,
    NextPly,
    LastPly,
    Flag,
    Handshake,
    SparkHint,
    Copy,
    Refresh,
    ClearMarks,
}

/// Paints a crisp anti-aliased vector icon centered inside `rect`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: UiIcon, color: Color32) {
    let side = rect.width().min(rect.height()).max(10.0);
    let c = rect.center();
    let s = side * 0.42;
    let sw = (side * 0.095).clamp(1.3, 2.6);
    let stroke = Stroke::new(sw, color);

    match icon {
        UiIcon::ChessKnight => {
            // Clean knight silhouette polygon + eye dot
            let pts = [
                Pos2::new(c.x - s * 0.70, c.y + s * 0.85),
                Pos2::new(c.x + s * 0.72, c.y + s * 0.85),
                Pos2::new(c.x + s * 0.62, c.y - s * 0.05),
                Pos2::new(c.x + s * 0.25, c.y - s * 0.82),
                Pos2::new(c.x - s * 0.15, c.y - s * 0.62),
                Pos2::new(c.x - s * 0.72, c.y - s * 0.02),
                Pos2::new(c.x - s * 0.45, c.y + s * 0.20),
                Pos2::new(c.x - s * 0.02, c.y + s * 0.02),
                Pos2::new(c.x - s * 0.48, c.y + s * 0.60),
            ];
            painter.add(egui::Shape::convex_polygon(
                pts.to_vec(),
                color,
                Stroke::NONE,
            ));
        }
        UiIcon::ShogiKoma => {
            // Traditional pentagonal koma outline + inner horizontal bar
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.90),
                Pos2::new(c.x + s * 0.68, c.y - s * 0.42),
                Pos2::new(c.x + s * 0.82, c.y + s * 0.85),
                Pos2::new(c.x - s * 0.82, c.y + s * 0.85),
                Pos2::new(c.x - s * 0.68, c.y - s * 0.42),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.34, c.y + s * 0.12),
                    Pos2::new(c.x + s * 0.34, c.y + s * 0.12),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.26),
                    Pos2::new(c.x, c.y + s * 0.46),
                ],
                stroke,
            );
        }
        UiIcon::BotCpu => {
            let body =
                Rect::from_center_size(c + Vec2::new(0.0, s * 0.12), Vec2::new(s * 1.45, s * 1.15));
            painter.rect_stroke(body, side * 0.14, stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x, body.top()), Pos2::new(c.x, c.y - s * 0.85)],
                stroke,
            );
            painter.circle_filled(Pos2::new(c.x, c.y - s * 0.88), sw * 0.95, color);
            painter.circle_filled(Pos2::new(c.x - s * 0.30, body.center().y), sw * 0.95, color);
            painter.circle_filled(Pos2::new(c.x + s * 0.30, body.center().y), sw * 0.95, color);
        }
        UiIcon::LocalTwoPlayers => {
            let r = s * 0.30;
            painter.circle_stroke(Pos2::new(c.x - s * 0.36, c.y - s * 0.36), r, stroke);
            painter.circle_stroke(Pos2::new(c.x + s * 0.36, c.y - s * 0.36), r, stroke);
            let arc_l = [
                Pos2::new(c.x - s * 0.86, c.y + s * 0.72),
                Pos2::new(c.x - s * 0.62, c.y + s * 0.20),
                Pos2::new(c.x - s * 0.10, c.y + s * 0.20),
                Pos2::new(c.x + s * 0.04, c.y + s * 0.72),
            ];
            let arc_r = [
                Pos2::new(c.x - s * 0.04, c.y + s * 0.72),
                Pos2::new(c.x + s * 0.12, c.y + s * 0.20),
                Pos2::new(c.x + s * 0.62, c.y + s * 0.20),
                Pos2::new(c.x + s * 0.86, c.y + s * 0.72),
            ];
            painter.add(egui::Shape::line(arc_l.to_vec(), stroke));
            painter.add(egui::Shape::line(arc_r.to_vec(), stroke));
        }
        UiIcon::PuzzleStar => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
                let rad = if i % 2 == 0 { s * 0.92 } else { s * 0.40 };
                pts.push(Pos2::new(c.x + ang.cos() * rad, c.y + ang.sin() * rad));
            }
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        UiIcon::LiveTv => {
            painter.circle_stroke(c, s * 0.78, stroke);
            painter.circle_filled(c, s * 0.30, color);
        }
        UiIcon::SettingsGear => {
            painter.circle_stroke(c, s * 0.56, stroke);
            painter.circle_stroke(c, s * 0.24, stroke);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = Pos2::new(c.x + ang.cos() * s * 0.56, c.y + ang.sin() * s * 0.56);
                let p1 = Pos2::new(c.x + ang.cos() * s * 0.88, c.y + ang.sin() * s * 0.88);
                painter.line_segment([p0, p1], Stroke::new(sw * 1.15, color));
            }
        }
        UiIcon::SoundOn => {
            let cone = vec![
                Pos2::new(c.x - s * 0.80, c.y - s * 0.28),
                Pos2::new(c.x - s * 0.38, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.06, c.y - s * 0.68),
                Pos2::new(c.x + s * 0.06, c.y + s * 0.68),
                Pos2::new(c.x - s * 0.38, c.y + s * 0.28),
                Pos2::new(c.x - s * 0.80, c.y + s * 0.28),
            ];
            painter.add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));
            // Two crisp wave arcs approximated by 5 segments
            for rad in [s * 0.42, s * 0.76] {
                let mut arc = Vec::new();
                for k in -2..=2 {
                    let a = (k as f32) * 0.36;
                    arc.push(Pos2::new(
                        c.x + s * 0.08 + a.cos() * rad,
                        c.y + a.sin() * rad,
                    ));
                }
                painter.add(egui::Shape::line(arc, stroke));
            }
        }
        UiIcon::SoundMuted => {
            let cone = vec![
                Pos2::new(c.x - s * 0.80, c.y - s * 0.28),
                Pos2::new(c.x - s * 0.38, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.06, c.y - s * 0.68),
                Pos2::new(c.x + s * 0.06, c.y + s * 0.68),
                Pos2::new(c.x - s * 0.38, c.y + s * 0.28),
                Pos2::new(c.x - s * 0.80, c.y + s * 0.28),
            ];
            painter.add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.30, c.y - s * 0.32),
                    Pos2::new(c.x + s * 0.86, c.y + s * 0.32),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.86, c.y - s * 0.32),
                    Pos2::new(c.x + s * 0.30, c.y + s * 0.32),
                ],
                stroke,
            );
        }
        UiIcon::FlipBoard | UiIcon::Refresh => {
            let r = s * 0.72;
            let mut top_arc = Vec::new();
            for i in 0..=8 {
                let a = std::f32::consts::PI * 1.1 + (i as f32 / 8.0) * std::f32::consts::PI * 0.85;
                top_arc.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            if let Some(&end) = top_arc.last() {
                painter.add(egui::Shape::line(top_arc, stroke));
                painter.line_segment([end, end + Vec2::new(-s * 0.34, -s * 0.04)], stroke);
                painter.line_segment([end, end + Vec2::new(-s * 0.04, -s * 0.34)], stroke);
            }
            let mut bot_arc = Vec::new();
            for i in 0..=8 {
                let a = std::f32::consts::PI * 0.1 + (i as f32 / 8.0) * std::f32::consts::PI * 0.85;
                bot_arc.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            if let Some(&end) = bot_arc.last() {
                painter.add(egui::Shape::line(bot_arc, stroke));
                painter.line_segment([end, end + Vec2::new(s * 0.34, s * 0.04)], stroke);
                painter.line_segment([end, end + Vec2::new(s * 0.04, s * 0.34)], stroke);
            }
        }
        UiIcon::BackArrow => {
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.72, c.y),
                    Pos2::new(c.x - s * 0.65, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.65, c.y),
                    Pos2::new(c.x - s * 0.10, c.y - s * 0.52),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.65, c.y),
                    Pos2::new(c.x - s * 0.10, c.y + s * 0.52),
                ],
                stroke,
            );
        }
        UiIcon::PlusWindow => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.65, c.y),
                    Pos2::new(c.x + s * 0.65, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.65),
                    Pos2::new(c.x, c.y + s * 0.65),
                ],
                stroke,
            );
        }
        UiIcon::FirstPly => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.58, c.y - s * 0.58),
                    Pos2::new(c.x - s * 0.58, c.y + s * 0.58),
                ],
                stroke,
            );
            let tri = vec![
                Pos2::new(c.x - s * 0.30, c.y),
                Pos2::new(c.x + s * 0.56, c.y - s * 0.56),
                Pos2::new(c.x + s * 0.56, c.y + s * 0.56),
            ];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::PrevPly => {
            let tri = vec![
                Pos2::new(c.x - s * 0.45, c.y),
                Pos2::new(c.x + s * 0.45, c.y - s * 0.58),
                Pos2::new(c.x + s * 0.45, c.y + s * 0.58),
            ];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::NextPly => {
            let tri = vec![
                Pos2::new(c.x + s * 0.45, c.y),
                Pos2::new(c.x - s * 0.45, c.y - s * 0.58),
                Pos2::new(c.x - s * 0.45, c.y + s * 0.58),
            ];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::LastPly => {
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.58, c.y - s * 0.58),
                    Pos2::new(c.x + s * 0.58, c.y + s * 0.58),
                ],
                stroke,
            );
            let tri = vec![
                Pos2::new(c.x + s * 0.30, c.y),
                Pos2::new(c.x - s * 0.56, c.y - s * 0.56),
                Pos2::new(c.x - s * 0.56, c.y + s * 0.56),
            ];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::Flag => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.50, c.y - s * 0.78),
                    Pos2::new(c.x - s * 0.50, c.y + s * 0.80),
                ],
                stroke,
            );
            let flag = vec![
                Pos2::new(c.x - s * 0.46, c.y - s * 0.72),
                Pos2::new(c.x + s * 0.68, c.y - s * 0.35),
                Pos2::new(c.x - s * 0.46, c.y + s * 0.08),
            ];
            painter.add(egui::Shape::convex_polygon(flag, color, Stroke::NONE));
        }
        UiIcon::Handshake => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.72, c.y - s * 0.25),
                    Pos2::new(c.x + s * 0.72, c.y - s * 0.25),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.72, c.y + s * 0.25),
                    Pos2::new(c.x + s * 0.72, c.y + s * 0.25),
                ],
                stroke,
            );
        }
        UiIcon::SparkHint => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.88),
                Pos2::new(c.x + s * 0.24, c.y - s * 0.24),
                Pos2::new(c.x + s * 0.88, c.y),
                Pos2::new(c.x + s * 0.24, c.y + s * 0.24),
                Pos2::new(c.x, c.y + s * 0.88),
                Pos2::new(c.x - s * 0.24, c.y + s * 0.24),
                Pos2::new(c.x - s * 0.88, c.y),
                Pos2::new(c.x - s * 0.24, c.y - s * 0.24),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        UiIcon::Copy => {
            let back = Rect::from_min_size(
                Pos2::new(c.x - s * 0.58, c.y - s * 0.68),
                Vec2::new(s * 0.96, s * 1.08),
            );
            let front = Rect::from_min_size(
                Pos2::new(c.x - s * 0.24, c.y - s * 0.34),
                Vec2::new(s * 0.96, s * 1.08),
            );
            painter.rect_stroke(back, 2.0, stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(front, 2.0, stroke, egui::StrokeKind::Inside);
        }
        UiIcon::ClearMarks => {
            painter.circle_stroke(c, s * 0.68, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.72, c.y + s * 0.72),
                    Pos2::new(c.x + s * 0.72, c.y - s * 0.72),
                ],
                Stroke::new(sw * 1.15, color),
            );
        }
    }
}

/// Crisp button pairing a vector `UiIcon` with optional localized text.
pub fn icon_button(
    ui: &mut Ui,
    icon: UiIcon,
    label: Option<&str>,
    min_size: Vec2,
    fg_color: Color32,
) -> Response {
    let icon_sz = 16.0;
    let text_w = label
        .map(|s| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(s.to_owned(), FontId::proportional(13.0), fg_color)
                    .size()
                    .x
            }) + 6.0
        })
        .unwrap_or(0.0);
    let desired = Vec2::new(
        (icon_sz + text_w + 18.0).max(min_size.x),
        min_size.y.max(30.0),
    );
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let visuals = ui.style().interact(&resp);
    let painter = ui.painter();
    painter.rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
    painter.rect_stroke(
        rect,
        visuals.corner_radius,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );

    if let Some(txt) = label {
        let start_x = rect.center().x - (icon_sz + text_w) * 0.5;
        let icon_rect = Rect::from_center_size(
            Pos2::new(start_x + icon_sz * 0.5, rect.center().y),
            Vec2::splat(icon_sz),
        );
        paint_icon(painter, icon_rect, icon, fg_color);
        painter.text(
            Pos2::new(icon_rect.right() + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            txt,
            FontId::proportional(13.0),
            fg_color,
        );
    } else {
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_sz));
        paint_icon(painter, icon_rect, icon, fg_color);
    }

    resp
}
