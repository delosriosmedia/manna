# Sistema de diseño de Manna

Cómo se ve y se siente la interfaz de control de Manna, y por qué. Lo lee quien vaya a crear o tocar una pantalla, sea una persona o un asistente. Los valores viven en `web/core/app.css`; este documento explica las reglas para usarlos.

**Rediseño «Escenario» terminado** (fase 13 de `docs/PLAN.md`, decisión 32; siete partes): la piel (color, letra, formas y cristal: secciones 2, 4 y 5), la estructura de capas (secciones 7 y 12), «Buscar en todo», los módulos medidos por su cajón, las funciones (Inicio y PIN, Presentador, revisión del equipo), los ajustes del dueño (PIN de 4 cifras, cajones que se redimensionan y versión reducida con lo esencial, escuchar en el celular) y las pruebas y documentos.

Referencias: [taste-skill](https://github.com/Leonxlnx/taste-skill) (disciplina contra el aspecto genérico) y [awesome-design-md](https://github.com/voltagent/awesome-design-md) (este formato, y los sistemas de Linear, Raycast y Spotify).

## 1. Carácter

Manna es una **herramienta de operación en vivo**: la usa un voluntario, durante una reunión, con el tiempo justo y a veces a oscuras junto al proyector. No es una página de presentación.

- **El contenido manda.** La interfaz es oscura y neutra; el color lo pone lo que se proyecta.
- **Memoria muscular.** Cada cosa está siempre en el mismo sitio. Nada se mueve solo, nada parpadea.
- **Densa pero tranquila.** Mucha información a la vista, separada por líneas finas y espacio, no por cajas.
- **Sin sorpresas en directo.** Lo que está al aire es inconfundible y los mandos para gobernarlo están siempre a la vista.

Diales (escala de taste-skill): variedad 3, movimiento 3, densidad 7.

## 2. Color

Solo modo oscuro: se usa junto a un proyector, y un panel claro deslumbra.

| Ficha | Valor | Uso |
| --- | --- | --- |
| `--canvas` | `#05070a` | Suelo de la app. Nunca negro puro. |
| `--s1` `--s2` `--s3` | `#0c0f14` `#131720` `#1b202a` | Escalera de superficies sólidas: paneles, controles, estado activo o pulsado. |
| `--line` `--line-2` | `#1e2430` `#2b3341` | Líneas de 1 px: separadores y bordes. |
| `--glass-1` `--glass-2` `--glass-3` | 55 %, 74 % y 92 % de opacidad | **Cristal** para lo que flota: barras y fichas, cajones (también «En vivo», el panel derecho), y hojas (ventanas, menús, avisos). Con `--glass-line` de borde y `--blur-1` / `--blur-2` de desenfoque. Lo que flota sobre la proyección, que puede ser una diapositiva blanca, lleva el texto secundario más claro (`--ink-3` pasa a `#cdd3dd` en barras, dock y «En vivo», y a `#b9c1cd` en el cajón): así se lee a 4,5:1 sobre blanco y sobre negro (lo mide la auditoría). |
| `--ink` `--ink-2` `--ink-3` | `#f1f4f8` `#c4cbd6` `#9aa3b2` | Texto principal, de lectura y secundario. |
| `--ink-4` | `#5b6375` | Solo decorativo o deshabilitado: no alcanza el contraste mínimo. |
| `--accent` `--accent-hover` | `#5ce8ff` `#8af0ff` | **El único acento**, el cian de la M: selección, acción principal, foco. |
| `--live` `--live-ink` | `#e0383e` `#ffaaad` | **Rojo: solo "al aire"** y acciones destructivas. |
| `--live-strong` `--on-live` `--live-line` | `#d02f35` `#fff` 50 % | El rojo de fondo de una etiqueta o un botón «al aire» con texto blanco encima (5:1; con `--live` el blanco se queda en 4,4:1), y el borde de una fila al aire o con error. |
| `--media-bg` `--scrim` `--shadow-color` | negro, negro al 75 %, negro al 55 % | Detrás de una miniatura que no llena su recuadro; fichas sobre una miniatura (duración, subtítulos); la sombra de lo que flota. |

Reglas:

- **Un acento, el cian de la M.** Si algo necesita destacar y no es selección, acción principal ni foco, no se colorea: se resuelve con peso o posición.
- **Rojo significa "al aire".** Un borde rojo en un monitor, una fila o una miniatura quiere decir que eso se está proyectando. No se usa para adornar.
- **El color por tipo vive solo en el icono del elemento** (`.kind.k-<tipo>`): azul Biblia, violeta himno, verde imagen, coral video, arena diapositivas, verde claro páginas. Nunca en botones, textos ni fondos de panel.
- **Cristal solo en lo que flota** (ventanas, menús, avisos y, desde la parte 2, todo lo que va sobre la proyección). Donde el navegador no desenfoca (televisores, celulares viejos), las fichas de cristal pasan solas a sólidas (`@supports` en `app.css`), para que el texto se siga leyendo.
- Sombras solo en lo que flota.
- Texto sobre cian: `--on-accent`. Texto rojo sobre oscuro: `--live-ink`. Texto sobre rojo: blanco.

## 3. Marca

El logo es una **M de luz**: tres barras a cada lado y la M al centro, con un degradado de cian (`#00ffff`) a blanco y un resplandor. Está en vector, reconstruido a partir del arte original del dueño.

| Archivo | Qué es | Dónde se usa |
| --- | --- | --- |
| `instalacion/icono/manna.svg` | **Original en vector**: la marca sobre su ficha oscura de esquinas redondeadas. De aquí sale todo lo demás. | — |
| `web/logo.svg` | Copia del anterior para la interfaz. | Barra de módulos, pestaña del navegador. |
| `web/marca.svg` | La marca sola, sin ficha, con su resplandor. | Pantalla de inicio, "Acerca de", pantalla de apagado. |
| `web/icono.png`, `web/icono-180.png` | PNG de 128 px y de 180 px a sangre. | Pestaña en navegadores sin SVG; icono al añadir a la pantalla de inicio del celular. |
| `instalacion/icono/manna.ico`, `manna.icns` | Iconos del sistema. | Acceso directo en Windows, app en Mac. |
| `instalacion/icono/instalar.ico`, `instalar.icns` | El icono con un engranaje (`gear-six` de Phosphor) en un círculo del cian del borde, abajo a la derecha. | Los instaladores de la carpeta Manna. Se generan con `node scripts/generar-iconos.mjs instalar`. |
| `docs/logo.png` | PNG de 256 px. | README. |

Reglas:

- El cian del logo es también el acento de la interfaz (sección 2). El logo no se redibuja, no se recolorea y no se le quita el resplandor. Si cambia el dibujo, se edita el vector y se ejecuta `node scripts/generar-iconos.mjs`, que regenera todos los formatos.
- **Icono con ficha** para tamaños pequeños (44 px en la barra). **Marca sola con el nombre** para presentar la app: la marca, "MANNA" y "Church projection app" debajo, y la versión.
- El nombre "MANNA" del logotipo va en mayúsculas, peso 700 y espaciado amplio. Es la única excepción a las reglas de tipografía, y solo en el logotipo.
- **La versión se muestra junto al logo** (bajo el icono en la barra, bajo el nombre en inicio y en "Acerca de"). Sale de `package.json`.
- El logo vive sobre fondo oscuro. No se coloca sobre el cian ni sobre fondos claros.

## 4. Tipografía

- **Geist** para toda la interfaz (web, celulares y la ventana de Manna rust), **Geist Mono** para números de versículo, teclas y direcciones. Van incluidas en `web/vendor/geist-sans/` y `web/vendor/geist/`, con su licencia libre (la iglesia puede no tener internet).
- Base de 13 px (15 px en pantallas táctiles). Texto bíblico de lectura: 15-16 px con interlineado 1.5. Geist es más estrecha que Sora (decisión del dueño, 2026-12-06: Geist en la app y en los celulares): los textos de botones y pestañas se prueban en la auditoría de pantallas. Sora sigue en `web/vendor/sora/` solo porque el texto fijo la ofrece entre sus letras.
- Pesos: 400 texto, 500 controles y etiquetas, 600 títulos y lo seleccionado. 800 solo en la acción principal grande y en el nombre del logotipo.
- Títulos de módulo: 17 px / 600 con espaciado -0.01em. Títulos de sección: 15 px / 600.
- Cifras tabulares activadas en toda la app (`font-feature-settings: 'tnum'`).
- **Mayúscula solo inicial.** Nada de TÍTULOS EN MAYÚSCULAS ni Cada Palabra Con Mayúscula (salvo el nombre del logotipo y las etiquetas pequeñas de sección, como «AL AIRE» o «SIGUE»).
- La tipografía de lo proyectado es otra cosa: la elige el usuario en Ajustes.

## 5. Forma y espacio

- **Formas:** **píldora** en botones, fichas, búsquedas y grupos de una sola elección; 10 px piezas pequeñas e iconos de tipo; 14 px campos y filas; 22 px paneles y monitores; 28 px ventanas.
- **Espaciado:** múltiplos de 4 px. Dentro de un control, 8-12; entre controles, 6-12; relleno de panel, 16-20.
- **Altura de control:** 30 px con ratón, 38 px con dedo (`--control`, cambia sola con `pointer: coarse`); en la tableta en horizontal (860 px o más), 35 px con dedo. **Lo pulsable con el dedo mide 35 px como mínimo** (`--tap`), a petición del dueño (2026-10-17, fase 25: todo un poco más pequeño, para que haya más espacio; antes, 40 y 36).
- **Sin zoom del navegador en el celular** (pedido del dueño, 2026-10-29): la página no deja agrandar con dos toques rápidos ni al tocar un campo para escribir (`maximum-scale=1, user-scalable=no` en la cabecera de cada página y `touch-action: manipulation`), para que la interfaz se quede siempre entera. Lo que hay que ver más grande se agranda con el tamaño de la interfaz. Lo que se toca responde al apoyar el dedo cuando cuenta cada toque (el teclado del PIN).
- **Tamaño de la interfaz** (1.31): en Ajustes, «Este dispositivo», un deslizador entre una A pequeña y una A grande, sin números, agranda toda la interfaz de ese dispositivo del tamaño de arriba (el mínimo) hasta un 8 % más (un poco menos de lo que medía antes de la fase 25). Es un `zoom` de la página: todas las medidas crecen igual, la proyección no cambia. La auditoría se pasa también al máximo (`grande`).
- **Listas densas:** filas separadas por espacio y un fondo al pasar o seleccionar. Sin tarjetas con borde y sombra.

## 6. Iconos

- Una sola familia: **Phosphor**, trazo regular. Se usan con `icon('nombre')` de `web/core/icons.js`.
- **Sin emojis** en la interfaz.
- Para añadir uno: `scripts/actualizar-iconos.mjs`. No se dibujan iconos a mano. **Excepciones propias (a petición del dueño):** `qr-mini` (un código QR de tres esquinas y tres módulos, que se lee desde 14 px), `pantalla-negra` (para «Negro»: una diapositiva con el cristal negro de verdad, sin el pie del monitor del proyector; los dos están en la constante `CUSTOM` del guion para que regenerar el sprite no los borre) y el wifi de la barra de arriba (`web/modules/system/conexion.js`, fuera del sprite: sus tres ondas son elementos aparte para encenderlas una tras otra).
- Un botón que solo tiene icono lleva `aria-label`.

## 7. Estructura

«Escenario» (`web/core/shell.js` coloca las piezas; `web/modules/projection/escenario.js` las hace): lo que está al aire ocupa el fondo de la pantalla y, encima, en cristal, lo que lo gobierna. Cada capa flotante se cierra al tocar fuera y con Esc.

| Pieza | Qué contiene |
| --- | --- |
| **Fondo** | La proyección en vivo, entera (16:9) y centrada, con lo que se ve en ella: el zoom de una imagen y el **punto rojo** del Presentador; lo que sobra alrededor, su propio fondo desenfocado, y la proyección se desvanece en sus bordes hacia él (a los lados o arriba y abajo, según la forma de la pantalla), sin corte. Con «Señalar» o «Mover» encendido, el dedo o el ratón sobre el fondo señalan o mueven. Fuera del equipo principal se dibuja ligera: un video se ve en movimiento y sin sonido con su vista previa pequeña (`preview`; hasta que exista, su imagen), y una capa con una página web, como una tarjeta con su nombre. Un velo oscuro arriba y abajo para que se lea lo de encima. |
| **Barra de arriba** | Tres columnas (1.31). **A la izquierda**, la marca en su píldora, con aire: el logo de 22 px (en Control total abre y cierra Ajustes, que ya no está en el dock), «Manna» y la versión debajo, y tras una raya el botón de **cambiar de función** (flechas ⇄); en el celular, solo el logo y las flechas. Junto a ella, en otra píldora, **«Solo fondo» (Mayús+C)** (la T tachada: el texto se va) y **«Negro» (Mayús+B)** (una diapositiva negra) como iconos redondos de 30 (con dedo, `--tap`), encendidos en cian; su nombre y su tecla, al apoyar el ratón. **Al centro**, el estado («● AL AIRE» en rojo, «SOLO FONDO», «NEGRO», «NADA») con lo que se ve, en su propia burbuja, aparte de los botones para no confundirse con ellos; los dos lados miden lo mismo, así que queda en el centro, y si falta sitio encoge él (el nombre se corta con «…»). Al final de la burbuja, si hay capas a la vista (fase 31), una pastilla cian con el icono de capas y cuántas hay (su nombre, al apoyar el ratón); en el celular, en la cabecera del cajón. **A la derecha**, en el control del equipo principal, el botón del proyector (en el celular, solo su icono), «Buscar en todo» (en el celular, solo la lupa) y, solo en Control total, una **píldora de cristal** (`.topbar-tools`, alto 36, botones redondos de 30; con dedo, `--tap`) con el **wifi** (conexión por internet; no se ofrece a quien entra por internet) y el **QR** (Dispositivos). Pulsar uno **la abre en su sitio**: crece hacia la izquierda y hacia abajo hasta ser una tarjeta de 360 px (o el ancho de la barra), con el título a la izquierda de los dos botones y lo suyo debajo; lo que está a su izquierda se corre para hacerle sitio y vuelve a su lugar al cerrarse. Se cierra con el mismo botón, con Esc, tocando fuera o con el ratón 2 s fuera; con ella abierta, el otro botón cambia lo que dice. En el celular cubre la barra. Estados del wifi (`data-state`): `off` tachado y tenue; `connecting` gris con las tres ondas encendiéndose una tras otra (1,2 s, en bucle); `on` cian; `unchecked` cian con la onda grande apagada; `error` rojo claro con un punto rojo (también cuando otro equipo usa el túnel, `data-why=busy`). Abierto, dice el estado, la dirección, «Comprobada desde…», el último error y Encender o Apagar. |
| **Dock** (izquierda, centrado) | Primero «En vivo», que cierra el cajón y deja a la vista lo que está al aire (fase 48), y luego un icono por módulo (Ajustes no: lo abre el logo). Pulsar el del módulo abierto cierra su cajón. |
| **Cajón** | El módulo abierto, en **una sola fila de cabecera** (fase 25): el nombre del módulo una vez, sus controles y, a la derecha, ampliar o estrechar, y cerrar (el shell los pone arriba a la derecha de la cabecera del módulo, en su primera fila pase lo que pase, y lo demás se reparte en el sitio que dejan; en el cajón reducido del celular, que esconde la cabecera de algunos módulos, van en la fila propia del cajón). Con el cajón de 900 px o más, junto a ellos va también el nombre de lo que está al aire (en el celular); con menos, solo «AL AIRE». Si algo no cabe, baja de fila: el buscador primero. Medios lleva una segunda fila con sus categorías; el Orden, con el cajón de menos de 800 px, deja el nombre del módulo al selector del orden en uso. Ancho por defecto (hasta la cola); estrecho, 440 px, que se **ensancha arrastrando su borde derecho** (una rayita que se vuelve cian) entre 360 px y la cola, sin moverse ni taparla, y se recuerda. Se cierra con su icono, con Esc o **tocando el fondo** (la proyección); la cola y la barra de abajo funcionan con él abierto. Al abrir la función no hay ninguno abierto, salvo que la dirección lo diga (`#biblia`). El módulo se adapta al ancho del cajón, no al de la pantalla (ver «Módulos según su cajón», abajo). |
| **«En vivo»** (derecha; hasta la 1.65, «Cola del culto») | El orden del culto para operar: secciones, elementos, lo ya pasado atenuado, lo marcado en cian y lo que está al aire en rojo, con sus pasos debajo (el actual en rojo). Un toque marca la fila, que lleva un ▶ para proyectarla; doble toque e Intro también la proyectan. Arriba, el título (con el nombre del orden en uso debajo, si tiene), «2 de 10» y, a la derecha, el botón de plegar (flecha hacia arriba); plegada queda solo ese botón, en el mismo sitio, con la lista y una flecha hacia abajo. Debajo, las tareas en curso. |
| **Transporte** (abajo, centrado) | **Una sola fila** (fase 25): Anterior, «Siguiente» (cian), en Control total **las capas con algo**, al estilo de la Dynamic Island (fase 34): una isla negra (`--canvas`, píldora) por capa, con el icono de lo que lleva y su número, que brilla en cian (borde y halo) si está encendida; un clic la enciende o la apaga (su nombre, al apoyar el ratón; sin nada en ninguna capa, no sale). La de un temporizador o un cronómetro **es la misma isla, que crece** y lleva dentro, tras una raya fina, la cuenta en cifras y sus botones redondos (2026-10-29: antes era una burbuja aparte, y parecían dos cosas) (empezar o pausar y volver al principio; el +1 min del temporizador, en «Historias», en «Capas» y en sus mandos); en la tableta y en toda pantalla táctil, para dejar sitio a los mandos de lo al aire, la ficha lleva solo el número y, dentro, la cuenta y empezar o pausar; la cuenta en blanco si corre y en rojo claro si acabó. Al aparecer, la isla crece y, con cuenta, se ensancha un instante después hasta llevarla dentro, con un muelle sin rebote (0,5 s; sin animación con «reducir movimiento»), y al pulsar se encogen un poco, **los mandos de lo que está al aire** (si los tiene), el volumen de Manna (corto) y «Más mandos» (abre la capa con todos). Los mandos llevan prioridad: lo que no cabe en el ancho de la barra se queda en «Más mandos» (`@container live`, sin medir con JavaScript); con muy poco sitio (las islas de las capas al lado, sobre todo en una tableta con la interfaz agrandada) se van, por este orden, los tiempos de los lados de la barra de avance, la barra de avance, por dónde va la presentación y cuánto está acercada; las islas se quedan siempre. Un himno, Cantado/Pista, Letra, pausa, saltos y avance; un video, pausa, saltos, avance y subtítulos; una imagen o una diapositiva, **«Señalar» y «Mover»** (sobre la propia proyección de fondo), Completa/Llenar, acercar y «Vista completa»; un pasaje, Versión, Comparar y Versículos. Se aparta tras unos segundos sin mover el ratón y **al tocar el fondo** (salvo con «Señalar» o «Mover»); vuelve al mover el ratón (o con otro toque en el fondo). El cajón y la cola se apoyan en su borde de arriba. |
| **Buscar en todo** (Ctrl K) | Un recuadro arriba, centrado (en el celular, toda la anchura): el campo y lo encontrado por grupos (Biblia, Himnario, Videos, Medios, Diapositivas, Textos, Páginas web), cinco de cada uno como mucho. Con sitio (860 px o más), los principales (Biblia, Himnario y Videos) van en columnas, uno al lado de otro, y el recuadro se ensancha (hasta 1080 px); los demás, debajo, en filas a todo lo ancho. En el celular, todos en una columna. Cada resultado va con su tipo a la izquierda y lo hallado resaltado. El primero va señalado en cian; las flechas mueven la señal. Un toque marca el resultado, que lleva ▶ (proyectar) y, en las funciones que editan el orden, + (añadir al orden); doble toque o Intro proyecta y cierra. Solo en las funciones que preparan el culto (Control total y Alabanza). |

Reglas para un módulo:

- **Módulos según su cajón**: el mismo módulo va en el cajón ancho, en el estrecho de 440 px y en el del celular, y se ordena según el sitio que tiene. Biblia: con 900 px o más, libros, capítulos y versículos en tres columnas; de 600 a 899, libros y capítulos comparten columna; con menos, una columna cada vez (libro → capítulo → versículos) con la ruta arriba. Orden: con 1000 px o más, los pasos del elegido en su columna a la derecha; con menos, bajo el elemento, para que los títulos largos se lean enteros. Himnario: con 900 px o más, la ficha del elegido al lado de la rejilla. Medios: con 720 px o más, las diapositivas de una presentación (con «Ver diapositivas») al lado de la lista; con menos, encima de ella. Por debajo de 600 px la cabecera de un módulo baja su buscador a otra fila, y en la Biblia «Comparar» y «Varios» se quedan solo con su icono; con 380 px o menos (el celular pequeño, o la interfaz agrandada) la Biblia deja también su título, que ya dice el dock, y la versión se estrecha: dos filas de cabecera. En un celular en horizontal el cajón es ancho pero bajo: la Biblia va una columna cada vez, salvo al comparar. La barra de la Biblia (Control total) lleva «Capa» junto a «Proyectar» (fase 34; al comparar, no); en una tableta baja, con el cajón de menos de 440 px, esa barra va en una fila y «Capa» se queda fuera (vuelve al ensanchar el cajón).
- **Versión reducida** (cajón reducido del celular, clase `compact`): solo lo vital para la tarea; lo demás, al ampliarlo. Biblia: la versión y el buscador en una fila, la cita, los versículos y abajo «Añadir» (el icono) y «Proyectar». Orden: solo la lista. Himnario: el buscador, los himnos y abajo el elegido, «Escuchar» y «Proyectar». Medios: las categorías y la lista (con «Ver diapositivas» o «Previsualizar», lo del elemento elegido, encima de ella). Textos: la lista. Páginas web: la lista.
- **Nada se desplaza de lado si no tiene nada al lado**: las filas de botones que no caben bajan a otra (el elemento abierto del Orden); solo se deslizan las tiras hechas para eso (el dock, pestañas, lo reciente, «A continuación», las secciones de Ajustes).
- **Himnario por categorías**: todas plegadas, cada una con su número de himnos y una flecha; se abre la que se toca y se pliega la que estaba abierta. Las de una misma sección del índice van bajo su nombre, un rótulo pequeño en mayúsculas.
- **Letras sin música** (Himnario): una pestaña más, con la misma rejilla (solo los himnos con diapositivas). La barra de abajo pierde el sonido, «Letra» y «Escuchar»; la ficha del elegido muestra sus diapositivas en miniatura, de dos en dos, la primera rotulada «Portada», y tocar una la proyecta.
- **Escuchar en este dispositivo** (fuera del equipo principal): «Escuchar» en el Himnario, en Medios y en un elemento del Orden lo oye antes de añadirlo, en una barra de cristal arriba («Solo en este dispositivo», el título, pausa, avance, tiempo y ×).
- La **ficha del himno elegido** (Himnario, cajón de 900 px o más): a la derecha de la rejilla, con borde a la izquierda; el número grande en cian y la tipografía de cifras, el título y, debajo, la categoría y la duración; luego la letra por partes, con el nombre de cada parte en cian. Sin letra, lo dice. Con la ficha a la vista, la barra de abajo no lleva el botón «Letra».
- **Ajustes** empieza con una fila de botones, uno por sección («Apariencia», «Proyector», «Dispositivos», «Usuarios», «Internet», «Programas», «Este dispositivo», «Apagar», «Acerca de»), que lleva a ella; se desliza de lado si no caben. En «Programas», el que falta y Manna sabe instalar lleva «Instalar», y el que conviene tener al día, «Actualizar». **«Este equipo»** (Manna rust, E5, solo en el equipo principal, tras «Proyector»): tres filas, «Video de fondo del control», «Cristal de la interfaz» y «Presentaciones con animaciones» (si dos animaciones de DeckCraft seguidas van a menos de 30 cuadros por segundo, las presentaciones pasan como imágenes, y el cambio espera a otra diapositiva), cada una con su estado en una frase («Ligero desde hoy, 9:42: la proyección perdía cuadros (1,8 %).») y debajo tres botones en una `.seg` con texto: «Automático», «Completo» y «Ligero». Un ajuste que se enciende solo avisa una vez por sesión en ámbar (`#toast[data-kind='warn']`), nunca en rojo, y no se apaga solo hasta cerrar Manna.
- **Comparar** (Biblia) es un botón que se queda encendido en cian: debajo de la cabecera aparece una fila con «Comparar con», la segunda versión y la disposición, y junto a cada versículo se lee el de esa versión.
- **Biblia al aire** (mandos en vivo de `verses` y `compare`, `web/modules/bible/onair.js`): una fila de tres botones compactos con la altura de los demás mandos, que encogen y recortan su texto (`min-width: 0`) y bajan a otra fila si no caben. «Versión» lleva la sigla y una flecha; «Comparar», el icono de dos columnas (más la sigla de la segunda versión y encendido en cian suave mientras se compara); «Versículos», la cita y una flecha. Los dos primeros abren un `menu()` (la versión al aire, con la nota «al aire»; «Una sola» arriba, separada, al comparar). El tercero abre una capa flotante con el aspecto de un menú (`.menu.verse-pop`, 360 px como mucho): arriba las flechas ‹ › y el capítulo («Juan 3»), después una rejilla de los números del capítulo (cada uno del tamaño de `--control`, también para el dedo; la rejilla se desplaza si no cabe) y, abajo, una línea de ayuda. Lo que está al aire va marcado en rojo «al aire» (`--live-strong`). Se coloca sobre el botón si este está en la mitad de abajo (la barra, la hoja de mandos) y debajo si no, y su alto se limita a lo que queda de pantalla. El foco entra en la capa (en el número al aire) y las flechas lo mueven por la rejilla; ‹ › se apagan en Génesis 1 y Apocalipsis 22. Como toda capa flotante, se cierra al tocar fuera y con Esc, una a la vez: ese toque o esa tecla no cierran también el cajón ni la hoja de mandos.
- **Varios** (Biblia) elige un tramo con dos toques, para el dedo: encendido, una franja cian dice qué toca ahora («Toca el primer versículo del tramo», «Desde el 3: toca el último»), y el primero queda marcado con un borde cian hasta el segundo toque. Mayús + clic sigue sirviendo con ratón.
- El **Orden** (fase 35) lleva bajo la cabecera tres pestañas: «Este orden», «Órdenes» y «Favoritos»; a la derecha, en «Este orden», cuántos elementos y pasos tiene. Si el orden abierto no está en uso, o es de otra persona, lo dice una franja cian suave bajo las pestañas, con su botón («Usar este orden», «Nuevo orden»); debajo, con la misma franja, el aviso de limpiar los órdenes antiguos cuando quedan 5 o menos libres, con «Ver los órdenes». «Órdenes» agrupa por semanas (de domingo a sábado, la más nueva arriba) con un título pequeño en gris («Esta semana · 25 oct. – 31 oct.», «La semana pasada · …», «Del … – …»); cada orden en una fila con borde: el nombre y, debajo, el día, el dueño (si no es tuyo) y cuántos elementos; luego la estrella (cian si es favorito), «Usar» o la insignia cian «En uso» (la fila en cian suave) y el menú. El abierto lleva una raya cian a la izquierda. «Nuevo orden» arriba a la derecha de la lista.

- La **acción principal** (Proyectar) va abajo a la derecha de su espacio de trabajo y es el único botón cian de la pantalla.
- Los **fondos** (Ajustes) son una sola rejilla de cuadros iguales: primero los colores, luego las imágenes subidas y al final un cuadro con «+» y borde punteado para subir otra. El que está puesto lleva borde cian. Lo que se puede hacer con la imagen puesta (eliminarla) aparece debajo, como botón con texto: nada de aspas pequeñas sobre el cuadro, que en un celular no se aciertan.
- Un **aviso que afecta a toda la app** (Manna se actualizó y hay que reiniciarlo) es una franja de cristal con borde cian bajo la barra de arriba, en todos los módulos, con su botón; no se puede cerrar, porque no deja de ser cierto hasta que se resuelve.
- Una **biblioteca** (Medios) es una rejilla de tarjetas, **en grupos por tipo** (imágenes, videos, audios y presentaciones), cada grupo con su título, la marca de su tipo y cuántos hay; un grupo vacío no se muestra. Cada tarjeta: miniatura en 16:9 sobre negro con la marca de su tipo en la esquina (su icono y su color, sobre una ficha oscura), nombre y debajo cuándo se agregó y sus medidas; dentro de cada grupo, de la más antigua a la más reciente; y un menú de tres puntos para lo que no es de todos los días (renombrar, eliminar). La elegida lleva borde cian; la que está al aire, borde rojo y la insignia "Al aire". Al elegir una aparece la barra de acciones.
- Una **elección que se entiende mejor viéndola** (el ajuste de una imagen a la pantalla) se ofrece sobre miniaturas del propio contenido, no con palabras solas: dos botones pequeños con la imagen ya ajustada de cada forma y su nombre debajo.
- El **encuadre** de una imagen al aire se gobierna sobre la imagen entera, atenuada, con un marco cian que señala lo que se ve; debajo, el deslizador de acercar con su valor, y el botón para volver a la vista completa.
- La tarjeta de un **video o audio** lleva sobre la imagen lo que dura (abajo a la derecha) y, si tiene subtítulos, su marca (abajo a la izquierda). Si ya se puede proyectar pero su copia para otras pantallas está en camino, la tarjeta no se atenúa: lo dice en verde («Ya se puede proyectar desde el equipo principal») y debajo va el avance de la copia. Si aún no se puede proyectar, la imagen se atenúa y debajo se dice por qué: una barra con el avance mientras se convierte, o el motivo en rojo con el botón que lo resuelve (Reintentar, Instalar ffmpeg).
- **Páginas web** es una lista de una columna (dos o más en pantallas anchas): cada página en una fila con el icono del globo, su nombre y dónde se ve («Archivo HTML», su sitio, o «en su propia ventana»). La elegida, con la barra de abajo (Añadir al orden, Proyectar). Lo que va en su propia ventana se ve en las demás pantallas como una tarjeta oscura con el globo, el nombre y «Se ve en su propia ventana en el proyector». «Compartir una pestaña» (S35) va en la cabecera, junto a «Agregar página», solo en el equipo principal; mientras se comparte, su ficha va primera y a todo lo ancho, con «Proyectar» (si no está al aire) y «Dejar de compartir», y las demás pantallas la ven como la misma tarjeta oscura, con el icono de compartir y «Se ve en el proyector».
- El **Presentador** (función «Orador completo») no lleva escenario: la diapositiva al aire es la pantalla, 16:9 y lo más grande que quepa en todo lo que deja la columna de la derecha (todas las diapositivas); debajo, la anterior y la siguiente, pequeñas y lado a lado; a la derecha, sus diapositivas y una columna con los versículos del mensaje, cada uno con su «Encima» y «Otra cita» (la hoja «Versículo», en una ventana, con el teclado del computador); con borde rojo y **nada encima** (se puede señalar en cualquier punto). Arriba, «Señalar», «Mover» y «Restablecer» (deja la imagen entera; apagado si ya lo está) en una píldora de cristal con una línea que dice qué hace el dedo; debajo, en otra píldora, Anterior (solo flecha), «Siguiente» (ancho, cian; «Empezar» si no hay ninguna de esa presentación en pantalla) y «Negro». La columna de la derecha, en cristal: la **anterior** y la **siguiente**, del mismo tamaño y una al lado de la otra («Es la primera» y «Fin de la presentación» en los extremos), los mandos del encuadre y todas las diapositivas, con la que está al aire en rojo. «Señalar» y «Mover» se apagan con otro toque: sin ninguno, tocar la grande pasa como en «Historias» (a la derecha avanza, a la izquierda vuelve). En el escritorio se empieza con «Señalar»; en el celular, sin ninguno, y todo va en una columna que se desplaza: la grande arriba, los botones, las herramientas y después la columna de la derecha. El puntero en la proyección es un punto rojo con halo y borde blanco fino, como un láser. Con una **página web** elegida no hay «Mover», ni siguiente, ni rejilla: la grande, «Señalar» y la fila de botones, cuyo botón ancho dice «Proyectar» hasta que la página está al aire.
- **Preparar el culto** y **Administrar la iglesia** (en la nube, fase 36) tampoco llevan escenario: no hay nada al aire. **Pestañas**: el dock, con el icono y el nombre de cada módulo, a la izquierda en el escritorio y en el celular en horizontal (sin nombres) y abajo, de punta a punta, en el celular en vertical; el módulo elegido ocupa el resto en un panel de cristal sobre el suelo, con la marca al principio de su cabecera. En lugar de «Proyectar», **«Añadir al orden» es la acción principal** (cian) e Intro añade. La de administrar tiene una sola pantalla (los usuarios) y no lleva pestañas.
- La **barra de abajo** (con ratón y en pantalla ancha) se aparta sola, desvaneciéndose, tras 2,5 s sin mover el ratón ni pulsar una tecla, como en un reproductor de video; cualquier movimiento la trae. No se aparta con el ratón encima, con algo suyo con el foco ni con un menú o una ventana abiertos. En pantallas táctiles no se aparta.
- El **volumen de Manna** está siempre a la vista, suene algo o no: en la barra de transporte y, en el celular, bajo los modos. En el Alabanza, en el celular, es más grande. Los mandos de lo que suena no lo repiten.
- Los **mandos de lo que suena** van en este orden, de arriba abajo: transporte (volver al principio, el botón ancho de pausar o reproducir, −10 y +10), barra de avance con el tiempo a cada lado y, solo si los hay, subtítulos: un botón que los muestra y, si vienen en más de un idioma, una lista a su lado para elegirlo. Si ninguna pantalla puede sonar, se dice en cian bajo el volumen.
- Lo que **no se sube, sino que se pide con un dato** (YouTube, en Medios: un enlace) va en la cabecera, junto al botón de subir: un campo con su icono y su botón («Añadir»), y al lado «Varios» (1.33), que abre la misma lista para revisar que las citas del Orden. En el cajón mediano ocupa una fila entera; en el estrecho y en las pantallas bajas, «Añadir», «Varios» y «Subir» van solo con su icono, en la fila del campo. En un cajón de menos de 370 px (celular pequeño) «Varios» no cabe: «Añadir» con el campo vacío abre la misma ventana.
- **Categorías que crea la iglesia** (Medios): chips en una fila dentro de la cabecera, que se desliza si no caben: «Principal» (lo que no está en ninguna), cada categoría con cuántos elementos tiene y, al final, «Nueva categoría» con borde de trazos. La elegida va en cian y lleva a su lado su menú (⋯: renombrar, eliminar). Cada elemento está en una sola. Se le cambia arrastrándolo hasta el chip (con el dedo, tras mantenerlo pulsado un momento): mientras se arrastra, una etiqueta con su nombre sigue al puntero, los chips llevan borde de trazos en cian y el de debajo se llena de cian. En una pantalla baja comparten fila con el campo y «Subir». Lo que tarda en llegar aparece enseguida como tarjeta atenuada con su barra de avance, igual que una conversión.
- El **aviso de que falta un programa** sale solo en la parte del módulo a la que afecta (en Medios, el de ffmpeg solo en la pestaña Audios). En el celular ocupa lo justo: el texto, los botones en una fila y el aspa de cerrar en la esquina. En la tableta baja, todo en una fila: el texto se parte y los botones no.
- Un **catálogo grande y numerado** (Himnario, más de seiscientos himnos) es una rejilla de fichas pequeñas e iguales: el número arriba, grande y en la tipografía de cifras, y el título debajo en dos líneas como mucho. No llevan imagen: se reconocen por el número. La elegida va en cian; la que está al aire, con borde rojo y su insignia. La misma rejilla se ve entera («Todos»), partida en grupos («Categorías»), cada uno con su nombre grande y cuántos himnos tiene, o solo con los favoritos («Favoritos») o con los que tienen diapositivas («Letras sin música»). Un favorito lleva una estrella cian arriba a la derecha (la insignia «Al aire» la tapa).
- **Buscar en un catálogo** sustituye la rejilla por una lista de lo encontrado, por niveles, con el número a la izquierda y, si se encontró en la letra, la parte («Estrofa 2») y el renglón con lo encontrado resaltado. Enter va al primero (o al señalado con las flechas) y deja el buscador, para que otro Enter lo proyecte.
- Una **elección entre dos formas del mismo contenido** (un himno cantado o con la pista) son dos botones juntos, uno encendido en cian: en la barra de acciones antes de proyectar, y arriba de los mandos mientras está al aire. Lo que no se puede elegir en ese equipo se ve apagado y dice por qué al pasar el cursor.
- Lo que conviene **revisar en una carpeta de contenido** (videos que faltan, letras que no cuadran) no interrumpe: es un botón discreto en cian en la cabecera («2 avisos») que abre la lista, dicha en frases.
- **Textos** se escribe en la misma pantalla: a la izquierda, los guardados (su tipo con un icono, su primera línea y quién lo dijo o cuántas partes tiene); a la derecha, el editor: «Texto | Cita | Fijo» en chips, el texto en un área grande, el autor solo si es cita (con «—» delante) y debajo cuántas partes salen y «Guardar». Con «Fijo», el cuadro de escribir más bajo (un texto fijo es corto) y su aspecto en filas de chips con la vista previa (16:9, sobre el fondo de Ajustes; la píldora y la franja llevan un borde sutil, claro sobre su placa oscura y oscuro sobre la clara, para verse también sobre un fondo de su mismo tono): con sitio (el editor de 520 px o más), las opciones a la izquierda y la vista previa a la derecha, pegada arriba mientras se bajan; si no, la vista previa a todo lo ancho encima de las opciones, pegada salvo en pantallas de menos de 600 px de alto. Nunca más estrecha que su columna mientras se pega: lo que pasa por detrás asomaría a los lados (así se vio en un portátil de la iglesia, 2026-10-29). En el cajón estrecho, una cosa cada vez, con «Textos» para volver. La acción principal, «Proyectar», en la barra de abajo.
- Una **biblioteca de cosas con partes** (Medios › Presentaciones): en cuadrícula, cada presentación es una tarjeta como las demás (la portada arriba; debajo, su nombre en hasta dos líneas y cuántas diapositivas tiene); en lista, una por fila con la portada pequeña. **Tocar una solo la elige** (cian; la que está al aire, en rojo con su insignia): la lista no cambia. La barra de acciones dice qué diapositiva se va a proyectar ("Diapositiva 3 de 12"; con el cajón de menos de 720 px, "3 de 12"), en gris de qué presentación, y ofrece **«Ver diapositivas»** («Ocultar diapositivas» si se ven; en el cajón de menos de 600 px, en su propia fila, encima de «Añadir al orden» y «Proyectar»; en el celular en horizontal, solo su icono, para que la barra quepa en una fila). ↑ ↓ mueven la diapositiva elegida solo si se ven. Sus diapositivas, **grandes** (la imagen entera, no la miniatura), una debajo de otra con su número y, solo con mucho sitio, más de una por fila, se recorren deslizando; se ven **al lado de la lista** con el cajón de 720 px o más, con su nombre arriba y una × para cerrarlas; con menos, **encima de la lista, como una pestaña aparte**, con «‹ Presentaciones» para volver, y la lista sigue donde estaba. Cerrarlas no cambia lo elegido; con ellas abiertas, elegir otra presentación muestra las suyas.
- **Tocar un elemento de Medios solo lo elige** (cian), en cuadrícula y en lista: ninguna tarjeta ni fila cambia de tamaño, para no perder el sitio, y menos en el celular. Lo que se quiera ver en grande se pide con **«Previsualizar imagen»** o **«Previsualizar video»** en la barra de acciones («Ocultar la vista previa» si se ve; misma colocación y mismas medidas que «Ver diapositivas»): sale donde saldrían las diapositivas, al lado de la lista con el cajón de 720 px o más y encima de ella con menos, con «‹ Imágenes» o «‹ Videos» para volver. Con ella abierta, elegir otra imagen muestra esa. La vista previa es lo importante: **la lista cede el sitio** (con ella abierta, unas tres quintas partes del cajón son suyas) y **las tarjetas de la cuadrícula tienen ancho fijo**: al abrirla caben menos, pero no cambian de tamaño. Una **imagen** se ve en un recuadro 16:9, como quedará en la pantalla, y debajo se elige **Completa** o **Llenar** sobre dos miniaturas: el ajuste no va en la barra, donde no se ve qué hace. Con **Llenar**, arrastrar la imagen elige qué parte se ve (se guarda al soltar y se proyecta así). El recuadro cabe siempre junto a sus botones, sin desplazar. Un **video** se ve con los controles del navegador, para reproducirlo y adelantarlo; empieza sin sonido porque en el equipo principal sonaría en la iglesia. Un audio no lleva vista previa: no hay nada que ver.
- Los **mandos de una diapositiva** empiezan por lo que el operador necesita saber sin mirar la pantalla: por cuál va y cuántas quedan en una línea, y debajo la miniatura de la que sigue con su número. Después, el recuadro del encuadre y el deslizador de acercar, iguales que en una imagen (sin «Completa / Llenar»: una diapositiva va siempre entera).
- El **control remoto** de un equipo es una ventana: panel táctil arriba (se desliza para mover el puntero, un toque pulsa), teclas en rejilla de tres por tres con OK al centro, y los pasos de la primera vez plegados al final.
- Lo que se selecciona se resalta en cian suave, con su barra de acciones («Proyectar», «Añadir al orden»). Desde la fase 25 no hay tarjeta aparte con su vista previa (pedido del dueño: ocupaba sitio y repetía lo que ya se ve marcado).
- Todo lo que un módulo produce puede **añadirse al orden del culto**, que es donde confluyen todos.
- Lo que se configura una vez (apariencia, dispositivos) va en **Ajustes**, no en la pantalla de operación.
- **Mandos en vivo**: los mandos propios de lo que está al aire (imagen de prueba, zoom, reproducción) van en la barra de abajo (en el celular, en su hoja), y repetidos en el detalle del elemento en el orden. Solo aparecen cuando lo proyectado los tiene. Filas de botones que se reparten el ancho; la opción activa, en cian suave. Nunca un botón cian lleno: ese es de la acción principal.
- **Tareas**: lo que el equipo principal tarda en preparar se muestra como una ficha con título, barra fina cian y una línea "43 % · faltan 0:40". Al terminar pasa a verde un momento y desaparece; si falla, borde rojo, el motivo y un botón para quitarla. Nunca bloquea la pantalla ni usa una ventana.

- **Aviso de módulo**: si al módulo abierto le falta un programa del equipo principal, una franja cian suave sobre su cabecera dice qué no se podrá hacer, con "Instalar…" o "Cómo instalarlo" y una equis para cerrarla. Informa; nunca impide usar el módulo.
- **Resultados de búsqueda**: flotan bajo el buscador, sin empujar el contenido. La primera línea dice cuántos hay y en qué versión se buscó. Van por niveles, cada uno con su rótulo y su número ("Frase exacta 12"). Cada resultado: la cita en cian y el texto en hasta tres líneas con lo encontrado resaltado (fondo cian suave, texto claro). El resultado señalado con el teclado lleva una barra cian a la izquierda.
- **Elección única entre pocas opciones** (la disposición al comparar versiones): un grupo de botones de icono dentro de un mismo marco (`.seg`); el elegido, con fondo más claro e icono cian.
- **Dos textos a comparar**: en la lista, dos columnas con la sigla de cada versión arriba; en celular, uno bajo otro, el segundo atenuado. En la proyección, las dos versiones separadas por una línea fina del color de la cita, cada una con su sigla debajo; la letra es algo menor que la de un pasaje solo y se reduce hasta que quepa.

Fuera de las tres zonas hay dos páginas sobre el resplandor de la M (`body.glow`), con tarjetas de cristal: la **pantalla de inicio** y la **revisión del equipo** (`/requisitos`). El inicio pregunta «¿Qué vas a hacer hoy?», lleva al pie un enlace discreto, «Probar la conexión» (30 s midiendo la wifi desde ese celular y una frase con el veredicto: cian si sirve, ámbar si no, nunca rojo; `web/core/prueba-conexion.js`), y da cada función en una tarjeta con su icono en un cuadrado cian, su nombre, para qué sirve y si pide PIN (ámbar) o no (cian); en rejilla de columnas de 300 px o más. Desde otro dispositivo, al elegir una función que pide PIN sale primero **quién eres**: los nombres de quienes pueden usarla, en botones de 56 px de alto con la inicial en un círculo cian (fase 35); quien ya entró ve arriba «Entraste como …» y «Entrar como otra persona», y sus funciones dicen «Sin PIN». El **PIN** (4 cifras, solo números) se escribe en un teclado grande en una ventana, a nombre de quien lo escribe: tres columnas de teclas de 72 × 64 px, con el 0 en el centro de la última fila y borrar (←) a su derecha; cuatro puntos, uno por cifra, y **entra solo al teclear la cuarta** (al fallar, los puntos en rojo y vacíos). También con el teclado del equipo. La revisión empieza por lo que importa al usuario, **qué funcionará en este equipo**, módulo por módulo; después, cada programa en una ficha con su estado (verde "Listo", cian "Falta"), para qué sirve en una frase y, si falta, la acción "Instalar por mí" y los pasos a mano plegados. Su acción principal es siempre "Abrir Manna".

## 8. Orden del culto

- Cada elemento muestra: número, icono de su tipo, **título** y una línea secundaria (tipo · detalle · cuántos pasos).
- **Los títulos largos se leen**: hasta tres líneas en escritorio y cinco en celular, y enteros en el elemento elegido. La lista es la columna ancha.
- Las **secciones** ("Apertura", "Mensaje") son separadores: texto pequeño y una línea. No se proyectan.
- Un elemento con **nombre propio** muestra ese nombre como título, y el que le da su contenido pasa al principio de la línea secundaria ("Juan 3:16 · Biblia · …").
- Lo que ya pasó se atenúa; lo que está al aire lleva fondo rojo suave y la insignia "Al aire".
- Al elegir un elemento se despliegan sus **pasos** como miniaturas (versículos, estrofas, diapositivas). Un toque en una miniatura proyecta ese paso. **Otro clic sobre el mismo elemento lo recoge**, y recogido se queda hasta que se elija otro.
- **Avisos arriba** (`update-bar`, debajo de la barra de arriba, centrados, con borde cian): «Manna se actualizó», «Hay una versión nueva» y, desde la 1.34, **la carpeta de contenido** (no se encuentra, falta elegirla o está vacía), con «Elegir la carpeta» en el equipo principal y una × que lo esconde hasta volver a abrir la página. En **Ajustes → Carpeta de contenido**, la ruta entera en letra de cifras (`content-path`), qué tiene y, en el equipo principal, «Abrir la carpeta» y «Cambiar…».
- **Una lista para revisar antes de añadir** (clases `review-*` de `app.css`; la usan las citas y, en Medios, «Varios videos de YouTube», 1.33): ventana ancha, filas con casilla, lo que ya está sin marcar, la lista es lo único que se desplaza y la acción queda abajo. **Citas de un texto o documento** (1.32) es una ventana ancha (720 px): primero el texto para pegar y «Elegir documento»; después, la lista para revisar, que es lo único que se desplaza (dónde, la versión y «Añadir N al orden» quedan siempre abajo, a la vista). Cada cita es una fila con su casilla y su cita bien escrita (o un desplegable con la propuesta primero y «o …» las otras), el porqué en ámbar con un aviso si es dudosa, el trozo de su línea con la cita en negrita y notas en gris («aparece 3 veces», «ya está en el orden», «página 2»). Marcada, la fila lleva borde y fondo cian suaves. Con más de 40 citas en varias páginas, van por página, con un título fijo arriba al desplazarse que las marca de una vez y dice cuántas lleva («· 5 de 12»). Lo descartado, plegado al final.

## 9. Estados

Toda pantalla contempla, además del caso normal:

- **Vacío:** qué es este espacio y cómo llenarlo, con el botón para hacerlo.
- **Cargando:** siluetas con la forma de lo que va a aparecer. Sin ruedas giratorias.
- **Error:** aviso flotante con lo que pasó y qué hacer, en una frase. Sin "¡Ups!" ni signos de exclamación.
- **Sin conexión:** barra roja arriba; la reconexión es automática. En móviles, sin barra ni rojo: sección 12 ter, regla 5.
- **Pulsado:** los botones se encogen un 2 % al pulsar. **Foco:** contorno cian de 2 px, siempre visible con teclado. Al abrir un módulo, el foco entra en su cajón (en su título, si el módulo no lo pone en otro sitio) y al cerrarlo vuelve a su botón del dock; igual con los mandos. Las filas del orden se alcanzan con Tab y se abren con Intro. Una ventana pone el foco en su primer campo (o en ella misma) y lo devuelve al cerrar; un menú, en su primera opción, se recorre con ↑ ↓ y Esc vuelve al botón que lo abrió. Con «reducir movimiento», nada se anima, y una barra sin avance conocido se ve entera y tenue.

## 10. Movimiento

- Solo transiciones de 120-200 ms en fondo, borde y opacidad, con la curva `--ease`.
- Se anima `transform` y `opacity`; nunca tamaño ni posición. Una excepción, a petición del dueño (2026-10-18): la píldora del wifi y el QR crece en su sitio hasta ser una tarjeta (ancho y alto, 0,22 s; lo de dentro ya tiene su ancho final y aparece con un fundido, para no recolocarse en cada paso) y encoge al cerrarse.
- **Lo que se abre aparece** (1.31): menús, ventanas, el cajón, la capa de mandos, «Buscar en todo» y las franjas de aviso entran con un fundido de 140-180 ms y un desplazamiento de 4-10 px (desde su botón: el cajón desde el dock, o desde abajo en el celular; la capa de mandos desde abajo; las ventanas crecen de 97 % a 100 %). Al cerrarse desaparecen al instante, para no hacer esperar.
- Nada se mueve en bucle, salvo tres indicadores de espera: la silueta de carga, la barra de una tarea cuyo avance aún no se conoce y las ondas del wifi mientras conecta. Con "reducir movimiento" activado en el sistema, no se anima nada.

## 11. Texto de la interfaz

- Español llano, para voluntarios sin conocimientos técnicos.
- Botones: verbo primero, una a tres palabras ("Proyectar", "Añadir al orden").
- Los atajos de teclado se muestran en el propio botón, como una tecla (`<kbd>`). Se ocultan en pantallas táctiles.
- Los nombres se mantienen: **Orden del culto**, **Al aire**, **Vista previa**, **Solo fondo**, **Negro**.

## 12. Comportamiento adaptable

Lo que no puede perderse en ningún tamaño: **ver qué está al aire, avanzar y retroceder, y llegar a la acción principal sin desplazarse.**

Hay dos familias, y nunca se mezclan: un móvil (un puntero de dedo, un iPad aunque lleve teclado, un Android) nunca ve la de computador (decisión 71). Cruzar la frontera vuelve a abrir la página.

| Dispositivo y ventana | Disposición |
| --- | --- |
| Computador, 1180 px o más | **«Escenario»** completo. «En vivo», el panel derecho, de 300 px. El Orador completo: la grande, sus diapositivas y una columna con los versículos del mensaje |
| Computador, 860 – 1179 px | «Escenario», con «En vivo» de 260 px y sin las teclas en el transporte. Las columnas del Orador, más estrechas |
| Computador, 860 px o más y 640 px o menos de alto | Las barras se acercan a los bordes y la cabecera de cada módulo va en una fila, sin repetir su nombre (lo dice el cajón). La Biblia, una columna cada vez y sin «Recientes»; el Himnario, igual |
| Móvil, de pie, menos de 600 px de ancho (mínimo 360 × 560) | **«En vivo» de teléfono**: la vista arriba, los mandos debajo, y abajo la franja del pulgar y el dock |
| Móvil, acostado, menos de 480 px de alto (mínimo 640 × 280) | **«En vivo» de teléfono, acostado**: el dock a la izquierda; la vista con Solo fondo y Negro bajo el pulgar izquierdo; lo demás a la derecha |
| Móvil, de pie, 600 px de ancho o más (mínimo 600 × 880) | **«En vivo» de tableta**: la de teléfono de pie, con más sitio |
| Móvil, acostado, 480 px de alto o más (mínimo 960 × 520) | **«En vivo» de tableta, acostada**: la de teléfono acostado, con más sitio |
| El equipo principal, con la ventana a menos de 860 px | Es un computador, pero no cabe el Escenario: usa «En vivo» |
| Preparar el culto, Administrar la iglesia y el superadministrador | Pestañas, sin escenario ni proyección: a la izquierda; en menos de 860 px, abajo, con cada módulo en un cajón que sube |

En móviles mandan las reglas de la sección 12 ter. Lo de cada función, en la sección 7.

Se comprueba con `node scripts/auditar-responsive.mjs`, que abre la app en todos estos tamaños y verifica estas garantías (`rapido`, para ir corrigiendo una pantalla móvil).

## 12 bis. El sitio manna-iglesia.es

La bienvenida y los manuales (`sitio/`, decisión 67) no son la herramienta, y por eso tienen otra identidad: **el sitio público es claro y la app sigue oscura**. Fondo hueso, títulos en Newsreader y texto en la letra del sistema, con bandas que separan cada sección (`sitio/portada.css`, `sitio/sitio.css`). El cian de la M se reserva para las muestras y para la franja «Lo que recibe tu iglesia»; el botón principal es negro. Los manuales llevan el texto a lo ancho de una lectura cómoda (46 em) y el índice al lado en el escritorio y arriba en el celular.

**A quién le habla la portada:** al líder audiovisual o al pastor que no conoce Manna. Primero entiende qué es, qué hace y para qué sirve; después, cómo se conecta (local sin router, local con router, con internet), qué necesita y dónde queda en línea.

**Muestras en vez de capturas:** la portada usa muestras interactivas pequeñas, hechas a mano con las fichas de la app y limitadas al tema de su sección, en versión de escritorio o de celular según de qué se hable. Son réplicas: si cambia lo que muestran en la app, hay que cambiarlas. Lo que muestran es real:

- **Biblia:** cualquier cita en la RV1909 completa (`data/sitio/biblia/rv1909/`, generada por `scripts/sitio.mjs` con el analizador de la app).
- **Comparador:** cualquier cita en RV1909, RVR60, NTV y PDT. RVR60, NTV y PDT nunca están en la página ni en el repositorio: se piden por cita a `scripts/himnos-publicos/`, hasta 4 versículos por consulta y 30 consultas por minuto. Sus archivos completos no salen de R2. El aviso de uso educativo e investigativo y los créditos van al pie de la portada; no decir «utilizado con permiso» sin una licencia de la editorial.
- **Himnario:** los 613 títulos (`sitio/himnos.json`) y sus videos completos, con el volumen a la mitad y mandos para pausar, detener y cambiar el volumen. En internet los sirve `scripts/himnos-publicos/` desde R2, sin copiarlos. Sin ese servicio conectado, el reproductor y el comparador avisan que no pudieron cargar.
- **Medios:** fotos y video libres (`sitio/medios/LICENCIAS.txt`), nunca medios de una iglesia. Los anuncios son textos de ejemplo.

Las capturas quedan para los manuales: de la propia app, nunca dibujos, y realistas, sin imágenes de prueba como barras de colores. `scripts/lib/ejemplo-real.mjs` las siembra con los himnos de verdad y medios libres, y nunca con letras: el himnario de las capturas solo lleva videos y títulos, y cada himno sale en su portada.

## 12 ter. Móviles: principios y reglas

**Valen para todo Manna en un celular o una tableta, no solo para «En vivo»** (decisión 72, tras la auditoría de `docs/auditoria-bocetos-moviles.md`). Quien lo usa está de pie, con poca luz, a menudo con una mano, y un error se ve en el proyector delante de todos. Donde otra sección diga algo distinto, en móviles manda esta. Lo que hay hoy se pone al día en las fases 42 a 49 de `docs/PLAN.md`; lo nuevo nace cumpliéndolas.

**1. Lo que sale al proyector se ve tal cual.** Nada va encima de la vista de lo que está al aire: ni marcas de pasos, ni avisos, ni botones. Las marcas de pasos van debajo, en una banda de 3 px que siempre existe, para que nada salte. Esa vista no responde al toque, salvo con «Señalar». (La «vista previa» de Medios es otra cosa: enseña lo elegido antes de proyectarlo, y ahí arrastrar sí coloca la imagen.)

**2. Un toque accidental no hace nada.**
- En una lista o una biblioteca, un toque solo marca o elige, y nada cambia de tamaño: la marcada lleva ▶ (en Medios, la barra de acciones). Al aire de un solo toque van únicamente Siguiente, Anterior, Solo fondo, Negro, Pausa y, en la pestaña de versículos, «Encima».
- Una fila que no se ve entera no responde.
- Si el dedo se movió más de 8 px, o la lista se movió hace menos de 300 ms, no se activa nada.
- Un segundo dedo cancela. Un toque de más de 800 ms no activa.
- Ni la lista ni los mandos se mueven con un dedo encima ni durante 1,5 s después, aunque otro operador pase. Tras cambiar lo que está al aire, los mandos ignoran toques 300 ms.
- Tocar la barra de un deslizador no hace nada: solo se arrastra su bola (44 × 35 de toque, sin salir de la barra), se aplica al soltar y se cancela alejándose 40 px. Con botones de − y +, el nivel solo se muestra, sin bola.
- Tras girar el dispositivo, 400 ms sin toques.

**3. Todo lo que cambia el aire se puede deshacer.**
- Un salto fuera de la secuencia, o un Siguiente que corta algo que suena, ofrece «Volver a …» durante 10 s desde el salto (con la hora del equipo principal: una pantalla que se abre tarde ya no lo ve), al mismo punto, en un sitio fijo: tapa la primera fila de la lista, sin mover nada. Solo a quien saltó y a Control total (decisión 80); los demás ven en ese sitio, sin botón, quién puso qué («Ana puso Romanos 8:1»). Cambiar la versión de lo que está al aire no es un salto.
- Negro y Solo fondo, encendidos, se llenan de blanco y dicen «Quitar»: devuelven exactamente lo que había.
- Reiniciar, recargar y volver al principio nunca están a la vista: van en «Más».
- Cambiar de función durante un culto pregunta antes.
- La acción al aire de una hoja dice lo que va a poner y está a 12 px de lo demás.

**4. Lo peligroso, lejos de lo frecuente.**
- Negro y Solo fondo: 12 px libres a todo y 20 a Anterior y Siguiente. Con ancho fijo: nunca más del doble que Anterior, y sin estirarse en la tableta.
- Entre un mando que cambia el aire y otro que no, 12 px. Entre mandos iguales, 3.
- La franja, a 12 px del dock.
- Siguiente, Anterior y Pausa, abajo y al alcance del pulgar: a menos de 350 px de una esquina inferior en un teléfono de 360 × 640. Siguiente, a la derecha. Anterior, siempre a su izquierda.
- Acostado: Solo fondo y Negro bajo el pulgar izquierdo; Anterior y Siguiente, bajo el derecho.

**5. Siempre se sabe si llegó.** Pulsado en el primer cuadro (`pointerdown`), con cambio de fondo. A los 300 ms sin respuesta, una rayita de espera dentro del botón. A los 2 s, «Manna no ha contestado». A los 12 s sin noticias del servidor, la pastilla pasa a gris, «SIN CONEXIÓN · hace 12 s», la vista previa se atenúa como «última imagen» y Siguiente se apaga con «Reconectando…»: sin barra nueva, para que nada se mueva. En el Orador sencillo, además, una vibración corta al confirmarse, donde el navegador lo permita.

**6. Cada color dice una sola cosa.**
- **Rojo**: sale luz al proyector. En Negro, Solo fondo, Nada y Sin conexión no hay ni un píxel rojo.
- **Cian lleno**: la acción principal, una sola por pantalla. **Cian suave**: algo encendido de verdad ahora. Lo demás, neutro.
- El color de tipo va solo en su icono. El ámbar avisa: un volumen en 0, un dato que falta. Su ficha es `--warn` (y `--warn-soft` de fondo), en `app.css` desde la fase E4 de Manna rust.

**7. La pantalla no deslumbra.** Sin contar la vista previa, lo claro (luminancia sobre 0,4) no pasa del 10 % de la pantalla. Un botón muy grande lleva fondo oscuro (`#0E3A44`) con borde cian, y se llena al pulsar.

**8. Se lee en un salón oscuro.** Cinco tamaños de letra: 10 (dock, rótulos, estado), 11 (segunda línea), 12 (mandos), 13 (título de fila) y 15 o más (cifras y botones grandes). En la tableta, uno más. Nada baja de 10 px, y un estado nunca es lo más pequeño de la pantalla. Contraste de 4,5:1 también en lo atenuado y lo apagado. Las cifras, tabulares.

**9. El contenido difícil no rompe nada.**
- Se corta primero lo que menos dice: el contador cede antes que el nombre, y el nombre antes que la acción. Las etiquetas no se comen el título.
- Un nombre se corta por el medio si lo que lo distingue está al final: `Anuncios_sem…(2) copia.png`. Una cita se compacta antes de cortarse: `1 Cr 29:10-13 y Cnt 8:6-7`.
- El número (de orden, de himno, de diapositiva) siempre se ve y su caja crece.
- Lo que está al aire, el volumen y Siguiente jamás salen de la pantalla. Lo variable se compacta: con 3 o 4 capas, cada isla es su número y su icono; si no cabe el deslizador, el volumen es un botón con su cifra.
- Ningún texto se sale de su botón.
- Una barra de pasos nunca dibuja segmentos de menos de 4 px: desde 25 pasos, una sola barra continua.
- Cuando algo falta, se dice en su fila y su acción se apaga: «No está en RVG2010 · Ver en RV1909».

**10. Ningún estado sin dibujar.** Antes de construir una pantalla se dibujan sus estados: normal, vacío, una sola fila, lista enorme, orden en camino, sin conexión, Negro, Solo fondo, primero, último, terminado, error, peor dato y cambio de otro operador. Toda lista vacía dice qué hacer, con un botón.

**11. Las listas mandan, y se resuelve para el más pequeño.** Se diseña para 360 × 560 de pie y 640 × 280 acostado (un teléfono de 360 × 640 sin las barras del navegador), y se comprueba también en 360 × 512 y 592 × 280 (con los botones de Android en pantalla). En uno mejor crecen la vista y la lista; nada cambia de sitio.

| Pieza | Teléfono | Tableta |
| --- | --- | --- |
| Mandos | Se ven de 32 px, cada 35; 35 de toque | 38, con 8 px entre ellos |
| Barra de arriba | 32 | 36 |
| Siguiente, Anterior, Solo fondo, Negro | 38 | 46 |
| Fila de una lista | 36 (una línea, 35) | 44 (una línea, 40) |
| Dock | 36 | 44 |
| Márgenes de los lados | 6 | 6 |

Lo que repite otra parte de la pantalla se quita antes que achicar lo demás.

**12. Dos disposiciones, y un móvil nunca ve la de computador** (decisión 71). Móvil es `pointer: coarse`, un iPad aunque tenga teclado o ratón, o un Android; el equipo principal siempre es computador.

| Dispositivo | Ventana | Disposición |
| --- | --- | --- |
| Computador | Desde 860 px de ancho | Escenario |
| Móvil, o computador con la ventana más angosta | De pie, menos de 600 px de ancho | Teléfono de pie |
| Móvil, o computador con la ventana más angosta | Acostado, menos de 480 px de alto | Teléfono acostado |
| Móvil, o computador con la ventana más angosta | De pie, 600 px de ancho o más | Tableta de pie |
| Móvil, o computador con la ventana más angosta | Acostado, 480 px de alto o más | Tableta acostada |

Un módulo abierto sube entre la vista y la franja, de pie, y ocupa la columna derecha, acostado: lo que está al aire y Siguiente siguen vivos.

**13. Se porta como una app, aunque sea web.**
- `100dvh`, `env(safe-area-inset-*)` y `overscroll-behavior: none`, para que tirar hacia abajo no recargue en pleno culto.
- Los mandos son `<button>`, con `-webkit-touch-callout: none` y sin selección ni menú al mantener pulsado.
- Girar conserva el desplazamiento, la hoja abierta y lo escrito. El teclado del sistema no cambia de disposición (`interactive-widget=resizes-visual`).
- Una cita, en «En vivo», se escribe con el teclado de números propio. Una hoja de teclado no lleva tiras que se deslizan y, como toda ventana con campos, no se cierra al tocar fuera: solo con su × o con Esc, sin perder lo escrito.
- Movimiento: solo `transform` y `opacity`, 200 ms o menos, sin rebote. Sin animar: el contenido de Siguiente y lo que está al aire. Con «reducir movimiento», solo opacidad.

**La pantalla «En vivo»** (fase 44, Control total; tableros T1, T2, U1, U5 y E1 a E15). De arriba abajo: la barra (marca, estado, buscar), la vista con su banda de pasos, la ranura de mandos, las capas y el volumen, el orden y, abajo, la franja del pulgar y el dock.
- La **pastilla** dice AL AIRE (rojo), NEGRO o SOLO FONDO (blanca), NADA o SIN CONEXIÓN (gris); a su lado, qué es y por dónde va.
- La **ranura** tiene dos filas de cuatro en el teléfono y una de ocho en la tableta, de alto fijo, sea lo que sea que esté al aire. Lo raro va en «Más», una hoja que sube.
- Cada **capa** es una isla con su número y su nombre o su cuenta, y un toque la enciende o la apaga; con 3 o 4, su número y su icono, y el volumen de pie pasa a ser un botón con su cifra.
- **Siguiente** dice lo que pondrá: `v. 17`, `11 · ¡Despierta, pueblo!`, `Vuelve con …` en Negro; al final, «Ir al primero», sin cian; sin nada al aire, «Empezar».
- **«Volver a …»** tapa la primera fila durante 10 s, y «Volver al orden» mientras lo al aire no venga de él.
- En la **tableta**, «Marcada» enseña la imagen de la fila marcada y lleva su propio «Poner».

**«En vivo» de Alabanza** (fase 45; tableros T3, T4, U2, U6 y E16): la misma pantalla, con el reproductor en vez de la ranura. Cantado o Pista, Letra y «⋯» arriba; el avance con lo que lleva y lo que queda; y, en una fila, el volumen a pasos de 5 % (sin bola: el nivel solo se muestra) y −10, la pausa y +10. La lista es la sección del canto al aire; la columna de números, el número del himno; y cada canto que viene dice con qué sonido saldrá, y se cambia ahí. Las capas son una pastilla en la barra que abre una hoja. «Letras sin música» lleva una tira con sus imágenes. Cuando un canto termina, la pastilla dice «Terminó» y el transporte, «Otra vez». El dock: En vivo, Himnario, Medios y Biblia; el orden entero, en «Ver todo el orden».

**«En vivo» de los dos oradores** (fases 46 y 47; tableros T5 a T10, U3, U4, U7, U8, E8, E11 y E17 a E20): sin orden a la vista, sin capas ni volumen, y con la hora del equipo principal en la barra de arriba (sin segundos). En el dock, En vivo, Biblia, Medios y Textos. **El completo** lleva tres pestañas bajo la vista: Diapositivas (Mover, − y +, y todas en una rejilla; un toque la pone al aire), Versículos (los de la sección del orden que se está pasando, cada uno con su «Encima»; al tocarlo, su texto entero y «Proyectar»; lo que ya se leyó, plegado; lo que no está en la versión elegida, apagado, diciendo dónde está) y Textos (un toque marca, ▶ pone). Con otra cosa al aire, sus mandos van en la misma ranura, en Diapositivas. En la tableta de pie, una tira con cuatro imágenes y «Todas» sobre las pestañas; acostada, sin pestañas: los versículos y los textos en una sola lista, con el título de cada grupo, y Señalar, Mover y Todas bajo la vista. **El sencillo** es un control de bolsillo: Siguiente, de fondo oscuro con borde de acento, y Anterior ocupan lo que queda; encima, Solo fondo y Negro, Versículo, Volver y Todas, y por cuál va y cuál sigue. En la última diapositiva, Siguiente se apaga y dice «Fin»: el sencillo no sale de su presentación sin querer. El candado deja solo la vista y se quita manteniendo el dedo. Vibra un instante al pasar, donde se puede. En la tableta acostada, los versículos del mensaje a un toque, si caben. **La hoja «Versículo»** es de los dos: el teclado de números propio (tres por cuatro de pie, dos filas de seis acostado), los libros del mensaje y «Otro», y sus dos primeros pasajes como atajo. No se cierra al tocar fuera, solo con su ×, con Esc o al tocar el dock, y no pierde lo escrito. Con algo encima, la barra dice «Encima · cita», Siguiente dice «v. 17 · luego la 5» y «Volver a la diapositiva 5» lo quita. **Lo único que brilla es Siguiente**: en un módulo abierto, la acción principal lleva borde, no relleno (E9).

**Los módulos en un móvil** (fase 49): son los mismos, sin rediseñar, y cumplen estas reglas también reducidos y ampliados. Con menos de 560 px de alto, el aviso de un programa que falta no sale: las listas mandan, y lo dice lo que lo necesita al pulsarlo. Toda lista vacía lleva su botón, y lo que la lista de un módulo corta no responde. Lo que pone algo al aire desde una lista pide dos toques: el primero marca (borde cian y ▶) y el segundo proyecta. En un cajón de menos de 300 px, Medios va en filas; en uno de menos de 250, los botones de una fila de Capas son su icono y los libros de la Biblia van de cinco en cinco. Con el teléfono acostado y menos de 640 px de ancho, la barra de acciones va en una fila, con sus iconos. El teclado del PIN cabe sin desplazarse: más bajo con menos de 640 px de alto y, con menos de 480, al lado de los puntos.

**Cómo se comprueba.** `scripts/auditar-responsive.mjs` mide, en los cuatro tamaños mínimos, lo que se puede medir (fase 42): zonas de toque que se pisan, distancias a lo peligroso, letra, contraste, lo que se sale, brillo y rojo fuera del aire. La prueba en Chrome, los gestos y los estados. Lo que depende de la mano (alcance, deslumbramiento, navegadores reales) se prueba en un celular y una tableta de verdad, y lo que falte se anota en `docs/ESTADO.md`.

## 13. Lo que no se hace

- Degradados, brillos o sombras decorativas. El cristal (`.glass`, fichas `--glass-*`) es solo para lo que flota sobre la proyección; el resplandor, solo del logo.
- Un segundo color de acento, o rojo que no signifique "al aire".
- Emojis, o iconos de otra familia.
- Tarjetas con borde y sombra para agrupar listas.
- Ventanas emergentes para lo que cabe en la propia pantalla.
- Avisos nativos del navegador (`alert`, `confirm`): se usa `dialog()` de `web/core/dom.js`.
- Cargar tipografías, iconos o código desde internet.
