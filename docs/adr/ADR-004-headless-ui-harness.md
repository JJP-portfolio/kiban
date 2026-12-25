# ADR-004: 100% Offscreen Headless UI Verification Harness

- **Status**: Accepted (2026-12-25)
- **Context**: The host runs Hyprland (`WAYLAND_DISPLAY=wayland-1`) alongside a critical headless `wayvnc` monitor 3 (`0.0.0.0:5900`). Automated GUI tests launching windows on the host display would disrupt focus and risk session issues.
- **Decision**: Implement `kiban-render::headless` using `resvg::tiny_skia::Pixmap` software rendering and drive it via `cargo xtask snapshot` (part of `cargo xtask verify`). Interactive GUI QA is documented solely for isolated hidden displays using `agent-workspace-linux` (`docs/harness/agent-workspace-qa.json`).
- **Consequences**:
  - Zero windows ever open during CI or `cargo xtask verify`.
  - Visual regressions on Chess 8x8, Shogi 9x9 Kanji/International, Komadai, promotion overlays, and dual-dock composition are caught deterministically as PNG snapshots in `target/harness-snapshots/`.
