# Inventario: qué le falta a la ventana nueva de Manna rust frente a Manna web

Comparación directa entre la interfaz completa de **Manna web** (`web/control.html`, `web/core/shell.js`, `web/modules/*`, `web/requisitos.html`) y la ventana nueva de **Manna rust** (`web/ventana.html`, `web/ventana/*.js`), cruzada con lo que ya implementa el servidor de Manna rust (`rust/servidor/src/modulos/`, `rust/servidor/src/programas.rs` y `test/contrato/diferencias.md`).

> Las funciones exclusivas del celular («En vivo») o de la nube (`preparacion`, `administrar`, `superadmin`) se listan aparte al final y **no cuentan** en los totales.

---

> **Revisado por Opus (2026-12-06):** corregido en V1: los videos de YouTube ya bajados **no** se veían (Manna rust los publica aparte, en `state.media.youtube`). Confirmado: no hay módulo Tiempo en la ventana, y el servidor de Manna rust no tiene `system.contentPick` ni `system.contentOpen` (solo `contentSet`). Escrito por Gemini 4 Neon · high.

## Plan (aprobado por el dueño, 2026-12-06)
Rama por fase desde `app`, juntada a `app` al pasar `scripts/probar-ventana.mjs`; se revierte con `git revert`. Se conserva la identidad visual (tarjetas blancas, píldoras, azul solo en «Proyectar», rojo solo «al aire»); diseño con `impeccable`, modo Operar.

S1. «no quiero que manna rust esté montada sobre la interfaz manna web… Quiero que todo funcione bien en manna rust»

- [x] V1. Medios: YouTube (uno o varios), secciones por tipo, Principal y categorías con arrastre, vista lista, estados con barra, subtítulos, punto central, vista previa del video, letras y animaciones de las presentaciones. Criterio: probar-ventana pasa y pulsa lo nuevo.
- [x] V2. Orden: crear y elegir órdenes, reordenar, quitar, secciones y citas de documentos.
- [x] V3. Biblia: capítulos en botones grandes a la izquierda y versículos completos del capítulo a la derecha; comparar, buscar y poner en capa.
- [x] V4. Himnario: categorías en acordeón y avisos.
- [x] V5. Panel de mandos replanteado según el contenido (se conservan Negro, Solo fondo, volumen vertical tipo iOS y capas apiladas con nombre), módulo Tiempo y gestión de capas.
- [x] V6. Barra de arriba: tareas, QR, proyector, señalar y «Buscar en todo» completo.
- [x] V7. Ajustes y «Revisar equipo» dentro de la ventana (`system.contentPick` y `contentOpen` en Rust), sin «Abrir la interfaz anterior» ni «Cambiar de función» que saquen de ella.
- [x] V8. Explorador: favoritos propios y cualquier disco externo.
- [x] V9. La pestaña compartida se ve en el Control igual que en la pantalla externa.

## Log
L1 (2026-12-06): V1 hecho en la rama `v1-medios` (código de Sonnet 5.5 de Antigravity · medium, revisado y ajustado aquí). Se quitó la ficha «Todas»: como en Manna web, cada elemento vive en Principal o en una categoría y el orden a mano vale en todas. El aviso de programas que faltan va en una línea por sección con un solo «Instalar». Pendiente de V1: elegir el punto central con el teclado (hoy, ratón o dedo).
L2 (2026-12-07): V2 (Sonnet · high), V3 (Sonnet · high) y V4 (Gemini 4 Neon · high) hechos en paralelo, cada uno en su rama, y juntados a `app` con la prueba de la ventana entera en verde. V3: una cita que cruza capítulo se muestra en trozos, uno por capítulo (el servidor no tiene un `ref` de varios capítulos). V2: «Quitar» no se ofrece en lo que está al aire. Sin probar: arrastrar una sección del orden y el aviso de 5 órdenes libres.
L3 (2026-12-07): V5 propuesto (`concepto-v5` en la sesión): zona según el contenido y bloque fijo tipo Centro de control. El dueño quiere cambiar algo antes del prototipo.
L4 (2026-12-07): V5 hecho. El dueño pidió cero redundancia (nada de cuenta grande ni tira de cuadros, que ya están sobre la vista), antes y después en pasajes y presentaciones, y quitar «Volver». Prototipo de Opus · high (`ui-prototipos/prototipos/ui-rust/mandos-v5.html`, f00ba90), aprobado y construido por el mismo. No entraron «estrofa que suena» (la letra no trae tiempos), «Repetir» ni «Bajar y parar» (ningún tipo tiene ese mando).
L5 (2026-12-07): V7 hecho (Sonnet · high): `system.contentPick` y `contentOpen` en Manna rust; la revisión del equipo dentro de Ajustes (`web/core/revision.js`, compartida con `/requisitos`). El tamaño de la interfaz no se ofrece en la ventana (se adapta sola; un zoom movería las vistas del Navegador).
L6 (2026-12-07): V8a (servidor del Explorador, E8 partes 1 y 2, más discos externos y favoritos) escrito por Sonnet · high y revisado por Gemini 4 Neon · high: 3 hallazgos altos y 5 medios corregidos con pruebas (ab103e8); segunda ronda aprobada.
L7 (2026-12-07): V6 (Sonnet · high), V8b (servidor: miniaturas, importar, `favoritoElegir`, permisos de macOS; Sonnet · high, dos rondas de Neon · high y tres arreglos finales), V8c y su ajuste al servidor real (Sonnet · high), V9 (espejo en vivo de la pestaña compartida en Control; Opus · high, probado en Mac con una ventana de proyección de prueba) y V10 (módulo Tiempo, capas completas y Textos; Sonnet · high, añadido al plan: faltaban en V5). Prueba en el PC de Leidy (Sonnet · high): todo lo propio de Windows del Explorador pasa (D: como disco, ocultos, uniones, tildes, miniaturas, importar); las pruebas ahora usan una carpeta temporal fuera de AppData en Windows. `cargo deny`: los dos avisos de serde_json de hoy se ignoran con motivo (solo con `raw_value`, que no se usa).
- [x] V10. Tiempo, capas completas y Textos.
L7 (2026-12-07): V9 hecho en la rama `v9-espejo` (Opus): con la pestaña compartida en la ventana de proyección, la app captura esa ventana y la pinta en el rectángulo de la vista al aire que da la web (`navegador.espejo`), sin copiar cuadros. Se esconde mientras algo de la página cae encima (`tapado` de `piezas.js`). Probado en Mac con la proyección en ventana de prueba; sin probar con el televisor y en Windows.

