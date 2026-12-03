// La tira de arriba de la app de prueba E1 (decisión 86). Se inyecta en una página de Manna web
// (/privacidad.html?tira) para hablarle a su API desde su mismo origen, como hará la interfaz de Manna rust.
// A la app le habla navegando a orden.invalid, que la app cancela y cumple (sin órdenes nativas).
// Con el control: una fila (Control | Navegador). Con el navegador: las pestañas y, debajo, la dirección y los
// mandos de Manna (Anterior, Siguiente, lo que está al aire, Negro, Solo fondo y Compartir esta pestaña).
if (location.search === '?tira') document.addEventListener('DOMContentLoaded', () => {
  document.head.innerHTML = `<meta charset="utf-8"><title>Tira</title><style>
    body { margin: 0; font: 13px system-ui, sans-serif; background: #1d1d1f; color: #ddd; overflow: hidden; }
    .fila { height: 38px; display: flex; gap: 6px; align-items: center; padding: 0 8px; box-sizing: border-box; }
    button, input { font: inherit; background: #2c2c2e; color: #eee; border: 1px solid #444; border-radius: 6px; padding: 4px 8px; white-space: nowrap; }
    button.si { background: #0a84ff; border-color: #0a84ff; color: #fff; }
    button.aire { background: #c62828; border-color: #c62828; color: #fff; }
    .grupo { display: flex; gap: 4px; align-items: center; }
    #pestanas { flex: 1; display: flex; gap: 4px; overflow: hidden; min-width: 0; }
    .pestana { display: flex; align-items: center; max-width: 200px; min-width: 60px; flex: 1 1 0; background: #2c2c2e; border: 1px solid #444; border-radius: 6px; }
    .pestana.activa { background: #3a3a3c; border-color: #888; }
    .pestana > span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; padding: 4px 6px; cursor: default; }
    .pestana > button { border: 0; background: none; padding: 2px 6px; }
    form { flex: 1; display: flex; min-width: 120px; } input { flex: 1; min-width: 0; }
    #aire { max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #bbb; }
    #aviso { max-width: 240px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #8fd18f; }
    body:not(.navegador) .solo-navegador { display: none; }
  </style>`;
  document.body.innerHTML = `
    <div class="fila">
      <div class="grupo"><button id="b-control">Control</button><button id="b-navegador" title="Cmd+Mayús+M">Navegador</button></div>
      <div id="pestanas" class="solo-navegador"></div>
      <button id="nueva" class="solo-navegador" title="Pestaña nueva">+</button>
      <span id="aviso"></span>
    </div>
    <div class="fila solo-navegador">
      <div class="grupo"><button id="atras" title="Atrás">←</button><button id="adelante" title="Adelante">→</button><button id="recargar" title="Recargar">⟳</button></div>
      <form id="ir"><input name="u" id="direccion" placeholder="Dirección" autocomplete="off"></form>
      <button id="fijar" title="Fijar en la página de inicio">☆</button>
      <div class="grupo"><button id="anterior" title="Anterior">◀</button><button id="siguiente">Siguiente ▶</button>
        <span id="aire">—</span><button id="negro">Negro</button><button id="fondo">Solo fondo</button>
        <button id="compartir">Compartir esta pestaña</button></div>
    </div>`;

  const $ = (id) => document.getElementById(id);
  // Un mensaje a la vez: dos navegaciones seguidas se pisan.
  let cola = Promise.resolve();
  const app = (que, datos = {}) => {
    cola = cola.then(() => new Promise((listo) => {
      location.href = `https://orden.invalid/${que}?${new URLSearchParams(datos)}`;
      setTimeout(listo, 60);
    }));
  };
  const accion = async (type, payload = {}) => {
    const r = await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ type, payload }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(j.error || `error ${r.status}`);
    return j.result;
  };
  const avisar = (texto) => { $('aviso').textContent = texto; };
  const probar = (fn) => async () => { try { await fn(); } catch (e) { avisar(e.message); } };

  // Lo que dice la app: el modo, las pestañas y la dirección de la de delante.
  window.aviso = avisar;
  window.app_estado = ({ modo, pestanas, url, favorita }) => {
    document.body.classList.toggle('navegador', modo === 'navegador');
    $('b-control').classList.toggle('si', modo !== 'navegador');
    $('b-navegador').classList.toggle('si', modo === 'navegador');
    $('pestanas').replaceChildren(...pestanas.map((t) => {
      const el = document.createElement('div');
      el.className = `pestana${t.activa ? ' activa' : ''}`;
      el.innerHTML = '<span></span><button title="Cerrar">×</button>';
      el.firstChild.textContent = t.titulo || t.url.replace(/^https?:\/\//, '') || 'Inicio';
      el.firstChild.title = t.url;
      el.firstChild.onclick = () => app('pestana', { i: t.i });
      el.lastChild.onclick = () => app('cerrar', { i: t.i });
      return el;
    }));
    if (document.activeElement !== $('direccion')) $('direccion').value = url;
    $('fijar').textContent = favorita ? '★' : '☆';
  };

  // El estado de Manna, por su flujo de eventos (como cualquier pantalla).
  let estado = {};
  let conexion = null;
  let mio = null; // el id de lo que comparte esta tira
  let visto = false; // ya salió al aire (antes de eso, el estado puede venir atrasado)
  let captura = 'off';
  function pintar() {
    const { item, mode } = estado.projection || {};
    $('aire').textContent = item ? (item.reference || item.title || item.name || item.kind) : '—';
    $('negro').classList.toggle('si', mode === 'black');
    $('fondo').classList.toggle('si', mode === 'clear');
    const alAire = Boolean(mio) && item?.kind === 'share' && estado.web?.share?.id === mio;
    if (alAire) visto = true;
    // Otra cosa al aire (Siguiente, otro dispositivo): se deja de compartir.
    if (mio && visto && !alAire) { mio = null; visto = false; accion('web.shareStop').catch(() => {}); }
    $('compartir').textContent = alAire ? 'Dejar de compartir' : 'Compartir esta pestaña';
    $('compartir').classList.toggle('aire', alAire);
    const quiere = !alAire ? 'off' : mode === 'live' ? 'on' : 'oculto';
    if (quiere !== captura) { captura = quiere; app('compartir', { e: quiere }); }
  }

  fetch('/api/session', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ role: 'control' }) })
    .catch(() => {})
    .finally(() => {
      const fuente = new EventSource('/api/events?rol=mandos');
      fuente.addEventListener('hello', (e) => { conexion = JSON.parse(e.data).id; });
      fuente.addEventListener('state', (e) => { estado = JSON.parse(e.data); pintar(); });
      fuente.addEventListener('patch', (e) => { const { ns, state } = JSON.parse(e.data); estado[ns] = state; pintar(); });
    });

  $('b-control').onclick = () => app('modo', { m: 'control' });
  $('b-navegador').onclick = () => app('modo', { m: 'navegador' });
  $('nueva').onclick = () => app('nueva');
  $('atras').onclick = () => app('atras');
  $('adelante').onclick = () => app('adelante');
  $('recargar').onclick = () => app('recargar');
  $('fijar').onclick = () => app('fijar');
  $('ir').onsubmit = (e) => { e.preventDefault(); app('abrir', { u: $('direccion').value.trim() }); $('direccion').blur(); };
  $('anterior').onclick = probar(() => accion('projection.step', { delta: -1, uid: estado.projection?.item?.uid }));
  $('siguiente').onclick = probar(() => accion('projection.step', { delta: 1, uid: estado.projection?.item?.uid }));
  $('negro').onclick = probar(() => accion('projection.mode', { mode: estado.projection?.mode === 'black' ? 'live' : 'black' }));
  $('fondo').onclick = probar(() => accion('projection.mode', { mode: estado.projection?.mode === 'clear' ? 'live' : 'clear' }));
  $('compartir').onclick = probar(async () => {
    if (mio) return accion('web.shareStop');
    if (!conexion) throw new Error('Todavía no hay conexión con Manna.');
    mio = (await accion('web.share', { conn: conexion })).id;
    visto = false;
    pintar();
  });
  document.addEventListener('keydown', (e) => {
    if (e.shiftKey && (e.metaKey || e.ctrlKey) && e.code === 'KeyM') { e.preventDefault(); app('modo', { m: 'alternar' }); }
  });
  app('listo');
});
