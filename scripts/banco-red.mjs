// Banco de red, tanda corta (fases E2 y E4 de docs/plan-escritorio-rust.md, sección 8, «Cómo se prueba, cortando la
// red a propósito»). Corre contra Manna web (v1.73.2) o contra Manna rust (si existe MANNA_CONTRATO) y evalúa las metas
// de la sección 8; con --juez falla (código 1) si alguna meta exigida no cumple o no se pudo correr.
//
// Cada caso levanta su Manna (test/contrato/arnes.mjs) con datos temporales, le pone delante un intermediario TCP
// (scripts/lib/intermediario.mjs) y abre /control, a través de él, en un Chrome sin ventana. Las pantallas hablan con el
// intermediario; el servidor se lee directamente, sin pasar por él, para saber cómo queda de verdad. Por caso se mide:
//   sin conexión  desde el corte hasta que la página pone la clase `offline` en <body> (lo que hace «En vivo»)
//   barra         hasta que se ve la barra «Sin conexión con el equipo principal» (1,5 s después, a propósito)
//   vuelve        desde que la red vuelve hasta que la página quita `offline`
//   igual         si order, projection y live de la página son los del servidor
//
// Uso: node scripts/banco-red.mjs [filtros] [--juez]
//   filtros: separados por comas, solo los casos cuyo id los lleve (dormido, reabierto, orden, congelada, direccion,
//   sinnombre, mala). Con MANNA_CONTRATO=<ejecutable> corre contra Manna rust. Guarda el resultado en data/banco-red/.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { startChrome, deadline, sleep } from './lib/chrome.mjs';
import { intermediario } from './lib/intermediario.mjs';
import { arrancar, ETIQUETA, BAJO_PRUEBA } from '../test/contrato/arnes.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MANNA = BAJO_PRUEBA === 'rust' ? `rust (${path.basename(process.env.MANNA_CONTRATO)})` : `web ${ETIQUETA}`;
const args = process.argv.slice(2);
const banderas = new Set(args.filter((a) => a.startsWith('--')));
const juez = banderas.has('--juez');
const filtro = (args.find((a) => !a.startsWith('--')) || '').split(',');
const inicio = Date.now();
let donde = 'arrancando';
deadline(Number(process.env.BANCO_MAX_MIN) || 8, 'banco-red', () => donde);
let caso_actual = '';
const paso = (t) => { donde = `${caso_actual}: ${t}`; };

const SALMO = { kind: 'verses', data: { versionId: 'version-de-prueba', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } } };
const JUAN = { kind: 'verses', data: { versionId: 'version-de-prueba', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } } };
const SALMO_LARGO = { kind: 'verses', data: { versionId: 'reina-valera-1909', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 6 } } };
const ESPACIOS = ['order', 'projection', 'live'];
const seg = (ms) => (ms == null ? null : Math.round(ms / 100) / 10);
const fallos = (...motivos) => motivos.filter(Boolean).join('; ') || null;
const fallaIgual = (eq) => (!eq?.igual && `difieren ${(eq?.difieren || []).join(', ') || 'estado'}`);

