import { connect, connectionId, session, state, subscribe } from '../core/api.js';
import { $ } from '../core/dom.js';
import { createStage, withOver } from '../modules/projection/stage.js';
import { preferStableAddress } from '../core/upgrade.js';
import { ensureRole } from '../core/session.js';
import { watchBlocked } from '../core/blocked.js';
import { keepAwake } from '../core/despierto.js';
import { vigilarProyeccion } from '/core/ajustes-equipo.js';

// Pantalla de proyección: solo muestra. La usan la ventana de la segunda pantalla
// y cualquier dispositivo que elija esta función.
const me = await session.get().catch(() => null);
// Desde internet, también la proyección pide PIN, como las demás funciones.
if (me?.internet) await ensureRole('proyeccion');
// Una sola salida de sonido: el servidor elige qué pantalla suena (la primera de proyección
// abierta en el equipo principal). Las demás reproducen en silencio, sin eco ni desfases.
const stage = createStage($('#stage'));
vigilarProyeccion($('#stage'));
subscribe('projection', (p) => { stage.render(p); stage.setLayers(withOver(state.layers?.slots, p)); });
subscribe('live', (live) => stage.setLive(live));
subscribe('pointer', (p) => stage.setPointer(p));
subscribe('layers', ({ slots }) => stage.setLayers(withOver(slots, state.projection)));
subscribe('conexiones', ({ sonido }) => stage.setSound(Boolean(sonido) && sonido === connectionId()));
watchBlocked({ buttons: false });
connect('proyeccion');
// Una pantalla remota que entró por la IP pasa a la dirección con nombre si puede.
if (me) preferStableAddress(me);

const toggleFullscreen = () => {
  if (document.fullscreenElement) document.exitFullscreen();
  else document.documentElement.requestFullscreen?.().catch(() => {});
};
// Un televisor no tiene doble clic ni tecla F: en su navegador, el botón OK del control (o un toque
// del puntero) pone la pantalla completa. Solo entra, nunca sale: si llegan dos pulsaciones
// seguidas no se deshace. Para salir está el botón "Atrás" del televisor.
const isTv = /smart-?tv|tizen|web0s|webos|hbbtv|netcast|viera|bravia/i.test(navigator.userAgent);
const enterFullscreen = () => {
  if (!document.fullscreenElement) document.documentElement.requestFullscreen?.().catch(() => {});
};
document.addEventListener('dblclick', toggleFullscreen);
if (isTv) document.addEventListener('click', enterFullscreen);
document.addEventListener('keydown', (e) => {
  if (e.key === 'f' || e.key === 'F') toggleFullscreen();
  else if (e.key === 'Enter') enterFullscreen();
});

// Mantiene la pantalla encendida en celulares y tabletas: Wake Lock no lo da el navegador por http, así que se usa el
// video mudo de los móviles (E1-10 de la auditoría integral: una tableta como proyección se apagaba a mitad del culto).
keepAwake();

const hint = $('#hint');
if (isTv) hint.textContent = 'Pulsa OK en el control para pantalla completa';
// En la ventana de kiosco ya está a pantalla completa: no hace falta la pista.
if (window.innerHeight >= screen.height - 2) hint.remove();
else setTimeout(() => { hint.style.opacity = 0; }, 5000);
