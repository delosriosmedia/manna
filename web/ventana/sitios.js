// Módulo Sitios de la ventana principal: las páginas web guardadas (state.web), que se proyectan tal cual. Se agregan
// por su dirección (web.add, que mira si la página se deja mostrar dentro de Manna) o con un archivo HTML (POST /api/web);
// la que no se deja va «en su propia ventana» en el proyector. Al lado, la página en 16:9, igual que saldrá, y «Abrir en
// el Navegador» para manejarla con sus pestañas.
import { action, state, subscribe, upload } from '/core/api.js';
import { chooseLayer } from '/core/capas.js';
import { dialog, guard, h, menu } from '/core/dom.js';
import { nameFromFile } from '/core/names.js';
import { askText } from '/modules/media/dialogs.js';
import { createStage } from '/modules/projection/stage.js';
import { crearPie, cortados, ic, marcaAire, repintar, say } from './piezas.js';

// El color de cada sitio (sin rojo: el rojo es solo «al aire»).
const COLORES = ['#5e5ce6', '#0071e3', '#15768a', '#1d7f3a', '#8e3cc4', '#7a5e3c', '#4c5c72', '#a35400'];
export const colorDe = (texto = '') => COLORES[[...texto].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORES.length];
export const letraDe = (nombre = '') => (nombre.trim()[0] || '·').toUpperCase();

