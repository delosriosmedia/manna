# Manna rust: plan de la primera versión, solo local

Fecha: 2026-12-03 · Rama `plan-rust`, creada desde `main` en la 1.73.2 · Rehecho tras las **decisiones 82 y 83** de `docs/PLAN.md`, que ajustan la 81: primero en local, robusta, rápida y sin costos nuevos. Este documento no cambia código. Las reglas que lo acompañan están en `docs/piramide-reglas.md`.

**Los nombres** (decisión 83): **Manna web** es la de hoy, con Node y navegador, en la 1.73.2. **Manna rust** es la app nativa de este plan. **Manna**, a secas, es el proyecto.

**Ruta ODD:** grande · riesgo medio mientras se construye, porque nada llega a una iglesia, y alto en la última fase, que toca sus equipos y sus datos · en una rama propia (`app`), con `main` quieta en la 1.73.2 · cada fase se revierte con `git revert`, y cada iglesia vuelve al icono de Manna web, que abre los mismos datos · siguiente paso: E1, la prueba pequeña.

## En corto

- **Camino: directo en Rust.** No hay etapa con Node dentro de Manna rust. Manna web queda como referencia: las pruebas del contrato la arrancan y comparan.
- **La primera versión es solo local.** La nube, preparar desde casa, el túnel, R2 y Drive salen de este plan y pasan a la sección «Después».
- **El orden busca un producto usable pronto:** primero se proyecta la Biblia desde un celular, después se endurece la red, luego lo que suena, las presentaciones, el navegador y el explorador.
- **Tres varas de medir, antes que el código:** el contrato contra Manna web, el banco de red (cortar la red a propósito) y el banco de fidelidad de las presentaciones, que reutiliza lo ya medido.
- **El equipo mínimo es la vara, no el techo:** un Core i7 de 9.ª generación con 8 GB y gráfica integrada. Lo que haya que ajustar se ajusta según lo que mida cada equipo.
- **Sin costos nuevos:** GitHub para compilar, publicar y aprobar versiones, y firma gratuita si se consigue. Si no, Manna rust sale sin firmar y se explica el aviso.

## 0. Decisiones ya tomadas

No se vuelven a preguntar. Las abiertas están en la sección 14.

| # | Decisión | De dónde |
| --- | --- | --- |
| T1 | Manna pasa entera a una app nativa para Windows y Mac. Manna web no sigue creciendo en paralelo | Decisión 81 |
| T2 | **La primera versión es solo local.** Sincronizar con la nube, preparar desde casa, el túnel de Cloudflare, R2 y Drive se hablan después | Decisión 82 |
| T3 | **Sin costos nuevos:** ningún servidor nuevo ni suscripciones. Solo Hostinger, que ya se paga, y lo gratuito | Decisión 82 |
| T4 | **Las iglesias siguen en Manna web 1.73.2 hasta que Manna rust esté lista.** Nada llega a una iglesia antes. Las instalaciones que no conocemos se quedan en su versión | Decisión 82 |
| T5 | **Camino directo en Rust**, con Tauri 2 y las pantallas de hoy (`web/`). Manna web es la referencia del contrato y puede servir de andamio en desarrollo | Encargo del 2026-12-03 |
| T6 | Los celulares siguen manejando el culto desde el navegador, por la red local. Su app nativa es futura | Decisión 81 |
| T7 | Manna rust es muy robusta, rápida y fácil de usar, y funciona bien en cualquier computador | Decisión 82 |
| T8 | En el equipo principal corre a pantalla completa con todo adentro: navegador que guarda sesiones, explorador de archivos y dispositivos externos | Decisión 81 |
| T9 | **PowerPoint sale.** Todo se convierte con DeckCraft, también Keynote, sin dañar ni desordenar la presentación. La fidelidad no se promete: se mide | Decisión 82 |
| T10 | **El dueño aprueba la versión de cada iglesia**, sin servidor | Decisión 82 |
| T11 | Si el servidor se cae, Manna rust avisa y ofrece reabrir. No se reabre sola | Decisiones 77 y 82 |
| T12 | En el navegador del equipo de la iglesia entran cuentas de cualquier persona. Se conserva «Cerrar todas las sesiones» | Decisión 82 |
| T13 | Las fases 54 a 58 del plan actual se hacen dentro de Manna rust, sobre las mismas pantallas | Encargo del 2026-12-03 |
| T14 | La firma, el motor del navegador en Mac, qué hacer si Google bloquea el ingreso y las metas se deciden con la tabla de E1, con prioridad alta a la firma gratuita | Decisión 82 |
| T15 | **El equipo mínimo:** Intel Core i7 de 9.ª generación, 8 GB de memoria y la gráfica integrada. Es la vara de medir, y no recorta el desempeño, las funciones ni las animaciones en equipos más potentes | Decisión 83 |
| T16 | El banco de fidelidad de las presentaciones ya se hizo para Manna web: se reutiliza, sin pedir presentaciones nuevas | Decisión 83 |

## 1. Lo medido y lo estimado

**Medido el 2026-12-02 y el 2026-12-03**, con órdenes de lectura sobre esta rama y con `GET /api/ping` a los cuatro sitios:

| Qué | Valor |
| --- | --- |
| Versión de cada sitio de la nube (2026-12-02) | `pruebas` 1.73.2 · `admin` 1.73.2 · `central` 1.73.1 · **`nv` 1.71.1** |
| `server/` de Manna web | 82 archivos, 14.985 líneas, 798.942 bytes |
| Órdenes | 99 distintas. Quedan fuera de esta versión 14: las 9 del superadministrador, las 3 de la nube y las 2 de la conexión por internet |
| Rutas | Unas 65 |
| Lo que no se pasa a Rust en esta versión | PowerPoint (`server/modules/slides/powerpoint.js`, 626 líneas), la nube (`cloud`, `church`, `sync`, `r2`, el superadministrador y Drive) y el túnel (`internet`) |
| Referencias de un módulo a servicios de otro | Unas 80 |
| Tipos de contenido registrados con `app.kind` | 16: 13 con nombre fijo en 8 módulos y 3 registrados en un bucle (`server/modules/media/library.js:305-306`) |
| Líneas del centro que llaman a un tipo con `describe` o `resolve` | 23, todas síncronas. Con los demás métodos son 37, y solo `step` es asíncrono (`server/modules/projection/index.js:226`) |
| `web/` sin `vendor/` | 13.266 líneas de JavaScript y 249.769 bytes de CSS |
| Pruebas de Manna web | 41 archivos, 8.759 líneas. Al menos 37 importan `../server` directamente: prueban a Node por dentro |
| Pruebas de presentaciones | 1.026 líneas en cuatro archivos (`test/deckcraft.test.js`, `test/diapositivas.test.js`, `test/fuentes.test.js` y `test/keynote.test.js`) |
| El traductor de Keynote, que pasa a Rust | 1.174 líneas en cuatro archivos (`keynote.js`, `iwa.js`, `grafico.js` y `pptx.js`) |
| La copia de DeckCraft (`delosriosmedia/deckcraft`) | Pública, con licencia Apache 2.0. Dos versiones: `manna-web-0.12.0-2` (2026-10-29) y `manna-web-0.12.0-3` (2026-10-30) |

**Medido antes por el proyecto**, y útil como punto de partida:

- En la nube, Manna web abre su puerto en unos 0,2 s (`.claude/rules/nube.md:13`).
- Las 14 biblias en memoria pesan unos 106 MB (`.claude/rules/arquitectura.md:155`).
- En el culto simulado de 10 minutos de la fase 53: 215 diseños por minuto en el control y 20,6 KB de datos por pantalla y minuto (`docs/ESTADO.md:393`).
- Los 613 himnos son video H.264 a 1080p (`docs/PLAN.md:28`).
- Lo medido de las presentaciones está en la sección 10.

**No se midió**, porque el encargo no dejaba arrancar servidores ni abrir navegadores: arranque, memoria, latencia, tamaño de Manna rust, cómo se portan WebView2 y WKWebView, y nada en el equipo mínimo. Todo número de esas cosas en este documento es **propuesto** y lo dice. Los mide E1.

## 2. Qué cambió con las decisiones 82 y 83

- **Sale la etapa con Node adentro.** El plan anterior llevaba la app nativa a las iglesias con el servidor de Manna web y lo relevaba después. Ahora nada llega a una iglesia hasta que todo está en Rust, así que no hace falta el puente entre Node y la parte nativa ni el borde intermedio.
- **Sale la nube.** No hay que hablar con la nube ni congelarla como paso previo. Sus sitios siguen como están, y las iglesias siguen sincronizando con ellos mientras usen Manna web.
- **Entran tres temas:** la red local robusta (sección 8), el equipo mínimo como vara de medir (sección 9) y las presentaciones sin PowerPoint, con lo ya aprendido (sección 10).
- **Cambia qué es la referencia.** El contrato corre contra Manna web 1.73.2, que no cambia, y contra Manna rust.

### `main` se queda quieta en la 1.73.2

Las instalaciones de Manna web leen de `main`, y por eso Manna rust no puede crecer ahí:

- Una instalación sin nube lee la versión de `package.json` de `main` (`server/modules/system/versions.js:11`) y baja la etiqueta de esa versión (`instalacion/windows/instalar.ps1:33` y `:146`).
- Un instalador de Manna web, abierto por primera vez, baja `main` entero (`instalacion/windows/instalar.ps1:24`, `Instalar Manna en Mac.command:22`) y copia todo ese árbol como el programa (`instalacion/ordenar.mjs:171-176`).
- Si Manna rust cambiara `web/` en `main`, una instalación nueva de Manna web quedaría con el servidor de la 1.73.2 y unas pantallas que piden órdenes que no tiene.
- Las portadas de la nube bajan los instaladores de la última versión de GitHub (`server/modules/cloud/index.js:121-122`).

Por eso:

1. **Manna rust vive en la rama `app`.** `main` no cambia de código: `server/`, `web/`, `instalacion/` y la versión de `package.json` siguen en la 1.73.2.
2. **Las versiones de Manna rust no se marcan como la última** en GitHub. Así las portadas siguen entregando el instalador de Manna web.
   - En la rama `app` se quita el flujo `instaladores.yml`: se dispara al publicar cualquier versión (`.github/workflows/instaladores.yml:10-12`) y le adjuntaría los instaladores de Manna web a una versión de Manna rust.
3. En la rama `app`, `server/` queda como referencia de lectura mientras se pasa cada módulo. Las pruebas no usan esa copia: arrancan Manna web desde la etiqueta `v1.73.2`.

## 3. Lo que hoy depende del sistema operativo

Es lo que Manna rust reemplaza con piezas nativas. Manna web lo resuelve casi siempre lanzando un guion fijo de PowerShell o de `osascript`.

