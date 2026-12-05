// «Probar la conexión»: 30 s midiendo la ida y vuelta (/api/ping) y el flujo en tiempo real, para saber desde un celular si la
// wifi del salón sirve para el culto. No pide PIN: se abre desde el inicio.
import { api } from './api.js';
import { h, dialog } from './dom.js';
import { icon } from './icons.js';
import { veredicto } from './medir-red.js';

const DURACION_MS = 30_000;
const CADA_MS = 500;
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;

export function abrirPruebaConexion() {
  const cuerpo = h('div', { class: 'prueba' });
  const { el, close } = dialog('Probar la conexión', cuerpo);
  let corrida = null; // lo que hay que parar al cerrar o al terminar

  const parar = () => {
    if (!corrida) return;
    clearInterval(corrida.reloj);
    corrida.flujo.close();
    corrida = null;
  };
  // El diálogo se cierra con ×, Esc o tocando fuera: en cualquiera de ellos se detiene sin dar veredicto.
  const vigilante = new MutationObserver(() => {
    if (el.isConnected) return;
    parar();
    vigilante.disconnect();
  });
  vigilante.observe(document.body, { childList: true });

  const pintar = (...nodos) => cuerpo.replaceChildren(...nodos);

  const inicio = () => pintar(
    h('p', { class: 'prueba-indicacion' }, 'Deja el celular donde se usará en el culto y espera 30 segundos.'),
    h('button', { class: 'btn primary big prueba-boton', onclick: empezar }, 'Empezar'));

  const sinRespuesta = () => pintar(
    h('div', { class: 'prueba-estado', role: 'alert' },
      icon('wifi-slash', 24),
      h('p', { class: 'prueba-frase' }, 'Manna no contesta desde este celular. Revisa que esté conectado a la misma wifi que el equipo principal.')),
    h('button', { class: 'btn primary big prueba-boton', onclick: inicio }, 'Probar otra vez'));

  const resultado = (datos) => {
    const dato = veredicto(datos);
    const bueno = dato.nivel === 'sirve';
    const ms = (n) => `${Math.round(n)} ms`;
    pintar(
      h('div', { class: `prueba-estado ${bueno ? 'sirve' : 'aviso'}`, role: 'status' },
        icon(bueno ? 'check-circle' : 'warning', 24),
        h('div', {}, h('p', { class: 'prueba-frase' }, dato.frase), dato.consejo && h('p', { class: 'prueba-consejo' }, dato.consejo))),
      h('div', { class: 'prueba-cifras' },
        h('p', {}, `Ida y vuelta típica: ${ms(dato.tipica)}`),
        h('p', {}, `La más lenta: ${ms(dato.lenta)}`),
        h('p', {}, `Cortes: ${datos.cortes} · Fallos: ${datos.fallos}`)),
      h('button', { class: 'btn primary big prueba-boton', onclick: inicio }, 'Probar otra vez'));
  };

  function empezar() {
    const barra = h('span', { class: 'prueba-barra-relleno' });
    const segundos = h('span', { class: 'prueba-segundos' }, '0 s de 30');
    const cortesTxt = h('span', {}, 'Sin cortes');
    const fallosTxt = h('span', {}, 'Sin fallos');
    pintar(
      h('div', { class: 'prueba-barra', role: 'progressbar', 'aria-label': 'Avance de la prueba', 'aria-valuemin': 0, 'aria-valuemax': 30 }, barra),
      segundos,
      h('p', { class: 'prueba-cuentas', role: 'status' }, cortesTxt, fallosTxt),
      h('button', { class: 'btn big prueba-boton', onclick: () => { parar(); inicio(); } }, 'Detener'));

    const datos = { tiempos: [], fallos: 0, cortes: 0 };
    const flujo = new EventSource('/api/events?rol=prueba');
    flujo.onerror = () => {
      datos.cortes += 1;
      cortesTxt.textContent = plural(datos.cortes, 'corte', 'cortes');
    };
    const mio = { flujo, reloj: null };
    corrida = mio;
    const inicioMs = performance.now();

    const ping = async () => {
      const t0 = performance.now();
      try {
        await api('/api/ping', { timeout: 2000, cache: 'no-store' });
        if (corrida !== mio) return true;
        datos.tiempos.push(performance.now() - t0);
        return true;
      } catch {
        if (corrida !== mio) return false;
        datos.fallos += 1;
        fallosTxt.textContent = plural(datos.fallos, 'fallo', 'fallos');
        return false;
      }
    };

    const pasar = () => {
      const corrido = Math.min(performance.now() - inicioMs, DURACION_MS);
      barra.style.transform = `scaleX(${corrido / DURACION_MS})`;
      const s = Math.floor(corrido / 1000);
      segundos.textContent = `${s} s de 30`;
      barra.parentElement.setAttribute('aria-valuenow', s);
      if (corrido < DURACION_MS) return;
      parar();
      resultado(datos);
    };

    // El primer ping decide si se empieza: sin él, Manna no contesta y no hay nada que medir.
    ping().then((llego) => {
      if (corrida !== mio) return;
      if (!llego) {
        parar();
        sinRespuesta();
        return;
      }
      mio.reloj = setInterval(() => { ping(); pasar(); }, CADA_MS);
    });
  }

  inicio();
}
