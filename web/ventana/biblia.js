// Módulo Biblia de la ventana principal. A la izquierda lo que no se mueve (los libros, o los capítulos del libro elegido);
// a la derecha la lectura: la lista completa de versículos del capítulo, o los resultados de buscar palabras. Con «Proyectar»
// (projection.show) o «Añadir al orden» (order.add) se manda lo elegido; con «Comparar», el mismo pasaje en dos versiones (tipo
// «compare»). Las biblias, los libros, los capítulos y la búsqueda son del servidor; la versión, los recientes y lo de comparar
// son los mismos que guarda la Biblia de /control en este equipo (prefs).
import { action, api, state, subscribe } from '/core/api.js';
import { layerButton } from '/core/capas.js';
import { guard, h, menu } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { alcance, resultados } from './biblia-buscar.js';
import { cortados, crearPie, ic, kindIco, marcaAire, repintar } from './piezas.js';

const MAX_RECIENTES = 8;
const DOBLE_MS = 400;
const DISPOSICIONES = [['columns', 'Lado a lado'], ['rows', 'Una sobre otra']];
const enc = encodeURIComponent;
const rango = (a, b) => Array.from({ length: Math.abs(b - a) + 1 }, (_, i) => Math.min(a, b) + i);

export function createBiblia({ abrir, can }) {
  const el = h('div', { class: 'modroot' });
  const v = { versionId: null, libros: [], t: 'nt', b: null, c: null, sel: [], ancla: null, multi: false, q: '', err: '', capitulo: null, otra: null, fallo: false, bus: null, vez: 0, cmp: prefs.get('biblia.comparar', false) };
  const libros = new Map(); // versión -> libros
  const capitulos = new Map(); // `versión|libro|capítulo` -> { name, verses }
  let foco = null; // a dónde va el foco tras repintar
  let colocar = null; // 'center' | 'nearest' | 'aire': cómo llevar la lista a lo elegido o a lo que está al aire
  let toque = { n: 0, at: 0, salto: false }; // el último toque en un versículo: se reconoce el doble aquí, porque cada toque repinta
  let visto = ''; // lo que estaba al aire la última vez, para seguirlo solo cuando cambia

  const versiones = () => state.bible?.versions || [];
  const version = (id = v.versionId) => versiones().find((x) => x.id === id);
  const sigla = (id) => version(id)?.abbr || version(id)?.name || '';
  const nombreLibro = (n) => v.libros.find((b) => b.n === n)?.name || '';
  const libro = () => v.libros.find((x) => x.n === v.b);
  const comparando = () => v.cmp && versiones().length > 1;
  const segunda = () => {
    const l = versiones();
    return (l.find((x) => x.id === prefs.get('comparar.con') && x.id !== v.versionId) || l.find((x) => x.id !== v.versionId))?.id;
  };
  const disposicion = () => (DISPOSICIONES.some(([id]) => id === prefs.get('comparar.disposicion')) ? prefs.get('comparar.disposicion') : 'columns');
  const ultimo = () => v.capitulo?.verses?.at(-1)?.n || 0;

  async function capituloDe(id, b, c) {
    const k = `${id}|${b}|${c}`;
    if (!capitulos.has(k)) capitulos.set(k, await api(`/api/bible/${enc(id)}/chapter/${b}/${c}`));
    return capitulos.get(k);
  }
  const cargar = guard(async () => {
    const id = v.versionId;
    if (!id) return;
    if (!libros.has(id)) libros.set(id, (await api(`/api/bible/${enc(id)}/books`)).books || []);
    if (v.versionId !== id) return;
    v.libros = libros.get(id);
    const { b, c } = v;
    v.fallo = false;
    v.otra = null;
    if (b && c) {
      v.capitulo = capitulos.get(`${id}|${b}|${c}`) || null;
      if (!v.capitulo) { // el capítulo que llega: se pinta «cargando» mientras
        pintar();
        try { v.capitulo = await capituloDe(id, b, c); } catch { v.fallo = true; }
      }
      // La segunda versión puede no tener ese capítulo: entonces sus versículos faltan, sin más.
      if (comparando() && v.capitulo) v.otra = await capituloDe(segunda(), b, c).catch(() => ({ verses: [] }));
    } else v.capitulo = null;
    if (v.versionId === id && v.b === b && v.c === c) pintar();
  });
  function setVersion(id) {
    v.versionId = id;
    prefs.set('version', id);
    cargar();
  }
  // Abre un capítulo del libro elegido, con estos versículos elegidos.
  async function abrirCapitulo(c, sel = []) {
    Object.assign(v, { c, sel, ancla: null, bus: null, vez: v.vez + 1 });
    colocar = 'center';
    await cargar();
  }
  // Ir a un pasaje: { book, chapter, verseStart?, verseEnd? }.
  const ir = guard(async (ref) => {
    Object.assign(v, { b: ref.book, t: ref.book >= 40 ? 'nt' : 'at', err: '' });
    foco = '.pf .btn-acc';
    await abrirCapitulo(ref.chapter, ref.verseStart ? rango(ref.verseStart, ref.verseEnd || ref.verseStart) : []);
    if (v.sel.length && v.sel.at(-1) > ultimo()) {
      v.err = `${nombreLibro(v.b)} ${v.c} tiene ${ultimo()} versículos.`;
      v.sel = [];
      foco = '#cita';
      pintar();
    } else if (!v.sel.length) { foco = '[data-cap][aria-pressed="true"]'; pintar(); }
  });
  // Un resultado de la búsqueda lleva a su capítulo; un segundo toque enseguida lo proyecta (el primero ya cambió la lista).
  const abrirResultado = (r) => { toque = { n: r.verse, at: performance.now(), salto: true }; ir({ book: r.book, chapter: r.chapter, verseStart: r.verse }); };

  // ---- Lo elegido y lo que se hace con ello ----
  const clave = () => (v.b && v.c && v.sel.length ? { book: v.b, chapter: v.c, verseStart: v.sel[0], verseEnd: v.sel.at(-1) } : null);
  const referencia = (r) => `${nombreLibro(r.book)} ${r.chapter}:${r.verseStart}${r.verseEnd > r.verseStart ? `-${r.verseEnd}` : ''}`;
  const pedido = (ref) => (comparando()
    ? { kind: 'compare', data: { versions: [v.versionId, segunda()], ref, layout: disposicion() } }
    : { kind: 'verses', data: { versionId: v.versionId, ref } });
  function recordar(ref) {
    const reference = referencia(ref);
    const lista = prefs.get('recientes', []).filter((r) => r.reference !== reference);
    prefs.set('recientes', [{ reference, ref }, ...lista].slice(0, MAX_RECIENTES));
  }
  const proyectar = guard(async () => {
    const ref = clave();
    if (!ref) return;
    await action('projection.show', pedido(ref));
    recordar(ref);
    pintar();
  });
  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  const capa = can('layers.edit') && Object.assign(layerButton(() => {
    const ref = clave();
    return ref && { kind: 'verses', data: { versionId: v.versionId, ref }, title: referencia(ref) };
  }), { className: 'btn btn-line' });
  if (capa) capa.dataset.act = 'capa';

  function tocar(n, e) {
    const ahora = performance.now();
    if (!v.multi && !e.shiftKey && ahora - toque.at < DOBLE_MS && (toque.n === n || toque.salto)) {
      if (!toque.salto) v.sel = [n];
      toque = { n: 0, at: 0, salto: false };
      proyectar();
      return;
    }
    toque = { n, at: ahora, salto: false };
    if (e.shiftKey && v.sel.length) v.sel = rango(v.sel[0], n);
    else if (v.multi && v.ancla != null) { v.sel = rango(v.ancla, n); v.ancla = null; } else { v.sel = [n]; v.ancla = v.multi ? n : null; }
    pintar();
  }
  function extender(d) {
    if (!v.sel.length) return;
    v.sel = rango(v.sel[0], Math.min(Math.max(v.sel[0], v.sel.at(-1) + d), ultimo()));
    colocar = 'nearest';
    pintar();
  }
  // ↑ y ↓ mueven lo elegido; pasado el último (o el primero), siguen en el capítulo siguiente (o en el anterior).
  const mover = guard(async (d) => {
    const vs = v.capitulo?.verses || [];
    const de = d > 0 ? v.sel.at(-1) : v.sel[0];
    const i = de == null ? (d > 0 ? -1 : vs.length) : vs.findIndex((x) => x.n === de);
    const a = vs[i + d];
    if (a) { v.sel = [a.n]; v.ancla = null; colocar = 'nearest'; foco = `[data-verso="${a.n}"]`; pintar(); return; }
    const caps = libro()?.chapters || [];
    const otro = caps[caps.indexOf(v.c) + d];
    if (otro == null) return;
    await abrirCapitulo(otro);
    const nuevos = v.capitulo?.verses || [];
    if (!nuevos.length) return;
    v.sel = [(d > 0 ? nuevos[0] : nuevos.at(-1)).n];
    foco = `[data-verso="${v.sel[0]}"]`;
    pintar();
  });

  // ---- Buscar: una cita lleva a su capítulo; unas palabras salen en la columna derecha ----
  const buscar = guard(async (texto, limite = 40) => {
    v.q = texto;
    const q = texto.trim();
    if (!q || !v.versionId) return;
    const r = await api(`/api/bible/${enc(v.versionId)}/search?q=${enc(q)}&limit=${limite}&en=${alcance()}`);
    if (r.type === 'ref' && !r.more?.length) { v.q = ''; v.bus = null; await ir(r.ref); return; }
    v.err = '';
    v.bus = { q, res: r, limite };
    pintar();
  });

  // ---- Dibujo ----
  function izquierda() {
    if (!v.b) {
      const lista = v.libros.filter((x) => (v.t === 'nt' ? x.n >= 40 : x.n < 40));
      return [
        h('div', { class: 'bhead' }, h('div', { class: 'seg full', role: 'group', 'aria-label': 'Testamento', dataset: { roving: 'x' } },
          ...[['at', 'Antiguo'], ['nt', 'Nuevo']].map(([t, l]) => h('button', { type: 'button', dataset: { testamento: t }, 'aria-pressed': String(v.t === t), onclick: () => { v.t = t; pintar(); } }, l)))),
        h('div', { class: 'bscroll fade', dataset: { sk: `bl-${v.t}` } }, lista.length
          ? h('div', { class: 'bgrid', dataset: { roving: 'grid' }, role: 'group', 'aria-label': 'Libros' },
            ...lista.map((x) => h('button', { type: 'button', class: 'bb ell', dataset: { libro: String(x.n) }, onclick: () => { Object.assign(v, { b: x.n, c: null, sel: [], bus: null }); foco = '[data-cap]'; pintar(); } }, x.name)))
          : h('p', { class: 'ps' }, 'Leyendo los libros…')),
      ];
    }
    return [
      h('div', { class: 'bhead' }, h('span', { class: 'chip' }, h('span', { class: 'ell' }, nombreLibro(v.b)),
        h('button', { type: 'button', dataset: { quitar: 'libro' }, 'aria-label': `Quitar ${nombreLibro(v.b)}`, onclick: () => { Object.assign(v, { b: null, c: null, sel: [], bus: null, capitulo: null }); foco = '#cita'; pintar(); } }, ic('x')))),
      h('div', { class: 'bscroll fade', dataset: { sk: `bc-${v.b}` } },
        h('div', { class: 'ngrid capis', dataset: { roving: 'grid' }, role: 'group', 'aria-label': 'Capítulos' },
          ...(libro()?.chapters || []).map((n) => h('button', { type: 'button', class: 'nb', dataset: { cap: String(n) }, 'aria-pressed': String(n === v.c), 'aria-label': `Capítulo ${n}`, onclick: () => abrirCapitulo(n) }, String(n))))),
    ];
  }

  function recientes() {
    const lista = prefs.get('recientes', []).filter((r) => r?.ref?.book);
    const ref = clave();
    return lista.length > 0 && [h('div', { class: 'grp' }, 'Recientes'),
      h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Pasajes recientes' },
        ...lista.map((r) => {
          const on = ref && r.ref.book === ref.book && r.ref.chapter === ref.chapter && r.ref.verseStart === ref.verseStart && (r.ref.verseEnd ?? r.ref.verseStart) === ref.verseEnd;
          const n = (r.ref.verseEnd ?? r.ref.verseStart) - r.ref.verseStart + 1;
          return h('button', { type: 'button', class: 'prow', dataset: { reciente: r.reference }, 'aria-pressed': String(Boolean(on)), onclick: () => ir(r.ref) },
            kindIco('verses'), h('span', { class: 'tt' }, h('b', { class: 'ell' }, r.reference), h('span', { class: 'ell' }, `${n} ${n > 1 ? 'versículos' : 'versículo'}`)));
        }))];
  }

  function derecha(vivo) {
    if (v.bus) {
      const r = resultados({ bus: v.bus, version: version(), ir, abrir: abrirResultado, buscar, cerrar: () => { v.bus = null; v.q = ''; foco = '#cita'; pintar(); } });
      return [r.cabeza, h('div', { class: 'bscroll fade', dataset: { sk: 'bd-buscar' } }, r.cuerpo)];
    }
    if (!v.c) {
      return [h('div', { class: 'bscroll fade', dataset: { sk: 'bd-inicio' } },
        v.b ? h('div', { class: 'lempty' }, h('b', {}, 'Elige un capítulo'), h('span', {}, `para leer aquí ${nombreLibro(v.b)}, versículo por versículo.`))
          : [h('div', { class: 'grp' }, 'Cómo buscar'), h('p', { class: 'ps' }, 'Una cita: jn 3 16, sal 23, 1 co 13:4-7, o una que cruce capítulos: jn 3:16-4:2.'),
            h('p', { class: 'ps', style: 'margin-top:6px' }, 'Unas palabras: amor eterno, buen pastor. Los resultados salen aquí.')],
        recientes())];
    }
    if (!v.capitulo) {
      return [h('div', { class: 'bscroll' }, v.fallo
        ? h('div', { class: 'lempty' }, h('b', {}, 'No se pudo leer el capítulo'), h('span', {}, 'Mira si sigue la conexión con Manna.'), h('button', { type: 'button', class: 'btn btn-line', onclick: () => cargar() }, 'Intentar otra vez'))
        : h('div', { class: 'lempty', role: 'status', 'aria-busy': 'true' }, h('b', {}, `Cargando ${nombreLibro(v.b)} ${v.c}…`)))];
    }
    const vs = v.capitulo.verses || [];
    const cursor = v.sel[0] ?? vs[0]?.n;
    const otra = comparando() ? v.otra : null;
    const sub = v.multi ? (v.ancla == null ? 'Toca el primer versículo del tramo' : `Desde el ${v.ancla}: toca el último`) : `${vs.length} ${vs.length === 1 ? 'versículo' : 'versículos'}`;
    const filas = vs.map(({ n, text }) => {
      const on = v.sel.includes(n);
      const aire = vivo && n >= vivo.verseStart && n <= vivo.verseEnd;
      const tuyo = otra?.verses?.find((x) => x.n === n)?.text;
      return h('button', { type: 'button', class: `vrow${aire ? ' aire' : ''}`, dataset: { verso: String(n) }, 'aria-pressed': String(on), tabIndex: n === cursor ? 0 : -1, onclick: (e) => tocar(n, e) },
        h('span', { class: 'vh' }, h('span', { class: 'n' }, String(n)), h('span', { class: 'vm' }, on && ic('check', 'sm'), aire && marcaAire())),
        h('span', { class: 'tx' }, text),
        otra && on && h('span', { class: 'tx cmp' }, h('b', {}, sigla(segunda())), ' ', tuyo ?? 'Este versículo no está en esa versión.'));
    });
    return [
      h('div', { class: 'vtools' },
        h('div', { class: 'vt', role: 'status' }, h('b', { class: 'ell' }, `${nombreLibro(v.b)} ${v.c}`), h('span', { class: 'ell' }, sub)),
        h('button', { type: 'button', class: 'btn sm btn-soft', dataset: { act: 'varios' }, 'aria-pressed': String(v.multi), title: 'Elegir un tramo sin Mayús: toca el primer versículo y el último', onclick: () => { v.multi = !v.multi; v.ancla = null; pintar(); } }, ic('rows', 'sm'), 'Varios'),
        h('button', { type: 'button', class: 'rb sm', dataset: { act: 'menos' }, disabled: v.sel.length < 2, 'aria-label': 'Quitar el último versículo', title: 'Quitar el último versículo', onclick: () => extender(-1) }, ic('minus')),
        h('button', { type: 'button', class: 'rb sm', dataset: { act: 'mas' }, disabled: !v.sel.length || v.sel.at(-1) >= ultimo(), 'aria-label': 'Sumar el versículo siguiente', title: 'Sumar el versículo siguiente', onclick: () => extender(1) }, ic('plus'))),
      h('div', { class: 'bscroll fade', role: 'group', 'aria-label': `Versículos de ${nombreLibro(v.b)} ${v.c}`, dataset: { sk: `bv-${v.b}-${v.c}-${v.vez}` } },
        vs.length ? h('div', { class: 'vlist' }, ...filas) : h('div', { class: 'lempty' }, h('b', {}, 'Este capítulo no tiene versículos en esta versión'))),
    ];
  }

  function pintar() {
    const ver = version();
    const live = state.projection?.item;
    const vivo = live && (live.kind === 'verses' ? live.versionId : live.kind === 'compare' ? live.sides?.[0]?.versionId : null) === v.versionId
      && live.ref?.book === v.b && live.ref?.chapter === v.c ? live.ref : null;
    const ref = clave();
    const cargando = Boolean(v.c && !v.capitulo && !v.fallo);
    const elegirVersion = versiones().length > 1 && h('button', {
      type: 'button', class: 'btn sm btn-soft', 'aria-haspopup': 'menu', title: 'Versión de la Biblia', dataset: { act: 'version' },
      onclick: (e) => menu(e.currentTarget, versiones().map((x) => ({ label: x.abbr ? `${x.name} (${x.abbr})` : x.name, note: x.id === v.versionId ? 'elegida' : null, onclick: () => setVersion(x.id) }))),
    }, ver?.abbr || ver?.name || 'Versión', ic('caret-down', 'sm'));
    const poder = versiones().length > 1;
    const comparar = versiones().length > 0 && h('button', {
      type: 'button', class: 'btn sm btn-soft', dataset: { act: 'comparar' }, 'aria-pressed': String(comparando()), disabled: !poder,
      title: poder ? 'El mismo pasaje en dos versiones' : 'Para comparar hacen falta dos biblias en «Contenido/Biblias»', 'aria-label': 'Comparar',
      onclick: () => { v.cmp = !v.cmp; prefs.set('biblia.comparar', v.cmp); cargar(); },
    }, ic('columns', 'sm'), h('span', { class: 't' }, 'Comparar'));
    const cmpbar = comparando() && h('div', { class: 'cmpbar' },
      h('span', { class: 'ps' }, 'Comparar con'),
      h('button', { type: 'button', class: 'btn sm btn-soft', 'aria-haspopup': 'menu', dataset: { act: 'version2' }, title: 'Segunda versión',
        onclick: (e) => menu(e.currentTarget, versiones().filter((x) => x.id !== v.versionId).map((x) => ({ label: x.abbr ? `${x.name} (${x.abbr})` : x.name, note: x.id === segunda() ? 'elegida' : null, onclick: () => { prefs.set('comparar.con', x.id); cargar(); } }))) },
      sigla(segunda()), ic('caret-down', 'sm')),
      h('div', { class: 'seg', role: 'group', 'aria-label': 'Disposición en pantalla', dataset: { roving: 'x' } },
        ...DISPOSICIONES.map(([id, l]) => h('button', { type: 'button', dataset: { disp: id }, title: l, 'aria-label': l, 'aria-pressed': String(disposicion() === id), onclick: () => { prefs.set('comparar.disposicion', id); pintar(); } }, ic(id, 'sm'), h('span', { class: 't' }, l)))));
    const cita = h('input', { id: 'cita', name: 'cita', placeholder: 'Una cita (jn 3 16) o unas palabras…', autocomplete: 'off', 'aria-label': 'Buscar una cita o unas palabras', 'aria-invalid': String(Boolean(v.err)), 'aria-describedby': 'cita-err', value: v.q,
      oninput: (e) => { v.q = e.target.value; if (v.err) { v.err = ''; el.querySelector('#cita-err').replaceChildren(); e.target.setAttribute('aria-invalid', 'false'); e.target.closest('.field').removeAttribute('data-bad'); } } });
    cita.spellcheck = false;
    if (capa) capa.disabled = !ref;
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Biblia'), h('p', { class: 'ps' }, ver?.name || 'Sin biblias')), comparar, elegirVersion),
      h('div', { class: 'bib-tools' },
        h('form', { class: 'field', role: 'search', dataset: v.err ? { bad: '1' } : {}, onsubmit: (e) => { e.preventDefault(); buscar(cita.value); } },
          cita, h('button', { type: 'submit', class: 'rb ink', 'aria-label': 'Ir a la cita o buscar', title: 'Ir a la cita o buscar' }, ic('magnifying-glass'))),
        h('div', { class: 'ferr', id: 'cita-err', role: 'alert' }, ...(v.err ? [ic('warning-circle'), h('span', {}, v.err)] : [])), cmpbar),
      !versiones().length
        ? h('div', { class: 'bib-body vacio' }, h('div', { class: 'lempty' }, h('b', {}, 'No hay biblias instaladas'), h('span', {}, 'Copia archivos .xmm o .xml en la carpeta «Contenido/Biblias» del equipo principal: aparecen aquí solos.')))
        : h('div', { class: 'bib-body', dataset: { libro: v.b ? '1' : '0', buscar: v.bus ? '1' : '0' } }, h('div', { class: 'bcol izq' }, izquierda()), h('div', { class: 'bcol der', 'aria-busy': String(cargando) }, derecha(vivo))),
      pie({ titulo: ref ? referencia(ref) : 'Elige versículos', sub: ref ? [ver?.name, comparando() && sigla(segunda())].filter(Boolean).join(' · ') : 'Toca un versículo; con Mayús, un tramo',
        pedido: ref && pedido(ref), proyectar: ref ? () => proyectar() : null, extra: [capa] }));
    cortados(el);
    // Cuando la lista ya está dibujada: el foco y llevarla a lo elegido (o a lo que está al aire).
    if (cargando) return;
    if (foco) { const x = el.querySelector(foco); if (x && !x.disabled) { x.focus({ preventScroll: true }); foco = null; } }
    if (colocar) {
      const marcados = [...el.querySelectorAll('.vrow[aria-pressed="true"]')];
      const x = colocar === 'aire' ? el.querySelector('.vrow.aire') : colocar === 'nearest' ? marcados.at(-1) : marcados[0] || el.querySelector('.vrow.aire');
      x?.scrollIntoView({ block: colocar === 'center' ? 'center' : 'nearest' });
      colocar = null;
    }
  }

  subscribe('bible', ({ versions }) => {
    const hay = (id) => versions.some((x) => x.id === id);
    const id = [v.versionId, prefs.get('version')].find(hay) || versions[0]?.id || null;
    if (id !== v.versionId) setVersion(id); else pintar();
  });
  subscribe('projection', () => {
    // Al pasar de versículo lo que está al aire de este capítulo, la lista lo trae a la vista si se salió de ella.
    const live = state.projection?.item?.ref;
    const k = live ? `${live.book}.${live.chapter}.${live.verseStart}` : '';
    if (k !== visto) { visto = k; if (k && live.book === v.b && live.chapter === v.c) colocar = 'aire'; }
    if (v.capitulo || v.bus) pintar();
  });

  return {
    el,
    mostrar: pintar,
    ir: (ref, versionId) => { if (versionId && versionId !== v.versionId && versiones().some((x) => x.id === versionId)) { v.versionId = versionId; prefs.set('version', versionId); } ir(ref); },
    // «/» lleva al campo; ↑ ↓ recorren los versículos; Intro proyecta lo elegido (o el resultado con el foco).
    tecla(ev) {
      const t = ev.target;
      const en = t === document.body || t.matches?.('[data-verso]');
      if (ev.key === '/') { ev.preventDefault(); const c = el.querySelector('#cita'); c?.focus(); c?.select(); return true; }
      if (ev.key === 'Enter' && t.matches?.('[data-hit]')) {
        ev.preventDefault();
        const [book, chapter, verse] = t.dataset.hit.split('.').map(Number);
        ir({ book, chapter, verseStart: verse }).then(() => proyectar());
        return true;
      }
      if (!en || !v.capitulo || v.bus) return false;
      if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') { ev.preventDefault(); mover(ev.key === 'ArrowDown' ? 1 : -1); return true; }
      if (ev.key === 'Enter') {
        ev.preventDefault();
        const n = Number(t.dataset?.verso);
        if (n && !v.sel.includes(n)) v.sel = [n];
        proyectar();
        return true;
      }
      return false;
    },
  };
}