// Metas de la tabla de la sección 8 (docs/plan-escritorio-rust.md). `exigida` se enciende conforme se cierra cada parte
// de E4; con --juez, solo las exigidas hacen fallar. `orden-dormida` no entra en la tabla: se mide sin meta.
const METAS = [
  {
    id: 'dormido',
    parte: 1,
    exigida: true,
    meta: 'sin conexión ≤ 12 s, vuelve ≤ 3 s e igual',
    falla: ({ medidas: md = {}, igual: eq }) => fallos(
      md.sinConexionMs == null ? 'no marcó sin conexión' : md.sinConexionMs > 12_000 && `sin conexión en ${seg(md.sinConexionMs)} s (> 12 s)`,
      md.vuelveMs == null ? 'no volvió' : md.vuelveMs > 3000 && `volvió en ${seg(md.vuelveMs)} s (> 3 s)`,
      fallaIgual(eq),
    ),
  },
  {
    id: 'reabierto',
    parte: 0,
    exigida: true,
    meta: 'vuelve sola y queda igual al servidor',
    falla: ({ medidas: md = {}, igual: eq }) => fallos(
      !md.volvio && 'la pantalla no volvió',
      fallaIgual(eq),
    ),
  },
  {
    id: 'orden-respuesta',
    parte: 3,
    exigida: true,
    meta: 'queda una vez y dice si se hizo',
    falla: ({ medidas: md = {} }) => (md.vecesEnElServidor === 1 ? null : `quedó ${md.vecesEnElServidor ?? 'sin medir'} vez/veces en el servidor`),
  },
  {
    id: 'congelada',
    parte: 2,
    exigida: true,
    meta: 'marca «sin confirmar» y vuelve ≤ 2 s',
    falla: ({ medidas: md = {} }) => fallos(
      md.sinConexionMs == null && 'no marcó «sin confirmar»',
      md.sinConexionMs != null && (md.vuelveMs == null ? 'no volvió' : md.vuelveMs > 2000 && `volvió en ${seg(md.vuelveMs)} s (> 2 s)`),
    ),
  },
  {
    id: 'direccion',
    parte: 8,
    exigida: true,
    meta: 'se pasa sola a otra dirección del mismo Manna ≤ 15 s',
    falla: ({ medidas: md = {} }) => fallos(
      md.volvio !== true && 'no se pasó a otra dirección de este Manna',
      md.volvio === true && md.encontradaMs > 15_000 && `se pasó a los ${seg(md.encontradaMs)} s (> 15 s)`,
    ),
  },
  {
    id: 'sinnombre',
    parte: 0,
    exigida: true,
    meta: 'entra por dirección numérica y maneja el culto',
    falla: ({ medidas: md = {}, igual: eq }) => fallos(
      md.cargaMs == null && 'no cargó por la dirección numérica',
      fallaIgual(eq),
    ),
  },
  {
    id: 'mala',
    parte: 0,
    exigida: true,
    meta: 'nada se desordena y «Siguiente» llega',
    falla: ({ medidas: md = {}, igual: eq }) => fallos(
      !md.siguienteLlego && '«Siguiente» no llegó',
      !md.ordenado && 'el orden de los 16 elementos se desordenó',
      fallaIgual(eq),
    ),
  },
];

// Lo que cada página guarda de sí misma: cuándo oyó al servidor y cuándo cambió su estado de conexión. Se instala antes de
// que corra nada de la página, y mira lo mismo que ve una persona: la clase `offline` y la barra de aviso.
const REGISTRO = `(() => {
  const bn = window.__bn = { t0: Date.now(), ev: [], est: [] };
  const Original = window.EventSource;
  window.EventSource = class extends Original {
    constructor(...args) {
      super(...args);
      for (const n of ['hello', 'state', 'patch', 'ping', 'error']) this.addEventListener(n, () => bn.ev.push([Date.now(), n]));
    }
  };
  const mirar = () => {
    if (!document.body) return;
    const off = document.body.classList.contains('offline');
    const barra = document.querySelector('.offline-bar');
    const visible = Boolean(barra) && !barra.hidden;
    const ultimo = bn.est[bn.est.length - 1];
    if (!ultimo || ultimo[1] !== off || ultimo[2] !== visible) bn.est.push([Date.now(), off, visible]);
  };
  new MutationObserver(mirar).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'hidden'] });
})();`;

// ---------- el servidor, leído directamente ----------
const espejar = (m, cookie) => {
  const ev = m.eventos(cookie);
  return {
    cerrar: ev.cerrar,
    estado() {
      const s = {};
      for (const e of ev.recibidos) {
        if (e.event === 'state') Object.assign(s, e.data);
        else if (e.event === 'patch') s[e.data.ns] = e.data.state;
      }
      return s;
    },
    async listo() { await ev.esperar((e) => e.event === 'state', 10_000); },
  };
};
const matar = (m) => new Promise((ok) => {
  if (m.proceso.exitCode !== null || m.proceso.signalCode) { ok(); return; }
  m.proceso.once('exit', () => ok());
  m.proceso.kill('SIGKILL'); // como un corte de luz: sin avisar ni guardar nada al cerrar
});

let chrome;
async function abrirChrome(args = []) {
  const c = await startChrome({ args });
  c.acceptDialogs = true;
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: REGISTRO });
  return c;
}

