# La ventana principal nueva de Manna rust (diseño de la fusión)
Rama `ui-ventana` · carpeta `.claude/worktrees/ui-ventana` · riesgo medio (cambia toda la ventana principal; los datos y el servidor no se tocan)

## Specs
S1. «Implementa esta versión ya en manna rust para probarla en un entorno real. Y sobre esa haré ajustes.» (Ángel, 2026-12-06). La versión es el prototipo `prototipos/ui-rust/fusion.html` de la rama `ui-prototipos` (commit 56b5818), tras la auditoría completa de la ronda 3.
S2. Lo decidido por Ángel en el diseño (ver `prototipos/ui-rust/FUSION.md` y `AUDITORIA-R3.md` de esa rama):
- tres pestañas principales, Control · Explorador · Navegador, cada una a ventana entera;
- el orden del culto vive solo en su módulo, como línea de tiempo;
- la zona de mandos muestra los mandos de lo que está al aire, más Volver, Negro, Solo fondo, volumen y capas fijos;
- los atajos son un módulo;
- el Navegador va en 16:9;
- la paleta va al estilo de Apple, en claro y oscuro, con el rojo solo para «al aire»;
- «Cerrar todas las sesiones» va siempre a la vista (decisión 98).

## Tasks
- [x] T0. Red de seguridad: una prueba de que `/ventana` abre sin errores y de que `/control` y los celulares siguen igual. Criterio: la prueba falla antes de la parte 1 y pasa después.
- [x] T1. Armazón: `web/ventana.html` y `web/ventana/`, con el riel, las pestañas, los temas y lo que está al aire dibujado con el código de la proyección. Criterio: con un Manna rust real, lo que está al aire se ve igual que en `/proyeccion`.
- [x] T2. Zona de mandos con las órdenes reales (`projection.*`, capas, volumen y Volver). Criterio: las pruebas de uso pasan contra Manna rust real.
- [ ] T3. Módulos: Orden, Biblia y Buscar (encargo 1, **hechos**); Himnario, Medios con presentaciones, Textos, Sitios y Ajustes (encargo 2). Criterio: cada uno con datos reales.
- [ ] T4. Navegador con E7 (`prototipos/ui-rust/NAVEGADOR-API.md`). Criterio: pestañas reales, el hueco 16:9 y «Cerrar todas las sesiones».
- [ ] T5. Atajos guardados de verdad, y el Explorador «llega con E8». Criterio: los atajos sobreviven a reiniciar.
- [ ] T6. La app abre `/ventana` en la ventana principal, con «Interfaz anterior» (`/control`) en Ajustes (**hecho en el encargo 1**). Probado en el Mac y en el PC de Leidy (**falta**). Criterio: un culto de prueba completo en la app.

## Log
L1 (2026-12-06): plan aprobado por Ángel, en dos encargos con Opus · xhigh: el 1 son T0, T1, T2 y T3 (Orden, Biblia y Buscar) más el cambio de la app; el 2, el resto. Se deshace volviendo la redirección de la ventana principal a `/control`.
L2 (2026-12-06): encargo 1 hecho por Opus de Claude Code (subagente experto) en la rama `ui-ventana`: T0 (`scripts/probar-ventana.mjs`, falló en /ventana antes de T1), T1, T2, T3 con Orden, Biblia y Buscar, y el cambio de la app (`/arranque` lleva a `/ventana`; «Interfaz anterior» en Ajustes). La prueba pasa contra Manna rust real (52 comprobaciones, unos 20 s); capturas a 1024×700, 1366×768 y 1920×1080, en claro y oscuro, en `capturas-ui-ventana/` (fuera de git). Decisiones: el estado «sin proyección» sale cuando no hay ninguna pantalla `proyeccion` conectada (`conexiones.porRol`); «dispositivos» en vez de «celulares» (el servidor no distingue un celular de un computador); los mandos propios de cada tipo son los de siempre (`createLiveControls`), con el diseño nuevo: los del pasaje son menús (versión, comparar, otro versículo), no los segmentos del prototipo; sin tira de cuadros del video. Sin probar: la app de verdad (barra de título del Mac, pantalla completa), Windows, el Himnario, los videos y las presentaciones al aire (el arnés no tiene himnario, medios ni ffmpeg). Sigue: el encargo 2.
