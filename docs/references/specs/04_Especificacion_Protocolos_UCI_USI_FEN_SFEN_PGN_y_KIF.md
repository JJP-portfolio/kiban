# Especificación de Protocolos: UCI, USI, FEN, SFEN, PGN y KIF

## 1. UCI (Universal Chess Interface)

Protocolo de texto asíncrono por `stdin`/`stdout` entre una GUI (como `kiban-engine`) y motores de ajedrez (`Stockfish`, `Fairy-Stockfish`).

| Dirección | Comando | Descripción |
|---|---|---|
| GUI -> Motor | `uci` | Inicia handshake; motor responde `id name ...`, `option ...` y `uciok`. |
| GUI -> Motor | `isready` | Sincronización antes de buscar; motor responde `readyok`. |
| GUI -> Motor | `ucinewgame` | Limpia contexto para nueva partida. |
| GUI -> Motor | `position [startpos \| fen <FEN>] moves <m1> <m2>...` | Establece posición y secuencia de jugadas UCI (`e2e4`, `e7e8q`). |
| GUI -> Motor | `go wtime <ms> btime <ms> winc <ms> binc <ms>` o `go movetime <ms>` | Comienza el cálculo. |
| Motor -> GUI | `info depth <d> score [cp <c> \| mate <m>] pv <moves...>` | Evaluación en vivo. |
| Motor -> GUI | `bestmove <m> [ponder <p>]` | Mejor jugada encontrada. |
| GUI -> Motor | `stop` / `quit` | Detiene búsqueda o cierra el proceso. |

## 2. USI (Universal Shogi Interface)

Derivado de UCI para Shogi (`YaneuraOu`, `Fairy-Stockfish`, `gpsfish`).

| Dirección | Comando | Descripción |
|---|---|---|
| GUI -> Motor | `usi` | Handshake; motor responde `id name ...`, `option ...` y `usiok`. |
| GUI -> Motor | `isready` | Motor responde `readyok`. |
| GUI -> Motor | `usinewgame` | Señal de nueva partida. |
| GUI -> Motor | `position [startpos \| sfen <SFEN>] moves <m1> <m2>...` | Posición + movimientos USI (`7g7f`, `8h2b+`, drops `P*5e`). |
| GUI -> Motor | `go btime <ms> wtime <ms> byoyomi <ms>` (o `binc`/`winc`) | Atención: en USI **`btime` es Sente (primer jugador)** y **`wtime` es Gote**. |
| Motor -> GUI | `info depth <d> score cp <c> pv <moves...>` | Evaluación (desde perspectiva del bando al turno). |
| Motor -> GUI | `bestmove <usi_move \| resign \| win>` | Jugada, rendición o declaración de victoria por impasse. |

### Formato de Jugada USI
- Movimiento en tablero: `<file_origen><rank_origen><file_destino><rank_destino>[+]` (ej. `7g7f`, `8h2b+`).
- Drop desde mano: `<PIEZA_MAYUSCULA>*<file_destino><rank_destino>` (ej. `P*5e`, `S*3c`).

## 3. FEN (Ajedrez) vs. SFEN (Shogi)

### FEN Inicial (Ajedrez)
```text
rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
```
Campos: tablero (rango 8->1), turno (`w`/`b`), enroques (`KQkq`), casilla al paso, reloj de 50 jugadas, número de jugada.

### SFEN Inicial (Shogi)
```text
lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1
```
Campos:
1. Tablero fila `a` (arriba) a fila `i` (abajo), columnas `9` -> `1`. Mayúsculas = Sente (`P,L,N,S,G,B,R,K`), minúsculas = Gote, `+` = promovida (`+P`, `+R`, etc.).
2. Turno: `b` (Sente) o `w` (Gote).
3. Piezas en mano (*komadai*): conteo opcional + letra (ej. `2P1s`), o `-` si ambas manos están vacías.
4. Número de ply (comenzando en `1`).

## 4. Notación de Archivo: PGN y KIF

### PGN (Portable Game Notation — Ajedrez)
```text
[Event "Kiban Local"]
[Site "Kiban Desktop"]
[White "Jugador 1"]
[Black "Jugador 2"]
[Result "1-0"]

1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0
```

### KIF (Kakinoki Format — Shogi)
```text
# ---- Kiban Desktop KIF ----
先手：Sente
後手：Gote
手数----指手---------消費時間--
   1 ７六歩(77)   ( 0:00/00:00:00)
   2 ３四歩(33)   ( 0:00/00:00:00)
   3 ２二角成(88) ( 0:00/00:00:00)
```
En `kiban-shogi`, la exportación KIF traduce cada movimiento USI (`7g7f`) a coordenadas `file+rank` japonesas y guarda también el SFEN inicial y la lista USI en SQLite para reproducción exacta sin pérdidas.
