use std::path::{Path, PathBuf};

use egui::Color32;
use kiban_chess::{ChessMatchState, ChessSquare};
use kiban_shogi::{ShogiMatchState, ShogiPiece, ShogiSquare};
use kiban_types::{ChessPieceStyle, GameKind, PlayerSide, QuickPoolPreset, ShogiPieceStyle};
use resvg::tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform,
};

use crate::assets::SvgAssetCache;
use crate::theme::HydePalette;

/// Pure CPU offscreen snapshot generator used by `cargo xtask snapshot`.
/// Renders 5 complete 1280x800 UI scenes aligned with HyDE theming.
/// Never opens any Wayland/X11 window and never touches `wayvnc` monitor 3.
pub fn generate_all_snapshots(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("create_dir_all failed: {e}"))?;
    let mut cache = SvgAssetCache::default();
    let mut paths = Vec::new();

    let gruvbox = HydePalette::gruvbox_retro();
    let mocha = HydePalette::catppuccin_mocha();
    let chess = ChessMatchState::from_fen_and_uci("startpos", "e2e4 e7e5 g1f3 b8c6")
        .map_err(|e| e.to_string())?;
    let shogi = ShogiMatchState::from_sfen_and_usi("startpos", "7g7f 3c3d 8h2b+ 3a2b B*5e")
        .map_err(|e| e.to_string())?;

    // 1. Chess Mode Picker (HyDE Gruvbox Retro)
    let p1 = out_dir.join("01_chess_mode_picker_hyde.png");
    let mut pix1 = new_canvas(1280, 800, skia(gruvbox.bg_base))?;
    render_header(&mut pix1, &gruvbox, true, true);
    render_mode_picker(&mut pix1, &gruvbox, GameKind::Chess);
    save_png(&pix1, &p1)?;
    paths.push(p1);

    // 2. Shogi Matchmaking Radar (same window transition)
    let p2 = out_dir.join("02_shogi_matchmaking_hyde.png");
    let mut pix2 = new_canvas(1280, 800, skia(gruvbox.bg_base))?;
    render_header(&mut pix2, &gruvbox, false, false);
    // Subtle dimmed Kaya board behind radar
    render_shogi_board_with_komadai(
        &mut pix2,
        &mut cache,
        &shogi,
        ShogiPieceStyle::TwoKanjiWood,
        &gruvbox,
        350.0,
        120.0,
        580.0,
    );
    fill_rect(
        &mut pix2,
        0.0,
        48.0,
        1280.0,
        752.0,
        Color::from_rgba8(24, 24, 24, 195),
    );
    render_radar_overlay(&mut pix2, &gruvbox, 640.0, 410.0);
    save_png(&pix2, &p2)?;
    paths.push(p2);

    // 3. Chess Focused Arena (HyDE Gruvbox Retro)
    let p3 = out_dir.join("03_chess_arena_hyde.png");
    let mut pix3 = new_canvas(1280, 800, skia(gruvbox.bg_base))?;
    render_header(&mut pix3, &gruvbox, false, true);
    render_chess_scene(
        &mut pix3,
        &mut cache,
        &chess,
        ChessPieceStyle::Cburnett,
        &gruvbox,
        140.0,
        92.0,
        640.0,
    );
    render_arena_sidebar(&mut pix3, &gruvbox, 920.0, 78.0, 320.0, 682.0, false);
    save_png(&pix3, &p3)?;
    paths.push(p3);

    // 4. Shogi Focused Arena + aligned Komadai (HyDE Gruvbox Retro)
    let p4 = out_dir.join("04_shogi_arena_komadai_hyde.png");
    let mut pix4 = new_canvas(1280, 800, skia(gruvbox.bg_base))?;
    render_header(&mut pix4, &gruvbox, false, false);
    render_shogi_board_with_komadai(
        &mut pix4,
        &mut cache,
        &shogi,
        ShogiPieceStyle::TwoKanjiWood,
        &gruvbox,
        175.0,
        78.0,
        572.0,
    );
    render_arena_sidebar(&mut pix4, &gruvbox, 920.0, 78.0, 320.0, 682.0, true);
    save_png(&pix4, &p4)?;
    paths.push(p4);

    // 5. Shogi Arena rendered in Catppuccin Mocha (proving HyDE theme portability)
    let p5 = out_dir.join("05_shogi_catppuccin_mocha.png");
    let mut pix5 = new_canvas(1280, 800, skia(mocha.bg_base))?;
    render_header(&mut pix5, &mocha, false, false);
    render_shogi_board_with_komadai(
        &mut pix5,
        &mut cache,
        &shogi,
        ShogiPieceStyle::OneKanji,
        &mocha,
        175.0,
        78.0,
        572.0,
    );
    render_arena_sidebar(&mut pix5, &mocha, 920.0, 78.0, 320.0, 682.0, true);
    save_png(&pix5, &p5)?;
    paths.push(p5);

    Ok(paths)
}

