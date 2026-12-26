use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use kiban_types::{ChessPieceStyle, ShogiPieceStyle};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

/// Locates the `assets/` folder from cwd, manifest dir, executable dir, or XDG share dir.
pub fn locate_assets_root() -> PathBuf {
    let mut candidates = vec![
        PathBuf::from("assets"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets"));
            candidates.push(dir.join("../../assets"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home).join(".local/share/kiban/assets"));
    }
    for c in candidates {
        if c.join("chess/pieces/cburnett/wK.svg").is_file() {
            return c;
        }
    }
    PathBuf::from("assets")
}

/// Snaps piece sprite raster dimensions to stable HiDPI buckets so resize never stutters.
pub fn quantize_sprite_px(logical_px: f32, pixels_per_point: f32) -> u32 {
    let needed = (logical_px * pixels_per_point.max(1.0) * 1.15).ceil() as u32;
    for bucket in [64u32, 96, 128, 192, 256] {
        if needed <= bucket {
            return bucket;
        }
    }
    256
}

/// Rasterized RGBA sprite buffer shared between CPU snapshots and `egui` GPU textures.
#[derive(Clone)]
pub struct RasterSprite {
    pub width: u32,
    pub height: u32,
    /// Straight (unpremultiplied) RGBA bytes for `egui::ColorImage`.
    pub rgba: Vec<u8>,
    /// Original `tiny_skia` pixmap (premultiplied) for direct offscreen compositing.
    pub pixmap: Pixmap,
}

/// Caches parsed SVG assets, PNG board textures, and `egui` GPU handles.
pub struct SvgAssetCache {
    assets_root: PathBuf,
    raster_cache: HashMap<(String, u32), RasterSprite>,
    texture_cache: HashMap<(String, u32), TextureHandle>,
    board_pixmaps: HashMap<String, Pixmap>,
    board_textures: HashMap<String, TextureHandle>,
}

impl Default for SvgAssetCache {
    fn default() -> Self {
        Self::new(locate_assets_root())
    }
}

impl SvgAssetCache {
    pub fn new(assets_root: PathBuf) -> Self {
        Self {
            assets_root,
            raster_cache: HashMap::new(),
            texture_cache: HashMap::new(),
            board_pixmaps: HashMap::new(),
            board_textures: HashMap::new(),
        }
    }

    pub fn assets_root(&self) -> &Path {
        &self.assets_root
    }

    pub fn chess_svg_path(&self, style: ChessPieceStyle, key: &str) -> PathBuf {
        self.assets_root
            .join("chess/pieces")
            .join(style.dir_name())
            .join(format!("{key}.svg"))
    }

    pub fn shogi_svg_path(&self, style: ShogiPieceStyle, key: &str) -> PathBuf {
        self.assets_root
            .join("shogi/pieces")
            .join(style.dir_name())
            .join(format!("{key}.svg"))
    }

    pub fn board_png_path(&self, name: &str) -> PathBuf {
        self.assets_root.join("boards").join(format!("{name}.png"))
    }

    pub fn sound_path(&self, sub: &str, filename: &str) -> PathBuf {
        self.assets_root.join("sounds").join(sub).join(filename)
    }

    /// Pre-loads piece SVGs and wood board textures so frame 1 has zero hitches.
    pub fn prewarm(
        &mut self,
        ctx: &Context,
        chess_style: ChessPieceStyle,
        shogi_style: ShogiPieceStyle,
    ) {
        let chess_keys = [
            "wK", "wQ", "wR", "wB", "wN", "wP", "bK", "bQ", "bR", "bB", "bN", "bP",
        ];
        for key in chess_keys {
            let _ = self.get_chess_texture(ctx, chess_style, key, 128);
        }
        let shogi_keys = [
            "0FU", "0KY", "0KE", "0GI", "0KI", "0KA", "0HI", "0OU", "0GY", "0TO", "0NY", "0NK",
            "0NG", "0UM", "0RY", "1FU", "1KY", "1KE", "1GI", "1KI", "1KA", "1HI", "1OU", "1GY",
            "1TO", "1NY", "1NK", "1NG", "1UM", "1RY",
        ];
        for key in shogi_keys {
            let _ = self.get_shogi_texture(ctx, shogi_style, key, 128);
        }
        for board in ["chess_maple", "shogi_kaya1"] {
            let _ = self.get_board_texture(ctx, board);
        }
    }

    pub fn get_chess_sprite(
        &mut self,
        style: ChessPieceStyle,
        key: &str,
        size: u32,
    ) -> Option<&RasterSprite> {
        let cache_key = (format!("chess/{}/{key}", style.dir_name()), size);
        let path = self.chess_svg_path(style, key);
        self.get_or_rasterize(cache_key, &path, size)
    }

    pub fn get_shogi_sprite(
        &mut self,
        style: ShogiPieceStyle,
        key: &str,
        size: u32,
    ) -> Option<&RasterSprite> {
        let cache_key = (format!("shogi/{}/{key}", style.dir_name()), size);
        let path = self.shogi_svg_path(style, key);
        self.get_or_rasterize(cache_key, &path, size)
    }

    pub fn get_chess_texture(
        &mut self,
        ctx: &Context,
        style: ChessPieceStyle,
        key: &str,
        size: u32,
    ) -> Option<TextureHandle> {
        let cache_key = (format!("chess/{}/{key}", style.dir_name()), size);
        let path = self.chess_svg_path(style, key);
        self.get_or_upload_texture(ctx, cache_key, &path, size)
    }

    pub fn get_shogi_texture(
        &mut self,
        ctx: &Context,
        style: ShogiPieceStyle,
        key: &str,
        size: u32,
    ) -> Option<TextureHandle> {
        let cache_key = (format!("shogi/{}/{key}", style.dir_name()), size);
        let path = self.shogi_svg_path(style, key);
        self.get_or_upload_texture(ctx, cache_key, &path, size)
    }

    /// Returns a cached CPU `Pixmap` for a PNG board surface texture.
    pub fn get_board_pixmap(&mut self, name: &str) -> Option<&Pixmap> {
        if !self.board_pixmaps.contains_key(name) {
            let path = self.board_png_path(name);
            let pix = load_png_pixmap(&path)?;
            self.board_pixmaps.insert(name.to_owned(), pix);
        }
        self.board_pixmaps.get(name)
    }

    /// Returns a cached GPU `TextureHandle` for a PNG board surface texture.
    pub fn get_board_texture(&mut self, ctx: &Context, name: &str) -> Option<TextureHandle> {
        if let Some(tex) = self.board_textures.get(name) {
            return Some(tex.clone());
        }
        let path = self.board_png_path(name);
        let (w, h, rgba) = decode_png_rgba(&path)?;
        let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let tex = ctx.load_texture(format!("board/{name}"), img, TextureOptions::LINEAR);
        self.board_textures.insert(name.to_owned(), tex.clone());
        Some(tex)
    }

    fn get_or_upload_texture(
        &mut self,
        ctx: &Context,
        cache_key: (String, u32),
        path: &Path,
        size: u32,
    ) -> Option<TextureHandle> {
        if let Some(tex) = self.texture_cache.get(&cache_key) {
            return Some(tex.clone());
        }
        let sprite = self.get_or_rasterize(cache_key.clone(), path, size)?;
        let img = ColorImage::from_rgba_unmultiplied(
            [sprite.width as usize, sprite.height as usize],
            &sprite.rgba,
        );
        let tex = ctx.load_texture(cache_key.0.clone(), img, TextureOptions::LINEAR);
        self.texture_cache.insert(cache_key, tex.clone());
        Some(tex)
    }

    fn get_or_rasterize(
        &mut self,
        cache_key: (String, u32),
        path: &Path,
        size: u32,
    ) -> Option<&RasterSprite> {
        if !self.raster_cache.contains_key(&cache_key) {
            let sprite = rasterize_svg(path, size)?;
            self.raster_cache.insert(cache_key.clone(), sprite);
        }
        self.raster_cache.get(&cache_key)
    }
}

fn rasterize_svg(path: &Path, size: u32) -> Option<RasterSprite> {
    let data = std::fs::read(path).ok()?;
    let tree = Tree::from_data(&data, &Options::default(), &Resolvers::default()).ok()?;
    let svg_size = tree.size();
    let max_dim = svg_size.width().max(svg_size.height()).max(1.0);
    let scale = (size as f32) / max_dim;
    let tx = (size as f32 - svg_size.width() * scale) * 0.5;
    let ty = (size as f32 - svg_size.height() * scale) * 0.5;

    let mut pixmap = Pixmap::new(size, size)?;
    let transform = Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert premultiplied RGBA -> straight RGBA for egui::ColorImage
    let mut rgba = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        let c = px.demultiply();
        rgba.push(c.red());
        rgba.push(c.green());
        rgba.push(c.blue());
        rgba.push(c.alpha());
    }

    Some(RasterSprite {
        width: size,
        height: size,
        rgba,
        pixmap,
    })
}

