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
```text
GET   /api/tv/channels                 controllers.Tv.channels
GET   /api/tv/feed                     controllers.Tv.feed
GET   /api/tv/:chanKey                 controllers.Tv.apiGamesChannel(chanKey: String)
GET   /api/stream/:username/mod        controllers.User.mod(username: String)
GET   /api/streamer/featured           controllers.Streamer.featured
GET   /api/puzzle/daily                controllers.Puzzle.apiDaily
GET   /api/puzzle/activity             controllers.Puzzle.activity
GET   /api/puzzle/dashboard/:days      controllers.Puzzle.apiDashboard(days: Int)
POST  /api/stream/games-by-users       controllers.Api.gamesByUsersStream
GET   /api/stream/event                controllers.Api.eventStream
GET   /api/account                     controllers.Account.apiMe
GET   /api/account/playing             controllers.Account.apiNowPlaying
GET   /api/account/email               controllers.Account.apiEmail
GET   /api/account/kid                 controllers.Account.apiKid
POST  /api/account/kid                 controllers.Account.apiKidPost
GET   /api/account/preferences         controllers.Pref.apiGet
POST  /api/challenge/ai                controllers.Setup.apiAi
POST  /api/challenge/open              controllers.Challenge.openCreate
POST  /api/challenge/:user             controllers.Challenge.apiCreate(user: String)
POST  /api/challenge/$id<\w{8}>/accept  controllers.Challenge.apiAccept(id: String)
POST  /api/challenge/$id<\w{8}>/decline controllers.Challenge.apiDecline(id: String)
GET   /api/board/game/stream/:id        controllers.PlayApi.boardGameStream(id: String)
POST  /api/board/game/:id/move/:usi     controllers.PlayApi.boardMove(id: String, usi: String, offeringDraw: Option[Boolean] ?= None)
POST  /api/board/seek                   controllers.Setup.boardApiHook
POST  /api/board/*cmd                   controllers.PlayApi.boardCommand(cmd: String)
GET   /api/board/*cmd                   controllers.PlayApi.boardCommandGet(cmd: String)
GET   /oauth                           controllers.OAuth.authorize
POST  /oauth                           controllers.OAuth.authorizeApply
POST  /oauth/revoke-client             controllers.OAuth.revokeClient
POST  /api/token                       controllers.OAuth.tokenApply
DELETE /api/token                      controllers.OAuth.tokenRevoke
GET   /account/oauth/token             controllers.OAuthToken.index
GET   /account/oauth/token/create      controllers.OAuthToken.create
POST  /account/oauth/token/create      controllers.OAuthToken.createApply
POST  /account/oauth/token/:id/delete  controllers.OAuthToken.delete(id: String)
```

## 5. Ejemplo Real de Payload NDJSON en Lishogi

```json
{"type":"gameFull","id":"abc12345","variant":{"key":"standard","name":"Standard"},"clock":{"initial":900000,"increment":0,"byoyomi":30000,"periods":1},"rated":false,"sente":{"id":"sente_user","name":"Sente"},"gote":{"id":"gote_user","name":"Gote"},"initialSfen":"startpos","state":{"type":"gameState","moves":"7g7f 3c3d 8h2b+","btime":895000,"wtime":890000,"binc":0,"winc":0,"byo":30000,"sdraw":false,"gdraw":false,"status":"started"}}
```
