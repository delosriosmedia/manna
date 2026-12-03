# Prueba E1: resultados

Fase E1 de `docs/plan-escritorio-rust.md` (sección 13). Parte de Mac hecha el 2026-12-03 en el Mac de desarrollo: **Mac M3 Pro**, 18 GB, macOS 27.2.1, sin pantalla externa. No es el equipo mínimo (sección 9): sus números sirven para comparar Manna web con la app de prueba en el mismo equipo, no para las metas.

**Versiones:** rustc y cargo 1.100.1 (estable, por rustup) · `tauri` 2.13.0 (con `unstable`) · `tauri-build` 2.8.0 · `tauri-cli` 2.13.0 (npm) · `wry` 0.58.2 · `tao` 0.38.0 · `axum` 0.8.9 · `tokio` 1.54.1 · `tower-http` 0.6.11 · Node.js 26.13.0 con Manna web 1.73.2.

**Cómo se midió:** `node prueba-e1/medir.mjs` (arranque y memoria, tres veces cada uno, mediana). La app se abre con `open`, como desde el Finder, y en ventana, sin tomar el foco. La memoria es la del Monitor de Actividad (`phys_footprint`). Los procesos de WebKit se le cuentan a la app por su «proceso responsable». Manna web se midió con un Chrome sin ventana y con perfil temporal, con `/control` y `/proyeccion` abiertos. «En frío» es el primer arranque de cada vez, no tras reiniciar el Mac.

## Los 12 puntos

| # | Qué | Mac | Windows |
| --- | --- | --- | --- |
| 1 | Google: los cinco pasos de la sección 5 y las ventanas emergentes de los dos tipos | pendiente (manual) | pendiente |
| 2 | WhatsApp Web: se vincula y sigue vinculado tras reabrir | pendiente (manual) | pendiente |
| 3 | Dos vistas hijas en una ventana: cambian de tamaño, reciben el teclado, no parpadean | **Sí, plan A**: las tres vistas (control, barra y pestaña) toman su tamaño exacto en 1280×800, 1000×700 y 1440×900. Teclado y parpadeo: pendiente (manual) | pendiente |
| 4 | Una descarga llega a su carpeta y avisa | **Sí**: un `.pptx` de 200 KB llega completo a la carpeta de la prueba y la barra lo avisa. En Mac el aviso llega sin la ruta del archivo (tauri 2.13) | pendiente |
| 5 | Pantalla completa en la principal y proyección en la segunda, a la vez | pendiente (manual). Sin pantalla externa, la app no abre la proyección y lo dice; en una ventana de prueba, la proyección abre y carga `/proyeccion` | pendiente |
| 6 | Un himno suena sin tocar la proyección; 10 min de video sin saltos | pendiente (manual) | pendiente |
| 7 | DeckCraft anima en la ventana del sistema; capa transparente y texto fijo encima | pendiente (manual) | pendiente |
| 8 | Al cerrar o matar la app, a los 5 s no queda ningún proceso suyo | **Sí**: 0 procesos al cerrarla (4 veces) y 0 al matarla (2 veces). Cuenta la app, los dos procesos de Node de Manna web y los 9 o 10 de WebKit | pendiente |
| 9 | Las metas de la sección 9 con Manna web, en el equipo mínimo | pendiente (equipo mínimo). En Mac M3 Pro: arranque y memoria, abajo | pendiente |
| 10 | Las mismas medidas con la app de prueba y el servidor de juguete | En Mac M3 Pro: arranque, memoria y tamaño, abajo | pendiente |
| 11 | «Compartir una pestaña» llega a la proyección desde la ventana principal | pendiente (manual) | pendiente |
| 12 | Lo que ve quien abre la app sin firma | **En parte**, abajo. Falta abrirla en un Mac limpio | pendiente |

## Medidas en Mac M3 Pro (puntos 9 y 10)

