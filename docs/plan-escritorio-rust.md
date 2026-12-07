# Manna rust: plan de la primera versión, solo local

Fecha: 2026-12-03 · Rama `plan-rust`, creada desde `main` en la 1.73.2 · Rehecho tras las **decisiones 82 a 85** de `docs/PLAN.md`, que ajustan la 81, y corregido con una revisión a ciegas de 72 hallazgos, comprobados uno por uno. Este documento no cambia código. Las reglas que lo acompañan están en `docs/piramide-reglas.md`.

**Los nombres** (decisión 83): **Manna web** es la de hoy, con Node y navegador, en la 1.73.2. **Manna rust** es la app nativa de este plan. **Manna**, a secas, es el proyecto.

**Ruta ODD:** grande · riesgo medio mientras se construye, porque ninguna iglesia deja Manna web, y alto en la última fase, que toca sus equipos y sus datos · en una rama propia (`app`), con `main` quieta en la 1.73.2 · cada fase se revierte con `git revert`, y cada iglesia vuelve al icono de Manna web, que abre los mismos datos · E1 y E2 cerradas; E3 y E4 cerradas el 2026-12-05 y E5 el 2026-12-06, cada una salvo lo que dice su cierre · siguiente paso: E6, cuando el dueño la apruebe.

## En corto

- **Camino: directo en Rust.** No hay etapa con Node dentro de Manna rust. Manna web queda como referencia: las pruebas del contrato la arrancan y comparan.
- **La primera versión es solo local.** La nube, preparar desde casa, el túnel, R2 y Drive salen de este plan y pasan a la sección «Después».
- **El orden busca un producto usable pronto:** primero se proyecta la Biblia desde un celular, después se endurece la red, luego lo que suena, las presentaciones, el navegador y el explorador.
- **Tres varas de medir, antes que el código de cada módulo:** el contrato contra Manna web, el banco de red (cortar la red a propósito) y el banco de fidelidad de las presentaciones, que reutiliza lo ya medido.
- **El equipo mínimo es la vara, no el techo:** un Core i7 de 9.ª generación con 8 GB y gráfica integrada. Lo que haya que ajustar se ajusta según lo que mida cada equipo.
- **Dónde se prueba** (decisión 84): casi todo en el Mac de desarrollo; lo que depende de Windows y las medidas del mínimo, en el PC de Leidy; de vez en cuando, en la iglesia, sin quitar Manna web.
- **Sin costos nuevos y, por ahora, sin firma** (decisión 85): GitHub para compilar, publicar y aprobar versiones. Manna rust sale sin firmar en Windows y en Mac, y el instalador explica los avisos.

## 0. Decisiones ya tomadas

No se vuelven a preguntar. Las abiertas están en la sección 14.

| # | Decisión | De dónde |
| --- | --- | --- |
| T1 | Manna pasa entera a una app nativa para Windows y Mac. Manna web no sigue creciendo en paralelo | Decisión 81 |
| T2 | **La primera versión es solo local.** Sincronizar con la nube, preparar desde casa, el túnel de Cloudflare, R2 y Drive se hablan después | Decisión 82 |
| T3 | **Sin costos nuevos:** ningún servidor nuevo ni suscripciones. Solo Hostinger, que ya se paga, y lo gratuito | Decisión 82 |
| T4 | **Las iglesias siguen en Manna web 1.73.2 hasta que Manna rust esté lista.** Las instalaciones que no conocemos se quedan en su versión | Decisión 82 |
| T5 | **Camino directo en Rust**, con Tauri 2 y las pantallas de hoy (`web/`). Manna web es la referencia del contrato y puede servir de andamio en desarrollo | Decisión 83 |
| T6 | Los celulares siguen manejando el culto desde el navegador, por la red local. Su app nativa es futura | Decisión 81 |
| T7 | Manna rust es muy robusta, rápida y fácil de usar, y funciona bien en cualquier computador | Decisión 82 |
| T8 | En el equipo principal corre a pantalla completa con todo adentro: navegador que guarda sesiones, explorador de archivos y dispositivos externos | Decisión 81 |
| T9 | **PowerPoint sale.** Todo se convierte con DeckCraft, también Keynote, sin dañar ni desordenar la presentación. La fidelidad no se promete: se mide | Decisión 82 |
| T10 | **El dueño aprueba la versión de cada iglesia**, sin servidor | Decisión 82 |
| T11 | Si el servidor se cae, Manna rust avisa y ofrece reabrir. No se reabre sola | Decisiones 77 y 82 |
| T12 | En el navegador del equipo de la iglesia entran cuentas de cualquier persona. Se conserva «Cerrar todas las sesiones» | Decisión 82 |
| T13 | Las fases 54 a 58 del plan general (`docs/PLAN.md`) se hacen dentro de Manna rust, sobre las mismas pantallas | Decisión 83 |
| T14 | El motor del navegador en Mac, qué hacer si Google bloquea el ingreso y las metas se deciden con la tabla de E1 | Decisión 82 |
| T15 | **El equipo mínimo:** Intel Core i7 de 9.ª generación, 8 GB de memoria y la gráfica integrada. Es la vara de medir, y no recorta el desempeño, las funciones ni las animaciones en equipos más potentes | Decisión 83 |
| T16 | El banco de fidelidad de las presentaciones ya se hizo para Manna web: se reutiliza, sin pedir presentaciones nuevas | Decisión 83 |
| T17 | **Dónde se prueba:** la mayoría, en el Mac de desarrollo con pantalla externa. El PC de Leidy, que es el equipo mínimo y tiene permiso, solo para lo que dependa de Windows y para medir. De vez en cuando, en la iglesia, cuando el dueño decida y sin quitar Manna web. Las presentaciones reales las entrega el dueño al llegar a E2 | Decisión 84 |
| T18 | **La firma se aplaza:** por ahora Manna rust sale sin firmar, en Windows y en Mac. SignPath y la exención de Apple quedan para después (P1 y P2, decididas por ahora) | Decisión 85 |

## 1. Lo medido y lo estimado

**Medido el 2026-12-02 y el 2026-12-03**, con órdenes de lectura sobre esta rama y con `GET /api/ping` a los cuatro sitios:

| Qué | Valor |
| --- | --- |
| Versión de cada sitio de la nube (2026-12-02) | `pruebas` 1.73.2 · `admin` 1.73.2 · `central` 1.73.1 · **`nv` 1.71.1** |
| `server/` de Manna web | 82 archivos, 14.985 líneas, 798.942 bytes |
| Órdenes | 99 distintas. Quedan fuera de esta versión 14: las 9 del superadministrador, las 3 de la nube y las 2 de la conexión por internet. `order.dismissConflict` sí entra, aunque nació con la sincronización (`server/modules/order/index.js:427`): cierra avisos que ya pueden estar en los datos de una iglesia |
| Rutas | 62 (`app.route(` en `server/`). De ellas, 25 son solo de la nube: las de `/api/nube/`, las dos de Drive y `POST /api/session/alta` (`server/modules/users/index.js:20`). Entran 37. **Corregido en E2:** son 68 con las 4 del núcleo (`router.route`) y 2 más de un bucle; entran 39 y quedan 29 «después» (`test/contrato/inventario.json`) |
| Lo que no se pasa a Rust en esta versión | La automatización de PowerPoint (unas 466 de las 626 líneas de `server/modules/slides/powerpoint.js`), la nube (`cloud`, `church`, `super`, `sync`, `r2` y Drive) y el túnel (`internet`) |
| Lo que sí pasa de `powerpoint.js` | Qué es una presentación, los tamaños y la cola de conversión, que también usa DeckCraft (`server/modules/slides/powerpoint.js:30-44` y `:482-626`) |
| Tipos de contenido registrados con `app.kind` | 16: 13 con nombre fijo en 8 módulos y 3 registrados en un bucle (`server/modules/media/library.js:305-306`) |
| Líneas del centro que llaman a un tipo con `describe` o `resolve` | 23, todas síncronas. Con los demás métodos son 37, y solo `step` es asíncrono (`server/modules/projection/index.js:226`) |
| `web/` sin `vendor/` | 13.266 líneas de JavaScript y 249.769 bytes de CSS |
| Pruebas de Manna web | 41 archivos, 8.759 líneas. Al menos 37 importan `../server` directamente: prueban a Node por dentro |
| Pruebas de presentaciones | 1.026 líneas en cuatro archivos (`test/deckcraft.test.js`, `test/diapositivas.test.js`, `test/fuentes.test.js` y `test/keynote.test.js`) |
| El traductor de Keynote, que pasa a Rust | 1.174 líneas en cuatro archivos (`keynote.js`, `iwa.js`, `grafico.js` y `pptx.js`) |
| La copia de DeckCraft (`delosriosmedia/deckcraft`) | Pública, con las dos licencias del original (MIT y Apache 2.0). Trae el mismo programa de órdenes (`apps/deckcraft-cli`). Dos versiones: `manna-web-0.12.0-2` (2026-10-29) y `manna-web-0.12.0-3` (2026-10-30) |
| El DeckCraft original (`storytold/deckcraft`) | Va por la 0.20.0 (2026-11-28). Manna web convierte con la 0.10.0 |

**Contado por encima, sin depurar:** unas 80 referencias de un módulo a servicios de otro (hay 98 menciones de `services.` en `server/modules`, contando las propias).

**Medido antes por el proyecto**, y útil como punto de partida:

- En la nube, Manna web abre su puerto en unos 0,2 s (`.claude/rules/nube.md:13`).
- Las 14 biblias en memoria pesan unos 106 MB (`.claude/rules/arquitectura.md:155`).
- En el culto simulado de 10 minutos de la fase 53: 215 diseños por minuto en el control y 20,6 KB de datos por pantalla y minuto (`docs/ESTADO.md:393`).
- Los 613 himnos son video H.264 a 1080p (`docs/PLAN.md:28`).
- Lo medido de las presentaciones está en la sección 10.

**No se midió**, porque el encargo no dejaba arrancar servidores ni abrir navegadores: arranque, memoria, latencia, tamaño de los instaladores, cómo se portan WebView2 y WKWebView, y nada en el equipo mínimo. Todo número de esas cosas en este documento es **propuesto** y lo dice. Los mide E1. **E1 los midió el 2026-12-03**: lo del equipo mínimo está en la sección 9, y el detalle, en `prueba-e1/RESULTADOS.md` de la rama `prueba/app-nativa`.

## 2. Qué cambió con las decisiones 82 a 85

- **Sale la etapa con Node adentro.** Ya no hace falta el puente entre Node y la parte nativa ni el borde intermedio: nada llega a una iglesia hasta que todo está en Rust.
- **Sale la nube.** Sus sitios siguen como están, y las iglesias siguen sincronizando con ellos mientras usen Manna web.
- **Entran tres temas:** la red local robusta (sección 8), el equipo mínimo como vara de medir (sección 9) y las presentaciones sin PowerPoint, con lo ya aprendido (sección 10).
- **Cambia qué es la referencia.** El contrato corre contra Manna web 1.73.2, que no cambia, y contra Manna rust.
- **Se fija dónde se prueba** (decisión 84): sección 13.
- **La firma se aplaza** (decisión 85): sección 12, y lo de conseguirla, en la 16.

### `main` se queda quieta en la 1.73.2

Las instalaciones de Manna web leen de `main`, y por eso Manna rust no puede crecer ahí:

- Una instalación sin nube lee la versión de `package.json` de `main` (`server/modules/system/versions.js:11`) y baja la etiqueta de esa versión (`instalacion/windows/instalar.ps1:33` y `:146`).
- Un instalador de Manna web, abierto por primera vez, baja `main` entero (`instalacion/windows/instalar.ps1:24`, `Instalar Manna en Mac.command:22`) y copia todo ese árbol como el programa (`instalacion/ordenar.mjs:171-176`).
- Si Manna rust cambiara `web/` en `main`, una instalación nueva de Manna web quedaría con el servidor de la 1.73.2 y unas pantallas que piden órdenes que no tiene.
- Las portadas de la nube bajan los instaladores de la última versión de GitHub (`server/modules/cloud/index.js:121-122`).

Por eso:

1. **Manna rust vive en la rama `app`.** `main` no cambia de código: `server/`, `web/`, `instalacion/` y la versión de `package.json` siguen en la 1.73.2.
2. **Las versiones de Manna rust no se marcan como la última** en GitHub. Así las portadas siguen entregando el instalador de Manna web.
   - En la rama `app` se quita el flujo `instaladores.yml`: se dispara al publicar cualquier versión (`.github/workflows/instaladores.yml:10-12`) y le adjuntaría los instaladores de Manna web a una versión de Manna rust. GitHub corre el flujo que está en la etiqueta de la versión, no el de `main`.
   - Además, una versión publicada por un flujo con su clave automática no dispara otros flujos.
3. En la rama `app`, `server/` queda como referencia de lectura mientras se pasa cada módulo. Las pruebas no usan esa copia: arrancan Manna web desde la etiqueta `v1.73.2`.
4. **Una sola cosa de Manna rust necesita estar en `main`:** el flujo diario de avisos de seguridad. GitHub solo corre los flujos con horario, y los que se lanzan a mano, desde la rama principal. Es un archivo en `.github/`, que no toca el programa, y lo decide el dueño (Q11). Los demás flujos se disparan al subir cambios o una etiqueta, que sí funcionan desde `app`.

## 3. Lo que hoy depende del sistema operativo

Es lo que Manna rust reemplaza con piezas nativas. Manna web lo resuelve casi siempre lanzando un guion fijo de PowerShell o de `osascript`.

| Tema | Cómo lo resuelve Manna web | Dónde | En Manna rust |
| --- | --- | --- | --- |
| **Pantallas** | Un programa por consulta, cada 5 s | `server/modules/projection/display.js:10-41`, `server/modules/projection/index.js:44` | Lista y avisos del sistema, sin lanzar nada |
| **Ventana de proyección** | Chrome o Edge en kiosco, con perfil propio; se reabre si se cae | `server/modules/projection/launcher.js:13-36`, `server/modules/projection/ventana.js:3-5` y `:23-45` | Una ventana propia en la segunda pantalla |
| **Página en su propia ventana** | Otro Chrome; las flechas, por el protocolo de depuración | `server/modules/projection/index.js:488-518`, `server/modules/projection/launcher.js:38-66` | Una vista web en la ventana de proyección (o una ventana hija sin bordes sobre ella), con un perfil aparte, sin sesiones y sin órdenes nativas. Las flechas: en Windows, `CallDevToolsProtocolMethod("Input.dispatchKeyEvent")` de WebView2, que no abre ningún puerto; en Mac, un `NSEvent` de teclado enviado a esa vista. Es código nativo dentro de `app/` |
| **PowerPoint** | PowerShell y COM en Windows; AppleScript y PDF en Mac; el pase en vivo, solo en Windows | `server/modules/slides/powerpoint.js:48-481` | Sale (T9). Todo va por DeckCraft |
| **ffmpeg, yt-dlp, Node.js para YouTube y DeckCraft** | Se buscan en carpetas habituales; un binario por sistema; lo descargado se abre con el `tar` del sistema. Para YouTube, yt-dlp necesita un intérprete de JavaScript: Manna web le da el Node que la mueve o, en Windows, baja uno propio | `server/core/tools.js:61-79`, `:125-144` y `:215-227`, `server/core/install.js:66-73`, `server/modules/media/youtube.js:62-65` y `:244-246` | Igual, con un catálogo en Rust. **Manna rust no trae Node:** el «Node.js para YouTube» se baja siempre, también en Mac, con su huella |
| **Prioridad de procesos** | Prioridad baja; se congela en Mac y se reinicia en Windows; un vigilante de Node | `server/modules/media/convert.js:12-16` y `:93-108`, `server/core/vigia.js:1-15` | Un grupo de procesos que muere con Manna rust |
| **Cerrar un programa con sus hijos** | En Windows, `taskkill` con todo el árbol: yt-dlp abre una segunda copia | `server/core/tools.js:435-437` | El mismo grupo de procesos |
| **Codificador de video** | El de la gráfica, distinto en cada sistema, y si no, el de siempre | `server/modules/media/clips.js:92-95` | Igual |
| **Archivos ocupados y nombres con tilde** | Reintenta si otro programa tiene el archivo un momento (pasa en Windows); compara los nombres en una sola forma de escribir las tildes | `server/core/storage.js:36-39`, `server/modules/hymns/index.js:145-146` | Igual, en el almacén y al leer carpetas |
| **Abrir el navegador y reabrirse** | Abre el control en el navegador del sistema; al reiniciar, lanza otra copia suya | `server/app.js:53-59` y `:155-157` | No abre navegador: tiene su ventana. Reabrirse es del propio programa |
| **Inicio** | Un `.bat` y PowerShell oculto; en Mac, un guion de bash | `instalacion/abrir-windows.bat:5-15`, `Instalar Manna en Mac.command:177-199`, `server/app.js:67-99` | El propio programa, con una sola copia |
| **Instaladores** | Un `.exe` de C# con PowerShell dentro; un `.pkg` con un guion. Sin firmar | `instalacion/windows/Instalar.cs:28`, `scripts/instalador-mac.mjs:21-31`, `README.md:102-105` | En Windows, el NSIS de Tauri; en Mac, la `.app` en un `.dmg` (E10) |
| **Actualización** | Abre el instalador de la carpeta; la versión anterior queda guardada | `server/modules/system/versions.js:85-101`, `instalacion/ordenar.mjs:171-197` | Actualizador con firma propia, solo a la versión que el dueño aprobó (sección 12) |
| **Rutas de datos** | `carpetas.json` junto al programa; carpeta oculta si hay OneDrive o iCloud | `server/app.js:34-48`, `instalacion/ordenar.mjs:101-102` | Las mismas carpetas, sin mover nada (sección 11) |
| **Letras** | Lee las carpetas de letras de cada sistema y las de Office; instala las que faltan en la carpeta del usuario y, en Windows, las apunta en HKCU con `reg add`; en Mac abre el Finder | `server/modules/slides/fuentes.js:45-56`, `:149`, `:190-195` y `:312-316` | Igual desde Rust. En Mac, leer la carpeta de Office puede pedir un permiso (sin comprobar) |
| **Otros** | Leer texto de una imagen, elegir carpeta y abrir la carpeta de contenido en el Explorador o el Finder | `server/modules/bible/ocr.js:33-61`, `server/modules/system/contenido.js:66-68` y `:90-94` | API del sistema |

**No dependen del sistema, pero también se reescriben**, con paquetes de Rust: `manna.local` (`server/modules/system/mdns.js`), el certificado propio (`server/core/cert.js:7-14`) y `http` y `https` en un mismo puerto (`server/core/listener.js:45-64`).

## 4. Cómo queda Manna rust

- **Un solo programa y un solo proceso.** Tauri pone las ventanas y dentro corre el servidor de Rust. El mismo servidor también arranca sin ventanas, para las pruebas.
- **Una sola interfaz.** `web/` se sirve por HTTP a tres clientes: la ventana principal, la ventana de proyección y los celulares de la red. Es la misma carpeta y sigue sin compilación. Las ventanas cargan siempre `http://127.0.0.1:<puerto>`, nunca `localhost`: en Windows `localhost` va primero a `::1`, donde en Central contestaba Holyrics (`server/app.js:61-63`).
- **La interfaz no llama a Tauri.** Lo que necesita del equipo (abrir una pestaña, listar una carpeta) lo pide al servidor con una orden, y el servidor se lo pide a la parte nativa por una interfaz propia. Así ninguna pantalla existe dos veces.
- **Lo nuevo es solo del equipo principal.** El navegador, el explorador y los dispositivos se ofrecen si la conexión es del equipo (en Manna web, `ctx.isLocal`, `server/core/router.js:274-275`), y además con el Host de Manna (sección 5, regla 3). Un celular no los ve. Por eso los lugares, los dispositivos y el historial no van en el estado compartido, que se emite a todos los dispositivos (`server/core/store.js:3`): viajan en un espacio que el tiempo real solo envía a las conexiones del equipo. Manna web ya filtra espacios por sesión (`server/core/realtime.js:55-61`); aquí el filtro es por conexión.
- **La clave del arranque.** El explorador y apagar Manna rust solo los puede pedir la ventana principal:
  - Al crear esa ventana, Manna rust la abre en una dirección de un solo uso, que le deja una cookie con la clave de ese arranque (`HttpOnly` y `SameSite=Strict`) y la lleva a `/control`.
  - La clave no queda en la dirección ni la ve JavaScript, así que `web/` sigue sin llamar a Tauri. Como es una cookie, viaja sola también al pedir una miniatura.
  - Otro navegador del mismo equipo no la tiene. Las vistas del navegador integrado tampoco: usan otro perfil.
  - En pruebas, el arnés fija la clave al lanzar el servidor sin ventanas y la manda en sus peticiones. En Manna web, apagar solo pide ser el equipo y administrador (`server/modules/system/index.js:321-325`), y así apaga la prueba en Chrome (`scripts/probar-chrome.mjs:260-268`): ese guion pasa a mandar la clave.
- **Si algo se cae (T11).** Una orden que falla no tumba nada: responde un error y el servidor sigue. Si una parte del servidor se detiene, la ventana principal lo dice y ofrece «Reabrir Manna»; no se reabre sola. Al volver, lo que estaba al aire se recupera si pasaron menos de 15 minutos, como en Manna web (`.claude/rules/arquitectura.md:149`).
- **Lo que no entra en esta versión:** las pantallas de la nube, la conexión por internet y PowerPoint. Sus botones no se muestran: `web/` se adapta en E3.

## 5. El navegador integrado

Pestañas web dentro de la ventana de Manna rust, en el equipo principal. Cada pestaña es una vista web hija, colocada en el hueco que le deja la interfaz. La barra de direcciones, las pestañas, el historial y las descargas los dibuja `web/`, como un módulo más.

### El motor

- **Windows: WebView2**, que es Chromium (el motor de Edge). Viene con Windows 11 y está en casi todos los Windows 10, pero Microsoft pide comprobarlo al instalar. El instalador de Tauri lo comprueba y, si falta, lo baja y lo instala (`webviewInstallMode` por defecto, `downloadBootstrapper`): solo en ese caso la instalación necesita internet. No se suma el `offlineInstaller`, por su peso (unos 127 MB).
- **Mac: dos caminos.** WKWebView, el motor de Safari, que no es Chromium y funciona con Tauri 2 estable. O CEF (Chromium) con `tauri-runtime-cef`, el motor oficial del equipo de Tauri, que hoy está en alfa (3.0.0-alpha.7, 2026-11-06) y solo funciona con Tauri 3. El paquete de enlace, `cef`, también es del equipo de Tauri (158.0.0+158.0.6, del 2026-11-27), y CEF sumaría unos 200 MB (estimado). CEF no resuelve lo de Google: su ayuda nombra a CEF entre lo que puede bloquear.
- **Recomiendo WKWebView en Mac.** El equipo de la iglesia es Windows (`CLAUDE.md:54`). Como T8 pide un navegador basado en Chromium, usar WKWebView en Mac es una excepción para el Mac, y la decide el dueño en P3.

- **Los navegadores hechos en Rust no lo reemplazan (decisión 89, revisados el 2026-12-03).** Servo 0.8.0 no tiene MSE (issue 22416), trae IndexedDB y los service workers apagados, y WhatsApp Web se queda en «Cargando tus chats» (issue 47893). Moli y Obscura no tienen ventana: son para agentes de IA. Tab es una versión previa a la alfa, solo para Mac y Linux. **Zephium** (`zephium-browser/Zephium`, MPL-2.0) hace lo mismo que Manna rust, Rust sobre WebView2 y WebKit, y sirve de referencia para las pestañas y el bloqueo de anuncios.

### Varias vistas web en una ventana, hoy en Tauri

- Existe: `Window::add_child` con `WebviewBuilder`.
- **Sigue detrás de la marca `unstable`.** La documentación de Tauri 2.13.0 dice que `WebviewBuilder` está «disponible solo con la función `unstable` del paquete». La API puede cambiar entre versiones.
- Tuvo fallos: en la 2.0.5 `add_child` no funcionaba y se corrigió después. Hay otros abiertos, sin comprobar con la 2.13 (sección 17).
- **Plan A:** vistas hijas, con la versión de Tauri fijada exacta. **Plan B:** una ventana sin bordes con la principal como dueña (`parent`), colocada sobre el mismo hueco. Usa API estable. En Mac se mueve con la principal. En Windows solo queda encima de ella y se oculta y se cierra con ella: Manna rust la recoloca cada vez que la principal cambia de tamaño, de posición o de pantalla. E1 prueba el A y, si falla, el B, también en Windows.

### Sesiones, perfil, historial y descargas

- **Perfil propio y fijo con `profile_identifier`**, aparte del de la interfaz. Así una sesión de Google no se mezcla con la de Manna. En Windows pide WebView2 101 o más nuevo: con uno anterior se ignora sin avisar, así que Manna rust comprueba la versión. En Mac pide macOS 14 o más nuevo; en un Mac anterior no se ofrece el navegador integrado. Los dos requisitos van en los del programa.
- **Dónde vive el perfil:** en la carpeta local del programa (`%LOCALAPPDATA%\<identificador>` en Windows; `~/Library` en Mac), fuera de `datos/`: así no lo sincroniza OneDrive ni entra en los respaldos.
- **Las sesiones se guardan.** WebView2 guarda en esa carpeta las cookies, el almacenamiento de los sitios, el historial, las descargas y el autorrelleno, y no la borra sola al desinstalar (documentación de Microsoft, del 2026-06-26). Al desinstalar en Windows, las sesiones solo se borran si se marca la casilla de borrar los datos: el desinstalador de Tauri borra entonces `%APPDATA%\<identificador>` y `%LOCALAPPDATA%\<identificador>`. Al actualizar no se tocan (`installer.nsi:647-663` de tauri-v2.13.0).
- **De quién son las cuentas (T12).** Entran cuentas de cualquier persona. El equipo principal entra sin PIN como administrador (`.claude/rules/arquitectura.md:14`), así que lo que quede abierto (Gmail, Drive, WhatsApp) queda al alcance de quien se siente ahí. Por eso:
  - La barra del navegador muestra siempre «Cerrar todas las sesiones» y dice si hay sesiones guardadas. Ajustes lo repite.
  - Al apagar Manna rust se pregunta si se cierran. Si se cerró sin preguntar (un corte de luz, apagar Windows), lo recuerda al abrirse.
  - **«Cerrar todas las sesiones» cierra las pestañas y vacía el perfil entero:** las cookies, el almacenamiento de los sitios (ahí vive WhatsApp Web, no en las cookies), la caché, el autorrelleno y el historial. Si hace falta, se borra y se rehace la carpeta del perfil.
  - El autorrelleno y el guardado de contraseñas van apagados (`IsGeneralAutofillEnabled` e `IsPasswordAutosaveEnabled` de WebView2; el primero viene encendido), y los sitios no pueden mostrar notificaciones.
  - Si las sesiones se cierran solas al cambiar de día lo decide el dueño (Q10).
- **El historial lo lleva Manna rust.** WebView2 lo guarda, pero Tauri no da su lista. Se apunta cada página (dirección, título y hora) cuando termina de cargar, con un tope. Sirve igual en Mac.
- **Las descargas** llegan por `on_download`, al pedirse y al terminar. Van a una carpeta de Manna, se ven como tareas y ofrecen «Importar», por el mismo camino que una subida: el archivo se reconoce por su contenido (`.claude/rules/servidor.md:15`).
- **Las ventanas emergentes** se deciden en `on_new_window`. Si la petición trae tamaño o posición (como las ventanas de ingreso con Google), se abre con `NewWindowResponse::Create` en una ventana sin bordes del mismo perfil, creada con `window_features(features)` como pide su documentación, para no cortar el vínculo con la página que la abrió. Si aun así se corta desde una vista hija, se prueba `NewWindowResponse::Allow`. Lo demás (un enlace con `target=_blank`) se niega y se abre como pestaña. E1 prueba los casos en Windows y en Mac.

