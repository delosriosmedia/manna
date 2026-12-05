// Comunicación con el servidor: peticiones, acciones y estado en tiempo real.

const OFFLINE_MESSAGE = 'Sin conexión con el equipo principal. Inténtalo de nuevo en unos segundos.';
// Sin respuesta a tiempo, lo pedido pudo hacerse igual (la wifi va lenta): no se invita a repetirlo a ciegas (E5-03).
const SLOW_MESSAGE = 'No hubo respuesta a tiempo. Puede que se haya hecho: mira la pantalla antes de volver a tocar.';

// timeout en ms (0 = sin límite). Sin él, un botón pulsado sin red se quedaría esperando sin avisar.
export async function api(path, { timeout = 10_000, ...options } = {}) {
  let res;
  try {
    const signal = timeout && AbortSignal.timeout ? AbortSignal.timeout(timeout) : undefined;
    res = await fetch(path, { ...options, signal });
  } catch (e) {
    const err = new Error(e?.name === 'TimeoutError' ? SLOW_MESSAGE : OFFLINE_MESSAGE);
    err.status = 0;
    throw err;
  }
  const body = await res.json().catch(() => ({}));
  if (!res.ok) {
    const err = new Error(body.error || 'No se pudo completar la operación.');
    err.status = res.status;
    throw err;
  }
  return body;
}

const postJson = (path, data, options = {}) => api(path, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(data),
  ...options,
});

// Sube un archivo mostrando el avance. body: un File o Blob; onProgress(0..1).
// Va por XMLHttpRequest porque fetch no informa de cuánto lleva enviado.
export function upload(path, body, { headers = {}, onProgress } = {}) {
  return new Promise((resolve, reject) => {
    const fail = (message, status) => reject(Object.assign(new Error(message), { status }));
    const xhr = new XMLHttpRequest();
    xhr.open('POST', path);
    for (const [name, value] of Object.entries(headers)) xhr.setRequestHeader(name, value);
    if (onProgress) xhr.upload.onprogress = (e) => { if (e.lengthComputable) onProgress(e.loaded / e.total); };
    xhr.onerror = () => fail(OFFLINE_MESSAGE, 0);
    xhr.onabort = () => fail('La subida se canceló.', 0);
    xhr.onload = () => {
      let data = {};
      try { data = JSON.parse(xhr.responseText); } catch { /* respuesta sin cuerpo */ }
      if (xhr.status >= 200 && xhr.status < 300) resolve(data);
      else fail(data.error || 'No se pudo subir el archivo.', xhr.status);
    };
    xhr.send(body);
  });
}

// Quien quiera enterarse de las órdenes que salen (cuánto tardan: «En vivo» lo dice en el botón pulsado).
let actionWatcher = null;
export const watchActions = (fn) => { actionWatcher = fn; };

// Ejecuta una acción de un módulo, p. ej. action('projection.show', { versionId, ref }).
// options.timeout: lo que puede tardar en contestar (como en api()); 0, sin límite (una ventana en el equipo principal).
// Una orden espera hasta 25 s: con la wifi lenta, a los 10 s el aviso llegaba
// cuando lo pedido ya se había hecho, y al repetirlo el canto quedaba dos veces en el orden (N1-5-1).
export async function action(type, payload = {}, options = {}) {
  const sent = postJson('/api/action', { type, payload }, { timeout: 25_000, ...options });
  actionWatcher?.(sent);
  return (await sent).result;
}

export const session = {
  // Solo al abrir una página: si la wifi parpadea, se insiste unas veces y, si no hay manera, se dice y se vuelve a
  // intentar sola; antes quedaba en blanco sin avisar (N1-5-2 de la auditoría integral). Una orden no se repite sola.
  get: async () => {
    for (let tries = 1; ; tries += 1) {
      try {
        return await api('/api/session');
      } catch (err) {
        if (err.status !== 0) throw err;
        if (tries >= 4) {
          document.body.textContent = `${err.message} Se vuelve a intentar en unos segundos.`;
          setTimeout(() => location.reload(), 5000);
          throw err;
        }
        await new Promise((resolve) => { setTimeout(resolve, 1500); });
      }
    }
  },
  open: (role, pin, user, password) => postJson('/api/session', { role, pin, user, password }),
  // El primer administrador en la nube, con la clave de alta (decisión 62): deja la sesión de /administrar abierta.
  alta: (data) => postJson('/api/session/alta', data),
};

