// Módulo Himnario de la ventana principal: los himnos de la carpeta de la iglesia (GET /api/hymns), por número, título o
// letra (la búsqueda del servidor), con sus vistas (todos, por categorías, favoritos y «Letras sin música»). Al lado, la
// ficha del elegido: cantado o pista, favorito (hymns.favorite) y su letra, o sus diapositivas sin música. «Proyectar»
// (projection.show, tipo song o lyrics) o «Añadir al orden». La lista se dibuja una vez por vista: después solo cambian
// sus marcas (elegido, al aire, favorito), como en /control.
import { action, api, state, subscribe } from '/core/api.js';
import { guard, h, marked } from '/core/dom.js';
import { formatTime } from '/core/playback.js';
import { prefs } from '/core/prefs.js';
import { crearPie, ic, marcaAire, repintar, say } from './piezas.js';

const PAUSA_MS = 160;
const VISTAS = [['todos', 'Todos'], ['categorias', 'Categorías'], ['favoritos', 'Favoritos'], ['letras', 'Letras sin música']];
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;

export function createHimnario({ abrir }) {
  const el = h('div', { class: 'modroot' });
  let libro = { version: -1, hymns: [], categories: [] };
  let fallo = false;
  let vista = VISTAS.some(([id]) => id === prefs.get('ventana.himnario.vista')) ? prefs.get('ventana.himnario.vista') : 'todos';
  let elegido = null; // número
  let pista = 'vocal'; // siempre cantado al elegir otro himno (pedido del dueño, 2026-10-29)
  let q = '';
  let hallado = null; // la respuesta de /api/hymns/search, o null sin búsqueda
  let espera = null;
  let letra = { n: null, partes: null }; // la letra del elegido, cuando llega
  let foco = null;
  const filas = new Map(); // número -> botón, reutilizados mientras no cambie el libro
  let listaClave = '';
  let listaNodo = null;

  const himno = (n = elegido) => libro.hymns.find((x) => x.number === n) || null;
  const favoritos = () => state.hymns?.favorites || [];
  const conFfmpeg = () => Boolean((state.tools?.list || []).find((t) => t.id === 'ffmpeg')?.found);
  const pistaUsable = (x) => conFfmpeg() && x?.instrumental !== false;
  const sonido = (x) => (pista === 'instrumental' && pistaUsable(x) ? 'instrumental' : 'vocal');
  const letras = () => vista === 'letras';
  const alAireN = () => {
    const it = state.projection?.item;
    return it && (it.kind === 'song' || it.kind === 'lyrics') ? it.number : null;
  };
  const diapo = (x, i) => `${x.slidesBase}${encodeURIComponent(x.slideFiles[i])}`;

  const cargar = guard(async () => {
    try {
      libro = await api('/api/hymns');
      fallo = false;
    } catch (err) {
      fallo = true;
      throw err;
    } finally {
      filas.clear();
      listaClave = '';
      pintar();
    }
  });

  function elegir(n) {
    if (n !== elegido) pista = 'vocal';
    elegido = n;
    const x = himno();
    if (x) say(`Elegido: ${x.number}, ${x.title}`);
    if (x?.lyrics && letra.n !== n) {
      letra = { n, partes: null };
      api(`/api/hymns/${n}`).then((r) => { if (letra.n === n) { letra.partes = r.parts || []; pintar(); } }).catch(() => {});
    }
    pintar();
  }
  const proyectar = guard(async (paso = 0) => {
    const x = himno();
    if (!x) return;
    if (letras()) await action('projection.show', { kind: 'lyrics', data: { number: x.number }, step: paso });
    else await action('projection.show', { kind: 'song', data: { number: x.number, track: sonido(x) } });
  });
  const favorito = guard(async () => {
    const x = himno();
    if (x) await action('hymns.favorite', { number: x.number, on: !favoritos().includes(x.number) });
  });
  function setVista(id) {
    vista = id;
    prefs.set('ventana.himnario.vista', id);
    q = '';
    hallado = null;
    foco = `[data-vista="${id}"]`;
    pintar();
  }
  const buscar = guard(async () => {
    const texto = q.trim();
    if (!texto) { hallado = null; pintar(); return; }
    const r = await api(`/api/hymns/search?q=${encodeURIComponent(texto)}`);
    if (texto === q.trim()) { hallado = r; pintar(); }
  });

  // ---- La lista ----
  const sub = (x) => [x.duration && formatTime(x.duration), x.instrumental === false ? 'solo cantado' : 'cantado y pista', !x.lyrics && 'sin letra'].filter(Boolean).join(' · ');
  function fila(x, extra) {
    if (!extra && filas.has(x.number)) return filas.get(x.number);
    const b = h('button', { type: 'button', class: 'prow hrow', dataset: { n: String(x.number) }, onclick: () => elegir(x.number), ondblclick: () => { elegir(x.number); proyectar(); } },
      h('span', { class: 'hnum' }, String(x.number)),
      h('span', { class: 'tt' }, h('b', { class: 'ell' }, ...(extra?.titulo || [x.title])), h('span', { class: 'ell' }, ...(extra?.linea || [sub(x)]))),
      h('span', { class: 'hmark' }));
    if (!extra) filas.set(x.number, b);
    return b;
  }
  const grupo = (nombre, xs) => [h('div', { class: 'grp' }, nombre, h('span', { class: 'n' }, String(xs.length))), ...xs.map((x) => fila(x))];
  function lista() {
    if (!libro.hymns.length) {
      const leyendo = state.hymns?.ready === false || (state.hymns?.count > 0 && libro.version !== state.hymns.version);
      if (fallo) return h('div', { class: 'lempty' }, h('b', {}, 'No se pudo leer el himnario'), h('span', {}, 'Mira si sigue la conexión con Manna.'), h('button', { type: 'button', class: 'btn btn-line', onclick: () => cargar() }, 'Intentar otra vez'));
      return h('div', { class: 'lempty' }, h('b', {}, leyendo ? 'Leyendo el himnario…' : 'Aún no hay himnos'),
        !leyendo && h('span', {}, 'Copia los videos a la carpeta Contenido/Himnario/videos del equipo principal, con su número delante: «001 Título.mp4». Aparecen aquí solos.'));
    }
    if (q.trim()) {
      if (!hallado) return h('p', { class: 'ps' }, 'Buscando…');
      let res;
      if (hallado.type === 'number') res = hallado.results.map((r) => himno(r.number)).filter(Boolean).map((x) => fila(x));
      else res = (hallado.levels || []).flatMap((lv) => [h('div', { class: 'grp' }, lv.label, h('span', { class: 'n' }, String(lv.total))),
        ...lv.results.map((r) => {
          const x = himno(r.number);
          if (!x) return null;
          const enTitulo = !r.label && r.marks?.length;
          return fila(x, { titulo: enTitulo ? marked(r.title, r.marks) : [x.title], linea: r.label ? [h('b', {}, r.label), ' ', ...marked(r.text, r.marks)] : [sub(x)] });
        })]);
      if (!res.filter(Boolean).length) return h('div', { class: 'lempty' }, h('b', {}, `Ningún himno con «${q.trim()}»`), h('span', {}, 'Prueba con el número, con otra palabra del título o con un trozo de la letra.'));
      return h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Himnos encontrados' }, ...res.filter(Boolean));
    }
    const clave = `${libro.version}|${vista}|${vista === 'favoritos' ? favoritos().join() : ''}`;
    if (clave === listaClave && listaNodo) return listaNodo;
    let nodos;
    if (vista === 'favoritos') {
      const xs = libro.hymns.filter((x) => favoritos().includes(x.number));
      nodos = xs.length ? xs.map((x) => fila(x)) : [h('div', { class: 'lempty' }, ic('star'), h('b', {}, 'Aún no hay favoritos'), h('span', {}, 'Elige un himno y toca la estrella de su ficha: aquí quedan a mano los que más se cantan.'))];
    } else if (vista === 'letras') {
      const xs = libro.hymns.filter((x) => x.slides > 0);
      nodos = xs.length ? xs.map((x) => fila(x)) : [h('div', { class: 'lempty' }, h('b', {}, 'Aún no hay letras sin música'), h('span', {}, 'Copia las diapositivas a Contenido/Himnario/diapositivas del equipo principal: una carpeta por himno, con el nombre de su video. Aparecen aquí solas.'))];
    } else if (vista === 'categorias' && libro.categories.length) {
      nodos = libro.categories.flatMap((nombre, i) => {
        const xs = libro.hymns.filter((x) => x.category === i);
        return xs.length ? grupo(nombre.replace(/^([^:]+): /, '$1 · '), xs) : [];
      });
      const sueltos = libro.hymns.filter((x) => x.category == null);
      if (sueltos.length) nodos.push(...grupo('Sin categoría', sueltos));
    } else nodos = libro.hymns.map((x) => fila(x));
    listaClave = clave;
    listaNodo = h('div', { class: 'list', dataset: { roving: 'y' }, role: 'group', 'aria-label': 'Himnos' }, ...nodos);
    return listaNodo;
  }
  // Las marcas de cada fila: elegido, al aire y favorito.
  function marcar() {
    const vivo = alAireN();
    const favs = favoritos();
    for (const b of el.querySelectorAll('.hrow')) {
      const n = Number(b.dataset.n);
      b.setAttribute('aria-pressed', String(n === elegido));
      const m = b.lastChild;
      const quiere = n === vivo ? 'aire' : favs.includes(n) ? 'fav' : '';
      if (m.dataset.m !== quiere) {
        m.dataset.m = quiere;
        m.replaceChildren(...(quiere === 'aire' ? [marcaAire()] : quiere === 'fav' ? [h('span', { class: 'star', role: 'img', 'aria-label': 'Favorito' }, ic('star', 'sm'))] : []));
      }
    }
  }

  // ---- La ficha del elegido ----
  function ficha(x) {
    if (!x) return h('p', { class: 'ps', style: 'padding:4px 2px 0' }, letras() ? 'Elige un himno para ver aquí sus diapositivas.' : 'Elige un himno para ver aquí su letra.');
    const fav = favoritos().includes(x.number);
    const datos = [libro.categories[x.category]?.replace(/^[^:]+: /, ''), x.duration && formatTime(x.duration), letra.n === x.number && letra.partes ? plural(letra.partes.length, 'parte', 'partes') : null].filter(Boolean).join(' · ');
    const usable = pistaUsable(x);
    const titPista = usable ? 'Solo la música, para que cante la iglesia' : conFfmpeg() ? 'Este himno no trae pista instrumental' : 'Para la pista hace falta ffmpeg en el equipo principal (Ajustes · Programas)';
    let cuerpo;
    if (letras()) {
      cuerpo = h('div', { class: 'lthumbs', dataset: { roving: 'grid' }, role: 'group', 'aria-label': `Diapositivas de ${x.title}` },
        ...x.slideFiles.map((_, i) => h('button', { type: 'button', class: 'lthumb', dataset: { i: String(i) }, title: i === 0 ? 'Portada · proyectar desde aquí' : `Diapositiva ${i + 1} · proyectar desde aquí`, onclick: () => proyectar(i) },
          h('img', { src: diapo(x, i), alt: '', loading: 'lazy' }), h('span', { class: 'cap' }, i === 0 ? 'Portada' : String(i + 1)))));
    } else if (!x.lyrics) cuerpo = h('p', { class: 'ps' }, 'Este himno no tiene letra en la carpeta del himnario: la letra va en su video.');
    else if (letra.n !== x.number || !letra.partes) cuerpo = h('p', { class: 'ps' }, 'Cargando la letra…');
    else cuerpo = h('div', { class: 'parts' }, ...letra.partes.map((p) => h('div', {}, h('span', {}, p.label || ''), p.lines.join(' '))));
    return h('div', { class: 'dtl side-sticky' },
      h('div', { class: 'big' }, h('span', { class: 'hnum' }, String(x.number)), h('div', { class: 'grow' }, h('h3', {}, x.title), h('span', { class: 'sub' }, datos)),
        h('button', { type: 'button', class: `rb${fav ? ' ink' : ''}`, dataset: { act: 'fav' }, 'aria-pressed': String(fav), 'aria-label': fav ? 'Quitar de favoritos' : 'Marcar como favorito', title: fav ? 'Quitar de favoritos' : 'Favorito: queda en la vista «Favoritos»', onclick: () => favorito() }, ic('star'))),
      !letras() && h('div', { class: 'seg full', role: 'group', 'aria-label': 'Cómo suena', dataset: { roving: 'x' } },
        h('button', { type: 'button', dataset: { pista: 'vocal' }, 'aria-pressed': String(sonido(x) === 'vocal'), title: 'El himno con las voces', onclick: () => { pista = 'vocal'; pintar(); } }, 'Cantado'),
        h('button', { type: 'button', dataset: { pista: 'instrumental' }, 'aria-pressed': String(sonido(x) === 'instrumental'), disabled: !usable, title: titPista, onclick: () => { pista = 'instrumental'; pintar(); } }, 'Pista')),
      !letras() && !usable && h('p', { class: 'sub' }, titPista),
      cuerpo);
  }

  const pie = crearPie({ abrir, pintar: (f) => { foco = f; pintar(); } });
  const campo = h('input', { id: 'hymq', name: 'himno', type: 'search', placeholder: 'Número, título o letra…', autocomplete: 'off', 'aria-label': 'Buscar un himno por número, título o letra',
    oninput: (e) => { q = e.target.value; clearTimeout(espera); if (!q.trim()) { hallado = null; pintar(); } else espera = setTimeout(buscar, PAUSA_MS); } });
  campo.spellcheck = false;
  const formulario = h('form', { class: 'field', role: 'search', onsubmit: (e) => { e.preventDefault(); clearTimeout(espera); buscar(); } }, ic('magnifying-glass'), campo);

  function pintar() {
    const x = himno();
    const visible = x && (!q.trim() || (hallado && (hallado.type === 'number' ? hallado.results : (hallado.levels || []).flatMap((l) => l.results)).some((r) => r.number === x.number)));
    const conLetras = !letras() || x?.slides > 0;
    const el2 = visible && conLetras ? x : null;
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Himnario'),
        h('p', { class: 'ps' }, libro.hymns.length ? `${plural(libro.hymns.length, 'himno', 'himnos')} · cantados y con pista` : 'Los himnos de la iglesia'))),
      h('div', { class: 'bib-tools' }, formulario,
        h('div', { class: 'fchips', role: 'group', 'aria-label': 'Mostrar', dataset: { roving: 'x' } },
          ...VISTAS.map(([id, nombre]) => h('button', { type: 'button', class: 'fchip', dataset: { vista: id }, 'aria-pressed': String(!q.trim() && vista === id), onclick: () => setVista(id) }, nombre)))),
      h('div', { class: 'pbody fade', dataset: { sk: `hym-${vista}` } }, h('div', { class: 'split two' }, h('div', {}, lista()), ficha(el2))),
      pie(el2 ? { titulo: `${el2.number} · ${el2.title}`, sub: letras() ? `Letras sin música · ${plural(el2.slides, 'diapositiva', 'diapositivas')}` : `${sonido(el2) === 'instrumental' ? 'Pista' : 'Cantado'}${el2.duration ? ` · ${formatTime(el2.duration)}` : ''}`,
        pedido: letras() ? { kind: 'lyrics', data: { number: el2.number } } : { kind: 'song', data: { number: el2.number, track: sonido(el2) } }, proyectar: () => proyectar() }
        : { titulo: 'Elige un himno', sub: 'Un toque lo elige; doble toque lo proyecta' }));
    marcar();
    if (campo.value !== q) campo.value = q;
    if (foco) { el.querySelector(foco)?.focus(); foco = null; }
  }

  subscribe('hymns', (hy) => { if (hy.ready && hy.version !== libro.version) cargar(); else pintar(); });
  subscribe('projection', () => marcar());
  subscribe('conexiones', () => marcar());
  subscribe('tools', () => { if (elegido) pintar(); });

  return {
    el,
    mostrar: pintar,
    // Intro en la lista proyecta lo elegido.
    tecla(ev) {
      if (ev.key !== 'Enter' || !ev.target.matches?.('.hrow')) return false;
      ev.preventDefault();
      elegir(Number(ev.target.dataset.n));
      proyectar();
      return true;
    },
    ir(n) { vista = vista === 'letras' ? 'todos' : vista; q = ''; hallado = null; elegir(n); requestAnimationFrame(() => el.querySelector(`.hrow[data-n="${n}"]`)?.scrollIntoView({ block: 'center' })); },
  };
}