| Tema | Cómo lo resuelve Manna web | Dónde | En Manna rust |
| --- | --- | --- | --- |
| **Pantallas** | Un programa por consulta, cada 5 s | `server/modules/projection/display.js:10-41`, `server/modules/projection/index.js:44` | Lista y avisos del sistema, sin lanzar nada |
| **Ventana de proyección** | Chrome o Edge en kiosco, con perfil propio; se reabre si se cae | `server/modules/projection/launcher.js:13-36`, `server/modules/projection/ventana.js:3-5` y `:23-45` | Una ventana propia en la segunda pantalla |
| **Página en su propia ventana** | Otro Chrome; las flechas, por el protocolo de depuración | `server/modules/projection/index.js:488-518`, `server/modules/projection/launcher.js:38-66` | Una vista web en la ventana de proyección (o una ventana hija sin bordes sobre ella), con un perfil aparte, sin sesiones y sin órdenes nativas. Las flechas: en Windows, `CallDevToolsProtocolMethod("Input.dispatchKeyEvent")` de WebView2, que no abre ningún puerto; en Mac, un `NSEvent` de teclado enviado a esa vista |
| **PowerPoint** | PowerShell y COM en Windows; AppleScript y PDF en Mac; el pase en vivo, solo en Windows | `server/modules/slides/powerpoint.js:8-25`, `:143-151` y `:188-200` | Sale (T9). Todo va por DeckCraft |
| **ffmpeg y DeckCraft** | Se buscan en carpetas habituales; un binario por sistema; lo descargado se abre con el `tar` del sistema | `server/core/tools.js:61-79`, `:125-132` y `:140-143`, `server/core/install.js:66-73` | Igual, con un catálogo en Rust |
| **Prioridad de procesos** | Prioridad baja; se congela en Mac y se reinicia en Windows; un vigilante de Node | `server/modules/media/convert.js:12-16` y `:93-108`, `server/core/vigia.js:1-15` | Un grupo de procesos que muere con Manna rust |
| **Inicio** | Un `.bat` y PowerShell oculto; en Mac, un guion de bash | `instalacion/abrir-windows.bat:5-15`, `Instalar Manna en Mac.command:177-199`, `server/app.js:67-99` | El propio programa, con una sola copia |
| **Instaladores** | Un `.exe` de C# con PowerShell dentro; un `.pkg` con un guion. Sin firmar | `instalacion/windows/Instalar.cs:28`, `scripts/instalador-mac.mjs:21-31`, `README.md:102-105` | En Windows, el NSIS de Tauri; en Mac, la `.app` en un `.dmg` (E10) |
| **Actualización** | Abre el instalador de la carpeta; la versión anterior queda guardada | `server/modules/system/versions.js:85-101`, `instalacion/ordenar.mjs:171-197` | Actualizador con firma, solo a la versión que el dueño aprobó (sección 12) |
| **Rutas de datos** | `carpetas.json` junto al programa; carpeta oculta si hay OneDrive o iCloud | `server/app.js:34-48`, `instalacion/ordenar.mjs:101-102` | Las mismas carpetas, sin mover nada (sección 11) |
| **Letras** | Lee las carpetas de letras de cada sistema y las de Office; instala las que faltan en la carpeta del usuario y, en Windows, las apunta en HKCU con `reg add`; en Mac abre el Finder | `server/modules/slides/fuentes.js:45-56`, `:149`, `:190-195` y `:312-316` | Igual desde Rust; en Mac, la carpeta de Office pide un permiso que, con una firma estable, sería de Manna rust (sin comprobar) |
| **Otros** | Leer texto de una imagen, elegir carpeta, `manna.local`, certificado propio, `http` y `https` en un puerto, y abrir la carpeta de contenido en el Explorador o el Finder | `server/modules/bible/ocr.js:59-61`, `server/modules/system/contenido.js:66-68` y `:90-94`, `server/modules/system/mdns.js:167`, `server/core/cert.js:7-14`, `server/core/listener.js:45-64` | API del sistema y paquetes de Rust |

## 4. Cómo queda Manna rust

- **Un solo programa y un solo proceso.** Tauri pone las ventanas y dentro corre el servidor de Rust. El mismo servidor también arranca sin ventanas, para las pruebas.
- **Una sola interfaz.** `web/` se sirve por HTTP a tres clientes: la ventana principal, la ventana de proyección y los celulares de la red. Es la misma carpeta y sigue sin compilación. Las ventanas cargan siempre `http://127.0.0.1:<puerto>`, nunca `localhost`: en Windows `localhost` va primero a `::1`, donde en Central contestaba Holyrics (`server/app.js:60-62`).
- **La interfaz no llama a Tauri.** Lo que necesita del equipo (abrir una pestaña, listar una carpeta) lo pide al servidor con una orden, y el servidor se lo pide a la parte nativa por una interfaz propia. Así ninguna pantalla existe dos veces.
- **Lo nuevo es solo del equipo principal.** El navegador, el explorador y los dispositivos se ofrecen si la conexión es del equipo (en Manna web, `ctx.isLocal`, `server/core/router.js:274-275`), y además con el Host de Manna (sección 5, regla 3). Un celular no los ve. Por eso los lugares, los dispositivos y el historial no van en el estado compartido, que llega a todas las conexiones (`server/core/store.js:3-5`): viajan en un espacio que el tiempo real solo envía a las conexiones del equipo.
- **Si algo se cae (T11).** Una orden que falla no tumba nada: responde un error y el servidor sigue. Si una parte del servidor se detiene, la ventana principal lo dice y ofrece «Reabrir Manna»; no se reabre sola. Al volver, lo que estaba al aire se recupera si pasaron menos de 15 minutos, como en Manna web (`.claude/rules/arquitectura.md:149`).
- **Lo que no entra en esta versión:** las pantallas de la nube, la conexión por internet y PowerPoint. Sus botones no se muestran.

## 5. El navegador integrado

Pestañas web dentro de la ventana de Manna rust, en el equipo principal. Cada pestaña es una vista web hija, colocada en el hueco que le deja la interfaz. La barra de direcciones, las pestañas, el historial y las descargas los dibuja `web/`, como un módulo más.

### El motor

- **Windows: WebView2**, que es Chromium (el motor de Edge). Viene con Windows 11 y está en casi todos los Windows 10, pero Microsoft pide comprobarlo al instalar. El instalador de Tauri lo comprueba y, si falta, lo baja y lo instala (`webviewInstallMode` por defecto, `downloadBootstrapper`): solo en ese caso la instalación necesita internet. No se suma el `offlineInstaller` (unos 127 MB): además de pesar, metería un componente propietario que SignPath no acepta (sección 12).
- **Mac: dos caminos.** WKWebView, el motor de Safari, que no es Chromium y funciona con Tauri 2 estable. O CEF (Chromium) con `tauri-runtime-cef`, el motor oficial del equipo de Tauri, que hoy está en alfa (3.0.0-alpha.7, 2026-11-06) y solo funciona con Tauri 3. El paquete de enlace, `cef`, también es del equipo de Tauri (158.0.0+158.0.6, del 2026-11-27), y CEF sumaría unos 200 MB (estimado). CEF no resuelve lo de Google: su ayuda nombra a CEF entre lo que puede bloquear.
- **Recomiendo WKWebView en Mac.** El equipo de la iglesia es Windows (`CLAUDE.md:54`). Como T8 pide un navegador basado en Chromium, usar WKWebView en Mac es una excepción para el Mac, y la decide el dueño en P3.

### Varias vistas web en una ventana, hoy en Tauri

- Existe: `Window::add_child` con `WebviewBuilder`.
- **Sigue detrás de la marca `unstable`.** La documentación de Tauri 2.13.0 dice que `WebviewBuilder` está «disponible solo con la función `unstable` del paquete». La API puede cambiar entre versiones.
- Tuvo fallos: en la 2.0.5 `add_child` no funcionaba y se corrigió después. Hay otros abiertos, sin comprobar con la 2.13 (sección 17).
- **Plan A:** vistas hijas, con la versión de Tauri fijada exacta. **Plan B:** una ventana sin bordes con la principal como dueña (`parent`), colocada sobre el mismo hueco. Usa API estable. En Mac se mueve con la principal. En Windows solo queda encima de ella y se oculta y se cierra con ella: Manna rust la recoloca cada vez que la principal cambia de tamaño, de posición o de pantalla. E1 prueba el A y, si falla, el B, también en Windows.

### Sesiones, perfil, historial y descargas

- **Perfil propio y fijo con `profile_identifier`**, aparte del de la interfaz. Así una sesión de Google no se mezcla con la de Manna. En Windows pide WebView2 101 o más nuevo: con uno anterior se ignora sin avisar, así que Manna rust comprueba la versión. En Mac pide macOS 14 o más nuevo; en un Mac anterior no se ofrece el navegador integrado. Los dos requisitos van en los del programa.
- **Dónde vive el perfil:** en la carpeta local del programa (`%LOCALAPPDATA%\<identificador>` en Windows; `~/Library` en Mac), fuera de `datos/`: así no lo sincroniza OneDrive ni entra en los respaldos.
- **Las sesiones se guardan.** WebView2 guarda en esa carpeta las cookies, el almacenamiento de los sitios, el historial, las descargas y el autorrelleno, y no la borra sola al desinstalar (documentación de Microsoft, del 2026-06-26). Al desinstalar en Windows, las sesiones solo se borran si se marca la casilla de borrar los datos: el desinstalador de Tauri borra entonces `%APPDATA%\<identificador>` y `%LOCALAPPDATA%\<identificador>`. Al actualizar no se tocan (`installer.nsi:647-663` de tauri-v2.13.0).
- **De quién son las cuentas (T12).** Entran cuentas de cualquier persona. El equipo principal entra sin PIN como administrador (`.claude/rules/arquitectura.md:14`), así que lo que quede abierto (Gmail, Drive, WhatsApp) queda al alcance de quien se siente ahí. Por eso la barra del navegador muestra siempre «Cerrar todas las sesiones», Ajustes lo repite, y al apagar se pregunta si se cierran.
- **El historial lo lleva Manna rust.** WebView2 lo guarda, pero Tauri no da su lista. Se apunta cada página (dirección, título y hora) cuando termina de cargar, con un tope. Sirve igual en Mac. «Cerrar todas las sesiones» también lo borra.
- **Las descargas** llegan por `on_download`, al pedirse y al terminar. Van a una carpeta de Manna, se ven como tareas y ofrecen «Importar», por el mismo camino que una subida: el archivo se reconoce por su contenido (`.claude/rules/servidor.md:15`).
- **Las ventanas emergentes** se deciden en `on_new_window`. Si la petición trae tamaño o posición (como las ventanas de ingreso con Google), se abre con `NewWindowResponse::Create` en una ventana sin bordes del mismo perfil, para no cortar el vínculo con la página que la abrió. Lo demás (un enlace con `target=_blank`) se niega y se abre como pestaña. E1 prueba los dos casos en Windows y en Mac.
- **Contraseñas:** WebView2 no las guarda si no se le pide (`IsPasswordAutosaveEnabled` viene apagado). Con cuentas de cualquier persona, se deja apagado.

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

