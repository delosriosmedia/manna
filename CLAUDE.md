# Manna - Church projection app

Segundo cerebro: ~/Documents/Deep/dlrBRAIN/10 Proyectos/Manna.md

Aplicación web para proyectar en la iglesia. Un equipo principal (con el proyector como segunda pantalla) hace de servidor; celulares y PC de la red local entran por el navegador y eligen una función (rol).

Repositorio: https://github.com/delosriosmedia/manna

Diseño web: dueño del estilo = minimalist-ui · etapa = mejora de la bienvenida

## Antes de empezar a trabajar

1. De `docs/ESTADO.md` (150 KB) lee solo «Próximos pasos» y «Decisiones pendientes del dueño»; lo demás, cuando la tarea lo toque. El trabajo en curso sigue `docs/PLAN.md` (330 KB), fase a fase: lee solo la fase en curso y su seguimiento.
2. Las reglas detalladas están en `.claude/rules/` (arquitectura, servidor, web, biblias, pruebas, documentación y la nube).
3. Antes de tocar cualquier pantalla, lee `DESIGN.md`: el sistema de diseño de la interfaz.
4. Lee las últimas entradas de `docs/BITACORA.md` y, al terminar la sesión, añade la tuya (herramienta, modelo, rama, commits, qué quedó).

## Comandos

- Iniciar en desarrollo: `node server/index.js` (mensajes en la terminal; Ctrl+C para apagar)
- Como lo abre el usuario: icono **Manna**, creado por el instalador de un solo archivo de cada versión de GitHub (`Instalar-Manna-Windows.exe` e `Instalar-Manna-Mac.pkg`, fase 30), que baja Node.js y Manna a una carpeta propia; se actualiza desde Manna, que abre `Instalar Manna en Windows.bat` / `Instalar Manna en Mac.command` de la carpeta del programa (ver README, «Instalación»). Los instaladores los compila y prueba GitHub (`.github/workflows/instaladores.yml`) al publicar una versión; el `.pkg` se arma también aquí con `node scripts/instalador-mac.mjs`. Arranca con `--segundo-plano` (sin ventana, registro en `data/manna.log`) y se apaga con el botón "Apagar" del control
- Pruebas: `npm test` (incluye la revisión del código sin ejecutarlo: imports que no existen, nombres que tapan algo importado y órdenes que el servidor no tiene)
- Servidor de prueba sin abrir navegador ni tocar los datos reales:
  `MANNA_NAME=manna-prueba MANNA_NO_OPEN=1 MANNA_SIN_VENTANA=1 MANNA_DATA="$TMPDIR/manna-prueba" MANNA_HIMNARIO="$TMPDIR/manna-prueba/himnario" PORT=8123 node server/index.js`
  (`MANNA_SIN_VENTANA=1` es obligatorio en pruebas: sin él, si hay un proyector conectado, la prueba se proyecta y suena en él)
