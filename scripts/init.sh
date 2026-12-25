#!/usr/bin/env bash
set -euo pipefail

PASS=0
WARN=0
FAIL=0

ok()   { echo "  [OK]   $*"; PASS=$((PASS + 1)); }
warn() { echo "  [WARN] $*"; WARN=$((WARN + 1)); }
err()  { echo "  [FAIL] $*"; FAIL=$((FAIL + 1)); }

echo "=== Kiban (棋盤) Cold-Start Environment Check ==="

if command -v rustc >/dev/null 2>&1; then ok "rustc: $(rustc --version)"; else err "rustc not found"; fi
if command -v cargo >/dev/null 2>&1; then ok "cargo: $(cargo --version)"; else err "cargo not found"; fi
if command -v git   >/dev/null 2>&1; then ok "git: $(git --version)"; else err "git not found"; fi
if command -v gh    >/dev/null 2>&1; then ok "gh: $(gh --version | head -n1)"; else err "gh CLI not found"; fi

if gh auth status >/dev/null 2>&1; then
    GH_USER="$(gh api user --jq .login 2>/dev/null || echo 'unknown')"
    ok "gh authenticated as: ${GH_USER}"
else
    warn "gh CLI not authenticated (required only for creating/pushing forks)"
fi

if command -v pandoc >/dev/null 2>&1; then ok "pandoc: $(pandoc --version | head -n1)"; else warn "pandoc not found (needed for PDF rebuild)"; fi
if [[ -x "${HOME}/.local/bin/weasyprint" ]] || command -v weasyprint >/dev/null 2>&1; then
    WP="$(command -v weasyprint || echo "${HOME}/.local/bin/weasyprint")"
    ok "weasyprint: ${WP}"
else
    warn "weasyprint not found (needed for CJK PDF rebuild)"
fi

for lib in alsa openssl dbus-1; do
    if pkg-config --exists "${lib}" 2>/dev/null; then
        ok "pkg-config ${lib}: $(pkg-config --modversion "${lib}")"
    else
        err "pkg-config missing dev headers: ${lib}"
    fi
done

if command -v fc-list >/dev/null 2>&1; then
    CJK_MATCH="$(fc-list :lang=ja family 2>/dev/null || true)"
    if grep -qi "Noto Sans CJK JP" <<< "${CJK_MATCH}"; then
        CJK_PATH="$(fc-match -f '%{file}\n' 'Noto Sans CJK JP' 2>/dev/null || echo 'found')"
        ok "CJK font available: Noto Sans CJK JP (${CJK_PATH})"
    else
        warn "Noto Sans CJK JP not found; Shogi kanji PDFs/UI may miss glyphs"
    fi
else
    warn "fc-list not found; cannot check CJK fonts"
fi

for eng in stockfish fairy-stockfish yaneuraou gpsfish; do
    if command -v "${eng}" >/dev/null 2>&1; then
        ok "local engine detected: ${eng} ($(command -v "${eng}"))"
    fi
done

if pgrep -x wayvnc >/dev/null 2>&1; then
    ok "wayvnc monitor 3 running — harness stays 100% headless and will never touch it"
fi

echo "--- Summary: ${PASS} ok, ${WARN} warn, ${FAIL} fail ---"
[[ "${FAIL}" -eq 0 ]]
