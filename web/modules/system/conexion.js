import { h, guard, pageZoom } from '../../core/dom.js';
import { icon } from '../../core/icons.js';
import { devicesBody } from './devices.js';

// El botón de la barra de arriba del Control total: el código QR para conectar dispositivos.
const createDevicesButton = (onclick) => h('button', {
  class: 'tool-btn tool-qr', 'aria-label': 'Conectar dispositivos', title: 'Conectar dispositivos', 'aria-expanded': 'false', 'aria-controls': 'tools-card', onclick,
}, icon('qr-mini', 20));

// La barra de arriba del Control total: el QR en una píldora. Pulsarlo (pedido del dueño, 2026-10-18) agranda la píldora en su sitio hasta
// ser una tarjeta con lo suyo, y lo que hay a su izquierda se corre; se encoge al pulsarlo otra vez, con Esc, al
// tocar fuera o cuando el ratón lleva 2 s fuera.
// La píldora (.topbar-tools) ocupa su sitio en la barra y crece solo de ancho; la tarjeta (.tools-card) cuelga de
// ella hacia abajo, sin mover lo demás de su fila.
const WIDTH = 360;
const LEAVE_MS = 2000;
export const connectionTools = (me) => (ctx) => {
  const title = h('h2', { class: 'tools-title' });
  const panel = h('div', { class: 'tools-panel' });
  const qr = createDevicesButton(() => toggle('qr'));
  const card = h('div', { class: 'tools-card glass', id: 'tools-card', onpointerenter: () => clearTimeout(leaving),
    onpointerleave: (e) => { if (e.pointerType === 'mouse' && open) leaving = setTimeout(close, LEAVE_MS); } },
  h('div', { class: 'tools-row' }, title, qr), panel);
  const slot = h('div', { class: 'topbar-tools', role: 'group', 'aria-label': 'Conexión' }, card);
  let open = null; // 'qr' mientras la tarjeta está abierta
  let leaving = 0;
  let closed = null; // { w, h, slot }: la píldora cerrada, y lo que crece en la fila al abrirse
  let run = 0; // cada apertura o cierre invalida lo que quedaba por hacer del anterior

  const outside = (e) => { if (!card.contains(e.target)) close(); };
  const onKey = (e) => {
    if (e.key !== 'Escape') return;
    e.stopPropagation(); // no cierra además el cajón (shell.js)
    close();
  };
  // Lleva la tarjeta a su tamaño con una transición corta; done() al terminar (o al instante sin animaciones).
  const resize = (w, hgt, done, slotW = w) => {
    const mine = ++run;
    card.style.width = `${card.offsetWidth}px`;
    card.style.height = `${card.offsetHeight}px`;
    void card.offsetWidth; // fija el punto de partida antes de cambiarlo
    card.classList.add('moving');
    card.style.width = `${w}px`;
    card.style.height = `${hgt}px`;
    slot.style.width = `${slotW}px`;
    const end = () => { if (mine === run) { card.classList.remove('moving'); done(); } };
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) end();
    else setTimeout(end, 240);
  };
  // Lo que mide la tarjeta con su contenido, a lo ancho que tendrá.
  const measure = (w) => {
    const [ow, oh] = [card.style.width, card.style.height];
    card.style.width = `${w}px`;
    card.style.height = '';
    const hgt = card.offsetHeight;
    card.style.width = ow;
    card.style.height = oh;
    return hgt;
  };

  async function fill() {
    title.textContent = 'Conectar dispositivos';
    panel.replaceChildren(...await devicesBody(me.isLocal));
    qr.setAttribute('aria-expanded', 'true');
  }

  const toggle = guard(async (which) => {
    clearTimeout(leaving);
    if (open === which) return close();
    const first = !open;
    open = which;
    if (first) {
      // Si aún se estaba cerrando, la medida de cerrada es la de antes.
      if (!card.classList.contains('open')) {
        closed = { w: slot.offsetWidth, h: card.offsetHeight };
        slot.style.width = `${closed.w}px`;
        slot.style.height = `${closed.h}px`; // la tarjeta sale de la fila: la píldora guarda su alto
        card.style.width = `${closed.w}px`;
        card.style.height = `${closed.h}px`;
        card.classList.add('open');
      }
      document.addEventListener('pointerdown', outside, true);
      document.addEventListener('keydown', onKey, true);
    }
    // La tarjeta no pasa del ancho de la barra (en el celular, la cubre entera). La píldora crece lo que dejan los
    // huecos de la barra y lo que puede encoger el estado al aire; si no basta, la tarjeta pasa por encima. Se mide al
    // abrirla, cerrada.
    const bar = slot.closest('.topbar');
    const w = Math.min(WIDTH, bar.clientWidth);
    if (first) {
      const gap = parseFloat(getComputedStyle(bar).columnGap) || 0;
      const inner = (el) => [...el.children].filter((c) => c.offsetWidth).reduce((sum, c) => sum + c.offsetWidth + gap, -gap);
      const status = bar.querySelector(':scope > .scene-status')?.offsetWidth || 0;
      const room = bar.clientWidth - [...bar.querySelectorAll(':scope > .tb-side')].reduce((sum, el) => sum + inner(el) + gap, 0) - status
        + Math.max(0, status - 160);
      closed.slot = Math.min(w, closed.w + Math.max(0, room));
    }
    panel.style.width = `${w}px`;
    // Anclada a la derecha de la píldora; si así se saldría por la izquierda (en el celular la píldora no está en el
    // borde), se corre hacia la derecha lo justo.
    const over = (bar.getBoundingClientRect().left - slot.getBoundingClientRect().right) / pageZoom() + w;
    card.style.right = over > 0 ? `${-over}px` : '';
    card.classList.add('filling');
    await fill();
    if (open !== which) return;
    resize(w, measure(w), () => { card.style.height = ''; }, closed.slot);
    requestAnimationFrame(() => card.classList.remove('filling'));
  });

  function close() {
    if (!open) return;
    // Si el foco estaba dentro (el PIN, un botón), vuelve al botón que la abrió en vez de perderse.
    if (card.contains(document.activeElement)) qr.focus();
    open = null;
    clearTimeout(leaving);
    document.removeEventListener('pointerdown', outside, true);
    document.removeEventListener('keydown', onKey, true);
    qr.setAttribute('aria-expanded', 'false');
    card.classList.add('filling');
    resize(closed.w, closed.h, () => {
      panel.replaceChildren();
      title.textContent = '';
      card.classList.remove('open', 'filling');
      for (const el of [card, slot, panel]) el.removeAttribute('style');
    });
  }
  return slot;
};