## 1. Resumen ejecutivo

### Conteo de funciones por módulo

| Módulo | Está | A medias | Falta | Lleva a la interfaz anterior | Total |
|---|---:|---:|---:|---:|---:|
| Orden del culto | 2 | 1 | 9 | 0 | 12 |
| Biblia | 4 | 3 | 2 | 0 | 9 |
| Himnario | 4 | 2 | 1 | 0 | 7 |
| Medios (imágenes, videos, YouTube, audios, presentaciones) | 4 | 2 | 12 | 0 | 18 |
| Textos | 2 | 1 | 0 | 0 | 3 |
| Sitios web | 2 | 1 | 0 | 0 | 3 |
| Atajos *(solo en la ventana nueva)* | — | — | — | — | — |
| Tiempo | 0 | 0 | 5 | 0 | 5 |
| Capas | 1 | 0 | 3 | 0 | 4 |
| Ajustes | 9 | 3 | 1 | 1 | 14 |
| Barra de arriba, escenario y «Buscar en todo» | 1 | 3 | 8 | 0 | 12 |
| Revisar equipo | 0 | 0 | 1 | 1 | 2 |
| **Total** | **29** | **16** | **42** | **2** | **89** |

Casi todo lo que falta en la ventana nueva **ya existe en el servidor de Manna rust**: es trabajo de interfaz (`web/ventana/`), salvo los puntos de actualización automática (E10), internet/nube (`despues`), las órdenes `system.contentOpen` / `system.contentPick` que faltan en `sistema.rs`, y OCR de fotos de citas (`/api/bible/ocr`).

### Las 10 carencias que más se notan en un culto

1. **Medios sin YouTube (ni bajar ni ver los ya bajados):** no hay campo para descargar un video ni «Varios videos de YouTube», y además un fallo en `web/ventana/medios.js` (L34-41) omite `state.media.youtube`, así que ni siquiera aparecen los videos de YouTube ya descargados. En un culto con alabanzas o testimonios de YouTube obliga a salir a `/control`.
2. **Orden del culto de solo lectura:** se puede ver y proyectar el orden actual, pero no se puede crear otro orden, elegir entre órdenes guardados o favoritos, reordenar, renombrar, quitar elementos, añadir secciones ni extraer citas de un bosquejo o documento del predicador. Si el predicador entrega sus citas antes del culto o hay que mover un canto, no se puede hacer aquí.
3. **Módulo Tiempo inexistente:** no se puede proyectar la hora ni crear, iniciar o pausar un temporizador de cuenta regresiva (para el inicio del culto, ofrenda o tiempo del predicador) ni ponerlo en una capa.
4. **Capas sin gestión:** el bloque fijo solo enciende o apaga capas ya cargadas, pero no existe forma de vaciar («Quitar») una capa, recargarla, poner algo desde Capas ni manejar un temporizador en capa. Una vez puesta una capa fija o un aviso, solo se puede ocultar, nunca quitar.
5. **Medios sin arrastre ni grupos por tipo:** no se puede arrastrar archivos desde el equipo para subir, ni arrastrar para reordenar medios o moverlos a categorías, ni se ven separados en grupos (Imágenes, Videos, Audios, Presentaciones). Cuando hay decenas de archivos de varios cultos cuesta encontrar y acomodar lo de hoy.
6. **Presentaciones sin mantenimiento ni letras:** no se puede «Convertir de nuevo» una presentación que salió mal, no avisa de letras faltantes ni deja «Instalar las que faltan» o «Subir una letra», ni alternar entre animaciones y pasar como imágenes. Una presentación del predicador con fuentes que faltan queda rota en pleno servicio.
7. **Biblia sin comparar antes de proyectar ni buscar por palabras dentro del módulo:** no se puede preparar ni añadir al orden una comparación de dos versiones (solo se activa después de proyectar), ni buscar por frase/palabras con filtro AT/NT sin salir a `Ctrl+K`, ni mandar un pasaje a una capa.
8. **Himnario con categorías desplegadas en plano y sin avisos:** la pestaña «Categorías» vuelca los ~600 himnos abiertos de corrido en lugar de secciones plegables con su rango (`001–042`), y no muestra los avisos de himnos sin video o con letra descuadrada.
9. **Sin visor de tareas en curso (`jobs`), ni accesos rápidos de QR, proyector o puntero:** al bajar un video, convertir una presentación o instalar un programa no se ve progreso ni errores (y Ajustes incluso avisa «El avance está en la cola del culto», que no existe aquí). Tampoco hay botón rápido de QR, botón rápido para encender el proyector ni puntero «Señalar».
10. **Salidas a la interfaz anterior y carpeta de contenido rota en Rust:** «Revisar el equipo» salta a `/requisitos` (y su botón «Abrir Manna» devuelve a `/control`) y «Cambiar de función» salta a `/` (que también abre `/control`). Además, los botones «Abrir la carpeta» y «Cambiar…» de Carpeta de contenido llaman a `system.contentOpen` y `system.contentPick`, que aún no existen en el servidor de Manna rust.

