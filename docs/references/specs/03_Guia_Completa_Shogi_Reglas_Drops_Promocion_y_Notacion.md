# Guía Completa de Shogi (将棋): Reglas, Drops, Promoción y Notación

## 1. El Tablero y la Orientación

El Shogi se juega en un tablero de **9 × 9 casillas** (81 escaques), normalmente de madera Kaya (`榧`).

- Las **columnas (files)** se numeran de **9 (izquierda)** a **1 (derecha)** desde la vista de **Sente (`先手`)**.
- Las **filas (ranks)** se etiquetan de **`a` / `一` (arriba, campo de Gote)** a **`i` / `九` (abajo, campo de Sente)**.
- Todas las piezas son pentagonales del mismo color; la **dirección de la punta** indica de quién son.
- Los 4 puntos estelares (*hoshi*, `星`) delimitan las **3 filas de la zona de promoción** de cada bando.
- El **Komadai (`駒台`)** es el soporte lateral donde descansan las piezas capturadas listas para ser reintroducidas (*drops*).

## 2. Tabla Completa de Piezas y Promociones

| Pieza | Kanji 2c | Kanji 1c | CSA | USI | Movimiento Base | Promoción | Mov. Promovido |
|---|---|---|---|---|---|---|---|
| Rey (Sente / Gote) | 王將 / 玉將 | 王 / 玉 | `OU` / `GY` | `K` / `k` | 1 casilla en 8 direcciones | *(no promueve)* | — |
| Torre (`Hisha`) | 飛車 | 飛 | `HI` | `R` / `r` | Ortogonal ilimitado | Dragón (`龍王`, `RY`, `+R`) | Torre + 1 diagonal |
| Alfil (`Kakugyo`) | 角行 | 角 | `KA` | `B` / `b` | Diagonal ilimitado | Caballo (`龍馬`, `UM`, `+B`) | Alfil + 1 ortogonal |
| General de Oro (`Kinsho`) | 金將 | 金 | `KI` | `G` / `g` | 1 ortogonal + 1 diag. adelante | *(no promueve)* | — |
| General de Plata (`Ginsho`) | 銀將 | 銀 | `GI` | `S` / `s` | 1 adelante + 4 diagonales | Oro (`成銀`, `NG`, `+S`) | Como General de Oro |
| Caballo (`Keima`) | 桂馬 | 桂 | `KE` | `N` / `n` | Salto: 2 adelante + 1 lateral | Oro (`成桂`, `NK`, `+N`) | Como General de Oro |
| Lanza (`Kyosha`) | 香車 | 香 | `KY` | `L` / `l` | Recto adelante ilimitado | Oro (`成香`, `NY`, `+L`) | Como General de Oro |
| Peón (`Fuhyo`) | 歩兵 | 歩 | `FU` | `P` / `p` | 1 adelante (captura igual) | Tokin (`と金`, `TO`, `+P`) | Como General de Oro |

## 3. Reglas de Promoción (`成`, *Naru*)

La **zona de promoción** corresponde a las **3 filas más lejanas** (`a–c` para Sente, `g–i` para Gote).

1. **Promoción Opcional**: cuando una pieza promovible mueve *entrando*, *dentro* o *saliendo* de la zona de promoción, el jugador puede elegir promover (`+` en USI) o mantenerla sin promover.
2. **Promoción Obligatoria**: si un **Peón** o **Lanza** llega a la última fila (`a` para Sente, `i` para Gote), o un **Caballo** llega a las dos últimas filas (`a–b` para Sente, `h–i` para Gote), **debe promover obligatoriamente** porque no tendría jugadas legales futuras.
3. **Captura**: si se captura una pieza promovida, vuelve a su estado **sin promover** en el *komadai* del capturador.

## 4. Regla de Drops (`打ち`, *Uchi*) y Restricciones Legales

En tu turno podés tomar cualquier pieza de tu *komadai* y colocarla en cualquier casilla vacía (**siempre sin promover**), respetando tres prohibiciones estrictas:

1. **Nifu (`二歩`, Dos Peones)**: prohibido soltar un peón en una columna que ya contenga otro peón **sin promover** propio. (Sí es legal si el peón existente está promovido a *Tokin* `+P`.)
2. **Uchifuzume (`打ち歩詰め`, Jaque Mate por Drop de Peón)**: prohibido dar jaque mate inmediato soltando un peón desde la mano. Dar jaque normal o mate con un peón que *ya estaba en el tablero* sí es legal.
3. **Casilla Muerta (`行き所のない駒`)**: prohibido soltar un peón/lanza en la última fila o un caballo en las dos últimas filas.

## 5. Final de Partida y Control de Tiempo Byoyomi

- **Tsumi (`詰み`)**: jaque mate al Rey rival.
- **Sennichite (`千日手`)**: repetición de la misma posición (incluyendo manos y turno) 4 veces. (Si es jaque perpetuo, pierde quien da jaque.)
- **Jishogi (`持将棋`) / Impasse**: cuando ambos reyes entran en campo rival con regla de conteo de puntos (24 puntos mínimos / regla de declaración).
- **Byoyomi (`秒読み`)**: cuando el reloj principal llega a `00:00`, cada jugador dispone de un período fijo (ej. 30s o 60s) **por jugada**. Si juega antes de agotar el período, el contador vuelve a reiniciarse para la siguiente jugada.

## 6. Convenciones de Kiban

Kiban permite alternar en caliente entre los tres sets SVG oficiales extraídos de Lishogi:
- **2-Kanji tradicional** (`ryoko`/`2kanji`)
- **1-Kanji simplificado** (`1kanji`)
- **Internacional / Occidental** (`international`)

Además ofrece una **guía opcional de vectores de movimiento** sobre la pieza seleccionada y verificación mecánica de *Nifu*, *Uchifuzume* y promoción vía `shogi_legality_lite`.
