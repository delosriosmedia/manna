// Medidas automáticas de la fase E1 en un Mac (docs/plan-escritorio-rust.md, secciones 9 y 13): arranque y memoria
// de Manna web, de la app de prueba y del servidor de juguete; las vistas hijas al cambiar el tamaño; una descarga;
// y si queda algún proceso a los 5 s de cerrar o matar la app. Desechable, como todo prueba-e1/.
// Uso: node prueba-e1/medir.mjs [web] [app] [navegador] [compartir] [pestanas] [juguete]   (sin nada, todo; se corta solo a los 8 min)
//      node prueba-e1/medir.mjs memoria   (la memoria de la app que está abierta)
// Antes: compilar la app (SESION-MANUAL.md, «Compilar»). Usa el puerto 8123 (Manna web; otro con MANNA_E1_PUERTO) y el 8127 (juguete).
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { deadline, killOnExit, sleep, startChrome } from '../scripts/lib/chrome.mjs';

const RAIZ = path.resolve(import.meta.dirname, '..');
// Con MANNA_E1_APP se mide otra copia (la de target-b, con otro identificador para no tocar las sesiones del dueño)
// y con MANNA_E1_PUERTO, otro puerto para su Manna web.
const APP_BUNDLE = process.env.MANNA_E1_APP || path.join(RAIZ, 'prueba-e1/target/release/bundle/macos/Manna E1.app');
const PUERTO = process.env.MANNA_E1_PUERTO || '8123';
// Con MANNA_E1_WEB, la app abre una copia de Manna web que no esté en Documentos: si Node lee esa carpeta, macOS le
// pide permiso a la app, y lo vuelve a pedir con cada compilación (la firma propia cambia).
const WEB = process.env.MANNA_E1_WEB ? ['--env', `MANNA_WEB=${process.env.MANNA_E1_WEB}`] : [];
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
// La abre con open, como un clic en el Finder: así la app es su propio «proceso responsable» y sus procesos de
// WebKit se le pueden atribuir. Habla con el guion por un FIFO (entrada) y un archivo (salida).
async function abrirApp({ pestana, args = [] } = {}) {
  const base = temporal('app');
  const fifo = path.join(base, 'entrada');
  const salida = path.join(base, 'salida.txt');
  execFileSync('mkfifo', [fifo]);
  fs.writeFileSync(salida, '');
  const entrada = fs.createWriteStream(fifo);
  const todos = ['--sin-foco', '--proyeccion-aqui', ...(pestana ? ['--pestana', pestana] : []), ...args];
  const t0 = performance.now();
  execFileSync('open', ['-n', APP_BUNDLE, '--stdin', fifo, '--stdout', salida, '--stderr', salida, '--env', `MANNA_E1_BASE=${base}`, '--env', `PORT=${PUERTO}`, ...WEB, '--args', ...todos]);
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
  const a = {
    base, marcas, t0,
    marca: (nombre, trozo = '') => marcas.find((m) => m.nombre === nombre && m.extra.includes(trozo)),
    esperar: (nombre, ms, trozo = '', desde = 0) => hasta(async () => marcas.slice(desde).find((m) => m.nombre === nombre && m.extra.includes(trozo)), ms, `la marca ${nombre} ${trozo}`),
    orden: (linea) => entrada.write(`${linea}\n`),
    // Las vistas que se ven: su tamaño, si están visibles, desde cuándo está cargada su página y la dirección de la tira.
    async medir() {
      const antes = marcas.length;
      a.orden('medir');
      await hasta(async () => marcas.slice(antes).filter((m) => m.nombre === 'vista').length >= 3, 5000, 'las medidas de las vistas');
      await sleep(100);
      return Object.fromEntries(marcas.slice(antes).filter((m) => m.nombre === 'vista').map((m) => {
        const q = new URLSearchParams(m.extra);
        return [q.get('n'), Object.fromEntries([...q].map(([k, v]) => [k, /^\d+$/.test(v) ? Number(v) : v]))];
      }));
    },
  };
  try {
    await a.esperar('manna_web_lanzada', 15_000);
    a.pid = Number(/app_pid=(\d+)/.exec(a.marca('manna_web_lanzada').extra)[1]);
    await a.esperar('cargada', 15_000, 'vista=control url=tauri');
    a.ventana = a.marca('cargada', 'vista=control url=tauri').t;
    await a.esperar('control_usable', 60_000);
    a.control = a.marca('control_usable').t;
    a.puerto = a.marca('manna_web_puerto')?.t;
  } catch (e) {
    a.cerrar('matar');
    throw e;
  }
  // Cerrar o matar, y a los 5 s mirar si queda algo suyo (punto 8).
  a.cerrar = async (fin = 'cerrar') => {
    const nodos = descendientes(a.pid);
    const webkit = webkitDe(a.pid);
    if (fin === 'cerrar') a.orden('cerrar');
    else process.kill(a.pid, 'SIGKILL');
    await sleep(5000);
    clearInterval(lector);
    entrada.destroy();
    const quedan = [a.pid, ...nodos, ...webkit].filter(vivo);
    if (vivo(a.pid)) process.kill(a.pid, 'SIGKILL');
    return quedan;
  };
  a.memoria = () => {
    const nodos = descendientes(a.pid);
    const webkit = webkitDe(a.pid);
    return { app: huella(a.pid), vistas: suma(webkit), procesosWebKit: webkit.length, node: suma(nodos), procesosNode: nodos.length, webkit };
  };
  return a;
}

