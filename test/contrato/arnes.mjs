// Arnés del contrato (fase E2 de docs/plan-escritorio-rust.md): arranca el Manna que se prueba en un puerto libre,
// con datos temporales, y le habla solo por su dirección. Nada de aquí importa el servidor.
// Por defecto, Manna web desde la etiqueta v1.73.2; con MANNA_CONTRATO=<ejecutable>, ese (Manna rust).
import { spawn, execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { killOnExit, sleep } from '../../scripts/lib/chrome.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const ETIQUETA = 'v1.73.2';
export const BAJO_PRUEBA = process.env.MANNA_CONTRATO ? 'rust' : 'web';
let vez = 0;

// El código de Manna web de la etiqueta, sacado una vez a la carpeta temporal: no depende de lo que haya en esta rama.
function mannaWeb() {
  const dir = path.join(os.tmpdir(), `manna-contrato-${ETIQUETA}`);
  if (fs.existsSync(path.join(dir, 'server', 'index.js'))) return dir;
  const tmp = `${dir}-${process.pid}`;
  fs.mkdirSync(tmp, { recursive: true });
  const tar = execFileSync('git', ['archive', '--format=tar', ETIQUETA, 'package.json', 'server', 'web'], { cwd: ROOT, maxBuffer: 1 << 28 });
  execFileSync('tar', ['-x', '-f', '-', '-C', tmp], { input: tar });
  // La carpeta de contenido del repositorio, donde Manna web busca la suya (y de donde copia la Reina-Valera a una nueva).
  fs.symlinkSync(path.join(ROOT, 'Contenido'), path.join(tmp, 'Contenido'), 'junction');
  try { fs.renameSync(tmp, dir); } catch { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } // otro proceso se adelantó
  return dir;
}

const puertoLibre = () => new Promise((ok, mal) => {
  const s = net.createServer().on('error', mal).listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => ok(port)); });
});

// La primera dirección de la red local de este equipo: desde ella, Manna ve un dispositivo de la red, no el equipo principal.
const ipRed = () => Object.values(os.networkInterfaces()).flat().find((i) => i && i.family === 'IPv4' && !i.internal)?.address || null;

// Biblias fijas: la Reina-Valera 1909 del repositorio y una versión de prueba de dos versículos (como probar-chrome.mjs).
function biblias(dir) {
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(path.join(ROOT, 'Contenido', 'Biblias', 'Reina Valera 1909.xmm'), path.join(dir, 'Reina Valera 1909.xmm'));
  fs.writeFileSync(path.join(dir, 'Versión de prueba.xmm'), `<bible>
  <b n="Salmos"><c n="23"><v n="1">El Señor es mi pastor; nada me falta.</v></c></b>
  <b n="Juan"><c n="3"><v n="16">Porque tanto amó Dios al mundo, que dio a su Hijo único.</v></c></b>
</bible>`);
}

/**
 * Arranca un Manna y espera a que conteste GET /api/ping.
 * datos: la carpeta de datos (para volver a abrir la misma); si falta, una temporal nueva.
 * env: variables que se suman o cambian (MANNA_FALTA, MANNA_HIMNARIO…).
 * puerto: uno fijo (si falta, uno libre). host: MANNA_HOST, la dirección en la que escucha; el arnés le habla por ella.
 */
