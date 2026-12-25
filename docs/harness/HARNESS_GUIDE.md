# Harness Engineering 2026 Guide — Kiban (`棋盤`)

This repository is structured for **Agent-First Harness Engineering**: *Model + Harness = Agent*. Rather than relying on prompt reminders, invariants are enforced mechanically by `cargo xtask verify`.

## 1. Feedforward Guides (Context Before Action)
- `AGENTS.md`: Root index (<150 lines) read automatically by Antigravity CLI, Codex, OpenCode, and Claude Code (via `CLAUDE.md` `@AGENTS.md`).
- `ARCHITECTURE.md`: Explicit crate dependency DAG and concurrency invariants.
- `skills/*/SKILL.md`: Progressive-disclosure domain playbooks loaded only when working on protocol, Shogi rules, or GUI harness tasks.
- `docs/references/INDEX.md`: Catalog of the 11 shallow forks (`forks/`), extracted OpenAPI/Lishogi schemas, and compiled offline CJK PDFs.

## 2. Mechanical Sensors (`cargo xtask`)
Run `./scripts/verify.sh` or `cargo xtask verify`:
1. `cargo fmt --all -- --check` — formatting gate.
2. `cargo clippy --workspace --all-targets -- -D warnings` — zero-warning static analysis.
3. `cargo xtask check-arch` — parses `cargo metadata --no-deps --format-version 1` and rejects illegal workspace dependencies with exact remediation messages.
4. `cargo test --workspace` — unit tests, NDJSON replay tests from real Lichess/Lishogi payloads, mock UCI/USI engine subprocesses, and in-memory SQLite tests.
5. `cargo xtask snapshot` — renders 4 canonical scenes **100% offscreen in memory** (`target/harness-snapshots/*.png`) via `resvg::tiny_skia::Pixmap` and validates PNG signature, dimensions, and visual variance without opening any window.

## 3. Session Continuity Artifacts
- `PROGRESS.md`: Append concise verified milestones and exact next step before ending any session.
- `feature_list.json`: Structured feature state (`pending` | `in_progress` | `verified`).

## 4. Isolated Interactive GUI QA (`agent-workspace-linux`)
Never launch interactive QA windows on the host Hyprland session (`WAYLAND_DISPLAY=wayland-1`) or touch `wayvnc` (monitor 3). Use the hidden desktop profile in [agent-workspace-qa.json](./agent-workspace-qa.json) with `agent-workspace-linux` (`workspace_open_profile`).
