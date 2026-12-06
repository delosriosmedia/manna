// Módulo Medios de la ventana principal: las imágenes, los videos, los audios y las presentaciones de la iglesia en una
// sola rejilla (state.media y state.slides), con sus categorías (media.categories). Subir usa las ventanas de siempre de
// Medios y Diapositivas (openUpload, openClipUpload y openDeckUpload); cambiar el nombre, mover de categoría y quitar,
// sus órdenes (media.* y slides.*). Lo elegido se ve abajo, en una franja: el encuadre de una imagen, lo que pasa con un
// video o las diapositivas de una presentación, que se proyectan desde la tocada.
import { action, state, subscribe } from '/core/api.js';
import { dialog, guard, h, menu, toast } from '/core/dom.js';
import { isImageFile } from '/core/images.js';
import { formatTime } from '/core/playback.js';
import { askText } from '/modules/media/dialogs.js';
import { openUpload } from '/modules/media/upload.js';
import { CLIP_TYPES, extensionOf, openClipUpload } from '/modules/media/upload-clips.js';
import { pageUrl, thumbUrl } from '/modules/slides/deck.js';
import { acceptsDeck, DECK_ACCEPT, openDeckUpload } from '/modules/slides/upload.js';
import { crearPie, cortados, ic, kindIco, marcaAire, repintar, say } from './piezas.js';

const FILTROS = [['todo', 'Todo'], ['imagenes', 'Imágenes'], ['videos', 'Videos'], ['audios', 'Audios'], ['presentaciones', 'Presentaciones']];
const DE_FILTRO = { imagenes: ['image'], videos: ['video', 'youtube'], audios: ['audio'], presentaciones: ['slides'] };
const NOMBRE = { image: 'Imagen', video: 'Video', youtube: 'Video de YouTube', audio: 'Audio', slides: 'Presentación' };
const QUE = { image: 'la imagen', video: 'el video', youtube: 'el video', audio: 'el audio', slides: 'la presentación' };
const ENCUADRES = [['contain', 'Completa', 'Se ve entera; con bandas negras si no tiene la forma de la pantalla'], ['cover', 'Llenar', 'Llena la pantalla; se recorta lo que sobre']];
const ACEPTA = ['image/jpeg', 'image/png', 'image/webp', 'image/gif', 'video/*', 'audio/*', ...CLIP_TYPES.video, ...CLIP_TYPES.audio, DECK_ACCEPT].join(',');
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;

