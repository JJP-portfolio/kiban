use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use egui::{Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, Stroke};
use kiban_types::ThemePreference;

/// Resolved color palette and geometry tokens aligned with HyDE v26+ / Wallbash.
#[derive(Debug, Clone)]
pub struct HydePalette {
    pub theme_name: String,
    pub dark_mode: bool,
    pub bg_base: Color32,
    pub bg_surface: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_extreme: Color32,
    pub fg_primary: Color32,
    pub fg_muted: Color32,
    pub accent_primary: Color32,
    pub accent_fg: Color32,
    pub border_active: Color32,
    pub border_subtle: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub corner_radius: u8,
    pub chess_light: Color32,
    pub chess_dark: Color32,
    pub chess_frame: Color32,
    pub shogi_wood: Color32,
    pub shogi_frame: Color32,
    pub komadai_bg: Color32,
}

impl HydePalette {
    pub fn from_preference(pref: ThemePreference) -> Self {
        match pref {
            ThemePreference::AutoHyde => Self::detect_live_hyde(),
            ThemePreference::GruvboxRetro => Self::gruvbox_retro(),
            ThemePreference::CatppuccinMocha => Self::catppuccin_mocha(),
            ThemePreference::TokyoNight => Self::tokyo_night(),
            ThemePreference::RosePine => Self::rose_pine(),
            ThemePreference::NordicBlue => Self::nordic_blue(),
        }
    }

    pub fn gruvbox_retro() -> Self {
        let mut p = Self {
            theme_name: "Gruvbox Retro".into(),
            dark_mode: true,
            bg_base: rgb(0x24, 0x24, 0x24),
            bg_surface: rgb(0x28, 0x28, 0x28),
            bg_card: rgb(0x32, 0x30, 0x2F),
            bg_card_hover: rgb(0x3C, 0x38, 0x36),
            bg_extreme: rgb(0x1D, 0x20, 0x21),
            fg_primary: rgb(0xEB, 0xDB, 0xB2),
            fg_muted: rgb(0xB8, 0xA9, 0x90),
            accent_primary: rgb(0x66, 0x8F, 0x31),
            accent_fg: rgb(0xFB, 0xF1, 0xC7),
            border_active: rgb(0x90, 0xCE, 0xAA),
            border_subtle: rgb(0x4E, 0x48, 0x42),
            warning: rgb(0xFA, 0xBC, 0x2E),
            danger: rgb(0xFB, 0x48, 0x33),
            success: rgb(0xB8, 0xBA, 0x25),
            corner_radius: 5,
            chess_light: rgb(0xE8, 0xD2, 0xAD),
            chess_dark: rgb(0xA6, 0x7A, 0x53),
            chess_frame: rgb(0x3A, 0x31, 0x29),
            shogi_wood: rgb(0xDF, 0xBA, 0x7B),
            shogi_frame: rgb(0x5E, 0x3E, 0x22),
            komadai_bg: rgb(0x3A, 0x28, 0x1B),
        };
        p.enforce_wcag_contrast();
        p
    }

    pub fn catppuccin_mocha() -> Self {
        let mut p = Self {
            theme_name: "Catppuccin Mocha".into(),
            dark_mode: true,
            bg_base: rgb(0x18, 0x18, 0x25),
            bg_surface: rgb(0x1E, 0x1E, 0x2E),
            bg_card: rgb(0x25, 0x26, 0x38),
            bg_card_hover: rgb(0x31, 0x32, 0x44),
            bg_extreme: rgb(0x11, 0x11, 0x1B),
            fg_primary: rgb(0xCD, 0xD6, 0xF4),
            fg_muted: rgb(0xA6, 0xAD, 0xC8),
            accent_primary: rgb(0xB4, 0xBE, 0xFE),
            accent_fg: rgb(0x11, 0x11, 0x1B),
            border_active: rgb(0xCB, 0xA6, 0xF7),
            border_subtle: rgb(0x45, 0x47, 0x5A),
            warning: rgb(0xF9, 0xE2, 0xAF),
            danger: rgb(0xF3, 0x8B, 0xA8),
            success: rgb(0xA6, 0xE3, 0xA1),
            corner_radius: 7,
            chess_light: rgb(0xDF, 0xD3, 0xC3),
            chess_dark: rgb(0x7D, 0x73, 0x8C),
            chess_frame: rgb(0x31, 0x32, 0x44),
            shogi_wood: rgb(0xE0, 0xC0, 0x8A),
            shogi_frame: rgb(0x52, 0x3C, 0x2B),
            komadai_bg: rgb(0x2A, 0x24, 0x33),
        };
        p.enforce_wcag_contrast();
        p
    }