---

## 2. Inventario por módulo

### Orden del culto

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Ver el orden en uso (secciones, estado pasado / al aire / después) | `web/modules/order/workspace.js` | **está** (`web/ventana/orden.js`) | sí (`rust/servidor/src/modulos/orden.rs`) |
| Preparar un elemento con un toque y proyectarlo (doble toque / Intro / «Proyectar») | `web/modules/order/workspace.js` | **está** (`web/ventana/orden.js`) | sí (`orden.rs`, `proyeccion.rs`) |
| Ver y proyectar pasos individuales de un elemento (estrofas, versículos, diapositivas) | `web/modules/order/workspace.js` | **a medias** (falta la miniatura «Todo junto» para proyectar completo un pasaje o texto corto desde sus pasos) | sí (`order.show` con `step: null`) |
| Gestionar varios órdenes: pestañas «Este orden», «Órdenes» por semanas y «Favoritos»; crear, abrir, usar, marcar favorito, borrar y aviso de límite de 20 | `web/modules/order/workspace.js` | **falta** (`orden.js` L113 solo muestra «Los órdenes guardados se eligen en la interfaz anterior») | sí (`order.create`, `open`, `use`, `favorite`, `deleteOrder`) |
| Editar el nombre y la fecha del orden | `web/modules/order/workspace.js` | **falta** | sí (`order.renameOrder`) |
| Reordenar elementos (arrastrar y soltar o Subir/Bajar) | `web/modules/order/workspace.js` | **falta** | sí (`order.move`) |
| Renombrar un elemento o una sección del orden | `web/modules/order/workspace.js` | **falta** | sí (`order.rename`) |
| Quitar un elemento o una sección del orden | `web/modules/order/workspace.js` | **falta** (solo hay «Deshacer» 6 s justo al añadir desde otro módulo) | sí (`order.remove`) |
| Vaciar el orden completo | `web/modules/order/workspace.js` | **falta** | sí (`order.clear`) |
| Añadir una sección nueva al orden | `web/modules/order/workspace.js` | **falta** | sí (`order.addSection`) |
| Añadir cita rápida desde el Orden (escribir o pegar varias citas con Intro) y menú «Añadir» directo a otros módulos | `web/modules/order/workspace.js` | **falta** | sí (`order.add`, `order.addMany`) |
| Sacar citas bíblicas de un texto o documento (pegar bosquejo o subir `.docx`/PDF/`.txt`, revisar seguras/dudosas, elegir sección y versión, añadir todas) | `web/modules/order/citas.js` | **falta** | sí (`POST /api/bible/citas` en `biblia.rs`); fotos/OCR **no** (`/api/bible/ocr` devuelve 501) |

- **Nota de diseño en la ventana nueva:** en `aire.js`, «Siguiente» (`→` / `AvPág`) nunca salta al siguiente elemento del orden (solo avanza dentro de la pieza al aire); cuando lo que sigue está en el Orden, aparece un punto en el icono del riel.

---