// ---------- un escenario: Manna + intermediario + la página ----------
// La página solo llega al servidor por el intermediario: si no, con el intermediario congelado (un wifi dormido) la página,
// que desde E4 (parte 8) busca otra dirección del mismo Manna, lo encontraría directo (por su dirección de red o por su
// nombre .local, que en Windows Chrome resuelve) y se saldría del caso. Salvo en «Cambio de dirección», que mide justo eso.
async function preparar({ host, servidorEnRed = false } = {}) {
  const m = await arrancar(servidorEnRed ? {} : { host: '127.0.0.1' });
  await chrome.send('Network.enable');
  await chrome.send('Network.setBlockedURLs', { urls: servidorEnRed ? [] : [`*:${m.port}/*`] });
  const prox = await intermediario({ destino: { host: '127.0.0.1', puerto: m.port }, host });
  const cookie = await m.entrar();
  const esc = { m, prox, cookie, espejo: espejar(m, cookie), pagina: chrome };
  await esc.espejo.listo();

  // Abre /control por el intermediario y espera a que la página esté conectada. Devuelve lo que tardó, en ms.
  esc.ir = async (url = prox.url, c = esc.pagina, maxMs = 25_000) => {
    paso(`abriendo ${url}/control`);
    const t = Date.now();
    await c.send('Page.navigate', { url: `${url}/control` });
    for (;;) {
      await sleep(100);
      if (Date.now() - t > maxMs) throw new Error(`la página no se conectó en ${maxMs / 1000} s (${url})`);
      const ok = await c.evaluate(`Boolean(window.__bn && window.__bn.t0 >= ${t} && window.__bn.ev.some((e) => e[1] === 'state') && document.body && !document.body.classList.contains('offline'))`);
      if (ok) break;
    }
    const ms = Date.now() - t;
    await sleep(400);
    return ms;
  };
  esc.bn = async (c = esc.pagina) => JSON.parse(await c.evaluate('JSON.stringify(window.__bn)'));
  esc.accionServidor = (tipo, payload) => m.accion(esc.cookie, tipo, payload);
  esc.ordenes = () => (esc.espejo.estado().order?.items || []).length;
  esc.cerrar = async () => {
    paso('cerrando el caso');
    esc.espejo.cerrar();
    await esc.prox.cerrar().catch(() => {});
    await esc.m.parar().catch(() => {});
  };
  return esc;
}

// Espera, con límite, a que la página vuelva a estar conectada y oiga algo del servidor después de t1.
async function esperarVuelta(esc, t1, max = 40_000) {
  paso('esperando a que la página vuelva');
  const hasta = Date.now() + max;
  for (; Date.now() < hasta; await sleep(150)) {
    const bn = await esc.bn();
    const ultimo = bn.est[bn.est.length - 1];
    if ((!ultimo || !ultimo[1]) && bn.ev.some(([t, n]) => t >= t1 && n !== 'error')) return true;
  }
  return false;
}

// Los tiempos de un caso a partir de lo que anotó la página. t0: el corte; t1: cuando la red vuelve.
function medir(bn, t0, t1) {
  const off = bn.est.find(([t, o]) => t >= t0 && o);
  const barra = bn.est.find(([t, , b]) => t >= t0 && b);
  const vuelta = off && bn.est.find(([t, o]) => t > off[0] && !o);
  const oyo = bn.ev.find(([t, n]) => t >= t1 && n !== 'error');
  return {
    sinConexionMs: off ? off[0] - t0 : null,
    barraMs: barra ? barra[0] - t0 : null,
    vuelveMs: vuelta ? Math.max(0, vuelta[0] - t1) : null,
    primerEventoMs: oyo ? oyo[0] - t1 : null,
    veces: bn.est.filter(([t, o]) => t >= t0 && o).length,
    // Lo que anotó la página, en segundos desde el corte, para entender un número raro.
    linea: { estado: bn.est.filter(([t]) => t >= t0 - 1000).map(([t, o, b]) => [seg(t - t0), o ? 'sin conexión' : 'conectada', b ? 'barra' : '']), eventos: bn.ev.filter(([t, n]) => t >= t0 - 1000 && n !== 'ping').map(([t, n]) => [seg(t - t0), n]) },
  };
}

