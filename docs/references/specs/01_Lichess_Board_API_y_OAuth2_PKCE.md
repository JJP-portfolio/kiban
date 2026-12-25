# Lichess Board API y OAuth2 PKCE — Manual de Referencia (Kiban)

## 1. Propósito y Distinción Board API vs. Bot API

Lichess (`https://lichess.org`) separa el juego externo en dos APIs oficiales:

| API | Tipo de cuenta | Motores / Ayuda | Controles de tiempo permitidos |
|---|---|---|---|
| **Board API** (`/api/board/*`) | Cuenta **humana normal** | **Estrictamente prohibidos** | Lobby/Seek: Rapid, Classical, Correspondence. Blitz permitido en desafíos directos o contra IA del servidor. |
| **Bot API** (`/api/bot/*`) | Cuenta **BOT** (upgrade irreversible) | Permitidos | Todos excepto UltraBullet |

**Kiban** utiliza exclusivamente la **Board API** oficial porque es un cliente humano de escritorio.

## 2. Autenticación OAuth2 PKCE (`S256`) y Personal Access Token

Las aplicaciones nativas de escritorio son **clientes públicos**: no deben incrustar un `client_secret`.

### Flujo PKCE Paso a Paso
1. Generar un `code_verifier` criptográficamente aleatorio (64 bytes -> Base64URL sin padding).
2. Calcular `code_challenge = BASE64URL_NOPAD(SHA256(code_verifier))`.
3. Abrir un listener HTTP loopback efímero: `127.0.0.1:0`.
4. Abrir el navegador en:
   ```text
   https://lichess.org/oauth
     ?response_type=code
     &client_id=kiban-desktop-rust
     &redirect_uri=http://127.0.0.1:{PORT}/callback
     &scope=board:play%20challenge:read%20challenge:write%20puzzle:read
     &code_challenge_method=S256
     &code_challenge={CODE_CHALLENGE}
     &state={RANDOM_STATE}
   ```
5. Recibir `code` y verificar que `state` coincida exactamente.
6. Intercambiar por el bearer token en `POST https://lichess.org/api/token` con `application/x-www-form-urlencoded`:
   - `grant_type=authorization_code`
   - `code={CODE}`
   - `code_verifier={CODE_VERIFIER}`
   - `redirect_uri=http://127.0.0.1:{PORT}/callback`
   - `client_id=kiban-desktop-rust`
7. Revocar al cerrar sesión con `DELETE https://lichess.org/api/token`.

### Alternativa Sin Navegador (PAT)
El usuario puede crear un Personal Access Token en `https://lichess.org/account/oauth/token/create` con permisos `board:play`, `challenge:read`, `challenge:write` y `puzzle:read`, y pegarlo en el modal de Cuentas de Kiban.

## 3. Endpoints Principales Utilizados por Kiban

| Método | Ruta | Función | Formato |
|---|---|---|---|
| `GET` | `/api/account` | Datos del usuario autenticado | JSON |
| `GET` | `/api/account/playing` | Partidas activas en curso | JSON |
| `GET` | `/api/stream/event` | Stream global de `gameStart`, `gameFinish`, `challenge` | NDJSON |
| `POST` | `/api/board/seek` | Publica búsqueda de rival (la conexión abierta mantiene el seek vivo) | Form + NDJSON |
| `POST` | `/api/challenge/ai` | Inicia partida contra Stockfish del servidor (niveles 1–8) | Form -> JSON |
| `POST` | `/api/challenge/{username}` | Desafío directo a un usuario | Form -> JSON |
| `POST` | `/api/challenge/{id}/accept` | Acepta un desafío entrante | JSON |
| `POST` | `/api/challenge/{id}/decline` | Rechaza un desafío entrante | JSON |
| `GET` | `/api/board/game/stream/{id}` | Stream de una partida (`gameFull`, `gameState`, `chatLine`) | NDJSON |
| `POST` | `/api/board/game/{id}/move/{uci}` | Envía una jugada (`?offeringDraw=true` opcional) | JSON |
| `POST` | `/api/board/game/{id}/chat` | Envía mensaje al chat (`room=player` o `spectator`) | Form -> JSON |
| `POST` | `/api/board/game/{id}/abort` | Aborta la partida (si las reglas lo permiten) | JSON |
| `POST` | `/api/board/game/{id}/resign` | Se rinde | JSON |
| `POST` | `/api/board/game/{id}/draw/{yes\|no}` | Ofrece, acepta o rechaza tablas | JSON |
| `GET` | `/api/tv/feed` | TV en vivo (no requiere autenticación) | NDJSON |
| `GET` | `/api/puzzle/daily` | Problema táctico diario | JSON |

## 4. Streaming NDJSON, Heartbeats y Rate Limiting

- **NDJSON (`application/x-ndjson`)**: cada objeto JSON termina en `\n`. El servidor envía líneas vacías periódicas como *keep-alive*; el parser debe descartarlas sin emitir error.
- **Mapeo en Kiban (`kiban-protocol`)**:
  - `white` -> `PlayerSide::First` (`wtime`, `winc`, `wdraw`).
  - `black` -> `PlayerSide::Second` (`btime`, `binc`, `bdraw`).
  - `initialFen` = `"startpos"` o cadena FEN completa.
  - `moves` = lista separada por espacios en notación UCI (`e2e4 e7e5 g1f3`).
- **Rate Limiting (`HTTP 429`)**: si Lichess devuelve `429 Too Many Requests`, el cliente **debe esperar un minuto completo (60 segundos)** antes de reenviar peticiones a ese servidor.

> Especificación OpenAPI completa de referencia disponible localmente en `docs/references/specs/lichess-openapi/` (clonada desde `forks/lichess-api`).
