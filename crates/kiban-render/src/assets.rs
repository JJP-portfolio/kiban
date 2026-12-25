use std::collections::HashMap;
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

/// Caches parsed SVG assets rasterized via `resvg` + `egui` textures.
pub struct SvgAssetCache {
    assets_root: PathBuf,
    raster_cache: HashMap<(String, u32), RasterSprite>,
    texture_cache: HashMap<(String, u32), TextureHandle>,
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

    pub fn sound_path(&self, sub: &str, filename: &str) -> PathBuf {
        self.assets_root.join("sounds").join(sub).join(filename)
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
