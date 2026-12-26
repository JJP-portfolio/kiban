# ADR-005: Single-Window Stage Machine & Native HyDE Theme Integration

- **Status**: Accepted
- **Date**: 2026-12-25
- **Supersedes**: `egui_tiles` internal docking model in ADR-001/ADR-002

## Context
Kiban v0.1 embedded `egui_tiles` inside a Hyprland tiling window manager, producing nested tab bars, split dividers, a crowded 14-item toolbar, raw Board API seek parameters (`Min`, `+Inc`, `Byo`), default neutral `egui` grays, and bitmap fallback fonts. Users on HyDE v26+ (`Gruvbox Retro` / Wallbash) want native, calm, instant matchmaking ("open Chess or Shogi -> pick mode -> get paired in that same window") that looks native to HyDE.

## Decision
1. **Remove `egui_tiles` and adopt a Single-Window Stage Machine** (`WindowStage`):
   - `ModeSelect`: Clean 3×2 pre-validated quick-pairing grid (inspired by `lila` & `lishogi` `pools.ts`) + 4 secondary mode cards (AI, Local 2P, Puzzles, Live TV) + collapsible custom/direct-challenge row.
   - `Matchmaking`: Same-window concentric radar animation while awaiting `gameStart`, cancelable with `Esc`.
   - `Arena`: Focused board (Click-to-Move + Drag-and-Drop) centered alongside a clean right/bottom sidebar with tabular clocks, 2-column move table, compact actions, and 2-click resign confirmation.
   - `Puzzles`: Same-window tactical trainer.
2. **Delegate tiling to Hyprland**: Support `--chess` (`app_id: kiban-chess`), `--shogi` (`app_id: kiban-shogi`), and `+ Ventana` / `Ctrl+N` to spawn a sibling OS window so Hyprland tiles them naturally with active borders and `gaps_in = 3`.
3. **Read-only live `HydePalette` + `HydeThemeWatcher`**: Parse HyDE's active `wallbash.conf`, `theme.conf`, `rofi/theme.rasi`, `kitty/theme.conf`, `waybar/theme.css`, and `wall.dcol`, enforce WCAG AA contrast invariants, hot-reload on file `mtime` changes, and load `Cantarell` + `JetBrainsMono Nerd Font` + `Noto Sans CJK JP` fonts cleanly.
4. **Ship 3 `.desktop` entries and custom SVG icons** so users launch Chess directly, Shogi directly, or the dual selector from Rofi (`Super+A`).

## Consequences
- Faster cold-start, zero `egui_tiles` dependency bloat, and cleaner UX aligned with En Croissant, ShogiHome, and Halloy.
- Every quick-pairing preset is guaranteed valid for both Casual and Rated Board API seeks (`Lichess >= 480s`, `Lishogi >= 900s` estimated).
- Pure CPU `tiny-skia` snapshots expand to 5 full `1280x800` UI scenes covering ModeSelect, Matchmaking, Chess Arena, Shogi Arena + Komadai, and Catppuccin Mocha portability.
