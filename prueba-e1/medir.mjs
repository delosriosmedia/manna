// Medidas automáticas de la fase E1 en un Mac (docs/plan-escritorio-rust.md, secciones 9 y 13): arranque y memoria
// de Manna web, de la app de prueba y del servidor de juguete; las vistas hijas al cambiar el tamaño; una descarga;
// y si queda algún proceso a los 5 s de cerrar o matar la app. Desechable, como todo prueba-e1/.
// Uso: node prueba-e1/medir.mjs [web] [app] [juguete]   (sin nada, todo; se corta solo a los 8 min)
// Antes: compilar la app (SESION-MANUAL.md, «Compilar»). Usa el puerto 8123 (Manna web) y el 8127 (juguete).
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { deadline, killOnExit, sleep, startChrome } from '../scripts/lib/chrome.mjs';

const RAIZ = path.resolve(import.meta.dirname, '..');
const APP_BUNDLE = path.join(RAIZ, 'prueba-e1/target/release/bundle/macos/Manna E1.app');
const JUGUETE = path.join(RAIZ, 'prueba-e1/target/release/manna-juguete');
const PYTHON = '/opt/homebrew/bin/python3';
const REPOSO = 10_000; // memoria «en reposo»: 10 s después de que el control es usable
const VECES = 3;
const pedido = process.argv.slice(2);
const toca = (n) => !pedido.length || pedido.includes(n);
let paso = 'empezando';
deadline(8, 'medir.mjs', () => paso);

const MB = (b) => Math.round(b / 1048576);
const mediana = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const temporal = (n) => fs.mkdtempSync(path.join(os.tmpdir(), `manna-e1-${n}-`));
const vivo = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };

async function hasta(fn, ms, que) {
  const fin = Date.now() + ms;
  while (Date.now() < fin) {
    if (await fn().catch(() => false)) return;
    await sleep(25);
  }
  throw new Error(`no llegó en ${ms / 1000} s: ${que}`);
}
const responde = (url) => fetch(url, { signal: AbortSignal.timeout(500) }).then((r) => r.ok);