// Estado compartido: una copia local de lo que tiene el servidor, por módulo.
export const state = {};
// Anterior o Siguiente, con lo que se ve al pulsar: dos toques casi juntos, o dos operadores a la vez, no pasan dos pasos.
export const stepAir = (delta) => action('projection.step', { delta, uid: state.projection?.over?.uid ?? state.projection?.item?.uid });
const listeners = new Map(); // ns -> Set<fn>
const statusListeners = new Set();
let online = false;

// subscribe('projection', fn): llama a fn(estado) ahora (si ya hay datos) y en cada cambio.
// Devuelve la función que cancela la suscripción.
export function subscribe(ns, fn) {
  if (!listeners.has(ns)) listeners.set(ns, new Set());
  listeners.get(ns).add(fn);
  if (state[ns]) fn(state[ns]);
  return () => listeners.get(ns).delete(fn);
}

// Hora del servidor, en milisegundos. Cada dispositivo tiene su reloj un poco distinto; con esto
// todos calculan lo mismo (por ejemplo, en qué segundo va un video). Ver core/playback.js.
// El servidor manda su hora en cada latido; la diferencia real es la mayor de las medidas
// recientes, porque el retraso de la red solo puede hacerla parecer menor.
let offsets = [];
export const serverNow = () => Date.now() + (offsets.length ? Math.max(...offsets) : 0);
function syncClock(serverTime) {
  if (!Number.isFinite(serverTime)) return;
  offsets = [...offsets.slice(-5), serverTime - Date.now()];
}

export function onConnection(fn) {
  statusListeners.add(fn);
  fn(online);
}

// Un error al pintar algo no deja sin pintar lo demás: se lanza aparte, y sigue constando como error de la página.
function emit(ns) {
  listeners.get(ns)?.forEach((fn) => {
    try { fn(state[ns]); } catch (err) { setTimeout(() => { throw err; }); }
  });
}

function setOnline(value) {
  if (online === value) return;
  online = value;
  statusListeners.forEach((fn) => fn(online));
}

// Qué hacer cuando el servidor vuelve con otro código (Manna se actualizó y se reinició): la
// página que hay abierta es la de antes y debe cargarse de nuevo. Las páginas de control lo
// cambian para no pedir la confirmación de "salir del sitio".
let whenUpdated = () => location.reload();
export const onServerUpdate = (fn) => { whenUpdated = fn; };
let knownBuild; // huella del servidor al que se conectó esta página (undefined = aún no se sabe)

// Quién es esta conexión para el servidor. Sirve para saber si esta pantalla es la que suena
// (state.conexiones.sonido): ver server/core/realtime.js.
let clientId = null;
let clientLocal = false;
let clientRole = null;
export const connectionId = () => clientId;
// ¿Es esta página del propio equipo principal? ¿Con qué función se conectó?
export const connectionIsLocal = () => clientLocal;
export const connectionRole = () => clientRole;
// Esta pantalla avisa de si el navegador la deja sonar. Si no puede, el servidor elige a otra.
let soundAble = null; // lo último que dijo esta página: si el navegador la deja sonar
export function reportSound(able) {
  soundAble = able;
  if (!clientId) return;
  fetch('/api/events/sound', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ id: clientId, able }) }).catch(() => {});
}

// Avisos para esta conexión sola (evento 'signal'): hoy, los de compartir una pestaña (modules/web/share.js).
const signals = new Set();
export const onSignal = (fn) => signals.add(fn);

// El servidor envía un latido cada 5 s. Si pasan 11 s sin recibir nada (dos latidos perdidos y 1 s de margen), la
// conexión está "muerta aunque abierta" (wifi caída, router reiniciado, equipo dormido) y se rehace. Así se avisa antes
// de 12 s desde el corte aunque el último latido llegara justo antes (sección 8 de docs/plan-escritorio-rust.md).
const STALE_MS = 11_000;
let reopen = () => {};
let stop = () => {};

// Fuerza un intento de reconexión ahora (botón "Reintentar").
export const reconnect = () => reopen();

// Corta la conexión y deja de reintentar (al apagar Manna desde esta página).
export const disconnect = () => stop();
// Cuánto hace que no se oye al servidor (late cada 5 s). Lo dice «En vivo».
let heardAt = Date.now();
export const silenceMs = () => Date.now() - heardAt;