// ¿Lo que ve la página es lo que tiene el servidor? Si al principio no, da unos segundos y dice cuántos.
async function igual(esc, c = esc.pagina) {
  paso('comparando con el servidor');
  const t = Date.now();
  let dif = [];
  for (;;) {
    const pagina = JSON.parse(await c.evaluate(`import('/core/api.js').then((a) => JSON.stringify(Object.fromEntries(${JSON.stringify(ESPACIOS)}.map((k) => [k, a.state[k]]))))`) || '{}');
    const servidor = esc.espejo.estado();
    dif = ESPACIOS.filter((k) => JSON.stringify(pagina[k]) !== JSON.stringify(servidor[k]));
    if (!dif.length || Date.now() - t > 5000) break;
    await sleep(250);
  }
  return { igual: !dif.length, difieren: dif, trasMs: Date.now() - t };
}

// Una orden desde la página, como la manda un botón (action de web/core/api.js). Devuelve cuánto tardó o el aviso que daría.
const desdePagina = (c, tipo, payload) => c.evaluate(`(async () => {
  const a = await import('/core/api.js');
  const t = performance.now();
  try { await a.action(${JSON.stringify(tipo)}, ${JSON.stringify(payload)}); return { ok: true, ms: Math.round(performance.now() - t) }; }
  catch (e) { return { ok: false, ms: Math.round(performance.now() - t), status: e.status, aviso: e.message }; }
})()`);

// ---------- los casos ----------
const casos = [];
const caso = (id, nombre, fn) => casos.push({ id, nombre, fn });

// Plan: «la pantalla dice sin conexión antes de 12 s, vuelve antes de 3 s y queda igual al servidor».
caso('dormido', 'Wifi dormido (30 s sin pasar datos, sin cerrar)', async () => {
  const esc = await preparar();
  try {
    await esc.ir();
    const t0 = Date.now();
    esc.prox.congelar();
    await sleep(5000);
    await esc.accionServidor('order.add', SALMO); // algo cambia mientras la pantalla no puede oír
    await sleep(25_000 - (Date.now() - t0) + 5000);
    const t1 = Date.now();
    esc.prox.descongelar();
    const volvio = await esperarVuelta(esc, t1);
    const med = medir(await esc.bn(), t0, t1);
    const eq = await igual(esc);
    return { medidas: { ...med, congeladoMs: t1 - t0, volvio }, igual: eq, nota: `lo cambiado en el servidor durante el corte: ${eq.igual ? 'lo ve' : 'no lo ve'}` };
  } finally { await esc.cerrar(); }
});

caso('reabierto', 'Servidor reabierto con algo al aire (se mata y se abre otra vez)', async () => {
  const esc = await preparar();
  try {
    await esc.accionServidor('projection.show', SALMO);
    await esc.accionServidor('order.add', JUAN);
    await esc.ir();
    const antes = esc.espejo.estado();
    const t0 = Date.now();
    await matar(esc.m);
    await sleep(3000);
    esc.espejo.cerrar();
    esc.m = await arrancar({ datos: esc.m.datos, host: '127.0.0.1' });
    await chrome.send('Network.setBlockedURLs', { urls: [`*:${esc.m.port}/*`] }); // reabierto en otro puerto
    esc.prox.apuntar({ host: '127.0.0.1', puerto: esc.m.port });
    const t1 = Date.now();
    esc.cookie = await esc.m.entrar();
    esc.espejo = espejar(esc.m, esc.cookie);
    await esc.espejo.listo();
    const volvio = await esperarVuelta(esc, t1);
    const med = medir(await esc.bn(), t0, t1);
    const eq = await igual(esc);
    const despues = esc.espejo.estado();
    const aire = (s) => s.projection?.item?.reference;
    const alAire = aire(antes) && aire(antes) === aire(despues);
    return {
      medidas: { ...med, reabrirMs: t1 - t0, volvio },
      igual: eq,
      nota: `servidor de vuelta en ${seg(t1 - t0)} s; lo que estaba al aire ${alAire ? 'sigue' : `no sigue (antes «${aire(antes)}», después «${aire(despues) ?? 'nada'}»)`}; el orden tiene ${esc.ordenes()} elemento(s) (antes ${(antes.order?.items || []).length})`,
    };
  } finally { await esc.cerrar(); }
});

// Una orden desde la página sin esperarla: lo que pase con ella se lee de window.__orden.
const mandarOrden = (esc) => esc.pagina.evaluate(`import('/core/api.js').then((a) => { window.__orden = { t: Date.now() }; a.action('order.add', ${JSON.stringify(SALMO)}).then(() => { window.__orden.ok = Date.now(); }, (e) => { window.__orden.fin = Date.now(); window.__orden.aviso = e.message; window.__orden.status = e.status; }); })`);
const leerOrden = async (esc) => JSON.parse(await esc.pagina.evaluate('JSON.stringify(window.__orden)'));

