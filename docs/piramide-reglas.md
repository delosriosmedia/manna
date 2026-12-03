# Pirámide de reglas de Manna, con Manna rust

Fecha: 2026-12-03 · Rama `plan-rust` · Modo **planear** de la skill `piramide-reglas` · Acompaña a `docs/plan-escritorio-rust.md` (decisiones 81, 82 y 83). **Propuesta:** no crea ninguna configuración ni cambia `CLAUDE.md`.

**Los nombres** (decisión 83): **Manna web** es la de hoy, con Node y navegador, en la 1.73.2. **Manna rust** es la app nativa. **Manna**, a secas, es el proyecto.

## La idea

Cada regla vive en uno de cinco pisos. Cuanto más abajo, menos depende de que alguien la lea y la recuerde.

| Piso | Qué es | En Manna rust |
| --- | --- | --- |
| 1 · Diseño | El error no se puede escribir | Tipos de Rust, un paquete por módulo, una sola puerta para cada cosa delicada |
| 2 · Análisis sin ejecutar y pruebas | Falla al guardar o antes de fusionar | Compilador, clippy con listas de llamadas prohibidas, `cargo-deny`, la revisión del código de `web/`, el contrato, el banco de red, el banco de fidelidad, integración continua en Windows y Mac, hooks de Claude Code |
| 3 · Al correr | Falla antes de dañar algo | Validación en los bordes, negativas del propio programa |
| 4 · Texto | Depende de que el asistente lo lea | `CLAUDE.md`, `.claude/rules/` |
| 5 · Revisión del dueño | Decisión, gusto o un paso sin vuelta atrás | Aprobaciones y evidencia |

**Cómo se cuenta:** cada regla se cuenta una vez, en su piso más bajo. «2 · 3» quiere decir que vive en el 2 y también en el 3. «Nueva» es la que llega con Manna rust (decisiones 81 a 83). «Después» es una regla de la nube: no se le crea ningún mecanismo ahora.

**Los hooks de `.claude/settings.json` solo corren en Claude Code.** En este repositorio también escriben código Gemini y Antigravity (`docs/BITACORA.md:3` y su entrada del 2026-11-28 sobre la fase 53), y esos asistentes no los cargan. Por eso lo que vive solo en un hook se repite en `.githooks/pre-commit` (con `core.hooksPath`; corre con cualquier asistente que haga commits aquí, aunque se salta con `--no-verify`) y, cuando se puede, en la integración continua, que es la red final. Lo que solo puede ser un hook de Claude Code lo dice en su fila.

**Qué entra:** las reglas que mandan y las que se repiten en `CLAUDE.md`, `AGENTS.md` y `.claude/rules/*.md`, más las que trae Manna rust. Las convenciones de una sola pieza, como el nombre de una clase de CSS, siguen en su archivo de reglas y no se cuentan aquí.

## Qué cambió con las decisiones 82 y 83

- **La nube queda para después.** Siete reglas pasan a «después», sin mecanismo por crear ahora: N15, N26, N27, A20, A30, S25 y S26. Las tres que ya existen (N26, S25 y S26) siguen en el texto de `.claude/rules/nube.md`, porque las iglesias siguen con Manna web y su nube.
- **Salen dos reglas** de la etapa con Node adentro, que ya no existe: A32 y S23. Sus números no se reutilizan.
- **Cambian** N19 (la versión de cada iglesia la aprueba el dueño), A18 y A19 (el contrato y los datos, contra Manna web), A24, A31 (`main` se queda quieta), S16 y S19.
- **Entran 18 reglas:**
  - Solo local, sin costos y las iglesias en Manna web: N28, N29 y N30.
  - El equipo mínimo, vara y no techo: N31 y N32.
  - Las presentaciones sin PowerPoint, con la fidelidad medida: N33, N34 y N35.
  - La red local: A39 a A46, y S29.
  - Los nombres: E14.

## Antes y después

Medido sobre las tablas de abajo, con un guion que cuenta las celdas:

| Piso | Hoy | Con la propuesta |
| --- | --- | --- |
| 1 · Diseño | 0 | 39 |
| 2 · Análisis sin ejecutar y pruebas | 23 | 61 |
| 3 · Al correr | 3 | 3 |
| 4 · Texto | 58 | 11 |
| 5 · Revisión del dueño | 2 | 0 |
| Reglas nuevas, que llegan con Manna rust | 36 | (ya contadas arriba) |
| Reglas de la nube, para después | — | 7 |
| Reglas que se retiran | — | 1 |
| **Total** | **86 de hoy y 36 nuevas** | **114 vigentes ahora** |

- Hoy, 58 de las 86 reglas viven en el texto, y 54 dependen solo de él: las otras 4 las revisa además el dueño.
- Ninguna tiene hoy el piso 1: el proyecto no tiene tipos ni un analizador de terceros (`scripts/lib/codigo.mjs:4-6`).
- Con la propuesta, 24 reglas llevan además la aprobación del dueño como segundo piso. Ninguna depende solo de ella.
- De las 7 que quedan para después, 3 existen hoy y siguen en el texto; las otras 4 eran nuevas y no se crean.

## Las reglas

### Negocio

