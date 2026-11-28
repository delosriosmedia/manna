import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { HttpError } from '../../core/router.js';
import { EXTENSIONS, IMAGE_TYPES, readImageInfo } from '../../core/images.js';
import { listScreens, secondScreen } from './display.js';
import { openKiosk, sendKeys } from './launcher.js';
import { liveToRestore } from './live.js';
import { createProjectorWindow } from './ventana.js';
import { registerTestCard } from './testcard.js';

const DEFAULT_STYLES = {
  fontSize: 48,
  fontFamily: 'sans',
  textColor: '#ffffff',
  refColor: '#ffd166',
  refPosition: 'bottom-center',
  backgroundType: 'gradient',
  bgColor: '#0f172a',
  bgGradient: 'radial-gradient(ellipse at center, #1e293b 0%, #0f172a 100%)',
  bgImage: '',
  overlayOpacity: 0.35,
  textShadow: 'strong',
  subtitleSize: 100, // % del tamaño de siempre
};

const STYLE_RULES = {
  fontSize: (v) => Number.isFinite(v) && v >= 20 && v <= 120,
  fontFamily: (v) => ['sans', 'serif', 'trebuchet', 'impact'].includes(v),
  textColor: (v) => /^#[0-9a-f]{6}$/i.test(v),
  refColor: (v) => /^#[0-9a-f]{6}$/i.test(v),
  refPosition: (v) => ['bottom-center', 'bottom-right', 'top-center'].includes(v),
  backgroundType: (v) => ['gradient', 'solid', 'image'].includes(v),
  bgColor: (v) => /^#[0-9a-f]{6}$/i.test(v),
  bgGradient: (v) => typeof v === 'string' && /^(radial|linear)-gradient\([#0-9a-z%,.\s()-]+\)$/i.test(v) && v.length < 200,
  overlayOpacity: (v) => Number.isFinite(v) && v >= 0 && v <= 1,
  textShadow: (v) => ['strong', 'soft', 'outline', 'none'].includes(v),
  subtitleSize: (v) => Number.isFinite(v) && v >= 60 && v <= 200,
};

const BACKGROUND_LIMIT = 20 * 1024 * 1024;
const BACKGROUNDS_FOLDER = 'fondos';
const MAX_BACKGROUNDS = 30;
const SCREEN_POLL_MS = 5000;

// Módulo Proyección: qué se muestra (contenido, modo, estilos), sus mandos en vivo y la ventana
// en la segunda pantalla.
export default function setup(app) {
  const { store, services } = app;
  const saved = app.storage('proyeccion', { styles: {}, displayOn: true, volume: 1, backgrounds: [] });
  const mediaDir = app.uploadsDir;

  // Imágenes de fondo subidas: se conservan entre sesiones para elegirlas junto a los colores.
  // Cada una es { id, file (dentro de data/media), added }.
  const backgroundUrl = (background) => `/media/${background.file}`;
  {
    // Hasta la 1.5 solo había un fondo propio y se borraba al cambiarlo: si hay uno puesto, entra en la galería.
    const legacy = saved.data.styles?.bgImage?.startsWith('/media/') ? saved.data.styles.bgImage.slice('/media/'.length) : null;
    if (legacy && !saved.data.backgrounds.some((b) => b.file === legacy)) {
      saved.data.backgrounds.push({ id: crypto.randomBytes(6).toString('hex'), file: legacy, added: Date.now() });
    }
    saved.data.backgrounds = saved.data.backgrounds.filter((b) => fs.existsSync(path.join(mediaDir, b.file)));
  }
  const backgroundList = () => saved.data.backgrounds.map((b) => ({ id: b.id, url: backgroundUrl(b) }));

  store.register('projection', {
    mode: 'clear', // 'live' = contenido visible, 'clear' = solo fondo, 'black' = negro
    item: null,    // { kind, uid, ...contenido, source: { kind, data, step, orderId } }
    styles: { ...DEFAULT_STYLES, ...saved.data.styles },
    backgrounds: backgroundList(), // imágenes de fondo guardadas: [{ id, url }]
    display: { supported: true, hasSecond: false, on: saved.data.displayOn, open: false },
    next: null,    // qué pondrá «Siguiente»: ver peekNext
    back: null,    // { uid, title, kind }: a qué se puede volver (`projection.back`) mientras siga al aire ese uid
    over: null,    // la capa del orador: ver `projection.over`
  });
  // Lo que cambia mientras algo está al aire va en un espacio aparte, para que mover un mando
  // (el zoom de una imagen, el avance de un video) no reenvíe todo el contenido proyectado.
  //   uid     a qué proyección pertenece `state` (coincide con projection.item.uid)
  //   state   estado de los mandos del tipo que está al aire, o null si no tiene
  //   volume  volumen general de Manna, de 0 a 1: vale para todo lo que suene
  const validVolume = (v) => Number.isFinite(v) && v >= 0 && v <= 1;
  store.register('live', { uid: 0, state: null, volume: validVolume(saved.data.volume) ? saved.data.volume : 1 });
  const get = () => store.get('projection');
  let uid = 0;

  // ---- Contenido ----
  // Cambia lo que está en pantalla y lo anota en disco (solo de dónde sale, no el texto)
  // para recuperarlo si el servidor se reinicia. Ver live.js.
  function setLive(patch) {
    store.set('projection', patch);
    touchLive();
  }

  function touchLive() {
    const { mode, item } = get();
    saved.data.live = item ? { mode, source: item.source, state: store.get('live').state, at: Date.now() } : null;
    saved.save();
  }

  // "at" marca la última vez que el servidor estuvo vivo con ese contenido.
  const liveTimer = setInterval(() => { if (get().item) touchLive(); }, 60_000);
  liveTimer.unref();
  app.onClose(() => {
    clearInterval(liveTimer);
    // Lo que suena se pausa antes de cerrar: los celulares y los televisores se paran en el mismo punto, en vez de seguir
    // solos durante el reinicio, y se guarda ahí (N1-5-3). Al volver queda en pausa, como siempre tras un reinicio.
    const { item } = get();
    const live = store.get('live');
    const def = item && app.kinds.get(item.kind);
    if (def?.control && live.uid === item.uid && live.state?.clock?.playing) {
      try { store.set('live', { state: def.control(live.state, { playing: false }, { content: item, now: Date.now() }) }); } catch { /* sigue cerrando */ }
    }
    if (item) touchLive();
  });

  // Proyecta un contenido. source: { kind, data, step, orderId }.
  //   step      null = el elemento entero; 0..n-1 = uno de sus pasos
  //   orderId   si viene del orden del culto, para que "siguiente" recorra el orden
  //   previous  { state, at }: mandos en vivo que tenía antes de un reinicio del servidor
  //   jump      es un salto (no el paso que tocaba): se puede deshacer con `projection.back`
  let back = null; // lo que había antes de un salto: { uid, source, mode, state, at }
  let over = null; // la capa del orador
  const BACK_MS = 10_000; // lo que se ofrece «Volver a…» (DESIGN.md, 12 ter, regla 3)
  const actor = (ctx) => (ctx?.session?.user ? { id: ctx.session.user.id, name: ctx.session.user.name } : null);
  // by: quién lo pone ({ id, name } de su usuario), para que solo esa persona o Control total deshagan el salto.
  function present({ kind, data, step = null, orderId = null, by = null }, mode = 'live', previous = null, jump = true) {
    const def = app.kinds.get(kind);
    if (def?.onlyLayer) throw new HttpError(400, 'Eso va en una capa, no se proyecta solo.');
    const content = def?.resolve(data, step);
    if (!content) throw new HttpError(404, 'Ese contenido ya no está disponible.');
    // Existe, pero aún no se puede mostrar (un video que se está convirtiendo): el tipo dice por qué.
    if (content.unavailable) throw new HttpError(409, content.unavailable);
    const before = get();
    const beforeLive = store.get('live');
    uid += 1;
    const item = { kind, ...content, uid, source: { kind, data, step, orderId } };
    back = jump && before.item ? { uid, source: before.item.source, mode: before.mode, state: beforeLive.uid === before.item.uid ? beforeLive.state : null, at: Date.now(), by } : null;
    over = null;
    // Primero los mandos y después el contenido: cuando una pantalla recibe lo nuevo,
    // su estado en vivo ya está ahí.
    store.set('live', { uid, state: def.live?.(content, previous) ?? null });
    setLive({ item, mode, over: null, next: nextOf(item), back: back && { uid, title: titleOf(before.item), kind: before.item.kind, orderId: before.item.source?.orderId ?? null, at: back.at, by: by?.name ?? null, byId: by?.id ?? null } });
    scheduleEnd();
    return item;
  }
  // El nombre de algo proyectado: el que le da su tipo (en un pasaje, la cita entera) o, si no, el suyo.
  const titleOf = (item) => {
    try { return app.kinds.get(item.kind)?.describe?.(item.source.data)?.title ?? item.title ?? ''; } catch { return item.title ?? ''; }
  };
  // Vuelve a resolver lo que está al aire sin tocar su reproducción ni sus mandos: para cuando el
  // contenido cambia por detrás (a un video le llega su copia para las demás pantallas).
  function refresh() {
    const { item } = get();
    const content = item && app.kinds.get(item.kind)?.resolve(item.source.data, item.source.step);
    if (!content || content.unavailable) return;
    const next = { kind: item.kind, ...content, uid: item.uid, source: item.source };
    if (JSON.stringify(next) !== JSON.stringify(item)) store.set('projection', { item: next });
  }
  // Se restaura cuando todos los módulos han registrado sus tipos de contenido y leído su carpeta: tras los demás
  // oyentes de «listening» (setImmediate). El himnario lee la suya ahí, y antes el himno al aire no volvía (S1-B).
  store.on('listening', () => setImmediate(() => {
    if (app.blocked) return;
    const restore = liveToRestore(saved.data.live);
    if (!restore) return;
    try { present(restore.source, restore.mode, restore.previous, false); } catch { /* ese contenido ya no existe */ }
  }));

  app.action('projection.show', { permission: 'projection.control' }, ({ kind, data, step }, ctx) =>
    present({ kind, data, step: Number.isInteger(step) ? step : null, by: actor(ctx) }));

  // Cambia el contenido de lo que está al aire por otro de lo mismo (el pasaje en otra versión, o en
  // dos) sin salir de donde estaba: conserva el paso y el sitio en el orden del culto (`orderId`), así
  // «Siguiente» sigue por el orden. El elemento del orden no se toca. Solo entre tipos que sepan decir
  // qué es cada uno de sus pasos (`stepIds`, hoy los de la Biblia); y, con un paso, solo si el contenido
  // nuevo tiene los mismos pasos: si no, el mismo número de paso sería otro versículo.
  app.action('projection.swap', { permission: 'projection.control' }, ({ kind, data } = {}) => {
    const { item, mode } = get();
    if (!item) throw new HttpError(409, 'No hay nada al aire.');
    if (typeof kind !== 'string' || !data || typeof data !== 'object' || Array.isArray(data)) throw new HttpError(400, 'Ese contenido no es válido.');
    const was = app.kinds.get(item.kind);
    const now = app.kinds.get(kind);
    if (!was?.stepIds || !now?.stepIds) throw new HttpError(400, 'Lo que está al aire no se puede cambiar así.');
    const { step, orderId } = item.source;
    if (step != null) {
      const wanted = now.resolve(data, null);
      if (!wanted) throw new HttpError(404, 'Ese contenido ya no está disponible.');
      const before = was.resolve(item.source.data, null);
      if (!before || was.stepIds(before).join() !== now.stepIds(wanted).join()) {
        throw new HttpError(409, 'Esa versión no tiene los mismos versículos que este pasaje del orden: proyéctalo desde la Biblia.');
      }
    }
    // Los mandos se conservan si el tipo es el mismo (la disposición de una comparación).
    const live = store.get('live');
    const previous = kind === item.kind && live.uid === item.uid ? { state: live.state, at: Date.now() } : null;
    return present({ kind, data, step, orderId }, mode, previous, false); // cambiar la versión no es un salto (N1-7-3)
  });

  // Anterior / siguiente. Si lo proyectado viene del orden del culto, recorre sus pasos y
  // luego pasa al elemento vecino; si no, lo decide el tipo de contenido.
  // Puntero: dónde señala alguien sobre lo que está al aire, en fracciones de la imagen (0 a 1), para
  // que caiga en el mismo sitio en pantallas de otras proporciones. Cambia muchas veces por segundo y
  // no importa tras un reinicio: no se guarda. Lleva el uid de lo proyectado: al cambiar, desaparece.
  store.register('pointer', { uid: 0, x: null, y: null });
  app.action('projection.pointer', { permission: 'projection.control' }, ({ x, y } = {}) => {
    const { item, mode } = get();
    const inside = (v) => typeof v === 'number' && v >= 0 && v <= 1;
    store.set('pointer', item && mode === 'live' && inside(x) && inside(y) ? { uid: item.uid, x, y } : { uid: 0, x: null, y: null });
  });

  // uid: lo que veía quien pulsó. Dos toques casi juntos, o dos operadores a la vez: el segundo se pulsó viendo lo de antes
  // y no pasa otra vez. Siguiente con la pantalla en «Negro» o «Solo fondo» vuelve al aire con lo que sigue.
  app.action('projection.step', { permission: 'projection.control' }, async ({ delta, uid: seen } = {}, ctx) => {
    const { item, mode } = get();
    if (!item) return null;
    if (seen != null && seen !== (over?.uid ?? item.uid)) return item;
    const d = delta < 0 ? -1 : 1;
    // Con el versículo del orador encima, pasan sus versículos, para todos; tras el último, queda lo de debajo.
    if (over) {
      const at = over.step + d;
      setOver(at >= 0 && at < over.steps ? at : null);
      if (mode !== 'live') setMode('live');
      return get().item;
    }
    const def = app.kinds.get(item.kind);
    // El tipo puede dar el paso por su cuenta (PowerPoint en vivo pasa también las animaciones).
    if (await def?.step?.(item, d)) {
      if (get().mode !== 'live') setMode('live');
      return get().item;
    }
    // Mientras se esperaba al tipo, otro pudo proyectar algo: eso manda (S1-C de la auditoría integral).
    if (get().item?.uid !== item.uid) return get().item;
    // Cortar algo que suena no es el paso que tocaba: se puede deshacer.
    const live = store.get('live');
    const sounding = live.uid === item.uid && Boolean(live.state) && Number.isFinite(def?.endsAt?.(live.state));
    const { kind, data, step, orderId } = item.source;
    // Lo que salió del orden mientras estaba al aire no sigue por su cuenta: la Biblia leía sola el versículo de después
    // (N1-2-2 y N1-4-2). «En vivo» dice que ya no está en el orden.
    if (orderId && !services.order?.has(orderId)) return null;
    if (orderId) {
      const next = services.order.neighbor(orderId, step, d);
      // Dentro del mismo elemento, los pasos siguen en lo que está al aire (`projection.swap` pudo
      // cambiar su versión); al pasar a otro elemento vale el contenido de ese elemento.
      return next ? present({ ...(next.orderId === orderId && def?.stepIds ? { ...next, kind, data } : next), by: actor(ctx) }, 'live', null, sounding) : null;
    }
    const next = def?.neighbor?.(data, step, d);
    return next ? present({ kind, ...next, by: actor(ctx) }, 'live', null, sounding) : null;
  });

  // Deshacer un salto: vuelve a lo de antes, al mismo punto, si nadie cambió lo que está al aire desde entonces.
  // Lo deshace quien saltó o Control total, que lleva el culto (decisión 80); otro celular no (N1-7-1). Y solo en sus 10 s,
  // con un margen: una pantalla que se abre tarde ya no lo ofrece, y aquí tampoco se acepta (N1-7-2).
  app.action('projection.back', { permission: 'projection.control' }, (_, ctx) => {
    const { item } = get();
    if (!back || item?.uid !== back.uid) throw new HttpError(409, 'Ya cambió lo que está al aire.');
    if (Date.now() - back.at > BACK_MS + 2000) throw new HttpError(409, 'Ya pasó el momento de volver.');
    if (back.by && ctx?.session && ctx.session.role !== 'control' && ctx.session.user?.id !== back.by.id) {
      throw new HttpError(409, `Esto lo puso ${back.by.name}: solo esa persona o Control total pueden volver atrás.`);
    }
    const { source, mode, state, at } = back;
    const shown = present(source, mode, state ? { state, at } : null, false);
    // Lo que sonaba vuelve a sonar: su `live` lo deja en pausa donde iba.
    const def = app.kinds.get(source.kind);
    const live = store.get('live');
    if (state?.clock?.playing && mode === 'live' && def?.control && live.state) {
      store.set('live', { state: def.control(live.state, { playing: true }, { content: shown, now: Date.now() }) });
      scheduleEnd();
    }
    return shown;
  });

  // La capa del orador (decisión 69): un pasaje encima de lo que está al aire, sin cambiarlo, aparte de las capas de
  // Control total (no depende de ese módulo). No se guarda; se quita sola si cambia lo que está al aire, obedece a «Negro» y
  // «Solo fondo» y «Siguiente» pasa sus versículos. Sin nada al aire no hay qué tapar: se proyecta.
  const BIBLE = 'verses';
  function setOver(step) {
    over = step == null ? null : { ...over, step, uid: ++uid, content: app.kinds.get(over.kind).resolve(over.data, step) };
    store.set('projection', { over, next: nextOf() });
  }
  // Lo que estaba al aire y ya no existe (se borró de su biblioteca) deja la pantalla en el fondo: si no, quien entra
  // después lo ve roto (N1-2-4 de la auditoría integral). Lo llaman los módulos al borrar algo.
  function prune() {
    const { item } = get();
    if (!item) return;
    let alive = false;
    try { alive = Boolean(app.kinds.get(item.kind)?.resolve(item.source.data, item.source.step)); } catch { /* ya no está */ }
    if (!alive) app.run('projection.clear');
  }
  // next(): vuelve a decir qué pondrá «Siguiente» (lo usa quien sabe algo que no cambia lo que está al aire: DeckCraft).
  services.projection = { present, refresh, prune, covering: () => Boolean(over), next: () => publishNext() };
  app.action('projection.over', { permission: 'projection.control' }, ({ data, step = 0 } = {}) => {
    const def = app.kinds.get(BIBLE);
    if (!def || !data || typeof data !== 'object' || Array.isArray(data)) throw new HttpError(400, 'Falta qué poner encima.');
    const info = def.describe(data);
    if (!info) throw new HttpError(404, 'Ese pasaje no está en esa versión.');
    if (!get().item) return present({ kind: BIBLE, data, step: 0 });
    over = { kind: BIBLE, data: info.data, steps: info.steps, title: info.title };
    setOver(Number.isInteger(step) && step >= 0 && step < info.steps ? step : 0);
    return get().item;
  });
  app.action('projection.overClear', { permission: 'projection.control' }, () => {
    if (over) setOver(null);
  });

  // Cambia el modo. Al dejar de verse el contenido ("Negro", "Solo fondo"), el tipo puede reaccionar
  // con su hide(): lo que suena se pausa, para que no siga sonando a oscuras.
  // Al volver al aire, lo que pausó sigue. ended: terminó solo, y ahí no hay nada que seguir.
  let resume = null; // uid de lo que se pausó al ocultarlo
  function setMode(mode, { ended = false } = {}) {
    const { item } = get();
    const next = mode === 'live' && !item ? 'clear' : mode;
    const def = item && app.kinds.get(item.kind);
    const live = store.get('live');
    const mine = def && live.uid === item.uid && live.state;
    if (next !== 'live' && def?.hide && mine) {
      const hidden = def.hide(live.state, { content: item, now: Date.now() });
      if (!ended && live.state.clock?.playing && !hidden.clock?.playing) resume = item.uid;
      store.set('live', { state: hidden });
    }
    if (next === 'live') {
      if (resume === item?.uid && def?.control && mine) store.set('live', { state: def.control(live.state, { playing: true }, { content: item, now: Date.now() }) });
      resume = null;
    }
    setLive({ mode: next });
    scheduleEnd();
  }

  // Lo que se reproduce y tiene final (un video, un audio): al llegar a él, la proyección pasa a
  // "Solo fondo" (las pantallas lo hacen con un desvanecido). Cuándo termina lo dice el tipo, con endsAt().
  let endTimer = null;
  function scheduleEnd() {
    clearTimeout(endTimer);
    endTimer = null;
    const { item, mode } = get();
    const def = item && app.kinds.get(item.kind);
    const live = store.get('live');
    if (mode !== 'live' || !def?.endsAt || live.uid !== item.uid || !live.state) return;
    const at = def.endsAt(live.state);
    if (!Number.isFinite(at)) return;
    const { uid: current } = item;
    endTimer = setTimeout(() => {
      endTimer = null;
      if (get().item?.uid !== current || get().mode !== 'live') return;
      const until = def.endsAt(store.get('live').state);
      // Pudo pausarse o saltar atrás mientras tanto: entonces aún no ha terminado.
      if (Number.isFinite(until) && until <= Date.now() + 50) setMode('clear', { ended: true });
      else scheduleEnd();
    }, Math.max(0, at - Date.now()) + 60);
    endTimer.unref();
  }
  app.onClose(() => clearTimeout(endTimer));

  app.action('projection.mode', { permission: 'projection.control' }, ({ mode }) => {
    if (!['live', 'clear', 'black'].includes(mode)) throw new HttpError(400, 'Modo no válido.');
    setMode(mode);
  });

  app.action('projection.clear', { permission: 'projection.control' }, () => {
    back = null;
    over = null;
    store.set('live', { uid: 0, state: null });
    setLive({ item: null, mode: 'clear', back: null, over: null, next: null });
    scheduleEnd();
  });

  // ---- Mandos en vivo ----
  // Una orden para lo que está al aire (zoom, pausa, avance…). Qué órdenes existen y cuáles
  // valen lo decide el tipo de contenido, en su control().
  app.action('projection.control', { permission: 'projection.control' }, (patch) => {
    const { item } = get();
    const def = item && app.kinds.get(item.kind);
    const live = store.get('live');
    if (!def?.control || live.uid !== item.uid || !live.state) throw new HttpError(409, 'Lo que está en pantalla no tiene mandos.');
    const clean = patch && typeof patch === 'object' && !Array.isArray(patch) ? patch : {};
    if ('playing' in clean) resume = null; // alguien decidió: ya no es lo que pausó «Negro»
    store.set('live', { state: def.control(live.state, clean, { content: item, now: Date.now() }) });
    // Pedir que se reproduzca algo que estaba oculto ("Negro", "Solo fondo") lo vuelve a mostrar.
    if (clean.playing === true && get().mode !== 'live') setLive({ mode: 'live' });
    else touchLive();
    scheduleEnd();
  });

  // Volumen general de Manna. No toca el volumen del equipo.
  app.action('projection.volume', { permission: 'projection.control' }, ({ volume }) => {
    if (!validVolume(volume)) throw new HttpError(400, 'El volumen va de 0 a 1.');
    saved.data.volume = volume;
    saved.save();
    store.set('live', { volume });
  });

  registerTestCard(app);

  // ---- Estilos ----
  // patch viene del cliente y se valida; extra lo pone el servidor.
  function setStyles(patch, extra = {}) {
    const clean = {};
    for (const [k, v] of Object.entries(patch || {})) if (Object.hasOwn(STYLE_RULES, k) && STYLE_RULES[k](v)) clean[k] = v;
    const styles = { ...get().styles, ...clean, ...extra };
    saved.data.styles = styles;
    saved.save();
    store.set('projection', { styles });
  }

  // Al elegir un color deja de usarse la imagen, pero la imagen sigue en la galería.
  app.action('projection.styles', { permission: 'projection.style' }, (patch) => {
    const leavingImage = patch.backgroundType && patch.backgroundType !== 'image';
    setStyles(patch, leavingImage ? { bgImage: '' } : {});
  });

  // ---- Imágenes de fondo ----
  const findBackground = (id) => {
    const background = saved.data.backgrounds.find((b) => b.id === id);
    if (!background) throw new HttpError(404, 'Esa imagen de fondo ya no está.');
    return background;
  };
  const publishBackgrounds = () => {
    saved.save();
    store.set('projection', { backgrounds: backgroundList() });
  };

  // Sube una imagen de fondo, la guarda en la galería y la pone. Se guarda como archivo en
  // data/media/fondos, no dentro del estado.
  app.route('POST', '/api/projection/background', async (ctx) => {
    ctx.require('projection.style');
    const declared = IMAGE_TYPES[(ctx.req.headers['content-type'] || '').split(';')[0].trim()];
    if (!declared) throw new HttpError(415, 'Usa una imagen JPG, PNG, WebP o GIF.');
    if (saved.data.backgrounds.length >= MAX_BACKGROUNDS) throw new HttpError(409, `Ya hay ${MAX_BACKGROUNDS} imágenes de fondo guardadas. Elimina alguna antes de subir otra.`);
    const id = crypto.randomBytes(6).toString('hex');
    const incoming = path.join(mediaDir, BACKGROUNDS_FOLDER, `${id}${declared}`);
    await ctx.save(incoming, BACKGROUND_LIMIT);
    const info = readImageInfo(incoming);
    if (!info) {
      fs.rmSync(incoming, { force: true });
      throw new HttpError(415, 'Ese archivo no es una imagen que Manna pueda mostrar. Usa JPG, PNG, WebP o GIF.');
    }
    const background = { id, file: `${BACKGROUNDS_FOLDER}/${id}${EXTENSIONS[info.type]}`, added: Date.now() };
    if (path.join(mediaDir, background.file) !== incoming) fs.renameSync(incoming, path.join(mediaDir, background.file));
    saved.data.backgrounds.push(background);
    publishBackgrounds();
    setStyles({}, { backgroundType: 'image', bgImage: backgroundUrl(background) });
    return { id, url: backgroundUrl(background) };
  });

  // Pone como fondo una imagen ya guardada.
  app.action('projection.background', { permission: 'projection.style' }, ({ id }) => {
    setStyles({}, { backgroundType: 'image', bgImage: backgroundUrl(findBackground(id)) });
  });

  // Elimina una imagen de fondo guardada. Si era la que estaba puesta, se vuelve al color.
  app.action('projection.backgroundRemove', { permission: 'projection.style' }, ({ id }) => {
    const background = findBackground(id);
    const inUse = get().styles.bgImage === backgroundUrl(background);
    fs.rmSync(path.join(mediaDir, background.file), { force: true });
    saved.data.backgrounds = saved.data.backgrounds.filter((b) => b.id !== id);
    publishBackgrounds();
    if (inUse) setStyles({}, { backgroundType: get().styles.bgGradient ? 'gradient' : 'solid', bgImage: '' });
  });

  // ---- Ventana en la segunda pantalla ----
  const setDisplay = (patch) => store.set('projection', { display: { ...get().display, ...patch } });
  // Solo para pruebas y demostraciones: MANNA_SIN_VENTANA=1 hace como si no hubiera segunda
  // pantalla, para que un Manna de prueba no abra su proyección (ni suene) en el proyector de verdad.
  const windowless = Boolean(process.env.MANNA_SIN_VENTANA) || app.cloud;
  const projector = createProjectorWindow({
    list: listScreens,
    windowless,
    open: (screen, onExit) => openKiosk({ url: `http://127.0.0.1:${app.port}/proyeccion`, screen, profileDir: path.join(app.dataDir, 'navegador-proyeccion'), onExit }),
    isOn: () => get().display.on,
    // Solo en memoria: apagar Windows con Manna abierto también cierra la ventana, y guardarlo la dejaba apagada para
    // el domingo siguiente (N2-1-6). En disco queda solo lo que se elige en Ajustes (projection.display).
    turnOff: () => setDisplay({ on: false, open: false }),
    publish: (next) => {
      const cur = get().display;
      if (Object.keys(next).some((k) => next[k] !== cur[k])) setDisplay(next);
    },
  });
  const reconcile = () => projector.reconcile();

  app.action('projection.display', { permission: 'system.display' }, async ({ on }) => {
    if (on && (windowless || !secondScreen((await listScreens()).screens))) {
      throw new HttpError(409, 'No hay una segunda pantalla conectada al equipo principal.');
    }
    saved.data.displayOn = Boolean(on);
    saved.save();
    setDisplay({ on: Boolean(on) });
    await reconcile();
  });

  // ---- Página en su propia ventana ----
  // Lo que no se deja mostrar dentro de Manna (item.window: una dirección de internet) se abre en otra
  // ventana a pantalla completa, sobre la de proyección, mientras está al aire. Con perfil propio: si
  // no, Chrome la abriría junto a la de proyección e ignoraría la posición. Si alguien la cierra a mano,
  // no se reabre hasta que se proyecte otra cosa.
  // Si sus mandos en vivo llevan teclas pulsadas ({ presses, count }, como una página web), las nuevas
  // se le pulsan en esa ventana, en orden: así se pasa desde un celular.
  const pagesProfile = path.join(app.dataDir, 'navegador-paginas');
  let page = null; // { url, child, sent, queue }
  const liveKeys = () => {
    const live = store.get('live');
    return live.uid === get().item?.uid && live.state?.presses ? live.state : null;
  };
  function syncPage() {
    const { item, mode } = get();
    const want = projector.isOpen() && mode === 'live' ? item?.window || null : null;
    if (want === (page?.url ?? null)) return;
    page?.child?.kill();
    page = null;
    if (!want) return;
    const mine = { url: want, child: null, sent: liveKeys()?.count ?? 0, queue: Promise.resolve() };
    page = mine;
    mine.child = openKiosk({ url: want, screen: projector.place(), profileDir: pagesProfile, debug: true, onExit: () => { mine.child = null; } });
  }
  function pressPage() {
    const keys = liveKeys();
    if (!page?.child || !keys || keys.count <= page.sent) return;
    const missing = keys.presses.slice(Math.max(0, keys.presses.length - (keys.count - page.sent)));
    page.sent = keys.count;
    page.queue = page.queue.then(() => sendKeys(pagesProfile, missing));
  }
  store.on('change', (ns) => {
    if (ns === 'projection') syncPage();
    else if (ns === 'live') pressPage();
    if (ns === 'projection' || ns === 'order') publishNext();
  });

  // Qué pondrá «Siguiente», para que lo diga su botón: { over, step, steps } (el versículo del orador), { animation } (lo
  // decide el programa que la pasa), { title, kind, step, steps, inside } o { end } (no hay más: «Fin del orden»).
  function peekNext(item = get().item) {
    if (!item) return null;
    if (over) return { over: true, step: over.step + 1 < over.steps ? over.step + 1 : null, steps: over.steps };
    const def = app.kinds.get(item.kind);
    const own = def?.peek?.(item);
    if (own) return own;
    const { kind, data, step, orderId } = item.source;
    if (orderId && !services.order?.has(orderId)) return { end: true, gone: true };
    if (orderId) {
      const next = services.order.neighbor(orderId, step, 1);
      return next ? { title: next.title, kind: next.kind, orderId: next.orderId, step: next.step, steps: next.steps, inside: next.orderId === orderId } : { end: true };
    }
    const next = def?.neighbor?.(data, step, 1);
    if (!next) return { end: true };
    const info = def.describe?.(next.data);
    return { title: info?.title ?? item.title ?? '', kind, step: next.step ?? null, steps: info?.steps ?? 1, inside: JSON.stringify(next.data) === JSON.stringify(data) };
  }
  function nextOf(item = get().item) {
    try { return peekNext(item); } catch { return null; } // lo que sigue ya no existe: no se dice
  }
  function publishNext() {
    const next = nextOf();
    if (JSON.stringify(next) !== JSON.stringify(get().next)) store.set('projection', { next });
  }

  let timer = null;
  let closed = false;
  // Encadenado al terminar cada consulta para que en Windows no se acumulen procesos de PowerShell si tardan.
  function poll() {
    if (closed) return;
    reconcile().finally(() => {
      if (closed) return;
      timer = setTimeout(poll, SCREEN_POLL_MS);
      timer.unref();
    });
  }
  store.on('listening', () => {
    if (app.blocked) return; // otro Manna ya tiene la proyección
    if (windowless) { reconcile(); return; }
    poll();
  });
  app.onClose(() => {
    closed = true;
    clearTimeout(timer);
    page?.child?.kill();
    projector.close();
  });
}
