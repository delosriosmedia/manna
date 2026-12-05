// Banco de red, tanda larga (fase E4 de docs/plan-escritorio-rust.md, sección 8, «Cómo se prueba, cortando la red a
// propósito»). Se corre a mano al cerrar la fase y antes de cada versión (no va en GitHub): levanta Manna web (v1.73.2)
// o Manna rust (si existe MANNA_CONTRATO), le pone delante un intermediario TCP y abre N pantallas ligeras por SSE
// (sin Chrome) para probar el reinicio del enrutador y un culto largo con fallos al azar.
//
// Uso: node scripts/banco-red-larga.mjs [filtros] [--juez]
//   filtros: separados por comas (enrutador, culto). Sin filtro, corre los dos.
//   --juez: sale con código 1 si alguna meta no cumple o algún caso no se pudo correr.
//   BANCO_PANTALLAS: pantallas SSE a la vez (por defecto 50).
//   BANCO_LARGA_MIN: duración del caso «culto» en minutos (por defecto 120, o 15 acelerada; menos de 6 no evalúa memoria).
//   BANCO_ACELERADO=1: los mismos cortes y órdenes que en 2 horas, en unos 15 min (al cerrar cada fase).
//   MANNA_CONTRATO: ruta al ejecutable de Manna rust; sin ella corre contra Manna web v1.73.2.
// Guarda el resultado en data/banco-red/banco-red-larga-<fecha>.json (fuera de git).
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { deadline, killOnExit, sleep } from './lib/chrome.mjs';
import { intermediario } from './lib/intermediario.mjs';
import { arrancar, ETIQUETA, BAJO_PRUEBA } from '../test/contrato/arnes.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MANNA = BAJO_PRUEBA === 'rust' ? `rust (${path.basename(process.env.MANNA_CONTRATO)})` : `web ${ETIQUETA}`;
const args = process.argv.slice(2);
const banderas = new Set(args.filter((a) => a.startsWith('--')));
const juez = banderas.has('--juez');
const filtro = (args.find((a) => !a.startsWith('--')) || '').split(',');

const PANTALLAS = Math.max(1, Number(process.env.BANCO_PANTALLAS) || 50);
// Acelerada (decisión del dueño, 2026-12-05): lo que busca el culto largo depende de cuántos cortes y órdenes hay, no del
// reloj. Con BANCO_ACELERADO=1, 15 min por defecto, una orden cada 2 a 4 s y un corte cada 10 a 20 s (la red mala, 20 s).
const ACELERADO = process.env.BANCO_ACELERADO === '1';
const DURACION_MIN = Number(process.env.BANCO_LARGA_MIN) || (ACELERADO ? 15 : 120);
const ESPACIOS = ['projection', 'order', 'live'];

const inicio = Date.now();
let donde = 'arrancando';
deadline(DURACION_MIN + 10, 'banco-red-larga', () => donde);
let casoActual = '';
const paso = (t) => { donde = `${casoActual}: ${t}`; };

const SALMO_LARGO = { kind: 'verses', data: { versionId: 'reina-valera-1909', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 6 } } };
const SALMO = { kind: 'verses', data: { versionId: 'version-de-prueba', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } } };
const JUAN = { kind: 'verses', data: { versionId: 'version-de-prueba', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } } };

const seg = (ms) => (ms == null ? null : Math.round(ms / 100) / 10);
const azar = (min, max) => min + Math.floor(Math.random() * (max - min + 1));

// Espera cancelable con AbortSignal: permite despertar enseguida cuando termina la duración del culto.
const esperar = (ms, senal) => new Promise((ok) => {
  if (senal?.aborted || ms <= 0) { ok(); return; }
  const fin = () => { clearTimeout(reloj); ok(); };
  const reloj = setTimeout(() => { senal?.removeEventListener('abort', fin); ok(); }, ms);
  senal?.addEventListener('abort', fin, { once: true });
});

