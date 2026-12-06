// Ajustes por equipo: «nada se recorta para todos». Solo si ESTE equipo no alcanza, Manna pasa a lo ligero el fondo del
// control y el cristal de la interfaz; lo dice en Ajustes y deja forzarlo. Cada ajuste, encendido solo, dura hasta cerrar Manna.

import { prefs } from './prefs.js';

const AJUSTES = ['fondo', 'cristal'];
// Al abrir, los primeros cuadros siempre tardan (cargar y dibujar todo): no cuentan.
const GRACIA_MS = 10_000;
// Un video que empieza o sigue pierde cuadros mientras se pone en marcha (12 en 4 s en el PC de Leidy): no cuentan.
const ARRANQUE_MS = 5000;
const MODOS = ['auto', 'completo', 'ligero'];
const AVISOS = {
  fondo: 'Este equipo va justo: el fondo del control pasó a la copia ligera. Ajustes › Este equipo.',
  cristal: 'Este equipo va justo: la interfaz pasó a fondo sólido. Ajustes › Este equipo.',
};

// ---- Lógica pura ----

// Muestras { t (ms), total, perdidos } (los contadores de getVideoPlaybackQuality) cada segundo. Dice si en los
// últimos 10 s se perdió más del 2 % de los cuadros; con menos de 60 cuadros en la ventana no decide. El PC de Leidy
// pierde 1 o 2 sueltos cada pocos segundos (0,48 % en un minuto, hasta 1,13 % en 10 s) y el ajuste no lo mejora:
// ahí no debe encenderse (decisión del dueño, 2026-12-06).
export function ventanaCuadros({ ventanaMs = 10_000, minimo = 60, umbral = 0.02 } = {}) {
  let muestras = [];
  return {
    reiniciar() { muestras = []; },
    muestra(nueva) {
      const ultima = muestras.at(-1);
      // Un video nuevo empieza sus contadores de cero: lo medido hasta ahora ya no vale.
      if (ultima && (nueva.total < ultima.total || nueva.perdidos < ultima.perdidos)) muestras = [];
      muestras.push(nueva);
      while (muestras.length > 1 && muestras[1].t <= nueva.t - ventanaMs) muestras.shift();
      const primera = muestras[0];
      const cuadros = nueva.total - primera.total;
      if (primera.t > nueva.t - ventanaMs || cuadros < minimo) return { decide: false, ajusta: false, porcentaje: 0 };
      const porcentaje = ((nueva.perdidos - primera.perdidos) / cuadros) * 100;
      return { decide: true, ajusta: porcentaje > umbral * 100, porcentaje };
    },
  };
}

// La duración (ms) de cada cuadro. Dice si hubo 10 seguidos de más de 33 ms; uno normal reinicia la cuenta.
export function rachaLenta({ limiteMs = 33, seguidos = 10 } = {}) {
  let racha = 0;
  return {
    reiniciar() { racha = 0; },
    cuadro(ms) {
      racha = ms > limiteMs ? racha + 1 : 0;
      return racha >= seguidos;
    },
  };
}

// ---- Estado de la sesión ----
const sinEstado = () => ({ activo: false, desde: null, porque: '' });
const sesion = { fondo: sinEstado(), cristal: sinEstado() };
const avisados = new Set();
const oyentes = new Set();
let controla = false; // solo el control decide; la proyección únicamente mide y avisa

export const modoDe = (id) => {
  const guardado = prefs.get(`equipo.${id}`, 'auto');
  return MODOS.includes(guardado) ? guardado : 'auto';
};
export const estadoDe = (id) => ({ ...sesion[id] });
export const efectivo = (id) => {
  const modo = modoDe(id);
  return modo === 'ligero' || (modo === 'auto' && sesion[id].activo);
};
export function alCambiar(fn) {
  oyentes.add(fn);
  return () => oyentes.delete(fn);
}
const avisarCambio = () => { for (const fn of oyentes) fn(); };
const necesitaMedir = (id) => modoDe(id) === 'auto' && !sesion[id].activo;