- Pruebas de extremo a extremo en un Chrome real: `node scripts/probar-chrome.mjs` (tres grupos a la vez, unos 4 min; con un nombre, solo ese grupo: `control`, `biblioteca` o `red`; `rapido` se salta los pasos 2 a 4). Usa los puertos 8123, 8125, 8131 y 8133: cierra antes la demostración **y su pestaña** (también la del navegador integrado; ver `.claude/rules/pruebas.md`)
- Auditoría de adaptación a pantallas (celular, tableta, escritorio): `node scripts/auditar-responsive.mjs` (unos 7 min; con palabras, solo esas pantallas y tamaños: `… biblia 360x640 844x390 1280x720`; con `grande`, con la interfaz al tamaño máximo de Ajustes)
- Los guiones de pruebas en Chrome (`scripts/lib/chrome.mjs`, usan el `WebSocket` integrado) necesitan **Node.js 22 o superior**.
- La nube: `node scripts/subir-r2.mjs` sube a R2 el himnario y las biblias que falten (claves en `~/.manna-r2`); `node scripts/desplegar.mjs probar` arma el paquete del hosting y lo prueba como lo abrirá. Cómo se despliega: `.claude/rules/nube.md`
- La bienvenida y los manuales de `manna-iglesia.es`: `node scripts/sitio.mjs` (toma las capturas con la auditoría, unos 3 min; con `sin-capturas`, para cambios de texto) arma `data/sitio/` y su `.zip`; para verlo aquí, `manna-sitio` de `.claude/launch.json`; cómo se publica: `.claude/rules/nube.md`
- Manna rust (rama `app`): `npm run contrato` (el contrato contra Manna web 1.73.2, o contra Manna rust con `MANNA_CONTRATO=<ejecutable>`), `node scripts/banco-red.mjs [casos] [--juez]` (la tanda corta del banco de red; con `--juez` sale con 1 si no cumple una meta exigida, y así corre en GitHub contra Manna rust), `node scripts/banco-red-larga.mjs [enrutador,culto] [--juez]` (la tanda larga: al cerrar una fase, la acelerada de 15 min con `BANCO_ACELERADO=1`; la de 2 horas corre cada lunes en GitHub, `banco-semanal.yml` de `main`) y `node scripts/banco-fidelidad.mjs [--comparar]`; ver la fase E2 de `docs/plan-escritorio-rust.md`. El código, en `rust/`: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo deny check` (licencias, avisos de seguridad y origen de las dependencias, con `rust/deny.toml`; se instala con `cargo install cargo-deny --locked`) y `cargo build -p manna-servidor` (el ejecutable que usa el contrato, `rust/target/debug/manna`); la app con su ventana, `cargo run -p manna-app` (`-- --en-ventana`, sin pantalla completa ni tomar el foco); **publicar la versión de pruebas**: `scripts/publicar-rust.sh` (desde `app`, limpia: compila Mac y Windows con cargo-xwin, comprueba, sube a `manna-rust-pruebas`, hace push y corre el resto) y `scripts/probar-windows.sh` (las pruebas de Rust y el contrato en el PC de Leidy, sin tocar sus cosas); GitHub ya no compila Rust al subir a `app`, solo a pedido (`contrato.yml` con `workflow_dispatch`)
- Cuántas pruebas correr y cuándo (en cada edición, al terminar un cambio, al cerrar una parte): `.claude/rules/pruebas.md`
- Demostración con un orden del culto de ejemplo y datos temporales: `node scripts/demo.mjs` (puerto 8123). Con ella, `/vista-previa` muestra la app en el marco de un celular o una tableta. En modo nube (Preparar el culto y Administrar la iglesia, con la clave de alta `clave-de-prueba`): `MANNA_NUBE=1 MANNA_CLAVE_ALTA=clave-de-prueba PORT=8141 node scripts/demo.mjs`; el superadministrador, en `manna-super` de `.claude/launch.json` (puerto 8143, la misma clave de alta y `MANNA_CLAVE_SUPER=clave-super-de-prueba`, también en `manna-nube`)

## Stack

- Servidor: Node.js 18+, módulos ES, **sin dependencias** (no hay `npm install`). Descargar de YouTube necesita Node.js 22 o superior (el que mueve a Manna o, si es más viejo, el propio «Node.js para YouTube»; `server/modules/media/youtube.js`), igual que los guiones de pruebas en Chrome (`scripts/lib/chrome.mjs`).
- Programas externos del equipo principal: Chrome o Edge, ffmpeg, yt-dlp, Node.js para YouTube (solo si el del equipo es anterior al 22), cloudflared, DeckCraft y PowerPoint. Se detectan, se instalan y se ejecutan solo a través de `server/core/tools.js` (PowerPoint se gobierna desde `server/modules/slides/powerpoint.js`). Al abrirse, Manna revisa que estén (`/requisitos`).
- Web: HTML, CSS y JavaScript puro con módulos ES. **Sin framework ni paso de compilación.** Tipografía (Geist para la interfaz y Geist Mono para cifras), iconos (Phosphor) y pdf.js incluidos en `web/vendor/`.
- Tiempo real: Server-Sent Events (`GET /api/events`). Órdenes: `POST /api/action`.
- Red: puerto 80 (8000 si está ocupado) y nombre `manna.local` anunciado por mDNS, hecho a mano en `server/modules/system/mdns.js`. Cada puerto atiende `http` y `https` a la vez (certificado propio, hecho a mano en `server/core/cert.js`); con el 80 se abren además el 8000 y el 443.
- Datos locales en `data/` (JSON, medios subidos, programas instalados por Manna y temporales); instalado, donde diga `carpetas.json`, junto al programa. Lo que pone cada iglesia, en `Contenido/`: `Biblias/`, `Himnario/videos/`, `Himnario/letras/`, `Himnario/diapositivas/` y `Medios/` (ver `Contenido/LEEME.txt`).

## Límites fijados por el dueño del proyecto

- El culto siempre funciona en la **red local** de la iglesia, sin depender de internet. Desde el 2026-12-02 (decisión 81), Manna pasa a ser una **app nativa para Windows y Mac** (Rust y Tauri 2; plan en `docs/plan-escritorio-rust.md`) y la nube queda congelada en la 1.73.2. **La primera versión de la app es solo local** (decisión 82, 2026-12-03): sin nube, túnel ni sincronización, que se retoman después. Desde el 2026-10-25 (decisión 55) se permite además **Manna Iglesia en la nube** (fases 35 a 39 de `docs/PLAN.md`): un subdominio por iglesia para preparar desde casa, sincronizado con su equipo oficial; el himnario y las biblias en Cloudflare R2; copias en Google Drive; la nube en el hosting de Hostinger del dueño. Otras excepciones aprobadas: las **páginas web** que se agregan por su dirección (Canva, Kahoot…) necesitan internet durante el culto (decisión 30); la **conexión por internet** con un túnel de Cloudflare, que se enciende en Ajustes y, desde fuera, lo pide todo con PIN (decisión 31); las **letras que le faltan a una presentación**, que Manna baja de repositorios de letras libres (Google Fonts, Fontsource y Font Squirrel) solo al convertirla o con «Instalar las que faltan» en Medios (pedidos del dueño, 2026-10-29 y 2026-11-14; de otros sitios, nunca); y el **aviso de versión nueva**: cada hora (y con «Buscar versión nueva» en Ajustes) el equipo principal pregunta a GitHub qué versión hay y, si es más nueva, lo avisa y ofrece abrir el instalador (decisión 45). Sin internet no avisa de nada.
- **Desde el 2026-12-02 (decisión 81), la app nativa puede usar dependencias, frameworks y compilación**, según `docs/plan-escritorio-rust.md`. La nube queda congelada en la 1.73.2. El servidor de Node del equipo sigue creciendo dentro de la app hasta que pase a Rust (fase E10), y en él sigue lo de antes: no añadir dependencias externas, frameworks ni compilación sin aprobación explícita. Aprobados el 2026-10-04: **ffmpeg y yt-dlp** como programas del equipo principal, **PowerPoint** para las presentaciones si está instalado, y **pdf.js** dentro de `web/vendor/`; aprobado el 2026-10-14: **cloudflared**, para la conexión por internet; aprobado el 2026-10-16: **Node.js** oficial (de nodejs.org) como programa propio, solo para que yt-dlp descargue de YouTube cuando el del equipo es anterior al 22; ampliado el 2026-10-18 (decisión 48): **Node.js oficial incluido** por el instalador para mover Manna. Aprobado el 2026-10-25 (decisión 51, tras medirlo con 9 presentaciones reales): **DeckCraft** (de su página de GitHub, versión fija) como programa del equipo principal, para convertir las presentaciones de PowerPoint sin PowerPoint. Aprobado el 2026-10-25 (decisión 55): el **hosting de Hostinger** para la nube, **Cloudflare R2** para el himnario y las biblias y **Google Drive** para copias de seguridad, por sus API y sin librerías. Aprobado el 2026-10-18: **compilar el instalador de Windows** (`Instalar-Manna-Windows.exe`) con el compilador de C# de Windows en GitHub Actions, y armar el `.pkg` de Mac con `pkgbuild`/`productbuild`. Nada más.
- La revisión inicial del equipo comprueba que está todo lo necesario y avisa de qué módulos funcionarán y cuáles no, pero **nunca bloquea**: Manna se abre igual, y cada módulo avisa al abrirlo de lo que le falta y ofrece instalarlo. Abrir Manna debe seguir siendo fácil para alguien sin conocimientos técnicos.
- En la nube de Manna Iglesia (R2) sí pueden estar las biblias y el himnario, solo para iglesias con ingreso y con la nota «uso y estudio personal, investigación y pruebas; no comercial» (decisión 55). Excepción desde el 2026-11-01, con permiso del titular según confirmó el dueño: los videos del himnario se ven sin ingreso en la portada, y RVR60, NTV y PDT se consultan allí por citas con tope, para uso educativo e investigativo (`.claude/rules/nube.md`). Las biblias con derechos de autor **nunca** se suben al repositorio (solo la Reina-Valera 1909). Tampoco los himnos en video, los medios de cada iglesia ni las letras de los himnos. Todo eso vive en `Contenido/`, que no se publica: las letras se usan (las iglesias tienen la licencia y el dueño las entregó), pero solo en local. Las pruebas y la documentación no llevan letras reales: se usan textos inventados.
- La búsqueda de texto en la Biblia se hace **solo en la Reina-Valera 1960**, no en todas las versiones.
- El volumen que maneja Manna es el suyo (un volumen general para todo lo que suene). No se toca el del equipo.
- Sin modelos de lenguaje: la búsqueda se resuelve con índices propios. Única excepción (decisión 92), porque es local: la escucha en vivo de Manna rust pasa la voz a texto en el propio equipo con Parakeet TDT 0.6B v3, que solo transcribe; la cita la arma código propio, y para esta función no se usan servicios de voz en la nube (`docs/escucha-en-vivo.md`).
- Interfaz, mensajes, comentarios y documentación en **español**.
- **Nombres** (decisión 83): «Manna web» es la de hoy (Node y navegador, la 1.73.2) y «Manna rust», la app nativa; «Manna», a secas, solo el proyecto en general. Nunca «la app nueva» ni «la actual».
- El equipo principal de la iglesia es **Windows**. Lo que afecte al arranque o al sistema debe funcionar ahí, aunque el desarrollo se haga en Mac.
- El equipo principal no necesita nada instalado antes: el instalador trae Node.js, y el resto lo revisa e instala Manna. Manna se empaqueta como app nativa con Tauri 2, no con Electron (decisión 81).
- La ventana de proyección del equipo principal solo se abre en una **segunda pantalla**; si no hay, se avisa y no se abre.
- Todo rol que no sea "proyección" exige PIN desde dispositivos remotos.
- El proyecto va a crecer con muchos módulos: todo lo nuevo entra como módulo, sin acoplarse a los existentes.
- Todo lo que un módulo produce se puede añadir al **Orden del culto** (antes "guion"), que es donde confluyen todos.
- Los celulares se usan en vertical; las tabletas, también en horizontal. Toda pantalla debe funcionar así. Un celular o una tableta nunca ve la versión de computador (decisión 71, se construye en las fases 42 a 48 de `docs/PLAN.md`). Toda pantalla en móviles sigue las reglas de `DESIGN.md`, sección 12 ter (decisión 72).

## Forma de trabajar

- Se trabaja en ODD (`docs/odd.md`): antes de cada avance, la línea **Ruta ODD:** tamaño · riesgo · dónde se hace · cómo se revierte · siguiente paso.
- Cambios grandes: primero un plan y esperar aprobación; luego implementar.
- Probar de verdad antes de dar algo por hecho (`.claude/rules/pruebas.md`) y decir con claridad lo que no se pudo probar.
- **Las pruebas largas tienen tiempo máximo y se vigilan** (regla del dueño, 2026-10-18): `probar-chrome.mjs` se corta solo a los 8 min y `auditar-responsive.mjs` a los 12, diciendo por dónde iba. Quien las lanza revisa antes lo que les pide y mira su salida cuando deberían haber terminado, sin esperar a que el dueño pregunte (`.claude/rules/pruebas.md`).
- El trabajo de la versión 2 sigue `docs/PLAN.md`: al cerrar cada fase se actualizan su seguimiento (sección 9), los cambios hechos al plan (sección 10) y los cambios sugeridos (sección 11), y se publica.
- **Informe al dueño al cerrar cada fase**: resultados de la fase; **el plan de nuevo, con las fases superadas marcadas y las observaciones**; la fase que sigue; y **un apartado con los cambios que se le sugieren al plan**.
- Publicar con la skill `/publicar`, que se detiene a mostrar el resumen antes del push. Excepción aprobada por el dueño el 2026-10-04: **al cerrar una fase del plan se publica sin esperar**, y el resumen se le entrega después.
- **Al terminar cualquier cambio, actualizar la documentación** según `.claude/rules/documentacion.md`. El proyecto debe poder retomarlo otra persona u otro asistente solo con lo que está en el repositorio.

## Skills del proyecto

- `/nuevo-modulo` — crea un módulo completo (servidor, web, permisos, pruebas, documentación).
- `/probar` — levanta un servidor de prueba y verifica en el navegador.
- `/publicar` — pruebas, documentación, versión, commit y push (con confirmación).
- `/nueva-iglesia` — pone en marcha una iglesia nueva: su nube, su túnel `servidor-<iglesia>` y su equipo principal instalado desde la portada.
