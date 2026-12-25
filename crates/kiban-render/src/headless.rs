use std::path::{Path, PathBuf};

use kiban_chess::{ChessMatchState, ChessSquare};
use kiban_shogi::{ShogiMatchState, ShogiPiece, ShogiSquare};
use kiban_types::{ChessPieceStyle, PlayerSide, ShogiPieceStyle};
use resvg::tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

use crate::assets::SvgAssetCache;

/// Pure CPU offscreen snapshot generator used by `cargo xtask snapshot`.
/// Never opens any Wayland/X11 window and never touches `wayvnc` monitor 3.
pub fn generate_all_snapshots(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("create_dir_all failed: {e}"))?;
    let mut cache = SvgAssetCache::default();
    let mut paths = Vec::new();

    // 1. Chess starting position (CBurnett)
    let chess = ChessMatchState::from_fen_and_uci("startpos", "e2e4 e7e5 g1f3 b8c6")
        .map_err(|e| e.to_string())?;
    let p1 = out_dir.join("chess_start.png");
    let mut pix1 = new_canvas(960, 720, Color::from_rgba8(24, 28, 36, 255))?;
    render_chess_scene(
        &mut pix1,
        &mut cache,
        &chess,
        ChessPieceStyle::Cburnett,
        160.0,
        40.0,
        640.0,
    );
    save_png(&pix1, &p1)?;
    paths.push(p1);

    // 2. Shogi 2-Kanji with Komadai drop state
    let shogi_kanji = ShogiMatchState::from_sfen_and_usi("startpos", "7g7f 3c3d 8h2b+ 3a2b B*5e")
        .map_err(|e| e.to_string())?;
    let p2 = out_dir.join("shogi_kanji_komadai.png");
    let mut pix2 = new_canvas(960, 720, Color::from_rgba8(28, 25, 23, 255))?;
    render_shogi_scene(
        &mut pix2,
        &mut cache,
        &shogi_kanji,
        ShogiPieceStyle::TwoKanji,
        165.0,
        45.0,
        630.0,
    );
    save_png(&pix2, &p2)?;
    paths.push(p2);

    // 3. Shogi International style highlighting promotion zone
    let shogi_intl = ShogiMatchState::from_sfen_and_usi("startpos", "7g7f 3c3d 8h2b+ 3a2b")
        .map_err(|e| e.to_string())?;
    let p3 = out_dir.join("shogi_international_promo.png");
    let mut pix3 = new_canvas(960, 720, Color::from_rgba8(20, 26, 33, 255))?;
    render_shogi_scene(
        &mut pix3,
        &mut cache,
        &shogi_intl,
        ShogiPieceStyle::International,
        165.0,
        45.0,
        630.0,
    );
    save_png(&pix3, &p3)?;
    paths.push(p3);

    // 4. Dual docked view: Lichess (Chess) left + Lishogi (Shogi) right
    let p4 = out_dir.join("dual_dock_lichess_lishogi.png");
    let mut pix4 = new_canvas(1280, 720, Color::from_rgba8(18, 22, 29, 255))?;
    // Top bar strip
    fill_rect(
        &mut pix4,
        0.0,
        0.0,
        1280.0,
        48.0,
        Color::from_rgba8(30, 38, 52, 255),
    );
    // Split divider
    fill_rect(
        &mut pix4,
        638.0,
        48.0,
        4.0,
        672.0,
        Color::from_rgba8(180, 120, 40, 220),
    );
    render_chess_scene(
        &mut pix4,
        &mut cache,
        &chess,
        ChessPieceStyle::Merida,
        40.0,
        100.0,
        560.0,
    );
    render_shogi_scene(
        &mut pix4,
        &mut cache,
        &shogi_kanji,
        ShogiPieceStyle::OneKanji,
        680.0,
        100.0,
        560.0,
    );
    save_png(&pix4, &p4)?;
    paths.push(p4);

    Ok(paths)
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

