# Prueba E1: la sesión manual con el dueño (Mac)

Lo que no se puede comprobar sin una persona delante: los puntos 1, 2, 3 (teclado y parpadeo), 5, 6, 7 y 11 de la fase E1 (`docs/plan-escritorio-rust.md`, sección 13). Lo automático ya está en `RESULTADOS.md`. Cada resultado se anota en la columna «Mac» de la tabla de `RESULTADOS.md`: sí, no o un número, y una frase si algo sorprende.

Se hace fuera de un culto y con **cuentas de prueba** (Google y WhatsApp), nunca las de la iglesia.

## Antes de empezar

1. Conectar la **pantalla externa o el proyector** antes de abrir la app.
2. Cerrar la demostración y cualquier Manna de prueba: la app usa el puerto **8123** y se niega a abrir si está ocupado.
3. Tener a mano: una cuenta de Google de prueba, un teléfono con WhatsApp de prueba, una presentación de PowerPoint **con animaciones** (de «Presentaciones pruebas/») y un video de **10 minutos o más**.
4. Si se cambió algo en `prueba-e1/app/`, compilar otra vez (unos 40 s):

```sh
cd /Users/angeldelosriosnieto/Documents/Deep/Manna/.claude/worktrees/prueba-app-nativa/prueba-e1/app
source ~/.cargo/env
npx --yes @tauri-apps/cli@2.13.0 build --bundles app
```

## Abrir la app

En una Terminal, este comando (lo mismo para reabrirla en cada paso):

```sh
cd /Users/angeldelosriosnieto/Documents/Deep/Manna/.claude/worktrees/prueba-app-nativa
MANNA_HIMNARIO="/Users/angeldelosriosnieto/Documents/Deep/Manna/Contenido/Himnario" "prueba-e1/target-b/release/bundle/macos/Manna E1.app/Contents/MacOS/manna-e1" --pantalla-completa --ua-safari
```

- Es la versión de la decisión 86, compilada en `target-b`. Antes de abrirla, **cerrar la anterior** (la de `target/`): las dos usan las mismas sesiones de Google y WhatsApp y no deben abrirse a la vez. Compilarla otra vez: el mismo comando de «Antes de empezar», con `CARGO_TARGET_DIR=../target-b` delante de `npx`.
- La primera vez después de cada compilación, macOS pregunta si «Manna E1» puede acceder a la carpeta Documentos: **Permitir**. Mientras nadie contesta, Manna web no arranca (eso explicaba los arranques de 39 y 59 s).
- Abre Manna web como andamio, con **datos temporales** (`$TMPDIR/manna-e1`, que se conservan entre aperturas de la sesión) y el himnario de verdad, solo para leerlo.
- Arriba hay una **tira**: «Control» y «Navegador». Debajo se ve uno de los dos, a toda la ventana. Con el navegador, la tira suma las pestañas y, debajo, la dirección y los mandos de Manna.
- La Terminal muestra lo que pasa, en líneas «E1 …». Ahí mismo se pueden escribir órdenes: `cuadros` (punto 6), `medir` y `cerrar`.
- Para cerrarla: `cerrar` en la Terminal, Cmd+Q o cerrar la ventana.

## Punto 5 · Pantalla completa y proyección (primero, porque lo usan los demás)

- Mirar: la ventana principal ocupa toda la pantalla del Mac y la de proyección toda la externa, **las dos a la vez**. La Terminal dice `E1 proyeccion_abierta pantalla=…`.
- En el control, proyectar un versículo: se ve en la externa.
- Sin pantalla externa, la Terminal dice `E1 sin_segunda_pantalla` y no se abre la proyección (es la regla).
- Anotar: sí o no, y si alguna de las dos quedó en un Espacio aparte o en la pantalla equivocada.

## Punto 3 · Teclado y parpadeo de las vistas hijas

