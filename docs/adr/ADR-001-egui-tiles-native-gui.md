# ADR-001: Native GUI Stack (`eframe` + `egui` + `egui_tiles`)

- **Status**: Accepted (2026-12-25)
- **Context**: The user wants a single native Linux desktop window (zero browser, zero Electron/Tauri/WebView) running cleanly on Wayland/Hyprland to play both Lichess (Chess) and Lishogi (Shogi) simultaneously.
- **Decision**: Use `eframe` + `egui` + `egui_tiles` with `resvg` SVG rasterization and `rodio` native audio.
- **Consequences**:
  - Single-window docking (`egui_tiles`) supports split-view Chess + Shogi side-by-side or tabbed sessions naturally.
  - Immediate-mode widgets keep state in plain Rust structs, eliminating reactive callback tangles.
  - All board rendering lives in `kiban-render`, shared cleanly with the headless `tiny-skia` snapshot harness.
  - `egui_tiles` dictates the exact shared `egui` version in `Cargo.toml` so only one copy of `egui` exists in `Cargo.lock`.
