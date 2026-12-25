---
name: shogi-usi-sfen
description: Shogi rules reference for kiban-shogi and kiban-render — SFEN, USI move syntax, CSA piece codes (0FU..1RY), Nifu, Uchifuzume, mandatory vs optional promotion, and Byoyomi.
---

# Shogi, USI & SFEN Skill

## Coordinate System
- Files: `9` (leftmost from Sente view) down to `1` (rightmost).
- Ranks: `a` (top, Gote back rank) down to `i` (bottom, Sente back rank); Japanese labels `一`..`九`.
- Standard starting SFEN: `lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1`.

## USI Move Notation
- Board move: `<from_file><from_rank><to_file><to_rank>[+]` (e.g., `7g7f`, `8h2b+`).
- Drop move: `<UPPER_PIECE>*<to_file><to_rank>` (e.g., `P*5e`, `S*3c`). Piece letter is always uppercase in USI drops.

## CSA Piece File Codes (`assets/shogi/pieces/*/`)
- Orientation prefix: `0` = Sente (pointing up), `1` = Gote (pointing down).
- Unpromoted: `FU` (Pawn), `KY` (Lance), `KE` (Knight), `GI` (Silver), `KI` (Gold), `KA` (Bishop), `HI` (Rook), `OU`/`GY` (King).
- Promoted: `TO` (`+P`), `NY` (`+L`), `NK` (`+N`), `NG` (`+S`), `UM` (`+B`), `RY` (`+R`).

## Critical Rules Checked by `kiban-shogi`
- **Nifu**: Cannot drop an unpromoted Pawn on a file containing your own unpromoted Pawn (`TO` is allowed).
- **Uchifuzume**: Cannot deliver immediate checkmate by dropping a Pawn.
- **Dead Ranks**: Cannot drop or leave unpromoted `P`/`L` on the furthest rank, or `N` on the furthest 2 ranks.
- **Promotion Zone**: Furthest 3 ranks (`a-c` for Sente, `g-i` for Gote). Moving into, within, or out of the zone grants optional promotion unless mandatory.
- **Byoyomi**: Once main time reaches `0`, each move gets `byoyomi_ms` seconds; completing the move within the limit resets the byoyomi countdown.
