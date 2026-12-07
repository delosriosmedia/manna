// «Órdenes» y «Favoritos» del módulo Orden de la ventana principal, y las ventanas que comparte con «Este orden»: nombre y
// fecha, usar un orden (cambia la cola del culto para todos) y eliminar. Un toque en la fila lo abre para prepararlo.
// Las semanas van de domingo a sábado, como en la interfaz de siempre (web/modules/order/workspace.js).
import { action, state } from '/core/api.js';
import { dialog, guard, h, menu, toast } from '/core/dom.js';
import { ic } from './piezas.js';

const DIAS = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];
const MESES = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
const CORTOS = ['ene.', 'feb.', 'mar.', 'abr.', 'may.', 'jun.', 'jul.', 'ago.', 'sept.', 'oct.', 'nov.', 'dic.'];
const LIBRES = 5; // con estos órdenes libres o menos, se pide limpiar los antiguos
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;
const dos = (n) => String(n).padStart(2, '0');
const dia = (d = new Date()) => `${d.getFullYear()}-${dos(d.getMonth() + 1)}-${dos(d.getDate())}`;
const aFecha = (s) => new Date(`${s}T12:00`);
const corta = (d) => `${d.getDate()} ${CORTOS[d.getMonth()]}`;
export const fechaLarga = (s) => { const d = aFecha(s); return `${DIAS[d.getDay()]} ${d.getDate()} de ${MESES[d.getMonth()]}`; };
const fechaCorta = (s) => { const d = aFecha(s); return `${DIAS[d.getDay()].slice(0, 3)}. ${corta(d)}`; };
const semanaDe = (s) => { const d = aFecha(s); d.setDate(d.getDate() - d.getDay()); return dia(d); };
function rotuloSemana(inicio) {
  const n = Math.round((aFecha(inicio) - aFecha(semanaDe(dia()))) / (7 * 86_400_000));
  const fin = aFecha(inicio);
  fin.setDate(fin.getDate() + 6);
  const rango = `${corta(aFecha(inicio))} – ${corta(fin)}`;
  const nombre = { 0: 'Esta semana', 1: 'La semana que viene', [-1]: 'La semana pasada' }[n];
  return nombre ? `${nombre} · ${rango}` : `Del ${rango}`;
}

// Una pregunta antes de algo que se nota: «Cancelar» y el botón que lo hace.
export function preguntar(titulo, texto, rotulo, hacer, peligro = false) {
  const box = dialog(titulo, h('p', {}, texto),
    h('div', { class: 'row', style: 'justify-content: flex-end;' },
      h('button', { type: 'button', class: 'btn', onclick: () => box.close() }, 'Cancelar'),
      h('button', { type: 'button', class: `btn ${peligro ? 'danger' : 'btn-ink'}`, dataset: { act: 'confirmar' }, onclick: guard(async () => { await hacer(); box.close(); }) }, rotulo)));
}

// Nombre y fecha de un orden: para uno nuevo (o = null) o para cambiar los de uno. yo es quien usa la ventana.
export function pedirOrden({ titulo, o = null, yo, guardar }) {
  const fecha = h('input', { class: 'input', type: 'date', value: o?.date || dia(), 'aria-label': 'Fecha del culto', required: true });
  const hoy = new Date();
  const nombre = h('input', { class: 'input', maxLength: 60, value: o?.name || '', placeholder: `Orden ${yo?.name || ''} ${corta(hoy).replace(' ', ' de ')}`.replace('  ', ' '), 'aria-label': 'Nombre' });
  const box = dialog(titulo, h('form', { class: 'ord-form', onsubmit: guard(async (ev) => { ev.preventDefault(); await guardar({ name: nombre.value.trim(), date: fecha.value }); box.close(); }) },
    h('label', {}, h('span', {}, 'Nombre'), nombre),
    h('label', {}, h('span', {}, 'Fecha del culto'), fecha),
    !o && h('p', { class: 'muted' }, 'Sin nombre, lleva el tuyo y el de hoy. Es tuyo: solo lo ven y lo cambian tú y el administrador.'),
    h('div', { class: 'row', style: 'justify-content: flex-end;' },
      h('button', { type: 'button', class: 'btn', onclick: () => box.close() }, 'Cancelar'),
      h('button', { class: 'btn primary' }, o ? 'Guardar' : 'Crear'))));
}
export const renombrar = (o, yo) => pedirOrden({ titulo: 'Cambiar el nombre o la fecha', o, yo, guardar: ({ name, date }) => action('order.renameOrder', { id: o.id, name: name || o.name, date }) });

// Lo que cambia para todos al dejar el orden en uso.
export const usar = (o) => preguntar('Cambiar de orden', `Todos los dispositivos verán «${o.name}» en la cola del culto. Lo que está al aire sigue al aire.`, 'Usar este orden', async () => {
  const r = await action('order.use', { id: o.id });
  if (r?.removed) toast(`Se quitaron ${plural(r.removed, 'elemento que ya no está', 'elementos que ya no están')} en la biblioteca.`);
});
export const borrar = (o) => preguntar('Eliminar el orden', `«${o.name}» se borra.${state.order?.active === o.id ? ' Como está en uso, la cola del culto queda vacía.' : ''}`, 'Eliminar', () => action('order.deleteOrder', { id: o.id }), true);

