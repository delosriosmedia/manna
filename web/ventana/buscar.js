// «Buscar en todo» (Ctrl K) de la ventana principal: un <dialog> modal (el navegador encierra el foco, deja inerte lo de
// atrás y devuelve el foco al cerrar). Busca en las mismas fuentes que el de /control (SOURCES de
// projection/search.js: la Biblia y el himnario en el servidor, lo demás por el nombre en el estado) y, además, en el
// orden de hoy. Intro abre lo elegido en su módulo; Mayús+Intro lo proyecta; Ctrl+Intro (o su +) lo añade al final del orden.
// Lo del orden solo se prepara en el Orden: desde aquí nunca se proyecta (A-9). El velo cubre solo el panel del módulo: lo que
// está al aire sigue a la vista (A-22). Tiempo no tiene módulo en la ventana: su Intro lo proyecta (la fila lo dice).
import { action, state } from '/core/api.js';
import { guard, h, marked } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { SOURCES } from '/modules/projection/search.js';
import { ic, kindIco, say } from './piezas.js';

const PAUSA_MS = 150;
const fold = (t) => String(t || '').normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
// En qué módulo de la ventana se abre cada tipo; un himno o un medio queda elegido allí.
const MODULO = { verses: 'biblia', compare: 'biblia', song: 'himnario', lyrics: 'himnario', image: 'medios', video: 'medios', audio: 'medios', youtube: 'medios', slides: 'medios', text: 'textos', web: 'web' };

