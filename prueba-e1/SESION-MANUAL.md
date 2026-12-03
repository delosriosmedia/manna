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
MANNA_HIMNARIO="/Users/angeldelosriosnieto/Documents/Deep/Manna/Contenido/Himnario" "prueba-e1/target/release/bundle/macos/Manna E1.app/Contents/MacOS/manna-e1" --pantalla-completa
```

- Abre Manna web como andamio, con **datos temporales** (`$TMPDIR/manna-e1`, que se conservan entre aperturas de la sesión) y el himnario de verdad, solo para leerlo.
- La ventana tiene tres partes: a la izquierda, el **control** de Manna web; a la derecha, arriba, una **barra** (atrás, «Pruebas…» y la dirección) y debajo la **pestaña**, con su propio perfil.
- La Terminal muestra lo que pasa, en líneas «E1 …». Ahí mismo se pueden escribir órdenes: `cuadros` (punto 6) y `cerrar`.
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

1. En el control: Páginas web → «Compartir una pestaña».
2. Anotar qué pasa: si sale una ventana del sistema para elegir qué compartir, qué ofrece (pestañas, ventanas o pantallas) y si la imagen llega a la proyección. Si no se puede, anotar el mensaje: con eso se decide Q6 (reemplazarla).

## Al terminar

- Cerrar la app. A los 5 s no debe quedar nada suyo (`pgrep -fl manna-e1` no muestra nada).
- Anotar los resultados en `RESULTADOS.md`.
- Para borrar lo que dejó la prueba en este Mac (también las sesiones de Google y WhatsApp de prueba):

```sh
rm -rf "$TMPDIR/manna-e1" ~/Library/WebKit/es.manna-iglesia.prueba-e1 ~/Library/Caches/es.manna-iglesia.prueba-e1
```

## En Windows (PC de Leidy), cuando se suba la rama

El flujo `.github/workflows/prueba-e1.yml` deja el artefacto `manna-e1-windows` (el `.exe` suelto y su instalador, sin firmar). La app necesita una copia de esta rama para abrir Manna web: se le dice dónde con `MANNA_WEB`, y Node.js tiene que estar en el PATH:

```powershell
$env:MANNA_WEB = "C:\ruta\a\la\copia\de\prueba-app-nativa"
.\manna-e1.exe --pantalla-completa
```

Los mismos puntos, más el 12: instalar el `.exe` del instalador en un Windows limpio y anotar paso a paso lo que muestra Windows (SmartScreen, «Más información», «Ejecutar de todas formas»).
