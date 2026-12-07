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

## 2026-12-07 · Claude Code · Claude Sonnet 5.5 (publicar Manna rust desde el Mac)

Rama: `flujo-mac` (juntada en `app`) · Commits: `111d47b` y los que le siguen

- Hecho: `scripts/publicar-rust.sh` (compila Mac y Windows con cargo-xwin a la vez en `rust/target` y `rust/target-xwin`, clippy, `cargo test`; arma los `.zip` y `version.txt`; sube a `manna-rust-pruebas` los `.zip` y al final `version.txt`; `git push origin app`; después contrato, `probar-ventana` y banco de red en el Mac, y las pruebas de Windows) y `scripts/probar-windows.sh` (compila para Windows aquí, copia lo mínimo a `%TEMP%\claude\manna-pruebas-<sha7>` del PC de Leidy, corre los binarios de prueba de Rust y el contrato contra `manna.exe`, trae los registros a `data/probar-windows/` y borra solo esa carpeta). `contrato.yml`: al subir a `app` solo `dependencias` y, si cambia `test/contrato/`, el contrato contra Manna web; a pedido (`workflow_dispatch`), `rust_windows` y, de respaldo, `publicar_pruebas`; `concurrency` y `cache-on-failure` en todos.
- Visto en el PC de Leidy (primera vez, 5 min 36 s): el contrato pasa 100 de 119; las 8 que fallan son las de favoritos de `c1-archivos`, porque las reglas del PC solo dejan `%TEMP%\claude` y `%TEMP%` cuelga de AppData (oculta): con `MANNA_PRUEBA_TEMP_PC=<carpeta fuera de AppData>` pasarían. En Rust fallan 3 de `archivos` por lo mismo. Los binarios de prueba que llevan fija la ruta del Mac (`CARGO_MANIFEST_DIR`, `CARGO_BIN_EXE_*`: `citas`, `biblia`, `robustez`, `ventana`, `candado` y una de `borde`) no pueden correr en el PC al compilarlos desde el Mac: se omiten y los cubre el trabajo `rust` de GitHub (a pedido).
- Para el siguiente: si se quiere que esas pruebas corran en el PC, hacer que usen una ruta de tiempo de ejecución en vez de `env!("CARGO_MANIFEST_DIR")` (cambio en las pruebas, no hecho). Los tiempos de cada corrida quedan en `data/publicar-rust/<sha7>/tiempos.txt`.

## 2026-12-07 · Claude Code · Claude Opus 5.5 (el espejo de la pestaña compartida, encargo V9)

Rama: `v9-espejo` · Commits: `f600fd8` y el de documentación que le sigue

- Hecho: `compartir` va de una ventana de origen a una de destino (entera o en un rectángulo); con la pestaña compartida en la proyección y la web diciendo dónde (`navegador.espejo`, nueva, solo Manna rust), la app pinta la proyección en la vista al aire del Control. Mac: ScreenCaptureKit a una `CALayer` en una `NSView` que deja pasar el ratón (`MannaVistaDeEspejo`), cuadros al ancho de la vista. Windows: Windows.Graphics.Capture y DirectComposition en la principal (el visual con desplazamiento). `espejoFallo` en el estado y la tarjeta de `share.js` lo dice. `tapado` y sus vigilantes pasaron a `web/ventana/piezas.js` (los usan el Navegador y el espejo).
- Probado: Rust (pruebas y clippy en Mac y con cargo-xwin), contrato `c1-navegador` contra Manna rust, `probar-ventana.mjs` («Todo correcto») y la app en este Mac con `MANNA_PROYECCION_EN_VENTANA=1` (el televisor no estaba conectado), datos y candado en una carpeta temporal y puerto 8191.
- Para el siguiente: probarlo con el televisor y en el PC de Leidy. Visto de paso, sin tocarlo (es del primer caso): con `--en-ventana`, la captura de la pestaña delante a la proyección toma unos puntos de más por arriba (la barra de título). Una vez, una pestaña WebGL dejó de pintar en las dos ventanas y no volvió ni recargando; no se repitió en el ensayo completo.

