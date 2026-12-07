// Lo que está al aire y su zona de mandos, en la ventana principal (/ventana). La vista es un escenario de verdad
// (createStage, el mismo dibujo que /proyeccion); sobre ella, al pasar el puntero, reproducir y pausar y el avance de lo
// que suena (los nodos de los mandos del tipo, que se mudan ahí).
// La zona (V5, prototipos/ui-rust/mandos-v5.html de la rama ui-prototipos) tiene dos partes:
// - Lo vivo, que cambia con el tipo y desaparece si no hay nada que mandar. Nada de lo que ya se ve en la vista ni en sus
//   mandos se repite: un pasaje se lee hacia atrás y hacia adelante, una presentación muestra la de antes y la de después,
//   un himno su letra para seguirla…
// - El bloque fijo, siempre a la derecha: el volumen vertical, Negro y Solo fondo, y la pila de capas.
// El orden solo se maneja en su módulo: pasar nunca salta a otro elemento del orden.
import { action, api, connectionId, state, stepAir, subscribe } from '/core/api.js';
import { alCambiar, efectivo, vigilarInterfaz } from '/core/ajustes-equipo.js';
import { dialog, guard, h, menu, pageZoom, toast } from '/core/dom.js';
import { kindOf, titleOf } from '/core/kinds.js';
import { createSender } from '/core/sender.js';
import { toggleMode } from '/modules/projection/controls.js';
import { createLiveControls } from '/modules/projection/live.js';
import { goToStep } from '/modules/projection/slot.js';
import { createStage, lightLayer, withOver } from '/modules/projection/stage.js';
import { readout } from '/modules/time/kind.js';
import { createBarra } from './barra.js';
import { ic, marcaAire, repintar, roving, say, tapado, unidad, vigilarTapas } from './piezas.js';
import { cuentaDe, itemsReloj } from './tiempo.js';

// Lo que se ve, como lo dice el diseño: «aire», «negro», «fondo», «off» (ninguna pantalla proyecta) o «nada». El rojo, solo con «aire».
export function modo(p = state.projection) {
  if (!p || (!p.item && p.mode !== 'black')) return 'nada';
  if (!((state.conexiones?.porRol?.proyeccion || 0) > 0)) return 'off';
  return p.mode === 'black' ? 'negro' : p.mode === 'clear' ? 'fondo' : 'aire';
}
// El elemento del orden de donde salió lo que está al aire (si salió de él).
const delOrden = (p = state.projection) => (p?.item?.source?.orderId ? (state.order?.items || []).find((i) => i.id === p.item.source.orderId) || null : null);
// Cuántos pasos tiene lo que está al aire y en cuál va.
function pasoActual(p = state.projection) {
  const item = p?.item;
  if (!item) return { n: 0, k: 0 };
  const o = delOrden(p);
  if (o) return { n: o.steps || 1, k: item.source.step ?? 0, entero: item.source.step == null && o.steps > 1 };
  // Fuera del orden, cada tipo dice su paso (de 1) con su propio campo: `number` es el de la diapositiva, pero en una letra es el del himno.
  const [n, i] = item.kind === 'text' ? [item.parts, item.part] : item.kind === 'lyrics' ? [item.pages, item.index] : [item.pages, item.number];
  return n > 1 ? { n, k: (i ?? 1) - 1 } : { n: 1, k: 0 };
}
// Se puede pasar: dentro del elemento del orden, o con lo que vino de fuera de él (su vecino: el versículo siguiente).
export function puedePasar(d, p = state.projection) {
  const item = p?.item;
  if (!item) return false;
  if (item.source?.orderId) {
    const { k, entero } = pasoActual(p);
    return d > 0 ? Boolean(p.next?.inside) : !entero && k > 0;
  }
  return d > 0 ? Boolean(p.next) && !p.next.end : true;
}
export const pasar = (d) => { if (puedePasar(d)) guard(() => stepAir(d))(); };
// El aviso del hueco del estado (Manna se actualizó, sin conexión, programas que faltan…): lo ponen ventana.js y Esc o su × lo
// quitan si se puede (cerrable; alCerrar le avisa a quien lo puso). Con `nota`, lo largo va sobre la vista.
export const aviso = {};

const SUENA = new Set(['song', 'video', 'audio', 'youtube']);
const enviar = guard((patch) => action('projection.control', patch));
// Lo que puede ir en una capa (lo mismo que ofrece «Poner aquí» en el módulo Capas de /control).
const PARA_CAPA = [
  () => [{ kind: 'clock', data: { type: 'hora' }, title: 'Hora', group: 'Tiempo', icon: 'clock' },
    ...(state.time?.timers || []).map((t) => ({ kind: 'clock', data: { id: t.id }, title: t.title, group: 'Tiempo', icon: t.type === 'timer' ? 'hourglass-medium' : 'timer' }))],
  () => (state.web?.pages || []).filter((p) => p.framable).map((p) => ({ kind: 'web', data: { id: p.id }, title: p.name, group: 'Páginas web', icon: 'globe' })),
  () => (state.texts?.list || []).filter((t) => t.style === 'fixed').map((t) => ({ kind: 'fixed', data: { id: t.id }, title: t.text.trim().split('\n')[0].slice(0, 60), group: 'Textos fijos', icon: 'push-pin' })),
];
const partesDe = (t) => t.replace(/\r\n?/g, '\n').split(/\n\s*\n/).map((p) => p.trim()).filter(Boolean);

// Lo pedido al servidor una vez: los versículos de un capítulo y la letra de un himno.
const PEDIDOS = new Map();
function pedido(url, listo) {
  let p = PEDIDOS.get(url);
  if (!p) {
    p = { data: undefined, listos: new Set() };
    PEDIDOS.set(url, p);
    api(url).then((r) => { p.data = r; p.listos.forEach((fn) => fn()); p.listos.clear(); }).catch(() => { p.data = null; p.listos.forEach((fn) => fn()); p.listos.clear(); });
  }
  if (p.data === undefined && listo) p.listos.add(listo);
  return p.data;
}