| # | Regla | Piso de hoy | Piso propuesto | Mecanismo | Archivo |
| --- | --- | --- | --- | --- | --- |
| N1 | El culto funciona en la red local, sin internet (`CLAUDE.md:45`) | 4 | 1 · 2 · 5 | Una sola puerta de salida, con la lista de destinos permitidos. Clippy prohíbe otro cliente HTTP. Una prueba corre el culto simulado con la salida cortada. Añadir un destino lo aprueba el dueño | `crates/manna-salida/`, `clippy.toml`, `contrato/api/sin-internet.test.mjs`, `.github/CODEOWNERS` |
| N2 | La revisión del equipo nunca bloquea (`CLAUDE.md:47`) | 2 (`test/servidor.test.js:542`) | 2 | La misma prueba, en el contrato, contra Manna web y contra Manna rust | `contrato/api/requisitos.test.mjs` |
| N3 | La proyección solo se abre en una segunda pantalla (`CLAUDE.md:56`) | 2 · 3 (`server/modules/projection/index.js:478-481`) | 1 · 2 | Tipo `PantallaDeProyeccion`, que solo nace de una pantalla que no es la principal | `crates/manna-escritorio/src/pantallas.rs` |
| N4 | Todo rol que no sea proyección pide PIN desde otro dispositivo; desde internet, todos (`CLAUDE.md:57`) | 2 · 3 (`test/servidor.test.js:348` y `:443`) | 1 · 2 | Tipo `Origen` (equipo o red; «internet» queda reservado para cuando vuelva el túnel), que solo crea el borde. Una orden recibe un `Autorizado` o no corre | `crates/manna-nucleo/src/sesion.rs`, `contrato/api/sesiones.test.mjs` |
| N5 | Ajustes es solo del administrador (`server/core/sessions.js:15`) | 2 · 3 (`test/servidor.test.js:466`) | 1 · 2 | Enum `Permiso` con `solo_admin()`. El compilador obliga a decidirlo en cada permiso nuevo | `crates/manna-nucleo/src/permisos.rs` |
| N6 | La Biblia se busca solo en la Reina-Valera 1960 (`CLAUDE.md:49`) | 4 | 2 | Prueba: una palabra que solo está en otra versión no aparece | `contrato/api/biblia.test.mjs` |
| N7 | Sin modelos de lenguaje (`CLAUDE.md:51`) | 4 | 2 | `cargo-deny` prohíbe los paquetes de inferencia conocidos, y la lista de dependencias directas aprobadas frena uno nuevo. La revisión del código solo deja las carpetas aprobadas de `web/vendor/`. La puerta de salida no tiene ese destino | `deny.toml`, `contrato/dependencias.json`, `scripts/lib/codigo.mjs` |
| N8 | El volumen es el de Manna; el del equipo no se toca (`CLAUDE.md:50`) | 4 | 2 | En `deny.toml`, `[[bans.features]]` del paquete `windows` y de `windows-sys` con `deny = ["Win32_Media_Audio"]`, que también cubre `_Endpoints`. Prohibidos `coreaudio-sys`, `coreaudio-rs` y `objc2-core-audio`. Si queda algún guion fijo de PowerShell o de osascript, su revisión falla con `set volume` o `SetMasterVolume` | `deny.toml`, `contrato/repositorio.test.mjs` |
| N9 | El equipo principal es Windows: lo del arranque y del sistema funciona ahí (`CLAUDE.md:54`) | 2 (`.github/workflows/instaladores.yml:22-52`) | 1 · 2 | Trait `Sistema` con las dos implementaciones obligatorias. Integración continua en Windows y Mac, exigida para fusionar | `crates/manna-escritorio/`, `.github/workflows/contrato.yml` |
| N10 | El equipo no necesita nada instalado antes (`CLAUDE.md:55`) | 2 (`.github/workflows/instaladores.yml:68-82`) | 2 · 5 | El flujo instala en la máquina de GitHub, que no es un equipo limpio (trae Edge, WebView2, Visual C++ y .NET), y revisa que el instalador traiga o baje WebView2 (`webviewInstallMode`). En un equipo limpio (una máquina virtual sin nada) lo comprueba el dueño antes de cada versión que vaya a una iglesia | `.github/workflows/escritorio.yml` |
| N11 | Todo lo que produce un módulo se puede añadir al Orden (`CLAUDE.md:59`) | 4 | 1 | Trait `Tipo`, que exige `describir()`. Lo que no va al orden lo dice con un tipo aparte | `crates/manna-nucleo/src/tipos.rs` |
| N12 | Celular de pie, tableta también acostada; un móvil nunca ve la versión de computador (`CLAUDE.md:60`) | 4 (la auditoría se lanza a mano) | 2 | La auditoría rápida corre sola cuando cambia `web/` | `.github/workflows/contrato.yml`, `scripts/auditar-responsive.mjs` |
| N13 | Biblias con derechos, himnos y letras no entran al repositorio (`CLAUDE.md:48`) | 2 (`.gitignore`) | 2 | `.gitignore`, una prueba que falla si aparece un archivo fuera de la lista y un hook que frena `git add -f` ahí | `.gitignore`, `contrato/repositorio.test.mjs`, `.claude/hooks/contenido-fuera.sh` |
| N14 | Ninguna letra real ni pasaje largo con derechos en código, pruebas o documentos (`.claude/rules/biblias.md:14-15`) | 4 | 2 | El hook busca la carpeta principal con `git rev-parse --path-format=absolute --git-common-dir` (en una copia de `.claude/worktrees/`, `Contenido/Himnario/letras/` solo tiene `LEEME.txt`) y compara lo editado con las letras y con las 13 biblias con derechos de su `Contenido/`. Si no las encuentra, avisa en vez de dejar pasar en silencio. El mismo control va en `.githooks/pre-commit`, para los demás asistentes. Para cubrir también la integración continua, haría falta una lista de huellas con sal, solo de las letras | `.claude/hooks/sin-letras-reales.sh`, `.githooks/pre-commit` |
| N15 | La nube queda en la 1.73.2 y Manna rust habla su idioma (decisión 81) | nueva | después | Sin mecanismo por crear ahora: en esta versión Manna rust no habla con la nube (decisión 82). Lo que habrá que respetar al volver está en el plan, sección 16 | — |
| N16 | Una sola interfaz: `web/` no llama a Tauri | nueva | 2 · 3 · 5 | Tauri sin objeto global y sin permisos para páginas servidas por HTTP: `app/capabilities/` queda vacía, `app/tests/permisos.rs` lo comprueba y Tauri lo rechaza al correr. La revisión del código falla si `web/` nombra a Tauri. Abrir un permiso lo aprueba el dueño | `app/tauri.conf.json`, `app/tests/permisos.rs`, `scripts/lib/codigo.mjs` |
| N17 | Una versión no empeora una meta más de un 10 %, medida en el equipo mínimo | nueva | 2 · 5 | Archivo de metas y medición antes de publicar. Cambiar una meta lo aprueba el dueño | `contrato/metas.json`, `scripts/medir.mjs` |
| N18 | No se publica justo antes de un culto (`docs/odd.md:6`) | 4 | 3 · 5 | El paso de horario de `/publicar` corre un guion que se niega en las horas de culto de `contrato/cultos.json` (Manna no las guarda en ningún dato), salvo que el dueño confirme | `.claude/skills/publicar/`, `contrato/cultos.json` |
| N19 | Una versión llega primero al Windows de pruebas, y a cada iglesia solo cuando el dueño la aprueba (decisiones 58 y 82) | 5 | 2 · 3 · 5 | `versiones.json`, en la rama `app`, dice qué versión le toca a cada equipo. Manna rust solo instala la que la lista le nombra, y nunca baja de versión sola. Una prueba comprueba que un equipo sin nombre en la lista no recibe nada. Editar la lista es del dueño | `versiones.json`, `app/src/`, `app/tests/versiones.rs` |
| N20 | En el himnario mandan los videos; la letra solo vale si su título cuadra (`.claude/rules/arquitectura.md:136`) | 2 (`test/himnario.test.js`) | 2 | Las pruebas pasan al contrato | `contrato/api/himnario.test.mjs` |
| N21 | Una cita bíblica es una posición, nunca un nombre (`.claude/rules/arquitectura.md:160`) | 4 | 1 | Tipo `Referencia`, con `Libro` de 1 a 66. No hay función que reciba un nombre | `crates/modulos/bible/src/referencia.rs` |
| N22 | Al limpiar el texto bíblico no se pierde ningún versículo (`.claude/rules/biblias.md:33`) | 4 | 2 | Prueba local que cuenta versículos antes y después, con todas las biblias del equipo | `crates/modulos/bible/tests/limpieza.rs` |
| N23 | Suena una sola pantalla, siempre del equipo principal (`.claude/rules/arquitectura.md:80`) | 4 (la prueba en Chrome se lanza a mano) | 1 · 2 | El sonido es una conexión que solo elige el servidor, entre las del equipo | `crates/manna-nucleo/src/conexiones.rs` |
| N24 | El contenido de la iglesia nunca se mueve ni se pisa (`.claude/rules/servidor.md:36`) | 2 (`test/instalacion.test.js`) | 1 · 2 | Tipo `CarpetaDeContenido`, sin operaciones de borrar ni de mover. Prueba de instalar y desinstalar | `crates/manna-nucleo/src/carpetas.rs` |
| N25 | Interfaz, mensajes y documentos en español (`CLAUDE.md:52`) | 4 | 4 | Pide juicio. Los mensajes de error quedan además fijados por el contrato | `CLAUDE.md` |
| N26 | Antes de crear un sitio de la nube, `hosting_orders_list` muestra el pedido 1009683253: el conector es el de la cuenta de Manna (`.claude/rules/nube.md:49`) | 4 | después | Sigue en el texto. Sin mecanismo por crear ahora: sería un hook «ask» sobre `hosting_websites_create`. Ya falló el 2026-11-17, con otra cuenta abierta, y el Hostinger Connector de claude.ai es el de otra cuenta (`docs/BITACORA.md`, entrada del 2026-11-28 sobre la fase 53) | `.claude/rules/nube.md` |
| N27 | Cada versión publica `Instalar-Manna-Windows.exe` e `Instalar-Manna-Mac.pkg`, mientras la nube los pida (`docs/plan-escritorio-rust.md`, sección 16) | nueva | después | No aplica ahora: las versiones de Manna rust no se marcan como la última, y la portada sigue bajando los instaladores de Manna web (N30) | — |
| N28 | La primera versión es solo local: Manna rust no trae la nube, el túnel, R2 ni Drive (decisión 82) | nueva | 1 · 2 · 5 | No existe un paquete de la nube ni los módulos `internet` y `church`, y `crates/manna-servidor/tests/capas.rs` falla con un paquete fuera de la lista. El enum de destinos de `manna-salida` no tiene esos destinos, y `cloudflared` no está en el catálogo de programas. Las 14 órdenes de fuera siguen en `contrato/inventario.json`, marcadas «después», y una prueba comprueba que Manna rust no las registra. Abrir cualquiera es decisión del dueño | `Cargo.toml`, `crates/manna-servidor/tests/capas.rs`, `crates/manna-salida/`, `contrato/inventario.json` |
| N29 | Sin costos nuevos: ningún servidor nuevo ni servicio de pago (decisión 82) | nueva | 2 · 5 | `contrato/repositorio.test.mjs` lee los flujos de `.github/workflows/` y falla con un `runs-on` fuera de la lista de ejecutores normales, que son gratis en un repositorio público, o con una acción que no esté en la lista aprobada. La puerta de salida no admite un servicio nuevo sin el dueño (N1). Contratar algo fuera del repositorio solo lo puede hacer el dueño | `contrato/repositorio.test.mjs`, `.github/workflows/` |
| N30 | Las iglesias siguen en Manna web 1.73.2 hasta que Manna rust esté lista: ninguna versión de Manna rust se marca como la última (decisión 82) | nueva | 2 · 5 | `escritorio.yml` publica con `gh release create --latest=false` y, al terminar, falla si la última versión de GitHub no es la `v1.73.2` con sus dos instaladores de Manna web. En la rama `app` no existe `instaladores.yml`, que se dispara al publicar cualquier versión (`.github/workflows/instaladores.yml:10-12`). `versiones.json` no nombra a ninguna iglesia hasta la fase E11 del plan: nombrarla es del dueño | `.github/workflows/escritorio.yml`, `versiones.json` |
| N31 | El equipo mínimo es la vara de medir: las metas se miden en un Core i7 de 9.ª generación con 8 GB y gráfica integrada (decisión 83) | nueva | 2 · 5 | `contrato/metas.json` lleva las metas y la ficha de ese equipo. `scripts/medir.mjs` anota el procesador, la memoria y la gráfica del equipo donde midió, y `escritorio.yml` no deja publicar sin una medida de esa versión hecha en un equipo que cumpla la ficha. Medir ahí lo hace el dueño: GitHub no tiene ese equipo | `contrato/metas.json`, `contrato/medidas/`, `scripts/medir.mjs`, `.github/workflows/escritorio.yml` |
| N32 | El mínimo no es el techo: nada se recorta para todos, y cada ajuste se enciende por lo que mide ese equipo (decisión 83) | nueva | 1 · 2 | Cada ajuste es un valor del enum `Ajuste`, que solo se enciende con una `Medida` de ese equipo: no hay valor encendido de fábrica ni constructor sin medida. Pruebas con medidas inyectadas: con las de un equipo holgado no se enciende ninguno, y con una mala, solo el suyo. Ajustes muestra cuál está encendido y por qué | `crates/manna-nucleo/src/ajustes.rs` |
| N33 | PowerPoint no entra en Manna rust: todo se convierte con DeckCraft, también Keynote (decisiones 73 y 82) | nueva | 1 · 2 | El catálogo de programas no tiene PowerPoint (S10), y solo él lanza programas (A4). `contrato/repositorio.test.mjs` falla si `crates/` o `app/` nombran `PowerPoint.Application` o un `osascript` de PowerPoint o de Keynote | `crates/manna-herramientas/src/catalogo.rs`, `contrato/repositorio.test.mjs` |
| N34 | La fidelidad de una presentación no se promete: se mide. Una versión no deja una diapositiva peor que la anterior, y la lista de graves solo se achica (decisión 82) | nueva | 2 · 5 | El banco de fidelidad compara, por diapositiva, lo que da Manna rust con lo que da Manna web con el mismo DeckCraft y las mismas letras: el número, las ocultas, las letras que faltan y la imagen. `contrato/fidelidad/conocidas.json` solo se achica. Subir la versión de DeckCraft pasa por el banco. El dueño revisa la lista de graves antes de cada versión | `contrato/fidelidad/`, `.github/workflows/contrato.yml` |
| N35 | Una presentación con fallos nunca se bloquea: Manna rust avisa en su ficha y ofrece salida (decisiones 51 y 82) | nueva | 2 | El contrato proyecta una presentación con una letra que falta y otra con un efecto que DeckCraft no tiene, las dos fabricadas en el momento: las dos salen, y la ficha lo dice | `contrato/api/diapositivas.test.mjs` |

