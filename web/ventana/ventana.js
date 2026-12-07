// La ventana principal de Manna rust (/ventana): el riel con las tres pestañas (Control, Explorador y Navegador) y los
// módulos, el panel del módulo abierto, lo que está al aire y su zona de mandos. Diseño: la fusión de la rama
// ui-prototipos (prototipos/ui-rust/fusion.html, auditada en la ronda 3); tarea: odd/tasks/ui-ventana.md.
// Encargo 1: Orden, Biblia y Buscar. Encargo 2: Himnario, Medios, Textos, Sitios, Atajos, Ajustes, el Navegador (E7) y
// el Explorador (E8: lugares, discos y favoritos, y su importación a Medios). La interfaz anterior (/control) sigue igual, a un enlace en Ajustes.
import { action, connect, onConnection, state, subscribe } from '/core/api.js';
import { watchBlocked } from '/core/blocked.js';
import { guard, h } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { can, ensureRole } from '/core/session.js';
import { toggleMode } from '/modules/projection/controls.js';
import { aviso, createAire, modo, pasar } from './aire.js';
import { createAjustes } from './ajustes.js';
import { createAtajos } from './atajos.js';
import { createBiblia } from './biblia.js';
import { createBuscar } from './buscar.js';
import { createExplorador } from './explorador.js';
import { createHimnario } from './himnario.js';
import { createMedios } from './medios.js';
import { createNavegador } from './navegador.js';
import { createSitios } from './sitios.js';
import { createTextos } from './textos.js';
import { createOrden } from './orden.js';
import { cortados, ic, repintar, rove } from './piezas.js';

const me = await ensureRole('control');

const TABS = [
  { id: 'control', name: 'Control', icon: 'x-broadcast', key: '1' },
  { id: 'explorador', name: 'Explorador', icon: 'folder-simple', key: '2' },
  { id: 'navegador', name: 'Navegador', icon: 'x-browser', key: '3' },
];
const MODULES = [
  { id: 'orden', name: 'Orden', full: 'Orden del culto', icon: 'list-numbers' },
  { id: 'biblia', name: 'Biblia', full: 'Biblia', icon: 'book-open-text' },
  { id: 'himnario', name: 'Himnario', full: 'Himnario', icon: 'music-notes' },
  { id: 'medios', name: 'Medios', full: 'Medios', icon: 'images' },
  { id: 'textos', name: 'Textos', full: 'Textos', icon: 'quotes' },
  { id: 'web', name: 'Sitios', full: 'Sitios web guardados', icon: 'globe' },
  { id: 'atajos', name: 'Atajos', full: 'Atajos', icon: 'star' },
];
const S = { tab: 'control', module: prefs.get('ventana.modulo', 'orden'), tema: prefs.get('ventana.tema', 'sistema') };
if (!MODULES.some((m) => m.id === S.module)) S.module = 'orden';

// ---- Las piezas ----
const abrir = (m) => openModule(m);
const aire = createAire({ isLocal: me.isLocal });
const orden = createOrden({ abrir });
const biblia = createBiblia({ abrir, can });
const himnario = createHimnario({ abrir, can });
const medios = createMedios({ abrir, can });
const textos = createTextos({ abrir, can });
const navegador = createNavegador({ activa: () => S.tab === 'navegador', abrirMedios: (id) => { openModule('medios'); if (id) medios.ir(id); } });
const web = createSitios({ abrir, can, abrirEnNavegador: (url) => { setTab('navegador'); navegador.abrirUrl(url); } });
const atajos = createAtajos();
const explorador = createExplorador({ abrirMedios: (id) => { openModule('medios'); if (id) medios.ir(id); },
  // Un disco nuevo, desde cualquier pestaña menos la del Explorador (ahí ya se ve aparecer en su lista).
  alConectar: (d) => { if (S.tab === 'explorador') return; disco = d; pintarAvisos(); setTimeout(() => { if (disco === d) { disco = null; pintarAvisos(); } }, 10_000); } });
let disco = null; // el último disco que se conectó y aún se avisa
const LISTOS = { orden, biblia, himnario, medios, textos, web, atajos };
const buscar = createBuscar({ abrir, preparar: (id) => orden.preparar(id), irBiblia: (ref, versionId) => biblia.ir(ref, versionId),
  irHimno: (n) => himnario.ir(n), irMedio: (id) => medios.ir(id) });