1. Sus vistas **no reciben ninguna orden nativa.** Manna rust no registra órdenes propias (`invoke_handler`), porque la interfaz no llama a Tauri: las que se registran valen en todas las ventanas y vistas, sea cual sea su etiqueta (guía de capacidades de Tauri). Si algún día hiciera falta una, `build.rs` la declara con `AppManifest::commands` y ninguna capacidad nombra las vistas del navegador ni lleva `remote`. Tauri va fijado en una versión que rechaza las órdenes que llegan de un origen remoto (desde la 2.12.0, PR 15266; el plan fija la 2.13).
2. **Perfil separado** del de la interfaz.
3. **Una página de fuera no puede dar órdenes a Manna.** Manna web rechaza las órdenes con origen `null` o de otro sitio (`server/core/router.js:281`), pero no mira la cabecera Host. Una página que haga apuntar su dominio a 127.0.0.1 (DNS rebinding) pasa esa regla y entra como el equipo principal, administrador sin PIN (`server/core/sessions.js:150`). Por eso, en Manna rust una petición solo cuenta como del equipo si además su Host es de Manna: `127.0.0.1`, `localhost`, `[::1]`, `manna.local` y sus sufijos, o una dirección del equipo, con o sin puerto. Lo demás se trata como un dispositivo de la red y pide PIN. Las órdenes del explorador piden además una clave de ese arranque que solo tiene la ventana principal. El contrato lo prueba con un POST desde 127.0.0.1 con un Host ajeno. Además, esas vistas no navegan a `localhost`, `127.0.0.1`, `[::1]`, `manna.local` ni a la dirección del equipo.
4. Sin extensiones y **sin puerto de depuración**.
5. Una descarga nunca se ejecuta: solo se importan tipos conocidos.

## 6. El explorador de archivos y los dispositivos externos

Dos piezas, solo en el equipo principal:

- **Lugares y dispositivos:** Escritorio, Documentos, Descargas, memorias USB y discos. No van en el estado compartido (sección 4): la ventana principal los recibe en un espacio que solo se envía a las conexiones del equipo, y avisa cuando se conecta uno.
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
- **Los permisos se conservan entre versiones solo con una firma estable.** Sin la cuenta de Apple, eso es un certificado propio, gratuito, que no quita el aviso de Gatekeeper pero sí evita que macOS vuelva a preguntar en cada actualización (sección 12). Sin comprobar.
- En Windows no hay avisos. Ojo con OneDrive: leer un archivo que solo está en la nube lo descarga.

### Reglas del explorador

1. **Solo desde el equipo principal.** Sus órdenes exigen que la conexión sea del equipo, con el Host de Manna, y la clave de ese arranque que solo tiene la ventana principal. Desde la red o sin la clave responden 403.
2. **Fuera de las carpetas de Manna, solo lee.** Importar es copiar: una memoria se va a desconectar.
3. Lo importado pasa por el mismo camino de una subida: se reconoce por su contenido y respeta el tope de tamaño.
4. Las miniaturas se sirven solo de los lugares listados, sin seguir enlaces que salgan de ellos, como ya hace `serveFrom` (`server/core/router.js:247-253`).

## 7. La pantalla completa y la proyección

- **La ventana principal** arranca a pantalla completa en la pantalla principal. **La de proyección**, a pantalla completa en la segunda. Sin segunda pantalla no se abre: la regla sigue (`CLAUDE.md:56`).
- **En Tauri:** `fullscreen`, `set_fullscreen_on_monitor` y, en Mac, `set_simple_fullscreen`, que no crea un Espacio aparte y está en la ventana web desde la 2.10.0. Lo dicen sus notas de versión, vistas por el buscador.
- **La segunda pantalla:** el fallo de macOS al abrir una ventana en la segunda pantalla (issue 12167) se arregló en tauri 2.11.0. Sigue abierto uno de Windows (issue 11307, reportado con tauri 2.0.2 y sin confirmar en la 2.13): pedir pantalla completa al crear la ventana no funcionaba en una pantalla secundaria. Por eso la ventana de proyección se crea primero y después se lleva a su pantalla con `set_fullscreen_on_monitor`. E1 lo prueba en los dos sistemas, con las dos ventanas a la vez.
- **«Sin salir de ella» no es bloquear el equipo.** Se puede cambiar de programa y salir de la pantalla completa desde Ajustes. Manna rust no reemplaza el escritorio ni esconde nada del sistema.
- **Los cambios de pantalla** (conectar o quitar el proyector) llegan como avisos del sistema, en vez de la consulta cada 5 s.
- **Con tres pantallas o más**, la proyección va a la primera que no es la principal, como en Manna web (`server/modules/projection/display.js:55-58`). Elegir cuál queda para después.
- El navegador y el explorador viven en la ventana principal. Nunca en la de proyección, salvo la página que va en su propia ventana (sección 3), con su perfil aparte.

## 8. La red local, hecha para no perderse

Es el objetivo del dueño: todo el control remoto va por la red local, y la conexión no se pierde.

### Cómo funciona en Manna web

| Pieza | Qué hace | Dónde |
| --- | --- | --- |
| **Tiempo real** | Un flujo de eventos por pantalla (`GET /api/events`). Al conectar manda quién es, **el estado completo** y un latido | `server/core/realtime.js:64-79` |
| **Latido** | Cada 10 s. El cliente da la conexión por muerta a los 25 s sin oír nada, y lo revisa cada 5 s | `server/core/realtime.js:10` y `:101-103`, `web/core/api.js:168` y `:242` |
| **Reconexión** | El navegador reintenta solo a los 1,5 s; si da la conexión por cerrada, el cliente reintenta a los 2 s. Siempre el mismo intervalo | `server/core/realtime.js:72`, `web/core/api.js:236` |
| **Volver de un corte** | Al volver a la página se reconecta si lleva 12 s sin noticias. Al cambiar de red se reconecta ya, y repite a los 2 s si no llegó nada | `web/core/api.js:259` y `:266-273` |
| **El celular dormido** | Un video mudo en bucle mantiene la pantalla encendida, porque por `http` el navegador no da Wake Lock | `web/core/despierto.js:3-5`, `docs/ESTADO.md:281` |
| **Órdenes** | Un `POST` que espera hasta 25 s y no se repite solo. «Manna no ha contestado» sale a los 2 s | `web/core/api.js:64` y `:71`, `web/modules/envivo/toques.js:13` |
| **Servidor y conexiones** | Escribe a cada conexión sin mirar si lo anterior salió, y solo sabe que una se fue cuando el sistema la cierra | `server/core/realtime.js:19-21` y `:80` |
| **`manna.local`** | Hecho a mano, anunciado por cada tarjeta de red, con 60 s de memoria; se revisa cada 10 s y se rehace si cambia la red | `server/modules/system/mdns.js:11` y `:165-179`, `server/modules/system/index.js:12` |
| **Varias tarjetas** | Se ordenan por probabilidad (las virtuales y las VPN, al final). La primera va en el QR; las demás, plegadas | `server/modules/system/network.js:5-36`, `web/modules/system/devices.js:55` |
| **Entrada por QR** | Un solo código, con la dirección numérica. Si el celular entiende `manna.local`, la página se pasa sola al nombre antes de pedir el PIN | `web/modules/system/devices.js:19` y `:34`, `web/core/upgrade.js:9-21` |
| **Cambio de dirección** | La sesión es una cookie atada a la dirección: si el equipo cambia de IP, el celular que entró por número vuelve a escanear y a escribir el PIN | `.claude/rules/arquitectura.md:130`, `docs/ESTADO.md:273` |
| **Puertos y certificado** | El 80 o, si está ocupado, del 8000 en adelante; con el 80 se abren además el 8000 y el 443. `http` y `https` por el mismo puerto, con certificado propio de 825 días | `server/core/app.js:20-24`, `server/core/cert.js:17`, `server/core/listener.js:45-64` |
| **PIN** | Cinco errores bloquean esa dirección 60 s y ese usuario 15 minutos. La cookie dura un año | `server/core/sessions.js:7-10` y `:177` |
| **Cortafuegos** | Windows pregunta la primera vez, y el instalador avisa de permitirlo en redes privadas | `instalacion/windows/instalar.ps1:222`, `README.md:171` |

Lo que ya está bien y se conserva: el estado completo al reconectar, el QR con la dirección numérica, el orden de las tarjetas de red y el bloqueo del PIN.

### Qué mejora Manna rust

1. **Reconexión con espera creciente.** El cliente lleva sus propios reintentos: 0,25 s, 0,5 s, 1 s, 2 s y hasta 5 s como tope, cada uno con un poco de azar. La espera vuelve a cero en cuanto llega el saludo del servidor. Así treinta celulares no golpean a la vez cuando vuelve el enrutador. Los atajos de hoy se conservan: al volver a la página y al cambiar de red, se intenta ya.
2. **El estado completo al volver, comprobable.** Se conserva. Se le suma un número de revisión por espacio, que viaja en cada evento: el cliente sabe si se perdió algo y las pruebas pueden comparar lo que ve la pantalla con lo que tiene el servidor.
3. **Latido más corto, en los dos sentidos.** Cada 5 s, y la conexión se da por muerta a los 12 s. El servidor también lo nota: si no puede escribirle a una conexión en 10 s, la suelta. En Manna web, un celular que se fue sigue contando como conectado hasta que el sistema cierra su conexión.
4. **Un cliente lento no frena a los demás.** Cada evento lleva el estado entero de su espacio (`server/core/realtime.js:60`), así que para una conexión atrasada basta guardar el último de cada espacio. La cola de cada conexión queda acotada y la memoria no crece con un celular dormido.
5. **Una orden no se aplica dos veces.** Cada orden lleva una clave de un solo uso que pone `web/core/api.js`. Si la respuesta se pierde en un corte, la pantalla pregunta al volver si esa orden se hizo, en vez de dejar a la persona adivinar. Resuelve el pendiente N1-5-1 (`docs/PLAN.md`, sección 11). **Nunca se guardan órdenes para mandarlas después:** un «Siguiente» que llega tarde es peor que uno que no llega.
6. **Celulares que duermen el wifi.** Al volver a la vista, la pantalla se marca como «sin confirmar» de inmediato y apaga «Siguiente» hasta que llega el primer evento; si el último latido tiene más de 7 s, reconecta ya. Se conserva el video mudo que mantiene la pantalla encendida. Sin comprobar: cuánta batería gasta.
7. **Varias tarjetas de red.** Los cambios de red llegan como avisos del sistema, en vez de la revisión cada 10 s, y el QR se rehace en un segundo. Con dos redes reales (cable y wifi), «Dispositivos» muestra un QR por red, con el nombre de la tarjeta.
8. **Si la dirección cambia, la pantalla busca la otra.** La página guarda las direcciones del servidor (las numéricas y el nombre). Si la suya deja de contestar 10 s, prueba las otras con `GET /api/ping` y, si contesta el mismo Manna, ofrece seguir ahí. Para no repetir el PIN, el servidor le da a cada pantalla ya ingresada un pase de un solo uso que vale en la dirección nueva.
9. **`manna.local` es un atajo, no un requisito.** Todo el camino de un celular funciona con la dirección numérica. Hay una prueba con el nombre apagado.
10. **La regla del cortafuegos.** En Windows, el instalador crea una regla para el programa en redes privadas. Pide permiso de administrador una vez (decisión Q2). Como la regla va por la ruta del programa, y esa ruta no cambia al actualizar, Windows no vuelve a preguntar. Al abrirse, Manna rust revisa que la regla exista y que la red esté como privada; si no, lo dice en «Dispositivos» con el paso para arreglarlo. En Mac, sin comprobar: el cortafuegos del sistema deja pasar solo a las apps firmadas, y a las demás les pregunta.
11. **Una prueba de conexión para quien instala.** Desde un celular, «Probar la conexión» mide durante 30 s la ida y vuelta y si el flujo se corta, y dice en una frase si la wifi sirve para el culto.

