// Módulo Orden de la ventana principal y único sitio donde se maneja el orden. «Este orden» es el que la persona tiene
// abierto, como línea de tiempo: lo pasado, lo que está al aire y lo que viene, con los pasos de cada elemento, y se
// prepara aquí mismo (añadir, nombre, subir, bajar, quitar, arrastrar, cita rápida). Un toque prepara, doble toque, Intro o
// «Proyectar» lo pone al aire (order.show), solo si está en uso. Preparar una fila no cambia el alto de ninguna (A-2).
// «Órdenes» y «Favoritos» (los de la persona) están en ordenes.js.
import { action, api, session, state, subscribe } from '/core/api.js';
import { guard, h, menu, toast } from '/core/dom.js';
import { kindOf, titleOf } from '/core/kinds.js';
import { prefs } from '/core/prefs.js';
import { attachDrag } from '/modules/media/drag.js';
import { askText } from '/modules/media/dialogs.js';
import { openCitas } from '/modules/order/citas.js';
import { createStage } from '/modules/projection/stage.js';
import { cortados, etiquetaPaso, ic, kindIco, pasosDe, repintar, say, textoPaso, unidad } from './piezas.js';
import { modo, pasar } from './aire.js';
import { borrar, fechaLarga, preguntar, renombrar, usar, vistaOrdenes } from './ordenes.js';

const MAX_MINIATURAS = 60;
const DOBLE_MS = 400;
const CLAVE_VISTA = 'ventana.orden.vista';
const VISTAS = [['este', 'Este orden'], ['ordenes', 'Órdenes'], ['favoritos', 'Favoritos']];
const DESDE = [['biblia', 'Desde la Biblia', 'book-open-text'], ['himnario', 'Desde el Himnario', 'music-notes'], ['medios', 'Desde Medios', 'images'], ['textos', 'Desde Textos', 'quotes'], ['web', 'Desde Sitios', 'globe']];
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;

// La línea de debajo del título de un elemento: su subtítulo y cuántos pasos tiene.
function describir(item) {
  const kind = kindOf(item.kind);
  const pasos = kind?.unit && item.steps > 1 ? `${item.steps} ${kind.unit[1]}` : '';
  return [item.original, item.subtitle || kind?.label, pasos].filter(Boolean).join(' · ');
}