## 2026-12-07 · Claude Code · Claude Sonnet 5.5 (Explorador, servidor, encargo V8b)

Rama: `v8b-servidor` · Commits: `9ad23d2` (pruebas en rojo) y `03f2a4d` (el código), más el de la documentación

- Hecho: E8 partes 3 (miniaturas), 4 (importar) y 7 (permisos de macOS) y `archivos.favoritoElegir`. Código en `rust/servidor/src/modulos/archivos/{miniatura,importar}.rs` (el módulo `archivos.rs` pasa a tener hijos), `sistema.rs` (el selector de carpetas ahora recibe el mensaje) y `rust/app/Info.plist`. API y decisiones en `docs/plan-escritorio-rust.md`, E8.
- Pruebas: 12 nuevas del contrato en `test/contrato/c1-archivos.test.js` (se vieron fallar antes del código; dos mutaciones del código las hicieron fallar), 11 de Rust (importar, miniatura y una foto de cámara con metadatos grandes) y 1 de `rust/app/tests/seguridad.rs`.
- Para el siguiente: la pantalla (V8c) usa `GET /api/archivos/miniatura`, `archivos.importar` y `archivos.favoritoElegir`; los nombres de lo que no se pudo importar llegan solo a la ventana principal por `signal { archivos: "importacion" }`, no en la tarea. Sin comprobar: Windows, el `.app` empaquetado y el aviso de permisos en un Mac con un disco real.

## 2026-12-07 · Claude Code · Claude Sonnet 5.5 (Ajustes de la ventana, encargo V7)

Rama: `v7-ajustes` · Commits: ninguno (cambios sin confirmar)

- Hecho: `system.contentPick` y `system.contentOpen` en `rust/servidor/src/modulos/sistema.rs`; `web/core/revision.js` (la revisión del equipo, compartida con `/requisitos`) montada dentro de Ajustes → Programas; sin «Abrir la interfaz anterior» ni «Cambiar de función»; el avance de instalar sale en la fila; el tamaño de la interfaz no se ofrece en la ventana (se adapta sola; un zoom movería el popover de Ajustes y las vistas del Navegador).
- Pruebas nuevas: 3 de Rust, `test/contrato/c1-contenido.test.js` y los casos de la ventana en `scripts/probar-ventana.mjs` (más la vista `ajustes-revision` de las capturas).

## 2026-12-06 · Claude Code · Claude Opus 5.5 (ventana principal de Manna rust, encargo 2)

Rama: `ui-ventana` · Commits: 8dfb45e (junta `app`, E7 partes 2 y 3) y de 7639141 a f190dc2

- Hecho: Himnario, Medios con presentaciones, Textos, Sitios, Atajos, Ajustes (monta el de `/control`), el Navegador de E7 y el Explorador «llega con E8» en `/ventana`; «Abrir la interfaz nueva» en Ajustes de `/control`, solo en la ventana principal. `probar-ventana.mjs`: 115 comprobaciones contra Manna rust. Probado en la app de Mac (pestañas reales en el hueco 16:9, que sigue al cambiar el tamaño de la ventana); se quitó el margen de la barra de título (la barra es opaca). Detalle en `odd/tasks/ui-ventana.md`, L3.
- A medias: el PC de Leidy (guion listo en `scripts/ventana-windows/probar.sh`, esperando turno; la app saca el aviso del cortafuegos porque anuncia `manna.local`). E7 parte 4 (`navegador.cerrarSesiones`, `navegador.cerrarEmergente`) quedó preparada en la barra.
- Para el siguiente: los atajos viven en el localStorage de la ventana (atado al puerto); en Mac, con la ventana detrás de otra, WKWebView suspende la página y al volver dice «Sin conexión» unos segundos.