// A: la orden llega al servidor y el corte se lleva la respuesta (un enrutador que se reinicia justo ahora).
caso('orden-respuesta', 'Orden en pleno corte: llega al servidor y se pierde la respuesta', async () => {
  const esc = await preparar();
  try {
    await esc.ir();
    const antes = esc.ordenes();
    esc.prox.congelar(['vuelta']);
    await mandarOrden(esc);
    for (let i = 0; i < 60 && esc.ordenes() === antes; i += 1) await sleep(50); // que el servidor ya la tenga
    const t0 = Date.now();
    esc.prox.cortar();
    esc.prox.descongelar(); // la red vuelve al instante: lo que cuenta es lo que hace la página con la orden
    const volvio = await esperarVuelta(esc, t0);
    await sleep(500);
    const orden = await leerOrden(esc);
    const med = medir(await esc.bn(), t0, t0);
    const llego = esc.ordenes() - antes;
    const eq = await igual(esc);
    const repetida = await desdePagina(esc.pagina, 'order.add', SALMO);
    await sleep(300);
    return {
      medidas: { ...med, volvio, vecesEnElServidor: llego, vecesTrasRepetir: esc.ordenes() - antes },
      igual: eq,
      nota: `la orden quedó ${llego} vez/veces en el servidor${llego > 1 ? ' (Chrome la reenvió solo por la conexión cortada)' : ''}; la pantalla ${orden.ok ? 'no mostró ningún aviso: la orden dio ok' : `dijo «${orden.aviso}»`}; repetida a mano (${repetida.ok ? 'ok' : repetida.aviso}) quedan ${esc.ordenes() - antes}`,
      noLoHace: ['no impide que una orden reenviada o repetida se aplique dos veces', ...(orden.ok ? [] : ['el aviso no dice si la orden se hizo'])],
    };
  } finally { await esc.cerrar(); }
});

// B: la red está dormida cuando sale la orden. La página la da por no contestada a los 25 s; al despertar, la orden llega.
caso('orden-dormida', 'Orden con la red dormida (congelada 35 s; despierta después del aviso)', async () => {
  const esc = await preparar();
  try {
    await esc.ir();
    const antes = esc.ordenes();
    const t0 = Date.now();
    esc.prox.congelar();
    await mandarOrden(esc);
    let orden = await leerOrden(esc);
    for (let i = 0; i < 140 && !orden.fin && !orden.ok; i += 1) { await sleep(250); orden = await leerOrden(esc); }
    await sleep(Math.max(0, 35_000 - (Date.now() - t0)));
    const llegoDormido = esc.ordenes() - antes;
    const t1 = Date.now();
    esc.prox.descongelar();
    const volvio = await esperarVuelta(esc, t1);
    await sleep(1500);
    const med = medir(await esc.bn(), t0, t1);
    const llego = esc.ordenes() - antes;
    const eq = await igual(esc);
    return {
      medidas: { ...med, volvio, avisoMs: orden.fin ? orden.fin - orden.t : null, vecesEnElServidor: llego },
      igual: eq,
      nota: `la pantalla avisó a los ${seg(orden.fin ? orden.fin - orden.t : null)} s: «${orden.aviso ?? 'nada'}»; con la red dormida llegaron ${llegoDormido}; al despertar, la orden ${llego ? `se aplicó (${llego})` : 'no llegó'}`,
      noLoHace: ['no dice si la orden se hizo ni la deshace: el aviso solo pide mirar la pantalla'],
    };
  } finally { await esc.cerrar(); }
});

caso('congelada', 'Página congelada (CDP Page.setWebLifecycleState, 30 s)', async () => {
  const esc = await preparar();
  try {
    await esc.ir();
    let r = await esc.pagina.send('Page.setWebLifecycleState', { state: 'frozen' });
    if (r.error) throw new Error(`Chrome no congela la página: ${r.error.message}`);
    await sleep(5000);
    await esc.accionServidor('order.add', JUAN); // cambia mientras la página está congelada
    await sleep(25_000);
    const t1 = Date.now();
    r = await esc.pagina.send('Page.setWebLifecycleState', { state: 'active' });
    if (r.error) throw new Error(`Chrome no despierta la página: ${r.error.message}`);
    const volvio = await esperarVuelta(esc, t1, 20_000);
    const med = medir(await esc.bn(), t1, t1);
    const eq = await igual(esc);
    return { medidas: { ...med, volvio, congeladoMs: 30_000 }, igual: eq, nota: 'tiempos contados desde que se despierta; el congelado empezó 30 s antes' };
  } finally { await esc.cerrar(); }
});