async function app({ fin, pestana }) {
  const a = await abrirApp({ pestana });
  try {
    const r = { base: a.base, ventana: a.ventana, control: a.control, puerto: a.puerto };
    if (pestana) {
      a.orden('modo navegador');
      await a.esperar('descarga_terminada', 15_000);
      r.descarga = a.marca('descarga_terminada').extra;
    }
    await sleep(REPOSO);
    const m = a.memoria();
    Object.assign(r, { memoriaApp: m.app, memoriaVistas: m.vistas, procesosWebKit: m.procesosWebKit, memoriaNode: m.node, procesosNode: m.procesosNode });
    r.quedan = await a.cerrar(fin);
    return r;
  } catch (e) {
    await a.cerrar('matar');
    throw e;
  }
}

// Páginas de prueba en este equipo: dos con colores fijos (para comprobar lo que llega a la proyección), una que se
// descarga, como un PowerPoint que llega de una página.
function servirPruebas() {
  const cuerpo = Buffer.alloc(200_000, 7);
  const pagina = (titulo, fondo) => `<!doctype html><meta charset="utf-8"><title>${titulo}</title><style>html,body{margin:0;height:100%;background:${fondo}}div{height:8px;background:#00ff00}</style><div></div>`;
  const srv = http.createServer((q, s) => {
    if (q.url === '/prueba.pptx') return s.writeHead(200, { 'content-type': 'application/octet-stream', 'content-disposition': 'attachment; filename="prueba.pptx"', 'content-length': cuerpo.length }).end(cuerpo);
    s.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(q.url === '/b' ? pagina('Página B', '#0000ff') : pagina('Página A', '#ff0000'));
  });
  return new Promise((r) => srv.listen(0, '127.0.0.1', () => r({ srv, url: (p) => `http://127.0.0.1:${srv.address().port}${p}`, tam: cuerpo.length })));
}

// Manna web de la app, por su API, con la sesión del equipo principal (como la tira).
async function mannaApi() {
  const base = `http://127.0.0.1:${PUERTO}`;
  const r = await fetch(`${base}/api/session`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ role: 'control' }) });
  const galleta = (r.headers.getSetCookie?.() || []).map((c) => c.split(';')[0]).join('; ');
  const pedir = async (ruta, cuerpo) => {
    const x = await fetch(`${base}${ruta}`, { method: cuerpo ? 'POST' : 'GET', headers: { 'content-type': 'application/json', cookie: galleta }, body: cuerpo && JSON.stringify(cuerpo) });
    return x.json();
  };
  return { accion: (type, payload) => pedir('/api/action', { type, payload }), estado: () => pedir('/api/state') };
}