## 2026-12-06 · Claude Code · Claude Opus 5.5 (fase E5 de Manna rust, de la parte 0 al cierre)

Rama: `app` · Commits: de `e474218` a este (merges `9827ddf`, `eed1caf`, `3bd78ef`, `4ca816e`, `a06df2a`, `1791c7c` y `64e009b`)

- Hecho: E5 entera, cada parte en su rama `e5-*` juntada a `app`. Escribieron Gemini 4 Neon por `agy` (partes 2 a 6, en medium o high según la parte) y Sonnet 5.5 de Antigravity (la 8). Opus revisó, arregló y probó. La parte 7 (páginas) la hizo la sesión «Manna - Proyección para la Iglesia» y se juntó aquí. Arreglos de la revisión: el SHA-1 hecho a mano cambiado por el de `ring`; `orden::podar` borraba de todos los órdenes los elementos de tipos que Manna rust aún no tiene (se vio con un orden de Manna web); un paso de «Letras sin música» contaba como salto; la pantalla que suena ya no pasa a lo ligero. En `test/contrato/c2-datos.test.js`, el PIN en claro se busca como valor: fallaba por azar en GitHub.
- Cierre en el PC de Leidy, con su segunda pantalla y con permiso del dueño: ver la parte 9 y el cierre de E5 en `docs/plan-escritorio-rust.md`. Por la medida, el dueño subió el umbral del fondo del control a 2 % en 10 s. El cortafuegos de Windows preguntó una vez por la app de prueba (se pulsó «Cancelar»); sus dos reglas se quitaron al limpiar, con su permiso. El PC quedó sin nada de esta sesión.
- Para el siguiente: E6 espera la aprobación del dueño. Pendientes, en el cierre de E5. La otra sesión deja `contrato-intermitencia` y `paginas-cabeceras` para juntar.
- Después del cierre, en la misma sesión: en el PC de Leidy, instalar ffmpeg desde Manna; lo de E3 con la segunda pantalla de verdad (todo cumple); y la red Pública de E4, que sacó dos fallos ya arreglados (`273075c`). Juntadas las ramas de la otra sesión: `contrato-intermitencia`, `paginas-cabeceras`, `contrato-puertos`, `e8-propuesta`, `e8-pestanas` y `e8-pruebas`. La intermitencia de `c1-un-solo-manna` era un choque de puertos entre pruebas: arreglada. Decisiones 93 (Q7, convertir con la copia de DeckCraft) y 94 (E8 aprobada). E6 propuesta, esperando que el dueño la revise.
- E6, aprobada (decisión 95): parte 0 (el contrato, de Neon · medium, y 18 presentaciones públicas de internet, buscadas por Sonnet y revisadas por Opus), parte 1 (DeckCraft de la copia, release `manna-cli-0.12.0-1`, y su catálogo en `programas.rs`, de Neon · high) y parte 2 (las presentaciones, de Neon · high; Opus arregló el pánico de `tareas.rs` fuera de tokio y cambió el descompresor a mano por `miniz_oxide`, decisión 96) y parte 3 (las letras, de Neon · high; con las 14 presentaciones de internet salen las mismas faltantes que en Manna web, y bajó letras de verdad de Google Fonts a una carpeta temporal). Parte 4 (DeckCraft con animaciones, de Neon · high; Opus arregló que dos «Siguiente» a la vez contaran como uno). Parte 5 (el traductor de Keynote, de Sonnet de Claude Code · high: el mismo `.pptx` que Manna web, byte a byte, en 132 casos que Opus repitió). Parte 7 (el banco de fidelidad en el Mac: con el mismo DeckCraft, Manna rust da las mismas imágenes que Manna web en 24 presentaciones). Parte 6 (el ajuste de las animadas, decisión 97, de Sonnet de Claude Code · high; Opus dejó el `off` del contrato solo contra Manna rust y lo probó en la suite de Manna web). Parte 8, el cierre en el PC de Leidy (libre, con permiso del dueño): DeckCraft instalado desde Manna, la animada a 47 cuadros por segundo como mínimo en la segunda pantalla, el ajuste probado de punta a punta, el himno sin perder cuadros mientras DeckCraft convierte, y el banco de fidelidad de Windows igual en las 24. **E6 cerrada.** El PC quedó sin nada de la prueba; las dos reglas del cortafuegos se quitaron con permiso.
- Después, los pendientes de E6: los órdenes se ponen al día al reconvertir; instalar una letra en Windows se prueba en el Windows de GitHub; la 09 comparada con Google Slides (los dos DeckCraft igual de fieles, se queda la copia); y la pausa de 0,3 s medida en el PC de Leidy: es de DeckCraft web, que no prepara la diapositiva siguiente; se arregla en la copia de DeckCraft. El dueño aprobó E7 y decidió Q10 (decisión 98).
- E7, parte 0 (la red de seguridad del navegador, de Neon · high): la regla del `Host` en Manna rust, su prueba en el contrato y las reglas de Tauri vigiladas por `rust/app/tests/seguridad.rs`. Y DeckCraft web `manna-web-0.12.0-4` publicado, con el dueño de acuerdo: prepara la diapositiva siguiente mientras descansa (en el PC de Leidy, de 283 a 18 ms al llegar a una pesada).
- E7, parte 1 (las pestañas del navegador, sin barra, de Opus · xhigh): vistas hijas con perfil aparte manejadas por órdenes `navegador.*` y el estado `navegador`, probadas en la app en el Mac. De paso: la prueba del cortafuegos le da 90 s a PowerShell en GitHub, y el banco de red falló una vez en el caso «sin manna.local» y pasó al repetirlo (intermitente de GitHub).
- E7, dormir las pestañas en Windows (`TrySuspend`, con `webview2-com` y `windows-core`, permiso del dueño) y la parte 1 probada en el PC de Leidy: hueco exacto, navegar, direcciones de Manna rechazadas y la escondida dormida. PC limpio; quedan en `%LOCALAPPDATA%\es.manna-iglesia.manna` los datos del navegador de las pruebas, que no se borraron (fuera de la carpeta temporal).
- E7, partes 2 y 3 (ventanas emergentes, enlaces, historial y descargas a Medios, del mismo Opus), probadas en la app en el Mac. El contrato entero falla una prueba solo la primera vez tras compilar (probablemente la revisión de macOS al estrenar el programa): tres corridas seguidas pasan enteras.
- Arreglo del arranque de Manna rust (rama `arranque-tmp`): la carpeta temporal se vaciaba justo después de abrir el puerto, y una subida que llegaba en ese momento perdía su archivo (500 en el Mac de GitHub; se reprodujo aquí retrasando el vaciado de 0,1 a 0,8 s). Ahora se vacía antes de abrir el puerto, ya con el candado de los datos tomado, en `arrancar()` y en la app con ventana.
- E7, parte 4 (las sesiones, del mismo Opus, sin botones): «Cerrar todas las sesiones», el aviso tras un cierre sin preguntar, cerrar una emergente y `system.shutdown { sesiones }`. En el PC de Leidy salió que una sesión recién abierta no sobrevivía a apagar: el *job* de Windows mataba WebView2 antes de que Chromium escribiera las cookies (van por tandas, cada unos 30 s). Ahora la app cierra sus ventanas y espera a WebView2 antes de salir o de abrir la copia nueva de un reinicio. Probado en el PC de Leidy (apagar, reiniciar, cerrar sesiones y volver a abrir); el PC quedó limpio y sus dos reglas del cortafuegos, quitadas con permiso.
- E7, parte 5 (compartir una pestaña a la proyección, por dentro): tres encargos a Gemini 4 Neon · high por `agy` (servidor; app y Mac; Windows), revisados y probados por Opus. Funcionó al primer intento en el Mac y en el PC de Leidy (segunda pantalla de verdad): la captura en vivo mientras la pestaña está delante y la pestaña movida a la proyección cuando el operador la deja de ver (decisión del dueño). Paquetes de Mac aprobados por el dueño. El PC quedó limpio; las dos reglas del cortafuegos que dejó el aviso sin contestar, quitadas (decisión del dueño).
- E7, parte 7 (bloqueo de anuncios, medido en el PC de Leidy): el bloqueo estricto de rastreadores de WebView2 baja una página de noticias con publicidad de unos 1.240 a 750 MB y de 20 a 10 procesos; YouTube no cambia. Se queda en Windows. La parte 6 (los mandos de Manna en el navegador) es interfaz: se le pasó a la sesión «Manna - Proyección para la Iglesia», con su diseño. PC limpio; las dos reglas del cortafuegos, quitadas.
- E7, parte 6: la otra sesión hizo los botones en la ventana nueva; aquí, AvPág y RePág desde una pestaña (`navegador.tecla`, de Neon · high), probadas en el PC de Leidy. Juntadas también `ui-ventana`, `letra-geist` y `ui-mandos` de la otra sesión. Arreglo de `test/himnario.test.js`: con una segunda pantalla conectada al Mac abría la proyección de verdad y se colgaba. Con permiso del dueño se cerraron 4 avisos del cortafuegos sin contestar que tapaban la pantalla del PC de Leidy.
- Pedido del dueño: Manna rust instalado aparte de Manna web, que se ponga al día solo. GitHub publica con cada cambio de `app` la versión preliminar `manna-rust-pruebas` (Mac y Windows; nunca «la última»); los lanzadores de `instalacion/rust-pruebas/` la bajan al abrirse y la corren en el puerto 8300, como `manna-rust.local`, con sus datos y el `Contenido` de Manna web. Instalado en el Mac del dueño (`/Applications/Manna rust.app`) y en el PC de Leidy (`Documentos\Manna rust`, iconos y reglas del cortafuegos en red privada). En Windows la versión se leía mal (bytes): arreglado.
- La pantalla externa es de un solo Manna (candado `pantalla-externa.json` en la carpeta oculta de Manna): en Manna rust (en `app`) y en Manna web 1.73.4 (rama `pantalla-unica-web`, **sin publicar**, decisión del dueño: solo en su Mac y en el PC de Leidy). En el Mac, la carpeta del proyecto (el icono «Manna») pasó de `fase-52-5` (1.73.0) a la rama local `manna-web-instalado` (1.73.4); el cambio de `docs/PLAN.md` que había sin guardar quedó en el commit `19245e1` de `fase-52-5`. Probado con el televisor por AirPlay: con uno proyectando, el otro dice «la está usando …» y la toma 2 s después de que el primero se cierra.
- Reportado por el dueño al abrir Manna rust en su Mac y arreglado: la proyección caía en la pantalla del Mac (las posiciones de tao en escalas distintas se pisaban), la ventana principal no se reacomodaba al conectar el televisor, el notch tapaba la parte de arriba (`--manna-arriba`) y los himnos iban a saltos (el arreglo de `video-sync` del 2026-12-03 nunca se había juntado).