### Cómo se prueba, cortando la red a propósito

**El banco de red** corre en GitHub, en Windows y en Mac. Pone un intermediario entre las pantallas y el servidor, que puede cortar, dejar de pasar datos sin cerrar (lo que hace un wifi dormido), demorar, perder paquetes y cambiar de dirección. Las pantallas son las de verdad, en un Chrome sin ventana, como ya hace la prueba del cambio de IP (`.claude/rules/pruebas.md:28`).

| Caso | Qué se le hace | Qué tiene que pasar |
| --- | --- | --- |
| Wifi dormido | 30 s sin pasar datos, sin cerrar | La pantalla dice «sin conexión» antes de 12 s, vuelve antes de 2 s y queda igual al servidor |
| Enrutador reiniciado | Se cortan 50 pantallas a la vez | Todas vuelven, y «Siguiente» sigue dentro de su meta mientras tanto |
| Servidor reabierto | Se mata el servidor con algo al aire y se abre de nuevo | Las pantallas vuelven solas y lo que estaba al aire sigue |
| Orden en pleno corte | «Añadir al orden» justo antes de cortar | Queda una vez, y la pantalla dice si se hizo |
| Página congelada | El navegador congela la página y la despierta | Marca «sin confirmar» y vuelve antes de 2 s |
| Cambio de dirección | El servidor pasa a otra dirección | La pantalla lo encuentra antes de 15 s y no pide PIN |
| Sin `manna.local` | El nombre apagado | Un celular entra por QR y maneja el culto |
| Red mala | 300 ms de demora y 1 % de pérdida | Nada se desordena; «Siguiente» llega |
| Culto largo | 2 horas con fallos al azar cada pocos minutos | Ninguna pantalla queda distinta del servidor y la memoria no crece |

**En equipos de verdad**, antes de cada versión que vaya a una iglesia, con el Windows de pruebas y celulares reales: apagar el wifi del celular 30 s, bloquear la pantalla 2 minutos, reiniciar el enrutador con un himno al aire, y pasar el equipo de cable a wifi.

## 9. El equipo mínimo, vara de medir

### El equipo (T15, decidido)

**Intel Core i7 de 9.ª generación, 8 GB de memoria y la gráfica integrada.** Ahí se miden las metas. Para medir hace falta un equipo así de verdad: una máquina virtual no sirve para el video, porque no tiene esa gráfica.

Lo demás que pide Manna rust:

| | Requisito | Por qué |
| --- | --- | --- |
| Sistema | Windows 10 de 64 bits (22H2) o Windows 11 | WebView2 viene con Windows 11 y está en casi todos los Windows 10 |
| Disco | 10 GB libres | El himnario pesa 5,4 GB |
| Pantallas | Dos salidas de video | La proyección va en la segunda |
| Mac | macOS 12 o más nuevo; el navegador integrado, desde macOS 14 | Sección 5 |

### Metas en el equipo mínimo

Son **propuestas**. E1 mide el punto de partida con Manna web en ese equipo, y con eso se confirman o se corrigen (P10). Después se guardan en un archivo y se miden antes de cada versión.

| Meta | Cómo se mide | Manna web hoy | Manna rust en el equipo mínimo |
| --- | --- | --- | --- |
| Ventana visible tras el clic | Cronómetro del programa | Sin medir | 1 s o menos |
| Control usable, en frío | Marca en la interfaz | Sin medir | 2 s o menos |
| «Siguiente»: del toque a la proyección pintada, en el mismo equipo | Marca en las dos ventanas, percentil 95 | Sin medir | 50 ms o menos |
| «Siguiente» desde un celular por wifi | Igual | Sin medir | 150 ms o menos |
| Memoria en reposo, con control y proyección | Suma del sistema | Sin medir | 600 MB o menos |
| Memoria del servidor, sin contar las vistas | Su parte del proceso | Sin medir | 80 MB o menos |
| Un himno a 1080p al aire, con el control abierto | Cuadros perdidos, de `getVideoPlaybackQuality` | Sin medir | Menos del 0,5 % |
| Procesador con un himno al aire | Un minuto | Sin medir | 30 % o menos |
| Procesador en reposo | Un minuto sin nada al aire | Sin medir | 2 % o menos |
| Buscar en la Biblia | Tiempo de respuesta, percentil 95 | Sin medir | 30 ms o menos |
| Con tres pestañas del navegador abiertas | Las metas de «Siguiente» y de video | No aplica | Se siguen cumpliendo |
| Volver de un corte de red | Banco de red | Hasta 25 s en notarlo | 2 s o menos |
| Tamaño del instalador | Archivo | Unos 49 MB que se bajan al instalar | 25 MB o menos |

**Regla:** una versión no se publica si empeora una meta más de un 10 %, salvo que el dueño apruebe cambiar la meta.

### El mínimo es la vara, no el techo

- **Nada se recorta para todos.** Ninguna función, animación o efecto se apaga por defecto para cumplir una meta. En un equipo más potente todo va encendido y rinde más.
- **Cada equipo se ajusta por lo que mide.** Manna rust mide al abrirse y mientras corre (cuadros perdidos, tiempo de cada cuadro, memoria libre) y ajusta solo lo que ese equipo no alcanza.
- **Cada ajuste tiene su medida y su aviso.** Ajustes dice qué está ajustado y por qué, y deja forzarlo.

| Qué puede ajustarse | Con todo encendido | Cuándo se ajusta en un equipo | Qué hace entonces |
| --- | --- | --- | --- |
| El video de fondo en el control | El control dibuja la proyección de fondo, con el video | Si la proyección pierde cuadros con los dos videos corriendo | El fondo del control pasa a la copia de vista previa (unos 360p, `server/modules/media/previews.js:7`) o a una imagen |
| Pestañas del navegador vivas | Todas las abiertas | Si la memoria libre baja de un umbral | Las que no se ven se descargan y se recargan al volver |
| El cristal desenfocado de la interfaz | Encendido | Si un cuadro de la interfaz tarda más de lo que da la pantalla | Fondo sólido |
| Una presentación con animaciones | DeckCraft la pasa animada | Si no mantiene la fluidez | Va como imágenes, como ya pasa cuando DeckCraft no contesta (`.claude/rules/arquitectura.md:61`) |
| Un video que el equipo no decodifica bien (4K, HEVC) | El original | Si la prueba de reproducción falla | La copia ligera, que ya existe (`.claude/rules/arquitectura.md:83`) |
| Conversiones y miniaturas | Con los núcleos que haya | Mientras algo suena | Ceden el paso, como en Manna web (`server/modules/media/convert.js:12-16`) |

- **Lo que va igual en todos,** porque no quita nada: las biblias se cargan cuando se usan; una lista nunca carga la imagen grande (`.claude/rules/web.md:90`); y el arranque no espera. Manna web, antes de abrir el puerto, revisa los programas del equipo (`server/app.js:162`, antes de `:166`) y busca otro Manna en la red (`server/app.js:130`); uno de esos programas tarda unos 9 s en Mac (`server/core/tools.js:313-314`). Manna rust muestra su ventana de inmediato y esas revisiones corren después.
- **Debajo del mínimo** Manna rust funciona con sus ajustes, pero sin metas garantizadas.
- **Cómo se comprueba que no recorta:** en un equipo más potente que el mínimo, la prueba exige que ningún ajuste esté activo.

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
| 4 | Un cuadro de texto que se ajusta a su contenido pisa al de al lado: las 2 graves (`docs/PLAN.md:837`) | Sin causa confirmada. Se pide ver la vista previa antes de proyectar (`docs/PLAN.md:849`) | Sigue abierto. Queda en la lista de conocidas, y la ficha lo avisa |
| 5 | Faltan letras: Aptos sale como otra, las viñetas con símbolo salen como punto (`docs/PLAN.md:840-841`) | Lee las letras del sistema y las de Office; avisa de las que faltan; las busca solas en tres repositorios libres (decisión 78); «Subir una letra» para las comerciales; no cuenta las que tienen una gemela de las mismas medidas ni los nombres que no son letras (`server/modules/slides/fuentes.js:45-56` y `:155-156`) | El mismo módulo en Rust, con sus pruebas (`test/fuentes.test.js:49`, `:67`, `:79` y `:110`) |
| 6 | Las letras de la nube de Microsoft que no están en ningún repositorio | Se le pedían a Office, convirtiendo una copia con PowerPoint (`.claude/rules/arquitectura.md:61`) | **Esto se pierde con PowerPoint.** Las que Office ya bajó se siguen leyendo de su carpeta; las demás, con «Subir una letra» o con su gemela |
| 7 | Las letras guardadas dentro, comprimidas (MicroType Express), no se dibujaban (`docs/PLAN.md:794`) | La copia de DeckCraft las lee en la proyección (S60). Las miniaturas no: las hace el DeckCraft original (S61, pendiente) | Se cierra S61: Manna rust convierte también con la copia, y así imágenes, miniaturas y proyección salen del mismo dibujante (decisión Q7) |
| 8 | La versión web no se podía manejar desde fuera ni decía por dónde iba (`docs/PLAN.md:861`) | Una copia propia con un puente: Manna le manda abrir, tecla, ir a y terminar, y ella dice listo y estado (decisión 65; `web/modules/slides/kind.js:34-53`) | Se reutiliza tal cual: es código de `web/` y de la copia. El servidor de Rust sirve su carpeta y sus tres rutas |
| 9 | «Siguiente» volvía atrás con la DeckCraft de verdad (`docs/ESTADO.md:131`) | La pantalla solo la lleva a otra diapositiva cuando llega otra cosa al aire (`.claude/rules/arquitectura.md:61`) | Pasa como caso del contrato |
| 10 | DeckCraft puede no contestar | A los 25 s sin noticias, va como imágenes; acercada, se ve la imagen (`.claude/rules/arquitectura.md:61`) | Igual |
| 11 | Los videos y audios de una presentación salen mudos (`docs/ESTADO.md:230`) | Sin resolver (S58). La salida propuesta era darle sonido a la copia, o PowerPoint en vivo | Sin PowerPoint, solo queda darle sonido a la copia. Entra en E6, o se deja el aviso de subir el video aparte (decisión Q8) |
| 12 | Keynote solo existe en Apple y el equipo es Windows (`docs/ESTADO.md:298`) | Un traductor propio a PowerPoint: lee el formato, escribe ya hecho lo que Keynote calcula al dibujar, dibuja los gráficos sencillos con formas, y lo demás sale de la miniatura con aviso (`server/modules/slides/keynote.js:146`, `:198` y `:270`) | Pasa a Rust con sus pruebas (`test/keynote.test.js:49`, `:87`, `:167` y `:194`): el mismo `.key` fabricado tiene que dar el mismo PowerPoint |
| 13 | De un Keynote no llegan las tablas, los efectos de las animaciones ni las transiciones (`docs/ESTADO.md:233`) | Pendiente (S63) | Sigue pendiente, igual que en Manna web |
| 14 | DeckCraft es joven y cambia mucho | Versión fija, que se sube a mano tras probar (`.claude/rules/servidor.md:24`) | Igual. El banco es la prueba para subirla |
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
- **Las 9 reales de la medición** vivían en `Presentaciones pruebas/`, fuera de git (`docs/PLAN.md:801`). **Hoy esa carpeta no está en la carpeta del proyecto** (mirado el 2026-12-03). El informe de esa medición también quedó fuera del repositorio (`docs/PLAN.md:836`).
- En `data/presentaciones/`, que tampoco está en git, hay 2 archivos `.pptx`.
- Puede que estén en el respaldo de la limpieza del 2026-11-08: ese disco no estaba conectado al mirar.
- Las de Keynote y las de las letras tampoco van al repositorio (`.claude/rules/pruebas.md:64`).
- **Lo que hace falta del dueño:** decir dónde quedaron, o conectar el disco del respaldo. No entregar otras.

