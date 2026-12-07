// La pestaña Navegador de la ventana principal, con el navegador de verdad de E7 (rust/servidor/src/modulos/navegador.rs y
// prototipos/ui-rust/NAVEGADOR-API.md de la rama ui-prototipos). Cada pestaña es una vista web de la app que va ENCIMA de
// esta página, en el hueco que se le da con navegador.hueco { x, y, ancho, alto } (píxeles CSS de la ventana entera): el
// área 16:9 de la página, igual que saldrá proyectada. Se manda en cada cambio de tamaño y de pestaña; al salir de la
// pestaña Navegador o al abrir algo encima (Buscar, Ajustes, un menú, una ventana, el Historial o las Descargas), las
// vistas se esconden (navegador.mostrar { visible: false }), porque si no taparían lo de encima.
// Las órdenes solo valen desde la ventana principal (cookie manna-arranque) y con la app: sin ella, el servidor dice 409
// y aquí se dice con calma, sin mandar nada. «Cerrar todas las sesiones» va siempre a la vista (decisión 98).
// E7 parte 4: navegador.cerrarSesiones (vacía el perfil entero), navegador.cerrarEmergente { de } (la ventana de ingreso,
// que no tiene bordes), navegador.dejarSesiones y, en el estado, `sesiones`, `emergentes` [{ de, titulo }] y
// `recordarSesiones` (Manna se cerró de golpe con sesiones abiertas: se pregunta qué hacer).
import { action, api, state, subscribe } from '/core/api.js';
import { dialog, guard, h, pageZoom } from '/core/dom.js';
import { whenLabel } from '/core/time.js';
import { ic, repintar, say } from './piezas.js';
import { colorDe, letraDe } from './sitios.js';