caso('direccion', 'Cambio de dirección (el servidor pasa a otra dirección)', async () => {
  const ip = Object.values(os.networkInterfaces()).flat().find((i) => i && i.family === 'IPv4' && !i.internal)?.address;
  const esc = await preparar({ servidorEnRed: true });
  try {
    await esc.ir();
    const antes = await esc.pagina.evaluate('location.origin');
    const t0 = Date.now();
    const nueva = await esc.prox.escuchar(ip ? { host: ip, puerto: 0 } : { puerto: 0 }); // el viejo deja de contestar
    // Decisión 91: la página se pasa sola a otra dirección del mismo Manna (las que publica en system.addresses), donde
    // pide otra vez el PIN. Se mide cuándo cambia de dirección.
    let encontradaMs = null;
    let destino = null;
    for (let i = 0; i < 120 && encontradaMs == null; i += 1) { // 30 s vigilados
      await sleep(250);
      const o = await esc.pagina.evaluate('location.origin').catch(() => antes);
      if (o && o !== antes) { encontradaMs = Date.now() - t0; destino = o; }
    }
    const suyas = esc.espejo.estado().system?.addresses || [];
    const volvio = destino != null && suyas.includes(destino);
    const aManoMs = await esc.ir(nueva);
    return {
      medidas: { volvio, encontradaMs, destino, aManoMs },
      igual: await igual(esc),
      noLoHace: volvio ? [] : ['la pantalla no busca otra dirección: espera la vieja para siempre (30 s vigilados)'],
      nota: `${volvio ? `se pasó a ${destino} a los ${seg(encontradaMs)} s` : destino ? `se pasó a ${destino}, que no es de este Manna` : 'no se pasó a otra dirección'}; abriendo la nueva a mano: ${seg(aManoMs)} s; el PIN en la dirección nueva no se mide (el intermediario entra desde este mismo equipo)`,
    };
  } finally { await esc.cerrar(); }
});

caso('sinnombre', 'Sin manna.local (nombre apagado), entrando por la dirección numérica', async () => {
  const ip = Object.values(os.networkInterfaces()).flat().find((i) => i && i.family === 'IPv4' && !i.internal)?.address;
  if (!ip) return { noSePudo: 'este equipo no tiene dirección de red local: la página siempre entraría por 127.0.0.1, que Manna no pasa al nombre' };
  // Un Chrome al que el nombre .local no le resuelve, como un celular sin mDNS. Entra por la IP de la red: es lo que hace
  // el código QR y lo único que Manna pasa solo al nombre cuando se puede (web/core/upgrade.js).
  const c = await abrirChrome(['--host-resolver-rules=MAP *.local ~NOTFOUND']);
  const esc = await preparar({ host: ip });
  try {
    esc.pagina = c;
    const base = await intermediario({ destino: { host: '127.0.0.1', puerto: esc.m.port } });
    const baseMs = await esc.ir(base.url, c);
    await base.cerrar();
    const ms = await esc.ir(esc.prox.url, c);
    await sleep(4000); // lo que tarde en intentar pasarse al nombre
    const host = await c.evaluate('location.hostname');
    const nombre = esc.espejo.estado().system?.nameUrl ?? null;
    const antes = esc.ordenes();
    const orden = await desdePagina(c, 'order.add', SALMO);
    await sleep(300);
    const eq = await igual(esc, c);
    return {
      medidas: { cargaMs: ms, cargaPor127Ms: baseMs },
      igual: eq,
      nota: `entra en ${seg(ms)} s por ${ip} (por 127.0.0.1: ${seg(baseMs)} s); sigue en ${host === ip ? 'la dirección numérica' : `«${host}»`}; el nombre que anuncia Manna: ${nombre ?? 'ninguno aún'}; una orden desde la página ${orden.ok && esc.ordenes() === antes + 1 ? `llega en ${orden.ms} ms` : 'no llega'}`,
    };
  } finally { c.close(); await esc.cerrar(); }
});

