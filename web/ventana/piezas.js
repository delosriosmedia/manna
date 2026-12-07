// Piezas comunes de la ventana principal (/ventana): iconos, la marca de cada tipo, los pasos de un elemento del orden,
// repintar sin perder el foco y las listas que se recorren con las flechas.
import { action, api, state } from '/core/api.js';
import { guard, h } from '/core/dom.js';
import { icon } from '/core/icons.js';
import { kindOf, titleOf } from '/core/kinds.js';

const SVG = 'http://www.w3.org/2000/svg';
// Un icono de Phosphor (o uno propio de ventana.html, los que empiezan por «x-»), del tamaño que le da el CSS (.ic).
export function ic(name, cls = '') {
  let svg;
  if (name.startsWith('x-')) {
    svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('aria-hidden', 'true');
    const use = document.createElementNS(SVG, 'use');
    use.setAttribute('href', `#${name}`);
    svg.append(use);
  } else svg = icon(name);
  svg.setAttribute('class', `ic ${cls}`.trim());
  return svg;
}

// La marca suave de cada tipo: su icono en un círculo del color de su familia (pasaje, himno, imagen, video…).
const FAMILIA = {
  verses: 'verses', compare: 'verses', song: 'song', lyrics: 'song', image: 'image', video: 'video', audio: 'video', youtube: 'video',
  ytlink: 'video', slides: 'slides', web: 'web', share: 'web', text: 'text', fixed: 'text', clock: 'timer', testcard: 'timer',
};
export const kindIco = (kind, cls = '') => h('span', { class: `ico ${cls}`.trim(), dataset: { k: FAMILIA[kind] || '' }, 'aria-hidden': 'true' }, ic(kindOf(kind)?.icon || 'rows'));

// Cómo se llama la unidad de paso de cada tipo, en la zona de mandos y en el Orden.
const UNIDAD = { verses: 'Versículo', compare: 'Versículo', song: 'Parte', lyrics: 'Diapositiva', slides: 'Diapositiva', text: 'Parte', web: 'Página' };
export const unidad = (kind) => UNIDAD[kind] || 'Paso';
// El paso k de un elemento: «Versículo 17», o lo que diga su tipo.
export function nombrePaso(item, k) {
  const ref = item?.data?.ref || item?.source?.data?.ref;
  if (ref && (item.kind === 'verses' || item.kind === 'compare')) return `Versículo ${ref.verseStart + k}`;
  return `${unidad(item?.kind)} ${k + 1}`;
}
// La etiqueta corta del paso (la columna de las filas): «3:17» en un pasaje, el número en lo demás.
export function etiquetaPaso(item, k) {
  const ref = item?.data?.ref || item?.source?.data?.ref;
  if (ref && (item.kind === 'verses' || item.kind === 'compare')) return `${ref.chapter}:${ref.verseStart + k}`;
  return String(k + 1);
}
// Lo que dice un paso ya resuelto (de /api/order/:id/steps): el texto de un versículo o el título de lo demás.
export function textoPaso(paso) {
  if (!paso) return '';
  if (paso.verses?.length) return paso.verses.map((v) => v.text).join(' ');
  if (paso.sides?.[0]?.verses?.length) return paso.sides[0].verses.map((v) => v.text).join(' ');
  if (typeof paso.text === 'string' && paso.text.trim()) return paso.text.replace(/\s+/g, ' ').trim(); // la parte de un texto
  return titleOf(paso);
}

// Los pasos de un elemento del orden, pedidos una vez por cómo es (si cambia su contenido, se piden de nuevo).
// listo() se llama cuando llegan, para volver a pintar.
const PASOS = new Map();
export function pasosDe(item, listo) {
  if (!item?.id || !(item.steps > 1)) return null;
  const firma = JSON.stringify([item.id, item.steps, item.title, item.data]);
  let pedido = PASOS.get(firma);
  if (pedido?.pasos) return pedido.pasos;
  if (!pedido) {
    pedido = { pasos: null, listos: new Set() };
    PASOS.set(firma, pedido);
    api(`/api/order/${encodeURIComponent(item.id)}/steps`)
      .then((r) => { pedido.pasos = r.steps || []; pedido.listos.forEach((fn) => fn()); })
      .catch(() => { PASOS.delete(firma); });
  }
  if (listo) pedido.listos.add(listo);
  return null;
}

