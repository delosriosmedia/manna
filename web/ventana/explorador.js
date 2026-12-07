// La pestaña Explorador de la ventana principal (E8, parte 6 del plan): los lugares del equipo, los discos externos y los
// favoritos a un lado; la carpeta abierta en el centro (GET /api/archivos); y al pie, lo elegido y su importación
// (archivos.importar). Solo habla con el servidor por un lugar y una ruta dentro de él: nunca manda rutas del equipo.
import { action, api, onSignal, state, subscribe } from '/core/api.js';
import { h, menu, toast } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { barra } from './medios-elegido.js';
import { cortados, ic, repintar, say } from './piezas.js';

const FILTROS = [['', 'Todo'], ['imagen', 'Imágenes'], ['video', 'Videos'], ['audio', 'Audios'], ['biblia', 'Biblias'], ['letra', 'Letras']];
// Cada tipo de archivo: icono, cómo se llama y adónde se importa (los «otro» no se importan).
const TIPOS = {
  imagen: ['image', 'Imagen', 'imágenes', 'medios'], video: ['video', 'Video', 'videos', 'medios'], audio: ['music-note', 'Audio', 'audios', 'medios'],
  biblia: ['book-open-text', 'Biblia', 'Biblias', 'biblias'], letra: ['music-notes', 'Letra', 'letras', 'letras'], otro: ['file', 'Archivo', 'archivos'],
};
const DESTINOS = { medios: 'Importar a Medios', biblias: 'Importar a Biblias', letras: 'Importar a letras del himnario' };
const DE_LUGAR = { Escritorio: 'x-desktop', Documentos: 'file-text', Descargas: 'download-simple', 'Imágenes': 'images', Videos: 'video' };
const ES_MAC = /Mac/.test(navigator.platform);
const NO_HAY = 'Esto aún no está disponible en esta versión de Manna.';

const peso = (b) => {
  let i = 0;
  while (b >= 1024 && i < 3) { b /= 1024; i += 1; }
  return `${i ? b.toLocaleString('es-CO', { maximumFractionDigits: 1 }) : b} ${['B', 'KB', 'MB', 'GB'][i]}`;
};
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;
const noLlega = (e) => e.status === 404 || e.status === 501; // lo de la otra rama, todavía sin servidor
const util = (f) => !f.carpeta && f.tipo !== 'otro' && !f.nube; // lo que se puede elegir
const vacio = (icono, titulo, texto, ...botones) => h('div', { class: 'lempty' }, ic(icono), h('b', {}, titulo), texto && h('span', {}, texto), ...botones);