### Qué se hace cuando una diapositiva falla

- **En el banco:** se guarda la diapositiva, se busca la causa (una letra, un tipo de forma, un ajuste de texto) y se arregla en la copia de DeckCraft o en el traductor. Si no tiene arreglo pronto, queda en la lista de conocidas, con su motivo.
- **En la iglesia:** Manna rust sabe lo que DeckCraft no pudo dibujar y las letras que faltan. La ficha de la presentación lo dice («las diapositivas 4 y 9 pueden verse distinto») y ofrece tres salidas: instalar las letras que faltan; subir el PDF y usar sus páginas en esas diapositivas; o proyectarla tal cual. **Nunca bloquea** (`CLAUDE.md:47`).

## 11. Los datos: se abren como están y se puede volver

- **Manna rust abre la carpeta de datos de Manna web 1.73.2 sin moverla ni convertirla.** Busca `carpetas.json` donde lo busca el instalador de Manna web (`instalacion/ordenar.mjs:61-85`) y usa las mismas carpetas de datos y de contenido.
- **Escribe los mismos archivos, con la misma forma,** y conserva los campos que no conoce. Lo nuevo (el historial del navegador, los ajustes por equipo) va en archivos nuevos, que Manna web no mira.
- **Antes de escribir por primera vez,** copia a `datos/respaldo-<fecha>/` todos los `.json` y `certificado/`, sin `media/`, `herramientas/` ni `tmp/`.
- **Se puede volver a Manna web:** basta abrir su icono, que sigue instalado. Lo comprueba una prueba de ida y vuelta en cada versión: Manna rust escribe, Manna web abre esos datos y no pierde nada, y al revés. Es el contrato C2.
- **Nunca corren las dos a la vez sobre los mismos datos.** Al abrirse, Manna rust busca un Manna con su mismo identificador, como hace Manna web (`server/app.js:67-79`), y pide cerrarlo. Al revés hay una trampa: el icono de Manna web, si encuentra un Manna con su identificador y otra huella, lo apaga sin PIN y abre el suyo (`server/app.js:83-89` y `:116`). Por eso, en Manna rust, apagar solo se acepta con la clave de ese arranque, que tiene la ventana principal.
- **`nv` no está en la 1.73.2:** su nube está en la 1.71.1 (medido). Antes de pasar esa iglesia a Manna rust, su equipo sube a la 1.73.2, o el contrato suma datos de ejemplo de su versión. Es la decisión Q4.

## 12. Versiones, firma y costos

### El dueño aprueba la versión de cada iglesia, sin servidor

- **Una lista en GitHub.** Un archivo, `versiones.json`, en la rama `app`, dice qué versión le toca a cada iglesia y cuál a las demás. Manna rust lo lee de GitHub, como Manna web lee `package.json` (`server/modules/system/versions.js:11`), al abrirse y cada hora.
- **Aprobar es editar ese archivo.** El dueño cambia la versión de una iglesia desde la página de GitHub. Queda la historia de quién aprobó qué y cuándo, sin costo.
- **Cada equipo dice quién es** con un nombre corto que se pone al instalar («nv», «central»). Sin nombre, recibe la versión de «las demás». Si la lista no nombra una versión para él, no recibe ninguna.
- **La lista solo elige; no puede colar nada.** Manna rust baja esa versión con el actualizador de Tauri, que exige la firma propia de Manna y no se puede apagar. Nunca baja de versión sola: volver atrás es un botón.
- **Las guardas de Manna web se conservan** (`.claude/rules/arquitectura.md:108`): se instala sola solo al abrirse y con nada al aire; si no, avisa y ofrece «Actualizar». En Windows el actualizador cierra el programa al instalar, así que nunca corre con algo al aire.
- **Sin internet no pasa nada:** sigue con la versión que tiene.

### Dos firmas distintas

- **La del actualizador** es de Manna, es gratis y es obligatoria: protege las actualizaciones.
- **La del sistema** es la que quita los avisos de Windows y de macOS al instalar. Es la que se busca gratis.

### Windows: SignPath Foundation

Firma gratis proyectos de código abierto. Según sus condiciones (página sin fecha, leída el 2026-12-03), pide:

- Licencia de código abierto aprobada por la OSI, sin doble licencia comercial. Manna cumple: AGPL-3.0.
- Nada propietario dentro del paquete, salvo bibliotecas del sistema.
- Proyecto mantenido, **ya publicado en la forma que se va a firmar** y documentado en su página de descargas. Primero tiene que existir una versión pública de Manna rust sin firmar.
- Para programas ejecutables, «cierta reputación comprobable». No dice cuánta: es el punto más incierto para un proyecto pequeño.
- Autenticación en dos pasos de todo el equipo, en SignPath y en el repositorio.
- Roles declarados: autores, revisores y aprobadores. **Cada versión se aprueba a mano.**
- El programa se compila desde el código de forma comprobable.
- Una página «Code signing policy» en el sitio del proyecto, con su mención, el equipo y una nota de privacidad.
- El nombre del producto igual al del proyecto, versiones coherentes y un desinstalador.
- **El editor que muestra Windows es SignPath Foundation**, no Manna ni su dueño. Encaja con un proyecto personal: no pide una entidad.

**Cuánto tarda:** SignPath no lo publica. Una guía de terceros habla de unos días; no lo pude confirmar. Su página de solicitud no mostró los campos del formulario.

### Mac: la iglesia, el dueño o nadie

**Qué pide la exención de Apple** (leída el 2026-12-03):

- Ser una entidad legal sin ánimo de lucro, reconocida por la autoridad de su región. Una persona no puede pedirla.
- No vender nada en sus apps.
- Se pide al inscribirse, o después, por quien es titular de la cuenta. Apple la revisa y puede pedir documentos.

**Qué pide inscribir una organización** (leída el 2026-12-03):

- Una entidad legal que pueda firmar contratos con Apple.
- Un número D-U-N-S. Las entidades sin ánimo de lucro no están exentas.
- Quien la inscribe queda como titular de la cuenta y tiene que tener autoridad legal para obligar a la organización.
- Un correo y un sitio web del dominio de la organización.

**¿Aplica en Colombia?** No lo pude confirmar. La página de Apple no trae lista de países. La última lista que encontré, de un artículo de terceros de 2023, tiene 13 países, y Colombia no está. Lo más probable es que no aplique. Se le pregunta a Apple antes de mover nada.

**Qué implica inscribir a la iglesia:**

- **La cuenta sería de la iglesia,** no del dueño. El titular es alguien con autoridad en ella, y la iglesia puede cambiarlo.
- **El firmante sería la iglesia.** El certificado lleva su nombre legal, y ese nombre queda en la firma de cada copia de Manna rust para Mac.
- **La iglesia firma los acuerdos con Apple** y responde ante Apple por lo que se firme con su certificado.
- **La firma depende de ella.** Si la iglesia retira la cuenta o cambia de parecer, Manna rust para Mac se queda sin firma.

**¿Es compatible con que Manna siga siendo del dueño?** Sí en lo legal: firmar no es ser el dueño del código. La licencia AGPL deja que cualquiera compile y distribuya Manna, y la iglesia sería quien distribuye la copia de Mac, como SignPath Foundation sería el editor en Windows. Pero tiene tres costos que no son de plata:

1. Una sola iglesia aparece como firmante de un programa que usan varias.
2. Esa iglesia responde por un proyecto que no es suyo.
3. El dueño pierde el control de la firma de Mac.

Si se elige, conviene un acuerdo escrito y corto entre el dueño y la iglesia: qué presta, para qué, y que puede retirarlo.

**Las alternativas:**

| Camino | Costo | Quién firma | Qué ve quien instala |
| --- | --- | --- | --- |
| **Sin cuenta de Apple:** firma propia, sin notarizar | Gratis | Nadie reconocido por Apple | El aviso, una vez, con los pasos explicados |
| **La iglesia, con la exención** | Gratis, si Apple confirma que aplica | La iglesia | Nada: abre sin aviso |
| **El dueño, como persona** | 99 USD al año: un costo nuevo, excepción a T3 | El nombre legal del dueño | Nada: abre sin aviso |

**Recomiendo el primero.** El equipo de la iglesia es Windows (`CLAUDE.md:54`), así que el aviso de Mac lo verán pocos. No cuesta, no compromete a la iglesia y deja la decisión abierta: se puede firmar después sin rehacer nada. Es la decisión P1.

### Si no se consigue ninguna firma