fn decode_png_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let file = File::open(path).ok()?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.as_chunks::<2>().0 {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

fn load_png_pixmap(path: &Path) -> Option<Pixmap> {
    let (w, h, rgba) = decode_png_rgba(path)?;
    let mut pix = Pixmap::new(w, h)?;
    let dst = pix.data_mut();
    for (src_px, dst_px) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        let a = src_px[3] as u16;
        dst_px[0] = ((src_px[0] as u16 * a) / 255) as u8;
        dst_px[1] = ((src_px[1] as u16 * a) / 255) as u8;
        dst_px[2] = ((src_px[2] as u16 * a) / 255) as u8;
        dst_px[3] = src_px[3];
    }
    Some(pix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_icons_have_zero_text_tags_and_rasterize_cleanly() {
        let root = locate_assets_root();
        for name in ["kiban.svg", "kiban-chess.svg", "kiban-shogi.svg"] {
            let path = root.join("icons").join(name);
            let xml = std::fs::read_to_string(&path).expect("icon exists");
            assert!(
                !xml.contains("<text"),
                "desktop icon {name} must not use <text> tags"
            );
            let sprite = rasterize_svg(&path, 128).expect("icon rasterizes cleanly");
            let non_empty = sprite
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 200)
                .count();
            assert!(non_empty > 4_000, "icon {name} rendered mostly empty");
        }
    }

    #[test]
    fn all_piece_sets_and_board_textures_load() {
        let mut cache = SvgAssetCache::default();
        for style in ChessPieceStyle::ALL {
            assert!(cache.get_chess_sprite(style, "wN", 96).is_some());
        }
        for style in ShogiPieceStyle::ALL {
            assert!(cache.get_shogi_sprite(style, "0OU", 96).is_some());
        }
        for b in [
            "chess_maple",
            "chess_wood",
            "chess_olive",
            "shogi_kaya1",
            "shogi_kaya2",
        ] {
            assert!(cache.get_board_pixmap(b).is_some(), "board {b} failed");
        }
    }
}
