# AGENTS.md — Kiban (`棋盤`)

Native 100% Rust desktop client (**egui/eframe**) with **Single-Window Stage Machine** (`ModeSelect -> Matchmaking -> Arena`) and live **HyDE v26+ / Wallbash** theming for **Lichess** (Chess) and **Lishogi** (Shogi), plus Live TV, Puzzles, and local **UCI/USI** engines. Use `--chess`, `--shogi`, or `Ctrl+N` to tile sibling windows natively in Hyprland.

## Quickstart Commands
- Cold-start check: `./scripts/init.sh`
- Sync/verify 11 shallow forks (`forks/`, gitignored): `./scripts/sync-forks.sh [--verify|--pull-upstream]`
- Extract official SVGs & `.ogg` sounds: `./scripts/extract-assets.sh [--verify]`
- Rebuild specs & CJK PDFs: `./scripts/fetch-docs-and-pdfs.sh [--verify]`
- **Full Harness Gate (required before concluding work)**: `cargo xtask verify`
- Headless visual snapshots only: `cargo xtask snapshot`
- Run desktop app: `cargo run --release -p kiban-app` (or `./target/release/kiban`)

## Hard Invariants (Never Violate)
1. **Strict Layered DAG**: Obey `ARCHITECTURE.md`. `cargo xtask check-arch` enforces crate boundaries mechanically.
2. **Wayland / `wayvnc` Monitor 3 Safety**: Automated tests and `cargo xtask verify` / `snapshot` MUST stay 100% headless in memory (`tiny-skia` + `resvg`). NEVER open real windows on `WAYLAND_DISPLAY`, NEVER touch or kill `wayvnc`, NEVER run `loginctl`.
3. **No WebView / Browser Engine**: Zero Electron, Tauri, WebKit, or CEF. Native Rust GUI only.
4. **Forks Stay Outside Root Git**: Never `git add forks/` or `credentials.toml`. All 11 repos in `forks/` have their own `.git` (`origin` -> `JJP-portfolio`, `upstream` -> official).
5. **Exact Protocol Normalization**: In Lishogi (`BotJsonView.scala`), `sente` moves first (`PlayerSide::First`) yet reads `btime` + `byo` + `sdraw`. Never assume `white` == `wtime` across servers.
6. **Board API Compliance**: Never bypass server time-control rules or auto-retry HTTP `429` before waiting 60 seconds.
7. **Secrets Hygiene**: Tokens belong in the system keyring (`keyring` service `"kiban"`) or `0600` fallback `~/.config/kiban/credentials.toml`. Never print or commit tokens.
8. **Session Continuity**: Read `PROGRESS.md` and `feature_list.json` at startup; update both before ending a session.

## Progressive Disclosure Routing
Load only the reference needed for your current task:
- Crate DAG & thread/actor contracts -> [ARCHITECTURE.md](./ARCHITECTURE.md)
- Active execution plan -> [docs/exec-plans/active/001-kiban-unified-mvp.md](./docs/exec-plans/active/001-kiban-unified-mvp.md)
- Harness guide & isolated GUI QA profile -> [docs/harness/HARNESS_GUIDE.md](./docs/harness/HARNESS_GUIDE.md)
- ADRs -> [docs/adr/](./docs/adr/)
- Offline API specs, forks catalog & PDFs -> [docs/references/INDEX.md](./docs/references/INDEX.md)
- Domain skills:
  - Lichess/Lishogi Board API, OAuth2 PKCE, NDJSON -> [skills/lichess-lishogi-protocol/SKILL.md](./skills/lichess-lishogi-protocol/SKILL.md)
  - Shogi rules, SFEN, USI, Nifu, Uchifuzume, Byoyomi -> [skills/shogi-usi-sfen/SKILL.md](./skills/shogi-usi-sfen/SKILL.md)
  - Headless snapshots, `xtask`, `agent-workspace-linux` QA -> [skills/kiban-gui-harness/SKILL.md](./skills/kiban-gui-harness/SKILL.md)
  - HyDE UI/UX anti-slop doctrine, theme sync, WCAG audit -> [skills/hyde-ui-ux-design/SKILL.md](./skills/hyde-ui-ux-design/SKILL.md)

## Definition of Done
- `cargo xtask verify` exits `0` (`fmt --check`, `clippy -D warnings`, `check-arch`, `cargo test --workspace`, `snapshot`).
- Atomic commits; no unused stubs or dead code; `PROGRESS.md` and `feature_list.json` updated.
