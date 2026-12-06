import { api, state as shared, subscribe } from '../../core/api.js';
import { alCambiar, efectivo, medirAnimacion } from '../../core/ajustes-equipo.js';
import { h } from '../../core/dom.js';
import { registerKind } from '../../core/kinds.js';
import { drawPicture, pictureControls } from '../projection/picture.js';
import { allPagesButton, framingButtons } from '../projection/slot.js';
import { plural, thumbUrl } from './deck.js';

// DeckCraft con animaciones (fase 33, parte 3): una presentación con `deckcraft` la pasa DeckCraft (su versión web, la
// copia de Manna) en la pantalla que suena, que es la ventana del proyector del equipo principal, encima de la imagen
// de la diapositiva (que queda debajo por si no arranca, y es lo que ven las demás pantallas y las miniaturas).
// DeckCraft dice por dónde va (su diapositiva cuenta también las ocultas, que salta: `hidden`) y esta pantalla se lo
// dice a Manna; las teclas de «Siguiente» y «Anterior» le llegan del espacio `deckcraft`. Acercada, se ve la imagen.
// En un equipo que va justo («Presentaciones con animaciones», ajustes-equipo.js) no se abre; y si se encendió con ella
// abierta, se espera a que DeckCraft llegue a otra diapositiva (nunca se corta una animación) y se pasa a la imagen.
function drawDeckCraft(host, picture) {
  let item = null;
  let sound = false;
  let zoomed = false;
  let frame = null;   // { el, id, open, hidden, page, step, recent, timer }
  let presses = { count: 0, key: null };
  const report = (body) => api('/api/slides/deckcraft', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).catch(() => {});
  const tell = (msg) => frame?.el.contentWindow?.postMessage(msg, location.origin);
  // La diapositiva de Manna (1…, sin las ocultas) y la de DeckCraft (0…, con ellas).
  const toPage = (index) => (index == null ? null : index + 1 - frame.hidden.filter((i) => i < index).length);
  const toIndex = (page) => { let i = -1; for (let seen = 0; seen < (page || 1); ) { i += 1; if (!frame.hidden.includes(i)) seen += 1; } return i; };

  function close() {
    if (!frame) return;
    if (frame.open && efectivo('animadas')) report({ id: frame.id, off: true }); // Manna ya no le manda teclas
    clearInterval(frame.timer);
    frame.el.remove();
    frame = null;
  }
  function open() {
    close();
    const mine = { id: item.id, open: false, hidden: [], page: null, step: 0, recent: [], seen: presses.count };
    mine.el = h('iframe', { class: 'deckcraft-frame', src: '/deckcraft/index.html?blank', allow: 'autoplay; fullscreen', title: 'DeckCraft' });
    mine.el.hidden = true;
    mine.timer = setInterval(() => mine.open && report({ id: mine.id, page: mine.page, step: mine.step }), 10_000);
    frame = mine;
    host.append(mine.el);
  }
  async function heard(e) {
    if (!frame || e.source !== frame.el.contentWindow || e.origin !== location.origin) return;
    const msg = e.data || {};
    if (msg.deckcraft === 'ready') {
      const mine = frame;
      const id = encodeURIComponent(mine.id);
      // Con las letras que usa y están en el equipo: DeckCraft, en el navegador, no ve las del sistema.
      const [res, letras] = await Promise.all([fetch(`/api/slides/${id}/original`).catch(() => null),
        fetch(`/api/slides/${id}/fuentes`).then((r) => (r.ok ? r.json() : null)).catch(() => null)]);
      if (!res?.ok || frame !== mine) return;
      const bytes = await res.arrayBuffer();
      const fonts = await Promise.all((letras?.fonts || []).map((b64) => fetch(`data:font/ttf;base64,${b64}`).then((r) => r.arrayBuffer())));
      if (frame !== mine) return;
      tell({ deckcraft: 'open', name: `${mine.id}.pptx`, bytes, from: 0, fonts });
    }
    if (msg.deckcraft !== 'state') return;
    frame.hidden = Array.isArray(msg.hidden) ? msg.hidden : [];
    const page = toPage(msg.slide);
    // Sin pase, o pasado de la última: se ve la imagen, y Manna sigue con lo que venga.
    if (msg.slide == null || msg.ended) {
      if (frame.open && msg.ended) report({ id: frame.id, page: frame.page, step: frame.step, ended: true });
      frame.el.hidden = true;
      frame.open = false;
      return;
    }
    // Recién abierta: primero a la diapositiva que está al aire.
    if (!frame.open && item && page !== item.number) {
      tell({ deckcraft: 'goto', slide: toIndex(item.number) });
      return;
    }
    frame.open = true;
    frame.el.hidden = zoomed;
    if (page !== frame.page || msg.step !== frame.step) {
      const mine = frame;
      const other = page !== frame.page;
      frame.page = page;
      frame.step = msg.step;
      frame.recent = [...frame.recent.filter((r) => Date.now() - r.at < 3000), { page, at: Date.now() }];
      await report({ id: mine.id, page, step: msg.step });
      if (other && frame === mine && efectivo('animadas')) close();
    }
  }
  window.addEventListener('message', heard);
  const stop = subscribe('deckcraft', (d) => {
    const fresh = d.count - (frame?.seen ?? d.count);
    presses = d;
    if (!frame) return;
    frame.seen = d.count;
    if (!frame.open) return;
    for (let i = 0; i < Math.min(fresh, 5); i += 1) tell({ deckcraft: 'key', key: d.key });
    if (fresh > 0) medirAnimacion();
  });
  const unlight = alCambiar(() => sync());

  // moved: llegó otra cosa al aire. Solo entonces se lleva DeckCraft a otra diapositiva: los mandos en vivo de la
  // diapositiva nueva llegan antes que ella, y con lo de antes todavía aquí lo devolverían adonde estaba.
  function sync(moved = false) {
    // Ligero: no se abre, y una abierta de otra presentación o aún sin diapositiva se cierra; la que se está viendo espera (heard).
    if (!item?.deckcraft || !sound || (efectivo('animadas') && !(frame?.open && frame.id === item.id))) { close(); return; }
    if (frame?.id !== item.id) open();
    frame.el.hidden = !frame.open || zoomed;
    // Elegida otra diapositiva desde Manna (no la que acaba de decir DeckCraft): allá va.
    if (moved && frame.open && item.number !== frame.page && !frame.recent.some((r) => r.page === item.number)) tell({ deckcraft: 'goto', slide: toIndex(item.number) });
  }
  return {
    ...picture,
    update(next, extra) {
      picture.update(next, extra);
      const moved = next?.uid !== item?.uid;
      item = next;
      sync(moved);
    },
    live(state, extra) {
      picture.live(state, extra);
      sound = Boolean(extra?.sound) && !extra?.still;
      zoomed = (state?.zoom || 1) > 1.01;
      sync();
    },
    destroy() {
      window.removeEventListener('message', heard);
      stop();
      unlight();
      close();
      picture.destroy();
    },
  };
}

