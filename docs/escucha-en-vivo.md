# Escucha en vivo: citas bíblicas dichas por el predicador

Fecha: 2026-12-05 · Investigación y plan técnico. No cambia código.

**Decidido por el dueño el 2026-12-05 (decisión 92 de `docs/PLAN.md`):** se hace con Parakeet TDT 0.6B v3, local, en Manna rust, **cuando Manna rust esté más consolidada**. No es una fase del plan de la primera versión (`docs/plan-escritorio-rust.md`, sección 16): se retoma cuando el dueño lo diga (S72). Los criterios para detectar y proyectar están por hablar (sección 7).

## 1. El pedido

> «A través de la entrada de audio predeterminada del equipo (que normalmente será audio USB de la consola), Manna pueda activar una función de escuchar en vivo el audio, que activaríamos en los momentos del tema principal o sermón, para que Manna analice en vivo lo que dice el predicador y detecte citas bíblicas que mencionen y automáticamente las busque en Manna y las proyecte.»
>
> «A veces puede ser una cita exacta: "busquemos Mateo 4.32". O puede ser: "hermanos, busquemos en Mateo". Sigue hablando, y más adelante dice: "vamos al capítulo 3". Sigue hablando, y más adelante dice: "y el versículo 20".»
>
> «Primero necesito que investigue […] qué modelo es el mejor, el más adecuado actualmente para hacerlo y económico, y si hay alguno local que se pueda implementar en lugar de en la nube. Y luego ya hablaremos sobre los criterios y condiciones para detectar.»

## 2. En corto

- **Se puede hacer local, sin internet y sin costo por uso.** Solo hace falta un modelo que pase voz a texto. Entender la cita lo hace el detector que Manna ya tiene (`rust/biblia/src/citas.rs`), sin modelos de lenguaje.
- **Modelo recomendado: Parakeet TDT 0.6B v3, de NVIDIA**, corrido frase a frase con el motor `transcribe.cpp`. En la prueba escribió las 17 citas, casi todas en cifras, a 13 veces el tiempo real usando solo el procesador.
- **Respaldo liviano: Whisper small**, si el equipo no tiene memoria para Parakeet.
- **Los servicios de voz a texto en la nube quedan descartados para esta función** (decisión 92). Soniox costaría unos 0,12 USD por hora, cerca de 1 USD al mes por iglesia, pero haría depender el sermón de internet. La sección 4 queda como referencia.
- **Va en Manna rust**, no en Manna web, que está quieta en la 1.73.2.
- **Falta medir lo que decide:** un sermón real, con la voz y la sala de la iglesia, en el PC de Leidy.

## 3. Lo medido el 2026-12-05

**Cómo.** Un texto de 75 s con 17 citas dichas como las diría un predicador (exactas, por partes, con números en palabras, libros poco comunes y una frase trampa con cantidades), leído por la voz Paulina de macOS (español de México) y pasado a 16 kHz mono. Cada modelo corrió solo con procesador y 4 hilos, en un Mac M3 Pro. Los que no son de streaming recibieron el audio partido por silencios de 400 ms.

**Límites de la prueba.** La voz es sintética y limpia: no tiene eco, música ni acento colombiano. El M3 Pro es más rápido que el equipo mínimo (Core i7 de 9.ª generación): ahí las velocidades serán menores, calculo que cerca de la mitad. Sirve para comparar modelos entre sí, no para prometer cifras.

| Modelo | Descarga | Memoria pico | Velocidad | Espera por frase | Citas |
| --- | --- | --- | --- | --- | --- |
| **Parakeet TDT 0.6B v3** (Q5) | 549 MB | 1.054 MB | 13,4× | 0,4 s (0,8 s con 2 hilos) | 17 de 17. Cifras casi siempre («capítulo 13, versículos del 4 al 7», «Juan 3:16»). Escribe «Abacuc» |
| Whisper small (Q8) | 270 MB | 519 MB | 5,4× | 1,1 s (2,5 s con 2 hilos) | 17 de 17. Siempre cifras. Junta «3 16» en «316» y escribe «Abacuc», «de uteronomio» |
| Canary 1B v2 (Q5) | 837 MB | 1.486 MB | 8,5× | 0,7 s | 17 de 17, con formato «3:16». Pesa demasiado |
| Whisper large-v3-turbo (Q5) | 620 MB | 850 MB | 0,6× | 9,5 s | 17 de 17, el texto más limpio. **No alcanza el tiempo real sin tarjeta gráfica** |
| Nemotron 3.5 ASR Streaming (Q5) | 560 MB | 1.118 MB | 11× | Texto firme a 50 ms | Unas 13 de 17. Escribe «capítulo XIII», cambió «Apocalipsis 22» por «XXI» y perdió «versículo 105» |
| Moonshine streaming small-es | 122 MB | 687 MB | 24× | — | **Inventó texto** («En aquel tiempo, el Señor nos dijo») y números («Juan 3, 18, 22, 1 al 8») |
| Moonshine streaming tiny-es | 32 MB | 324 MB | 56× | — | Unas 13 de 17, números en palabras, libros mal escritos |

