import { h, pageZoom } from '../../core/dom.js';
import { keyOf, kindOf } from '../../core/kinds.js';
import '../kinds.js';

// "Escenario": dibuja el estado de proyección dentro de cualquier contenedor.
// Lo usan la pantalla de proyección (a tamaño completo) y las vistas previas del control (en
// miniatura): todo se mide en relación con el alto del contenedor, así que ambas se ven igual.
//
// El escenario pone el fondo y decide qué se ve según el modo (al aire, solo fondo, negro).
// El contenido lo dibuja el tipo de cada elemento (ver web/core/kinds.js).
//
// Encima de lo que está al aire van las cuatro capas (módulo Capas, fase 31), que solo dibuja quien llama a
// setLayers (la pantalla de proyección): siguen ahí con «Negro» y «Solo fondo». withOver les suma la capa del orador.
//
// sound: esta pantalla es la que suena. Lo decide el servidor y puede cambiar (setSound).
// thumbnail: es una miniatura de una lista (los pasos del orden del culto): el tipo carga lo más ligero que tenga.
// Una miniatura (thumbnail) no reproduce lo que suena: un video muestra su imagen, sin gastar batería, red ni
// procesador en un celular (still).
// La capa del orador va encima de las demás y, a diferencia de ellas, obedece a «Negro» y «Solo fondo».
// Una página no se carga en un dispositivo: en el equipo principal correría dos veces, y en un celular gastaría datos y memoria.
// En un celular se ve una tarjeta en su lugar (decisión 69: la vista previa, tal cual, dicho lo que no se puede mostrar).
export const lightLayer = (isLocal) => (s) => {
  if (s.kind !== 'web') return s;
  return isLocal ? { n: s.n } : { n: s.n, kind: 'web-card', visible: s.visible, ready: true, uid: s.uid, content: { title: s.title } };
};
export const withOver = (slots = [], { over, mode } = {}) => (over ? [...slots, { ...over, n: slots.length + 1, ready: true, visible: mode === 'live' }] : slots);

