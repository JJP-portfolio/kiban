#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FORKS_DIR="${ROOT_DIR}/forks"
SPECS_DIR="${ROOT_DIR}/docs/references/specs"
PDFS_DIR="${ROOT_DIR}/docs/references/pdfs"
CSS_FILE="${SPECS_DIR}/pdf-style.css"
MODE="${1:-build}"

PDF_NAMES=(
    "01_Lichess_Board_API_y_OAuth2_PKCE"
    "02_Lishogi_Board_API_y_Streaming_NDJSON"
    "03_Guia_Completa_Shogi_Reglas_Drops_Promocion_y_Notacion"
    "04_Especificacion_Protocolos_UCI_USI_FEN_SFEN_PGN_y_KIF"
    "05_Harness_Engineering_2026_y_Arquitectura_IA_Kiban"
)

verify_docs() {
    echo "=== Verifying offline specs & CJK PDFs ==="
    local fail=0
    if [[ ! -d "${SPECS_DIR}/lichess-openapi" ]]; then
        echo "  [FAIL] missing ${SPECS_DIR}/lichess-openapi"
        fail=$((fail + 1))
    else
        local count
        count="$(find "${SPECS_DIR}/lichess-openapi" -type f | wc -l)"
        echo "  [OK]   lichess-openapi (${count} files)"
    fi

    if [[ ! -s "${SPECS_DIR}/lishogi-extracted-routes-and-schemas.md" ]]; then
        echo "  [FAIL] missing lishogi-extracted-routes-and-schemas.md"
        fail=$((fail + 1))
    else
        echo "  [OK]   lishogi-extracted-routes-and-schemas.md"
    fi

    for name in "${PDF_NAMES[@]}"; do
        local pdf="${PDFS_DIR}/${name}.pdf"
        if [[ ! -s "${pdf}" ]]; then
            echo "  [FAIL] missing ${pdf}"
            fail=$((fail + 1))
            continue
        fi
        local magic size
        magic="$(head -c 5 "${pdf}")"
        size="$(stat -c%s "${pdf}")"
        if [[ "${magic}" != "%PDF-" ]]; then
            echo "  [FAIL] ${pdf} invalid header: ${magic}"
            fail=$((fail + 1))
            continue
        fi
        if [[ "${size}" -lt 15000 ]]; then
            echo "  [FAIL] ${pdf} unexpectedly small (${size} bytes)"
            fail=$((fail + 1))
            continue
        fi
        echo "  [OK]   ${name}.pdf (${size} bytes, valid %PDF-)"
    done

    [[ "${fail}" -eq 0 ]]
}

if [[ "${MODE}" == "--verify" ]]; then
    verify_docs
    exit $?
fi

mkdir -p "${SPECS_DIR}/lichess-openapi" "${PDFS_DIR}"

echo "=== Copying Lichess OpenAPI specs from forks/lichess-api ==="
cp -rf "${FORKS_DIR}/lichess-api/doc/specs/." "${SPECS_DIR}/lichess-openapi/"

echo "=== Extracting live Lishogi routes & Board API schemas from forks/lishogi ==="
{
    echo "# Lishogi Board API — Rutas y Esquemas Extraídos del Código Fuente"
    echo ""
    echo "> Generado automáticamente por \`scripts/fetch-docs-and-pdfs.sh\` desde \`forks/lishogi\` (\`$(git -C "${FORKS_DIR}/lishogi" rev-parse --short HEAD)\`)."
    echo ""
    echo "## Rutas Relevantes (\`conf/routes\`)"
    echo '```text'
    grep -E "oauth|api/board|api/stream|api/challenge|api/account|api/token|api/tv|api/puzzle" "${FORKS_DIR}/lishogi/conf/routes"
    echo '```'
    echo ""
    echo "## Regla de Relojes Mínimos (\`modules/game/src/main/Game.scala\`)"
    echo '```scala'
    grep -B 2 -A 12 "boardApiRatedMinClock" "${FORKS_DIR}/lishogi/modules/game/src/main/Game.scala"
    echo '```'
    echo ""
    echo "## Esquema NDJSON \`gameFull\` y \`gameState\` (\`modules/bot/src/main/BotJsonView.scala\`)"
    echo '```scala'
    cat "${FORKS_DIR}/lishogi/modules/bot/src/main/BotJsonView.scala"
    echo '```'
    echo ""
    echo "## Scopes OAuth2 (\`modules/oauth/src/main/OAuthScope.scala\`)"
    echo '```scala'
    cat "${FORKS_DIR}/lishogi/modules/oauth/src/main/OAuthScope.scala"
    echo '```'
} > "${SPECS_DIR}/lishogi-extracted-routes-and-schemas.md"

cat > "${SPECS_DIR}/02_Lishogi_Board_API_y_Streaming_NDJSON.md" << 'EOF'
# Lishogi Board API y Streaming NDJSON — Manual de Referencia (Kiban)

## 1. Arquitectura General

**Lishogi** (`https://lishogi.org`, fork oficial `WandererXII/lishogi`) reutiliza el diseño Scala/Play/Akka de Lichess adaptado al Shogi (`scalashogi`, `shogiground`). Su API pública expone endpoints **Board API** compatibles con clientes nativos humanos mediante HTTP + **NDJSON** y **OAuth2 PKCE**.