| Meta (sección 9) | Manna web | App de prueba | Servidor de juguete |
| --- | --- | --- | --- |
| Ventana visible tras el clic | No tiene ventana propia: abre el navegador cuando su puerto contesta, a los **1,7 s** (más lo que tarde el navegador, sin medir) | **0,73 s** (0,50 a 0,85 s) | No aplica |
| Control usable, en frío | **1,76 s** (1,75 a 1,96 s) | **2,24 s** (1,97 a 2,24 s). Lo marca Manna web, que abre su puerto a los 1,8 a 2,0 s. Dos arranques de 17 tardaron 39 s y 59 s (ver «Hallazgos») | No aplica |
| Memoria en reposo, con control y proyección | **464 MB**: servidor 58 MB y Chrome sin ventana 406 MB (15 procesos) | **225 MB**: app 31 MB, WebKit 140 MB (10 procesos; también la barra y la pestaña) y Manna web de andamio 54 MB (2 procesos de Node) | No aplica |
| Memoria del servidor, sin las vistas | **58 MB** (Node) | El andamio es Manna web: 54 MB | **2 MB** |
| Arranque del servidor | **1,65 s** hasta abrir el puerto | No aplica | **28 ms** hasta servir `control.html` |
| Tamaño | Unos 49 MB que se bajan al instalar (sección 9) | `.app` sin firmar: **3,9 MB**; comprimida en `.zip`: **2,2 MB**. Windows: pendiente (el artefacto lo dirá) | Ejecutable de 0,8 MB |
| «Siguiente», video, procesador, Biblia, red | Sin medir (no entran en esta parte) | Sin medir | Una orden vuelve como evento por el flujo en **0,65 ms** (percentil 95, 50 órdenes) |

Lo que no se puede comparar tal cual: el Chrome sin ventana gasta menos que uno con ventana, y la app lleva dentro a Manna web como andamio. Manna rust no tendrá ese andamio: el servidor de Rust ocupa unos 2 MB más su estado.

## Lo que ve quien abre la app sin firma en Mac (punto 12)

- **Sin identidad de firma, Tauri deja el paquete mal firmado.** Solo el ejecutable lleva la firma automática del enlazador, y el paquete no cuadra con ella: `codesign` y `syspolicy_check` dicen «code has no resources but signature indicates they must be present». Bajada de internet, lo más probable es que macOS la dé por **dañada**, que es peor que «no se pudo verificar». No lo abrí para comprobarlo: saldría un aviso en la pantalla del dueño.
- **Con `"signingIdentity": "-"`** (ya puesto en `app/tauri.conf.json`) la firma propia queda válida (`codesign --verify --deep --strict`). Con la marca de «descargado de internet», Gatekeeper la rechaza por no estar notarizada (`spctl`: rejected), como prevé la sección 12. Lo esperado es el aviso «no se pudo verificar» y «Abrir igualmente» en Privacidad y seguridad. Sin comprobar en un Mac limpio.

## Hallazgos

1. **La barra de título tapa las vistas hijas en Mac.** Con el estilo por defecto de Tauri (`Visible`), el contenido empieza debajo de la barra de título: las vistas pegadas arriba quedaban tapadas 32 px (la barra de la pestaña tenía 8 px útiles de 40). Con `TitleBarStyle::Transparent` el contenido empieza debajo de la barra y todo mide lo que debe (`app/src/main.rs`).
2. **Dos arranques lentos de 17: era el permiso de la carpeta Documentos** (causa confirmada después, en el registro de `tccd`). Manna web tardó 39 s y 59 s en abrir su puerto, cuando lo normal son 2 s. El Node de Manna web lee su carpeta, que está en `~/Documents`, y macOS le pide el permiso a la app que lo abrió («Manna E1 quiere acceder a archivos de la carpeta Documentos»). El servidor espera hasta que alguien contesta. Coincide con los avisos de las 07:41, 07:43 y 07:50. **Vuelve a preguntarlo con cada compilación**, porque la firma propia cambia (la sección 6 lo preveía «sin comprobar»: ahora está comprobado). Para Manna rust: la carpeta de la app fuera de Documentos, y pedir el permiso una vez, con su frase, cuando se usen Documentos.
3. **El video suena sin un toque.** Según el código de `wry` 0.58.2, por defecto WKWebView no pide un gesto para reproducir (`src/wkwebview/mod.rs:434-438`) y WebView2 arranca con `--autoplay-policy=no-user-gesture-required` (`src/webview2/mod.rs:349-350`). Tauri no lo cambia. Lo confirma el punto 6.
4. **El perfil fijo queda aparte.** Las sesiones de la pestaña viven en `~/Library/WebKit/es.manna-iglesia.prueba-e1/WebsiteDataStore/<id>`, separadas de las de la interfaz (`WebsiteData`).
5. **Sin órdenes nativas.** La app no registra `invoke_handler`: la barra y las medidas hablan con Rust navegando a `*.invalid`, y Rust cancela esa navegación.

## Lo que no se hizo

- Los puntos manuales (`SESION-MANUAL.md`), toda la columna de Windows y las medidas en el equipo mínimo.
- En E1 no se aplica la regla 3 de seguridad de la sección 5 (la pestaña no puede navegar a `127.0.0.1`), porque la prueba de descarga la necesita.
- La ventana emergente de ingreso va con bordes. La sección 5 la pide sin bordes; aquí se deja así para poder cerrarla a mano.

## Sesión manual en el Mac (2026-12-03, con el dueño; pantalla externa de 1920 × 1200)