// Memoria como la cuenta el Monitor de Actividad (phys_footprint), en bytes; 0 si el proceso ya no está.
function huella(pid) {
  try { return Number(/phys_footprint: (\d+) B/.exec(execFileSync('footprint', ['-f', 'bytes', String(pid)], { encoding: 'utf8' }))[1]); } catch { return 0; }
}
const suma = (pids) => pids.reduce((s, p) => s + huella(p), 0);
function descendientes(raiz) {
  const filas = execFileSync('ps', ['-axo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number));
  const todos = [];
  for (let nuevos = [raiz]; nuevos.length;) {
    nuevos = filas.filter(([, ppid]) => nuevos.includes(ppid)).map(([pid]) => pid);
    todos.push(...nuevos);
  }
  return todos;
}
// Los procesos de WebKit cuelgan de launchd: se atribuyen a la app por su «proceso responsable», como hace el sistema.
function webkitDe(pid) {
  const candidatos = execFileSync('ps', ['-axo', 'pid=,comm='], { encoding: 'utf8' }).split('\n').filter((l) => l.includes('com.apple.WebKit')).map((l) => l.trim().split(/\s+/)[0]);
  const py = 'import ctypes,sys\nf=ctypes.CDLL(None).responsibility_get_pid_responsible_for_pid\nf.restype=ctypes.c_int;f.argtypes=[ctypes.c_int]\nprint(" ".join(p for p in sys.argv[2:] if f(int(p))==int(sys.argv[1])))';
  return execFileSync(PYTHON, ['-I', '-c', py, String(pid), ...candidatos], { encoding: 'utf8' }).trim().split(/\s+/).filter(Boolean).map(Number);
}

async function libre(puerto) {
  if (await responde(`http://127.0.0.1:${puerto}/`).catch(() => false)) throw new Error(`el puerto ${puerto} está ocupado: cierra la demostración u otra prueba`);
}

// ── Manna web: Node más un Chrome sin ventana (perfil temporal, no el del dueño) con /control y /proyeccion ──
async function mannaWeb() {
  const base = temporal('web');
  const env = { ...process.env, MANNA_NAME: 'manna-prueba', MANNA_NO_OPEN: '1', MANNA_SIN_VENTANA: '1', PORT: '8123', MANNA_DATA: path.join(base, 'datos'), MANNA_HIMNARIO: path.join(base, 'himnario') };
  const t0 = performance.now();
  const server = killOnExit(spawn(process.execPath, ['server/index.js'], { cwd: RAIZ, env, stdio: 'ignore' }));
  const chrome = await startChrome();
  try {
    await hasta(() => responde('http://127.0.0.1:8123/api/ping'), 60_000, 'el puerto de Manna web');
    const puerto = performance.now() - t0;
    await chrome.send('Page.navigate', { url: 'http://127.0.0.1:8123/control' });
    await hasta(() => chrome.evaluate("!!document.querySelector('.dock-item')"), 30_000, 'el dock del control');
    const control = performance.now() - t0;
    await chrome.send('Target.createTarget', { url: 'http://127.0.0.1:8123/proyeccion' });
    await sleep(REPOSO);
    const chromes = descendientes(process.pid).filter((p) => p !== server.pid && !descendientes(server.pid).includes(p));
    return { puerto, control, servidor: suma([server.pid, ...descendientes(server.pid)]), navegador: suma(chromes), procesosNavegador: chromes.length };
  } finally {
    chrome.close();
    server.kill('SIGTERM');
    await new Promise((r) => { if (server.exitCode !== null) r(); else server.once('exit', r); });
    fs.rmSync(base, { recursive: true, force: true });
  }
}

// ── La app de prueba ──
async function app({ fin, pestana, medirVistas }) {
  const base = temporal('app');
  // Se abre con open, como un clic en el Finder: así la app es su propio «proceso responsable» y sus procesos de
  // WebKit se le pueden atribuir. Habla con el guion por un FIFO (entrada) y un archivo (salida).
  const fifo = path.join(base, 'entrada');
  const salida = path.join(base, 'salida.txt');
  execFileSync('mkfifo', [fifo]);
  fs.writeFileSync(salida, '');
  const entrada = fs.createWriteStream(fifo);
  const args = ['--sin-foco', '--proyeccion-aqui', ...(pestana ? ['--pestana', pestana] : [])];
  const t0 = performance.now();
  execFileSync('open', ['-n', APP_BUNDLE, '--stdin', fifo, '--stdout', salida, '--stderr', salida, '--env', `MANNA_E1_BASE=${base}`, '--args', ...args]);
  const marcas = [];
  let leidas = 0;
  const lector = setInterval(() => {
    const lineas = fs.readFileSync(salida, 'utf8').split('\n').slice(0, -1);
    for (const l of lineas.slice(leidas)) {
      const m = /^E1 (\S+) ms=(\d+) ?(.*)$/.exec(l);
      if (m) marcas.push({ nombre: m[1], t: performance.now() - t0, extra: m[3] });
    }
    leidas = lineas.length;
  }, 10);
  const marca = (nombre, trozo = '') => marcas.find((m) => m.nombre === nombre && m.extra.includes(trozo));
  const esperar = (nombre, ms, trozo) => hasta(async () => marca(nombre, trozo), ms, `la marca ${nombre}`);
  const r = { base };
  let pid;
  try {
    await esperar('manna_web_lanzada', 15_000);
    pid = Number(/app_pid=(\d+)/.exec(marca('manna_web_lanzada').extra)[1]);
    await esperar('cargada', 15_000, 'vista=control url=tauri');
    r.ventana = marca('cargada', 'vista=control url=tauri').t;
    await esperar('control_usable', 60_000);
    r.control = marca('control_usable').t;
    r.puerto = marca('manna_web_puerto')?.t;
    if (medirVistas) {
      r.vistas = [];
      for (const [an, al] of [[1280, 800], [1000, 700], [1440, 900]]) {
        if (an !== 1280) { entrada.write(`tamano ${an} ${al}\n`); await sleep(800); }
        const antes = marcas.length;
        entrada.write('medir\n');
        await hasta(async () => marcas.slice(antes).filter((m) => m.nombre === 'vista').length === 3, 5000, 'las medidas de las vistas');
        const vistas = Object.fromEntries(marcas.slice(antes).filter((m) => m.nombre === 'vista').map((m) => { const q = new URLSearchParams(m.extra); return [q.get('n'), { w: +q.get('w'), h: +q.get('h'), p: q.get('p') }]; }));
        const ancho = Math.round(an * 0.55);
        const bien = vistas.control.w === ancho && vistas.control.h === al && vistas.barra.w === an - ancho && vistas.barra.h === 40 && vistas.pestana.w === an - ancho && vistas.pestana.h === al - 40 && vistas.control.p === '/control';
        const medida = (v) => `${vistas[v].w}x${vistas[v].h}`;
        r.vistas.push({ ventana: `${an}x${al}`, control: medida('control'), barra: medida('barra'), pestana: medida('pestana'), bien, geometria: marcas.slice(antes).find((m) => m.nombre === 'ventana')?.extra });
      }
    }
    if (pestana) {
      await esperar('descarga_terminada', 15_000);
      r.descarga = marca('descarga_terminada').extra;
    }
    await sleep(REPOSO);
    const nodos = descendientes(pid);
    const webkit = webkitDe(pid);
    r.memoriaApp = huella(pid);
    r.memoriaVistas = suma(webkit);
    r.procesosWebKit = webkit.length;
    r.memoriaNode = suma(nodos);
    r.procesosNode = nodos.length;
    // Cerrar o matar, y a los 5 s mirar si queda algo suyo (punto 8).
    if (fin === 'cerrar') entrada.write('cerrar\n');
    else process.kill(pid, 'SIGKILL');
    await sleep(5000);
    r.quedan = [pid, ...nodos, ...webkit].filter(vivo);
    return r;
  } finally {
    clearInterval(lector);
    entrada.destroy();
    if (pid && vivo(pid)) process.kill(pid, 'SIGKILL');
  }
}

// ── El servidor de juguete ──
async function juguete() {
  const t0 = performance.now();
  const hijo = killOnExit(spawn(JUGUETE, [], { env: { ...process.env, PORT: '8127', MANNA_WEB: RAIZ }, stdio: 'ignore' }));
  try {
    await hasta(() => responde('http://127.0.0.1:8127/control.html'), 10_000, 'el juguete');
    const listo = performance.now() - t0;
    // El flujo de eventos y la orden: cada orden vuelve como «patch» por el flujo.
    const flujo = (await fetch('http://127.0.0.1:8127/api/events')).body.getReader();
    let texto = '';
    const leerHasta = async (trozo) => { while (!texto.includes(trozo)) texto += new TextDecoder().decode((await flujo.read()).value); texto = texto.slice(texto.indexOf(trozo) + trozo.length); };
    await leerHasta('event: state');
    const vueltas = [];
    for (let i = 0; i < 50; i += 1) {
      const t = performance.now();
      await fetch('http://127.0.0.1:8127/api/action', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ type: 'projection.step', payload: { delta: 1 } }) });
      await leerHasta('event: patch');
      vueltas.push(performance.now() - t);
    }
    await sleep(1000);
    flujo.cancel();
    return { listo, memoria: huella(hijo.pid), vuelta95: [...vueltas].sort((a, b) => a - b)[Math.ceil(vueltas.length * 0.95) - 1] };
  } finally {
    hijo.kill();
  }
}