function mediana(valores) {
  if (!valores.length) return null;
  const ord = [...valores].sort((a, b) => a - b);
  const mitad = Math.floor(ord.length / 2);
  return ord.length % 2 ? ord[mitad] : Math.round(((ord[mitad - 1] + ord[mitad]) / 2) * 10) / 10;
}

function percentil(valores, p) {
  if (!valores.length) return null;
  const ord = [...valores].sort((a, b) => a - b);
  const idx = Math.min(ord.length - 1, Math.ceil((p / 100) * ord.length) - 1);
  return ord[Math.max(0, idx)];
}

// ---------- servidor y datos preparados ----------
async function preparar() {
  paso('arrancando Manna y el intermediario');
  const m = await arrancar();
  const prox = await intermediario({ destino: { host: '127.0.0.1', puerto: m.port } });
  const cookie = await m.entrar();

  // Orden con varios pasajes y pasos para poder avanzar y retroceder con «Siguiente» y «Anterior».
  const primero = await m.accion(cookie, 'order.add', SALMO_LARGO);
  if (primero.status !== 200 || !primero.body?.result?.id) {
    throw new Error(`order.add falló (${primero.status})`);
  }
  await m.accion(cookie, 'order.add', SALMO);
  await m.accion(cookie, 'order.add', JUAN);
  const aire = await m.accion(cookie, 'order.show', { id: primero.body.result.id, step: 0 });
  if (aire.status !== 200 || aire.body?.result?.uid == null) {
    throw new Error(`order.show falló (${aire.status})`);
  }

  return {
    m,
    prox,
    cookie,
    async cerrar() {
      paso('cerrando el caso');
      await prox.cerrar().catch(() => {});
      await m.parar().catch(() => {});
    },
  };
}

async function estadoServidor(m, cookie) {
  const r = await m.pedir('/api/state', { cookie });
  if (!r.ok) throw new Error(`GET /api/state respondió ${r.status}`);
  return r.json();
}

// ---------- pantallas ligeras por SSE (sin Chrome) ----------
function crearPantalla(urlBase) {
  const estado = { projection: null, order: null, live: null };
  const parchesProyeccion = new Map(); // uid -> performance.now() al recibir el primer patch con ese uid
  let req = null;
  let resActual = null;
  let reloj = null;
  let cerrada = false;
  let conectada = false;
  let intento = 0; // generación de conexión, para que cierres viejos no programen otro reintento
  let conexiones = 0; // cuántas veces llegó `state` completo

  const programar = (miIntento) => {
    if (cerrada || miIntento !== intento) return;
    intento += 1;
    conectada = false;
    clearTimeout(reloj);
    reloj = setTimeout(() => { if (!cerrada) abrir(); }, azar(250, 2000));
  };

  const procesarEvento = (bloque) => {
    let tipo = 'message';
    const datos = [];
    for (const l of bloque.split(/\r?\n/)) {
      if (l.startsWith('event:')) tipo = l.slice(6).trim();
      else if (l.startsWith('data:')) datos.push(l.slice(5).trimStart());
    }
    if (!datos.length) return;
    let payload;
    try { payload = JSON.parse(datos.join('\n')); } catch { return; }
    if (tipo === 'hello' || tipo === 'ping') return;
    if (tipo === 'state') {
      for (const k of ESPACIOS) estado[k] = payload[k] ?? null;
      conectada = true;
      conexiones += 1;
    } else if (tipo === 'patch' && ESPACIOS.includes(payload.ns)) {
      estado[payload.ns] = payload.state;
      if (payload.ns === 'projection') {
        const uid = payload.state?.item?.uid;
        if (uid != null && !parchesProyeccion.has(uid)) {
          parchesProyeccion.set(uid, performance.now());
          if (parchesProyeccion.size > 500) parchesProyeccion.delete(parchesProyeccion.keys().next().value);
        }
      }
    }
  };

  const abrir = () => {
    if (cerrada) return;
    clearTimeout(reloj);
    intento += 1;
    const mi = intento;
    conectada = false;
    let buf = '';
    let respondio = false;
    let r;
    try {
      // agent: false para que cada SSE tenga su propio socket libre, sin cola de keep-alive.
      r = http.get(`${urlBase}/api/events?rol=proyeccion`, { agent: false }, (res) => {
        respondio = true;
        if (cerrada || mi !== intento) { res.destroy(); return; }
        if (res.statusCode !== 200) { res.resume(); programar(mi); return; }
        resActual = res;
        res.setEncoding('utf8');
        res.on('data', (trozo) => {
          if (cerrada || mi !== intento) return;
          buf += trozo;
          const partes = buf.split(/\r?\n\r?\n/);
          buf = partes.pop();
          for (const bloque of partes) if (bloque.trim()) procesarEvento(bloque);
        });
        res.on('end', () => programar(mi));
        res.on('close', () => programar(mi));
        res.on('error', () => programar(mi));
      });
    } catch {
      programar(mi);
      return;
    }
    req = r;
    r.on('error', () => programar(mi));
    r.on('close', () => { if (!respondio) programar(mi); });
  };

  abrir();

  return {
    estado: () => estado,
    conectada: () => conectada,
    conexiones: () => conexiones,
    horaParche: (uid) => parchesProyeccion.get(uid) ?? null,
    cerrar() {
      cerrada = true;
      conectada = false;
      intento += 1;
      clearTimeout(reloj);
      req?.destroy();
      resActual?.destroy();
    },
  };
}

