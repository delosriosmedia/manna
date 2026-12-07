// Ajustes de la ventana principal: una capa no modal (popover) sobre el panel del módulo, con lo que está al aire a la
// vista. Monta el módulo Ajustes de /control (web/modules/settings/workspace.js: apariencia de la proyección, proyector,
// este equipo, dispositivos, usuarios, programas, contenido, disco, este dispositivo, apagar y acerca de) para no
// duplicarlo, con el estilo nuevo (#ajustes en ventana.css), y le suma lo de esta ventana: el tema y la sección Internet.
// Nada de aquí saca de la ventana: «Revisar el equipo» se abre dentro de Programas.
import { subscribe } from '/core/api.js';
import { guard, h } from '/core/dom.js';
import settings from '/modules/settings/workspace.js';
import { ic } from './piezas.js';

export function createAjustes({ me, puede, tema, setTema, alAbrir }) {
  const caja = h('div', { id: 'ajustes', popover: 'auto', role: 'dialog', 'aria-labelledby': 'aj-t' });
  document.body.append(caja);

  // El módulo de /control, montado una vez. ctx.enVentana: sin «Abrir la interfaz nueva» ni «Cambiar de función», y el
  // avance de instalar un programa en su fila. ctx.revisarEquipo: la revisión dentro de Ajustes, no la página /requisitos.
  const raiz = h('div', { class: 'ws' });
  const ctx = { role: 'control', isLocal: me.isLocal, user: me.user, can: puede, canProject: true, layout: () => 'computador', setPart: () => {}, go: () => {}, has: () => true, enVentana: true, revisarEquipo: () => revisarEquipo() };
  const modulo = settings.mount(raiz, ctx);
  const nav = raiz.querySelector('.set-nav');
  const secciones = raiz.querySelector('.settings');
  raiz.querySelector('.ws-head')?.remove();

  // ---- Lo de esta ventana ----
  const temaSeg = h('div', { class: 'seg', role: 'group', 'aria-label': 'Tema de esta ventana' });
  const pintarTema = () => temaSeg.replaceChildren(...[['sistema', 'Del sistema'], ['claro', 'Claro'], ['oscuro', 'Oscuro']].map(([k, l]) =>
    h('button', { type: 'button', dataset: { opcion: k }, 'aria-pressed': String(tema() === k), onclick: () => { setTema(k); pintarTema(); } }, l)));
  pintarTema();
  const seccion = (corto, titulo, nota, ...cuerpo) => {
    const box = h('section', { class: 'set', dataset: { propia: corto } }, h('div', { class: 'set-title' }, h('h2', {}, titulo), nota && h('p', { class: 'muted' }, nota)), h('div', { class: 'set-body' }, ...cuerpo));
    const b = h('button', { type: 'button', class: 'btn', onclick: () => box.scrollIntoView({ block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }) }, corto);
    return [box, b];
  };
  const [ventana, bVentana] = seccion('Esta ventana', 'Esta ventana', 'El tema solo cambia aquí. La proyección tiene su propia apariencia, debajo.',
    h('div', { class: 'label' }, 'Tema'), temaSeg);
  // shortcut: la primera versión de Manna rust es solo local (decisión 82): esta sección explica; cuando vuelva la
  // conexión por internet (el túnel), va aquí su interruptor, como en Manna web.
  const [internet, bInternet] = seccion('Internet', 'Internet', null,
    h('p', {}, 'Esta versión de Manna funciona solo en la red de la iglesia: celulares, tabletas y computadores entran por «Dispositivos», sin internet.'),
    h('p', { class: 'muted' }, 'Internet hace falta solo para los sitios web (Sitios y el Navegador) y para bajar videos de YouTube. La conexión desde fuera de la iglesia llegará en una versión siguiente.'));
  secciones.prepend(ventana);
  nav.prepend(bVentana);
  const usuarios = [...secciones.querySelectorAll('.set')].find((s) => s.querySelector('h2')?.textContent === 'Usuarios');
  (usuarios || secciones.lastElementChild).after(internet);
  const bUsuarios = [...nav.children].find((b) => b.textContent === 'Usuarios');
  (bUsuarios || nav.lastElementChild).after(bInternet);

  // «Revisar el equipo»: reemplaza la lista de Programas por la revisión (el resumen por módulo, cada programa con su
  // avance y cómo instalarlo), con «Volver a los programas». Se carga al pedirla: web/core/revision.js trae el registro de módulos.
  const programas = [...secciones.querySelectorAll('.set')].find((s) => s.querySelector('h2')?.textContent.startsWith('Programas'));
  const cuerpo = programas.querySelector('.set-body');
  const lista = [...cuerpo.childNodes];
  let vista;
  const revisarEquipo = guard(async () => {
    if (!vista) {
      const { crearRevision, resumen, volverAComprobar } = await import('/core/revision.js');
      const lead = h('p', { class: 'rev-lead' });
      const modulos = h('div', { class: 'rev-mods' });
      const programasRev = h('div', { class: 'rev-list' });
      const revision = crearRevision({ modules: modulos, list: programasRev, esLocal: me.isLocal, puedeActuar: me.isLocal, nivel: 'h3' });
      subscribe('tools', ({ list, pending, checked }) => { if (checked) { revision.pintar(list); lead.textContent = resumen(pending); } });
      subscribe('jobs', ({ list }) => revision.trabajos(list));
      vista = h('div', { class: 'rev' },
        h('div', { class: 'row' },
          h('button', { type: 'button', class: 'btn', onclick: () => cuerpo.replaceChildren(...lista) }, ic('arrow-left'), 'Volver a los programas'),
          me.isLocal && volverAComprobar()),
        lead, modulos, h('h3', {}, 'Programas'), programasRev);
    }
    cuerpo.replaceChildren(vista);
    vista.querySelector('button').focus();
  });

  const cerrar = h('button', { type: 'button', class: 'rb sm ghost', 'aria-label': 'Cerrar Ajustes', onclick: () => caja.hidePopover() }, ic('x'));
  // La versión de Manna, a la vista sin bajar a «Acerca de».
  const version = h('span', { class: 'aj-v' });
  subscribe('system', (s) => { version.textContent = s.version ? `Manna ${s.version}` : ''; });
  caja.append(h('div', { class: 'aj-hd' }, h('div', { class: 'aj-tt' }, h('h2', { id: 'aj-t' }, 'Ajustes'), version), cerrar), nav, secciones);

  // Sobre el panel del módulo (o de la pestaña): lo que está al aire sigue a la vista.
  function colocar() {
    const r = document.getElementById('r-panel')?.getBoundingClientRect();
    if (!r) return;
    const s = document.documentElement.style;
    s.setProperty('--aj-x', `${Math.round(r.left)}px`);
    s.setProperty('--aj-y', `${Math.round(r.top)}px`);
    s.setProperty('--aj-w', `${Math.round(r.width)}px`);
    s.setProperty('--aj-h', `${Math.round(r.height)}px`);
  }
  addEventListener('resize', () => { if (caja.matches(':popover-open')) colocar(); });
  return {
    caja,
    abierto: () => caja.matches(':popover-open'),
    abrir: guard(async () => {
      alAbrir?.();
      colocar();
      pintarTema();
      caja.showPopover();
      caja.querySelector('[aria-pressed="true"]')?.focus();
      await modulo?.onShow?.();
    }),
    cerrar: () => { if (caja.matches(':popover-open')) caja.hidePopover(); },
  };
}
