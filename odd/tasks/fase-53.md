# Fase 53 · Rendimiento
Rama `fase-53` (la interfaz, en `fase-53-web`, se junta al final) · carpeta `.claude/worktrees/fase-53` · riesgo medio

## Specs
S1. «Fase 53 (rendimiento), y después las fases 54 a 58 de la auditoría integral, que ya están aprobadas. comienza con esto» (2026-11-28)
S2. Hallazgos: los 17 de la fase 53 en `docs/auditoria-integral-hallazgos.md` y las mejoras de una línea de S3 e I2 (solo en el Mac de desarrollo).
S3. Opcionales que eligió el dueño (2026-11-28): entra comprimir la interfaz (S3-6). Quedan fuera y van a `docs/PLAN.md`, sección 11: Medios fuera del estado (N2-5-2), datos sin sangría, la Biblia sin pausa al cargar (S3-3). Se dejan como están, según la verificación: S3-4, S3-9 (se anota en ESTADO), I2-4.

## Tasks
- [ ] T1. Medición de base: el culto simulado de 10 minutos sobre la 1.73.1 (`data/auditoria-2026-11-05/rendimiento-53/antes`). Criterio: `resumen.md` con diseños por minuto, parches por Siguiente y CPU del servidor.
- [ ] T2. 53.1 servidor (Orchestrator Neon): S3-1, S3-2, S3-5, S3-7, S3-8, S5-13, S3-6 y los de una línea (checkCode, `cloud` cada minuto, guardia de `store.set`, poda de `deleted`). Criterio: `npm test` pasa y cada arreglo tiene su commit.
- [ ] T3. 53.2 interfaz (Sonnet · high): I2-2, I2-3 con N2-5-1, E5-08, I2-5 y los de una línea (Himnario, Biblia, panel de estilos, Ajustes, la cola, el texto fijo). Criterio: `npm test`, los grupos de Chrome que toquen y `rapido` de las pantallas tocadas.
- [ ] T4. Medición de después, igual que T1. Criterio: tabla de antes y después.
- [ ] T5. Documentos (CHANGELOG, ESTADO, PLAN 9 a 11, BITACORA) y versión con `/publicar`; primero `pruebas`, `nv` cuando el dueño lo apruebe.

## Log
L1 (2026-11-28): rama `fase-53` desde `main` (1.73.1). Los guiones de medición se copiaron a `data/auditoria-2026-11-05/rendimiento-53/`, apuntando a esta carpeta y con el contenido de la rama (solo la RV1909; la auditoría leía las 14 biblias del Mac), así que se compara antes y después aquí, no con la cifra de la auditoría.