const abrirPantallas = (urlBase, n) => Array.from({ length: n }, () => crearPantalla(urlBase));
const cerrarPantallas = (lista) => { for (const p of lista) p.cerrar(); };

// ---------- comparación contra GET /api/state directo al servidor ----------
const idsOrden = (s) => (s?.order?.items || []).map((i) => i.id);

function mismaVista(pantalla, srv) {
  const est = pantalla.estado();
  if ((est.projection?.item?.uid ?? null) !== (srv.projection?.item?.uid ?? null)) return false;
  if ((est.live?.uid ?? null) !== (srv.live?.uid ?? null)) return false;
  const a = idsOrden(est);
  const b = idsOrden(srv);
  return a.length === b.length && a.every((id, i) => id === b[i]);
}

async function compararTodas(pantallas, m, cookie, maxMs = 5000) {
  const t0 = Date.now();
  let distintas = pantallas.length;
  for (;;) {
    const srv = await estadoServidor(m, cookie);
    distintas = pantallas.filter((p) => !p.conectada() || !mismaVista(p, srv)).length;
    if (distintas === 0 || Date.now() - t0 >= maxMs) break;
    await sleep(150);
  }
  return { distintas, trasMs: Date.now() - t0 };
}

async function esperarTodasIguales(pantallas, m, cookie, maxMs = 20_000) {
  const { distintas } = await compararTodas(pantallas, m, cookie, maxMs);
  if (distintas > 0) {
    throw new Error(`solo ${pantallas.length - distintas} de ${pantallas.length} pantallas conectaron e igualaron en ${seg(maxMs)} s`);
  }
}