### Google: su política y cómo se prueba primero

- **La política vigente.** La ayuda de Google dice que puede impedir el ingreso desde navegadores que «están integrados en otra aplicación», y a quien usa Chromium Embedded Framework le pide pasarse a OAuth en el navegador (página sin fecha, con pie de 2026, leída el 2026-12-02).
- Desde el 2021-09-30 Google bloquea las solicitudes de OAuth desde vistas web integradas, con el error `disallowed_useragent`. El anuncio (2021-06-29) nombra Android WebView y WKWebView. No nombra WebView2.
- **Qué significa.** Iniciar sesión en Google dentro de Manna rust no está garantizado. Puede funcionar hoy y dejar de hacerlo sin aviso. Encontré informes en foros de bloqueo en WebView2, y otros de que el bloqueo no es parejo.
- **Cómo se prueba primero, en E1**, con una cuenta de prueba y sin cambiar el agente de usuario:
  1. Entrar a `accounts.google.com` en una vista hija con perfil fijo, en Windows.
  2. Abrir YouTube y Drive, cerrar el programa, abrirlo y ver que la sesión sigue.
  3. Usar «Iniciar sesión con Google» en un sitio de terceros, que abre una ventana emergente.
  4. Repetirlo en Mac.
  5. Repetirlo a la semana.
- **Si Google lo bloquea, el plan B es no pelear:** para Google se abre un Chrome o Edge de verdad, con un perfil propio de Manna, a pantalla completa sobre Manna rust y con un botón para volver. Es lo que Manna web hace con la página aparte (`server/modules/projection/launcher.js:13-36`), sin el puerto de depuración, porque Google también rechaza navegadores manejados por un programa. Es la decisión P4.
- **Lo que no se hace:** disfrazar el navegador para saltarse el bloqueo. Va contra la política y se rompe solo.

### WhatsApp Web

- Admite Chrome 100, Edge 100, Firefox 115, Safari 15 y Opera 86 en adelante (centro de ayuda de WhatsApp, abierto el 2026-12-02).
- WebView2 se presenta como Edge, así que entra en la lista. WKWebView necesita presentarse como Safari: es la única excepción a «no disfrazar el navegador», y solo para WhatsApp. Las dos cosas se comprueban en E1.
- La sesión vive en el almacenamiento del perfil: con perfil fijo, sigue vinculada al reabrir.
- Los archivos recibidos son descargas: se pueden importar.
- Las llamadas con cámara y micrófono quedan fuera de la primera versión.

### Reglas de seguridad del navegador

1. Sus vistas **no reciben ninguna orden nativa.** Manna rust no registra órdenes propias (`invoke_handler`), porque la interfaz no llama a Tauri: las que se registran valen en todas las ventanas y vistas, sea cual sea su etiqueta (guía de capacidades de Tauri). Si algún día hiciera falta una, `build.rs` la declara con `AppManifest::commands` y ninguna capacidad nombra las vistas del navegador ni lleva `remote`. Tauri va fijado en una versión que rechaza las órdenes que llegan de un origen remoto (desde la 2.11.1, del 2026-05-06, PR 15266; el plan fija la 2.13).
2. **Perfil separado** del de la interfaz.
3. **Una página de fuera no puede dar órdenes a Manna.** Manna web rechaza las órdenes con origen `null` o de otro sitio (`server/core/router.js:281`), pero no mira la cabecera Host. Una página que haga apuntar su dominio a 127.0.0.1 (DNS rebinding) pasa esa regla y entra como el equipo principal, administrador sin PIN (`server/core/sessions.js:150`). Por eso, en Manna rust una petición solo cuenta como del equipo si además su Host es de Manna: `127.0.0.1`, `localhost`, `[::1]`, `manna.local` y sus sufijos, o una dirección del equipo, con o sin puerto. Lo demás se trata como un dispositivo de la red y pide PIN. El explorador y apagar piden además la clave del arranque (sección 4). El contrato lo prueba con un POST desde 127.0.0.1 con un Host ajeno. Además, esas vistas no navegan a `localhost`, `127.0.0.1`, `[::1]`, `manna.local` ni a la dirección del equipo.
4. Sin extensiones y **sin puerto de depuración**.
5. Una descarga nunca se ejecuta: solo se importan tipos conocidos.

## 6. El explorador de archivos y los dispositivos externos

Dos piezas, solo en el equipo principal:

- **Lugares, discos y favoritos:** Escritorio, Documentos, Descargas, Imágenes y Videos; todo almacenamiento externo (memorias USB, SSD y discos por USB o Thunderbolt, tarjetas SD: no solo lo que `sysinfo` marca como extraíble, pedido del dueño el 2026-12-06); y las carpetas que la persona marca como favoritas. El disco del sistema no se ofrece entero. No van en el estado compartido (sección 4): la ventana principal los recibe en un espacio que solo se envía a las conexiones del equipo, y avisa cuando se conecta uno.
- **El explorador:** recorrer carpetas, ver miniaturas, elegir varios archivos e importarlos a Medios, Diapositivas, Biblias o letras.

### Con qué se hace

| Necesidad | Paquete o API | Nota |
| --- | --- | --- |
| Leer carpetas y archivos | La biblioteca estándar de Rust | Sin paquete |
| Discos y memorias: nombre, punto de montaje, espacio y si es extraíble | `sysinfo` 0.40.5 (`Disk::is_removable`) | Solo por consulta: no avisa |
| Avisar cuando cambia una carpeta abierta | `notify` (versión por fijar) | También sirve para vigilar `/Volumes` en Mac |
| Aviso de conexión en Windows | `WM_DEVICECHANGE` con `DBT_DEVICEARRIVAL`, o `CM_Register_Notification` (Windows 8 en adelante, sin ventana), con el paquete `windows` | Documentación de Microsoft |
| Aviso de conexión en Mac | `DARegisterDiskAppearedCallback` y su par de desaparición, con `objc2-disk-arbitration` 0.3.2 | Documentación de Apple |
| La ventana de abrir del sistema, de reserva | `tauri-plugin-dialog` | Ya muestra discos y memorias |

**Cómo detectar que se conecta o desconecta algo: empezar simple.** Una consulta cada 2 s con `sysinfo`, comparada con la anterior. Es barata, porque no lanza ningún programa, y es igual en los dos sistemas. Los avisos del sistema entran después, si la medición lo pide. Expulsar un dispositivo desde Manna rust queda fuera de la primera versión.

### Permisos de macOS

- Manna rust va fuera de la tienda y sin caja de arena. Aun así, macOS pide permiso la primera vez que toca el Escritorio, Documentos, Descargas, un volumen extraíble o uno de red.
- Cada permiso lleva su frase en `Info.plist` (Apple la marca como opcional pero muy recomendable): `NSDesktopFolderUsageDescription`, `NSDocumentsFolderUsageDescription`, `NSDownloadsFolderUsageDescription`, `NSRemovableVolumesUsageDescription` y `NSNetworkVolumesUsageDescription`, todas desde macOS 10.15 (comprobado en la documentación de Apple el 2026-12-02).
- Lo que la persona elige en la ventana de abrir del sistema, arrastra o abre desde Finder no pide permiso aparte.
- No se pide «Acceso total al disco».
- **Sin firma de Apple, macOS vuelve a pedir estos permisos después de cada actualización.** Reconoce una app por su firma, y la que lleva Manna rust por ahora cambia con cada versión (sección 12).
- En Windows no hay avisos. Ojo con OneDrive: leer un archivo que solo está en la nube lo descarga. Por eso no se hace miniatura de esos archivos (los marca el atributo `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`): se ve su icono, y se descargan solo al importarlos.

### Reglas del explorador

1. **Solo desde la ventana principal.** Sus órdenes, y también sus rutas de lectura (listar una carpeta, una miniatura), piden que la conexión sea del equipo, con el Host de Manna, y la clave del arranque (sección 4). Desde la red o sin la clave responden 403. En Manna web, una ruta de lectura no pasa por la comprobación de origen (`server/core/router.js:276` y `:281`): aquí la cubre la cookie.
2. **Fuera de las carpetas de Manna, solo lee.** Importar es copiar: una memoria se va a desconectar.
3. **Nunca muestra la carpeta de datos de Manna ni el perfil del navegador,** aunque queden dentro de un lugar: ahí están las sesiones y las claves.
4. Lo importado pasa por el mismo camino de una subida: se reconoce por su contenido y respeta el tope de tamaño.
5. Las miniaturas se sirven solo de los lugares listados, sin seguir enlaces que salgan de ellos, como ya hace `serveFrom` (`server/core/router.js:247-253`).

## 7. La pantalla completa y la proyección

- **La ventana principal** arranca a pantalla completa en la pantalla principal. **La de proyección**, a pantalla completa en la segunda. Sin segunda pantalla no se abre: la regla sigue (`CLAUDE.md:56`).
- **En Tauri:** `fullscreen`; `set_fullscreen_on_monitor`, que existe desde la 2.12.0 (2026-09-26) y recibe la posición de la pantalla; y, en Mac, `set_simple_fullscreen`, que no crea un Espacio aparte.
- **La segunda pantalla:** el fallo de macOS al abrir una ventana en la segunda pantalla (issue 12167) se arregló en tauri 2.11.0. Sigue abierto uno de Windows (issue 11307, reportado con tauri 2.0.2 y sin confirmar en la 2.13): pedir pantalla completa al crear la ventana no funcionaba en una pantalla secundaria. Por eso la ventana de proyección se crea primero y después se lleva a su pantalla con `set_fullscreen_on_monitor`. E1 lo prueba en los dos sistemas, con las dos ventanas a la vez.
- **«Sin salir de ella» no es bloquear el equipo.** Se puede cambiar de programa y salir de la pantalla completa desde Ajustes. Manna rust no reemplaza el escritorio ni esconde nada del sistema.
- **Los cambios de pantalla** (conectar o quitar el proyector): Tauri no los avisa, así que la app mira las pantallas cada 2 s, y al instante cuando se pulsa Encender o Apagar (`rust/app/src/pantallas.rs`, E3). Manna web consulta cada 5 s.
- **Con tres pantallas o más**, la proyección va a la primera que no es la principal, como en Manna web (`server/modules/projection/display.js:55-58`). La app ya usa la pantalla que diga `projection.display.screen` en los ajustes, si está conectada y no es la principal, pero todavía nada la elige.
- El navegador y el explorador viven en la ventana principal. Nunca en la de proyección, salvo la página que va en su propia ventana (sección 3), con su perfil aparte.

## 8. La red local, hecha para no perderse

Es el objetivo del dueño: todo el control remoto va por la red local, y la conexión no se pierde.

### Cómo funciona en Manna web

| Pieza | Qué hace | Dónde |
| --- | --- | --- |
| **Tiempo real** | Un flujo de eventos por pantalla (`GET /api/events`). Al conectar manda quién es, **el estado completo** y un latido | `server/core/realtime.js:64-79` |
| **Latido** | Cada 10 s. El cliente da la conexión por muerta a los 25 s sin oír nada, y lo revisa cada 5 s | `server/core/realtime.js:10` y `:101-103`, `web/core/api.js:168` y `:242` |
| **Reconexión** | El navegador reintenta solo a los 1,5 s; si da la conexión por cerrada, el cliente reintenta a los 2 s. Siempre el mismo intervalo | `server/core/realtime.js:72`, `web/core/api.js:233-236` |
| **Volver de un corte** | Al volver a la página se reconecta si lleva 12 s sin noticias. Al cambiar de red se reconecta ya, y repite a los 2 s si no llegó nada | `web/core/api.js:259` y `:266-276` |
| **El celular dormido** | Un video mudo en bucle mantiene la pantalla encendida, porque por `http` el navegador no da Wake Lock. Donde sí lo da, también se pide | `web/core/despierto.js:3-5` y `:15` |
| **Órdenes** | Un `POST` que espera hasta 25 s y no se repite solo. En la pantalla «En vivo» del celular, un botón que lleva 2 s sin respuesta avisa: «Manna aún no contesta» | `web/core/api.js:64` y `:71`, `web/modules/envivo/toques.js:13` y `:125-130` |
| **Servidor y conexiones** | Escribe a cada conexión sin mirar si lo anterior salió, y solo sabe que una se fue cuando el sistema la cierra | `server/core/realtime.js:19-21` y `:80` |
| **`manna.local`** | Hecho a mano, anunciado por cada tarjeta de red, con 60 s de memoria; se revisa cada 10 s y se rehace si cambia la red | `server/modules/system/mdns.js:11` y `:239-245`, `server/modules/system/index.js:12` y `:196-198` |
| **Varias tarjetas** | Se ordenan por probabilidad (las virtuales y las VPN, al final). La primera va en el QR; las demás, plegadas | `server/modules/system/network.js:5-36`, `web/modules/system/devices.js:55` |
| **Entrada por QR** | Un solo código, con la dirección numérica. Si el celular entiende `manna.local`, la página se pasa sola al nombre antes de pedir el PIN | `web/modules/system/devices.js:19` y `:34`, `web/core/upgrade.js:9-21` |
| **Cambio de dirección** | La sesión es una cookie atada a la dirección: si el equipo cambia de IP, el celular que entró por número vuelve a escanear y a escribir el PIN | `.claude/rules/arquitectura.md:130`, `docs/ESTADO.md:273` |
| **Puertos y certificado** | El 80 o, si está ocupado, del 8000 en adelante; con el 80 se abren además el 8000 y el 443. `http` y `https` por el mismo puerto, con certificado propio de 825 días | `server/core/app.js:20-24`, `:30-31` y `:214-217`, `server/core/cert.js:17`, `server/core/listener.js:45-64` |
| **PIN** | Cinco errores bloquean esa dirección 60 s y ese usuario 15 minutos. La cookie dura un año | `server/core/sessions.js:7-10` y `:177` |
| **Cortafuegos** | Windows pregunta la primera vez, y el instalador avisa de permitirlo en redes privadas | `instalacion/windows/instalar.ps1:222`, `README.md:171` |

Lo que ya está bien y se conserva: el estado completo al reconectar, el QR con la dirección numérica, que por ella un celular hace todo el camino, el orden de las tarjetas de red y el bloqueo del PIN.

### Qué mejora Manna rust

1. **Reconexión con espera creciente.** Al primer error, el cliente cierra su conexión y lleva él los reintentos: 0,25 s, 0,5 s, 1 s y 2 s como tope, cada uno con un poco de azar. La espera vuelve a cero en cuanto llega el saludo del servidor. Así treinta celulares no golpean a la vez cuando vuelve el enrutador. Los atajos de hoy se conservan: al volver a la página y al cambiar de red, se intenta ya.
2. **El estado completo al volver, comprobable.** Se conserva. Se le suma un número de revisión por espacio, que viaja en cada evento: el cliente sabe si se perdió algo y las pruebas pueden comparar lo que ve la pantalla con lo que tiene el servidor.
3. **Latido más corto, en los dos sentidos.** Cada 5 s, y la conexión se da por muerta a los 11 s sin oír nada: así se avisa antes de 12 s desde el corte aunque el último latido llegara justo antes. El servidor también lo nota: si no puede escribirle a una conexión en 10 s, la suelta. En Manna web, un celular que se fue sigue contando como conectado hasta que el sistema cierra su conexión.
4. **Un cliente lento no frena a los demás.** Cada cambio de estado lleva el estado entero de su espacio (`server/core/realtime.js:60`), así que para una conexión atrasada basta guardar el último de cada espacio. Los demás avisos (el saludo, el latido, la sesión vencida y los de compartir una pestaña, `server/core/realtime.js:114-118`) son pocos y van en su propio cupo, sin juntarse. La cola de cada conexión queda acotada y la memoria no crece con un celular dormido.
5. **Una orden no se aplica dos veces.** Cada orden lleva una clave de un solo uso que pone `web/core/api.js`. Si la respuesta se pierde en un corte, la pantalla pregunta al volver si esa orden se hizo, en vez de dejar a la persona adivinar. Resuelve el pendiente N1-5-1 (`docs/PLAN.md`, sección 11). **Nunca se guardan órdenes para mandarlas después:** un «Siguiente» que llega tarde es peor que uno que no llega.
6. **Celulares que duermen el wifi.** Al volver a la vista, la pantalla se marca como «sin confirmar» de inmediato y apaga «Siguiente» hasta que llega el primer evento; si el último latido tiene más de 7 s, reconecta ya. Se conserva el video mudo que mantiene la pantalla encendida. Sin comprobar: cuánta batería gasta.
7. **Varias tarjetas de red.** Los cambios de red se notan en un segundo: Manna rust mira las tarjetas cada segundo (no hay avisos del sistema portables sin dependencias nuevas, y mirar es barato), rehace el anuncio de `manna.local` si cambian las redes reales y el QR se pone al día. Con dos redes reales (cable y wifi), «Dispositivos» muestra un QR por red, con el nombre de la tarjeta.
8. **Si la dirección cambia, la pantalla busca la otra.** La página guarda las direcciones del servidor. Si la suya deja de contestar 10 s, prueba las otras con `GET /api/ping` y, si contesta el mismo Manna, ofrece seguir ahí. **En la dirección nueva pide otra vez el nombre y el PIN, como hoy** (decisión 91). Se descartó por ahora un pase de un solo uso para no repetir el PIN: sería una credencial más en la página, que hoy no guarda ninguna (`server/core/sessions.js:177`), y la única excepción a «una orden de otro sitio se rechaza» (`server/core/router.js:281`). Se puede sumar después si en la práctica estorba.
9. **`manna.local` es un atajo, no un requisito.** Ya es así en Manna web. Lo nuevo es la prueba con el nombre apagado.
10. **La regla del cortafuegos.** El instalador de Tauri instala para el usuario, sin permiso de administrador, y así las actualizaciones tampoco lo piden. Crear la regla sí lo pide: se hace con una sola orden elevada, al instalar, y Windows muestra su aviso de permiso una vez (decisión Q2). Como la regla va por la ruta del programa, que no cambia al actualizar, no se repite. Al abrirse, Manna rust revisa que la regla exista y que la red esté como privada; si no, lo dice en «Dispositivos» con el paso para arreglarlo. En Mac, el cortafuegos del sistema hay que encenderlo a mano; encendido, deja pasar solas a las apps firmadas por una autoridad reconocida, y a Manna rust, que por ahora no lleva esa firma, le pregunta. Sin comprobar: si vuelve a preguntar tras cada actualización.
11. **Una prueba de conexión para quien instala.** Desde un celular, «Probar la conexión» mide durante 30 s la ida y vuelta y si el flujo se corta, y dice en una frase si la wifi sirve para el culto.

### Cómo se prueba, cortando la red a propósito

**El banco de red** corre en GitHub, en Windows y en Mac. Pone un intermediario entre las pantallas y el servidor, que puede cortar, dejar de pasar datos sin cerrar (lo que hace un wifi dormido), demorar, perder paquetes y cambiar de dirección. Tiene dos tandas:

- **La corta, en cada cambio:** los casos breves, con pantallas de verdad en un Chrome sin ventana, como ya hace la prueba del cambio de IP (`.claude/rules/pruebas.md:28`).
- **La larga:** el culto largo y las 50 pantallas (`scripts/banco-red-larga.mjs`). Las 50 son conexiones ligeras, no 50 Chrome: un ejecutor gratuito de GitHub no los aguanta. **Decisión del dueño (2026-12-05):** lo que busca depende de cuántos cortes y órdenes hay, no del reloj. Por eso, al cerrar cada fase y antes de cada versión, va la **acelerada** en el Mac (`BANCO_ACELERADO=1`, 15 min: una orden cada 2 a 4 s y un corte cada 10 a 20 s); y la de **2 horas** corre sola cada lunes en un Windows de GitHub (`.github/workflows/banco-semanal.yml`, en `main`), sin ocupar los equipos del dueño.

| Caso | Qué se le hace | Qué tiene que pasar | Tanda |
| --- | --- | --- | --- |
| Wifi dormido | 30 s sin pasar datos, sin cerrar | La pantalla dice «sin conexión» antes de 12 s, vuelve antes de 3 s y queda igual al servidor | Corta |
| Enrutador reiniciado | Se cortan 50 pantallas a la vez | Todas vuelven, sin reintentar a la vez, y «Siguiente» sigue dentro de su meta | Larga |
| Servidor reabierto | Se mata el servidor con algo al aire y se abre de nuevo | Las pantallas vuelven solas y lo que estaba al aire sigue | Corta |
| Orden en pleno corte | «Añadir al orden» justo antes de cortar | Queda una vez, y la pantalla dice si se hizo | Corta |
| Página congelada | El navegador congela la página y la despierta | Marca «sin confirmar» y vuelve antes de 2 s | Corta |
| Cambio de dirección | El servidor pasa a otra dirección | La pantalla lo encuentra antes de 15 s y no pide PIN | Corta |
| Sin `manna.local` | El nombre apagado | Un celular entra por QR y maneja el culto | Corta |
| Red mala | 300 ms de demora y 1 % de pérdida | Nada se desordena; «Siguiente» llega | Corta |
| Culto largo | 2 horas con fallos al azar cada pocos minutos | Ninguna pantalla queda distinta del servidor y la memoria no crece | Larga |

**Medido en E2 contra Manna web 1.73.2** (`node scripts/banco-red.mjs`, 2026-12-05; el PC de Leidy dio lo mismo que el Mac, en 215 s):

- **Wifi dormido:** avisa a los 29,6 s, por su vigilante de 25 s sin oír nada; la meta es 12 s. Al volver, queda igual al servidor.
- **Orden en pleno corte:** si se pierde la respuesta, Chrome reenvía la petición solo y **la orden queda dos veces**, sin ningún aviso. Es lo que arregla la clave de cada orden (E4).
- **Orden con la red dormida:** a los 25 s avisa «Puede que se haya hecho»; la orden no llega.
- **Servidor reabierto:** las pantallas vuelven a los 0,1 s de contestar el servidor, y lo que estaba al aire sigue.
- **Página congelada:** no marca «sin confirmar»; al despertar queda igual.
- **Cambio de dirección:** no busca la nueva, sigue con la vieja.
- **Red mala:** nada se desordena; cada orden tarda unos 0,6 s, pero la página tarda de 13 a 25 s en cargar.
- **Sin medir:** el PIN tras cambiar de dirección (el intermediario entra desde el mismo equipo), un celular real y el apagado ordenado.

**En equipos de verdad**, antes de cada versión que vaya a una iglesia, con el PC de Leidy y celulares reales: apagar el wifi del celular 30 s, bloquear la pantalla 2 minutos, reiniciar el enrutador con un himno al aire, y pasar el equipo de cable a wifi.

## 9. El equipo mínimo, vara de medir

### El equipo (T15 y T17, decididos)

**Intel Core i7 de 9.ª generación, 8 GB de memoria y la gráfica integrada.** Ahí se miden las metas. **El PC de Leidy es ese equipo** (decisión 84) y hay permiso para usarlo: se mide en él al cerrar cada fase que tenga metas y antes de cada versión que vaya a una iglesia, no en cada cambio. Una máquina virtual no sirve para el video, porque no tiene esa gráfica.

Lo demás que pide Manna rust:

| | Requisito | Por qué |
| --- | --- | --- |
| Sistema | Windows 10 de 64 bits (22H2) o Windows 11 | WebView2 viene con Windows 11 y está en casi todos los Windows 10 |
| Disco | 15 GB libres (propuesto) | El himnario completo ocupa unos 6 GB (`docs/PLAN.md:1051`), y un solo video puede pesar hasta 8 GB (`docs/ESTADO.md:33`) |
| Pantallas | Dos salidas de video | La proyección va en la segunda |
| Mac | macOS 12 o más nuevo; el navegador integrado, desde macOS 14 | Sección 5 |

### Metas en el equipo mínimo

**Aprobadas por el dueño el 2026-12-05 (decisión 90, P10)**, con dos condiciones:

1. **Las pestañas del navegador que no están delante se duermen.** En el PC de Leidy cada pestaña viva suma de 300 a 700 MB, y con el Chrome de Leidy abierto quedaban 0,8 GB libres. La meta de las tres pestañas se mide con ellas dormidas (E7).
2. **El arranque se mide otra vez cuando exista Manna rust** (E3, en el PC de Leidy). En E1, unos 6 s de los 8 s del control eran el Node de Manna web, que Manna rust no tendrá. Si no llega a la meta, decide el dueño.

Se guardan en un archivo y se miden antes de cada versión que vaya a una iglesia. La columna «Medido en E1» es del PC de Leidy (2026-12-03), con la app de prueba y Manna web de andamio, salvo donde dice Mac (un M3 Pro, que no es el equipo mínimo).

| Meta | Cómo se mide | Medido en E1 | Manna rust en el equipo mínimo |
| --- | --- | --- | --- |
| Ventana visible tras el clic | Cronómetro del programa | 4,5 s en frío; 0,4 s en caliente | 1 s o menos |
| Control usable, en frío | Marca en la interfaz | 10,3 s en frío; 7,8 y 8,2 s en caliente, unos 6 s de ellos del Node de Manna web. Estimado para Manna rust: unos 2 s. Mac: Manna web, 1,76 s | 2 s o menos (condición 2) |
| «Siguiente»: del toque a la proyección pintada, en el mismo equipo | Marca en las dos ventanas, percentil 95 | Sin medir. Mac, servidor de juguete: una orden vuelve como evento en 0,65 ms | 50 ms o menos |
| «Siguiente» desde un celular por wifi | Igual | Sin medir | 150 ms o menos |
| Memoria en reposo, con control y proyección | Suma del sistema | Unos 520 MB, con la tira y una pestaña: WebView2 426 MB y Manna web 90 MB. Mac: Manna web 464 MB; la app de prueba 225 MB | 600 MB o menos |
| Memoria del servidor, sin contar las vistas | Su parte del proceso | Manna web, 90 MB. Mac: Manna web 58 MB; el servidor de juguete 2 MB | 80 MB o menos |
| Un himno a 1080p al aire, con el control abierto | Cuadros perdidos, de `getVideoPlaybackQuality` | 0,34 % (1 min, en WebView2). Mac: Chrome 0,08 %; WebKit 2,2 %, y 0 % con el arreglo del reproductor (rama `video-sync`) | Menos del 0,5 % |
| Procesador con un himno al aire | Un minuto | Sin medir | 30 % o menos |
| Procesador en reposo | Un minuto sin nada al aire | Sin medir | 2 % o menos |
| Buscar en la Biblia | Tiempo de respuesta, percentil 95 | Sin medir | 30 ms o menos |
| Con tres pestañas del navegador abiertas | Las metas de «Siguiente» y de video | Cada pestaña viva suma de 300 a 700 MB. Con WhatsApp vinculándose, WebView2 llegó a 1,2 GB y quedaba 1 GB libre | Se siguen cumpliendo, con las que no están delante dormidas (condición 1) |
| Volver de un corte de red | Banco de red | Manna web, con el wifi dormido: 29,6 s en notarlo y vuelve al momento (PC de Leidy; en Mac, 29,5 s) | 3 s o menos |
| Tamaño del instalador | Archivo | La app de prueba, sin servidor: 3,4 MB, y 3,2 MB instalada. El instalador de Manna web baja Node.js (36 MB, `server/core/tools.js:138`) y el programa | 25 MB o menos |