| Punto | Resultado |
| --- | --- |
| 5 · Pantalla completa y proyección | **Sí.** La ventana principal ocupa la pantalla del Mac y la proyección la externa, a la vez, sin Escritorios aparte. Un versículo proyectado se ve en la externa. Control usable a los 2,7 s |
| 6 · Himno y video | **No cumple.** El dueño vio el himno «a tirones». `cuadros`: 143 perdidos de 6446 (2,2 %; la meta es menos de 0,5 %), con dos videos a la vez (el control y la proyección). Falta medir lo mismo con Manna web en Chrome en este Mac, y en Windows |
| 4 · Enlace `target=_blank` y descarga | La app sí los atrapa (`emergente_a_pestana` en el registro), pero no cargan: desde esta red no contestan `www.wikipedia.org` ni `github.com` (también fallan con `curl`). Repetir con otra red o con otros sitios |
| 2 · WhatsApp Web | Sin `--ua-safari` dice que necesita Safari 15 o más nuevo, como preveía la sección 5 |

**Observación del dueño sobre la distribución.** Con la pestaña del navegador al lado, el control queda angosto y se desaprovecha el espacio. Alternativas: **A**, rediseñar la vista angosta del control en el computador; **B**, que el navegador ocupe toda la ventana y se pase de uno a otro con un botón (nunca la pantalla partida); o las dos. Va al plan como decisión de E7.
| 2 · WhatsApp Web | **Sí, con `--ua-safari`.** Se vinculó y funciona. La descarga de una imagen llegó completa a `descargas/` con su nombre («WhatsApp Image … .jpeg»); la barra dice «Descargado: blob:…» en vez del nombre del archivo (arreglo de la barra de prueba, no del motor). La insignia «Más de 99» del icono de chats se sale de su círculo |
| 1 · Google | **Sí: entra.** Google no dijo «Este navegador o esta app podrían no ser seguros». Drive abre con la sesión. Con la pestaña angosta, Drive queda cortado a la izquierda y con barra de desplazamiento de lado |
| 2 y 1 · Las sesiones al reabrir | **Sí.** Tras cerrar con Cmd+Q y abrir otra vez, WhatsApp sigue vinculado y Drive sigue con la sesión |
| 8 · Al cerrar | **Sí,** también en la sesión manual: a los 4 s de Cmd+Q no queda ningún proceso de la prueba ni el puerto 8123 abierto |
| 3 · Teclado y parpadeo | **Sí.** Cada letra va a donde está el foco (control, barra y pestaña), sin letras dobles (#8705) ni caracteres raros con las flechas (#10194). Al salir de la pantalla completa y cambiar el tamaño, las vistas se acomodan sin parpadear ni dejar huecos |
| 11 · Compartir una pestaña | **A medias.** macOS abre su ventana para elegir y solo ofrece **ventanas** del Mac, no pestañas; la imagen sí llega a la proyección. El dueño pide otra cosa (decisión 86): compartir las **pestañas del navegador integrado**, por dentro, sin la ventana del sistema, con el navegador a pantalla completa y algunos mandos de Manna a mano |
| 7 · DeckCraft con animaciones, capas y texto fijo | **Sí** (lo hizo el asistente por la API de Manna web y con capturas de la pantalla externa, `screencapture -D 2`). Una plantilla de 25 diapositivas animadas: convertida con DeckCraft 0.10.0 y pasada por DeckCraft con animaciones (`manna-web-0.12.0-3`) dentro de la ventana del sistema; al pasar, la transición se ve a medio camino a los 0,4 s y la diapositiva 2 completa a los 2 s. La página transparente en la capa 1 se mueve encima de la diapositiva y la deja ver; el texto fijo de la capa 2 queda encima de todo. Una presentación real de la iglesia (100 MB, 14 diapositivas) se convirtió en 37 s, sin letras faltantes, y se proyecta bien |
| 6 · Video, comparado con Chrome | **Chrome con Manna web, en este Mac y en la misma pantalla externa:** el mismo video (H.264 1080p30, 10 Mbps, el original), 2 minutos: **3 cuadros perdidos de 3743 (0,08 %)**, dentro de la meta; 7 más al arrancar. Solo la proyección, sin control abierto, sin sonido. **La app (ventana del sistema):** en la sesión con el dueño, 2,2 %, y él vio tirones también con un video del Mac y con uno de YouTube. La segunda medida de la app no vale: tras cerrar el Chrome de la medida, la proyección de la app volvió en ventana y no a pantalla completa (macOS dejó la pantalla externa en otro Escritorio) y solo pintó 689 cuadros en 2 minutos; además, otro agente compilaba a la vez. Hay que repetirla con el equipo tranquilo. Sospecha: la reproducción de video en la ventana del sistema de Mac (WKWebView); en Windows la ventana del sistema es Chromium (WebView2), así que la medida que decide es la del PC de Leidy |
| 6 · La causa de los tirones | **El dueño notó que en la vista del control el video va fluido y en la proyección (la que suena) va a tirones, también el audio**: las dos vistas reproducen el mismo original con el mismo motor, así que no es decodificar. Medido con el reproductor de Manna web (`web/modules/projection/player.js`) instrumentado, el mismo video 2 minutos en un Manna web aparte: **Safari (WebKit, el motor de la ventana del sistema en Mac): 94 saltos (`currentTime =`) y 77 cambios de velocidad (`playbackRate`)**; **Chrome: 0 saltos y 0 cambios de velocidad** tras arrancar, con 0,5 % de cuadros perdidos (equipo cargado). La sincronización con el reloj compartido (saltar con más de 0,45 s de desfase y acelerar o frenar entre 0,07 y 0,45 s) se pelea con WebKit: corrige cada segundo y medio, y cada corrección se ve y se oye. Se arregla en `web/`, no en la ventana; afecta también a Manna web en Safari. En la segunda medida de la app con la proyección bien (equipo cargado): 156 perdidos de 480 en 90 s |

## Decisión 86: el navegador entero, con mandos de Manna y sus pestañas compartidas (2026-12-03, Mac)

Lo automático se midió con `node prueba-e1/medir.mjs navegador compartir pestanas`. Se usó una copia con otro identificador (`es.manna-iglesia.prueba-e1b`, compilada en `target-b`), en el puerto 8171, con Manna web copiado fuera de Documentos. Así no se tocaron las sesiones ni el Manna de la sesión del dueño, que estaba abierto. Mac M3 Pro, con el dueño usando el Mac y otra app a pantalla completa.

### Hecho cuando

| Qué | Mac |
| --- | --- |
| Compila en `target-b` | **Sí** |
| El navegador ocupa toda la ventana; se pasa del control al navegador y de vuelta con el botón | **Sí**: con el control, el control mide 1280 × 762 debajo de una tira de 38; con el navegador, la pestaña 1280 × 724 debajo de una tira de 76, y el control queda oculto (vivo) |
| …y con el atajo (Cmd+Mayús+M) | **Sí por la tira** (el mismo atajo, pulsado en la tira). El del menú «Manna → Control o navegador», que vale tenga el foco quien lo tenga: pendiente (manual), porque probarlo solo exigía mandar teclas a la pantalla del dueño |
| Los mandos de la tira mueven la proyección | **Sí**: «Siguiente» pasa de Juan 3:16 a 3:17, «Anterior» vuelve, «Negro» y «Solo fondo» cambian el modo y, pulsados otra vez, lo vuelven a mostrar. Leído en el estado de Manna web |
| Compartir una pestaña la muestra en la proyección sin ninguna ventana del sistema | **Sí**: el primer cuadro trae la página de prueba (verde arriba, rojo en el centro, en el espacio de color de la pantalla) y nada de la tira ni de la barra de título. Ninguna ventana del sistema |
| La barra de dirección muestra la página abierta y se actualiza | **Sí**, también cuando la página cambia de dirección sin cargar (YouTube): la app la mira cada medio segundo |
| Pestañas: varias, en una tira, y cada una sigue donde estaba | **Sí**: al volver a la primera, su página lleva cargada 5,6 s, así que no se recargó. Las de atrás quedan ocultas y vivas |
| Página de inicio con favoritas y más usadas, que se fijan y se quitan | Hecha (`app/ui/inicio.html`, guardada en `navegador.json` de los datos de la app). Probarla: pendiente (manual) |
| La barra de descargas dice el nombre del archivo | **Sí**: «Descargado: prueba.pptx» (antes, «blob:…» o la dirección) |

### Cómo se comparte: las tres formas

| Forma | Cómo llega a la proyección | Mac | Windows (WebView2) | Veredicto |
| --- | --- | --- | --- | --- |
| **A · Capturar la ventana propia** | ScreenCaptureKit da cada cuadro como un IOSurface; se pone sin copiar en una capa nativa encima de la proyección | **Funciona sin pedir permiso**: `getCurrentProcessShareableContent` (macOS 14.4+) da lo que el propio proceso puede capturar «sin el consentimiento del usuario por TCC», según la cabecera de Apple. Medido: 58 cuadros/s, sin ningún aviso | `Windows.Graphics.Capture` con `CreateForWindow` sobre la ventana principal (Windows 10 1903+), recorte en la GPU y una cadena de intercambio con DirectComposition encima de la proyección. No pide permiso por la ventana propia. En Windows 10 sale un borde amarillo en la ventana capturada, en la pantalla del operador. Sin probar | **Elegida**: imagen fluida, poco procesador, el operador sigue usando la pestaña |
| **B · Mover la vista a la proyección** | La pestaña misma se dibuja en la ventana de proyección (`Webview::reparent`) | Posible, sin probar | Posible (`put_ParentWindow`), sin probar | No sirve sola: el operador deja de ver la pestaña en su pantalla. Sirve de complemento (abajo) |
| **C · Imágenes de la vista cada cierto tiempo** | `takeSnapshot` (Mac) o `CapturePreview` y `Page.startScreencast` (WebView2) → imagen → proyección | Sin medir. Estimado: de 10 a 20 imágenes por segundo con mucho procesador; el video puede salir negro | `CapturePreview` es lento. `Page.startScreencast` va por el protocolo de depuración, en JPEG | Descartada |

**Lo que A no resuelve: la pestaña tiene que estar delante.** La captura es la parte de la ventana donde está la pestaña. Si el operador vuelve al control mientras comparte, la proyección se queda con el último cuadro y sigue cuando vuelve al navegador. Si cambia de pestaña, se comparte la nueva, porque se comparte «la que está delante». Para E7 propongo juntar A y B: mientras el operador está en el control, la pestaña compartida pasa a la ventana de proyección y sigue viva, y vuelve al navegador cuando él vuelve. Sin probar.

**Con Manna web:** la tira llama a `web.share` con su propia conexión, igual que hoy el control. Manna pone «Pestaña compartida» al aire, y los celulares ven su tarjeta. «Siguiente» u otra cosa al aire dejan de compartir. «Negro» y «Solo fondo» ocultan lo compartido (medido) y, al quitarlos, vuelve.

### Medidas de compartir (Mac M3 Pro, con un video de YouTube de 60 cuadros/s en la pestaña, sin sonido)

| Medida | Resultado |
| --- | --- |
| Cuadros por segundo en la proyección | **57,6 a 57,9** en la última vuelta. En otra vuelta, con el Mac del dueño más cargado, de 22 a 35. Solo llegan cuadros cuando la página cambia (el tope es 60) |
| Retraso | **Alrededor de 1 ms** desde que se toma el cuadro hasta que se pone en la capa. A eso se suman uno o dos refrescos de pantalla (estimado: de 17 a 33 ms) |
| Procesador (20 s, en % de un núcleo) | Compartiendo: app 7,3 %, `replayd` 1,6 %. Sin compartir, el mismo video: app 2,8 %, `replayd` 0,1 %. **Compartir suma unos 6 puntos.** WindowServer: 46 % y 45 %. Su diferencia se pierde en lo que hacía el dueño a la vez |
| Permisos de macOS | **Ninguno para compartir.** `CGPreflightScreenCaptureAccess` = no, la captura funciona y `tccd` no registró ninguna petición de «Grabación de pantalla» |

Para medir con la ventana tapada (el dueño usaba otra app a pantalla completa), la copia de prueba se abrió con `--medir-tapada`. Así WebKit sigue pintando aunque la ventana esté tapada y la pestaña no suena (dos funciones privadas de WKWebView). Sin eso, WebKit no pinta una ventana tapada y la captura sale vacía (`#1e1e1e`). En el uso real la ventana está delante. Si Manna rust tiene que compartir con la ventana tapada, se decide en E7.

### Memoria de las pestañas vivas (WebKit de la app; sin sesión, con `--ua-safari`)

| Abiertas | WebKit | Suma |
| --- | --- | --- |
| Control, tira, proyección y una pestaña de inicio | 173 MB (12 procesos) | — |
| + WhatsApp Web (sin vincular: el código QR) | 495 MB | **+323 MB** |
| + YouTube (portada) | 1198 MB | **+702 MB** |
| + Drive (sin sesión: la página de entrada) | 1264 MB | **+66 MB** |

Con sesión, WhatsApp y Drive pesarán más. Con las tres abiertas, la app pasa de 1,3 GB, más que la meta de 600 MB, que se cuenta sin pestañas. Por eso conviene lo que ya propone la sección 9: con poca memoria libre, descargar las pestañas que no se ven. Pendiente: medirlo con las sesiones del dueño (`SESION-MANUAL.md`).

### Hallazgos de esta parte

1. **Los permisos se piden con cada compilación.** Mis primeras pruebas abrieron Manna web desde `~/Documents` y macOS mostró **cinco veces** en la pantalla del dueño «Manna E1 B quiere acceder a Documentos» (10:28 a 10:38). Después se usó una copia fuera de Documentos y no salió más.
2. **La firma propia trae el «hardened runtime».** Con `signingIdentity "-"`, `tccd` rechaza sin preguntar los eventos de Apple, la cámara y el micrófono por falta de permisos en la firma (`com.apple.security.automation.apple-events`, `device.camera`, `device.audio-input`). Afecta a lo que Manna web hace con `osascript` (PowerPoint y Keynote) y a las llamadas de WhatsApp. En Manna rust: declarar esos permisos en `Entitlements.plist` o quitar el «hardened runtime» mientras no se notarice.
3. **La tira habla con Manna web desde su mismo origen.** Se inyecta en `/privacidad.html` y llama a `/api/action` y `/api/events` como cualquier pantalla. Sin órdenes nativas: lo que pide a la app va navegando a `orden.invalid`.

### Lo que no funcionó o falta

- El atajo por el menú, la página de inicio, el aspecto de la tira y compartir con la pantalla externa de verdad: en la sesión manual.
- Windows: nada de esta parte está probado. Diseño: la captura con `Windows.Graphics.Capture` (tabla), el atajo con `AcceleratorKeyPressed` de WebView2 (un menú saldría en cada ventana, también en la proyección), y compartir y la proyección sin el menú. Hoy la app de Windows dice «compartir_error» al pulsar Compartir.
- La forma C no se midió. Su columna es estimada.

## Navegador entero (decisión 86), comprobado por el asistente en la app (2026-12-03)

| Qué | Resultado |
| --- | --- |
| Pasar del control al navegador y volver | **Sí** (orden `modo`; el atajo Cmd+Mayús+M queda para el dueño) |
| Siguiente desde la tira | **Sí:** Juan 3:16 pasa a 3:17 |
| Compartir una pestaña (YouTube) | **Sí:** la pestaña se ve en la pantalla externa, sin ventana del sistema ni permisos; 12,7 cuadros por segundo con el video quieto (solo se mandan los cuadros que cambian) y 1,2 ms de retraso |
| Dejar de compartir | La proyección queda en el fondo, sin lo que había antes (Juan 3:17): es como funciona hoy `web.shareStop` de Manna web. En Manna rust debería volver a lo que estaba al aire |
| Negro desde la tira | Pone Negro; al pulsarlo otra vez quedó en Solo fondo en vez de volver: revisar si la tira lee un estado viejo |
| Atajo Cmd+Mayús+M (el dueño) | **Sí:** pasa del control al navegador y de vuelta |
| Página de inicio (el dueño) | **Sí:** pestaña nueva con Favoritas, Las más usadas y Fijar. El botón «+» queda al extremo derecho de la tira; debe ir junto a la última pestaña |
| Pantalla completa de macOS | **Falla:** al acercar el ratón arriba aparecen la barra de menús y la de título y tapan parte de los mandos de Manna. En Manna rust, la pantalla completa «simple» (sin Escritorio aparte, `set_simple_fullscreen` de Tauri en Mac) o esconder la barra de menús con las opciones de presentación de macOS |
| 6 · Video, con el arreglo del reproductor (`cd5c78b`, de `video-sync`) | En la app, mismo video 1080p, 2 minutos en la proyección que suena: **0 cuadros perdidos** (antes 2,2 % y 32 %). En WKWebView las cuentas de cuadros totales no son fiables tras un salto; lo que decide es la vista del dueño. El agente midió en una ventana WKWebView: 0 saltos y 0 cambios de velocidad en 2 minutos, desfase medio 0,007 s; Chrome igual que antes |

## Windows: el PC de Leidy (2026-12-03, Ryzen 5 5500U, 7,4 GB; equivale al equipo mínimo)

Compilada por GitHub (`prueba-e1.yml`, artefacto `manna-e1-windows`: `manna-e1.exe` de 3,4 MB y su instalador NSIS sin firmar). Abierta en la sesión de Leidy con `MANNA_WEB` apuntando a una copia de la rama (con el arreglo del reproductor) y Node 24 del equipo. La proyección, en el televisor por pantalla inalámbrica (Miracast; antes hubo que poner el Wi-Fi del PC en «Automático»: estaba solo en 5 GHz y el emparejamiento fallaba).

| Qué | Resultado |
| --- | --- |
| Arranque (primera vez, en frío) | Ventana a los 4,5 s; proyección abierta sola en la segunda pantalla (`DISPLAY6`, el televisor) a los 5,8 s; control usable a los 10,3 s. Hay que medir un segundo arranque, en caliente |
| Video (un himno, 1 min, en la proyección que suena) | **8 perdidos de 2333 (0,34 %)**, dentro de la meta del 0,5 % |
| Memoria | **unos 520 MB**: la app 5 MB, WebView2 426 MB (10 procesos: control, proyección, tira, pestaña y los suyos) y Manna web 90 MB. En el Mac eran 225 MB. Con Chrome de Leidy abierto, al equipo le quedaban 0,8 GB libres de 7,4 |
| Otro Manna en la red | La app del Mac usaba el mismo nombre (`manna-prueba`) y Manna web de Windows se bloqueó hasta que se cerró la del Mac; luego se reinició solo. Para las pruebas en dos equipos, un nombre distinto en cada uno |
| Compartir una pestaña | No hecho en Windows en el prototipo (solo diseñado) |
| 12 · Instalador sin firma (copiado por SSH) | Se instala **para el usuario, sin pedir administrador**, en `AppData\Local\Manna E1` (3,2 MB), con acceso en el menú Inicio y en el escritorio. Las pantallas del instalador salen en inglés y con el icono genérico de NSIS: en Manna rust, en español y con el logo. No salió SmartScreen porque el archivo llegó por SSH, sin la marca de «bajado de internet»; se repite con esa marca. La app instalada no abrió: sin `MANNA_WEB` busca Manna web en la ruta de la máquina de GitHub y se cierra (esperado en la prueba; Manna rust lleva su servidor dentro). El desinstalador silencioso la quitó con sus accesos |
| Al reiniciarse Manna web dentro de la app | Sale «¿Abandonar sitio?» (el aviso de Manna web al cerrar el control): en Manna rust ese aviso no va |
| Escala de pantalla de Windows | Las vistas no llenaban la ventana (franjas vacías a la derecha y abajo): corregir el tamaño de las vistas hijas con la escala de Windows |
| El cortafuegos | Windows preguntó por Node.js al abrir Manna web; se canceló. En Manna rust, la regla la crea el instalador (Q2) |
| 12 · Instalador sin firma, marcado como bajado de internet | Windows mostró **«Advertencia de seguridad de Abrir archivo: No se pudo comprobar el editor… Editor: Editor desconocido»** con «Ejecutar» y «Cancelar» (no el aviso azul de SmartScreen «Windows protegió tu PC»). Con «Ejecutar», la instalación siguió igual que antes. Falta el caso real: bajarlo con el navegador desde una versión de GitHub (fase E10), donde el navegador y SmartScreen pueden avisar además |
| Arranque en caliente (2 veces) | Ventana a los 0,4 s; Manna web abre su puerto a los 6,3 y 6,7 s; control usable a los **8,2 y 7,8 s**. La proyección tarda en abrir su ventana 3,9 y 6,7 s (sin esperar a Manna web: revisar si es buscar las pantallas con el televisor inalámbrico o crear la segunda vista de WebView2). Lo que se va con Manna rust: los ~6 s de Node; lo que queda: ~1,5 s de cargar el control en WebView2 y la apertura de la proyección. Estimado para Manna rust en este equipo: control en unos 2 s, si se resuelve lo de la proyección |
| Fallos propios de Windows (el dueño, en la pantalla) | **1.** Manna web abrió una ventana negra de consola (`node.exe`): la app lanza Node sin `CREATE_NO_WINDOW`. **2.** Las vistas no llenan la ventana con la escala de Windows (franjas vacías). **3.** En el modo navegador, los clics no hacían nada (la pestaña se ve, pero no responde): probablemente la vista del control, oculta, sigue encima y recibe los clics, o las posiciones de las vistas están mal con la escala. Por eso no se pudo probar Google ni WhatsApp en Windows. Hay que arreglarlo en la prueba (compilando en GitHub) antes de esa prueba |

## Windows: los tres fallos de las vistas, arreglados (2026-12-03, PC de Leidy)

Compilada por GitHub (`prueba-e1.yml`, hasta el commit «las vistas se acomodan después de la pantalla completa»). Probada en la sesión de Leidy con los guiones de `prueba-e1/windows/` y sin tocar su pantalla: a pantalla completa **en la segunda pantalla** (el televisor, escala 150 %; `--en-pantalla DISPLAY6`) y en ventana en la principal (escala 125 %). Ninguna tecla ni clic del sistema. Antes de abrir la app se mira la memoria libre (al menos 1 GB) y que la persona lleve 60 s sin tocar nada. Se anota en `app.log` cada entrada de la persona y cada cambio de la ventana. **La persona usaba el equipo**: 6 medidas se interrumpieron y se repitieron. Una de las de la navegación quedó válida; las demás dieron lo mismo.

| Fallo | Causa | Arreglo | Comprobado |
| --- | --- | --- | --- |
| 1 · Consola negra de `node.exe` | La app no tiene consola (subsistema «windows») y Windows le abría una a Node, que es un programa de consola. Visto: con la versión anterior, una ventana visible «C:\Program Files\nodejs\node.exe» | Node y su vigilante se lanzan con `CREATE_NO_WINDOW` | Ninguna ventana visible de los procesos de la app salvo las suyas (`Tauri Window`), en cada apertura. La ventana negra que queda a la vista es la de PowerShell de la tarea con que se abre la app en la sesión (`en-sesion.ps1`), no de la app |
| 2 · Franjas vacías a la derecha y abajo | El cambio de tamaño de la pantalla completa (y el de escala al pasar a otra pantalla), hecho al abrir, no llega como evento a la app: las vistas se quedaban con el tamaño de la ventana de antes (medido: ventana 1920 × 1080, vistas 1600 × 952) | Las vistas se colocan en píxeles físicos y se acomodan otra vez 0,3 s y 1,5 s después de abrir, y con cada cambio de escala | A pantalla completa a 150 %: tira 1920 × 57 y control 1920 × 1023 con el control; tira 1920 × 114 y pestaña 1920 × 966 con el navegador. En ventana a 125 %: 1600 × 1000 justos |
| 3 · Los clics en la pestaña no hacían nada | No se reprodujo con la versión anterior en ventana: allí las vistas medían bien y el control estaba oculto. La causa más probable es el fallo 2: con la pantalla completa, las vistas de debajo de la tira se quedaban con su tamaño y su sitio de antes | El del fallo 2 | Con el navegador delante, un clic en el centro y en la esquina de abajo cae en la vista de la pestaña (`ChildWindowFromPointEx`, que mira solo las vistas visibles de la app), y el control oculto no está visible. El enlace `target=_blank` de la página de inicio, pulsado por UI Automation, abre una pestaña nueva con Wikipedia, y la barra muestra su dirección. Clics de ratón de verdad: pendiente (el dueño) |

**«¿Abandonar sitio?»:** el control, la tira y la proyección ignoran ahora `beforeunload` (un guion que la app inyecta, sin tocar `web/`). Comprobado: un `beforeunload` de prueba ya no queda cancelado en el control (`salir=false`, en una medida sin interrupciones).

**Lo que tardaba la proyección.** No es la proyección: es la primera vista de WebView2. Se crea al abrir y el resto espera. Crear la proyección tarda unos 0,2 s y llevarla al televisor, 0,04 s.

| Apertura | Primera vista de WebView2 | Proyección abierta |
| --- | --- | --- |
| Con Manna web arrancando a la vez (5 veces) | 4,0 a 9,1 s | 4,7 a 9,8 s |
| Sin Manna web (Node cambiado por un programa que sale en el acto) | **1,95 s** | **2,9 s** |

Node arrancando a la vez triplica lo que tarda WebView2 en este equipo (7,4 GB, con 0,8 a 1,5 GB libres). Manna rust no lleva Node: estimado, unos 2 s hasta la ventana con su contenido y 3 s hasta la proyección.

**Además:**
- **Un Manna web reiniciado quedaba vivo.** Al reiniciarse dentro de la app (`system.restart`), Manna web se relanza suelto del vigilante, y su `node.exe` quedaba vivo al cerrar la app. Ahora la app entra en un «job» de Windows que cierra todo lo que lanzó cuando ella termina. Comprobado dos veces: reiniciar, cerrar y, a los 8 s, ningún `node.exe` de `web-e1`.
- **Otro nombre en la red** en Windows (`MANNA_NAME=manna-e1-win`, en `lanzar-e1.ps1`), para que no choque con la app del Mac.

## Windows, con los arreglos (2026-12-03, el dueño frente al PC de Leidy)

| Punto | Resultado |
| --- | --- |
| 1 · Google | **Sí: entra** dentro de la app (WebView2), sin «Este navegador o esta app podrían no ser seguros». **La sesión sigue al cerrar y abrir la app** (comprobado con una foto solo de la ventana de la app en `myaccount.google.com`) |
| 2 · WhatsApp | Abre sin presentarse como Safari y muestra el código QR. **La vinculación falló una vez:** se quedó en «Cargando chats», el iPhone dijo que no se pudo vincular, y después ni recargar ni escribir la dirección hicieron nada en esa pestaña. En ese momento WebView2 sumaba 1,2 GB en 20 procesos y al equipo le quedaba 1 GB libre. Repetir con el equipo descargado; revisar si recargar y «Ir» llegan a la pestaña en Windows y si un aviso de salir de WhatsApp queda escondido |
| Pestañas desde el control | **En Mac y en Windows** (el dueño): con el control delante, pulsar una pestaña no pasa al navegador: debería pasar y mostrarla. El botón «+» sigue al extremo derecho (decisión 87) |
| Limpieza | Al terminar se borraron el perfil de la app de prueba (131 MB, con las sesiones de Google y WhatsApp) y los datos de Manna web de la prueba |