// alCrear(): pasa a «Este orden» una vez creado. alAbrir(o): abre ese orden para prepararlo.
export function vistaOrdenes({ favoritos, yo, alAbrir, alCrear }) {
  const todos = state.orders?.list || [];
  const { total = 0, limit = Infinity } = state.orders || {};
  const libres = limit - total;
  const nuevo = () => pedirOrden({ titulo: 'Nuevo orden', yo, guardar: async ({ name, date }) => {
    const r = await action('order.create', { name, date });
    alCrear();
    if (r?.left <= LIBRES) toast(r.left ? `Quedan ${plural(r.left, 'orden libre', 'órdenes libres')}: limpia los antiguos que ya no necesites.` : 'Ya no caben más órdenes: limpia los antiguos que ya no necesites.');
  } });
  const fila = (o) => {
    const uso = o.id === state.order?.active;
    const abierto = o.id === state.orders?.editing;
    const sub = [fechaCorta(o.date), yo && o.owner !== yo.id && o.ownerName, plural(o.count, 'elemento', 'elementos')].filter(Boolean).join(' · ');
    const estrella = guard(() => action('order.favorite', { id: o.id, on: !o.favorite }));
    const opciones = (boton) => menu(boton, [
      { label: 'Usar este orden', icon: 'check', disabled: uso, onclick: () => usar(o) },
      { label: o.favorite ? 'Quitar de favoritos' : 'Marcar como favorito', icon: 'star', onclick: estrella },
      { label: 'Cambiar el nombre o la fecha', icon: 'pencil-simple', onclick: () => renombrar(o, yo) },
      '-',
      { label: 'Eliminar', icon: 'trash', onclick: () => borrar(o) },
    ]);
    // x: fuera de las flechas; el teclado llega a esto con la tecla de menú (o Mayús+F10) sobre la fila.
    return h('li', { class: `ord-fila${abierto ? ' open' : ''}`, dataset: { id: o.id } },
      h('button', { type: 'button', class: 'ord-main', dataset: { act: 'abrirorden', id: o.id }, 'aria-current': abierto ? 'true' : null,
        'aria-label': `${o.name}, ${sub}${uso ? ', en uso' : ''}${abierto ? ', abierto' : ''}`, onclick: () => alAbrir(o) },
      h('span', { class: 'tt' }, h('b', { class: 'ell' }, o.name), h('span', { class: 'ell' }, sub))),
      h('button', { type: 'button', class: `rb sm x${o.favorite ? ' ink' : ' ghost'}`, tabIndex: -1, dataset: { act: 'favorito', id: o.id }, 'aria-pressed': String(Boolean(o.favorite)),
        'aria-label': o.favorite ? `Quitar ${o.name} de favoritos` : `Marcar ${o.name} como favorito`, onclick: estrella }, ic('star')),
      uso ? h('span', { class: 'tag' }, 'En uso')
        : h('button', { type: 'button', class: 'btn sm btn-line x', tabIndex: -1, dataset: { act: 'usarorden', id: o.id }, 'aria-label': `Usar ${o.name}`, onclick: () => usar(o) }, 'Usar'),
      h('button', { type: 'button', class: 'rb sm ghost mas x', tabIndex: -1, dataset: { act: 'mas', id: o.id }, 'aria-label': `Opciones de ${o.name}`, 'aria-haspopup': 'menu', onclick: (ev) => opciones(ev.currentTarget) }, ic('dots-three')));
  };
  const vacio = (titulo, texto) => h('div', { class: 'lempty' }, h('b', {}, titulo), h('span', {}, texto));
  let cuerpo;
  if (favoritos) {
    const favs = todos.filter((o) => o.favorite).sort((a, b) => a.name.localeCompare(b.name, 'es'));
    cuerpo = favs.length ? h('ul', { class: 'ord-lista', dataset: { roving: 'y' }, 'aria-label': 'Favoritos' }, ...favs.map(fila))
      : vacio('Sin favoritos', 'Marca con la estrella los órdenes que se repiten (la Santa Cena, el culto de jóvenes) para tenerlos aquí.');
  } else if (!todos.length) {
    cuerpo = vacio(yo?.admin ? 'Aún no hay órdenes' : 'Aún no tienes órdenes', 'Crea uno con «Nuevo orden», o añade algo desde la Biblia o el Himnario: va a uno nuevo, con el nombre del día.');
  } else {
    const semanas = new Map();
    for (const o of [...todos].sort((a, b) => a.date.localeCompare(b.date) || a.updated - b.updated)) semanas.set(semanaDe(o.date), [...(semanas.get(semanaDe(o.date)) || []), o]);
    // Una sola lista para las flechas y para Tab, aunque haya varias semanas.
    cuerpo = h('div', { class: 'ord-semanas', dataset: { roving: 'y' }, 'aria-label': 'Órdenes' },
      ...[...semanas].sort(([a], [b]) => b.localeCompare(a)).map(([inicio, filas]) => h('section', { class: 'ord-sem', dataset: { semana: inicio } },
        h('h3', {}, rotuloSemana(inicio)), h('ul', { class: 'ord-lista' }, ...filas.map(fila)))));
  }
  return h('div', { class: 'ord-vista' },
    h('div', { class: 'ord-nuevo' }, h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'nuevoorden' }, onclick: nuevo }, ic('plus'), 'Nuevo orden'),
      libres <= LIBRES && h('p', { class: 'ps', role: 'status' }, libres > 0 ? `Quedan ${plural(libres, 'orden libre', 'órdenes libres')} de ${limit}.` : `Ya hay ${limit} órdenes, el máximo.`)),
    cuerpo);
}