fn skia(c: Color32) -> Color {
    Color::from_rgba8(c.r(), c.g(), c.b(), c.a())
}

fn skia_alpha(c: Color32, a: u8) -> Color {
    Color::from_rgba8(c.r(), c.g(), c.b(), a)
}

fn new_canvas(width: u32, height: u32, bg: Color) -> Result<Pixmap, String> {
    let mut pix = Pixmap::new(width, height).ok_or("failed to allocate pixmap")?;
    pix.fill(bg);
    Ok(pix)
}

fn fill_rect(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let Some(rect) = Rect::from_xywh(x, y, w, h) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pix.fill_rect(rect, &paint, Transform::identity(), None);
}

fn fill_rounded_rect(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_rounded_rect(
    pix: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    width: f32,
    color: Color,
) {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            ..Default::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn stroke_circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, width: f32, color: Color) {
    let mut pb = PathBuilder::new();
    pb.push_circle(cx, cy, r);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            ..Default::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn draw_circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    let mut pb = PathBuilder::new();
    pb.push_circle(cx, cy, r);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn stroke_line(pix: &mut Pixmap, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        let stroke = Stroke {
            width,
            ..Default::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn render_header(pix: &mut Pixmap, p: &HydePalette, is_mode_select: bool, chess_active: bool) {
    fill_rect(pix, 0.0, 0.0, 1280.0, 48.0, skia(p.bg_surface));
    fill_rect(pix, 0.0, 47.0, 1280.0, 1.0, skia(p.border_subtle));
    let r = p.corner_radius as f32;
    if is_mode_select {
        // Game switcher pill
        fill_rounded_rect(pix, 20.0, 9.0, 208.0, 30.0, r, skia(p.bg_extreme));
        let active_x = if chess_active { 22.0 } else { 124.0 };
        fill_rounded_rect(pix, active_x, 11.0, 102.0, 26.0, r, skia(p.accent_primary));
        // Theme badge
        fill_rounded_rect(pix, 248.0, 12.0, 160.0, 24.0, r, skia(p.bg_card));
        stroke_rounded_rect(pix, 248.0, 12.0, 160.0, 24.0, r, 1.0, skia(p.border_subtle));
    } else {
        // Back to modes pill
        fill_rounded_rect(pix, 20.0, 10.0, 106.0, 28.0, r, skia(p.bg_card));
        stroke_rounded_rect(pix, 20.0, 10.0, 106.0, 28.0, r, 1.0, skia(p.border_subtle));
        // Title bar bar
        fill_rounded_rect(pix, 520.0, 16.0, 240.0, 16.0, r, skia(p.bg_card_hover));
    }
    // Right controls (max 3 clean pills)
    fill_rounded_rect(pix, 946.0, 10.0, 122.0, 28.0, r, skia(p.bg_card));
    draw_circle(pix, 962.0, 24.0, 4.5, skia(p.success));
    fill_rounded_rect(pix, 1078.0, 10.0, 92.0, 28.0, r, skia(p.bg_card));
    fill_rounded_rect(pix, 1180.0, 10.0, 80.0, 28.0, r, skia(p.bg_card));
}

fn render_mode_picker(pix: &mut Pixmap, p: &HydePalette, game: GameKind) {
    let r = p.corner_radius as f32 + 2.0;
    let cx = 640.0;
    let grid_w = 880.0;
    let gx = cx - grid_w * 0.5;

    // Centered game switcher hero pill
    fill_rounded_rect(pix, cx - 180.0, 92.0, 360.0, 48.0, r, skia(p.bg_surface));
    stroke_rounded_rect(
        pix,
        cx - 180.0,
        92.0,
        360.0,
        48.0,
        r,
        1.5,
        skia(p.border_subtle),
    );
    let ax = if game == GameKind::Chess {
        cx - 175.0
    } else {
        cx + 3.0
    };
    fill_rounded_rect(pix, ax, 97.0, 172.0, 38.0, r, skia(p.accent_primary));

    // Title band placeholder bars representing "Emparejamiento rápido"
    fill_rounded_rect(pix, gx, 166.0, 280.0, 24.0, 4.0, skia(p.fg_primary));
    fill_rounded_rect(
        pix,
        gx + grid_w - 220.0,
        166.0,
        220.0,
        28.0,
        r,
        skia(p.bg_card),
    );
    stroke_rounded_rect(
        pix,
        gx + grid_w - 220.0,
        166.0,
        220.0,
        28.0,
        r,
        1.0,
        skia(p.border_subtle),
    );

    // 3x2 Quick Pairing Grid
    let cols = 3;
    let rows = 2;
    let gap = 16.0;
    let card_w = (grid_w - gap * (cols - 1) as f32) / cols as f32;
    let card_h = 112.0;
    let pools = QuickPoolPreset::pools_for(game);
    for row in 0..rows {
        for col in 0..cols {
            let idx = row * cols + col;
            let x = gx + col as f32 * (card_w + gap);
            let y = 212.0 + row as f32 * (card_h + gap);
            let hovered = idx == 0;
            fill_rounded_rect(
                pix,
                x,
                y,
                card_w,
                card_h,
                r,
                skia(if hovered { p.bg_card_hover } else { p.bg_card }),
            );
            stroke_rounded_rect(
                pix,
                x,
                y,
                card_w,
                card_h,
                r,
                if hovered { 2.0 } else { 1.2 },
                skia(if hovered {
                    p.border_active
                } else {
                    p.border_subtle
                }),
            );
            // Clock block & subtitle block reflecting visual hierarchy
            let _ = pools[idx];
            fill_rounded_rect(
                pix,
                x + card_w * 0.25,
                y + 34.0,
                card_w * 0.50,
                22.0,
                4.0,
                skia(p.fg_primary),
            );
            fill_rounded_rect(
                pix,
                x + card_w * 0.34,
                y + 70.0,
                card_w * 0.32,
                11.0,
                3.0,
                skia(p.fg_muted),
            );
            // Accent bar on focused pool
            if hovered {
                fill_rounded_rect(
                    pix,
                    x + card_w * 0.35,
                    y + card_h - 10.0,
                    card_w * 0.30,
                    4.0,
                    2.0,
                    skia(p.accent_primary),
                );
            }
        }
    }

    // 4 Secondary mode cards (AI, Local 2P, Puzzles, TV)
    let sc_gap = 14.0;
    let sc_w = (grid_w - sc_gap * 3.0) / 4.0;
    let sc_h = 84.0;
    let sy = 486.0;
    for i in 0..4 {
        let x = gx + i as f32 * (sc_w + sc_gap);
        fill_rounded_rect(pix, x, sy, sc_w, sc_h, r, skia(p.bg_surface));
        stroke_rounded_rect(pix, x, sy, sc_w, sc_h, r, 1.0, skia(p.border_subtle));
        draw_circle(
            pix,
            x + 28.0,
            sy + 42.0,
            12.0,
            skia_alpha(p.accent_primary, 190),
        );
        fill_rounded_rect(
            pix,
            x + 52.0,
            sy + 28.0,
            sc_w - 72.0,
            13.0,
            3.0,
            skia(p.fg_primary),
        );
        fill_rounded_rect(
            pix,
            x + 52.0,
            sy + 48.0,
            sc_w - 94.0,
            9.0,
            3.0,
            skia(p.fg_muted),
        );
    }

    // Discreet collapsible row for custom clock / direct challenge
    fill_rounded_rect(pix, gx, 606.0, grid_w, 42.0, r, skia(p.bg_extreme));
    stroke_rounded_rect(pix, gx, 606.0, grid_w, 42.0, r, 1.0, skia(p.border_subtle));
}

fn render_radar_overlay(pix: &mut Pixmap, p: &HydePalette, cx: f32, cy: f32) {
    let r = p.corner_radius as f32 + 4.0;
    fill_rounded_rect(
        pix,
        cx - 260.0,
        cy - 210.0,
        520.0,
        420.0,
        r,
        skia_alpha(p.bg_surface, 240),
    );
    stroke_rounded_rect(
        pix,
        cx - 260.0,
        cy - 210.0,
        520.0,
        420.0,
        r,
        1.5,
        skia(p.border_active),
    );

    // Concentric radar rings
    stroke_circle(
        pix,
        cx,
        cy - 42.0,
        112.0,
        2.0,
        skia_alpha(p.border_active, 90),
    );
    stroke_circle(
        pix,
        cx,
        cy - 42.0,
        78.0,
        2.5,
        skia_alpha(p.accent_primary, 150),
    );
    stroke_circle(pix, cx, cy - 42.0, 46.0, 3.0, skia(p.warning));
    draw_circle(pix, cx, cy - 42.0, 18.0, skia(p.accent_primary));

    // Mode pill & timer bar
    fill_rounded_rect(
        pix,
        cx - 110.0,
        cy + 92.0,
        220.0,
        20.0,
        4.0,
        skia(p.fg_primary),
    );
    fill_rounded_rect(
        pix,
        cx - 64.0,
        cy + 122.0,
        128.0,
        14.0,
        4.0,
        skia(p.fg_muted),
    );
    // Cancel button
    fill_rounded_rect(
        pix,
        cx - 120.0,
        cy + 154.0,
        240.0,
        38.0,
        r,
        skia(p.bg_card_hover),
    );
    stroke_rounded_rect(
        pix,
        cx - 120.0,
        cy + 154.0,
        240.0,
        38.0,
        r,
        1.2,
        skia(p.danger),
    );
}

fn render_arena_sidebar(
    pix: &mut Pixmap,
    p: &HydePalette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    in_byo: bool,
) {
    let r = p.corner_radius as f32;
    fill_rounded_rect(pix, x, y, w, h, r, skia(p.bg_surface));
    stroke_rounded_rect(pix, x, y, w, h, r, 1.0, skia(p.border_subtle));

    // Top opponent clock card
    fill_rounded_rect(pix, x + 14.0, y + 14.0, w - 28.0, 74.0, r, skia(p.bg_card));
    stroke_rounded_rect(
        pix,
        x + 14.0,
        y + 14.0,
        w - 28.0,
        74.0,
        r,
        1.0,
        skia(p.border_subtle),
    );
    fill_rounded_rect(
        pix,
        x + 28.0,
        y + 32.0,
        118.0,
        14.0,
        3.0,
        skia(p.fg_primary),
    );
    fill_rounded_rect(
        pix,
        x + w - 124.0,
        y + 36.0,
        92.0,
        28.0,
        4.0,
        skia(p.bg_extreme),
    );

    // Move history table (2 columns)
    let ty = y + 104.0;
    let th = h - 294.0;
    fill_rounded_rect(pix, x + 14.0, ty, w - 28.0, th, r, skia(p.bg_extreme));
    for row in 0..7 {
        let ry = ty + 14.0 + row as f32 * 30.0;
        if row % 2 == 1 {
            fill_rect(pix, x + 16.0, ry - 4.0, w - 32.0, 26.0, skia(p.bg_card));
        }
        fill_rounded_rect(pix, x + 26.0, ry + 3.0, 22.0, 10.0, 2.0, skia(p.fg_muted));
        fill_rounded_rect(pix, x + 64.0, ry + 3.0, 82.0, 10.0, 2.0, skia(p.fg_primary));
        fill_rounded_rect(
            pix,
            x + 178.0,
            ry + 3.0,
            82.0,
            10.0,
            2.0,
            skia(p.fg_primary),
        );
    }

    // Active player clock card (bottom)
    let by = y + h - 174.0;
    let clock_fill = if in_byo { p.danger } else { p.accent_primary };
    fill_rounded_rect(pix, x + 14.0, by, w - 28.0, 74.0, r, skia(clock_fill));
    fill_rounded_rect(
        pix,
        x + 28.0,
        by + 22.0,
        110.0,
        14.0,
        3.0,
        skia(p.accent_fg),
    );
    fill_rounded_rect(
        pix,
        x + w - 124.0,
        by + 22.0,
        92.0,
        28.0,
        4.0,
        skia_alpha(p.bg_extreme, 80),
    );

    // Action row buttons
    let ay = y + h - 84.0;
    let bw = (w - 44.0) / 3.0;
    for i in 0..3 {
        let bx = x + 14.0 + i as f32 * (bw + 8.0);
        fill_rounded_rect(pix, bx, ay, bw, 36.0, r, skia(p.bg_card));
        stroke_rounded_rect(pix, bx, ay, bw, 36.0, r, 1.0, skia(p.border_subtle));
    }
    fill_rounded_rect(pix, x + 14.0, ay + 44.0, w - 28.0, 26.0, r, skia(p.bg_card));
}

#[allow(clippy::too_many_arguments)]
fn render_chess_scene(
    pix: &mut Pixmap,
    cache: &mut SvgAssetCache,
    state: &ChessMatchState,
    style: ChessPieceStyle,
    p: &HydePalette,
    ox: f32,
    oy: f32,
    size: f32,
) {
    let sq = size / 8.0;
    let last = state.last_move_at(state.ply_count());
    let sprite_px = (sq as u32).max(32);

    fill_rounded_rect(
        pix,
        ox - 10.0,
        oy - 10.0,
        size + 20.0,
        size + 20.0,
        p.corner_radius as f32 + 2.0,
        Color::from_rgba8(76, 52, 34, 255),
    );
    stroke_rounded_rect(
        pix,
        ox - 10.0,
        oy - 10.0,
        size + 20.0,
        size + 20.0,
        p.corner_radius as f32 + 2.0,
        1.5,
        skia(p.border_subtle),
    );

    let has_wood = if let Some(board_pix) = cache.get_board_pixmap("chess_maple") {
        let sx = size / board_pix.width() as f32;
        let sy = size / board_pix.height() as f32;
        pix.draw_pixmap(
            0,
            0,
            board_pix.as_ref(),
            &PixmapPaint::default(),
            Transform::from_scale(sx, sy).post_translate(ox, oy),
            None,
        );
        true
    } else {
        false
    };

    for row in 0..8u8 {
        for col in 0..8u8 {
            let file = col;
            let rank = 7 - row;
            let csq = ChessSquare::new(file, rank).unwrap();
            let is_light = (file + rank) % 2 == 1;
            let is_last = last.is_some_and(|(f, t)| f == csq || t == csq);
            let x = ox + col as f32 * sq;
            let y = oy + row as f32 * sq;
            if has_wood {
                if is_last {
                    fill_rect(pix, x, y, sq, sq, Color::from_rgba8(155, 199, 0, 108));
                }
            } else {
                let color = match (is_light, is_last) {
                    (true, false) => skia(p.chess_light),
                    (false, false) => skia(p.chess_dark),
                    (true, true) => Color::from_rgba8(205, 206, 118, 255),
                    (false, true) => Color::from_rgba8(166, 162, 74, 255),
                };
                fill_rect(pix, x, y, sq, sq, color);
            }

            if let Some(piece) = state.piece_at(csq, state.ply_count()) {
                let key = piece.asset_key();
                if let Some(sprite) = cache.get_chess_sprite(style, &key, sprite_px) {
                    pix.draw_pixmap(
                        x as i32,
                        y as i32,
                        sprite.pixmap.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_shogi_board_with_komadai(
    pix: &mut Pixmap,
    cache: &mut SvgAssetCache,
    state: &ShogiMatchState,
    style: ShogiPieceStyle,
    p: &HydePalette,
    ox: f32,
    oy: f32,
    size: f32,
) {
    let tray_h = 46.0;
    let gap = 8.0;
    let frame_pad = 8.0;
    let total_w = size + frame_pad * 2.0;
    let bx = ox + frame_pad;
    let by = oy + tray_h + gap + frame_pad;
    let cell = size / 9.0;
    let sprite_px = (cell as u32).max(28);
    let last = state.last_move_at(state.ply_count());

    // Top Komadai aligned flush to board width
    draw_komadai_strip(
        pix,
        cache,
        state,
        style,
        p,
        PlayerSide::Second,
        ox,
        oy,
        total_w,
        tray_h,
    );

    // Outer frame & Kaya wood board
    fill_rounded_rect(
        pix,
        ox,
        oy + tray_h + gap,
        total_w,
        total_w,
        p.corner_radius as f32,
        skia(p.shogi_frame),
    );
    stroke_rounded_rect(
        pix,
        ox,
        oy + tray_h + gap,
        total_w,
        total_w,
        p.corner_radius as f32,
        1.5,
        skia(p.border_subtle),
    );
    if let Some(kaya_pix) = cache.get_board_pixmap("shogi_kaya1") {
        let sx = size / kaya_pix.width() as f32;
        let sy = size / kaya_pix.height() as f32;
        pix.draw_pixmap(
            0,
            0,
            kaya_pix.as_ref(),
            &PixmapPaint::default(),
            Transform::from_scale(sx, sy).post_translate(bx, by),
            None,
        );
    } else {
        fill_rect(pix, bx, by, size, size, skia(p.shogi_wood));
    }

    if let Some((from_opt, to_sq)) = last {
        for sq in [from_opt, Some(to_sq)].into_iter().flatten() {
            let col = 9 - sq.file;
            let row = sq.rank - 1;
            fill_rect(
                pix,
                bx + col as f32 * cell,
                by + row as f32 * cell,
                cell,
                cell,
                Color::from_rgba8(245, 190, 50, 145),
            );
        }
    }

    let grid_col = Color::from_rgba8(62, 38, 18, 255);
    for i in 0..=9 {
        let pos = i as f32 * cell;
        stroke_line(pix, bx + pos, by, bx + pos, by + size, 1.4, grid_col);
        stroke_line(pix, bx, by + pos, bx + size, by + pos, 1.4, grid_col);
    }
    for &(hc, hr) in &[(3.0f32, 3.0f32), (6.0, 3.0), (3.0, 6.0), (6.0, 6.0)] {
        draw_circle(pix, bx + hc * cell, by + hr * cell, 3.5, grid_col);
    }

    for rank in 1..=9u8 {
        for file in 1..=9u8 {
            let sq = ShogiSquare::new(file, rank).unwrap();
            if let Some(piece) = state.piece_at(sq, state.ply_count()) {
                let col = 9 - file;
                let row = rank - 1;
                let key = piece.asset_key();
                if let Some(sprite) = cache.get_shogi_sprite(style, &key, sprite_px) {
                    pix.draw_pixmap(
                        (bx + col as f32 * cell) as i32,
                        (by + row as f32 * cell) as i32,
                        sprite.pixmap.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
    }

    // Bottom Komadai aligned flush to board width
    draw_komadai_strip(
        pix,
        cache,
        state,
        style,
        p,
        PlayerSide::First,
        ox,
        oy + tray_h + gap + total_w + gap,
        total_w,
        tray_h,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_komadai_strip(
    pix: &mut Pixmap,
    cache: &mut SvgAssetCache,
    state: &ShogiMatchState,
    style: ShogiPieceStyle,
    p: &HydePalette,
    side: PlayerSide,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    fill_rounded_rect(pix, x, y, w, h, p.corner_radius as f32, skia(p.komadai_bg));
    stroke_rounded_rect(
        pix,
        x,
        y,
        w,
        h,
        p.corner_radius as f32,
        1.0,
        skia(p.border_subtle),
    );
    let mut cx = x + 14.0;
    for (kind, _count) in state.hand_counts(side, state.ply_count()) {
        let piece = ShogiPiece {
            side: PlayerSide::First,
            kind,
        };
        if let Some(sprite) = cache.get_shogi_sprite(style, &piece.asset_key(), 36) {
            pix.draw_pixmap(
                cx as i32,
                (y + 5.0) as i32,
                sprite.pixmap.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            cx += 44.0;
        }
    }
}

fn save_png(pix: &Pixmap, path: &Path) -> Result<(), String> {
    pix.save_png(path)
        .map_err(|e| format!("failed to save PNG {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_snapshot_renders_five_valid_pngs() {
        let dir = std::env::temp_dir().join(format!("kiban-snap-test-{}", std::process::id()));
        let paths = generate_all_snapshots(&dir).unwrap();
        assert_eq!(paths.len(), 5);
        for p in &paths {
            let bytes = std::fs::read(p).unwrap();
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert!(bytes.len() > 10_000, "{} unexpectedly tiny", p.display());
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