export function createBuscar({ abrir, preparar, irBiblia, irHimno, irMedio, irTexto, irSitio }) {
  const q = h('input', {
    id: 'q', name: 'buscar', placeholder: 'Busca una cita, un himno, un medio o algo del orden…', autocomplete: 'off',
    role: 'combobox', 'aria-expanded': 'true', 'aria-controls': 'res', 'aria-autocomplete': 'list', 'aria-label': 'Buscar en todo',
    oninput: () => { clearTimeout(espera); espera = setTimeout(buscar, PAUSA_MS); },
  });
  q.spellcheck = false;
  const res = h('div', { class: 'res', id: 'res', role: 'listbox', 'aria-label': 'Resultados' });
  const dlg = h('dialog', { id: 'buscar', 'aria-labelledby': 'buscar-t' },
    h('h1', { class: 'sr', id: 'buscar-t' }, 'Buscar en todo'),
    h('div', { class: 'field' }, ic('magnifying-glass'), q, h('kbd', {}, 'Esc')),
    res,
    h('div', { class: 'foot' }, h('span', {}, h('kbd', {}, '↑'), ' ', h('kbd', {}, '↓'), ' elegir'), h('span', {}, h('kbd', {}, 'Intro'), ' abrir en su módulo'), h('span', {}, h('kbd', {}, 'Mayús Intro'), ' proyectar'), h('span', {}, h('kbd', {}, 'Ctrl Intro'), ' o + añadir al orden')));
  dlg.setAttribute('closedby', 'any');
  document.body.append(dlg);
  // Se cierra también tocando fuera donde el navegador aún no lo hace solo (closedby).
  if (!('closedBy' in HTMLDialogElement.prototype)) {
    let fuera = false;
    const out = (e) => { const r = dlg.getBoundingClientRect(); return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom; };
    dlg.addEventListener('pointerdown', (e) => { fuera = out(e); });
    dlg.addEventListener('pointerup', (e) => { if (fuera && out(e)) dlg.close(); });
  }

  let espera = null;
  let pedida = 0;
  let mostrada = null; // la búsqueda cuyos resultados se ven
  let filas = [];
  let activa = 0;

  function delOrden(texto) {
    const palabras = fold(texto).split(/\s+/).filter(Boolean);
    return (state.order?.items || []).filter((i) => i.kind !== 'section' && palabras.every((w) => fold(i.title).includes(w))).slice(0, 4)
      .map((i) => ({ kind: i.kind, title: i.title, subtitle: `Orden de hoy · ${i.subtitle || ''}`.replace(/ · $/, ''), orden: i.id }));
  }
  async function buscar() {
    const texto = q.value.trim();
    const mia = ++pedida;
    let grupos;
    if (!texto) {
      const recientes = prefs.get('recientes', []).filter((r) => r?.ref?.book).slice(0, 4);
      const versionId = prefs.get('version') || state.bible?.versions?.[0]?.id;
      grupos = recientes.length && versionId ? [{ label: 'Biblia · recientes', results: recientes.map((r) => ({ kind: 'verses', data: { versionId, ref: r.ref }, title: r.reference, subtitle: 'Reciente' })) }] : [];
    } else if (texto.length < 2 && !/^\d$/.test(texto)) grupos = [];
    else {
      const orden = delOrden(texto);
      grupos = [...(orden.length ? [{ label: 'Orden de hoy · se abre en el Orden', results: orden }] : []),
        ...await Promise.all(SOURCES.map(async ([label, find]) => ({ label, results: await find(texto).catch(() => []) })))];
    }
    if (mia !== pedida) return;
    mostrada = texto;
    pintar(texto, grupos.filter((g) => g.results.length));
  }
  function pintar(texto, grupos) {
    filas = grupos.flatMap((g) => g.results);
    activa = Math.min(activa, Math.max(0, filas.length - 1));
    let i = -1;
    res.replaceChildren(...(filas.length ? grupos.map((g, gi) => h('div', { role: 'group', 'aria-labelledby': `rg-${gi}` },
      h('div', { class: 'rg', id: `rg-${gi}` }, g.label),
      ...g.results.map((r) => {
        i += 1;
        const n = i;
        return h('div', { class: 'ri', role: 'option', id: `ri-${n}`, 'aria-selected': String(n === activa), onclick: (e) => abrirResultado(n, e.shiftKey) },
          kindIco(r.kind),
          h('span', { class: 'tt' }, h('b', { class: 'ell' }, r.head || r.title),
            h('span', { class: 'ell' }, ...(r.text ? marked(r.text, r.marks) : [r.kind === 'clock' ? `${r.subtitle} · Intro lo proyecta` : r.subtitle || '']))),
          !r.orden && h('button', { type: 'button', class: 'rb sm ghost', tabIndex: -1, dataset: { act: 'mas' }, 'aria-label': `Añadir «${r.title}» al orden`, title: 'Añadir al final del orden · Ctrl Intro',
            onclick: (e) => { e.stopPropagation(); alOrden(n); } }, ic('list-plus')));
      })))
      : [h('div', { class: 'none' }, texto.length > 1 || /^\d$/.test(texto) ? `Nada con «${texto}». Prueba con una cita (jn 3 16), un número de himno o un título.` : 'Escribe una cita (jn 3 16), el número o unas palabras de un himno, o el nombre de un medio.')]));
    if (filas.length) q.setAttribute('aria-activedescendant', `ri-${activa}`); else q.removeAttribute('aria-activedescendant'); // (C-30)
  }
  function marcar(i) {
    activa = Math.max(0, Math.min(filas.length - 1, i));
    res.querySelectorAll('.ri').forEach((el, n) => el.setAttribute('aria-selected', String(n === activa)));
    if (filas.length) q.setAttribute('aria-activedescendant', `ri-${activa}`);
    res.querySelector(`#ri-${activa}`)?.scrollIntoView({ block: 'nearest' });
  }
  const alOrden = guard(async (i) => {
    const r = filas[i];
    if (!r || r.orden) return;
    await action('order.add', { kind: r.kind, data: r.data });
    const b = res.querySelector(`#ri-${i} [data-act="mas"]`);
    b?.replaceChildren(ic('check'));
    b?.setAttribute('title', 'Añadido al final del orden');
    say(`Añadido al final del orden: ${r.title}`);
  });
  function abrirResultado(i, ahora) {
    const r = filas[i];
    if (!r) return;
    cerrar();
    if (r.orden) { abrir('orden'); preparar(r.orden); return; }
    if (ahora || r.kind === 'clock') { guard(() => action('projection.show', { kind: r.kind, data: r.data, step: r.step ?? null }))(); return; }
    if (r.kind === 'verses') { abrir('biblia'); irBiblia(r.data.ref, r.data.versionId); return; }
    abrir(MODULO[r.kind] || 'orden');
    if ((r.kind === 'song' || r.kind === 'lyrics') && r.data?.number) irHimno(r.data.number);
    else if (MODULO[r.kind] === 'medios' && r.data?.id) irMedio(r.data.id);
    else if (r.kind === 'text') irTexto(r.data.id);
    else if (r.kind === 'web') irSitio(r.data.id);
  }
  q.addEventListener('keydown', async (e) => {
    if (e.isComposing) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); marcar(activa + (e.key === 'ArrowDown' ? 1 : -1)); }
    else if (e.key === 'Enter') {
      e.preventDefault();
      // Intro antes de que lleguen los resultados de lo último escrito: se esperan, para no abrir los de antes.
      if (q.value.trim() !== mostrada) { clearTimeout(espera); await buscar(); }
      if (e.ctrlKey || e.metaKey) alOrden(activa); else abrirResultado(activa, e.shiftKey);
    }
  });

  // inicial: la letra tecleada fuera de un campo (escribe y busca), que ya va en el campo.
  function abrirCapa(inicial = '') {
    if (dlg.open) return;
    // El velo y la capa, sobre el panel del módulo: lo que está al aire sigue a la vista.
    const panel = document.getElementById('r-panel').getBoundingClientRect();
    document.documentElement.style.setProperty('--dlg-cut', `${Math.round(panel.right + 8)}px`);
    document.documentElement.style.setProperty('--dlg-x', `${Math.max(12, Math.round(panel.left + (panel.width - Math.min(640, innerWidth - 48)) / 2))}px`);
    q.value = inicial;
    activa = 0;
    buscar();
    dlg.showModal();
    q.focus();
    q.setSelectionRange(inicial.length, inicial.length);
  }
  function cerrar() { if (dlg.open) dlg.close(); }
  return { abrir: abrirCapa, cerrar, abierto: () => dlg.open };
}