// CPU (%) de unos procesos, un rato: la última muestra de top.
function cpu(pids, segundos = 10) {
  const salida = execFileSync('top', ['-l', '2', '-s', String(segundos), '-stats', 'pid,cpu', ...pids.flatMap((p) => ['-pid', String(p)])], { encoding: 'utf8' });
  const ultima = salida.slice(salida.lastIndexOf('PID'));
  return Object.fromEntries(ultima.split('\n').slice(1).map((l) => l.trim().split(/\s+/)).filter((c) => c.length === 2).map(([p, c]) => [Number(p), Number(c)]));
}
const pidDe = (nombre) => { try { return Number(execFileSync('pgrep', ['-x', nombre], { encoding: 'utf8' }).trim().split('\n')[0]) || null; } catch { return null; } };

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
  await libre(PUERTO);
  const veces = [];
  paso = 'app, vez 1 (cerrar)';
  veces.push(await app({ fin: 'cerrar' }));
  paso = 'app, vez 2 (matar)';
  veces.push(await app({ fin: 'matar' }));
  paso = 'app, vez 3 (descarga y cerrar)';
  const d = await servirPruebas();
  veces.push(await app({ fin: 'cerrar', pestana: d.url('/prueba.pptx') }));
  d.srv.close();
  const archivo = path.join(veces[2].base, 'descargas', 'prueba.pptx');
  const llego = fs.existsSync(archivo) && fs.statSync(archivo).size === d.tam;
  console.log(`\nApp de prueba (${VECES} veces, mediana): ventana visible ${ms(mediana(veces.map((v) => v.ventana)))} · puerto de Manna web ${ms(mediana(veces.map((v) => v.puerto)))} · control usable ${ms(mediana(veces.map((v) => v.control)))}`);
  console.log(`  cada vez (ventana / puerto / control): ${veces.map((v) => `${ms(v.ventana)} / ${ms(v.puerto)} / ${ms(v.control)}`).join(' · ')}`);
  for (const [i, v] of veces.slice(0, 2).entries()) {
    console.log(`  memoria en reposo, vez ${i + 1}: app ${MB(v.memoriaApp)} MB · vistas (WebKit, ${v.procesosWebKit} procesos) ${MB(v.memoriaVistas)} MB · Manna web de andamio (${v.procesosNode} procesos de Node) ${MB(v.memoriaNode)} MB`);
  }
  console.log(`  descarga: ${veces[2].descarga} → ${llego ? 'llegó a su carpeta, completa' : 'NO llegó'}`);
  const quedan = veces.flatMap((v) => v.quedan);
  console.log(`  a los 5 s de cerrar: ${veces[0].quedan.length} procesos · de matar: ${veces[1].quedan.length} · de cerrar (vez 3): ${veces[2].quedan.length}${quedan.length ? ` (pid ${quedan.join(', ')})` : ''}`);
  // Una vez lenta guarda su registro (el de la app y el de Manna web) para ver por qué.
  for (const v of veces) if (v.control > 10_000) console.log(`  registro de la vez lenta: ${path.join(v.base, 'salida.txt')}`); else fs.rmSync(v.base, { recursive: true, force: true });
}