// Una capa a la vez (D-13): Buscar cierra Ajustes, y Ajustes cierra Buscar.
const ajustes = createAjustes({ me, puede: can, tema: () => S.tema, setTema: (k) => { S.tema = k; prefs.set('ventana.tema', k); aplicarTema(); escribirHash(); }, alAbrir: () => buscar.cerrar() });
const abrirBuscar = () => { ajustes.cerrar(); buscar.abrir(); };

const rail = h('nav', { class: 'rail', id: 'r-rail', dataset: { reg: 'rail' }, 'aria-label': 'Manna' });
const panel = h('section', { class: 'panel mod', id: 'r-panel', dataset: { reg: 'panel', region: '1' } });
const h1 = h('h1', { class: 'sr', id: 'h1' }, 'Manna');
const app = h('div', { class: 'app', id: 'app' }, rail, h('main', { class: 'tabmain', id: 'tabmain' }, h1, panel, h('div', { class: 'aircol' }, aire.air, aire.zona)));
document.body.prepend(h('div', { id: 'ventana' }, app));
document.body.append(h('div', { id: 'aviso', class: 'sr', 'aria-live': 'polite' }));

ajustes.caja.addEventListener('toggle', (e) => { rail.querySelector('[data-act="settings"]')?.setAttribute('aria-expanded', String(e.newState === 'open')); });
const abrirAjustes = () => ajustes.abrir();

// ---- El riel ----
function pintarRiel() {
  const p = state.projection;
  const sigueEnOrden = p?.item?.source?.orderId && p.next?.orderId && !p.next.inside && !(S.tab === 'control' && S.module === 'orden');
  repintar(rail,
    h('div', { class: 'logo', title: 'Manna' }, h('img', { src: '/marca.svg', alt: 'Manna', width: 27, height: 26 })),
    h('div', { class: 'tabs', role: 'group', 'aria-label': 'Pestañas (↑ ↓ para cambiar)', dataset: { roving: 'y' } },
      ...TABS.map((t) => h('button', { type: 'button', class: 'tab', id: `tab-${t.id}`, dataset: { tab: t.id }, 'aria-current': S.tab === t.id ? 'page' : 'false', 'aria-keyshortcuts': `Control+${t.key}`, title: `${t.name} · Ctrl+${t.key}`, onclick: () => setTab(t.id) },
        h('span', { class: 'disc' }, ic(t.icon)), h('span', { class: 'lbl' }, t.name)))),
    h('div', { class: 'rail-sep' }),
    h('span', { class: 'rail-cap', 'aria-hidden': 'true' }, 'Módulos'),
    h('div', { class: 'mods', role: 'group', 'aria-label': 'Módulos de Control', dataset: { roving: 'y' } },
      ...MODULES.map((m) => h('button', { type: 'button', class: 'mb', dataset: { modulo: m.id }, 'aria-pressed': String(S.tab === 'control' && S.module === m.id), title: `${m.full}${S.tab === 'control' ? '' : ' (abre Control)'}`, onclick: () => openModule(m.id) },
        h('span', { class: 'disc' }, ic(m.icon)), h('span', { class: 'lbl' }, m.name),
        m.id === 'orden' && sigueEnOrden ? [h('span', { class: 'dot', 'aria-hidden': 'true' }), h('span', { class: 'sr' }, ', lo que sigue está aquí')] : null))),
    h('div', { class: 'grow' }),
    h('div', { class: 'tools' },
      h('button', { type: 'button', class: 'mb plain', dataset: { act: 'search' }, 'aria-keyshortcuts': 'Control+K', title: 'Buscar en todo · Ctrl+K', onclick: () => abrirBuscar() }, h('span', { class: 'disc' }, ic('magnifying-glass')), h('span', { class: 'lbl' }, 'Buscar')),
      h('button', { type: 'button', class: 'mb plain', dataset: { act: 'settings' }, 'aria-expanded': String(ajustes.abierto()), 'aria-controls': 'ajustes', title: 'Ajustes', onclick: () => (ajustes.abierto() ? ajustes.cerrar() : abrirAjustes()) },
        h('span', { class: 'disc' }, ic('gear-six')), h('span', { class: 'lbl' }, 'Ajustes'))));
}

