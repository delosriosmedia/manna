// Módulo Tiempo de la ventana principal: la hora y los temporizadores y cronómetros (state.time). A un lado, la lista con la
// cuenta de cada uno en vivo (positionAt, por readout de time/kind.js); al otro, cómo se verá el elegido, dibujado con el
// tipo `clock` de verdad: estilo, tamaño, sitio y aspecto. Lo del aspecto lo recuerda este equipo (prefs, como /control) y va
// en el `data` al proyectarlo, añadirlo al orden o ponerlo en una capa. No suena nada aquí: el tictac y la alarma son de la
// pantalla que suena (time/sounds.js).
import { action, state, subscribe } from '/core/api.js';
import { layerButton } from '/core/capas.js';
import { dialog, guard, h, menu } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { createStage } from '/modules/projection/stage.js';
import { STYLE_NAMES, readout } from '/modules/time/kind.js';
import { crearPie, cortados, ic, marcaAire, repintar, say } from './piezas.js';
import { SITIOS } from './textos.js';

// Lo de siempre, como en el servidor (server/modules/time/clock.js).
const ASPECTO = {
  hora: { style: 'sencillo', size: 's', place: 'br', look: 'sutil', format: '12' },
  cuenta: { style: 'tarjeta', size: 'l', place: 'mc', look: 'normal' },
};
const OPCIONES = [
  ['style', 'Estilo', Object.entries(STYLE_NAMES)],
  ['size', 'Tamaño', [['s', 'Pequeño'], ['m', 'Mediano'], ['l', 'Grande']]],
  ['look', 'Aspecto', [['sutil', 'Sutil'], ['normal', 'Normal']]],
  ['format', 'Formato', [['12', '12 h'], ['24', '24 h']]], // solo la hora
];
const HORA = 'hora';
const TIPO = { timer: 'Temporizador', stopwatch: 'Cronómetro' };

// Corre ahora (un temporizador en cero ya no corre) y la cuenta como se ve: «4:32», «3:45 p. m.».
export const corre = (t) => Boolean(t.clock?.playing) && !readout({}, t).done;
export const cuentaDe = (item, t) => { const r = readout(item, t); return r.suffix ? `${r.text} ${r.suffix}` : r.text; };
const orden = guard((tipo, id, extra = {}) => action(tipo, { id, ...extra }));
// Los mandos de un temporizador o un cronómetro como entradas de menú: los de su fila aquí y los de su capa en la pila.
export const itemsReloj = (t) => [
  { label: corre(t) ? 'Pausar' : 'Empezar', icon: corre(t) ? 'pause' : 'play', onclick: () => orden(corre(t) ? 'time.pause' : 'time.start', t.id) },
  { label: 'Reiniciar', icon: 'arrow-counter-clockwise', onclick: () => orden('time.reset', t.id) },
  { label: 'Sumar 1 minuto', icon: 'plus', onclick: () => orden('time.adjust', t.id, { minutes: 1 }) },
  { label: 'Restar 1 minuto', icon: 'minus', onclick: () => orden('time.adjust', t.id, { minutes: -1 }) },
];