caso('mala', 'Red mala (300 ms de demora y 1 % de trozos con retransmisión de 1 s)', async () => {
  const esc = await preparar();
  try {
    const lista = Array.from({ length: 8 }, (_, i) => ({ t: 'order.add', p: i % 2 ? JUAN : SALMO }));
    const tanda = (c) => c.evaluate(`(async () => {
      const a = await import('/core/api.js');
      const r = [];
      for (const x of ${JSON.stringify(lista)}) { const t = performance.now(); await a.action(x.t, x.p); r.push(Math.round(performance.now() - t)); }
      return r;
    })()`);
    const mediana = (l) => [...l].sort((a, b) => a - b)[Math.floor(l.length / 2)];

    const cargaLimpiaMs = await esc.ir();
    const limpia = await tanda(esc.pagina);
    esc.prox.demorar(300);
    esc.prox.perder(1, 1000);
    // Con la red mala tarda unos 24 s en cargar (en el Mac de desarrollo); el Mac de GitHub pasaba de 25 s.
    const cargaMalaMs = await esc.ir(esc.prox.url, esc.pagina, 90_000);
    const t0 = Date.now();
    const mala = await tanda(esc.pagina);
    const orden = esc.espejo.estado().order.items.map((i) => i.data.ref.book);
    const esperado = [...lista, ...lista].map((x) => x.p.data.ref.book);
    // «Siguiente» llega: se pone un salmo de seis versículos al aire y se pasan tres pasos.
    await desdePagina(esc.pagina, 'projection.show', { ...SALMO_LARGO, step: 0 });
    const pasos = [];
    for (let i = 0; i < 3; i += 1) pasos.push((await desdePagina(esc.pagina, 'projection.step', { delta: 1 })).ms);
    await sleep(15_000); // mirando que la demora no la dé por desconectada
    await sleep(500);
    const alAire = esc.espejo.estado().projection?.item?.reference; // del versículo 1, tres «Siguiente» llegan al 4
    const bn = await esc.bn();
    const parpadeos = bn.est.filter(([t, o]) => t >= t0 && o).length;
    const eq = await igual(esc);
    const ordenado = JSON.stringify(orden) === JSON.stringify(esperado);
    return {
      medidas: { cargaLimpiaMs, cargaMalaMs, ordenMedianaLimpiaMs: mediana(limpia), ordenMedianaMalaMs: mediana(mala), ordenMaximaMalaMs: Math.max(...mala), siguienteMs: pasos, siguienteLlego: alAire === 'Salmos 23:4', ordenado, parpadeosSinConexion: parpadeos },
      igual: eq,
      nota: `carga ${seg(cargaLimpiaMs)} s limpia y ${seg(cargaMalaMs)} s mala; orden añadida: mediana ${mediana(limpia)} ms limpia y ${mediana(mala)} ms mala (máx. ${Math.max(...mala)}); orden de los 16 elementos ${ordenado ? 'correcto' : 'DESORDENADO'}; «Siguiente» x3: ${pasos.join('/')} ms, al aire ${alAire} (esperado Salmos 23:4); marcó «sin conexión» ${parpadeos} vez/veces`,
    };
  } finally { await esc.cerrar(); }
});

// ---------- correr y contar ----------
const resultados = [];
const fecha = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
const salida = path.join(ROOT, 'data', 'banco-red', `banco-red-${fecha}.json`);
const guardar = (extra = {}) => {
  fs.mkdirSync(path.dirname(salida), { recursive: true });
  fs.writeFileSync(salida, `${JSON.stringify({ fecha: new Date().toISOString(), manna: MANNA, node: process.version, so: `${os.type()} ${os.release()} ${os.arch()}`, chrome: chrome?.version, duracionS: Math.round((Date.now() - inicio) / 1000), tanda: 'corta', casos: resultados, ...extra }, null, 2)}\n`);
};

