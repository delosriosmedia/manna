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
2. **Dos arranques lentos de 17.** Manna web tardó 39 s y 59 s en abrir su puerto, cuando lo normal son 2 s. En los dos fue la primera vez después de compilar, pero otro arranque recién compilado tardó 1,8 s. La sospecha es que un programa de la revisión del equipo (`tools.scan()` corre antes de abrir el puerto) llegó a su tiempo máximo de 30 s. Sin confirmar. En Manna rust la ventana no espera a esa revisión (sección 9), así que no retrasaría la ventana.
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
