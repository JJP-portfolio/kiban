#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FORKS_DIR="${ROOT_DIR}/forks"
GH_OWNER="${KIBAN_GH_OWNER:-JJP-portfolio}"

MODE="sync"
PULL_UPSTREAM=0

for arg in "$@"; do
    case "${arg}" in
        --verify) MODE="verify" ;;
        --pull-upstream) PULL_UPSTREAM=1 ;;
        -h|--help)
            echo "Usage: $0 [--verify] [--pull-upstream]"
            exit 0
            ;;
        *)
            echo "Unknown option: ${arg}" >&2
            exit 1
            ;;
    esac
done

# Format: upstream_org/repo|fork_name|local_dir
REPOS=(
    "lichess-org/lila|lila|lila"
    "lichess-org/api|api|lichess-api"
    "lichess-org/scalachess|scalachess|scalachess"
    "lichess-org/chessground|chessground|chessground"
    "WandererXII/lishogi|lishogi|lishogi"
    "WandererXII/scalashogi|scalashogi|scalashogi"
    "WandererXII/shogiground|shogiground|shogiground"
    "niklasf/shakmaty|shakmaty|shakmaty"
    "rust-shogi-crates/shogi_core|shogi_core|shogi_core"
    "rust-shogi-crates/shogi_legality_lite|shogi_legality_lite|shogi_legality_lite"
    "rust-shogi-crates/shogi_usi_parser|shogi_usi_parser|shogi_usi_parser"
)

if [[ "${MODE}" == "verify" ]]; then
    echo "=== Verifying 11 shallow forks in ${FORKS_DIR} ==="
    FAIL=0
    for entry in "${REPOS[@]}"; do
        IFS='|' read -r upstream fork_name local_dir <<< "${entry}"
        dest="${FORKS_DIR}/${local_dir}"
        if [[ ! -d "${dest}/.git" ]]; then
            echo "  [FAIL] missing git repo: ${dest}"
            FAIL=$((FAIL + 1))
            continue
        fi
        origin_url="$(git -C "${dest}" remote get-url origin 2>/dev/null || true)"
        upstream_url="$(git -C "${dest}" remote get-url upstream 2>/dev/null || true)"
        if [[ "${origin_url}" != *"${GH_OWNER}/${fork_name}"* ]]; then
            echo "  [FAIL] ${local_dir}: unexpected origin=${origin_url} (expected ${GH_OWNER}/${fork_name})"
            FAIL=$((FAIL + 1))
            continue
        fi
        if [[ "${upstream_url}" != *"${upstream}"* ]]; then
            echo "  [FAIL] ${local_dir}: unexpected upstream=${upstream_url} (expected ${upstream})"
            FAIL=$((FAIL + 1))
            continue
        fi
        commit="$(git -C "${dest}" rev-parse --short HEAD 2>/dev/null || echo 'none')"
        echo "  [OK]   ${local_dir} @ ${commit} (origin -> ${GH_OWNER}/${fork_name}, upstream -> ${upstream})"
    done
    [[ "${FAIL}" -eq 0 ]]
    exit $?
fi

mkdir -p "${FORKS_DIR}"
echo "=== Syncing 11 shallow forks under GitHub owner: ${GH_OWNER} ==="

for entry in "${REPOS[@]}"; do
    IFS='|' read -r upstream fork_name local_dir <<< "${entry}"
    dest="${FORKS_DIR}/${local_dir}"
    fork_repo="${GH_OWNER}/${fork_name}"
    fork_url="https://github.com/${fork_repo}.git"
    upstream_url="https://github.com/${upstream}.git"

    echo "--- ${upstream} -> ${fork_repo} (${local_dir}) ---"

    # 1. Ensure server-side fork exists (fast, zero historical download)
    if ! gh repo view "${fork_repo}" >/dev/null 2>&1; then
        echo "  Creating fork ${fork_repo}..."
        gh repo fork "${upstream}" --clone=false --default-branch-only
    else
        echo "  Fork ${fork_repo} already exists."
    fi

    # 2. Shallow clone locally if missing (retry while GitHub finishes async fork)
    if [[ ! -d "${dest}/.git" ]]; then
        CLONED=0
        for attempt in $(seq 1 10); do
            if gh repo view "${fork_repo}" >/dev/null 2>&1; then
                if git clone --depth 1 --single-branch "${fork_url}" "${dest}"; then
                    CLONED=1
                    break
                fi
            fi
            echo "  Waiting for GitHub fork ${fork_repo} to become ready (attempt ${attempt}/10)..."
            sleep 3
        done
        if [[ "${CLONED}" -ne 1 ]]; then
            echo "  [FAIL] Could not clone ${fork_url} into ${dest}" >&2
            exit 1
        fi
    fi

    # 3. Ensure upstream remote points to official repository
    if git -C "${dest}" remote get-url upstream >/dev/null 2>&1; then
        git -C "${dest}" remote set-url upstream "${upstream_url}"
    else
        git -C "${dest}" remote add upstream "${upstream_url}"
    fi

    if [[ "${PULL_UPSTREAM}" -eq 1 ]]; then
        branch="$(git -C "${dest}" rev-parse --abbrev-ref HEAD)"
        git -C "${dest}" fetch --depth 1 upstream "${branch}"
        git -C "${dest}" merge --ff-only "upstream/${branch}" || echo "  [WARN] ${local_dir}: local divergence; merge upstream/${branch} manually"
    fi
done

echo "=== All 11 shallow forks synced ==="