export function createOrden({ abrir }) {
  const el = h('div', { class: 'modroot' });
  let vista = VISTAS.some(([id]) => id === prefs.get(CLAVE_VISTA)) ? prefs.get(CLAVE_VISTA) : 'este';
  let yo = null; // quien usa la ventana: de quién es cada orden y el nombre que se propone al crear uno
  let marcado = null; // { id, step, todo }: lo preparado (todo: el botón «Todo» de sus pasos)
  let ultimoDelOrden = null; // el último elemento del orden que estuvo al aire: lo de antes queda «pasado»
  let primera = true; // la primera vez, la lista se coloca en lo que está al aire
  let alFinal = false; // se acaba de añadir una cita: la lista baja hasta ella
  let centrado = '';
  let toque = { firma: '', at: 0 };
  session.get().then((s) => { yo = s.user; forma = ''; pintar(); }).catch(() => {});

  // El orden que se ve: el que la persona tiene abierto o, si no tiene ninguno, el que está en uso.
  function actual() {
    const mine = state.orders || {};
    const uso = state.order || {};
    const abierto = (mine.list || []).find((o) => o.id === mine.editing) || null;
    const id = abierto?.id || uso.active || null;
    return { abierto, id, nombre: abierto?.name || uso.name || null, items: abierto ? mine.items || [] : uso.items || [], enUso: Boolean(id) && id === uso.active };
  }
  const run = (tipo, datos) => guard(() => action(tipo, datos))();
  function cambiarVista(v) {
    if (v === vista) return;
    vista = v;
    prefs.set(CLAVE_VISTA, v);
    forma = '';
    pintar();
  }

  // Sin paso, order.show empieza por el primero; con step: null, es el elemento entero («Todo»).
  const proyectar = guard(async (id, step, todo = false) => {
    marcado = null;
    await action('order.show', todo ? { id, step: null } : step == null ? { id } : { id, step });
  });
  function tocar(id, step, todo = false) {
    const firma = `${id}|${step ?? ''}`;
    const ahora = performance.now();
    // Si no está en uso, un toque solo elige: no se proyecta desde aquí.
    // El primer toque repinta la fila, así que el navegador no ve un «dblclick»: se reconoce aquí (DOBLE_MS).
    if (actual().enUso && toque.firma === firma && ahora - toque.at < DOBLE_MS) { toque = { firma: '', at: 0 }; proyectar(id, step, todo); return; }
    toque = { firma, at: ahora };
    marcado = { id, step, todo };
    const it = actual().items.find((i) => i.id === id);
    if (it) say(`Preparado: ${it.title}`);
    pintar();
  }

  // ---- Cita rápida: «jn 3 16» al final del orden (como quickAdd de workspace.js) ----
  const añadirCita = guard(async (texto) => {
    const q = texto.trim();
    if (!q) return;
    if (q.includes(';')) { campo.value = ''; openCitas({ text: q }); return; }
    const versionId = prefs.get('version') || state.bible?.versions?.[0]?.id;
    if (!versionId) return toast('No hay biblias instaladas.', 'error');
    const res = await api(`/api/bible/${versionId}/search?q=${encodeURIComponent(q)}`);
    if (res.type !== 'ref') return toast('No reconozco esa cita. Prueba con algo como "jn 3 16" o "salmo 23:1-4".', 'error');
    if (!res.ref.verseStart) return toast('Escribe también el versículo, por ejemplo "jn 3 16".', 'error');
    alFinal = true;
    try {
      const it = await action('order.add', { kind: 'verses', data: { versionId, ref: res.ref } });
      campo.value = '';
      say(`Añadido al final: ${it.title}`);
    } catch (err) { alFinal = false; throw err; }
  });
  const campo = h('input', {
    id: 'ord-cita', name: 'cita', placeholder: 'Añadir una cita: jn 3 16', autocomplete: 'off', 'aria-label': 'Añadir una cita al final del orden',
    // Vacío, no se queda las flechas: pasan lo que está al aire. Varias citas pegadas (o con «;»): la lista para revisarlas.
    onkeydown: (ev) => { if (!campo.value && (ev.key === 'ArrowLeft' || ev.key === 'ArrowRight')) { ev.preventDefault(); pasar(ev.key === 'ArrowRight' ? 1 : -1); } },
    onpaste: (ev) => {
      const texto = ev.clipboardData?.getData('text') || '';
      if (!/[\n;]/.test(texto.trim())) return;
      ev.preventDefault();
      openCitas({ text: texto });
    },
  });
  campo.spellcheck = false;
  const formCita = h('form', { class: 'field', onsubmit: (ev) => { ev.preventDefault(); añadirCita(campo.value); } }, campo,
    h('button', { type: 'submit', class: 'rb ink', 'aria-label': 'Añadir la cita al final', title: 'Añadir la cita al final' }, ic('plus')));

  // ---- Los menús: Añadir, el del orden y el de cada fila o sección ----
  const enfocarCita = () => { cambiarVista('este'); requestAnimationFrame(() => campo.focus()); };
  const menuAñadir = (boton) => menu(boton, [
    { label: 'Una cita bíblica', icon: 'pencil-simple', onclick: enfocarCita },
    ...DESDE.map(([id, label, icono]) => ({ label, icon: icono, onclick: () => abrir(id) })),
    '-',
    { label: 'Una sección', icon: 'rows', onclick: () => askText('Nueva sección', '', (title) => action('order.addSection', { title }), { max: 60, placeholder: 'Apertura, Alabanza, Mensaje…', action: 'Añadir' }) },
    { label: 'Citas de un texto o documento', icon: 'file-text', onclick: () => openCitas() },
  ]);
  const menuOrden = (boton) => {
    const { abierto, items } = actual();
    menu(boton, [
      { label: 'Cambiar el nombre o la fecha', icon: 'pencil-simple', onclick: () => renombrar(abierto, yo) },
      { label: 'Vaciar el orden', icon: 'trash', disabled: !items.length, onclick: () => preguntar('Vaciar el orden', 'Se quitarán todos los elementos y secciones. No afecta a lo que está en pantalla.', 'Vaciar', () => action('order.clear'), true) },
      { label: 'Eliminar este orden', icon: 'trash', onclick: () => borrar(abierto) },
    ]);
  };
  function menuFila(boton, it) {
    const { items } = actual();
    const i = items.findIndex((x) => x.id === it.id);
    const aire = it.id === state.projection?.item?.source?.orderId;
    const mover = (delta) => { run('order.move', { id: it.id, delta }); say(`${it.title}, ${delta < 0 ? 'antes' : 'después'}`); };
    menu(boton, [
      { label: 'Cambiar el nombre', icon: 'pencil-simple', onclick: () => askText('Cambiar el nombre', it.title, (title) => action('order.rename', { id: it.id, title: title.trim() }), { max: 120, placeholder: it.original || it.title }) },
      { label: 'Subir', icon: 'arrow-up', disabled: i < 1, onclick: () => mover(-1) },
      { label: 'Bajar', icon: 'arrow-down', disabled: i < 0 || i >= items.length - 1, onclick: () => mover(1) },
      '-',
      { label: 'Quitar', icon: 'trash', disabled: aire, note: aire ? 'Está al aire' : '', onclick: () => { run('order.remove', { id: it.id }); say(`Se quitó ${it.title}`); } },
    ]);
  }
  // Arrastrar para reordenar (drag.js, el de Medios): place da el orden nuevo y el puesto es el de la lista.
  attachDrag(el, { drop() {}, place: (it, ids) => run('order.move', { id: it.id, toIndex: ids.indexOf(it.id) }) });

  // Los pasos de un elemento: las filas de texto, o las miniaturas de lo que es una imagen (una presentación).
  const miniaturas = new Map(); // firma -> [nodo]
  function pasosNodo(item, { on, k, entero }) {
    const pasos = pasosDe(item, alLlegar);
    const imagen = kindOf(item.kind)?.background === false;
    if (imagen) {
      if (!pasos) return h('div', { class: 'tl-thumbs' }, h('span', { class: 'ps' }, 'Cargando las miniaturas…'));
      const firma = JSON.stringify([item.id, item.steps, item.data]);
      if (!miniaturas.has(firma)) {
        miniaturas.set(firma, pasos.slice(0, MAX_MINIATURAS).map((paso, i) => {
          const mini = h('div', { class: 'proj' });
          createStage(mini, { thumbnail: true }).render({ mode: 'live', item: paso, styles: state.projection?.styles || {} });
          return h('button', { type: 'button', class: 'sthumb', dataset: { act: 'tlstep', id: item.id, i: String(i) }, 'aria-label': `${unidad(item.kind)} ${i + 1}: ${titleOf(paso)}`, onclick: () => tocar(item.id, i) },
            mini, h('span', { class: 'cap' }, h('span', { class: 'n' }, String(i + 1))));
        }));
      }
      const nodos = miniaturas.get(firma);
      nodos.forEach((b, i) => {
        b.classList.toggle('cur', on && i === k && !entero);
        b.classList.toggle('marked', marcado?.id === item.id && marcado.step === i);
      });
      return h('div', { class: 'tl-thumbs', dataset: { sk: `tlth-${item.id}` } }, ...nodos);
    }
    // «Todo» antes del 1, en lo que se puede proyectar entero (los mismos que «Todo junto» de la interfaz de siempre).
    const todo = item.steps <= (kindOf(item.kind)?.wholeUpTo || 0) && h('button', {
      type: 'button', class: `tl-step tl-todo${on && entero ? ' cur' : ''}${marcado?.id === item.id && marcado.todo ? ' marked' : ''}`,
      dataset: { act: 'tlstep', id: item.id, todo: '1' }, 'aria-current': on && entero ? 'true' : null, onclick: () => tocar(item.id, null, true),
    }, h('span', { class: 'n' }, 'Todo'), h('span', { class: 'x' }, 'Todo junto'),
    marcado?.id === item.id && marcado.todo ? h('span', { class: 'tag prep' }, 'Preparado') : h('span', {}));
    return h('div', { class: 'tl-steps' }, todo, ...Array.from({ length: item.steps }, (_, i) => {
      const cur = on && i === k && !entero;
      const mk = marcado?.id === item.id && marcado.step === i;
      return h('button', {
        type: 'button', class: `tl-step${cur ? ' cur' : ''}${on && i < k && !entero ? ' done' : ''}${mk ? ' marked' : ''}`,
        dataset: { act: 'tlstep', id: item.id, i: String(i) }, 'aria-current': cur ? 'true' : null, onclick: () => tocar(item.id, i),
      }, h('span', { class: 'n' }, etiquetaPaso(item, i)), h('span', { class: 'x' }, pasos ? textoPaso(pasos[i]) : '…'),
      on && i === k + 1 && !entero ? h('span', { class: 'tag' }, 'Sigue') : mk ? h('span', { class: 'tag prep' }, 'Preparado') : h('span', {}));
    }));
  }

  let forma = '';
  const alLlegar = () => { forma = ''; pintar(); }; // los pasos llegaron: se repinta aunque nada más cambiara
  function pintar() {
    const { abierto, id, nombre, items, enUso } = actual();
    const p = state.projection || {};
    const src = p.item?.source;
    const aire = modo(p) === 'aire';
    if (src?.orderId && items.some((i) => i.id === src.orderId)) ultimoDelOrden = src.orderId;
    if (marcado && !items.some((i) => i.id === marcado.id)) marcado = null;
    // Lo preparado que ya está al aire sobra.
    if (marcado && src?.orderId === marcado.id && (src.step ?? null) === (marcado.step ?? null) && p.mode === 'live') marcado = null;
    const ahora = JSON.stringify([vista, state.orders, state.order, src?.orderId, src?.step, p.item?.uid, aire, marcado, ultimoDelOrden, Boolean(p.item), yo?.id]);
    if (ahora === forma) return;
    forma = ahora;
    const filas = items.filter((i) => i.kind !== 'section');
    const idx = new Map(filas.map((x, i) => [x.id, i]));
    const ultimo = ultimoDelOrden ? idx.get(ultimoDelOrden) ?? -1 : -1;
    const liveId = src?.orderId || null;
    const k = src?.step ?? 0;
    const entero = src?.step == null;
    const editable = Boolean(abierto);

    let cuerpo;
    if (vista !== 'este') cuerpo = vistaOrdenes({ favoritos: vista === 'favoritos', yo, alAbrir: guard(async (o) => { await action('order.open', { id: o.id }); cambiarVista('este'); }), alCrear: () => cambiarVista('este') });
    else if (!items.length) {
      cuerpo = h('div', { class: 'lempty fill' }, h('b', {}, id ? 'Este orden está vacío' : 'Ningún orden abierto'),
        h('span', {}, `Empieza con «Añadir» o escribe una cita abajo, como jn 3 16.${id ? ' Para trabajar con otro, elígelo en «Órdenes».' : ' Se crea uno nuevo, con el nombre del día. En «Órdenes» eliges uno guardado.'}`),
        h('div', { class: 'row' }, h('button', { type: 'button', class: 'btn btn-line', onclick: () => abrir('biblia') }, ic('book-open-text'), 'Abrir la Biblia'),
          h('button', { type: 'button', class: 'btn btn-line', onclick: () => cambiarVista('ordenes') }, 'Órdenes')));
    } else {
      // Las secciones agrupan lo que va debajo, hasta la siguiente.
      const grupos = [];
      for (const it of items) {
        if (it.kind === 'section') grupos.push({ sec: it, items: [] });
        else (grupos.at(-1) || grupos[grupos.push({ sec: null, items: [] }) - 1]).items.push(it);
      }
      // data-drag y data-name los lee drag.js; el ⋯ lleva media-more para que no empiece un arrastre y x para quedar fuera de las flechas.
      const arrastrable = (it, extra = {}) => ({ ...extra, ...(editable && { drag: it.id, name: it.title }) });
      const mas = (it) => editable && h('button', { type: 'button', class: 'rb sm ghost mas media-more x', tabIndex: -1, dataset: { act: 'mas', id: it.id }, 'aria-label': `Opciones de ${it.title}`, 'aria-haspopup': 'menu', onclick: (ev) => menuFila(ev.currentTarget, it) }, ic('dots-three'));
      const lis = [];
      for (const g of grupos) {
        if (g.sec) {
          const pasada = g.items.length > 0 && g.items.every((x) => idx.get(x.id) < ultimo);
          const nom = [h('span', { class: 'ell' }, g.sec.title), h('i', {}, String(g.items.length))];
          lis.push(h('li', { class: `tl-sec${pasada ? ' past' : ''}`, dataset: arrastrable(g.sec) },
            editable ? h('button', { type: 'button', class: 'tl-sec-t', dataset: { act: 'tlsec', id: g.sec.id }, 'aria-haspopup': 'menu', onclick: (ev) => menuFila(ev.currentTarget, g.sec) }, ...nom) : h('span', { class: 'tl-sec-t' }, ...nom),
            mas(g.sec)));
        }
        for (const it of g.items) {
          const i = idx.get(it.id);
          const on = it.id === liveId;
          const pasado = !on && i < ultimo;
          const despues = i === ultimo + 1;
          const mk = marcado?.id === it.id;
          const go = mk && enUso && h('button', { type: 'button', class: 'btn sm btn-acc tl-go', 'aria-label': 'Proyectar', 'aria-keyshortcuts': 'Enter', title: 'Proyectar · también con Intro sobre la fila', onclick: () => proyectar(it.id, marcado.step, marcado.todo) }, ic('play'), h('span', { class: 't' }, 'Proyectar'));
          let tag;
          if (on) tag = h('span', { class: aire ? 'tag live' : 'tag' }, aire ? 'AL AIRE' : 'Oculto');
          else if (despues && ultimo >= 0 && !go) tag = h('span', { class: 'tag' }, 'Después');
          else if (!mk) tag = h('span', { class: 'meta' }, it.steps > 1 ? `${it.steps} ${(kindOf(it.kind)?.unit?.[1] || 'pasos')}` : kindOf(it.kind)?.label || '');
          const estado = on ? (aire ? ', al aire' : ', oculto') : mk ? ', preparado' : pasado ? ', ya pasó' : '';
          lis.push(h('li', { class: `tl-it${on ? ' on' : ''}${pasado ? ' past' : ''}${mk ? ' marked' : ''}${editable ? ' ed' : ''}${go ? ' pg' : ''}`, dataset: arrastrable(it, on ? { liveitem: '1' } : {}) },
            kindIco(it.kind, 'tl-node'),
            h('div', { class: 'tl-card' },
              h('div', { class: 'tl-head' },
                editable && h('span', { class: 'asa', 'aria-hidden': 'true' }, ic('dots-six-vertical', 'sm')),
                h('button', { type: 'button', class: 'tl-main', dataset: { act: 'tlmark', id: it.id }, 'aria-label': `${it.title}, ${describir(it)}${estado}`, onclick: () => tocar(it.id, mk ? marcado.step : null, mk && marcado.todo) },
                  h('span', { class: 'tt' }, h('b', { class: 'ell' }, it.title), h('span', { class: 'ell' }, describir(it))), tag),
                go, mas(it)),
              it.steps > 1 && !pasado && pasosNodo(it, { on, k, entero }))));
        }
      }
      cuerpo = h('ol', { class: 'tl', dataset: { roving: 'y' }, 'aria-label': 'Orden del culto' }, ...lis);
    }
    const fechaDe = (state.orders?.list || []).find((x) => x.id === id)?.date;
    const sub = [fechaDe && fechaLarga(fechaDe), plural(filas.length, 'elemento', 'elementos')].filter(Boolean).join(' · ');
    const scroll = h('div', { class: 'scroll fade', style: 'flex: 1', dataset: { sk: `${vista}-${id}` } }, cuerpo);
    const uso = state.order || {};
    repintar(el,
      h('header', { class: 'ph ord-h' }, h('div', { class: 'ph-t' },
        h('div', { class: 'ord-tit' },
          h('h2', { class: 'pt ell', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, nombre || 'Ningún orden abierto'),
          editable && h('button', { type: 'button', class: 'rb sm ghost', dataset: { act: 'ordenmas' }, 'aria-label': 'Opciones del orden', 'aria-haspopup': 'menu', onclick: (ev) => menuOrden(ev.currentTarget) }, ic('dots-three'))),
        h('p', { class: 'ps ord-sub' }, h('span', { class: 'ell' }, sub), enUso && h('span', { class: 'tag' }, 'En uso')))),
      h('div', { class: 'ord-bar' },
        h('div', { class: 'seg', role: 'group', 'aria-label': 'Qué se ve', dataset: { roving: 'x' } },
          ...VISTAS.map(([v, rotulo]) => h('button', { type: 'button', dataset: { vista: v }, 'aria-pressed': String(vista === v), onclick: () => cambiarVista(v) }, rotulo))),
        // En un módulo estrecho (1024) queda solo el icono: el nombre sigue en su ayuda.
        h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'anadir' }, 'aria-label': 'Añadir', title: 'Añadir', 'aria-haspopup': 'menu', onclick: (ev) => menuAñadir(ev.currentTarget) }, ic('plus'), h('span', { class: 't' }, 'Añadir'))),
      // Preparando uno que no está en uso: se dice, y no hay AL AIRE ni se proyecta desde aquí.
      vista === 'este' && id && !enUso && h('div', { class: 'ord-nota', role: 'status' },
        h('span', {}, `Estás preparando «${nombre}». ${uso.active ? `El que está en uso es «${uso.name}».` : 'Ninguno está en uso.'}`),
        h('button', { type: 'button', class: 'btn sm btn-line', dataset: { act: 'usar' }, onclick: () => usar({ id, name: nombre }) }, 'Usar este orden'),
        uso.active && h('button', { type: 'button', class: 'btn sm btn-soft', dataset: { act: 'veruso' }, onclick: guard(() => action('order.open', { id: uso.active })) }, 'Ver el que está en uso')),
      scroll,
      vista === 'este' && h('div', { class: 'ord-add' }, formCita),
      vista === 'este' && filas.length > 0 && h('div', { class: 'tl-foot' }, ic('hand-pointing', 'sm'),
        h('span', {}, enUso ? 'Un toque prepara · doble toque o Intro proyecta · ← → pasan dentro de lo que está al aire' : 'Un toque elige. Para proyectar, este orden tiene que estar en uso.')));
    cortados(el);
    if (alFinal) { alFinal = false; requestAnimationFrame(() => { scroll.scrollTop = scroll.scrollHeight; }); }
    // Lo que está al aire, a la vista: la primera vez, centrado; después, solo si se salió (C-10).
    const vivo = scroll.querySelector('[data-liveitem]');
    const clave = `${p.item?.uid}|${k}`;
    if (vivo && (primera || clave !== centrado)) {
      requestAnimationFrame(() => {
        const cur = vivo.querySelector('.tl-step.cur, .sthumb.cur') || vivo;
        if (primera) scroll.scrollTop = Math.max(0, vivo.offsetTop - scroll.clientHeight * 0.28);
        else {
          const b = scroll.getBoundingClientRect();
          const r = cur.getBoundingClientRect();
          if (r.top < b.top || r.bottom > b.bottom) cur.scrollIntoView({ block: 'nearest' });
        }
        cur.closest('.tl-thumbs')?.scrollTo({ left: Math.max(0, cur.offsetLeft - cur.parentElement.clientWidth / 2 + cur.clientWidth / 2) });
        primera = false;
      });
    }
    centrado = clave;
  }

  subscribe('order', pintar);
  subscribe('orders', pintar);
  subscribe('projection', pintar);
  subscribe('conexiones', pintar);

  return {
    el,
    titulo: 'Orden',
    mostrar() { forma = ''; pintar(); },
    tecla(ev) {
      const t = ev.target;
      // La tecla de menú (o Mayús+F10) abre el ⋯ de la fila o sección con foco: sin él, con el teclado no se llega a sus opciones.
      if (ev.key === 'ContextMenu' || (ev.key === 'F10' && ev.shiftKey)) {
        const mas = t.closest?.('[data-drag], .ord-fila')?.querySelector('.mas');
        if (!mas) return false;
        ev.preventDefault();
        mas.click();
        return true;
      }
      // Intro sobre una fila o un paso del orden en uso lo proyecta; en otro, solo elige (el clic de siempre).
      if (ev.key !== 'Enter' || !t.matches?.('.tl-main, .tl-step, .sthumb[data-act="tlstep"]') || !actual().enUso) return false;
      ev.preventDefault();
      const step = t.dataset.i != null ? Number(t.dataset.i) : marcado?.id === t.dataset.id ? marcado.step : null;
      proyectar(t.dataset.id, step, Boolean(t.dataset.todo) || (t.matches('.tl-main') && marcado?.id === t.dataset.id && marcado.todo));
      return true;
    },
    // Desde Buscar: lo del orden solo se prepara aquí, nunca se proyecta desde allí (A-9).
    preparar(id) { vista = 'este'; marcado = { id, step: null }; forma = ''; pintar(); },
  };
}
