# Bitácora de sesiones

Qué hizo cada sesión de asistente (Orca, Claude Code, Gemini u otro) en esta carpeta y en `delosriosmedia/manna`, para que el siguiente modelo sepa de dónde viene el trabajo. Lo vigente sigue en `docs/ESTADO.md` y el plan en `docs/PLAN.md`: aquí solo va el rastro.

## Cómo anotar

- Una entrada por sesión, la más nueva arriba. Se añade, no se reescribe.
- Fecha absoluta, herramienta y modelo, rama y commits (hash corto).
- Qué se hizo, qué quedó a medias y lo que el siguiente debe saber. Sin claves, correos ni datos de personas: el repositorio es público.
- Lo pendiente de verdad va a `docs/PLAN.md`, sección 11; aquí solo se enlaza.

```markdown
## AAAA-MM-DD · Herramienta · Modelo
Rama: `rama` · Commits: `abc1234`
- Hecho: …
- A medias: …
- Para el siguiente: …
```

## 2026-11-28 · Orca · Claude Opus 5.5 (fase 53)

Rama: `fase-53` (con `fase-53-web` juntada) · Commits: de `2808812` al de los documentos

- Hecho: la fase 53 (rendimiento) entera, sin publicar. 53.1 servidor: Orchestrator (Neon) los puntos 1 a 5, Sonnet · high del 6 al 11. 53.2 interfaz: Sonnet · high. Medida antes y después en `data/auditoria-2026-11-05/rendimiento-53/` (solo en el Mac de desarrollo).
- A medias: nada de la fase; S71 en PLAN, sección 11, junta lo que quedó fuera.
- Publicada: la 1.73.2 en `main` y en GitHub, con sus instaladores (el dueño lo pidió para `pruebas`). La prueba de las flechas fallaba en Windows también con la 1.73.1: se corrigió la prueba (c39089d).
- Para el siguiente: desplegar la 1.73.2 en `pruebas` y `admin` (`.claude/rules/nube.md`, «Desplegar»; el paquete ya probado es `data/despliegue/manna-1.73.2-20261128-1336.zip` del worktree `fase-53`). El conector de Hostinger de claude.ai de esta sesión es el de la cuenta de Yariguíes: hace falta el de la cuenta de Manna (`u887958304`). Después, `nv` ( `nv` solo con su visto bueno y nunca un sábado por la mañana). Falta medir en el PC de Leidy y en un celular de verdad. `agy -p` sin `--mode` puede quedarse sin permiso para correr comandos a mitad del encargo: para lo que necesite pruebas, mejor un agente de Claude Code.

## 2026-11-28 · Orca · Claude Opus 5.5

Rama: `fase-52-5` · Commits: el de esta bitácora

- Hecho: sesión conectada a la carpeta y a GitHub (`gh` con la cuenta del dueño). Creada esta bitácora y enlazada desde `AGENTS.md` y `CLAUDE.md`.
- Encontrado al entrar: `docs/PLAN.md` con las S65 a S70 (auditoría de UX del 2026-11-20) sin commit, de una sesión anterior; se dejó sin tocar. La worktree `claude/nostalgic-lehmann-ae6fd9` va más adelante (1.73.1 en GitHub, `pruebas`, `admin` y central) que `docs/ESTADO.md` de esta rama.
- Para el siguiente: decidir si se guardan las S65 a S70 y traer a esta rama el estado de la 1.73.1.
