# PROGRESS.md — Kiban (`棋盤`)

## Current Session State
- **Date**: 2026-12-26
- **Phase**: v0.4 Complete — Right-Click Square Marks, Colored Arrows, Komadai Drop Arrows & Possible-Move Previews (Chessground + Shogiground Parity)
- **Completed & Verified**:
  - 11 shallow forks created under `JJP-portfolio` and verified in `forks/` (411 MB total, gitignored).
  - 5 Chess piece sets, 4 Shogi piece sets, 5 `1024x1024` wood board textures, and 16 `.ogg` sounds verified in `assets/`.
  - 574 Lichess OpenAPI spec files, extracted Lishogi routes/schemas, and 5 CJK-capable offline PDFs verified in `docs/references/`.
  - Harness Engineering 2026 scaffold + UI/UX Design Skill (`skills/hyde-ui-ux-design/SKILL.md`), `ADR-005`, `docs/harness/HYDE_INTEGRATION.md`.
  - **v0.2 Single-Window UX Redesign** (`9bd8613`): `ModeSelect -> Matchmaking -> Arena | Puzzles`, 3×2 Quick Pairing, live HyDE theming, keyboard shortcuts, 3 `.desktop` launchers.
  - **v0.3 QA Audit, Zero-Tofu Icons & 0ms Board Feel** (`b83b261`): 21 pure vector `UiIcon`s, 0.0ms `mousedown`-first boards, RAM `.ogg` preload, fixed Daily Puzzles parser, natural wood textures, vertical Arena sidebar, bezel Shogi coords.
  - **v0.4 Right-Click Tactical Controls & Possible-Move Previews**:
    - `kiban-chess`: `possible_targets_at(from, ply)` (supports opponent pieces via `swap_turn().ignore_impossible_check()` + geometric fallback, and historical plies) and `premove_targets_from(from)` matching `chessground/src/premove.ts`.
    - `kiban-shogi`: `possible_targets_at(from, ply)` and `possible_drops_at(side, kind, ply)` with `movement_guide`/dead-rank/`Nifu` fallback when the active king is in check.
    - `kiban-render::annotations`: `AnnotationBrush` (`Green`, `Shift`/`Ctrl` = `Red`, `Alt` = `Blue`, `Shift+Alt` = `Amber`), `BoardAnnotations<K>`, `MoveHintStyle`, disjoint convex quad + head triangle arrows (no alpha seam), multi-arrow destination shortening, `pending_erase` dimming, and color-coded move/drop hints.
    - `kiban-render::icons`: added pure vector `UiIcon::ClearMarks`.
    - `kiban-render::chess_ui` & `kiban-render::shogi_ui`: full right-click square/slot marking + piece move inspection, 0ms live right-drag preview arrows (including unclipped **Komadai -> 9×9 board drop arrows** via `ui.painter_at(outer_rect)`), modifier reading directly from `Event::PointerButton`, left-click opponent/historical inspection, `last_seen_ply: Option<usize>` bugfix (preserves annotations on first mount at `ply > 0`), and blue Chessground premove hints.
    - `kiban-app`: wired `BoardAnnotations` in `state.rs`/`app.rs`, `ClearMarks` button in `Arena`, `Esc` clears annotations before leaving, and `--qa-annotations` CLI flag.
  - **Harness Gate (`cargo xtask verify`)**: EXIT `0`
    - `cargo fmt --all -- --check`: PASS
    - `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings)
    - `cargo xtask check-arch`: PASS (9/9 crates obey DAG)
    - `cargo test --workspace`: **41/41 PASS**
    - `cargo xtask snapshot`: **5/5 `1280x800` HyDE UI PNG scenes** generated offscreen.
  - **Live Isolated `Xvfb` OpenGL Visual QA**:
    - `qa_live_chess_annotations.png` and `qa_live_shogi_annotations.png` visually audited via `read_file` — crisp colored rings, multi-arrow shortening, zero alpha seam, unclipped Komadai drop arrow, accurate opponent possible-move dots, and `ClearMarks` button.