### Arquitectura

| # | Regla | Piso de hoy | Piso propuesto | Mecanismo | Archivo |
| --- | --- | --- | --- | --- | --- |
| A1 | El servidor es la única fuente de verdad; el navegador solo guarda preferencias (`.claude/rules/arquitectura.md:5`) | 4 | 2 | La revisión del código prohíbe `localStorage` fuera de `web/core/prefs.js`, salvo una lista que solo se achica: `web/roles/home.js` (`:176` y `:220`) y el tamaño de la interfaz leído antes del CSS en las 9 páginas HTML (`manna.interfaz.tamano`), o eso pasa a `prefs.js`. Si la revisión mira también los `.html`, la lista tiene 10 archivos | `scripts/lib/codigo.mjs` |
| A2 | Un módulo no importa a otro; se hablan por servicios (`.claude/rules/arquitectura.md:34`, `CLAUDE.md:58`) | 4 | 1 · 2 | Un paquete por módulo, que solo depende del núcleo. Una prueba lee el árbol de dependencias. En `web/`, regla de capas en la revisión del código | `Cargo.toml`, `crates/manna-servidor/tests/capas.rs`, `scripts/lib/codigo.mjs` |
| A3 | Los nombres son `modulo.verbo` y `modulo.capacidad` (`.claude/rules/arquitectura.md:35-36`) | 4 | 1 · 2 | El nombre sale del módulo y de un enum. El inventario del contrato lo compara | `crates/manna-nucleo/src/acciones.rs`, `contrato/inventario.json` |
| A4 | Los programas externos se lanzan por una sola puerta y con lista de argumentos (`.claude/rules/servidor.md:21-22`) | 4 | 1 · 2 | Tipo `Argumentos`, que no nace de un texto. Clippy prohíbe `Command::new` fuera de esa puerta y dice cómo arreglarlo | `crates/manna-herramientas/`, `clippy.toml` |
| A5 | Lo que tarda es una tarea; ninguna orden espera (`.claude/rules/arquitectura.md:18`) | 4 | 2 | Una prueba del contrato corre cada orden del inventario con un tiempo máximo y falla si alguna pasa de él; lo pesado se lanza con `tareas::lanzar`. Clippy no lo puede ver: sus listas valen para todo el paquete y no saben si una llamada está dentro de una orden | `contrato/api/` |
| A6 | Se guarda por el almacén, no escribiendo JSON a mano (`.claude/rules/servidor.md:20`) | 4 | 1 · 2 | `Almacen<T>` es la única puerta del JSON de datos. Un `clippy.toml` en `crates/modulos/` (clippy lo busca subiendo desde cada paquete) prohíbe `std::fs::write`, `std::fs::File::create`, `std::fs::OpenOptions::open`, `std::fs::copy` y `serde_json::to_writer`. Los módulos escriben archivos solo con las funciones del núcleo (`archivos::guardar` para subidas e importaciones, el almacén para el JSON). No se prohíbe `serde_json::to_vec` | `crates/manna-nucleo/src/almacen.rs`, `crates/modulos/clippy.toml` |
| A7 | Un error esperable lleva estado y mensaje (`.claude/rules/servidor.md:10`). En Manna web, un error lanzado fuera de una promesa sigue cerrándola (`:14`); en Manna rust, ninguna orden la cierra | 2 · 3 (`test/servidor.test.js:159` y `:779`) | 1 · 2 | Las órdenes devuelven `Result`. Clippy prohíbe `unwrap`, `expect`, `panic`, `indexing_slicing`, `unreachable` y `unimplemented`. El perfil de publicación queda en `panic = "unwind"`, y el borde atrapa el pánico de un manejador (`CatchPanicLayer`) y responde 500. El contrato manda una orden mal formada | `Cargo.toml`, `crates/manna-borde/`, `contrato/api/errores.test.mjs` |
| A8 | Los puertos y las direcciones salen de un solo sitio (`.claude/rules/servidor.md:35`) | 4 | 1 · 2 | Tipos `Puerto` y `Direccion`, sin constructor público. Clippy prohíbe abrir un puerto fuera del borde | `crates/manna-borde/`, `clippy.toml` |
| A9 | Un módulo recibe sus carpetas; no arma rutas a `Contenido/` ni a los datos (`.claude/rules/servidor.md:36`) | 4 | 1 · 2 | Las carpetas llegan como tipos. Clippy prohíbe leer la carpeta actual o la del usuario fuera del núcleo | `crates/manna-nucleo/src/carpetas.rs`, `clippy.toml` |
| A10 | Las variables de entorno son una lista cerrada (`.claude/rules/servidor.md:41-53`) | 4 | 1 · 2 | `struct Entorno`, leído una vez. Clippy prohíbe `std::env::var` en otro sitio | `crates/manna-nucleo/src/entorno.rs`, `clippy.toml` |
| A11 | El estado lleva lo mínimo: ni el contenido ni un catálogo grande (`.claude/rules/arquitectura.md:53` y `:57`) | 4 | 2 | En pruebas, un cambio de estado que pasa de un tamaño falla | `crates/manna-nucleo/src/estado.rs` |
| A12 | Lo que debe sobrevivir a un reinicio se guarda y se restaura (`.claude/rules/arquitectura.md:149`) | 2 (`test/arranque.test.js`) | 2 | La prueba pasa al contrato | `contrato/api/reinicio.test.mjs` |
| A13 | La interfaz habla con el servidor solo por `web/core/api.js` (`.claude/rules/web.md:13`) | 4 | 2 | La revisión del código prohíbe `fetch` y `EventSource` en otro archivo, salvo una lista que solo se achica: `web/modules/slides/kind.js`, `web/modules/web/share.js` y `web/modules/media/probe.js` | `scripts/lib/codigo.mjs` |
| A14 | `web/` va sin framework, sin compilación y sin nada de fuera (`.claude/rules/web.md:11`, `CLAUDE.md:38`) | 4 | 2 · 3 | La revisión falla con una dirección de internet en un `import`, un `<script>` o un `<link>`. El servidor manda una política que solo deja cargar lo propio | `scripts/lib/codigo.mjs`, `crates/manna-borde/src/cabeceras.rs` |
| A15 | Un tipo no importa el escenario; un módulo de `web/` no importa a otro, salvo la lista (`.claude/rules/web.md:40` y `:51`) | 4 | 2 | Regla de capas en la revisión del código | `scripts/lib/codigo.mjs` |
| A16 | El tiempo se calcula con el reloj del servidor, no contando segundos (`.claude/rules/web.md:58`) | 4 | 2 | La revisión prohíbe `Date.now()` en los tipos y en el reproductor. En Rust, clippy prohíbe la hora del sistema fuera del reloj | `scripts/lib/codigo.mjs`, `clippy.toml` |
| A17 | Lo que suena lo lleva un solo reproductor; el sonido no se corta de golpe (`.claude/rules/web.md:59`) | 4 | 2 | La revisión prohíbe `.play()` y `.pause()` en los tipos de contenido (los `kind.js`), que es el alcance de la regla. Fuera de ellos hay usos legítimos (`web/core/despierto.js`, `projection/preview.js`, `media/probe.js`, `web/share.js`, `media/clips.js`) | `scripts/lib/codigo.mjs` |
| A18 | El contrato corre contra Manna web 1.73.2, arrancada desde su etiqueta, y contra Manna rust | nueva | 2 | Matriz de implementación y sistema. La lista de lo que Manna rust aún no pasa solo se achica | `.github/workflows/contrato.yml`, `contrato/pendientes-rust.json` |
| A19 | Manna rust abre los datos de Manna web 1.73.2 sin moverlos ni convertirlos, y Manna web los puede volver a abrir (decisión 82) | nueva | 1 · 2 | Las fichas conservan los campos que no conocen, y lo nuevo va en archivos nuevos. Antes de la primera escritura se hace un respaldo. Pruebas de ida y vuelta con archivos de la 1.73.2: escribe una y abre la otra, en los dos sentidos | `crates/manna-nucleo/src/almacen.rs`, `contrato/datos/` |
| A20 | El JSON y la huella de las listas son los de Node (`server/modules/cloud/index.js:65-67`) | nueva | después | Sin mecanismo por crear ahora: solo hace falta para sincronizar con la nube (plan, sección 16). Queda preparado que los archivos se escriben con el mismo orden de campos (A19) | — |
| A21 | Solo `app/` conoce las ventanas; el servidor las pide por una interfaz | nueva | 1 | Trait `Escritorio`, con una implementación de verdad y otra de mentira. Solo `app/` depende de Tauri | `crates/manna-escritorio/`, `Cargo.toml` |
| A22 | Las pruebas largas tienen tiempo máximo (`CLAUDE.md:67`) | 2 (`.github/workflows/instaladores.yml:24`) | 2 | Igual, más un tiempo máximo por prueba en Rust | `.config/nextest.toml`, `.github/workflows/contrato.yml` |
| A23 | Un botón o una orden nueva no está hecha hasta que la prueba en Chrome la pulsa (`.claude/rules/pruebas.md:94`) | 4 (la prueba en Chrome lo vigila, pero se lanza a mano) | 2 | Igual, contra Manna rust | `scripts/probar-chrome.mjs` |
| A24 | Las pruebas usan carpetas temporales y nunca abren la proyección de verdad (`.claude/rules/pruebas.md:8` y `:24`) | 4 | 2 · 3 | En Manna rust, con `MANNA_DATA` puesto, la proyección no se abre salvo con `MANNA_CON_VENTANA=1` explícito (el programa instalado no usa `MANNA_DATA`: lee `carpetas.json`), con su prueba. Es un sí explícito para abrir, no una variable para no abrir. Manna web no cambia: el arnés, que es lo único que la arranca en la rama `app`, le pone siempre `MANNA_SIN_VENTANA=1` y una carpeta temporal | `contrato/arrancar.mjs`, `app/src/` |
| A25 | El número de versión vive en un solo sitio (`.claude/rules/documentacion.md:14`) | 4 | 2 | Prueba que compara `package.json`, `Cargo.toml` y la configuración de Tauri | `contrato/repositorio.test.mjs` |
| A26 | Al cambiar algo se actualizan sus documentos (`AGENTS.md:15`) | 4 | 2 · 5 | La integración continua avisa si cambia código y no `CHANGELOG.md`. El resto lo revisa `/publicar` | `.github/workflows/contrato.yml`, `.claude/skills/publicar/` |
| A27 | Cada sesión lee las últimas entradas de la bitácora y deja la suya (`CLAUDE.md:16`) | 4 | 2 · 4 | Un hook SessionStart muestra las últimas entradas. Un hook Stop devuelve el aviso al asistente (código 2) si hay commits nuevos en la rama y la bitácora no cambió; no avisa si `stop_hook_active` es verdadero, ni en una sesión sin commits nuevos. SessionEnd no sirve: cuando avisa, ya nadie escribe. Solo en Claude Code: con los demás asistentes queda en el texto de `AGENTS.md` | `.claude/hooks/bitacora.sh` |
| A28 | Antes de cada avance, la ruta ODD; lo grande, con plan y aprobación (`CLAUDE.md:64-65`) | 4 · 5 | 4 · 5 | Pide juicio y decisión | `CLAUDE.md`, `docs/odd.md` |
| A29 | Informe al cerrar cada fase, y publicar con `/publicar` (`CLAUDE.md:68-70`) | 4 · 5 | 4 · 5 | Decisión del dueño | `CLAUDE.md`, `.claude/skills/publicar/` |
| A30 | Rust no reemplaza lo que solo corre en la nube | nueva | después | En esta versión vale una regla más fuerte: Manna rust no trae nada de la nube (N28) | — |
| A31 | `main` se queda quieta en la 1.73.2 y Manna rust vive en la rama `app`, porque las instalaciones de Manna web bajan `main` (`docs/plan-escritorio-rust.md`, sección 2) | nueva | 2 · 5 | `contrato/repositorio.test.mjs` compara `origin/main` con la etiqueta `v1.73.2` y falla si cambió `server/`, `web/`, `instalacion/` o la versión de `package.json`. `.githooks/pre-push` se niega a subir la rama `app` a `main`. Subir a `main` pide el sí del dueño (S19); un arreglo de Manna web cambia la etiqueta de referencia, también con su sí | `contrato/repositorio.test.mjs`, `.githooks/pre-push` |
| A33 | Las pruebas pasan antes de cualquier commit (`.claude/rules/pruebas.md:5`) | 4 | 2 | `.githooks/pre-commit` corre las pruebas con cualquier asistente; la integración continua, otra vez en Windows y Mac | `.githooks/pre-commit`, `.github/workflows/contrato.yml` |
| A34 | Toda lógica pura lleva su prueba (`.claude/rules/pruebas.md:6`) | 4 | 4 | Pide juicio: qué es lógica pura | `.claude/rules/rust.md` |
| A35 | Una pestaña vieja de la demostración no entra en la prueba en Chrome (`CLAUDE.md:26`, `.claude/rules/pruebas.md:29`) | 4 | 3 | El servidor de cada grupo acepta eventos solo de las páginas que abrió el guion (una marca por corrida en la dirección); una pestaña sin ella recibe `expired` y no cuenta como pantalla. Hoy el guion solo se niega si la demostración sigue abierta en sus puertos (`.claude/rules/pruebas.md:28`); lo que falló dos veces fue la pestaña que se reconecta | `scripts/probar-chrome.mjs` |
| A36 | Nunca se espera una prueba con un bucle que busque el proceso por su nombre (`.claude/rules/pruebas.md:50`) | 4 | 2 · 4 | Hook PreToolUse que frena un `pgrep -f` dentro de un bucle de Bash y dice cómo esperar. Solo en Claude Code: con los demás asistentes queda en el texto | `.claude/hooks/esperas.sh` |
| A37 | Una comprobación no puede pasar en vacío (`.claude/rules/pruebas.md:92`) | 4 | 4 | Pide juicio | `.claude/rules/pruebas.md` |
| A38 | Probar de verdad y decir lo que no se probó (`CLAUDE.md:66`) | 4 · 5 | 4 · 5 | Pide juicio. El dueño lo ve en la tabla «Probado y sin probar» de `docs/ESTADO.md` | `CLAUDE.md` |
| A39 | Al volver de un corte, la pantalla recibe el estado completo y queda igual al servidor (`.claude/rules/arquitectura.md:10`) | 4 (lo hace `server/core/realtime.js:64-79`; la prueba en Chrome solo lo mira en el cambio de dirección y se lanza a mano) | 1 · 2 | Un evento solo se puede enviar con la revisión de su espacio (tipo `Evento`), y una conexión nueva siempre empieza por el estado completo. El banco de red compara lo que ve la pantalla con lo que tiene el servidor después de cada corte | `crates/manna-nucleo/src/estado.rs`, `contrato/red/` |
| A40 | La reconexión usa espera creciente con azar, y vuelve a cero cuando llega el saludo del servidor | nueva | 2 | Vive solo en `web/core/api.js` (A13). El banco de red corta 50 pantallas a la vez y falla si reintentan a intervalo fijo o todas en el mismo instante | `web/core/api.js`, `contrato/red/` |
| A41 | El latido va en los dos sentidos: la pantalla nota el corte antes de 12 s, y el servidor suelta una conexión a la que no puede escribirle en 10 s | nueva | 2 · 3 | El servidor la suelta al correr. El banco de red deja de pasar datos sin cerrar la conexión y mide las dos cosas | `crates/manna-borde/src/eventos.rs`, `contrato/red/` |
| A42 | Un cliente lento no frena a los demás ni hace crecer la memoria | nueva | 1 · 2 | La cola de cada conexión es un tipo de tamaño fijo, que guarda solo el último evento de cada espacio: no hay otra forma de escribirle. Clippy prohíbe los canales sin tope (`tokio::sync::mpsc::unbounded_channel`). El banco corre un culto largo con una pantalla dormida y falla si la memoria crece | `crates/manna-borde/src/eventos.rs`, `clippy.toml`, `contrato/red/` |
| A43 | Una orden no se aplica dos veces, y nunca se guarda para mandarla después | nueva | 1 · 2 | Toda orden que cambia algo trae su clave de un solo uso: es un campo obligatorio del tipo de la petición, y el borde responde lo ya hecho si la clave se repite. El contrato manda la misma orden dos veces, y el banco corta en plena orden. La prueba en Chrome pulsa «Siguiente» sin conexión y falla si esa orden sale al volver la red | `crates/manna-nucleo/src/acciones.rs`, `contrato/api/ordenes.test.mjs`, `contrato/red/` |
| A44 | Un celular entra y maneja el culto solo con la dirección numérica: `manna.local` es un atajo, no un requisito | nueva | 2 | El banco de red corre el culto con el nombre apagado | `contrato/red/` |
| A45 | El instalador deja pasar a Manna rust por el cortafuegos en redes privadas, y Manna rust avisa si la regla falta o la red no es privada | nueva | 2 · 3 | La prueba de humo del instalador en Windows comprueba que la regla existe. Al abrirse, Manna rust lo revisa y lo dice en «Dispositivos». Depende de la decisión Q2 del plan | `.github/workflows/escritorio.yml`, `crates/manna-escritorio/` |
| A46 | Ninguna versión llega a una iglesia sin pasar el banco de red | nueva | 2 · 5 | `escritorio.yml` exige el banco en Windows y en Mac. La lista en equipos de verdad (apagar el wifi del celular, bloquearlo, reiniciar el enrutador, pasar de cable a wifi) la corre el dueño, y queda anotada con la versión | `.github/workflows/escritorio.yml`, `contrato/red/` |