// El navegador entero (decisión 86): el paso entre control y navegador, las pestañas vivas, la dirección, la
// descarga con su nombre, y los mandos de la tira contra Manna web.
if (toca('navegador')) {
  await libre(PUERTO);
  const d = await servirPruebas();
  paso = 'navegador: abrir';
  const a = await abrirApp({ pestana: d.url('/a') });
  const bien = [];
  const comprobar = (que, ok, detalle = '') => { bien.push(ok); console.log(`  ${ok ? '✔' : '✖'} ${que}${detalle ? ` (${detalle})` : ''}`); };
  try {
    console.log('\nNavegador entero:');
    let v = await a.medir();
    comprobar('con el control: el control ocupa todo debajo de la tira', v.control.w === 1280 && v.control.h === 762 && v.tira.h === 38, `control ${v.control.w}x${v.control.h}, tira ${v.tira.w}x${v.tira.h}`);
    paso = 'navegador: botón';
    let n = a.marcas.length;
    a.orden('clic b-navegador');
    await a.esperar('modo', 5000, 'navegador', n);
    await sleep(300);
    v = await a.medir();
    comprobar('el botón «Navegador» lo pone delante, entero', v.pestana.w === 1280 && v.pestana.h === 724 && v.tira.h === 76 && v.control.visible === 'false', `pestaña ${v.pestana.w}x${v.pestana.h}, tira ${v.tira.w}x${v.tira.h}, control oculto`);
    comprobar('la barra muestra la dirección de la página', v.tira.dir === d.url('/a'), v.tira.dir);
    paso = 'navegador: atajo';
    n = a.marcas.length;
    a.orden('tecla');
    await a.esperar('modo', 5000, 'control', n);
    n = a.marcas.length;
    a.orden('tecla');
    await a.esperar('modo', 5000, 'navegador', n);
    comprobar('el atajo Cmd+Mayús+M pasa al control y vuelve (por la tira)', true);
    paso = 'navegador: pestañas';
    n = a.marcas.length;
    a.orden(`pestana ${d.url('/b')}`);
    await a.esperar('cargada', 10_000, '/b', n);
    await sleep(2500);
    a.orden('orden pestana?i=0');
    await sleep(500);
    v = await a.medir();
    comprobar('al volver a la primera pestaña sigue donde estaba, sin recargar', v.pestana.p === '/a' && v.pestana.desde > 3000, `su página se cargó hace ${v.pestana.desde} ms`);
    comprobar('y la barra muestra su dirección', v.tira.dir === d.url('/a'), v.tira.dir);
    paso = 'navegador: descarga';
    n = a.marcas.length;
    a.orden(`abrir ${d.url('/prueba.pptx')}`);
    await a.esperar('descarga_terminada', 15_000, '', n);
    await sleep(300);
    v = await a.medir();
    const archivo = path.join(a.base, 'descargas', 'prueba.pptx');
    comprobar('la descarga llega a su carpeta y la barra dice su nombre', fs.existsSync(archivo) && fs.statSync(archivo).size === d.tam && v.tira.aviso === 'Descargado: prueba.pptx', v.tira.aviso);

    // Los mandos de la tira mueven la proyección: un versículo al aire, Siguiente, Anterior, Negro y Solo fondo.
    paso = 'navegador: mandos';
    const manna = await mannaApi();
    const { bible } = await manna.estado();
    const version = bible.versions[0]?.id;
    const mostrado = await manna.accion('projection.show', { kind: 'verses', data: { versionId: version, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } } });
    if (mostrado?.error) console.log(`  (al poner un versículo al aire: ${mostrado.error}; versión ${version})`);
    await sleep(500);
    const aire = async () => (await manna.estado()).projection;
    const titulo = async () => { const i = (await aire()).item; return i && (i.reference || i.title); };
    const antes = await titulo();
    a.orden('clic siguiente');
    await sleep(800);
    const despues = await titulo();
    comprobar('«Siguiente» de la tira pasa al versículo siguiente', Boolean(antes) && despues !== antes, `${antes} → ${despues}`);
    a.orden('clic anterior');
    await sleep(800);
    comprobar('«Anterior» vuelve', Boolean(antes) && (await titulo()) === antes, await titulo());
    a.orden('clic negro');
    await sleep(800);
    comprobar('«Negro» pone la proyección en negro', (await aire()).mode === 'black');
    a.orden('clic fondo');
    await sleep(800);
    comprobar('«Solo fondo» deja solo el fondo', (await aire()).mode === 'clear');
    a.orden('clic fondo');
    await sleep(800);
    comprobar('y otra vez lo vuelve a mostrar', (await aire()).mode === 'live');
  } finally {
    const quedan = await a.cerrar('cerrar');
    console.log(`  a los 5 s de cerrar quedan ${quedan.length} procesos`);
    d.srv.close();
    if (bien.every(Boolean)) fs.rmSync(a.base, { recursive: true, force: true }); else console.log(`  registro: ${path.join(a.base, 'salida.txt')}`);
  }
}