**Medido en E3 con Manna rust, sin ventanas** (PC de Leidy, 2026-12-05):

- **Arranque del servidor:** 1,4 s en frío y 64 ms en caliente. La meta del control usable (2 s) pide además la ventana: sin medir.
- **Memoria del servidor:** de 38 a 41 MB. Meta, 80 MB: **se cumple**.
- **«Siguiente» en el servidor:** de 3 a 4 ms en el percentil 95. La meta (50 ms) va del toque a la proyección pintada: falta la parte de las ventanas.
- **Buscar en la Biblia** (medido el 2026-12-05 con lo de E4, sin ventanas, en la RVR1960): percentil 95 de 4,3 ms en 100 búsquedas (mediana 2,8 ms). Meta, 30 ms: **se cumple**. La memoria del servidor con dos biblias cargadas, 42 MB; el arranque, 2,1 s la primera vez desde una carpeta nueva.
- **Con la app de Tauri en el PC de Leidy** (2026-12-05, en su sesión, en ventana y sin segunda pantalla, con permiso del dueño):
  - **Ventana visible:** 0,33 s la primera vez, y 0,28 y 0,36 s después. Meta, 1 s: **se cumple**.
  - **Control usable** (la página conectada): 4,6 s la primera vez, 3,7 s y 2,8 s después. Meta, 2 s: **no se cumple**. El dueño decidió mantener la meta y buscar cómo bajarlo (2026-12-05): es la parte 1 de E5.
  - **Memoria con el control abierto:** 220 MB privados (36 de la app con el servidor dentro y 184 de sus seis procesos de WebView2); 355 MB de conjunto de trabajo. Meta con control y proyección, 600 MB; la proyección no se midió porque no había segunda pantalla.
  - **«Siguiente» desde un celular por wifi** (el iPhone del dueño, por cable con `safaridriver`): de la orden a ver el cambio en el propio celular, mediana 23 ms y percentil 95 de 25 ms en 20 toques. Meta, 150 ms: **se cumple**. Del toque a la proyección pintada no se pudo medir sin segunda pantalla.
- **Con la segunda pantalla de verdad** (PC de Leidy, 2026-12-06, la app compilada por GitHub, escuchando solo en `127.0.0.1`): la proyección se abre sola en la segunda pantalla (1920 × 1080 a escala 1,5), a pantalla completa. **Ventana visible:** 0,39 s (meta 1 s: se cumple). **«Siguiente» del control a la proyección pintada:** mediana 4 ms, percentil 95 de 6 ms y máximo 16 ms en 20 pasos (meta 50 ms: se cumple). **Memoria con control y proyección:** 350 MB privados (15 de la app y 335 de sus 8 procesos de WebView2) y 569 MB de conjunto de trabajo (meta 600 MB: se cumple). «Apagar» cierra la ventana de la proyección y «Encender» la vuelve a abrir en la segunda pantalla. El control usable, 3,55 s (meta 2 s, para E10). Aun escuchando solo en `127.0.0.1`, Windows preguntó por el cortafuegos (el anuncio de `manna.local` usa otro puerto): para E10, que la regla la cree el instalador.

Lo que sigue sin medir se mide con Manna rust en el PC de Leidy, al cerrar la fase que lo construye: lo que quedó de E3 (arriba), la red en E4 y el procesador con un himno en E5.

**Regla:** una versión no llega a una iglesia si empeora una meta más de un 10 %, salvo que el dueño apruebe cambiar la meta.

### El mínimo es la vara, no el techo

- **Nada se recorta para todos.** Ninguna función, animación o efecto se apaga por defecto para cumplir una meta. En un equipo más potente todo va encendido y rinde más.
- **Cada equipo se ajusta por lo que mide.** Manna rust mide mientras corre (cuadros perdidos, tiempo de cada cuadro, memoria libre) y ajusta solo lo que ese equipo no alcanza. Al abrirse, sin nada al aire, solo mira la memoria y lo que el equipo dice de sí.
- **Cada ajuste tiene su medida y su aviso.** Ajustes dice qué está ajustado y por qué, y deja forzarlo.
- **Ningún ajuste salta por un cuadro suelto.** Se enciende solo si su medida falla de forma sostenida, y se apaga con otro umbral, más holgado, para no ir y venir en pleno culto. Una presentación nunca pasa a imágenes a mitad de una animación: se decide al abrirla o entre diapositivas.
- **Las cifras son propuestas** y las fija con medidas la fase que construye cada ajuste: más del 1 % de cuadros perdidos durante 5 s, para el video; diez cuadros seguidos de más de 33 ms, para el cristal, sea cual sea la frecuencia de la pantalla; menos de 500 MB libres durante 10 s, para las pestañas.

| Qué puede ajustarse | Con todo encendido | Cuándo se ajusta en un equipo | Qué hace entonces | Fase |
| --- | --- | --- | --- | --- |
| El video de fondo en el control | El control dibuja la proyección de fondo, con el video | Si la proyección pierde cuadros con los dos videos corriendo | El fondo del control pasa a la copia de vista previa (unos 360p, `server/modules/media/previews.js:7`) o a una imagen | E5 |
| El cristal desenfocado de la interfaz | Encendido | Si los cuadros de la interfaz se atrasan de forma sostenida | Fondo sólido | E5 |
| Un video que el equipo no decodifica bien (4K, HEVC) | El original | Si la prueba de reproducción falla | La copia ligera, que ya existe (`.claude/rules/arquitectura.md:83`) | E5 |
| Conversiones y miniaturas | Con los núcleos que haya | Mientras algo suena | Ceden el paso, como en Manna web (`server/modules/media/convert.js:12-16`) | E5 |
| Una presentación con animaciones | DeckCraft la pasa animada | Si no mantiene la fluidez | Va como imágenes, como ya pasa cuando DeckCraft no contesta (`.claude/rules/arquitectura.md:61`) | E6 |
| Pestañas del navegador vivas | Todas las abiertas | Si la memoria libre baja de su umbral | Las que no se ven se descargan y se recargan al volver | E7 |

- **Lo que va igual en todos,** porque no quita nada: las biblias se cargan cuando se usan; una lista nunca carga la imagen grande (`.claude/rules/web.md:90`); y la ventana no espera. Manna web, antes de abrir el puerto, revisa los programas del equipo (`server/app.js:162`, antes de `:166`); uno de ellos tarda unos 9 s en Mac (`server/core/tools.js:313-314`). Manna rust muestra su ventana de inmediato y esa revisión corre después.
- **Lo que sí espera:** buscar otro Manna en la red (`server/app.js:130`). Se termina antes de anunciar `manna.local`, abrir la proyección o aceptar órdenes: si no, dos Manna convivirían unos segundos.
- **Debajo del mínimo** Manna rust funciona con sus ajustes, pero sin metas garantizadas.
- **Cómo se comprueba que no recorta:** con las medidas de un equipo más holgado que el mínimo, la prueba exige que ningún ajuste esté activo.

## 10. Las presentaciones, sin PowerPoint

- **Todo se convierte con DeckCraft** (T9). Manna web usa la 0.10.0 para convertir y `manna-web-0.12.0-3`, la copia de Manna, para pasar con animaciones (`server/core/tools.js:117` y `:121`).
- **Keynote se sigue traduciendo a PowerPoint al recibirlo**, sin programas nuevos (decisión 73).
- **PowerPoint no entra en Manna rust:** ni la conversión, ni el pase en vivo, ni pedirle a Office las letras que faltan.
- **Un PDF sigue funcionando siempre**, sin nada instalado (`docs/PLAN.md:832`). Es la salida de reserva.

### Lo ya medido

| Qué se midió | Resultado | Dónde |
| --- | --- | --- |
| 9 presentaciones reales, 149 diapositivas, contra PowerPoint (2026-10-24) | 93 idénticas a la vista, 54 leves y 2 graves. 12,6 s contra 41 s de PowerPoint | `docs/PLAN.md:837-838` |
| Cuatro casos difíciles, con presentaciones inventadas | Oculta, animaciones de entrada, efectos que DeckCraft no tiene y letra incrustada | `docs/PLAN.md:844-847` |
| 43 letras comprimidas de 4 presentaciones reales | La copia de DeckCraft las lee; comparadas glifo por glifo con las originales | `docs/ESTADO.md:231` |
| 2 Keynote reales, de 21 y 27 diapositivas (2026-10-30) | A ojo casi iguales; 0,92 de media contra la miniatura de Keynote | `docs/ESTADO.md:154` |
| El pase con la DeckCraft de verdad, en el Windows de pruebas (2026-10-29) | Abre, pasa, salta la oculta y termina; se encontró y se arregló que «Siguiente» volvía atrás | `docs/ESTADO.md:131` |

### Cada obstáculo: cómo se resolvió en Manna web y cómo pasa a Manna rust

| # | Obstáculo | Cómo se resolvió en Manna web | Cómo pasa a Manna rust |
| --- | --- | --- | --- |
| 1 | PowerPoint hace falta, cuesta, se cuelga y en Mac pide permisos (`docs/PLAN.md:774`) | DeckCraft como programa del equipo, sin ventanas, en versión fija y con su huella (`server/core/tools.js:117`, `server/modules/slides/deckcraft.js:9`) | Igual. PowerPoint no existe en Manna rust |
| 2 | DeckCraft dibuja las diapositivas ocultas (`docs/PLAN.md:844`) | Manna lee `info` y las salta (`server/modules/slides/deckcraft.js:14-20` y `:40`) | Igual, con la misma prueba (`test/deckcraft.test.js:35` y `:108`) |
| 3 | Un efecto que DeckCraft no tiene no puede tumbar la presentación (decisión 51, `docs/PLAN.md:865`) | Comprobado: se abre y se dibuja igual, con ese elemento sin animar (`docs/PLAN.md:846`) | La misma prueba, con la presentación inventada, en el banco |
| 4 | Un cuadro de texto que se ajusta a su contenido pisa al de al lado: las 2 graves (`docs/PLAN.md:837`) | Sin causa confirmada. Se pide ver la vista previa antes de proyectar (`docs/PLAN.md:849`) | Sigue abierto. Queda en la lista de conocidas |
| 5 | Faltan letras: Aptos sale como otra, las viñetas con símbolo salen como punto (`docs/PLAN.md:840-841`) | Lee las letras del sistema y las de Office; avisa de las que faltan; las busca solas en tres repositorios libres (decisión 78); «Subir una letra» para las comerciales; no cuenta las que tienen una gemela de las mismas medidas ni los nombres que no son letras (`server/modules/slides/fuentes.js:45-56` y `:155-156`) | El mismo módulo en Rust, con sus pruebas (`test/fuentes.test.js:49`, `:67`, `:79` y `:110`) |
| 6 | Las letras de la nube de Microsoft que no están en ningún repositorio | Se le pedían a Office, convirtiendo una copia con PowerPoint (`.claude/rules/arquitectura.md:61`) | **Esto se pierde con PowerPoint.** Las que Office ya bajó se siguen leyendo de su carpeta; las demás, con «Subir una letra» o con su gemela |
| 7 | Las letras guardadas dentro, comprimidas (MicroType Express), no se dibujaban (`docs/PLAN.md:794`) | La copia de DeckCraft las lee en la proyección (S60). Las miniaturas no: las hace el DeckCraft original (S61, pendiente) | Se cierra S61: Manna rust convierte también con la copia, y así imágenes, miniaturas y proyección salen del mismo dibujante (decisión Q7) |
| 8 | La versión web no se podía manejar desde fuera ni decía por dónde iba (`docs/PLAN.md:861`) | Una copia propia con un puente: Manna le manda abrir, tecla e ir a, y ella dice listo y estado; para terminar, Manna quita su marco (decisión 65; `web/modules/slides/kind.js:25-95`) | Se reutiliza tal cual: es código de `web/` y de la copia. El servidor de Rust sirve su carpeta y sus tres rutas |
| 9 | «Siguiente» volvía atrás con la DeckCraft de verdad (`docs/ESTADO.md:131`) | La pantalla solo la lleva a otra diapositiva cuando llega otra cosa al aire (`.claude/rules/arquitectura.md:61`) | Pasa como caso del contrato |
| 10 | DeckCraft puede no contestar | A los 25 s sin noticias, va como imágenes; acercada, se ve la imagen (`.claude/rules/arquitectura.md:61`) | Igual |
| 11 | Los videos y audios de una presentación salen mudos (`docs/ESTADO.md:230`) | Sin resolver (S58). La salida propuesta era darle sonido a la copia, o PowerPoint en vivo | Sin PowerPoint, solo queda darle sonido a la copia, que es trabajo nuevo en su motor. Mientras tanto, el aviso de subir el video aparte (decisión Q8) |
| 12 | Keynote solo existe en Apple y el equipo es Windows (`docs/ESTADO.md:298`) | Un traductor propio a PowerPoint: lee el formato (`server/modules/slides/keynote.js:221`), escribe ya hecho lo que Keynote calcula al dibujar (`:198` y `:475-478`), dibuja los gráficos sencillos con formas (`server/modules/slides/grafico.js`), y lo demás sale de la miniatura con aviso (`:502-505`) | Pasa a Rust con sus pruebas (`test/keynote.test.js:49`, `:87`, `:167` y `:194`): el mismo `.key` fabricado tiene que dar el mismo PowerPoint |
| 13 | De un Keynote no llegan las tablas, los efectos de las animaciones ni las transiciones (`docs/ESTADO.md:233`) | Pendiente (S63) | Sigue pendiente, igual que en Manna web |
| 14 | DeckCraft es joven y cambia mucho: saca versión cada dos o tres días (`docs/PLAN.md:792`) | Versión fija, que se sube a mano tras probar (`.claude/rules/servidor.md:24`) | Igual. El banco es la prueba para subirla. El original va por la 0.20.0 y Manna web convierte con la 0.10.0: antes de arreglar algo en la copia, se mira si una versión más nueva ya lo trae |
| 15 | Convertir no puede quitarle recursos al culto | Prioridad baja al convertir (`server/modules/slides/deckcraft.js:53`) | Igual, con su prueba (`test/deckcraft.test.js:132`) |
| 16 | Los colores de la referencia: el camino de PowerPoint a PDF los apaga un poco (`docs/PLAN.md:842`) | Se anotó al medir | El banco compara la forma, no el color exacto |

### El banco de fidelidad: lo que ya hay y cómo se reutiliza

- **No hacen falta presentaciones nuevas** (T16). Las medidas de arriba son el banco.
- **La comparación que le toca a Manna rust es contra Manna web.** Las dos dibujan con el mismo DeckCraft. Con la misma presentación, la misma versión y las mismas letras, cada diapositiva tiene que salir igual: el mismo número, las mismas ocultas, las mismas letras marcadas como faltantes y la misma imagen. Esa prueba no necesita PowerPoint ni un ojo.
- **Las presentaciones inventadas ya están en el repositorio** y se fabrican en el momento: `scripts/lib/pptx.mjs`, `scripts/lib/keynote.mjs` y `scripts/lib/letra.mjs` (`.claude/rules/pruebas.md:64` y `:66`).
- **Lo que mejore después se mide contra lo ya clasificado:** las 149 diapositivas, las 43 letras y los 2 Keynote. Con el filtro `ssim` de ffmpeg, que ya se usó para Keynote, y a ojo en la lista corta de graves.
- **La regla:** una versión no puede dejar una diapositiva peor que la anterior. La lista de graves solo se achica.

### Dónde están las presentaciones de prueba

- **Las inventadas:** en git, en `scripts/lib/`.
- **Las 9 reales de la medición** vivían en `Presentaciones pruebas/`, fuera de git (`docs/PLAN.md:801`). Hoy esa carpeta no está en la carpeta del proyecto (mirado el 2026-12-03). El informe de esa medición también quedó fuera del repositorio (`docs/PLAN.md:836`).
- En `data/presentaciones/`, que tampoco está en git, hay 2 archivos `.pptx`.
- Las de Keynote y las de las letras tampoco van al repositorio (`.claude/rules/pruebas.md:64`).
- **Las reales las entrega el dueño al llegar a E2** (decisión 84). Hay que recordárselo al empezar esa fase. No son presentaciones nuevas: son las de las mediciones. **El dueño ya no las tiene (2026-12-06): en su lugar, presentaciones públicas bajadas de internet** (parte 0 de E6), con su origen y su licencia anotados y fuera de git.

### Qué se hace cuando una diapositiva falla

- **En el banco:** se guarda la diapositiva, se busca la causa (una letra, un tipo de forma, un ajuste de texto) y se arregla en la copia de DeckCraft o en el traductor. Si no tiene arreglo pronto, queda en la lista de conocidas, con su motivo.
- **En la iglesia, lo que Manna ya sabe decir:** las letras que faltan (`server/modules/slides/index.js:78`) y, en un Keynote, las diapositivas que salieron de la miniatura (`server/modules/slides/keynote.js:502-505`). La ficha lo dice y ofrece tres salidas: instalar las letras que faltan, subir el PDF de esa presentación o proyectarla tal cual. **Nunca bloquea** (`CLAUDE.md:47`).
- **Lo que hoy no sabe:** qué diapositiva de un PowerPoint trae algo que DeckCraft no dibuja. DeckCraft solo dice cuáles están ocultas (`server/modules/slides/deckcraft.js:14-20`). Avisarlo por diapositiva, o cambiar solo esas por páginas del PDF, es trabajo nuevo en la copia de DeckCraft: no se promete en esta versión.

## 11. Los datos: se abren como están y se puede volver

- **Manna rust abre la carpeta de datos de Manna web 1.73.2 sin moverla ni convertirla.** Busca la instalación como la busca su instalador (`instalacion/ordenar.mjs:61-85`): la carpeta del icono, la pista `donde.json` de la carpeta oculta, la carpeta oculta y `Documentos/Manna/Programa`. Lee su `carpetas.json` y usa las mismas carpetas de datos y de contenido.
- **Si se cambia la carpeta de contenido,** lo escribe en ese mismo `carpetas.json`, que es el que lee Manna web (`server/modules/system/contenido.js:11`).
- **Sin Manna web instalada,** crea las suyas: los datos en la carpeta local del programa y el contenido en `Documentos/Manna/Contenido`.
- **Escribe los mismos archivos, con la misma forma,** y conserva los campos que no conoce. Lo nuevo (el historial del navegador, los ajustes por equipo) va en archivos nuevos, que Manna web no mira.
- **Antes de escribir por primera vez,** copia a `respaldo-<fecha>/`, dentro de la carpeta de datos, todos los `.json`, `certificado/` y `paginas/`, que son las páginas subidas. Quedan fuera `media/`, `presentaciones/`, `powerpoint/`, `herramientas/`, las carpetas `navegador-*` y `tmp/`.
- **Se puede volver a Manna web:** basta abrir su icono, que sigue instalado. Lo comprueba una prueba de ida y vuelta en cada versión: Manna rust escribe, Manna web abre esos datos y no pierde nada, y al revés. Es el contrato C2.
- **Nunca corren las dos a la vez sobre los mismos datos.** Al abrirse, Manna rust busca un Manna con su mismo identificador, como hace Manna web (`server/app.js:67-79`), y pide cerrarlo. Al revés hay una trampa: el icono de Manna web, si encuentra un Manna con su identificador y otra huella, lo apaga sin PIN y abre el suyo (`server/app.js:83-89` y `:116`). Por eso, en Manna rust, apagar pide la clave del arranque (sección 4). El icono de Manna web abre entonces el control en el navegador del equipo y se cierra (`server/app.js:118-121`).
- **`nv` no está en la 1.73.2:** su nube está en la 1.71.1 (medido). Antes de pasar esa iglesia a Manna rust, su equipo sube a la 1.73.2, o el contrato suma datos de ejemplo de su versión. Es la decisión Q4.

### Antes de pasar una iglesia emparejada con su nube

`central` y `nv` lo están. Para ellas cambian cinco cosas, que se resuelven antes de E11:

1. **El himnario.** Si el equipo lo tenía «desde la nube», no tiene los 613 videos en el disco (`.claude/rules/arquitectura.md:112`). Antes de pasar, se baja completo con Manna web.
2. **Preparar desde casa.** La nube sigue abierta, y lo que se prepare allí no llega al equipo. Hay que avisar a la iglesia de la pausa (Q5).
3. **Las copias de cada noche.** Las de Drive copian la nube, que deja de recibir lo del equipo. Mientras tanto, la copia es la carpeta de datos: se decide dónde y cada cuánto se guarda (Q5).
4. **Volver a Manna web con internet.** Su nube pone su lista de usuarios en lugar de la del equipo (`.claude/rules/arquitectura.md:109`) y, si tiene otra versión, abre su instalador (`:108`). Los usuarios que se hayan cambiado en Manna rust se pierden. Va en la guía de vuelta atrás: quien quiera conservarlos desempareja primero.
5. **Dos iconos.** El de Manna web pasa a llamarse «Manna web», para no abrirlo por error.

## 12. Versiones, firma y costos

### El dueño aprueba la versión de cada equipo, sin servidor

- **Una lista en GitHub.** Un archivo, `versiones.json`, en la rama `app`, dice qué versión le toca a cada canal y cuál a los demás. Manna rust lo lee de GitHub, como Manna web lee `package.json` (`server/modules/system/versions.js:11`), al abrirse y cada hora.
- **Los canales no nombran a la iglesia.** Cada equipo lleva una clave corta, que se pone al instalar y no dice de quién es: el repositorio es público, y la lista diría qué iglesia va atrasada. Sin clave, recibe la versión de «los demás». Si la lista no trae versión para él, no recibe ninguna.
- **Aprobar es editar ese archivo.** El dueño cambia la versión de un canal desde la página de GitHub. Queda la historia de quién aprobó qué y cuándo, sin costo.
- **La lista solo elige; no puede colar nada.** Con la versión elegida, Manna rust arma la dirección de esa versión entre las versiones de GitHub del proyecto y se la da al actualizador de Tauri en marcha (`endpoints`). Esa dirección pasa por la lista de destinos permitidos. El actualizador exige la firma propia de Manna, y eso no se puede apagar.
- **Cómo se instala.** Manna rust baja la versión aprobada de fondo y lo avisa en la barra y en Ajustes. Se instala al pulsar «Actualizar», con nada al aire. Así una versión aprobada a última hora no cierra el programa cinco minutos antes de un culto. En Windows el actualizador cierra el programa al instalar.
  - En Manna web, un equipo sin nube tampoco se instala solo: avisa (`server/modules/system/versions.js:47-55`). El emparejado sí, al abrirse (`.claude/rules/arquitectura.md:108`).
  - Si el dueño prefiere que se instale sola (Q9), van las cuatro guardas de Manna web: solo al abrirse, con nada al aire, nunca al reabrirse tras una caída y una sola vez por versión (`server/modules/cloud/index.js:569-570`).
- **Volver atrás es un botón, y funciona sin internet.** El actualizador de Tauri solo acepta versiones más nuevas, salvo que se le dé otro comparador (`version_comparator`). Antes de instalar, Manna rust guarda el instalador, ya comprobado, de la versión que está en uso; «Volver a la versión anterior» lo ejecuta. Nunca baja de versión sola.
- **Sin internet no pasa nada:** sigue con la versión que tiene.

### Dos firmas distintas

- **La del actualizador** es de Manna, es gratis y es obligatoria: protege las actualizaciones.
- **La del sistema** es la que quita los avisos de Windows y de macOS al instalar. **Por ahora no se pide** (decisión 85). Lo que haría falta para conseguirla está en la sección 16.

### Sin firma: qué ve quien instala y cómo se le explica

Manna rust funciona igual. Cambia lo que se ve la primera vez:

- **Windows:** «Windows protegió su PC» → «Más información» → «Ejecutar de todas formas», como hoy con Manna web (`README.md:104`). Un antivirus puede desconfiar.
- **Windows 11 con Control inteligente de aplicaciones encendido:** la bloquea, y Microsoft no deja permitir una sola app. Hay que apagarlo en Seguridad de Windows. Con Windows al día se puede volver a encender sin reinstalar.
- **Mac:** va con la firma mínima que da Tauri sin cuenta de Apple (la de `-`), porque sin ninguna no corre en los Mac con procesador de Apple. Al abrirla, macOS dice que no pudo comprobarla. Se va a Ajustes del Sistema → Privacidad y seguridad → «Abrir igualmente», antes de una hora, con la contraseña de un administrador.
- **Mac, después de cada actualización:** macOS reconoce una app por su firma, y esa firma mínima cambia con cada versión. Vuelve a pedir los permisos de carpetas y memorias (sección 6). Un certificado propio, también gratuito, podría evitarlo: sin comprobar fuera del Mac que lo crea.
- **Las actualizaciones** las baja el propio programa, no un navegador. Sin comprobar: si en Windows repiten el aviso, y si en Mac hay que volver a «Abrir igualmente».
- **Cómo se explica:** como hoy (`docs/PLAN.md:650`), con imágenes paso a paso en la página de descargas y en el manual de instalación de `manna-iglesia.es`, y con la huella del archivo publicada para comprobarlo. La página dice también lo de los permisos de Mac tras actualizar.

### La cuenta de los costos

| Para qué | Con qué | Costo |
| --- | --- | --- |
| Compilar y probar en Windows y Mac | GitHub Actions, con los ejecutores normales | Gratis en repositorios públicos. Los ejecutores grandes sí se cobran: no se usan |
| Publicar instaladores y actualizaciones | Versiones de GitHub | Gratis |
| Aprobar versiones | Un archivo en el repositorio | Gratis |
| La página de descargas y los manuales | `manna-iglesia.es`, en Hostinger | Ya se paga |
| La firma del actualizador | Una clave propia | Gratis |
| La firma del sistema | No se pide por ahora (decisión 85) | Nada |

## 13. Plan por fases

Las fases llevan la letra E. Cada una se aprueba aparte, antes de empezar. Al cerrar una fase se entrega su informe, pero **no se publica versión**: la excepción de `CLAUDE.md:70` no vale para las fases E. Las versiones de Manna rust empiezan en E10, siempre con el sí del dueño. Los tamaños son estimados. Ninguna iglesia deja Manna web hasta E11.

### Dónde se prueba (decisión 84)

- **Casi todo, en el Mac de desarrollo con una pantalla externa.** Es el equipo siempre disponible.
- **El PC de Leidy** (Windows, con pantalla externa) es el equipo mínimo, y hay permiso para usarlo. Se usa solo para lo que dependa de Windows y para medir el mínimo, con la lista de abajo: al cerrar cada fase que tenga algo en ella, no en cada cambio. Es el equipo de otra persona: carpetas temporales, nada en su escritorio y limpiar al terminar (`.claude/rules/pruebas.md:98`).
- **De vez en cuando, en la iglesia,** cuando el dueño lo decida y sin quitar Manna web.
- **En GitHub,** en Windows y en Mac: el contrato y los bancos.
- **Un equipo donde nunca se instaló,** para ver el instalador: una máquina virtual. No sirve para el video.
- **Ojo:** en el Mac las vistas son WKWebView, y en Windows, WebView2. Lo que pasa en el Mac no prueba lo de Windows. Para eso es la lista.

### Lo que solo se puede comprobar en Windows