## 2026-12-05 · Claude Code · Claude Fable 5.2 (la escucha en vivo: investigación y plan)

Rama: `app` · Commits: `7ae64df` y el de los informes

- Hecho: investigación de cómo pasar la voz a texto en vivo para detectar las citas del sermón. Dos informes de Gemini 4 Neon · medium por `agy` (la nube y lo local), verificados en lo que decide, y una prueba en el Mac con siete modelos y el mismo audio de 17 citas. El dueño eligió Parakeet TDT 0.6B v3, local, para Manna rust cuando esté más consolidada (decisión 92; S72 en PLAN, sección 11). Todo en `docs/escucha-en-vivo.md`. No se tocó código.
- A medias: nada. Los informes de Neon están en `docs/escucha-investigacion/`, con sus cifras sin verificar; lo que vale es `docs/escucha-en-vivo.md`. El dueño confirmó la excepción (porque es local) y que la voz a texto en la nube queda descartada para esta función.
- Para el siguiente: no empezar sin que el dueño lo diga. Primero la prueba pequeña (L0) con un sermón real, y hablar con él los criterios antes de L1.

## 2026-12-05 · Claude Code · Claude Opus 5.5 (cierre de E3 y propuesta de E4)

Rama: `app` · Commits: `cc8ad59` (junta `e3-pantallas`: `0875be4` y `e967314`) y el del cierre

