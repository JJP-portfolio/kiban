# Índice Maestro de Referencias Offline — Kiban (`棋盤`)

## 1. Forks Shallow en `JJP-portfolio` (`forks/`, gitignoreado en `kiban`)

Gestionados por `./scripts/sync-forks.sh [--verify|--pull-upstream]`:

| Carpeta local | Fork en GitHub (`origin`) | Repositorio Oficial (`upstream`) | Uso en Kiban |
|---|---|---|---|
| `forks/lila` | `JJP-portfolio/lila` | `lichess-org/lila` | Servidor Lichess, SVGs `cburnett`/`merida`, sonidos `.ogg` |
| `forks/lichess-api` | `JJP-portfolio/api` | `lichess-org/api` | Especificación oficial OpenAPI 3.0 y ejemplos NDJSON |
| `forks/scalachess` | `JJP-portfolio/scalachess` | `lichess-org/scalachess` | Referencia de reglas y variantes de Ajedrez |
| `forks/chessground` | `JJP-portfolio/chessground` | `lichess-org/chessground` | Modelo UX de tablero 8×8 interactivo |
| `forks/lishogi` | `JJP-portfolio/lishogi` | `WandererXII/lishogi` | Servidor Lishogi, `BotJsonView.scala`, `Game.scala`, SVGs 2K/1K/Intl, sonidos |
| `forks/scalashogi` | `JJP-portfolio/scalashogi` | `WandererXII/scalashogi` | Referencia de reglas de Shogi |
| `forks/shogiground` | `JJP-portfolio/shogiground` | `WandererXII/shogiground` | Modelo UX de tablero 9×9, Komadai y drops |
| `forks/shakmaty` | `JJP-portfolio/shakmaty` | `niklasf/shakmaty` | Referencia de API del crate Rust de Ajedrez |
| `forks/shogi_core` | `JJP-portfolio/shogi_core` | `rust-shogi-crates/shogi_core` | Referencia de tipos base Shogi en Rust |
| `forks/shogi_legality_lite` | `JJP-portfolio/shogi_legality_lite` | `rust-shogi-crates/shogi_legality_lite` | Referencia de validador legal Shogi |
| `forks/shogi_usi_parser` | `JJP-portfolio/shogi_usi_parser` | `rust-shogi-crates/shogi_usi_parser` | Referencia de parser SFEN/USI |

## 2. Especificaciones Técnicas (`docs/references/specs/`)
- `lichess-openapi/` — Especificación OpenAPI y ejemplos oficiales extraídos de `forks/lichess-api/doc/specs/`.
- `lishogi-extracted-routes-and-schemas.md` — Rutas, `OAuthScope.scala`, `Game.scala` y `BotJsonView.scala` extraídos de `forks/lishogi`.
- `01_Lichess_Board_API_y_OAuth2_PKCE.md`
- `02_Lishogi_Board_API_y_Streaming_NDJSON.md`
- `03_Guia_Completa_Shogi_Reglas_Drops_Promocion_y_Notacion.md`
- `04_Especificacion_Protocolos_UCI_USI_FEN_SFEN_PGN_y_KIF.md`
- `05_Harness_Engineering_2026_y_Arquitectura_IA_Kiban.md`

## 3. Manuales PDF Offline con Soporte CJK (`docs/references/pdfs/`)
Compilados con `pandoc` + `weasyprint` + `Noto Sans CJK JP`:
- `01_Lichess_Board_API_y_OAuth2_PKCE.pdf`
- `02_Lishogi_Board_API_y_Streaming_NDJSON.pdf`
- `03_Guia_Completa_Shogi_Reglas_Drops_Promocion_y_Notacion.pdf`
- `04_Especificacion_Protocolos_UCI_USI_FEN_SFEN_PGN_y_KIF.pdf`
- `05_Harness_Engineering_2026_y_Arquitectura_IA_Kiban.pdf`
