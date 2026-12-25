# Asset Attributions & Licenses

All piece SVGs and sound effects under `assets/` were extracted via `scripts/extract-assets.sh` from the official open-source repositories cloned into `forks/`:

- **Chess pieces (`assets/chess/pieces/cburnett/`, `merida/`)**: from `lichess-org/lila` (`public/piece/`).
  - `cburnett`: Colin M.L. Burnett (GPL-2+ / CC BY-SA 3.0 / BSD).
  - `merida`: Armando H. Marroquin / Lichess distribution (see `forks/lila/COPYING.md`).
- **Shogi pieces (`assets/shogi/pieces/2kanji/`, `1kanji/`, `international/`)**: from `WandererXII/lishogi` (`ui/@build/pieces/assets/standard/`).
  - `2kanji`: `dewitt_2kanji`
  - `1kanji`: `ryoko_1kanji`
  - `international`: `international`
  - See `forks/lishogi/COPYING.md` and `forks/lishogi/LICENSE` (AGPL-3.0 / per-artist attributions).
- **Sounds (`assets/sounds/standard/`, `assets/sounds/shogi/`)**:
  - Chess sounds: `lichess-org/lila` (`public/sound/standard/*.ogg`).
  - Shogi sounds & Byoyomi clock alerts: `WandererXII/lishogi` (`ui/@build/static/assets/sound/ogg/system/shogi/` and `clock/eigo/`).