// ---- El panel: el módulo abierto en Control, o la pestaña ----
function pintarPanel() {
  const tab = S.tab;
  panel.className = `panel ${tab === 'control' ? 'mod' : tab === 'explorador' ? 'exp' : 'brw'}`;
  panel.setAttribute('aria-labelledby', 'mod-t');
  const pieza = tab === 'explorador' ? explorador : tab === 'navegador' ? navegador : LISTOS[S.module];
  if (panel.firstChild !== pieza.el) panel.replaceChildren(pieza.el);
  pieza.mostrar();
  navegador.colocar(); // fuera de su pestaña, sus vistas se esconden
  cortados(panel);
}
function pintarTodo() {
  app.dataset.tab = S.tab;
  h1.textContent = `Manna · ${TABS.find((t) => t.id === S.tab).name}`;
  aire.setCompact(S.tab !== 'control');
  pintarPanel();
  pintarRiel();
  pintarAvisos(); // en la pestaña Navegador el aviso de sesiones ya está en su página
}
function setTab(t) {
  if (!TABS.some((x) => x.id === t) || t === S.tab) return;
  S.tab = t;
  escribirHash();
  pintarTodo();
}
function openModule(m) {
  if (!MODULES.some((x) => x.id === m)) return;
  S.tab = 'control';
  S.module = m;
  prefs.set('ventana.modulo', m);
  escribirHash();
  pintarTodo();
  panel.querySelector('#mod-t')?.focus({ preventScroll: true });
}

// ---- El tema: el del sistema, o el elegido (Ajustes o #tema=claro|oscuro) ----
const oscuroMQ = matchMedia('(prefers-color-scheme: dark)');
function aplicarTema() {
  const oscuro = S.tema === 'oscuro' || (S.tema === 'sistema' && oscuroMQ.matches);
  document.documentElement.dataset.theme = oscuro ? 'dark' : 'light';
  document.querySelector('meta[name="theme-color"]').content = oscuro ? '#0a0a0b' : '#e8e8ec';
}
oscuroMQ.addEventListener('change', () => { if (S.tema === 'sistema') aplicarTema(); });

// ---- La dirección: #pestana=control|explorador|navegador&modulo=…&tema=claro|oscuro ----
function escribirHash() {
  const partes = [`pestana=${S.tab}`, `modulo=${S.module}`];
  if (S.tema !== 'sistema') partes.push(`tema=${S.tema}`);
  history.replaceState(null, '', `${location.pathname}${location.search}#${partes.join('&')}`);
}
function leerHash() {
  const H = new URLSearchParams(location.hash.slice(1));
  if (TABS.some((t) => t.id === H.get('pestana'))) S.tab = H.get('pestana');
  if (MODULES.some((m) => m.id === H.get('modulo'))) S.module = H.get('modulo');
  if (['claro', 'oscuro', 'sistema'].includes(H.get('tema'))) { S.tema = H.get('tema'); prefs.set('ventana.tema', S.tema); }
}
window.addEventListener('hashchange', () => { leerHash(); aplicarTema(); pintarTodo(); });