// ---- Repintar una región sin perder el foco ni lo desplazado ----
// El foco vuelve al elemento con la misma firma (su id o sus atributos data-), y si ya no está, a la lista donde estaba o
// al inicio de la región ([data-home]). Lo desplazado se recuerda por su data-sk.
const DESPLAZADO = {};
// Se apunta al desplazarse, no al repintar: al armar lo nuevo, un nodo que se reutiliza (la lista del himnario) ya salió de
// la región vieja y la dejó en 0, y repintar guardaba ese 0 (al elegir el himno 400, la lista volvía arriba).
document.addEventListener('scroll', (e) => { const x = e.target; if (x?.dataset?.sk) DESPLAZADO[x.dataset.sk] = [x.scrollTop, x.scrollLeft]; }, { capture: true, passive: true });
function firmaDe(el) {
  if (el.id) return `#${CSS.escape(el.id)}`;
  const d = Object.keys(el.dataset || {}).filter((k) => k !== 'tick');
  if (!d.length) return null;
  return d.map((k) => `[data-${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}="${CSS.escape(el.dataset[k])}"]`).join('');
}
export function repintar(el, ...nodos) {
  const a = document.activeElement;
  const dentro = Boolean(a) && a !== document.body && el.contains(a);
  const firma = dentro ? firmaDe(a) : null;
  const lista = dentro ? a.closest('[data-roving]')?.getAttribute('aria-label') : null;
  el.replaceChildren(...nodos.flat().filter(Boolean));
  el.querySelectorAll('[data-sk]').forEach((x) => { const s = DESPLAZADO[x.dataset.sk]; if (s) [x.scrollTop, x.scrollLeft] = s; });
  roving(el);
  if (!dentro) return;
  let to = firma && el.querySelector(firma);
  if (to && (to.disabled || to.offsetParent === null)) to = null;
  to ||= lista && el.querySelector(`[data-roving][aria-label="${CSS.escape(lista)}"] [tabindex="0"]`);
  to ||= el.querySelector('[data-home]');
  to?.focus({ preventScroll: true });
}

// Lo que se corta lleva el texto entero en su ayuda (C-22).
export function cortados(root) {
  for (const el of root.querySelectorAll('.ell')) if (!el.title && el.scrollWidth > el.clientWidth + 1) el.title = el.textContent.trim();
}

// ---- Listas y rejillas: una sola parada de Tab, flechas dentro ----
const items = (c) => [...c.querySelectorAll('button:not([disabled])')].filter((el) => el.closest('[data-roving]') === c && !el.classList.contains('x'));
export function roving(root) {
  root.querySelectorAll('[data-roving]').forEach((c) => {
    const lista = items(c);
    if (!lista.length) return;
    const elegido = lista.find((el) => el === document.activeElement)
      || lista.find((el) => el.matches('[aria-selected="true"],[aria-pressed="true"],[aria-current="true"],[aria-current="page"],[aria-checked="true"],.cur,.marked,.on'))
      || lista[0];
    lista.forEach((el) => { el.tabIndex = el === elegido ? 0 : -1; });
  });
}
// Mueve el foco dentro de una lista o rejilla. Una lista vertical deja pasar ← → (pasan lo que está al aire).
export function rove(ev, c) {
  const modo = c.dataset.roving;
  const k = ev.key;
  const horiz = k === 'ArrowLeft' || k === 'ArrowRight';
  const vert = k === 'ArrowUp' || k === 'ArrowDown';
  if ((modo === 'y' && horiz) || (modo === 'x' && vert)) return false;
  if (!horiz && !vert && k !== 'Home' && k !== 'End') return false;
  const lista = items(c);
  const i = lista.indexOf(ev.target);
  if (i < 0) return false;
  let j = i;
  if (k === 'Home') j = 0;
  else if (k === 'End') j = lista.length - 1;
  else if (modo === 'grid' && vert) {
    const rects = lista.map((el) => el.getBoundingClientRect());
    const r = rects[i];
    const dir = k === 'ArrowDown' ? 1 : -1;
    const cand = rects.map((b, n) => [b, n]).filter(([b]) => (dir > 0 ? b.top > r.top + 4 : b.top < r.top - 4));
    if (cand.length) {
      const top = dir > 0 ? Math.min(...cand.map(([b]) => b.top)) : Math.max(...cand.map(([b]) => b.top));
      const fila = cand.filter(([b]) => Math.abs(b.top - top) < 4).sort((x, y) => Math.abs(x[0].left - r.left) - Math.abs(y[0].left - r.left));
      j = fila[0][1];
    }
  } else j = Math.max(0, Math.min(lista.length - 1, i + (k === 'ArrowDown' || k === 'ArrowRight' ? 1 : -1)));
  ev.preventDefault();
  const to = lista[j];
  lista.forEach((el) => { el.tabIndex = el === to ? 0 : -1; });
  to.focus();
  to.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  return to;
}

