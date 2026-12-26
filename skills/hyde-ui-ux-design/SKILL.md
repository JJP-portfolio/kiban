---
name: hyde-ui-ux-design
description: Anti-slop UI/UX design doctrine, HyDE v26+ / Wallbash theme integration, WCAG AA contrast checks, and visual snapshot audit checklist for Kiban native desktop windows.
---

# HyDE Native UI/UX Design Skill — Kiban (`棋盤`)

## 1. Anti-Slop Doctrine (Anthropic `frontend-design` baseline)
- **Never** use generic neutral grays (`#1b1b1b`), SaaS purple/indigo gradients, floating glass blobs, or crowded debug toolbars (`> 5` primary controls).
- **Never** leak protocol jargon into primary UI labels (`NDJSON`, `Board API`, `Seek`, `UCI/USI`, `SFEN`). Use clear player language: *Emparejamiento rápido*, *Buscando rival*, *Contra la máquina*, *2 jugadores local*, *Puzzles*, *En vivo*.
- **Single-window focus for tiling WMs**: One window = one focused flow (`ModeSelect -> Matchmaking -> Arena`). Never nest tab/docking managers (`egui_tiles`) inside Hyprland. To view Chess and Shogi side by side, spawn a second native OS window (`kiban --shogi` / `kiban --chess` or `Ctrl+N`).
- **Tactile domain surfaces**: Kaya wood (`#DFBA7B`) + dark lacquered Komadai (`#3A281B`) for Shogi; warm walnut/maple harmonized with HyDE for Chess.
- **Typography with native presence**: `Cantarell` (UI/display) + `JetBrainsMono Nerd Font` (tabular clocks, quick-pairing pools, move coordinates) + `Noto Sans CJK JP` (kanji `棋盤`, `先手`, `後手`, `成`).

## 2. HyDE Read-Only Theme Integration
Detect live theme tokens strictly read-only (never modify `~/.config/hypr/`):
1. `~/.config/hypr/themes/wallbash.conf` (`$HYDE_THEME=...`)
2. `~/.config/hypr/themes/theme.conf` (`decoration.rounding`, `col.active_border`)
3. `~/.config/rofi/theme.rasi` (`main-bg`, `main-fg`, `main-br`, `select-bg`, `select-fg`)
4. `~/.config/kitty/theme.conf` (`background`, `foreground`, `color9`, `color10`, `color11`, `color4`)
5. `~/.config/waybar/theme.css` (`wb-act-bg`, `main-fg`)
6. `~/.cache/hyde/wall.dcol` (Wallbash fallback tokens)

Poll `max(mtime)` every 1.5s via `HydeThemeWatcher` to hot-reload live when the user switches HyDE themes. Run `enforce_wcag_contrast()` after parsing so custom user palettes never break legibility.

## 3. Visual & Accessibility Audit Checklist (`impeccable` `/audit` & `/critique` + Vercel UI Guidelines)
- **Spatial scale**: `4 / 8 / 12 / 16 / 24 px`. Generous breathing room around the board and centered layouts.
- **Hit targets**: Buttons `>= 36-40 px` height; quick-pairing cards `>= 84 px` height; move controls clearly spaced.
- **WCAG AA contrast** (enforced by unit tests in `kiban-render::theme`):
  - `contrast_ratio(fg_primary, bg_base) >= 7.0`
  - `contrast_ratio(fg_primary, bg_card) >= 4.5`
  - `contrast_ratio(accent_fg, accent_primary) >= 4.5`
- **Hyprland-friendly keyboard navigation**:
  - `1..6` in `ModeSelect`: launch quick-pairing pool `1..6`
  - `Tab` in `ModeSelect`: toggle Chess / Shogi
  - `Esc`: cancel active matchmaking, deselect piece, or return to `ModeSelect`
  - `F` in `Arena`: flip board
  - `← / →` in `Arena`: scrub move history
  - `Ctrl+N`: spawn sibling native window (`--shogi` / `--chess`) for Hyprland tiling
- **Responsive sizing**: Default `1180x720`, minimum `620x520`. Compact layout activates when `width < 760px` (half of `1360x768` monitor `HDMI-A-1`).

## 4. Mandatory Visual Gate
1. Run `cargo xtask verify` (renders 5 pure-CPU `1280x800` PNG scenes in `target/harness-snapshots/`).
2. Inspect every rendered PNG visually via `read_file` for alignment, padding, Komadai centering, contrast, and text truncation.
3. Fix any visual flaw and re-run `cargo xtask verify` before shipping.