export async function arrancar({ datos, env = {}, puerto, host } = {}) {
  const base = datos ? path.dirname(datos) : fs.mkdtempSync(path.join(os.tmpdir(), 'manna-contrato-'));
  datos ||= path.join(base, 'data');
  for (const d of ['himnario', 'medios']) fs.mkdirSync(path.join(base, d), { recursive: true });
  if (!fs.existsSync(path.join(base, 'biblias'))) biblias(path.join(base, 'biblias'));
  const port = puerto || await puertoLibre();
  // La clave del arranque (sección 4 del plan): Manna rust solo apaga si la trae. Manna web la ignora.
  const clave = crypto.randomBytes(16).toString('hex');
  const entorno = {
    ...process.env,
    PORT: String(port),
    ...(host ? { MANNA_HOST: host } : {}),
    MANNA_DATA: datos,
    MANNA_NAME: `manna-contrato-${process.pid}-${vez += 1}`, // otro nombre en cada uno: dos con el mismo se bloquean
    MANNA_NO_OPEN: '1',
    MANNA_SIN_VENTANA: '1',
    MANNA_BIBLIAS: path.join(base, 'biblias'),
    MANNA_HIMNARIO: path.join(base, 'himnario'),
    MANNA_MEDIOS: path.join(base, 'medios'),
    MANNA_FALTA: 'navegador,ffmpeg,yt-dlp,node,cloudflared,deckcraft,deckcraft-web,powerpoint',
    MANNA_LETRAS_URL: 'http://127.0.0.1:9',
    MANNA_CLAVE_ARRANQUE: clave,
    MANNA_WEB: path.join(ROOT, 'web'), // la interfaz que sirve Manna rust (Manna web usa la suya)
    ...env,
  };
  const [orden, args, cwd] = process.env.MANNA_CONTRATO
    ? [process.env.MANNA_CONTRATO, [], base]
    : [process.execPath, ['server/index.js'], mannaWeb()];
  const proceso = killOnExit(spawn(orden, args, { cwd, env: entorno, stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true }));
  let salida = '';
  const guardar = (t) => { salida = (salida + t).slice(-4000); };
  proceso.stdout.on('data', guardar);
  proceso.stderr.on('data', guardar);

  const url = `http://${host || '127.0.0.1'}:${port}`;
  // 60 s: en el Mac de GitHub, Manna web 1.73.2 a veces tarda más de 30 s en abrir (revisa los programas y la red).
  const hasta = Date.now() + 60_000;
  for (;;) {
    if (proceso.exitCode !== null) throw new Error(`Manna se cerró al arrancar (${proceso.exitCode}):\n${salida}`);
    if (Date.now() > hasta) { proceso.kill(); throw new Error(`Manna no contestó en 60 s:\n${salida}`); }
    try { if ((await fetch(`${url}/api/ping`, { signal: AbortSignal.timeout(1000) })).ok) break; } catch { /* aún no escucha */ }
    await sleep(100);
  }

  const pedir = (ruta, { cookie, headers, ...init } = {}) => fetch(`${url}${ruta}`, {
    ...init, headers: { ...(cookie ? { cookie } : {}), ...headers }, signal: init.signal || AbortSignal.timeout(10_000),
  });
  const json = async (r) => { const t = await r.text(); try { return JSON.parse(t); } catch { return t; } };
  const ip = ipRed();

  const m = {
    url,
    urlRed: ip && `http://${ip}:${port}`,
    port,
    datos,
    clave,
    proceso,
    salida: () => salida,
    pedir,
    // POST /api/session: devuelve la cookie. Sin nada, entra como el equipo principal en Control total.
    async entrar(cuerpo = { role: 'control' }, { desde = url } = {}) {
      const r = await fetch(`${desde}/api/session`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(cuerpo), signal: AbortSignal.timeout(10_000) });
      if (!r.ok) throw new Error(`No se pudo entrar (${r.status}): ${await r.text()}`);
      return (r.headers.get('set-cookie') || '').split(';')[0];
    },
    // POST /api/action con { type, payload }: devuelve { status, body }.
    async accion(cookie, type, payload = {}) {
      const r = await pedir('/api/action', { method: 'POST', cookie, headers: { 'content-type': 'application/json' }, body: JSON.stringify({ type, payload }) });
      return { status: r.status, body: await json(r) };
    },
    // GET /api/events: junta los eventos (state, patch, ping, signal…) con su data ya leída.
    eventos(cookie, rol = 'control') {
      const corte = new AbortController();
      const recibidos = [];
      (async () => {
        const r = await fetch(`${url}/api/events?rol=${encodeURIComponent(rol)}`, { headers: cookie ? { cookie } : {}, signal: corte.signal });
        recibidos.status = r.status;
        const dec = new TextDecoder();
        let buf = '';
        for await (const trozo of r.body) {
          buf += dec.decode(trozo, { stream: true });
          for (let fin = buf.indexOf('\n\n'); fin >= 0; fin = buf.indexOf('\n\n')) {
            const ev = { event: 'message', data: '' };
            for (const l of buf.slice(0, fin).split('\n')) {
              if (l.startsWith('event:')) ev.event = l.slice(6).trim();
              else if (l.startsWith('data:')) ev.data += l.slice(5).trim();
            }
            buf = buf.slice(fin + 2);
            try { ev.data = JSON.parse(ev.data); } catch { /* texto tal cual */ }
            recibidos.push(ev);
          }
        }
      })().catch(() => {});
      return {
        recibidos,
        async esperar(cumple, ms = 5000) {
          for (const hasta = Date.now() + ms; Date.now() < hasta; await sleep(50)) {
            const ev = recibidos.find(cumple);
            if (ev) return ev;
          }
          throw new Error(`No llegó el evento esperado en ${ms} ms (llegaron: ${recibidos.map((e) => e.event).join(', ')})`);
        },
        cerrar: () => corte.abort(),
      };
    },
    // Lo apaga como el botón «Apagar», que guarda lo pendiente (en Windows, kill() corta sin guardar); con
    // deGolpe, o si no se apaga en 5 s, lo mata. La carpeta de datos queda para volver a abrirla.
    async parar({ deGolpe = false } = {}) {
      if (proceso.exitCode !== null || proceso.signalCode) return;
      const fin = new Promise((ok) => { proceso.on('exit', () => ok(true)); });
      if (!deGolpe) {
        try { await m.accion(`${await m.entrar()}; manna-arranque=${clave}`, 'system.shutdown'); } catch { /* se cerró antes de contestar */ }
        if (await Promise.race([fin, sleep(5000).then(() => false)])) return;
      }
      proceso.kill();
      await fin;
    },
  };
  return m;
}