    pub fn tokyo_night() -> Self {
        let mut p = Self {
            theme_name: "Tokyo Night".into(),
            dark_mode: true,
            bg_base: rgb(0x1A, 0x1B, 0x26),
            bg_surface: rgb(0x1F, 0x23, 0x35),
            bg_card: rgb(0x24, 0x28, 0x3B),
            bg_card_hover: rgb(0x2F, 0x35, 0x4D),
            bg_extreme: rgb(0x13, 0x14, 0x1C),
            fg_primary: rgb(0xC0, 0xCA, 0xF5),
            fg_muted: rgb(0x9A, 0xA5, 0xCE),
            accent_primary: rgb(0x7A, 0xA2, 0xF7),
            accent_fg: rgb(0x15, 0x16, 0x1E),
            border_active: rgb(0x7D, 0xCF, 0xFF),
            border_subtle: rgb(0x3B, 0x42, 0x61),
            warning: rgb(0xE0, 0xAF, 0x68),
            danger: rgb(0xF7, 0x76, 0x8E),
            success: rgb(0x9E, 0xCE, 0x6A),
            corner_radius: 6,
            chess_light: rgb(0xD8, 0xD6, 0xCA),
            chess_dark: rgb(0x6D, 0x7B, 0x99),
            chess_frame: rgb(0x29, 0x2E, 0x42),
            shogi_wood: rgb(0xDC, 0xBC, 0x82),
            shogi_frame: rgb(0x4E, 0x39, 0x26),
            komadai_bg: rgb(0x26, 0x27, 0x36),
        };
        p.enforce_wcag_contrast();
        p
    }

    pub fn rose_pine() -> Self {
        let mut p = Self {
            theme_name: "Rosé Pine".into(),
            dark_mode: true,
            bg_base: rgb(0x19, 0x17, 0x24),
            bg_surface: rgb(0x1F, 0x1D, 0x2E),
            bg_card: rgb(0x26, 0x23, 0x3A),
            bg_card_hover: rgb(0x31, 0x2D, 0x49),
            bg_extreme: rgb(0x12, 0x10, 0x1A),
            fg_primary: rgb(0xE0, 0xDE, 0xF4),
            fg_muted: rgb(0xB3, 0xAE, 0xCB),
            accent_primary: rgb(0xEB, 0xBC, 0xBA),
            accent_fg: rgb(0x19, 0x17, 0x24),
            border_active: rgb(0xC4, 0xA7, 0xE7),
            border_subtle: rgb(0x40, 0x3D, 0x52),
            warning: rgb(0xF6, 0xC1, 0x77),
            danger: rgb(0xEB, 0x6F, 0x92),
            success: rgb(0x9C, 0xCF, 0xD8),
            corner_radius: 7,
            chess_light: rgb(0xE7, 0xDA, 0xCD),
            chess_dark: rgb(0x8C, 0x6D, 0x79),
            chess_frame: rgb(0x2E, 0x29, 0x3E),
            shogi_wood: rgb(0xDF, 0xB9, 0x7F),
            shogi_frame: rgb(0x5B, 0x3D, 0x28),
            komadai_bg: rgb(0x2D, 0x24, 0x33),
        };
        p.enforce_wcag_contrast();
        p
    }

