// Lo que está al aire y su zona de mandos, en la ventana principal (/ventana). La vista es un escenario de verdad
// (createStage, el mismo dibujo que /proyeccion) y los mandos de cada tipo son los suyos (createLiveControls); los de lo
// que suena (reproducir y pausar y el avance) se mudan encima de la vista y solo salen al pasar el puntero. Aquí van
// además el paso a paso dentro de lo que está al aire, lo que sale al pasar y el bloque fijo: Volver, Negro, Solo fondo,
// el volumen y las capas. El orden solo se maneja en su módulo: «Siguiente» nunca salta a otro elemento del orden.
import { action, connectionId, serverNow, state, stepAir, subscribe } from '/core/api.js';
import { alCambiar, efectivo, vigilarInterfaz } from '/core/ajustes-equipo.js';
import { guard, h } from '/core/dom.js';
import { kindOf, titleOf } from '/core/kinds.js';
import { everyFrame, formatTime, positionAt } from '/core/playback.js';
import { describeDisplay, toggleMode } from '/modules/projection/controls.js';
import { createLiveControls } from '/modules/projection/live.js';
import { createStage, lightLayer, withOver } from '/modules/projection/stage.js';
import { createVolume } from '/modules/projection/volume.js';
import { etiquetaPaso, ic, kindIco, nombrePaso, pasosDe, repintar, say, textoPaso, unidad } from './piezas.js';

const VOLVER_MS = 10_000; // «Volver» deshace un salto durante 10 s (decisión 80)
const ULTIMO = { verses: 'Es el último versículo.', compare: 'Es el último versículo.', song: 'Es la última parte.', slides: 'Es la última diapositiva.', lyrics: 'Es la última diapositiva.', web: 'Es la última página.', text: 'Es la última parte.' };
const PL = new Intl.PluralRules('es');

// Lo que se ve, como lo dice el diseño: «aire», «negro», «fondo», «off» (ninguna pantalla proyecta) o «nada». El rojo, solo con «aire».
export function modo(p = state.projection) {
  if (!p || (!p.item && p.mode !== 'black')) return 'nada';
  if (!((state.conexiones?.porRol?.proyeccion || 0) > 0)) return 'off';
  return p.mode === 'black' ? 'negro' : p.mode === 'clear' ? 'fondo' : 'aire';
}
// El elemento del orden de donde salió lo que está al aire (si salió de él).
const delOrden = (p = state.projection) => (p?.item?.source?.orderId ? (state.order?.items || []).find((i) => i.id === p.item.source.orderId) || null : null);
// Cuántos pasos tiene lo que está al aire y en cuál va.
function pasoActual(p = state.projection) {
  const item = p?.item;
  if (!item) return { n: 0, k: 0 };
  const o = delOrden(p);
  if (o) return { n: o.steps || 1, k: item.source.step ?? 0, entero: item.source.step == null && o.steps > 1 };
  if (item.pages > 1) return { n: item.pages, k: (item.number ?? (item.index ?? 0) + 1) - 1 };
  return { n: 1, k: 0 };
}
// Se puede pasar: dentro del elemento del orden, o con lo que vino de fuera de él (su vecino: el versículo siguiente).
export function puedePasar(d, p = state.projection) {
  const item = p?.item;
  if (!item) return false;
  if (item.source?.orderId) {
    const { k, entero } = pasoActual(p);
    return d > 0 ? Boolean(p.next?.inside) : !entero && k > 0;
  }
  return d > 0 ? Boolean(p.next) && !p.next.end : true;
}
export const pasar = (d) => { if (puedePasar(d)) guard(() => stepAir(d))(); };
// Volver: el último salto, mientras siga al aire lo mismo y no pasen 10 s.
export function volverQueda() {
  const p = state.projection;
  const b = p?.back;
  return b && p.item && b.uid === p.item.uid ? Math.max(0, VOLVER_MS - (serverNow() - b.at)) : 0;
}
export const volver = guard(async () => { if (volverQueda() > 0) await action('projection.back'); });
// El aviso del hueco del estado (Manna se actualizó, sin conexión): lo ponen ventana.js y Esc lo quita si se puede.
export const aviso = {};

