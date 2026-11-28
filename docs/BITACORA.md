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

## 2026-11-28 · Orca · Claude Opus 5.5

Rama: `fase-52-5` · Commits: el de esta bitácora

- Hecho: sesión conectada a la carpeta y a GitHub (`gh` con la cuenta del dueño). Creada esta bitácora y enlazada desde `AGENTS.md` y `CLAUDE.md`.
- Encontrado al entrar: `docs/PLAN.md` con las S65 a S70 (auditoría de UX del 2026-11-20) sin commit, de una sesión anterior; se dejó sin tocar. La worktree `claude/nostalgic-lehmann-ae6fd9` va más adelante (1.73.1 en GitHub, `pruebas`, `admin` y central) que `docs/ESTADO.md` de esta rama.
- Para el siguiente: decidir si se guardan las S65 a S70 y traer a esta rama el estado de la 1.73.1.