- Escribir en el buscador de la Biblia del control, luego en la dirección de la barra, luego en un campo de una página de la pestaña, y volver al control.
- Mirar: cada letra va a donde está el foco, sin **letras dobles** (fallo #8705) ni caracteres raros con las **flechas** (#10194).
- Salir de la pantalla completa (Ctrl+Cmd+F) y cambiar el tamaño de la ventana arrastrando la esquina. Mirar: las tres partes se acomodan **sin parpadear** ni dejar huecos.

## Punto 1 · Google (los cinco pasos de la sección 5, en Mac)

1. Barra → «Pruebas…» → `accounts.google.com`. Iniciar sesión con la cuenta de prueba. Anotar si entra o si Google dice «Este navegador o esta app podrían no ser seguros».
2. Barra → `www.youtube.com` y `drive.google.com`: ¿se ve la sesión? Cerrar la app, abrirla con el mismo comando, ir a YouTube: ¿sigue la sesión?
3. Barra → `www.canva.com/login` → «Continuar con Google». Debe abrirse una **ventana aparte** (la Terminal dice `E1 emergente_ventana`). ¿Termina el ingreso y vuelve a Canva con la sesión abierta?
4. Barra → «Ventanas emergentes y descarga»:
   - «Ventana emergente con tamaño»: se abre en una ventana aparte (`E1 emergente_ventana`).
   - «Enlace con target=_blank»: se abre en la misma pestaña (`E1 emergente_a_pestana`).
5. **A la semana**: abrir la app y repetir el paso 2. Anotar la fecha.

## Punto 2 · WhatsApp Web

1. Barra → `web.whatsapp.com`. Si dice que el navegador no es compatible, cerrar la app y abrirla con `--ua-safari` al final del comando (se presenta como Safari; es la única excepción a «no disfrazar el navegador»). Anotar con cuál funcionó.
2. Vincular con el teléfono de prueba (código QR).
3. Cerrar la app y abrirla con el mismo comando: ¿sigue vinculado?
4. Abrir un archivo recibido y descargarlo: debe llegar a `$TMPDIR/manna-e1/descargas` y la barra lo avisa en verde (punto 4 con un caso real).

## Punto 6 · El himno y diez minutos de video

1. En el control: Himnario → un himno → proyectar. Mirar: **suena por la proyección sin tocarla** (sin hacer clic en la ventana de proyección).
2. Medios → subir el video de 10 minutos → proyectarlo y dejarlo correr entero, con el control abierto.
3. Al terminar, escribir `cuadros` en la Terminal. Sale `E1 cuadros … total=<cuadros> perdidos=<perdidos>`. Anotar el porcentaje perdido (la meta es menos del 0,5 %) y si se vio algún salto.

## Punto 7 · DeckCraft con animaciones, una capa transparente y el texto fijo

1. Medios → subir la presentación con animaciones. Si Manna ofrece instalar «DeckCraft con animaciones», instalarlo (baja de GitHub).
2. Proyectarla y pasar con «Siguiente». Mirar: las **animaciones** se ven en la proyección (es la ventana del sistema, no Chrome).
3. Páginas web → subir el archivo `prueba-e1/capa-transparente.html` → ponerlo en la **capa 1**. Mirar: la franja roja se mueve **encima** de la diapositiva y deja ver la diapositiva alrededor.
4. Textos → texto fijo → ponerlo en la **capa 2**. Mirar: se ve encima de todo.

## Punto 11 · Compartir una pestaña

Ya hecho en la primera sesión (`RESULTADOS.md`): solo ofrecía ventanas del Mac. Lo nuevo está en «Decisión 86».

1. En el control: Páginas web → «Compartir una pestaña».
2. Anotar qué pasa: si sale una ventana del sistema para elegir qué compartir, qué ofrece (pestañas, ventanas o pantallas) y si la imagen llega a la proyección. Si no se puede, anotar el mensaje: con eso se decide Q6 (reemplazarla).

## Decisión 86 · El navegador entero, sus pestañas y compartirlas

Lo automático ya pasó (`RESULTADOS.md`, «Decisión 86»). Aquí, lo que necesita los ojos y las manos del dueño, con la pantalla externa conectada.

**Hecho cuando** el dueño confirma cada punto:

1. **Control y navegador, de uno a otro.** Pulsar «Navegador» y «Control» en la tira, y luego **Cmd+Mayús+M** con el foco en el control, en la dirección y dentro de una página (por ejemplo, escribiendo en WhatsApp). Mirar: cambia siempre, el navegador ocupa toda la ventana y la proyección no cambia.
2. **Los mandos a mano.** Proyectar un versículo desde el control, pasar al navegador y usar la tira: «Siguiente ▶», «◀», «Negro» y «Solo fondo» (pulsado otra vez, vuelve). Mirar: la proyección obedece y la tira dice lo que está al aire.
3. **La dirección de la página.** Abrir un video de YouTube: la barra muestra su dirección (para copiarla sin el botón «Compartir» de YouTube) y cambia al ir a otro video.
4. **Pestañas.** «+» abre una pestaña nueva. Abrir WhatsApp, YouTube (con un video a medias) y Drive, cada uno en la suya, y pasar de una a otra. Mirar: cada una sigue donde estaba, sin volver a cargar (el video sigue en su minuto). «×» la cierra. Un enlace que pide otra ventana (`target=_blank`) se abre en una pestaña nueva.
5. **La página de inicio.** En una pestaña nueva están las **favoritas** y **las más usadas**. Fijar una con «Fijar» o con ☆ en la barra (se pone ★); quitarla con «Quitar» o con ★. Cerrar la app y abrirla: siguen ahí.
6. **Compartir esta pestaña.** Con YouTube delante, «Compartir esta pestaña». Mirar: la pestaña se ve en la proyección sin ninguna ventana del sistema, y se puede seguir usando (desplazarse, pausar). Con «Negro», la proyección queda en negro y al quitarlo vuelve. «Dejar de compartir» la quita. Al volver al control, la proyección se queda con el último cuadro (es lo esperado en esta prueba). Al cambiar de pestaña, se comparte la nueva.
7. **Una descarga.** Descargar un archivo en WhatsApp: la tira dice «Descargado: <nombre del archivo>».
8. **La memoria con sesiones.** Con WhatsApp, YouTube y Drive abiertos y con sesión, en otra Terminal: `cd /Users/angeldelosriosnieto/Documents/Deep/Manna/.claude/worktrees/prueba-app-nativa && node prueba-e1/medir.mjs memoria`. Anotar lo que dice, después de abrir cada una.

## Al terminar

- Cerrar la app. A los 5 s no debe quedar nada suyo (`pgrep -fl manna-e1` no muestra nada).
- Anotar los resultados en `RESULTADOS.md`.
- Para borrar lo que dejó la prueba en este Mac (también las sesiones de Google y WhatsApp de prueba):

```sh
rm -rf "$TMPDIR/manna-e1" ~/Library/WebKit/es.manna-iglesia.prueba-e1* ~/Library/Caches/es.manna-iglesia.prueba-e1* ~/Library/Application\ Support/es.manna-iglesia.prueba-e1*
```

## En Windows (PC de Leidy): Google y WhatsApp

Ya están en el PC de Leidy, en `%TEMP%\claude\e1`: la app (`manna-e1.exe`, compilada por GitHub con los arreglos de Windows), Manna web (`web-e1`) y los guiones de `prueba-e1/windows/`. Para ponerla al día: `gh run download <ejecución> -n manna-e1-windows` y copiar `manna-e1.exe` allí.

**Abrirla**, con el dueño frente al PC de Leidy y la pantalla del televisor conectada si se quiere la proyección. Desde el Mac:

```sh
ssh windows 'powershell -NoProfile -ExecutionPolicy Bypass -File $env:TEMP\claude\en-sesion.ps1 -Script $env:TEMP\claude\e1\lanzar-e1.ps1 -Minutes 60'
```

- Se abre a pantalla completa en la pantalla principal, con Manna web como andamio (nombre en la red `manna-e1-win`, puerto 8123, datos temporales).
- Detrás queda una ventana de PowerShell: es la de la tarea que abre la app. No se cierra mientras se prueba.
- En Windows, WhatsApp Web no necesita `--ua-safari`: WebView2 se presenta como Edge.
- Para cerrarla: Alt+F4, o desde el Mac `ssh windows 'Add-Content $env:TEMP\claude\e1\ordenes.txt cerrar'`. Después, ningún `node.exe` de `web-e1` debe quedar (`prueba-e1/windows/nodos.ps1`).

**Hecho cuando:**

1. **Los arreglos, a ojo.** No sale ninguna consola negra de `node.exe`. El control y el navegador llenan toda la pantalla, sin franjas. Un clic de ratón en una página del navegador la usa.
2. **Google** (punto 1, los pasos de la sección 5): «Navegador» → «+» → `accounts.google.com`, entrar con la cuenta de prueba; luego YouTube y Drive; cerrar y abrir; «Continuar con Google» en un sitio de terceros (ventana emergente aparte).
3. **WhatsApp** (punto 2): `web.whatsapp.com`, vincular con el teléfono de prueba, cerrar y abrir: sigue vinculado. Descargar un archivo: llega a `%TEMP%\manna-e1\descargas` y la tira dice su nombre.
4. **Compartir una pestaña** en Windows todavía no está hecho (diseño en `RESULTADOS.md`): «Compartir esta pestaña» pone Manna en «Pestaña compartida» sin imagen. No se prueba.

Lo mismo, más el punto 12: instalar el `.exe` del instalador en un Windows limpio y anotar paso a paso lo que muestra Windows (SmartScreen, «Más información», «Ejecutar de todas formas»).