export function createTiempo({ abrir, can }) {
  const el = h('div', { class: 'modroot' });
  let elegido = HORA; // 'hora' o el id de un temporizador o cronómetro
  let foco = null;
  const timers = () => state.time?.timers || [];
  const timer = (id = elegido) => (id === HORA ? null : timers().find((t) => t.id === id) || null);
  const aspectoDe = (id) => ({ ...(id === HORA ? ASPECTO.hora : ASPECTO.cuenta), ...prefs.get(`tiempo.aspecto.${id}`, {}) });
  const cuenta = (id) => (id === HORA ? cuentaDe({ type: HORA, format: aspectoDe(HORA).format }, null) : cuentaDe({}, timer(id)));
  // Lo que se proyecta, se añade al orden o va en una capa: { kind, data, title }.
  const que = () => {
    const t = timer();
    if (elegido !== HORA && !t) return null;
    if (!t) return { kind: 'clock', data: { type: HORA, ...aspectoDe(HORA) }, title: 'Hora' };
    const { format, ...resto } = aspectoDe(t.id); // la hora es la única con formato
    return { kind: 'clock', data: { id: t.id, ...resto }, title: t.title };
  };

  const pantalla = h('div', { class: 'proj' });
  const vista = createStage(pantalla);
  const elegir = (id) => { elegido = id; pintar(); };
  const proyectar = guard(async () => { const it = que(); if (it) await action('projection.show', { kind: it.kind, data: it.data }); });
  function cambiar(patch) {
    prefs.set(`tiempo.aspecto.${elegido}`, { ...aspectoDe(elegido), ...patch });
    // Si ese reloj está en una capa, la capa toma solo lo que cambió, sin mostrarse si estaba oculta.
    const it = que();
    for (const s of state.layers?.slots || []) {
      if (s.kind === 'clock' && (s.data?.id || null) === (it.data.id || null)) action('layers.set', { n: s.n, kind: 'clock', data: { ...s.data, ...patch }, visible: s.visible }).catch(() => {});
    }
    pintar();
  }

  // ---- Crear, cambiar y eliminar ----
  function editar(tipo, t = null) {
    const esTemporizador = tipo === 'timer';
    const nombre = h('input', { id: 'tm-nombre', class: 'input', maxLength: 60, value: t?.title || '', placeholder: esTemporizador ? 'Por ejemplo, Anuncios' : 'Por ejemplo, Alabanza', 'aria-label': 'Nombre' });
    const total = t?.seconds ?? 5 * 60;
    const minutos = h('input', { id: 'tm-min', class: 'input num', type: 'number', min: 0, max: 1440, value: Math.floor(total / 60), 'aria-label': 'Minutos' });
    const segundos = h('input', { id: 'tm-seg', class: 'input num', type: 'number', min: 0, max: 59, value: total % 60, 'aria-label': 'Segundos' });
    let suena = t ? t.sound : true;
    const sonido = h('button', { type: 'button', class: 'sw', role: 'switch', 'aria-checked': String(suena), 'aria-label': 'Sonido en los últimos 10 segundos', onclick: () => { suena = !suena; sonido.setAttribute('aria-checked', String(suena)); } });
    const guardar = guard(async () => {
      const { id } = await action('time.save', { id: t?.id, type: tipo, title: nombre.value, seconds: Number(minutos.value || 0) * 60 + Number(segundos.value || 0), sound: suena });
      box.close();
      elegido = id;
      say(t ? 'Cambios guardados' : `${TIPO[tipo]} creado`);
      foco = `.prow[data-id="${CSS.escape(id)}"]`;
      pintar();
    });
    const box = dialog(t ? `Cambiar «${t.title}»` : `${TIPO[tipo]} nuevo`, h('div', { class: 'tfrm' },
      h('label', { class: 'lkrow' }, h('span', {}, 'Nombre'), nombre),
      esTemporizador && h('div', { class: 'lkrow' }, h('span', {}, 'Dura'), h('div', { class: 'row' }, minutos, 'min', segundos, 's')),
      esTemporizador && h('div', { class: 'row' }, sonido, h('span', { class: 'ps' }, 'Tictac en los últimos 10 segundos y una alarma suave al final')),
      !esTemporizador && h('p', { class: 'ps' }, 'Cuenta hacia arriba desde cero.')),
    h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { type: 'button', class: 'btn', onclick: () => box.close() }, 'Cancelar'),
      h('button', { type: 'button', class: 'btn primary', onclick: guardar }, 'Guardar')));
  }
  function eliminar(t) {
    const box = dialog('Eliminar', h('p', {}, `«${t.title}» se quitará de la lista. Si está en el orden del culto o en una capa, dejará de verse.`),
      h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { type: 'button', class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { type: 'button', class: 'btn danger', onclick: guard(async () => { await action('time.remove', { id: t.id }); box.close(); say('Eliminado'); }) }, 'Eliminar')));
  }

  // ---- La lista ----
  function fila(id) {
    const t = timer(id);
    const vivo = state.projection?.item?.kind === 'clock' ? state.projection.item.id || HORA : null;
    const tipo = t ? TIPO[t.type] : 'Del equipo principal';
    const icono = t ? (t.type === 'timer' ? 'hourglass-medium' : 'timer') : 'clock';
    return h('div', { class: 'prow-w' },
      h('button', { type: 'button', class: 'prow', dataset: { id }, 'aria-pressed': String(id === elegido), onclick: () => elegir(id), ondblclick: () => { elegir(id); proyectar(); } },
        h('span', { class: 'ico', dataset: { k: 'timer' }, 'aria-hidden': 'true' }, ic(icono)),
        h('span', { class: 'tt' }, h('b', { class: 'ell' }, t ? t.title : 'Hora'), vivo === id ? h('span', { class: 'tl2' }, marcaAire(), h('span', { class: 'ell' }, tipo)) : h('span', { class: 'ell' }, tipo)),
        h('span', { class: 'cnt', dataset: { cuenta: id } }, cuenta(id))),
      t && h('button', { type: 'button', class: 'rb sm x', tabIndex: -1, dataset: { act: 'reloj-play', id, corre: String(corre(t)) }, 'aria-label': `${corre(t) ? 'Pausar' : 'Empezar'}: ${t.title}`, title: corre(t) ? 'Pausar' : 'Empezar',
        onclick: () => orden(corre(t) ? 'time.pause' : 'time.start', id) }, ic(corre(t) ? 'pause' : 'play')),
      t && h('button', { type: 'button', class: 'rb sm ghost mas x', tabIndex: -1, dataset: { act: 'mas', id }, 'aria-label': `Opciones de ${t.title}`, 'aria-haspopup': 'menu',
        onclick: (ev) => menu(ev.currentTarget, [...itemsReloj(t), ...(can('time.edit') ? ['-', { label: 'Cambiar', icon: 'pencil-simple', onclick: () => editar(t.type, t) }, { label: 'Eliminar', icon: 'trash', onclick: () => eliminar(t) }] : [])]) }, ic('dots-three')));
  }

  // ---- El aspecto ----
  const opcion = ([clave, nombre, valores], a) => h('div', { class: 'lkrow' }, h('span', {}, nombre),
    h('div', { class: 'seg', role: 'group', 'aria-label': nombre, dataset: { roving: 'x' } },
      ...valores.map(([v, l]) => h('button', { type: 'button', dataset: { aspecto: `${clave}:${v}` }, 'aria-pressed': String(a[clave] === v), onclick: () => cambiar({ [clave]: v }) }, l))));
  function pintarVista() {
    const it = que();
    if (it && state.projection?.styles) vista.render({ mode: 'live', item: { kind: 'clock', uid: 0, ...it.data, type: timer()?.type ?? HORA, title: it.title }, styles: state.projection.styles });
  }

  const capa = can('layers.edit') && Object.assign(layerButton(que), { className: 'btn btn-line' });
  if (capa) capa.dataset.act = 'capa';
  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  function pintar() {
    if (elegido !== HORA && !timer()) elegido = HORA; // lo eliminaron
    const xs = timers();
    const a = aspectoDe(elegido);
    const it = que();
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Tiempo'), h('p', { class: 'ps' }, 'La hora, temporizadores y cronómetros')),
        can('time.edit') && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'nuevo' }, 'aria-haspopup': 'menu', onclick: (ev) => menu(ev.currentTarget, [
          { label: 'Temporizador nuevo', icon: 'hourglass-medium', note: 'cuenta atrás', onclick: () => editar('timer') },
          { label: 'Cronómetro nuevo', icon: 'timer', note: 'cuenta hacia arriba', onclick: () => editar('stopwatch') }]) }, ic('plus'), 'Nuevo')),
      h('div', { class: 'pbody fade', dataset: { sk: 'tiempo' } }, h('div', { class: 'split two tm' },
        h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Hora, temporizadores y cronómetros' },
          fila(HORA), ...xs.map((t) => fila(t.id)),
          !xs.length && h('div', { class: 'lempty' }, ic('timer'), h('b', {}, 'Aún no hay temporizadores ni cronómetros'), h('span', {}, can('time.edit') ? 'Crea uno con «Nuevo»: el temporizador cuenta hacia atrás y el cronómetro, hacia arriba.' : 'Los crea quien maneja el equipo principal.'))),
        h('div', { class: 'side-sticky ted' }, pantalla, h('div', { class: 'lk' },
          ...OPCIONES.filter(([k]) => k !== 'format' || elegido === HORA).map((o) => opcion(o, a)),
          h('div', { class: 'lkrow' }, h('span', {}, 'Dónde'), h('div', { class: 'sitios', role: 'group', 'aria-label': 'Dónde' },
            ...SITIOS.map(([v, l]) => h('button', { type: 'button', dataset: { aspecto: `place:${v}` }, 'aria-pressed': String(a.place === v), 'aria-label': l, title: l, onclick: () => cambiar({ place: v }) })))))))),
      pie({ titulo: it?.title || 'Hora', sub: timer() ? TIPO[timer().type] : `Hora del equipo principal · ${a.format} h`, pedido: it && { kind: it.kind, data: it.data }, proyectar: () => proyectar(), extra: [capa] }));
    pintarVista();
    cortados(el);
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }

  // La cuenta de cada fila, con el tiempo del servidor; si un temporizador llegó a cero, su botón cambia.
  setInterval(() => {
    if (!el.isConnected) return;
    for (const c of el.querySelectorAll('[data-cuenta]')) {
      c.textContent = cuenta(c.dataset.cuenta);
      const t = timer(c.dataset.cuenta);
      if (t && c.closest('.prow-w').querySelector('[data-act="reloj-play"]')?.dataset.corre !== String(corre(t))) pintar();
    }
  }, 250);
  subscribe('time', () => { if (el.isConnected) pintar(); });
  subscribe('projection', () => { if (el.isConnected) pintar(); });
  return {
    el,
    mostrar: pintar,
    // Lo que abre «Buscar en todo»: ese reloj, elegido y a la vista.
    ir(id) {
      elegido = id || HORA;
      pintar();
      requestAnimationFrame(() => el.querySelector(`.prow[data-id="${CSS.escape(elegido)}"]`)?.scrollIntoView({ block: 'center' }));
    },
    tecla(ev) {
      const fila = ev.target.matches?.('.prow');
      if (!fila) return false;
      // La tecla de menú (o Mayús+F10) abre el ⋯ de la fila: con el teclado es el camino a empezar, reiniciar y cambiar la hora.
      if (ev.key === 'ContextMenu' || (ev.key === 'F10' && ev.shiftKey)) {
        const mas = ev.target.parentElement.querySelector('.mas');
        if (!mas) return false;
        ev.preventDefault();
        mas.click();
        return true;
      }
      if (ev.key !== 'Enter') return false;
      ev.preventDefault();
      elegido = ev.target.dataset.id;
      pintar();
      proyectar();
      return true;
    },
  };
}