Manna rust funciona igual. Cambia lo que ve quien la instala la primera vez:

- **Windows:** «Windows protegió su PC» → «Más información» → «Ejecutar de todas formas», como hoy con Manna web (`README.md:104`). En un Windows 11 con Control inteligente de aplicaciones encendido, queda bloqueada y no se puede permitir una sola app: hay que apagarlo. Un antivirus puede desconfiar.
- **Mac:** va con una firma propia, gratuita, porque sin ninguna no corre en los Mac con procesador de Apple. Al abrirla, macOS dice que no pudo comprobarla. Se va a Ajustes del Sistema → Privacidad y seguridad → «Abrir igualmente», antes de una hora, con la contraseña de un administrador.
- **Las actualizaciones** no deberían repetir el aviso, porque las baja el propio programa y no un navegador. Sin comprobar.
- **Cómo se explica:** como hoy (`docs/PLAN.md:650`), con imágenes paso a paso en la página de descargas y en el manual de instalación de `manna-iglesia.es`, y con la huella del archivo publicada para comprobarlo.

### La cuenta de los costos

| Para qué | Con qué | Costo |
| --- | --- | --- |
| Compilar y probar en Windows y Mac | GitHub Actions, con los ejecutores normales | Gratis en repositorios públicos. Los ejecutores grandes sí se cobran: no se usan |
| Publicar instaladores y actualizaciones | Versiones de GitHub | Gratis |
| Aprobar versiones | Un archivo en el repositorio | Gratis |
| La página de descargas y los manuales | `manna-iglesia.es`, en Hostinger | Ya se paga |
| Firma en Windows | SignPath Foundation | Gratis, si aceptan |
| Firma en Mac | Firma propia, o la exención | Gratis |

## 13. Plan por fases

Las fases llevan la letra E. Cada una se aprueba aparte. Los tamaños son estimados. Nada de esto llega a una iglesia hasta E11.

### E1 · Prueba pequeña: las dudas que pueden tumbar el plan

**Las dudas:** ¿deja Google iniciar sesión dentro de Manna rust? ¿Aguantan varias vistas web en una ventana? ¿Proyecta la ventana del sistema como Chrome? ¿Cumple el equipo mínimo?

- **Qué se hace:** una app mínima de Tauri, desechable. Abre una ventana a pantalla completa con dos vistas hijas: `/control`, servido por Manna web como andamio, y una pestaña de navegador con perfil fijo. Abre la proyección en la segunda pantalla. Aparte, un servidor de Rust de juguete que sirve `web/`, un flujo de eventos y una orden, solo para medir el piso. Y la medición de Manna web.
- **Tamaño:** pequeño. Menos de 600 líneas, todas desechables.
- **Riesgo:** bajo. No se publica nada. Suena y se ve en el proyector: se hace fuera de un culto y con cuentas de prueba.
- **Dónde:** rama `prueba/app-nativa`, en una copia de `.claude/worktrees/`. El Mac de desarrollo, el Windows de pruebas con su segunda pantalla, con permiso explícito de quien lo usa, y el equipo mínimo.
- **Cómo se revierte:** se borran la rama y la copia, y se desinstala la app de prueba.
- **Hecho cuando** hay una tabla con sí, no o un número, por sistema:
  1. Google: los cinco pasos de la sección 5, y las ventanas emergentes de los dos tipos.
  2. WhatsApp Web: se vincula, y sigue vinculado tras reabrir.
  3. Dos vistas hijas en una ventana: cambian de tamaño con ella, reciben el teclado y no parpadean. Si no, el plan B.
  4. Una descarga llega a su carpeta y avisa.
  5. Pantalla completa en la principal y proyección en la segunda, las dos a la vez.
  6. Un himno suena en la proyección sin tocarla, y diez minutos de video corren sin saltos.
  7. La copia de DeckCraft pasa una presentación animada en la ventana del sistema; una capa con página transparente y el texto fijo se ven encima.
  8. Al cerrar o matar la app de prueba, a los 5 s no queda ningún proceso suyo.
  9. Cada meta de la sección 9, con Manna web, en el equipo mínimo.
  10. Las mismas medidas con la app de prueba y con el servidor de juguete.
  11. «Compartir una pestaña» (`web/modules/web/share.js:23` y `:34`) llega a la proyección desde la ventana principal, o se decide reemplazarla (Q6).
  12. Lo que ve quien instala sin firma, en un Windows y en un Mac limpios, paso a paso.
- **Siguiente paso:** con la tabla, el dueño decide P1 a P4 y P10.

### E2 · Las tres varas de medir, contra Manna web

- **Qué se hace:**
  - **El contrato C1,** la API y los eventos: el inventario de las 85 órdenes que entran y de sus rutas, y pruebas por HTTP que no importan nada del servidor. Arrancan Manna web desde la etiqueta `v1.73.2` y le hablan por su dirección. Los mensajes de error en español son parte del contrato, porque la interfaz los muestra tal cual (`.claude/rules/servidor.md:10`). Las 14 órdenes que no entran quedan marcadas «después», no borradas.
  - **El contrato C2,** los datos en disco (sección 11).
  - **El banco de red** (sección 8), corriendo contra Manna web.
  - **El banco de fidelidad** (sección 10): lo que Manna web da para cada presentación de prueba queda guardado como referencia.
  - Las pruebas en Chrome arrancan Node (`scripts/probar-chrome.mjs:251`): pasan a usar un solo arnés, que arranca Manna web o Manna rust.
- **Tamaño:** grande: es rehacer por fuera pruebas que hoy miran por dentro.
- **Riesgo:** bajo. Solo son pruebas.
- **Dónde:** rama `app`, y un flujo nuevo de GitHub para Windows y Mac.
- **Cómo se revierte:** `git revert`.
- **Hecho cuando:**
  - Las pruebas de C1 y C2 pasan contra Manna web en los dos sistemas.
  - Cambiar a propósito una respuesta hace fallar la prueba. Se ve fallar.
  - El banco de red dice cuánto tarda Manna web en cada caso de la sección 8.
  - El banco de fidelidad tiene guardado, por diapositiva, lo que da Manna web con las presentaciones inventadas y con las reales que aparezcan.
- **Siguiente paso:** E3.

### E3 · El primer culto en Manna rust: la Biblia, desde un celular

- **Qué se hace:**
  1. El programa con su servidor: estado, tiempo real, órdenes con permisos, sesiones, usuarios y PIN, almacén y tareas.
  2. El borde: puertos, `http` y `https`, `manna.local`, archivos por trozos y el QR.
  3. Ventana principal a pantalla completa y proyección en la segunda pantalla.
  4. El centro: proyección, orden del culto y capas.
  5. Los primeros tipos: Biblia (con búsqueda y citas), textos y tiempo.
  6. Abre los datos de Manna web (sección 11).
  7. Integración continua en Windows y Mac, con una prueba de humo del instalador.
- **Tamaño:** grande. Unas 5.900 líneas de las de Manna web.
- **Riesgo:** medio. Nada sale del equipo de desarrollo y del Windows de pruebas.
- **Dónde:** rama `app`.
- **Cómo se revierte:** `git revert` de cada parte.
- **Hecho cuando:**
  - Con los datos de Manna web, se arma un orden con pasajes y textos y se proyecta desde un celular con su PIN.
  - Las pruebas del contrato de esos módulos pasan contra Manna rust, y la lista de pendientes baja en esa medida.
  - Manna web vuelve a abrir esos datos sin perder nada.
  - Se cumplen las metas de arranque, de «Siguiente» y de memoria en el equipo mínimo.
- **Siguiente paso:** E4.

### E4 · La red local robusta

- **Qué se hace:** las once mejoras de la sección 8, con el banco de red como juez, y «un solo Manna a la vez» en la red.
- **Tamaño:** mediano.
- **Riesgo:** medio. Toca cómo entran los celulares y quién necesita PIN.
- **Dónde:** rama `app`.
- **Cómo se revierte:** `git revert` de cada mejora: van en commits separados.
- **Hecho cuando:**
  - Los nueve casos del banco de red pasan en Windows y en Mac.
  - La lista de equipos de verdad pasa en el Windows de pruebas, con dos celulares.
  - En un Windows limpio, tras instalar, un celular entra por la wifi sin que nadie toque el cortafuegos.
  - Quitar la clave de un solo uso hace que una orden se aplique dos veces. Se ve fallar.
- **Siguiente paso:** E5.

### E5 · Lo que suena: himnario, medios y páginas

- **Qué se hace:** el himnario (catálogo, letras, pista), los medios (imágenes, video y audio, conversión con ffmpeg, copias de vista previa, YouTube con yt-dlp) y las páginas web, con el catálogo de programas y su descarga con huella. Los ajustes por lo que mide cada equipo (sección 9).
- **Tamaño:** grande. Unas 3.400 líneas de las de Manna web.
- **Riesgo:** medio. Maneja programas externos y archivos grandes.
- **Dónde:** rama `app`.
- **Cómo se revierte:** `git revert` por módulo.
- **Hecho cuando:**
  - Un himno a 1080p corre en el equipo mínimo dentro de su meta de cuadros perdidos, con el control abierto.
  - En un equipo más potente, ningún ajuste está activo.
  - Una conversión no le quita cuadros a lo que suena.
  - Las pruebas del contrato de esos módulos pasan contra Manna rust.
- **Siguiente paso:** E6.

### E6 · Las presentaciones, con DeckCraft

- **Qué se hace:** los 16 obstáculos de la sección 10, cada uno con su prueba: convertir con DeckCraft, pasar con animaciones por el puente, las letras (buscar, instalar y subir), el traductor de Keynote y el aviso de las diapositivas dudosas con sus tres salidas.
- **Tamaño:** grande. Unas 2.400 líneas de las de Manna web, sin PowerPoint.
- **Riesgo:** alto: es donde una presentación de último momento puede salir mal en pleno culto.
- **Dónde:** rama `app`, y la copia de DeckCraft si hay que arreglar allí.
- **Cómo se revierte:** `git revert`. Una presentación ya convertida sigue siendo sus imágenes.
- **Hecho cuando:**
  - Con cada presentación del banco, Manna rust da lo mismo que Manna web, diapositiva por diapositiva.
  - Un Keynote fabricado da el mismo PowerPoint que da Manna web.
  - Una presentación con una letra que falta lo dice en su ficha y se puede proyectar igual.
  - En el equipo mínimo, una presentación animada va fluida.
  - La lista de graves no creció, y el dueño la revisó.
- **Siguiente paso:** E7. Con E6, Manna rust ya hace un culto completo.

### E7 · El navegador integrado