### Estilo

| # | Regla | Piso de hoy | Piso propuesto | Mecanismo | Archivo |
| --- | --- | --- | --- | --- | --- |
| E1 | Ningún nombre propio tapa algo importado (`.claude/rules/web.md:14`) | 2 (`test/codigo.test.js:29` y el hook) | 2 | Igual | `scripts/lib/codigo.mjs` |
| E2 | Ventanas y menús propios; nunca `alert` ni `confirm` (`.claude/rules/web.md:17`) | 4 | 2 | Regla nueva en la revisión del código | `scripts/lib/codigo.mjs` |
| E3 | Iconos de una sola familia; sin emojis (`.claude/rules/web.md:18`) | 4 | 2 | La revisión falla con un emoji en `web/` | `scripts/lib/codigo.mjs` |
| E4 | Colores y radios, solo con las fichas de `app.css` (`.claude/rules/web.md:19`) | 4 | 2 | La revisión falla con un color suelto. Lo que ya hay entra en una lista que solo se achica | `scripts/lib/codigo.mjs` |
| E5 | Nada pulsable de menos de 35 px, nada se desplaza de lado, toda capa se cierra al tocar fuera (`.claude/rules/web.md:27`, `:77` y `:78`) | 4 (la auditoría se lanza a mano) | 2 | La auditoría rápida corre sola | `scripts/auditar-responsive.mjs` |
| E6 | Los manejadores que llaman al servidor van en `guard()` (`.claude/rules/web.md:16`) | 4 | 4 | Pide juicio. La prueba en Chrome ya falla con un aviso de error inesperado | `.claude/rules/web.md` |
| E7 | Antes de tocar una pantalla se lee `DESIGN.md` (`CLAUDE.md:15`) | 4 | 4 | Sigue siendo texto, pero lo dice un hook justo al editar `web/` | `.claude/hooks/diseno.sh` |
| E8 | Textos claros para voluntarios sin conocimientos técnicos (`.claude/rules/web.md:93`) | 4 · 5 | 4 · 5 | Gusto: lo revisa el dueño con capturas | `.claude/rules/web.md` |
| E9 | Comentarios en español y solo del porqué (`.claude/rules/servidor.md:55`) | 4 | 4 | Pide juicio | `.claude/rules/rust.md` |
| E10 | El código de Rust va con el formato de la herramienta y sin avisos | nueva | 2 | `cargo fmt --check` y `cargo clippy` con los avisos como errores, en la integración continua y en un hook al editar | `rustfmt.toml`, `Cargo.toml`, `.claude/hooks/rust-al-editar.sh` |
| E11 | Sin `unsafe` fuera del paquete que habla con el sistema | nueva | 1 · 2 | `unsafe_code = "forbid"` en el resto de los paquetes | `Cargo.toml` |
| E12 | Los `.bat` van en ASCII con CRLF y el `.ps1` con BOM (`.claude/rules/servidor.md:33`) | 4 (`.gitattributes` solo evita que git cambie los finales de línea) | se retira | Vale solo para el instalador de Manna web, que vive en `main` y no cambia (A31). No pasa a Manna rust | `.gitattributes` |
| E13 | Fechas absolutas y documentos breves (`.claude/rules/documentacion.md:30-35`) | 4 | 4 | Pide juicio | `.claude/rules/documentacion.md` |
| E14 | Los nombres son «Manna web», «Manna rust» y «Manna»: nunca «la app nueva» ni «la actual» (`CLAUDE.md:53`) | 4 | 2 · 4 | `contrato/repositorio.test.mjs` falla si un documento dice «la app nueva», «la app actual» o «la webapp» fuera de una cita. Decidir cuándo «la app» a secas confunde pide juicio | `contrato/repositorio.test.mjs`, `CLAUDE.md` |