// ---- Teclado ----
// - Ctrl+1/2/3 cambian de pestaña y Ctrl+K abre Buscar, desde donde sea (también ⌘ en el Mac).
// - Teclas de emergencia: Mayús+B (Negro) y Mayús+C (Solo fondo), desde cualquier lado salvo
//   escribiendo en un campo (A-1, C-2, D-1).
// - ← → y AvPág RePág pasan dentro de lo que está al aire, salvo con el foco en una lista o rejilla que usa esas flechas,
//   en un deslizador o en un campo. Nunca saltan a otro elemento del orden: eso solo se hace en su módulo.
// - Intro proyecta una fila del Orden con el foco en ella. F6 salta entre el riel, el panel y la zona.
document.addEventListener('keydown', (ev) => {
  const t = ev.target;
  const typing = (t.tagName === 'INPUT' && !['range', 'button', 'checkbox', 'radio'].includes(t.type)) || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable;
  const mod = ev.ctrlKey || ev.metaKey;
  if (mod && !ev.altKey && !ev.shiftKey && ['1', '2', '3'].includes(ev.key)) {
    ev.preventDefault();
    buscar.cerrar();
    ajustes.cerrar();
    setTab(TABS[Number(ev.key) - 1].id);
    panel.querySelector('[data-home]')?.focus();
    return;
  }
  if (mod && !ev.altKey && ev.key.toLowerCase() === 'k') { ev.preventDefault(); if (buscar.abierto()) buscar.cerrar(); else abrirBuscar(); return; }
  if (buscar.abierto()) return;
  // Una capa de las piezas de Manna abierta (un menú, una ventana, los versículos al aire) atiende sus teclas.
  if (document.querySelector('.menu, .modal-backdrop')) return;
  if ((ev.key === 'PageDown' || ev.key === 'PageUp') && !mod) { ev.preventDefault(); pasar(ev.key === 'PageDown' ? 1 : -1); return; }
  if (S.tab === 'explorador' && explorador.tecla(ev)) return; // Cmd o Ctrl+A y Retroceso, antes de que `mod` los descarte
  if (typing || mod || ev.altKey) return;
  if (ev.shiftKey) {
    const k = ev.key.toLowerCase();
    if (k === 'b') { ev.preventDefault(); toggleMode('black'); return; }
    if (k === 'c') { ev.preventDefault(); toggleMode('clear'); return; }
  }
  if (ev.key === 'Escape') { aviso.cerrar?.(); disco = null; return; }
  if (ev.key === 'F6') {
    ev.preventDefault();
    const regiones = [rail, panel, aire.zona];
    const i = regiones.findIndex((r) => r.contains(t));
    const desde = i < 0 ? (ev.shiftKey ? regiones.length : -1) : i;
    const sig = regiones[(desde + (ev.shiftKey ? -1 : 1) + regiones.length) % regiones.length];
    const cand = [...sig.querySelectorAll('[tabindex="0"], button:not([disabled]):not([tabindex="-1"]), input:not([disabled]), a[href]')].find((el) => el.offsetParent !== null);
    (cand || sig.querySelector('[data-home]'))?.focus();
    return;
  }
  if (ajustes.caja.contains(t)) return;
  const lista = t.closest?.('[data-roving]');
  if (lista) {
    const to = rove(ev, lista);
    if (to) { if (to.dataset.tab) setTab(to.dataset.tab); return; }
  }
  if (S.tab === 'control' && LISTOS[S.module]?.tecla?.(ev)) return;
  if (t.type === 'range') return;
  if ((ev.key === 'ArrowRight' || ev.key === 'ArrowLeft') && state.projection?.item) { ev.preventDefault(); pasar(ev.key === 'ArrowRight' ? 1 : -1); }
});

// ---- Avisos del sistema, en el hueco del estado de los equipos ----
let conectada = true;
function pintarAvisos() {
  if (!conectada) aviso.poner({ texto: 'Sin conexión con Manna: reconectando…', icono: 'wifi-slash' });
  else if (state.system?.stale) aviso.poner({ texto: 'Manna se actualizó', boton: { t: 'Reiniciar', fn: guard(() => action('system.restart')) } });
  else if (disco) aviso.poner({ texto: `Se conectó ${disco.nombre}`, icono: 'hard-drives', cerrable: true, boton: { t: 'Abrirlo', fn: () => { const id = disco.id; disco = null; setTab('explorador'); explorador.abrir(id); } } });
  // E7 parte 4: Manna se cerró de golpe con sesiones abiertas en el navegador; se decide en su pestaña.
  else if (state.navegador?.recordarSesiones && S.tab !== 'navegador') aviso.poner({ texto: 'Quedaron sesiones abiertas en el navegador', icono: 'key', boton: { t: 'Revisar', fn: () => setTab('navegador') } });
  else aviso.poner(null);
}
onConnection((on) => { conectada = on; if (state.projection) pintarAvisos(); });
subscribe('system', pintarAvisos);
subscribe('navegador', pintarAvisos);
// AvPág y RePág con el foco dentro de una pestaña del Navegador: la página no las recibe y la app las cuenta en
// `navegador.tecla` ({ nombre, n }, E7 parte 6). Un `n` nuevo es una pulsación; el primero que llega solo se anota.
let teclaVista;
subscribe('navegador', (n) => {
  const t = n.tecla;
  if (teclaVista !== undefined && t && t.n !== teclaVista) pasar(t.nombre === 'PageDown' ? 1 : -1);
  teclaVista = t?.n ?? null;
});
watchBlocked({ isLocal: me.isLocal });

// ---- Arranque ----
leerHash();
aplicarTema();
escribirHash();
pintarTodo();
// El modo de la pantalla en el marco: con Negro o Solo fondo, lo que estaba al aire se marca «oculto» (sin rojo).
const pintarModo = () => { app.dataset.mode = modo(); };
subscribe('conexiones', pintarModo);
subscribe('projection', () => { pintarModo(); pintarRiel(); document.documentElement.dataset.listo = '1'; });
connect('control');
