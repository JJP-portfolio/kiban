---
name: lichess-lishogi-protocol
description: Lichess and Lishogi Board API rules, OAuth2 PKCE S256, PAT auth, NDJSON streaming normalization, clock quirks (sente=btime+byo), and HTTP 429 cooldown handling.
---

# Lichess & Lishogi Board API Protocol Skill

## Endpoints (Shared Pattern)
Base URLs: `https://lichess.org` (Chess) and `https://lishogi.org` (Shogi).
- Account & ongoing games: `GET /api/account`, `GET /api/account/playing`
- Event stream (NDJSON): `GET /api/stream/event`
- Game stream (NDJSON): `GET /api/board/game/stream/{id}`
- Move: `POST /api/board/game/{id}/move/{uci_or_usi}` (`?offeringDraw=true` optional)
- Commands: `POST /api/board/game/{id}/{chat|abort|resign|draw/yes|draw/no}`
- Seek (long-lived POST): `POST /api/board/seek`
- Challenges: `POST /api/challenge/ai`, `POST /api/challenge/{username}`, `POST /api/challenge/{id}/{accept|decline}`
- Public streams: `GET /api/tv/feed`, `GET /api/puzzle/daily`

## Critical Divergence: `sente` vs `white` Clock Keys
Verified directly in `forks/lishogi/modules/bot/src/main/BotJsonView.scala`:
- **Lichess**: `white` is first player -> reads `wtime`, `winc`, `wdraw`. `black` is second player -> reads `btime`, `binc`, `bdraw`.
- **Lishogi**: `sente` (first player, also mirrored as `white`) reads **`btime`**, **`binc`**, **`byo`**, **`sdraw`**. `gote` (second player, also mirrored as `black`) reads **`wtime`**, **`winc`**, **`byo`**, **`gdraw`**.

Always normalize to `PlayerSide::First` / `PlayerSide::Second` inside `kiban-protocol::stream`.

## Time Control Guardrails
- **Lichess Board API**: public lobby seeks require Rapid, Classical, or Correspondence (`estimated_total >= 480s`). Blitz allowed vs AI or direct challenges.
- **Lishogi Board API** (`forks/lishogi/modules/game/src/main/Game.scala`): Rated >= `15 min` estimated total; Casual >= `5 min`.

## Authentication & Streaming Hygiene
- Public desktop OAuth2 PKCE (`S256`) uses loopback `127.0.0.1:0` and scopes `board:play challenge:read challenge:write puzzle:read`.
- Direct Personal Access Token paste is supported for browserless login.
- NDJSON streams emit blank heartbeat lines (`\n`): ignore empty lines silently.
- On `HTTP 429 Too Many Requests`, pause requests to that server for **60 seconds**.