// Abre el canal en tiempo real y lo mantiene vivo: reconecta tras cualquier corte
// y, al volver, recibe el estado completo, así que nunca queda desfasado.
export function connect(role) {
  clientRole = role;
  let source = null;
  let lastSeen = Date.now();
  let retry = null;
  const seen = () => { lastSeen = Date.now(); heardAt = lastSeen; };

  function open() {
    clearTimeout(retry);
    source?.close();
    seen();
    source = new EventSource(`/api/events?rol=${encodeURIComponent(role)}`);
    source.addEventListener('hello', (e) => {
      seen();
      try { ({ id: clientId, local: clientLocal = false } = JSON.parse(e.data)); } catch { clientId = null; }
      // Tras un reinicio la conexión es otra, y el servidor no sabe que esta página no puede sonar: se le repite, si nadie
      // la ha tocado desde entonces. Si no, el aviso «no suena en ningún sitio» desaparecía y el himno corría mudo (N2-4-1).
      if (soundAble === false && !navigator.userActivation?.hasBeenActive) reportSound(false);
    });
    source.addEventListener('state', (e) => {
      seen();
      Object.assign(state, JSON.parse(e.data));
      const build = state.system?.build ?? null;
      if (knownBuild === undefined) knownBuild = build;
      else if (build !== knownBuild) {
        whenUpdated();
        return;
      }
      setOnline(true);
      Object.keys(state).forEach(emit);
    });
    source.addEventListener('patch', (e) => {
      seen();
      const { ns, state: next } = JSON.parse(e.data);
      state[ns] = next;
      emit(ns);
    });
    source.addEventListener('signal', (e) => {
      seen();
      let msg;
      try { msg = JSON.parse(e.data); } catch { return; }
      signals.forEach((fn) => fn(msg));
    });
    // La sesión de esta página ya no existe: se vuelve a cargar, como al actualizar Manna (sin preguntar «¿salir del
    // sitio?»). En el equipo principal entra sola de nuevo; en otro dispositivo, pide el nombre y el PIN.
    source.addEventListener('expired', () => whenUpdated());
    source.addEventListener('ping', (e) => {
      seen();
      try { syncClock(JSON.parse(e.data).t); } catch { /* latido sin hora */ }
    });
    source.onerror = () => {
      setOnline(false);
      // El navegador reintenta solo, salvo cuando da la conexión por cerrada.
      if (source.readyState === EventSource.CLOSED) retry = setTimeout(open, 2000);
    };
  }
  reopen = open;

  const isStale = () => Date.now() - lastSeen > STALE_MS;
  const watchdog = setInterval(() => {
    if (!isStale()) return;
    setOnline(false);
    open();
  }, 500); // con 5 s, se notaba hasta 5 s tarde

  let stopped = false;
  stop = () => {
    stopped = true;
    clearInterval(watchdog);
    clearTimeout(retry);
    source?.close();
  };

  // Al volver del segundo plano (celular), no esperar al siguiente reintento.
  // Al volver a la página, se reconecta si lleva 12 s sin noticias, lo que tarda «En vivo» en darse por desconectado:
  // entre 12 y 25 s, «Siguiente» quedaba apagado hasta el siguiente latido (E5-10 de la auditoría integral).
  const wake = () => { if (!stopped && (!online || Date.now() - lastSeen > 12_000)) open(); };
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible') wake(); });
  // Al cambiar de red (otro wifi, o de wifi a datos) la conexión vieja queda muerta aunque nada lo diga, y el vigilante
  // tardaría hasta 30 s: se rehace ya. Del tipo de red solo cuenta que cambie (wifi, datos, ninguna), no la velocidad.
  // La red recién vuelta a veces aún no deja pasar nada (en la tablet, el navegador reintentaba 5 s después): si en
  // 2 s no llegó nada por la conexión nueva, otro intento.
  let again = null;
  const renew = () => {
    if (stopped) return;
    open();
    const opened = lastSeen;
    clearTimeout(again);
    again = setTimeout(() => { if (!stopped && lastSeen === opened) open(); }, 2000);
  };
  window.addEventListener('online', renew);
  const net = navigator.connection;
  let netType = net?.type;
  net?.addEventListener('change', () => { if (net.type !== netType) { netType = net.type; renew(); } });
  window.addEventListener('pageshow', (e) => { if (e.persisted && !stopped) open(); });
  // Al salir de la página se suelta la conexión. Si no, el navegador puede dejar la página
  // "congelada" con la conexión abierta, y tras unas cuantas navegaciones agota las seis que
  // permite por servidor: la app dejaría de cargar.
  window.addEventListener('pagehide', () => { clearTimeout(retry); clearTimeout(again); source?.close(); });

  open();
}
