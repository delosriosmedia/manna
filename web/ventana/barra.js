// Lo que le faltaba arriba a la ventana principal (V6): las píldoras de lo que está al aire (proyector, dispositivos y tareas
// en curso), cada una un botón que abre su tarjeta flotante, y «Señalar» y «Mover» sobre la propia vista.
// Las tarjetas son popover «auto»: se cierran al tocar fuera y con Esc, y el foco vuelve al botón.
// Las píldoras son nodos que viven siempre (aire.js los pone en la cabecera o en el pie) y solo se les cambia el texto: así
// el foco y la tarjeta abierta no se pierden cuando lo de arriba se repinta.
import { action, state, subscribe } from '/core/api.js';
import { guard, h } from '/core/dom.js';
import { createJobsList } from '/core/jobs.js';
import { can } from '/core/session.js';
import { describeDisplay } from '/modules/projection/controls.js';
import { attachGestures } from '/modules/projection/gestures.js';
import { devicesBody } from '/modules/system/devices.js';
import { ic } from './piezas.js';

const PL = new Intl.PluralRules('es');
const plural = (n, uno, varios) => `${n} ${PL.select(n) === 'one' ? uno : varios}`;
const trabajos = () => (state.jobs?.list || []).filter((j) => j.state !== 'done');

// El proyector, dicho en una línea: texto entero, el corto (sin el estado) y si hay que mirarlo.
function proyector() {
  const d = state.projection?.display || {};
  const n = state.conexiones?.porRol?.proyeccion || 0;
  if (d.hasSecond || !d.on) {
    const { text } = d.hasSecond ? describeDisplay(d) : { text: 'Proyector apagado' };
    return { texto: text, corto: text.replace(/ (encendido|apagado)$/, ''), mal: !d.hasSecond || !d.on };
  }
  if (n) return { texto: `${plural(n, 'pantalla', 'pantallas')} de proyección`, corto: plural(n, 'pantalla', 'pantallas'), mal: false };
  return { texto: 'Sin segunda pantalla', corto: 'Sin segunda pantalla', mal: true };
}
function dispositivos() {
  const por = state.conexiones?.porRol || {};
  const n = Math.max(0, Object.values(por).reduce((a, b) => a + b, 0) - (por.proyeccion || 0) - 1); // sin esta ventana
  return n === 0 ? 'Ningún dispositivo' : plural(n, 'dispositivo', 'dispositivos');
}
// «2 tareas · 45 %», «1 con error», o las dos cosas. null: nada que decir (la píldora no ocupa sitio).
function tareas() {
  const lista = trabajos();
  const corre = lista.filter((j) => j.state !== 'error');
  const mal = lista.length - corre.length;
  if (!lista.length) return null;
  const avance = corre.filter((j) => j.progress != null);
  const pct = avance.length ? ` · ${Math.round(100 * avance.reduce((a, j) => a + j.progress, 0) / avance.length)} %` : '';
  const a = corre.length ? `${plural(corre.length, 'tarea', 'tareas')}${pct}` : '';
  const b = mal ? `${a ? ' · ' : ''}${mal} con error` : '';
  return { texto: a + b, corto: a || b, icono: a ? 'arrow-clockwise' : 'warning', mal: Boolean(mal) };
}