- **Qué se hace:** el módulo del navegador, con sus reglas de seguridad (sección 5): pestañas, direcciones, historial, descargas, «Importar» y «Cerrar todas las sesiones».
- **Tamaño:** grande.
- **Riesgo:** alto. Entra contenido de internet a la misma ventana del culto, con cuentas de cualquier persona, y Google puede cambiar su trato cuando quiera.
- **Dónde:** rama `app`. Se puede adelantar en paralelo desde E3, con Manna web como andamio.
- **Cómo se revierte:** el módulo se oculta con un ajuste y se quita con `git revert`. Revertir ofrece borrar el perfil del navegador, con sus sesiones.
- **Hecho cuando:**
  - Una prueba falla si aparece `invoke_handler` sin manifiesto, si Tauri es anterior a la 2.12.0 o si una capacidad nombra las vistas del navegador.
  - Desde una pestaña, una orden a Manna recibe 403.
  - Una petición desde 127.0.0.1 con `Host: otro.ejemplo` no es el equipo principal.
  - «Cerrar todas las sesiones» deja el perfil sin cookies ni historial.
  - Las sesiones de WhatsApp Web y, si E1 lo permitió, de Google sobreviven a reiniciar el equipo.
  - En el equipo mínimo, con tres pestañas abiertas, se siguen cumpliendo las metas de «Siguiente» y de video.
- **Siguiente paso:** E8.

### E8 · El explorador de archivos y los dispositivos

- **Qué se hace:** las dos piezas de la sección 6, con la importación y las miniaturas hechas en el equipo.
- **Tamaño:** mediano.
- **Riesgo:** alto: da a la interfaz una puerta a los archivos del equipo.
- **Dónde:** rama `app`. Se puede adelantar en paralelo desde E5.
- **Cómo se revierte:** `git revert`. Lo importado queda en Medios, como cualquier subida.
- **Hecho cuando:**
  - Conectar y quitar una memoria se ve en menos de 3 s, en los dos sistemas.
  - Desde un celular con el PIN del administrador, las órdenes del explorador responden 403, y no recibe lugares ni dispositivos.
  - Importar veinte fotos y un video de una memoria deja las fichas en Medios, y la memoria se puede quitar.
  - En Mac, cada permiso se pide una vez, con su frase.
- **Siguiente paso:** E9.

### E9 · Las fases 54 a 58, dentro de Manna rust

- **Qué se hace:** distribución y diseño por función, movimiento, accesibilidad y textos, simplificar y poner los documentos al día, y el cierre en equipos de verdad (`docs/PLAN.md:178-182`), sobre las mismas pantallas de `web/`.
- **Tamaño:** grande. Cada una conserva su tamaño del plan actual.
- **Riesgo:** medio. Cambia lo que se ve, no los datos.
- **Dónde:** rama `app`. Lo que no dependa de un módulo pendiente puede empezar desde E3.
- **Cómo se revierte:** `git revert` por pantalla.
- **Hecho cuando:** cada una cumple su propio criterio del plan actual, y la auditoría de pantallas y la prueba en Chrome pasan contra Manna rust.
- **Siguiente paso:** E10.

### E10 · Instalador, firma y versiones aprobadas

- **Qué se hace:**
  - El instalador de Windows y el de Mac, con otro nombre de carpeta que el de Manna web: el de Tauri usa por defecto `%LOCALAPPDATA%\<nombre>`, y `%LOCALAPPDATA%\Manna` es donde hoy pueden estar el programa y los datos de Manna web (`instalacion/windows/instalar.ps1:27`).
  - La regla del cortafuegos al instalar (Q2).
  - El actualizador con su firma y la lista de versiones aprobadas (sección 12).
  - Una primera versión pública sin firmar, que no se marca como la última, y con ella la solicitud a SignPath.
  - La página de descargas con los avisos explicados.
- **Tamaño:** mediano en trabajo y largo en calendario: la solicitud de firma no tiene plazo publicado.
- **Riesgo:** alto: identidad y claves en un repositorio público. Una versión publicada no se recoge con borrarla (`docs/odd.md:7`).
- **Dónde:** el flujo de GitHub. La primera versión solo la recibe el Windows de pruebas, porque la lista no nombra a nadie más.
- **Cómo se revierte:** se quita la versión de la lista y nadie más la recibe. Un equipo vuelve a la anterior con un botón. Un certificado filtrado se revoca con quien lo emitió: eso no lo deshace git. Si se pierde la clave del actualizador, los equipos instalados no aceptan más actualizaciones: se guarda también fuera de GitHub.
- **Hecho cuando:**
  - Un equipo que la lista no nombra no recibe nada. Se ve.
  - El Windows de pruebas pasa a la versión que el dueño aprobó para él y vuelve a la anterior con un botón.
  - Con algo al aire, una versión nueva no cierra el programa. Se ve fallar quitando la guarda.
  - Un paquete con la firma dañada se rechaza. Se ve fallar.
  - Las portadas de la nube siguen entregando Manna web 1.73.2.
- **Siguiente paso:** E11.

### E11 · Piloto y paso de las iglesias

- **Qué se hace:** pasar, en orden, el Windows de pruebas, `central` y `nv`. Manna rust abre los datos donde están, tras el respaldo de la sección 11. El icono de Manna web se queda instalado, como vuelta atrás. Al pasar, esa iglesia deja de sincronizar con su nube y de preparar desde casa, hasta que eso se retome (sección 16).
- **Tamaño:** mediano.
- **Riesgo:** alto: los datos de cada iglesia y su culto (`docs/odd.md:6` y `:9`).
- **Dónde:** cada equipo, con el dueño. Nunca antes de un culto.
- **Cómo se revierte:** se cierra Manna rust y se abre el icono de Manna web, que abre los mismos datos. Queda el respaldo.
- **Hecho cuando**, en cada equipo:
  - Están sus usuarios, sus órdenes, sus medios y sus presentaciones.
  - Un celular entra por la wifi y maneja un culto entero.
  - Con algo al aire, abrir el icono de Manna web no apaga Manna rust.
  - Pasaron dos cultos sin volver a Manna web.
- **Siguiente paso:** lo de la sección 16, cuando el dueño lo decida.

## 14. Decisiones que le quedan al dueño

| # | Decisión | Opciones | Recomiendo | Cuándo |
| --- | --- | --- | --- | --- |
| P1 | Firma en Mac | Sin cuenta de Apple, con firma propia y el aviso explicado; la iglesia, con la exención, si Apple confirma que aplica en Colombia; o el dueño como persona, por 99 USD al año | Sin cuenta de Apple (sección 12) | Con la tabla de E1 |
| P2 | Firma en Windows | SignPath Foundation, con sus condiciones: el editor que se ve es SignPath, cada versión se aprueba a mano y todos usan dos pasos; o salir sin firmar. Lo de pago queda fuera por T3 | SignPath | Con la tabla de E1 |
| P3 | El motor del navegador en Mac | WKWebView, que no es Chromium; o CEF, en alfa, solo con Tauri 3 y unos 200 MB más | WKWebView: el equipo de la iglesia es Windows | Con la tabla de E1 |
| P4 | Si Google bloquea el ingreso dentro de Manna rust | Abrir Google en un Chrome o Edge aparte con perfil de Manna; o dejar Google fuera | El Chrome aparte | Con la tabla de E1 |
| P10 | Las metas | Aprobar las de la sección 9 o corregirlas | Decidir con las medidas | Con la tabla de E1 |
| Q2 | La regla del cortafuegos | Que el instalador pida permiso de administrador una vez y la cree; o depender del aviso de Windows, como Manna web | Que la cree el instalador | Antes de E10 |
| Q4 | `nv`, que está en la 1.71.1 | Subirla a la 1.73.2 antes de su paso a Manna rust; o sumar al contrato datos de la 1.71.1 | Subirla a la 1.73.2 | Antes de E11 |
| Q5 | Los usuarios de una iglesia que estaba emparejada | En Manna web los maneja su nube. En Manna rust: que se cambien en el equipo, sabiendo que al retomar la nube habrá que juntar las dos listas; o que queden fijos | Que se cambien en el equipo | Antes de E3 |
| Q6 | «Compartir una pestaña» | Mantenerla; cambiarla por «mandar esta pestaña al proyector» desde el navegador integrado; o quitarla | Cambiarla, si E1 muestra que la de hoy no funciona en la ventana del sistema | Con la tabla de E1 |
| Q7 | Convertir también con la copia de DeckCraft | Hoy convierte el DeckCraft original, aprobado en la decisión 51 como «de su página de GitHub», y la copia solo pasa las animaciones. Usar la copia para todo cierra S61 | Usar la copia para todo | Antes de E6 |
| Q8 | El sonido de los videos dentro de una presentación (S58) | Dárselo a la copia de DeckCraft en E6; o dejar el aviso de subir el video aparte a Medios | Dárselo en E6: sin PowerPoint no queda otra salida | Antes de E6 |

### Lo que tiene que entregar el dueño

1. **Presentaciones:** ninguna nueva. Decir dónde quedaron las reales de las mediciones, o conectar el disco del respaldo (sección 10).
2. **El equipo mínimo:** uno de verdad con esas características, para medir en E1 y antes de cada versión.
3. **Para SignPath:** dos pasos activados en GitHub; quién es autor, quién revisa y quién aprueba; y su visto bueno a la página de política de firma y de privacidad.
4. **Para Apple, solo si elige a la iglesia:** su nombre legal, el documento que la reconoce, su número D-U-N-S, un correo y un sitio de su dominio, y quién sería el titular.
5. **Para E1:** una cuenta de Google y un número de WhatsApp de prueba, y permiso para usar el Windows de pruebas con su segunda pantalla.
6. **Para el contrato C2:** una copia de los datos de `pruebas`, que se usa solo en el equipo de desarrollo y nunca va al repositorio.

## 15. Lo que no conviene hacer

- **Desarrollar Manna rust en `main`,** o marcar una versión suya como la última de GitHub (sección 2).
- **Llevar algo a una iglesia antes de E11.**
- **Empezar a pasar módulos sin las tres varas de medir.** Sin ellas no hay cómo saber si Manna rust hace lo mismo que Manna web.
- **Recortar para todos lo que solo le cuesta al equipo mínimo.**
- **Guardar órdenes para mandarlas al volver la red.** Un «Siguiente» tardío es peor que uno perdido.
- **Mover o convertir los datos,** o escribir en un archivo que Manna web conoce algo que ella no entienda.
- **Pedir presentaciones nuevas,** prometer fidelidad o bloquear una presentación porque falla el banco.
- **Meter PowerPoint por otro lado,** por ejemplo para sacar las letras que faltan.
- **Pagar por algo:** ejecutores grandes de GitHub, un certificado comercial o un servicio de firma.
- **Inscribir a la iglesia en Apple sin un acuerdo escrito,** o antes de que Apple confirme la exención.
- **Disfrazar el navegador para saltarse a Google.**
- **Darles órdenes nativas a las vistas del navegador,** o compartir su perfil con la interfaz.
- **Abrir el explorador de archivos a la red.**
- **Reescribir `web/` o meterle un framework.** La decisión es reutilizarla, y los celulares la cargan por la red.
- **Usar CEF en Windows.** WebView2 ya es Chromium.
- **Bloquear el equipo en modo quiosco.**
- **Guardar claves de firma en el repositorio,** o tener la del actualizador solo en GitHub.

