// Biblia de la ventana: lo que sale en la columna derecha al buscar palabras (o al escribir una cita que cruza de capítulo).
// El servidor busca solo en la Reina-Valera 1960 (o en la versión elegida, si no está instalada) y agrupa por niveles.
import { h, marked } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { ic, kindIco } from './piezas.js';

export const ALCANCES = [['all', 'Toda la Biblia'], ['ot', 'Antiguo'], ['nt', 'Nuevo']];
export const MAXIMO = 400;
export const alcance = () => (ALCANCES.some(([id]) => id === prefs.get('buscar.en')) ? prefs.get('buscar.en') : 'all');

const titulo = (t, sub) => h('div', { class: 'vt', role: 'status' }, h('b', { class: 'ell' }, t), sub && h('span', { class: 'ell' }, sub));

// bus: { q, res, limite }. Devuelve { cabeza, cuerpo }: la cabecera fija y la lista que se desplaza.
//   version: la versión elegida; ir(ref): lleva al capítulo; abrir(hit): lo mismo desde un resultado; buscar(q, limite): repite.
export function resultados({ bus, version, ir, abrir, buscar, cerrar }) {
  const { res } = bus;
  const x = h('button', { type: 'button', class: 'rb', dataset: { act: 'cerrar-busqueda' }, 'aria-label': 'Cerrar los resultados', title: 'Cerrar los resultados', onclick: cerrar }, ic('x'));
  if (res.type === 'ref') { // una cita que cruza de capítulo llega en trozos, uno por capítulo
    return {
      cabeza: h('div', { class: 'vtools' }, titulo('Una cita en varios capítulos', 'Toca cada trozo para leerlo'), x),
      cuerpo: h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Trozos de la cita' },
        ...[res, ...(res.more || [])].map((t) => h('button', { type: 'button', class: 'prow', dataset: { pieza: t.reference }, onclick: () => ir(t.ref) },
          kindIco('verses'), h('span', { class: 'tt' }, h('b', { class: 'ell' }, t.reference))))),
    };
  }
  const filtro = h('div', { class: 'seg full', role: 'group', 'aria-label': 'Dónde buscar', dataset: { roving: 'x' } },
    ...ALCANCES.map(([id, l]) => h('button', { type: 'button', dataset: { en: id }, 'aria-pressed': String(res.scope === id), onclick: () => { prefs.set('buscar.en', id); buscar(bus.q); } }, l)));
  const ajena = res.version.id !== version?.id;
  const nota = h('p', { class: 'ps' }, ajena ? `La búsqueda es solo en ${res.version.name}, no en ${version?.name || 'esta versión'}.` : `Busca en ${res.version.name}.`);
  const sin = !res.total && h('div', { class: 'lempty' }, h('b', {}, `Sin resultados para «${bus.q}»`), h('span', {}, res.hint || 'Prueba con otras palabras, o con otra parte de la Biblia.'));
  return {
    cabeza: h('div', { class: 'vhead' }, h('div', { class: 'vtools' }, titulo(res.total ? `${res.total} ${res.total === 1 ? 'resultado' : 'resultados'}` : 'Sin resultados', `«${bus.q}»`), x), filtro),
    cuerpo: h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Resultados' }, nota, res.total && res.hint && h('p', { class: 'ps' }, res.hint), sin,
      ...res.levels.flatMap((nivel) => [
        h('div', { class: 'grp' }, nivel.label, h('span', { class: 'n' }, String(nivel.total))),
        ...nivel.results.map((r) => h('button', { type: 'button', class: 'vrow', dataset: { hit: `${r.book}.${r.chapter}.${r.verse}` }, title: r.reference, onclick: () => abrir(r) },
          h('span', { class: 'vh' }, h('span', { class: 'n' }, r.reference)), h('span', { class: 'tx' }, ...marked(r.text, r.marks)))),
        nivel.total > nivel.results.length && bus.limite < MAXIMO && h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'ver-mas' }, onclick: () => buscar(bus.q, Math.min(bus.limite * 4, MAXIMO)) },
          `Ver más (${nivel.total - nivel.results.length} más)`),
      ])),
  };
}