| Fase | Qué se comprueba en el PC de Leidy |
| --- | --- |
| E1 | Google y WhatsApp en WebView2. Las vistas hijas. La pantalla completa en la segunda pantalla (issue 11307). Las metas de Manna web, como punto de partida. El aviso al instalar sin firma |
| E3 | El arranque, «Siguiente» y la memoria. Leer el texto de una imagen con el reconocimiento de Windows (`server/modules/bible/ocr.js:33-61`). Que las ventanas cargan `127.0.0.1` |
| E4 | El cortafuegos y la red marcada como privada. Cable y wifi a la vez. La lista del banco en equipos de verdad |
| E5 | El himno a 1080p. Cerrar yt-dlp con sus hijos (`server/core/tools.js:435-437`). La conversión que se corta al sonar algo y vuelve a empezar (`server/modules/media/convert.js:12-16`). El codificador de la gráfica (`server/modules/media/clips.js:92-95`). Las flechas de una página en su ventana. Los nombres con tilde y los archivos que retiene el antivirus |
| E6 | Las letras: apuntarlas para el usuario y leer las que bajó Office (`server/modules/slides/fuentes.js:47-50` y `:312-316`). DeckCraft en Windows. La presentación animada |
| E7 | El perfil, las descargas y «Cerrar todas las sesiones» en WebView2. Tres pestañas abiertas |
| E8 | Conectar y quitar una memoria. Los archivos de OneDrive que solo están en la nube |
| E10 | El instalador, la regla del cortafuegos, actualizar y volver atrás. El Control inteligente de aplicaciones |
| E11 | Todo una vez, con el instalador de verdad (fase 58) |

### E1 · Prueba pequeña: las dudas que pueden tumbar el plan

**Las dudas:** ¿deja Google iniciar sesión dentro de Manna rust? ¿Aguantan varias vistas web en una ventana? ¿Proyecta la ventana del sistema como Chrome? ¿Cumple el equipo mínimo?

- **Qué se hace:** una app mínima de Tauri, desechable. Abre una ventana a pantalla completa con dos vistas hijas: `/control`, servido por Manna web como andamio, y una pestaña de navegador con perfil fijo. Abre la proyección en la segunda pantalla. Aparte, un servidor de Rust de juguete que sirve `web/`, un flujo de eventos y una orden, solo para medir el piso. Y la medición de Manna web.
- **Tamaño:** pequeño. Menos de 600 líneas, todas desechables.
- **Riesgo:** bajo. No se publica nada. Suena y se ve en el proyector: se hace fuera de un culto y con cuentas de prueba.
- **Dónde:** rama `prueba/app-nativa`, en una copia de `.claude/worktrees/`. En el Mac de desarrollo con pantalla externa, y en el PC de Leidy lo de su lista.
- **Cómo se revierte:** se borran la rama y la copia, y se desinstala la app de prueba.
- **Hecho cuando** hay una tabla con sí, no o un número, por sistema:
  1. Google: los cinco pasos de la sección 5, y las ventanas emergentes de los dos tipos.
  2. WhatsApp Web: se vincula, y sigue vinculado tras reabrir.
  3. Dos vistas hijas en una ventana: cambian de tamaño con ella, reciben el teclado y no parpadean. Si no, el plan B.
  4. Una descarga llega a su carpeta y avisa.
  5. Pantalla completa en la principal y proyección en la segunda, las dos a la vez.
  6. Un himno suena en la proyección sin tocarla, y diez minutos de video a 1080p pierden menos del 0,5 % de los cuadros (`getVideoPlaybackQuality`).
  7. La copia de DeckCraft pasa una presentación animada en la ventana del sistema; una capa con página transparente y el texto fijo se ven encima.
  8. Al cerrar o matar la app de prueba, a los 5 s no queda ningún proceso suyo.
  9. Cada meta de la sección 9, con Manna web, en el PC de Leidy.
  10. Las mismas medidas con la app de prueba y con el servidor de juguete.
  11. «Compartir una pestaña» (`web/modules/web/share.js:23` y `:34`) llega a la proyección desde la ventana principal, o se decide reemplazarla (Q6).
  12. Lo que ve quien instala sin firma, en un Windows y un Mac donde nunca se instaló, paso a paso.
- **Cerrada el 2026-12-05.** Resultados en `prueba-e1/RESULTADOS.md` (rama `prueba/app-nativa`) y en la sección 9. Decididas: P3 (decisión 88), Q6 (decisión 86) y P10 (decisión 90); P4 no hizo falta. Lo que no se cerró pasa a su fase: WhatsApp en Windows, que se quedó una vez en «Cargando chats» con poca memoria libre, y compartir una pestaña en Windows (E7); el procesador, «Siguiente», la Biblia y la red del punto 9 (E3 a E5); lo que ve quien baja el instalador sin firma desde una versión de GitHub (E10).

### E2 · Las tres varas de medir, contra Manna web

- **Al empezar:** se le recuerdan al dueño las presentaciones reales de las mediciones (decisión 84).
- **Qué se hace:**
  - **El inventario entero** de órdenes y rutas: las 85 órdenes y las 39 rutas que entran, y las que quedan «después».
  - **El arnés único,** que arranca Manna web desde la etiqueta `v1.73.2` o Manna rust, en un puerto libre, y les habla por su dirección. Las pruebas en Chrome, que hoy arrancan Node (`scripts/probar-chrome.mjs:251`), pasan a usarlo.
  - **El contrato C1,** la API y los eventos: pruebas por HTTP que no importan nada del servidor. Aquí, las de los módulos de E3. Las de los demás se escriben al empezar su fase, antes que su código. Los mensajes de error en español son parte del contrato, porque la interfaz los muestra tal cual (`.claude/rules/servidor.md:10`).
  - **Lo que Manna rust añade al contrato** (la clave de cada orden, la revisión de cada espacio, la clave del arranque) va en una lista de diferencias declaradas: C1 compara lo común, y lo nuevo se prueba solo contra Manna rust.
  - **El contrato C2,** los datos en disco (sección 11), con la huella de la lista de usuarios (sección 16).
  - **El banco de red** (sección 8), corriendo contra Manna web.
  - **El banco de fidelidad** (sección 10): lo que Manna web da para cada presentación de prueba queda guardado como referencia.
- **Tamaño:** mediano. El contrato ya no se escribe entero aquí: va por fase.
- **Riesgo:** bajo. Solo son pruebas.
- **Dónde:** rama `app`, y un flujo nuevo de GitHub para Windows y Mac. Se corre en el Mac de desarrollo.
- **Cómo se revierte:** `git revert`.
- **Hecho cuando:**
  - Las pruebas de C1 de los módulos de E3 y las de C2 pasan contra Manna web en los dos sistemas.
  - Cambiar a propósito una respuesta hace fallar la prueba. Se ve fallar.
  - El banco de red dice cuánto tarda Manna web en cada caso de la sección 8.
  - El banco de fidelidad tiene guardado, por diapositiva, lo que da Manna web con las presentaciones inventadas y con las reales que entregue el dueño.
- **Cerrada el 2026-12-05, salvo las presentaciones reales.** En la rama `app`:
  - **El arnés** (`test/contrato/arnes.mjs`) arranca Manna web desde `v1.73.2`, o Manna rust con `MANNA_CONTRATO`, y lo apaga como el botón «Apagar». `npm run contrato` corre todo, también en GitHub (`.github/workflows/contrato.yml`, Windows y Mac) y en el PC de Leidy: 42 pruebas en 84 s.
  - **C1:** 36 pruebas de los módulos de E3, el inventario (99 órdenes y 68 rutas, cada una con su fase), las diferencias declaradas (`test/contrato/diferencias.md`) y una prueba que falla si una orden o ruta de E3 no tiene prueba. Las que piden pantalla o el sistema van en `SIN_PROBAR`, con su motivo.
  - **C2:** la forma de cada archivo, la huella de la lista de usuarios, la ida y vuelta y los datos de la 1.73.2. Lo que el plan pide solo a Manna rust (respaldo y campos desconocidos) espera saltado.
  - **Se vio fallar:** con una copia de Manna web cambiada a propósito, un mensaje de error distinto tumba dos pruebas de C1 y otro orden de campos tumba la huella de C2.
  - **El banco de red:** sección 8.
  - **El banco de fidelidad** (`scripts/banco-fidelidad.mjs`, `--comparar`): 6 presentaciones inventadas, 16 diapositivas, con DeckCraft 0.10.0. Dos corridas dan lo mismo, y las imágenes de Windows (PC de Leidy) son idénticas, byte por byte, a las del Mac.
  - **Falta:** las 9 presentaciones reales (`MANNA_PRESENTACIONES_REALES`; no están en el Mac ni en AngelSSD). El banco de fidelidad usa todavía `readZip` y `writeZip` de `server/modules/slides/pptx.js`: hay que darle los suyos antes de quitar `server/`.
- **Siguiente paso:** E3.

### E3 · El primer culto en Manna rust: la Biblia, desde un celular

- **Qué se hace:**
  1. El programa con su servidor: estado, tiempo real, órdenes con permisos, sesiones, usuarios y PIN, almacén y tareas.
  2. El borde: puertos, `http` y `https`, `manna.local`, archivos por trozos y el QR.
  3. Ventana principal a pantalla completa, con la clave del arranque, y proyección en la segunda pantalla.
  4. El centro: proyección, orden del culto y capas.
  5. Los primeros tipos: Biblia (con búsqueda y citas), textos y tiempo.
  6. Abre los datos de Manna web (sección 11).
  7. **`web/` se adapta a solo local:** fuera las secciones de la nube y de la conexión por internet (`web/modules/settings/workspace.js:81-84`) y el requisito del navegador (`:260`); al día los textos que hablan de Node.js o de que Manna «funciona sin ventana propia» (`:99`, `web/modules/system/devices.js:70`).
  8. Integración continua en Windows y Mac: Manna rust compila y arranca sin ventanas.
- **Tamaño:** grande. Unas 5.900 líneas de las de Manna web.
- **Riesgo:** medio. Nada sale del Mac de desarrollo y del PC de Leidy.
- **Dónde:** rama `app`. En el Mac de desarrollo, y en el PC de Leidy lo de su lista.
- **Cómo se revierte:** `git revert` de cada parte.
- **Hecho cuando:**
  - Con los datos de Manna web, se arma un orden con pasajes y textos y se proyecta desde un celular con su PIN.
  - Las pruebas del contrato de esos módulos pasan contra Manna rust.
  - Manna web vuelve a abrir esos datos sin perder nada.
  - Desde otro navegador del equipo, apagar Manna rust responde 403.
  - Se cumplen las metas de arranque, de «Siguiente» y de memoria en el PC de Leidy.
- **Cerrada el 2026-12-05, salvo lo que pide pantallas y un celular de verdad.** En la rama `app`:
  - **El servidor** (`rust/servidor`, con `rust/datos`, `rust/borde` y `rust/biblia`): estado, tiempo real, órdenes con permisos, sesiones, usuarios y PIN, almacén y tareas; puertos, `http` y `https` y archivos por trozos; el centro (proyección, orden del culto y capas); la Biblia por HTTP (`verses` y `compare`, búsqueda y citas), textos y tiempo (`text`, `fixed` y `clock`).
  - **La ventana** (`rust/app`, Tauri 2): el servidor corre dentro de la app; la ventana principal va a pantalla completa y recibe la clave del arranque por una dirección de un solo uso. La app publica las pantallas en `projection.display` y abre o cierra `/proyeccion` en la segunda con Encender y Apagar (sección 7).
  - **Los datos:** abre los de Manna web, con un respaldo una sola vez por carpeta, y deja abrir **una sola copia por carpeta de datos**: es el arreglo de Nueva Vida, que tenía tres copias de Manna web a la vez y lo recibió en la 1.73.3.
  - **`web/` solo local**, y `scripts/probar-chrome.mjs` arranca el servidor por el arnés.
  - **Pruebas:** el contrato entero pasa contra Manna rust (50 de 50) y contra Manna web 1.73.2 (49, y 1 saltada que solo aplica a Manna rust). 91 pruebas de Rust y clippy sin avisos. GitHub corre todo en Windows y Mac (`.github/workflows/contrato.yml`) y compila la app de Windows en modo release.
  - **En el PC de Leidy, sin ventanas:** las medidas de la sección 9; apagar sin la clave del arranque responde 403; y Manna web 1.73.2 vuelve a abrir los datos que escribió Manna rust, con el orden y el texto nuevos.
  - **Sin probar:** la ventana de Tauri con pantallas de verdad (la segunda pantalla y la escala de Windows) y un celular de verdad que entra con su PIN por wifi y proyecta un orden. Las metas de la ventana y la memoria con control y proyección abiertos, sin medir (sección 9). **Medido el 2026-12-06** en el PC de Leidy, con su segunda pantalla (1920 × 1080 a escala 1,5, a la derecha de la principal): ver la sección 9.
  - **Falta:**
    - **Con el PC de Leidy:** la ventana con la segunda pantalla y la escala de Windows. El celular de verdad y las metas que se podían medir sin segunda pantalla quedaron el 2026-12-05 (sección 9). **Hecho el 2026-12-06** (sección 9).
    - **Elegir la pantalla de proyección con tres o más** (Nueva Vida tiene tres): la app ya usa `projection.display.screen`, pero nada la elige todavía.
    - **Reiniciar en Windows:** confirmado en el PC de Leidy (tras «Reiniciar» no quedaba ningún `manna-app.exe`) y **resuelto el 2026-12-05**: el job deja salir a quien lo pide y la copia nueva sale (`CREATE_BREAKAWAY_FROM_JOB`). Probado allí: vuelve a contestar a los 2,5 s y los controles se reconectan solos.
    - **`rust/servidor/src/ventana.rs` repite el arranque** de `arrancar()` de `lib.rs`: hay que unirlos.
    - **Leer el texto de una imagen** (`POST /api/bible/ocr`) contesta 501: faltan Vision en Mac y `Windows.Media.Ocr` en Windows, que estaba en la lista de Windows de E3.
    - **Las direcciones y `manna.local`** (corregido el 2026-12-05): `rust/borde` las sabe y sabe anunciar el nombre, pero el servidor no las publicaba ni anunciaba nada, así que «Dispositivos» quedaba sin direcciones ni QR. **Resuelto en E4, parte 4.**
    - **De E2:** el banco de fidelidad usa todavía `readZip` y `writeZip` de `server/`, y faltan las 9 presentaciones reales.
    - **Q5 y Q11** (sección 14) eran «antes de E3» y siguen sin decidir. Manna rust cambia los usuarios en el equipo, como recomienda Q5.
    - **Atajos anotados en el código** (`shortcut:`) que esperan su fase: dónde queda `web/`, `carpetas.json`, los LEEME y la Reina-Valera 1909 del programa, y abrir una sola vez la app (E10); comprobar si contesta la página de una capa (E5). Además, no se lee el guion de antes (`data/guion.json`) y, en Windows, el icono `.lnk` tampoco.
- **Siguiente paso:** E4.

### E4 · La red local robusta

- **Qué se hace:** las mejoras de la sección 8, con el banco de red como juez, y «un solo Manna a la vez» en la red. La regla del cortafuegos la crea el instalador, en E10: aquí va lo que Manna rust revisa y avisa.
- **Tamaño:** mediano.
- **Riesgo:** medio. Toca cómo entran los celulares y quién necesita PIN.
- **Dónde:** rama `app`. En el Mac de desarrollo y en GitHub; en el PC de Leidy, lo de su lista.
- **Cómo se revierte:** `git revert` de cada mejora: van en commits separados.
- **Hecho cuando:**
  - Los casos del banco de red pasan en Windows y en Mac: los cortos en cada cambio, y los largos una vez al cerrar la fase.
  - La lista de equipos de verdad pasa en el PC de Leidy, con dos celulares.
  - Sin la regla del cortafuegos, o con la red como pública, «Dispositivos» lo dice con el paso para arreglarlo.
  - Quitar la clave de un solo uso hace que una orden se aplique dos veces. Se ve fallar.
  - Tras cambiar de dirección, la pantalla la encuentra sola y pide el PIN (decisión 91).
- **Punto de partida** (banco de red, tanda corta, contra Manna rust en el Mac, 2026-12-05): da lo mismo que Manna web (sección 8), porque la página es la misma. Con el wifi dormido avisa a los 29,6 s; la orden enviada en pleno corte queda dos veces y la pantalla dice que salió bien; con la red dormida avisa a los 25 s; la página congelada no se marca; no busca la dirección nueva; con la red mala, cada orden tarda unos 0,6 s y la página, 23,7 s en cargar. El servidor reabierto vuelve a los 3,1 s, con lo que estaba al aire.
- **Cómo se hace** (propuesta del 2026-12-05, **aprobada**: decisión 91). Cada parte en su rama `e4-<parte>`, juntada a `app` como en E3, y con su caso del banco como juez:
  0. **La red de seguridad, antes del código.** La tanda corta del banco entra en `.github/workflows/contrato.yml` contra Manna rust, y su resultado dice contra cuál corrió (hoy pone «web» siempre). Se escribe la tanda larga: las 50 pantallas ligeras y el culto con fallos al azar. Las pruebas de cada parte se escriben con esa parte, antes que su código, para verlas fallar justo antes del cambio: C1 de `system.recheck` y, solo contra Manna rust, las de `test/contrato/diferencias.md` (la clave de cada orden, la revisión y el latido). **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · high): `scripts/banco-red.mjs --juez` lleva las metas de la sección 8 en `METAS`, cada una con su parte; las de la parte 0 (servidor reabierto, sin `manna.local` y red mala) son exigidas y cumplen, y cada parte enciende la suya al terminar. Se vio fallar exigiendo «Wifi dormido». La tanda larga es `scripts/banco-red-larga.mjs`, a mano: en el Mac, contra Manna rust, 7 min con 50 pantallas: vuelven las 50 en 2 s tras el corte, «Siguiente» llega a todas en 8,3 ms (p95), ninguna queda distinta y la memoria del servidor no crece (13,4 MB). Falta correrla entera (120 min) al cerrar E4.
  1. **El latido, en los dos sentidos** (puntos 3 y 4): cada 5 s, y la página da la conexión por muerta a los 12 s. El servidor suelta la conexión que no avanza en 10 s. La cola de cada conexión ya está acotada en Manna rust (16 mensajes y, si se atrasa, el estado entero: `rust/servidor/src/tiempo_real.rs`). Juez: «Wifi dormido», antes de 12 s. **Hecha el 2026-12-05:** el latido en `rust/servidor/src/tiempo_real.rs` (`LATIDO` y `SIN_AVANCE`) y en `web/core/api.js` (`STALE_MS`, 11 s, que se revisa cada medio segundo); «Wifi dormido» pasa a exigida y, en el Mac, avisa a los 11,1 s en tres corridas (Manna web, 29,6 s) y vuelve al momento.
  2. **Volver sin golpear y sin adivinar** (puntos 1, 2 y 6): la espera creciente con azar, la revisión de cada espacio y «sin confirmar» al volver a la vista. Jueces: «Página congelada» y «Enrutador reiniciado». **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · medium): `web/core/api.js` (`esperaReconexion`, con su prueba en `test/reconexion.test.js`; `rev` y `_revs`; `isOnline`), `rust/servidor/src/estado.rs` (`foto_con_revs`) y «En vivo», que apaga «Siguiente» mientras no se confirma. «Página congelada» pasa a exigida: al despertar se marca a los 3 ms y vuelve a los 7 ms. A mirar en equipos de verdad: en el computador, al volver a mostrar una ventana, la barra «Sin conexión» puede verse unos segundos hasta el siguiente latido.
  3. **Una orden no se aplica dos veces** (punto 5): la clave de un solo uso en `web/core/api.js` y en el servidor, y la pantalla dice si la orden se hizo. Va sola, y se ve fallar quitándole la clave. Juez: «Orden en pleno corte», una vez. **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · high): `rust/servidor/src/recordadas.rs`, con 7 pruebas (la misma clave dos veces o dos a la vez se aplican una sola vez, otra sesión no aplica nada, termina aunque el celular se desconecte), la cabecera `X-Manna-Orden` y `GET /api/action/:clave` en `web/core/api.js`, que al volver la conexión avisa si la orden llegó. «Orden en pleno corte» pasa a exigida: queda una vez (sin la clave, dos). La revisión estática del código (`scripts/lib/codigo.mjs`) lee ahora también las rutas de `rust/servidor`.
  4. **Un solo Manna a la vez en la red** (`system.recheck`): hoy Manna rust solo impide dos copias con la misma carpeta de datos. Se busca el rival en los puertos del equipo y por `manna.local`, como Manna web (`server/modules/system/network.js` y `mdns.js`). **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · medium): `rust/servidor/src/red.rs` publica ahora las direcciones, el puerto y `manna.local` en el espacio `system` (antes no lo hacía; ver la «Falta» de E3) y anuncia el nombre con `rust/borde`; antes de abrir el puerto busca otro Manna con el mismo nombre y, si lo hay, queda bloqueado: no se anuncia, no abre la proyección y rechaza las órdenes con el texto de Manna web, salvo «Apagar» y «Volver a comprobar» (`system.recheck`), y mira cada 15 s. Su prueba es `test/contrato/c1-un-solo-manna.test.js`, contra los dos; se vio fallar contra Manna rust (la búsqueda paraba en el primer puerto que no contestaba) antes del arreglo. El nombre sale en el estado a más tardar 10 s después de arrancar.
  5. **Varias tarjetas y el nombre** (puntos 7 y 9): los cambios de red como avisos del sistema, un QR por red en «Dispositivos» y la prueba con `manna.local` apagado. **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · high): en vez de avisos del sistema, `rust/servidor/src/red.rs` mira las tarjetas cada segundo y rehace el anuncio si cambian las redes reales; publica `system.networks` (nombre de la tarjeta, dirección y si es virtual). Con dos redes reales, «Dispositivos» (`web/modules/system/devices.js`) muestra un QR por red con su nombre, lado a lado en el computador y uno debajo del otro en el celular (visto con dos redes simuladas a 1280 y 360 px); con una, como antes. La prueba sin `manna.local` es el caso «Sin manna.local» del banco, que ya cumplía. Falta verlo con cable y wifi de verdad (PC de Leidy).
  6. **El cortafuegos y la red privada** (punto 10): Manna rust lo revisa y «Dispositivos» dice cómo arreglarlo; la regla la crea el instalador (E10). Solo se prueba en Windows. **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · high): `rust/servidor/src/cortafuegos.rs`, solo en Windows, pregunta con un guion fijo de PowerShell (la ruta del programa por `MANNA_PROGRAMA`, los valores como texto para no depender del idioma de Windows) si el cortafuegos está encendido, si hay una regla de entrada que deje pasar a Manna en el perfil Privado y qué redes están como Públicas; lo hace al arrancar y cuando cambian las redes, y lo publica en `system.firewall`. «Dispositivos» lo dice arriba, con el paso para arreglarlo (visto a 1280 y 360 px con un Windows simulado). El guion de verdad corre en el Windows de GitHub. **En el PC de Leidy** (2026-12-05, solo leyendo): reconoce las reglas aunque Windows guarde la ruta en minúsculas (probado con las del `node.exe` de su Manna web), y dentro de la app dice bien «sin regla», ninguna red Pública y el cortafuegos encendido. PowerShell 5.1 escribe una lista vacía como `{}`: se lee como vacía, con su prueba. **Con la app abierta como usuario normal salió un fallo:** sin administrador, `Get-NetFirewallApplicationFilter` no devuelve nada, y la app decía «falta el permiso» con la regla puesta. Ahora las reglas se leen con el objeto COM del cortafuegos (`HNetCfg.FwPolicy2`), que sí deja; probado sin administrador en su sesión con una regla temporal para el Manna rust de prueba. **Falta:** el aviso con una red Pública de verdad.
  7. **«Probar la conexión»** desde un celular (punto 11). Es una pantalla: antes se elige con qué se diseña. **Hecha el 2026-12-05** (diseño de Opus con `diseno-web` y `mobile-native`, aprobado por el dueño; escrita por Sonnet 5.5 de Antigravity · medium): un enlace al pie de la pantalla de inicio, sin PIN; 30 s con `/api/ping` cada medio segundo y el flujo de eventos abierto; el veredicto (`web/core/medir-red.js`, con su prueba) en una frase: sirve (95 % en 150 ms o menos, sin fallos ni cortes), lenta (hasta 2 fallos o 150 a 500 ms) o no sirve. Visto en sus estados a 360 px y, con 300 ms de demora, a 1280 px. Falta en un celular de verdad.
  8. **Cambio de dirección** (punto 8): la pantalla prueba las otras direcciones y sigue en la que contesta el mismo Manna, donde pide otra vez el PIN (decisión 91). Juez: «Cambio de dirección», antes de 15 s. **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · medium): `web/core/api.js` recuerda las direcciones y `manna.local` que publica el equipo (`direccionesCandidatas`, con su prueba) y, tras 10 s sin oírlo, pregunta a las otras cada 3 s; si contesta el mismo Manna, se pasa ahí. En el banco se pasa a los 10,6 s. Para medirlo bien, el banco arranca el servidor escuchando solo en `127.0.0.1`, salvo en ese caso: si no, al congelar el intermediario la página encontraba el servidor por su dirección de red y se salía de «Wifi dormido».
  9. **Los avisos de seguridad de las dependencias** (Q11, decisión 91): `deny.toml` y `cargo deny check` en el contrato de `app`, y el flujo diario en `main`, que se sube solo con el sí del dueño. **Hecho en `app`** (2026-12-05): `rust/deny.toml` y el trabajo `dependencias` de `contrato.yml`. La primera revisión encontró que `chrono`, que usa solo `rust/servidor/src/modulos/orden.rs` para las fechas del orden, quedó sin mantenimiento (RUSTSEC-2026-0543, sin fallos conocidos): queda ignorado en `deny.toml` y **falta cambiarlo por `jiff` o `time`**. El flujo diario quedó en `main` el 2026-12-05, con el sí del dueño (`.github/workflows/dependencias.yml`, a las 6:17 de Colombia), y su primera corrida a mano pasó.
  10. **Cierre:** las dos tandas del banco en GitHub (Windows y Mac); la lista de equipos de verdad en el PC de Leidy, con dos celulares; y el iPhone por cable (Safari con `safaridriver`) contra Manna rust en el Mac, que cierra también el celular de verdad que quedó de E3. **Hecho el 2026-12-05**, con la app de Tauri en la sesión de Leidy (en ventana, con permiso del dueño) y una regla temporal del cortafuegos, ya quitada:
      - **Tanda acelerada** (Mac): 50 pantallas vuelven en 2 s tras cortar todo, «Siguiente» llega a todas con p95 de 9,4 ms, 19 cortes y 297 órdenes sin ninguna pantalla distinta, y la memoria estable (13,9 → 14,8 MB).
      - **El iPhone del dueño por wifi** (por cable con `safaridriver`): «Probar la conexión» dice que la wifi sirve (13 ms la típica, 122 la más lenta); entra con PIN; «Siguiente» con p95 de 25 ms; el iPhone y el simulador resuelven `manna-e4-leidy.local`.
      - **Wifi apagada 30 s y pantalla bloqueada 2 min** (a mano): sacaban al selector de usuario, porque la página se pasaba a otra dirección del mismo Manna antes de reconectarse a la suya. **Arreglado** (`f3de41b`) y confirmado por el dueño: se queda y vuelve sola.
      - **Dos operadores:** el simulador de Xcode (iPhone 17e, por el conector de Xcode) y el iPhone del dueño, con la ventana del PC: tres controles a la vez, y cada «Siguiente» de uno lo ven los otros.
      - **En el PC de Leidy salieron y se arreglaron:** el cortafuegos no veía la regla como usuario normal (ahora con el objeto COM) y «Reiniciar» mataba la app (ahora sale del job).
      - **No se pudo:** cable y wifi a la vez (el PC de Leidy solo tiene wifi y Tailscale, y no hay adaptador), la segunda pantalla (no estaba conectada), el aviso con una red Pública de verdad y reiniciar el enrutador (cortaría el acceso al PC por Tailscale).
