# ARCHITECTURE.md — Kiban (`棋盤`)

Machine-enforced architectural contract. Checked mechanically on every `cargo xtask check-arch` (and `cargo xtask verify`) run by inspecting `cargo metadata --no-deps --format-version 1`.

## 1. Layered Workspace DAG

Dependencies flow **strictly downward**. Upward or forbidden lateral imports fail `cargo xtask check-arch`.

| Crate | Layer | Allowed Workspace Dependencies | Responsibility |
|---|---|---|---|
| `kiban-types` | L0 Domain Core | *(none)* | `ServerKind`, `GameKind`, `PlayerSide`, `ClockConfig`, `ClockSnapshot`, Board API clock guardrails, style enums, shared DTOs. |
| `kiban-chess` | L1 Rules | `kiban-types` | `shakmaty` wrapper: FEN, UCI, castling, en passant, promotion, check/mate, move history scrubbing, PGN export/import. |
| `kiban-shogi` | L1 Rules | `kiban-types` | `shogi_core` + `shogi_legality_lite` + `shogi_usi_parser` wrapper: SFEN, USI, drops, Nifu, Uchifuzume, promotion rules, Komadai, movement vectors, KIF export. |
| `kiban-storage` | L2 Infrastructure | `kiban-types` | Keyring (`kiban`) + `0600` TOML fallback for OAuth tokens; `rusqlite` bundled DB for saved games, engines, preferences, offline puzzles. |
| `kiban-protocol` | L2 Infrastructure | `kiban-types`, `kiban-chess`, `kiban-shogi` | OAuth2 PKCE (`S256`) + PAT auth, `reqwest` + `rustls` REST client, NDJSON stream actor, Lichess/Lishogi clock normalization, HTTP 429 60s cooldown, Live TV & Puzzles. |
| `kiban-engine` | L2 Infrastructure | `kiban-types`, `kiban-chess`, `kiban-shogi` | Async `tokio::process` UCI (`Stockfish`) & USI (`YaneuraOu`, `Fairy-Stockfish`) manager with `$PATH` auto-discovery. |
| `kiban-render` | L3 Presentation | `kiban-types`, `kiban-chess`, `kiban-shogi` | Live HyDE theme parser & WCAG guard (`theme`), system font loader, SVG `resvg` raster cache, `egui` Chess 8x8 & Shogi 9x9 + Komadai widgets (Click-to-Move + Drag-and-Drop), pure offscreen `tiny-skia` 5-scene UI snapshot renderer. |
| `kiban-app` | L4 Binary | `kiban-types`, `kiban-chess`, `kiban-shogi`, `kiban-protocol`, `kiban-engine`, `kiban-storage`, `kiban-render` | `eframe` single-window Wayland/X11 client (`ModeSelect -> Matchmaking -> Arena -> Puzzles`), `--chess`/`--shogi`/`--theme` CLI flags, HyDE hot-reload watcher, `rodio` non-blocking `.ogg` audio, accounts & engines UI. |
| `xtask` | Harness Sensor | `kiban-types`, `kiban-chess`, `kiban-shogi`, `kiban-protocol`, `kiban-render` | Architectural DAG linter (`check-arch`), headless PNG snapshot runner (`snapshot`), full gate (`verify`). |

## 2. Concurrency & Runtime Model
- **Main Thread (`eframe`/`egui`)**: Never performs blocking network I/O, disk-heavy migrations inside `update()`, or synchronous subprocess waits. Polls `std::sync::mpsc` / `tokio::sync::mpsc::try_recv()` channels each frame and requests repaint on arriving events or active clocks.
- **Background Runtime (`tokio`)**: Multi-threaded async runtime owned by `kiban-app` drives OAuth2 loopback listeners, long-lived NDJSON event/game/TV streams, Board API seeks (cancelled cleanly via `CancellationToken`), and local UCI/USI engine child processes (`kill_on_drop(true)`).
- **Audio Thread (`rodio`)**: Dedicated lightweight worker receiving `SoundCue` enum messages over an unbounded channel so audio device init failure degrades silently without crashing the UI.

## 3. Side & Clock Normalization Invariant
- `PlayerSide::First` represents **White** in Chess (`wtime`, `winc`, `wdraw`) and **Sente (`先手`)** in Shogi (**`btime`**, `binc`, `byo`, `sdraw`).
- `PlayerSide::Second` represents **Black** in Chess (`btime`, `binc`, `bdraw`) and **Gote (`後手`)** in Shogi (**`wtime`**, `winc`, `byo`, `gdraw`).
- All normalization happens inside `kiban-protocol::stream`; higher layers never inspect raw server-specific JSON keys.

## 4. Security & Environment Invariants
- Never embed OAuth client secrets (public desktop client uses PKCE `S256` or user-provided Personal Access Token).
- Fallback credential file `~/.config/kiban/credentials.toml` must always be created with Unix mode `0600`.
- `kiban-render::headless` and `xtask` never connect to `DISPLAY` or `WAYLAND_DISPLAY` and never interact with `wayvnc`.