Lo que enseñó:

- **Los modelos de streaming verdadero escriben peor los números**, que es justo lo que importa aquí. Nemotron dio un capítulo equivocado y Moonshine inventó una cita. Con proyección automática, eso es poner en pantalla un versículo que nadie dijo.
- **Frase a frase alcanza.** La cita aparece cuando el predicador hace la pausa: 0,4 s de silencio más lo que tarda el modelo. Nadie lee el versículo antes de terminar de anunciarlo.
- **El vocabulario de los 66 libros ayuda poco.** A Parakeet le corrigió «Eclesiastés» pero no «Abacuc». A Whisper small lo empeoró: empezó a escribir números romanos. Tolerar «Abacuc» por «Habacuc» le toca al detector.
- **En Nemotron por streaming**, el motor ignora el vocabulario y no deja elegir cómo salen los números.
- **Moonshine**: su ficha dice MIT, pero su biblioteca avisa al cargar esos modelos que van con una licencia no comercial. Descartado mientras no se aclare.

## 4. Voz a texto en la nube: descartada para esta función

Descartada por el dueño (decisión 92). No tiene que ver con Manna Iglesia en la nube. Queda solo como referencia. Precios confirmados en buscadores contra las páginas oficiales el 2026-12-05; lo demás viene del informe del asistente y está **sin verificar**.

| Servicio | USD por hora en vivo | 8 h al mes | Notas |
| --- | --- | --- | --- |
| Soniox (STT v6) | 0,12 | 0,96 | El más barato. WebSocket sin SDK. Sin crédito gratis (sin verificar) |
| ElevenLabs Scribe v3 Live | 0,22 + 0,08 con palabras clave | 1,76 a 2,40 | Bajó de 0,39 en noviembre de 2026. Guarda el audio 2 años si no se cambia (sin verificar) |
| Deepgram Nova-3 Multilingual | 0,35 en promoción (0,55 normal), más palabras clave | 2,80 a 4,40 | 200 USD de crédito inicial; las fuentes no coinciden en si vence |

Por qué no es la primera opción: el culto no debe depender de internet (límite del proyecto), el audio del sermón saldría de la iglesia y cada iglesia tendría que crear una cuenta y poner su clave. Ninguno se probó con audio: haría falta una cuenta.

## 5. Cómo quedaría en Manna rust

1. **Captura.** La entrada de audio predeterminada del equipo principal, con el paquete `cpal` (0.18.2), a 16 kHz mono. En Mac pide el permiso del micrófono; sin firma, macOS lo vuelve a pedir tras cada actualización, como los demás permisos.
2. **Corte por frases.** Silero VAD, que ya viene dentro de `transcribe.cpp`.
3. **Voz a texto.** `transcribe.cpp` (MIT, versión 0.5.2 del 2026-11-29) con su paquete oficial de Rust, `transcribe-cpp` 0.5.2. El motor pesa 2,6 MB comprimido y trae binarios para Windows x64 y Mac. Con 2 o 3 hilos y prioridad baja, para no quitarle procesador al video.
4. **El oído de citas.** Lógica pura sobre `citas.rs`: recuerda el libro y el capítulo mientras el predicador sigue hablando, pasa a cifras los números en palabras y los romanos, separa «316» en 3:16, tolera «Abacuc», y solo acepta lo que existe en la Biblia instalada. Sin modelos de lenguaje. Aquí entran los criterios de la sección 6.
5. **Salida.** Lo que ya existe: `projection.over` pone un pasaje encima de lo que está al aire sin cambiarlo, y «Volver a…» deshace durante 10 s.
6. **El modelo se descarga aparte**, desde Ajustes, con su huella, como el himnario: 549 MB no caben en un instalador que apunta a 25 MB. Después funciona sin internet.
7. **Si el motor se cae, el culto sigue.** Corre aislado del servidor y Manna solo avisa que dejó de escuchar.