- **Ruta ODD:** grande (varias sesiones) · riesgo medio · ramas `e4-*` juntadas a `app` · se revierte con `git revert` del merge de cada parte · se empieza por la parte 0.
- **Reparto** (antes de lanzar cada encargo se le pregunta el modelo al dueño, como pide el enrutador):

  | Parte | Quién | Por qué |
  | --- | --- | --- |
  | 0 | Gemini 4 Neon · high escribe (elegido por el dueño); Opus lo corre y lo ajusta | Ahorra tokens de Claude; Neon no corre comandos |
  | 1, 2 y 4 | Gemini 4 Neon · medium escribe; Opus corre las pruebas y el banco | La sección 8 y Manna web dan la especificación cerrada |
  | 3 | Neon · high escribe; Opus lo revisa | Concurrencia: la misma orden dos veces a la vez |
  | 5 y 6 | Neon · high | Dependen del sistema: avisos de red y el cortafuegos de Windows |
  | 7 | Opus decide el diseño; Sonnet 5.5 de Antigravity · medium escribe la pantalla | Código de interfaz con el diseño ya decidido |
  | 8 | Neon · medium escribe; Opus lo prueba | Con el PIN otra vez, ya no hay credencial nueva |
  | 9 | Opus | Pequeño |
  | 10 | Opus | El PC de Leidy, el iPhone y leer los resultados |

- **Medido el 2026-12-05, con las partes 0 a 5, 8 y 9 hechas** (tanda corta del banco en GitHub, contra Manna rust): las 7 metas se cumplen en Windows y en Mac. «Wifi dormido» avisa a los 11,0 s en Windows y a los 11,1 s en Mac (Manna web, 29,6 s); la página congelada vuelve al momento; la orden en pleno corte queda una vez; y tras cambiar de dirección la página se pasa a otra del mismo Manna a los 10,9 s y 10,8 s. Para medirlo bien, en todos los casos salvo «Cambio de dirección» el Chrome del banco solo llega al servidor por el intermediario: en Windows la página se escapaba por `manna.local`. Faltan la parte 6 (el cortafuegos), la 7 («Probar la conexión») y el cierre.
- **Decidido por el dueño** (decisión 91): E4 aprobada, el PIN otra vez tras cambiar de dirección, Q5 (los usuarios) y Q11. **Espera al PC de Leidy:** la parte 6, la lista de equipos de verdad y el cable y el wifi a la vez.
- **Cerrada el 2026-12-05, salvo lo que pide hardware que no hubo:** cable y wifi a la vez, una red Pública de verdad y reiniciar el enrutador con un culto andando. **La red Pública, probada el 2026-12-06** en el PC de Leidy (con permiso del dueño, la wifi pasó unos minutos a Pública y volvió a Privada). Salieron dos fallos y se arreglaron: con Manna abierto no se notaba el cambio, porque el cortafuegos solo se revisaba al arrancar o al cambiar de dirección (ahora también cada minuto: lo notó a los 56 s y quitó el aviso a los 58 s al volver), y el aviso nombraba la tarjeta («Wi-Fi») en vez de la red que se ve en Configuración («DLR_-5GHz 2»). Quedan cable y wifi a la vez y reiniciar el enrutador. Las 11 partes hechas; la tanda corta del banco cumple sus 7 metas en GitHub (Windows y Mac) en cada cambio, y la acelerada, las suyas en el Mac. El control usable (2,8 s; meta, 2 s) se trabaja en E5, parte 1, por decisión del dueño. La primera tanda de 2 horas en GitHub corre el lunes. **Pendiente:** en el Mac de GitHub, a veces un Manna (web o rust) dice que escucha y no contesta en 60 s; pasó cuatro veces el 2026-12-05 y al relanzar pasa. También se arreglaron dos pruebas de E3 que fallaban a veces en Windows (`rust/datos`, por tiempo, y `rust/borde`, por un puerto demasiado alto).
- **Siguiente paso:** E5.

### E5 · Lo que suena: himnario, medios y páginas

- **Qué se hace:** el himnario (catálogo, letras, pista), los medios (imágenes, video y audio, conversión con ffmpeg, copias de vista previa, YouTube con yt-dlp y su intérprete de JavaScript) y las páginas web, con el catálogo de programas y su descarga con huella. Los ajustes de video, del cristal y de las conversiones (sección 9).
- **Tamaño:** grande. Unas 3.400 líneas de las de Manna web.
- **Riesgo:** medio. Maneja programas externos y archivos grandes.
- **Dónde:** rama `app`. En el Mac de desarrollo; en el PC de Leidy, lo de su lista.
- **Cómo se revierte:** `git revert` por módulo.
- **Hecho cuando:**
  - Un himno a 1080p corre en el PC de Leidy dentro de su meta de cuadros perdidos, con el control abierto.
  - Con las medidas de un equipo más holgado, ningún ajuste está activo.
  - Una conversión no le quita cuadros a lo que suena.
  - En un equipo sin Node.js ni Deno, la descarga de YouTube de la prueba funciona.
  - Las pruebas del contrato de esos módulos, escritas al empezar la fase, pasan contra Manna rust.
- **Propuesta de cómo se hace** (2026-12-05, **sin aprobar**). Cada parte en su rama `e5-<parte>`, juntada a `app`, con sus pruebas del contrato escritas antes que su código y vistas fallar contra Manna rust. Son 35 órdenes y rutas del inventario (20 de medios, 5 del himnario, 5 de páginas, 2 de programas, 2 de sistema y 1 del orden) y unas 3.400 líneas de Manna web: medios 1.740, himnario 800, programas 620 y páginas 260.
  0. **El contrato de E5, antes del código:** C1 de las 35 entradas, contra Manna web, con los programas de mentira que ya hay (`scripts/lib/yt-dlp-falso.mjs`, `himnario-falso.mjs`, el ffmpeg que fabrica videos) y la lista de diferencias al día. **Hecha el 2026-12-05** (escrita por Gemini 4 Neon · medium): `test/contrato/c1-himnario`, `c1-medios`, `c1-paginas` y `c1-programas`, con las 35 entradas; contra Manna web pasan, y contra Manna rust quedan «pendiente en Manna rust: E5, parte N» hasta que su parte las encienda. Sin programas de verdad ni internet no se prueban la instalación, la pista instrumental ni la descarga de YouTube: van en `SIN_PROBAR` de `c1-cobertura.test.js`, con su motivo.
  1. **El arranque del control en 2 s** (decisión del dueño, 2026-12-05: se mantiene la meta). Para medir lo de la proyección sin segunda pantalla, la app tiene un modo solo de pruebas, `MANNA_PROYECCION_EN_VENTANA=1`: la proyección se abre en una ventana de 1280 × 720 sobre la principal (pedido del dueño). No reemplaza la prueba con la pantalla de verdad (pantalla completa en otro monitor, su escala). **Medido el 2026-12-05 en el PC de Leidy** (por la depuración de WebView2, solo en 127.0.0.1): con la proyección en la ventana de prueba, «Siguiente» de la orden a la proyección pintada tarda 4 ms (p95, 5 ms; meta, 50 ms) y la memoria con control y proyección es de 310 MB privados (566 MB de conjunto de trabajo; meta, 600 MB). **El control usable, por tramos:** el proceso de WebView2 arranca a los 50 ms, pero el que dibuja la página tarda hasta los 2,19 s; la página empieza a los 2,29 s, queda lista a los 2,62 s y conectada a los 2,78 s. **Unos 2 s son de WebView2 por dentro; lo de Manna son 0,5 s.** Se cambió el orden (la ventana y WebView2 arrancan mientras el servidor busca otro Manna, que desde E4 tarda 1 s): ayuda en frío, pero en caliente no mueve el número. La meta de 2 s no se alcanza en este equipo sin acortar el arranque de WebView2. **El dueño decidió dejarla para E10**, cuando el instalador elija la versión de WebView2 (2026-12-05). Medir en el PC de Leidy dónde se van los 2,8 s (crear WebView2, cargar la página, primer estado) y recortar lo que se pueda; va primero porque cada parte siguiente suma a la página.
  2. **Los programas externos** (`server/core/tools.js` e `install.js`; las descargas, con el `curl` del sistema y la huella con `ring`, que ya está por `rustls`: sin cliente HTTPS nuevo): el catálogo en Rust, detectar, instalar solo de las direcciones fijadas y con su huella, `tools.scan` y `tools.install`, y lanzar siempre con lista de argumentos y atados a la app (en Windows, el job ya los cierra). El «Node.js para YouTube» se baja siempre (sección 3). **Hecha el 2026-12-05** (`rust/servidor/src/programas.rs`): ffmpeg, yt-dlp y Node.js, la copia propia de `<datos>/herramientas/` primero; se baja con `curl -fsSL --proto =https`, se comprueba la huella publicada con `ring` y se prueba el programa nuevo antes de reemplazar al que había; se lanza sin intérprete y se cierra con sus hijos (`taskkill /T` en Windows, el grupo de procesos en Mac). En este Mac, yt-dlp y Node.js reales de sus sitios oficiales se instalaron en 16 s. `GET /api/system/disk` mide y `system.clean` valida, pero no borra hasta las partes 4 a 7; el espacio libre del disco (`free`, `size`), en E8.
  3. **El himnario:** catálogo (los videos mandan), letras, búsqueda, favoritos, la pista instrumental (copia con la segunda pista de sonido, sin recodificar) y «Letras sin música». **Hecha el 2026-12-05** (`rust/servidor/src/modulos/himnario/`, escrita por Gemini 4 Neon · medium), sin la nube. Con el himnario real de este Mac, Manna rust y Manna web dan los mismos 613 himnos, las mismas 46 categorías, los mismos avisos y las mismas búsquedas; con ffmpeg, Manna rust midió los 613 videos en 27 s y sacó una pista instrumental en 121 ms. La copia de vista previa de cada himno llega con la parte 5. Queda por mirar: `c1-un-solo-manna` falló 2 de 6 veces en el contrato completo en este Mac, con todo corriendo a la vez (sola pasa siempre); se suma a la intermitencia del Mac de GitHub.
  4. **Medios, la biblioteca:** imágenes, categorías y su orden, subir, renombrar y quitar. **Hecha el 2026-12-05** (`rust/servidor/src/modulos/medios/`, escrita por Gemini 4 Neon · high): la imagen subida se reconoce por su contenido, su nombre en disco lo pone Manna y nada se escribe ni se borra fuera de `data/media/`; `system.clean` ya borra las imágenes. Quitar del orden lo que ya no existe (`orden::podar`) deja en paz los tipos que Manna rust aún no tiene: con un orden hecho en Manna web con un video y una imagen, borrar la imagen en Manna rust deja el video.
  5. **Medios, lo que suena:** videos y audios, la conversión con ffmpeg (una a la vez, con prioridad baja y cediendo el paso a lo que suena), las copias de vista previa, los subtítulos y el original para el equipo principal. **Hecha el 2026-12-05** (`modulos/medios/clips.rs`, `conversion.rs` y `vista_previa.rs`, escrita por Gemini 4 Neon · high): lo subido se escribe al disco por partes (hasta 8 GB, como Manna web). En este Mac, con ffmpeg de verdad, la conversión de un AVI de 90 s a 1080p corre con prioridad baja (nice 10), se congela al poner un video al aire (SIGSTOP al grupo), sigue al pausarlo y termina en 16 s con su miniatura y su copia para celulares; al apagar no queda ningún ffmpeg. En Windows se corta y se repite: se prueba en la parte 9. El himno ya da su copia de vista previa.
  6. **YouTube** con yt-dlp: varios enlaces, la cola, reintentos y ponerlo al día. **Hecha el 2026-12-06** (`modulos/medios/youtube.rs`, escrita por Gemini 4 Neon · high): a yt-dlp solo le llega una dirección que arma Manna con el identificador validado, después de `--`; el Node.js para el acertijo es siempre el del catálogo (`--js-runtimes node:<ruta>`). Poner al día (`freshen`) solo toca los programas que instaló Manna, compara versiones de verdad (no baja a una más vieja) y baja con su huella por el mismo camino de `tools.install`.
  7. **Páginas web:** agregar, encerrar las propias (`/paginas/:id`) y, en una capa, mirar si la página contesta antes de cargarla (el atajo que quedó de E3). **Hecha el 2026-12-06** en otra sesión (`modulos/paginas.rs`, escrita por Gemini 4 Neon · high): las propias se sirven encerradas (`Content-Security-Policy: sandbox allow-scripts`) con el puente de flechas; si una página contesta se pregunta con el `curl` del sistema, solo `http` y `https` y con tiempo máximo; la capa con una página de internet espera a que conteste y vuelve a mirar sola; `system.clean` borra los archivos de páginas. La página que va en su propia ventana llega con E7. Con las partes 2 a 7, el contrato entero pasa contra Manna rust: 64 de 64, sin pendientes.
  8. **Los ajustes por equipo** de la sección 9 (video de fondo del control, cristal, conversiones), cada uno con su medida, su umbral y su aviso. **Hecha el 2026-12-06** (`web/core/ajustes-equipo.js`, escrita por Sonnet 5.5 de Antigravity, diseño aprobado por el dueño): la ventana de proyección mide los cuadros perdidos cada segundo y, con más del 2 % en 10 s, sin contar los primeros 5 s de cada video, avisa al control del mismo equipo (`BroadcastChannel`; las dos ventanas abren en `127.0.0.1`), que pasa su fondo a la copia de vista previa; el control mide sus cuadros y, con 10 seguidos de más de 33 ms (pasados 10 s de abrirse), pasa el cristal a fondo sólido. Encendido solo, un ajuste dura hasta cerrar Manna (decisión del dueño: no ir y venir en pleno culto; reemplaza el «otro umbral más holgado» de esta sección) y avisa una vez en ámbar. En Ajustes, «Este equipo» lo dice y deja forzarlo (Automático, Completo o Ligero), guardado en el propio equipo. La pantalla que suena nunca pasa a lo ligero. Lo de un video que el equipo no reproduce bien ya lo hacía la prueba de reproducción de Medios, y las conversiones ya ceden el paso (parte 5). Sin cambios en el servidor. Probado en Chrome contra Manna rust: la sección, el aviso, forzar, volver a automático y el cristal. **El umbral del fondo lo fijó la medida en el PC de Leidy** (el plan lo dejaba propuesto): al empezar un video a 1080p se pierden unos 12 cuadros en 4 s y después 1 o 2 sueltos cada pocos segundos (0,26 a 0,48 % en un minuto), y con el fondo ya ligero se pierden igual: no vienen del fondo del control. Con «1 % en 5 s» y luego con «1 % en 10 s» se encendía solo en cada culto; el dueño eligió «2 % en 10 s», con 5 s de margen al empezar o seguir cada video, y con eso no se enciende ninguno.
  9. **Cierre:** en el PC de Leidy, un himno a 1080p con el control abierto (cuadros perdidos y procesador), en reposo, cerrar yt-dlp con sus hijos, la conversión que se corta al sonar, el codificador de la gráfica, las flechas de una página en su ventana y los nombres con tilde. La tanda acelerada del banco y el contrato entero. **Medido el 2026-12-06 en el PC de Leidy**, con la proyección en su segunda pantalla de verdad (1920 × 1080, escala 1,5; la app la abrió sola ahí, a pantalla completa) y himnos reales de 1080p: un minuto de himno con el control abierto perdió el 0,32 % de los cuadros (meta, menos del 0,5 %; el fondo del control, 0,44 %) con el 2,5 % del procesador (12 hilos); en reposo, 0,2 %. Una conversión en curso se cortó al sonar un himno (sin ffmpeg vivo y con 0 cuadros perdidos mientras sonaba) y se repitió al pausarlo; la hizo la gráfica de AMD (`h264_amf`). Los nombres con «ñ» funcionan en el himnario, en Medios y en sus direcciones; la pista instrumental salió en 1,5 s. Al apagar no quedó ningún proceso. Las flechas de una página en su propia ventana pasan a E7, con esa ventana. Windows preguntó por el cortafuegos la primera vez que la app de prueba abrió su puerto (era un archivo temporal nuevo): se pulsó «Cancelar» y quedaron dos reglas de bloqueo para ese archivo, que se quitan al limpiar.
- **Cerrada el 2026-12-06.** Las partes 0 a 8 están juntas en `app` (la 7 la hizo otra sesión) y el contrato entero pasa contra Manna rust, 64 de 64, en este Mac y en Windows y Mac de GitHub. Del cierre en el PC de Leidy (arriba, parte 9) se cumple: el himno a 1080p dentro de su meta (0,26 a 0,48 % sin contar el arranque), ningún ajuste encendido, la conversión que se corta al sonar, la gráfica de AMD, yt-dlp con sus hijos y los nombres con tilde; después, ya con el PC libre, instalar ffmpeg desde Manna (el `.zip` de 115 MB de gyan.dev, con su huella, en 12 s, sin restos). La tanda acelerada del banco cumple sus cuatro metas (50 pantallas vuelven en 2 s; «Siguiente» p95 13,4 ms; 0 distintas en 19 fallos; memoria de 16 a 16,9 MB). **Queda:**
  - Al empezar un video a 1080p en WebView2 se pierden unos 12 cuadros en 4 s: para E10, con la versión de WebView2.
  - Al arrancar, Manna rust espera la revisión de los programas antes de abrir el servidor (lo pide el contrato, como Manna web; en el PC, 2,8 a 4,3 s hasta contestar): conciliarlo con «la ventana no espera» en E10.
  - `paginas::pedir` baja la página entera en vez de cortar tras las cabeceras (en Google Docs, 1,3 s contra 0,7 s): la otra sesión lo prepara, con su prueba en `c1-paginas` marcada pendiente.
  - Las flechas de una página en su propia ventana pasan a E7.
  - La intermitencia de `c1-un-solo-manna` en el contrato completo, **arreglada el 2026-12-06**: los sitios de mentira de otras pruebas escuchan en 127.0.0.1 con un puerto del sistema, y un Manna que escucha en todas las direcciones puede abrir el mismo número; las peticiones del arnés llegaban entonces al sitio («<html><body>…» en vez de JSON). Se reproducía siempre corriendo juntas `c1-paginas` y `c1-un-solo-manna`; ahora A y B se eligen fuera del rango que reparte el sistema, y el sitio de la capa ya no suelta su puerto. `intermediario` («un cierre ordenado…») falló una vez con todo a la vez y no se ha vuelto a ver: si vuelve, guardar su salida.
- **Ruta ODD:** grande (varias sesiones) · riesgo medio (programas externos y archivos grandes) · ramas `e5-*` juntadas a `app` · `git revert` del merge de cada parte · cerrada.
- **Reparto propuesto** (antes de cada encargo se pregunta el modelo, como pide el enrutador):

  | Parte | Quién | Por qué |
  | --- | --- | --- |
  | 0, 3, 4 y 7 | Gemini 4 Neon · medium escribe; Opus corre y revisa | Se traducen de Manna web con la especificación cerrada |
  | 1 | Opus | Medir en el PC de Leidy y decidir qué recortar |
  | 2, 5 y 6 | Neon · high; Opus revisa | Programas externos, descargas con huella y procesos que hay que cerrar: riesgo |
  | 8 | Opus decide; Neon · high escribe | Umbrales y avisos que se ven |
  | 9 | Opus | El PC de Leidy y leer los resultados |

- **Necesita:** la **segunda pantalla** conectada al PC de Leidy para el himno al aire (la meta de cuadros perdidos se mide en la proyección), y su permiso para leer (sin tocar) el himnario de su carpeta `Contenido`, o copiar unos himnos de prueba.
- **Siguiente paso:** E6.

### E6 · Las presentaciones, con DeckCraft

- **Qué se hace:** los 16 obstáculos de la sección 10, cada uno con su prueba: convertir con DeckCraft, pasar con animaciones por el puente, las letras (buscar, instalar y subir), el traductor de Keynote, el aviso de lo que Manna sabe y sus tres salidas, y el ajuste de las presentaciones animadas.
- **Tamaño:** grande. Unas 2.500 líneas de las de Manna web: todo `server/modules/slides/`, menos la automatización de PowerPoint.
- **Riesgo:** alto: es donde una presentación de último momento puede salir mal en pleno culto.
- **Dónde:** rama `app`, y la copia de DeckCraft si hay que arreglar allí. En el Mac de desarrollo; en el PC de Leidy, lo de su lista.
- **Cómo se revierte:** `git revert`. Una presentación ya convertida sigue siendo sus imágenes.
- **Hecho cuando:**
  - Con cada presentación del banco, Manna rust da lo mismo que Manna web, diapositiva por diapositiva.
  - Un Keynote fabricado da el mismo PowerPoint que da Manna web.
  - Una presentación con una letra que falta lo dice en su ficha y se puede proyectar igual.
  - En el PC de Leidy, las transiciones de una presentación animada van a 30 cuadros por segundo o más (propuesto).
  - La lista de graves no creció, y el dueño la revisó.