export function createExplorador({ abrirMedios, alConectar }) {
  let lugares = null; // null: aún no llega la lista
  let lugar = null;
  let ruta = [];
  let filtro = '';
  let filas = [];
  let total = 0;
  let siguiente = null;
  let truncado = false;
  let falla = null; // { texto, icono?, otra? } en vez de la carpeta
  let esperando = false; // la carpeta tarda (en Mac, quizá el aviso de permiso)
  let vista = prefs.get('ventana.explorador.vista') === 'lista' ? 'lista' : 'cuadricula';
  let elegidos = new Set();
  let ancla = null;
  let eligiendo = false; // la ventana del sistema para elegir una carpeta está abierta
  const fallos = new Map(); // tarea -> [{ nombre, motivo }]: lo que el servidor dice solo a esta ventana
  let importando = null; // { destino, n, antes, tarea?, p?, fin?: 'listo' | 'error', error? }
  let seq = 0; // la última carpeta pedida: lo que llega de una anterior se descarta
  let mostrada = false;

  const side = h('nav', { class: 'ex-side', 'aria-label': 'Lugares' });
  const head = h('div', { class: 'ex-head' });
  const grid = h('div', { class: 'ex-grid', 'aria-live': 'off' });
  const foot = h('footer', { class: 'ex-foot' });
  const el = h('div', { class: 'exroot' }, side, h('div', { class: 'ex-main' }, head, grid, foot));
  const actual = () => lugares?.find((l) => l.id === lugar);
  const vivo = (l) => l.disponible !== false;
  const aqui = (f) => [...ruta, f.nombre].join('/');

  // ---- Los lugares ----
  async function cargarLugares(avisar) {
    let nuevos;
    try { nuevos = (await api('/api/archivos/lugares')).lugares; } catch (e) { falla ||= { texto: e.message, icono: 'warning' }; pintar(); return; }
    const antes = lugares;
    lugares = nuevos;
    if (avisar && antes) nuevos.filter((l) => l.tipo === 'disco' && !antes.some((a) => a.id === l.id)).forEach(alConectar);
    // El lugar abierto se quitó (un disco que se sacó, un favorito que se quitó): se vuelve al primero.
    if (lugar && !(actual() && vivo(actual()))) {
      say(`${antes?.find((l) => l.id === lugar)?.nombre || 'El lugar'} ya no está`);
      lugar = null;
    }
    if (mostrada && !lugar) inicial(); else pintar();
  }
  function inicial() {
    const l = lugares.find((x) => x.tipo === 'carpeta' && vivo(x)) || lugares.find(vivo);
    if (!l) { falla = null; filas = []; pintar(); return; }
    lugar = l.id;
    ruta = [];
    ir(l.id);
  }
  onSignal((m) => {
    if (m?.archivos === 'memorias') cargarLugares(true);
    if (m?.archivos === 'importacion') { fallos.set(m.tarea, m.fallidos || []); pintarPie(); }
  });
  cargarLugares();

  const elegirCarpeta = async () => {
    if (eligiendo) return;
    eligiendo = true;
    pintarLado();
    try {
      const f = await action('archivos.favoritoElegir', {}, { timeout: 0 });
      await cargarLugares();
      if (f?.nombre) toast(`«${f.nombre}» está en favoritos.`);
    } catch (e) { toast(e.status === 409 || noLlega(e) ? (noLlega(e) ? NO_HAY : e.message) : e.message, e.status === 409 || noLlega(e) ? 'info' : 'error'); } // 409: ya hay otra ventana abierta
    eligiendo = false;
    pintarLado();
  };
  const favorita = async () => {
    try {
      const f = await action('archivos.favorito', { lugar, ruta: ruta.join('/') });
      await cargarLugares();
      toast(`«${f.nombre}» está en favoritos.`);
    } catch (e) { toast(e.message, 'error'); }
  };
  const quitar = async (l) => {
    try { await action('archivos.quitarFavorito', { lugar: l.id }); } catch (e) { if (e.status !== 404) { toast(e.message, 'error'); return; } }
    say(`Se quitó ${l.nombre} de favoritos`);
    await cargarLugares();
  };

  // ---- Recorrer carpetas ----
  const pedido = (desde) => `/api/archivos?${new URLSearchParams({ lugar, ruta: ruta.join('/'), tipo: filtro, desde })}`;
  async function ir(id, r = [], foco = null) {
    const mi = ++seq;
    const espera = setTimeout(() => { if (mi === seq) { esperando = true; pintarCuerpo(); } }, 900);
    [lugar, ruta] = [id, r];
    try {
      const p = await api(pedido(0), { timeout: 0 });
      if (mi !== seq) return;
      [filas, total, siguiente, truncado, falla] = [p.entradas, p.total, p.siguiente, Boolean(p.truncado), null];
      elegidos = new Set();
      ancla = null;
      importando &&= importando.fin ? null : importando;
    } catch (e) {
      if (mi !== seq) return;
      const raiz = !r.length;
      if (!raiz && (e.status === 404 || e.status === 400)) { toast(e.message); ir(id); return; } // la carpeta ya no está: al lugar
      filas = [];
      const permiso = ES_MAC && raiz && e.status === 404 && id.startsWith('lugar-');
      falla = permiso ? { texto: `macOS pide permiso para ver ${actual()?.nombre}: acéptalo en el aviso del sistema. Si ya lo negaste, actívalo en Ajustes del Sistema › Privacidad y seguridad.`, icono: 'warning', otra: true }
        : { texto: e.message, icono: 'warning', otra: e.status === 0 || e.status >= 500 };
      if (raiz && e.status === 404 && !permiso) cargarLugares();
    } finally { clearTimeout(espera); esperando = false; }
    pintar();
    if (foco) grid.querySelector(`[data-nombre="${CSS.escape(foco)}"]`)?.focus();
  }
  const atras = () => { if (ruta.length) ir(lugar, ruta.slice(0, -1), ruta.at(-1)); };
  async function verMas() {
    const mi = seq;
    try {
      const p = await api(pedido(siguiente), { timeout: 0 });
      if (mi !== seq) return;
      [filas, siguiente, truncado] = [filas.concat(p.entradas), p.siguiente, Boolean(p.truncado)];
      pintarCuerpo();
    } catch (e) { toast(e.message, 'error'); }
  }

  // ---- Elegir ----
  function elegir(f, ev) {
    if (!util(f)) return;
    const vis = filas.filter(util).map((x) => x.nombre);
    const suma = ev.metaKey || ev.ctrlKey || ev.detail === 0; // con el teclado (detail 0), Intro y Espacio suman o quitan
    if (ev.shiftKey && ancla && vis.includes(ancla)) {
      const [a, b] = [vis.indexOf(ancla), vis.indexOf(f.nombre)].sort((x, y) => x - y);
      elegidos = new Set([...(suma ? elegidos : []), ...vis.slice(a, b + 1)]);
    } else {
      if (suma) { elegidos = new Set(elegidos); if (!elegidos.delete(f.nombre)) elegidos.add(f.nombre); } // sumar o quitar uno
      else elegidos = new Set(elegidos.size === 1 && elegidos.has(f.nombre) ? [] : [f.nombre]); // solo este (o ninguno, si ya era el único)
      ancla = f.nombre;
    }
    marcar();
  }
  const elegirTodo = () => { elegidos = new Set(filas.filter(util).map((f) => f.nombre)); marcar(); say(`${plural(elegidos.size, 'elegido', 'elegidos')}`); };
  const quitarEleccion = () => { elegidos = new Set(); ancla = null; marcar(); };
  const pintarMarcas = () => grid.querySelectorAll('.fcell[aria-pressed]').forEach((c) => c.setAttribute('aria-pressed', String(elegidos.has(c.dataset.nombre))));
  function marcar() {
    if (importando?.fin) importando = null;
    pintarMarcas();
    pintarPie();
  }
  const bajo = (ev) => ev.target.closest('.fcell') && filas.find((f) => f.nombre === ev.target.closest('.fcell').dataset.nombre);
  // Un toque elige un archivo; una carpeta se abre con doble toque (o con Intro, que el navegador cuenta como clic sin detalle).
  grid.addEventListener('click', (ev) => {
    const f = bajo(ev);
    if (!f) return;
    if (!f.carpeta) elegir(f, ev);
    else if (ev.detail === 0) ir(lugar, [...ruta, f.nombre]);
  });
  grid.addEventListener('dblclick', (ev) => { const f = bajo(ev); if (f?.carpeta) ir(lugar, [...ruta, f.nombre]); });

  // ---- Importar ----
  const idsMedios = () => ['images', 'videos', 'audios'].flatMap((k) => (state.media?.[k] || []).map((x) => x.id));
  async function importar(destino, fs) {
    importando = { destino, n: fs.length, antes: new Set(idsMedios()), t0: Date.now() };
    pintarPie();
    try {
      importando.tarea = (await action('archivos.importar', { lugar, rutas: fs.map(aqui), destino }, { timeout: 0 }))?.tarea;
      seguir();
      setTimeout(seguir, 3200); // si la tarea ya terminó y salió de la lista antes de verla
    } catch (e) {
      importando = { fin: 'error', error: noLlega(e) ? NO_HAY : e.message };
      say(importando.error);
      pintarPie();
    }
  }
  // «Ver en Medios»: lo importado, elegido allí. Solo si algo entró en Medios.
  const verMedios = (imp, boton = true) => imp.destino === 'medios' && (imp.fin === 'listo' || idsMedios().some((id) => !imp.antes.has(id))) && (!boton || h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'ver-medios' },
    onclick: () => { const nuevo = idsMedios().find((id) => !imp.antes.has(id)); importando = null; abrirMedios(nuevo); pintarPie(); } }, ic('images'), 'Ver en Medios'));
  function seguir() {
    if (!importando?.tarea || importando.fin) return;
    const j = (state.jobs?.list || []).find((x) => x.id === importando.tarea);
    if (j?.state === 'error') Object.assign(importando, { fin: 'error', error: j.error || 'No se pudo importar.' });
    else if (j?.state === 'done' || (!j && Date.now() - importando.t0 > 3000)) { importando.fin = 'listo'; elegidos = new Set(); ancla = null; pintarMarcas(); } // terminó bien: la elección ya cumplió
    else importando.p = j?.progress == null ? null : Math.round(j.progress * 100);
    pintarPie();
  }
  subscribe('jobs', seguir);

  // ---- Dibujo ----
  function celda(f) {
    const [icono, etiqueta] = f.carpeta ? ['folder-simple', 'Carpeta'] : TIPOS[f.tipo];
    const meta = f.nube ? 'Solo en la nube' : [etiqueta, f.tamano != null && peso(f.tamano)].filter(Boolean).join(' · ');
    const elegible = util(f);
    const mini = !f.carpeta && !f.nube && (f.tipo === 'imagen' || f.tipo === 'video');
    return h('button', { type: 'button', class: 'fcell', dataset: { nombre: f.nombre, tipo: f.carpeta ? 'carpeta' : f.tipo },
      'aria-pressed': elegible ? String(elegidos.has(f.nombre)) : null, 'aria-disabled': !f.carpeta && !elegible ? 'true' : null,
      'aria-label': `${f.nombre}, ${meta}`, title: f.nube ? 'Solo está en la nube (OneDrive): ábrelo allí para tenerlo en este equipo' : !f.carpeta && !elegible ? 'Este tipo de archivo no se importa' : null },
    h('span', { class: 'fth' }, h('span', { class: 'fico' }, ic(icono)),
      mini && h('img', { src: `/api/archivos/miniatura?${new URLSearchParams({ lugar, ruta: aqui(f), ancho: 320 })}`, alt: '', loading: 'lazy', decoding: 'async', onerror: (e) => e.target.remove() }),
      elegible && h('span', { class: 'fck' }, ic('check', 'sm')),
      f.nube && h('span', { class: 'fnube' }, ic('cloud', 'sm'))),
    h('span', { class: 'ftx' }, h('b', { class: 'ell' }, f.nombre), h('span', { class: 'ell' }, meta)));
  }

  function pintarLado() {
    const l = lugares || [];
    const fila = (x) => {
      const apagado = !vivo(x);
      const boton = h('button', { type: 'button', class: 'place', dataset: { lugar: x.id }, 'aria-current': x.id === lugar ? 'true' : null, 'aria-disabled': apagado ? 'true' : null,
        title: apagado ? 'No está conectado' : x.nombre, onclick: () => { if (!apagado) ir(x.id); } },
      ic(x.tipo === 'carpeta' ? DE_LUGAR[x.nombre] || 'folder-simple' : x.tipo === 'disco' ? 'hard-drives' : 'star'),
      h('span', { class: 'pn' }, h('span', { class: 'ell' }, x.nombre), apagado && h('small', {}, 'No está conectado')));
      return x.tipo !== 'favorito' ? boton : h('div', { class: 'place-w' }, boton,
        h('button', { type: 'button', class: 'rb sm ghost', dataset: { act: 'mas', lugar: x.id }, 'aria-label': `Opciones de ${x.nombre}`, 'aria-haspopup': 'menu',
          onclick: (ev) => menu(ev.currentTarget, [{ label: 'Quitar de favoritos', icon: 'star', onclick: () => quitar(x) }]) }, ic('dots-three')));
    };
    const de = (tipo) => l.filter((x) => x.tipo === tipo).map(fila);
    const discos = de('disco');
    repintar(side,
      h('h2', { class: 'ex-t', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Explorador'),
      h('div', { class: 'grp' }, 'Lugares'), h('div', { class: 'ex-places', dataset: { grupo: 'lugares' } }, ...de('carpeta')),
      h('div', { class: 'grp' }, 'Discos'),
      h('div', { class: 'ex-places', dataset: { grupo: 'discos' } }, ...(discos.length ? discos : [h('p', { class: 'ps ex-sin' }, lugares ? 'Conecta una memoria o un disco: aparece aquí solo.' : 'Buscando…')])),
      h('div', { class: 'grp' }, 'Favoritos'),
      h('div', { class: 'ex-places', dataset: { grupo: 'favoritos' } }, ...de('favorito'),
        h('button', { type: 'button', class: 'place add', dataset: { act: 'anadir' }, 'aria-disabled': eligiendo ? 'true' : null, title: eligiendo ? 'Hay una ventana abierta para elegir la carpeta' : null, onclick: elegirCarpeta }, ic('plus'), h('span', { class: 'ell' }, eligiendo ? 'Elige en la ventana abierta…' : 'Añadir una carpeta…'))));
    cortados(side);
  }

  function pintarCabecera() {
    const l = actual();
    if (!l) { repintar(head); return; }
    const miga = [l.nombre, ...ruta];
    const filtros = FILTROS.map(([id, nombre]) => h('button', { type: 'button', class: 'fchip', dataset: { filtro: id || 'todo' }, 'aria-pressed': String(filtro === id), onclick: () => { filtro = id; ir(lugar, ruta); } }, nombre));
    const cambia = vista === 'lista' ? 'Ver en cuadrícula' : 'Ver en lista';
    repintar(head,
      h('div', { class: 'ex-bar' },
        h('button', { type: 'button', class: 'rb sm line', dataset: { act: 'atras' }, 'aria-label': 'Atrás', title: 'Atrás · Alt+←', disabled: !ruta.length, onclick: atras }, ic('arrow-left')),
        h('nav', { class: 'crumbs', 'aria-label': 'Ruta' }, ...miga.flatMap((n, i) => [i ? ic('caret-right', 'sm') : null, i === miga.length - 1
          ? h('span', { class: 'crumb cur ell', 'aria-current': 'page' }, n)
          : h('button', { type: 'button', class: 'crumb ell', dataset: { nivel: String(i) }, onclick: () => ir(lugar, ruta.slice(0, i)) }, n)])),
        !(l.tipo === 'favorito' && !ruta.length) && !falla && h('button', { type: 'button', class: 'btn sm btn-line', dataset: { act: 'favorita' }, 'aria-label': 'Añadir esta carpeta a favoritos', title: 'Añadir esta carpeta a favoritos', onclick: favorita }, ic('star', 'sm'), h('span', { class: 't' }, 'Añadir a favoritos'))),
      h('div', { class: 'ex-bar' },
        h('div', { class: 'fchips', role: 'group', 'aria-label': 'Mostrar', dataset: { roving: 'x' } }, ...filtros),
        h('button', { type: 'button', class: 'btn sm btn-line', dataset: { act: 'todo' }, disabled: !filas.some(util), onclick: elegirTodo }, 'Elegir todo'),
        h('button', { type: 'button', class: 'rb sm line', dataset: { act: 'vista' }, 'aria-label': cambia, title: cambia, onclick: () => { vista = vista === 'lista' ? 'cuadricula' : 'lista'; prefs.set('ventana.explorador.vista', vista); pintarCuerpo(); pintarCabecera(); } }, ic(vista === 'lista' ? 'squares-four' : 'rows'))));
    const c = head.querySelector('.crumbs');
    if (c) c.scrollLeft = c.scrollWidth;
    cortados(head);
  }

  function pintarCuerpo() {
    let nodos;
    const l = actual();
    if (falla) nodos = [vacio(falla.icono, 'No se pudo abrir', falla.texto, falla.otra && h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'reintentar' }, onclick: () => (lugar ? ir(lugar, ruta) : cargarLugares()) }, ic('arrow-clockwise'), 'Volver a intentar'))];
    else if (!lugares) nodos = [vacio('folder-simple', 'Buscando tus carpetas…')];
    else if (!l) nodos = [vacio('folder-simple', 'No hay carpetas para mostrar', 'Añade una carpeta a favoritos para entrar rápido.', h('button', { type: 'button', class: 'btn btn-line', onclick: elegirCarpeta }, ic('plus'), 'Añadir una carpeta…'))];
    else if (esperando) nodos = [vacio('folder-simple', 'Abriendo la carpeta…', ES_MAC && l.tipo === 'carpeta' ? `macOS pide permiso para ver ${l.nombre}: acéptalo en el aviso del sistema.` : null)];
    else if (!filas.length) nodos = [filtro ? vacio('folder-simple', `No hay ${FILTROS.find(([id]) => id === filtro)[1].toLowerCase()} en esta carpeta`, 'Elige «Todo» para ver lo demás.') : vacio('folder-simple', 'Esta carpeta está vacía')];
    else nodos = [h('div', { class: 'xgrid', dataset: { vista }, role: 'group', 'aria-label': 'Archivos', 'data-roving': vista === 'lista' ? 'y' : 'grid' }, ...filas.map(celda)),
      siguiente != null && h('button', { type: 'button', class: 'btn btn-line mas-ex', dataset: { act: 'vermas' }, onclick: verMas }, `Ver más · ${filas.length} de ${total}`),
      truncado && h('p', { class: 'ps ex-nota' }, ic('warning', 'sm'), 'Esta carpeta tiene demasiados archivos: se muestran los primeros 20 000.')];
    grid.dataset.sk = `ex-${lugar}-${ruta.join('/')}-${filtro}`;
    repintar(grid, ...nodos);
    cortados(grid);
  }

  function pintarPie() {
    const sel = filas.filter((f) => elegidos.has(f.nombre));
    const cuenta = {};
    const porDestino = {};
    for (const f of sel) { cuenta[f.tipo] = (cuenta[f.tipo] || 0) + 1; (porDestino[TIPOS[f.tipo][3]] ||= []).push(f); }
    const destinos = Object.keys(DESTINOS).filter((d) => porDestino[d]);
    const original = 'Importar copia: el original no se toca.';
    let titulo;
    let sub;
    let nota = null; // «el original no se toca», una sola vez en el pie
    let barraNodo = null;
    let botones;
    const imp = importando;
    if (imp && !imp.fin) {
      titulo = `Importando ${plural(imp.n, 'archivo', 'archivos')}…`;
      sub = original;
      barraNodo = barra({ texto: `Importando${imp.p != null ? ` ${imp.p} %` : '…'}`, p: imp.p });
      botones = [];
    } else if (imp?.fin === 'listo') {
      titulo = `Listo: ${plural(imp.n, 'archivo importado', 'archivos importados')}`;
      sub = `${original} ${imp.destino === 'medios' ? '' : 'Ya están en la carpeta de contenido.'}`.trim();
      botones = [verMedios(imp)];
    } else {
      titulo = sel.length ? plural(sel.length, 'elegido', 'elegidos') : 'Nada elegido';
      sub = sel.length ? `${Object.entries(cuenta).map(([t, n]) => `${n} ${TIPOS[t][n === 1 ? 1 : 2].toLowerCase()}`).join(' · ')}${destinos.length > 1 ? ' · cada uno va a su destino' : ''}`
        : 'Toca las fotos, los videos o los audios que quieras llevar a Medios';
      const malos = fallos.get(imp?.tarea) || [];
      barraNodo = imp?.error ? h('div', { class: 'mst mal', role: 'alert' }, ic('warning', 'sm'), h('div', { class: 'ex-err' },
        h('span', {}, malos.length ? `Se importaron ${imp.n - malos.length} de ${imp.n}. No se importó:` : imp.error),
        malos.length ? h('ul', {}, ...malos.slice(0, 3).map((x) => h('li', { class: 'ell' }, h('b', {}, x.nombre), `: ${x.motivo}`)), malos.length > 3 ? h('li', {}, `y ${malos.length - 3} más`) : null) : null)) : null;
      botones = sel.length ? destinos.map((d, i) => h('button', { type: 'button', class: `btn ${i ? 'btn-line' : 'btn-acc'}`, dataset: { act: `importar-${d}` }, onclick: () => importar(d, porDestino[d]) },
        ic('download-simple'), destinos.length > 1 ? `${DESTINOS[d]} (${porDestino[d].length})` : DESTINOS[d]))
        : [h('button', { type: 'button', class: 'btn btn-acc', dataset: { act: 'importar-medios' }, disabled: true }, ic('download-simple'), DESTINOS.medios)];
      if (imp?.fin === 'error' && verMedios(imp, false)) botones.unshift(verMedios(imp));
      if (sel.length) botones.unshift(h('button', { type: 'button', class: 'btn btn-soft sm', dataset: { act: 'quitar-eleccion' }, onclick: quitarEleccion }, 'Quitar la elección'));
      if (sel.length || imp) nota = original;
    }
    repintar(foot, h('div', { class: 'pf-t', 'aria-live': 'polite' }, h('b', {}, titulo), h('span', {}, sub), nota && h('span', { class: 'ex-orig' }, nota), barraNodo),
      h('div', { class: 'ex-acc' }, ...botones));
  }

  function pintar() { pintarLado(); pintarCabecera(); pintarCuerpo(); pintarPie(); }
  pintar();

  return {
    el,
    mostrar() { mostrada = true; if (lugares && !lugar && !falla) inicial(); },
    // Abrir un disco o un lugar desde afuera (el aviso «Se conectó…»).
    async abrir(id) { if (!lugares?.some((l) => l.id === id)) await cargarLugares(); if (lugares?.some((l) => l.id === id)) ir(id); },
    // Retroceso o Alt+← suben una carpeta; Cmd o Ctrl+A eligen todo. Solo con el foco dentro del Explorador.
    tecla(ev) {
      if (!el.contains(ev.target) || ev.target.closest('input, textarea, select')) return false;
      const mod = ev.ctrlKey || ev.metaKey;
      if (mod && !ev.altKey && !ev.shiftKey && ev.key.toLowerCase() === 'a') { ev.preventDefault(); elegirTodo(); return true; }
      if ((ev.key === 'Backspace' && !mod && !ev.altKey) || (ev.key === 'ArrowLeft' && ev.altKey && !mod)) { ev.preventDefault(); atras(); return true; }
      return false;
    },
  };
}
