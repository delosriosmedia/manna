# Diferencias declaradas del contrato C1

El contrato C1 compara por HTTP lo común entre **Manna web 1.73.2** y **Manna rust**. Por eso cada prueba comprueba campos concretos y nunca el objeto entero: lo que Manna rust añade se prueba aparte contra Manna rust, sin romper la referencia de Manna web.

## Lo que Manna rust añade y C1 no compara

Según las secciones 4, 5, 6 y 8 de `docs/plan-escritorio-rust.md`:

1. **Clave de un solo uso por orden** (sección 8, punto 5 · fase E4): `web/core/api.js` envía una clave única en cada `POST /api/action` (cabecera `X-Manna-Orden`) para que una orden cuya respuesta se pierde en un corte de red no se aplique dos veces, y `GET /api/action/:clave` dice si llegó (`{ done }`). Hecho en E4 (parte 3). C1 no exige ni compara esa clave, y Manna web la ignora.
2. **Revisión de cada espacio** (sección 8, punto 2 · fase E4): los eventos de `GET /api/events` llevan un número de revisión por espacio para detectar eventos perdidos: cada `patch` lleva `rev`, y cada `state`, la clave `_revs` (`{ <espacio>: n }`), que la página no trata como un espacio. Hecho en E4 (parte 2); `GET /api/state` no la lleva. C1 compara los campos del contenido y admite propiedades adicionales en el evento y en cada espacio.
3. **Clave del arranque** (sección 4 · fase E3): en Manna rust, apagar (`system.shutdown`), reiniciar (`system.restart`) y el explorador de archivos (E8) piden además una cookie de sesión de arranque (`HttpOnly` y `SameSite=Strict`) que solo recibe la ventana principal (o el arnés en pruebas sin ventana). En Manna web 1.73.2 basta `isLocal` y el permiso `system.admin`.
4. **Cabecera `Host` para contar como equipo principal** (sección 5, regla 3 · fase E7): en Manna rust, una petición desde `127.0.0.1` o `::1` con un `Host` ajeno o ausente se trata como dispositivo de la red y pide PIN (defensa contra DNS rebinding). Hecho en E7 (parte 0); se prueba contra Manna rust en `test/contrato/c1-navegador.test.js` y en las pruebas de Rust de `rust/servidor/src/http.rs`. Manna web 1.73.2 no revisa `Host`, así que la prueba del contrato se salta contra ella.
5. **Latido más corto y espacios privados por conexión** (secciones 4 y 8): en Manna rust el `ping` pasa de 10 s a 5 s (E4) y los espacios del navegador integrado (E7) y del explorador/dispositivos (E8) se envían solo a la ventana principal (la conexión con la clave del arranque: `Estado::registrar_de_ventana`, hecho en E7, parte 1, para `navegador`). C1 no fija el intervalo entre `ping` ni exige una lista cerrada de espacios en `state`.
6. **`off` en `POST /api/slides/deckcraft`** (E6, parte 6): la ventana del proyector avisa que dejó de pasar la presentación con DeckCraft porque el equipo no alcanza, y desde ahí los pasos van por imágenes. Lo tienen Manna rust y Manna web desde su próxima versión; C1 lo prueba solo contra Manna rust mientras la referencia sea la 1.73.2 (en Manna web, `test/diapositivas.test.js`).

## Órdenes y rutas de Manna web que E3 no lleva

### Entran en fases posteriores (sus pruebas C1 se añaden al empezar cada fase)

- **E4 (red local robusta):** `system.recheck` («un solo Manna a la vez»), con su prueba en `c1-un-solo-manna.test.js`.
- **E5 (himnario, medios, páginas web y programas)** — sus pruebas están en `c1-himnario`, `c1-medios`, `c1-paginas` y `c1-programas`, pendientes en Manna rust hasta su parte de E5:
  - Programas y disco: `tools.scan`, `tools.install`, `system.clean`, `GET /api/system/disk`. Hechas en la parte 2; `system.clean` borra las imágenes desde la parte 4, los videos y audios desde la parte 5, los de YouTube desde la parte 6 y los archivos de páginas web desde la parte 7; los demás grupos responden sin borrar hasta que lleguen sus módulos, y hasta E8 `GET /api/system/disk` da `free` y `size` en `null`. En Mac, Manna rust también instala el «Node.js para YouTube», porque no trae Node.
  - Himnario: `hymns.favorite`, `order.setTrack` (solo aplica a elementos `song`), `GET /api/hymns`, `GET /api/hymns/search`, `GET /api/hymns/:number`, `GET /api/hymns/:number/pista.mp4`. Hechas en la parte 3, sin la nube (R2, `/himnos-nube/` y la sincronización de favoritos).
  - Medios (imágenes y categorías en la parte 4; videos, audios, conversión, vista previa y subtítulos en la parte 5; YouTube en la parte 6, donde poner al día yt-dlp solo toca el que instaló Manna; hasta E6 las categorías y el orden no aceptan presentaciones): `media.rename`, `media.fit`, `media.youtube`, `media.youtubeMany`, `media.retry`, `media.subtitlesRemove`, `media.remove`, `media.categoryAdd`, `media.categoryRename`, `media.categoryRemove`, `media.categoryMove`, `media.order`, `media.categoryOrder`, `POST /api/media/images`, `POST /api/media/images/:id/thumb`, `POST /api/media/youtube/enlaces`, `POST /api/media/clips`, `POST /api/media/clips/:id/thumb`, `POST /api/media/clips/:id/subtitles`, `POST /api/media/clips/:id/original`.
  - Páginas web (hechas en la parte 7, con la capa que espera a que su dirección conteste; la página que va en su propia ventana se abre desde E7, y hasta entonces solo se ve su ficha): `web.add`, `web.rename`, `web.remove`, `POST /api/web`, `GET /paginas/:id`.