// Avisos hablados: se vacía antes, para que el mismo texto se vuelva a decir (C-29).
export function say(t) {
  const el = document.getElementById('aviso');
  if (!el) return;
  el.textContent = '';
  requestAnimationFrame(() => { el.textContent = t; });
}

// Cabecera de un panel: título grande de trazo fino y su línea de debajo.
export const cabecera = (titulo, sub, ...extra) => h('header', { class: 'ph' },
  h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, titulo), h('p', { class: 'ps' }, sub)),
  ...extra);

// El pie de un módulo: lo elegido, «Añadir al orden» (con «Ver» y «Deshacer» durante unos segundos) y «Proyectar», el
// único azul. pintar(foco) vuelve a pintar el módulo y lleva el foco a ese selector.
// pedido: { kind, data } o una función (asíncrona) que lo da; null si no hay nada elegido. Con false (pedido o proyectar),
// ese botón no sale: lo que solo va en una capa (el texto fijo) lleva otro.
const AÑADIDO_MS = 6000;
export function crearPie({ abrir, pintar }) {
  let añadido = null; // { id, at }
  const alOrden = guard(async (pedido) => {
    const p = typeof pedido === 'function' ? await pedido() : pedido;
    if (!p) return;
    const it = await action('order.add', p);
    añadido = { id: it.id, at: Date.now() };
    say(`Añadido al final del orden: ${it.title}`);
    pintar('[data-act="deshacer"]');
    setTimeout(() => { if (añadido && Date.now() - añadido.at >= AÑADIDO_MS) { añadido = null; pintar(); } }, AÑADIDO_MS);
  });
  const deshacer = guard(async () => {
    if (!añadido) return;
    const { id } = añadido;
    añadido = null;
    await action('order.remove', { id });
    say('Se quitó del orden');
    pintar('[data-act="alorden"]');
  });
  return ({ titulo, sub, pedido = null, proyectar = null, extra = [] }) => h('footer', { class: 'pf' },
    h('div', { class: 'pf-t grow' }, h('b', { class: 'ell' }, titulo), h('span', { class: 'ell' }, sub || '')),
    ...extra,
    pedido === false ? null : añadido && Date.now() - añadido.at < AÑADIDO_MS
      ? h('span', { class: 'added', role: 'status' }, ic('check', 'sm'), 'Añadido al final · ',
        h('button', { type: 'button', dataset: { act: 'ver' }, onclick: () => abrir('orden') }, 'Ver'),
        h('button', { type: 'button', dataset: { act: 'deshacer' }, onclick: () => deshacer() }, 'Deshacer'))
      : h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'alorden' }, disabled: !pedido, 'aria-label': 'Añadir al orden', title: 'Lo pone al final del orden del culto', onclick: () => alOrden(pedido) },
        ic('list-plus'), h('span', { class: 't' }, 'Añadir al orden')),
    proyectar === false ? null : h('button', { type: 'button', class: 'btn btn-acc', dataset: { act: 'proyectar' }, disabled: !proyectar, onclick: () => proyectar?.() }, ic('play'), 'Proyectar'));
}

// Si algo está al aire ahora (y no oculto): el rojo es solo para eso.
export const alAire = () => state.projection?.mode === 'live' && Boolean(state.projection?.item) && (state.conexiones?.porRol?.proyeccion || 0) > 0;
// La marca de una fila con lo que está al aire: «AL AIRE» en rojo o «Oculto».
export const marcaAire = () => (alAire() ? h('span', { class: 'tag live' }, 'AL AIRE') : h('span', { class: 'tag' }, 'Oculto'));

// ---- Lo que la app pinta encima de la página (las pestañas del Navegador, el espejo del Control) ----
// Nada de la página puede ir encima de eso: mientras se abre algo que caiga encima (Buscar, Ajustes u otro popover, un
// menú, una ventana de dom.js o un diálogo, como «Cerrar todas las sesiones»), se esconde.
export const tapado = () => Boolean(document.querySelector('dialog[open], :popover-open, .menu, .modal-backdrop'));
const alTapar = new Set();
// `fn` corre cada vez que algo pudo abrirse o cerrarse encima. Los vigilantes se ponen una sola vez para todos.
export function vigilarTapas(fn) {
  if (!alTapar.size) {
    const todos = () => alTapar.forEach((f) => f());
    new MutationObserver(todos).observe(document.body, { childList: true }); // menús y ventanas de dom.js
    new MutationObserver(todos).observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] }); // Buscar
    document.addEventListener('toggle', todos, true);
    document.addEventListener('close', todos, true);
  }
  alTapar.add(fn);
}