    pub fn nordic_blue() -> Self {
        let mut p = Self {
            theme_name: "Nordic Blue".into(),
            dark_mode: true,
            bg_base: rgb(0x2E, 0x34, 0x40),
            bg_surface: rgb(0x34, 0x3B, 0x49),
            bg_card: rgb(0x3B, 0x42, 0x52),
            bg_card_hover: rgb(0x43, 0x4C, 0x5E),
            bg_extreme: rgb(0x24, 0x29, 0x33),
            fg_primary: rgb(0xEC, 0xEF, 0xF4),
            fg_muted: rgb(0xC0, 0xC8, 0xD6),
            accent_primary: rgb(0x88, 0xC0, 0xD0),
            accent_fg: rgb(0x1F, 0x24, 0x2E),
            border_active: rgb(0x8F, 0xBC, 0xBB),
            border_subtle: rgb(0x4C, 0x56, 0x6A),
            warning: rgb(0xEB, 0xCB, 0x8B),
            danger: rgb(0xBF, 0x61, 0x6A),
            success: rgb(0xA3, 0xBE, 0x8C),
            corner_radius: 5,
            chess_light: rgb(0xE0, 0xE3, 0xDE),
            chess_dark: rgb(0x6D, 0x81, 0x96),
            chess_frame: rgb(0x32, 0x39, 0x46),
            shogi_wood: rgb(0xDC, 0xBC, 0x84),
            shogi_frame: rgb(0x51, 0x3E, 0x2B),
            komadai_bg: rgb(0x30, 0x36, 0x42),
        };
        p.enforce_wcag_contrast();
        p
    }

    /// Reads active HyDE / Wallbash files strictly read-only and falls back gracefully.
    pub fn detect_live_hyde() -> Self {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Self::gruvbox_retro();
        };

        let wallbash = read_opt(&home.join(".config/hypr/themes/wallbash.conf"));
        let theme_conf = read_opt(&home.join(".config/hypr/themes/theme.conf"));
        let rofi = read_opt(&home.join(".config/rofi/theme.rasi"));
        let kitty = read_opt(&home.join(".config/kitty/theme.conf"));
        let waybar = read_opt(&home.join(".config/waybar/theme.css"));
        let wall_dcol = read_opt(&home.join(".cache/hyde/wall.dcol"));

        let detected_name = wallbash.as_deref().and_then(|s| {
            s.lines()
                .find_map(|l| l.trim().strip_prefix("$HYDE_THEME="))
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(ToOwned::to_owned)
        });