export function createBarra({ isLocal, vista, stage, screen }) {
  // ---- Una tarjeta flotante bajo su píldora ----
  function tarjeta(id, titulo, boton, llenar) {
    const cuerpo = h('div', { class: 'tc-body' });
    const caja = h('div', { id, class: 'tcard', popover: 'auto', role: 'dialog', 'aria-labelledby': `${id}-t` },
      h('div', { class: 'tc-hd' }, h('h2', { id: `${id}-t` }, titulo),
        h('button', { type: 'button', class: 'rb sm ghost', 'aria-label': `Cerrar «${titulo}»`, onclick: () => caja.hidePopover() }, ic('x'))), cuerpo);
    document.body.append(caja);
    caja.addEventListener('toggle', (e) => {
      boton.setAttribute('aria-expanded', String(e.newState === 'open'));
      // Cerrada, el foco vuelve a la píldora salvo que la persona ya lo haya llevado a otra parte.
      if (e.newState === 'closed' && (!document.activeElement || document.activeElement === document.body || caja.contains(document.activeElement))) boton.focus({ preventScroll: true });
    });
    // Tocar la píldora con la tarjeta abierta la cierra al soltar (tocar fuera), y el clic que sigue no la abre otra vez.
    let cerrada = 0;
    caja.addEventListener('beforetoggle', (e) => { if (e.newState === 'closed') cerrada = performance.now(); });
    const poner = () => {
      const r = (boton.closest('.status') || boton).getBoundingClientRect();
      caja.style.setProperty('--tc-r', `${Math.max(8, Math.round(innerWidth - r.right))}px`);
      caja.style.setProperty('--tc-y', `${Math.round(r.bottom + 8)}px`);
    };
    boton.addEventListener('click', guard(async () => {
      if (caja.matches(':popover-open')) return caja.hidePopover();
      if (performance.now() - cerrada < 300) return;
      await llenar(cuerpo);
      poner();
      caja.showPopover();
      // Si no cabe hacia abajo (la píldora del pie), sube lo justo.
      const sobra = caja.getBoundingClientRect().bottom - (innerHeight - 8);
      if (sobra > 0) caja.style.setProperty('--tc-y', `${Math.max(8, Math.round(caja.getBoundingClientRect().top - sobra))}px`);
      caja.querySelector('.tc-hd .rb').focus({ preventScroll: true });
    }));
    return { caja, cuerpo };
  }
  const pildora = (act, icono) => {
    const l = h('span', { class: 'l' });
    const b = h('button', { type: 'button', class: 'dev', dataset: { act }, 'aria-haspopup': 'dialog', 'aria-expanded': 'false', 'aria-controls': `tc-${act}` }, ic(icono), l);
    return { b, l, icono: b.firstChild };
  };
  // Le cambia el texto (entero, y lo que se quita primero al apretarse) sin rehacer el botón.
  const decir = (p, { texto, corto, mal }) => {
    p.l.replaceChildren(corto, h('span', { class: 'w' }, texto.slice(corto.length)));
    p.b.title = texto;
    p.b.classList.toggle('bad', Boolean(mal));
  };

  // ---- Proyector ----
  const pProy = pildora('proyector', 'monitor');
  const estado = h('p', { class: 'tc-estado' });
  const nota = h('p', { class: 'muted' });
  const alterna = h('button', { type: 'button', class: 'btn btn-ink', dataset: { act: 'encender' }, onclick: guard(() => action('projection.display', { on: !state.projection.display.on })) });
  const prueba = h('button', { type: 'button', class: 'btn', dataset: { act: 'prueba' }, onclick: guard(async () => { await action('projection.show', { kind: 'testcard', data: {} }); tProy.caja.hidePopover(); }) },
    ic('frame-corners'), 'Imagen de prueba');
  const tProy = tarjeta('tc-proyector', 'Proyector', pProy.b, () => {});
  tProy.cuerpo.append(estado, nota, h('div', { class: 'row' }, can('system.display') && alterna, prueba));
  function pintarProyector() {
    const d = state.projection?.display || {};
    const p = proyector();
    decir(pProy, p);
    estado.replaceChildren(ic(p.mal ? 'warning-circle' : 'check-circle'), h('b', {}, p.texto));
    nota.textContent = d.busy ? `La pantalla externa la usa otro Manna${d.busy.puerto ? ` (puerto ${d.busy.puerto})` : ''}.`
      : !d.hasSecond ? 'Este equipo no tiene una segunda pantalla conectada: conecta el proyector y se abrirá solo.'
        : d.on ? 'La proyección ocupa la segunda pantalla.' : 'La proyección está apagada: la segunda pantalla no muestra nada.';
    alterna.replaceChildren(ic('power'), d.on ? 'Apagar' : 'Encender');
    alterna.disabled = !d.on && !d.hasSecond; // apagar siempre se puede; encender, solo con una segunda pantalla
  }

  // ---- Dispositivos ----
  const pDisp = pildora('dispositivos', 'devices');
  tarjeta('tc-dispositivos', 'Conectar dispositivos', pDisp.b, async (cuerpo) => { cuerpo.replaceChildren(...await devicesBody(isLocal)); });

  // ---- Tareas ----
  const pTar = pildora('tareas', 'arrow-clockwise');
  const tTar = tarjeta('tc-tareas', 'Tareas en curso', pTar.b, () => {});
  createJobsList(tTar.cuerpo, { filter: (j) => j.state !== 'done' });
  function pintarTareas() {
    const t = tareas();
    pTar.b.hidden = !t;
    if (!t) { if (tTar.caja.matches(':popover-open')) tTar.caja.hidePopover(); return; }
    decir(pTar, t);
    const nuevo = ic(t.icono);
    pTar.icono.replaceWith(nuevo);
    pTar.icono = nuevo;
  }

  const alDia = () => { pintarProyector(); pintarTareas(); pDisp.l.textContent = dispositivos(); pDisp.b.title = `${dispositivos()} conectados`; };
  for (const ns of ['projection', 'conexiones', 'jobs']) subscribe(ns, alDia);
  alDia();

  // ---- Señalar y Mover, sobre la vista ----
  // Salen con los mandos de lo que suena (al pasar el puntero), en la esquina de arriba; encendidos, se quedan a la vista.
  let herramienta = null; // 'point' | 'move' | null
  attachGestures(vista, { stage, tool: () => herramienta, box: screen });
  const botones = [['point', 'hand-pointing', 'Señalar'], ['move', 'arrows-out-cardinal', 'Mover']].map(([id, glifo, rotulo]) =>
    h('button', { type: 'button', class: 'vtool', dataset: { tool: id }, title: `${rotulo} sobre la vista · Esc lo apaga`, 'aria-label': rotulo, 'aria-pressed': 'false',
      onclick: () => { herramienta = herramienta === id ? null : id; pintar(); } }, ic(glifo)));
  // El gesto sobre los botones no es de la vista (ni señala, ni esconde sus mandos).
  const el = h('div', { class: 'vtools', role: 'group', 'aria-label': 'Señalar y mover sobre la vista', hidden: true, onpointerdown: (e) => e.stopPropagation(), onclick: (e) => e.stopPropagation() }, ...botones);
  function pintar() {
    const item = state.projection?.item;
    const live = state.live?.uid === item?.uid ? state.live?.state : null;
    // Lo que suena se señala en «En vivo»: aquí su barra ya va llena.
    const sirve = Boolean(item) && state.projection.mode === 'live' && stage.pointable() && !live?.clock;
    const mueve = sirve && Boolean(live?.zoom);
    if ((herramienta === 'point' && !sirve) || (herramienta === 'move' && !mueve)) herramienta = null;
    el.hidden = !sirve;
    for (const b of botones) {
      b.hidden = b.dataset.tool === 'move' && !mueve;
      b.setAttribute('aria-pressed', String(b.dataset.tool === herramienta));
    }
    if (herramienta) vista.dataset.tool = herramienta; else delete vista.dataset.tool;
  }
  return {
    // Los nodos que van arriba (la de tareas solo cuando hay tareas).
    pildoras: () => [pProy.b, pDisp.b, pTar.b].filter((b) => !b.hidden),
    herramientas: el,
    pintar,
    // Esc: apaga la herramienta y dice si había una.
    apagar: () => { const habia = Boolean(herramienta); herramienta = null; pintar(); return habia; },
  };
}