- Hecho: E3 la construyeron sesiones anteriores en las ramas `e3-*`, ya juntas en `app` (de `4ec5a46` a `7c4a184`). Esta sesión juntó `e3-pantallas` (la app publica las pantallas y abre o cierra la proyección con Encender y Apagar) y corrió todo en el Mac: 91 pruebas de Rust, clippy sin avisos y el contrato contra Manna rust (50 de 50) y contra Manna web (49 y 1 saltada a propósito). Cerró E3 en `docs/plan-escritorio-rust.md` (la fase, las medidas en la sección 9 y la sección 7), con lo que falta, y dejó la propuesta de E4 en su fase, sin empezarla. El banco de red contra Manna rust da lo mismo que contra Manna web (fase E4, «Punto de partida»).
- No se tocó el PC de Leidy, que otra sesión está reparando, ni el equipo de Nueva Vida. Regla nueva del dueño para borrar en un equipo remoto, en `.claude/rules/pruebas.md` («En un Windows de pruebas»).
- Después, el dueño aprobó E4 (decisión 91: PIN otra vez tras cambiar de dirección, Q5 y Q11). Hechas: la parte 0 (el banco de red como juez, en GitHub contra Manna rust, y la tanda larga; la escribió Gemini 4 Neon · high por `agy`, y Opus la corrió y la ajustó), la 9 (`rust/deny.toml` y el trabajo `dependencias`; `chrono` quedó ignorado por estar sin mantenimiento) la 1 (el latido: avisa a los 11,1 s), la 2 (reintentos con espera creciente, revisión de cada espacio y «sin confirmar» al volver; Neon · medium) la 3 (la clave de un solo uso: la orden en pleno corte queda una vez; Neon · high) la 4 (Manna rust publica su red y anuncia `manna.local`, que E3 había dejado sin conectar, y un solo Manna a la vez; Neon · medium), la 8 (si la dirección cambia, la página se pasa sola a otra del mismo Manna y pide el PIN, a los 10,6 s; Neon · medium; Opus ajustó el banco para medirlo bien) y la 5 (un QR por red en «Dispositivos» y el anuncio que se rehace al cambiar de red; Neon · high). Después, la 6 (en Windows, Manna rust revisa el cortafuegos y la red privada y «Dispositivos» lo dice; Neon · high; el guion de verdad corre en el Windows de GitHub). Las 7 metas de la tanda corta del banco se cumplen en Windows y Mac; para medirlo bien, el Chrome del banco solo llega al servidor por el intermediario (en Windows la página se escapaba por `manna.local`). Opus revisó cada cambio de Neon, corrió las pruebas y el banco, y arregló lo que faltaba (un préstamo en Rust, preguntar ya si la conexión sigue viva, y que la revisión estática del código lea las rutas de Manna rust). Con el sí del dueño, el flujo diario de avisos quedó en `main` (`.github/workflows/dependencias.yml`) y su primera corrida a mano pasó.
- Al final, la 7: «Probar la conexión» en la pantalla de inicio (diseño de Opus con `diseno-web` y `mobile-native`, aprobado por el dueño; la escribió Sonnet 5.5 de Antigravity · medium). No se cambió la línea «Diseño web» de `CLAUDE.md`: declara `minimalist-ui` para la bienvenida, que no está instalado; en la app mandan `DESIGN.md` y su sección 12 ter.
- Cierre de E4, con permiso del dueño, en el PC de Leidy (ya reparado), su iPhone por cable y el simulador de Xcode como segundo celular: ver la parte 10 en `docs/plan-escritorio-rust.md`. Salieron y se arreglaron tres fallos: el cortafuegos no veía la regla sin administrador, «Reiniciar» mataba la app en Windows, y con la wifi apagada o la pantalla bloqueada la página se pasaba a otra dirección y pedía el PIN. La tanda larga quedó acelerada (15 min) al cerrar cada fase y la de 2 horas cada lunes en GitHub (`banco-semanal.yml` en `main`, con el sí del dueño). En el PC de Leidy se usó una regla temporal del cortafuegos y `%TEMP%\claude\e4`, ya quitadas.
- Para el siguiente: E4 cerrada salvo cable y wifi, red Pública de verdad y reiniciar el enrutador. El dueño mantuvo la meta de 2 s para el control usable (hoy 2,8 s): es la parte 1 de E5. La propuesta de E5 quedó en su fase, sin empezar. Pendiente: en el Mac de GitHub, a veces un Manna dice que escucha y no contesta en 60 s (intermitente, al relanzar pasa). Sigue E5, con su aprobación (fase E4 de `docs/plan-escritorio-rust.md`, «Cómo se hace»). Lo que quedó de E3 está en su «Falta»; lo de Windows espera al PC de Leidy, y el celular de verdad se puede probar ya con el iPhone por cable contra Manna rust en el Mac.