### Seguridad

| # | Regla | Piso de hoy | Piso propuesto | Mecanismo | Archivo |
| --- | --- | --- | --- | --- | --- |
| S1 | Toda entrada del cliente se valida en el servidor (`.claude/rules/servidor.md:11`) | 3 (validaciones a mano) | 1 · 3 | Cada orden tiene su tipo de carga, que se valida al nacer. El manejador no ve datos crudos | `crates/modulos/*/src/cargas.rs` |
| S2 | Toda orden declara su permiso; una ruta que no lee lo exige (`.claude/rules/servidor.md:12`) | 3 (`ctx.require`) | 1 | El permiso es obligatorio al registrar la orden. Las rutas de lectura reciben el estado sin poder cambiarlo | `crates/manna-nucleo/src/acciones.rs` |
| S3 | Lo del equipo principal se protege por el origen; lo reenviado no es el equipo (`.claude/rules/servidor.md:13`) | 2 · 3 (`test/servidor.test.js:356`) | 1 · 2 | Tipo testigo `DesdeElEquipo`, que solo crea el borde cuando la conexión viene del propio equipo, sin cabeceras de reenvío y con un `Host` de Manna (contra el DNS rebinding: `docs/plan-escritorio-rust.md`, sección 5, regla 3) | `crates/manna-nucleo/src/sesion.rs`, `contrato/api/sesiones.test.mjs` |
| S4 | Una orden que no viene de Manna se rechaza (`server/core/router.js:281`) | 2 · 3 (`test/servidor.test.js:791`) | 2 · 3 | La misma comprobación en el borde, con su prueba del contrato | `crates/manna-borde/src/origen.rs`, `contrato/api/origen.test.mjs` |
| S5 | Un archivo subido se reconoce por su contenido (`.claude/rules/servidor.md:15`) | 2 · 3 (`test/servidor.test.js:629`) | 1 · 2 | Tipo `ArchivoReconocido`, el único que se puede guardar | `crates/manna-nucleo/src/archivos.rs` |
| S6 | No se sale de una carpeta servida ni se sigue un enlace hacia fuera (`.claude/rules/servidor.md:16`) | 2 · 3 (`test/servidor.test.js:65` y `:149`) | 1 · 2 | Tipo `RutaDentro`, la única forma de abrir un archivo servido | `crates/manna-borde/src/archivos.rs` |
| S7 | Un HTML subido se sirve encerrado, por su propia ruta (`.claude/rules/servidor.md:16`) | 2 · 3 (`test/servidor.test.js:629`) | 2 · 3 | La misma cabecera, con su prueba | `crates/modulos/web/`, `contrato/api/paginas.test.mjs` |
| S8 | El PIN nunca se guarda ni se escribe tal cual (`.claude/rules/servidor.md:32`) | 3 · 4 (`server/core/users.js:11`) | 1 | Tipo `Secreto`, que no se imprime ni se serializa al estado ni al registro. Solo `Almacen::guardar_secreto` lo escribe en su archivo. El PIN solo se convierte en sello, el mismo de Manna web. Los archivos de claves de la nube y del túnel que ya estén en los datos no se abren en esta versión (plan, sección 16) | `crates/manna-nucleo/src/secreto.rs` |
| S9 | Las claves no van al repositorio, al estado ni al registro (`.claude/rules/servidor.md:40` y `:46`) | 4 | 1 · 2 | `Secreto`. Un hook PreToolUse sobre `git commit` busca secretos en lo que se va a subir, y además la protección de GitHub contra el push de secretos: buscarlos en `contrato.yml` llega tarde, después del push a un repositorio público. Las reglas `deny` de Read, más el sandbox o un hook que niegue un `cat` de esas rutas: negar Read no frena Bash | `.claude/settings.json`, `.claude/hooks/riesgo-alto.sh` |
| S10 | Los programas se bajan solo de direcciones fijas y con su huella (`.claude/rules/servidor.md:29`) | 2 · 3 (`test/install.test.js`) | 1 · 2 | El catálogo es una tabla constante. No hay forma de armar una descarga en marcha | `crates/manna-herramientas/src/catalogo.rs` |
| S11 | Manna solo sale a internet a los destinos aprobados, y con tiempo límite (`.claude/rules/servidor.md:37`) | 4 | 1 · 2 · 5 | La puerta de salida de N1: un enum de destinos y el tiempo límite en la firma. En esta versión el enum no tiene la nube, R2, Drive ni el túnel (N28). El destino del actualizador y el de `versiones.json` están en el enum, y `app/tests/permisos.rs` compara con él `plugins.updater.endpoints`. Añadir un destino lo aprueba el dueño | `crates/manna-salida/`, `app/tests/permisos.rs` |
| S12 | De lo que escribe la persona para YouTube solo se usa el identificador (`.claude/rules/servidor.md:27`) | 2 · 3 (`test/youtube.test.js`) | 1 | Tipo `IdDeYouTube` | `crates/modulos/media/src/youtube.rs` |
| S13 | Cinco PIN errados bloquean; la cookie no la lee la página; hay tope de sesiones (`server/core/sessions.js:13` y `:177`) | 2 · 3 (`test/servidor.test.js:466`) | 2 · 3 | Pasa al contrato | `contrato/api/sesiones.test.mjs` |
| S14 | Un solo Manna a la vez; el oficial tiene prioridad (`.claude/rules/arquitectura.md:120`) | 2 · 3 (`test/unico.test.js`) | 2 · 3 | Pasa al contrato, más la copia única de Manna rust. Apagarla por la red solo vale con la clave de ese arranque: sin ella, el icono de Manna web la apagaría sin PIN (`server/app.js:83-89`). La prioridad del oficial vuelve con la nube | `contrato/api/unico.test.mjs` |
| S15 | Las vistas del navegador no reciben órdenes nativas, usan otro perfil y no abren puerto de depuración | nueva | 2 · 3 · 5 | Manna rust no registra órdenes propias o, si las tiene, `app/build.rs` las declara con `AppManifest::commands`: sin manifiesto, valen en todas las vistas aunque ningún archivo de capacidades las nombre. Tauri va fijado en la 2.12.0 o una más nueva, que rechaza al correr las órdenes de un origen remoto (PR 15266). Ninguna capacidad nombra las etiquetas del navegador ni lleva `remote`. La prueba falla si aparece `invoke_handler` sin manifiesto, si Tauri es anterior a la 2.12.0 o si una capacidad nombra esas vistas, y lee los argumentos. Abrir un permiso lo aprueba el dueño | `app/build.rs`, `app/capabilities/`, `app/tests/permisos.rs` |
| S16 | El explorador de archivos es solo del equipo y solo lee | nueva | 1 · 2 | Sus órdenes piden `DesdeElEquipo` y la clave de ese arranque, y `RutaDeOrigen` no tiene escritura. El contrato las pide desde la red con el PIN del administrador y recibe 403 | `crates/modulos/files/`, `contrato/api/archivos.test.mjs` |
| S17 | Las dependencias de Rust pasan por licencia, avisos de seguridad y origen (`CLAUDE.md:46`) | nueva | 2 · 5 | `cargo deny check` en cada cambio y, para los avisos nuevos, cada día. `contrato/dependencias.json` lista las dependencias directas aprobadas, y una prueba lo compara con `cargo metadata`. Aceptar una licencia o una dependencia nueva lo aprueba el dueño | `deny.toml`, `contrato/dependencias.json`, `.github/workflows/contrato.yml`, `.github/workflows/dependencias.yml` |
| S18 | Las claves de firma viven en un entorno protegido; las acciones de terceros van fijadas | nueva | 2 · 5 | Entorno con aprobación del dueño. Revisión automática de los flujos. La clave del actualizador la guarda el dueño también fuera de GitHub: si se pierde, los equipos instalados no aceptan más actualizaciones | `.github/workflows/escritorio.yml` |
| S19 | Publicar, desplegar en la nube y tocar datos de una iglesia piden un sí aparte (`.claude/skills/publicar/SKILL.md:9`; `docs/odd.md:5-9` los marca como riesgo alto) | 5 | 2 · 5 | Hook que pide confirmación («ask») solo antes de `git push … :main`, de `gh release create` y de editar `versiones.json`. La rama se sube sin preguntar, porque `/publicar` la sube para que GitHub la pruebe (`SKILL.md:80`). La excepción de `CLAUDE.md:70` (publicar sin esperar al cerrar una fase) no vale para las fases E (plan, sección 13), así que el hook no la respeta. Lo de desplegar en la nube sigue en el texto: su aviso queda para después | `.claude/settings.json`, `.claude/hooks/riesgo-alto.sh` |
| S20 | No se disfraza el navegador para saltarse a Google | nueva | 2 · 5 | Prueba que falla si el navegador cambia su agente de usuario en Windows. La única excepción es WKWebView en Mac, que se presenta como Safari solo para WhatsApp (plan, sección 5). Cambiarlo es decisión del dueño | `app/tests/permisos.rs` |
| S21 | El instalador no toca una carpeta del proyecto con git (`instalacion/ordenar.mjs:96-100`) | 2 · 3 (`test/instalacion.test.js`) | 2 · 3 | Igual, en el instalador de Manna rust | `app/` |
| S22 | Una actualización solo se instala si su firma es buena | nueva | 3 | El actualizador de Tauri lo exige y no se puede apagar | `app/tauri.conf.json` |
| S24 | No se usa `innerHTML` con datos (`.claude/rules/web.md:15`) | 4 | 2 | La revisión prohíbe `innerHTML` salvo en `web/modules/system/devices.js` (el SVG del QR) y `web/modules/system/conexion.js` (una constante), una lista que solo se achica. Con reglas sobre el texto no puede saber qué es «con datos» | `scripts/lib/codigo.mjs` |
| S25 | Nunca se vuelven a reemplazar por la API las variables de un sitio de la nube: borra las claves, que no se pueden leer para reenviarlas (`.claude/rules/nube.md:18`) | 4 | después | Sigue en el texto. Sin mecanismo por crear ahora: sería un hook «ask» sobre `hosting_nodejs_replace-environment-variables`, con el aviso de que borra las claves | `.claude/rules/nube.md` |
| S26 | Cada sitio de la nube lleva su clave de R2 de solo lectura, una por sitio, nunca la de subir (`.claude/rules/nube.md:28`) | 4 | después | Sigue en el texto. La crea y la pone el dueño en el panel: el asistente no ve las claves | `.claude/rules/nube.md` |
| S27 | Las vistas del navegador no navegan a `localhost`, `127.0.0.1`, `[::1]`, `manna.local` ni a la dirección del equipo, y no tienen extensiones (`docs/plan-escritorio-rust.md`, sección 5) | nueva | 2 · 3 | `on_navigation` rechaza esos destinos y las vistas se crean sin extensiones; `app/tests/permisos.rs` lo comprueba | `app/src/`, `app/tests/permisos.rs` |
| S28 | Una descarga nunca se ejecuta: solo se importan tipos reconocidos por su contenido (`docs/plan-escritorio-rust.md`, sección 5) | nueva | 1 · 2 | `on_download` guarda en la carpeta de Manna y solo ofrece Importar, por `ArchivoReconocido` | `app/src/`, `crates/manna-nucleo/src/archivos.rs` |
| S29 | El pase para seguir en otra dirección sin repetir el PIN es de un solo uso, caduca y solo lo recibe una pantalla ya ingresada (`docs/plan-escritorio-rust.md`, sección 8) | nueva | 1 · 2 | Tipo `Pase`, que se consume al usarse y solo nace de una sesión `Autorizado`. El contrato lo usa dos veces, lo usa vencido y lo pide sin sesión: las tres fallan | `crates/manna-nucleo/src/sesion.rs`, `contrato/api/sesiones.test.mjs` |

