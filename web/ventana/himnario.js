// Módulo Himnario de la ventana principal: los himnos de la carpeta de la iglesia (GET /api/hymns), por número, título o
// letra (la búsqueda del servidor), con sus vistas (todos, por categorías en acordeón, favoritos y «Letras sin música») y
// sus avisos de revisión. Al lado, la ficha del elegido: cantado o pista, favorito (hymns.favorite) y su letra, o sus
// diapositivas sin música. «Proyectar» (projection.show, tipo song o lyrics) o «Añadir al orden». La lista se dibuja una
// vez por vista: después solo cambian sus marcas (elegido, al aire, favorito), como en /control.
import { action, api, state, subscribe } from '/core/api.js';
import { dialog, guard, h, marked } from '/core/dom.js';
import { formatTime } from '/core/playback.js';
import { prefs } from '/core/prefs.js';
import { cortados, crearPie, ic, marcaAire, repintar, roving, say } from './piezas.js';

const PAUSA_MS = 160;
const CLAVE_ABIERTAS = 'ventana.himnario.abiertas';
const VISTAS = [['todos', 'Todos'], ['categorias', 'Categorías'], ['favoritos', 'Favoritos'], ['letras', 'Letras sin música']];
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;
const num3 = (n) => String(n).padStart(3, '0');
const rango = (xs) => (xs[0].number === xs.at(-1).number ? num3(xs[0].number) : `${num3(xs[0].number)}–${num3(xs.at(-1).number)}`);