// Compartir la pestaña de delante (decisión 86): lo que llega a la proyección, cuadros por segundo, retraso,
// procesador y permisos, con un video de YouTube corriendo (sin sonido).
const YOUTUBE = 'https://www.youtube.com/watch?v=aqz-KE-bpKQ';
if (toca('compartir')) {
  await libre(PUERTO);
  const d = await servirPruebas();
  paso = 'compartir: abrir';
  // --medir-tapada: el dueño usa el Mac con otra app a pantalla completa y esta ventana queda tapada; sin eso WebKit
  // no pinta la pestaña y no hay nada que capturar (ver RESULTADOS.md). También deja la pestaña sin sonido.
  const a = await abrirApp({ pestana: d.url('/a'), args: ['--medir-tapada'] });
  try {
    console.log('\nCompartir una pestaña:');
    a.orden('modo navegador');
    await a.esperar('modo', 5000, 'navegador');
    await sleep(1000);
    paso = 'compartir: empezar';
    a.orden('clic compartir');
    await a.esperar('compartir_estado', 10_000, 'on').catch(async (e) => { throw new Error(`${e.message}; la tira dice: «${(await a.medir()).tira.aviso}»`); });
    await a.esperar('compartir_muestra', 20_000);
    console.log(`  ${a.marca('permiso_grabar_pantalla')?.extra} · primer cuadro: ${a.marca('compartir_muestra').extra} (arriba debe ser #00ff00 y el centro #ff0000) · errores: ${a.marcas.filter((m) => m.nombre === 'compartir_error').map((m) => m.extra).join('; ') || 'ninguno'}`);
    paso = 'compartir: video';
    const n0 = a.marcas.length;
    a.orden(`abrir ${YOUTUBE}`);
    await sleep(15_000);
    const video = async () => { a.orden('medir'); await sleep(600); return [...a.marcas].reverse().find((m) => m.nombre === 'vista' && m.extra.startsWith('n=pestana'))?.extra.match(/video=([^&]*)/)?.[1]; };
    console.log(`  el video: ${decodeURIComponent(await video() || '?')}`);
    const n1 = a.marcas.length;
    const webkit = webkitDe(a.pid);
    const [ws, rp] = [pidDe('WindowServer'), pidDe('replayd')];
    const sistema = [ws, rp].filter(Boolean);
    const conCompartir = cpu([a.pid, ...webkit, ...sistema], 20);
    await sleep(200); // el lector de marcas no corre mientras top bloquea
    const cuadros = a.marcas.slice(n1).filter((m) => m.nombre === 'compartir_cuadros').map((m) => m.extra);
    console.log(`  compartiendo: ${cuadros.join(' · ')}`);
    const suma = (c, ps) => ps.reduce((s, p) => s + (c[p] || 0), 0).toFixed(1);
    console.log(`  procesador compartiendo (20 s): app ${suma(conCompartir, [a.pid])} % · WebKit ${suma(conCompartir, webkit)} % · WindowServer ${suma(conCompartir, [ws])} % · replayd ${suma(conCompartir, [rp])} %`);
    // Negro con la pestaña compartida: la capa se oculta y la proyección queda en negro; otra vez, vuelve.
    let n = a.marcas.length;
    a.orden('clic negro');
    await a.esperar('compartir_estado', 5000, 'oculto', n);
    n = a.marcas.length;
    a.orden('clic negro');
    await a.esperar('compartir_estado', 5000, 'on', n);
    console.log('  ✔ «Negro» oculta lo compartido y al quitarlo vuelve');
    a.orden('clic compartir');
    await a.esperar('compartir_paro', 10_000, '', n0);
    console.log(`  el video sigue: ${decodeURIComponent(await video() || '?')}`);
    const sinCompartir = cpu([a.pid, ...webkit, ...sistema], 20);
    console.log(`  procesador sin compartir, el mismo video (20 s): app ${suma(sinCompartir, [a.pid])} % · WebKit ${suma(sinCompartir, webkit)} % · WindowServer ${suma(sinCompartir, [ws])} % · replayd ${suma(sinCompartir, [rp])} %`);
  } finally {
    const quedan = await a.cerrar('cerrar');
    console.log(`  a los 5 s de cerrar quedan ${quedan.length} procesos · registro: ${path.join(a.base, 'salida.txt')}`);
    d.srv.close();
  }
}

