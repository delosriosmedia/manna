// La franja de lo elegido en Medios (entre la lista y el pie): el encuadre de una imagen, la vista previa de un video, lo
// que pasa con un archivo que aún no está listo y las diapositivas de una presentación con sus avisos de letras.
// Medios le da lo que ya sabe de cada elemento (estado, usable) y le pide repintar o proyectar; aquí solo se dibuja.
import { action, connectionIsLocal, state, upload } from '/core/api.js';
import { dialog, guard, h, toast } from '/core/dom.js';
import { centerOf, FULL_VIEW, visible } from '/modules/projection/view.js';
import { pageUrl, thumbUrl } from '/modules/slides/deck.js';
import { ic } from './piezas.js';

const ENCUADRES = [['contain', 'Completa', 'Se ve entera; con bandas negras si no tiene la forma de la pantalla'], ['cover', 'Llenar', 'Llena la pantalla; se recorta lo que sobre']];
const PANTALLA = { W: 16, H: 9 };
const pantalla = (im) => ({ ...PANTALLA, iw: im.width, ih: im.height });
const vista = (im, movido) => ({ fit: 'cover', ...FULL_VIEW, ...(im.x != null && { x: im.x, y: im.y }), ...movido });
const ajuste = (im) => im.fit || 'cover';
const reparto = (ini, tam) => (tam < 1 ? (ini / (1 - tam)) * 100 : 50);
const jobsDeDeck = (id) => (state.jobs?.list || []).filter((j) => j.owner === 'slides' && j.ref === id);
const herramienta = (id) => (state.tools?.list || []).find((t) => t.id === id);

// Una barra fina con su texto: el avance de un trabajo o, con mal, el problema (nunca solo color).
export const barra = (s) => (s.mal
  ? h('div', { class: 'mst mal' }, ic('warning', 'sm'), h('span', { class: 'ell', title: s.texto }, s.texto))
  : h('div', { class: 'mst' },
    h('div', { class: `bar${s.p == null ? ' busy' : ''}`, role: 'progressbar', 'aria-valuemin': 0, 'aria-valuemax': 100, 'aria-valuenow': s.p ?? 0, 'aria-label': s.texto }, h('span', { style: `width: ${s.p ?? 0}%` })),
    h('span', { class: 'ell', title: s.texto }, s.texto)));

// El recuadro 16:9 con lo que se verá en la pantalla. En «Llenar», arrastrar la foto elige el punto que queda en el centro
// (la cuenta es la de la proyección, projection/view.js). leer() da la imagen al día: el recuadro del diálogo no se rehace.
function marco(id, leer) {
  const foto = h('img', { alt: '', draggable: false });
  const el = h('div', { class: 'mframe' }, foto);
  let agarre = null; // de dónde partió el arrastre
  let movido = null; // el punto elegido; se queda hasta que el recuadro se rehace con el estado nuevo
  function pintar() {
    const im = leer();
    if (!im) return;
    if (foto.getAttribute('src') !== (im.url || im.thumb)) foto.src = im.url || im.thumb;
    el.dataset.fit = ajuste(im);
    const v = im.width && ajuste(im) === 'cover' ? visible(pantalla(im), vista(im, movido)) : null;
    foto.style.objectPosition = v ? `${reparto(v.left, v.width)}% ${reparto(v.top, v.height)}%` : '';
  }
  el.addEventListener('pointerdown', (e) => {
    const im = leer();
    if (!im || ajuste(im) !== 'cover' || !im.width) return;
    agarre = { px: e.clientX, py: e.clientY, centro: centerOf(pantalla(im), vista(im, movido)), visto: visible(pantalla(im), vista(im, movido)) };
    try { el.setPointerCapture(e.pointerId); } catch { /* sin captura: se sigue igual */ }
  });
  el.addEventListener('pointermove', (e) => {
    const im = leer();
    if (!agarre || !im) return;
    const r = el.getBoundingClientRect();
    movido = centerOf(pantalla(im), { ...vista(im, movido), x: agarre.centro.x - ((e.clientX - agarre.px) / r.width) * agarre.visto.width, y: agarre.centro.y - ((e.clientY - agarre.py) / r.height) * agarre.visto.height });
    pintar();
  });
  const soltar = guard(async () => {
    if (!agarre) return;
    agarre = null;
    if (movido) await action('media.fit', { id, fit: 'cover', ...movido });
  });
  el.addEventListener('pointerup', soltar);
  el.addEventListener('pointercancel', soltar);
  pintar();
  return el;
}

