pub mod assets;
pub mod chess_ui;
pub mod headless;
pub mod shogi_ui;
pub mod theme;

pub use assets::{locate_assets_root, SvgAssetCache};
pub use chess_ui::{draw_chess_board, ChessBoardInput, ChessBoardOutput};
pub use shogi_ui::{draw_shogi_board, ShogiBoardInput, ShogiBoardOutput, ShogiSelection};
pub use theme::{
    apply_hyde_theme_to_egui, contrast_ratio, install_hyde_fonts, HydePalette, HydeThemeWatcher,
};