export function createAire({ isLocal, control = () => true }) {
  // ---- La vista ----
  const screen = h('div', { class: 'proj' });
  const stage = createStage(screen, { thumbnail: !isLocal, moving: !isLocal });
  if (isLocal) {
    // Como el escenario de /control: en un equipo justo, el fondo va ligero (Ajustes del equipo).
    vigilarInterfaz();
    stage.setLite(efectivo('fondo'));
    alCambiar(() => stage.setLite(efectivo('fondo')));
  }
  const nota = h('div', { class: 'air-note', hidden: true }, h('span', {}));
  // Encima de la vista, reproducir y pausar y el avance de lo que suena (ver «Los mandos sobre la vista»)
  const vmandos = h('div', { class: 'vmandos', role: 'group', 'aria-label': 'Reproducción', hidden: true });
  const vista = h('div', { class: 'air-view' }, screen, nota, vmandos);
  const arriba = createBarra({ isLocal, vista, stage, screen });
  vista.append(arriba.herramientas);
  const cabeza = h('header', { class: 'air-h' });
  const pie = h('div', { class: 'air-tip status' });
  const air = h('section', { class: 'panel air', id: 'r-air', dataset: { reg: 'air' }, 'aria-labelledby': 'air-t' }, cabeza, vista, pie);

  // ---- La zona de mandos ----
  // Los mandos de cada tipo (createLiveControls): los de un pasaje y los de una imagen se ven en lo vivo; los de lo que
  // suena se quedan guardados y solo se mudan a la vista reproducir y pausar y el avance.
  const zctl = h('div', { class: 'zctl' });
  createLiveControls(zctl);
  const guarda = h('div', { class: 'zguarda', hidden: true }, zctl);
  const vivo = h('div', { class: 'vivo', role: 'group', 'aria-label': 'Mandos de lo que sale' });
  const volw = h('div', { class: 'volw' });
  const teclas = h('div', { class: 'keys', role: 'group', 'aria-label': 'Pantalla' });
  const pila = h('div', { class: 'pile', role: 'group', 'aria-label': 'Capas, de la de encima a la de abajo', dataset: { roving: 'y' } });
  const fx = h('div', { class: 'fx' }, volw, h('div', { class: 'col' }, teclas, pila));
  const zona = h('section', { class: 'panel zona wide', id: 'r-zona', dataset: { reg: 'zona' }, 'aria-labelledby': 'zona-t' },
    h('h2', { class: 'sr', id: 'zona-t', tabIndex: -1, dataset: { home: '1' } }, 'Mandos de lo que está al aire'), vivo, fx, guarda);

  let compact = false;

  // ---- El aviso del hueco del estado (Manna se actualizó, sin conexión) ----
  let avisoActual = null; // { texto, boton?: { t, fn } }
  aviso.poner = (a) => { avisoActual = a; pintarAire(); };
  aviso.cerrar = () => { if (avisoActual?.cerrable) { avisoActual.alCerrar?.(); avisoActual = null; pintarAire(); } };

  // ---- Lo que está al aire ----
  function pildora(m) {
    const d = state.projection?.display || {};
    if (m === 'nada') return h('span', { class: 'st st-nada' }, 'Nada');
    if (m === 'off') return h('span', { class: 'st st-off' }, d.hasSecond ? 'Proyector apagado' : 'Sin proyector');
    if (m === 'negro') return h('span', { class: 'st st-negro' }, 'Negro');
    if (m === 'fondo') return h('span', { class: 'st st-fondo' }, 'Solo fondo');
    return h('span', { class: 'st st-aire' }, h('i', {}), 'Al aire');
  }
  const avisoNodo = () => h('div', { class: 'toast', role: 'status', title: avisoActual.ayuda || avisoActual.texto }, ic(avisoActual.icono || 'warning-circle'), h('span', { class: 'tx' }, avisoActual.texto),
    avisoActual.boton && h('button', { type: 'button', class: 'btn sm btn-ink', onclick: avisoActual.boton.fn }, avisoActual.boton.t),
    avisoActual.cerrable && h('button', { type: 'button', class: 'rb sm ghost', 'aria-label': 'Cerrar el aviso', onclick: () => aviso.cerrar() }, ic('x')));
  // Con un aviso, el hueco es suyo: solo la píldora de tareas queda a su lado, reducida a su icono.
  const estadoEquipos = () => (avisoActual ? [avisoNodo(), ...arriba.pildoras().filter((b) => b.dataset.act === 'tareas')] : arriba.pildoras());
  // Las píldoras se encogen (texto entero, texto corto, solo el icono) hasta dejarle al título su sitio: el de su texto o la
  // mitad de la fila, lo que sea menos. Nunca se cortan por la mitad.
  function ajustar() {
    const st = compact ? pie : cabeza.querySelector('.status');
    if (!st) return;
    const t = cabeza.querySelector('.air-t');
    const libre = compact ? pie.clientWidth
      : cabeza.clientWidth - cabeza.firstChild.offsetWidth - 24 - Math.min(cabeza.clientWidth / 2, Math.max(...[...t.children].map((c) => c.scrollWidth)));
    let nivel = st.querySelector('.toast') ? 2 : 0;
    for (; nivel < 2; nivel += 1) { st.dataset.nivel = nivel; if (st.scrollWidth <= libre) break; }
    st.dataset.nivel = nivel;
  }
  new ResizeObserver(ajustar).observe(cabeza);
  function subtitulo(p) {
    const item = p.item;
    if (!item) return state.order?.items?.length ? 'Proyecta desde el Orden o desde un módulo' : 'Proyecta desde un módulo';
    const { n, k, entero } = pasoActual(p);
    const que = entero ? `${kindOf(item.kind)?.label || 'Todo'} entero` : n > 1 ? `${unidad(item.kind)} ${k + 1} de ${n}` : kindOf(item.kind)?.label || '';
    return [que, item.source?.orderId ? 'del orden' : 'fuera del orden'].filter(Boolean).join(' · ');
  }
  function pintarAire() {
    const p = state.projection;
    if (!p) return;
    const m = modo(p);
    vista.dataset.on = m;
    air.className = `panel air${compact ? ' compact' : ''}`;
    repintar(cabeza, pildora(m),
      h('div', { class: 'air-t' }, h('h2', { class: 'ell', id: 'air-t' }, p.item ? titleOf(p.item) : 'Nada al aire'), h('span', { class: 'ell' }, subtitulo(p))),
      !compact && h('div', { class: 'status' }, ...estadoEquipos()));
    const d = p.display || {};
    const textos = { negro: 'La pantalla está en negro', fondo: 'Solo se ve el fondo', nada: 'Nada se proyecta',
      off: d.hasSecond ? 'El proyector está apagado: esto no se ve' : 'No hay segunda pantalla: nada se proyecta' };
    const dice = avisoActual?.nota || textos[m]; // un aviso largo (sin conexión) explica aquí qué revisar
    nota.hidden = !dice;
    nota.classList.toggle('off', m === 'off');
    nota.classList.toggle('top', Boolean(avisoActual?.nota));
    nota.firstChild.textContent = dice || '';
    pie.hidden = !compact;
    if (compact) repintar(pie, ...estadoEquipos());
    ajustar();
  }

  // ---- Lo vivo ----
  const liveDe = (item) => (state.live?.uid === item?.uid ? state.live.state || {} : {});
  // La marca de la fila que está al aire (o «Oculto» con Negro o Solo fondo), y las teclas de las de al lado.
  const pista = (d) => h('kbd', { title: d > 0 ? 'Flecha derecha' : 'Flecha izquierda' }, d > 0 ? '→' : '←');
  // Lleva a la vista las filas de antes que quepan (hasta dos), sin esconder la que está al aire ni la que sigue.
  let centrado = '';
  function centrar(lista, clave) {
    if (!lista || clave === centrado) return;
    centrado = clave;
    requestAnimationFrame(() => {
      const filas = [...lista.children];
      const k = filas.findIndex((f) => f.classList.contains('cur'));
      if (k < 0) { lista.scrollTop = 0; return; }
      const cur = filas[k];
      const top = lista.getBoundingClientRect().top + 4;
      const sigue = (filas[k + 1]?.offsetHeight || 0) + 8; // al menos la que sigue, entera
      const cand = [filas[k - 2], filas[k - 1], cur].find((c) => c && cur.getBoundingClientRect().bottom - c.getBoundingClientRect().top + sigue <= lista.clientHeight - 8);
      // Si la de antes no cabe entera, se asoma su final: siempre se ve que hay lectura hacia atrás (pedido del dueño).
      const asoma = (!cand || cand === cur) && filas[k - 1] ? 44 : 0;
      lista.scrollTop += (cand || cur).getBoundingClientRect().top - top - asoma;
    });
  }

  // Un pasaje (verses o compare): el capítulo entero, con lo de antes atenuado, lo que está al aire marcado y lo que sigue.
  function lectura(p) {
    const item = p.item;
    const data = item.source.data;
    const versionId = item.kind === 'compare' ? data.versions?.[0] : data.versionId;
    const ref = item.ref || data.ref;
    const cap = pedido(`/api/bible/${versionId}/chapter/${ref.book}/${ref.chapter}`, pintarZona);
    const versos = cap?.verses || item.verses || item.sides?.[0]?.verses || [];
    const o = delOrden(p);
    const rango = o?.data?.ref;
    const ir = guard((n) => {
      if (n === ref.verseEnd + 1 && puedePasar(1, p)) return stepAir(1);
      if (n === ref.verseStart - 1 && puedePasar(-1, p)) return stepAir(-1);
      // Dentro del elemento del orden, sigue en el orden; fuera de él, sale (como elegir otro versículo en la Biblia).
      if (o && rango && rango.book === ref.book && rango.chapter === ref.chapter && n >= rango.verseStart && n <= rango.verseEnd) return action('order.show', { id: o.id, step: n - rango.verseStart });
      const nuevo = { book: ref.book, chapter: ref.chapter, verseStart: n, verseEnd: n };
      const contenido = item.kind === 'compare' ? { kind: 'compare', data: { versions: data.versions, ref: nuevo, layout: liveDe(item).layout || data.layout } } : { kind: 'verses', data: { versionId, ref: nuevo } };
      return action('projection.show', contenido);
    });
    const filas = versos.map((v) => {
      const cur = v.n >= ref.verseStart && v.n <= ref.verseEnd;
      const cls = cur ? 'cur' : v.n < ref.verseStart ? 'prev' : 'next';
      const marca = cur ? (v.n === ref.verseStart ? marcaAire() : null)
        : v.n === ref.verseEnd + 1 && puedePasar(1, p) ? pista(1) : v.n === ref.verseStart - 1 && puedePasar(-1, p) ? pista(-1) : null;
      return h('button', { type: 'button', class: `lec ${cls}`, dataset: { n: String(v.n) }, 'aria-current': String(cur), onclick: () => ir(v.n) },
        h('span', { class: 'n' }, String(v.n)), h('span', { class: `x${cur ? ' ell' : ''}` }, v.text), marca);
    });
    const lista = h('div', { class: 'lista', dataset: { roving: 'y', sk: 'lectura' }, role: 'group', 'aria-label': `Versículos de ${item.reference?.replace(/:.*/, '') || 'el capítulo'}` },
      ...(filas.length ? filas : [h('p', { class: 'note' }, 'Cargando el capítulo…')]));
    zctl.classList.add('en-vivo');
    return { nodos: [zctl, lista], lista, clave: `${item.uid}|${ref.verseStart}|${cap ? 1 : 0}` };
  }

  // Un texto por partes: sus partes como una lectura, y «Todo junto».
  function partes(p) {
    const item = p.item;
    const id = item.source?.data?.id ?? item.id;
    const texto = (state.texts?.list || []).find((t) => t.id === id)?.text || '';
    const lista = partesDe(texto);
    const entero = item.source?.step == null && item.parts > 1;
    const k = entero ? -1 : (item.part || 1) - 1;
    const todo = guard(() => (item.source.orderId ? action('order.show', { id: item.source.orderId, step: null }) : action('projection.show', { kind: item.source.kind, data: item.source.data })));
    const filas = lista.map((t, i) => {
      const cur = i === k;
      const marca = cur ? marcaAire() : i === k + 1 && k >= 0 && puedePasar(1, p) ? pista(1) : i === k - 1 && puedePasar(-1, p) ? pista(-1) : null;
      return h('button', { type: 'button', class: `lec ${cur ? 'cur' : i < k ? 'prev' : 'next'}`, dataset: { n: String(i + 1) }, 'aria-current': String(cur), onclick: () => (i === k + 1 && k >= 0 ? guard(() => stepAir(1))() : goToStep(item, i)) },
        h('span', { class: 'n' }, String(i + 1)), h('span', { class: `x${cur ? ' ell' : ''}` }, t), marca);
    });
    const nodos = [];
    if (item.parts > 1) nodos.push(h('div', { class: 'vbar' }, h('button', { type: 'button', class: `btn ${entero ? 'btn-ink' : 'btn-soft'}`, dataset: { act: 'todo' }, 'aria-pressed': String(entero), onclick: todo }, ic('rows'), h('span', {}, 'Todo junto'))));
    const caja = h('div', { class: 'lista', dataset: { roving: 'y', sk: 'partes' }, role: 'group', 'aria-label': 'Partes del texto' }, ...filas);
    nodos.push(caja);
    return { nodos, lista: caja, clave: `${item.uid}|${k}` };
  }

  // Un himno: Cantado o Pista, y su letra para seguirla.
  function himno(p) {
    const item = p.item;
    const pistaAhora = liveDe(item).track || item.track;
    const letra = pedido(`/api/hymns/${item.number}`, pintarZona);
    const partesH = letra?.parts || [];
    const seg = h('div', { class: 'seg lg', role: 'group', 'aria-label': 'Qué suena' },
      ...[['vocal', 'Cantado', 'music-notes'], ['instrumental', 'Pista', 'waveform']].map(([id, t, g]) => h('button', {
        type: 'button', dataset: { track: id }, 'aria-pressed': String(id === pistaAhora), disabled: id === 'instrumental' && !item.instrumental,
        title: id === 'instrumental' && !item.instrumental ? 'Este himno no tiene pista instrumental en este equipo' : '', onclick: () => enviar({ track: id }),
      }, ic(g), t)));
    const lyr = partesH.length
      ? h('div', { class: 'lyrs', dataset: { sk: 'letra' }, 'aria-label': 'Letra' }, ...partesH.map((x, i) => h('div', { class: `stz${i === partesH.length - 1 ? ' last' : ''}` },
        h('span', { class: 'sn' }, x.label || String(i + 1)), h('p', {}, ...x.lines.flatMap((l, j) => (j ? [h('br'), l] : [l]))),
        i === partesH.length - 1 && partesH.length > 1 ? h('div', { class: 'tg' }, h('span', { class: 'tag' }, 'Última')) : null)))
      : h('p', { class: 'note lyr-no' }, letra === undefined ? 'Cargando la letra…' : 'La letra de este himno no está en la carpeta del himnario.');
    return { nodos: [seg, lyr] };
  }

  // Un video: sus subtítulos (si los tiene). Lo demás de lo que suena está sobre la vista.
  function subtitulos(item) {
    const lista = item.subtitles || [];
    if (!lista.length || item.kind === 'audio') return null;
    const ahora = liveDe(item).subtitles || false;
    return { nodos: [h('div', { class: 'tiles' }, h('div', { class: 'tile' }, h('div', { class: 'tl' }, ic('closed-captioning'), 'Subtítulos'),
      h('div', { class: 'seg', role: 'group', 'aria-label': 'Subtítulos' },
        h('button', { type: 'button', dataset: { subs: 'no' }, 'aria-pressed': String(!ahora), onclick: () => enviar({ subtitles: false }) }, 'No'),
        ...lista.map((s) => h('button', { type: 'button', dataset: { subs: s.lang }, 'aria-pressed': String(ahora === s.lang || (ahora === true && s === lista[0])), onclick: () => enviar({ subtitles: s.lang }) }, s.label || s.lang)))))] };
  }

  // Una presentación o Letras sin música: la de antes y la de después, grandes y del mismo tamaño. La actual es la de la vista.
  function diapositivas(p) {
    const item = p.item;
    const def = kindOf(item.kind);
    const paginas = def?.pagesOf?.(item) || [];
    const k = (item.kind === 'slides' ? item.number : item.index) - 1;
    const nombre = (i) => def?.stepLabel?.(item, i) || `Diapositiva ${i + 1}`;
    const corto = (i) => (i === 0 && item.kind === 'lyrics' ? 'Portada' : String(i + 1));
    const ir = guard((i) => (i === k - 1 && puedePasar(-1, p) ? stepAir(-1) : goToStep(item, i)));
    const lado = (i, d) => {
      const lab = d < 0 ? 'Antes' : 'Después';
      const hay = i >= 0 && i < paginas.length;
      return h('button', { type: 'button', class: 'sth', dataset: { dir: String(d) }, disabled: !hay, 'aria-label': hay ? `${lab}: ${nombre(i)}` : `${lab}: no hay`, onclick: () => hay && ir(i) },
        h('span', { class: 'th' }, hay ? h('img', { src: paginas[i].thumb, alt: '' }) : h('span', { class: 'vacia' }, d < 0 ? 'Es la primera' : 'Es la última'), h('span', { class: 'tchip' }, lab)),
        h('span', { class: 'side' }, ic(d < 0 ? 'caret-left' : 'caret-right'), h('b', { class: 'num' }, hay ? corto(i) : '—'), h('span', { class: 'lab' }, lab), h('kbd', {}, d < 0 ? '←' : '→')));
    };
    const todas = () => {
      const caja = dialog('Todas', h('div', { class: 'allg dlg' }, ...paginas.map((pg, i) => h('button', { type: 'button', class: i === k ? 'cur' : '', 'aria-label': nombre(i), onclick: () => { caja.close(); ir(i); } },
        h('img', { src: pg.thumb, alt: '', loading: 'lazy' }), h('span', { class: 'nn' }, corto(i))))));
    };
    return { nodos: [h('div', { class: 'sld' }, h('div', { class: 'sld-in' },
      lado(k - 1, -1),
      h('div', { class: 'mid' }, marcaAire(), ic('arrow-up'), h('span', { class: 'ell' }, `${corto(k)} · en la vista`), h('span', { class: 'grow' }),
        h('button', { type: 'button', class: 'btn btn-soft', dataset: { act: 'todas' }, onclick: todas }, ic('squares-four'), 'Todas')),
      lado(k + 1, 1),
      h('div', { class: 'allg', role: 'group', 'aria-label': 'Todas' }, ...paginas.map((pg, i) => h('button', { type: 'button', class: i === k ? 'cur' : '', dataset: { pagina: String(i) }, 'aria-label': nombre(i), 'aria-current': String(i === k), onclick: () => ir(i) },
        h('img', { src: pg.thumb, alt: '', loading: 'lazy' }), i === k ? h('span', { class: 'tchip' }, marcaAire()) : null, h('span', { class: 'nn' }, corto(i)))))))] };
  }

  // Una página web: pasar página con las flechas que le llegan, y lo que tapa su ventana.
  function pagina(item) {
    if (!(item.file || item.window)) return null;
    const encima = (state.layers?.slots || []).filter((s) => s.kind && s.visible);
    return { nodos: [
      item.window && encima.length ? h('div', { class: 'warn', role: 'status' }, ic('warning'), h('span', {}, `Su ventana tapa ${encima.map((s) => `«${s.title}»`).join(' y ')}.`),
        h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'ocultar' }, onclick: guard(() => Promise.all(encima.map((s) => action('layers.visible', { n: s.n, visible: false })))) }, 'Ocultar')) : null,
      h('div', { class: 'tiles dos' },
        h('button', { type: 'button', class: 'tbtn c', dataset: { key: 'ArrowLeft' }, onclick: () => enviar({ key: 'ArrowLeft' }) }, ic('caret-left'), h('span', { class: 't' }, h('b', {}, 'Página anterior'), h('span', {}, 'Le llega como ←'))),
        h('button', { type: 'button', class: 'tbtn c', dataset: { key: 'ArrowRight' }, onclick: () => enviar({ key: 'ArrowRight' }) }, ic('caret-right'), h('span', { class: 't' }, h('b', {}, 'Página siguiente'), h('span', {}, 'Le llega como →')))),
      h('p', { class: 'note' }, ic('hand-pointing'), item.window ? 'Lo demás, con el ratón del equipo principal.' : 'Pasa la página como las flechas del teclado.')] };
  }

  // La pestaña del Navegador que se comparte: cambiar de pestaña o dejar de compartir.
  function pestana() {
    const nav = state.navegador;
    if (!nav) return null;
    const otras = (nav.pestanas || []).filter((x) => x.id !== nav.compartida && x.url);
    const otra = (e) => menu(e.currentTarget, otras.map((x) => ({ label: x.titulo || x.url, icon: 'globe', onclick: guard(() => action('navegador.compartir', { id: x.id })) })));
    return { nodos: [h('div', { class: 'tiles' },
      h('button', { type: 'button', class: 'tbtn', dataset: { act: 'otra-pestana' }, disabled: !otras.length, title: otras.length ? '' : 'No hay otra pestaña abierta en el Navegador', onclick: otra },
        ic('screencast'), h('span', { class: 't' }, h('b', {}, 'Compartir otra pestaña'), h('span', {}, otras.length ? 'Una de las abiertas en el Navegador' : 'No hay otra abierta en el Navegador'))),
      h('button', { type: 'button', class: 'tbtn', dataset: { act: 'dejar-compartir' }, onclick: guard(() => action('navegador.dejarDeCompartir', {})) },
        ic('x'), h('span', { class: 't' }, h('b', {}, 'Dejar de compartir'), h('span', {}, 'Queda el fondo')))),
    h('p', { class: 'note' }, ic('devices'), 'Los celulares ven una tarjeta en su lugar.')] };
  }

  // Un temporizador o un cronómetro: pausar, reiniciar y ±1 min. La cuenta ya se ve en la vista. La hora no tiene mandos.
  function reloj(item) {
    const timer = item.id ? (state.time?.timers || []).find((t) => t.id === item.id) : null;
    if (!timer) return null;
    const corre = Boolean(timer.clock?.playing) && !readout(item, timer).done;
    const orden = (type, extra = {}) => guard(() => action(type, { id: item.id, ...extra }));
    return { nodos: [h('div', { class: 'tiles dos' },
      h('button', { type: 'button', class: 'tbtn c ink', dataset: { act: 'reloj' }, onclick: orden(corre ? 'time.pause' : 'time.start') }, ic(corre ? 'pause' : 'play'), h('span', { class: 't' }, h('b', {}, corre ? 'Pausar' : 'Empezar'))),
      h('button', { type: 'button', class: 'tbtn c', dataset: { act: 'reiniciar' }, onclick: orden('time.reset') }, ic('arrow-counter-clockwise'), h('span', { class: 't' }, h('b', {}, 'Reiniciar'))),
      h('button', { type: 'button', class: 'tbtn c', dataset: { act: 'menos' }, 'aria-label': 'Restar un minuto', onclick: orden('time.adjust', { minutes: -1 }) }, ic('minus'), h('span', { class: 't' }, h('b', {}, '1 min'))),
      h('button', { type: 'button', class: 'tbtn c', dataset: { act: 'mas' }, 'aria-label': 'Sumar un minuto', onclick: orden('time.adjust', { minutes: 1 }) }, ic('plus'), h('span', { class: 't' }, h('b', {}, '1 min')))),
    timer.type === 'timer' ? h('p', { class: 'note' }, ic('hourglass-medium'), 'Al llegar a cero se queda en 0:00.') : null] };
  }

  function vivoDe(p) {
    const item = p.item;
    if (!item) return null;
    zctl.classList.remove('en-vivo');
    switch (item.kind) {
      case 'verses': case 'compare': return lectura(p);
      case 'text': return item.parts > 1 ? partes(p) : null;
      case 'song': return himno(p);
      case 'video': case 'youtube': case 'audio': return subtitulos(item);
      case 'slides': case 'lyrics': return (kindOf(item.kind)?.pagesOf?.(item) || []).length > 1 ? diapositivas(p) : null;
      case 'image': zctl.classList.add('en-vivo'); return { nodos: [zctl] };
      case 'web': return pagina(item);
      case 'share': return pestana();
      case 'clock': return reloj(item);
      default: return null;
    }
  }
  function pintarZona() {
    const p = state.projection;
    if (!p) return;
    zona.className = `panel zona ${compact ? 'narrow' : 'wide'}`;
    zona.dataset.k = { compare: 'verses' }[p.item?.kind] || p.item?.kind || '';
    const v = vivoDe(p);
    zona.classList.toggle('sinvivo', !v);
    if (!zctl.classList.contains('en-vivo') && zctl.parentElement !== guarda) guarda.append(zctl);
    repintar(vivo, ...(v?.nodos || []));
    if (v?.lista) centrar(v.lista, v.clave);
    pintarBloque(p);
    pintarPila();
  }

  // ---- El bloque fijo: el volumen ----
  // Vertical, como el del iPhone: se llena de abajo arriba; se arrastra, con la rueda o con ↑ ↓; el altavoz silencia.
  let volAhora = null; // lo que se está pidiendo, mientras sale
  let antesDeSilencio = 1;
  const enviarVol = createSender(guard((patch) => action('projection.volume', patch)), { onIdle: () => { volAhora = null; pintarVolumen(); } });
  const pctBase = h('span', { class: 'pct' });
  const pctLleno = h('span', { class: 'pct' });
  const lleno = h('div', { class: 'lv fill' }, pctLleno);
  const barra = h('div', { class: 'vol', role: 'slider', tabIndex: 0, dataset: { act: 'volumen' }, 'aria-label': 'Volumen de Manna', 'aria-orientation': 'vertical', 'aria-valuemin': '0', 'aria-valuemax': '100', title: 'Volumen de Manna: arrastra, usa la rueda o ↑ ↓' },
    h('div', { class: 'lv' }, pctBase), lleno);
  const altavoz = h('button', { type: 'button', class: 'mute', dataset: { act: 'silencio' }, onclick: () => ponerVolumen(volumen() > 0 ? 0 : antesDeSilencio || 1) });
  volw.append(barra, altavoz);
  const volumen = () => volAhora ?? state.live?.volume ?? 1;
  function pintarVolumen() {
    const v = Math.round(volumen() * 100);
    const txt = v === 0 ? 'Silencio' : `${v} %`;
    for (const el of [pctBase, pctLleno]) el.textContent = txt;
    barra.classList.toggle('mudo', v === 0);
    barra.style.setProperty('--cut', `${100 - v}%`);
    barra.setAttribute('aria-valuenow', String(v));
    barra.setAttribute('aria-valuetext', txt);
    altavoz.replaceChildren(ic(v === 0 ? 'speaker-x' : v < 40 ? 'speaker-low' : 'speaker-high'));
    altavoz.classList.toggle('inv', v > 16);
    altavoz.setAttribute('aria-label', v === 0 ? 'Quitar el silencio' : 'Silenciar');
    altavoz.title = altavoz.getAttribute('aria-label');
    altavoz.setAttribute('aria-pressed', String(v === 0));
  }
  function ponerVolumen(v) {
    const x = Math.round(Math.max(0, Math.min(1, v)) * 100) / 100;
    if (x > 0) antesDeSilencio = x;
    volAhora = x;
    pintarVolumen();
    enviarVol.push({ volume: x });
  }
  barra.addEventListener('pointerdown', (e) => {
    const poner = (ev) => { const r = barra.getBoundingClientRect(); ponerVolumen((r.bottom - ev.clientY) / r.height); };
    poner(e);
    barra.onpointermove = poner;
    barra.focus({ preventScroll: true });
    // Un puntero que no es de verdad (clic simulado, teclado de accesibilidad) no se puede capturar y lanza: el clic ya valió.
    try { barra.setPointerCapture(e.pointerId); } catch { /* sin captura, el arrastre sigue mientras el puntero esté sobre la barra */ }
  });
  const soltar = () => { barra.onpointermove = null; };
  barra.addEventListener('pointerup', soltar);
  barra.addEventListener('pointercancel', soltar);
  volw.addEventListener('wheel', (e) => { e.preventDefault(); ponerVolumen(volumen() + (e.deltaY < 0 ? 0.02 : -0.02)); }, { passive: false });
  barra.addEventListener('keydown', (e) => {
    const d = { ArrowUp: 0.05, ArrowRight: 0.05, ArrowDown: -0.05, ArrowLeft: -0.05, PageUp: 0.1, PageDown: -0.1, Home: -1, End: 1 }[e.key];
    if (d === undefined) return;
    e.preventDefault();
    e.stopPropagation(); // ← → aquí mueven el volumen, no pasan lo que está al aire
    ponerVolumen(volumen() + d);
  });

  // ---- Negro y Solo fondo ----
  const negro = h('button', { type: 'button', class: 'key', dataset: { mode: 'black' }, 'aria-keyshortcuts': 'Shift+B', title: 'Negro · Mayús+B: la pantalla en negro; las capas siguen encima', onclick: () => toggleMode('black') },
    h('span', { class: 'l1' }, ic('pantalla-negra'), h('b', {}, 'Negro')), h('span', { class: 'ex' }), h('kbd', {}, 'Mayús B'));
  const fondo = h('button', { type: 'button', class: 'key', dataset: { mode: 'clear' }, 'aria-keyshortcuts': 'Shift+C', title: 'Solo fondo · Mayús+C: quita lo que está al aire y deja el fondo', onclick: () => toggleMode('clear') },
    h('span', { class: 'l1' }, ic('selection-background'), h('b', {}, 'Solo fondo')), h('span', { class: 'ex' }), h('kbd', {}, 'Mayús C'));
  teclas.append(negro, fondo);
  function pintarBloque(p) {
    for (const [b, mode, ex] of [[negro, 'black', 'Apaga la imagen'], [fondo, 'clear', 'Oculta el contenido']]) {
      const on = p.mode === mode && (mode === 'black' || Boolean(p.item));
      b.setAttribute('aria-pressed', String(on));
      b.disabled = mode === 'clear' && !p.item;
      b.querySelector('.ex').textContent = on ? 'Activo · toca para volver' : ex;
    }
  }

  // ---- Las capas: una pila en el orden en que se ven, la 4 arriba; al fondo, lo que está al aire ----
  const poner = (boton, n) => {
    const opciones = PARA_CAPA.flatMap((f) => f());
    if (!opciones.length) { toast('Aún no hay nada que pueda ir en una capa: un reloj, una página web o un texto fijo.'); return; }
    menu(boton, opciones.map((it) => ({ label: it.title, icon: it.icon, note: it.group, onclick: guard(() => action('layers.set', { n, kind: it.kind, data: it.data })) })));
  };
  // El ⋯ de cada capa con algo: lo de su reloj (si es un temporizador o un cronómetro), poner otra cosa, recargar (solo una
  // página web) y quitar, que pregunta antes si está a la vista.
  const capaDe = (n) => (state.layers?.slots || []).find((x) => x.n === n);
  const relojDe = (s) => (s.kind === 'clock' && s.data?.id ? (state.time?.timers || []).find((t) => t.id === s.data.id) || null : null);
  function quitar(n) {
    const quita = guard(() => action('layers.clear', { n }));
    if (!capaDe(n)?.visible) return quita();
    const box = dialog(`Quitar la capa ${n}`, h('p', {}, `«${capaDe(n).title}» está a la vista: al quitarla dejará de verse en la pantalla.`),
      h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { type: 'button', class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { type: 'button', class: 'btn danger', dataset: { act: 'quitar-capa' }, onclick: async () => { await quita(); box.close(); } }, 'Quitar')));
  }
  const opcionesCapa = (boton, s) => menu(boton, [
    ...(relojDe(s) ? [...itemsReloj(relojDe(s)), '-'] : []),
    { label: 'Poner otra cosa', icon: 'stack', onclick: () => poner(pila.querySelector(`[data-act="capa-mas"][data-capa="${s.n}"]`) || boton, s.n) },
    s.kind === 'web' && { label: 'Recargar', icon: 'arrow-clockwise', note: 'la carga otra vez desde el principio', onclick: guard(() => action('layers.reload', { n: s.n })) },
    '-',
    { label: 'Quitar', icon: 'trash', onclick: () => quitar(s.n) },
  ]);
  const cuentaCapa = (s) => cuentaDe(s.data?.id ? {} : { type: 'hora', format: s.data?.format }, relojDe(s));
  function pintarPila() {
    const p = state.projection || {};
    const slots = [...(state.layers?.slots || [])].sort((a, b) => b.n - a.n);
    const titulo = p.item ? titleOf(p.item) : '';
    const base = p.mode === 'black' ? [ic('pantalla-negra'), h('span', { class: 'ell' }, 'Negro ', h('em', {}, `· tapa ${p.item ? titulo : 'todo'}`))]
      : p.mode === 'clear' && p.item ? [ic('selection-background'), h('span', { class: 'ell' }, 'Solo fondo ', h('em', {}, `· sin ${titulo}`))]
        : !p.item ? [ic('selection-background'), h('span', { class: 'ell' }, 'Nada al aire ', h('em', {}, '· se ve el fondo'))]
          : [h('span', { class: modo(p) === 'aire' ? 'dot' : 'dot off', 'aria-hidden': 'true' }), h('span', { class: 'ell' }, 'Al aire ', h('em', {}, `· ${titulo}`))];
    // Lo que no anda se dice con texto, no solo con color: una página que espera a que su dirección conteste, o algo que ya no está.
    // [lo que cabe en la fila, lo entero para su ayuda y el lector de pantalla]
    const aviso = (s) => (!s.content ? ['Pon otra', 'Ya no está: pon otra cosa'] : s.ready === false ? ['Esperando', 'Esperando a que la página conteste'] : null);
    repintar(pila, ...slots.map((s) => h('div', { class: 'lw', dataset: { n: String(s.n) } }, s.kind
      ? [h('button', {
        type: 'button', class: 'lay', role: 'switch', 'aria-checked': String(Boolean(s.visible)), dataset: { capa: String(s.n) },
        'aria-label': `Capa ${s.n}${s.n === 4 ? ', encima de todo' : ''}: ${s.title}${aviso(s) ? `. ${aviso(s)[1]}` : ''}`,
        title: `Capa ${s.n}: ${s.title}. ${aviso(s) ? `${aviso(s)[1]}. ` : ''}${s.visible ? 'A la vista: un toque la apaga' : 'Apagada: un toque la enciende'}`,
        onclick: guard(() => action('layers.visible', { n: s.n, visible: !s.visible })),
      }, h('span', { class: 'n' }, String(s.n)),
      h('span', { class: 'lb' }, h('b', {}, s.title),
        aviso(s) ? h('small', { class: 'si aviso' }, ic('warning'), aviso(s)[0])
          : s.kind === 'clock' ? h('small', { class: 'si', dataset: { cuenta: String(s.n) } }, cuentaCapa(s))
            : h('small', {}, kindOf(s.kind)?.label || '')),
      h('span', { class: 'swt', 'aria-hidden': 'true' }, s.visible ? 'Se ve' : 'Oculta'), h('span', { class: 'sw', 'aria-hidden': 'true' })),
      h('button', { type: 'button', class: 'rb sm ghost lay-mas x', tabIndex: -1, dataset: { act: 'capa-mas', capa: String(s.n) }, 'aria-haspopup': 'menu', 'aria-label': `Opciones de la capa ${s.n}: ${s.title}`, title: 'Más: otra cosa, recargar, quitar', onclick: (ev) => opcionesCapa(ev.currentTarget, s) }, ic('dots-three'))]
      : h('button', { type: 'button', class: 'lay empty', dataset: { capa: String(s.n), act: 'poner' }, 'aria-haspopup': 'menu', 'aria-label': `Capa ${s.n}: vacía. Poner algo`, title: `Capa ${s.n}: vacía. Un toque para poner algo`, onclick: (e) => poner(e.currentTarget, s.n) },
        h('span', { class: 'n' }, String(s.n)), h('span', { class: 'lb' }, h('b', {}, 'Vacía · poner algo'), h('small', {}, 'Un reloj, un texto fijo, una página…')), h('span', { class: 'add' }, ic('plus'))))),
    h('div', { class: 'base', role: 'note', 'aria-label': 'Debajo de todas las capas' }, ...base));
    roving(fx);
  }
  // La tecla de menú (o Mayús+F10) abre el ⋯ de la capa con el foco: el ⋯ no es una parada de Tab (una por lista).
  pila.addEventListener('keydown', (ev) => {
    const mas = (ev.key === 'ContextMenu' || (ev.key === 'F10' && ev.shiftKey)) && ev.target.closest?.('.lw')?.querySelector('.lay-mas');
    if (mas) { ev.preventDefault(); mas.click(); }
  });
  // La cuenta de los relojes que están en una capa, con el reloj del servidor y no contando aquí.
  setInterval(() => { for (const c of pila.querySelectorAll('[data-cuenta]')) { const s = capaDe(Number(c.dataset.cuenta)); if (s) c.textContent = cuentaCapa(s); } }, 250);

  // ---- Los mandos sobre la vista: reproducir y pausar y el avance de lo que suena (video, YouTube, audio, himno) ----
  // Son los nodos de clipControls (projection/clip.js), que los sigue gobernando: se mudan de sus mandos a la vista, no se
  // copian. Lo demás de esos mandos (el principio, ±10 s, el volumen) no se muestra: la barra ya lo hace y el volumen es el fijo.
  function mudar() {
    const fila = zctl.querySelector('.clip-jump')?.parentElement; // la fila de reproducir, con −10 y +10
    if (!fila) { vmandos.replaceChildren(); vmandos.hidden = true; return; }
    const boton = fila.querySelector(':scope > .btn.grow');
    const barraAv = zctl.querySelector('.clip-seek');
    if (boton && barraAv) vmandos.replaceChildren(boton, barraAv); // si no, ya se mudaron
    vmandos.hidden = false;
  }
  // Salen al mover el puntero sobre la vista y se van al salir de ella. Un clic en la vista (fuera de ellos) los esconde
  // sin tocar lo que está al aire, y siguen escondidos mientras el puntero no se mueva. Con el foco dentro se ven (CSS).
  let clicEn = null; // dónde fue el clic que los escondió
  const verMandos = (si) => { vista.dataset.mandos = si ? '1' : ''; colocarEspejo(); };
  vista.addEventListener('pointermove', (ev) => {
    if (ev.pointerType === 'touch') return;
    if (clicEn && Math.hypot(ev.clientX - clicEn.x, ev.clientY - clicEn.y) < 4) return; // el temblor del clic no cuenta
    clicEn = null;
    verMandos(true);
  });
  vista.addEventListener('pointerleave', (ev) => {
    if (ev.pointerType === 'touch') return;
    // Arrastrando el avance hasta fuera de la vista, se van al soltar.
    if (ev.buttons) addEventListener('pointerup', () => { if (!vista.matches(':hover')) verMandos(false); }, { once: true });
    else verMandos(false);
  });
  vista.addEventListener('click', (ev) => {
    if (vmandos.contains(ev.target)) return;
    // Con el dedo no hay puntero que se mueva: un toque los muestra y otro los esconde.
    const esconder = ev.pointerType !== 'touch' || vista.dataset.mandos === '1';
    clicEn = esconder ? { x: ev.clientX, y: ev.clientY } : null;
    verMandos(!esconder);
  });

  // ---- El espejo (V9) ----
  // Con la pestaña compartida al aire, la app la tiene en la ventana de proyección y pinta encima de la vista lo mismo que
  // sale: le decimos dónde con navegador.espejo { x, y, ancho, alto } (píxeles CSS de la ventana entera, como el hueco del
  // Navegador), o null para esconderlo. La app lo pinta encima de la página, así que se esconde mientras algo de la página
  // caiga encima (tapado), fuera de la pestaña Control, con Negro o Solo fondo y si lo al aire no es esa pestaña. Los mandos
  // que salen sobre la vista al pasar el puntero quedan libres: mientras se ven, el espejo termina encima de ellos. Debajo
  // queda la tarjeta de share.js, que dice por qué si la app no pudo (espejoFallo).
  let espejo = 'null'; // lo último mandado
  function colocarEspejo() {
    const n = state.navegador;
    if (!n?.disponible) return; // sin la app no se manda nada: el servidor diría 409
    const p = state.projection;
    let datos = null;
    if (control() && vista.isConnected && p?.mode === 'live' && p.item?.kind === 'share' && p.item.id === n.compartida && !tapado()) {
      const r = vista.getBoundingClientRect();
      const mandosVisibles = !vmandos.hidden && (vista.dataset.mandos === '1' || vmandos.matches(':has(:focus-visible)'));
      const alto = mandosVisibles ? vmandos.getBoundingClientRect().top - r.top - 6 : r.height;
      const z = pageZoom(); // con la interfaz ampliada, el sitio crece con ella
      if (r.width > 0 && alto > 0) datos = { x: Math.round(r.left * z), y: Math.round(r.top * z), ancho: Math.round(r.width * z), alto: Math.round(alto * z) };
    }
    const quiero = JSON.stringify(datos);
    if (quiero === espejo) return;
    espejo = quiero;
    action('navegador.espejo', datos).catch(() => { espejo = ''; }); // si falla, se intenta en el próximo cambio
  }
  new ResizeObserver(() => colocarEspejo()).observe(vista);
  addEventListener('resize', () => colocarEspejo());
  vigilarTapas(() => colocarEspejo());

  // ---- Al día ----
  const pintarCapasVista = () => stage.setLayers(withOver((state.layers?.slots || []).map(lightLayer(isLocal)), state.projection));
  let antes = null;
  subscribe('projection', (p) => {
    stage.render(p);
    pintarCapasVista();
    pintarAire();
    pintarZona();
    mudar(); // después de createLiveControls, que se suscribió antes y ya montó los mandos del tipo
    arriba.pintar();
    colocarEspejo();
    // Lo que sale al aire se dice al lector de pantalla.
    const ahora = p.item ? `${p.item.uid}|${p.item.source?.step}` : '';
    if (antes !== null && ahora !== antes && p.item) say(`Al aire: ${titleOf(p.item)}`);
    antes = ahora;
  });
  subscribe('live', (l) => {
    stage.setLive(l);
    if (!enviarVol.busy) { volAhora = null; pintarVolumen(); }
    const kind = state.projection?.item?.kind;
    if (kind && kind !== 'image') pintarZona(); // la imagen se gobierna sola (pictureControls)
    arriba.pintar(); // «Mover» solo se ofrece con lo que se acerca
  });
  subscribe('pointer', (pt) => stage.setPointer(pt));
  subscribe('jobs', () => pintarAire()); // la píldora de tareas aparece y desaparece con ellas
  subscribe('layers', () => { pintarCapasVista(); pintarPila(); if (state.projection?.item?.kind === 'web') pintarZona(); });
  subscribe('conexiones', ({ sonido }) => { stage.setSound(Boolean(sonido) && sonido === connectionId()); pintarAire(); pintarZona(); });
  subscribe('order', () => pintarZona());
  subscribe('texts', () => { if (state.projection?.item?.kind === 'text') pintarZona(); });
  subscribe('time', () => { if (state.projection?.item?.kind === 'clock') pintarZona(); });
  subscribe('navegador', () => { if (state.projection?.item?.kind === 'share') pintarZona(); colocarEspejo(); });
  pintarVolumen();

  return {
    air,
    zona,
    setCompact(on) { compact = on; pintarAire(); pintarZona(); },
    apagarHerramienta: arriba.apagar,
    colocarEspejo,
  };
}
