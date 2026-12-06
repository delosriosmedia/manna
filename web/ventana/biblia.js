// Módulo Biblia de la ventana principal: escribir una cita o elegir libro, capítulo y versículos, verlos antes de
// proyectarlos y «Proyectar» (projection.show) o «Añadir al orden» (order.add). Las biblias, los libros, los capítulos y
// la lectura de una cita son los del servidor; la versión elegida y los recientes, los mismos que guarda la Biblia de
// /control en este equipo (prefs «version» y «recientes»).
import { action, api, state, subscribe } from '/core/api.js';
import { guard, h, menu } from '/core/dom.js';
import { prefs } from '/core/prefs.js';
import { cortados, ic, kindIco, repintar, say } from './piezas.js';

const MAX_RECIENTES = 8;
const AÑADIDO_MS = 6000;

export function createBiblia({ abrir }) {
  const el = h('div', { class: 'modroot' });
  const v = { versionId: null, libros: [], t: 'nt', b: null, c: null, sel: [], q: '', err: '', capitulo: null };
  const libros = new Map(); // versión -> libros
  const capitulos = new Map(); // `versión|libro|capítulo` -> { name, verses }
  let añadido = null; // { id, titulo, at }: lo último añadido al orden, para «Deshacer»
  let foco = null; // a dónde va el foco tras repintar

  const versiones = () => state.bible?.versions || [];
  const version = () => versiones().find((x) => x.id === v.versionId);
  const nombreLibro = (n) => v.libros.find((b) => b.n === n)?.name || '';

  const cargar = guard(async () => {
    const id = v.versionId;
    if (!id) return;
    if (!libros.has(id)) libros.set(id, (await api(`/api/bible/${encodeURIComponent(id)}/books`)).books || []);
    if (v.versionId !== id) return;
    v.libros = libros.get(id);
    if (v.b && v.c) {
      const clave = `${id}|${v.b}|${v.c}`;
      if (!capitulos.has(clave)) capitulos.set(clave, await api(`/api/bible/${encodeURIComponent(id)}/chapter/${v.b}/${v.c}`));
      v.capitulo = capitulos.get(clave);
    } else v.capitulo = null;
    pintar();
  });
  function setVersion(id) {
    v.versionId = id;
    prefs.set('version', id);
    cargar();
  }
  // Ir a un pasaje: { book, chapter, verseStart?, verseEnd? }.
  const ir = guard(async (ref) => {
    v.b = ref.book;
    v.c = ref.chapter;
    v.t = ref.book >= 40 ? 'nt' : 'at';
    v.sel = ref.verseStart ? Array.from({ length: (ref.verseEnd || ref.verseStart) - ref.verseStart + 1 }, (_, i) => ref.verseStart + i) : [];
    v.err = '';
    await cargar();
    const max = v.capitulo?.verses?.length || 0;
    if (v.sel.length && v.sel.at(-1) > max) {
      v.err = `${nombreLibro(v.b)} ${v.c} tiene ${max} versículos.`;
      v.sel = [];
      foco = '#cita';
    } else foco = v.sel.length ? '.pf .btn-acc' : '.ngrid.big [tabindex="0"]';
    pintar();
  });

  const clave = () => (v.b && v.c && v.sel.length ? { book: v.b, chapter: v.c, verseStart: v.sel[0], verseEnd: v.sel.at(-1) } : null);
  const referencia = (ref) => `${nombreLibro(ref.book)} ${ref.chapter}:${ref.verseStart}${ref.verseEnd > ref.verseStart ? `-${ref.verseEnd}` : ''}`;
  function recordar(ref) {
    const reference = referencia(ref);
    const lista = prefs.get('recientes', []).filter((r) => r.reference !== reference);
    prefs.set('recientes', [{ reference, ref }, ...lista].slice(0, MAX_RECIENTES));
  }
  const proyectar = guard(async () => {
    const ref = clave();
    if (!ref) return;
    await action('projection.show', { kind: 'verses', data: { versionId: v.versionId, ref } });
    recordar(ref);
    pintar();
  });
  const alOrden = guard(async () => {
    const ref = clave();
    if (!ref) return;
    const it = await action('order.add', { kind: 'verses', data: { versionId: v.versionId, ref } });
    añadido = { id: it.id, titulo: it.title, at: Date.now() };
    say(`Añadido al final del orden: ${it.title}`);
    foco = '[data-act="deshacer"]';
    pintar();
    setTimeout(() => { if (añadido && Date.now() - añadido.at >= AÑADIDO_MS) { añadido = null; pintar(); } }, AÑADIDO_MS);
  });
  const deshacer = guard(async () => {
    if (!añadido) return;
    const { id } = añadido;
    añadido = null;
    await action('order.remove', { id });
    say('Se quitó del orden');
    foco = '[data-act="alorden"]';
    pintar();
  });

  const buscarCita = guard(async (texto) => {
    v.q = texto;
    const q = texto.trim();
    if (!q || !v.versionId) return;
    const r = await api(`/api/bible/${encodeURIComponent(v.versionId)}/search?q=${encodeURIComponent(q)}&limit=1`);
    if (r.type !== 'ref') {
      v.err = 'No encontré esa cita. Prueba así: jn 3 16 (para buscar palabras, usa Buscar · Ctrl K)';
      foco = '#cita';
      pintar();
      return;
    }
    v.q = '';
    await ir(r.ref);
  });

  function pintar() {
    const ver = version();
    const { b, c, sel } = v;
    const live = state.projection?.item;
    const vivo = live && live.kind === 'verses' && live.versionId === v.versionId && live.ref?.book === b && live.ref?.chapter === c ? live.ref : null;
    const alAire = state.projection?.mode === 'live';

    // ---- Elegir: testamento y libro, capítulo, versículos ----
    let elegir;
    if (!versiones().length) {
      elegir = h('div', { class: 'lempty' }, h('b', {}, 'No hay biblias instaladas'), h('span', {}, 'Copia archivos .xmm o .xml en la carpeta «Contenido/Biblias» del equipo principal: aparecen aquí solos.'));
    } else if (!b) {
      const lista = v.libros.filter((x) => (v.t === 'nt' ? x.n >= 40 : x.n < 40));
      elegir = [
        h('div', { class: 'seg full', role: 'group', 'aria-label': 'Testamento', style: 'margin-bottom:12px', dataset: { roving: 'x' } },
          ...[['at', 'Antiguo'], ['nt', 'Nuevo']].map(([t, l]) => h('button', { type: 'button', dataset: { testamento: t }, 'aria-pressed': String(v.t === t), onclick: () => { v.t = t; pintar(); } }, l))),
        h('div', { class: 'bgrid', dataset: { roving: 'grid' }, role: 'group', 'aria-label': 'Libros' },
          ...lista.map((x) => h('button', { type: 'button', class: 'bb', dataset: { libro: String(x.n) }, onclick: () => { v.b = x.n; v.c = null; v.sel = []; foco = '.ngrid [tabindex="0"]'; pintar(); } }, x.name))),
      ];
    } else if (!c) {
      elegir = [h('div', { class: 'grp' }, `Capítulos de ${nombreLibro(b)}`),
        h('div', { class: 'ngrid', dataset: { roving: 'grid' }, role: 'group', 'aria-label': 'Capítulos' },
          ...(v.libros.find((x) => x.n === b)?.chapters || []).map((n) => h('button', { type: 'button', class: 'nb', dataset: { cap: String(n) }, onclick: () => { v.c = n; v.sel = []; foco = '.ngrid.big [tabindex="0"]'; cargar(); } }, String(n))))];
    } else {
      const versos = v.capitulo?.verses || [];
      elegir = [
        h('div', { class: 'grp' }, `Versículos de ${nombreLibro(b)} ${c} `, h('span', { style: 'font-weight:400;color:var(--ink2)' }, '· Mayús+clic para varios')),
        h('div', { class: 'ngrid big', dataset: { roving: 'grid' }, role: 'group', 'aria-label': `Versículos de ${nombreLibro(b)} ${c}` },
          ...versos.map(({ n }) => h('button', {
            type: 'button', class: 'nb', dataset: { verso: String(n) }, 'aria-pressed': String(sel.includes(n)),
            onclick: (e) => {
              if (e.shiftKey && sel.length) v.sel = Array.from({ length: Math.max(sel.at(-1), n) - Math.min(sel[0], n) + 1 }, (_, i) => Math.min(sel[0], n) + i);
              else v.sel = sel.length === 1 && sel[0] === n ? [] : [n];
              pintar();
            },
          }, String(n)))),
        h('div', { class: 'grp', style: 'margin-top:20px' }, `Otro capítulo de ${nombreLibro(b)}`),
        h('div', { class: 'ngrid', dataset: { roving: 'grid' }, role: 'group', 'aria-label': `Capítulos de ${nombreLibro(b)}` },
          ...(v.libros.find((x) => x.n === b)?.chapters || []).map((n) => h('button', { type: 'button', class: 'nb', dataset: { otro: String(n) }, 'aria-current': String(n === c), onclick: () => { v.c = n; v.sel = []; cargar(); } }, String(n)))),
      ];
    }

    // ---- Al lado: los versículos elegidos y los recientes ----
    const versos = v.capitulo?.verses || [];
    const vista = sel.length ? h('div', { class: 'preview' }, ...sel.map((n) => {
      const txt = versos.find((x) => x.n === n)?.text;
      const enPantalla = vivo && n >= vivo.verseStart && n <= vivo.verseEnd;
      return h('div', { class: 'vrow' }, h('div', { class: 'vh' }, h('span', { class: 'n' }, `${nombreLibro(b)} ${c}:${n}`, enPantalla ? h('em', {}, ` · ${alAire ? 'al aire' : 'oculto'}`) : null)),
        txt ? h('p', {}, txt) : h('p', { class: 'missing' }, 'Este versículo no está en esta versión.'));
    })) : h('p', { class: 'ps', style: 'padding:4px 2px 0' }, 'Elige los versículos para verlos aquí antes de proyectarlos.');
    const recientes = prefs.get('recientes', []).filter((r) => r?.ref?.book);
    const ref = clave();
    const rec = recientes.length > 0 && [h('div', { class: 'grp', style: 'margin-top:20px' }, 'Recientes'),
      h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Pasajes recientes' },
        ...recientes.map((r) => {
          const on = ref && r.ref.book === ref.book && r.ref.chapter === ref.chapter && r.ref.verseStart === ref.verseStart && (r.ref.verseEnd ?? r.ref.verseStart) === ref.verseEnd;
          const n = (r.ref.verseEnd ?? r.ref.verseStart) - r.ref.verseStart + 1;
          return h('button', { type: 'button', class: 'prow', dataset: { reciente: r.reference }, 'aria-pressed': String(Boolean(on)), onclick: () => ir(r.ref) },
            kindIco('verses'), h('span', { class: 'tt' }, h('b', { class: 'ell' }, r.reference), h('span', { class: 'ell' }, `${n} ${n > 1 ? 'versículos' : 'versículo'}`)));
        }))];

    // ---- La cabecera, la cita y el pie ----
    const elegirVersion = versiones().length > 1 && h('button', {
      type: 'button', class: 'btn sm btn-soft', 'aria-haspopup': 'menu', title: 'Versión de la Biblia', dataset: { act: 'version' },
      onclick: (e) => menu(e.currentTarget, versiones().map((x) => ({ label: x.abbr ? `${x.name} (${x.abbr})` : x.name, note: x.id === v.versionId ? 'elegida' : null, onclick: () => setVersion(x.id) }))),
    }, ver?.abbr || ver?.name || 'Versión', ic('caret-down', 'sm'));
    const cita = h('input', { id: 'cita', name: 'cita', placeholder: 'Escribe una cita: jn 3 16…', autocomplete: 'off', 'aria-label': 'Buscar una cita', 'aria-invalid': String(Boolean(v.err)), 'aria-describedby': 'cita-err', value: v.q,
      oninput: (e) => { v.q = e.target.value; if (v.err) { v.err = ''; const err = el.querySelector('#cita-err'); err.replaceChildren(); e.target.setAttribute('aria-invalid', 'false'); e.target.closest('.field').removeAttribute('data-bad'); } } });
    cita.spellcheck = false;
    const titulo = ref ? referencia(ref) : 'Elige versículos';
    const ahora = añadido && Date.now() - añadido.at < AÑADIDO_MS;
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Biblia'), h('p', { class: 'ps' }, ver?.name || 'Sin biblias')), elegirVersion),
      h('div', { class: 'bib-tools' },
        h('form', { class: 'field', role: 'search', dataset: v.err ? { bad: '1' } : {}, onsubmit: (e) => { e.preventDefault(); buscarCita(cita.value); } },
          cita, h('button', { type: 'submit', class: 'rb ink', 'aria-label': 'Ir a la cita' }, ic('magnifying-glass'))),
        h('div', { class: 'ferr', id: 'cita-err', role: 'alert' }, ...(v.err ? [ic('warning-circle'), h('span', {}, v.err)] : [])),
        b && h('div', { class: 'chips' },
          h('span', { class: 'chip' }, nombreLibro(b), h('button', { type: 'button', dataset: { quitar: 'libro' }, 'aria-label': `Quitar ${nombreLibro(b)}`, onclick: () => { v.b = null; v.c = null; v.sel = []; foco = '#cita'; pintar(); } }, ic('x'))),
          c && h('span', { class: 'chip' }, `Capítulo ${c}`, h('button', { type: 'button', dataset: { quitar: 'capitulo' }, 'aria-label': `Quitar el capítulo ${c}`, onclick: () => { v.c = null; v.sel = []; foco = '#cita'; pintar(); } }, ic('x'))))),
      h('div', { class: 'pbody fade', dataset: { sk: 'bib' } }, h('div', { class: 'split bib' }, h('div', {}, elegir), h('div', { class: 'side-sticky' }, vista, rec))),
      h('footer', { class: 'pf' },
        h('div', { class: 'pf-t grow' }, h('b', { class: 'ell' }, titulo), h('span', { class: 'ell' }, ref ? ver?.name || '' : 'Toca un número; con Mayús, un tramo')),
        ahora ? h('span', { class: 'added', role: 'status' }, ic('check', 'sm'), 'Añadido al final · ',
          h('button', { type: 'button', dataset: { act: 'ver' }, onclick: () => abrir('orden') }, 'Ver'),
          h('button', { type: 'button', dataset: { act: 'deshacer' }, onclick: () => deshacer() }, 'Deshacer'))
          : h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'alorden' }, disabled: !ref, 'aria-label': 'Añadir al orden', title: 'Lo pone al final del orden del culto', onclick: () => alOrden() }, ic('list-plus'), h('span', { class: 't' }, 'Añadir al orden')),
        h('button', { type: 'button', class: 'btn btn-acc', dataset: { act: 'proyectar' }, disabled: !ref, onclick: () => proyectar() }, ic('play'), 'Proyectar')));
    cortados(el);
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }

  subscribe('bible', ({ versions }) => {
    const hay = (id) => versions.some((x) => x.id === id);
    const id = [v.versionId, prefs.get('version')].find(hay) || versions[0]?.id || null;
    if (id !== v.versionId) setVersion(id); else pintar();
  });
  subscribe('projection', () => { if (v.capitulo) pintar(); });

  return {
    el,
    mostrar: pintar,
    ir: (ref, versionId) => { if (versionId && versionId !== v.versionId && versiones().some((x) => x.id === versionId)) { v.versionId = versionId; prefs.set('version', versionId); } ir(ref); },
  };
}