### Biblia

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Elegir versión de la Biblia y recordar la elegida | `web/modules/bible/workspace.js` | **está** (`web/ventana/biblia.js`) | sí (`rust/servidor/src/modulos/biblia.rs`) |
| Navegar por Testamento, libro, capítulo y versículo | `web/modules/bible/workspace.js` | **está** (`web/ventana/biblia.js`) | sí (`biblia.rs`) |
| Ver vista previa del pasaje, pasajes recientes, proyectar y añadir al orden | `web/modules/bible/workspace.js`, `passages.js` | **está** (`web/ventana/biblia.js`) | sí (`biblia.rs`, `proyeccion.rs`, `orden.rs`) |
| Cambiar versión, activar comparación o saltar a otro versículo mientras ya está al aire | `web/modules/bible/onair.js` | **está** (montado en `web/ventana/aire.js` vía `createLiveControls`) | sí (`biblia.rs`, `proyeccion.rs`) |
| Escribir una cita o buscar por palabras dentro de la Biblia (frase exacta, todas las palabras, parecidas; filtro Toda la Biblia / AT / NT; «Ver más» hasta 400; citas que cruzan capítulo como `Juan 3:16-4:2`) | `web/modules/bible/workspace.js`, `passages.js` | **a medias** (`biblia.js` L98-100 solo resuelve citas; si escribes palabras da aviso y te manda a «Buscar · Ctrl K», y no resuelve tramos entre capítulos ni filtro AT/NT) | sí (`GET /api/bible/{id}/search` con `en` y `limit`) |
| Seleccionar un tramo de varios versículos (Mayús+clic, botón «Varios» de dos toques y botones `−`/`+` para ampliar/reducir de a uno) | `web/modules/bible/workspace.js` | **a medias** (solo tiene Mayús+clic; faltan el botón «Varios» y los botones `−`/`+`) | sí |
| Navegar con teclado (`↑`/`↓` entre versículos cruzando capítulos, `/` para enfocar buscador, Intro para proyectar y seguir al versículo al aire) | `web/modules/bible/workspace.js` | **a medias** (tiene flechas dentro del capítulo e Intro, pero no cruza capítulos ni sigue automáticamente al versículo al aire) | sí |
| Comparar dos versiones antes de proyectar o añadir al orden (selector de segunda versión, disposición «Lado a lado» / «Una sobre otra», vista previa comparada) | `web/modules/bible/workspace.js` | **falta** (solo se puede comparar ya al aire desde los mandos inferiores, no preparar ni añadir al orden) | sí (`Comparador` en `biblia.rs`) |
| Poner un pasaje en una capa desde Biblia y botón «Abrir la carpeta» si no hay biblias | `web/modules/bible/workspace.js` | **falta** | sí para capas (`layers.set` con `verses`); **no** para «Abrir la carpeta» (`system.contentOpen` falta en `sistema.rs`) |

---

### Himnario

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Ver todos los himnos, buscar por número, título o letra (con resaltado) y leer la letra por estrofas | `web/modules/hymns/workspace.js`, `lyrics.js` | **está** (`web/ventana/himnario.js`) | sí (`rust/servidor/src/modulos/himnario/`) |
| Elegir «Cantado» o «Pista», proyectar y añadir al orden | `web/modules/hymns/workspace.js`, `kind.js` | **está** (`web/ventana/himnario.js`) | sí (`himnario/mod.rs`) |
| Marcar y quitar favoritos y ver la pestaña Favoritos | `web/modules/hymns/workspace.js` | **está** (`web/ventana/himnario.js`) | sí (`hymns.favorite`) |
| «Letras sin música» (cantos de solo texto, ver diapositivas clicables para proyectar desde cualquiera y añadir al orden) | `web/modules/hymns/workspace.js` | **está** (`web/ventana/himnario.js`) | sí (`himnario/letras.rs`) |
| Categorías del himnario (secciones plegables en acordeón con rango y conteo, p. ej. `001–042 · 42 himnos`) | `web/modules/hymns/workspace.js` | **a medias** (`himnario.js` L136-143 vuelca los ~600 himnos abiertos de corrido con mini-títulos sin acordeón ni conteo, y si no hay categorías muestra lo mismo que «Todos» sin avisar) | sí (`GET /api/hymns` devuelve `categories` y `category`) |
| Atajos de teclado rápidos (teclear un número enfoca el buscador, `25 + Intro + Intro` proyecta, `↑`/`↓` recorren himnos) | `web/modules/hymns/workspace.js` | **a medias** (solo Intro sobre una fila enfocada; teclear cifras no enfoca el buscador) | sí |
| Botón de avisos del himnario (videos faltantes, letras que no cuadran, archivos repetidos o sin número) y botón «Abrir la carpeta» si está vacío | `web/modules/hymns/workspace.js` | **falta** | sí para avisos (`report.notes` en `/api/hymns`); **no** para «Abrir la carpeta» (`system.contentOpen` falta en `sistema.rs`) |

---

