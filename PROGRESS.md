# PROGRESS.md — Kiban (`棋盤`)

## Current Session State
- **Date**: 2026-12-25
- **Phase**: Complete & Published
- **Completed & Verified**:
  - 11 shallow forks created under `JJP-portfolio` and verified in `forks/` (411 MB total, gitignored).
  - Official Chess (`cburnett`, `merida`) & Shogi (`2kanji`, `1kanji`, `international`) SVGs + `.ogg` sounds extracted and verified in `assets/`.
  - 574 Lichess OpenAPI spec files, extracted Lishogi routes/schemas, and 5 CJK-capable offline PDFs verified in `docs/references/`.
  - Complete Harness Engineering 2026 scaffold (`AGENTS.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/adr/ADR-001..004`, `docs/harness/`, `skills/`, `xtask`).
  - All 9 workspace crates aligned to a single `egui v0.38.1` copy and passing `cargo xtask verify`:
    - `cargo fmt --all -- --check`: PASS
    - `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings)
    - `cargo xtask check-arch`: PASS (9/9 crates obey DAG)
    - `cargo test --workspace`: 23/23 PASS (caught and fixed `shogi_usi_parser` `"sfen "` prefix bug!)
    - `cargo xtask snapshot`: 4/4 valid PNGs rendered 100% offscreen in `target/harness-snapshots/`
  - `cargo build --release -p kiban-app`: PASS (`target/release/kiban`, 39 MB)
  - Published clean repo (without `forks/`, `target/`, or secrets) to `https://github.com/JJP-portfolio/kiban`.
- **Next Steps (Optional Future Enhancements)**:
  - Interactive drag-and-drop piece movement alongside click-to-move.
  - Persistent `egui_tiles` layout serialization into SQLite `preferences`.
  - Live engine evaluation bar widget inside board panes.