export function createHimnario({ abrir, can = () => false }) {
  const el = h('div', { class: 'modroot' });
  let libro = { version: -1, hymns: [], categories: [], report: null };
  let fallo = false;
  let vista = VISTAS.some(([id]) => id === prefs.get('ventana.himnario.vista')) ? prefs.get('ventana.himnario.vista') : 'todos';
  let elegido = null; // número
  let pista = 'vocal'; // siempre cantado al elegir otro himno (pedido del dueño, 2026-10-29)
  let q = '';
  let hallado = null; // la respuesta de /api/hymns/search, o null sin búsqueda
  let halladoQ = '';
  let busqueda = 0; // para que una respuesta lenta no pise otra más nueva
  let espera = null;
  let letra = { n: null, partes: null }; // la letra del elegido, cuando llega
  let foco = null;
  const filas = new Map(); // número -> botón, reutilizados mientras no cambie el libro
  let listaClave = '';
  let listaNodo = null;
  let catGrupos = []; // categorías armadas para el acordeón actual
  // Las categorías abiertas por la persona (recordadas en este dispositivo) y las que se abren solas por el elegido o al aire.
  const abiertas = new Set(prefs.get(CLAVE_ABIERTAS, []).filter((x) => typeof x === 'string'));
  const auto = new Set();
  let autoElegido = null;
  let autoAire = null;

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
  const hayCategorias = () => libro.categories?.length > 0 && libro.hymns.some((x) => x.category != null);
  const claveCatDe = (n) => {
    if (n == null || !hayCategorias()) return null;
    const x = himno(n);
    if (!x) return null;
    return x.category != null && libro.categories[x.category] != null ? libro.categories[x.category] : '';
  };
  const estaAbierta = (clave) => abiertas.has(clave) || auto.has(clave);
  const guardarAbiertas = () => prefs.set(CLAVE_ABIERTAS, [...abiertas]);
  const todasAbiertas = () => catGrupos.length > 0 && catGrupos.every((g) => estaAbierta(g.clave));
  const resultadosDe = (r) => {
    if (!r) return [];
    const xs = r.type === 'number' ? r.results : (r.levels || []).flatMap((lv) => lv.results);
    return xs.map((x) => x.number).filter((n) => Boolean(himno(n)));
  };
  // Abre sola la categoría del himno elegido o del que está al aire, solo cuando cambia ese himno (así cerrarla a mano se respeta).
  function sincronizarAuto() {
    const vivo = alAireN();
    let cambio = false;
    if (elegido !== autoElegido) {
      autoElegido = elegido;
      const k = claveCatDe(elegido);
      if (k != null && !estaAbierta(k)) { auto.add(k); cambio = true; }
    }
    if (vivo !== autoAire) {
      autoAire = vivo;
      const k = claveCatDe(vivo);
      if (k != null && !estaAbierta(k)) { auto.add(k); cambio = true; }
    }
    return cambio;
  }

  const cargar = guard(async () => {
    try {
      libro = await api('/api/hymns');
      fallo = false;
    } catch (err) {
      fallo = true;
      throw err;
    } finally {
      filas.clear();
      catGrupos = [];
      listaClave = '';
      listaNodo = null;
      autoElegido = null;
      autoAire = null;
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
    clearTimeout(espera);
    q = '';
    hallado = null;
    halladoQ = '';
    foco = `[data-vista="${id}"]`;
    pintar();
  }
  const buscar = guard(async () => {
    const texto = q.trim();
    if (!texto) { hallado = null; halladoQ = ''; pintar(); return null; }
    const id = (busqueda += 1);
    const r = await api(`/api/hymns/search?q=${encodeURIComponent(texto)}`);
    if (id !== busqueda || texto !== q.trim()) return null;
    hallado = r;
    halladoQ = texto;
    pintar();
    return r;
  });
  // Intro en el buscador: elige el primer himno encontrado y lleva el foco a «Proyectar», para que otro Intro lo proyecte.
  const confirmar = guard(async () => {
    const texto = q.trim();
    if (!texto) return;
    clearTimeout(espera);
    const r = hallado && halladoQ === texto ? hallado : await buscar();
    if (!r || texto !== q.trim()) return;
    const nums = resultadosDe(r);
    const n = (letras() ? nums.find((x) => himno(x)?.slides > 0) : null) ?? nums[0];
    if (n == null) return;
    foco = '[data-act="proyectar"]';
    elegir(n);
  });
  function verAvisos() {
    const report = libro.report || { notes: [] };
    const box = dialog('Para revisar en el himnario',
      h('p', {}, `${report.total} himnos en video, ${report.withLyrics} con letra. Los videos están en Contenido/Himnario/videos y las letras en Contenido/Himnario/letras, en el equipo principal. Al corregir algo ahí, Manna lo vuelve a leer solo.`),
      h('ul', { class: 'hnotes' }, ...(report.notes || []).map((nota) => h('li', {}, nota))),
      h('div', { class: 'row', style: 'justify-content: flex-end; margin-top: 4px;' }, h('button', { type: 'button', class: 'btn btn-ink', onclick: () => box.close() }, 'Entendido')));
  }

  // ---- La lista y el acordeón de categorías ----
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
  // Una categoría cerrada deja vacía su caja (conservando el id para aria-controls): así roving() solo recorre las filas
  // visibles y las 600 filas siguen reutilizándose desde «filas» sin rehacerse.
  function aplicarCat(g, open, { animar = false } = {}) {
    const ahora = g.head.getAttribute('aria-expanded') === 'true';
    if (ahora === open && open === !g.caja.hidden && (!open || g.caja.childElementCount === g.himnos.length)) return;
    g.head.setAttribute('aria-expanded', String(open));
    g.caja.hidden = !open;
    if (open) {
      g.caja.replaceChildren(...g.himnos.map((x) => fila(x)));
      if (animar) {
        g.caja.classList.remove('anim');
        void g.caja.offsetWidth;
        g.caja.classList.add('anim');
        g.caja.addEventListener('animationend', () => g.caja.classList.remove('anim'), { once: true });
      }
    } else {
      g.caja.classList.remove('anim');
      g.caja.replaceChildren();
    }
  }
  const actualizarTodas = () => {
    const b = el.querySelector('[data-act="todas"]');
    if (b) b.textContent = todasAbiertas() ? 'Cerrar todas' : 'Abrir todas';
  };
  function alternarCat(g) {
    const abrirCat = !estaAbierta(g.clave);
    if (abrirCat) abiertas.add(g.clave);
    else { abiertas.delete(g.clave); auto.delete(g.clave); }
    guardarAbiertas();
    aplicarCat(g, abrirCat, { animar: abrirCat });
    if (abrirCat) { marcar(); cortados(g.caja); }
    roving(el);
    actualizarTodas();
  }
  function alternarTodas() {
    const abrirTodo = !todasAbiertas();
    if (abrirTodo) for (const g of catGrupos) abiertas.add(g.clave);
    else { abiertas.clear(); auto.clear(); }
    guardarAbiertas();
    for (const g of catGrupos) aplicarCat(g, abrirTodo);
    if (abrirTodo) { marcar(); cortados(listaNodo); }
    roving(el);
    actualizarTodas();
  }
  function barraCats() {
    if (vista !== 'categorias' || q.trim() || !catGrupos.length) return null;
    return h('div', { class: 'hcat-bar' },
      h('span', { class: 'hcat-cnt' }, plural(catGrupos.length, 'categoría', 'categorías')),
      h('button', { type: 'button', class: 'hcat-all', dataset: { act: 'todas' }, onclick: () => alternarTodas() },
        todasAbiertas() ? 'Cerrar todas' : 'Abrir todas'));
  }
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
      // En resultados por número se pasa {} para no arrancar los botones reutilizados de listaNodo.
      if (hallado.type === 'number') res = hallado.results.map((r) => himno(r.number)).filter(Boolean).map((x) => fila(x, {}));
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
    if (clave === listaClave && listaNodo) {
      if (vista === 'categorias') for (const g of catGrupos) aplicarCat(g, estaAbierta(g.clave));
      return listaNodo;
    }
    catGrupos = [];
    let nodos;
    let clase = 'list';
    let etiqueta = 'Himnos';
    if (vista === 'favoritos') {
      const xs = libro.hymns.filter((x) => favoritos().includes(x.number));
      nodos = xs.length ? xs.map((x) => fila(x)) : [h('div', { class: 'lempty' }, ic('star'), h('b', {}, 'Aún no hay favoritos'), h('span', {}, 'Elige un himno y toca la estrella de su ficha: aquí quedan a mano los que más se cantan.'))];
    } else if (vista === 'letras') {
      const xs = libro.hymns.filter((x) => x.slides > 0);
      nodos = xs.length ? xs.map((x) => fila(x)) : [h('div', { class: 'lempty' }, h('b', {}, 'Aún no hay letras sin música'), h('span', {}, 'Copia las diapositivas a Contenido/Himnario/diapositivas del equipo principal: una carpeta por himno, con el nombre de su video. Aparecen aquí solas.'))];
    } else if (vista === 'categorias') {
      if (!hayCategorias()) {
        nodos = [h('div', { class: 'lempty' }, h('b', {}, 'Este himnario no tiene categorías'),
          h('span', {}, 'Las categorías salen de los títulos del archivo de letras en Contenido/Himnario/letras del equipo principal.'),
          h('button', { type: 'button', class: 'btn btn-line', onclick: () => setVista('todos') }, 'Ver todos los himnos'))];
      } else {
        clase = 'list hcats';
        etiqueta = 'Categorías de himnos';
        // «Sección: Categoría» (como en workspace.js): la sección encabeza sus categorías; los himnos sin categoría van al final.
        const grupos = libro.categories.map((nombre, at) => {
          const corte = nombre.indexOf(': ');
          return { id: `hcat-${at}`, clave: nombre, seccion: corte > 0 ? nombre.slice(0, corte) : null, titulo: corte > 0 ? nombre.slice(corte + 2) : nombre, himnos: libro.hymns.filter((x) => x.category === at) };
        });
        const sueltos = libro.hymns.filter((x) => x.category == null);
        if (sueltos.length) grupos.push({ id: 'hcat-sin', clave: '', seccion: null, titulo: 'Sin categoría', himnos: sueltos });
        let ultimaSeccion = null;
        nodos = grupos.filter((g) => g.himnos.length).flatMap((g) => {
          const sec = g.seccion && g.seccion !== ultimaSeccion ? h('h3', { class: 'hcat-sec' }, g.seccion) : null;
          ultimaSeccion = g.seccion;
          const item = { ...g };
          item.head = h('button', { type: 'button', class: 'hcat-h', dataset: { cat: g.id }, 'aria-expanded': 'false', 'aria-controls': g.id, onclick: () => alternarCat(item) },
            ic('caret-right', 'sm'),
            h('span', { class: 'hcat-tt' },
              h('span', { class: 'hcat-t ell' }, g.titulo),
              h('span', { class: 'hcat-m ell' }, h('span', { class: 'num' }, rango(g.himnos)), ' · ', plural(g.himnos.length, 'himno', 'himnos'))));
          item.caja = h('div', { class: 'list hcat-rows', id: g.id, hidden: true });
          catGrupos.push(item);
          aplicarCat(item, estaAbierta(item.clave));
          return [sec, h('section', { class: 'hcat' }, item.head, item.caja)].filter(Boolean);
        });
      }
    } else nodos = libro.hymns.map((x) => fila(x));
    listaClave = clave;
    listaNodo = h('div', { class: clase, dataset: { roving: 'y' }, role: 'group', 'aria-label': etiqueta }, ...nodos);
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
    oninput: (e) => { q = e.target.value; clearTimeout(espera); if (!q.trim()) { hallado = null; halladoQ = ''; pintar(); } else espera = setTimeout(buscar, PAUSA_MS); },
    onkeydown: (e) => {
      if (e.key === 'Enter') { e.preventDefault(); confirmar(); }
      else if (e.key === 'Escape' && q) { e.preventDefault(); e.stopPropagation(); clearTimeout(espera); q = ''; hallado = null; halladoQ = ''; pintar(); }
      else if (e.key === 'ArrowDown') {
        const primero = el.querySelector('.list[data-roving] button:not([disabled])');
        if (primero) { e.preventDefault(); primero.focus(); primero.scrollIntoView({ block: 'nearest' }); roving(el); }
      }
    } });
  campo.spellcheck = false;
  const formulario = h('form', { class: 'field', role: 'search', onsubmit: (e) => { e.preventDefault(); confirmar(); } }, ic('magnifying-glass'), campo);

  function pintar() {
    sincronizarAuto();
    const x = himno();
    const visible = x && (!q.trim() || resultadosDe(hallado).includes(x.number));
    const conLetras = !letras() || x?.slides > 0;
    const el2 = visible && conLetras ? x : null;
    const avisos = can('order.edit') ? libro.report?.notes?.length || 0 : 0;
    const cuerpoLista = lista();
    repintar(el,
      h('header', { class: 'ph' }, h('div', { class: 'ph-t' }, h('h2', { class: 'pt', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Himnario'),
        h('p', { class: 'ps' }, libro.hymns.length ? `${plural(libro.hymns.length, 'himno', 'himnos')} · cantados y con pista` : 'Los himnos de la iglesia'))),
      h('div', { class: 'bib-tools' }, formulario,
        h('div', { class: 'hym-views' },
          h('div', { class: 'fchips', role: 'group', 'aria-label': 'Mostrar', dataset: { roving: 'x' } },
            ...VISTAS.map(([id, nombre]) => h('button', { type: 'button', class: 'fchip', dataset: { vista: id }, 'aria-pressed': String(!q.trim() && vista === id), onclick: () => setVista(id) }, nombre))),
          avisos > 0 && h('button', { type: 'button', class: 'btn sm btn-soft hym-avisos', dataset: { act: 'avisos' }, title: 'Lo que conviene revisar en la carpeta del himnario', onclick: () => verAvisos() },
            ic('warning-circle', 'sm'), plural(avisos, 'aviso', 'avisos')))),
      h('div', { class: 'pbody fade', dataset: { sk: `hym-${vista}` } }, h('div', { class: 'split two' }, h('div', {}, barraCats(), cuerpoLista), ficha(el2))),
      pie(el2 ? { titulo: `${el2.number} · ${el2.title}`, sub: letras() ? `Letras sin música · ${plural(el2.slides, 'diapositiva', 'diapositivas')}` : `${sonido(el2) === 'instrumental' ? 'Pista' : 'Cantado'}${el2.duration ? ` · ${formatTime(el2.duration)}` : ''}`,
        pedido: letras() ? { kind: 'lyrics', data: { number: el2.number } } : { kind: 'song', data: { number: el2.number, track: sonido(el2) } }, proyectar: () => proyectar() }
        : { titulo: 'Elige un himno', sub: 'Un toque lo elige; doble toque lo proyecta' }));
    marcar();
    cortados(el);
    if (campo.value !== q) campo.value = q;
    if (foco) {
      const to = el.querySelector(foco);
      if (to && !to.disabled) to.focus();
      foco = null;
    }
  }

  subscribe('hymns', (hy) => { if (hy.ready && hy.version !== libro.version) cargar(); else pintar(); });
  subscribe('projection', () => {
    if (sincronizarAuto() && vista === 'categorias' && !q.trim() && catGrupos.length) {
      for (const g of catGrupos) aplicarCat(g, estaAbierta(g.clave), { animar: true });
      roving(el);
      cortados(listaNodo);
      actualizarTodas();
    }
    marcar();
  });
  subscribe('conexiones', () => marcar());
  subscribe('tools', () => { if (elegido) pintar(); });

  return {
    el,
    mostrar: pintar,
    tecla(ev) {
      // Una cifra fuera de un campo lleva directo al buscador: los himnos se piden casi siempre por su número.
      if (/^\d$/.test(ev.key) && ev.target.type !== 'range') {
        ev.preventDefault();
        q = ev.key;
        campo.value = q;
        campo.focus();
        campo.setSelectionRange(q.length, q.length);
        clearTimeout(espera);
        espera = setTimeout(buscar, PAUSA_MS);
        return true;
      }
      // ↑ ↓ desde fuera de la lista (por ejemplo al entrar en el módulo) llevan el foco a la lista o al acordeón.
      if ((ev.key === 'ArrowDown' || ev.key === 'ArrowUp') && (ev.target === document.body || el.contains(ev.target)) && ev.target.type !== 'range') {
        const destino = el.querySelector('.list[data-roving] [tabindex="0"]') || el.querySelector('.list[data-roving] button:not([disabled])');
        if (destino) {
          ev.preventDefault();
          destino.focus();
          destino.scrollIntoView({ block: 'nearest' });
          roving(el);
          return true;
        }
      }
      // Intro en una fila de himno lo proyecta.
      if (ev.key !== 'Enter' || !ev.target.matches?.('.hrow')) return false;
      ev.preventDefault();
      elegir(Number(ev.target.dataset.n));
      proyectar();
      return true;
    },
    ir(n) {
      vista = vista === 'letras' ? 'todos' : vista;
      q = '';
      hallado = null;
      halladoQ = '';
      clearTimeout(espera);
      const k = claveCatDe(n);
      if (k != null) auto.add(k);
      elegir(n);
      requestAnimationFrame(() => el.querySelector(`.hrow[data-n="${n}"]`)?.scrollIntoView({ block: 'center' }));
    },
  };
}
