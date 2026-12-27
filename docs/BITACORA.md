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

## 2026-12-26 · Claude Code · Claude Opus 5.6 (portada para elegir la app)

Rama: `portada-apps` (pasada a `main`) · Commits: `e76cf98`, `9866b21` y este

- Hecho: la raíz de `manna-iglesia.es` es ahora una portada para elegir entre Manna Church Projection y Manna Play (`sitio/inicio/`). La página de Manna, con sus manuales, medios y capturas, pasó completa a `/projection`, y `/manuales`, `/medios` y `/capturas` redirigen allá. Ya está publicado en el dominio, por SSH.
- Sin cambios en el programa ni en la versión (sigue la 1.73.3): los equipos de las iglesias no reciben aviso de actualización.
- Para el siguiente: ese dominio también aloja `/momento` y `/control`, que son de otro proyecto. El sitio se arma con `scripts/sitio.mjs` y se publica como dice `.claude/rules/nube.md`; nunca reemplazando toda la carpeta ni con el zip del panel, porque se borrarían. Manna Play vive en `play.manna-iglesia.es`, en otro repositorio.

## 2026-12-05 · Claude Code · Claude Opus 5.5 (1.73.3, varias copias en Nueva Vida)

Rama: `fix-una-copia` (pasada a `main`) · Commit: `4027a29` y este

- Hecho: en el equipo de Nueva Vida (por SSH, alias `iglesia-nv`) corrían tres copias de Manna 1.71.1 sobre los mismos datos, abiertas en 7 s (se pulsó el icono varias veces) en los puertos 80, 8001 y 8002: peleaban la proyección («Encender» no hacía nada y luego «sin pantalla»). Se apagaron con «Apagar» por la API. Arreglo: un candado `arrancando.txt` en la carpeta de datos mientras arranca (`server/app.js`), con su prueba en `test/arranque.test.js`, que falla sin el candado. Publicada la 1.73.3 y desplegada en `pruebas`, `admin` y `nv`.
- Para el siguiente: el equipo de `nv` se actualiza al abrir Manna. Tiene tres pantallas (la del portátil, una BenQ de 27" y una LG) y el dueño usa ahí otra app, «Himnario»: no cerrarla ni hacer sonar nada. Manna rust debe impedir lo mismo (una sola copia por carpeta de datos).

## 2026-11-28 · Orca · Claude Opus 5.5 (fase 53)

Rama: `fase-53` (con `fase-53-web` juntada) · Commits: de `2808812` al de los documentos

- Hecho: la fase 53 (rendimiento) entera, sin publicar. 53.1 servidor: Orchestrator (Neon) los puntos 1 a 5, Sonnet · high del 6 al 11. 53.2 interfaz: Sonnet · high. Medida antes y después en `data/auditoria-2026-11-05/rendimiento-53/` (solo en el Mac de desarrollo).
- A medias: nada de la fase; S71 en PLAN, sección 11, junta lo que quedó fuera.
- Publicada: la 1.73.2 en `main` y en GitHub, con sus instaladores (el dueño lo pidió para `pruebas`). La prueba de las flechas fallaba en Windows también con la 1.73.1: se corrigió la prueba (c39089d).
- Desplegada: la 1.73.2 en `pruebas` y `admin` (2026-11-28, por el conector `hostinger`, que tiene la cuenta de Manna; el Hostinger Connector de claude.ai es el de Yariguíes). Para la carpeta de Manna quedó además `hostinger-manna` (local), pendiente de iniciar sesión con `/mcp`.
- Para el siguiente: `nv` y `central`, solo cuando el dueño apruebe la 1.73.2 en `pruebas`, y nunca un sábado por la mañana. Antigravity, solo por el buzón (regla del dueño): nada de `agy -p`.

## 2026-11-28 · Orca · Claude Opus 5.5

Rama: `fase-52-5` · Commits: el de esta bitácora

- Hecho: sesión conectada a la carpeta y a GitHub (`gh` con la cuenta del dueño). Creada esta bitácora y enlazada desde `AGENTS.md` y `CLAUDE.md`.
- Encontrado al entrar: `docs/PLAN.md` con las S65 a S70 (auditoría de UX del 2026-11-20) sin commit, de una sesión anterior; se dejó sin tocar. La worktree `claude/nostalgic-lehmann-ae6fd9` va más adelante (1.73.1 en GitHub, `pruebas`, `admin` y central) que `docs/ESTADO.md` de esta rama.
- Para el siguiente: decidir si se guardan las S65 a S70 y traer a esta rama el estado de la 1.73.1.