export function crearElegido({ can, pintar, proyectar, estado, usable }) {
  const editar = () => can('media.edit');
  const admin = () => can('system.admin');
  const boton = (texto, icono, fn, extra = {}) => h('button', { type: 'button', class: 'btn btn-line sm', onclick: fn, ...extra }, ic(icono, 'sm'), texto);

  // Los archivos que se piden con un botón: se crean una vez, para que repintar no los pierda mientras se elige.
  let subsDe = null;
  const subs = h('input', { type: 'file', accept: '.srt,.vtt,text/vtt', hidden: true, onchange: guard(async () => {
    const f = subs.files[0];
    subs.value = '';
    if (!f || !subsDe) return;
    await upload(`/api/media/clips/${subsDe}/subtitles`, f, { headers: { 'Content-Type': 'text/plain' } });
    toast('Subtítulos añadidos. Se activan desde los mandos mientras el video está al aire.');
  }) });
  const letra = h('input', { type: 'file', accept: '.ttf,.otf,.ttc', hidden: true, onchange: guard(async () => {
    const f = letra.files[0];
    letra.value = '';
    if (!f) return;
    const { fixed } = await upload('/api/slides/letra', f, { headers: { 'Content-Type': 'application/octet-stream' } });
    toast(fixed.length ? `Instalada. Ya no falta ${fixed.join(', ')}: se convierte de nuevo.` : 'Se instaló la letra, pero no es ninguna de las que faltan.');
  }) });

  function imagen(e) {
    const fit = ajuste(e.x);
    const leer = () => (state.media?.images || []).find((i) => i.id === e.id);
    const nota = fit === 'cover' ? 'Arrastra la foto para elegir qué parte queda en el centro.' : ENCUADRES[0][2];
    const ampliar = () => {
      const box = dialog('Lo que se verá en la pantalla', marco(e.id, leer), h('p', { class: 'muted' }, nota));
      box.el.querySelector('.modal').classList.add('grande');
    };
    return h('div', { class: 'melg' }, h('div', { class: 'mview' }, marco(e.id, leer)),
      h('div', { class: 'mctl' },
        h('div', { class: 'seg', role: 'group', 'aria-label': 'Encuadre de la imagen', dataset: { roving: 'x' } },
          ...ENCUADRES.map(([id, nombre, title]) => h('button', { type: 'button', dataset: { encuadre: id }, 'aria-pressed': String(fit === id), title, disabled: !editar(), onclick: guard(() => action('media.fit', { id: e.id, fit: id })) }, nombre))),
        boton('Ampliar', 'arrows-out', ampliar, { dataset: { act: 'ampliar' } }),
        h('p', { class: 'ps' }, nota)));
  }

  // Un solo <video> por elemento: repintar lo saca de la página (y lo pausa), así que se guarda y, si sonaba, se reanuda.
  let guardado = null; // { id, src, v }
  function video(e) {
    const x = e.x;
    subsDe = e.id; // el campo de subtítulos solo está en la franja de este video
    const src = x.url || (connectionIsLocal() && x.original?.playable ? x.original.url : null);
    let previa;
    if (!src) previa = h('div', { class: 'mframe vacio' }, ic('video'), h('span', {}, 'Aún no se puede ver en este dispositivo'));
    else {
      if (guardado?.id !== e.id || guardado.src !== src) guardado = { id: e.id, src, v: h('video', { muted: true, playsInline: true, preload: 'metadata', poster: x.poster || '', src }) };
      const { v } = guardado;
      const sonaba = !v.paused;
      const play = h('button', { type: 'button', class: 'rb sm mplay', dataset: { act: 'previa' }, onclick: () => (v.paused ? v.play() : v.pause()) });
      const sync = () => { play.replaceChildren(ic(v.paused ? 'play' : 'pause')); play.setAttribute('aria-label', v.paused ? 'Reproducir la vista previa' : 'Pausar la vista previa'); };
      v.onplay = v.onpause = v.onended = sync;
      sync();
      if (sonaba) requestAnimationFrame(() => v.play().catch(() => {}));
      previa = h('div', { class: 'mframe mprev' }, v, play);
    }
    return h('div', { class: 'melg' }, h('div', { class: 'mview' }, previa),
      h('div', { class: 'mctl' },
        editar() && boton(x.subtitles ? 'Cambiar los subtítulos' : 'Añadir subtítulos', 'closed-captioning', () => subs.click(), { title: '.srt o .vtt', dataset: { act: 'subtitulos' } }),
        editar() && x.subtitles && boton('Quitar los subtítulos', 'x', guard(() => action('media.subtitlesRemove', { id: e.id })), { dataset: { act: 'quitarsubs' } }),
        h('p', { class: 'ps' }, src ? 'Se ve solo aquí y sin sonido: en el proyector sí suena al proyectarlo.' : 'Cuando esté la copia o el original, podrás verlo aquí.'),
        subs));
  }

  // Un video o un audio que aún no está listo (o que falló).
  function pendiente(e, s) {
    const ff = herramienta('ffmpeg');
    return h('div', { class: 'melg pendiente' }, barra(s || { texto: 'Aún no está listo. Se podrá proyectar cuando lo esté.' }),
      s?.mal && editar() && boton('Reintentar', 'arrow-clockwise', guard(() => action('media.retry', { id: e.id })), { dataset: { act: 'reintentar' } }),
      e.x.status === 'needs-ffmpeg' && admin() && boton(ff?.installing ? 'Instalando ffmpeg…' : 'Instalar ffmpeg', 'download-simple', guard(() => action('tools.install', { id: 'ffmpeg' })), { disabled: Boolean(ff?.installing), dataset: { act: 'instalar' } }));
  }

  function presentacion(e, s) {
    const d = e.x;
    const lista = d.status === 'ready';
    const trabajo = s && !s.mal;
    const fallo = jobsDeDeck(d.id).filter((j) => j.state === 'error').at(-1);
    // Las letras: las que faltan, las que se ven con una gemela (dicho con calma) y lo de Keynote que salió como imagen.
    const avisos = lista && !trabajo ? [
      d.missingFonts && { mal: true, t: `Faltan letras en este equipo: ${d.missingFonts.join(', ')}.${admin() ? '' : ' Que el administrador las instale o las suba.'}` },
      d.missingFonts && fallo && { mal: true, t: fallo.error },
      d.soft && { t: `${d.soft.length === 1 ? `La diapositiva ${d.soft[0]} lleva` : `Las diapositivas ${d.soft.join(', ')} llevan`} algo que Manna no sabe traducir (un gráfico, una tabla, un video): se ve con menos nitidez.` },
      d.replacedFonts && { t: `${d.replacedFonts.map((f) => `${f.name} se ve con ${f.as}`).join(', ')}, de las mismas medidas.` },
    ].filter(Boolean) : [];
    const deckcraft = herramienta('deckcraft-web')?.found;
    const editarDeck = can('slides.edit');
    return h('div', { class: 'melg deck' },
      h('div', { class: 'mctl' },
        lista && editarDeck && d.liveable && (d.live
          ? boton('Pasar como imágenes', 'images', guard(() => action('slides.live', { id: d.id, on: false })), { title: 'Con zoom y puntero, sin animaciones' })
          : boton(deckcraft ? 'Pasar con animaciones' : 'Pasar con PowerPoint', 'monitor', guard(() => action('slides.live', { id: d.id, on: true })), { title: deckcraft ? 'DeckCraft, con sus transiciones y animaciones' : 'Con sus videos y animaciones' })),
        lista && editarDeck && d.source !== 'pdf' && !d.atChurch && boton('Convertir de nuevo', 'arrow-clockwise', guard(() => action('slides.reconvert', { id: d.id })), { title: 'Tras instalar las letras que le faltaban' }),
        admin() && d.missingFonts && lista && !trabajo && boton(fallo ? 'Revisar de nuevo' : 'Instalar las que faltan', fallo ? 'arrow-clockwise' : 'download-simple', guard(() => action('slides.installFonts', { id: d.id }))),
        admin() && d.missingFonts && lista && !trabajo && boton('Subir una letra', 'upload-simple', () => letra.click(), { title: '.ttf, .otf o .ttc' }),
        letra),
      s && barra(s),
      !s && !lista && barra(d.status === 'church' ? { texto: 'Se convierte en el equipo de la iglesia al llegar.' } : { texto: d.error || 'No se pudo convertir.', mal: true }),
      avisos.length > 0 && h('div', { class: 'mnote', role: 'status' }, ic(avisos.some((a) => a.mal) ? 'warning' : 'text-aa', 'sm'), h('div', {}, ...avisos.map((a) => h('p', {}, a.t)))),
      lista && !d.cover && h('div', { class: 'lthumbs row-strip', dataset: { roving: 'x', sk: `deck-${d.id}` }, role: 'group', 'aria-label': `Diapositivas de ${e.nombre}` },
        ...Array.from({ length: d.pages }, (_, i) => h('button', { type: 'button', class: 'lthumb', dataset: { i: String(i) }, title: `Proyectar desde la diapositiva ${i + 1}`, onclick: () => proyectar(i) },
          h('img', { src: thumbUrl(d, i + 1), alt: '', loading: 'lazy', onerror: (ev) => { ev.target.onerror = null; ev.target.src = pageUrl(d, i + 1); } }), h('span', { class: 'cap' }, String(i + 1))))));
  }

  return {
    franja(e) {
      if (!e) return null;
      if (e.tipo === 'slides') return presentacion(e, estado(e));
      if (e.tipo === 'image') return imagen(e);
      if (!usable(e)) return pendiente(e, estado(e));
      return e.tipo === 'audio' ? null : video(e);
    },
    // Al proyectar un video, la vista previa se calla.
    pausar: () => guardado?.v.pause(),
  };
}