export function createSitios({ abrir, can, abrirEnNavegador }) {
  const el = h('div', { class: 'modroot' });
  let elegido = null;
  let foco = null;
  const paginas = () => state.web?.pages || [];
  const actual = () => paginas().find((p) => p.id === elegido) || null;
  const pantalla = h('div', { class: 'proj' });
  const vista = createStage(pantalla);
  let vistaDe = '';

  const archivo = h('input', { type: 'file', accept: '.html,.htm,text/html', hidden: true, onchange: guard(async () => {
    const f = archivo.files[0];
    archivo.value = '';
    if (!f) return;
    const p = await upload(`/api/web?name=${encodeURIComponent(nameFromFile(f.name, 'Página'))}`, f, { headers: { 'Content-Type': 'text/html' } });
    say(`Agregada: ${p.name}`);
    elegido = p.id;
    pintar();
  }) });
  function agregar() {
    const url = h('input', { id: 'w-url', class: 'input', type: 'url', inputMode: 'url', placeholder: 'https://www.canva.com/…', 'aria-label': 'Dirección de la página' });
    const nombre = h('input', { id: 'w-nombre', class: 'input', maxLength: 80, placeholder: 'Nombre (si no, el del sitio)', 'aria-label': 'Nombre' });
    const listo = guard(async () => {
      const p = await action('web.add', { url: url.value, name: nombre.value });
      box.close();
      say(p.framable ? `Agregada: ${p.name}` : `Agregada: ${p.name}. No se deja mostrar dentro de Manna: el proyector la abre en su propia ventana.`);
      elegido = p.id;
      pintar();
    });
    const box = dialog('Agregar un sitio', h('div', { class: 'wadd' }, url, nombre),
      h('p', {}, 'Se proyecta tal cual, así que necesita internet durante el culto. Si la página no se deja mostrar dentro de Manna (Kahoot, por ejemplo), el proyector la abre en su propia ventana.'),
      h('div', { class: 'row', style: 'justify-content: flex-end;' },
        h('button', { class: 'btn', style: 'margin-right:auto', onclick: () => { box.close(); archivo.click(); } }, ic('upload-simple', 'sm'), 'Subir un archivo HTML'),
        h('button', { class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { class: 'btn primary', onclick: listo }, 'Agregar')));
    url.focus();
  }
  function quitar(p) {
    const box = dialog('Quitar el sitio', h('p', {}, `«${p.name}» se quitará de Sitios. Si está en el orden del culto, ese elemento dejará de poder proyectarse.`),
      h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { class: 'btn danger', onclick: guard(async () => { await action('web.remove', { id: p.id }); if (elegido === p.id) elegido = null; box.close(); pintar(); }) }, 'Quitar')));
  }
  const proyectar = guard(async () => { const p = actual(); if (p) await action('projection.show', { kind: 'web', data: { id: p.id } }); });

  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  function pintar() {
    const xs = paginas();
    const vivo = state.projection?.item?.kind === 'web' ? state.projection.item.source?.data?.id : null;
    const p = actual();
    if (elegido && !p) elegido = null;
    const lista = xs.length ? h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Sitios' },
      ...xs.map((x) => h('div', { class: 'prow-w' },
        h('button', { type: 'button', class: 'prow', dataset: { id: x.id }, 'aria-pressed': String(x.id === elegido), onclick: () => { elegido = x.id; pintar(); }, ondblclick: () => { elegido = x.id; proyectar(); } },
          h('span', { class: 'fav', style: `background:${colorDe(x.name)}`, 'aria-hidden': 'true' }, letraDe(x.name)),
          h('span', { class: 'tt' }, h('b', { class: 'ell' }, x.name), h('span', { class: 'ell' }, x.subtitle || '')), x.id === vivo ? marcaAire() : null),
        can('web.edit') && h('button', { type: 'button', class: 'rb sm ghost mas', dataset: { act: 'mas', id: x.id }, 'aria-label': `Opciones de ${x.name}`, 'aria-haspopup': 'menu', onclick: (ev) => menu(ev.currentTarget, [
          { label: 'Cambiar el nombre', icon: 'pencil-simple', onclick: () => askText('Cambiar el nombre', x.name, (name) => action('web.rename', { id: x.id, name })) },
          x.framable && { label: 'Poner en una capa', icon: 'stack', onclick: () => chooseLayer(ev.target, { kind: 'web', data: { id: x.id }, title: x.name }) },
          { label: 'Quitar de Sitios', icon: 'trash', onclick: () => quitar(x) },
        ].filter(Boolean)) }, ic('dots-three')))))
      : h('div', { class: 'lempty' }, ic('globe'), h('b', {}, 'Aún no hay sitios guardados'), h('span', {}, 'Agrega Canva, Kahoot o la página que se proyecte en el culto: se ven en 16:9, igual que en el proyector.'));
    let lado = h('p', { class: 'ps', style: 'padding:4px 2px 0' }, 'Elige un sitio para verlo aquí en 16:9, como saldrá en el proyector.');
    if (p) {
      const clave = `${p.id}|${p.url}|${p.framable}`;
      if (clave !== vistaDe) {
        vistaDe = clave;
        vista.render({ mode: 'live', item: { kind: 'web', uid: clave, id: p.id, url: p.url, title: p.name, file: p.source === 'file', window: p.framable ? null : p.url }, styles: state.projection?.styles || {} });
      }
      lado = h('div', { class: 'side-sticky wside' }, pantalla,
        h('p', { class: 'ps' }, p.framable ? 'Así se verá en el proyector. Para entrar con tu cuenta o pasar páginas a mano, ábrelo en el Navegador.' : 'No se deja mostrar dentro de Manna: en el proyector se abre en su propia ventana, a pantalla completa.'),
        p.source !== 'file' && h('button', { type: 'button', class: 'btn btn-soft', dataset: { act: 'abrirnav' }, onclick: () => abrirEnNavegador(p.url) }, ic('x-browser'), 'Abrir en el Navegador'));
    }
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Sitios web guardados'), h('p', { class: 'ps' }, 'Se ven en 16:9, igual que en el proyector')),
        can('web.edit') && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'agregar' }, onclick: agregar }, ic('plus'), 'Agregar')),
      h('div', { class: 'pbody fade', dataset: { sk: 'web' } }, h('div', { class: 'split two' }, lista, lado)),
      pie(p ? { titulo: p.name, sub: p.subtitle, pedido: { kind: 'web', data: { id: p.id } }, proyectar: () => proyectar() } : { titulo: 'Elige un sitio', sub: 'Un toque lo elige; doble toque lo proyecta' }),
      archivo);
    cortados(el);
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }
  subscribe('web', pintar);
  subscribe('projection', pintar);
  return {
    el,
    mostrar: pintar,
    // Lo que abre «Buscar en todo»: ese sitio, elegido y a la vista.
    ir(id) {
      elegido = id;
      pintar();
      requestAnimationFrame(() => el.querySelector(`.prow[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'center' }));
    },
  };
}