## 16. Después: lo que sale de este plan y lo que queda preparado

No son fases de este plan. Se retoman cuando el dueño lo decida.

- **Sincronizar con la nube** y **preparar desde casa.**
- **La conexión por internet** con el túnel de Cloudflare.
- **R2** (el himnario y las biblias de la nube) y **las copias en Drive.**
- **El superadministrador.**
- **La app nativa de los celulares.**
- **Congelar la nube** y subir `central` y `nv` a la 1.73.2, que era la fase E0 del plan anterior. Solo queda lo que pida Q4.

### Lo que se deja preparado, para que volver no cueste rehacer Manna rust

1. **Los identificadores no cambian:** el de cada instalación (`ajustes.json`), los de usuarios, órdenes, elementos, textos y medios, los nombres de las órdenes y de los tipos de contenido, y la forma del `data` de cada tipo.
2. **Las marcas de tiempo se siguen escribiendo:** la hora del último cambio de cada ficha y lo borrado con su hora, en órdenes, textos y favoritos (`.claude/rules/arquitectura.md:110`). Sin nube nadie las lee, pero con ellas juntar después es posible.
3. **El sello del PIN es el de Manna web** (`server/core/users.js:11` y `:14`).
4. **Los archivos de la nube en los datos no se tocan:** la clave del equipo, la del túnel y la lista del contenido.
5. **Salir a internet pasa por una sola puerta,** con su lista de destinos. Volver a la nube es añadir un destino, con la aprobación del dueño.
6. **Las 14 órdenes que no entran quedan en el inventario,** marcadas «después». Esa lista es la tarea pendiente.
7. **Los archivos de datos se escriben con el mismo orden de campos** que hoy.

### Lo que habrá que respetar al volver a la nube

Mientras la nube siga en su versión de hoy, hablar con ella exige esto. No se construye ahora:

1. **El idioma de la sincronización.** `PROTOCOL = 1` (`server/modules/cloud/index.js:38`). Con otro número, la nube responde 409 (`:218`).
2. **La huella de las listas.** Las dos partes comparan `hash(JSON.stringify(...))` (`server/modules/cloud/index.js:65-67` y `:591`). Rust tendría que escribir el mismo JSON, byte por byte.
3. **Cómo se juntan dos versiones de lo mismo** (`mergeSets`, `server/core/sync.js:16`).
4. **Los 13 pares de ruta y método** que el equipo le pide a su nube, con sus cabeceras (`server/modules/cloud/index.js:386` y `:539`).
5. **El nombre de los instaladores** que baja la portada, y el código de emparejar en ese nombre (`server/modules/cloud/index.js:34`, `:121-122` y `:140`).
6. **Las funciones y los tipos que la nube conoce.** Un tipo nuevo sí puede viajar: la nube no quita del orden lo que no conoce (`server/modules/order/index.js:406-407`). Sin probar.

## 17. Lo que no se pudo comprobar

- **Nada se ejecutó**, salvo leer `GET /api/ping` de los cuatro sitios. No hay medidas de arranque, memoria ni latencia, ni nada en el equipo mínimo.
- **Si Google deja iniciar sesión en WebView2 o en WKWebView hoy.** La política dice que puede impedirlo; el resultado real lo da E1.
- **Si las vistas hijas de Tauri 2.13 son estables.** Hay fallos abiertos, del grupo `unstable`: letras dobles en macOS (#8705), flechas que escriben caracteres raros en macOS (#10194) y posición fija con `auto_resize` (#9611).
- **Si la exención de Apple aplica en Colombia,** y cuánto tarda SignPath o si aceptaría un proyecto pequeño.
- **Dónde están las presentaciones reales de las mediciones:** no están en la carpeta del proyecto, y el disco del respaldo no estaba conectado.
- **Si Manna rust y Manna web dan la misma imagen por diapositiva** con el mismo DeckCraft: es lo esperable, y lo comprueba E6.
- **Si la copia de DeckCraft se puede compilar también como programa de órdenes** para Windows y Mac, que es lo que pide cerrar S61.
- **Si las actualizaciones sin firma del sistema repiten el aviso,** y si una firma propia conserva los permisos de macOS entre versiones.
- **Cómo trata el cortafuegos de macOS a una app sin notarizar.**
- **Cuánta batería gasta en un celular** el latido más corto y el video que mantiene la pantalla encendida.
- **En qué versión está el equipo de `nv`:** se midió su nube, no su equipo.
- La nota del segundo cerebro del proyecto no se leyó.

## Fuentes

Leídas el 2026-12-02 y el 2026-12-03.

- Versiones de Tauri: `tauri` 2.13.0 (2026-11-28), `wry` 0.58.2 (2026-11-26), `tao` 0.38.0 (2026-11-24). https://v2.tauri.app/release/
- Vistas hijas, solo con `unstable`, y sus funciones (`on_download`, `on_new_window`, `data_directory`, `profile_identifier`: macOS 14 o más nuevo y WebView2 101 o más nuevo), en tauri 2.13.0: https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html
- Ventana con dueña (`WebviewWindowBuilder::parent`: en Windows, ventana con dueño; en macOS, ventana hija): https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewWindowBuilder.html#method.parent
- Ventanas emergentes (`NewWindowResponse`): https://docs.rs/tauri/2.13.0/tauri/webview/enum.NewWindowResponse.html · WebView2, `NewWindowRequested` (2026-10-19): https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2newwindowrequestedeventargs
- Contraseñas en WebView2, `IsPasswordAutosaveEnabled` (2026-10-19): https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4
- Fallo de `add_child` en la 2.0.5: https://github.com/tauri-apps/tauri/issues/11452
- Fallos abiertos de las vistas hijas, con la etiqueta «scope: unstable flag», abiertos al 2026-12-02: https://github.com/tauri-apps/tauri/issues/8705 · https://github.com/tauri-apps/tauri/issues/10194 · https://github.com/tauri-apps/tauri/issues/9611
- Permisos por ventana en Tauri, y las órdenes de `invoke_handler`, que valen en todas las ventanas sin `AppManifest::commands`: https://v2.tauri.app/security/capabilities/ · Rechazo de las órdenes propias desde un origen remoto (PR 15266, fusionado el 2026-05-04; en la 2.12.0 y la 2.13.0, `crates/tauri/src/webview/mod.rs:2234` de la etiqueta tauri-v2.13.0): https://github.com/tauri-apps/tauri/pull/15266
- Actualizador (actualizada el 2026-11-25: la firma es obligatoria; en Windows cierra la app al instalar), firma en Mac (firma propia con `-`; con cuenta gratuita no se notariza) y en Windows (Control inteligente de aplicaciones), instalador de Windows (`downloadBootstrapper` por defecto; `offlineInstaller`, unos 127 MB): https://v2.tauri.app/plugin/updater/ · https://v2.tauri.app/distribute/sign/macos/ · https://v2.tauri.app/distribute/sign/windows/ · https://v2.tauri.app/distribute/windows-installer/
- Desinstalador NSIS y la casilla de borrar los datos: `crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi:647-663` de la etiqueta tauri-v2.13.0
- Pantalla completa en la segunda pantalla: issue de macOS, cerrado el 2026-04-30 con el PR 15250, en tauri 2.11.0: https://github.com/tauri-apps/tauri/issues/12167 · https://github.com/tauri-apps/tauri/pull/15250 · issue de Windows, abierto: https://github.com/tauri-apps/tauri/issues/11307
- CEF en Tauri: `tauri-runtime-cef` 3.0.0-alpha.7 (2026-11-06), solo con Tauri 3: https://crates.io/api/v1/crates/tauri-runtime-cef · paquete `cef` 158.0.0+158.0.6 (2026-11-27): https://crates.io/api/v1/crates/cef
- Google, navegadores desde los que puede impedir el ingreso, CEF entre ellos (sin fecha; pie de 2026): https://support.google.com/accounts/answer/7675428
- Google, bloqueo de OAuth en vistas web integradas (2021-06-29): https://developers.googleblog.com/en/upcoming-security-changes-to-googles-oauth-20-authorization-endpoint-in-embedded-webviews/
- WhatsApp, navegadores compatibles («About supported browsers», abierta el 2026-12-02): https://faq.whatsapp.com/803865374003522/?locale=en_US
- WebView2, carpeta de datos del usuario (2026-06-26): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder · distribución del runtime: viene con Windows 11 y está en la gran mayoría de los Windows 10 (actualizada el 2026-10-02): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution
- Permisos de macOS en `Info.plist` (las cinco claves, desde macOS 10.15): https://developer.apple.com/documentation/bundleresources/information-property-list/nsremovablevolumesusagedescription
- `sysinfo` 0.40.5: https://docs.rs/sysinfo/latest/sysinfo/struct.Disk.html · `objc2-disk-arbitration` 0.3.2: https://docs.rs/crate/objc2-disk-arbitration/0.3.2
- Avisos de dispositivos en Windows: https://learn.microsoft.com/en-us/windows/win32/devio/registering-for-device-notification
- Paquetes para el servidor: `axum` 0.8.9 (2026-04-14), `mdns-sd` 0.22.1 (2026-12-02), `rcgen` 0.14.10 (2026-08-28), `serde_json` 1.0.154. https://docs.rs/
- La copia de DeckCraft: pública, Apache 2.0, con las versiones `manna-web-0.12.0-2` y `manna-web-0.12.0-3` (leído con `gh` el 2026-12-03): https://github.com/delosriosmedia/deckcraft
- SignPath Foundation, condiciones (sin fecha; leída el 2026-12-03): https://signpath.org/terms · su página de solicitud no mostró el formulario: https://signpath.org/apply
- Apple, exención de la cuota (sin lista de países; leída el 2026-12-03): https://developer.apple.com/help/account/membership/fee-waivers/ · inscripción de una organización (D-U-N-S, autoridad legal, dominio; leída el 2026-12-03): https://developer.apple.com/programs/enroll/ · la lista de 13 países, de un artículo de ayuda de terceros de 2023: https://bfac.freshdesk.com/support/solutions/articles/151000168543-apple-developer-program-membership-fee-waivers
- Abrir en Mac una app que Apple no comprobó («Abrir igualmente», antes de una hora): https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac
- GitHub Actions, gratis en repositorios públicos con ejecutores normales (sin fecha; leída el 2026-12-03): https://docs.github.com/en/billing/managing-billing-for-your-products/about-billing-for-github-actions
- Azure Artifact Signing, de pago y sin Colombia (2026-05-21, actualizada el 2026-11-20): https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