// ---------- memoria del servidor (RSS en MB) ----------
function leerRssMB(pid) {
  if (!pid) return Promise.resolve(null);
  return new Promise((ok) => {
    const [cmd, cmdArgs] = process.platform === 'win32'
      ? ['tasklist', ['/FI', `PID eq ${pid}`, '/FO', 'CSV', '/NH']]
      : ['ps', ['-o', 'rss=', '-p', String(pid)]];
    let hijo;
    try {
      hijo = killOnExit(spawn(cmd, cmdArgs, { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true }));
    } catch {
      ok(null);
      return;
    }
    let out = '';
    let hecho = false;
    const fin = (v) => { if (!hecho) { hecho = true; clearTimeout(limite); ok(v); } };
    const limite = setTimeout(() => { try { hijo.kill(); } catch { /* ya cerró */ } fin(null); }, 5000);
    hijo.stdout.on('data', (t) => { out += t; });
    hijo.on('error', () => fin(null));
    hijo.on('close', (code) => {
      if (code !== 0) { fin(null); return; }
      let kb;
      if (process.platform === 'win32') {
        // CSV de tasklist: 5 columnas entre comillas; la última es la memoria en KB ("41,232 K" o "41.232 KB").
        const campos = [...out.trim().matchAll(/"([^"]*)"/g)].map((x) => x[1]);
        kb = campos.length >= 5 ? Number(campos[4].replace(/[^\d]/g, '')) : NaN;
      } else {
        kb = Number(out.trim());
      }
      fin(Number.isFinite(kb) && kb > 0 ? Math.round((kb / 1024) * 10) / 10 : null);
    });
  });
}

// ---------- los casos ----------
const casos = [];
const caso = (id, nombre, fn) => casos.push({ id, nombre, fn });

// 1. Enrutador reiniciado: cortar las N pantallas a la vez, medir vuelta ≤ 10 s y 20 «Siguiente» con p95 ≤ 50 ms.
caso('enrutador', `Enrutador reiniciado (${PANTALLAS} pantallas)`, async () => {
  const esc = await preparar();
  const pantallas = abrirPantallas(esc.prox.url, PANTALLAS);
  try {
    paso(`conectando ${PANTALLAS} pantallas`);
    await esperarTodasIguales(pantallas, esc.m, esc.cookie, 20_000);
    const rssAntesMB = await leerRssMB(esc.m.proceso.pid);
    if (rssAntesMB == null) console.log('  aviso: no se pudo leer la memoria del servidor (RSS = null)');

    // Anotamos cuántas conexiones llevaba cada pantalla antes del corte para no contar la vieja antes de cerrarse.
    const srvAntes = await estadoServidor(esc.m, esc.cookie);
    const antes = pantallas.map((p) => p.conexiones());
    paso('cortando todas las conexiones');
    const tCorte = performance.now();
    esc.prox.cortar();

    let vueltaMs = null;
    const topeVuelta = Date.now() + 25_000;
    while (Date.now() < topeVuelta) {
      if (pantallas.every((p, i) => p.conexiones() > antes[i] && p.conectada() && mismaVista(p, srvAntes))) {
        const srvDespues = await estadoServidor(esc.m, esc.cookie);
        if (pantallas.every((p) => mismaVista(p, srvDespues))) {
          vueltaMs = Math.round(performance.now() - tCorte);
          break;
        }
      }
      await sleep(25);
    }
    const srvPost = await estadoServidor(esc.m, esc.cookie);
    const volvieron = pantallas.filter((p, i) => p.conexiones() > antes[i] && p.conectada() && mismaVista(p, srvPost)).length;

    // 20 veces «Siguiente» (alternando delta 1 y -1) midiendo hasta el patch de cada pantalla.
    paso('midiendo 20 pasos «Siguiente»');
    let uidActual = srvPost.projection?.item?.uid;
    const tiempos = [];
    let faltaron = 0;
    for (let i = 0; i < 20; i += 1) {
      const delta = i % 2 === 0 ? 1 : -1;
      const t0 = performance.now();
      const r = await esc.m.accion(esc.cookie, 'projection.step', { delta, uid: uidActual });
      if (r.status !== 200 || r.body?.result?.uid == null) {
        throw new Error(`projection.step #${i + 1} falló (${r.status})`);
      }
      const uidNuevo = r.body.result.uid;
      uidActual = uidNuevo;
      const topePaso = Date.now() + 5000;
      while (Date.now() < topePaso && pantallas.some((p) => p.horaParche(uidNuevo) == null)) await sleep(10);
      for (const p of pantallas) {
        const t = p.horaParche(uidNuevo);
        if (t == null) faltaron += 1;
        else tiempos.push(Math.max(0, Math.round((t - t0) * 10) / 10));
      }
      await sleep(50);
    }

    const p95Ms = percentil(tiempos, 95);
    const medianaMs = mediana(tiempos);
    const maxMs = tiempos.length ? Math.max(...tiempos) : null;
    const rssDespuesMB = await leerRssMB(esc.m.proceso.pid);

    const cumpleVuelta = volvieron === PANTALLAS && vueltaMs != null && vueltaMs <= 10_000;
    const motivoVuelta = volvieron < PANTALLAS
      ? `solo volvieron ${volvieron}/${PANTALLAS}`
      : vueltaMs == null
        ? 'no se midió la vuelta'
        : vueltaMs > 10_000
          ? `tardó ${seg(vueltaMs)} s (> 10 s)`
          : null;

    const cumplePasos = faltaron === 0 && p95Ms != null && p95Ms <= 50;
    const motivoPasos = [
      faltaron > 0 && `faltaron ${faltaron} entregas`,
      p95Ms == null ? 'sin medidas' : p95Ms > 50 && `p95 ${p95Ms} ms (> 50 ms)`,
    ].filter(Boolean).join('; ') || null;

    const metas = [
      {
        meta: `${PANTALLAS} pantallas vuelven ≤ 10 s`,
        medido: `${volvieron}/${PANTALLAS}${vueltaMs != null ? ` en ${seg(vueltaMs)} s` : ''}`,
        cumple: cumpleVuelta,
        resultado: cumpleVuelta ? 'cumple' : `no cumple: ${motivoVuelta}`,
      },
      {
        meta: '«Siguiente» p95 ≤ 50 ms',
        medido: p95Ms != null ? `p95 ${p95Ms} ms (med. ${medianaMs} ms, máx. ${maxMs} ms)` : 'sin medidas',
        cumple: cumplePasos,
        resultado: cumplePasos ? 'cumple' : `no cumple: ${motivoPasos}`,
      },
    ];

    return {
      medidas: { pantallas: PANTALLAS, volvieron, vueltaMs, pasos: 20, entregas: tiempos.length, faltaron, p95Ms, medianaMs, maxMs, rssAntesMB, rssDespuesMB },
      metas,
      nota: `volvieron ${volvieron}/${PANTALLAS} en ${vueltaMs != null ? `${seg(vueltaMs)} s` : '—'}; 20 pasos: p95 ${p95Ms ?? '—'} ms, máx. ${maxMs ?? '—'} ms`,
    };
  } finally {
    cerrarPantallas(pantallas);
    await esc.cerrar();
  }
});

