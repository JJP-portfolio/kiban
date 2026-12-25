# ADR-002: Official Board API & Clock Normalization

- **Status**: Accepted (2026-12-25)
- **Context**: Lichess and Lishogi share the Lila Board API architecture (`/api/board/*` + NDJSON streams + OAuth2 PKCE) yet diverge critically on side names, clock keys, and minimum seek times.
- **Decision**: Target only the official **Board API** (no unofficial `lila-ws` hacks) with dual authentication (**OAuth2 PKCE S256** + direct **Personal Access Token**). Normalize all server-specific JSON inside `kiban-protocol::stream`:
  - Lichess: `white` -> `PlayerSide::First` (`wtime`, `winc`, `wdraw`).
  - Lishogi (verified in `forks/lishogi/modules/bot/src/main/BotJsonView.scala`): `sente` -> `PlayerSide::First` (`btime`, `binc`, `byo`, `sdraw`), `gote` -> `PlayerSide::Second` (`wtime`, `winc`, `byo`, `gdraw`).
- **Consequences**:
  - Respects ToS and anti-cheat rules; enforces Lichess Rapid/Classical/Correspondence and Lishogi Rated `>= 15m` / Casual `>= 5m` clock checks right in the Lobby UI.
  - Supports Blitz via direct challenges and server AI games.
  - Respects HTTP `429` with a mandatory 60-second per-server cooldown.
