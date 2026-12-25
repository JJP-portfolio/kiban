# ADR-003: Shallow Fork Ecosystem Under `JJP-portfolio`

- **Status**: Accepted (2026-12-25)
- **Context**: The user wants full access to the source code of Lichess, Lishogi, their rule engines, and Rust crates so they can modify/mix tools later without downloading gigabytes of historical Git commits into `kiban`.
- **Decision**: Fork all 11 upstream repositories server-side under `JJP-portfolio` (`gh repo fork --clone=false --default-branch-only`) and clone each with `--depth 1 --single-branch` into `forks/` (gitignored in `kiban`), configuring `upstream` remotes on each repo and managing them via `scripts/sync-forks.sh`.
- **Consequences**:
  - `kiban` stays small, fast to clone, and clean.
  - Every repo in `forks/` is an independent writable Git fork ready for custom patches, asset extraction, and upstream shallow syncs.