export function createMedios({ abrir, can }) {
  const el = h('div', { class: 'modroot' });
  let filtro = 'todo';
  let cat = null; // null: todas; 'principal': las que no están en ninguna; o el id de una categoría
  let elegido = null; // id
  let esperado = null; // lo recién subido, hasta que llega con el estado
  let foco = null;

  // Todo en una lista, con su tipo: { tipo, id, nombre, x }.
  function entradas() {
    const m = state.media || {};
    return [
      ...(m.images || []).map((x) => ({ tipo: 'image', id: x.id, nombre: x.name, x })),
      ...(m.videos || []).map((x) => ({ tipo: x.kind === 'youtube' ? 'youtube' : 'video', id: x.id, nombre: x.name, x })),
      ...(m.audios || []).map((x) => ({ tipo: 'audio', id: x.id, nombre: x.name, x })),
      ...(state.slides?.decks || []).map((x) => ({ tipo: 'slides', id: x.id, nombre: x.name, x })),
    ];
  }
  const categorias = () => state.media?.categories || [];
  const catDe = (id) => categorias().find((c) => c.items.includes(id)) || null;
  function visibles() {
    let xs = entradas();
    if (DE_FILTRO[filtro]) xs = xs.filter((e) => DE_FILTRO[filtro].includes(e.tipo));
    if (cat === 'principal') xs = xs.filter((e) => !catDe(e.id));
    else if (cat) {
      const c = categorias().find((x) => x.id === cat);
      xs = c ? c.items.map((id) => xs.find((e) => e.id === id)).filter(Boolean) : [];
    }
    return xs;
  }
  const entrada = (id = elegido) => entradas().find((e) => e.id === id) || null;
  const usable = (e) => (e.tipo === 'slides' ? e.x.status === 'ready' : e.tipo === 'image' ? true : e.x.status === 'ready' || e.x.usable === true);
  const pedido = (e, paso) => (e.tipo === 'image' ? { kind: 'image', data: { id: e.id, fit: e.x.fit } }
    : e.tipo === 'slides' ? { kind: 'slides', data: { id: e.id }, ...(paso != null && { step: paso }) }
      : { kind: e.x.kind || e.tipo, data: { id: e.id } });
  const proyectar = guard(async (paso) => {
    const e = entrada();
    if (!e || !usable(e)) return;
    await action('projection.show', pedido(e, e.tipo === 'slides' ? paso ?? 0 : undefined));
  });
  const alAireId = () => {
    const it = state.projection?.item;
    return it?.source?.data?.id || null;
  };

  function elegir(id) {
    elegido = id;
    const e = entrada();
    if (e) say(`Elegido: ${e.nombre}`);
    pintar();
  }

  // ---- Subir ----
  const campo = h('input', { id: 'm-subir', type: 'file', accept: ACEPTA, multiple: true, hidden: true, onchange: () => { const fs = [...campo.files]; campo.value = ''; subir(fs); } });
  const listo = (ids) => { const id = [].concat(ids)[0]; if (id) { esperado = id; elegido = id; pintar(); } };
  function subir(archivos) {
    if (!archivos.length) return;
    const imgs = archivos.filter(isImageFile);
    const videos = archivos.filter((f) => CLIP_TYPES.video.includes(extensionOf(f.name)));
    const audios = archivos.filter((f) => CLIP_TYPES.audio.includes(extensionOf(f.name)));
    const decks = archivos.filter(acceptsDeck);
    const resto = archivos.length - imgs.length - videos.length - audios.length - decks.length;
    if (resto) toast(`${plural(resto, 'archivo no es', 'archivos no son')} una imagen, un video, un audio ni una presentación.`, 'error');
    // Una ventana de subida a la vez: primero las imágenes, luego los videos, los audios y las presentaciones.
    if (imgs.length) openUpload(imgs, { onDone: listo });
    else if (videos.length) openClipUpload(videos, 'video', { onDone: listo });
    else if (audios.length) openClipUpload(audios, 'audio', { onDone: listo });
    else if (decks.length) openDeckUpload(decks[0], { onDone: listo });
    const quedan = [imgs, videos, audios, decks].filter((g) => g.length).length - 1 + Math.max(0, decks.length - 1);
    if (quedan > 0) toast('Sube cada tipo por separado: primero va este.', 'info');
  }

  // ---- Categorías ----
  const nuevaCat = () => askText('Categoría nueva', '', async (name) => { await action('media.categoryAdd', { name }); say(`Categoría nueva: ${name}. Mueve algo a ella con el botón ⋯ de su tarjeta.`); }, { placeholder: 'Anuncios, Fondos, Niños…', action: 'Crear' });
  function menuCat(boton) {
    const c = categorias().find((x) => x.id === cat);
    if (!c) return;
    menu(boton, [
      { label: 'Cambiar el nombre', icon: 'pencil-simple', onclick: () => askText('Cambiar el nombre', c.name, (name) => action('media.categoryRename', { id: c.id, name })) },
      { label: 'Eliminar la categoría', icon: 'trash', onclick: () => {
        const box = dialog('Eliminar la categoría', h('p', {}, `«${c.name}» desaparece; lo que tenía vuelve a Principal. No se borra nada de Medios.`),
          h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { class: 'btn', onclick: () => box.close() }, 'Cancelar'),
            h('button', { class: 'btn danger', onclick: guard(async () => { await action('media.categoryRemove', { id: c.id }); cat = null; box.close(); pintar(); }) }, 'Eliminar')));
      } },
    ]);
  }

  // ---- Lo de cada tarjeta: nombre, mover y quitar ----
  function quitar(e) {
    const box = dialog(`Quitar ${QUE[e.tipo]}`,
      h('p', {}, `«${e.nombre}» se quitará de Medios. Si está en el orden del culto, ese elemento dejará de poder proyectarse.`),
      e.x.source === 'folder' && h('p', {}, 'Viene de la carpeta Contenido/Medios: el archivo de la carpeta no se toca.'),
      h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { class: 'btn danger', onclick: guard(async () => {
          await action(e.tipo === 'slides' ? 'slides.remove' : 'media.remove', { id: e.id });
          if (elegido === e.id) elegido = null;
          box.close();
          say(`Se quitó ${e.nombre}`);
          pintar();
        }) }, 'Quitar')));
  }
  function menuTarjeta(boton, e) {
    const dentro = catDe(e.id);
    menu(boton, [
      { label: 'Cambiar el nombre', icon: 'pencil-simple', onclick: () => askText('Cambiar el nombre', e.nombre, (name) => action(e.tipo === 'slides' ? 'slides.rename' : 'media.rename', { id: e.id, name })) },
      ...categorias().filter((c) => c !== dentro).map((c) => ({ label: `Mover a «${c.name}»`, icon: 'folder-simple', onclick: guard(() => action('media.categoryMove', { item: e.id, to: c.id })) })),
      dentro && { label: 'Mover a Principal', icon: 'folder-simple', onclick: guard(() => action('media.categoryMove', { item: e.id, to: null })) },
      { label: 'Quitar de Medios', icon: 'trash', onclick: () => quitar(e) },
    ].filter(Boolean));
  }

  // ---- Dibujo ----
  const imagenDe = (e) => (e.tipo === 'image' ? e.x.thumb || e.x.url : e.tipo === 'slides' ? (e.x.pages ? thumbUrl(e.x, 1) : null) : e.x.poster || null);
  function meta(e) {
    const x = e.x;
    if (e.tipo === 'slides') {
      if (x.status === 'converting') return 'Presentación · convirtiéndose…';
      if (x.status !== 'ready') return `Presentación · ${x.error || 'no se pudo convertir'}`;
      return `Presentación · ${plural(x.pages, 'diapositiva', 'diapositivas')}`;
    }
    if (e.tipo === 'image') return [NOMBRE.image, x.width && `${x.width} × ${x.height}`].filter(Boolean).join(' · ');
    const estado = { converting: 'convirtiéndose…', downloading: 'bajando…', 'needs-ffmpeg': 'falta ffmpeg para convertirlo', error: x.error || 'no se pudo preparar' }[x.status];
    return [NOMBRE[e.tipo], x.duration && formatTime(x.duration), estado].filter(Boolean).join(' · ');
  }
  function tarjeta(e, vivo) {
    const src = imagenDe(e);
    const on = e.id === vivo;
    return h('div', { class: 'mcard-w' },
      h('button', { type: 'button', class: 'mcard', dataset: { id: e.id }, 'aria-pressed': String(e.id === elegido), 'aria-label': `${e.nombre}, ${meta(e)}${on ? ', al aire' : ''}`,
        onclick: () => elegir(e.id), ondblclick: () => { elegir(e.id); proyectar(); } },
        h('span', { class: 'proj' }, src ? h('img', { src, alt: '', loading: 'lazy' }) : h('span', { class: 'mph' }, ic(e.tipo === 'audio' ? 'waveform' : 'video')),
          h('span', { class: 'mk' }, kindIco(e.tipo === 'youtube' ? 'video' : e.tipo, 'sm')),
          (e.tipo === 'video' || e.tipo === 'youtube' || e.tipo === 'audio') && e.x.duration ? h('span', { class: 'badge' }, ic('play', 'sm'), formatTime(e.x.duration)) : null,
          on ? h('span', { class: 'onair' }, marcaAire()) : null),
        h('span', { class: 'tt' }, h('b', { class: 'ell' }, e.nombre), h('span', { class: 'ell' }, meta(e)))),
      can('media.edit') && h('button', { type: 'button', class: 'rb sm mas', dataset: { act: 'mas', id: e.id }, 'aria-label': `Opciones de ${e.nombre}`, 'aria-haspopup': 'menu', onclick: (ev) => menuTarjeta(ev.currentTarget, e) }, ic('dots-three')));
  }
  // La franja de lo elegido: lo que cambia según el tipo.
  function franja(e) {
    if (!e) return null;
    if (e.tipo === 'slides' && e.x.status === 'ready') {
      return h('div', { class: 'mband' }, h('div', { class: 'grp' }, `Diapositivas de ${e.nombre}`, h('span', { class: 'n' }, 'toca una para proyectar desde ahí')),
        h('div', { class: 'lthumbs row-strip', dataset: { roving: 'x', sk: `deck-${e.id}` }, role: 'group', 'aria-label': `Diapositivas de ${e.nombre}` },
          ...Array.from({ length: e.x.pages }, (_, i) => h('button', { type: 'button', class: 'lthumb', dataset: { i: String(i) }, title: `Proyectar desde la diapositiva ${i + 1}`, onclick: () => proyectar(i) },
            h('img', { src: thumbUrl(e.x, i + 1), alt: '', loading: 'lazy', onerror: (ev) => { ev.target.onerror = null; ev.target.src = pageUrl(e.x, i + 1); } }), h('span', { class: 'cap' }, String(i + 1))))));
    }
    if (e.tipo === 'image') {
      const fit = e.x.fit || 'cover';
      return h('div', { class: 'mband row' }, h('span', { class: 'lb' }, 'Encuadre'),
        h('div', { class: 'seg', role: 'group', 'aria-label': 'Encuadre de la imagen', dataset: { roving: 'x' } },
          ...ENCUADRES.map(([id, nombre, title]) => h('button', { type: 'button', dataset: { encuadre: id }, 'aria-pressed': String(fit === id), title, disabled: !can('media.edit'), onclick: guard(() => action('media.fit', { id: e.id, fit: id })) }, nombre))),
        h('span', { class: 'ps grow' }, ENCUADRES.find(([id]) => id === fit)?.[2] || ''));
    }
    if (!usable(e)) return h('div', { class: 'mband row' }, ic('clock-counter-clockwise'), h('span', { class: 'ps' }, `${meta(e)}. Se podrá proyectar cuando esté listo.`));
    return null;
  }

  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  function pintar() {
    if (esperado && entrada(esperado)) esperado = null;
    if (elegido && !entrada() && !esperado) elegido = null;
    const todas = entradas();
    const xs = visibles();
    const e = entrada();
    const vivo = alAireId();
    const cats = categorias();
    const hay = todas.length > 0;
    let cuerpo;
    if (!hay) {
      cuerpo = h('div', { class: 'lempty fill' }, ic('images'), h('b', {}, 'Medios está vacío'),
        h('span', {}, 'Sube imágenes, videos, audios o presentaciones (PDF, PowerPoint o Keynote). Lo de la carpeta Contenido/Medios aparece aquí solo.'),
        can('media.edit') && h('button', { type: 'button', class: 'btn btn-line', onclick: () => campo.click() }, ic('upload-simple'), 'Subir'));
    } else if (!xs.length) {
      const nombre = { imagenes: 'imágenes', videos: 'videos', audios: 'audios', presentaciones: 'presentaciones' }[filtro] || 'medios';
      cuerpo = h('div', { class: 'lempty' }, h('b', {}, `No hay ${nombre} ${cat ? 'en esta categoría' : 'todavía'}`), h('span', {}, cat ? 'Mueve algo aquí con el botón ⋯ de su tarjeta.' : 'Súbelos con «Subir».'));
    } else cuerpo = h('div', { class: 'mgrid', dataset: { roving: 'grid' }, role: 'group', 'aria-label': 'Elementos de Medios' }, ...xs.map((x) => tarjeta(x, vivo)));
    const cuenta = [plural(todas.length, 'elemento', 'elementos'), cats.length && plural(cats.length, 'categoría', 'categorías')].filter(Boolean).join(' · ');
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Medios'), h('p', { class: 'ps' }, cuenta)),
        can('media.edit') && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'subir' }, title: 'Subir imágenes, videos, audios o presentaciones (PDF, PowerPoint o Keynote)', onclick: () => campo.click() }, ic('upload-simple'), 'Subir')),
      hay && h('div', { class: 'bib-tools' },
        h('div', { class: 'fchips', role: 'group', 'aria-label': 'Mostrar', dataset: { roving: 'x' } },
          ...FILTROS.map(([id, nombre]) => h('button', { type: 'button', class: 'fchip', dataset: { filtro: id }, 'aria-pressed': String(filtro === id), onclick: () => { filtro = id; pintar(); } }, nombre))),
        h('div', { class: 'cats', role: 'group', 'aria-label': 'Categorías' },
          h('div', { class: 'fchips', dataset: { roving: 'x' } },
            h('button', { type: 'button', class: 'fchip sm', dataset: { categoria: '' }, 'aria-pressed': String(cat === null), onclick: () => { cat = null; pintar(); } }, 'Todas'),
            cats.length > 0 && h('button', { type: 'button', class: 'fchip sm', dataset: { categoria: 'principal' }, 'aria-pressed': String(cat === 'principal'), onclick: () => { cat = 'principal'; pintar(); } }, 'Principal'),
            ...cats.map((c) => h('button', { type: 'button', class: 'fchip sm', dataset: { categoria: c.id }, 'aria-pressed': String(cat === c.id), onclick: () => { cat = c.id; pintar(); } }, c.name, h('span', { class: 'n' }, String(c.items.length))))),
          cat && cat !== 'principal' && can('media.edit') && h('button', { type: 'button', class: 'rb sm ghost', dataset: { act: 'catmas' }, 'aria-label': 'Opciones de la categoría', 'aria-haspopup': 'menu', onclick: (ev) => menuCat(ev.currentTarget) }, ic('dots-three')),
          can('media.edit') && h('button', { type: 'button', class: 'btn sm btn-soft', dataset: { act: 'nuevacat' }, onclick: nuevaCat }, ic('plus', 'sm'), 'Categoría'))),
      h('div', { class: 'pbody fade', style: hay ? '' : 'display:flex;flex-direction:column', dataset: { sk: `med-${filtro}-${cat}` } }, cuerpo),
      franja(e),
      pie(e ? { titulo: e.nombre, sub: meta(e), pedido: usable(e) ? pedido(e) : null, proyectar: usable(e) ? () => proyectar() : null }
        : { titulo: hay ? 'Elige un elemento' : 'Nada elegido', sub: hay ? 'Un toque lo elige; doble toque lo proyecta' : '' }),
      campo);
    cortados(el);
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }

  subscribe('media', pintar);
  subscribe('slides', pintar);
  subscribe('projection', pintar);

  return {
    el,
    mostrar: pintar,
    tecla(ev) {
      if (ev.key !== 'Enter' || !ev.target.matches?.('.mcard')) return false;
      ev.preventDefault();
      elegir(ev.target.dataset.id);
      proyectar();
      return true;
    },
    ir(id) { filtro = 'todo'; cat = null; elegir(id); requestAnimationFrame(() => el.querySelector(`.mcard[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'center' })); },
  };
}