// 2. Culto largo: N pantallas durante BANCO_LARGA_MIN min, pasos cada 20–40 s, fallos cada 3–6 min y memoria cada min.
caso('culto', `Culto largo (${DURACION_MIN} min, ${PANTALLAS} pantallas)`, async (guardarParcial) => {
  const esc = await preparar();
  const pantallas = abrirPantallas(esc.prox.url, PANTALLAS);
  const fallos = [];
  const memoria = [];
  let avisoRss = false;
  let ordenesEnviadas = 0;
  let ordenesFallidas = 0;

  try {
    paso(`conectando ${PANTALLAS} pantallas`);
    await esperarTodasIguales(pantallas, esc.m, esc.cookie, 20_000);

    const tInicio = Date.now();
    const duracionMs = DURACION_MIN * 60_000;
    const tFin = tInicio + duracionMs;
    const corte = new AbortController();
    const relojFin = setTimeout(() => corte.abort(), duracionMs);

    const minTranscurrido = () => Math.round(((Date.now() - tInicio) / 60_000) * 100) / 100;

    const muestrearMemoria = async () => {
      const rssMB = await leerRssMB(esc.m.proceso.pid);
      if (rssMB == null && !avisoRss) {
        avisoRss = true;
        console.log('  aviso: no se pudo leer la memoria del servidor (RSS = null)');
      }
      const m = minTranscurrido();
      memoria.push({ min: m, hora: new Date().toISOString(), rssMB });
      paso(`min ${Math.round(m * 10) / 10}/${DURACION_MIN}, ${fallos.length} fallos, RSS ${rssMB ?? '—'} MB`);
    };

    // 1) Memoria cada minuto.
    const bucleMemoria = async () => {
      await muestrearMemoria();
      while (!corte.signal.aborted) {
        await esperar(60_000, corte.signal);
        if (corte.signal.aborted) break;
        await muestrearMemoria();
      }
    };

    // 2) Órdenes «Siguiente» o «Anterior» cada 20 a 40 s al azar.
    const bucleOrdenes = async () => {
      while (!corte.signal.aborted) {
        await esperar(ACELERADO ? azar(2000, 4000) : azar(20_000, 40_000), corte.signal);
        if (corte.signal.aborted) break;
        try {
          const srv = await estadoServidor(esc.m, esc.cookie);
          const uid = srv.projection?.item?.uid;
          const delta = Math.random() < 0.5 ? 1 : -1;
          let r = await esc.m.accion(esc.cookie, 'projection.step', { delta, uid });
          // Si estaba en el primer o último paso del orden, probamos en el sentido contrario para seguir moviendo.
          if (r.status === 200 && r.body?.result == null) {
            r = await esc.m.accion(esc.cookie, 'projection.step', { delta: -delta, uid });
          }
          if (r.status === 200) ordenesEnviadas += 1;
          else ordenesFallidas += 1;
        } catch {
          ordenesFallidas += 1;
        }
      }
    };

    // 3) Fallos cada 3 a 6 min al azar, rotando los tres tipos.
    const tiposFallo = [
      { tipo: 'cortar', duracionMs: 0 },
      { tipo: 'congelar', duracionMs: 30_000 },
      { tipo: 'red-mala', duracionMs: ACELERADO ? 20_000 : 60_000 },
    ];
    const bucleFallos = async () => {
      let indice = 0;
      while (!corte.signal.aborted) {
        await esperar(ACELERADO ? azar(10_000, 20_000) : azar(180_000, 360_000), corte.signal);
        if (corte.signal.aborted) break;
        const f = tiposFallo[indice % tiposFallo.length];
        indice += 1;
        // No arrancamos un fallo que no tenga tiempo de terminar y asentarse sus 15 s antes del cierre.
        if (Date.now() + f.duracionMs + 15_000 > tFin) break;

        const hora = new Date().toISOString();
        const minFallo = Math.round(minTranscurrido() * 10) / 10;
        paso(`min ${minFallo}/${DURACION_MIN}, aplicando fallo ${f.tipo}`);
        try {
          if (f.tipo === 'cortar') {
            esc.prox.cortar();
          } else if (f.tipo === 'congelar') {
            esc.prox.congelar();
            await esperar(f.duracionMs, corte.signal);
          } else {
            esc.prox.demorar(300);
            esc.prox.perder(1, 1000);
            await esperar(f.duracionMs, corte.signal);
          }
        } finally {
          if (f.tipo === 'congelar') esc.prox.descongelar();
          if (f.tipo === 'red-mala') { esc.prox.demorar(0); esc.prox.perder(0); }
        }
        if (corte.signal.aborted) break;

        paso(`min ${minFallo}/${DURACION_MIN}, esperando 15 s tras ${f.tipo}`);
        await esperar(15_000, corte.signal);
        if (corte.signal.aborted) break;

        const comp = await compararTodas(pantallas, esc.m, esc.cookie, 5000);
        const registro = { tipo: f.tipo, hora, min: minFallo, duracionS: f.duracionMs / 1000, distintas: comp.distintas, trasMs: comp.trasMs };
        fallos.push(registro);
        console.log(`  [min ${minFallo}] fallo ${f.tipo}: ${comp.distintas}/${PANTALLAS} distintas (tras ${comp.trasMs} ms)`);
        guardarParcial({ fallos, memoria });
      }
    };

    try {
      await Promise.all([bucleMemoria(), bucleOrdenes(), bucleFallos()]);
    } finally {
      clearTimeout(relojFin);
    }

    // Muestra final de memoria si la última tiene más de 5 s, y comprobación de cierre.
    const ultimaMin = memoria.at(-1)?.min ?? -1;
    if ((minTranscurrido() - ultimaMin) * 60 > 5) await muestrearMemoria();
    const finalComp = await compararTodas(pantallas, esc.m, esc.cookie, 5000);

    const duracionRealMin = minTranscurrido();
    const maxDistintas = fallos.reduce((acc, f) => Math.max(acc, f.distintas), 0);
    const fallosConDif = fallos.filter((f) => f.distintas > 0).length;
    const cumpleFallos = maxDistintas === 0;

    // Meta de memoria: mediana del último 20 % vs mediana entre el minuto 2 y el 5.
    let metaMemoria;
    let resumenMemoria = { baseMedMB: null, finalMedMB: null, deltaMB: null, deltaPct: null };
    if (DURACION_MIN < 6) {
      metaMemoria = {
        meta: 'memoria estable (último 20 % vs min 2–5)',
        medido: `${DURACION_MIN} min`,
        cumple: true,
        resultado: 'muy corta para medir la memoria',
      };
    } else {
      // Margen de ±0,05 min (3 s) para absorber el desvío del reloj en los bordes 2 y 5.
      const base = memoria.filter((x) => x.rssMB != null && x.min >= 1.95 && x.min <= 5.05).map((x) => x.rssMB);
      const ult = memoria.filter((x) => x.rssMB != null && x.min >= duracionRealMin * 0.8).map((x) => x.rssMB);
      const baseMedMB = mediana(base);
      const finalMedMB = mediana(ult);
      if (baseMedMB == null || finalMedMB == null) {
        metaMemoria = {
          meta: 'memoria estable (último 20 % vs min 2–5)',
          medido: 'sin datos',
          cumple: false,
          resultado: 'no se pudo: no se pudo leer la memoria del servidor',
        };
      } else {
        const deltaMB = Math.round((finalMedMB - baseMedMB) * 10) / 10;
        const deltaPct = baseMedMB > 0 ? Math.round(((finalMedMB - baseMedMB) / baseMedMB) * 1000) / 10 : 0;
        const crecio = deltaMB > 10 && deltaPct > 20;
        resumenMemoria = { baseMedMB, finalMedMB, deltaMB, deltaPct };
        const signo = (n) => `${n >= 0 ? '+' : ''}${n}`;
        metaMemoria = {
          meta: 'memoria estable (último 20 % vs min 2–5)',
          medido: `${baseMedMB} → ${finalMedMB} MB (${signo(deltaMB)} MB, ${signo(deltaPct)} %)`,
          cumple: !crecio,
          resultado: crecio ? `no cumple: subió ${deltaMB} MB (${deltaPct} %)` : 'cumple',
        };
      }
    }

    const metas = [
      {
        meta: '0 pantallas distintas tras cada fallo',
        medido: `${maxDistintas} máx. en ${fallos.length} fallos (al cierre: ${finalComp.distintas})`,
        cumple: cumpleFallos,
        resultado: cumpleFallos ? 'cumple' : `no cumple: ${fallosConDif} fallo(s) con pantallas distintas (máx. ${maxDistintas})`,
      },
      metaMemoria,
    ];

    return {
      medidas: {
        pantallas: PANTALLAS,
        duracionMin: duracionRealMin,
        ordenesEnviadas,
        ordenesFallidas,
        totalFallos: fallos.length,
        fallosConDif,
        maxDistintas,
        distintasAlCierre: finalComp.distintas,
        ...resumenMemoria,
      },
      fallos,
      memoria,
      metas,
      nota: `${fallos.length} fallos (máx. ${maxDistintas} distintas), ${ordenesEnviadas} órdenes; memoria: ${metaMemoria.medido} (${metaMemoria.resultado})`,
    };
  } finally {
    cerrarPantallas(pantallas);
    await esc.cerrar();
  }
});