export function createAire({ isLocal }) {
  // ---- La vista ----
  const screen = h('div', { class: 'proj' });
  const stage = createStage(screen, { thumbnail: !isLocal, moving: !isLocal });
  if (isLocal) {
    // Como el escenario de /control: en un equipo justo, el fondo va ligero (Ajustes del equipo).
    vigilarInterfaz();
    stage.setLite(efectivo('fondo'));
    alCambiar(() => stage.setLite(efectivo('fondo')));
  }
  const nota = h('div', { class: 'air-note', hidden: true }, h('span', {}));
  // Encima de la vista, reproducir y pausar y el avance de lo que suena (ver «Los mandos sobre la vista»)
  const vmandos = h('div', { class: 'vmandos', role: 'group', 'aria-label': 'Reproducción', hidden: true });
  const vista = h('div', { class: 'air-view' }, screen, nota, vmandos);
  const cabeza = h('header', { class: 'air-h' });
  const pie = h('div', { class: 'air-tip status' });
  const air = h('section', { class: 'panel air', id: 'r-air', dataset: { reg: 'air' }, 'aria-labelledby': 'air-t' }, cabeza, vista, pie);

  // ---- La zona de mandos ----
  const zinfo = h('div', { class: 'zinfo' });
  const zhead = h('div', { class: 'zhead' }, zinfo);
  const znote = h('div', { class: 'znote', hidden: true });
  const zctl = h('div', { class: 'zctl' });
  createLiveControls(zctl);
  const zpasos = h('div', { class: 'zpasos' });
  const quedaTx = h('span', {});
  const quedaN = h('b', { class: 'num' });
  const queda = h('div', { class: 'zqueda', hidden: true }, quedaTx, quedaN);
  const main = h('div', { class: 'main' }, zhead, znote, queda, zctl, zpasos);
  const slot = h('div', { class: 'slot' });
  const slotStage = h('div', { class: 'proj' });
  const siguiente = createStage(slotStage, { thumbnail: true });
  const volverB = h('button', { type: 'button', class: 'undo-b', 'aria-keyshortcuts': 'Shift+V', onclick: () => volver() },
    ic('arrow-counter-clockwise'), h('span', { class: 'tt' }, h('b', {}), h('span', {})), h('span', { class: 'cnt' }));
  const negro = h('button', { type: 'button', class: 'mt', 'aria-pressed': 'false', 'aria-keyshortcuts': 'Shift+B', title: 'Negro · Mayús+B', onclick: () => toggleMode('black') },
    ic('pantalla-negra'), h('span', { class: 'tt' }, h('b', {}, 'Negro'), h('small', {}, 'Mayús B')));
  const fondo = h('button', { type: 'button', class: 'mt', 'aria-pressed': 'false', 'aria-keyshortcuts': 'Shift+C', title: 'Solo fondo · Mayús+C', onclick: () => toggleMode('clear') },
    ic('selection-background'), h('span', { class: 'tt' }, h('b', {}, 'Solo fondo'), h('small', {}, 'Mayús C')));
  const volumen = createVolume();
  const capas = h('div', { class: 'caps', role: 'group', 'aria-label': 'Capas, encima de todo' });
  const blk = h('div', { class: 'well blk' }, volverB, h('div', { class: 'pant', role: 'group', 'aria-label': 'Pantalla' }, negro, fondo), volumen.el, capas);
  const zona = h('section', { class: 'panel zona wide', id: 'r-zona', dataset: { reg: 'zona' }, 'aria-labelledby': 'zona-t' },
    h('h2', { class: 'sr', id: 'zona-t', tabIndex: -1, dataset: { home: '1' } }, 'Mandos de lo que está al aire'), main, slot, blk);

  let compact = false;
  let centrado = ''; // el paso que se llevó a la vista por última vez

  // ---- El aviso del hueco del estado (Manna se actualizó, sin conexión) ----
  let avisoActual = null; // { texto, boton?: { t, fn } }
  aviso.poner = (a) => { avisoActual = a; pintarAire(); };
  aviso.cerrar = () => { if (avisoActual?.cerrable) { avisoActual = null; pintarAire(); } };

  // ---- Lo que está al aire ----
  function pildora(m) {
    const d = state.projection?.display || {};
    if (m === 'nada') return h('span', { class: 'st st-nada' }, 'Nada');
    if (m === 'off') return h('span', { class: 'st st-off' }, d.hasSecond ? 'Proyector apagado' : 'Sin proyector');
    if (m === 'negro') return h('span', { class: 'st st-negro' }, 'Negro');
    if (m === 'fondo') return h('span', { class: 'st st-fondo' }, 'Solo fondo');
    return h('span', { class: 'st st-aire' }, h('i', {}), 'Al aire');
  }
  function proyector() {
    const d = state.projection?.display || {};
    const n = state.conexiones?.porRol?.proyeccion || 0;
    if (d.hasSecond) {
      const { text, warn } = describeDisplay(d);
      return { texto: text, corto: text.replace(/ (encendido|apagado)$/, ''), mal: warn || !d.on };
    }
    if (n) return { texto: `${n} ${PL.select(n) === 'one' ? 'pantalla' : 'pantallas'} de proyección`, corto: `${n} ${PL.select(n) === 'one' ? 'pantalla' : 'pantallas'}`, mal: false };
    return { texto: 'Sin segunda pantalla', corto: 'Sin segunda pantalla', mal: true };
  }
  function dispositivos() {
    const por = state.conexiones?.porRol || {};
    const n = Math.max(0, Object.values(por).reduce((a, b) => a + b, 0) - (por.proyeccion || 0) - 1); // sin esta ventana
    return n === 0 ? 'Ningún dispositivo' : `${n} ${PL.select(n) === 'one' ? 'dispositivo' : 'dispositivos'}`;
  }
  const avisoNodo = () => h('div', { class: 'toast', role: 'status' }, ic(avisoActual.icono || 'warning-circle'), h('span', { class: 'tx' }, avisoActual.texto),
    avisoActual.boton && h('button', { type: 'button', class: 'btn sm btn-ink', onclick: avisoActual.boton.fn }, avisoActual.boton.t));
  function estadoEquipos() {
    if (avisoActual) return [avisoNodo()];
    const pr = proyector();
    return [h('span', { class: `dev${pr.mal ? ' bad' : ''}`, title: pr.texto }, ic('monitor'), h('span', {}, pr.corto, h('span', { class: 'w' }, pr.texto.slice(pr.corto.length)))),
      h('span', { class: 'dev', title: `${dispositivos()} conectados` }, ic('devices'), h('span', {}, dispositivos()))];
  }
  function subtitulo(p) {
    const item = p.item;
    if (!item) return state.order?.items?.length ? 'Proyecta desde el Orden o desde un módulo' : 'Proyecta desde un módulo';
    const { n, k, entero } = pasoActual(p);
    const que = entero ? `${kindOf(item.kind)?.label || 'Todo'} entero` : n > 1 ? `${unidad(item.kind)} ${k + 1} de ${n}` : kindOf(item.kind)?.label || '';
    return [que, item.source?.orderId ? 'del orden' : 'fuera del orden'].filter(Boolean).join(' · ');
  }
  function pintarAire() {
    const p = state.projection;
    if (!p) return;
    const m = modo(p);
    vista.dataset.on = m;
    air.className = `panel air${compact ? ' compact' : ''}`;
    repintar(cabeza, pildora(m),
      h('div', { class: 'air-t' }, h('h2', { class: 'ell', id: 'air-t' }, p.item ? titleOf(p.item) : 'Nada al aire'), h('span', { class: 'ell' }, subtitulo(p))),
      !compact && h('div', { class: 'status' }, ...estadoEquipos()));
    const d = p.display || {};
    const textos = { negro: 'La pantalla está en negro', fondo: 'Solo se ve el fondo', nada: 'Nada se proyecta',
      off: d.hasSecond ? 'El proyector está apagado: esto no se ve' : 'No hay segunda pantalla: nada se proyecta' };
    nota.hidden = !textos[m];
    nota.classList.toggle('off', m === 'off');
    nota.firstChild.textContent = textos[m] || '';
    pie.hidden = !compact;
    if (compact) {
      const pr = proyector();
      repintar(pie, ...(avisoActual ? [avisoNodo()] : [ic('monitor'), h('span', {}, pr.mal ? h('b', {}, pr.corto) : pr.corto, h('span', { class: 'w' }, pr.texto.slice(pr.corto.length))), h('span', { 'aria-hidden': 'true' }, '·'), ic('devices'), h('span', {}, dispositivos())]));
    }
  }

  // ---- La zona: cabecera, paso a paso y lo que viene ----
  function pintarZona() {
    const p = state.projection;
    if (!p) return;
    const item = p.item;
    const m = modo(p);
    zona.className = `panel zona ${compact ? 'narrow' : 'wide'}`;
    const { n, k, entero } = pasoActual(p);
    const o = delOrden(p);
    // Los mandos de un pasaje (versión, comparar) caben junto a su título; los demás van debajo, a lo ancho.
    const enCabeza = item && (item.kind === 'verses' || item.kind === 'compare');
    const que = item ? `${kindOf(item.kind)?.label || ''}${n > 1 ? ` · ${n} ${unidad(item.kind).toLowerCase()}${n === 1 ? '' : 's'}` : ''}` : '';
    repintar(zinfo, item && kindIco(item.kind), item && h('div', { class: 'tt' }, h('h3', { class: 'ell' }, que)));
    // Se mueve solo si cambia de sitio: mover un elemento le quita el foco.
    if (enCabeza && zctl.parentElement !== zhead) zhead.append(zctl);
    if (!enCabeza && zctl.parentElement !== main) main.insertBefore(zctl, zpasos);
    zctl.classList.toggle('en-cabeza', Boolean(enCabeza));
    const notas = { negro: 'Pantalla en negro: al pasar o proyectar, vuelve al aire.', fondo: 'Solo se ve el fondo: al pasar o proyectar, vuelve al aire.',
      off: `${p.display?.hasSecond ? 'El proyector está apagado' : 'No hay segunda pantalla'}: puedes preparar y pasar, pero nada se ve.` };
    znote.hidden = !item || !notas[m];
    repintar(znote, ic(m === 'off' ? 'monitor' : 'eye-slash'), h('span', {}, notas[m] || ''));

    if (!item) {
      repintar(zpasos, h('div', { class: 'zempty' }, h('div', {}, h('b', {}, 'Nada al aire'), 'Elige algo en el Orden o en la Biblia y pulsa «Proyectar».', h('br'), 'Aquí aparecerán sus mandos.')));
    } else {
      const pasos = o ? pasosDe(o, pintarZona) : null;
      const conPasos = n > 1 && o;
      // Un elemento del orden de un solo paso no lleva ‹ ›: lo que sigue lo dice el hueco de arriba del bloque.
      const paso = (n > 1 || (!o && p.next && !p.next.end)) && pasoAPaso(p, { n, k, entero, o });
      repintar(zpasos, paso, conPasos && filas(item, o, pasos, k, entero, m === 'aire'));
      // Al pasar, la fila o la miniatura al aire vuelve a la vista si se había salido (C-10); el paso de arriba no se mueve.
      const clave = `${item.uid}|${k}`;
      if (clave !== centrado) {
        centrado = clave;
        const cur = zpasos.querySelector('.srow.cur, .sthumb.cur');
        if (cur) requestAnimationFrame(() => cur.scrollIntoView({ block: 'nearest', inline: 'center' }));
      }
    }
    pintarSlot(p, { n, k, o });
    pintarBloque(p);
  }
  function pasoAPaso(p, { n, k, entero, o }) {
    const item = p.item;
    const ultimo = !puedePasar(1, p);
    let nombre;
    let sub;
    if (o && n > 1) {
      nombre = entero ? `${o.title} entero` : nombrePaso(item.source, k);
      sub = ultimo ? (p.next?.orderId ? `Fin · sigue en el Orden: ${p.next.title}` : 'Es el último paso') : `${k + 1} de ${n}`;
    } else {
      nombre = titleOf(item);
      sub = o ? (p.next?.orderId ? `Sigue en el Orden: ${p.next.title}` : 'Es lo último del orden') : p.next && !p.next.end ? `Sigue: ${p.next.title}` : 'No hay más';
    }
    const u = unidad(item.kind);
    const antes = h('button', { type: 'button', class: 'rb lg line', dataset: { act: 'step', d: '-1' }, 'aria-disabled': String(!puedePasar(-1, p)), 'aria-label': `${u} anterior`, 'aria-keyshortcuts': 'ArrowLeft PageUp', title: `${u} anterior · ←`, onclick: () => pasar(-1) }, ic('caret-left'));
    const despues = h('button', { type: 'button', class: 'rb lg line', dataset: { act: 'step', d: '1', home: '1' }, 'aria-disabled': String(ultimo), 'aria-label': `${u} siguiente`, 'aria-keyshortcuts': 'ArrowRight PageDown', title: `${u} siguiente · →`, onclick: () => pasar(1) }, ic('caret-right'));
    return h('div', { class: 'stepper' }, antes, h('div', { class: 'lbl' }, h('b', { class: 'ell' }, nombre), h('span', { class: ultimo ? 'end' : '' }, sub)), despues);
  }
  // Las filas de los pasos (o la tira de miniaturas de lo que es una imagen): se ven el que está al aire y el que sigue.
  const tira = { firma: '', nodos: [] };
  function filas(item, o, pasos, k, entero, alAire) {
    const ir = (i) => guard(() => action('order.show', { id: o.id, step: i }));
    const marca = (i) => (i === k && !entero ? h('span', { class: alAire ? 'tag live' : 'tag' }, alAire ? 'AL AIRE' : 'Oculto') : i === k + 1 && !entero ? h('span', { class: 'tag' }, 'Sigue') : null);
    if (kindOf(item.kind)?.background === false && pasos) {
      const firma = JSON.stringify([o.id, o.steps, o.data]);
      if (tira.firma !== firma) {
        tira.firma = firma;
        tira.nodos = pasos.map((paso, i) => {
          const vistaPaso = h('div', { class: 'proj' });
          createStage(vistaPaso, { thumbnail: true }).render({ mode: 'live', item: paso, styles: state.projection.styles });
          const cap = h('span', { class: 'cap' }, h('span', { class: 'n' }, String(i + 1)));
          return { boton: h('button', { type: 'button', class: 'sthumb', dataset: { paso: String(i) }, 'aria-label': `${unidad(item.kind)} ${i + 1}`, onclick: ir(i) }, vistaPaso, cap), cap };
        });
      }
      tira.nodos.forEach(({ boton, cap }, i) => {
        boton.classList.toggle('cur', i === k && !entero);
        boton.setAttribute('aria-current', String(i === k && !entero));
        cap.replaceChildren(cap.firstChild, ...[marca(i)].filter(Boolean));
      });
      return h('div', { class: 'strip', dataset: { sk: 'strip', roving: 'x' }, role: 'group', 'aria-label': `${unidad(item.kind)}s` }, ...tira.nodos.map((x) => x.boton));
    }
    return h('div', { class: `srows${item.kind === 'song' ? ' song' : ''}`, dataset: { roving: 'y', sk: 'srows' }, role: 'group', 'aria-label': `Pasos de ${o.title}` },
      ...Array.from({ length: o.steps }, (_, i) => h('button', {
        type: 'button', class: `srow${i === k && !entero ? ' cur' : i < k && !entero ? ' done' : ''}`, dataset: { paso: String(i) },
        'aria-current': String(i === k && !entero), onclick: ir(i),
      }, h('span', { class: 'n' }, etiquetaPaso(item.source, i)), h('span', { class: 'x' }, pasos ? textoPaso(pasos[i]) : '…'), marca(i) || h('span', {}))));
  }
  // Arriba del bloque fijo: lo que sale al pasar, o qué pasa al terminar.
  let slotFirma = '';
  function pintarSlot(p, { n, k, o }) {
    const item = p.item;
    const fin = (b, s) => h('div', { class: 'nextp-end' }, h('b', {}, b), h('span', {}, s));
    const clock = state.live?.uid === item?.uid ? state.live?.state?.clock : null;
    let nodo;
    if (!item) nodo = fin('Nada al aire', 'Elige algo en el Orden o en la Biblia y pulsa «Proyectar».');
    else if (clock) nodo = fin('Al terminar', 'Queda el fondo. Lo que sigue se elige en el Orden.');
    else if (item.kind === 'clock') nodo = fin('Al llegar a cero', 'La cuenta se queda en 0:00. Lo que sigue se elige en un módulo.');
    else if (o && n > 1 && p.next?.inside) {
      const pasos = pasosDe(o);
      const paso = pasos?.[k + 1];
      if (paso) {
        const firma = JSON.stringify([o.id, k + 1, p.styles]);
        if (firma !== slotFirma) { slotFirma = firma; siguiente.render({ mode: 'live', item: paso, styles: p.styles }); }
        nodo = h('div', { class: 'nextp' }, h('div', { class: 'lb' }, h('b', {}, 'Al pasar'), h('span', {}, nombrePaso(item.source, k + 1))), h('div', { class: 'pv' }, slotStage));
      } else nodo = fin('Al pasar', nombrePaso(item.source, k + 1));
    } else if (o) nodo = fin(ULTIMO[item.kind] || 'Es el último paso.', p.next?.orderId ? `Sigue en el Orden: ${p.next.title}.` : 'Es lo último del orden.');
    else nodo = p.next && !p.next.end ? fin('Al pasar', p.next.title) : fin('No hay más', 'Lo que sigue se elige en un módulo.');
    repintar(slot, nodo);
  }

  // ---- El bloque fijo ----
  function pintarVolver() {
    const queda = volverQueda();
    const b = state.projection?.back;
    volverB.classList.toggle('on', queda > 0);
    volverB.setAttribute('aria-disabled', String(!(queda > 0)));
    volverB.title = queda > 0 ? `Volver a ${b.title} · Mayús+V` : 'Volver deshace el último salto durante 10 s · Mayús+V';
    const [titulo, sub] = volverB.querySelector('.tt').children;
    titulo.textContent = queda > 0 ? `Volver a ${b.title}` : 'Nada que deshacer';
    sub.textContent = queda > 0 ? 'Deshace el último salto' : 'Volver · Mayús V';
    volverB.querySelector('.cnt').textContent = queda > 0 ? `${Math.ceil(queda / 1000)} s` : '';
  }
  function pintarBloque(p) {
    pintarVolver();
    const hay = Boolean(p.item) || p.mode === 'black';
    for (const [b, mode] of [[negro, 'black'], [fondo, 'clear']]) {
      const on = p.mode === mode && (mode === 'black' || Boolean(p.item));
      b.setAttribute('aria-pressed', String(on));
      b.disabled = !hay;
    }
  }
  function pintarCapas() {
    const slots = (state.layers?.slots || []).filter((s) => s.kind);
    repintar(capas, ...(slots.length ? slots.map((s) => h('button', {
      type: 'button', class: 'cchip', role: 'switch', 'aria-checked': String(Boolean(s.visible)), dataset: { capa: String(s.n) },
      title: `Capa ${s.n}: ${s.title}. ${s.visible ? 'A la vista: un toque la apaga' : 'Apagada: un toque la enciende'}`,
      onclick: guard(() => action('layers.visible', { n: s.n, visible: !s.visible })),
    }, h('span', { class: 'k', 'aria-hidden': 'true' }), h('span', { class: 'ell' }, s.title), h('span', { class: 'sr' }, `, capa ${s.n}`))) : [h('span', { class: 'lb' }, 'Sin capas')]));
  }
  setInterval(pintarVolver, 500);

  // ---- Los mandos sobre la vista: reproducir y pausar y el avance de lo que suena (video, YouTube, audio, himno) ----
  // Son los nodos de clipControls (projection/clip.js), que los sigue gobernando: se mudan de la zona a la vista, no se
  // copian. La zona se queda con lo que complementa: Cantado o Pista, la letra, el principio, ±10 s y los subtítulos.
  function mudar() {
    const fila = zctl.querySelector('.clip-jump')?.parentElement; // la fila de reproducir, con −10 y +10
    if (!fila) { vmandos.replaceChildren(); vmandos.hidden = true; return; }
    const boton = fila.querySelector(':scope > .btn.grow');
    const barra = zctl.querySelector('.clip-seek');
    if (boton && barra) vmandos.replaceChildren(boton, barra); // si no, ya se mudaron
    vmandos.hidden = false;
  }
  // Salen al mover el puntero sobre la vista y se van al salir de ella. Un clic en la vista (fuera de ellos) los esconde
  // sin tocar lo que está al aire, y siguen escondidos mientras el puntero no se mueva. Con el foco dentro se ven (CSS).
  let clicEn = null; // dónde fue el clic que los escondió
  const verMandos = (si) => { vista.dataset.mandos = si ? '1' : ''; };
  vista.addEventListener('pointermove', (ev) => {
    if (ev.pointerType === 'touch') return;
    if (clicEn && Math.hypot(ev.clientX - clicEn.x, ev.clientY - clicEn.y) < 4) return; // el temblor del clic no cuenta
    clicEn = null;
    verMandos(true);
  });
  vista.addEventListener('pointerleave', (ev) => {
    if (ev.pointerType === 'touch') return;
    // Arrastrando el avance hasta fuera de la vista, se van al soltar.
    if (ev.buttons) addEventListener('pointerup', () => { if (!vista.matches(':hover')) verMandos(false); }, { once: true });
    else verMandos(false);
  });
  vista.addEventListener('click', (ev) => {
    if (vmandos.contains(ev.target)) return;
    // Con el dedo no hay puntero que se mueva: un toque los muestra y otro los esconde.
    const esconder = ev.pointerType !== 'touch' || vista.dataset.mandos === '1';
    clicEn = esconder ? { x: ev.clientX, y: ev.clientY } : null;
    verMandos(!esconder);
  });
  // Lo que falta de lo que suena, siempre a la vista en la zona: los mandos de la vista solo salen al pasar el puntero.
  const relojAlAire = () => { const item = state.projection?.item; return item && state.live?.uid === item.uid ? state.live.state?.clock : null; };
  function pintarQueda() {
    const c = relojAlAire();
    queda.hidden = !c;
    if (!c) return;
    const falta = c.duration == null ? null : c.duration - positionAt(c);
    quedaTx.textContent = falta !== null && falta <= 0 ? 'Terminó' : c.playing ? (falta === null ? 'Suena' : 'Quedan') : (falta === null ? 'En pausa' : 'En pausa · quedan');
    quedaN.textContent = falta > 0 ? formatTime(Math.ceil(falta)) : '';
  }
  const tic = everyFrame(pintarQueda, 250);
  const vigilarQueda = () => { pintarQueda(); if (relojAlAire()?.playing) tic.start(); else tic.stop(); };

  // ---- Al día ----
  const pintarCapasVista = () => stage.setLayers(withOver((state.layers?.slots || []).map(lightLayer(isLocal)), state.projection));
  let antes = null;
  subscribe('projection', (p) => {
    stage.render(p);
    pintarCapasVista();
    pintarAire();
    pintarZona();
    mudar(); // después de createLiveControls, que se suscribió antes y ya montó los mandos del tipo
    vigilarQueda();
    // Lo que sale al aire se dice al lector de pantalla.
    const ahora = p.item ? `${p.item.uid}|${p.item.source?.step}` : '';
    if (antes !== null && ahora !== antes && p.item) say(`Al aire: ${titleOf(p.item)}`);
    antes = ahora;
  });
  subscribe('live', (l) => { stage.setLive(l); pintarSlot(state.projection || {}, { ...pasoActual(), o: delOrden() }); vigilarQueda(); });
  subscribe('pointer', (pt) => stage.setPointer(pt));
  subscribe('layers', () => { pintarCapasVista(); pintarCapas(); });
  subscribe('conexiones', ({ sonido }) => { stage.setSound(Boolean(sonido) && sonido === connectionId()); pintarAire(); pintarZona(); });
  subscribe('order', () => pintarZona());

  return {
    air,
    zona,
    setCompact(on) { compact = on; pintarAire(); pintarZona(); },
  };
}