        let mut p = match detected_name
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            s if s.contains("catppuccin") => Self::catppuccin_mocha(),
            s if s.contains("tokyo") => Self::tokyo_night(),
            s if s.contains("ros") && s.contains("pine") => Self::rose_pine(),
            s if s.contains("nord") => Self::nordic_blue(),
            _ => Self::gruvbox_retro(),
        };

        if let Some(name) = detected_name {
            p.theme_name = format!("HyDE · {name}");
        }

        // Pull rounding & active border from Hyprland theme.conf
        if let Some(ref tc) = theme_conf {
            if let Some(r) = parse_hypr_rounding(tc) {
                p.corner_radius = r.clamp(3, 12);
            }
            if let Some(border_col) = parse_hypr_active_border(tc) {
                p.border_active = border_col;
            }
        }

        // Pull background / foreground / accent from Rofi theme.rasi
        if let Some(ref rf) = rofi {
            if let Some(c) = parse_rasi_color(rf, "main-bg") {
                p.bg_surface = opaque(c);
                p.bg_base = shift_brightness(opaque(c), -0.025);
                p.bg_card = shift_brightness(opaque(c), 0.045);
                p.bg_card_hover = shift_brightness(opaque(c), 0.09);
                p.bg_extreme = shift_brightness(opaque(c), -0.06);
                p.border_subtle = shift_brightness(opaque(c), 0.16);
            }
            if let Some(c) = parse_rasi_color(rf, "main-fg") {
                p.fg_primary = opaque(c);
            }
            if let Some(c) = parse_rasi_color(rf, "select-bg") {
                p.accent_primary = opaque(c);
            }
            if let Some(c) = parse_rasi_color(rf, "select-fg") {
                p.accent_fg = opaque(c);
            }
        }

        // Pull semantic ANSI accents from Kitty theme.conf
        if let Some(ref kt) = kitty {
            let kmap = parse_kitty_colors(kt);
            if let Some(&fg) = kmap.get("foreground") {
                p.fg_primary = fg;
            }
            if let Some(&c) = kmap.get("color9").or_else(|| kmap.get("color1")) {
                p.danger = c;
            }
            if let Some(&c) = kmap.get("color10").or_else(|| kmap.get("color2")) {
                p.success = c;
            }
            if let Some(&c) = kmap.get("color11").or_else(|| kmap.get("color3")) {
                p.warning = c;
            }
        }

        // Pull lively active accent from Waybar theme.css (when readable & distinct)
        if let Some(ref wb) = waybar {
            if let Some(c) = parse_css_define_color(wb, "wb-act-bg") {
                p.accent_primary = opaque(c);
            }
            if let Some(c) = parse_css_define_color(wb, "wb-act-fg") {
                p.accent_fg = opaque(c);
            }
        }

        // Wallbash dcol fallback only when rofi/kitty were missing
        if rofi.is_none() && kitty.is_none() {
            if let Some(ref dcol) = wall_dcol {
                if let Some(c) = parse_dcol_hex(dcol, "dcol_pry1") {
                    p.bg_base = c;
                    p.bg_surface = shift_brightness(c, 0.03);
                    p.bg_card = shift_brightness(c, 0.07);
                    p.bg_card_hover = shift_brightness(c, 0.12);
                    p.bg_extreme = shift_brightness(c, -0.05);
                }
                if let Some(c) = parse_dcol_hex(dcol, "dcol_txt1") {
                    p.fg_primary = c;
                }
                if let Some(c) = parse_dcol_hex(dcol, "dcol_pry3") {
                    p.accent_primary = c;
                }
            }
        }

        p.dark_mode = relative_luminance(p.bg_base) < 0.4;
        p.fg_muted = lerp_color(p.fg_primary, p.bg_base, 0.30);
        p.enforce_wcag_contrast();
        p
    }

    /// Adjusts foreground/muted/accent colors mechanically until WCAG AA thresholds hold.
    pub fn enforce_wcag_contrast(&mut self) {
        // Ensure fg_primary has >= 7.0 contrast vs bg_base and >= 4.5 vs bg_card
        if contrast_ratio(self.fg_primary, self.bg_base) < 7.0
            || contrast_ratio(self.fg_primary, self.bg_card) < 4.5
        {
            self.fg_primary = if self.dark_mode {
                rgb(0xF5, 0xEC, 0xD6)
            } else {
                rgb(0x18, 0x18, 0x1B)
            };
        }

        // Ensure fg_muted has >= 4.5 contrast vs bg_base and bg_card
        let mut tries = 0;
        while (contrast_ratio(self.fg_muted, self.bg_base) < 4.5
            || contrast_ratio(self.fg_muted, self.bg_card) < 4.5)
            && tries < 10
        {
            self.fg_muted = lerp_color(self.fg_muted, self.fg_primary, 0.25);
            tries += 1;
        }

        // Ensure accent_fg has >= 4.5 contrast on accent_primary (pick brighter or darker pole)
        if contrast_ratio(self.accent_fg, self.accent_primary) < 4.5 {
            let white = rgb(0xFB, 0xF1, 0xC7);
            let dark = rgb(0x18, 0x19, 0x1B);
            self.accent_fg = if contrast_ratio(white, self.accent_primary)
                >= contrast_ratio(dark, self.accent_primary)
            {
                white
            } else {
                dark
            };
        }
        // If even best pole is below 4.5, adjust accent_primary luminance slightly
        let mut adj = 0;
        while contrast_ratio(self.accent_fg, self.accent_primary) < 4.5 && adj < 8 {
            let delta = if relative_luminance(self.accent_fg) > 0.5 {
                -0.08
            } else {
                0.08
            };
            self.accent_primary = shift_brightness(self.accent_primary, delta);
            adj += 1;
        }
    }
}

/// Watches HyDE theme files by modification time and triggers hot-reload without blocking.
pub struct HydeThemeWatcher {
    watched_paths: Vec<PathBuf>,
    last_mtime: Option<SystemTime>,
    last_poll: Instant,
    last_pref: ThemePreference,
}