// ---------- correr y contar ----------
const resultados = [];
const fecha = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
const salida = path.join(ROOT, 'data', 'banco-red', `banco-red-larga-${fecha}.json`);

const guardar = (extra = {}) => {
  fs.mkdirSync(path.dirname(salida), { recursive: true });
  const culto = resultados.find((r) => r.id === 'culto');
  fs.writeFileSync(salida, `${JSON.stringify({
    fecha: new Date().toISOString(),
    manna: MANNA,
    node: process.version,
    so: `${os.type()} ${os.release()} ${os.arch()}`,
    tanda: 'larga',
    pantallas: PANTALLAS,
    duracionObjetivoMin: DURACION_MIN,
    duracionS: Math.round((Date.now() - inicio) / 1000),
    casos: resultados,
    fallos: extra.fallos ?? culto?.fallos ?? [],
    memoria: extra.memoria ?? culto?.memoria ?? [],
    ...extra,
  }, null, 2)}\n`);
};

console.log(`Banco de red (tanda larga) contra Manna ${MANNA} · ${PANTALLAS} pantallas · culto ${DURACION_MIN} min${juez ? ' — modo juez' : ''}`);
for (const c of casos.filter((k) => filtro.some((f) => k.id.includes(f)))) {
  casoActual = c.nombre;
  paso('empezando');
  const t = Date.now();
  console.log(`\n· ${c.nombre}`);
  let r;
  try {
    r = await c.fn((parcial) => guardar(parcial));
  } catch (e) {
    r = { noSePudo: e.message };
  }
  const fila = { id: c.id, caso: c.nombre, duracionS: Math.round((Date.now() - t) / 1000), ...r };
  resultados.push(fila);
  console.log(`  ${fila.noSePudo ? `no se pudo: ${fila.noSePudo}` : fila.nota}`);
  guardar();
}