fn stroke_line(pix: &mut Pixmap, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    let stroke = resvg::tiny_skia::Stroke {
        width,
        ..Default::default()
    };
    pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

fn draw_circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    let mut pb = PathBuilder::new();
    pb.push_circle(cx, cy, r);
    let Some(path) = pb.finish() else {
        return;
    };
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

fn render_chess_scene(
    pix: &mut Pixmap,
    cache: &mut SvgAssetCache,
    state: &ChessMatchState,
    style: ChessPieceStyle,
    ox: f32,
    oy: f32,
    size: f32,
) {
    let sq = size / 8.0;
    let last = state.last_move_at(state.ply_count());
    let sprite_px = (sq as u32).max(32);

    // Frame
    fill_rect(
        pix,
        ox - 6.0,
        oy - 6.0,
        size + 12.0,
        size + 12.0,
        Color::from_rgba8(64, 48, 34, 255),
    );

    for row in 0..8u8 {
        for col in 0..8u8 {
            let file = col;
            let rank = 7 - row;
            let csq = ChessSquare::new(file, rank).unwrap();
            let is_light = (file + rank) % 2 == 1;
            let is_last = last.is_some_and(|(f, t)| f == csq || t == csq);
            let color = match (is_light, is_last) {
                (true, false) => Color::from_rgba8(240, 217, 181, 255),
                (false, false) => Color::from_rgba8(181, 136, 99, 255),
                (true, true) => Color::from_rgba8(205, 210, 106, 255),
                (false, true) => Color::from_rgba8(170, 162, 58, 255),
            };
            let x = ox + col as f32 * sq;
            let y = oy + row as f32 * sq;
            fill_rect(pix, x, y, sq, sq, color);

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

fn render_shogi_scene(
    pix: &mut Pixmap,
    cache: &mut SvgAssetCache,
    state: &ShogiMatchState,
    style: ShogiPieceStyle,
    ox: f32,
    oy: f32,
    size: f32,
) {
    let cell = size / 9.0;
    let sprite_px = (cell as u32).max(28);
    let last = state.last_move_at(state.ply_count());

    // Board wood backing & outer frame
    fill_rect(
        pix,
        ox - 8.0,
        oy - 8.0,
        size + 16.0,
        size + 16.0,
        Color::from_rgba8(104, 68, 32, 255),
    );
    fill_rect(
        pix,
        ox,
        oy,
        size,
        size,
        Color::from_rgba8(232, 198, 134, 255),
    );

    // Last move highlight
    if let Some((from_opt, to_sq)) = last {
        for sq in [from_opt, Some(to_sq)].into_iter().flatten() {
            let col = 9 - sq.file;
            let row = sq.rank - 1;
            fill_rect(
                pix,
                ox + col as f32 * cell,
                oy + row as f32 * cell,
                cell,
                cell,
                Color::from_rgba8(245, 190, 50, 150),
            );
        }
    }

    // Grid lines
    let grid_col = Color::from_rgba8(62, 38, 18, 255);
    for i in 0..=9 {
        let p = i as f32 * cell;
        stroke_line(pix, ox + p, oy, ox + p, oy + size, 1.5, grid_col);
        stroke_line(pix, ox, oy + p, ox + size, oy + p, 1.5, grid_col);
    }

    // Hoshi dots
    for &(hc, hr) in &[(3.0f32, 3.0f32), (6.0, 3.0), (3.0, 6.0), (6.0, 6.0)] {
        draw_circle(pix, ox + hc * cell, oy + hr * cell, 4.0, grid_col);
    }

    // Pieces
    for rank in 1..=9u8 {
        for file in 1..=9u8 {
            let sq = ShogiSquare::new(file, rank).unwrap();
            if let Some(piece) = state.piece_at(sq, state.ply_count()) {
                let col = 9 - file;
                let row = rank - 1;
                let x = ox + col as f32 * cell;
                let y = oy + row as f32 * cell;
                let key = piece.asset_key();
                if let Some(sprite) = cache.get_shogi_sprite(style, &key, sprite_px) {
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

    // Side Komadai bars (showing captured pieces)
    let tray_w = 54.0;
    for (side, tx, ty) in [
        (PlayerSide::Second, ox - tray_w - 16.0, oy),
        (PlayerSide::First, ox + size + 16.0, oy + size - 180.0),
    ] {
        if tx < 0.0 || tx + tray_w > pix.width() as f32 {
            continue;
        }
        fill_rect(
            pix,
            tx,
            ty,
            tray_w,
            180.0,
            Color::from_rgba8(72, 50, 32, 255),
        );
        for (idx, (kind, _count)) in state
            .hand_counts(side, state.ply_count())
            .into_iter()
            .enumerate()
        {
            let p = ShogiPiece {
                side: PlayerSide::First,
                kind,
            };
            if let Some(sprite) = cache.get_shogi_sprite(style, &p.asset_key(), 42) {
                pix.draw_pixmap(
                    (tx + 6.0) as i32,
                    (ty + 8.0 + idx as f32 * 44.0) as i32,
                    sprite.pixmap.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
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
    fn headless_snapshot_renders_four_valid_pngs() {
        let dir = std::env::temp_dir().join(format!("kiban-snap-test-{}", std::process::id()));
        let paths = generate_all_snapshots(&dir).unwrap();
        assert_eq!(paths.len(), 4);
        for p in &paths {
            let bytes = std::fs::read(p).unwrap();
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert!(bytes.len() > 10_000, "{} unexpectedly tiny", p.display());
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