// Un archivo que se descarga, como un PowerPoint que llega de una página.
function servirDescarga() {
  const cuerpo = Buffer.alloc(200_000, 7);
  const srv = http.createServer((q, s) => s.writeHead(200, { 'content-type': 'application/octet-stream', 'content-disposition': 'attachment; filename="prueba.pptx"', 'content-length': cuerpo.length }).end(cuerpo));
  return new Promise((r) => srv.listen(0, '127.0.0.1', () => r({ srv, url: `http://127.0.0.1:${srv.address().port}/prueba.pptx`, tam: cuerpo.length })));
}

const ms = (x) => `${Math.round(x)} ms`;
if (toca('web')) {
  await libre(8123);
  const veces = [];
  for (let i = 1; i <= VECES; i += 1) { paso = `Manna web, vez ${i}`; veces.push(await mannaWeb()); }
  const u = veces.at(-1);
  console.log(`\nManna web (${VECES} veces, mediana): puerto abierto ${ms(mediana(veces.map((v) => v.puerto)))} · control usable ${ms(mediana(veces.map((v) => v.control)))}`);
  console.log(`  cada vez: ${veces.map((v) => `${ms(v.puerto)} / ${ms(v.control)}`).join(' · ')}`);
  console.log(`  memoria en reposo (última vez): servidor ${MB(u.servidor)} MB · Chrome sin ventana con control y proyección ${MB(u.navegador)} MB (${u.procesosNavegador} procesos) · total ${MB(u.servidor + u.navegador)} MB`);
}
if (toca('app')) {
  if (!fs.existsSync(APP_BUNDLE)) throw new Error(`falta la app compilada: ${APP_BUNDLE}`);
  await libre(8123);
  const veces = [];
  paso = 'app, vez 1 (vistas y cerrar)';
  veces.push(await app({ fin: 'cerrar', medirVistas: true }));
  paso = 'app, vez 2 (matar)';
  veces.push(await app({ fin: 'matar' }));
  paso = 'app, vez 3 (descarga y cerrar)';
  const d = await servirDescarga();
  veces.push(await app({ fin: 'cerrar', pestana: d.url }));
  d.srv.close();
  const archivo = path.join(veces[2].base, 'descargas', 'prueba.pptx');
  const llego = fs.existsSync(archivo) && fs.statSync(archivo).size === d.tam;
  console.log(`\nApp de prueba (${VECES} veces, mediana): ventana visible ${ms(mediana(veces.map((v) => v.ventana)))} · puerto de Manna web ${ms(mediana(veces.map((v) => v.puerto)))} · control usable ${ms(mediana(veces.map((v) => v.control)))}`);
  console.log(`  cada vez (ventana / puerto / control): ${veces.map((v) => `${ms(v.ventana)} / ${ms(v.puerto)} / ${ms(v.control)}`).join(' · ')}`);
  for (const [i, v] of veces.slice(0, 2).entries()) {
    console.log(`  memoria en reposo, vez ${i + 1}: app ${MB(v.memoriaApp)} MB · vistas (WebKit, ${v.procesosWebKit} procesos) ${MB(v.memoriaVistas)} MB · Manna web de andamio (${v.procesosNode} procesos de Node) ${MB(v.memoriaNode)} MB`);
  }
  for (const v of veces[0].vistas) console.log(`  vistas con la ventana en ${v.ventana}: control ${v.control}, barra ${v.barra}, pestaña ${v.pestana} → ${v.bien ? 'bien' : 'MAL'} (${v.geometria})`);
  console.log(`  descarga: ${veces[2].descarga} → ${llego ? 'llegó a su carpeta, completa' : 'NO llegó'}`);
  console.log(`  a los 5 s de cerrar: ${veces[0].quedan.length} procesos · de matar: ${veces[1].quedan.length} · de cerrar (vez 3): ${veces[2].quedan.length}${[...veces[0].quedan, ...veces[1].quedan, ...veces[2].quedan].length ? ` (pid ${[...veces[0].quedan, ...veces[1].quedan, ...veces[2].quedan].join(', ')})` : ''}`);
  // Una vez lenta guarda su registro (el de la app y el de Manna web) para ver por qué.
  for (const v of veces) if (v.control > 10_000) console.log(`  registro de la vez lenta: ${path.join(v.base, 'salida.txt')}`); else fs.rmSync(v.base, { recursive: true, force: true });
}
if (toca('juguete')) {
  await libre(8127);
  const veces = [];
  for (let i = 1; i <= VECES; i += 1) { paso = `juguete, vez ${i}`; veces.push(await juguete()); }
  console.log(`\nServidor de juguete (${VECES} veces, mediana): listo ${ms(mediana(veces.map((v) => v.listo)))} · memoria ${MB(veces.at(-1).memoria)} MB · orden → evento, percentil 95: ${veces.at(-1).vuelta95.toFixed(2)} ms`);
}
process.exit(0);