### Medios (imágenes, videos, YouTube, audios, presentaciones y organización)

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| **Imágenes:** subir, renombrar, quitar, mover a categoría, proyectar y añadir al orden | `web/modules/media/images.js`, `upload.js` | **está** (`web/ventana/medios.js`) | sí (`rust/servidor/src/modulos/medios/mod.rs`) |
| **Imágenes:** cambiar encuadre entre «Completa» y «Llenar» | `web/modules/media/images.js` | **está** (`web/ventana/medios.js`) | sí (`media.fit`) |
| **Imágenes:** recortar/encuadrar eligiendo el punto focal (arrastrar la foto en modo «Llenar») y abrir vista previa grande | `web/modules/media/images.js`, `preview.js` | **falta** | sí (`media.fit` acepta `x`, `y`) |
| **Videos y audios:** subir, renombrar, proyectar y añadir al orden | `web/modules/media/clips.js`, `upload-clips.js` | **está** (`web/ventana/medios.js`) | sí (`medios/mod.rs`) |
| **Videos y audios:** quitar elemento (sin ofrecer borrar los que vienen de la carpeta Contenido) | `web/modules/media/clips.js` | **a medias** (`medios.js` L116 deja pulsar «Quitar» en archivos `source: 'folder'`, aunque el servidor responde error 409) | sí (`media.remove`) |
| **Videos:** añadir, cambiar o quitar subtítulos (`.srt`/`.vtt`) e insignia `CC` en la tarjeta | `web/modules/media/clips.js` | **falta** | sí (`POST /api/media/clips/:id/subtitles`, `media.subtitlesRemove`) |
| **Videos:** previsualizar en silencio dentro de Medios antes de proyectar | `web/modules/media/clips.js` | **falta** | sí |
| **Videos y audios:** barra de progreso real de conversión/descarga, botón «Reintentar» en errores y aviso/botón para instalar `ffmpeg` | `web/modules/media/clips.js` | **falta** | sí (`tareas.rs`, `media.retry`, `tools.install`) |
| **YouTube:** mostrar en Medios los videos ya descargados de YouTube | `web/modules/media/workspace.js`, `clips.js` | **falta** (fallo en `medios.js` L34-41: lee `images`, `videos`, `audios` y `decks`, pero omite `state.media.youtube`; ni siquiera se listan) | sí (`medios/mod.rs`, E5 parte 6) |
| **YouTube:** pegar un enlace y descargar un video de YouTube | `web/modules/media/workspace.js` | **falta** | sí (`media.youtube`) |
| **YouTube:** «Varios videos de YouTube» a la vez (pegar varios enlaces o un texto con enlaces y descargar en lote) | `web/modules/media/youtube-many.js` | **falta** | sí (`POST /api/media/youtube/enlaces`, `media.youtubeMany`) |
| **Presentaciones:** subir (PDF, PowerPoint, Keynote), ver tira de diapositivas, proyectar desde cualquiera, añadir al orden, renombrar, quitar y mover a categoría | `web/modules/slides/panel.js`, `upload.js` | **está** (`web/ventana/medios.js`) | sí (`rust/servidor/src/modulos/presentaciones/mod.rs`, E6) |
| **Presentaciones:** «Convertir de nuevo» una presentación | `web/modules/slides/panel.js` | **falta** | sí (`slides.reconvert`) |
| **Presentaciones:** avisos de letras faltantes o sustituidas, avisos Keynote, «Instalar las que faltan» y «Subir una letra» (`.ttf`/`.otf`/`.ttc`) | `web/modules/slides/panel.js` | **falta** | sí (`slides.installFonts`, `POST /api/slides/letra`) |
| **Presentaciones:** cambiar entre «Pasar con animaciones» y «Pasar como imágenes» y ver barra de progreso de conversión | `web/modules/slides/panel.js` | **falta** | sí para animaciones web/DeckCraft (`slides.live`, `jobs`); PowerPoint nativo queda fuera según `diferencias.md` |
| **Categorías:** crear, renombrar, eliminar y mover elementos a categorías | `web/modules/media/categories.js` | **a medias** (`medios.js` tiene chips, `+ Categoría`, menú de categoría y «Mover a…», pero al subir no adopta la categoría activa y no permite arrastrar) | sí (`media.categoryCreate/Rename/Remove/Move`) |
| **Arrastrar y soltar:** reordenar elementos, arrastrar un medio a una categoría, reordenar categorías y arrastrar archivos desde el escritorio para subir | `web/modules/media/drag.js`, `drop.js` | **falta** (tampoco respeta el orden guardado `mainOrder` al pintar) | sí (`media.order`, `media.categoryMove`, `media.categoryOrder`) |
| **Grupos y vista:** secciones separadas por tipo (Imágenes, Videos, Audios, Presentaciones) con conteo, cambiar vista Cuadrícula/Lista y aviso de programas faltantes | `web/modules/media/workspace.js` | **falta** (mezcla todo en una rejilla con filtros de tipo arriba; sin vista Lista ni aviso de programas) | sí |

---

### Textos

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Crear, editar, guardar (con autoguardado) y eliminar textos en los 3 estilos (Texto, Cita con autor, Texto fijo), con vista previa 16:9 y partes | `web/modules/texts/workspace.js` | **está** (`web/ventana/textos.js`) | sí (`rust/servidor/src/modulos/textos.rs`) |
| Configurar aspecto del Texto fijo (tipografía, tamaño, 9 posiciones, recuadro, movimiento y velocidad) y ponerlo en una capa | `web/modules/texts/workspace.js` | **está** (`web/ventana/textos.js`) | sí (`textos.rs`, `capas.rs`) |
| Atajo Intro para proyectar y deshabilitar «Guardar» cuando no hay cambios sin guardar | `web/modules/texts/workspace.js` | **a medias** (`textos.js` no tiene atajo Intro y deja «Guardar» siempre habilitado) | sí |

---

### Sitios web

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Agregar sitio por dirección web o archivo HTML, renombrar, quitar, proyectar y añadir al orden | `web/modules/web/workspace.js` | **está** (`web/ventana/sitios.js`) | sí (`rust/servidor/src/modulos/paginas.rs`) |
| Poner un sitio web en una capa (cuando permite incrustarse) | `web/modules/web/workspace.js` | **está** (`web/ventana/sitios.js`) | sí (`capas.rs`) |
| Compartir una pestaña viva del navegador en la proyección | `web/modules/web/share.js` | **a medias** (no está en Sitios ni usa WebRTC; se hace desde la pestaña integrada «Navegador» y no crea ficha en Sitios) | según `diferencias.md` (decisión 86): **no** tiene `web.share`/`web.shareStop`/`/api/web/share/signal`; en su lugar usa `navegador.compartir` en `navegador.rs` |