console.log(`Banco de red (tanda corta) contra Manna ${MANNA}${juez ? ' — modo juez' : ''}`);
try {
  chrome = await abrirChrome();
  chrome.version = (await chrome.send('Browser.getVersion')).result?.product;
  for (const c of casos.filter((k) => filtro.some((f) => k.id.includes(f)))) {
    caso_actual = c.nombre;
    paso('empezando');
    const t = Date.now();
    console.log(`\n· ${c.nombre}`);
    let r;
    try { r = await c.fn(); } catch (e) { r = { noSePudo: e.message }; }
    const fila = { id: c.id, caso: c.nombre, duracionS: Math.round((Date.now() - t) / 1000), ...r };
    resultados.push(fila);
    console.log(`  ${fila.noSePudo ? `no se pudo: ${fila.noSePudo}` : fila.nota}`);
    guardar();
  }
} finally {
  chrome?.close();
}

// ---------- la tabla ----------
const m = (f, k) => (f.medidas?.[k] != null ? `${seg(f.medidas[k])} s` : null);
const filas = resultados.map((f) => {
  if (f.noSePudo) return [f.caso, 'no se pudo', 'no se pudo', 'no se pudo', 'no se pudo', f.noSePudo];
  const md = f.medidas || {};
  const sin = md.sinConexionMs != null ? `${seg(md.sinConexionMs)} s` : (f.id === 'sinnombre' || f.id === 'mala' ? '—' : 'no lo marca');
  const barra = md.barraMs != null ? `${seg(md.barraMs)} s` : (sin === '—' ? '—' : 'no la muestra');
  const vuelve = f.id === 'direccion' ? (md.volvio ? `otra dirección ${seg(md.encontradaMs)} s` : 'no lo hace') : f.id === 'sinnombre' ? `carga ${seg(md.cargaMs)} s` : f.id === 'mala' ? `carga ${seg(md.cargaMalaMs)} s` : md.vuelveMs != null ? `${seg(md.vuelveMs)} s` : md.volvio === false ? 'no lo hace' : (md.sinConexionMs == null ? 'nunca se fue' : '—');
  return [f.caso, sin, barra, vuelve, f.igual?.igual ? 'sí' : `no (${(f.igual?.difieren || []).join(', ')})`, f.nota || ''];
});
const imprimirTabla = (cabecera, filasTabla, topes) => {
  const anchos = cabecera.map((_, i) => Math.min(topes[i] ?? 60, Math.max(...[cabecera, ...filasTabla].map((f) => String(f[i]).length))));
  const linea = (f) => f.map((x, i) => String(x).padEnd(anchos[i])).join(' | ').trimEnd();
  console.log(`\n${linea(cabecera)}\n${anchos.map((a) => '-'.repeat(a)).join('-+-')}`);
  for (const f of filasTabla) console.log(linea(f));
};

const cab = ['Caso', 'Sin conexión', 'Barra', 'Vuelve', 'Igual', 'Notas'];
imprimirTabla(cab, filas, [60, 60, 60, 60, 60, 200]);

// ---------- las metas (juez) ----------
const evaluacion = [];
for (const f of resultados) {
  const meta = METAS.find((x) => x.id === f.id);
  if (!meta) continue;
  let cumple = false;
  let resultado;
  if (f.noSePudo) {
    resultado = `no se pudo: ${f.noSePudo}`;
  } else {
    const motivo = meta.falla(f);
    cumple = !motivo;
    resultado = cumple ? 'cumple' : meta.exigida ? `no cumple: ${motivo}` : `pendiente (parte ${meta.parte}): ${motivo}`;
  }
  evaluacion.push({ id: meta.id, caso: f.caso, meta: meta.meta, parte: meta.parte, exigida: meta.exigida, cumple, resultado });
}
if (evaluacion.length) {
  const cabJuez = ['Caso', 'Meta', 'Parte de E4', 'Resultado'];
  const filasJuez = evaluacion.map((e) => [e.caso, e.meta, `parte ${e.parte}${e.exigida ? ' (exigida)' : ''}`, e.resultado]);
  imprimirTabla(cabJuez, filasJuez, [60, 60, 24, 120]);
}

const fallosExigidos = evaluacion.filter((e) => e.exigida && !e.cumple);
const total = Math.round((Date.now() - inicio) / 1000);
console.log(`\nTanda corta contra Manna ${MANNA} en ${total} s. Resultado: ${path.relative(ROOT, salida)}`);
if (juez && fallosExigidos.length) console.error(`✖ Juez: no cumplió ${fallosExigidos.length} meta(s) exigida(s): ${fallosExigidos.map((e) => e.id).join(', ')}`);
guardar({ tabla: { cab, filas }, juez: evaluacion });
process.exit(juez && fallosExigidos.length ? 1 : 0);