## El piso 1, primero

Estas piezas se diseñan antes del primer módulo, porque sostienen 39 reglas:

- **Un paquete por módulo**, con el mismo identificador que ya usa el contrato (`bible`, `order`, `media`…). Un módulo depende del núcleo y de nada más.
- **Cinco puertas únicas:** cuatro en su paquete (salir a internet, lanzar programas, abrir puertos y hablar con el sistema) y la del almacén, para escribir datos, en el núcleo (`crates/manna-nucleo/src/almacen.rs`).
- **Tipos que nacen validados:** `Origen`, `Autorizado`, `DesdeElEquipo`, `Pase`, `Permiso`, `Secreto`, `PantallaDeProyeccion`, `Referencia`, `Libro`, `RutaDentro`, `RutaDeOrigen`, `ArchivoReconocido`, `IdDeYouTube`, `CarpetaDeContenido`, `Argumentos`, `Puerto`, `Direccion`, `Entorno` y `Almacen<T>`.
- **Los de la red local:** `Evento`, que siempre lleva la revisión de su espacio; la cola de tamaño fijo de cada conexión; y la clave de un solo uso de cada orden.
- **Los del equipo:** `Medida` y `Ajuste`. Un ajuste no existe sin la medida que lo enciende.
- **Tres traits:** `Tipo`, que cumple todo lo que se proyecta; `Escritorio`, que es lo único que el servidor sabe de las ventanas; y `Sistema`, con una implementación para Windows y otra para Mac.
- **El mensaje de cada regla de clippy dice el arreglo**, no solo la prohibición. Clippy muestra el `reason` como nota. Por ejemplo, para `std::process::Command::new`: «Los programas se lanzan con `herramientas::lanzar(id, argumentos)`, que revisa que el programa esté y lo ata a Manna».

Los nombres son una propuesta. El criterio: carpetas y tipos de dominio en español, como los archivos más nuevos del servidor (`ventana.js`, `contenido.js`), y los identificadores del contrato tal como están hoy.

## La estructura de carpetas

Es la de la rama `app`. `main` no cambia (A31).