const POR_PAGINA = 50;
const SIN_APP = 'El navegador solo funciona en la app de Manna';
const nombreDe = (p) => p.titulo || (() => { try { return new URL(p.url).hostname.replace(/^www\./, ''); } catch { return p.url || 'Pestaña nueva'; } })();
const tamano = (b) => (b == null ? '' : b >= 1024 ** 2 ? `${(b / 1024 ** 2).toFixed(1).replace('.', ',')} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);

export function createNavegador({ activa, abrirMedios }) {
  const el = h('div', { class: 'brroot' });
  let panel = null; // null | 'historial' | 'descargas'
  let nueva = false; // escribiendo la dirección de una pestaña nueva
  let historial = { entradas: [], total: 0, siguiente: null, cargado: false };
  let aviso = ''; // lo último que no salió, dicho con calma
  let enviado = ''; // el último hueco mandado
  const nav = () => state.navegador; // solo llega a la ventana principal
  const puede = () => Boolean(nav()?.disponible);
  const pestanas = () => nav()?.pestanas || [];
  const activaP = () => pestanas().find((p) => p.id === nav()?.activa) || null;
  const emergentes = () => nav()?.emergentes || [];
  // Lo que va encima de la proyección y la pestaña compartida tapa (S48: se nombra, sin decir «capas»).
  const tapa = () => (state.layers?.slots || []).filter((c) => c.kind && c.visible);

  // Una orden del navegador: los errores se dicen en la barra, sin el aviso rojo de guard().
  async function orden(tipo, datos = {}) {
    try {
      const r = await action(tipo, datos);
      if (aviso) { aviso = ''; pintar(); }
      return r;
    } catch (err) {
      aviso = /no reconoce/i.test(err.message) && /cerrarSesiones|cerrarEmergente/.test(tipo)
        ? 'Esta versión de Manna todavía no sabe hacerlo: llega con la próxima parte del navegador.' : err.message;
      pintar();
      return null;
    }
  }

  // ---- Barra ----
  const campo = h('input', { id: 'url', name: 'direccion', inputMode: 'url', placeholder: 'Escribe una dirección…', autocomplete: 'off', 'aria-label': 'Dirección' });
  campo.spellcheck = false;
  const ir = async () => {
    const url = campo.value.trim();
    if (!url || !puede()) return;
    const p = activaP();
    if (nueva || !p) await orden('navegador.abrir', { url });
    else await orden('navegador.ir', { id: p.id, url });
    nueva = false;
    campo.blur();
  };
  // Proyectar es compartir la pestaña viva, con sus sesiones (E7 parte 5, decisión de Ángel 2026-12-06).
  const compartir = () => { const p = activaP(); if (p) orden('navegador.compartir', { id: p.id }); };
  // Lo de antes, solo la dirección, queda para dejar la página lista en el orden del culto.
  const alOrden = guard(async () => {
    const p = activaP();
    if (!p?.url) return;
    const ya = (state.web?.pages || []).find((x) => x.url === p.url);
    const pagina = ya || await action('web.add', { url: p.url, name: nombreDe(p) });
    await action('order.add', { kind: 'web', data: { id: pagina.id } });
    say(`Añadida al orden: ${pagina.name}`);
  });

  // ---- «Cerrar todas las sesiones»: su propia ventana, que dice lo que se pierde ----
  const ses = h('dialog', { id: 'sesiones', 'aria-labelledby': 'ses-t', 'aria-describedby': 'ses-d' });
  ses.setAttribute('closedby', 'any');
  ses.addEventListener('close', () => colocar());
  document.body.append(ses);
  function preguntarSesiones() {
    const ps = pestanas();
    const nombres = ps.map(nombreDe);
    const lista = nombres.length > 1 ? `${nombres.slice(0, -1).join(', ')} y ${nombres.at(-1)}` : nombres[0] || '';
    const web = state.projection?.item?.kind === 'web' && state.projection.mode === 'live';
    let estado = '';
    const si = h('button', { type: 'button', class: 'btn btn-ink', dataset: { act: 'si' }, onclick: async () => {
      si.disabled = true;
      si.textContent = 'Cerrando las sesiones…'; // vaciar el perfil tarda un par de segundos
      const r = await orden('navegador.cerrarSesiones', {});
      si.disabled = false;
      si.textContent = 'Cerrar todas las sesiones';
      if (r !== null) { ses.close(); say('Se cerraron todas las sesiones del navegador'); } else { estado = aviso; aviso = ''; pinta(); }
    } }, 'Cerrar todas las sesiones');
    const pinta = () => repintar(ses,
      h('h2', { id: 'ses-t' }, '¿Cerrar todas las sesiones?'),
      h('p', { id: 'ses-d' }, 'El navegador de Manna queda como recién instalado. No se puede deshacer.'),
      h('ul', {},
        ps.length > 0 && h('li', {}, ic('x'), h('span', {}, `Se ${ps.length === 1 ? 'cierra la pestaña abierta' : `cierran las ${ps.length} pestañas abiertas`}${lista ? `: ${lista}` : ''}.`)),
        h('li', {}, ic('key'), h('span', {}, 'Cada sitio pedirá entrar otra vez. WhatsApp Web pedirá vincular el teléfono de nuevo.')),
        h('li', {}, ic('trash'), h('span', {}, 'Se borran las cookies, lo que guardan los sitios, la caché y el historial.')),
        web && h('li', {}, ic('eye-slash'), h('span', {}, h('b', {}, 'Hay una página al aire: '), 'si viene del navegador, deja de verse.')),
        h('li', {}, ic('check'), h('span', {}, 'Los sitios guardados en «Sitios» se quedan.'))),
      estado && h('p', { class: 'ses-err', role: 'alert' }, ic('warning-circle', 'sm'), estado),
      h('div', { class: 'foot' }, h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'no' }, autofocus: true, onclick: () => ses.close() }, 'Cancelar'), si));
    pinta();
    const p = document.getElementById('r-panel').getBoundingClientRect();
    document.documentElement.style.setProperty('--dlg-cut', `${Math.round(p.right + 8)}px`);
    document.documentElement.style.setProperty('--ses-x', `${Math.max(12, Math.round(p.left + (p.width - Math.min(480, innerWidth - 48)) / 2))}px`);
    ses.showModal();
    colocar();
  }

  // ---- Historial y Descargas: ocupan el sitio de la página mientras están abiertos ----
  const cargarHistorial = async (mas = false) => {
    try {
      const r = await api(`/api/navegador/historial?desde=${mas ? historial.siguiente : 0}&max=${POR_PAGINA}`);
      historial = { entradas: mas ? [...historial.entradas, ...r.entradas] : r.entradas, total: r.total, siguiente: r.siguiente, cargado: true };
    } catch (err) {
      historial = { ...historial, cargado: true, error: err.message };
    }
    pintar();
  };
  function borrarHistorial() {
    const box = dialog('Borrar el historial', h('p', {}, 'Se olvidan todas las páginas visitadas en el navegador de Manna. Las sesiones y las descargas se quedan.'),
      h('div', { class: 'row', style: 'justify-content: flex-end;' }, h('button', { class: 'btn', onclick: () => box.close() }, 'Cancelar'),
        h('button', { class: 'btn danger', onclick: async () => { if (await orden('navegador.borrarHistorial', {}) !== null) { box.close(); say('Historial borrado'); cargarHistorial(); } } }, 'Borrar')));
  }
  function vistaHistorial() {
    const { entradas, total, siguiente, cargado, error } = historial;
    return h('section', { class: 'brpanel', id: 'br-historial', 'aria-labelledby': 'brh-t' },
      h('header', {}, h('div', { class: 'grow' }, h('h3', { id: 'brh-t' }, 'Historial'), h('p', { class: 'ps' }, total ? `${total} ${total === 1 ? 'página' : 'páginas'}, de lo más nuevo a lo más viejo` : 'Lo que se abre en el navegador de Manna')),
        h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'borrar-historial' }, disabled: !total, onclick: borrarHistorial }, ic('trash', 'sm'), 'Borrar el historial'),
        h('button', { type: 'button', class: 'rb sm ghost', 'aria-label': 'Cerrar el historial', onclick: () => abrirPanel(null) }, ic('x'))),
      !cargado ? h('p', { class: 'ps' }, 'Cargando…')
        : error ? h('p', { class: 'ps' }, error)
          : !entradas.length ? h('div', { class: 'lempty' }, ic('clock-counter-clockwise'), h('b', {}, 'El historial está vacío'), h('span', {}, 'Aquí quedan las páginas que se abren en el navegador de Manna.'))
            : h('div', { class: 'brlist', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Páginas visitadas' },
              ...entradas.map((e) => h('button', { type: 'button', class: 'brrow', dataset: { url: e.url }, disabled: !puede(), title: puede() ? `Abrir ${e.url} en una pestaña nueva` : SIN_APP, onclick: async () => { await orden('navegador.abrir', { url: e.url }); abrirPanel(null); } },
                h('span', { class: 'fav', style: `background:${colorDe(e.url)}`, 'aria-hidden': 'true' }, letraDe(nombreDe({ titulo: e.titulo, url: e.url }))),
                h('span', { class: 'tt' }, h('b', { class: 'ell' }, e.titulo || e.url), h('span', { class: 'ell' }, e.url)), h('span', { class: 'when' }, whenLabel(e.hora)))),
              siguiente != null && h('button', { type: 'button', class: 'btn btn-soft sm', dataset: { act: 'mas-historial' }, onclick: () => cargarHistorial(true) }, `Ver más (${total - entradas.length})`)));
  }
  function vistaDescargas() {
    const ds = nav()?.descargas || [];
    const ESTADO = { bajando: 'Bajando…', lista: 'Lista para llevar a Medios', fallo: 'No terminó bien: vuelve a bajarla', importada: 'Ya está en Medios' };
    return h('section', { class: 'brpanel', id: 'br-descargas', 'aria-labelledby': 'brd-t' },
      h('header', {}, h('div', { class: 'grow' }, h('h3', { id: 'brd-t' }, 'Descargas'), h('p', { class: 'ps' }, 'Lo que se baja en el navegador queda aquí, sin abrirse. Las fotos, los videos y los audios se llevan a Medios.')),
        h('button', { type: 'button', class: 'rb sm ghost', 'aria-label': 'Cerrar las descargas', onclick: () => abrirPanel(null) }, ic('x'))),
      !ds.length ? h('div', { class: 'lempty' }, ic('download-simple'), h('b', {}, 'Ninguna descarga'), h('span', {}, 'Cuando un sitio baje un archivo, aparecerá aquí.'))
        : h('div', { class: 'brlist' }, ...ds.map((d) => h('div', { class: 'brrow dl', dataset: { descarga: String(d.id), estado: d.estado } },
          h('span', { class: 'ico' }, ic(d.estado === 'importada' ? 'check' : 'download-simple')),
          h('span', { class: 'tt' }, h('b', { class: 'ell' }, d.nombre), h('span', { class: 'ell' }, [ESTADO[d.estado] || d.estado, tamano(d.bytes)].filter(Boolean).join(' · '))),
          d.estado === 'lista' && h('button', { type: 'button', class: 'btn btn-acc sm', dataset: { act: 'importar' }, onclick: async () => { const r = await orden('navegador.importar', { id: d.id }); if (r) say(`${d.nombre} está en Medios`); } }, ic('images', 'sm'), 'Importar a Medios'),
          d.estado === 'importada' && h('button', { type: 'button', class: 'btn btn-line sm', onclick: () => abrirMedios(d.medio) }, 'Ver en Medios'),
          d.estado !== 'bajando' && h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'quitar-descarga' }, onclick: () => orden('navegador.quitarDescarga', { id: d.id }) }, 'Quitar')))));
  }
  function abrirPanel(cual) {
    panel = panel === cual ? null : cual;
    if (panel === 'historial') { historial.cargado = false; cargarHistorial(); }
    pintar();
    el.querySelector(panel ? `#br-${panel} h3` : '[data-act="historial"]')?.focus?.();
  }

  // ---- Dibujo ----
  function pintar() {
    const n = nav();
    const ps = pestanas();
    const p = activaP();
    const compartida = n?.compartida ?? null;
    const enAire = (x) => x?.id === compartida && state.projection?.item?.kind === 'share';
    if (document.activeElement !== campo) campo.value = nueva ? '' : p?.url || '';
    const descargas = (n?.descargas || []).filter((d) => d.estado === 'lista').length;
    const tabs = h('div', { class: 'br-tabs', role: 'group', 'aria-label': 'Pestañas de sitios', dataset: { roving: 'x' } },
      ...ps.map((x) => h('span', { class: 'br-tab', dataset: { sel: String(x.id === n?.activa) } },
        h('button', { type: 'button', class: 'go', dataset: { act: 'pestana', id: String(x.id) }, 'aria-current': x.id === n?.activa ? 'page' : 'false', title: x.url, onclick: () => { nueva = false; orden('navegador.elegir', { id: x.id }); } },
          h('span', { class: 'fv fav', style: `background:${colorDe(x.url)}`, 'aria-hidden': 'true' }, x.cargando ? h('span', { class: 'spin' }) : letraDe(nombreDe(x))), h('span', { class: 'ell' }, nombreDe(x)),
          enAire(x) && h('span', { class: 'air' }, state.projection.mode === 'live' ? '· al aire' : '· oculta')),
        h('button', { type: 'button', class: 'x', dataset: { act: 'cerrar-pestana', id: String(x.id) }, 'aria-label': `Cerrar ${nombreDe(x)}`, onclick: () => orden('navegador.cerrar', { id: x.id }) }, ic('x')))));
    let marco;
    if (!n) marco = h('div', { class: 'br-msg' }, ic('x-browser', 'lg'), h('b', {}, 'El navegador solo funciona en la ventana principal de Manna'), h('span', {}, 'Ábrelo en el equipo principal, en la ventana de la app.'));
    else if (!n.disponible) marco = h('div', { class: 'br-msg' }, ic('x-browser', 'lg'), h('b', {}, SIN_APP), h('span', {}, 'Aquí, en un navegador normal, no se pueden abrir pestañas. Abre Manna con su icono para usar el navegador; los sitios guardados se proyectan igual desde «Sitios».'));
    else if (!ps.length || nueva) marco = h('div', { class: 'br-msg' }, ic('globe', 'lg'), h('b', {}, ps.length ? 'Pestaña nueva' : 'Ninguna pestaña abierta'), h('span', {}, 'Escribe una dirección arriba, o abre un sitio guardado desde «Sitios».'));
    else marco = h('div', { class: 'br-hole', dataset: { hueco: '1' } }, p?.cargando && h('div', { class: 'br-load' }));
    const sinNada = !puede();
    repintar(el,
      h('h2', { class: 'sr', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Navegador'),
      h('div', { class: 'br-top' }, tabs,
        h('button', { type: 'button', class: 'rb sm ghost', dataset: { act: 'nueva' }, 'aria-label': 'Pestaña nueva', title: 'Pestaña nueva', disabled: sinNada, onclick: () => { nueva = true; pintar(); campo.focus(); } }, ic('plus')),
        h('div', { class: 'br-tools' },
          n?.sesiones === true && h('span', { class: 'br-ses', title: 'Hay cuentas abiertas en el navegador de Manna' }, ic('key', 'sm'), h('span', { class: 't' }, 'Sesiones guardadas')),
          h('button', { type: 'button', class: 'btn btn-line sm br-out', dataset: { act: 'sesiones' }, 'aria-haspopup': 'dialog', title: 'Borra cookies, datos de los sitios, caché e historial, y cierra las pestañas', onclick: preguntarSesiones },
            ic('trash', 'sm'), h('span', { class: 't' }, 'Cerrar todas las sesiones'), h('span', { class: 's' }, 'Cerrar sesiones')))),
      h('div', { class: 'br-bar' },
        h('button', { type: 'button', class: 'rb line', dataset: { act: 'atras' }, 'aria-label': 'Atrás', disabled: !p?.atras || sinNada, onclick: () => orden('navegador.atras', { id: p.id }) }, ic('arrow-left')),
        h('button', { type: 'button', class: 'rb line', dataset: { act: 'adelante' }, 'aria-label': 'Adelante', disabled: !p?.adelante || sinNada, onclick: () => orden('navegador.adelante', { id: p.id }) }, ic('arrow-left', 'flip')),
        h('button', { type: 'button', class: 'rb line', dataset: { act: 'recargar' }, 'aria-label': 'Recargar', disabled: !p || sinNada, onclick: () => orden('navegador.recargar', { id: p.id }) }, ic('arrow-clockwise')),
        h('form', { class: 'field', onsubmit: (e) => { e.preventDefault(); ir(); } }, ic('lock-simple', 'sm'), campo),
        h('button', { type: 'button', class: 'rb line', dataset: { act: 'al-orden' }, 'aria-label': 'Añadir esta página al orden', title: 'Añadir esta página al orden del culto (solo la dirección)', disabled: !p?.url || sinNada, onclick: () => alOrden() }, ic('list-plus')),
        p && p.id === compartida ? h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'proyectar' }, disabled: true }, ic('check'), 'Compartiendo')
          : h('button', { type: 'button', class: 'btn btn-acc', dataset: { act: 'proyectar' }, disabled: !p?.url || sinNada, title: 'Muestra en el proyector esta pestaña tal como se ve aquí, con sus sesiones', onclick: compartir }, ic('screencast'), 'Proyectar esta pestaña')),
      compartida != null && h('div', { class: 'br-pop', role: 'status', dataset: { compartida: String(compartida) } }, ic('screencast', 'sm'),
        h('span', { class: 'grow' }, `Se comparte «${nombreDe(pestanas().find((x) => x.id === compartida) || {})}»: el proyector la muestra tal cual${tapa().length ? `, encima de ${tapa().map((c) => `«${c.title}»`).join(' y ')}` : ''}.`),
        tapa().length > 0 && h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'ocultar-tapadas' }, onclick: guard(() => Promise.all(tapa().map((c) => action('layers.visible', { n: c.n, visible: false })))) }, 'Ocultarlos'),
        h('button', { type: 'button', class: 'btn btn-ink sm', dataset: { act: 'dejar-de-compartir' }, onclick: () => orden('navegador.dejarDeCompartir', {}) }, 'Dejar de compartir')),
      emergentes().map((e) => h('div', { class: 'br-pop', role: 'status' }, ic('key', 'sm'), h('span', { class: 'grow' }, `Hay una ventana de ingreso abierta${e.titulo ? `: ${e.titulo}` : ''}.`),
        h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'cerrar-emergente' }, onclick: () => orden('navegador.cerrarEmergente', { de: e.de }) }, ic('x', 'sm'), 'Cerrar la ventana de ingreso'))),
      n?.recordarSesiones && h('div', { class: 'br-pop', role: 'status' }, ic('key', 'sm'),
        h('span', { class: 'grow' }, 'Manna se cerró con sesiones abiertas en el navegador. ¿Se cierran o se dejan?'),
        h('button', { type: 'button', class: 'btn btn-line sm', dataset: { act: 'dejar-sesiones' }, onclick: () => orden('navegador.dejarSesiones', {}) }, 'Dejarlas'),
        h('button', { type: 'button', class: 'btn btn-ink sm', dataset: { act: 'cerrar-sesiones-ya' }, 'aria-haspopup': 'dialog', onclick: preguntarSesiones }, 'Cerrar las sesiones')),
      aviso && h('p', { class: 'br-aviso', role: 'status' }, ic('warning-circle', 'sm'), aviso),
      h('div', { class: 'br-stage' },
        panel === 'historial' ? vistaHistorial() : panel === 'descargas' ? vistaDescargas() : h('div', { class: 'br-frame' }, marco),
        h('div', { class: 'br-foot' },
          h('span', { class: 'ps grow' }, panel ? 'La página se esconde mientras esto está abierto.' : 'La vista es 16:9, igual que en el proyector.'),
          h('button', { type: 'button', class: 'btn btn-soft sm', dataset: { act: 'historial' }, 'aria-pressed': String(panel === 'historial'), onclick: () => abrirPanel('historial') }, ic('clock-counter-clockwise', 'sm'), 'Historial'),
          h('button', { type: 'button', class: 'btn btn-soft sm', dataset: { act: 'descargas' }, 'aria-pressed': String(panel === 'descargas'), onclick: () => abrirPanel('descargas') }, ic('download-simple', 'sm'), descargas ? `Descargas · ${descargas}` : 'Descargas'))));
    colocar();
  }

  // ---- El hueco de las vistas: dónde van y si se ven ----
  // Algo encima de la página: Buscar, Ajustes, un menú, una ventana de dom.js o la de las sesiones.
  const tapado = () => Boolean(document.querySelector('#buscar[open], #ajustes:popover-open, #sesiones[open], .menu, .modal-backdrop'));
  function colocar() {
    if (!puede()) return; // sin la app no se manda nada: el servidor diría 409
    const hueco = el.querySelector('[data-hueco]');
    const ver = activa() && el.isConnected && hueco && !panel && !tapado();
    let quiero = 'oculto';
    let datos = { x: 0, y: 0, ancho: 0, alto: 0 };
    if (ver) {
      const r = hueco.getBoundingClientRect();
      const z = pageZoom(); // con la interfaz ampliada, el hueco crece con ella
      datos = { x: Math.round(r.left * z), y: Math.round(r.top * z), ancho: Math.round(r.width * z), alto: Math.round(r.height * z) };
      quiero = JSON.stringify(datos);
    }
    if (quiero === enviado) return;
    enviado = quiero;
    // Sin pedir permiso a nadie: si falla, se intenta en el próximo cambio.
    if (ver) action('navegador.hueco', datos).then(() => action('navegador.mostrar', { visible: true })).catch(() => { enviado = ''; });
    else action('navegador.mostrar', { visible: false }).then(() => action('navegador.hueco', datos)).catch(() => { enviado = ''; });
  }
  new ResizeObserver(() => colocar()).observe(el);
  addEventListener('resize', () => colocar());
  new MutationObserver(() => colocar()).observe(document.body, { childList: true }); // menús y ventanas de dom.js
  new MutationObserver(() => colocar()).observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] }); // Buscar
  document.addEventListener('toggle', () => colocar(), true);
  document.addEventListener('close', () => colocar(), true);
  subscribe('navegador', () => { if (el.isConnected) pintar(); });
  subscribe('projection', () => { if (el.isConnected && pestanas().length) pintar(); });
  subscribe('layers', () => { if (el.isConnected && nav()?.compartida != null) pintar(); });

  return {
    el,
    mostrar: pintar,
    colocar,
    // Desde «Sitios»: abrir esa dirección en una pestaña nueva (si hay app).
    abrirUrl(url) { if (puede()) orden('navegador.abrir', { url }); else pintar(); },
  };
}
