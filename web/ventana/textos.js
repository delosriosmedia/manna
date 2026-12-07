// Módulo Textos de la ventana principal: mensajes, citas y el texto fijo (state.texts). A un lado, los guardados; al
// otro, el elegido (o uno nuevo) para escribirlo, con su vista como saldrá. Se guarda con «Guardar» (texts.save), y también
// al proyectarlo, al añadirlo al orden o al ponerlo en una capa, para no perder lo escrito. El texto fijo no se proyecta
// ni va al orden: va en una capa (chooseLayer), con su aspecto (letra, tamaño, sitio, recuadro y movimiento).
import { action, state, subscribe } from '/core/api.js';
import { chooseLayer } from '/core/capas.js';
import { dialog, guard, h, menu } from '/core/dom.js';
import { whenLabel } from '/core/time.js';
import { createStage } from '/modules/projection/stage.js';
import { crearPie, cortados, ic, kindIco, marcaAire, repintar, say } from './piezas.js';

const MAX_TEXTO = 4000;
const MAX_AUTOR = 80;
// Como en el servidor: una línea en blanco pasa a otra pantalla.
const partesDe = (t) => t.replace(/\r\n?/g, '\n').split(/\n\s*\n/).map((p) => p.trim()).filter(Boolean);
const primera = (t) => t.trim().split('\n')[0].slice(0, 60);
const ESTILOS = [['normal', 'Texto', 'text-aa'], ['quote', 'Cita', 'quotes'], ['fixed', 'Fijo', 'push-pin']];
// El aspecto del texto fijo, como en /control (server: texts/text.js).
const ASPECTO = { font: 'sora', size: 'm', place: 'bc', box: 'pill', motion: 'still', speed: 'normal' };
const OPCIONES = [
  ['font', 'Letra', [['sora', 'Sora'], ['atkinson', 'Atkinson'], ['lexend', 'Lexend'], ['merriweather', 'Merriweather']]],
  ['size', 'Tamaño', [['xs', 'XS'], ['s', 'S'], ['m', 'M'], ['l', 'L'], ['xl', 'XL'], ['xxl', 'XXL']]],
  ['box', 'Recuadro', [['none', 'Sin recuadro'], ['stripe', 'Franja'], ['pill', 'Píldora']]],
  ['motion', 'Movimiento', [['still', 'Quieto'], ['scroll', 'Pasando']]],
  ['speed', 'Velocidad', [['slow', 'Lento'], ['normal', 'Normal'], ['fast', 'Rápido']]],
];
export const SITIOS = [['tl', 'Arriba a la izquierda'], ['tc', 'Arriba en el centro'], ['tr', 'Arriba a la derecha'], ['ml', 'En medio a la izquierda'], ['mc', 'En el centro'],
  ['mr', 'En medio a la derecha'], ['bl', 'Abajo a la izquierda'], ['bc', 'Abajo en el centro'], ['br', 'Abajo a la derecha']];