- **Aprobada por el dueño el 2026-12-06** (decisión 95), con presentaciones públicas de internet para el banco y permiso para una rama en la copia de DeckCraft.
- **Cómo se hace.** Cada parte en su rama `e6-<parte>`, juntada a `app`, con sus pruebas del contrato escritas antes que su código y vistas fallar contra Manna rust. Son 13 órdenes y rutas del inventario y unas 2.360 líneas de Manna web (`server/modules/slides/` sin `powerpoint.js`): la orden 757, el traductor de Keynote 1.040 (`keynote.js`, `iwa.js` y `grafico.js`), las letras 331, `pptx.js` 136 y `deckcraft.js` 96.
  0. **El contrato de E6, antes del código:** C1 de las 13 entradas, contra Manna web, con lo que ya se fabrica (`scripts/lib/pptx.mjs`, `keynote.mjs`, `letra.mjs`, `pdf.mjs` y `deckcraft-falso.mjs`), y la aplicación PowerPoint como diferencia declarada: no entra en Manna rust, aunque `POST /api/slides/powerpoint` sí, porque es la ruta por la que se sube un PowerPoint o un Keynote para DeckCraft. El banco de fidelidad (`scripts/banco-fidelidad.mjs`) listo para correr contra Manna rust. **Y el juego de presentaciones del banco, bajado de internet** (el dueño no tiene las de la medición, 2026-12-06): presentaciones públicas que se puedan usar, que cubran lo difícil (animaciones y transiciones, diapositivas ocultas, letras que no están en el equipo y letras incrustadas, viñetas con símbolo, cuadros de texto que se ajustan, gráficos, tablas, video y audio dentro) y algunos Keynote; cada una con su origen y su licencia anotados, fuera de git (`MANNA_PRESENTACIONES_REALES`). Con ellas se saca primero la referencia de Manna web. **El contrato, hecho el 2026-12-06** (escrito por Gemini 4 Neon · medium): `test/contrato/c1-presentaciones.test.js`, 7 pruebas con las 13 entradas; contra Manna web pasan, y contra Manna rust quedan «pendiente en Manna rust: E6, parte N». `POST /api/slides/powerpoint` (por donde se sube un PowerPoint o un Keynote) queda pendiente de la parte 2, y las que usan el DeckCraft de mentira se saltan en Windows, donde ese guion no se ejecuta. **El juego de presentaciones, reunido el 2026-12-06** (lo buscó y comprobó Sonnet de Claude Code, y Opus lo revisó abriendo cada archivo): 18 archivos, 14 `.pptx` y 4 `.key`, 70 MB, en `data/presentaciones-internet/` del Mac de desarrollo (fuera de git), con su origen, su licencia (casi todas CC BY 4.0, de Zenodo; dos de prueba de apache/poi, Apache-2.0) y lo que trae cada una en su `LEEME.md`. Cubren animaciones, transiciones, ocultas, letras raras e incrustadas, viñetas, ajuste al contenido, tablas, gráficos, audio, video y 4:3. Solo una es de iglesia, y los Keynote son charlas técnicas en inglés: lo que traen por dentro se ve al traducirlos (parte 5).
  1. **DeckCraft como programa:** `deckcraft` y `deckcraft-web` en el catálogo de `programas.rs`, con versión fija y su huella. Por la decisión 93 (Q7), el programa de órdenes sale de la copia (`delosriosmedia/deckcraft`), compilado en GitHub para Windows y Mac: así las imágenes, las miniaturas y la proyección salen del mismo dibujante (cierra S61). **Hecha el 2026-12-06.** En la copia (`delosriosmedia/deckcraft`, rama `manna`), el flujo `manna-cli.yml` compila el programa de órdenes para Windows x64 y Mac (Apple e Intel), con las letras de craft-fonts dentro (unos 45 MB cada uno), y lo publica con su `SHA256SUMS.txt`: release `manna-cli-0.12.0-1`, con el visto bueno del dueño. Su `info` y su `render --all --scale` dicen lo que espera Manna (tamaño, ocultas, `slide-NN.png`). En Manna rust (`programas.rs`, escrito por Gemini 4 Neon · high), `deckcraft` y `deckcraft-web` (una carpeta, con su versión en `version-manna.txt`, que se reemplaza entera solo después de comprobarla) en el catálogo, en versión fija. Probado de verdad: en este Mac se instalan en 4 y 2 s, y en el PC de Leidy en 6 y 4 s; el instalado lee las 28 diapositivas y las 3 ocultas de una presentación real.
  2. **Las presentaciones:** convertir un PowerPoint con DeckCraft en la cola de la parte 5 de E5 (prioridad baja, saltando las ocultas); el PDF por páginas desde el navegador; el tipo `slides` con los mandos de una imagen; renombrar, quitar, `slides.live` y `slides.reconvert`; las categorías y el orden de Medios con presentaciones; y `system.clean` del grupo `slides`. **Hecha el 2026-12-06.** `rust/servidor/src/modulos/presentaciones/` (`mod.rs`, `deckcraft.rs`, `pptx.rs` y `rutas.rs`, unas 2.300 líneas), escrito por Gemini 4 Neon · high; Opus lo revisó y arregló. La cola convierte de a una presentación, con DeckCraft a prioridad baja (`info`, y `render --all` de las diapositivas y de las miniaturas, saltando las ocultas), avance en las tareas y DeckCraft cerrado con sus hijos al quitar la presentación o cerrar Manna. Arreglos de la revisión: `tareas.rs` publicaba con `tokio::spawn` desde el hilo que lee la salida de DeckCraft, que no es de tokio, y entraba en pánico (ahora publica al momento si no hay runtime); préstamos y avisos de clippy. **El lector de `.pptx` usa `miniz_oxide` 0.9.1 (decisión 96)** en vez del descompresor DEFLATE que Neon escribió a mano: es la misma versión que Tauri ya trae por `png` y `flate2`, así que no suma nada nuevo al programa, y quita unas 270 líneas que habría que mantener. Comprobado: 92 pruebas de Rust, clippy y `cargo deny`; `c1-presentaciones` contra Manna rust pasa 3 y deja 4 pendientes (partes 3 a 5), y contra Manna web, 7 de 7; con el DeckCraft de verdad (`manna-cli-0.12.0-1`), 4 presentaciones de internet salen bien (la de las ocultas da 25 páginas, sin sus 3 ocultas, y las animadas quedan con animaciones).
  3. **Las letras:** las del sistema y las que bajó Office, las que faltan y sus gemelas, buscarlas e instalarlas de los tres repositorios libres, y «Subir una letra». **Hecha el 2026-12-06.** `presentaciones/letras.rs` y lo suyo en `mod.rs` (`missingFonts` y `replacedFonts`, `GET /api/slides/{id}/fuentes`, `POST /api/slides/letra`, `slides.installFonts` y la búsqueda sola una vez por presentación en cada arranque), más en `programas.rs` una consulta con `curl` con tope de bytes y las puertas de `reg` (Windows) y `open` (Mac); escrito por Gemini 4 Neon · high, revisado por Opus. Distinto de Manna web: no se piden las letras a Office convirtiendo con PowerPoint, que Manna rust no tiene. Comprobado: 97 pruebas de Rust y clippy en Mac y en Windows (con cargo-xwin); `c1-presentaciones` contra Manna rust pasa 5 y deja 2 pendientes (partes 4 y 5); el contrato entero, 70 pasan y 10 pendientes; con las 14 presentaciones de internet y las letras de este Mac, las que faltan y las gemelas salen iguales que en Manna web (14 de 14); y con los repositorios de verdad, en una carpeta temporal, bajó Maven Pro y Titillium Web y dejó como faltante Helvetica Neue (Google da otra letra con ese nombre y se rechaza). **Queda** (también de la parte 2): al convertir de nuevo, Manna rust no pone al día los pasos de esa presentación en los órdenes (`services.order.refresh` de Manna web), porque `orden.rs` aún no lo ofrece.
  4. **DeckCraft con animaciones:** servir su carpeta, el original, las letras y su estado (`POST /api/slides/deckcraft`); «Siguiente» nunca vuelve atrás y, sin noticias en 25 s, va como imágenes. **Hecha el 2026-12-06.** En `presentaciones/mod.rs`, el espacio `deckcraft`, lo último que dijo la ventana del proyector (25 s), `GET /api/slides/{id}/original` y `POST /api/slides/deckcraft` (solo el equipo principal), y el `dar_paso` del tipo; en el rasgo `Tipo`, `siguiente` (el `peek` de Manna web), que la proyección usa para decir `{ animation: true }`; y `proyeccion::avanzar`, para seguir con el orden pasada la última diapositiva. Escrito por Gemini 4 Neon · high, revisado por Opus: los candados van siempre de la proyección a las presentaciones, nunca al revés, y se arregló que dos toques de «Siguiente» a la vez contaran como una tecla. Sin la parte de PowerPoint en vivo, que Manna rust no tiene. Comprobado: 100 pruebas de Rust, clippy en Mac y en Windows, `c1-presentaciones` contra Manna rust con 6 pasan y 1 pendiente (parte 5), y el contrato entero con 71 y 9 pendientes. Con el DeckCraft web de verdad en una pantalla se prueba en el cierre (parte 8).
  5. **El traductor de Keynote en Rust:** el mismo `.key` fabricado da el mismo `.pptx` que Manna web. **Hecha el 2026-12-06.** `presentaciones/keynote/` (`mod.rs`, `iwa.rs` con Snappy y protobuf, y `grafico.rs`, unas 2.900 líneas) y el escritor de `.pptx` en `pptx.rs`; un `.key` subido se traduce en `spawn_blocking` con hora límite de 3 min (el traductor la revisa en sus bucles: un hilo no se puede matar como el `Worker` de Manna web). Escrito por Sonnet de Claude Code · high, que lo comparó él mismo con Manna web; Opus repitió la comparación. **El `.pptx` sale idéntico, parte por parte y byte a byte, en 132 casos**: 8 fabricados con `makeKey`, 120 al azar (gráficos de cada tipo, degradados, viñetas, formas y animaciones) y los 4 Keynote de internet; Sonnet probó además 260 variaciones de los reales y 160 archivos dañados (los que Manna web rechaza, Manna rust también). Comprobado: 115 pruebas de Rust, clippy en Mac y en Windows, `c1-presentaciones` 7 de 7 contra los dos, y el contrato entero contra Manna rust con 72 pasan, ninguno falla y 8 pendientes, todos de E8. Puede salir distinto solo con archivos trucados que pasan topes que Manna web no tiene.
  6. **El ajuste de las presentaciones animadas** (sección 9): si DeckCraft no mantiene la fluidez, va como imágenes, decidido al abrirla o entre diapositivas, nunca a mitad de una animación; en Ajustes › Este equipo, como los de E5. **Hecha el 2026-12-06** (opción A del dueño, decisión 97): la fila «Presentaciones con animaciones» en Ajustes › Este equipo (Automático, Completo y Ligero). En Automático, la ventana del proyector mide 1 s con `requestAnimationFrame` tras cada tecla que le manda a DeckCraft y se lo cuenta al control; con dos animaciones seguidas por debajo de 30 cuadros por segundo, el control enciende «ligero» hasta cerrar Manna y avisa en ámbar. Encendido con DeckCraft abierto, se espera a que llegue a otra diapositiva, se cierra el marco y se le dice al servidor `POST /api/slides/deckcraft { id, off: true }`, que olvida lo dicho para que «Siguiente» vaya por imágenes al momento (en Manna rust y en Manna web; en el contrato solo contra Manna rust mientras la referencia sea la 1.73.2, `diferencias.md`, punto 6). Escrito por Sonnet de Claude Code · high, revisado por Opus. Comprobado: `npm test` 370 pasan y 2 saltadas, la prueba nueva de `test/diapositivas.test.js` falla sin el cambio del servidor y pasa con él, `c1-presentaciones` 7 de 7 contra los dos, el contrato entero contra Manna rust con 72 y 8 pendientes de E8, clippy, y la fila vista en un Chrome a 1280 px. El 30 se confirma en el PC de Leidy (parte 8). De paso: la prueba `cortafuegos::guion_real_en_windows_se_lee` falló una vez en el Windows de GitHub porque su PowerShell tardó más de 15 s con las demás pruebas a la vez; pasó en la corrida siguiente.
  7. **El banco de fidelidad:** Manna rust contra Manna web, diapositiva por diapositiva, con las inventadas y las bajadas de internet. **Hecha el 2026-12-06 en el Mac** (Opus): con el mismo DeckCraft para los dos, el de la copia (`manna-cli-0.12.0-1`, con `MANNA_DECKCRAFT_CLI`), **Manna rust da las mismas imágenes que Manna web, byte a byte, en las 24 presentaciones** (6 inventadas y las 18 de internet, Keynote incluidos), y las mismas letras faltantes; el banco detecta una sola diapositiva cambiada (probado alterando una huella). La referencia ahora apunta con qué DeckCraft se dibujó (`deckcraft`, que antes decía siempre 0.10.0). Entre el DeckCraft original 0.10.0 y el de la copia, las inventadas salen iguales y en las reales cambian 53 de 386 diapositivas (37 de ellas en la de letras incrustadas, donde la copia usa la letra que trae el archivo y algunas líneas se cortan en otro sitio; SSIM mínimo 0,88): en el cierre se mira con PowerPoint cuál se parece más. Falta la referencia de Windows, en el cierre (parte 8).
  8. **Cierre en el PC de Leidy:** una presentación animada a 30 cuadros por segundo o más (propuesto), letras, Keynote, convertir sin quitarle al culto y la lista de graves, que revisa el dueño. **Hecha el 2026-12-06** en el PC de Leidy, libre y con permiso del dueño, con su segunda pantalla y la app de Manna rust compilada en el Mac:
     - DeckCraft (`manna-cli-0.12.0-1`) se instaló desde Manna en 4 s, y DeckCraft con animaciones en 2 s.
     - 7 presentaciones convertidas en 0,5 a 4,7 s (los Keynote, en 0,5 y 3,1 s). Dos con letras que faltan en ese equipo (Arial Unicode MS y Gisha) lo dicen en la ficha y se proyectan igual.
     - **Fluidez con DeckCraft en la segunda pantalla:** la 03 (15 pasos) va a 55 cuadros por segundo como mínimo y 57,4 de mediana; la 09 (12 pasos, con imágenes de 3 a 4 MB), a 47,4 como mínimo y 56,9 de mediana. Ninguna baja de 30 y el ajuste no se encendió. Como imágenes, a 61. Algún cuadro suelto tarda hasta 300 ms al llegar a una diapositiva pesada de la 09.
     - **El ajuste, de punta a punta:** con dos animaciones lentas simuladas se encendió y avisó en ámbar; la animación en curso siguió con DeckCraft y, en la diapositiva siguiente, pasó a imágenes sin mandarle más teclas.
     - **Convertir mientras suena:** el himno a 1080p perdió el 0,53 % de los cuadros solo (20 s) y el 0 % con DeckCraft convirtiendo 39 diapositivas al lado (25 s).
     - **Banco de fidelidad en Windows:** la referencia de Manna web con el DeckCraft de la copia (`referencia-win32-x64.json`), y Manna rust igual en las 24 presentaciones. El banco ahora reintenta al borrar su carpeta: en Windows el programa recién cerrado tarda en soltarla.
     - El PowerPoint del PC no usa las letras incrustadas de Google Slides (`.fntdata`) de la 09 y pone otra, así que no sirve para elegir entre los dos DeckCraft. Los dos dibujan Raleway; el de la copia usa la que trae el archivo.
     - No se midió el procesador: leído desde la sesión de SSH dio 0.
     - En el PC no quedó nada de la prueba. Las dos reglas de bloqueo que dejó el aviso del cortafuegos se quitaron con permiso del dueño.
- **Cerrada el 2026-12-06.** Las partes 0 a 8 están juntas en `app`; `c1-presentaciones` pasa 7 de 7 contra Manna rust y contra Manna web, el contrato entero contra Manna rust pasa con 72 y 8 pendientes de E8, y GitHub está en verde en Mac y en Windows. Del «hecho cuando»: el banco da lo mismo que Manna web en las 24 presentaciones, en el Mac y en Windows; el Keynote, el mismo `.pptx` en 132 casos; una letra que falta sale en la ficha y se proyecta; y en el PC de Leidy la animada va a 47 cuadros por segundo como mínimo. **La lista de graves no creció:** nada de lo que queda impide pasar una presentación en el culto. **Queda:**
  - ~~Al convertir de nuevo, los pasos de esa presentación en los órdenes no se ponen al día.~~ **Resuelto el 2026-12-06:** `orden::refrescar` (el `refresh` de Manna web), con su prueba.
  - Un cuadro suelto de hasta 300 ms al llegar a una diapositiva pesada con DeckCraft. **Medido el 2026-12-06 en el PC de Leidy:** es de DeckCraft, no de Manna (escondiendo la imagen de debajo sigue igual: 283 ms en las diapositivas 2, 11, 12 y 22 de la 09, también en la segunda pasada). DeckCraft dibuja de antemano la diapositiva siguiente en otro hilo, pero en su versión web, sin hilos, no lo hace (`start_prefetch` de `crates/ui-egui/src/show/render.rs` de la copia). **Resuelto el 2026-12-06** en la copia (rama `manna-precarga-web`, juntada a `manna`, escrita por Sonnet de Claude Code · high): la versión web prepara la diapositiva siguiente cuando la actual lleva 1,2 s quieta y no suena nada. Medido en el PC de Leidy con la 09: el cuadro más lento al llegar bajó de 283 a 18 ms, y los de 100 a 200 ms de las animadas, a 17. Publicada como `manna-web-0.12.0-4`, con el visto bueno del dueño; Manna rust y Manna web la piden desde entonces (se pone al día sola al abrir con el icono).
  - ~~Instalar una letra en Windows no se probó en el PC.~~ **Resuelto el 2026-12-06:** se prueba en cada versión en el Windows de GitHub, que se borra al terminar (`en_windows_instala_la_letra_en_el_usuario_y_la_apunta_en_el_registro`): la carpeta de letras del usuario, el valor en `HKCU` y que Manna la vea; después la quita.
  - **Cuál DeckCraft dibuja más fiel la 09 (letras incrustadas), comparado con Google Slides el 2026-12-06**, donde se hizo: la primera línea mide 1.260 px en Google Slides y 1.262 en los dos DeckCraft; la copia queda a la misma altura que Google Slides y el original 2 px más abajo. Los cortes de línea difieren en un párrafo cada uno, por esos 2 px. Los dos son igual de fieles y la copia dibuja con la Raleway que trae el archivo (el original, sin ella, usa otra parecida): se queda la copia. El PowerPoint del PC no sirve de referencia: no usa esas letras.
  - ~~La prueba `cortafuegos::guion_real_en_windows_se_lee` es intermitente en el Windows de GitHub.~~ **Resuelto el 2026-12-06:** falló dos veces porque PowerShell tardó más de 15 s en arrancar con las demás pruebas a la vez; la prueba le da 90 s (`ejecutar_guion_con`) y Manna sigue con sus 15.
  - El `off` de `POST /api/slides/deckcraft` llega a Manna web en su próxima versión; mientras, C1 lo prueba solo contra Manna rust.
- **Ruta ODD:** grande (varias sesiones) · riesgo alto (lo que se proyecta en pleno culto) · ramas `e6-*` juntadas a `app` · `git revert` del merge de cada parte; una presentación ya convertida sigue siendo sus imágenes · empezar por las partes 0 y 1.
- **Reparto propuesto** (antes de cada encargo se pregunta el modelo, como pide el enrutador):

  | Parte | Quién | Por qué |
  | --- | --- | --- |
  | 0 y 4 | Gemini 4 Neon · medium escribe; Opus corre y revisa. Buscar las presentaciones en internet: Neon · medium | Se traducen de Manna web con la especificación cerrada; buscar y juntar fuentes es lo suyo |
  | 1 | Opus | Toca la copia de DeckCraft y su compilación en GitHub, otro repositorio |
  | 2 y 3 | Neon · high; Opus revisa | Archivos subidos, descargas y letras que se instalan en el equipo |
  | 5 | Carbon · medium o Neon · high | El traductor tiene que dar el mismo archivo que Manna web: es lo más delicado de leer y escribir |
  | 6 | Sonnet 5.5 de Antigravity | Interfaz, como la parte 8 de E5 |
  | 7 y 8 | Opus | Medir y comparar en los equipos de verdad |

- **Necesita del dueño:** aprobar E6; permiso para compilar el programa de órdenes en el repositorio de la copia de DeckCraft (decisión 93); y, en el PC de Leidy, permiso para instalar letras de prueba en su usuario y quitarlas al terminar.
- **Siguiente paso:** E7. Con E6, Manna rust ya hace un culto completo.

### E7 · El navegador integrado

- **Qué se hace:** el módulo del navegador, con sus reglas de seguridad (sección 5): pestañas, direcciones, historial, descargas, «Importar» y «Cerrar todas las sesiones». El ajuste de las pestañas.
- **Bloqueo de anuncios en las pestañas (decisión 89):** se mide la memoria de YouTube y de una página con publicidad, con y sin bloqueo; se queda solo si la baja.
- **Tamaño:** grande.
- **Riesgo:** alto. Entra contenido de internet a la misma ventana del culto, con cuentas de cualquier persona, y Google puede cambiar su trato cuando quiera.
- **Dónde:** rama `app`. Se puede adelantar en paralelo desde E3. En el Mac de desarrollo; en el PC de Leidy, lo de su lista, que aquí es casi todo: el motor es otro.
- **Cómo se revierte:** el módulo se oculta con un ajuste y se quita con `git revert`. Revertir ofrece borrar el perfil del navegador, con sus sesiones.
- **Hecho cuando:**
  - Una prueba falla si aparece `invoke_handler` sin manifiesto, si Tauri es anterior a la 2.11.1 o si una capacidad nombra las vistas del navegador.
  - Desde una pestaña, una orden a Manna recibe 403.
  - Una petición desde 127.0.0.1 con `Host: otro.ejemplo` no es el equipo principal.
  - «Cerrar todas las sesiones» deja el perfil vacío: WhatsApp Web vuelve a pedir su código.
  - Las sesiones de WhatsApp Web y, si E1 lo permitió, de Google sobreviven a reiniciar el equipo.
  - En el PC de Leidy, con tres pestañas abiertas, se siguen cumpliendo las metas de «Siguiente» y de video.
- **Siguiente paso:** E8.
- **Aprobada por el dueño el 2026-12-06** (decisión 98), con **Q10: las sesiones se quedan** hasta que alguien pulse «Cerrar todas las sesiones», con el aviso siempre a la vista y la pregunta al apagar.
- **Cómo se hace.** Cada parte en su rama `e7-<parte>`, juntada a `app`, con sus pruebas escritas antes que su código. La base es lo que funcionó en la prueba E1 (`prueba-e1/app/src/` de la rama `prueba/app-nativa`: vistas hijas, perfil fijo, compartir por dentro). El diseño de la pestaña Navegador es de la otra sesión (las tres pestañas principales de E8, decisión 94): E7 usa su diseño y, mientras esas pestañas no estén, el navegador se abre con un botón provisional.
  0. **La red de seguridad:** las pruebas de las reglas de la sección 5. Una prueba falla si aparece `invoke_handler` sin manifiesto, si Tauri es anterior a la 2.11.1 o si una capacidad nombra las vistas del navegador; una orden desde una pestaña recibe 403; una petición desde 127.0.0.1 con `Host: otro.ejemplo` no es el equipo principal (diferencias del contrato, punto 4); y las pestañas no navegan a las direcciones de Manna. **Hecha el 2026-12-06** (escrita por Gemini 4 Neon · high, revisada por Opus): la regla 3 en `http.rs` (`es_host_de_manna`: 127.0.0.1, localhost, `[::1]`, el nombre en la red con `.local` y sus sufijos, o una IPv4 del equipo, con o sin puerto; sin `Host` o con otro, no es el equipo principal), con su prueba; `test/contrato/c1-navegador.test.js` (falla con el Manna rust de antes y pasa con el nuevo; Manna web la salta); y `rust/app/tests/seguridad.rs` con las reglas 1, 2 y 4 (`PREFIJO_NAVEGADOR = "nav-"` para las vistas del navegador). Comprobado: 117 pruebas de Rust y las 5 de seguridad, clippy en Mac y en Windows, el contrato entero contra Manna rust con 74 y 8 pendientes de E8, y la app de verdad en el Mac: su ventana entra como equipo principal y con un `Host` ajeno se pide el nombre.
  1. **Las pestañas:** vistas hijas (plan A, Tauri fijado exacto) con el perfil fijo y aparte (`profile_identifier`, comprobando la versión de WebView2); abrir, cerrar y cambiar; dirección, atrás, adelante y recargar; las que no están delante se duermen (decisión 90). Solo en el equipo principal. **Hecha el 2026-12-06, sin barra** (decisión del dueño: la barra espera el diseño nuevo de la otra sesión), escrita por Opus de Claude Code · xhigh: `rust/servidor/src/modulos/navegador.rs` (el servicio `Navegador` con el rasgo `Motor` que la app conecta; sin app, 409) y `rust/app/src/navegador.rs` (las vistas hijas `nav-<id>` con perfil aparte, Tauri con `unstable`). Órdenes `navegador.abrir {url} → {id}`, `cerrar`, `elegir`, `ir {id, url}`, `atras`, `adelante`, `recargar`, `hueco {x, y, ancho, alto}` (píxeles CSS; repetir el mismo no hace nada y una ráfaga se coloca una vez) y `mostrar {visible}`, solo de la ventana principal con `system.admin`. Estado `navegador` solo para esa ventana: `{ disponible, visible, activa, pestanas: [{ id, url, titulo, cargando, atras, adelante }] }`. Una dirección de Manna da 400 y una página que salta a ella se cancela. Probado en la app de verdad en el Mac (dos pestañas, hueco al píxel, cambio, navegar, atrás y adelante, 305 huecos seguidos, cerrar, nada queda al apagar). **Dormir en Windows y la prueba en el PC de Leidy, hechos el 2026-12-06:** con el permiso del dueño se usan directamente `webview2-com` y `windows-core` (las mismas versiones que trae wry, sin nada nuevo que bajar) para `TrySuspend` de la pestaña que se esconde. En el PC de Leidy: la vista a la vista mide 960 × 540 justo en el hueco (escala 1,25), las demás quedan escondidas, ir, atrás y adelante bien, una dirección de Manna da 400, nada queda al apagar; y la escondida queda dormida (con un reloj que anota cada medio segundo, 6 s sin una sola anotación mientras estuvo escondida). Con tres pestañas, WebView2 sube de 925 a 1.256 MB; con el navegador escondido baja a 881. **Queda:** recolocar al cambiar el tamaño en Mac (hecho, sin probar). El perfil de las pestañas vive en `%LOCALAPPDATA%\es.manna-iglesia.manna` del equipo. En Mac la ventana principal pasa a barra de título transparente (como en E1) para que la interfaz y las pestañas cuadren.
  2. **Ventanas emergentes y enlaces:** las de ingreso (con tamaño, como «Iniciar sesión con Google») en una ventana sin bordes del mismo perfil; un `target=_blank`, como pestaña.
  3. **Historial y descargas:** el historial lo lleva Manna rust, con tope; las descargas van a una carpeta de Manna, se ven como tareas y se llevan a Medios con «Importar», reconocidas por su contenido. Nunca se ejecuta nada. **Partes 2 y 3 hechas el 2026-12-06** (Opus de Claude Code · xhigh, el mismo de la parte 1), probadas en la app en el Mac. Emergentes: la que trae tamaño o posición se abre sin bordes con el mismo perfil (`Create`), conserva su vínculo con la página que la abrió, se ve solo con su pestaña delante y se cierra con `window.close()`, con su pestaña o al ocultar el navegador; `target=_blank` abre una pestaña nueva; las direcciones de Manna se niegan. Historial: cada página al terminar de cargar, tope de 1000, en `data/navegador.json`; `GET /api/navegador/historial?desde=&max=` y `navegador.borrarHistorial`. Descargas a `data/navegador/descargas/`, nunca se abren; `descargas` en el estado `navegador` (`{ id, nombre, estado: bajando|lista|fallo|importada, bytes, tarea, medio }`), `navegador.importar {id}` a Medios por el mismo camino que una subida (reconocida por su contenido; lo demás, 415) y `navegador.quitarDescarga {id}`. **Queda:** probar emergentes y descargas en Windows (PC de Leidy, con el ingreso de Google de verdad); Tauri no da el avance de una descarga; una emergente sin bordes no se cierra a mano (la barra podría ofrecerlo); en Mac, `window.close()` necesita un método añadido al delegado de wry (revisarlo si sube Tauri); importar dos veces seguidas la misma descarga la duplica.
  4. **Las sesiones (Q10):** «Cerrar todas las sesiones» siempre a la vista y en Ajustes, que vacía el perfil entero; la pregunta al apagar y el recordatorio si se cerró sin preguntar; sin autorrelleno, sin guardar contraseñas y sin notificaciones de los sitios. **Hecha el 2026-12-06, sin botones** (los pone el diseño de la otra sesión), escrita por Opus de Claude Code · xhigh. Órdenes `navegador.cerrarSesiones` (cierra pestañas y emergentes, vacía el perfil entero —en Mac con la API del almacén de WebKit, en Windows con `ClearBrowsingDataAll`— y comprueba leyendo sus cookies que no quedó ninguna; después, el historial y las descargas de Manna), `navegador.dejarSesiones`, `navegador.cerrarEmergente { de }` y `system.shutdown { sesiones: "cerrar" | "dejar" }` (sin elegir, apaga como siempre). En el estado `navegador`: `sesiones` (el perfil tiene datos de sitios), `recordarSesiones` (Manna se cerró sin que nadie eligiera: un corte de luz, el equipo apagado, la ventana cerrada a mano) y `emergentes: [{ de, titulo }]`. Los sitios no muestran notificaciones; WebView2 no guarda contraseñas ni autorrellena (WKWebView tampoco). **Probada en el PC de Leidy:** la sesión de un sitio (cookie y `localStorage`) sobrevive a apagar y a reiniciar Manna, el aviso sale tras un cierre sin preguntar, la emergente se cierra, «Cerrar todas las sesiones» tarda 1,4 s y después no queda nada, tampoco al volver a abrir; las notificaciones salen negadas. **Hallazgo y arreglo:** en Windows la app va en un *job* que mata WebView2 al salir, y Chromium escribe las cookies en disco por tandas (unos 30 s): una sesión abierta justo antes de apagar se perdía (con 40 s de espera, no). Ahora, al apagar o reiniciar, la app cierra sus ventanas y espera (hasta 5 s) a que el proceso de WebView2 termine solo, antes de abrir la copia nueva de un reinicio (`soltar` de `ventana::arrancar`). El reinicio volvió en 3,4 s con la sesión intacta.
  5. **Compartir una pestaña a la proyección por dentro** (decisión 86), sin la ventana del sistema y sin tocar los mandos de Manna. **Hecha el 2026-12-06, sin botones** (los pone el diseño de la otra sesión), escrita por Gemini 4 Neon · high en tres encargos (servidor, app y Mac, Windows) y revisada y probada por Opus. Órdenes `navegador.compartir { id }` (sin la proyección encendida, 409) y `navegador.dejarDeCompartir`; `compartida` en el estado `navegador`; lo que está al aire es el tipo `share` con `nativa: true`, y la pantalla de proyección no usa WebRTC (`web/modules/web/share.js` deja el fondo negro). Otra cosa al aire, cerrar la pestaña, «Cerrar todas las sesiones» o apagar la proyección dejan de compartir. **Cómo se ve** (decisión del dueño): mientras la pestaña está delante, la app captura su hueco de la ventana principal y lo pinta encima de la proyección (Mac: ScreenCaptureKit sin pedir permiso, con `objc2-screen-capture-kit`, `objc2-core-media` y `objc2-core-video` 0.3.2, aprobadas por el dueño; Windows: Windows.Graphics.Capture y DirectComposition con `windows` 0.62.2, la que ya traía wry); si el operador oculta el navegador o elige otra pestaña, la vista de la pestaña pasa a la ventana de proyección (`reparent`), viva y sin dormirse, y vuelve a su hueco al regresar; con «Negro» o «Solo fondo» se esconde. Mientras se comparte, la imagen tapa las capas. **Probado** en la app del Mac (proyección en ventana) y en el PC de Leidy (segunda pantalla de verdad), con una página que cambia de color cada 300 ms: en vivo en los dos modos, Negro y vuelta, de vuelta delante sin recargarse, otra pestaña delante, dejar de compartir y 409 sin proyección. **El espejo en el Control (V9 de la ventana nueva, 2026-12-07):** mientras la pestaña está en la ventana de proyección, la app captura esa ventana con el mismo mecanismo y la pinta, ajustada sin deformar, en el rectángulo de la vista al aire de la ventana principal; la web lo da con `navegador.espejo { x, y, ancho, alto }` (o `null`), solo desde la ventana principal, y lo esconde mientras algo de la página cae encima, fuera de Control, con Negro o Solo fondo. `compartir` va ahora de una ventana de origen (con su recorte) a una de destino (entera, o en un rectángulo); en Mac la vista del espejo deja pasar el ratón a la página y sus cuadros van al ancho en que se pintan; si la captura falla, `espejoFallo` lo dice en la tarjeta. **Queda:** medir cuadros por segundo y procesador en Windows; ver si Windows dibuja el borde amarillo de la captura en la pantalla del operador (se pidió quitarlo; en Windows 10 puede salir); el volumen de la pestaña no sigue el volumen general de Manna.
  6. **Los mandos de Manna a mano en el navegador** (decisión 86): «Siguiente», «Anterior», Negro y lo que está al aire. **Hecha el 2026-12-06.** Los botones (lo que está al aire, pasar dentro de él, Volver, Negro, Solo fondo, volumen y capas) los puso la sesión «Manna - Proyección para la Iglesia» en la pestaña Navegador de la ventana nueva (`ui-ventana` y `ui-mandos`; «Siguiente» y «Anterior» no salen del elemento, decisión del dueño). Las teclas (decisión del dueño): **solo AvPág y RePág, sin modificadores, se las queda la app aunque el foco esté en una página** (el control remoto de presentaciones sigue pasando); Mayús+letra no se toca, porque escribe. Llegan a la ventana por el estado `navegador` (`tecla: { nombre, n }`); en Windows con `AcceleratorKeyPressed` de WebView2 y en Mac con un monitor local de AppKit (`objc2-app-kit` 0.3.2, la que ya traía Tauri). Escrito por Gemini 4 Neon · high. **Probado en el PC de Leidy** con clics y teclas de verdad: AvPág y RePág cuentan y la página no se mueve; sostenida cuenta una vez (la primera prueba mostró que las repeticiones se le pasaban a la página: arreglado); Mayús+AvPág y Mayús+B en un campo van a la página. En Mac solo se comprobó que compila y pasa clippy: probarlo con teclas de verdad habría tomado el foco de la pantalla del dueño. Para probar, hubo que cerrar 4 avisos del cortafuegos sin contestar que tapaban la pantalla (con permiso del dueño).
  7. **Bloqueo de anuncios** (decisión 89): se mide la memoria de YouTube y de una página con publicidad, con y sin bloqueo; se queda solo si la baja. **Hecha el 2026-12-06** (Opus, en el PC de Leidy). Sin paquetes nuevos: el bloqueo de rastreadores que trae WebView2 (`PreferredTrackingPreventionLevel` del perfil de las pestañas), en «equilibrado» (el que viene) y en «estricto», dos corridas de cada uno, con el perfil vaciado entre corridas y sin sonido. Memoria de los procesos de WebView2 de la app, 40 s después de abrir cada página: YouTube (un video), 808 y 884 MB en equilibrado y 911 y 870 en estricto, sin cambio (sus anuncios son de YouTube mismo); una página de noticias con publicidad (`eltiempo.com`), 1.287 y 1.198 MB con 19 a 21 procesos en equilibrado y **765 y 742 MB con 10 procesos en estricto** (unos 480 MB menos: cada anuncio iba en su propio proceso). **Se queda el estricto en Windows.** En Mac no se cambia (WKWebView no tiene ese ajuste y el equipo de la iglesia es Windows). **Queda:** comprobar en la parte 8 que el estricto no rompe el ingreso a WhatsApp Web ni a Google; si lo rompe, se baja a equilibrado. Para los anuncios de YouTube haría falta una lista de bloqueo (un paquete nuevo), que no se propone sin pedirlo.
  8. **Cierre en el PC de Leidy:** con tres pestañas, las metas de «Siguiente» y de video; las sesiones de WhatsApp y Google sobreviven a reiniciar el equipo; «Cerrar todas las sesiones» deja el perfil vacío (WhatsApp vuelve a pedir su código).