- **Qué tiene la ventana nueva y Manna web no:** vista previa 16:9 al lado en `sitios.js` con botón «Abrir en el Navegador», más la pestaña completa **Navegador integrado** (`web/ventana/navegador.js`: pestañas reales 16:9, historial, descargas con «Importar a Medios», «Cerrar todas las sesiones» y emergentes de ingreso).

---

### Atajos

- **Qué tiene la ventana nueva y Manna web no:** el módulo **Atajos** (`web/ventana/atajos.js`) es exclusivo de la ventana nueva; guarda piezas al aire de un toque (logo, anuncios, oración, bienvenida…) en `localStorage` del equipo (pendiente de guardarse en el servidor). No existe equivalente en Manna web.

---

### Tiempo

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Mostrar la hora actual en pantalla (formato 12 h / 24 h) | `web/modules/time/workspace.js`, `kind.js` | **falta** (no existe el módulo Tiempo en el riel) | sí (`rust/servidor/src/modulos/tiempo.rs`) |
| Crear, editar y eliminar temporizadores (con duración y sonido en los últimos 10 s) y cronómetros | `web/modules/time/workspace.js` | **falta** | sí (`time.save`, `time.remove`) |
| Iniciar, pausar y reiniciar relojes desde su lista, proyectarlos y añadirlos al orden | `web/modules/time/workspace.js` | **falta** (solo si un reloj ya está en el orden o se proyecta desde `Ctrl+K` aparecen sus mandos al aire) | sí (`time.start`, `time.pause`, `time.reset`) |
| Elegir aspecto (5 estilos: sencillo, digital, tarjeta, anillo, barra; 3 tamaños; 9 sitios; sutil/normal) con vista previa | `web/modules/time/workspace.js` | **falta** | sí (`tiempo.rs`) |
| Poner un reloj o temporizador en una capa sobre la proyección | `web/modules/time/workspace.js` | **falta** | sí (`layers.set` con `clock`) |

---

### Capas

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Encender o apagar capas que ya tienen contenido | `web/modules/layers/workspace.js`, `projection/escenario.js` | **está** (chips en `web/ventana/aire.js` L303-310) | sí (`layers.visible`) |
| Ver las 4 capas (incluidas las vacías, en orden 4→1 y avisos si una página espera o ya no está) y elegir qué poner en cada una («Poner aquí» / «Poner otra cosa») | `web/modules/layers/workspace.js` | **falta** (no existe el módulo Capas en el riel) | sí (`rust/servidor/src/modulos/capas.rs`, `layers.set`) |
| Recargar o quitar (vaciar) una capa | `web/modules/layers/workspace.js` | **falta** (no hay ninguna forma de vaciar una capa puesta en la ventana nueva) | sí (`layers.reload`, `layers.clear`) |
| Controlar un temporizador o cronómetro puesto en una capa (empezar/pausar, reiniciar, +1/−1 min e isla con la cuenta en vivo) | `web/modules/layers/workspace.js`, `projection/escenario.js` | **falta** | sí (`capas.rs`, `tiempo.rs`) |

---

### Ajustes

