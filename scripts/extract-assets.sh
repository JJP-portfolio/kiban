#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FORKS_DIR="${ROOT_DIR}/forks"
ASSETS_DIR="${ROOT_DIR}/assets"
MODE="${1:-extract}"

CHESS_PIECES=(wK wQ wR wB wN wP bK bQ bR bB bN bP)
SHOGI_PIECES=(
    0FU 0KY 0KE 0GI 0KI 0KA 0HI 0OU 0GY 0TO 0NY 0NK 0NG 0UM 0RY
    1FU 1KY 1KE 1GI 1KI 1KA 1HI 1OU 1GY 1TO 1NY 1NK 1NG 1UM 1RY
)

verify_assets() {
    echo "=== Verifying extracted assets in ${ASSETS_DIR} ==="
    local fail=0
    for style in cburnett merida; do
        for p in "${CHESS_PIECES[@]}"; do
            local f="${ASSETS_DIR}/chess/pieces/${style}/${p}.svg"
            if [[ ! -s "${f}" ]]; then
                echo "  [FAIL] missing ${f}"
                fail=$((fail + 1))
            fi
        done
        echo "  [OK]   chess/${style} (12 SVGs)"
    done

    for style in 2kanji 1kanji international; do
        for p in "${SHOGI_PIECES[@]}"; do
            local f="${ASSETS_DIR}/shogi/pieces/${style}/${p}.svg"
            if [[ ! -s "${f}" ]]; then
                echo "  [FAIL] missing ${f}"
                fail=$((fail + 1))
            fi
        done
        echo "  [OK]   shogi/${style} (30 SVGs)"
    done

    for s in Move.ogg Capture.ogg Check.ogg LowTime.ogg Victory.ogg Defeat.ogg Draw.ogg GenericNotify.ogg; do
        local f="${ASSETS_DIR}/sounds/standard/${s}"
        if [[ ! -s "${f}" ]]; then
            echo "  [FAIL] missing ${f}"
            fail=$((fail + 1))
        fi
    done
    echo "  [OK]   sounds/standard (8 OGG files)"

    for s in move.ogg capture.ogg victory.ogg defeat.ogg draw.ogg generic-notify.ogg byoyomi.ogg low-time.ogg; do
        local f="${ASSETS_DIR}/sounds/shogi/${s}"
        if [[ ! -s "${f}" ]]; then
            echo "  [FAIL] missing ${f}"
            fail=$((fail + 1))
        fi
    done
    echo "  [OK]   sounds/shogi (8 OGG files)"

    [[ "${fail}" -eq 0 ]]
}

if [[ "${MODE}" == "--verify" ]]; then
    verify_assets
    exit $?
fi

echo "=== Extracting official SVG pieces & OGG sounds from forks/ ==="

for style in cburnett merida; do
    mkdir -p "${ASSETS_DIR}/chess/pieces/${style}"
    for p in "${CHESS_PIECES[@]}"; do
        cp -f "${FORKS_DIR}/lila/public/piece/${style}/${p}.svg" "${ASSETS_DIR}/chess/pieces/${style}/${p}.svg"
    done
done

mkdir -p "${ASSETS_DIR}/shogi/pieces/2kanji" "${ASSETS_DIR}/shogi/pieces/1kanji" "${ASSETS_DIR}/shogi/pieces/international"
for p in "${SHOGI_PIECES[@]}"; do
    cp -f "${FORKS_DIR}/lishogi/ui/@build/pieces/assets/standard/dewitt_2kanji/${p}.svg" "${ASSETS_DIR}/shogi/pieces/2kanji/${p}.svg"
    cp -f "${FORKS_DIR}/lishogi/ui/@build/pieces/assets/standard/ryoko_1kanji/${p}.svg" "${ASSETS_DIR}/shogi/pieces/1kanji/${p}.svg"
    cp -f "${FORKS_DIR}/lishogi/ui/@build/pieces/assets/standard/international/${p}.svg" "${ASSETS_DIR}/shogi/pieces/international/${p}.svg"
done

mkdir -p "${ASSETS_DIR}/sounds/standard" "${ASSETS_DIR}/sounds/shogi"
for s in Move.ogg Capture.ogg Check.ogg LowTime.ogg Victory.ogg Defeat.ogg Draw.ogg GenericNotify.ogg; do
    cp -f "${FORKS_DIR}/lila/public/sound/standard/${s}" "${ASSETS_DIR}/sounds/standard/${s}"
done

for s in move.ogg capture.ogg victory.ogg defeat.ogg draw.ogg generic-notify.ogg; do
    cp -f "${FORKS_DIR}/lishogi/ui/@build/static/assets/sound/ogg/system/shogi/${s}" "${ASSETS_DIR}/sounds/shogi/${s}"
done
cp -f "${FORKS_DIR}/lishogi/ui/@build/static/assets/sound/ogg/clock/eigo/byoyomi.ogg" "${ASSETS_DIR}/sounds/shogi/byoyomi.ogg"
cp -f "${FORKS_DIR}/lishogi/ui/@build/static/assets/sound/ogg/clock/eigo/low-time.ogg" "${ASSETS_DIR}/sounds/shogi/low-time.ogg"

verify_assets