impl HydeThemeWatcher {
    pub fn new(initial_pref: ThemePreference) -> Self {
        let mut watched_paths = Vec::new();
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            for rel in [
                ".config/hypr/themes/wallbash.conf",
                ".config/hypr/themes/theme.conf",
                ".config/rofi/theme.rasi",
                ".config/kitty/theme.conf",
                ".config/waybar/theme.css",
                ".cache/hyde/wall.dcol",
            ] {
                watched_paths.push(home.join(rel));
            }
        }
        let last_mtime = max_mtime(&watched_paths);
        Self {
            watched_paths,
            last_mtime,
            last_poll: Instant::now(),
            last_pref: initial_pref,
        }
    }

    /// Returns a freshly parsed palette if the user switched themes or HyDE updated on disk.
    pub fn poll_reload(&mut self, pref: ThemePreference) -> Option<HydePalette> {
        if pref != self.last_pref {
            self.last_pref = pref;
            self.last_mtime = max_mtime(&self.watched_paths);
            return Some(HydePalette::from_preference(pref));
        }
        if pref != ThemePreference::AutoHyde {
            return None;
        }
        if self.last_poll.elapsed() < Duration::from_millis(1500) {
            return None;
        }
        self.last_poll = Instant::now();
        let current = max_mtime(&self.watched_paths);
        if current != self.last_mtime {
            self.last_mtime = current;
            return Some(HydePalette::detect_live_hyde());
        }
        None
    }
}

/// Applies `HydePalette` tokens and calm desktop spacing to an `egui::Context`.
pub fn apply_hyde_theme_to_egui(ctx: &egui::Context, p: &HydePalette) {
    ctx.set_theme(if p.dark_mode {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(14);
    style.spacing.menu_margin = egui::Margin::same(8);
    style.spacing.interact_size = egui::vec2(40.0, 32.0);

    let r = CornerRadius::same(p.corner_radius);
    let mut visuals = if p.dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.bg_base;
    visuals.window_fill = p.bg_surface;
    visuals.window_stroke = Stroke::new(1.0, p.border_subtle);
    visuals.window_corner_radius = CornerRadius::same(p.corner_radius.saturating_add(2));
    visuals.menu_corner_radius = r;
    visuals.faint_bg_color = p.bg_card;
    visuals.extreme_bg_color = p.bg_extreme;
    visuals.text_edit_bg_color = Some(p.bg_extreme);
    visuals.override_text_color = Some(p.fg_primary);
    visuals.weak_text_color = Some(p.fg_muted);
    visuals.hyperlink_color = p.border_active;
    visuals.warn_fg_color = p.warning;
    visuals.error_fg_color = p.danger;
    visuals.interact_cursor = Some(CursorIcon::PointingHand);
    visuals.selection.bg_fill = p.accent_primary;
    visuals.selection.stroke = Stroke::new(1.0, p.accent_fg);

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.noninteractive.corner_radius = r;

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.inactive.corner_radius = r;

    visuals.widgets.hovered.bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.25, p.border_active);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.hovered.corner_radius = r;

    visuals.widgets.active.bg_fill = p.accent_primary;
    visuals.widgets.active.weak_bg_fill = p.accent_primary;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, p.border_active);
    visuals.widgets.active.fg_stroke = Stroke::new(1.2, p.accent_fg);
    visuals.widgets.active.corner_radius = r;

    visuals.widgets.open.bg_fill = p.bg_card_hover;
    visuals.widgets.open.weak_bg_fill = p.bg_card_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.25, p.border_active);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.open.corner_radius = r;

    style.visuals = visuals;
    ctx.set_global_style(style);
}