- **Ruta ODD:** grande · riesgo alto (contenido de internet y cuentas de personas en la ventana del culto) · ramas `e7-*` juntadas a `app` · `git revert` del merge de cada parte; el módulo se oculta con un ajuste y revertir ofrece borrar el perfil · empezar por la parte 0.
- **Reparto propuesto** (antes de cada encargo se pregunta el modelo): las partes 0 a 5, Rust y Tauri, a Gemini 4 Neon o Sonnet, con Opus revisando y probando; la 6 y el aspecto, con el diseño de la otra sesión; la 7 y la 8, Opus, porque son medidas en el PC de Leidy.

### E8 · El explorador de archivos y los dispositivos

- **Qué se hace:** las dos piezas de la sección 6, con la importación y las miniaturas hechas en el equipo.
- **Tamaño:** mediano.
- **Riesgo:** alto: da a la interfaz una puerta a los archivos del equipo.
- **Dónde:** rama `app`. Se puede adelantar en paralelo desde E5. En el Mac de desarrollo; en el PC de Leidy, lo de su lista.
- **Cómo se revierte:** `git revert`. Lo importado queda en Medios, como cualquier subida.
- **Hecho cuando:**
  - Conectar y quitar una memoria se ve en menos de 3 s, en los dos sistemas.
  - Desde un celular con el PIN del administrador, las órdenes y las rutas del explorador responden 403, y no recibe lugares ni dispositivos.
  - Desde otro navegador del mismo equipo, también responden 403.
  - La carpeta de datos de Manna y el perfil del navegador no aparecen.
  - Importar veinte fotos y un video de una memoria deja las fichas en Medios, y la memoria se puede quitar.
  - En Mac, cada permiso se pide con su frase.