// Tipo de contenido "diapositivas": cada diapositiva es una imagen que ocupa la pantalla. Se
// dibuja y se encuadra como cualquier imagen (projection/picture.js); sus mandos añaden por dónde
// va la presentación y cuál es la diapositiva que viene.
const pagesOf = (item) => {
  const deck = shared.slides?.decks?.find((d) => d.id === item.id);
  return Array.from({ length: deck ? item.pages : 0 }, (_, k) => ({ thumb: thumbUrl(deck, k + 1), label: String(k + 1) }));
};

registerKind('slides', {
  pagesOf,
  // En la nube (decisión 64): de una presentación de la iglesia solo está la portada, y una por convertir no tiene imágenes.
  elsewhere(item) {
    const deck = (shared.slides?.decks || []).find((d) => d.id === item.data?.id);
    if (deck?.cover) return h('div', { class: 'empty' }, h('img', { class: 'deck-cover-only', src: thumbUrl(deck, 1), alt: '' }), h('strong', {}, 'Está en el equipo de la iglesia'), `Sus ${plural(deck.pages)} se ven allá.`);
    if (deck?.status === 'church') return h('div', { class: 'empty' }, h('strong', {}, 'Se convierte en el equipo de la iglesia'), 'Sus diapositivas se verán en la iglesia.');
    return null;
  },
  icon: 'presentation-chart',
  label: 'Diapositivas',
  unit: ['diapositiva', 'diapositivas'],
  stepLabel: (_item, k) => `Diapositiva ${k + 1}`,
  title: (item) => `${item.title} · ${item.number} de ${item.pages}`,
  // Con DeckCraft, toda la presentación es una: el escenario no funde al pasar (DeckCraft hace su transición).
  key: (item) => (item.deckcraft ? `deckcraft|${item.id}` : item.url),
  background: false,
  draw: (host, options) => (options?.thumbnail ? drawPicture(host, options) : drawDeckCraft(host, drawPicture(host, options))),

  controls(host, tools) {
    const where = h('strong', {});
    const left = h('small', { class: 't3' });
    const picture = h('img', { alt: '' });
    const label = h('span', {});
    const next = h('div', { class: 'slide-next t3' }, h('span', { class: 'slide-next-thumb' }, picture), h('span', { class: 'slide-next-text' }, h('small', {}, 'Sigue'), label));
    const info = h('div', { class: 'slide-info' }, h('div', { class: 'slide-count' }, where, left), next);
    // Los mandos del encuadre van debajo, tal cual; sin «Completa / Llenar»: una diapositiva va siempre entera.
    // Si la pasa PowerPoint, se dice debajo.
    const framing = h('div', { class: 'live-part slide-framing' });
    const ppt = h('p', { class: 'slide-ppt muted sec' }, 'La pasa PowerPoint en el proyector, con sus videos y animaciones: «Siguiente» avanza también las animaciones, y «Señalar» se ve encima. Al acercarla, PowerPoint se aparta hasta volver a la vista completa.');
    const covered = h('p', { class: 'slide-ppt muted sec' }, 'Hay una capa a la vista: PowerPoint la taparía, así que va como imágenes. Para pasarla con PowerPoint, oculta la capa en «Capas».');
    const deckcraft = h('p', { class: 'slide-ppt muted sec' }, 'La pasa DeckCraft en el proyector, con sus animaciones y transiciones: «Siguiente» avanza también las animaciones. Las demás pantallas ven la imagen de la diapositiva. Al acercarla se ve la imagen, hasta volver a la vista completa.');
    host.replaceChildren(info, framing, ppt, covered, deckcraft);
    const view = pictureControls(framing, tools, { fits: false });

    return {
      update(state, item) {
        const remaining = item.pages - item.number;
        where.replaceChildren(h('span', { class: 'lbl' }, 'Diapositiva '), `${item.number} de ${item.pages}`);
        left.textContent = remaining === 0 ? 'Es la última' : remaining === 1 ? 'Queda 1' : `Quedan ${remaining}`;
        next.classList.toggle('none', !item.next);
        if (item.next) {
          if (picture.getAttribute('src') !== item.next.thumb) picture.src = item.next.thumb;
          label.textContent = `Diapositiva ${item.next.number}`;
        } else {
          picture.removeAttribute('src');
          label.textContent = 'Fin de la presentación';
        }
        ppt.hidden = !item.powerpoint;
        deckcraft.hidden = !item.deckcraft;
        covered.hidden = !item.covered;
        view.update(state, item);
      },
      destroy: () => view.destroy(),
    };
  },

  slot(host, tools) {
    const now = (item) => item.number - 1;
    const where = h('span', { class: 'ev-where-cell' });
    const all = allPagesButton({ now, pages: pagesOf });
    const framing = framingButtons(tools);
    host.replaceChildren(where, all.el, tools.more(), tools.tool('point'), tools.tool('move'), framing.minus, framing.plus);
    return {
      update(state, item) {
        where.replaceChildren(h('b', {}, `${item.number} de ${item.pages}`), item.next ? ` · sigue la ${item.next.number}` : ' · la última');
        all.update(item);
        framing.update(state);
      },
    };
  },
});
