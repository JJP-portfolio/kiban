# ExecPlan 001: Kiban (`棋盤`) Unified Lichess + Lishogi Desktop MVP

## Status
Completed & Verified (2026-12-25).

## Objective
Deliver a compiling, harness-verified, native Rust single-window desktop client (`kiban`) combining Lichess Chess, Lishogi Shogi, Live TV, Puzzles, and local UCI/USI engines, plus 11 shallow forks, extracted assets, offline CJK PDFs, and full 2026 Harness Engineering tooling.

## Milestones
- [x] M1: Repo bootstrap, `.gitignore`, `scripts/init.sh`, and `scripts/sync-forks.sh` written.
- [x] M2: 11 shallow forks verified in `forks/`; assets extracted into `assets/`; specs & 5 CJK PDFs built into `docs/references/`.
- [x] M3: Workspace `Cargo.toml` aligned (`egui 0.38.1` single version) + `kiban-types`, `kiban-chess`, `kiban-shogi` passing unit tests.
- [x] M4: `kiban-protocol`, `kiban-engine`, `kiban-storage` passing NDJSON replay, PKCE, mock engine, and SQLite tests.
- [x] M5: `kiban-render`, `xtask` (`check-arch` + `snapshot` + `verify`), and `kiban-app` passing `cargo xtask verify` and `cargo build --release -p kiban-app`.
- [x] M6: Clean atomic commits pushed to `JJP-portfolio/kiban` and walkthrough generated with embedded snapshots.

## Decision Log
- `2026-12-25`: Prefer `reqwest` with `rustls` TLS backend because host `pkg-config` reports OpenSSL `4.1.1`.
- `2026-12-25`: Reuse `resvg::tiny_skia` and `resvg::usvg` instead of adding duplicate `tiny-skia` crates.
