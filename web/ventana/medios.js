// Módulo Medios de la ventana principal: las imágenes, los videos (con los de YouTube), los audios y las presentaciones de
// la iglesia (state.media y state.slides), en secciones por tipo y dentro de las categorías de la iglesia (media.categories).
// Subir y bajar de YouTube usan las ventanas de siempre (openUpload, openClipUpload, openDeckUpload, openYoutubeMany); cambiar
// el nombre, el orden, la categoría y quitar, sus órdenes (media.* y slides.*). Lo elegido se ve abajo, en una franja
// (medios-elegido.js), y se proyecta o se añade al orden desde el pie.
import { action, state, subscribe } from '/core/api.js';
import { dialog, guard, h, menu, toast } from '/core/dom.js';
import { isImageFile } from '/core/images.js';
import { joinNames, missingFor, toolsOf } from '/core/needs.js';
import { formatTime } from '/core/playback.js';
import { prefs } from '/core/prefs.js';
import { askText } from '/modules/media/dialogs.js';
import { attachDrag } from '/modules/media/drag.js';
import { acceptDrops } from '/modules/media/drop.js';
import { openUpload } from '/modules/media/upload.js';
import { CLIP_TYPES, extensionOf, openClipUpload } from '/modules/media/upload-clips.js';
import { openYoutubeMany } from '/modules/media/youtube-many.js';
import { thumbUrl } from '/modules/slides/deck.js';
import { acceptsDeck, DECK_ACCEPT, openDeckUpload } from '/modules/slides/upload.js';
import { barra, crearElegido } from './medios-elegido.js';
import { crearPie, cortados, ic, kindIco, marcaAire, repintar, say } from './piezas.js';

// Las secciones, en este orden fijo; cada ficha de tipo deja solo la suya.
const SECCIONES = [
  { id: 'imagenes', nombre: 'Imágenes', tipos: ['image'], kind: 'image', ninguno: 'imágenes' },
  { id: 'videos', nombre: 'Videos', tipos: ['video', 'youtube'], kind: 'video', ninguno: 'videos' },
  { id: 'audios', nombre: 'Audios', tipos: ['audio'], kind: 'audio', ninguno: 'audios' },
  { id: 'presentaciones', nombre: 'Presentaciones', tipos: ['slides'], kind: 'slides', ninguno: 'presentaciones' },
];
const FILTROS = [['todo', 'Todo'], ...SECCIONES.map((s) => [s.id, s.nombre])];
// Lo que cada sección necesita de otros programas (los needs de modules/media/workspace.js, dichos más corto: van en una línea).
const NEEDS = { needs: [
  { tools: ['ffmpeg'], parts: ['videos', 'audios'], feature: 'convertir los videos y audios que el navegador no reproduce' },
  { tools: ['yt-dlp', 'ffmpeg', 'node'], parts: ['videos'], feature: 'bajar videos de YouTube' },
  { tools: ['deckcraft'], parts: ['presentaciones'], feature: 'abrir PowerPoint o Keynote sin PowerPoint (los PDF sí)' },
] };
const NOMBRE = { image: 'Imagen', video: 'Video', youtube: 'Video de YouTube', audio: 'Audio', slides: 'Presentación' };
const QUE = { image: 'la imagen', video: 'el video', youtube: 'el video', audio: 'el audio', slides: 'la presentación' };
const ACEPTA = ['image/jpeg', 'image/png', 'image/webp', 'image/gif', 'video/*', 'audio/*', ...CLIP_TYPES.video, ...CLIP_TYPES.audio, DECK_ACCEPT].join(',');
const CLAVE_CAT = 'ventana.medios.categoria';
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;