`web/ventana/ajustes.js` (L17) monta directamente `web/modules/settings/workspace.js` dentro de un panel superpuesto (`popover`), por lo que hereda sus secciones y agrega «Esta ventana» y «Internet».

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| **Apariencia de la proyección:** tamaño de texto, subtítulos, tipografía, colores, cita, sombra, fondos, subir/borrar imagen de fondo y oscurecer | `web/modules/settings/workspace.js`, `projection/controls.js` | **está** | sí (`proyeccion.rs`) |
| **Proyector de este equipo:** estado, encender/apagar e imagen de prueba | `web/modules/settings/workspace.js`, `projection/testcard.js` | **está** | sí (`proyeccion.rs`, app) |
| **Este equipo:** autoajuste (Automático / Completo / Ligero) para video de fondo, cristal y presentaciones animadas | `web/modules/settings/workspace.js`, `core/ajustes-equipo.js` | **está** (en la ventana nueva aplica video de fondo y animadas; «cristal» no tiene efecto porque no usa cristal desenfocado) | sí (solo cliente) |
| **Dispositivos:** conteo de conectados y diálogo QR con múltiples redes, aviso de cortafuegos de Windows y ayuda para TV | `web/modules/settings/workspace.js`, `system/devices.js` | **está** | sí (`sistema.rs`, `cortafuegos.rs`) |
| **Usuarios:** crear, editar nombre/funciones/administrador, cambiar PIN y quitar usuario | `web/modules/settings/usuarios.js` | **está** | sí (`rust/servidor/src/modulos/usuarios.rs`) |
| **Conexión por internet:** encender/apagar acceso desde fuera de la iglesia (túnel) | `server/modules/internet/index.js` (Manna web 1.73.2) | **a medias** (`ajustes.js` L39-41 muestra una sección explicativa: primera versión solo local) | **no** (`diferencias.md`: `internet.set`, `internet.own` en `despues`, decisión 82) |
| **Nube:** emparejar equipo oficial con código, sincronizar iglesia y elegir modo de himnario (nube/completo) | `server/modules/cloud/index.js` (Manna web 1.73.2) | **falta** (retirada de Ajustes en esta rama por la decisión 82) | **no** (`diferencias.md`: `cloud.*` y 17 rutas `/api/nube/` en `despues`) |
| **Programas del equipo principal:** ver lista de programas e instalar o actualizar (`yt-dlp`, `ffmpeg`, etc.) | `web/modules/settings/workspace.js` | **a medias** (el botón lanza la instalación, pero avisa «El avance está en la cola del culto» y la ventana nueva no tiene visor de tareas; el botón «Revisar el equipo» sale a `/requisitos`) | sí (`tools.install` en `programas.rs`) |
| **Carpeta de contenido:** ver ruta y conteo, «Abrir la carpeta» y «Cambiar…» | `web/modules/settings/workspace.js`, `core/contenido.js` | **está** en la interfaz (heredada), pero los botones fallan contra el servidor Rust | **no** para «Abrir» y «Cambiar…» (`system.contentOpen` y `system.contentPick` faltan en `sistema.rs`, aunque no figuran en `diferencias.md`; solo existe `system.contentSet`) |
| **Espacio en disco:** ver tamaño por categoría y borrar con doble confirmación | `web/modules/settings/workspace.js` | **está** | sí (`GET /api/system/disk`, `system.clean`; `free` y `size` quedan en `null` hasta E8 según `diferencias.md`) |
| **Este dispositivo — Tamaño de la interfaz:** deslizador de 1× a 1,08× | `web/modules/settings/workspace.js`, `web/control.html` | **a medias** (funciona al moverlo, pero `web/ventana.html` no aplica `manna.interfaz.tamano` al abrir la página; al recargar se pierde hasta volver a moverlo) | sí (solo cliente) |
| **Este dispositivo — Cambiar de función:** ir a elegir otra función (Orador, Alabanza, Proyección…) | `web/modules/settings/workspace.js` | **lleva a la interfaz anterior** (`workspace.js` L130 abre `/`, donde «Control total» lleva a `/control`) | sí (ruta `/`) |
| **Apagar o reiniciar Manna** (con opción de dejar o cerrar sesiones del navegador) | `web/modules/settings/workspace.js` | **está** | sí (`system.restart`, `system.shutdown`) |
| **Acerca de:** versión, «Buscar versión nueva» y enlace al sitio del proyecto | `web/modules/settings/workspace.js` | **está** (buscar versión nueva da error hasta E10; el enlace abre GitHub fuera) | **no** para actualización (`system.checkUpdate` y `system.update` entran en E10 según `diferencias.md`) |

- **Qué tiene la ventana nueva y Manna web no:** selector de **tema Claro / Oscuro / Del sistema** en Ajustes → «Esta ventana» (`web/ventana/ajustes.js` L23-33).

---

### Barra de arriba, escenario y «Buscar en todo»

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| **«Buscar en todo» (`Ctrl+K`):** buscar en Biblia, Himnario, Medios, Presentaciones, Textos, Tiempo y Sitios | `web/modules/projection/search.js` | **a medias** (`buscar.js` suma resultados del Orden y recientes de Biblia, pero le falta el botón `+` «Añadir al orden» en cada resultado; al abrir Textos/Sitios/Tiempo no selecciona el elemento, y Tiempo salta a Atajos) | sí |
| **Mandos al aire:** estado, Negro (`Mayús+B`), Solo fondo (`Mayús+C`), paso anterior/siguiente, volumen y mandos en vivo de la pieza proyectada | `web/modules/projection/escenario.js`, `live.js`, `volume.js` | **está** (`web/ventana/aire.js`) | sí (`proyeccion.rs`) |
| **Botón rápido de QR / Conectar dispositivos** en la barra superior | `web/modules/system/conexion.js` | **falta** (solo se abre entrando en Ajustes → Dispositivos) | sí |
| **Botón rápido de Encender/Apagar proyector** en la pantalla principal | `web/modules/projection/escenario.js`, `controls.js` | **falta** (`aire.js` solo muestra texto «Proyector apagado»; hay que ir a Ajustes → Proyector) | sí (`projection.display`) |
| **«Señalar» (puntero rojo) y «Mover»** (zoom/encuadre directo tocando la proyección) | `web/modules/projection/escenario.js`, `gestures.js` | **a medias** (encuadre/zoom está en los mandos inferiores para imágenes, pero sin arrastrar sobre la vista y sin «Señalar» / puntero rojo) | sí (`projection.pointer`, `projection.control`) |
| **Lista visible de tareas en curso (`jobs`):** progreso de descargas de YouTube, conversiones e instalación de programas/letras, y descartar errores | `web/modules/projection/escenario.js`, `core/jobs.js` | **falta** | sí (`tareas.rs`, `jobs.dismiss`) |
| **Aviso de programas faltantes** para el módulo abierto (con botón «Instalar») | `web/core/shell.js` | **falta** | sí (`tools.install`) |
| **Aviso de versión nueva de Manna** con botón «Actualizar ahora» | `web/core/shell.js` | **falta** | **no** (`system.update` entra en E10 según `diferencias.md`) |
| **Aviso de carpeta de contenido** sin elegir, desconectada o vacía | `web/core/shell.js` | **falta** | sí para detectar (`state.system.content`); **no** los botones Abrir/Cambiar (`system.contentOpen`/`Pick`) |
| **Aviso de actualización pendiente y de desconexión** (con botón «Reintentar» y guía tras 10 s) | `web/core/shell.js`, `core/connection.js` | **a medias** (`ventana.js` L209-215 avisa de reinicio y desconexión breve, sin botón «Reintentar» ni guía de solución) | sí (`system.restart`) |
| **«Escribe y busca»** (teclear cualquier letra o número en computador enfoca el buscador del módulo o abre «Buscar en todo») | `web/core/shell.js` | **falta** | sí (solo cliente) |
| **Confirmar antes de cerrar pestaña** y **ver versión junto al logo** | `web/core/shell.js`, `core/dom.js` | **falta** (en navegador no pide confirmación al cerrar `/ventana`; la versión solo está al final de Ajustes) | sí (solo cliente) |