## 2. Divergencia Crítica con Lichess (`BotJsonView.scala`)

Al inspeccionar `forks/lishogi/modules/bot/src/main/BotJsonView.scala` aparece una asimetría fundamental que todo cliente unificado debe normalizar:

| Concepto | Lichess (`gameFull` / `gameState`) | Lishogi (`gameFull` / `gameState`) | Normalización en Kiban |
|---|---|---|---|
| 1er jugador | `white` | `sente` (también duplicado en `white`) | `PlayerSide::First` |
| 2do jugador | `black` | `gote` (también duplicado en `black`) | `PlayerSide::Second` |
| Reloj 1er jugador | `wtime` / `winc` | **`btime` / `binc`** (convención USI Black = Sente) | `ClockSnapshot.first_ms` |
| Reloj 2do jugador | `btime` / `binc` | **`wtime` / `winc`** (convención USI White = Gote) | `ClockSnapshot.second_ms` |
| Byoyomi | *(no aplica)* | **`byo`** (milisegundos por jugada tras agotar reloj) | `ClockSnapshot.byoyomi_ms` |
| Oferta de tablas | `wdraw` / `bdraw` | **`sdraw` / `gdraw`** | `first_draw_offer` / `second_draw_offer` |
| Posición inicial | `initialFen` | **`initialSfen`** (fallback `initialFen`) | `initial_pos` |
| Movimientos | `moves` (UCI: `e2e4`, `e7e8q`) | `moves` (USI: `7g7f`, `8h2b+`, `P*5e`) | `Vec<String>` |

> Si un cliente asume `white == wtime` en Lishogi, los relojes de **Sente (`先手`)** y **Gote (`後手`)** aparecen invertidos durante toda la partida. `kiban-protocol::stream` resuelve esta normalización en un único punto con tests de replay.

## 3. Reglas Oficiales de Tiempo en Board API (`Game.scala`)

- **Rated**: tiempo total estimado `>= 15 minutos` (`boardApiRatedMinClock = 15 * 60s`).
- **Casual**: tiempo total estimado `>= 5 minutos` (`boardApiCasualMinClock = 5 * 60s`).
- En `kiban-types::ServerKind::Lishogi::is_seek_clock_allowed()`, el formulario de Seek valida estos límites antes de enviar la petición.

## 4. Rutas Principales Extraídas del Servidor
EOF
echo '```text' >> "${SPECS_DIR}/02_Lishogi_Board_API_y_Streaming_NDJSON.md"
grep -E "oauth|api/board|api/stream|api/challenge|api/account|api/token|api/tv|api/puzzle" "${FORKS_DIR}/lishogi/conf/routes" >> "${SPECS_DIR}/02_Lishogi_Board_API_y_Streaming_NDJSON.md"
echo '```' >> "${SPECS_DIR}/02_Lishogi_Board_API_y_Streaming_NDJSON.md"
cat >> "${SPECS_DIR}/02_Lishogi_Board_API_y_Streaming_NDJSON.md" << 'EOF'

## 5. Ejemplo Real de Payload NDJSON en Lishogi

```json
{"type":"gameFull","id":"abc12345","variant":{"key":"standard","name":"Standard"},"clock":{"initial":900000,"increment":0,"byoyomi":30000,"periods":1},"rated":false,"sente":{"id":"sente_user","name":"Sente"},"gote":{"id":"gote_user","name":"Gote"},"initialSfen":"startpos","state":{"type":"gameState","moves":"7g7f 3c3d 8h2b+","btime":895000,"wtime":890000,"binc":0,"winc":0,"byo":30000,"sdraw":false,"gdraw":false,"status":"started"}}
```
EOF

WP_BIN="$(command -v weasyprint || echo "${HOME}/.local/bin/weasyprint")"
echo "=== Compiling 5 offline CJK-capable PDFs with pandoc + weasyprint ==="
for name in "${PDF_NAMES[@]}"; do
    md="${SPECS_DIR}/${name}.md"
    pdf="${PDFS_DIR}/${name}.pdf"
    echo "  Building ${name}.pdf..."
    pandoc "${md}" \
        --from=gfm \
        --standalone \
        --metadata title="${name//_/ }" \
        --css="${CSS_FILE}" \
        --pdf-engine="${WP_BIN}" \
        -o "${pdf}"
done

# Optional verified public reference PDF (keep only if HTTP 200 and valid %PDF-)
echo "=== Checking public Shogi rule PDF download (optional) ==="
TMP_PDF="${PDFS_DIR}/_tmp_shogi_ref.pdf"
if curl -fsSL --max-time 15 -A "Mozilla/5.0" "https://www.shogi.or.jp/player/file/pdf/how_to_play_shogi_en.pdf" -o "${TMP_PDF}" 2>/dev/null; then
    if [[ "$(head -c 5 "${TMP_PDF}")" == "%PDF-" ]]; then
        mv "${TMP_PDF}" "${PDFS_DIR}/06_JSA_How_to_Play_Shogi_Official.pdf"
        echo "  [OK]   Downloaded official JSA PDF"
    else
        rm -f "${TMP_PDF}"
        echo "  [WARN] External URL did not return PDF; keeping 5 compiled local PDFs"
    fi
else
    rm -f "${TMP_PDF}"
    echo "  [INFO] External JSA PDF skipped (not reachable); 5 compiled local PDFs ready"
fi

verify_docs