## 2026-12-05 · Claude Code · Claude Opus 5.5 (fase E2)

Rama: `app` (nueva, de `plan-rust`; en GitHub) · Commits: de `85f5bf8` a este

- Hecho: E2 entera salvo las presentaciones reales. El arnés y el flujo de GitHub los hizo Opus; C1 y C2, Gemini 4 Neon (high y medium) por `agy`, y pasaron a la primera; el banco de red y el de fidelidad, Sonnet. Todo corrió también en el PC de Leidy (en `%TEMP%\claude\e2`, borrado al terminar). Detalle en la fase E2 y la sección 8 de `docs/plan-escritorio-rust.md`.
- Para el siguiente: Manna rust se hace en la rama `app`; `plan-rust` queda atrás. En Manna web, una orden enviada justo en un corte queda dos veces: el contrato de E4 debe cubrirlo. El arnés no deja fijar el puerto (lo pidió el banco de red para repetir el cambio de IP con nombre). Faltan las 9 presentaciones reales del dueño.

## 2026-12-05 · Claude Code · Claude Opus 5.5 (cierre de la prueba E1)

Ramas: `prueba/app-nativa` (en GitHub, hasta `a9c17aa`), `video-sync` (`d45989e`, sin subir; copiado en `prueba/app-nativa` como `cd5c78b`) y `plan-rust` (sin subir) · Commits de `plan-rust`: los de las decisiones 86, 87, 88 y 90

