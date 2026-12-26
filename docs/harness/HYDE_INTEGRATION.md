# HyDE v26+ Integration Guide — Kiban (`棋盤`)

## Theme Auto-Detection (Read-Only)
Kiban never writes to `~/.config/hypr/` or `~/.config/hyde/`. In `AutoHyde` mode (default), `kiban-render::theme::HydePalette::detect_live_hyde()` inspects:

| Source File | Tokens Read |
|---|---|
| `~/.config/hypr/themes/wallbash.conf` | `$HYDE_THEME` name |
| `~/.config/hypr/themes/theme.conf` | `decoration { rounding }`, `col.active_border` |
| `~/.config/rofi/theme.rasi` | `main-bg`, `main-fg`, `main-br`, `select-bg`, `select-fg` |
| `~/.config/kitty/theme.conf` | `background`, `foreground`, `color4`, `color9`, `color10`, `color11` |
| `~/.config/waybar/theme.css` | `wb-act-bg`, `wb-act-fg`, `main-bg`, `main-fg` |
| `~/.cache/hyde/wall.dcol` | `dcol_pry1`, `dcol_txt1`, `dcol_pry3` (fallback) |

Built-in curated fallbacks: `Gruvbox Retro`, `Catppuccin Mocha`, `Tokyo Night`, `Rosé Pine`, `Nordic Blue`.

`HydeThemeWatcher` polls file modification timestamps every `1.5s` and hot-reloads the `egui::Context` style immediately when the user switches HyDE themes.

## Typography Stack
- **Proportional (UI / Display)**: `Cantarell` -> `JetBrainsMono Nerd Font Propo` -> `Noto Sans CJK JP` (fallback: `Noto Sans` / `DejaVu Sans`).
- **Monospace (Clocks / Pools / Coordinates)**: `JetBrainsMono Nerd Font Mono` -> `CaskaydiaCove Nerd Font Mono` -> `Noto Sans CJK JP`.

## Desktop Launchers & CLI Flags
| Launcher / Command | `app_id` (Wayland) | Initial View |
|---|---|---|
| `kiban` | `kiban` | Saved default game (or Chess) |
| `kiban --chess` | `kiban-chess` | Chess Mode Select |
| `kiban --shogi` | `kiban-shogi` | Shogi Mode Select |
| `kiban --theme <name>` | *(same)* | `auto \| gruvbox \| catppuccin \| tokyonight \| rosepine \| nordic` |

Install icons and `.desktop` entries with:
```bash
./scripts/install-desktop.sh
```