// ---------- la tabla ----------
const evaluacion = [];
for (const f of resultados) {
  if (f.noSePudo) {
    evaluacion.push({ id: f.id, caso: f.caso, meta: '—', medido: '—', cumple: false, resultado: `no se pudo: ${f.noSePudo}` });
  } else {
    for (const m of f.metas || []) {
      evaluacion.push({ id: f.id, caso: f.caso, meta: m.meta, medido: m.medido, cumple: m.cumple, resultado: m.resultado });
    }
  }
}

const cab = ['Caso', 'Meta', 'Medido', 'Resultado'];
const filas = evaluacion.map((e) => [e.caso, e.meta, e.medido, e.resultado]);
const topes = [48, 44, 48, 120];
const anchos = cab.map((_, i) => Math.min(topes[i], Math.max(...[cab, ...filas].map((f) => String(f[i]).length))));
const linea = (f) => f.map((x, i) => String(x).padEnd(anchos[i])).join(' | ').trimEnd();
console.log(`\n${linea(cab)}\n${anchos.map((a) => '-'.repeat(a)).join('-+-')}`);
for (const f of filas) console.log(linea(f));

const fallaron = evaluacion.filter((e) => !e.cumple);
const total = Math.round((Date.now() - inicio) / 1000);
console.log(`\nTanda larga contra Manna ${MANNA} en ${total} s. Resultado: ${path.relative(ROOT, salida)}`);
if (juez && fallaron.length) console.error(`✖ Juez: no cumplió ${fallaron.length} meta(s): ${fallaron.map((e) => `${e.id} (${e.meta})`).join(', ')}`);
guardar({ tabla: { cab, filas }, juez: evaluacion });
process.exit(juez && fallaron.length ? 1 : 0);