export function createMedios({ abrir, can }) {
  const el = h('div', { class: 'modroot' });
  let filtro = 'todo';
  let cat = prefs.get(CLAVE_CAT) || null; // el id de la categoría elegida, o null: Principal (lo que no está en ninguna)
  let vista = prefs.get('ventana.medios.vista') === 'lista' ? 'lista' : 'cuadricula';
  let elegido = null; // id
  let esperado = null; // lo recién subido, hasta que llega con el estado
  let foco = null;
  let armado = false;

  // Todo en una lista, con su tipo: { tipo, id, nombre, x }; cada tipo del más antiguo al más reciente.
  function entradas() {
    const m = state.media || {};
    return [
      ...(m.images || []).map((x) => ({ tipo: 'image', id: x.id, nombre: x.name, x })),
      ...(m.videos || []).map((x) => ({ tipo: x.kind === 'youtube' ? 'youtube' : 'video', id: x.id, nombre: x.name, x })),
      ...(m.youtube || []).map((x) => ({ tipo: 'youtube', id: x.id, nombre: x.name, x })),
      ...(m.audios || []).map((x) => ({ tipo: 'audio', id: x.id, nombre: x.name, x })),
      ...(state.slides?.decks || []).map((x) => ({ tipo: 'slides', id: x.id, nombre: x.name, x })),
    ].sort((a, b) => (a.x.added || 0) - (b.x.added || 0));
  }
  const categorias = () => state.media?.categories || [];
  const catDe = (id) => categorias().find((c) => c.items.includes(id)) || null;
  // Lo de la categoría elegida, en el orden de sus items; en Principal, lo que no está en ninguna, en el de mainOrder y con
  // lo que no está en él antes (como filter de modules/media/categories.js).
  function deCat(xs) {
    const c = categorias().find((x) => x.id === cat);
    if (c) return xs.filter((e) => c.items.includes(e.id)).sort((a, b) => c.items.indexOf(a.id) - c.items.indexOf(b.id));
    const tomados = new Set(categorias().flatMap((x) => x.items));
    const orden = state.media?.mainOrder || [];
    return xs.filter((e) => !tomados.has(e.id)).map((e, i) => [e, orden.indexOf(e.id), i]).sort(([, a, i], [, b, j]) => (a - b) || (i - j)).map(([e]) => e);
  }
  const seccionDe = (tipo) => SECCIONES.find((s) => s.tipos.includes(tipo));
  const idsDeSeccion = (e) => deCat(entradas()).filter((x) => seccionDe(x.tipo) === seccionDe(e.tipo)).map((x) => x.id);
  const entrada = (id = elegido) => entradas().find((e) => e.id === id) || null;
  const usable = (e) => (e.tipo === 'slides' ? e.x.status === 'ready' : e.tipo === 'image' ? true : e.x.status === 'ready' || e.x.usable === true);
  const pedido = (e, paso) => (e.tipo === 'image' ? { kind: 'image', data: { id: e.id, fit: e.x.fit } }
    : e.tipo === 'slides' ? { kind: 'slides', data: { id: e.id }, ...(paso != null && { step: paso }) }
      : { kind: e.x.kind || e.tipo, data: { id: e.id } });
  const alAireId = () => state.projection?.item?.source?.data?.id || null;

  // Lo que pasa con un elemento que se baja o se convierte (el trabajo de media, o de slides en las presentaciones): { texto, p, mal }.
  function estado(e) {
    const x = e.x;
    const j = (state.jobs?.list || []).filter((t) => t.owner === (e.tipo === 'slides' ? 'slides' : 'media') && t.ref === e.id).at(-1);
    const p = j?.progress == null ? null : Math.round(j.progress * 100);
    const con = (t) => ({ texto: p == null ? `${t}…` : `${t}… ${p} %`, p });
    if (x.status === 'downloading') return con('Bajando');
    if (x.status === 'converting') return con('Convirtiendo');
    if (e.tipo === 'slides' && x.status === 'ready' && j?.state === 'running') return con(j.title || 'Trabajando');
    if (x.status === 'needs-ffmpeg') return { texto: 'Falta ffmpeg para convertirlo', mal: true };
    if (x.status && x.status !== 'ready' && x.status !== 'church') return { texto: x.error || (e.tipo === 'slides' ? 'No se pudo convertir' : 'No se pudo preparar'), mal: true };
    return null;
  }
  // Lo que es: tipo, duración o diapositivas.
  function meta(e) {
    const x = e.x;
    if (e.tipo === 'slides') return ['Presentación', x.status === 'ready' && plural(x.pages, 'diapositiva', 'diapositivas')].filter(Boolean).join(' · ');
    if (e.tipo === 'image') return [NOMBRE.image, x.width && `${x.width} × ${x.height}`].filter(Boolean).join(' · ');
    return [NOMBRE[e.tipo], x.duration && formatTime(x.duration)].filter(Boolean).join(' · ');
  }
  const metaYEstado = (e) => [meta(e), estado(e)?.texto].filter(Boolean).join(' · ');

  const elegidoUI = crearElegido({ can, usable, estado, pintar: () => pintar(), proyectar: (paso) => proyectar(paso) });
  const proyectar = guard(async (paso) => {
    const e = entrada();
    if (!e || !usable(e)) return;
    elegidoUI.pausar();
    await action('projection.show', pedido(e, e.tipo === 'slides' ? paso ?? 0 : undefined));
  });

  function elegir(id) {
    elegido = id;
    const e = entrada();
    if (e) say(`Elegido: ${e.nombre}`);
    pintar();
  }
  function elegirCat(id) {
    cat = id;
    prefs.set(CLAVE_CAT, id);
    pintar();
  }

  // ---- Subir ----
  const campo = h('input', { id: 'm-subir', type: 'file', accept: ACEPTA, multiple: true, hidden: true, onchange: () => { const fs = [...campo.files]; campo.value = ''; subir(fs); } });
  // Lo recién subido o descargado queda elegido y entra en la categoría elegida (como adopt de categories.js).
  const listo = (ids) => {
    ids = [].concat(ids).filter(Boolean);
    if (cat) for (const id of ids) action('media.categoryMove', { item: id, to: cat }).catch(() => {});
    if (ids.length) { esperado = ids[0]; elegido = ids[0]; pintar(); }
  };
  function subir(archivos) {
    if (!archivos.length || !can('media.edit')) return;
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
            h('button', { class: 'btn danger', onclick: guard(async () => { await action('media.categoryRemove', { id: c.id }); elegirCat(null); box.close(); }) }, 'Eliminar')));
      } },
    ]);
  }

  // ---- Arrastrar (drag.js y drop.js, los de siempre) ----
  const llevar = guard(async (e, a) => {
    if ((catDe(e.id)?.id || null) === (a?.id || null)) return;
    await action('media.categoryMove', { item: e.id, to: a?.id || null });
    toast(a ? `«${e.nombre}» está ahora en «${a.name}».` : `«${e.nombre}» volvió a Principal.`);
  });
  const ordenar = guard((ids) => action('media.order', { category: cat, items: ids }));
  const arrastre = {
    // Soltado sobre una ficha de categoría ('' es Principal): una tarjeta cambia de categoría; una ficha, de lugar.
    drop(item, clave) {
      const hacia = clave ? categorias().find((c) => c.id === clave) : null;
      if (clave && !hacia) return;
      if (categorias().some((c) => c.id === item.id)) {
        if (clave === item.id) return;
        const ids = categorias().map((c) => c.id).filter((id) => id !== item.id);
        ids.splice(clave ? Math.max(0, ids.indexOf(clave)) : 0, 0, item.id);
        guard(() => action('media.categoryOrder', { ids }))();
      } else llevar(entrada(item.id) || { id: item.id, nombre: item.name }, hacia);
    },
    place: (item, ids) => ordenar(ids),
  };
  // Sin arrastrar: antes o después, dentro de su sección.
  const mover = guard(async (e, d) => {
    const ids = idsDeSeccion(e);
    const i = ids.indexOf(e.id);
    ids.splice(i, 1);
    ids.splice(i + d, 0, e.id);
    await action('media.order', { category: cat, items: ids });
    say(`${e.nombre}, ${d < 0 ? 'antes' : 'después'}`);
  });

  // ---- Lo de cada tarjeta: nombre, orden, categoría y quitar ----
  function quitar(e) {
    const box = dialog(`Quitar ${QUE[e.tipo]}`,
      h('p', {}, `«${e.nombre}» se quitará de Medios. Si está en el orden del culto, ese elemento dejará de poder proyectarse.`),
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
    const ids = idsDeSeccion(e);
    const i = ids.indexOf(e.id);
    menu(boton, [
      { label: 'Cambiar el nombre', icon: 'pencil-simple', onclick: () => askText('Cambiar el nombre', e.nombre, (name) => action(e.tipo === 'slides' ? 'slides.rename' : 'media.rename', { id: e.id, name })) },
      { label: 'Mover antes', icon: 'caret-up', disabled: i < 1, onclick: () => mover(e, -1) },
      { label: 'Mover después', icon: 'caret-down', disabled: i < 0 || i >= ids.length - 1, onclick: () => mover(e, 1) },
      ...categorias().filter((c) => c !== dentro).map((c) => ({ label: `Mover a «${c.name}»`, icon: 'folder-simple', onclick: () => llevar(e, c) })),
      dentro && { label: 'Mover a Principal', icon: 'folder-simple', onclick: () => llevar(e, null) },
      '-',
      e.x.source === 'folder'
        ? { label: 'Viene de la carpeta Contenido', icon: 'folder-simple', disabled: true }
        : { label: 'Quitar de Medios', icon: 'trash', onclick: () => quitar(e) },
    ]);
  }

  // ---- Dibujo ----
  const imagenDe = (e) => (e.tipo === 'image' ? e.x.thumb || e.x.url : e.tipo === 'slides' ? (e.x.pages ? thumbUrl(e.x, 1) : null) : e.x.poster || null);
  function tarjeta(e, vivo) {
    const src = imagenDe(e);
    const on = e.id === vivo;
    const s = estado(e);
    const largo = e.tipo === 'video' || e.tipo === 'youtube' || e.tipo === 'audio';
    return h('div', { class: 'mcard-w', dataset: can('media.edit') ? { drag: e.id, name: e.nombre } : {} },
      h('button', { type: 'button', class: 'mcard', dataset: { id: e.id }, 'aria-pressed': String(e.id === elegido), 'aria-label': `${e.nombre}, ${metaYEstado(e)}${e.x.subtitles ? ', con subtítulos' : ''}${on ? ', al aire' : ''}`,
        onclick: () => elegir(e.id), ondblclick: () => { elegir(e.id); proyectar(); } },
        h('span', { class: 'proj' }, src ? h('img', { src, alt: '', loading: 'lazy' }) : h('span', { class: 'mph' }, ic(e.tipo === 'audio' ? 'waveform' : e.tipo === 'youtube' ? 'youtube-logo' : 'video')),
          h('span', { class: 'mk' }, kindIco(e.tipo === 'youtube' ? 'video' : e.tipo, 'sm')),
          (largo && e.x.duration) || e.x.subtitles ? h('span', { class: 'bdg' },
            largo && e.x.duration ? h('span', { class: 'badge dur' }, ic('play', 'sm'), formatTime(e.x.duration)) : null,
            e.x.subtitles ? h('span', { class: 'badge', title: 'Tiene subtítulos' }, ic('closed-captioning', 'sm'), 'CC') : null) : null,
          on ? h('span', { class: 'onair' }, marcaAire()) : null),
        h('span', { class: 'tt' }, h('b', { class: 'ell' }, e.nombre), h('span', { class: 'ell' }, meta(e))),
        s && barra(s)),
      // x: fuera de las flechas (se llega con la tecla de menú o Mayús+F10); media-more: drag.js no lo arrastra.
      can('media.edit') && h('button', { type: 'button', class: 'rb sm mas media-more x', tabIndex: -1, dataset: { act: 'mas', id: e.id }, 'aria-label': `Opciones de ${e.nombre}`, 'aria-haspopup': 'menu', onclick: (ev) => menuTarjeta(ev.currentTarget, e) }, ic('dots-three')));
  }
  // Una línea bajo la cabecera de la sección con lo que no funcionará por un programa que falta, y un solo «Instalar».
  function aviso(s) {
    const falta = missingFor(NEEDS, state.tools?.list || [], s.id);
    if (!falta.length) return null;
    const programas = toolsOf(falta);
    const instalables = programas.filter((t) => t.installable);
    const ocupado = instalables.some((t) => t.installing);
    return h('p', { class: 'maviso' }, ic('warning', 'sm'),
      h('span', { class: 'ell' }, `Falta ${joinNames(programas.map((t) => t.name))}: no se podrá ${joinNames(falta.map((m) => m.feature))}.`),
      can('system.admin') && instalables.length > 0 && h('button', { type: 'button', class: 'btn sm btn-soft', disabled: ocupado, dataset: { act: 'instalar', seccion: s.id },
        onclick: guard(async () => { for (const t of instalables) await action('tools.install', { id: t.id }); }) },
      ic('download-simple', 'sm'), ocupado ? 'Instalando…' : 'Instalar'));
  }
  const seccion = (s, xs, vivo) => h('section', { class: 'msec', 'aria-label': s.nombre },
    h('div', { class: 'msec-h' }, kindIco(s.kind, 'sm'), h('h3', {}, s.nombre), h('span', { class: 'n' }, String(xs.length))),
    aviso(s),
    h('div', { class: 'mgrid', dataset: { roving: vista === 'lista' ? 'y' : 'grid' }, role: 'group', 'aria-label': s.nombre }, ...xs.map((x) => tarjeta(x, vivo))));

  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  function pintar() {
    if (esperado && entrada(esperado)) esperado = null;
    if (elegido && !entrada() && !esperado) elegido = null;
    // Una categoría que ya no está (la borraron aquí o en otro equipo): vuelve a Principal.
    if (cat && state.media && !categorias().some((c) => c.id === cat)) { cat = null; prefs.set(CLAVE_CAT, null); }
    if (!armado && can('media.edit')) {
      armado = true;
      acceptDrops(el, subir);
      attachDrag(el, arrastre);
    }
    const editar = can('media.edit');
    const todas = entradas();
    const delCat = deCat(todas);
    const xs = filtro === 'todo' ? delCat : delCat.filter((e) => seccionDe(e.tipo).id === filtro);
    const e = entrada();
    const vivo = alAireId();
    const cats = categorias();
    const hay = todas.length > 0;
    const c = cats.find((x) => x.id === cat);
    let cuerpo;
    if (!hay) {
      cuerpo = h('div', { class: 'lempty fill' }, ic('images'), h('b', {}, 'Medios está vacío'),
        h('span', {}, 'Sube imágenes, videos, audios o presentaciones (PDF, PowerPoint o Keynote), o baja videos de YouTube. Lo de la carpeta Contenido/Medios aparece aquí solo.'),
        editar && h('button', { type: 'button', class: 'btn btn-line', onclick: () => campo.click() }, ic('upload-simple'), 'Subir'));
    } else if (!xs.length && !delCat.length) {
      cuerpo = c
        ? h('div', { class: 'lempty' }, ic('folder-simple'), h('b', {}, `«${c.name}» aún no tiene nada`),
          h('span', {}, editar ? 'Desde Principal, arrastra una tarjeta hasta su ficha, o elige «Mover a…» en el menú ⋯ de su tarjeta.' : 'Desde el equipo principal se le pueden poner elementos.'),
          h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'principal' }, onclick: () => elegirCat(null) }, 'Ir a Principal'))
        : h('div', { class: 'lempty' }, h('b', {}, 'Todo está en sus categorías'), h('span', {}, 'Lo que subas o descargues aparecerá aquí.'));
    } else if (!xs.length) {
      const s = SECCIONES.find((x) => x.id === filtro);
      cuerpo = h('div', { class: 'lempty' }, h('b', {}, `No hay ${s.ninguno} ${c ? 'en esta categoría' : 'en Principal'}`), h('span', {}, 'Elige «Todo» u otra categoría para ver lo demás.'));
    } else cuerpo = h('div', { class: 'msecs', dataset: { vista } }, ...SECCIONES.map((s) => [s, xs.filter((x) => s.tipos.includes(x.tipo))]).filter(([, v]) => v.length).map(([s, v]) => seccion(s, v, vivo)));
    const cuenta = [plural(todas.length, 'elemento', 'elementos'), cats.length && plural(cats.length, 'categoría', 'categorías')].filter(Boolean).join(' · ');
    const ids = new Set(todas.map((x) => x.id));
    const tomados = new Set(cats.flatMap((x) => x.items));
    const ficha = (id, nombre, n) => h('button', { type: 'button', class: 'fchip sm', dataset: { category: id, ...(editar && id && { drag: id, name: nombre }) }, 'aria-pressed': String((cat || '') === id), onclick: () => elegirCat(id || null) },
      h('span', { class: 'ell' }, nombre), h('span', { class: 'n' }, String(n)));
    const cambiaVista = vista === 'lista' ? 'Ver en cuadrícula' : 'Ver en lista';
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Medios'), h('p', { class: 'ps' }, cuenta)),
        editar && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'youtube' }, title: 'Bajar uno o varios videos de YouTube', onclick: () => openYoutubeMany({ onDone: listo }) }, ic('youtube-logo'), 'YouTube'),
        editar && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'subir' }, title: 'Subir imágenes, videos, audios o presentaciones (PDF, PowerPoint o Keynote)', onclick: () => campo.click() }, ic('upload-simple'), 'Subir')),
      hay && h('div', { class: 'bib-tools' },
        h('div', { class: 'frow' },
          h('div', { class: 'fchips', role: 'group', 'aria-label': 'Mostrar', dataset: { roving: 'x' } },
            ...FILTROS.map(([id, nombre]) => h('button', { type: 'button', class: 'fchip', dataset: { filtro: id }, 'aria-pressed': String(filtro === id), onclick: () => { filtro = id; pintar(); } }, nombre))),
          h('button', { type: 'button', class: 'rb sm line', dataset: { act: 'vista' }, 'aria-label': cambiaVista, title: cambiaVista, onclick: () => { vista = vista === 'lista' ? 'cuadricula' : 'lista'; prefs.set('ventana.medios.vista', vista); pintar(); } }, ic(vista === 'lista' ? 'squares-four' : 'rows'))),
        h('div', { class: 'cats' },
          h('div', { class: 'fchips', role: 'group', 'aria-label': 'Categorías', dataset: { roving: 'x' } },
            ficha('', 'Principal', todas.filter((x) => !tomados.has(x.id)).length),
            ...cats.map((x) => ficha(x.id, x.name, x.items.filter((id) => ids.has(id)).length))),
          c && editar && h('button', { type: 'button', class: 'rb sm ghost', dataset: { act: 'catmas' }, 'aria-label': 'Opciones de la categoría', 'aria-haspopup': 'menu', onclick: (ev) => menuCat(ev.currentTarget) }, ic('dots-three')),
          editar && h('button', { type: 'button', class: 'btn sm btn-soft', dataset: { act: 'nuevacat' }, onclick: nuevaCat }, ic('plus', 'sm'), 'Categoría'))),
      h('div', { class: 'pbody fade', style: hay ? '' : 'display:flex;flex-direction:column', dataset: { sk: `med-${filtro}-${cat}` } }, cuerpo),
      e && elegidoUI.franja(e),
      pie(e ? { titulo: e.nombre, sub: metaYEstado(e), pedido: usable(e) ? pedido(e) : null, proyectar: usable(e) ? () => proyectar() : null }
        : { titulo: hay ? 'Elige un elemento' : 'Nada elegido', sub: hay ? 'Un toque lo elige; doble toque lo proyecta' : '' }),
      campo);
    cortados(el);
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }

  subscribe('media', pintar);
  subscribe('slides', pintar);
  subscribe('projection', pintar);
  subscribe('tools', pintar);
  // Mientras algo baja o se convierte, la barra avanza; una vez más al terminar.
  let trabajando = false;
  subscribe('jobs', () => {
    const ahora = entradas().some((x) => { const s = estado(x); return s && !s.mal; });
    if (ahora || trabajando) pintar();
    trabajando = ahora;
  });

  return {
    el,
    mostrar: pintar,
    tecla(ev) {
      const carta = ev.target.matches?.('.mcard');
      // La tecla de menú (o Mayús+F10) abre el ⋯ de la tarjeta con foco: sin él no se llega a «Mover antes», «Mover a…» ni «Quitar».
      if (carta && (ev.key === 'ContextMenu' || (ev.key === 'F10' && ev.shiftKey))) {
        ev.preventDefault();
        ev.target.parentElement.querySelector('.mas')?.click();
        return true;
      }
      if (ev.key !== 'Enter' || !carta) return false;
      ev.preventDefault();
      elegir(ev.target.dataset.id);
      proyectar();
      return true;
    },
    ir(id) {
      filtro = 'todo';
      cat = catDe(id)?.id || null;
      prefs.set(CLAVE_CAT, cat);
      elegir(id);
      requestAnimationFrame(() => el.querySelector(`.mcard[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'center' }));
    },
  };
}