// Cuánto suma cada pestaña viva: WhatsApp, YouTube y Drive, una tras otra (sin sesión en esta copia).
if (toca('pestanas')) {
  await libre(PUERTO);
  paso = 'pestañas: abrir';
  const a = await abrirApp({ args: ['--ua-safari', '--medir-tapada'] });
  try {
    console.log('\nMemoria por pestaña (WebKit de la app, con el control, la tira y la proyección):');
    a.orden('modo navegador');
    await sleep(REPOSO);
    let antes = a.memoria();
    console.log(`  con la página de inicio: ${MB(antes.vistas)} MB (${antes.procesosWebKit} procesos)`);
    for (const url of ['https://web.whatsapp.com', 'https://www.youtube.com', 'https://drive.google.com']) {
      paso = `pestañas: ${url}`;
      a.orden(`pestana ${url}`);
      await sleep(20_000);
      const m = a.memoria();
      console.log(`  + ${url}: ${MB(m.vistas)} MB (+${MB(m.vistas - antes.vistas)} MB, ${m.procesosWebKit} procesos)`);
      antes = m;
    }
  } finally {
    const quedan = await a.cerrar('cerrar');
    console.log(`  a los 5 s de cerrar quedan ${quedan.length} procesos`);
    fs.rmSync(a.base, { recursive: true, force: true });
  }
}
// La memoria de la app que está abierta (la del dueño, con sus sesiones): se busca una vez por su nombre.
if (pedido.includes('memoria')) {
  const pid = Number(execFileSync('pgrep', ['-n', '-f', 'Manna E1.app/Contents/MacOS/manna-e1'], { encoding: 'utf8' }).trim());
  // Abierta desde la Terminal, su WebKit se le cuenta a la Terminal: entonces se cuenta el de la Terminal.
  const responsable = Number(execFileSync(PYTHON, ['-I', '-c', 'import ctypes,sys\nf=ctypes.CDLL(None).responsibility_get_pid_responsible_for_pid\nprint(f(int(sys.argv[1])))', String(pid)], { encoding: 'utf8' }).trim());
  const webkit = webkitDe(responsable);
  const nodos = descendientes(pid);
  console.log(`App abierta (pid ${pid}${responsable !== pid ? `, WebKit contado por su responsable ${responsable}` : ''}): app ${MB(huella(pid))} MB · WebKit ${MB(suma(webkit))} MB (${webkit.length} procesos) · Manna web de andamio ${MB(suma(nodos))} MB`);
}
if (toca('juguete')) {
  await libre(8127);
  const veces = [];
  for (let i = 1; i <= VECES; i += 1) { paso = `juguete, vez ${i}`; veces.push(await juguete()); }
  console.log(`\nServidor de juguete (${VECES} veces, mediana): listo ${ms(mediana(veces.map((v) => v.listo)))} · memoria ${MB(veces.at(-1).memoria)} MB · orden → evento, percentil 95: ${veces.at(-1).vuelta95.toFixed(2)} ms`);
}
process.exit(0);