## 6. Plan por fases

No empieza hasta que el dueño lo diga. Entra como módulo nuevo, sin tocar los que haya.

| Fase | Qué se hace | Cómo se sabe que quedó |
| --- | --- | --- |
| **L0 · Prueba pequeña** | Medir Parakeet v3 en el PC de Leidy con 10 a 15 minutos de un sermón real grabado desde la consola, con un himno a 1080p al aire. Whisper small, al lado, como respaldo. Aquí se confirman el motor (`transcribe.cpp`) y `cpal` | Más rápido que el tiempo real con 3 hilos, sin cuadros perdidos en el video, memoria dentro de lo que el equipo tiene libre, y cuántas citas acierta. Si Parakeet no pasa: Whisper small. Si ninguno pasa, decide el dueño |
| **L1 · El oído de citas** | La lógica que arma la cita a lo largo del tiempo, con los criterios que fije el dueño | Pruebas con transcripciones, vistas fallar antes. No necesita audio |
| **L2 · Escuchar** | Módulo `escucha`: captura, corte por frases, motor, botón de encender, medidor de nivel y el texto en vivo en el control | En Windows y en Mac, una hora seguida sin que crezca la memoria |
| **L3 · Proyectar** | Unir el oído con la proyección, con sus permisos y el aviso «Escuchando» | La prueba en la ventana de verdad pulsa cada botón nuevo |
| **L4 · Un culto en sombra** | Escucha un sermón real y anota lo que habría proyectado, sin proyectar nada | El dueño revisa la lista y decide si se enciende |

## 7. Decisiones

Tomadas el 2026-12-05 (decisión 92):

- **El modelo:** Parakeet TDT 0.6B v3 (CC-BY-4.0, pide dar el crédito a NVIDIA), local. Es la única excepción a «sin modelos de lenguaje», y vale porque es local y solo transcribe voz. No redacta ni decide: la cita la sigue armando código propio.
- **Dónde:** en Manna rust, cuando esté más consolidada. No en Manna web.
- **Voz a texto en la nube:** descartada para esta función.

Pendientes:

- **El motor y la captura** (`transcribe.cpp`, MIT, y `cpal`): propuestos; se confirman en L0.
- **Una grabación de un sermón real**, tomada de la consola, para L0. La entrega el dueño.
- **Los criterios**, antes de L1: si proyecta sola o propone y alguien confirma, cuánto tiempo recuerda el libro y el capítulo, qué hace con una cita dudosa o que no existe («Mateo 4:32»: el capítulo llega al 25), en qué versión proyecta y quién puede encenderla.

## 8. Lo que no se pudo comprobar

- Nada en el equipo mínimo ni en Windows: velocidad, memoria y temperatura tras 40 minutos.
- Ningún modelo con una voz real, con el eco de la sala ni con acento colombiano.
- Ningún servicio de la nube con audio.
- La memoria de Parakeet (1 GB de pico) en el equipo de Nueva Vida, que tiene 7,7 GB casi llenos. Parte es el archivo del modelo, que el sistema puede soltar; hay que medirlo allí.
- La entrada USB de la consola en Windows: nivel, y que el equipo no la cambie sola por el micrófono del portátil.
- Si `transcribe.cpp`, que tiene ocho meses, se mantiene. El respaldo es `sherpa-onnx` (Apache 2.0, paquete de Rust 2.0.3), que corre el mismo modelo.

## Anexo: el texto de la prueba y lo que escribió cada modelo

Sirve de punto de partida para las pruebas de L1: es texto real de los modelos, con sus errores. El texto es inventado para la prueba.

**Lo que se dijo** (los números, en palabras, para que la voz los leyera igual siempre):

