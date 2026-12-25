# Kiban (`棋盤`)

Cliente de escritorio **100% nativo en Rust** (`eframe` + `egui` + `egui_tiles` + `resvg` + `rodio`) para jugar **Ajedrez en Lichess (`lichess.org`)** y **Shogi en Lishogi (`lishogi.org`)** desde **una sola ventana nativa** sobre Wayland/X11 —sin navegador web, sin Electron/Tauri/WebView— con soporte de **TV en vivo**, **Puzzles** y **motores locales UCI/USI** (`Stockfish`, `Fairy-Stockfish`, `YaneuraOu`).

## Características principales
- **Una sola ventana acoplable (`egui_tiles`)**: sesiones simultáneas de **Lichess** y **Lishogi** en pestañas o pantalla dividida (*Vista Dual*).
- **Board API oficial de ambos servidores**:
  - Autenticación **OAuth2 PKCE (`S256`)** o **Personal Access Token** directo (sin navegador).
  - Normalización exacta de protocolos: `white`/`wtime` en Lichess vs. `sente`/**`btime` + `byo` + `sdraw`** en Lishogi (`BotJsonView.scala`).
  - Validación preventiva de controles de tiempo (`Rapid/Classical` en Lichess; `>= 15 min` Rated / `>= 5 min` Casual en Lishogi) y cooldown automático de 60s ante `HTTP 429`.
- **Shogi y Ajedrez completos**:
  - Ajedrez (`shakmaty`): FEN, UCI, enroques, captura al paso, coronación, flechas clic derecho y exportación **PGN**.
  - Shogi (`shogi_core` + `shogi_legality_lite` + `shogi_usi_parser`): SFEN, USI, *Komadai* interactivo para *drops*, reglas **Nifu** y **Uchifuzume**, promoción opcional/obligatoria, **Byoyomi** visual/sonoro, guía opcional de vectores de movimiento y exportación **KIF**.
  - Sets SVG oficiales intercambiables en caliente: Ajedrez (`CBurnett`, `Merida`) y Shogi (`2-Kanji`, `1-Kanji`, `Internacional`).
- **Offline & Motores locales**: autodetección de binarios **UCI/USI** en `$PATH` (`stockfish`, `fairy-stockfish`, `yaneuraou`, `gpsfish`), puzzles semilla offline y persistencia en SQLite (`rusqlite` bundled) + tokens en Keyring del sistema (fallback `0600` en `~/.config/kiban/credentials.toml`).
- **Harness Engineering 2026**: `AGENTS.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `PROGRESS.md`, `feature_list.json`, `docs/adr/`, `skills/` locales y `cargo xtask verify` (con snapshots PNG 100% headless en memoria sin tocar `wayvnc`).

## Arranque rápido

```bash
# Verificar entorno
./scripts/init.sh

# Clonar/verificar los 11 forks shallow en JJP-portfolio (en forks/, gitignoreado)
./scripts/sync-forks.sh
./scripts/sync-forks.sh --verify

# Extraer assets oficiales y compilar los 5 manuales PDF offline (CJK)
./scripts/extract-assets.sh
./scripts/fetch-docs-and-pdfs.sh

# Ejecutar gate completo del Harness (fmt, clippy -D warnings, DAG check, tests, snapshots)
cargo xtask verify

# Compilar y ejecutar binario nativo release
cargo build --release -p kiban-app
./target/release/kiban
```

## Referencias Offline y Forks
- Catálogo maestro de specs, los 11 forks y los 5 PDFs con soporte CJK: [`docs/references/INDEX.md`](./docs/references/INDEX.md).
- Guía para agentes y Harness Engineering: [`AGENTS.md`](./AGENTS.md) y [`docs/harness/HARNESS_GUIDE.md`](./docs/harness/HARNESS_GUIDE.md).
- Atribuciones de piezas SVG y sonidos `.ogg`: [`assets/ATTRIBUTIONS.md`](./assets/ATTRIBUTIONS.md).
