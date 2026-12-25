# Harness Engineering 2026 y Arquitectura IA en Kiban (`棋盤`)

## 1. Filosofía: `Model + Harness = Agent`

En desarrollo *Agent-First* (2026), los errores recurrentes de los agentes de IA no se corrigen repitiendo instrucciones largas en cada prompt, sino **construyendo infraestructura mecánica alrededor del modelo**:

1. **Guías (Feedforward)**: documentos breves y enlazados que orientan al agente antes de editar código.
2. **Sensores (Feedback)**: scripts deterministas, compiladores, linters arquitectónicos y renderizadores headless que devuelven errores accionables.
3. **Memoria Externa**: artefactos de estado versionados en el repo para que distintas sesiones y distintos agentes (Antigravity CLI, OpenCode, Codex, Claude Code) retomen el trabajo sin alucinar.

## 2. Anatomía del Harness en Kiban

| Artefacto | Rol | Presupuesto / Invariante |
|---|---|---|
| `AGENTS.md` | Mapa universal de entrada | `< 150` líneas; sin relleno |
| `CLAUDE.md` | Alias fino (`@AGENTS.md`) | Compatible con Claude Code |
| `ARCHITECTURE.md` | Contrato estricto del DAG de 9 crates | Verificado por `cargo xtask check-arch` |
| `PROGRESS.md` | Registro de continuidad entre sesiones | Actualizado al cerrar cada sesión |
| `feature_list.json` | Estado granular de funcionalidades (`F01..F13`) | Fuente de verdad de avance |
| `docs/adr/ADR-001..004.md` | Decisiones arquitectónicas inmutables | Contexto, decisión y consecuencias |
| `docs/exec-plans/active/` | Planes ejecutables autocontenidos | Checklists verificables |
| `skills/*/SKILL.md` | Conocimiento modular bajo demanda | Carga progresiva para ahorrar tokens |
| `xtask` (`cargo xtask verify`) | Sensor mecánico unificado | `fmt`, `clippy -D warnings`, `check-arch`, `test`, `snapshot` |

## 3. Reglas Estrictas de Seguridad de Entorno

- **Protección de Hyprland y `wayvnc` (Monitor 3)**: el entorno gráfico del usuario ejecuta `wayvnc` en un monitor headless. Por diseño (`ADR-004`), **ningún test automatizado abre ventanas reales**. `kiban-render::headless` genera PNGs 100% en CPU mediante `resvg::tiny_skia::Pixmap`.
- **Aislamiento de Forks**: los 11 repositorios clonados en `forks/` están gitignoreados en `kiban` y poseen sus propios `.git` apuntando a `JJP-portfolio`.
- **QA Interactivo**: cuando un agente necesite hacer clic real en la ventana de Kiban, debe hacerlo dentro del escritorio oculto de `agent-workspace-linux` usando `docs/harness/agent-workspace-qa.json`.

## 4. Ciclo Operativo Recomendado para Futuras Mejoras

1. Ejecutar `./scripts/init.sh` y leer `AGENTS.md` + `PROGRESS.md`.
2. Cargar únicamente el `skill` del área a tocar (`lichess-lishogi-protocol`, `shogi-usi-sfen` o `kiban-gui-harness`).
3. Editar código respetando el DAG de `ARCHITECTURE.md`.
4. Ejecutar `cargo xtask verify` hasta obtener `exit 0` (`0 warnings`, `100% tests pass`, 4 snapshots PNG válidos).
5. Revisar los PNG generados en `target/harness-snapshots/` si hubo cambios visuales.
6. Actualizar `PROGRESS.md`, `feature_list.json` y realizar commits atómicos.