// ---- Entre ventanas del mismo equipo ----
let enlace = null;
function canal() {
  if (enlace || typeof BroadcastChannel === 'undefined') return enlace;
  enlace = new BroadcastChannel('manna-ajustes-equipo');
  enlace.onmessage = ({ data }) => {
    if (data?.tipo === 'fondo') {
      if (controla && Number.isFinite(data.porcentaje)) encender('fondo', `la proyección perdía cuadros (${data.porcentaje.toFixed(1).replace('.', ',')} %)`);
    } else if (AJUSTES.includes(data?.id)) {
      sesion[data.id] = data.tipo === 'estado' ? { activo: true, desde: data.desde, porque: data.porque } : sinEstado();
      avisarCambio();
    }
  };
  return enlace;
}
const difundir = (mensaje) => canal()?.postMessage(mensaje);

// ---- Encender y forzar ----
function encender(id, porque) {
  if (!necesitaMedir(id)) return;
  sesion[id] = { activo: true, desde: Date.now(), porque };
  difundir({ tipo: 'estado', id, desde: sesion[id].desde, porque });
  avisarCambio();
  if (avisados.has(id)) return;
  avisados.add(id);
  import('/core/dom.js').then((dom) => dom.toast(AVISOS[id], 'warn'));
}

// Elegir algo en Ajustes borra lo que se encendió solo: se parte de cero.
export function forzar(id, modo) {
  if (!AJUSTES.includes(id) || !MODOS.includes(modo) || modo === modoDe(id)) return;
  prefs.set(`equipo.${id}`, modo);
  sesion[id] = sinEstado();
  difundir({ tipo: 'modo', id });
  avisarCambio();
}

// ---- Medir ----
// En la ventana de proyección: lee los cuadros perdidos de los videos que se reproducen y se lo cuenta al control.
export function vigilarProyeccion(stageEl) {
  canal();
  const ventana = ventanaCuadros();
  const desde = new Map(); // cuándo empezó a reproducirse cada video, para dejarle su arranque
  let medidos = '';
  setInterval(() => {
    const ahora = performance.now();
    const reproduciendo = [...(stageEl || document).querySelectorAll('video')].filter((v) => !v.paused && !v.ended && v.readyState > 2);
    for (const video of [...desde.keys()]) if (!reproduciendo.includes(video)) desde.delete(video);
    for (const video of reproduciendo) if (!desde.has(video)) desde.set(video, ahora);
    const listos = reproduciendo.filter((video) => ahora - desde.get(video) >= ARRANQUE_MS);
    // Oculta o sin video al aire no hay nada que medir, y lo anterior ya no vale.
    if (!listos.length || document.visibilityState !== 'visible' || !necesitaMedir('fondo')) {
      ventana.reiniciar();
      medidos = '';
      return;
    }
    // Si cambia qué videos se miden, lo contado hasta ahora ya no vale.
    const cuales = listos.map((video) => video.currentSrc).join('|');
    if (cuales !== medidos) { ventana.reiniciar(); medidos = cuales; }
    const suma = { t: ahora, total: 0, perdidos: 0 };
    for (const video of listos) {
      const calidad = video.getVideoPlaybackQuality?.();
      suma.total += calidad?.totalVideoFrames || 0;
      suma.perdidos += calidad?.droppedVideoFrames || 0;
    }
    const { ajusta, porcentaje } = ventana.muestra(suma);
    if (ajusta) difundir({ tipo: 'fondo', porcentaje });
  }, 1000);
}

// En el control: mide cuánto tarda cada cuadro, solo con la página visible y mientras el ajuste pueda encenderse.
export function vigilarInterfaz() {
  if (controla) return;
  controla = true;
  canal();
  const racha = rachaLenta();
  let pedido = 0;
  let anterior = null;
  const inicio = performance.now();
  const cuadro = (t) => {
    pedido = 0;
    if (t - inicio < GRACIA_MS) racha.reiniciar();
    else if (anterior != null && racha.cuadro(t - anterior)) encender('cristal', 'la interfaz se atrasaba');
    anterior = t;
    if (necesitaMedir('cristal') && document.visibilityState === 'visible') pedido = requestAnimationFrame(cuadro);
  };
  const arrancar = () => {
    if (pedido || !necesitaMedir('cristal') || document.visibilityState !== 'visible') return;
    // El primer cuadro tras volver a la página dura mucho y no cuenta.
    racha.reiniciar();
    anterior = null;
    pedido = requestAnimationFrame(cuadro);
  };
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') arrancar();
    else { cancelAnimationFrame(pedido); pedido = 0; }
  });
  alCambiar(arrancar);
  arrancar();
}
