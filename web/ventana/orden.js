// Módulo Orden de la ventana principal: el orden del culto que está en uso como línea de tiempo, con lo pasado, lo que
// está al aire y lo que viene, y los pasos de cada elemento. Es el único sitio donde se maneja el orden: un toque prepara,
// doble toque, Intro o «Proyectar» lo pone al aire (order.show). Preparar una fila no cambia el alto de ninguna (A-2).
import { action, state, subscribe } from '/core/api.js';
import { guard, h } from '/core/dom.js';
import { kindOf, titleOf } from '/core/kinds.js';
import { createStage } from '/modules/projection/stage.js';
import { cortados, etiquetaPaso, ic, kindIco, pasosDe, repintar, say, textoPaso, unidad } from './piezas.js';
import { modo } from './aire.js';

const MAX_MINIATURAS = 60;
const DOBLE_MS = 400;
const DIAS = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];
const MESES = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;

// La línea de debajo del título de un elemento: su subtítulo y cuántos pasos tiene.
function describir(item) {
  const kind = kindOf(item.kind);
  const pasos = kind?.unit && item.steps > 1 ? `${item.steps} ${kind.unit[1]}` : '';
  return [item.original, item.subtitle || kind?.label, pasos].filter(Boolean).join(' · ');
}

export function createOrden({ abrir }) {
  const el = h('div', { class: 'modroot' });
  let marcado = null; // { id, step }: lo preparado
  let ultimoDelOrden = null; // el último elemento del orden que estuvo al aire: lo de antes queda «pasado»
  let primera = true; // la primera vez, la lista se coloca en lo que está al aire
  let centrado = '';
  let toque = { firma: '', at: 0 };

  const proyectar = guard(async (id, step) => {
    marcado = null;
    await action('order.show', step == null ? { id } : { id, step });
  });
  function tocar(id, step) {
    const firma = `${id}|${step ?? ''}`;
    const ahora = performance.now();
    // El primer toque repinta la fila, así que el navegador no ve un «dblclick»: se reconoce aquí (DOBLE_MS).
    if (toque.firma === firma && ahora - toque.at < DOBLE_MS) { toque = { firma: '', at: 0 }; proyectar(id, step); return; }
    toque = { firma, at: ahora };
    marcado = { id, step };
    const it = (state.order?.items || []).find((i) => i.id === id);
    if (it) say(`Preparado: ${it.title}`);
    pintar();
  }

  function fecha() {
    const o = (state.orders?.list || []).find((x) => x.id === state.order?.active);
    if (!o?.date) return '';
    const d = new Date(`${o.date}T12:00`);
    return `${DIAS[d.getDay()]} ${d.getDate()} de ${MESES[d.getMonth()]}`;
  }

  // Los pasos de un elemento: las filas de texto, o las miniaturas de lo que es una imagen (una presentación).
  const miniaturas = new Map(); // firma -> [nodo]
  function pasosNodo(item, { on, k, entero }) {
    const pasos = pasosDe(item, alLlegar);
    const imagen = kindOf(item.kind)?.background === false;
    if (imagen) {
      if (!pasos) return h('div', { class: 'tl-thumbs' }, h('span', { class: 'ps' }, 'Cargando las miniaturas…'));
      const firma = JSON.stringify([item.id, item.steps, item.data]);
      if (!miniaturas.has(firma)) {
        miniaturas.set(firma, pasos.slice(0, MAX_MINIATURAS).map((paso, i) => {
          const vista = h('div', { class: 'proj' });
          createStage(vista, { thumbnail: true }).render({ mode: 'live', item: paso, styles: state.projection?.styles || {} });
          return h('button', { type: 'button', class: 'sthumb', dataset: { act: 'tlstep', id: item.id, i: String(i) }, 'aria-label': `${unidad(item.kind)} ${i + 1}: ${titleOf(paso)}`, onclick: () => tocar(item.id, i) },
            vista, h('span', { class: 'cap' }, h('span', { class: 'n' }, String(i + 1))));
        }));
      }
      const nodos = miniaturas.get(firma);
      nodos.forEach((b, i) => {
        b.classList.toggle('cur', on && i === k && !entero);
        b.classList.toggle('marked', marcado?.id === item.id && marcado.step === i);
      });
      return h('div', { class: 'tl-thumbs', dataset: { sk: `tlth-${item.id}` } }, ...nodos);
    }
    return h('div', { class: 'tl-steps' }, ...Array.from({ length: item.steps }, (_, i) => {
      const cur = on && i === k && !entero;
      const mk = marcado?.id === item.id && marcado.step === i;
      return h('button', {
        type: 'button', class: `tl-step${cur ? ' cur' : ''}${on && i < k && !entero ? ' done' : ''}${mk ? ' marked' : ''}`,
        dataset: { act: 'tlstep', id: item.id, i: String(i) }, 'aria-current': cur ? 'true' : null, onclick: () => tocar(item.id, i),
      }, h('span', { class: 'n' }, etiquetaPaso(item, i)), h('span', { class: 'x' }, pasos ? textoPaso(pasos[i]) : '…'),
      on && i === k + 1 && !entero ? h('span', { class: 'tag' }, 'Sigue') : mk ? h('span', { class: 'tag prep' }, 'Preparado') : h('span', {}));
    }));
  }

  let forma = '';
  const alLlegar = () => { forma = ''; pintar(); }; // los pasos llegaron: se repinta aunque nada más cambiara
  function pintar() {
    const items = state.order?.items || [];
    const p = state.projection || {};
    const src = p.item?.source;
    const aire = modo(p) === 'aire';
    if (src?.orderId && items.some((i) => i.id === src.orderId)) ultimoDelOrden = src.orderId;
    if (marcado && !items.some((i) => i.id === marcado.id)) marcado = null;
    // Lo preparado que ya está al aire sobra.
    if (marcado && src?.orderId === marcado.id && (src.step ?? null) === (marcado.step ?? null) && p.mode === 'live') marcado = null;
    const filas = items.filter((i) => i.kind !== 'section');
    const ahora = JSON.stringify([items, src?.orderId, src?.step, p.item?.uid, aire, marcado, ultimoDelOrden, state.orders?.list?.length, Boolean(p.item)]);
    if (ahora === forma) return;
    forma = ahora;
    const idx = new Map(filas.map((x, i) => [x.id, i]));
    const ultimo = ultimoDelOrden ? idx.get(ultimoDelOrden) ?? -1 : -1;
    const liveId = src?.orderId || null;
    const k = src?.step ?? 0;
    const entero = src?.step == null;

    let cuerpo;
    if (!state.order?.active || !filas.length) {
      cuerpo = h('div', { class: 'lempty fill' }, h('b', {}, state.order?.active ? 'El orden del culto está vacío' : 'Ningún orden en uso'),
        h('span', {}, 'Añade desde la Biblia con «Añadir al orden». Los órdenes guardados se eligen en la interfaz anterior.'),
        h('button', { type: 'button', class: 'btn btn-line', onclick: () => abrir('biblia') }, ic('book-open-text'), 'Abrir la Biblia'));
    } else {
      // Las secciones agrupan lo que va debajo, hasta la siguiente.
      const grupos = [];
      for (const it of items) {
        if (it.kind === 'section') grupos.push({ sec: it, items: [] });
        else (grupos.at(-1) || grupos[grupos.push({ sec: null, items: [] }) - 1]).items.push(it);
      }
      const lis = [];
      for (const g of grupos) {
        if (g.sec) {
          const pasada = g.items.length > 0 && g.items.every((x) => idx.get(x.id) < ultimo);
          lis.push(h('li', { class: `tl-sec${pasada ? ' past' : ''}` }, h('span', {}, g.sec.title), h('i', {}, String(g.items.length))));
        }
        for (const it of g.items) {
          const i = idx.get(it.id);
          const on = it.id === liveId;
          const pasado = !on && i < ultimo;
          const despues = i === ultimo + 1;
          const mk = marcado?.id === it.id;
          let tag;
          if (on) tag = h('span', { class: aire ? 'tag live' : 'tag' }, aire ? 'AL AIRE' : 'Oculto');
          else if (despues && ultimo >= 0) tag = h('span', { class: 'tag' }, 'Después');
          else if (!mk) tag = h('span', { class: 'meta' }, it.steps > 1 ? `${it.steps} ${(kindOf(it.kind)?.unit?.[1] || 'pasos')}` : kindOf(it.kind)?.label || '');
          const estado = on ? (aire ? ', al aire' : ', oculto') : mk ? ', preparado' : pasado ? ', ya pasó' : '';
          const go = mk && h('button', { type: 'button', class: 'btn sm btn-acc tl-go', 'aria-keyshortcuts': 'Enter', title: 'Proyectar · también con Intro sobre la fila', onclick: () => proyectar(it.id, marcado.step) }, ic('play'), 'Proyectar');
          lis.push(h('li', { class: `tl-it${on ? ' on' : ''}${pasado ? ' past' : ''}${mk ? ' marked' : ''}`, dataset: on ? { liveitem: '1' } : {} },
            kindIco(it.kind, 'tl-node'),
            h('div', { class: 'tl-card' },
              h('div', { class: 'tl-head' },
                h('button', { type: 'button', class: 'tl-main', dataset: { act: 'tlmark', id: it.id }, 'aria-label': `${it.title}, ${describir(it)}${estado}`, onclick: () => tocar(it.id, mk ? marcado.step : null) },
                  h('span', { class: 'tt' }, h('b', { class: 'ell' }, it.title), h('span', { class: 'ell' }, describir(it))), tag),
                go),
              it.steps > 1 && !pasado && pasosNodo(it, { on, k, entero }))));
        }
      }
      cuerpo = h('ol', { class: 'tl', dataset: { roving: 'y' }, 'aria-label': 'Orden del culto' }, ...lis);
    }
    const sub = [fecha(), plural(filas.length, 'elemento', 'elementos')].filter(Boolean).join(' · ');
    const scroll = h('div', { class: 'scroll fade', style: 'flex: 1', dataset: { sk: 'tl' } }, cuerpo);
    repintar(el,
      h('header', { class: 'ph ord-h' }, h('div', { class: 'ph-t' },
        h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, state.order?.name || 'Orden del culto'), h('p', { class: 'ps' }, sub))),
      scroll,
      filas.length > 0 && h('div', { class: 'tl-foot' }, ic('hand-pointing', 'sm'), h('span', {}, 'Un toque prepara · doble toque o Intro proyecta · ← → pasan dentro de lo que está al aire')));
    cortados(el);
    // Lo que está al aire, a la vista: la primera vez, centrado; después, solo si se salió (C-10).
    const vivo = scroll.querySelector('[data-liveitem]');
    const clave = `${p.item?.uid}|${k}`;
    if (vivo && (primera || clave !== centrado)) {
      requestAnimationFrame(() => {
        const cur = vivo.querySelector('.tl-step.cur, .sthumb.cur') || vivo;
        if (primera) scroll.scrollTop = Math.max(0, vivo.offsetTop - scroll.clientHeight * 0.28);
        else {
          const b = scroll.getBoundingClientRect();
          const r = cur.getBoundingClientRect();
          if (r.top < b.top || r.bottom > b.bottom) cur.scrollIntoView({ block: 'nearest' });
        }
        cur.closest('.tl-thumbs')?.scrollTo({ left: Math.max(0, cur.offsetLeft - cur.parentElement.clientWidth / 2 + cur.clientWidth / 2) });
        primera = false;
      });
    }
    centrado = clave;
  }

  subscribe('order', pintar);
  subscribe('orders', pintar);
  subscribe('projection', pintar);
  subscribe('conexiones', pintar);

  return {
    el,
    titulo: 'Orden',
    mostrar() { forma = ''; pintar(); },
    // Intro sobre una fila o un paso del orden lo proyecta.
    tecla(ev) {
      const t = ev.target;
      if (ev.key !== 'Enter' || !t.matches?.('.tl-main, .tl-step, .sthumb[data-act="tlstep"]')) return false;
      ev.preventDefault();
      const step = t.dataset.i != null ? Number(t.dataset.i) : marcado?.id === t.dataset.id ? marcado.step : null;
      proyectar(t.dataset.id, step);
      return true;
    },
    // Desde Buscar: lo del orden solo se prepara aquí, nunca se proyecta desde allí (A-9).
    preparar(id) { marcado = { id, step: null }; forma = ''; pintar(); },
  };
}