- Hecho: la prueba E1 en el Mac con pantalla externa y en el PC de Leidy (2026-12-03), con su tabla en `prueba-e1/RESULTADOS.md`. Google entra en Mac y en Windows. WhatsApp funciona en Mac; en Windows se quedó una vez en «Cargando chats». El video en WebKit daba tirones por la corrección de desfase de `player.js`, no por la ventana del sistema: arreglado en `video-sync`. En Windows, Opus arregló la consola negra, la escala y el Node huérfano. El dueño decidió P3 (WebKit en Mac, decisión 88) y P10 (decisión 90), y la prueba E1 quedó cerrada.
- Para el siguiente: el Mac y el PC de Leidy usan un `MANNA_NAME` distinto cada uno; con el mismo, Manna web se bloquea por «otro Manna en la red». Las pruebas las hace el asistente (por la API, con capturas de la segunda pantalla o de la propia ventana de la app); al dueño solo se le pide lo que exige su presencia. Al empezar E2, recordarle las presentaciones reales.

## 2026-12-03 · Claude Code · Claude Opus 5.5 (navegadores en Rust)

Rama: `plan-rust` · Commits: el de la decisión 89

- Hecho: a pedido del dueño, Gemini 4 Neon · high investigó por el buzón cuál es el mejor navegador en Rust y Opus 5.5 lo verificó (Neon exageró el porcentaje de Rust de Servo y citó mal el issue de MSE). Faltaron los proyectos en tendencia: el dueño señaló Tab, Moli y Obscura, y se revisaron junto con Zephium. Resultado: decisión 89 en `docs/PLAN.md`, una nota en la sección 5 y un punto en E7 de `docs/plan-escritorio-rust.md`.
- Para el siguiente: al investigar «el mejor X», buscar también lo nuevo con más estrellas en GitHub, no solo los nombres conocidos. Tab se ignora por ahora.