- **E6 (presentaciones con DeckCraft)** — sus pruebas están en `c1-presentaciones.test.js`, pendientes en Manna rust hasta sus partes 2 a 5: `slides.finish`, `slides.rename`, `slides.live`, `slides.reconvert`, `slides.installFonts`, `slides.remove`, `GET /api/slides/:id/original`, `GET /api/slides/:id/fuentes`, `POST /api/slides/deckcraft`, `POST /api/slides`, `POST /api/slides/:id/pages/:n`, `POST /api/slides/powerpoint`, `POST /api/slides/letra`. **Diferencia declarada:** la aplicación PowerPoint no entra en Manna rust (sección 10): ni convertir con ella ni el pase en vivo. `POST /api/slides/powerpoint` sí está, porque es la ruta por la que se sube un PowerPoint o un Keynote para que lo convierta DeckCraft.
- **E7 (navegador integrado):** `web.share`, `web.shareStop`, `POST /api/web/share/signal` (decisión 86).
  Nuevo en Manna rust (E7, parte 1): las órdenes `navegador.abrir`, `cerrar`, `elegir`, `ir`, `atras`, `adelante`, `recargar`, `hueco` y `mostrar` (solo la ventana principal, con `system.admin`; sin la app con ventana, 409) y el espacio `navegador`. En la parte 3, el historial (`GET /api/navegador/historial?desde=&max=` y `navegador.borrarHistorial`) y las descargas (`navegador.importar` y `navegador.quitarDescarga`, la lista en `navegador.descargas`), que no necesitan la app. Sus pruebas están en `c1-navegador.test.js` y no corren contra Manna web.
- **E8 (explorador de archivos y memorias USB):** nuevo en Manna rust (`GET /api/archivos/lugares`, `GET /api/archivos`, `archivos.importar`); sus pruebas están en `c1-archivos.test.js`, no corren contra Manna web y quedan pendientes en Manna rust hasta su parte de E8.
- **E10 (instalador y actualizador):** `system.checkUpdate`, `system.update` (sección 12).

### Quedan fuera de esta versión (`despues`, secciones 1 y 16)

- **14 órdenes:** `internet.set`, `internet.own` (2); `cloud.code`, `cloud.pair`, `cloud.hymnal` (3); `super.refresh`, `super.add`, `super.remove`, `super.set`, `super.access`, `super.plan`, `super.backup`, `super.backups`, `super.restore` (9).
- **29 rutas:** las 17 de `/api/nube/` (`cloud`), las 5 de `/api/nube/super/` (`church`), las 2 de Google Drive (`super`), `POST /api/session/alta` (`users`) y las 4 rutas de himnario en la nube/R2 (`GET /himnos/:file`, `GET /himnos-letras/:dir/:file`, `GET /himnos-nube/:file`, `GET /himnos-letras-nube/:dir/:file`). En local, los himnos se sirven montando las carpetas locales, no por esas rutas.

## Diferencias de conteo respecto a la sección 1 del plan

La sección 1 del plan contó `62` rutas buscando `app.route(` en `server/` (`37` dentro y `25` en `despues`). Al inventariar todas las rutas registradas aparecen **68 rutas** (`39` dentro y `29` en `despues`):

- `+4` rutas registradas con `router.route(` en el núcleo (`POST /api/action`, `GET /api/state`, `GET /api/events`, `POST /api/events/sound`).
- `+2` rutas porque el bucle de `server/modules/system/index.js` registra 3 redirecciones con una sola llamada (`GET /presentador`, `GET /orden`, `GET /guion`).
- `4` rutas del himnario (`GET /himnos/:file`, `GET /himnos-letras/:dir/:file`, `GET /himnos-nube/:file`, `GET /himnos-letras-nube/:dir/:file`) pasan a `despues` porque solo existen para R2 o un equipo emparejado con la nube.