```
manna/
  CLAUDE.md  AGENTS.md  DESIGN.md  README.md  CHANGELOG.md
  package.json            la versión de Manna rust, y los guiones de pruebas en Node
  versiones.json          qué versión le toca a cada equipo; la edita el dueño
  Cargo.toml  Cargo.lock  el espacio de trabajo de Rust y sus reglas de clippy
  rust-toolchain.toml  rustfmt.toml  clippy.toml  deny.toml
  app/                    Tauri: lo único que conoce ventanas
    tauri.conf.json  Info.plist  entitlements.plist
    build.rs              sin órdenes propias; si un día hay una, con `AppManifest::commands`
    capabilities/         vacía: ninguna ventana con páginas por HTTP recibe permisos
    src/                  ventanas, pantalla completa, navegador, actualizador
    tests/permisos.rs  tests/versiones.rs
  crates/
    manna-nucleo/         estado, órdenes, permisos, sesiones, almacén, tareas, ajustes y tipos de dominio
    manna-borde/          puertos, certificado, manna.local, archivos por trozos, eventos
    manna-salida/         la única puerta a internet
    manna-herramientas/   ffmpeg, yt-dlp y DeckCraft: catálogo, descarga y lanzamiento
    manna-escritorio/     el trait `Escritorio` y su versión de mentira; pantallas, carpetas, dispositivos y cortafuegos; Windows y Mac; el único con unsafe. La implementación con ventanas está en `app/`
    modulos/              uno por módulo, con el identificador del contrato
      bible/ order/ projection/ layers/ media/ slides/ hymns/ web/ texts/ time/
      system/ users/
      browser/ files/     los nuevos del equipo principal
    manna-servidor/       junta el núcleo y los módulos; también corre sin ventanas, para las pruebas
  web/                    la única interfaz, sin compilación
  contrato/
    inventario.json       órdenes, permisos y rutas; las 14 de la nube, marcadas «después»
    pendientes-rust.json  lo que Manna rust aún no pasa; solo se achica
    metas.json            las metas y la ficha del equipo mínimo
    medidas/              lo medido en cada versión, con el equipo donde se midió
    dependencias.json     las dependencias directas de Rust aprobadas
    cultos.json           las horas de culto de cada iglesia, para no publicar entonces
    repositorio.test.mjs  la versión única, lo que no entra al repositorio y que `main` sigue quieta
    api/                  pruebas por HTTP y eventos, contra Manna web o contra Manna rust
    datos/                archivos de datos de la 1.73.2
    red/                  el banco de red: el intermediario de fallos y sus casos
    fidelidad/            el banco de fidelidad: la referencia de Manna web y la lista de graves
    arrancar.mjs          el único arnés que lanza un servidor en pruebas
  server/  instalacion/  test/   Manna web, como copia de lectura; el contrato arranca la de la etiqueta `v1.73.2`
  scripts/                pruebas en Chrome, auditoría y medición (`medir.mjs`)
  docs/  sitio/  Contenido/
  .github/workflows/      contrato.yml  escritorio.yml  dependencias.yml
  .github/CODEOWNERS
  .config/nextest.toml    tiempo máximo por prueba de Rust
  .githooks/              pre-commit y pre-push: lo que no puede depender de un hook de Claude Code
  .claude/                rules/  hooks/  skills/  settings.json
```

Lo que la estructura impide por sí sola:

- Solo `app/` depende de Tauri. Un módulo no puede abrir una ventana.
- Solo `manna-salida` tiene un cliente HTTP propio; el actualizador de Tauri trae el suyo, con su dirección en `tauri.conf.json` (S11), y las vistas del navegador y los programas lanzados salen a internet por su cuenta. Solo `manna-herramientas` lanza programas y solo `manna-borde` abre puertos.
- No hay paquete de la nube, del túnel ni de Drive, ni los módulos `internet` y `church`: en esta versión no existen (N28).
- No está `instaladores.yml`, el flujo de Manna web: se queda en `main` (N30).

## Las configuraciones por crear

Ninguna existe todavía. Se crean con la aprobación del dueño, una por cambio, cada una con su prueba.

| # | Archivo | Qué lleva |
| --- | --- | --- |
| 1 | `Cargo.toml` | El espacio de trabajo, la versión única y las reglas comunes: `unsafe_code = "forbid"`; `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `unreachable`, `unimplemented`, `dbg_macro` y `todo` como errores; y `disallowed_methods`, `disallowed_types` y `disallowed_macros` en «forbid», para que un `#[allow]` o un `#[expect]` en el código den error de compilación. El perfil de publicación, con `panic = "unwind"`. Un paquete con `lints.workspace = true` no puede quitar solo `unsafe_code`: `manna-escritorio` lleva su tabla `[lints]` completa, sin esa línea |
| 2 | `rust-toolchain.toml` | La versión de Rust, fijada |
| 3 | `clippy.toml` | `disallowed-methods`, `disallowed-types` y `disallowed-macros`, cada entrada con `reason` en español (clippy lo muestra como nota): lanzar programas, abrir puertos, leer el entorno, la hora del sistema, los clientes HTTP y los canales sin tope (A42). Solo cuando la función de reemplazo recibe los mismos argumentos, se agrega `replacement`, que clippy propone como arreglo y `cargo clippy --fix` aplica solo; si no, va solo `reason`, que dice cuál usar. Clippy busca el `clippy.toml` subiendo desde cada paquete: cada puerta (`manna-herramientas`, `manna-borde`, `manna-salida` y `manna-nucleo`, por el reloj, el entorno, las carpetas y el almacén) lleva el suyo, sin las entradas que necesita, y `crates/modulos/` lleva uno con la escritura de archivos (A6). `crates/manna-servidor/tests/capas.rs` falla si un paquete no hereda las reglas del espacio de trabajo o si aparece un `clippy.toml` fuera de esa lista. Clippy no admite reglas propias: lo que necesita contexto (como «dentro de una orden») pediría dylint |
| 4 | `rustfmt.toml` | El formato |
| 5 | `deny.toml` | Licencias compatibles con la AGPL-3.0, avisos de seguridad, orígenes permitidos y paquetes prohibidos (inferencia y audio del sistema, con `[[bans.features]]` del paquete `windows`). `[[bans.deny]]` de `tauri` con `wrappers` = el paquete de `app/` y los `tauri-plugin-*` aprobados; de `reqwest` y los demás clientes HTTP, con `wrappers` = `manna-salida` y `tauri-plugin-updater` (por nombre de paquete, no de carpeta). No aprueba una dependencia nueva una por una: eso lo hace `contrato/dependencias.json` |
| 6 | `.config/nextest.toml` | Tiempo máximo por prueba |
| 7 | `app/tauri.conf.json` | Sin objeto global de Tauri; la versión leída de `package.json`; el actualizador con su clave pública |
| 8 | `app/capabilities/` | Vacía: ninguna ventana con páginas por HTTP recibe permisos, y `app/tests/permisos.rs` falla si aparece uno |
| 9 | `app/Info.plist` y `app/entitlements.plist` | Las frases de permiso de macOS y lo que pide la firma |
| 10 | `.github/workflows/contrato.yml` | Windows y Mac, por Manna web y por Manna rust: formato, clippy, `cargo deny check`, pruebas, contrato, banco de red, banco de fidelidad, revisión de `web/`, auditoría rápida y búsqueda de secretos, como red final (S9) |
| 11 | `.github/workflows/escritorio.yml` | Compilar, firmar y publicar sin marcar la versión como la última (N30), en un entorno que aprueba el dueño, con las acciones fijadas y solo con ejecutores normales (N29). Exige el banco de red (A46) y la medida en el equipo mínimo (N31), y comprueba la regla del cortafuegos tras instalar (A45) |
| 12 | `.github/workflows/dependencias.yml` | `cargo-deny` cada día, solo para los avisos de seguridad nuevos |
| 13 | `.github/CODEOWNERS` y la protección de `main` | El dueño aprueba los cambios en `versiones.json`, `contrato/datos/`, `contrato/metas.json`, `contrato/fidelidad/conocidas.json`, `contrato/dependencias.json`, `deny.toml`, los `Cargo.toml`, `crates/manna-salida/` y `app/capabilities/`. Las comprobaciones son obligatorias para fusionar, y la protección contra el push de secretos va encendida. **Solo sirve si el asistente no es el dueño:** hoy trabaja con la cuenta del dueño (`CLAUDE.local.md`), que administra el repositorio, y `/publicar` sube directo a `main` sin pull request (`.claude/skills/publicar/SKILL.md:86`). GitHub no deja que el autor apruebe su propio pull request, y el salto de administrador y la aprobación de un entorno por la API quedan en manos del mismo token. La salida firme: el asistente trabaja con una cuenta de máquina sin permisos de administración, `/publicar` pasa a pull request y el entorno de `escritorio.yml` lleva «Prevent self-review». Una cuenta más de GitHub es gratis (N29). Mientras eso no exista, el piso 5 de N19, N28 y S18 es un hook con «ask» (que solo corre en Claude Code) más el texto |
| 14 | `contrato/` | El inventario, la lista de pendientes, las metas, las dependencias directas aprobadas, los datos de ejemplo de la 1.73.2 y el arnés |
| 15 | `scripts/lib/codigo.mjs` (reglas nuevas) | Sin Tauri en `web/`, `innerHTML` solo en su lista (S24), sin `alert` ni `confirm`, `fetch` y `EventSource` solo en `api.js` y su lista (A13 y A40), `localStorage` solo en `prefs.js` y su lista (A1), `.play()` y `.pause()` fuera de los tipos de contenido (A17), capas entre módulos, sin emojis, sin direcciones de internet, sin colores sueltos y solo las carpetas aprobadas de `web/vendor/` (N7) |
| 16 | `.claude/settings.json` | Los hooks de abajo y la negativa a leer los archivos de claves, como ya pasa con las sesiones (hoy solo `Read(./data/sesiones.json)`). Negar Read no frena un `cat` por Bash: hace falta el sandbox o un hook que lo niegue (S9) |
| 17 | `.claude/hooks/rust-al-editar.sh` | Al editar un `.rs`: formato y clippy de ese paquete, y el error de vuelta al asistente |
| 18 | `.claude/hooks/contrato-congelado.sh` | Frena editar los datos de ejemplo de la 1.73.2 (A19) y la referencia del banco de fidelidad (N34) |
| 19 | `.claude/hooks/contenido-fuera.sh` y `sin-letras-reales.sh` | Frenan añadir contenido con derechos, letras reales y pasajes de las 13 biblias con derechos; buscan las letras y las biblias en la carpeta principal (N14) |
| 20 | `.claude/hooks/riesgo-alto.sh` | Pide confirmación («ask») solo antes de `git push … :main`, de `gh release create` y de editar `versiones.json` (S19 y N19). Busca secretos antes de `git commit` y niega un `cat` de los archivos de claves (S9). La rama se sube sin preguntar. Los avisos de la nube (N26 y S25) quedan para después |
| 21 | `.claude/hooks/bitacora.sh` y `diseno.sh` | La bitácora: al empezar (SessionStart) muestra las últimas entradas, y al parar (Stop) devuelve el aviso si hay commits nuevos y la bitácora no cambió, salvo con `stop_hook_active` (A27). Y el aviso de `DESIGN.md` al editar `web/` |
| 22 | `.claude/rules/rust.md` | Corto: solo lo que pide juicio al escribir Rust |
| 23 | `scripts/medir.mjs` y `contrato/medidas/` | Mide las metas antes de publicar y anota en qué equipo midió (N17 y N31) |
| 24 | El paso de horario en `/publicar`, con los cultos en `contrato/cultos.json` | Se niega en las horas de culto, salvo que el dueño confirme (N18) |
| 25 | `contrato/repositorio.test.mjs` | La versión única (A25), lo que no entra al repositorio (N13), que `main` sigue igual a la 1.73.2 en su código (A31), los flujos sin ejecutores de pago (N29), PowerPoint fuera (N33), los nombres (E14) y, si queda algún guion fijo, que no toque el volumen (N8) |
| 26 | `.githooks/pre-commit` y `.githooks/pre-push`, con `core.hooksPath` | Las pruebas antes de cada commit (A33) y el control de letras y biblias (N14), con cualquier asistente. El de push se niega a subir la rama `app` a `main` (A31) |
| 27 | `.claude/hooks/esperas.sh` | Frena un `pgrep -f` dentro de un bucle de Bash (A36) |
| 28 | `versiones.json` y `app/tests/versiones.rs` | Qué versión le toca a cada equipo. La prueba: un equipo sin nombre no recibe nada, y ninguno baja de versión solo (N19) |
| 29 | `contrato/red/` | El banco de red: el intermediario que corta, calla, demora, pierde paquetes y cambia de dirección, y los nueve casos del plan, sección 8 (A39 a A46) |
| 30 | `contrato/fidelidad/` | El banco de fidelidad: lo que da Manna web por diapositiva, como referencia, y `conocidas.json`, la lista de graves, que solo se achica (N34). Las presentaciones reales no entran al repositorio: solo las fabricadas y las huellas de las reales |

