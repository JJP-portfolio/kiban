---
name: kiban-gui-harness
description: Running Kiban verification gates, crate architecture checks, offscreen PNG snapshot harness, and isolated agent-workspace-linux GUI QA without disturbing Hyprland or wayvnc.
---

# Kiban GUI & Verification Harness Skill

## Mandatory Gate
Run before finishing any change:
```bash
cargo xtask verify
```
Runs sequentially:
1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo xtask check-arch`
4. `cargo test --workspace`
5. `cargo xtask snapshot` -> `target/harness-snapshots/*.png`

## Host Display Protection
- Never open windows on `WAYLAND_DISPLAY=wayland-1` from automated tests or scripts.
- Never kill or reconfigure `wayvnc` (0.0.0.0:5900, monitor 3).
- Snapshots in `kiban-render::headless` use pure CPU `resvg::tiny_skia::Pixmap` rasterization.

## Interactive GUI QA
Only run interactive UI checks inside a hidden desktop using `agent-workspace-linux` with profile `docs/harness/agent-workspace-qa.json` (`ack_hidden_workspace=true`). Stop the workspace when finished.