- **Qué tiene la ventana nueva y Manna web no:**
  - Bloque fijo «Al aire» con vista previa «Al pasar», mandos de audio/video sobre la propia vista, tiempo restante y botón **«Volver» (`Mayús+V`)** siempre a mano (`web/ventana/aire.js`; en Manna web «Volver» solo existía en «En vivo» móvil).
  - «Buscar en todo» incluye el **Orden de hoy** y los **recientes de la Biblia** al abrirlo vacío (`web/ventana/buscar.js`).
  - Pestaña **Explorador** (`web/ventana/explorador.js`) reservada para archivos locales y memorias USB (llega funcional en E8).

---

### Revisar equipo

| Función (lo que hace en Manna web, dicho para el usuario) | Dónde está en Manna web (archivo) | En la ventana nueva | ¿El servidor de Manna rust la tiene? |
|---|---|---|---|
| Abrir «Revisar el equipo» desde Ajustes → Programas | `web/requisitos.html`, `web/roles/requisitos.js` | **lleva a la interfaz anterior** (`web/modules/settings/workspace.js` L118 salta a `/requisitos`, fuera de `/ventana`, y su botón «Abrir Manna» en `web/roles/requisitos.js` L123 manda a `/control`) | sí (`tools.scan`, `tools.install`, `tools.list`) |
| Vista integrada de revisión del equipo (resumen «Qué funcionará en este equipo» por módulo, «Volver a comprobar», progreso por programa e instrucciones manuales con enlace y orden copiable) | `web/requisitos.html`, `web/roles/requisitos.js` | **falta** (solo existe saliendo a `/requisitos`) | sí (`tools.scan`, `tools.install`, `tools.list`) |

---

## 3. Enlaces y botones que llevan fuera de la ventana nueva

| Archivo | Línea | Elemento | A dónde lleva | Notas |
|---|---:|---|---|---|
| `web/ventana/ajustes.js` | 36 | Enlace «Abrir la interfaz anterior» (`<a href="/control">`) | `/control` | En Ajustes → Esta ventana (respaldo intencionado). |
| `web/modules/settings/workspace.js` *(montado por `web/ventana/ajustes.js` L17)* | 118 | Botón «Revisar el equipo» (`go('/requisitos')`) | `/requisitos` | Sale de `/ventana`. En `web/roles/requisitos.js` L123, «Abrir Manna» enlaza a `/control` y deja al usuario en la interfaz anterior. |
| `web/modules/settings/workspace.js` *(montado por `web/ventana/ajustes.js` L17)* | 130 | Botón «Cambiar de función» (`go('/')`) | `/` | Abre `web/index.html`; al elegir «Control total» entra a `/control`, no a `/ventana`. |
| `web/modules/settings/workspace.js` *(montado por `web/ventana/ajustes.js` L17)* | 144 | Enlace «Sitio del proyecto» (`target="_blank"`) | `https://github.com/delosriosmedia/manna` | Abre enlace externo. |
| `web/core/session.js` | 19 | Redirección en `ensureRole('control')` (`ventana.js` L26) | `/?volver=...` | Solo ocurre si se entra a `/ventana` desde otro dispositivo sin sesión/permiso de control. |
| `web/core/dom.js` | 108 | Redirección en `guard()` ante respuestas 401/403 | `/?volver=...` | Solo ante sesión caducada o sin permiso. |

*(Nota: `web/ventana/orden.js` L113 menciona «la interfaz anterior» solo como texto explicativo, sin enlace; y «Abrir la interfaz nueva» en `web/modules/settings/workspace.js` L52 se oculta porque `ajustes.js` L16 pasa `enVentana: true`.)*

---

## 4. No aplica a la ventana principal (no contado)

- **Interfaz móvil «En vivo»** (`web/modules/envivo/`): vista reducida de celular, doble toque táctil (`armedClick`) y botón «Escuchar en este dispositivo» (`web/modules/projection/preview.js`, que en el equipo principal siempre está desactivado).
- **Funciones exclusivas de la nube** (`server/modules/cloud/`, `preparacion`, `administrar`, `superadmin`): preparar el culto desde casa, enlaces YouTube sin descargar en la nube (`ytlink`), administración de iglesia en la nube y panel de superadministrador (iglesias, planes, copias en Google Drive).
- **Pantallas de otros roles:** Orador, Orador sencillo, Alabanza y Proyección (`web/roles/`).