// moving: la proyección de fondo de un dispositivo remoto: un video se mueve, con su copia de vista previa (decisión 69).
export function createStage(container, { sound: initialSound = false, thumbnail = false, moving = false } = {}) {
  let sound = initialSound;
  let lite = moving; // solo la copia de vista previa; setLite lo cambia sin rehacer el escenario
  const bg = h('div', { class: 'stage-bg' });
  const overlay = h('div', { class: 'stage-overlay' });
  const content = h('div', { class: 'stage-content' });
  const layerHost = h('div', { class: 'stage-layers' });
  const pointer = h('div', { class: 'stage-pointer', hidden: true });
  container.classList.add('stage');
  container.replaceChildren(bg, overlay, content, layerHost, pointer);

  let drawn = null;  // { kind, view }: lo que hay dibujado ahora
  let current = null; // el último elemento recibido
  let live = null;    // { uid, state, volume }
  let point = null;   // { uid, x, y }: dónde señala el puntero (espacio "pointer" del servidor)
  let lastKey = '';
  let styles = null;  // los de Ajustes: también los usan las capas
  const layers = [];  // por capa: { el, view, key, item }
  let slots = [];

  // El fondo de Ajustes (color, degradado o imagen) y su velo oscuro: el de lo que está al aire y el de una capa que tapa.
  function paintBackground(back, veil) {
    back.style.background = styles.backgroundType === 'image' && styles.bgImage
      ? `url("${styles.bgImage}") center / cover no-repeat`
      : styles.backgroundType === 'gradient' ? styles.bgGradient : styles.bgColor;
    veil.style.opacity = styles.overlayOpacity;
  }

  // Una capa se dibuja con el tipo de su elemento, sin fondo (salvo el que tapa, `cover`: con el de Ajustes, y sus propias
  // clases, que «Negro» y «Solo fondo» no apagan), y se carga una sola vez: ocultarla no la quita (una
  // página sigue cargada) y cambiar lo que está al aire no la toca. Solo se rehace si cambia su elemento o se recarga
  // (uid). Si deja de estar lista (una página cuya dirección dejó de contestar) se queda como está; lo que aún no se
  // ha cargado espera a que lo esté.
  // Una capa que falla al dibujarse se vacía y se oculta, y no se reintenta hasta que tenga otra cosa (`broken`): antes
  // el error cortaba render() y el proyector se congelaba entero, también «Negro» (N2-3-1 de la auditoría integral).
  function drawLayers() {
    slots.forEach((slot, i) => {
      const layer = layers[i] ||= { el: layerHost.appendChild(h('div', { class: 'stage-layer', dataset: { n: i + 1 } })) };
      const key = slot.kind && slot.content ? `${slot.kind}|${slot.uid}` : '';
      if (layer.broken && layer.broken !== key) layer.broken = '';
      if (layer.broken) return;
      try {
        drawLayer(slot, layer, key);
      } catch (err) {
        console.error(`La capa ${i + 1} no se pudo dibujar:`, err);
        try { layer.view?.destroy?.(); } catch { /* ya falló */ }
        layer.el.replaceChildren();
        layer.el.style.visibility = 'hidden';
        Object.assign(layer, { view: null, key: '', item: null, cover: null, broken: key });
      }
    });
    // La del orador ya no está: su sitio queda vacío.
    for (const layer of layers.slice(slots.length)) {
      layer.view?.destroy?.();
      layer.el.replaceChildren();
      Object.assign(layer, { view: null, key: '', item: null, cover: null });
    }
    liveLayers();
  }
  function drawLayer(slot, layer, key) {
    if (layer.key && layer.key !== key) {
      layer.view?.destroy?.();
      layer.el.replaceChildren();
      layer.view = null;
      layer.key = '';
    }
    const def = key && kindOf(slot.kind);
    if (!layer.view && def && slot.ready && styles) {
      let host = layer.el;
      layer.cover = def.cover ? { back: h('div', { class: 'layer-bg' }), veil: h('div', { class: 'layer-veil' }) } : null;
      if (layer.cover) {
        host = h('div', { class: 'layer-body' });
        layer.el.replaceChildren(layer.cover.back, layer.cover.veil, host);
      }
      // El que tapa ajusta su letra en su capa (--fit), no en todo el escenario: lo que está al aire tiene la suya.
      layer.view = def.draw(host, { stage: layer.cover ? layer.el : container, layer: true });
      layer.key = key;
      layer.sig = '';
    }
    if (layer.cover && layer.view) paintBackground(layer.cover.back, layer.cover.veil);
    layer.item = layer.view ? { ...slot.content, uid: slot.uid } : null;
    // update solo si cambió lo que lleva la capa: rehacer su texto y reajustarlo en cada parche forzaba el diseño (E5-08).
    const sig = layer.view && JSON.stringify([layer.item, styles]);
    if (layer.view && sig !== layer.sig) {
      layer.sig = sig;
      layer.view.update(layer.item, { mode: 'live', styles });
    }
    const on = Boolean(layer.view) && slot.visible;
    layer.el.style.visibility = on ? '' : 'hidden';
    layer.view?.visible?.(on && document.visibilityState === 'visible');
  }
  // Lo que suena en una capa (el tictac de un temporizador) suena, como todo, solo en la pantalla que suena.
  function liveLayers() {
    for (const layer of layers) layer?.view?.live?.(null, { volume: live?.volume ?? 1, sound, still: thumbnail });
  }

  // El tipo dice dónde cae en pantalla un punto de su contenido (locate); el que no sabe, no lo muestra.
  function placePointer() {
    const on = point?.x != null && point.uid === current?.uid && container.dataset.mode === 'live';
    const at = on ? drawn?.view.locate?.(point.x, point.y) : null;
    pointer.hidden = !at;
    if (!at) return;
    const r = container.getBoundingClientRect();
    const z = pageZoom(); // de píxeles de pantalla a los de la página (tamaño de la interfaz)
    pointer.style.transform = `translate(${(at.x - r.left) / z}px, ${(at.y - r.top) / z}px)`;
  }

  function applyLive() {
    if (!drawn?.view.live || !current) return;
    const mine = live && live.uid === current.uid ? live.state : null;
    // La pantalla que suena no pasa a lo ligero: sin la copia se quedaría sin sonido.
    drawn.view.live(mine, { volume: live?.volume ?? 1, sound, still: thumbnail && !moving, lite: lite && !sound });
  }

  function render({ mode, item, styles: next }) {
    styles = next;
    if (slots.length) drawLayers(); // las capas siguen la letra y los colores de Ajustes
    container.dataset.mode = item ? mode : (mode === 'black' ? 'black' : 'clear');
    paintBackground(bg, overlay);
    container.style.setProperty('--fs', styles.fontSize);
    container.style.setProperty('--cue', (styles.subtitleSize ?? 100) / 100);

    current = item;
    if (!item) {
      // Sin contenido se conserva lo dibujado (queda oculto por el modo), para que se desvanezca
      // en vez de desaparecer de golpe; lo que suene, se detiene.
      drawn?.view.stop?.();
      placePointer();
      return;
    }
    const def = kindOf(item.kind);
    if (drawn && drawn.kind !== item.kind) {
      drawn.view.destroy?.();
      content.replaceChildren();
      drawn = null;
    }
    container.dataset.fill = def?.background === false ? 'full' : 'text';
    if (!def) return; // tipo que esta versión no sabe dibujar
    // Si lo nuevo no se puede dibujar, se quita lo que había y queda el fondo: nunca lo anterior, que sería un
    // versículo equivocado (N2-3-2). El siguiente cambio vuelve a empezar de cero.
    const reused = Boolean(drawn); // la misma vista, con otro contenido (de una diapositiva a la siguiente)
    try {
      if (!drawn) drawn = { kind: item.kind, view: def.draw(content, { stage: container, sound, thumbnail }) };
      drawn.view.update(item, { mode, styles });
    } catch (err) {
      console.error(`No se pudo dibujar ${item.kind}:`, err);
      try { drawn?.view.destroy?.(); } catch { /* ya falló */ }
      content.replaceChildren();
      drawn = null;
      lastKey = '';
      placePointer();
      return;
    }
    const key = keyOf(item);
    // Sin fundido entre dos de pantalla completa del mismo tipo: la imagen vieja sigue hasta que llega la nueva, y fundir
    // pasaba por el fondo en cada «Siguiente» o devolvía la anterior un momento (E3-01 y E3-02 de la auditoría).
    if (key !== lastKey && mode === 'live' && !(reused && def.background === false)) content.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 250 });
    lastKey = key;
    applyLive();
    placePointer();
  }

  return {
    render,
    setPointer(next) {
      point = next;
      // Solo las pantallas que muestran el puntero vigilan su tamaño y el encuadre (las miniaturas, no).
      if (!placePointer.watching) {
        placePointer.watching = true;
        new ResizeObserver(placePointer).observe(container);
        content.addEventListener('transitionend', placePointer);
        content.addEventListener('load', placePointer, true);
      }
      placePointer();
    },
    // Qué punto del contenido al aire hay bajo unas coordenadas de la página (o null).
    pointAt: (clientX, clientY) => (current && container.dataset.mode === 'live' ? drawn?.view.spot?.(clientX, clientY) ?? null : null),
    // Estado en vivo de lo que está al aire (espacio "live" del servidor).
    setLive(next) {
      live = next;
      applyLive();
      liveLayers();
    },
    setLite(value) {
      if (lite === Boolean(value)) return;
      lite = Boolean(value);
      applyLive();
    },
    setSound(value) {
      if (sound === Boolean(value)) return;
      sound = Boolean(value);
      applyLive();
      liveLayers();
    },
    // ¿Lo dibujado sabe situar un punto? (con eso se puede señalar sobre él)
    pointable: () => Boolean(drawn?.view.locate),
    // Las capas (espacio "layers" del servidor). Una página de una capa sabe si se ve (`visible`), también cuando la
    // ventana de proyección se oculta.
    setLayers(next) {
      if (!slots.length) document.addEventListener('visibilitychange', drawLayers);
      slots = next || [];
      drawLayers();
    },
  };
}