> Hermanos, busquemos Mateo cuatro, veintitrés. A veces, hermanos, busquemos en Mateo. Dios nos habla de muchas maneras, y esta mañana nos quiere hablar a través de su palabra, porque su palabra es viva y eficaz. Vamos al capítulo cinco. Aquí Jesús subió al monte y enseñaba a sus discípulos, y les decía que ellos eran la luz del mundo. Y el versículo dieciséis dice así. Ahora vayamos a Primera de Corintios, capítulo trece, versículos del cuatro al siete. También dice Habacuc dos cuatro que el justo por su fe vivirá. Segunda de Timoteo tres dieciséis. Apocalipsis veintidós, versículo veintiuno. El Salmo ciento diecinueve, versículo ciento cinco. Filemón, versículo seis. Deuteronomio seis, del cuatro al nueve. Eclesiastés doce trece. Y en Primera de Juan uno nueve. Hebreos once uno. Romanos ocho veintiocho. Isaías cincuenta y tres cinco. Juan tres dieciséis. Hace doce años llegaron a esta iglesia cuarenta personas, y hoy somos más de trescientos.

**Parakeet TDT 0.6B v3** (cada «|» es una frase):

> Hermanos, busquemos Mateo 4, 23. | A veces, hermanos, busquemos en Mateo, Dios nos habla de muchas maneras, y esta mañana nos quiere hablar a través de su palabra, porque su palabra es viva y eficaz. | Vamos al capítulo 5. Aquí Jesús subió al monte y enseñaba a sus discípulos, y les decía que ellos eran la luz del mundo. | Y el versículo dieciséis dice así. | Ahora vayamos a Primera de Corintios, capítulo 13, versículos del 4 al 7. | También dice Abacuc 2.4 que él justo por su fe vivirá. | Segunda de Timoteo 3.16 | Apocalipsis 22, versículo 21. | El Salmo 119, versículo 105. | Filemón, versículo 6. | Deuteronomio 6, del 4 al 9. | Eclesiastes 12.13 y en 1 Juan 1, 9, Hebreos 11.1, Romanos 8, 28, Isaías 53: 5, Juan 3:16. | Hace 12 años llegaron a esta iglesia 40 personas, y hoy somos más de 300.

**Whisper small:**

> Hermanos, busquemos Mateo 4, 23. | A veces, hermanos, busquemos en Mateo. Dios nos habla de muchas maneras, y esta mañana nos quiere hablar a través de su palabra, porque su palabra es viva y eficaz. | Vamos al capítulo 5. Aquí Jesús subió al monte y enseñaba a sus discípulos, y les decía que ellos eran la luz del mundo. | y el versículo 16 dice así. | Ahora vayamos a primera de Corintios, capítulo 13, versículos del 4 al 7. | También dice Abacuc 2.4 que el justo por su fe vivirá. | Segunda de Timoteo 316. | Apocalipsis 22, versículo 21. | El Salmo 119, versículo 105. | filemón, versículo 6. | de uteronomio 6, del 4 al 9. | Ecclesiastes 12-13 y en primera de Juan 1-9, Hebreos 11-1, Romanos 8-28, Isaías 53-5, Juan 3-16. | Hace 12 años llegaron a esta iglesia 40 personas, y hoy somos más de 300.

Lo que el oído de citas tiene que resolver, visto aquí: un mismo par capítulo y versículo llega como «4, 23», «2.4», «3:16», «53: 5», «12-13» o «316»; el libro puede venir con otra letra («Abacuc», «Eclesiastes», «de uteronomio») o como «1 Juan» y «primera de Juan»; un número puede salir en palabras («dieciséis»); y «40 personas» o «12 años» no son citas.

## Fuentes

- Parakeet TDT 0.6B v3 (CC-BY-4.0; 3,45 % de error en español en FLEURS, según NVIDIA): https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3
- `transcribe.cpp`: https://github.com/handy-computer/transcribe.cpp · paquete de Rust: https://crates.io/crates/transcribe-cpp
- Nemotron 3.5 ASR Streaming (OpenMDW-1.1): https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b
- Moonshine streaming en español: https://huggingface.co/moonshine-ai/moonshine-streaming-small-es
- `sherpa-onnx`: https://github.com/k2-fsa/sherpa-onnx
- Soniox: https://soniox.com/pricing · ElevenLabs: https://elevenlabs.io/pricing/api · Deepgram: https://deepgram.com/pricing
- Los informes completos de la investigación (16 servicios de la nube y 15 modelos locales), que escribió Gemini 4 Neon el 2026-12-05, están en `docs/escucha-investigacion/`, con sus cifras sin verificar.