/// Loads HyDE's native typography stack (`Cantarell`, `JetBrainsMono Nerd Font`, `Noto Sans CJK JP`).
pub fn install_hyde_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();

    let ui_candidates = [
        home.join(".local/share/fonts/cantarell/Cantarell-Regular.otf"),
        PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"),
    ];
    let nerd_propo_candidates = [
        home.join(".local/share/fonts/JetBrainsMono/JetBrainsMonoNerdFontPropo-Regular.ttf"),
        home.join(".local/share/fonts/CaskaydiaCove/CaskaydiaCoveNerdFontPropo-Regular.ttf"),
    ];
    let mono_candidates = [
        home.join(".local/share/fonts/JetBrainsMono/JetBrainsMonoNerdFontMono-Regular.ttf"),
        home.join(".local/share/fonts/CaskaydiaCove/CaskaydiaCoveNerdFontMono-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/TTF/DejaVuSansMono.ttf"),
    ];
    let cjk_candidates = [
        home.join(".local/share/fonts/NotoSansCJK/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
    ];
    let symbol_candidates = [PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf")];

    let mut prop_order: Vec<String> = Vec::new();
    let mut mono_order: Vec<String> = Vec::new();

    if let Some(bytes) = first_existing_bytes(&ui_candidates) {
        fonts
            .font_data
            .insert("hyde_ui".into(), FontData::from_owned(bytes).into());
        prop_order.push("hyde_ui".into());
    }
    if let Some(bytes) = first_existing_bytes(&nerd_propo_candidates) {
        fonts
            .font_data
            .insert("hyde_nerd".into(), FontData::from_owned(bytes).into());
        prop_order.push("hyde_nerd".into());
    }
    if let Some(bytes) = first_existing_bytes(&mono_candidates) {
        fonts
            .font_data
            .insert("hyde_mono".into(), FontData::from_owned(bytes).into());
        mono_order.push("hyde_mono".into());
    }
    if let Some(bytes) = first_existing_bytes(&cjk_candidates) {
        fonts
            .font_data
            .insert("hyde_cjk".into(), FontData::from_owned(bytes).into());
        prop_order.push("hyde_cjk".into());
        mono_order.push("hyde_cjk".into());
    }
    if let Some(bytes) = first_existing_bytes(&symbol_candidates) {
        fonts
            .font_data
            .insert("hyde_symbols".into(), FontData::from_owned(bytes).into());
        prop_order.push("hyde_symbols".into());
        mono_order.push("hyde_symbols".into());
    }

    if !prop_order.is_empty() {
        let fam = fonts.families.entry(FontFamily::Proportional).or_default();
        for (i, name) in prop_order.into_iter().enumerate() {
            fam.insert(i.min(fam.len()), name);
        }
    }
    if !mono_order.is_empty() {
        let fam = fonts.families.entry(FontFamily::Monospace).or_default();
        for (i, name) in mono_order.into_iter().enumerate() {
            fam.insert(i.min(fam.len()), name);
        }
    }

    ctx.set_fonts(fonts);
}

/// Relative luminance according to WCAG 2.1 (`0.0` black .. `1.0` white).
pub fn relative_luminance(c: Color32) -> f32 {
    fn ch(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// WCAG contrast ratio between two opaque colors (`1.0` .. `21.0`).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn opaque(c: Color32) -> Color32 {
    Color32::from_rgb(c.r(), c.g(), c.b())
}

fn shift_brightness(c: Color32, delta: f32) -> Color32 {
    let d = (delta * 255.0).round() as i16;
    let clamp = |v: u8| (v as i16 + d).clamp(0, 255) as u8;
    Color32::from_rgb(clamp(c.r()), clamp(c.g()), clamp(c.b()))
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| ((x as f32) * (1.0 - t) + (y as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn read_opt(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn first_existing_bytes(paths: &[PathBuf]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(b) = std::fs::read(p) {
            if !b.is_empty() {
                return Some(b);
            }
        }
    }
    None
}

fn max_mtime(paths: &[PathBuf]) -> Option<SystemTime> {
    paths
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok()?.modified().ok())
        .max()
}

fn parse_hex_color(raw: &str) -> Option<Color32> {
    let s = raw.trim().trim_start_matches('#').trim_end_matches(';');
    if s.len() != 6 && s.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn parse_rasi_color(content: &str, key: &str) -> Option<Color32> {
    for chunk in content.split([';', '{', '}']) {
        let trimmed = chunk.trim();
        if let Some(rest) = trimmed.strip_prefix(key) {
            if let Some(val) = rest.trim_start().strip_prefix(':') {
                let hex = val.trim();
                if let Some(c) = parse_hex_color(hex) {
                    return Some(c);
                }
            }
        }
    }
    None
}

fn parse_css_define_color(content: &str, key: &str) -> Option<Color32> {
    let needle = format!("@define-color {key} ");
    for line in content.lines() {
        if let Some(rest) = line.trim().strip_prefix(&needle) {
            let val = rest.trim().trim_end_matches(';').trim();
            if let Some(c) = parse_hex_color(val) {
                return Some(c);
            }
        }
    }
    None
}

fn parse_kitty_colors(content: &str) -> BTreeMap<String, Color32> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mut parts = t.split_whitespace();
        if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
            if let Some(c) = parse_hex_color(v) {
                map.insert(k.to_owned(), c);
            }
        }
    }
    map
}

fn parse_hypr_rounding(content: &str) -> Option<u8> {
    for chunk in content.split(['\n', '{', '}', ';']) {
        let t = chunk.trim();
        if let Some(rest) = t.strip_prefix("rounding") {
            if let Some(val) = rest.trim_start().strip_prefix('=') {
                if let Ok(n) = val.trim().parse::<u8>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn parse_hypr_active_border(content: &str) -> Option<Color32> {
    for chunk in content.split(['\n', '{', '}', ';']) {
        let t = chunk.trim();
        if let Some(rest) = t.strip_prefix("col.active_border") {
            if let Some(pos) = rest.find("rgba(") {
                let inner = &rest[pos + 5..];
                let end = inner.find(')')?;
                return parse_hex_color(&inner[..end]);
            }
        }
    }
    None
}

fn parse_dcol_hex(content: &str, key: &str) -> Option<Color32> {
    let prefix = format!("{key}=\"");
    for line in content.lines() {
        if let Some(rest) = line.trim().strip_prefix(&prefix) {
            let val = rest.trim_end_matches('"');
            if let Some(c) = parse_hex_color(val) {
                return Some(c);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_and_live_palettes_meet_wcag_aa() {
        let palettes = [
            HydePalette::gruvbox_retro(),
            HydePalette::catppuccin_mocha(),
            HydePalette::tokyo_night(),
            HydePalette::rose_pine(),
            HydePalette::nordic_blue(),
            HydePalette::detect_live_hyde(),
        ];
        for p in palettes {
            let fg_base = contrast_ratio(p.fg_primary, p.bg_base);
            let fg_card = contrast_ratio(p.fg_primary, p.bg_card);
            let accent = contrast_ratio(p.accent_fg, p.accent_primary);
            assert!(
                fg_base >= 7.0,
                "{}: fg_primary vs bg_base too low ({fg_base:.2})",
                p.theme_name
            );
            assert!(
                fg_card >= 4.5,
                "{}: fg_primary vs bg_card too low ({fg_card:.2})",
                p.theme_name
            );
            assert!(
                accent >= 4.5,
                "{}: accent_fg vs accent_primary too low ({accent:.2})",
                p.theme_name
            );
        }
    }

    #[test]
    fn parsers_extract_hyde_tokens_cleanly() {
        let rasi = "* { main-bg: #282828FF; main-fg: #EBDBB2FF; select-bg: #475437FF; }";
        assert_eq!(
            parse_rasi_color(rasi, "main-bg"),
            Some(rgb(0x28, 0x28, 0x28))
        );
        assert_eq!(
            parse_rasi_color(rasi, "select-bg"),
            Some(rgb(0x47, 0x54, 0x37))
        );

        let hypr = "general { col.active_border = rgba(90ceaaff) rgba(ecd3a0ff) 45deg }\ndecoration { rounding = 6 }";
        assert_eq!(parse_hypr_rounding(hypr), Some(6));
        assert_eq!(parse_hypr_active_border(hypr), Some(rgb(0x90, 0xCE, 0xAA)));

        let css = "@define-color wb-act-bg #668f31;";
        assert_eq!(
            parse_css_define_color(css, "wb-act-bg"),
            Some(rgb(0x66, 0x8F, 0x31))
        );
    }

    #[test]
    fn all_non_ascii_chars_in_workspace_have_real_glyphs() {
        let mut chars = std::collections::BTreeSet::new();
        let crates_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates");
        fn visit(dir: &Path, out: &mut std::collections::BTreeSet<char>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    visit(&p, out);
                } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    if let Ok(txt) = std::fs::read_to_string(&p) {
                        for ch in txt.chars() {
                            if (ch as u32) > 127 {
                                out.insert(ch);
                            }
                        }
                    }
                }
            }
        }
        visit(&crates_dir, &mut chars);

        let ctx = egui::Context::default();
        install_hyde_fonts(&ctx);
        let mut missing = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().fonts_mut(|f| {
                let fid = egui::FontId::proportional(16.0);
                for &ch in &chars {
                    if !f.has_glyph(&fid, ch) {
                        missing.push(format!("U+{:04X} ({ch})", ch as u32));
                    }
                }
            });
        });
        out.textures_delta.clear();
        assert!(
            missing.is_empty(),
            "Missing glyphs in loaded egui fonts: {missing:?}"
        );
    }
}