## 2026-12-02 · Orca · Claude Opus 5.5 (plan de escritorio en Rust)

Rama: `plan-rust` (desde `main`, 1.73.2) · Commits: ninguno todavía

- Hecho: a pedido del dueño, un agente con Claude Fable 5.2 · xhigh analizó la app y escribió `docs/plan-escritorio-rust.md`. Recomienda una envoltura en Tauri 2 que abre el mismo servidor de Node y el mismo `web/`, porque la nube de Hostinger solo corre Node. Propone las fases E1 a E8 y las decisiones D1 a D12.
- Después, el dueño decidió migrar todo (decisión 81 en `docs/PLAN.md`; límites levantados en `CLAUDE.md`). El mismo agente rehízo el plan (fases E0 a E11, decisiones P1 a P12) y escribió `docs/piramide-reglas.md`. Un flujo de revisión (4 revisores y 2 verificadores por dimensión, Opus 5.5) confirmó 83 hallazgos y los corrigió en los dos documentos; 8 dudosos quedaron sin aplicar.
- 2026-12-03: el dueño respondió P5 a P12 y fijó el objetivo (decisión 82): primero la app en local, robusta y rápida, sin servidor nuevo. El plan y la pirámide hay que ajustarlos a eso.
- 2026-12-03: decisión 83 (nombres «Manna web» y «Manna rust», equipo mínimo, directo en Rust, fases 54 a 58 dentro de Manna rust). El agente rehízo el plan (fases E1 a E11, solo local, sección «Después» para la nube) y la pirámide (122 filas). Esta última versión no pasó por la revisión de varios agentes.
- A medias: P1 a P4, P10 y Q6 esperan la prueba E1. Sin commit: el dueño no lo ha pedido.
- 2026-12-03: decisión 84 (dónde se prueba; plan aprobado; empieza E1; se solicita SignPath). Al llegar a E2, recordarle al dueño las presentaciones reales.
- 2026-12-03: decisión 85 (la firma se aplaza; borrador en `docs/solicitud-signpath.md`). Gemini 4 Neon · high revisó el plan y la pirámide por el buzón de Antigravity, en cuatro partes: 72 hallazgos, sin comprobar. El hallazgo web-1 (que `on: release` se lee desde `main`) no lo sostiene la documentación de GitHub. La fase E1 se construye en la rama `prueba/app-nativa` con Opus 5.5.
- Ojo: en la rama donde se construya Manna rust hay que quitar `.github/workflows/instaladores.yml`, que al publicar una versión le adjuntaría los instaladores de Manna web. `nv` está en la 1.71.1 (no en la 1.73.1); E0 la sube a la 1.73.2 antes de congelar la nube.
- Para el siguiente: no escribir código de la app hasta que el dueño apruebe el plan. La primera fase con código es E1, una prueba aislada.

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
