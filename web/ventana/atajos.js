// Módulo Atajos de la ventana principal: las piezas fijas de la iglesia (el logo, los anuncios, la oración, la cuenta
// regresiva, la bienvenida…), a un toque de salir al aire. Un atajo es lo que estaba al aire cuando se guardó: su
// contenido de origen (source: kind, data, paso), que se vuelve a proyectar con projection.show, y cómo se veía, para su
// vista. «Volver» lo deshace durante 10 s, como cualquier salto.
// Se guardan en este equipo (prefs, localStorage de la ventana principal): Manna rust no tiene todavía un almacén de
// ajustes de la interfaz en el servidor, y añadir uno era más que «lo mínimo» de este encargo.
// shortcut: los atajos viven en el localStorage de la ventana, que va atado a su dirección (127.0.0.1 y el puerto);
// si Manna abre en otro puerto, no se ven. Pasarlos a un almacén del servidor cuando lo haya.
import { action, state, subscribe } from '/core/api.js';
import { guard, h } from '/core/dom.js';
import { kindOf, titleOf } from '/core/kinds.js';
import { prefs } from '/core/prefs.js';
import { createStage } from '/modules/projection/stage.js';
import { cortados, ic, kindIco, marcaAire, repintar, say } from './piezas.js';

const CLAVE = 'ventana.atajos';
const MAX = 24;
// Lo que suele tener una iglesia a mano; cada sugerencia guarda lo que esté al aire con ese nombre.
const SUGERIDOS = [['Logo de la iglesia', 'image'], ['Anuncios', 'slides'], ['Oración', 'text'], ['Cuenta regresiva', 'clock'], ['Bienvenida', 'text']];
const NO_VALEN = new Set(['share', 'testcard']); // compartir una pestaña no se vuelve a poner con un toque
const mismo = (a, b) => a && b && a.kind === b.kind && JSON.stringify(a.data) === JSON.stringify(b.data) && (a.step ?? null) === (b.step ?? null);

export function createAtajos() {
  const el = h('div', { class: 'modroot' });
  const vistas = new Map(); // id -> nodo con su escenario, hecho una vez
  const leer = () => (Array.isArray(prefs.get(CLAVE, [])) ? prefs.get(CLAVE, []) : []);
  const escribir = (xs) => prefs.set(CLAVE, xs.slice(0, MAX));
  // Lo que está al aire y se puede guardar: su origen y cómo se ve ahora.
  function delAire() {
    const it = state.projection?.item;
    const src = it?.source;
    if (!it || !src?.kind || NO_VALEN.has(src.kind)) return null;
    return { source: { kind: src.kind, data: src.data, step: src.step ?? null }, item: it, titulo: titleOf(it) };
  }
  function guardar(nombre) {
    const a = delAire();
    if (!a) return;
    const xs = leer();
    const id = `a${Date.now().toString(36)}`;
    escribir([...xs, { id, title: nombre || a.titulo, kind: a.source.kind, data: a.source.data, step: a.source.step, item: a.item }]);
    say(`Atajo guardado: ${nombre || a.titulo}`);
    pintar();
  }
  function quitar(id) {
    escribir(leer().filter((x) => x.id !== id));
    vistas.delete(id);
    say('Atajo quitado');
    pintar();
  }
  const proyectar = guard(async (x) => {
    await action('projection.show', { kind: x.kind, data: x.data, step: x.step ?? null });
    say(`Al aire: ${x.title}`);
  });
  function vista(x) {
    if (!vistas.has(x.id)) {
      const n = h('div', { class: 'proj' });
      createStage(n, { thumbnail: true }).render({ mode: 'live', item: { ...x.item, uid: `atajo-${x.id}` }, styles: state.projection?.styles || {} });
      vistas.set(x.id, n);
    }
    return vistas.get(x.id);
  }

  function pintar() {
    const xs = leer();
    const aire = delAire();
    const vivo = state.projection?.item?.source;
    const usados = new Set(xs.map((x) => x.title));
    const yaEsta = aire && xs.some((x) => mismo(x, aire.source));
    const tarjetas = xs.map((x) => {
      const on = mismo(x, vivo);
      return h('div', { class: 'ata-w' },
        h('button', { type: 'button', class: `ata${on ? ' on' : ''}`, dataset: { id: x.id }, 'aria-label': `${on ? 'Ya está al aire' : 'Proyectar'}: ${x.title}`, onclick: () => proyectar(x) },
          h('span', { class: 'pvw' }, vista(x), on ? null : h('span', { class: 'go', 'aria-hidden': 'true' }, ic('play'), 'Proyectar')),
          h('span', { class: 'tt' }, kindIco(x.kind), h('span', {}, h('b', { class: 'ell' }, x.title), h('small', { class: 'ell' }, kindOf(x.kind)?.label || '')), on ? marcaAire() : null)),
        h('button', { type: 'button', class: 'rb sm del', dataset: { act: 'quitar' }, 'aria-label': `Quitar el atajo ${x.title}`, title: 'Quitar el atajo', onclick: () => quitar(x.id) }, ic('x')));
    });
    const hueco = (attrs, titulo, linea, icono) => h('div', { class: 'ata-w' },
      h('button', { type: 'button', class: 'ata add', disabled: !aire || yaEsta, ...attrs },
        h('span', { class: 'box' }, ic(icono), h('span', {}, !aire ? 'Proyecta algo y vuelve aquí para guardarlo' : yaEsta ? 'Lo que está al aire ya es un atajo' : linea)),
        h('span', { class: 'tt' }, h('span', {}, h('b', { class: 'ell' }, titulo), h('small', { class: 'ell' }, 'Lo que está al aire')))));
    const sugeridos = SUGERIDOS.filter(([n]) => !usados.has(n)).map(([n, tipo]) => hueco({ dataset: { atajo: n }, onclick: () => guardar(n) }, n, `Guardar «${aire?.titulo || ''}» como «${n}»`, kindOf(tipo)?.icon || 'plus'));
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Atajos'),
        h('p', { class: 'ps' }, 'Piezas fijas de la iglesia: un toque y salen al aire. «Volver» lo deshace durante 10 s.'))),
      h('div', { class: 'pbody fade', dataset: { sk: 'ata' } },
        h('div', { class: 'atajos', dataset: { roving: 'grid' }, role: 'group', 'aria-label': 'Atajos' }, ...tarjetas, ...sugeridos,
          xs.length < MAX && hueco({ dataset: { act: 'agregar-aire' }, onclick: () => guardar() }, '+ Agregar lo que está al aire', aire ? `Agregar «${aire.titulo}»` : '', 'plus')),
        h('p', { class: 'ps ata-nota' }, 'Los atajos se guardan en este equipo.')));
    cortados(el);
  }
  subscribe('projection', pintar);
  return { el, mostrar: pintar };
}