El hook de hoy, `.claude/hooks/pruebas-servidor.sh`, sigue: corre la revisión del código al editar `server/`, `web/`, `scripts/` o `test/`.

## Lo que sale de `CLAUDE.md`

Cada línea sale cuando su mecanismo existe y pasa, no antes. Los números son los del `CLAUDE.md` de esta rama, mirados el 2026-12-03.

| Línea | Qué dice | A dónde baja | Qué queda en el texto |
| --- | --- | --- | --- |
| 15 | Leer `DESIGN.md` antes de tocar una pantalla | Hook al editar `web/` (E7) | Nada |
| 16 | Leer las últimas entradas de la bitácora y añadir la suya | Los hooks SessionStart y Stop (A27) | Nada, cuando existan los dos hooks; hasta entonces, la línea entera |
| 25 | `MANNA_SIN_VENTANA=1` es obligatorio en pruebas | En Manna rust, con `MANNA_DATA` puesto, la proyección no se abre salvo con `MANNA_CON_VENTANA=1`; a Manna web se lo pone el arnés (A24) | La línea entera mientras alguien arranque Manna web sin el arnés: `probar-chrome.mjs`, `auditar-responsive.mjs`, `demo.mjs` y el servidor de prueba a mano |
| 36 | Servidor sin dependencias | `deny.toml` (S17) | La descripción del stack de Manna rust |
| 37 | Los programas externos, solo por `server/core/tools.js` | Tipo y clippy (A4) | La lista de programas |
| 38 | `web/` sin framework ni compilación | La revisión del código (A14) | La descripción |
| 45 | Red local sin internet, y la primera versión solo local | La puerta de salida y la lista de paquetes (N1, S11 y N28) | Una frase: el culto no depende de internet |
| 46 | Las dependencias aprobadas, una por una | `contrato/dependencias.json` (las directas aprobadas, que una prueba compara con `cargo metadata`), `deny.toml` y el catálogo de programas (S17 y S10) | Una frase: las aprueba el dueño |
| 47 | La revisión del equipo nunca bloquea | El contrato (N2) | Nada |
| 48 | Lo que nunca entra al repositorio | `.gitignore`, prueba y hooks (N13 y N14) | Una frase |
| 49 | Buscar solo en la Reina-Valera 1960 | El contrato (N6) | Nada |
| 50 | El volumen es el de Manna | `deny.toml` y la revisión de los guiones fijos (N8) | La línea entera mientras exista Manna web; para Manna rust, nada |
| 51 | Sin modelos de lenguaje | La lista de dependencias directas aprobadas y `codigo.mjs` con las carpetas permitidas de `web/vendor/` (N7) | Una frase: sin modelos de lenguaje |
| 53 | Los nombres: Manna web, Manna rust y Manna | La prueba del repositorio (E14) | La línea entera: decidir cuándo «la app» confunde pide juicio |
| 54 | El equipo principal es Windows | Integración continua obligatoria y el trait `Sistema` (N9) | Nada |
| 55 | Nada instalado antes | La prueba de humo del instalador (N10) | Nada |
| 56 | La proyección, solo en una segunda pantalla | Un tipo (N3) | Nada |
| 57 | PIN desde dispositivos remotos | Un tipo y el contrato (N4) | Nada |
| 58 | Todo lo nuevo entra como módulo | Paquetes y prueba de capas (A2) | Nada |
| 59 | Todo se puede añadir al Orden | Un trait (N11) | Nada |
| 60 | Celulares, tabletas y la versión de computador | La auditoría, corriendo sola (N12) | Media línea que lleva a `DESIGN.md` |
| 67 | Los minutos máximos de cada prueba larga | Los tiempos en las pruebas y en GitHub (A22) | «Quien lanza una prueba la vigila» |

**Lo que se queda**, porque pide juicio o decisión: qué es Manna, el mapa de dónde vive cada regla (este documento), los comandos, el idioma (línea 52) y la forma de trabajar (líneas 64 a 66 y 68 a 71).

## El piso 5: lo que decide el dueño

- **Decide:** las decisiones del plan (`docs/plan-escritorio-rust.md`, sección 14), cambiar una meta, añadir un destino de internet, abrir algo de la nube, aceptar una licencia o una dependencia directa nueva, abrir un permiso de Tauri y contratar cualquier cosa.
- **Cómo se le hace cumplir:** con CODEOWNERS y la protección de `main` (configuración 13), que solo sirven cuando el asistente trabaja con una cuenta de máquina sin permisos de administración. Hasta entonces, su sí es un hook con «ask», que solo corre en Claude Code, más el texto.
- **Piden su sí cada vez:** publicar una versión, aprobarla para una iglesia en `versiones.json`, pasar el equipo de una iglesia a Manna rust, subir algo a `main` y usar las claves de firma.
- **Lo que solo él puede hacer:** medir en el equipo mínimo, correr la lista del banco de red en equipos de verdad, probar el instalador en un equipo limpio y revisar la lista de graves de las presentaciones.
- **La evidencia que acompaña cada cambio:** el contrato pasando por Manna web y por Manna rust en Windows y en Mac, el tamaño de la lista de pendientes, las metas medidas en el equipo mínimo, el banco de red, el banco de fidelidad y, si toca una pantalla, las capturas de la auditoría.

## Lo que no se pudo comprobar

- Ninguna configuración se creó ni se probó: los mecanismos son propuestas.
- El piso de hoy de cada regla sale de leer las pruebas y el código. No se corrió `npm test` para confirmar que cada prueba citada pasa.
- Los dos bancos (red y fidelidad) no existen todavía: los crea la fase E2 del plan. Hasta entonces, las reglas N34 y A39 a A46 no tienen quién las haga cumplir.
- Si un flujo publicado desde la rama `app` puede comprobar cuál es la última versión de GitHub sin más permisos que los suyos (N30).
- Cuántos casos viejos romperían las reglas nuevas de `web/` de colores sueltos y `Date.now()`: por eso entran con una lista que solo se achica. Los de `localStorage`, `fetch`, `.play()`, `.pause()` e `innerHTML` ya se contaron y están en sus filas (A1, A13, A17 y S24).
- `cargo-deny` 0.22.2 es del 2026-11-27 (https://docs.rs/crate/cargo-deny/latest); la lista de licencias compatibles con la AGPL-3.0 está por hacer.

## Fuentes

Leídas el 2026-12-02 y el 2026-12-03.

- Clippy muestra el `reason` como nota y, con `replacement`, propone el cambio como arreglo que se aplica solo: `clippy_config/src/types.rs:144-157` de rust-clippy (rama master, último cambio del archivo el 2026-10-16) · https://doc.rust-lang.org/clippy/lint_configuration.html
- Tauri: las órdenes de `invoke_handler` valen en todas las ventanas y vistas sin `AppManifest::commands`: https://v2.tauri.app/security/capabilities/ · desde la 2.12.0 se rechazan las que llegan de un origen remoto (PR 15266, fusionado el 2026-05-04; `crates/tauri/src/webview/mod.rs:2234` de la etiqueta tauri-v2.13.0): https://github.com/tauri-apps/tauri/pull/15266
- `gh release create --latest=false` publica una versión sin marcarla como la última: ayuda del programa `gh` de este equipo, leída el 2026-12-03.
- GitHub Actions, gratis en repositorios públicos con los ejecutores normales (sin fecha; leída el 2026-12-03): https://docs.github.com/en/billing/managing-billing-for-your-products/about-billing-for-github-actions