export function createTextos({ abrir, can }) {
  const el = h('div', { class: 'modroot' });
  let elegido = null; // id; null con «nuevo» o sin nada
  let nuevo = false;
  let estilo = 'normal';
  let aspecto = { ...ASPECTO };
  let base = { text: '', style: 'normal', author: '', look: { ...ASPECTO } };
  let foco = null;
  const textos = () => state.texts?.list || [];
  const actual = () => textos().find((t) => t.id === elegido) || null;

  const area = h('textarea', { id: 't-texto', class: 'input', rows: 6, maxLength: MAX_TEXTO, placeholder: 'Escribe aquí el mensaje. Una línea en blanco pasa a otra pantalla.', 'aria-label': 'Texto', oninput: () => pintarVista() });
  const autor = h('input', { id: 't-autor', class: 'input', maxLength: MAX_AUTOR, placeholder: 'Autor de la cita', 'aria-label': 'Autor', oninput: () => pintarVista() });
  const pantalla = h('div', { class: 'proj' });
  const vista = createStage(pantalla, { thumbnail: true });

  const borrador = () => ({ text: area.value.trim(), style: estilo, author: estilo === 'quote' ? autor.value.trim() : '', look: estilo === 'fixed' ? aspecto : ASPECTO });
  const sucio = () => { const a = borrador(); return a.text !== base.text || a.style !== base.style || a.author !== base.author || JSON.stringify(a.look) !== JSON.stringify(base.look || ASPECTO); };
  // Guarda si hace falta y da el id (null si no hay nada escrito).
  async function guardar(callado = false) {
    if (!area.value.trim()) { area.focus(); return null; }
    if (!sucio() && elegido) return elegido;
    const { id } = await action('texts.save', { id: elegido || undefined, style: estilo, text: area.value, author: autor.value, look: aspecto });
    elegido = id;
    nuevo = false;
    base = borrador();
    if (!callado) say('Texto guardado');
    pintar();
    return id;
  }
  function llenar() {
    const t = actual();
    base = { text: t?.text || '', style: t?.style || 'normal', author: t?.author || '', look: { ...ASPECTO, ...(t?.look || {}) } };
    area.value = base.text;
    autor.value = base.author;
    estilo = base.style;
    aspecto = { ...base.look };
  }
  // Antes de pasar a otro, se guarda lo escrito.
  const pasar = guard(async (fn) => {
    if (can('texts.edit') && sucio() && area.value.trim()) await guardar(true);
    fn();
    llenar();
    pintar();
  });
  const elegir = (id) => pasar(() => { elegido = id; nuevo = false; foco = '#t-texto'; });
  const crear = () => pasar(() => { elegido = null; nuevo = true; foco = '#t-texto'; });

  const proyectar = guard(async () => {
    const id = await guardar(true);
    if (id) await action('projection.show', { kind: 'text', data: { id }, step: partesDe(area.value).length > 1 ? 0 : null });
  });
  const aCapa = guard(async (boton) => {
    const id = await guardar(true);
    if (id) chooseLayer(boton, { kind: 'fixed', data: { id }, title: primera(area.value) });
  });
  function eliminar(t) {
    const box = dialog('Eliminar el texto', h('p', {}, `«${primera(t.text)}» se quitará de la lista. Si está en el orden del culto, ese elemento dejará de poder proyectarse.`),
      h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { class: 'btn danger', onclick: guard(async () => {
          await action('texts.remove', { id: t.id });
          if (elegido === t.id) { elegido = null; llenar(); }
          box.close();
          say('Texto eliminado');
          pintar();
        }) }, 'Eliminar')));
  }

  // La vista como saldrá: el texto (su primera parte) o el texto fijo con su aspecto, sobre el fondo de Ajustes.
  function pintarVista() {
    const t = area.value.trim() || 'Así se verá tu texto';
    const item = estilo === 'fixed' ? { kind: 'fixed', uid: 0, text: t, look: aspecto }
      : { kind: 'text', uid: 0, id: 'vista', text: partesDe(t)[0] || t, style: estilo, author: autor.value.trim(), part: 1, parts: Math.max(1, partesDe(t).length), title: primera(t) };
    vista.render({ mode: 'live', item, styles: state.projection?.styles || {} });
    const guardado = el.querySelector('[data-act="guardar"]');
    if (guardado) guardado.disabled = !sucio();
    const partes = el.querySelector('.txtprev');
    if (partes && estilo !== 'fixed') {
      const ps = partesDe(area.value);
      partes.replaceChildren(...(ps.length ? ps : ['']).map((p, i) => h('p', {}, ps.length > 1 ? h('span', { class: 'num pn' }, String(i + 1)) : null, p || h('span', { class: 'ps' }, 'Escribe el texto arriba.'))),
        h('small', {}, ps.length > 1 ? `${ps.length} partes: cada una es un paso al proyectarlo.` : 'Una línea en blanco lo parte en pantallas.'));
    }
  }

  function editor() {
    const t = actual();
    if (!t && !nuevo) return h('div', { class: 'side-sticky' }, h('p', { class: 'ps', style: 'padding:4px 2px 0' }, 'Elige un texto para verlo y cambiarlo aquí, o empieza uno con «Nuevo».'));
    const fijo = estilo === 'fixed';
    const fila = ([clave, nombre, opciones]) => h('div', { class: 'lkrow' }, h('span', {}, nombre),
      h('div', { class: 'seg', role: 'group', 'aria-label': nombre, dataset: { roving: 'x' } },
        ...opciones.map(([v, l]) => h('button', { type: 'button', dataset: { aspecto: `${clave}:${v}` }, 'aria-pressed': String(aspecto[clave] === v), onclick: () => { aspecto = { ...aspecto, [clave]: v }; pintar(); } }, l))));
    return h('div', { class: 'side-sticky ted' },
      h('div', { class: 'seg full', role: 'group', 'aria-label': 'Qué es', dataset: { roving: 'x' } },
        ...ESTILOS.map(([id, nombre, icono]) => h('button', { type: 'button', dataset: { estilo: id }, 'aria-pressed': String(estilo === id), onclick: () => { estilo = id; pintar(); } }, ic(icono, 'sm'), nombre))),
      area,
      estilo === 'quote' && h('label', { class: 'tautor' }, h('span', {}, '—'), autor),
      pantalla,
      fijo ? h('div', { class: 'lk' },
        ...OPCIONES.filter(([k]) => k !== 'speed' || aspecto.motion === 'scroll').map(fila),
        h('div', { class: 'lkrow' }, h('span', {}, 'Dónde va'), h('div', { class: 'sitios', role: 'group', 'aria-label': 'Dónde va' },
          ...SITIOS.map(([v, l]) => h('button', { type: 'button', dataset: { aspecto: `place:${v}` }, 'aria-pressed': String(aspecto.place === v), 'aria-label': l, title: l, onclick: () => { aspecto = { ...aspecto, place: v }; pintar(); } })))),
        h('p', { class: 'ps' }, 'Va en una capa, encima de todo lo que se proyecte. El color se ajusta solo a lo que haya detrás.'))
        : h('div', { class: 'txtprev' }),
      h('div', { class: 'row tsave' }, h('span', { class: 'ps grow' }, t ? `Guardado ${whenLabel(t.updated)}` : 'Sin guardar'),
        can('texts.edit') && h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'guardar' }, disabled: !sucio(), onclick: guard(() => guardar()) }, ic('check', 'sm'), 'Guardar')));
  }

  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  function pintar() {
    const xs = textos();
    const vivo = state.projection?.item;
    const vivoId = vivo && (vivo.kind === 'text' || vivo.kind === 'fixed') ? vivo.source?.data?.id || vivo.id : null;
    const capas = new Set((state.layers?.slots || []).filter((s) => s.kind === 'fixed').map((s) => s.data?.id));
    const lista = xs.length ? h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Textos' },
      ...xs.map((t) => {
        const ps = partesDe(t.text).length;
        const datos = [t.style === 'quote' ? t.author || 'Cita' : t.style === 'fixed' ? 'Texto fijo' : 'Texto', t.style !== 'fixed' && ps > 1 && `${ps} partes`, capas.has(t.id) && 'en una capa'].filter(Boolean).join(' · ');
        return h('div', { class: 'prow-w' },
          h('button', { type: 'button', class: 'prow', dataset: { id: t.id }, 'aria-pressed': String(t.id === elegido), onclick: () => elegir(t.id), ondblclick: () => { if (t.style !== 'fixed') { elegir(t.id); proyectar(); } } },
            kindIco('text'), h('span', { class: 'tt' }, h('b', { class: 'ell' }, primera(t.text)), h('span', { class: 'ell' }, datos)), t.id === vivoId ? marcaAire() : null),
          can('texts.edit') && h('button', { type: 'button', class: 'rb sm ghost mas', dataset: { act: 'mas', id: t.id }, 'aria-label': `Opciones de ${primera(t.text)}`, 'aria-haspopup': 'menu',
            onclick: (ev) => menu(ev.currentTarget, [{ label: 'Eliminar', icon: 'trash', onclick: () => eliminar(t) }]) }, ic('dots-three')));
      }))
      : h('div', { class: 'lempty' }, ic('quotes'), h('b', {}, 'Aún no hay textos'), h('span', {}, 'Escribe un mensaje, una cita con su autor o el texto fijo que va encima de todo.'));
    const t = actual();
    const hay = Boolean(t || nuevo);
    const fijo = estilo === 'fixed';
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Textos'), h('p', { class: 'ps' }, 'Mensajes, citas y el texto fijo')),
        can('texts.edit') && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'nuevo' }, onclick: () => crear() }, ic('plus'), 'Nuevo')),
      h('div', { class: 'pbody fade', dataset: { sk: 'txt' } }, h('div', { class: 'split two' }, lista, editor())),
      pie(!hay ? { titulo: 'Elige un texto', sub: 'Un toque lo abre; doble toque lo proyecta' }
        : fijo ? { titulo: primera(area.value) || 'Texto fijo nuevo', sub: 'Texto fijo · va en una capa', pedido: false, proyectar: false,
          extra: [h('button', { type: 'button', class: 'btn btn-acc', dataset: { act: 'capa' }, 'aria-haspopup': 'menu', onclick: (ev) => aCapa(ev.currentTarget) }, ic('stack'), 'Poner en una capa')] }
          : { titulo: primera(area.value) || 'Texto nuevo', sub: [estilo === 'quote' ? 'Cita' : 'Texto', partesDe(area.value).length > 1 && `${partesDe(area.value).length} partes`].filter(Boolean).join(' · '),
            pedido: async () => { const id = await guardar(true); return id ? { kind: 'text', data: { id } } : null; }, proyectar: () => proyectar() }));
    pintarVista();
    cortados(el);
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }

  subscribe('texts', () => { if (elegido && !actual()) { elegido = null; llenar(); } pintar(); });
  subscribe('layers', pintar);
  subscribe('projection', (p) => { if (el.isConnected) { pintarVista(); if (p.item?.kind === 'text' || p.item?.kind === 'fixed') pintar(); } });
  if (!can('texts.edit')) area.readOnly = true;
  return {
    el,
    mostrar: () => { if (!nuevo && !sucio()) llenar(); pintar(); },
    // Intro sobre un texto de la lista lo proyecta, como en los demás módulos (el fijo solo va en una capa: ahí queda el clic).
    tecla(ev) {
      const fila = ev.key === 'Enter' && ev.target.matches?.('.prow') && textos().find((t) => t.id === ev.target.dataset.id);
      if (!fila || fila.style === 'fixed') return false;
      ev.preventDefault();
      pasar(() => { elegido = fila.id; nuevo = false; }).then(proyectar); // sin llevar el foco al campo: otro Intro no escribiría
      return true;
    },
    // Lo que abre «Buscar en todo»: ese texto, elegido y a la vista (sin llevar el foco al campo, para no escribir encima).
    ir: (id) => pasar(() => { elegido = id; nuevo = false; }).then(() => requestAnimationFrame(() => el.querySelector(`.prow[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'center' }))),
  };
}