- **Decidido por el dueño (2026-12-06):** la ventana principal de Manna rust tiene **tres pestañas principales: Control · Explorador · Navegador**. Cada una ocupa la ventana entera, nunca la pantalla partida: es la alternativa B de la observación de E1 (`prueba-e1/RESULTADOS.md`), ahora para las tres. Y se **rediseña la UI y la UX de todo el sistema de pestañas**, porque la tira de E1 no era fácil de usar. Los lugares son Escritorio, Documentos, Descargas, Imágenes y Videos, más las memorias.
- **Pedido del dueño (2026-12-06), que amplía las partes 1 y 2:** «el explorador no muestra nada: no me deja acceder a los lugares predeterminados, quiero agregar carpetas mías como favoritos, y no me aparece el SSD que tengo conectado». Por eso: (1) el tipo `"memoria"` pasa a **`"disco"`**: todo almacenamiento externo (memorias, SSD, discos por USB o Thunderbolt, tarjetas SD), no solo lo que `sysinfo` marca como extraíble, porque un SSD externo casi nunca lo está; (2) nuevo tipo **`"favorito"`**: carpetas que la persona marca para entrar rápido, con las órdenes `archivos.favorito { lugar, ruta }` y `archivos.quitarFavorito { lugar }` (quitar nunca borra nada del disco). Elegir una carpeta cualquiera con la ventana del sistema, `archivos.favoritoElegir` (**hecha el 2026-12-07**, ver abajo), usa el selector de `system.contentPick`; el guardado recibe esa ruta absoluta (`Archivos::agregar_favorito`).
- **Aprobada por el dueño el 2026-12-06** (decisión 94), con las decisiones de arriba.
- **Cómo se hace.** Cada parte en su rama `e8-<parte>`, juntada a `app`. Manna web no tiene explorador, así que aquí no hay contrato contra Manna web: las pruebas son solo de Manna rust (en `test/contrato`, marcadas para correr solo contra él, y en `cargo test`) y se escriben antes que el código de cada parte, viéndolas fallar. Se calcula en unas 1.300 líneas de Rust y unas 900 de interfaz. Se reutiliza lo que ya hay: `Ctx.ventana` (la ventana principal, con la clave del arranque), `tiempo_real::avisar` (un aviso a una sola conexión), `programas` (ffmpeg) y el camino de una subida de Medios.
  0. **La red de seguridad, antes del código.** Las pruebas de las reglas de la sección 6, contra Manna rust:
     - desde la red con el PIN del administrador, sin la clave del arranque y desde otro navegador del mismo equipo, toda orden y ruta del explorador da 403;
     - la carpeta de datos de Manna y el perfil del navegador no aparecen aunque estén dentro de un lugar;
     - un enlace que sale de un lugar no se sigue;
     - importar copia y deja el original intacto;
     - una carpeta grande se lista por páginas.
     Los lugares de las pruebas son carpetas temporales (`MANNA_LUGARES`, solo de pruebas). La memoria es de mentira: en Mac, una imagen de disco montada con `hdiutil`; en Windows, un disco virtual en el Windows de GitHub. Si `sysinfo` no las toma por extraíbles, la parte 0 lo dice y se busca otra forma antes de seguir.
     **Hecha el 2026-12-06** (escrita por Gemini 4 Neon · medium): `test/contrato/c1-archivos.test.js`, 8 pruebas, que no corren contra Manna web y quedan «pendiente en Manna rust: E8, parte N» hasta su parte. Sin esa marca, las 8 fallan contra el Manna rust de hoy (404). **La API que fijan:**
     - `GET /api/archivos/lugares` → `{ lugares: [{ id, nombre, tipo: "carpeta" | "memoria" }] }`, sin rutas del equipo. *(Cambió en la parte 1 por un pedido del dueño: `"memoria"` pasó a `"disco"` y se sumó `"favorito"`, con `disponible`; ver abajo.)*
     - `GET /api/archivos?lugar=&ruta=&desde=&max=&tipo=` → `{ entradas: [{ nombre, carpeta, tipo, tamano, nube }], total, siguiente }`: `ruta` relativa al lugar, carpetas primero, `max` 100 por defecto y 500 de tope.
     - La orden `archivos.importar { lugar, rutas, destino: "medios" | "biblias" | "letras" }` → `{ tarea }`, y copia en segundo plano.
     - *(Parte de V8b)* `GET /api/archivos/miniatura?lugar=&ruta=&ancho=` y la orden `archivos.favoritoElegir` (sin datos): abre la ventana del sistema para elegir una carpeta (el mismo selector de `system.contentPick`, con otro mensaje) y la guarda como favorita con las mismas validaciones que `archivos.favorito`; devuelve `{ id, nombre, tipo: "favorito", disponible: true }`, o `null` si se cierra sin elegir. Solo la ventana principal (403 si no); con `MANNA_CARPETA_PRUEBA` (solo pruebas) «elige» esa ruta sin abrir ventana. Solo hay una ventana de elegir a la vez, en `archivos.favoritoElegir` y `system.contentPick` (409 «Ya hay una ventana abierta para elegir la carpeta.»; `MANNA_CARPETA_PRUEBA_DEMORA`, solo pruebas, la hace tardar). Aunque la persona la elija, se rechazan la raíz del sistema (400), la carpeta personal entera (400), lo oculto (la carpeta o cualquiera de sus ancestros desde el tercer nivel: `~/Library/…`, `AppData\\…`), la carpeta de datos y el perfil del navegador (404), lo que no es una carpeta (404) y una ruta que no es absoluta (400).
     - Al conectar o quitar una memoria, la ventana principal recibe un `signal` con `{ archivos: "memorias" }`, y `/api/state` no lleva nada del explorador.
     - Lo que no viene de la ventana principal da 403 «El explorador solo funciona en la ventana principal de Manna.»; una ruta no válida, 400 «Esa ruta no es válida.»; un lugar o una carpeta que no existe, 404.
     - La pantalla nunca manda rutas del equipo: solo un lugar y una ruta dentro de él.
  1. **Lugares, discos y favoritos (servidor).** `sysinfo` 0.40.5, con una consulta cada 2 s comparada con la anterior (sección 6: empezar simple). El espacio `archivos` (lugares y memorias) solo llega a las conexiones de la ventana principal: `tiempo_real` apunta qué conexión es la ventana y le avisa solo a ella al conectar o quitar una memoria. De paso, `GET /api/system/disk` da `free` y `size` (el atajo que dejó la parte 2 de E5). Se mide: conectar y quitar se ve en menos de 3 s. **Hecha el 2026-12-07** (`rust/servidor/src/modulos/archivos.rs`, escrita por Sonnet 5.5). **API final:** `GET /api/archivos/lugares` → `{ lugares: [{ id, nombre, tipo: "carpeta" | "disco" | "favorito", disponible? }] }` (`disponible` solo en los favoritos), sin rutas del equipo; los id son `lugar-N` (la posición en Escritorio, Documentos, Descargas, Imágenes y Videos, o en `MANNA_LUGARES`, que solo es de pruebas), `disco-<8 hex>` (un resumen del punto de montaje: el nombre del volumen puede llevar `+`, `&` o `%`) y `favorito-<8 hex>`. **Cómo se detectan los discos:** con `sysinfo`, sin mirar si es extraíble. En Mac, los volúmenes directos de `/Volumes` (no lista los de red, ni `Recovery` y demás internos, que son `nobrowse`), con el nombre en NFC; en Windows, las unidades con algo dentro, con el nombre «Memoria (E:)» o «Disco (D:)» si no tienen etiqueta. En los dos se descartan los de red por su sistema de archivos, los que llevan la marca de oculto de macOS y los que por dentro son la raíz del disco del sistema (una unidad hecha con `subst`). Cada 2 s se comparan; al cambiar, solo la ventana principal recibe `signal { archivos: "memorias" }` (`TiempoReal::avisar_ventana`, que se apoya en la marca `ventana` de cada conexión). **Favoritos:** se guardan en `archivos.json` de la carpeta de datos con su ruta absoluta, que nunca sale hacia la pantalla; se vuelven a validar en cada uso (la carpeta puede haber desaparecido o ser ahora un enlace), y si falla, el favorito sigue en la lista con `disponible: false` y sin abrirse. Un favorito solo vale mientras su ruta siga siendo la canónica: si la carpeta se cambia por un enlace (o un enlace queda en su camino), pasa a `disponible: false` y no se abre. Se rechaza la raíz del disco del sistema (`/`, el volumen de datos de Mac y la unidad del sistema de Windows), la carpeta personal entera, lo oculto y todo lo que está dentro de la carpeta de datos o del perfil del navegador; con tope de 50 favoritos (409). Una carpeta se lee hasta 20 000 entradas y, si hay más, la respuesta lleva `truncado: true`. Solo se resuelve el lugar pedido, no todos los discos y favoritos. `GET /api/system/disk` da `free` y `size` del disco donde están los datos (`archivos::espacio`). `archivos.importar` solo tenía la puerta (403 fuera de la ventana; dentro, 501) hasta la parte 4, ya hecha. **Comprobado:** 10 pruebas de Rust del módulo, `cargo test`, clippy en Mac y en Windows (cargo-xwin) y `cargo deny`; en el contrato, 5 pruebas nuevas y las de las partes 1 y 2 sin su marca de pendiente (disco de mentira montado con `hdiutil` en ExFAT, que aparece y desaparece en menos de 3 s, con el aviso solo para la ventana y sin él para otra conexión; favoritos desde un lugar y desde un disco que se quita; reinicio; raíz del sistema y datos rechazados; 403 desde la red con PIN, sin la clave, con un `Host` ajeno y sin sesión; `free` y `size`).
  2. **Recorrer carpetas.** `GET /api/archivos?ruta=&desde=&max=`, por páginas y con filtro por tipo (imágenes, videos, audios, Biblias, letras).
     - La ruta se resuelve y se comprueba que siga dentro de un lugar listado, sin seguir enlaces que salgan de él.
     - La carpeta de datos y el perfil del navegador se esconden.
     - En Windows, lo que solo está en OneDrive (atributo `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, leído con `MetadataExt`, sin paquete) se marca «en la nube» y no se abre.
     - **Hecha el 2026-12-07** (mismo archivo). `GET /api/archivos?lugar=&ruta=&desde=&max=&tipo=` como lo fija la parte 0: páginas de 100 con tope de 500, carpetas primero y luego por nombre sin distinguir mayúsculas; `tipo` filtra solo archivos (`imagen`, `video`, `audio`, `biblia` por `.xmm`, `letra` por `.md` y `.markdown`, `otro`; un `.txt` es `otro` porque así lo fija la prueba de la parte 0, y la importación de letras de la parte 4 lo tendrá en cuenta). La ruta se parte en nombres (sin `..`, raíces, `\`, caracteres de control ni `:` en Windows), se resuelve con `canonicalize` y debe seguir dentro del lugar; los enlaces que salen no aparecen ni se abren, y ningún paso puede ser oculto (nombre con punto, atributos Oculto o Sistema en Windows, `UF_HIDDEN` en Mac). Nunca aparecen la carpeta de datos ni el perfil del navegador; este último vive en las carpetas de las vistas web del sistema (`%LOCALAPPDATA%\es.manna-iglesia.manna`, o `AppData\Local` de la carpeta personal si falta, y `~/Library/{WebKit,HTTPStorages,Caches,Application Support}/es.manna-iglesia.manna`: **las rutas son las que corresponden al identificador de `tauri.conf.json`, sin comprobarlas en una app instalada**) y esas carpetas, además, las esconde el sistema. Lo oculto se mira en cada nivel de la ruta real (también la de un enlace interno), con el nombre y con las marcas del sistema. En Windows, `nube: true` sale del atributo de OneDrive, sin abrir el archivo. Errores con los textos de la parte 0: 403, 400 y 404; un tipo que no existe, 400 «Ese tipo de archivo no es válido.». **Revisión de seguridad (2026-12-07, Neon · high):** corregidos un favorito cambiado por un enlace, lo oculto que entraba por enlaces internos, los topes, los id de disco, los discos de red, el perfil del navegador en Mac y la carpeta personal entera. **Sin comprobar** (no hay Windows aquí): las unidades, los atributos, las uniones (se tratan como enlaces las carpetas con punto de reanálisis, y los archivos de OneDrive no, porque también lo llevan) y `nube` solo se compilan y se prueban sus funciones puras; compila y pasa clippy con `cargo xwin`.
  3. **Miniaturas hechas en el equipo.** Con ffmpeg (ya está en el catálogo), por la cola de baja prioridad que cede el paso a lo que suena (parte 5 de E5), con caché en `data/tmp` y tope de tamaño. Solo de lugares listados; de lo que está en OneDrive en la nube, el icono. Las del sistema (Shell en Windows, Quick Look en Mac) entran solo si la medición lo pide.
     **Hecha el 2026-12-07** (`rust/servidor/src/modulos/archivos/miniatura.rs`, escrita por Sonnet 5.5). **API final:** `GET /api/archivos/miniatura?lugar=&ruta=&ancho=` → un JPEG (`image/jpeg`, `Cache-Control: private, no-cache`); `ancho` 320 por defecto, 16 de mínimo y 640 de tope (un valor que no es número usa el de siempre), y nunca agranda. **Reglas:** las mismas que listar (`resolver_entrada`: solo la ventana principal con su clave y el `Host` de Manna; dentro de un lugar; sin enlaces que salgan ni lo oculto), y además: tiene que ser un archivo de verdad (una tubería se rechaza: leerla dejaría a Manna esperando), imagen o video **por su extensión y por su contenido** (cabecera de 1 MB: una lista de reproducción que dice ser `.mp4` da 415 sin llegar a ffmpeg), una imagen de más de 100 millones de puntos da 413, y de un archivo solo en OneDrive no se hace nada (409, sin abrirlo: se ve su icono). **ffmpeg:** ruta absoluta ya resuelta, `-protocol_whitelist file`, `-nostdin`, `lanzar_baja_prioridad`, un cuadro hacia el segundo 1 (si el video dura menos, el primero), 15 s como mucho (pasados, se cierra con sus hijos: 504) y no más de dos a la vez (un `Semaphore`: las demás esperan su turno). Cede el paso a lo que suena: con algo al aire espera hasta 15 s y, si sigue, 503. Sin ffmpeg, 503 «Hace falta ffmpeg…» y la pantalla muestra el icono. **Caché** en `<datos>/tmp/miniaturas/` (la carpeta temporal que se vacía al abrir y al cerrar), por ruta, tamaño, fecha y ancho, con tope de 200 MB: al pasarlo se borran las más viejas. **Atajos:** lo que suena se mira antes de empezar la miniatura, no a mitad (dura segundos y va a prioridad baja); y los errores de ffmpeg dan 422 sin su texto. **Sin comprobar:** Windows (ruta sin el prefijo `\\?\`, la prioridad y la nube: solo compila y pasa clippy con `cargo xwin`).
     **Revisión de seguridad de V8b (2026-12-07, Neon · high), corregido:** (1) ffmpeg ya no adivina el formato por el nombre: un `foto%02d.png` junto a un enlace `foto00.png` se leía como una secuencia y abría el enlace (comprobado con ffmpeg 9.1); ahora se impone el demuxer según el contenido (`png_pipe`, `jpeg_pipe`, `webp_pipe`, `gif`, `mov`, `matroska`…), una imagen entra por la entrada estándar desde el archivo ya abierto, y se añaden `-an -sn -dn -threads 2`; (3) el turno de «dos a la vez» viaja con el trabajo (si el navegador cancela, ffmpeg sigue contando), ffmpeg sin salida, y los ffmpeg vivos se cierran al apagar Manna; (4) `.parcial` cerrado antes de renombrar y borrado con cualquier error; en la caché, el renombrado se repite en Windows. **Atajos que quedan:** el video va por su ruta (un MP4 con el índice al final no se lee por una tubería), comprobada otra vez justo antes de lanzar; no hay tope de puntos para videos (haría falta ffprobe); dos peticiones iguales comparten la caché, no una sola generación.
  4. **Importar.** `archivos.importar { rutas, destino }` copia como tarea con avance:
     - imágenes, videos y audios a Medios, por el mismo camino de una subida (se reconocen por su contenido, con el mismo tope de tamaño, y se convierten como cualquier video);
     - Biblias y letras del himnario, a su carpeta de `Contenido`, que se vuelve a leer sola.
     Para eso, lo que hoy guarda una subida en Medios pasa a una función que también acepta un archivo del equipo, sin cambiar lo que responde una subida. Al terminar, la memoria se puede quitar. Diapositivas entra cuando exista E6.
     **Hecha el 2026-12-07** (`rust/servidor/src/modulos/archivos/importar.rs`, escrita por Sonnet 5.5). **API final:** `archivos.importar { lugar, rutas, destino: "medios" | "biblias" | "letras" }` → `{ tarea }` (la id de la tarea en `jobs`, con título «Importando N archivos a Medios», avance «3 de 21» y, si algo falla, su error). `rutas` son rutas relativas al lugar, de archivos (hasta 200). **Antes de copiar nada**, toda la orden se resuelve con las reglas de listar: una sola ruta mala la echa atrás (400 sin elegir, destino malo o demasiados; 404 si un archivo no está, es oculto, sale del lugar por un enlace, es una carpeta o una tubería); las repetidas se copian una vez. **La copia** va en segundo plano, de a un archivo, y el original nunca se toca. *Medios:* lo que hace una subida, por `medios::importar` (por su contenido, con los mismos topes, y se convierte como cualquier video); su cabecera pasó de 64 KB a 1 MB, como en una subida, porque las fotos de cámara llevan metadatos grandes antes de sus medidas y se rechazaban. *Biblias* (`.xmm` y `.xml`, hasta 64 MB) y *letras* (`.md`, `.markdown` y `.txt`, hasta 4 MB): a `Biblias/` y `Himnario/letras/`, que se vuelven a leer solas en unos 2 s; el contenido se comprueba (una Biblia se lee con `leer_biblia`; una letra es texto UTF-8 con himnos con su número y título) y se copia exactamente lo comprobado. **Nunca se sobrescribe:** se escribe aparte (`.parcial`) y se coloca con un enlace duro, que falla si el nombre existe; si ya existe, « (2)», « (3)»… **Un archivo que falla no detiene a los demás:** la tarea termina con error y dice cuántos no entraron y por qué, y los que sí entraron se quedan. **Los nombres no salen en la tarea**, que ve toda la red (son archivos de la persona): la ventana principal recibe aparte `signal { archivos: "importacion", tarea, fallidos: [{ nombre, motivo }] }` (la pantalla puede usarlo para marcar cuáles; es nuevo y solo suma). Lo que no es del tipo del destino se rechaza con su motivo. **Presentaciones** (PDF, PowerPoint y Keynote): no entran por aquí, y la tarea lo dice («se añaden desde Diapositivas»): el camino de PowerPoint y Keynote de Rust está atado al cuerpo de una petición y a DeckCraft, y el PDF lo cortan en páginas el navegador. **Un archivo solo en OneDrive** se importa (leerlo lo descarga): es lo que decide la sección 6, a diferencia de la miniatura. Al terminar no queda ningún archivo abierto (comprobado con `lsof`). **Revisión de seguridad de V8b, corregido:** (2) cada archivo se abre una sola vez con `medios::abrir_validado` (un archivo normal, y no un enlace puesto en su lugar: se compara el abierto con lo que hay en la ruta, sin `O_NOFOLLOW` porque no hay `libc`; sigue abierta la carpeta de en medio) y todo se lee o copia de ese descriptor con tope (`leer_hasta` y `copiar_acotado`, 413 si el archivo creció); (4) el `.parcial` se borra con cualquier error; (6) el nombre de destino se limpia (`nombre_seguro`: `\ / : * ? " < > |`, controles, caracteres que cambian la dirección del texto, `CON`, `PRN`, `AUX`, `NUL`, `COM1-9`, `LPT1-9`, puntos y espacios al final).
  5. **Las tres pestañas principales, rediseñadas** (decisión del dueño, arriba).
     - Primero el diseño: se pregunta con qué skill se trabaja (`diseno-web`) y se sigue su flujo, con bocetos para que el dueño elija antes de escribir código.
     - La barra la dibuja `web/`, y cada pestaña ocupa la ventana entera: Control es el control de siempre; Explorador, la parte 6; Navegador, las vistas hijas de E7 (sección 5), con sus propias pestañas de sitios dentro.
     - Pasar de una a otra no recarga el control ni toca lo que está al aire.
     - La de Navegador se diseña desde ya, pero aparece cuando llegue E7.
  6. **La pantalla del Explorador**, dentro de su pestaña: los lugares y las memorias a un lado, la carpeta con miniaturas, elegir varios e importar. El aviso «Se conectó una memoria» se ve desde cualquier pestaña y lleva al Explorador. Con el mismo diseño de la parte 5.
  7. **Permisos de macOS.** Las cinco frases de `Info.plist` (sección 6), y comprobar con el dueño que cada aviso sale con la suya.
     **Hecha el 2026-12-07** (`rust/app/Info.plist`, escrita por Sonnet 5.5): Tauri 2 une el `Info.plist` que está junto a `tauri.conf.json` al del paquete y, al compilar en desarrollo, lo incrusta en el ejecutable. Las cinco frases, en español y cada una con su para qué (ver y traer a Medios fotos, videos, Biblias o letras): `NSDesktopFolderUsageDescription`, `NSDocumentsFolderUsageDescription`, `NSDownloadsFolderUsageDescription`, `NSRemovableVolumesUsageDescription` y `NSNetworkVolumesUsageDescription`. **Comprobado:** una prueba (`rust/app/tests/seguridad.rs`) falla sin el archivo o sin una frase; `cargo build -p manna-app` deja las cinco en la sección `__TEXT,__info_plist` del ejecutable (`strings`). **Sin comprobar:** el `.app` del paquete (con `bundle.active: false` aún no se arma, es de E10) ni que cada aviso salga con su frase en un Mac: eso lo comprueba el dueño al instalar.
  8. **Cierre.** En el PC de Leidy y en el Mac, con una memoria de verdad: conectar y quitar en menos de 3 s; importar veinte fotos y un video; quitar la memoria; un archivo que solo está en OneDrive; desde un celular y desde otro navegador, 403; y pasar entre las tres pestañas en pleno culto sin cortar lo que está al aire.
- **Diseño de la API** (criterios de `desarrollo-backend`): C-003 (una carpeta con miles de archivos va por páginas, `desde` y `max`), C-004 (el tipo como filtro en la consulta) y C-008 (la clave del arranque se comprueba en cada llamada, también en las lecturas).
- **Ruta ODD:** mediano · riesgo alto (una puerta de la interfaz a los archivos del equipo) · ramas `e8-*` juntadas a `app` · `git revert` del merge de cada parte; lo ya importado queda en Medios como cualquier subida · empezar por la parte 0. Revisión independiente en las partes 1, 2 y 4, por ser de riesgo alto. El diseño de la parte 5 puede ir a la vez que las partes 1 a 4, porque no se tocan.
- **Reparto propuesto** (antes de cada encargo se pregunta el modelo, como pide el enrutador):

  | Parte | Quién | Por qué |
  | --- | --- | --- |
  | 0 | Gemini 4 Neon · medium escribe; Opus corre y revisa | Las reglas ya están escritas en la sección 6 |
  | 1, 2 y 4 | Neon · high; revisión independiente de Opus | Seguridad: rutas, enlaces, permisos y archivos de otras personas |
  | 3 | Neon · high | Procesos externos y caché con tope |
  | 5 y 6 | Opus diseña con `diseno-web` y escribe la interfaz | El código de lo que se ve lo escribe Claude; sin tope de rondas (regla del dueño para el diseño) |
  | 7 y 8 | Opus | Permisos de macOS y equipos de verdad |

- **Hecho cuando** (además de lo de arriba): se pasa de Control a Explorador y de vuelta sin que el control se recargue ni cambie lo que está al aire.
- **Necesita del dueño:** elegir el diseño de las pestañas entre los bocetos; una memoria USB para el cierre en el Mac y en el PC de Leidy; y, en el Mac, aceptar los avisos de permisos cuando salgan.
- **Siguiente paso:** E9.

### E9 · Las fases 54 a 57, dentro de Manna rust

- **Qué se hace:** distribución y diseño por función, movimiento, accesibilidad y textos, y simplificar y poner los documentos al día (`docs/PLAN.md:178-181`), sobre las mismas pantallas de `web/`. La 58, el cierre en equipos de verdad, va después del instalador: abre E11.
- **Tamaño:** grande. Cada una conserva su tamaño del plan general.
- **Riesgo:** medio. Cambia lo que se ve, no los datos.
- **Dónde:** rama `app`. Lo que no dependa de un módulo pendiente puede empezar desde E3. En el Mac de desarrollo.
- **Cómo se revierte:** `git revert` por pantalla.
- **Hecho cuando:** en el plan general esas fases solo tienen título (`docs/PLAN.md:1235-1238`), así que cada una escribe su lista cerrada de cambios antes de empezar, y el dueño la aprueba. Se cierra cuando esa lista queda en cero y la auditoría de pantallas y la prueba en Chrome pasan contra Manna rust.
- **Siguiente paso:** E10.

### E10 · Instalador y versiones aprobadas, sin firma del sistema

- **Qué se hace:**
  - El instalador de Windows y el de Mac, para el usuario y sin permiso de administrador, con otro nombre de carpeta que el de Manna web: el de Tauri usa por defecto `%LOCALAPPDATA%\<nombre>`, y `%LOCALAPPDATA%\Manna` es donde hoy pueden estar el programa y los datos de Manna web (`instalacion/windows/instalar.ps1:27`).
  - La regla del cortafuegos, con una sola orden elevada al instalar (Q2).
  - El actualizador con su firma propia, la lista de versiones aprobadas y la vuelta atrás sin internet (sección 12).
  - Una primera versión pública, sin firma del sistema (decisión 85), que no se marca como la última.
  - La página de descargas, con los avisos de Windows y de Mac explicados paso a paso.
- **Tamaño:** mediano.
- **Riesgo:** alto: la clave del actualizador y un repositorio público. Una versión publicada no se recoge con borrarla (`docs/odd.md:7`).
- **Dónde:** el flujo de GitHub. La primera versión solo la recibe el PC de Leidy, porque la lista no nombra a nadie más. El instalador se mira además en una máquina virtual y en el Mac.
- **Cómo se revierte:** se quita la versión de la lista y nadie más la recibe. Un equipo vuelve a la anterior con un botón. Si se pierde la clave del actualizador, los equipos instalados no aceptan más actualizaciones: se guarda también fuera de GitHub.
- **Hecho cuando:**
  - Un equipo cuyo canal no tiene versión en la lista no recibe nada. Se ve.
  - El PC de Leidy pasa a la versión que el dueño aprobó para él y vuelve a la anterior con un botón, sin internet.
  - **A probar** (hallado con Manna web en el PC de Leidy, 2026-12-06): abierto **como administrador**, Chrome se relanzaba sin permisos, Manna creía que habían cerrado la ventana y la proyección quedaba visible sin control. Con Manna rust se prueba abrirlo así (WebView2 y la ventana elevados). Y las capturas de una pantalla se toman con la escala de cada pantalla (`SetProcessDpiAwarenessContext(-4)`): sin ella, la segunda sale recortada cuando las escalas difieren (allí, 125 % y 150 %).
  - Con algo al aire, «Actualizar» no cierra el programa. Se ve fallar quitando la guarda.
  - Un paquete con la firma dañada se rechaza. Se ve fallar.
  - En el PC de Leidy, tras instalar, un celular entra por la wifi sin que nadie toque el cortafuegos.
  - En Mac, la `.dmg` instala, abre con su guía y se actualiza a una versión aprobada.
  - La página de descargas muestra cada aviso con su imagen y la huella de cada archivo.
  - Las portadas de la nube siguen entregando Manna web 1.73.2.
- **Siguiente paso:** E11.

### E11 · Cierre en equipos de verdad, piloto y paso de las iglesias

- **Qué se hace:**
  1. La fase 58 del plan general: todo una vez, con el instalador de verdad, en el PC de Leidy y, cuando el dueño lo decida, en la iglesia.
  2. Lo de las iglesias emparejadas (sección 11).
  3. Pasar, en orden, el PC de Leidy, `central` y `nv`. Manna rust abre los datos donde están, tras el respaldo. El icono de Manna web se queda instalado, con su nombre nuevo, como vuelta atrás. Al pasar, esa iglesia deja de sincronizar con su nube y de preparar desde casa, hasta que eso se retome (sección 16).
- **Tamaño:** mediano.
- **Riesgo:** alto: los datos de cada iglesia y su culto (`docs/odd.md:6` y `:9`).
- **Dónde:** cada equipo, con el dueño. Nunca antes de un culto.
- **Cómo se revierte:** se cierra Manna rust y se abre el icono de Manna web, que abre los mismos datos. Queda el respaldo.
- **Hecho cuando**, en cada equipo:
  - Están sus usuarios, sus órdenes, sus medios, sus presentaciones y su himnario completo.
  - Un celular entra por la wifi y maneja un culto entero.
  - Con algo al aire, abrir el icono de Manna web no apaga Manna rust.
  - Pasaron dos cultos sin volver a Manna web.
- **Siguiente paso:** lo de la sección 16, cuando el dueño lo decida.

## 14. Decisiones que le quedan al dueño

Los números no son seguidos: P5 a P9, P11, P12, Q1 y Q3 ya se decidieron y están en la sección 0. **P1 y P2, la firma en Mac y en Windows, quedan decididas por ahora** (decisión 85): sin firmar.

| # | Decisión | Opciones | Recomiendo | Cuándo |
| --- | --- | --- | --- | --- |
| P3 | El motor del navegador en Mac | **Decidida (decisión 88): el del sistema, WebKit**, tras la tabla de E1 | — | Decidida |
| P4 | Si Google bloquea el ingreso dentro de Manna rust | **No hizo falta (E1):** Google dejó entrar en Mac y en Windows, y la sesión sigue al reabrir. Si un día lo bloquea: Chrome o Edge aparte con perfil de Manna, o Google fuera | El Chrome aparte, si llega a hacer falta | Cerrada |
| P10 | Las metas | **Decidida (decisión 90):** aprobadas con dos condiciones, dormir las pestañas que no están delante y medir otra vez el arranque con Manna rust (sección 9) | — | Decidida |
| Q2 | La regla del cortafuegos | Crearla con una sola orden elevada al instalar, con el aviso de permiso de Windows una vez; o depender del aviso del cortafuegos, como Manna web | Crearla al instalar | Antes de E10 |
| Q4 | `nv`, que está en la 1.71.1 | Subirla a la 1.73.2 antes de su paso a Manna rust; o sumar al contrato datos de la 1.71.1 | Subirla a la 1.73.2 | Antes de E11 |
| Q5 | Las iglesias emparejadas, mientras no hay nube | **Los usuarios, decididos (decisión 91):** se cambian en el equipo, y al retomar la nube habrá que juntar las dos listas. Falta: avisar de la pausa de «Preparar desde casa», y dónde y cada cuánto se copia la carpeta de datos | Avisar antes de pasar, y una copia semanal a una memoria | Antes de E11 |
| Q6 | «Compartir una pestaña» | **Decidida (decisión 86):** se comparten las pestañas del propio navegador, por dentro. En Mac funciona con ScreenCaptureKit (58 cuadros/s, sin pedir permiso); en Windows se construye en E7 | — | Decidida |
| Q7 | Convertir también con la copia de DeckCraft | **Decidida (decisión 93): usar la copia para todo** | — | Decidida |
| Q8 | El sonido de los videos dentro de una presentación (S58) | Dárselo a la copia de DeckCraft: es trabajo nuevo en su motor, sin tamaño medido, y puede alargar E6. O dejar el aviso de subir el video aparte a Medios | El aviso en E6, y el sonido después, como mejora aparte | Antes de E6 |
| Q9 | Cómo se instala una versión aprobada | Con el botón «Actualizar», tras el aviso; o sola al abrirse, con las cuatro guardas de Manna web | Con el botón: una versión no se instala cinco minutos antes de un culto | Antes de E10 |
| Q10 | Las sesiones del navegador | Se quedan hasta que alguien las cierre, con el aviso siempre a la vista; o se cierran solas al cambiar de día | Que se queden, con el aviso: T8 pide que se guarden | **Decidida el 2026-12-06 (decisión 98): se quedan, con el aviso** |
| Q11 | El flujo diario de avisos de seguridad | **Decidida (decisión 91): en `main`**, un archivo en `.github/` que no toca el programa. Antes, `app` necesita su `deny.toml` y `cargo deny check` en el contrato, que aún no tiene (E4) | — | Decidida |

### Lo que tiene que entregar el dueño

1. **Las presentaciones reales de las mediciones, al llegar a E2** (decisión 84). Hay que recordárselo al empezar esa fase.
2. **El PC de Leidy,** cuando toque su lista: ya hay permiso.
3. **Para E1:** una cuenta de Google y un número de WhatsApp de prueba.
4. **Para el contrato C2:** una copia de los datos de `pruebas`, que se usa solo en el equipo de desarrollo y nunca va al repositorio.
5. **Para la firma:** nada por ahora (decisión 85).

## 15. Lo que no conviene hacer

- **Desarrollar Manna rust en `main`,** o marcar una versión suya como la última de GitHub (sección 2).
- **Quitar Manna web de una iglesia antes de E11,** o probar allí sin que el dueño lo decida.
- **Escribir un módulo sin su vara de medir.** Sin el contrato de ese módulo no hay cómo saber si Manna rust hace lo mismo que Manna web.
- **Recortar para todos lo que solo le cuesta al equipo mínimo.**
- **Guardar órdenes para mandarlas al volver la red.** Un «Siguiente» tardío es peor que uno perdido.
- **Mover o convertir los datos,** o escribir en un archivo que Manna web conoce algo que ella no entienda.
- **Pedir presentaciones nuevas,** prometer fidelidad o bloquear una presentación porque falla el banco.
- **Atar el cierre de E6 al sonido dentro de DeckCraft.** Es trabajo en un motor ajeno y joven, que mantiene una sola persona junto con todo lo demás.
- **Meter PowerPoint por otro lado,** por ejemplo para sacar las letras que faltan.
- **Pagar por algo:** ejecutores grandes de GitHub, un certificado comercial o un servicio de firma.
- **Disfrazar el navegador para saltarse a Google.**
- **Darles órdenes nativas a las vistas del navegador,** o compartir su perfil con la interfaz.
- **Abrir el explorador de archivos a la red,** o mostrar en él la carpeta de datos.
- **Reescribir `web/` o meterle un framework.** La decisión es reutilizarla, y los celulares la cargan por la red.
- **Usar CEF en Windows.** WebView2 ya es Chromium.
- **Bloquear el equipo en modo quiosco.**
- **Guardar la clave del actualizador en el repositorio,** o tenerla solo en GitHub.

## 16. Después: lo que sale de este plan y lo que queda preparado

No son fases de este plan. Se retoman cuando el dueño lo decida.

- **Sincronizar con la nube** y **preparar desde casa.**
- **La conexión por internet** con el túnel de Cloudflare.
- **R2** (el himnario y las biblias de la nube) y **las copias en Drive.**
- **El superadministrador.**
- **La app nativa de los celulares.**
- **La escucha en vivo** (decisión 92): Manna rust escucha el sermón y proyecta las citas bíblicas que dice el predicador, con un modelo local de voz a texto (Parakeet TDT 0.6B v3). Entra como módulo nuevo, sin tocar los que haya. Plan en `docs/escucha-en-vivo.md`.
- **La firma del sistema,** en Windows y en Mac (decisión 85).
- **Congelar la nube** y subir `central` y `nv` a la 1.73.2. Solo queda lo que pida Q4.

### La firma, cuando se retome

**Por qué se aplazó** (decisión 85): SignPath pide pruebas de que el proyecto es ampliamente usado, y hoy tiene 3 iglesias, 227 descargas y dos meses de publicado. El borrador de la solicitud está en `docs/solicitud-signpath.md`, para cuando Manna rust tenga su primera versión pública.

**Windows: SignPath Foundation.** Firma gratis proyectos de código abierto. Según sus condiciones (página sin fecha, leída el 2026-12-03), pide:

- Licencia de código abierto aprobada por la OSI, sin doble licencia comercial. Manna cumple: AGPL-3.0.
- Nada propietario dentro del paquete, salvo bibliotecas del sistema.
- Proyecto mantenido, ya publicado en la forma que se va a firmar y documentado en su página de descargas.
- Para programas ejecutables, «cierta reputación comprobable». No dice cuánta.
- Autenticación en dos pasos de todo el equipo. En GitHub ya está activa.
- Roles declarados: autores, revisores y aprobadores, y cada versión aprobada a mano. Sin comprobar: si aceptan que una sola persona tenga los tres.
- El programa se compila desde el código de forma comprobable.
- Una página «Code signing policy» en el sitio del proyecto.
- El editor que muestra Windows es SignPath Foundation, no Manna ni su dueño.
- No publica cuánto tarda.

**Mac: la exención de Apple.** Leída el 2026-12-03:

- Pide una entidad legal sin ánimo de lucro, reconocida por la autoridad de su región. Una persona no puede pedirla.
- Inscribir una organización pide un número D-U-N-S, que quien la inscribe tenga autoridad legal para obligarla, y un correo y un sitio de su dominio.
- **No se pudo confirmar que aplique en Colombia.** Las dos páginas de Apple no traen lista de países. Una lista de terceros de 2023 tiene 13, y Colombia no está.
- **La cuenta y el nombre del firmante serían de la iglesia,** y Manna es un proyecto del dueño. Firmar no es ser el dueño del código, y la licencia AGPL deja que cualquiera lo distribuya; pero una sola iglesia aparecería como firmante de un programa que usan varias, respondería por él ante Apple y podría retirar la firma.
- **La otra salida de pago:** el dueño como persona, por 99 USD al año, con su nombre legal como firmante. Es un costo nuevo, excepción a T3.

### Lo que se deja preparado, para que volver no cueste rehacer Manna rust

1. **Los identificadores no cambian:** el de cada instalación (`ajustes.json`), los de usuarios, órdenes, elementos, textos y medios, los nombres de las órdenes y de los tipos de contenido, y la forma del `data` de cada tipo.
2. **Las marcas de tiempo se siguen escribiendo:** la hora del último cambio de cada ficha y lo borrado con su hora, en órdenes, textos y favoritos (`.claude/rules/arquitectura.md:110`). Sin nube nadie las lee, pero con ellas juntar después es posible.
3. **El sello del PIN es el de Manna web** (`server/core/users.js:11` y `:14`).
4. **Los archivos de la nube en los datos no se tocan:** la clave del equipo, la del túnel y la lista del contenido.
5. **Salir a internet pasa por una sola puerta,** con su lista de destinos. Volver a la nube es añadir un destino, con la aprobación del dueño.
6. **Las órdenes y las rutas que no entran quedan en el inventario,** marcadas «después». Esa lista es la tarea pendiente.
7. **La lista de usuarios se escribe con el mismo orden de campos** que hoy, y el contrato C2 lo comprueba con su huella: es la única que depende de ese orden.

### Lo que habrá que respetar al volver a la nube

Mientras la nube siga en su versión de hoy, hablar con ella exige esto. No se construye ahora:

1. **El idioma de la sincronización.** `PROTOCOL = 1` (`server/modules/cloud/index.js:38`). Con otro número, la nube responde 409 (`:218`).
2. **Dos huellas distintas.**
   - La de la lista de usuarios y la de la biblioteca salen del texto tal como lo escribe Node, con sus campos en ese orden (`server/modules/cloud/index.js:67`, `:591` y `:666`). Rust tendría que escribir el mismo texto, byte por byte: por eso C2 la vigila desde ya.
   - La de órdenes, textos y favoritos ordena antes las claves (`server/core/sync.js:55-64`, usada en `server/modules/cloud/index.js:251`). Ahí el orden no importa, pero sí cómo se escribe cada valor.
3. **Cómo se juntan dos versiones de lo mismo** (`mergeSets`, `server/core/sync.js:16`).
4. **Los 13 pares de ruta y método** que el equipo le pide a su nube, con sus cabeceras (`server/modules/cloud/index.js:386` y `:539`).
5. **El nombre de los instaladores** que baja la portada, y el código de emparejar en ese nombre (`server/modules/cloud/index.js:34`, `:121-122` y `:140`).
6. **Las funciones y los tipos que la nube conoce.** Un tipo nuevo sí puede viajar: la nube no quita del orden lo que no conoce (`server/modules/order/index.js:406-407`). Sin probar.

## 17. Lo que no se pudo comprobar

- **Nada se ejecutó**, salvo leer `GET /api/ping` de los cuatro sitios. No hay medidas de arranque, memoria ni latencia, ni nada en el equipo mínimo.
- **Si Google deja iniciar sesión en WebView2 o en WKWebView hoy.** La política dice que puede impedirlo; el resultado real lo da E1.
- **Si las vistas hijas de Tauri 2.13 son estables.** Hay fallos abiertos, del grupo `unstable`: letras dobles en macOS (#8705), flechas que escriben caracteres raros en macOS (#10194) y posición fija con `auto_resize` (#9611).
- **Si una ventana emergente creada desde una vista hija conserva el vínculo con la página que la abrió.**
- **Si la ventana de proyección comparte la cookie del arranque con la principal,** y si eso estorba.
- **Si Manna web ignora la clave de un solo uso** que el contrato le mandará en cada orden.
- **Si la exención de Apple aplica en Colombia,** cuánto tarda SignPath y si aceptaría un proyecto de una sola persona.
- **En Mac, sin firma de Apple:** si un certificado propio conserva los permisos en otro Mac; si tras actualizar hay que volver a «Abrir igualmente»; si el cortafuegos, encendido, vuelve a preguntar; y si leer las letras de Office pide permiso.
- **En Windows:** si una actualización sin firma del sistema repite el aviso.
- **Si la copia de DeckCraft compila su programa de órdenes en GitHub para Windows y Mac.** El código está (`apps/deckcraft-cli`); no se corrió.
- **Si Manna rust y Manna web dan la misma imagen por diapositiva** con el mismo DeckCraft: es lo esperable, y lo comprueba E6.
- **Cuánta batería gasta en un celular** el latido más corto y el video que mantiene la pantalla encendida.
- **En qué versión está el equipo de `nv`:** se midió su nube, no su equipo.
- **Dónde están hoy las presentaciones reales de las mediciones:** las entrega el dueño en E2.
- La nota del segundo cerebro del proyecto no se leyó.

## Fuentes

Leídas el 2026-12-02 y el 2026-12-03.

- Versiones de Tauri: `tauri` 2.13.0 (2026-11-28), `wry` 0.58.2 (2026-11-26), `tao` 0.38.0 (2026-11-24). https://v2.tauri.app/release/
- Vistas hijas, solo con `unstable`, y sus funciones (`on_download`, `on_new_window` con su ejemplo de `window_features(features)`, `data_directory`, `profile_identifier`: macOS 14 o más nuevo y WebView2 101 o más nuevo), en tauri 2.13.0: https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html
- Ventana con dueña (`WebviewWindowBuilder::parent`: en Windows, ventana con dueño; en macOS, ventana hija): https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewWindowBuilder.html#method.parent
- Ventanas emergentes (`NewWindowResponse`): https://docs.rs/tauri/2.13.0/tauri/webview/enum.NewWindowResponse.html · WebView2, `NewWindowRequested` (2026-10-19): https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2newwindowrequestedeventargs
- Contraseñas y autorrelleno en WebView2, `IsPasswordAutosaveEnabled` e `IsGeneralAutofillEnabled` (2026-10-19): https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4
- Fallo de `add_child` en la 2.0.5: https://github.com/tauri-apps/tauri/issues/11452
- Fallos abiertos de las vistas hijas, con la etiqueta «scope: unstable flag», abiertos al 2026-12-02: https://github.com/tauri-apps/tauri/issues/8705 · https://github.com/tauri-apps/tauri/issues/10194 · https://github.com/tauri-apps/tauri/issues/9611
- Permisos por ventana en Tauri, y las órdenes de `invoke_handler`, que valen en todas las ventanas sin `AppManifest::commands`: https://v2.tauri.app/security/capabilities/ · Rechazo de las órdenes propias desde un origen remoto (PR 15266, fusionado el 2026-05-04): https://github.com/tauri-apps/tauri/pull/15266 · publicado en tauri 2.11.1, del 2026-05-06: https://v2.tauri.app/release/tauri/v2.11.1/
- `set_fullscreen_on_monitor`, añadido en tauri 2.12.0 (2026-09-26): https://v2.tauri.app/release/tauri/v2.12.0/ · su firma, con la posición de la pantalla: https://docs.rs/tauri/2.13.0/tauri/window/struct.Window.html
- Actualizador (actualizada el 2026-11-25: la firma es obligatoria; solo acepta versiones más nuevas salvo con `version_comparator`; las direcciones se pueden dar en marcha con `endpoints`; en Windows cierra la app al instalar): https://v2.tauri.app/plugin/updater/
- Firma en Mac (la firma mínima con `-`, útil en los Mac con procesador de Apple; con cuenta gratuita no se notariza): https://v2.tauri.app/distribute/sign/macos/ · firma en Windows (Control inteligente de aplicaciones): https://v2.tauri.app/distribute/sign/windows/
- Instalador de Windows (por defecto instala para el usuario, sin permiso de administrador, en `%LOCALAPPDATA%`; `downloadBootstrapper` por defecto; `offlineInstaller`, unos 127 MB): https://v2.tauri.app/distribute/windows-installer/
- Desinstalador NSIS y la casilla de borrar los datos: `crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi:647-663` de la etiqueta tauri-v2.13.0
- Pantalla completa en la segunda pantalla: issue de macOS, cerrado el 2026-04-30 con el PR 15250, en tauri 2.11.0: https://github.com/tauri-apps/tauri/issues/12167 · https://github.com/tauri-apps/tauri/pull/15250 · issue de Windows, abierto: https://github.com/tauri-apps/tauri/issues/11307
- CEF en Tauri: `tauri-runtime-cef` 3.0.0-alpha.7 (2026-11-06), solo con Tauri 3: https://crates.io/api/v1/crates/tauri-runtime-cef · paquete `cef` 158.0.0+158.0.6 (2026-11-27): https://crates.io/api/v1/crates/cef
- Google, navegadores desde los que puede impedir el ingreso, CEF entre ellos (sin fecha; pie de 2026): https://support.google.com/accounts/answer/7675428
- Google, bloqueo de OAuth en vistas web integradas (2021-06-29): https://developers.googleblog.com/en/upcoming-security-changes-to-googles-oauth-20-authorization-endpoint-in-embedded-webviews/
- WhatsApp, navegadores compatibles («About supported browsers», abierta el 2026-12-02): https://faq.whatsapp.com/803865374003522/?locale=en_US
- WebView2, carpeta de datos del usuario (2026-06-26): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder · distribución del runtime: viene con Windows 11 y está en la gran mayoría de los Windows 10 (actualizada el 2026-10-02): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution
- Permisos de macOS en `Info.plist` (las cinco claves, desde macOS 10.15): https://developer.apple.com/documentation/bundleresources/information-property-list/nsremovablevolumesusagedescription
- macOS reconoce una app por su firma, y la firma mínima no da una identidad estable: respuesta del soporte de Apple en sus foros de desarrolladores, vista por el buscador el 2026-12-03: https://developer.apple.com/forums/thread/795739
- Cortafuegos de macOS: deja pasar solas a las apps «firmadas por una autoridad de certificación válida» (sin fecha; leída el 2026-12-03): https://support.apple.com/guide/mac-help/change-firewall-settings-on-mac-mh11783/mac
- Control inteligente de aplicaciones: sin excepción por app, y se puede volver a encender sin reinstalar con Windows al día (sin fecha; leída el 2026-12-03): https://support.microsoft.com/en-us/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003
- `sysinfo` 0.40.5: https://docs.rs/sysinfo/latest/sysinfo/struct.Disk.html · `objc2-disk-arbitration` 0.3.2: https://docs.rs/crate/objc2-disk-arbitration/0.3.2
- Avisos de dispositivos en Windows: https://learn.microsoft.com/en-us/windows/win32/devio/registering-for-device-notification
- Paquetes para el servidor: `axum` 0.8.9 (2026-04-14), `mdns-sd` 0.22.1 (2026-12-02), `rcgen` 0.14.10 (2026-08-28), `serde_json` 1.0.154. https://docs.rs/
- DeckCraft, leído con `gh` el 2026-12-03: el original, con las licencias MIT y Apache 2.0, `apps/deckcraft-cli` y la versión 0.20.0 del 2026-11-28: https://github.com/storytold/deckcraft · la copia, con las mismas licencias y carpetas, y las versiones `manna-web-0.12.0-2` y `manna-web-0.12.0-3`: https://github.com/delosriosmedia/deckcraft
- GitHub, qué flujo corre con cada evento: una versión publicada usa el de su etiqueta; los de horario y los que se lanzan a mano, solo si el archivo está en la rama principal (sin fecha; leída el 2026-12-03): https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows · lo que hace un flujo con su clave automática no dispara otros flujos: https://docs.github.com/en/actions/concepts/security/github_token
- GitHub Actions, gratis en repositorios públicos con ejecutores normales (sin fecha; leída el 2026-12-03): https://docs.github.com/en/billing/managing-billing-for-your-products/about-billing-for-github-actions
- SignPath Foundation, condiciones (sin fecha; leída el 2026-12-03): https://signpath.org/terms · su página de solicitud no mostró el formulario: https://signpath.org/apply
- Apple, exención de la cuota (dos páginas, las dos sin lista de países; leídas el 2026-12-03): https://developer.apple.com/help/account/membership/fee-waivers/ · https://developer.apple.com/support/membership-fee-waiver/ · inscripción de una organización (D-U-N-S, autoridad legal, dominio): https://developer.apple.com/programs/enroll/ · la lista de 13 países, de un artículo de ayuda de terceros de 2023: https://bfac.freshdesk.com/support/solutions/articles/151000168543-apple-developer-program-membership-fee-waivers
- Abrir en Mac una app que Apple no comprobó («Abrir igualmente», antes de una hora): https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac
- Azure Artifact Signing, de pago y sin Colombia (2026-05-21, actualizada el 2026-11-20): https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
