// Pruebas de extremo a extremo en un Chrome real (sin ventana). Cubren lo que no alcanzan
// las pruebas automáticas ni un navegador integrado:
//
//   0. La revisión del equipo: avisa de los programas que faltan y de qué módulos afecta, instala
//      uno mostrando el avance y no bloquea la app; dentro, el módulo afectado también avisa.
//      La descarga sale de un servidor de mentira en este mismo equipo.
//   1. La interfaz: Biblia (búsqueda por niveles, comparar versiones, «Varios»), orden del culto (con
//      nombres propios), himnario (uno inventado: buscar por número, título y letra, cantado y pista), medios (subir imágenes, ajuste, encuadre al aire en dos pantallas; videos
//      y audios que van a la par; categorías, con el ratón y el dedo; YouTube, con un yt-dlp de mentira),
//      diapositivas (un PDF de verdad, convertido por el propio Chrome, y un PowerPoint
//      con un PowerPoint de mentira), el Presentador (pasar diapositivas, señalar con el dedo, acercar y mover, páginas web; también en 375 px), Páginas web (direcciones que se dejan mostrar y que no, y un archivo HTML encerrado que recibe las flechas desde los mandos al aire), mandos en vivo que van a la par en dos pantallas, ajustes
//      y las funciones de los oradores. También que Manna atiende por https.
//   2. Al entrar por la dirección numérica, la página pasa sola a la dirección con nombre.
//   3. El navegador pide confirmación al salir de la pestaña de control.
//   4. Con un dispositivo conectado por el nombre, el equipo principal "cambia de IP" y el
//      dispositivo reconecta solo, sin recargar y sin volver a pedir el PIN.
//   5. Lo que cierra la sesión: secciones, quitar y vaciar el orden; el aviso de que Manna se
//      actualizó estando abierto, "Reiniciar" y "Apagar".
//
// Además vigila toda la prueba: ningún botón puede responder con un aviso de error inesperado,
// no puede haber errores de JavaScript, y la interfaz tiene que haber usado, pulsando, todas las
// órdenes y direcciones del servidor (las que no se pueden pulsar aquí están en UNTOUCHED, con su motivo).
//
// Corre en tres grupos a la vez, cada uno con su servidor, su nombre en la red y su Chrome (GROUPS, abajo):
// «control» (Biblia, orden, escenario, ajustes, PIN, escuchar y salir), «biblioteca» (imágenes, videos y audios,
// diapositivas, presentador, páginas web y el paso 5) y «red» (pasos 0, 4 y 6, YouTube e himnario). Al final se
// junta lo vigilado.
//
// Uso:  node scripts/probar-chrome.mjs                 los tres grupos (menos de 3 minutos)
//       node scripts/probar-chrome.mjs biblioteca      solo los grupos nombrados
//       node scripts/probar-chrome.mjs rapido          sin los pasos 2 a 4
// Necesita Node 22 o superior (WebSocket integrado) y Chrome o Edge. No toca los datos reales:
// usa los puertos 8123, 8125, 8131 y 8133, los nombres "manna-prueba…local" y carpetas temporales de
// datos y de biblias (la Reina-Valera 1909 del repositorio y una versión de prueba de dos versículos).
import { spawn, spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { lanInterfaces } from '../server/modules/system/network.js';
import { deadline, killOnExit, sleep, startChrome } from './lib/chrome.mjs';
import { arrancar } from '../test/contrato/arnes.mjs';
import { writeFakeYtDlp } from './lib/yt-dlp-falso.mjs';
import { writeFakeCloudflared } from './lib/cloudflared-falso.mjs';
import { fakePresentation, writeFakePowerPoint } from './lib/powerpoint-falso.mjs';
import { makeImagePdf, makePdf } from './lib/pdf.mjs';
import { makeDocx } from './lib/docx.mjs';
import { makeKey } from './lib/keynote.mjs';
import { makePptx } from './lib/pptx.mjs';
import { makeFont, serveFonts } from './lib/letra.mjs';
import { writeFakeDeckCraft } from './lib/deckcraft-falso.mjs';
import { writeFakeDeckCraftWeb } from './lib/deckcraft-web-falso.mjs';
import { HYMN_FACTS, hymnTitle, seedHymnal } from './lib/himnario-falso.mjs';
import { examplePoster, makePng } from './lib/png.mjs';
import { checkContract, sourceFiles } from './lib/codigo.mjs';
import { startFakeR2 } from './lib/r2-falso.mjs';
import { startFakeGoogle } from './lib/google-falso.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const QUICK = process.argv.includes('rapido');
// Los grupos, con su puerto (separados de dos en dos: si uno está ocupado, el servidor prueba el siguiente; la
// auditoría de pantallas usa 8124, 8126 y 8128). Cada grupo es este mismo guion con MANNA_PRUEBA_GRUPO.
const GROUPS = {
  control: { port: 8123, label: 'Biblia, orden, escenario, ajustes, PIN, escuchar y salir' },
  biblioteca: { port: 8131, label: 'Imágenes, videos, diapositivas, presentador, páginas web y cierre' },
  red: { port: 8133, label: 'Revisión del equipo, YouTube, himnario, cambio de IP y la nube' },
};
const GROUP = process.env.MANNA_PRUEBA_GRUPO || null;
const inGroup = (name) => GROUP === name;
if (!GROUP) await runGroups();
const PORT = GROUPS[GROUP].port;
const NAME = GROUP === 'control' ? 'manna-prueba' : `manna-prueba-${GROUP}`;

// Lanza los grupos pedidos (todos si no se nombra ninguno), enseña lo de cada uno al terminar y junta lo vigilado:
// cada orden y dirección del servidor tuvo que usarla, pulsando, algún grupo.
async function runGroups() {
  const asked = Object.keys(GROUPS).filter((name) => process.argv.includes(name));
  const names = asked.length ? asked : Object.keys(GROUPS);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-grupos-'));
  const t0 = Date.now();
  let bad = 0;
  // Tiempo máximo: entera tarda menos de 3 min; a los 8, algo se quedó esperando. Se corta y se enseña lo último que
  // hizo cada grupo sin terminar (su salida se guarda hasta que acaba).
  const running = new Map(); // grupo -> lo que lleva escrito
  deadline(8, 'La prueba en Chrome', () => [...running].map(([name, out]) => `\n--- grupo «${name}» ---\n${Buffer.concat(out).toString().trim().split('\n').slice(-12).join('\n')}`).join(''));
  await Promise.all(names.map((name) => new Promise((resolve) => {
    const out = [];
    running.set(name, out);
    const child = killOnExit(spawn(process.execPath, [fileURLToPath(import.meta.url), ...process.argv.slice(2)], {
      cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, MANNA_PRUEBA_GRUPO: name, MANNA_PRUEBA_VIGILANCIA: path.join(dir, `${name}.json`) },
    }));
    child.stdout.on('data', (d) => out.push(d));
    child.stderr.on('data', (d) => out.push(d));
    child.on('exit', (code) => {
      running.delete(name);
      if (code !== 0) bad += 1;
      console.log(`\n===== Grupo «${name}»: ${GROUPS[name].label} (${Math.round((Date.now() - t0) / 1000)} s) =====`);
      process.stdout.write(Buffer.concat(out).toString());
      resolve();
    });
  })));
  if (names.length === Object.keys(GROUPS).length && !QUICK) {
    console.log('\nVigilancia de todos los grupos');
    const reports = names.map((name) => { try { return JSON.parse(fs.readFileSync(path.join(dir, `${name}.json`), 'utf8')); } catch { return null; } });
    if (reports.includes(null)) {
      bad += 1;
      console.log('✖ algún grupo terminó sin dejar lo que vigiló');
    } else {
      // Queda sin usar lo que no usó ningún grupo.
      const unused = (key) => reports.map((r) => r[key]).reduce((a, b) => a.filter((x) => b.includes(x)));
      for (const [key, label] of [['idle', 'la interfaz usó, pulsando, todas las órdenes del servidor'], ['quiet', 'y todas sus direcciones']]) {
        const left = unused(key);
        if (left.length) bad += 1;
        console.log(`${left.length ? '✖' : '✔'} ${label}${left.length ? ` (${left.join(', ')})` : ''}`);
      }
    }
  } else console.log('\n(Con solo algunos grupos, o en modo rápido, no se comprueba que se pulsaran todas las órdenes.)');
  fs.rmSync(dir, { recursive: true, force: true });
  console.log(bad ? `\n${bad} grupo(s) o comprobación(es) con fallos.` : '\nTodo correcto.');
  process.exit(bad ? 1 : 0);
}
const VERSION = 'reina-valera-1909';
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-chrome-'));

// Biblias de la prueba: siempre las mismas, haya las que haya en la carpeta Biblias/ de este equipo.
const bibles = path.join(tmp, 'biblias');
fs.mkdirSync(bibles);
fs.copyFileSync(path.join(ROOT, 'Contenido', 'Biblias', 'Reina Valera 1909.xmm'), path.join(bibles, 'Reina Valera 1909.xmm'));
fs.writeFileSync(path.join(bibles, 'Versión de prueba.xmm'), `<bible>
  <b n="Salmos"><c n="23"><v n="1">El Señor es mi pastor; nada me falta.</v></c></b>
  <b n="Juan"><c n="3"><v n="16">Porque tanto amó Dios al mundo, que dio a su Hijo único.</v></c></b>
</bible>`);

const ip = (await lanInterfaces())[0]?.address;
if (!ip && !QUICK) {
  console.error('Este equipo no está conectado a ninguna red: solo se puede ejecutar el modo "rapido".');
  process.exit(1);
}
const local = `http://localhost:${PORT}`;
const byIp = `http://${ip}:${PORT}`;
const byName = `http://${NAME}.local:${PORT}`;

// Con otro Manna en estos puertos (por ejemplo, el de demostración), la prueba hablaría con él
// y fallaría de formas confusas: mejor decirlo de entrada.
for (const port of [PORT, ...(inGroup('red') ? [8125] : [])]) {
  const busy = await fetch(`http://127.0.0.1:${port}/api/ping`, { signal: AbortSignal.timeout(700) }).then(() => true, () => false);
  if (busy) {
    console.error(`Ya hay un Manna abierto en el puerto ${port}. Ciérralo y vuelve a ejecutar la prueba.`);
    process.exit(1);
  }
}

// Lo que el servidor ofrece y esta prueba no puede usar pulsando, con el motivo. Todo lo demás
// tiene que usarse (ver "Vigilancia de toda la prueba", al final).
const UNTOUCHED = {
  'POST /api/nube/emparejar': 'la pide el equipo de la iglesia a su nube (cloud.pair), no la interfaz',
  'GET /api/nube/estado': 'la pide el equipo de la iglesia a su nube cada minuto, no la interfaz',
  'GET /api/nube/usuarios': 'la pide el equipo de la iglesia a su nube para traer los usuarios, no la interfaz',
  'POST /api/nube/usuarios': 'la pide el equipo de la iglesia a su nube al emparejarse, para subir los suyos; no la interfaz',
  'POST /api/nube/sincronizar': 'la pide el equipo de la iglesia a su nube para juntar órdenes, textos y favoritos; no la interfaz',
  'GET /api/nube/esperar': 'la deja hecha el equipo de la iglesia para enterarse de lo que cambia en su nube; no la interfaz',
  'GET /api/nube/contenido': 'la pide el equipo de la iglesia a su nube para bajar el himnario y las biblias; no la interfaz',
  'POST /api/nube/enlaces': 'la pide el equipo de la iglesia a su nube para bajar el himnario y las biblias; no la interfaz',
  'GET /api/nube/archivos': 'la pide el equipo de la iglesia a su nube para bajar lo subido desde casa; no la interfaz',
  'GET /api/nube/archivo': 'la pide el equipo de la iglesia a su nube para bajar lo subido desde casa; no la interfaz',
  'POST /api/nube/archivos/recibidos': 'la pide el equipo de la iglesia a su nube al recibir lo subido desde casa; no la interfaz',
  'POST /api/nube/biblioteca': 'la pide el equipo de la iglesia a su nube para subir la lista de su biblioteca; no la interfaz',
  'POST /api/nube/biblioteca/miniatura': 'la pide el equipo de la iglesia a su nube para subir las miniaturas de su biblioteca; no la interfaz',
  'GET /api/nube/super/estado': 'la pide el sitio del superadministrador a cada iglesia (super.refresh, super.add); no la interfaz',
  'POST /api/nube/super/ajustes': 'la pide el sitio del superadministrador a cada iglesia (super.set); no la interfaz',
  'POST /api/nube/super/acceso': 'la pide el sitio del superadministrador a cada iglesia (super.access); no la interfaz',
  'GET /api/nube/super/copia': 'la pide el sitio del superadministrador a cada iglesia para su copia en Drive (super.backup); no la interfaz',
  'POST /api/nube/super/restaurar': 'la pide el sitio del superadministrador a una iglesia al volver a una copia (super.restore); no la interfaz',
  'bible.rescan': 'no tiene botón: la carpeta de biblias se vigila sola',
  'projection.clear': 'no tiene botón: "Solo fondo" y "Negro" cubren su uso',
  'projection.display': 'necesita una segunda pantalla de verdad',
  'GET /api/state': 'para diagnóstico y pruebas: la interfaz recibe el estado por /api/events',
  'POST /api/action': 'es la puerta de todas las órdenes, que se cuentan una a una',
  'POST /api/events/sound': 'solo lo usa una página a la que el navegador no deja sonar, y aquí no se puede forzar; se prueba en test/medios-clips.test.js',
};

// Los videos y audios de la prueba se fabrican con ffmpeg. En un equipo sin él esa parte se salta,
// y lo que solo ella pulsa se declara como no probado.
const HAS_FFMPEG = spawnSync('ffmpeg', ['-version']).status === 0;
const sample = (name, args) => {
  const file = path.join(tmp, name);
  spawnSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args, file]);
  return file;
};
if (!HAS_FFMPEG) {
  for (const name of ['media.retry', 'media.subtitlesRemove', 'media.categoryAdd', 'media.categoryRename', 'media.categoryRemove', 'media.categoryMove', 'POST /api/media/clips', 'POST /api/media/clips/:id/thumb', 'POST /api/media/clips/:id/subtitles']) {
    UNTOUCHED[name] = 'este equipo no tiene ffmpeg para fabricar los videos de la prueba';
  }
}

// YouTube se prueba con un yt-dlp de mentira (un guion que hace el video con ffmpeg), puesto donde
// Manna guarda los programas que instala: nada sale a internet. El yt-dlp de verdad del equipo,
// si lo hay, no se usa nunca (MANNA_FALTA, más abajo).
const CAN_YOUTUBE = HAS_FFMPEG && process.platform !== 'win32';
const ytAsked = path.join(tmp, 'yt-dlp-pedido.json');
if (CAN_YOUTUBE) writeFakeYtDlp(path.join(tmp, 'data', 'herramientas'), { title: 'Saludo de la iglesia hermana', seconds: 6, log: ytAsked, pause: 600 });
else UNTOUCHED['media.youtube'] = 'el yt-dlp de mentira necesita ffmpeg y un sistema que ejecute guiones; se prueba en test/youtube.test.js';

// La conexión por internet, igual: un cloudflared de mentira (un guion que escribe lo mismo que el de
// verdad) en la carpeta de programas del servidor de prueba. Nunca se abre un túnel de verdad.
const CAN_TUNNEL = process.platform !== 'win32';
const tunnelAsked = path.join(tmp, 'cloudflared-pedido.json');
if (CAN_TUNNEL) writeFakeCloudflared(path.join(tmp, 'data', 'herramientas'), { log: tunnelAsked });
else for (const name of ['internet.set', 'internet.own']) UNTOUCHED[name] = 'el cloudflared de mentira es un guion y este sistema no los ejecuta; se prueba en test/internet.test.js';

// El himnario de la prueba es inventado (videos de colores con dos tonos, letras escritas aquí):
// no se usa el de Contenido/Himnario.
const hymnal = seedHymnal(path.join(tmp, 'himnario'), { count: 14, seconds: 14 });
// Leer el texto de un PDF de imágenes usa lo que trae el sistema: solo en Mac y en Windows.
const CAN_OCR = ['darwin', 'win32'].includes(process.platform);
if (!CAN_OCR) UNTOUCHED['POST /api/bible/ocr'] = 'leer el texto de una imagen solo se puede en Mac y en Windows';
if (!HAS_FFMPEG) UNTOUCHED['GET /api/hymns/:number/pista.mp4'] = 'este equipo no tiene ffmpeg para fabricar los himnos de la prueba ni para sacarles la pista';

// PowerPoint, igual: uno de mentira (un guion que deja tres imágenes), para no abrir el de verdad.
const fakePpt = writeFakePowerPoint(path.join(tmp, 'powerpoint'), { slides: 3, pause: 1200 });

// ---- Servidor de prueba ----
// Las versiones de GitHub: un servidor de este equipo que dice la versión que se le pida (al principio, la de este
// Manna: no hay aviso), y un instalador de mentira que solo apunta que se abrió. Nada sale a internet.
const ownVersion = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;
let githubVersion = ownVersion;
const fakeGithub = http.createServer((req, res) => {
  // Y los instaladores de la última versión, que la nube da emparejados (decisión 64).
  if (req.url.startsWith('/Instalar-Manna-')) { res.end('instalador de prueba'); return; }
  res.writeHead(200, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify({ name: 'manna', version: githubVersion }));
});
await new Promise((resolve) => fakeGithub.listen(0, '127.0.0.1', resolve));
fakeGithub.unref();
const installerOpened = path.join(tmp, 'instalador-abierto');
const fakeInstaller = path.join(tmp, 'instalador-falso.mjs');
fs.writeFileSync(fakeInstaller, `import fs from 'node:fs'; fs.writeFileSync(${JSON.stringify(installerOpened)}, 'abierto');\n`);
// Las letras «instaladas» del servidor de prueba (MANNA_LETRAS): no se usan las del equipo.
const fontsDir = path.join(tmp, 'letras');
fs.mkdirSync(fontsDir, { recursive: true });
fs.writeFileSync(path.join(fontsDir, 'prueba.ttf'), makeFont('Letra de Prueba'));
// Y un Google Fonts de mentira (MANNA_LETRAS_URL) que solo tiene «Letra Que Falta».
const fakeFonts = await serveFonts(['Letra Que Falta']);
// Lo arranca el arnés del contrato: así la prueba habla con Manna web 1.73.2 (o con Manna rust, con MANNA_CONTRATO).
function startServer(host, extra = {}) {
  // MANNA_SIN_VENTANA (lo pone el arnés): la prueba no abre su proyección en el proyector de verdad, si lo hay.
  // MANNA_CONVERSION_LENTA: cada conversión tarda en empezar, para poder ver qué pasa mientras tanto.
  const env = { MANNA_NAME: NAME, MANNA_CONVERSION_LENTA: '6000', MANNA_FALTA: 'yt-dlp,cloudflared,deckcraft', MANNA_POWERPOINT_PRUEBA: fakePpt, MANNA_HIMNARIO: hymnal.dir, MANNA_BIBLIAS: bibles, MANNA_CARPETA_PRUEBA: path.join(tmp, 'otra-iglesia'), MANNA_TUNEL_PRUEBA: `http://127.0.0.1:${PORT}`, MANNA_TUNEL_COMPROBAR_MS: '300', MANNA_NUBE_COMPROBAR_MS: '1500', MANNA_CAPAS_REINTENTO_MS: '500', MANNA_VERSIONES_URL: `http://127.0.0.1:${fakeGithub.address().port}/package.json`, MANNA_INSTALADORES_URL: `http://127.0.0.1:${fakeGithub.address().port}`, MANNA_VERSIONES_MS: '500', MANNA_ACTUALIZADOR_PRUEBA: fakeInstaller, MANNA_LETRAS: fontsDir, MANNA_LETRAS_URL: fakeFonts.url, ...extra };
  const { PORT: puerto = PORT, MANNA_DATA: datos = path.join(tmp, 'data'), ...resto } = env;
  // El arnés se encarga de apagarlo si la prueba se corta a medias.
  return arrancar({ datos, puerto: Number(puerto), host, env: resto });
}
// Con deGolpe (sin guardar), como antes: la prueba no espera al apagado ordenado.
const stopServer = (m) => m.parar({ deGolpe: true });
// Cierra lo que quede abierto en el puerto de la prueba, como lo haría el botón "Apagar". Hace
// falta tras probar "Reiniciar": la copia que Manna lanza al reiniciarse ya no es hija de esta prueba.
async function shutdownByPort(clave) {
  try {
    const json = { 'Content-Type': 'application/json' };
    const login = await fetch(`http://127.0.0.1:${PORT}/api/session`, { method: 'POST', headers: json, body: JSON.stringify({ role: 'control' }), signal: AbortSignal.timeout(1500) });
    const cookie = (login.headers.get('set-cookie') || '').split(';')[0];
    await fetch(`http://127.0.0.1:${PORT}/api/action`, { method: 'POST', headers: { ...json, cookie: `${cookie}; manna-arranque=${clave}` }, body: JSON.stringify({ type: 'system.shutdown' }), signal: AbortSignal.timeout(1500) });
    await sleep(800);
  } catch { /* no había nada abierto */ }
}

let failed = 0;
function check(label, ok, detail = '') {
  if (!ok) failed += 1;
  // Si lo último que se evaluó en la página lanzó un error, se dice cuál: casi siempre es la comprobación, no Manna.
  const extra = [detail, ok ? '' : chrome?.lastError].filter(Boolean).join(' · ');
  console.log(`${ok ? '✔' : '✖'} ${label}${extra ? ` (${extra})` : ''}`);
}

let chrome;
const run = (js) => chrome.evaluate(`(async () => { ${js} })()`);

// ---- Vigilancia de toda la prueba ----
// Tres cosas se apuntan mientras se recorre la interfaz, para juzgarlas al final:
//   · cada aviso de error que sale en pantalla (un botón que falla avisa así, sin romper la página)
//   · cada error de JavaScript
//   · cada orden y dirección del servidor que la interfaz usó de verdad, pulsando
// Así se rompió la subida del fondo durante cuatro versiones: el botón fallaba con un aviso y
// ninguna prueba lo pulsaba.
const watched = { errors: [], exceptions: [], actions: new Set(), requests: new Set() };
const expectedErrors = [];
// Se llama antes de provocar un error a propósito, con un trozo de su texto.
const expectError = (fragment) => expectedErrors.push(fragment);
async function instrument() {
  await chrome.send('Network.enable', {});
  // Sin Runtime.enable, Chrome no avisa de los errores de JavaScript ni de los avisos de error: la vigilancia pasó
  // así desde la 1.5.1 hasta la auditoría integral sin mirar nada (T1-01).
  await chrome.send('Runtime.enable', {});
  await chrome.send('Runtime.addBinding', { name: 'mannaAviso' });
  await chrome.send('Page.addScriptToEvaluateOnNewDocument', { source: `new MutationObserver((list) => {
    for (const m of list) {
      const el = m.target.nodeType === 1 ? m.target : m.target.parentElement;
      const toast = el && el.closest && el.closest('#toast');
      if (toast && toast.classList.contains('show') && toast.dataset.kind === 'error' && toast.textContent && window.mannaAviso) window.mannaAviso(toast.textContent);
    }
  }).observe(document, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['class', 'data-kind'] });` });
  // La vigilancia se prueba a sí misma: un error provocado tiene que llegar. Después se descarta.
  const probe = 'error de prueba de la vigilancia';
  await chrome.evaluate(`setTimeout(() => { throw new Error('${probe}'); }, 0); 1`);
  await sleep(400);
  const seen = chrome.events.findIndex((e) => e.method === 'Runtime.exceptionThrown' && JSON.stringify(e.params).includes(probe));
  check('la vigilancia ve los errores de JavaScript de la página', seen >= 0);
  if (seen >= 0) chrome.events.splice(seen, 1);
}
// Pasa a `watched` lo que Chrome ha ido contando. Se llama antes de vaciar los eventos o cerrar Chrome.
function harvest() {
  for (const e of chrome.events) {
    if (e.method === 'Runtime.bindingCalled' && e.params.name === 'mannaAviso' && watched.errors.at(-1) !== e.params.payload) watched.errors.push(e.params.payload);
    if (e.method === 'Runtime.exceptionThrown') watched.exceptions.push(e.params.exceptionDetails?.exception?.description || e.params.exceptionDetails?.text || 'error');
    if (e.method !== 'Network.requestWillBeSent') continue;
    const { url, method, postData, headers } = e.params.request;
    const { pathname } = new URL(url);
    if (!pathname.startsWith('/api/') || headers['X-Prueba']) continue;
    if (pathname === '/api/action') { try { watched.actions.add(JSON.parse(postData).type); } catch { /* cuerpo no legible */ } }
    else watched.requests.add(`${method} ${pathname}`);
  }
}
// Las órdenes que la prueba manda por su cuenta, sin pulsar nada, van marcadas: no cuentan como
// "la interfaz lo usó" (ver el recuento del final).
// La página de prueba de una capa (fase 31), como la del concurso: fondo transparente, un recuadro semitransparente y
// una palabra que cambia sola cada segundo. Le cuenta a su pantalla cuándo se carga y qué le dice Manna de si se ve.
const LAYER_PAGE = `<!doctype html><html style="background:transparent"><title>Capa de prueba</title>
<body style="margin:0;background:transparent;color:#fff;font:700 140px system-ui">
<div style="position:absolute;left:10%;top:10%;width:30%;height:30%;background:rgba(0,0,0,.5)"></div><div id="palabra"></div>
<script>let n = 0; setInterval(() => { document.getElementById('palabra').textContent = 'Palabra ' + (++n); }, 1000);
parent.postMessage({ capaCargada: true }, '*');
addEventListener('message', (e) => { if (e.data && e.data.manna === 'capa') parent.postMessage({ capaVisible: e.data.visible }, '*'); });</script></body></html>`;
const post = (type, payload = {}) => `fetch('/api/action',{method:'POST',headers:{'Content-Type':'application/json','X-Prueba':'1'},body:JSON.stringify(${JSON.stringify({ type, payload })})}).then(r=>r.status)`;
// Si lo que lleva la capa n (una página o un reloj) queda encima de todo en su centro: con el escenario entero tocable,
// el toque llega a lo que se pinta arriba. Un video, con su z-index, tapaba las capas (visto en Windows, 2026-10-25).
const layerOnTop = (doc, n) => `(() => { const d = ${doc}; const l = d.querySelector('.stage-layer[data-n="${n}"]'); const t = l?.querySelector('iframe, .clk'); if (!t) return false;
  const r = t.getBoundingClientRect(); const s = d.createElement('style'); s.textContent = '.stage, .stage * { pointer-events: auto !important; }'; d.head.append(s);
  const e = d.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); s.remove(); return l.contains(e); })()`;
const live = async () => JSON.parse(await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ mode: s.projection.mode, ref: s.projection.item?.reference, kind: s.projection.item?.kind, order: s.order.items.map(i => i.title), size: s.projection.styles.fontSize, pattern: s.live.state?.pattern, clock: s.live.state?.clock })`));
// "1:02.5" -> 62.5
const seconds = (text) => String(text).split(':').reduce((total, part) => total * 60 + Number(part), 0);
const CODES = { Enter: 13, Escape: 27, ArrowDown: 40, ArrowUp: 38, ArrowRight: 39, ArrowLeft: 37, b: 66, B: 66 };
// modifiers: 8 es Mayús. Una letra con text la escribe, como el teclado de verdad.
async function press(key, modifiers = 0, text) {
  for (const type of ['keyDown', 'keyUp']) await chrome.send('Input.dispatchKeyEvent', { type, key, modifiers, windowsVirtualKeyCode: CODES[key] || key.toUpperCase().charCodeAt(0), ...(type === 'keyDown' && text && { text }) });
  await sleep(450);
}
const type = (selector, value) => run(`const i = document.querySelector(${JSON.stringify(selector)}); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));`);
const click = (js) => run(`${js}.click()`);
const text = (selector) => run(`return document.querySelector(${JSON.stringify(selector)})?.textContent`);
// Espera (hasta unos 16 s) a que una condición de la página se cumpla. `tries` cuenta vueltas de 400 ms, como siempre, pero
// se mira cada 100 ms: lo que ya está no espera de más (auditoría integral, T1-04).
const until = async (js, tries = 40) => { for (let i = 0; i < tries * 4; i += 1) { if (await run(`return Boolean(${js})`)) return true; await sleep(100); } return false; };
// Elige archivos en un campo de la página, como haría la persona en la ventana del sistema.
async function chooseFiles(selector, files) {
  const doc = await chrome.send('DOM.getDocument', {});
  const input = await chrome.send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector });
  await chrome.send('DOM.setFileInputFiles', { nodeId: input.result.nodeId, files });
}
const menuItem = (label) => click(`[...document.querySelectorAll('.menu button')].find(b => b.textContent.includes(${JSON.stringify(label)}))`);
// Un clic de ratón de verdad (varios seguidos hacen un doble clic) en el centro de un elemento: prueba también que nada lo tapa.
const clickAt = async (x, y, clicks = 1) => {
  for (let n = 1; n <= clicks; n += 1) for (const t of ['mousePressed', 'mouseReleased']) await chrome.send('Input.dispatchMouseEvent', { type: t, x, y, button: 'left', buttons: t === 'mouseReleased' ? 0 : 1, clickCount: n });
  await sleep(450);
};
// Arrastrar con el ratón de verdad, de (x1, y1) a (x2, y2), en cinco pasos.
const dragMouse = async (x1, y1, x2, y2) => {
  await chrome.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: x1, y: y1, button: 'left', buttons: 1, clickCount: 1 });
  for (let i = 1; i <= 5; i += 1) await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x1 + ((x2 - x1) * i) / 5, y: y1 + ((y2 - y1) * i) / 5, button: 'left', buttons: 1 });
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x2, y: y2, button: 'left', buttons: 0, clickCount: 1 });
  await sleep(400);
};
// El centro de un elemento (llevándolo antes a la vista).
// El centro en pantalla de lo que dice js, llevado a la vista. Si no está, cuenta un fallo y da null: así un elemento que
// falta cuesta una comprobación y no el resto del grupo (auditoría integral, N2-6-2).
const centerOf = async (js) => {
  const at = await run(`const e = ${js}; if (!e) return null; e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = e.getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2 })`);
  if (!at) check(`está en la página: ${js.slice(0, 120)}`, false);
  return at ? JSON.parse(at) : null;
};
// Arrastrar con el dedo de verdad: tocar, mantener (Medios espera 350 ms antes de empezar a arrastrar) y mover.
const dragTouch = async (x1, y1, x2, y2, hold = 450) => {
  const touch = (type, x, y) => chrome.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
  await touch('touchStart', x1, y1);
  await sleep(hold);
  for (let i = 1; i <= 6; i += 1) { await touch('touchMove', x1 + ((x2 - x1) * i) / 6, y1 + ((y2 - y1) * i) / 6); await sleep(40); }
  await touch('touchEnd');
  await sleep(500);
};
// Lo de Medios: los grupos que se ven («Imágenes 2»), las categorías y el aviso de cuando no hay nada que mostrar.
const groupsNow = () => run(`return JSON.stringify([...document.querySelectorAll('.ws[data-module=medios] .media-group')].filter((g) => !g.hidden).map((g) => g.querySelector('h2').textContent + ' ' + g.querySelector('.media-group-head small').textContent))`).then(JSON.parse);
const mediaCats = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).media.categories)`).then(JSON.parse);
const dragCard = async (fromJs, toJs) => { const a = await centerOf(fromJs); const b = await centerOf(toJs); if (a && b) await dragMouse(a.x, a.y, b.x, b.y); };
const drawerBox = () => run(`const r = document.querySelector('.drawer').getBoundingClientRect(); return JSON.stringify({ left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width })`).then(JSON.parse);
const gripAt = () => run(`const r = document.querySelector('.drawer-grip').getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2 })`).then(JSON.parse);
const tapEl = async (js, clicks = 1) => {
  const c = await centerOf(js);
  if (c) await clickAt(c.x, c.y, clicks);
};
// Abre un módulo en el cajón. Pulsar el icono del que ya está abierto lo cierra: solo se pulsa si no está.
// Ajustes no está en el dock: lo abre el logo de la barra de arriba (1.31).
const goTo = (id) => run(`const b = document.querySelector(':is(.dock-item, .brand-mark)[data-id=${id}]'); if (!b.classList.contains('on')) b.click();`);
// Las presentaciones son un grupo de Medios (fase 22): se abre Medios y se lleva el grupo a la vista.
const openSlides = async () => { await goTo('medios'); await sleep(500); await run(`document.querySelector('.media-group[data-group=diapositivas]')?.scrollIntoView()`); await sleep(200); };
// El único campo de archivos de Medios (hijo directo de su pantalla): acepta imágenes, videos, audios, PDF y PowerPoint.
const MEDIA_FILES = '.ws[data-module=medios] > input[type=file]';
// Los mandos del tipo al aire: en el escritorio, siempre a la vista en la barra de abajo (fase 14); en el celular, en
// una capa que se abre con el botón de la tarjeta de lo al aire. LIVE es el que se ve.
const LIVE = `([...document.querySelectorAll('.tb-extra .live-controls, .controls-pop .live-controls')].find((c) => c.getClientRects().length) || document.querySelector('.tb-extra .live-controls'))`;
const openControls = async () => { await run(`if (!document.querySelector('.tb-extra .live-controls')?.getClientRects().length && document.querySelector('.controls-layer').hidden) document.querySelector('.ev-mas').click();`); await sleep(250); };
const closeControls = async () => { await run(`document.querySelector('.controls-layer').hidden = true`); };
const modalButton = (label) => click(`[...document.querySelectorAll('.modal .btn')].find(b => b.textContent.trim() === ${JSON.stringify(label)})`);
// Un botón de la tarjeta del wifi o del QR de la barra de arriba (se abren en su sitio, 1.31).
const cardButton = (label) => click(`[...document.querySelectorAll('.tools-card.open .btn')].find(b => b.textContent.trim() === ${JSON.stringify(label)})`);

// ================= 0. Revisión del equipo =================
// Un Manna aparte al que "le faltan" yt-dlp y el navegador, y un sitio de descargas de mentira que
// entrega despacio un programa mínimo, para ver el avance. En Windows no se ejecuta: el programa
// de mentira es de consola Unix.
async function reviewSection() {
  console.log('\n0. Revisión del equipo');
  const build = (version) => Buffer.from(`#!/bin/sh\necho ${version}\n${'#'.repeat(60_000)}\n`);
  let program = build('2026.01.01'); // lo que entrega el sitio de descargas; luego "sale" una versión nueva
  let failNext = true; // la primera descarga falla, para ver cómo se dice y cómo se quita el aviso
  const downloads = http.createServer(async (req, res) => {
    if (req.url === '/SUMAS') return res.end(`${crypto.createHash('sha256').update(program).digest('hex')}  yt-dlp-prueba\n`);
    if (failNext) {
      failNext = false;
      res.writeHead(500);
      return res.end();
    }
    res.writeHead(200, { 'Content-Length': program.length });
    for (let i = 0; i < program.length; i += 2000) {
      res.write(program.subarray(i, i + 2000));
      await sleep(90);
    }
    return res.end();
  });
  await new Promise((resolve) => downloads.listen(0, '127.0.0.1', resolve));
  const from = `http://127.0.0.1:${downloads.address().port}`;
  const review = await startServer(null, {
    PORT: '8125', MANNA_NAME: 'manna-revision', MANNA_DATA: path.join(tmp, 'revision'), MANNA_FALTA: 'yt-dlp,navegador,cloudflared',
    // cloudflared «se descarga» del mismo sitio, pero su lista de huellas no lo nombra: «Instalar» se pulsa sin salir a internet y falla.
    MANNA_DESCARGAS: JSON.stringify({ 'yt-dlp': { url: `${from}/yt-dlp-prueba`, sums: `${from}/SUMAS`, file: 'yt-dlp', size: '60 KB' }, cloudflared: { url: `${from}/cloudflared-prueba`, sums: `${from}/SUMAS`, file: 'cloudflared', size: '60 KB' } }),
  });
  try {
    // Con los tres grupos arrancando a la vez el equipo va cargado: se espera a que el servidor conteste y a que la
    // página dibuje sus tarjetas, no un tiempo fijo (con 3 + 2 s fallaba a veces todo el grupo, 2026-10-26).
    for (let i = 0; i < 80 && !(await fetch('http://localhost:8125/api/ping').then((res) => res.ok, () => false)); i += 1) await sleep(250);
    await chrome.send('Page.navigate', { url: 'http://localhost:8125/requisitos' });
    await until(`document.querySelectorAll('.req').length === 8 && document.querySelector('#modules .mod')`, 40);
    const card = `document.querySelector('.req[data-id="yt-dlp"]')`;
    const mod = (id) => `document.querySelector('#modules .mod[data-id=${id}]')`;
    check('la revisión lista los ocho programas y marca los que faltan', await run(`return document.querySelectorAll('.req').length === 8 && ${card}.classList.contains('missing') && document.querySelector('.req[data-id=navegador]').classList.contains('missing') && document.querySelector('.req[data-id=cloudflared]').classList.contains('missing') && !document.querySelector('.req[data-id=node]').classList.contains('missing')`));
    check('explica para qué sirve y cómo instalarlo a mano', await run(`return ${card}.textContent.includes('YouTube') && Boolean(${card}.querySelector('details code'))`));
    check('dice qué módulos funcionarán completos y cuáles no', await run(`return ${mod('biblia')}.textContent.includes('Completo') && !${mod('biblia')}.classList.contains('limited') && ${mod('medios')}.classList.contains('limited') && ${mod('medios')}.textContent.includes('YouTube: falta yt-dlp') && !${mod('videos')} && ${mod('ajustes')}.textContent.includes('falta Google Chrome')`));
    check('no bloquea: Manna se puede abrir aunque falten programas', await run(`const a = document.querySelector('#footer a'); return a.textContent === 'Abrir Manna' && a.getAttribute('href') === '/control' && document.querySelector('#lead').textContent.startsWith('Manna funciona')`));
    const install = () => click(`[...${card}.querySelectorAll('button')].find(b => b.textContent.includes('Instalar por mí'))`);
    await install();
    check('si la descarga falla, la tarjeta lo dice y el programa sigue faltando', await until(`${card}.querySelector('.job.error small')?.textContent.length > 5`) && await run(`return ${card}.classList.contains('missing')`), await run(`return ${card}.querySelector('.job.error small')?.textContent`));
    await click(`${card}.querySelector('.job.error .icon-btn')`);
    check('el aviso del fallo se puede quitar', await until(`!${card}.querySelector('.job')`));
    await click(`[...document.querySelectorAll('button')].find(b => b.textContent.includes('Volver a comprobar'))`);
    await sleep(900);
    check('"Volver a comprobar" revisa el equipo de nuevo', (await text('#toast')) === 'Equipo revisado' && await run(`return ${card}.classList.contains('missing')`));
    await install();
    await sleep(1300);
    const during = JSON.parse(await run(`const j = ${card}.querySelector('.job'); return JSON.stringify({ shown: Boolean(j), now: Number(j?.querySelector('.bar')?.getAttribute('aria-valuenow')), text: j?.querySelector('small')?.textContent, busy: ${card}.querySelector('.btn.primary')?.disabled })`));
    check('"Instalar por mí" muestra el avance sin detener la página', during.shown && during.now > 0 && during.now < 100 && during.text.includes('%') && during.busy, `${during.now} %: ${during.text}`);
    let installed = false;
    for (let i = 0; i < 30 && !installed; i += 1) {
      await sleep(500);
      installed = await run(`return !${card}.classList.contains('missing')`);
    }
    check('al terminar, el programa queda instalado y reconocido', installed && await run(`return ${card}.textContent.includes('Instalado por Manna') && ${card}.textContent.includes('versión 2026.01.01')`));
    check('el programa quedó en la carpeta de Manna, sin tocar el sistema', fs.existsSync(path.join(tmp, 'revision', 'herramientas', 'yt-dlp')) && fs.readdirSync(path.join(tmp, 'revision', 'herramientas')).length === 1);
    check('y el módulo afectado deja de avisar por ese programa', await run(`return !${mod('medios')}.textContent.includes('yt-dlp')`));
    await click(`document.querySelector('#footer a')`);
    await sleep(2000);
    check('de ahí se pasa al control, aunque siga faltando el navegador', (await chrome.evaluate('location.pathname')) === '/control' && await run(`return document.body.classList.contains('app')`));
    const notice = `document.querySelector('.ws-notice')`;
    const goModule = async (id) => { await goTo(id); await sleep(500); };
    await goModule('ajustes');
    check('dentro de la app, el módulo afectado avisa de lo que no podrá hacer y cómo resolverlo', await run(`return !${notice}.hidden && ${notice}.textContent.includes('Falta Google Chrome') && ${notice}.textContent.includes('segunda pantalla') && [...${notice}.querySelectorAll('button')].some(b => b.textContent === 'Cómo instalarlo')`));
    await goModule('biblia');
    check('un módulo al que no le falta nada no muestra aviso', await run(`return ${notice}.hidden`));
    await goModule('ajustes');
    await click(`${notice}.querySelector('.icon-btn')`);
    await goModule('biblia');
    await goModule('ajustes');
    check('el aviso se puede cerrar y no vuelve a salir en esa visita', await run(`return ${notice}.hidden`));
    // YouTube cambia a menudo y yt-dlp se queda atrás: Ajustes deja ponerlo al día con un botón.
    program = build('2026.02.02');
    const toolRow = `document.querySelector('.settings .tool[data-id="yt-dlp"]')`;
    check('Ajustes ofrece actualizar yt-dlp e instalar lo que falta y Manna sabe instalar', await run(`return [...document.querySelectorAll('.settings .tool .btn')].map(b => b.closest('.tool').dataset.id + ':' + b.textContent).join() === 'yt-dlp:Actualizar,cloudflared:Instalar,deckcraft:Instalar,deckcraft-web:Instalar' && ${toolRow}.textContent.includes('2026.01.01')`), await run(`return [...document.querySelectorAll('.settings .tool .btn')].map(b => b.closest('.tool').dataset.id + ':' + b.textContent).join()`));
    await click(`${toolRow}.querySelector('.btn')`);
    await sleep(900);
    check('"Actualizar" lo descarga de nuevo, a la vista y sin detener la app', await run(`const b = ${toolRow}.querySelector('.btn'); return b.disabled && b.textContent === 'Actualizando…' && [...document.querySelectorAll('.queue .scene-jobs .job strong')].some(s => s.textContent === 'Descargando yt-dlp')`) && (await text('#toast')).includes('Actualizando yt-dlp'));
    check('y queda la versión nueva', await until(`${toolRow}.textContent.includes('2026.02.02') && !${toolRow}.querySelector('.btn').disabled`, 40), await run(`return ${toolRow}.textContent`));
    expectError('falta su huella');
    await click(`document.querySelector('.settings .tool[data-id="cloudflared"] .btn')`);
    check('«Instalar» de Ajustes pone a descargar lo que falta, y dice si no se pudo', await until(`[...document.querySelectorAll('.queue .scene-jobs .job')].some(j => j.textContent.includes('Descargando cloudflared') && j.textContent.includes('falta su huella'))`, 25), await run(`return [...document.querySelectorAll('.queue .scene-jobs .job')].map(j => j.textContent).join(' | ')`));
    check('sin errores de JavaScript en la revisión', !chrome.events.some((e) => e.method === 'Runtime.exceptionThrown'));
  } finally {
    await stopServer(review);
    downloads.close();
  }
}

let server = await startServer();
await sleep(3000);
// Al compartir una pestaña (S35), Chrome elige sola la de este título en vez de preguntar.
const SHARED_TAB = 'Pizarra de prueba';
chrome = await startChrome({ args: [`--auto-select-tab-capture-source-by-title=${SHARED_TAB}`] });
await instrument();
try {
  chrome.acceptDialogs = true;
  if (inGroup('red') && process.platform !== 'win32') await reviewSection();

  // ================= 1. La interfaz =================
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
  await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
  await chrome.send('Page.navigate', { url: `${local}/control#biblia` });
  await sleep(2500);
  const modal = `document.querySelector('.modal')`;
  // Lo que está al aire y el orden, según el servidor (lo usan varios grupos).
  const shown = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ item: s.projection.item, live: s.live.state, order: s.order.items })`).then(JSON.parse);

  // ---- Grupo «control» (1): Biblia, orden y escenario ----
  if (inGroup('control')) {
  console.log('\n1. Interfaz · Biblia');
  await type('.ws[data-module=biblia] .search input', 'jn 3 16-17');
  await sleep(900);
  check('la búsqueda por cita lleva al pasaje', (await text('.sel-ref')) === 'Juan 3:16-17');
  await press('Enter');
  check('Enter proyecta la selección', (await live()).ref === 'Juan 3:16-17');
  const { version } = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  check('la versión se ve junto al logo', (await text('.topbar .brand-version')) === version && await run(`return document.querySelector('.topbar .brand-mark img').naturalWidth > 0`), version);
  check('la barra de arriba marca «AL AIRE» y la proyección de fondo lo muestra', await run(`const p = document.querySelector('.scene-status .live-pill'); return p.textContent === '● AL AIRE' && p.dataset.state === 'live' && document.querySelector('.scene-bg').dataset.state === 'live' && document.querySelector('.scene-bg > .stage').dataset.mode === 'live'`));
  check('en el control del equipo principal, a la derecha está el botón del proyector (sin segunda pantalla, apagado)', await run(`const b = document.querySelector('.topbar .tb-side.end > .scene-power'); return Boolean(b) && b.disabled && b.textContent === 'Sin pantalla' && b.getAttribute('aria-label') === 'Sin segunda pantalla' && !document.querySelector('.scene-status .status')`));
  check('el pasaje queda en "Recientes"', await run(`return [...document.querySelectorAll('.chips .chip')].some(c => c.textContent === 'Juan 3:16-17')`));
  await press('ArrowRight');
  check('→ avanza al versículo siguiente', (await live()).ref === 'Juan 3:18');
  check('la selección acompaña a lo que está al aire', (await text('.sel-ref')) === 'Juan 3:18');
  await press('ArrowDown');
  check('↓ mueve la selección sin tocar la proyección', (await text('.sel-ref')) === 'Juan 3:19' && (await live()).ref === 'Juan 3:18');
  await click(`[...document.querySelectorAll('.abar .btn')].find(b => b.textContent.includes('Añadir'))`);
  await sleep(600);
  check('"Añadir al orden" agrega el pasaje', (await live()).order.includes('Juan 3:19'));
  // Fase 34: «Capa» pone el pasaje en una capa, con el fondo de Ajustes, encima de lo que está al aire, que no cambia.
  await click(`document.querySelector('.ws[data-module=biblia] .abar .bible-layer')`);
  await sleep(300);
  await menuItem('Capa 1');
  await sleep(800);
  const inLayer = (await run(`return JSON.stringify((await (await fetch('/api/state')).json()).layers.slots[0])`).then(JSON.parse));
  check('«Capa» pone el pasaje en una capa, y lo que está al aire no cambia', inLayer.kind === 'verses' && inLayer.title === 'Juan 3:19' && (await live()).ref === 'Juan 3:18', inLayer.title);
  check('se ve con su fondo encima de lo que está al aire (en el fondo del control), y su isla, sin burbuja, en la barra de abajo',
    await until(`document.querySelector('.scene-bg .stage-layer[data-n="1"] .layer-bg')?.style.background && document.querySelector('.scene-bg .stage-layer[data-n="1"] .stage-text')?.textContent.trim()`, 10)
    && await run(`return Boolean(document.querySelector('.tb-layers .island[data-n="1"] .layer-switch.on')) && !document.querySelector('.tb-layers .island[data-n="1"] .island-extra')`));
  await run(`return await ${post('layers.clear', { n: 1 })}`);
  await sleep(400);

  console.log('\n1. Interfaz · Búsqueda en la Biblia');
  const box = `document.querySelector('.ws[data-module=biblia] .search input')`;
  const pop = `document.querySelector('.search-pop')`;
  // Escribir sin pulsar Enter: la búsqueda sale sola tras una pausa.
  const write = async (value) => { await run(`const i = ${box}; i.focus(); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event('input'));`); await sleep(800); };
  const rows = () => run(`return JSON.stringify([...${pop}.querySelectorAll('.search-item')].map(r => ({ ref: r.querySelector('strong')?.textContent, marks: [...r.querySelectorAll('mark')].map(m => m.textContent), level: r.dataset.level, active: r.classList.contains('active') })))`).then(JSON.parse);
  const levels = () => run(`return JSON.stringify([...${pop}.querySelectorAll('.search-level span')].map(s => s.textContent))`).then(JSON.parse);
  await write('de tal manera amo');
  await until(`!${pop}.hidden && ${pop}.querySelector('.search-item strong')?.textContent === 'Juan 3:16'`, 20);
  let found = await rows();
  check('busca mientras se escribe, sin tildes, y resalta la frase', await run(`return !${pop}.hidden`) && found[0]?.ref === 'Juan 3:16' && found[0].marks.join() === 'de tal manera amó' && (await levels())[0] === 'Frase exacta');
  await write('amor');
  check('ordena por niveles: frase exacta y después parecidas', JSON.stringify(await levels()) === JSON.stringify(['Frase exacta', 'Parecidas']) && (await rows()).some((r) => r.level === 'similar' && r.marks.some((m) => /^(amó|caridad)$/i.test(m))));
  check('dice cuántos hay y en qué versión se buscó, y ofrece ver más', await run(`return /^\\d+ resultados en Reina-Valera 1909/.test(${pop}.querySelector('.search-count').textContent) && ${pop}.querySelectorAll('.search-item').length === 80`));
  await click(`${pop}.querySelector('.search-more')`);
  await sleep(700);
  check('"ver más" amplía la lista', (await rows()).length > 80);
  await write('el buen pastor');
  found = await rows();
  await press('ArrowDown');
  check('las flechas recorren los resultados', found.length > 0 && (await rows())[0].active);
  await press('Enter');
  await sleep(700);
  check('Enter va al versículo señalado, en la versión elegida', await run(`return ${pop}.hidden && document.querySelector('.ws[data-module=biblia] select').value === ${JSON.stringify(VERSION)}`) && (await text('.sel-ref')) === found[0].ref, found[0]?.ref);
  await press('Enter');
  check('y un segundo Enter lo proyecta', (await live()).ref === found[0].ref);
  await write('en el principio');
  const scopeOf = (id) => `${pop}.querySelector('.search-scope [data-scope=${id}]')`;
  const firstRef = () => run(`return ${pop}.querySelector('.search-item strong')?.textContent`);
  const everywhere = await run(`return ${pop}.querySelectorAll('.search-item').length`);
  await click(scopeOf('nt'));
  await sleep(700);
  const onlyNew = { first: await firstRef(), count: await run(`return ${pop}.querySelectorAll('.search-item').length`), on: await run(`return ${scopeOf('nt')}.classList.contains('on')`) };
  await click(scopeOf('ot'));
  await sleep(700);
  check('se puede buscar solo en un testamento', onlyNew.on && onlyNew.first === 'Juan 1:1' && onlyNew.count < everywhere && (await firstRef()) === 'Génesis 1:1', `${everywhere} en total, ${onlyNew.count} en el Nuevo`);
  await click(scopeOf('all'));
  await sleep(600);
  await write('jn 3 18');
  check('una cita ofrece ir al pasaje', (await run(`return ${pop}.querySelector('.search-item.go')?.textContent`))?.includes('Ir a Juan 3:18'));
  await write('zzzz');
  check('sin resultados lo dice', (await run(`return ${pop}.textContent`)).includes('Sin resultados para "zzzz"'));
  await click(`${pop}.querySelector('.icon-btn')`);
  await type('.ws[data-module=biblia] .search input', 'jn 3 18');
  await sleep(900);
  await press('Enter');
  check('queda como estaba para seguir: Juan 3:18 al aire', (await live()).ref === 'Juan 3:18');
  await press('B', 8);
  check('Mayús+B pone la pantalla en negro', (await live()).mode === 'black');
  await press('B', 8);
  check('Mayús+B otra vez vuelve al contenido', (await live()).mode === 'live');
  // Escribe y busca (S50): fuera de un campo, lo tecleado va al buscador del módulo abierto; sin él, a «Buscar en todo».
  await run(`document.activeElement?.blur()`);
  await press('s', 0, 's');
  check('una letra sola va al buscador de la Biblia, abierto', await run(`const i = document.querySelector('.ws[data-module=biblia] .search input'); return document.activeElement === i && i.value === 's'`) && (await live()).mode === 'live',
    await run(`return document.activeElement?.outerHTML.slice(0, 120) + ' · ' + document.querySelector('.ws[data-module=biblia] .search input').value`));
  await press('Escape');
  await press('Escape');
  await run(`document.activeElement?.blur()`);
  await press('j', 0, 'j');
  check('sin un módulo con buscador abierto, va a «Buscar en todo»', await until(`!document.querySelector('.finder-layer, .search-layer')?.hidden && document.activeElement?.value === 'j'`, 10),
    await run(`return document.activeElement?.outerHTML.slice(0, 120)`));
  await press('Escape');

  console.log('\n1. Interfaz · Orden del culto');
  await goTo('orden');
  await sleep(700);
  await type('.ws[data-module=orden] .search input', 'sal 23 1-3');
  await sleep(900);
  check('la cita rápida añade un pasaje', (await live()).order.includes('Salmos 23:1-3'));
  const salmoRow = `[...document.querySelectorAll('.orow')].find(r => r.textContent.includes('Salmos 23'))`;
  const renameTo = async (name) => {
    await click(`${salmoRow}.querySelector('.icon-btn[aria-label=Opciones]')`);
    await sleep(200);
    await click(`[...document.querySelectorAll('.menu button')].find(b => b.textContent.includes('Cambiar nombre'))`);
    await sleep(200);
    await run(`const i = document.querySelector('.modal input'); i.value = ${JSON.stringify(name)}; i.closest('form').requestSubmit();`);
    await sleep(500);
  };
  await renameTo('Lectura bíblica');
  check('un elemento admite un nombre propio y conserva a la vista el original', (await live()).order.includes('Lectura bíblica') && await run(`return ${salmoRow}.querySelector('strong').textContent === 'Lectura bíblica' && ${salmoRow}.querySelector('small').textContent.startsWith('Salmos 23:1-3 · Biblia')`));
  await renameTo('');
  check('con el nombre vacío vuelve al original', (await live()).order.includes('Salmos 23:1-3') && !(await live()).order.includes('Lectura bíblica'));
  await run(`await ${post('order.addSection', { title: 'Mensaje' })}`);
  await sleep(500);
  for (let i = 0; i < 2; i += 1) {
    await click(`document.querySelector('.osection .icon-btn')`);
    await sleep(200);
    await click(`[...document.querySelectorAll('.menu button')].find(b => b.textContent.includes('Subir'))`);
    await sleep(350);
  }
  check('el menú reordena los elementos', (await live()).order[0] === 'Mensaje', (await live()).order.join(' | '));
  const salmo = `[...document.querySelectorAll('.orow')].find(r => r.textContent.includes('Salmos 23'))`;
  const slides = () => run(`return document.querySelectorAll('.odetail .slide').length`);
  // Lo recién añadido queda elegido, así que sus pasos ya están desplegados.
  check('el elemento elegido muestra sus pasos', (await slides()) === 4, 'todo junto + 3 versículos');
  await click(salmo);
  await sleep(400);
  check('un clic en el elemento elegido lo recoge', (await slides()) === 0 && await run(`return !document.querySelector('.orow.selected')`));
  await run(`await ${post('order.addSection', { title: 'Cierre' })}`);
  await sleep(500);
  check('recogido, no se vuelve a abrir solo al cambiar el orden', await run(`return !document.querySelector('.orow.selected')`));
  await click(salmo);
  await sleep(900);
  check('y otro clic lo vuelve a desplegar', (await slides()) === 4);
  await press('Enter');
  check('Enter proyecta el primer paso', (await live()).ref === 'Salmos 23:1');
  await press('ArrowRight');
  await press('ArrowRight');
  check('→ recorre los pasos del elemento', (await live()).ref === 'Salmos 23:3');
  for (let i = 0; i < 3; i += 1) await press('ArrowLeft');
  check('← pasa al elemento anterior del orden', (await live()).ref === 'Juan 3:19');
  check('la fila al aire queda marcada y seleccionada', await run(`const r = document.querySelector('.orow.live'); return Boolean(r && r.textContent.includes('Juan 3:19') && r.classList.contains('selected'))`));

  console.log('\n1. Interfaz · Escenario (escritorio)');
  const queueRow = (title) => `[...document.querySelectorAll('.queue-item')].find(r => r.querySelector('strong').textContent.includes(${JSON.stringify(title)}))`;
  const drawerOpen = () => run(`return !document.querySelector('.drawer').hidden && document.body.classList.contains('drawer-open')`);
  const dockOn = () => run(`return JSON.stringify([...document.querySelectorAll('.dock-item[data-id].on')].map(b => b.dataset.id))`).then(JSON.parse);
  const queueDetail = () => run(`return JSON.stringify({ rows: [...document.querySelectorAll('.queue-item')].map(r => r.className + ':' + r.querySelector('strong').textContent), sections: document.querySelectorAll('.queue-section').length, pos: document.querySelector('.queue-head small').textContent })`);
  check('la cola del culto lista el orden, marca lo que está al aire y dice en qué lugar va', await run(`return document.querySelectorAll('.queue-item').length === 2 && document.querySelector('.queue-item.live').textContent.includes('Juan 3:19') && document.querySelectorAll('.queue-section').length === 2 && document.querySelector('.queue-head small').textContent === '1 de 2'`), await queueDetail());
  // Desde la fase 24, un pasaje al aire trae sus mandos (versión, comparar y versículos).
  check('con un pasaje al aire, la barra de abajo trae sus mandos', await run(`return !document.querySelector('.tb-extra').hidden && Boolean(document.querySelector('.tb-extra .bible-bar'))`));
  // Fase 25: una sola fila y baja (Anterior, Siguiente, los mandos, el volumen y «Más mandos»); sin «Sigue: …».
  const barDetail = await run(`const t = document.querySelector('.transport-bar'); const r = t.getBoundingClientRect(); return JSON.stringify({ h: r.height, kids: [...t.querySelector('.tb-main').children].filter((e) => e.getClientRects().length).map((e) => [e.className.split(' ')[0], Math.round(e.getBoundingClientRect().top - r.top), Math.round(r.bottom - e.getBoundingClientRect().bottom)]) })`).then(JSON.parse);
  check('la barra de abajo va en una sola fila y baja: Anterior, Siguiente, mandos, volumen y «Más mandos», sin «Sigue: …»', barDetail.h <= 60 && barDetail.kids.length === 5 && barDetail.kids.every(([, top, bottom]) => top >= 0 && bottom >= -1)
    && await run(`const t = document.querySelector('.transport-bar'); return Boolean(t.querySelector('.tb-main > .tb-extra .bible-bar')) && Boolean(t.querySelector('.tb-main > .tb-volume .volume')) && t.querySelector('.tb-more').getAttribute('aria-label') === 'Más mandos' && !t.querySelector('.up-next')`), JSON.stringify(barDetail));
  // Como en un reproductor de video: sin mover el ratón ni pulsar teclas, la barra se aparta; un movimiento la trae.
  const barShown = () => run(`return !document.body.classList.contains('bar-idle') && getComputedStyle(document.querySelector('.transport-bar')).opacity === '1'`);
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 700, y: 300 });
  await sleep(3200);
  check('la barra de abajo se aparta sola tras unos segundos sin usar el ratón', await run(`return document.body.classList.contains('bar-idle') && getComputedStyle(document.querySelector('.transport-bar')).opacity === '0'`));
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 720, y: 320 });
  await sleep(500);
  check('y vuelve al mover el ratón', await barShown());
  await sleep(2800);
  // Mayús: una tecla que no hace nada más.
  for (const type of ['keyDown', 'keyUp']) await chrome.send('Input.dispatchKeyEvent', { type, key: 'Shift', code: 'ShiftLeft', windowsVirtualKeyCode: 16 });
  await sleep(500);
  check('o al pulsar una tecla', await barShown());
  check('«En vivo» es lo primero del dock y el nombre del panel derecho', await run(`const first = document.querySelector('.dockbar .dock-item'); return first.getAttribute('aria-label') === 'En vivo' && document.querySelector('.queue-head strong').textContent.startsWith('En vivo')`));
  check('con un módulo abierto, su icono está marcado y el cajón trae su pantalla', await drawerOpen() && (await dockOn()).join() === 'orden' && await run(`return document.querySelector('.dock-item[data-id=orden]').getAttribute('aria-pressed') === 'true' && document.querySelector('.drawer').getAttribute('aria-label') === 'Orden' && Boolean(document.querySelector('.drawer .work .ws[data-module=orden]:not([hidden])'))`));
  // Fase 25: la fila del cajón (nombre, ampliar y cerrar) y la cabecera del módulo son una sola fila; el nombre, una vez.
  check('el cajón tiene una sola fila de cabecera: ampliar y cerrar van al final de la del módulo, y su nombre sale una vez', await run(`const d = document.querySelector('.drawer'); const seen = (e) => e.getClientRects().length > 0; const ws = d.querySelector('.ws[data-module=orden]'); const head = ws.querySelector(':scope > .ws-head'); const acts = head.querySelector(':scope > .drawer-actions'); const names = [...d.querySelectorAll('.drawer-head h2, .ws-head h1')].filter(seen).filter((e) => e.textContent.includes('Orden')); return !seen(d.querySelector(':scope > .drawer-head')) && Boolean(acts) && seen(acts.querySelector('.drawer-wide')) && seen(acts.querySelector('[aria-label="Cerrar el cajón"]')) && names.length === 1 && head.getBoundingClientRect().height <= 60`));
  await tapEl(`document.querySelector('.dock-item[data-id=orden]')`);
  check('pulsar otra vez el icono del módulo abierto cierra el cajón', !await drawerOpen() && (await dockOn()).length === 0);
  await tapEl(`document.querySelector('.dock-item[data-id=biblia]')`);
  check('pulsar el icono de otro módulo lo abre en el cajón, y el anterior queda oculto', await drawerOpen() && (await dockOn()).join() === 'biblia' && await run(`return !document.querySelector('.drawer .work .ws[data-module=biblia]').hidden && document.querySelector('.drawer .work .ws[data-module=orden]').hidden`));
  await run(`document.activeElement?.blur()`);
  await press('Escape');
  check('Esc cierra el cajón', !await drawerOpen() && (await dockOn()).length === 0);
  await tapEl(`document.querySelector('.dock-item[data-id=orden]')`);
  const wideAt = () => run(`const b = document.querySelector('.drawer-wide'); return JSON.stringify({ wide: document.querySelector('.drawer').classList.contains('wide'), label: b.getAttribute('aria-label') })`).then(JSON.parse);
  const wide0 = await wideAt();
  await tapEl(`document.querySelector('.drawer-wide')`);
  const wide1 = await wideAt();
  await tapEl(`document.querySelector('.drawer-wide')`);
  const wide2 = await wideAt();
  check('el botón de ampliar alterna el cajón ancho y estrecho, y cambia su nombre', wide1.wide === !wide0.wide && wide2.wide === wide0.wide && wide1.label !== wide0.label && wide2.label === wide0.label, JSON.stringify([wide0, wide1, wide2]));
  // El cajón estrecho se ensancha arrastrando su borde derecho, sin moverse y sin tapar la cola, y se recuerda.
  if ((await wideAt()).wide) await tapEl(`document.querySelector('.drawer-wide')`);
  const narrow0 = await drawerBox();
  let g = await gripAt();
  await dragMouse(g.x, g.y, g.x + 200, g.y);
  const narrow1 = await drawerBox();
  check('arrastrar el borde derecho del cajón estrecho lo ensancha, sin moverlo, y lo recuerda', Math.abs(narrow1.width - narrow0.width - 200) < 8 && narrow1.left === narrow0.left
    && Math.abs(Number(await run(`return localStorage.getItem('manna.cajon.medida')`)) - narrow1.width) < 2, JSON.stringify([narrow0.width, narrow1.width]));
  g = await gripAt();
  await dragMouse(g.x, g.y, g.x + 2000, g.y);
  const queueLeft = await run(`return document.querySelector('.queue').getBoundingClientRect().left`);
  check('por mucho que se arrastre, no tapa la cola', (await drawerBox()).right <= queueLeft, `${(await drawerBox()).right} / ${queueLeft}`);
  g = await gripAt();
  await dragMouse(g.x, g.y, 0, g.y);
  check('ni se hace más estrecho que 360 px', Math.round((await drawerBox()).width) === 360);
  await run(`localStorage.removeItem('manna.cajon.medida'); document.querySelector('.drawer').style.removeProperty('--drawer-w')`);
  // Tocar el fondo (la proyección) cierra el cajón también en el escritorio.
  const bgAt = await run(`for (let y = 120; y < innerHeight - 140; y += 10) for (let x = innerWidth / 2; x < innerWidth - 400; x += 10) { const e = document.elementFromPoint(x, y); if (e && e.closest('.scene-bg')) return JSON.stringify({ x, y }); } return 'null'`).then(JSON.parse);
  if (bgAt) await clickAt(bgAt.x, bgAt.y);
  check('tocar el fondo, fuera del cajón, lo cierra (y no esconde la barra: un efecto por toque)', Boolean(bgAt) && !await drawerOpen() && await barShown(), JSON.stringify(bgAt));
  // Con el cajón ya cerrado, otro toque en el fondo esconde la barra de abajo; mover el ratón (más de 8 px) la trae.
  if (bgAt) await clickAt(bgAt.x, bgAt.y);
  const barOff = () => run(`const t = document.querySelector('.transport-bar'); return document.body.classList.contains('bar-off') && getComputedStyle(t).opacity === '0' && getComputedStyle(t).pointerEvents === 'none'`);
  check('con el cajón cerrado, tocar el fondo esconde la barra de abajo, sin que reciba toques', await barOff());
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: bgAt.x + 3, y: bgAt.y + 2 });
  await sleep(300);
  check('un temblor del ratón (menos de 8 px) no la trae de vuelta', await barOff());
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: bgAt.x + 60, y: bgAt.y + 40 });
  await sleep(400);
  check('moverlo la trae de vuelta', await barShown() && await run(`return !document.body.classList.contains('bar-off')`));
  // Otro toque en el fondo la esconde y un tercero la trae (con el dedo no hay «mover el ratón»).
  await clickAt(bgAt.x, bgAt.y);
  await clickAt(bgAt.x, bgAt.y);
  check('con otro toque en el fondo, vuelve (así se trae con el dedo)', await barShown());
  // Lo que sigue empieza con el Orden abierto en el cajón ancho, como estaba (su icono lo cierra), y sin nada con el foco.
  await goTo('orden');
  await sleep(300);
  if (!(await wideAt()).wide) await tapEl(`document.querySelector('.drawer-wide')`);
  await run(`document.activeElement?.blur()`);
  await tapEl(`document.querySelector('.dock-item[data-id=orden]')`);
  await tapEl(`document.querySelector('.queue-head')`);
  check('la cabecera de la cola la pliega: sin filas a la vista, y lo recuerda en su estado', await run(`const q = document.querySelector('.queue'); return q.classList.contains('closed') && document.querySelector('.queue-head').getAttribute('aria-expanded') === 'false' && document.body.classList.contains('queue-closed') && document.querySelector('.queue-list').getClientRects().length === 0`));
  await tapEl(`document.querySelector('.queue-head')`);
  check('y otro clic la despliega', await run(`const q = document.querySelector('.queue'); return !q.classList.contains('closed') && document.querySelector('.queue-head').getAttribute('aria-expanded') === 'true' && document.querySelectorAll('.queue-item').length === 2 && document.querySelector('.queue-list').getClientRects().length > 0`));
  await tapEl(queueRow('Salmos 23'));
  const playsShown = () => run(`return JSON.stringify([...document.querySelectorAll('.queue-play')].filter((b) => getComputedStyle(b).display !== 'none').map((b) => b.getAttribute('aria-label')))`).then(JSON.parse);
  check('un clic en una fila de la cola la marca (borde cian y su ▶), sin proyectarla; ya no hay tarjeta «Preparado»', await run(`const r = ${queueRow('Salmos 23')}; return r.classList.contains('prepared') && document.querySelectorAll('.queue-item.prepared').length === 1 && !document.querySelector('.prep')`) && (await playsShown()).length === 1 && (await playsShown())[0].includes('Salmos 23') && (await live()).ref === 'Juan 3:19', JSON.stringify(await playsShown()));
  await press('Enter');
  check('Intro proyecta lo marcado, y la marca se va', (await live()).ref === 'Salmos 23:1' && await run(`return !document.querySelector('.queue-item.prepared') && ${queueRow('Salmos 23')}.classList.contains('live') && document.querySelector('.queue-head small').textContent === '2 de 2'`) && (await playsShown()).length === 0);
  const cells = () => run(`return JSON.stringify([...document.querySelectorAll('.queue-steps .step-cell')].map(c => c.className.replace('step-cell', '').trim() + c.textContent))`).then(JSON.parse);
  check('con un elemento de varios pasos al aire, la cola muestra sus pasos y marca el actual', JSON.stringify(await cells()) === JSON.stringify(['on1', '2', '3']), JSON.stringify(await cells()));
  await tapEl(`document.querySelector('.step-cell[aria-label="Paso 3"]')`);
  check('un paso de la cola lleva a ese paso', (await live()).ref === 'Salmos 23:3' && JSON.stringify(await cells()) === JSON.stringify(['done1', 'done2', 'on3']), JSON.stringify(await cells()));
  await tapEl(queueRow('Juan 3:19'), 2);
  check('doble clic en otra fila la proyecta', (await live()).ref === 'Juan 3:19' && await run(`return ${queueRow('Juan 3:19')}.classList.contains('live') && document.querySelectorAll('.queue-steps .step-cell').length === 0`));
  // El ▶ de la fila marcada proyecta; en la que ya está al aire no sale.
  await tapEl(queueRow('Salmos 23'));
  await tapEl(`${queueRow('Salmos 23')}.querySelector('.queue-play')`);
  check('el ▶ de la fila marcada la proyecta, y la que está al aire no lo muestra', (await live()).ref === 'Salmos 23:1' && await run(`return !document.querySelector('.queue-item.prepared') && getComputedStyle(${queueRow('Salmos 23')}.querySelector('.queue-play')).display === 'none'`));
  await tapEl(queueRow('Juan 3:19'), 2);
  // Sin «Sigue: …» en la barra, «Siguiente» pasa al elemento que viene en la cola.
  const nextRow = await run(`const rows = [...document.querySelectorAll('.queue-item')]; return rows[rows.findIndex((r) => r.classList.contains('live')) + 1].querySelector('strong').textContent`);
  await tapEl(`document.querySelector('.transport-bar .btn.next')`);
  check('«Siguiente» pasa al elemento que viene en la cola', nextRow.includes('Salmos 23') && (await live()).ref === 'Salmos 23:1', nextRow);
  await tapEl(`document.querySelector('.transport-bar .btn[aria-label=Anterior]')`);
  check('«Anterior» vuelve', (await live()).ref === 'Juan 3:19');
  // Lo marcado que otro quita del orden se olvida: Intro no lo proyecta ni da un aviso de error (S4-5).
  await run(`return await ${post('order.add', { kind: 'verses', data: { versionId: VERSION, ref: { book: 43, chapter: 1, verseStart: 1, verseEnd: 1 } } })}`);
  await until(`${queueRow('Juan 1:1')}`, 10);
  const extra = await run(`return (await (await fetch('/api/state')).json()).order.items.find((i) => i.title === 'Juan 1:1')?.id`);
  await tapEl(queueRow('Juan 1:1'));
  await run(`return await ${post('order.remove', { id: 'EXTRA' })}`.replace('"EXTRA"', JSON.stringify(extra)));
  await until(`!${queueRow('Juan 1:1')}`, 10);
  await press('Enter');
  await sleep(400);
  check('lo marcado en la cola que otro quita del orden se olvida: Intro no hace nada', (await live()).ref === 'Juan 3:19' && await run(`return !document.querySelector('.queue-item.prepared')`));
  const pill = () => run(`const p = document.querySelector('.scene-status .live-pill'); return JSON.stringify([p.textContent, p.dataset.state, document.querySelector('.scene-bg').dataset.state])`).then(JSON.parse);
  // «Solo fondo» y «Negro» van arriba como iconos, junto a la marca y aparte de «AL AIRE», que va al centro (1.31).
  const transportBtn = (label) => `document.querySelector('.scene-modes .mode-btn[aria-label="${label}"]')`;
  // Intro sobre un botón de la barra lo pulsa, como en cualquier página; antes el atajo se la comía (I3-01).
  await run(`${transportBtn('Solo fondo')}.focus()`);
  await press('Enter', 0, '\r'); // con su carácter: así activa el botón, como el teclado de verdad
  check('Intro sobre un botón de la barra lo pulsa (aquí, «Solo fondo»)', (await live()).mode === 'clear', JSON.stringify(await live()));
  await press('Enter', 0, '\r');
  await run(`document.activeElement?.blur()`);
  check('«AL AIRE» va en su burbuja, al centro de la barra, y «Solo fondo» y «Negro» son iconos junto a cambiar de función', await run(`const s = document.querySelector('.scene-status').getBoundingClientRect(); const mid = (s.left + s.right) / 2; const m = document.querySelector('.scene-modes').getBoundingClientRect(); const b = document.querySelector('.brand').getBoundingClientRect(); return !document.querySelector('.scene-status button') && Math.abs(mid - innerWidth / 2) < innerWidth * 0.08 && m.left >= b.right && m.left - b.right < 16 && [...document.querySelectorAll('.scene-modes .mode-btn')].map((x) => x.querySelector('use').getAttribute('href').split('#')[1] + ':' + x.getAttribute('aria-label')).join() === 'text-t-slash:Solo fondo,pantalla-negra:Negro'`),
    await run(`return [...document.querySelectorAll('.scene-modes .mode-btn')].map((x) => x.title).join(' | ')`));
  await tapEl(transportBtn('Negro'));
  check('«Negro» pone la pantalla en negro, y la barra de arriba y el fondo lo dicen', (await live()).mode === 'black' && JSON.stringify(await pill()) === JSON.stringify(['NEGRO', 'black', 'black']) && await run(`return ${transportBtn('Negro')}.classList.contains('on')`));
  await tapEl(transportBtn('Negro'));
  check('y otro toque vuelve al contenido', (await live()).mode === 'live' && JSON.stringify(await pill()) === JSON.stringify(['● AL AIRE', 'live', 'live']));
  await tapEl(transportBtn('Solo fondo'));
  check('«Solo fondo» deja solo el fondo', (await live()).mode === 'clear' && JSON.stringify(await pill()) === JSON.stringify(['SOLO FONDO', 'clear', 'clear']) && await run(`return ${transportBtn('Solo fondo')}.classList.contains('on')`));
  await tapEl(transportBtn('Solo fondo'));
  check('y otro toque lo devuelve', (await live()).mode === 'live');

  console.log('\n1. Interfaz · En vivo (celular, 375 px)');
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
  await sleep(1800); // pasar del computador al celular vuelve a abrir la página
  const evShown = (selector) => `document.querySelector(${JSON.stringify(selector)})?.getClientRects().length > 0`;
  const evRow = (title) => `[...document.querySelectorAll('.ev-row')].find((r) => r.textContent.includes(${JSON.stringify(title)}))`;
  check('en el celular se abre «En vivo»: la vista, los mandos, el orden y la franja del pulgar; sin escenario, cola ni barra de abajo', await until(evShown('.ev-screen.stage'), 12) && await run(`return document.documentElement.dataset.disposicion === 'telefono-pie' && ${evShown('.ev-slot')} && ${evShown('.ev-list')} && ${evShown('.ev-next')} && !document.querySelector('.scene-bg, .transport-bar, .queue') && document.querySelector('.ev-pill').textContent === 'AL AIRE'`));
  check('Siguiente dice lo que pondrá', await run(`return document.querySelector('.ev-next small').textContent.includes('Salmos 23')`));
  await tapEl(`document.querySelector('.ev-next')`);
  await sleep(400);
  check('Siguiente pasa', (await live()).ref === 'Salmos 23:1');
  await tapEl(`document.querySelector('.ev-prev')`);
  await sleep(400);
  check('y Anterior vuelve', (await live()).ref === 'Juan 3:19');
  const evMode = (mode) => `document.querySelector('.ev-mode[data-mode=${mode}]')`;
  await tapEl(evMode('black'));
  check('«Negro» se llena de blanco y dice «Quitar», sin un píxel rojo, y Siguiente dice con qué vuelve', (await live()).mode === 'black' && await run(`const b = ${evMode('black')}; return b.textContent === 'Quitar' && b.getAttribute('aria-pressed') === 'true' && document.querySelector('.ev').dataset.state === 'black' && document.querySelector('.ev-pill').textContent === 'NEGRO' && document.querySelector('.ev-next small').textContent.startsWith('Vuelve con') && getComputedStyle(document.querySelector('.ev-pill')).backgroundColor === getComputedStyle(b).backgroundColor`));
  await tapEl(evMode('black'));
  check('«Quitar» devuelve lo que había', (await live()).mode === 'live' && (await live()).ref === 'Juan 3:19');
  await tapEl(evMode('clear'));
  check('«Solo fondo» también dice «Quitar»', (await live()).mode === 'clear' && await run(`return ${evMode('clear')}.textContent === 'Quitar' && document.querySelector('.ev-pill').textContent === 'SOLO FONDO'`));
  await tapEl(evMode('clear'));

  // Un toque accidental no hace nada (DESIGN.md 12 ter, regla 2).
  const rowCenter = await centerOf(`${evRow('Salmos 23')}.querySelector('.ev-row-main')`);
  await dragMouse(rowCenter.x, rowCenter.y, rowCenter.x + 20, rowCenter.y);
  check('si el dedo se mueve, no se marca nada', await run(`return !document.querySelector('.ev-row.marked')`));
  await chrome.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: rowCenter.x, y: rowCenter.y, button: 'left', buttons: 1, clickCount: 1 });
  await sleep(900);
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: rowCenter.x, y: rowCenter.y, button: 'left', buttons: 0, clickCount: 1 });
  await sleep(200);
  check('un toque muy largo tampoco', await run(`return !document.querySelector('.ev-row.marked')`));
  await tapEl(`${evRow('Salmos 23')}.querySelector('.ev-row-main')`);
  check('un toque en una fila solo la marca: lleva su ▶ y no sale al aire', (await live()).ref === 'Juan 3:19' && await run(`const r = ${evRow('Salmos 23')}; return r.classList.contains('marked') && getComputedStyle(r.querySelector('.ev-play')).display !== 'none'`));
  await tapEl(`${evRow('Salmos 23')}.querySelector('.ev-play')`);
  await sleep(300);
  check('el ▶ la pone al aire, la fila lo dice y aparece «Volver a…» en su sitio fijo', (await live()).ref === 'Salmos 23:1' && await run(`const r = ${evRow('Salmos 23')}; const b = document.querySelector('.ev-back'); return r.classList.contains('live') && !r.classList.contains('marked') && r.querySelector('.ev-tag').textContent === 'AL AIRE' && !b.hidden && b.textContent.includes('Juan 3:19')`));
  await tapEl(`document.querySelector('.ev-back')`);
  await sleep(400);
  check('y «Volver a…» deshace el salto', (await live()).ref === 'Juan 3:19' && await run(`return document.querySelector('.ev-back').hidden`));

  // La ranura de mandos: un pasaje de dos versículos, con sus casillas.
  const evCall = (type, payload = {}) => run(`const r = await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prueba': '1' }, body: JSON.stringify(${JSON.stringify({ type, payload })}) }); return JSON.stringify((await r.json()).result ?? null)`).then(JSON.parse);
  const versionId = await run(`return (await (await fetch('/api/state')).json()).bible.versions[0].id`);
  const twoId = (await evCall('order.add', { kind: 'verses', data: { versionId, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 17 } } })).id;
  await evCall('order.show', { id: twoId, step: 0 });
  await sleep(500);
  const cellsNow = () => run(`return JSON.stringify([...document.querySelectorAll('.ev-slot .ev-cell')].filter((c) => c.getClientRects().length && !c.classList.contains('ev-off')).map((c) => c.textContent + (c.classList.contains('on') ? '*' : c.classList.contains('nx') ? '>' : '')))`);
  check('los mandos de un pasaje: la versión, comparar, el capítulo, «Encima», sus versículos y «Juntos», en dos filas de alto fijo', await cellsNow() === JSON.stringify(['v. 16*', 'v. 17>', 'Juntos']) && await run(`const s = document.querySelector('.ev-slot'); return s.textContent.includes('Comparar') && s.textContent.includes('Juan 3') && s.textContent.includes('Encima') && s.textContent.includes('Más') && s.getBoundingClientRect().height === 67`), await cellsNow());
  await tapEl(`document.querySelector('.ev-slot .ev-cell.nx')`);
  await sleep(600);
  check('tocar el siguiente pasa a él', await cellsNow() === JSON.stringify(['v. 16', 'v. 17*', 'Juntos']), await cellsNow());
  await sleep(350);
  await tapEl(`[...document.querySelectorAll('.ev-slot .ev-cell')].find((c) => c.textContent === 'Juntos')`);
  await sleep(600);
  check('«Juntos» lo pone entero', await cellsNow() === JSON.stringify(['v. 16', 'v. 17', 'Juntos*']), await cellsNow());
  await evCall('order.remove', { id: twoId });
  await run(`await ${post('projection.show', { kind: 'testcard', data: {} })}`);
  await sleep(500);
  check('fuera del orden, «Volver al orden» lo dice en el mismo sitio', await run(`const b = document.querySelector('.ev-back'); return !b.hidden`));
  await tapEl(`document.querySelector('.ev-slot .ev-mas')`);
  check('«Más» abre la hoja con todos los mandos', await run(`const l = document.querySelector('.controls-layer'); return !l.hidden && document.querySelectorAll('.controls-pop .live-controls button').length === 5 && document.querySelector('.controls-pop').getClientRects().length > 0`));
  await clickAt(10, 10);
  check('y tocar fuera la cierra', await run(`return document.querySelector('.controls-layer').hidden`));

  // El deslizador: solo se arrastra su bola, se aplica al soltar y se cancela alejándose.
  const volumeNow = () => run(`return (await (await fetch('/api/state')).json()).live.volume`);
  const volumeStart = await volumeNow();
  const volBar = JSON.parse(await run(`const r = document.querySelector('.ev-vol .ev-slider').getBoundingClientRect(); return JSON.stringify({ left: r.left, width: r.width, y: r.top + r.height / 2 })`));
  const ballX = volBar.left + volBar.width * volumeStart;
  await clickAt(volBar.left + 4, volBar.y);
  check('tocar la barra del volumen no hace nada', await volumeNow() === volumeStart);
  await chrome.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: ballX - 4, y: volBar.y, button: 'left', buttons: 1, clickCount: 1 });
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: volBar.left + volBar.width / 2, y: volBar.y, button: 'left', buttons: 1 });
  check('arrastrar su bola no cambia nada hasta soltarla', await volumeNow() === volumeStart);
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: volBar.left + volBar.width / 2, y: volBar.y - 60, button: 'left', buttons: 1 });
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: volBar.left + volBar.width / 2, y: volBar.y - 60, button: 'left', buttons: 0, clickCount: 1 });
  await sleep(300);
  check('y alejarse 40 px la cancela', await volumeNow() === volumeStart);
  await dragMouse(ballX - 4, volBar.y, volBar.left + volBar.width / 2, volBar.y);
  const volumeHalf = await volumeNow();
  check('al soltarla, se aplica', Math.abs(volumeHalf - 0.5) < 0.1 && await run(`return document.querySelector('.ev-amount').textContent === ${JSON.stringify(`${Math.round(volumeHalf * 100)} %`)}`), String(volumeHalf));
  await run(`await ${post('projection.volume', { volume: 1 })}`);

  // Las capas: su estado y su cuenta, y se encienden y apagan con un toque; con tres o cuatro, cada una es su número y su icono.
  const clockForIsle = (await evCall('time.save', { type: 'timer', title: 'Isla', seconds: 300 })).id;
  const setLayer = (n, data) => evCall('layers.set', { n, kind: 'clock', data });
  await setLayer(1, { id: clockForIsle });
  check('una capa con un reloj dice su cuenta', await until(`document.querySelector('.ev-isle[data-n="1"] .ev-isle-name')?.textContent === '5:00'`, 8));
  await tapEl(`document.querySelector('.ev-isle[data-n="1"]')`);
  await sleep(300);
  const isleOn = () => run(`return (await (await fetch('/api/state')).json()).layers.slots[0].visible`);
  const isleBefore = await isleOn();
  await tapEl(`document.querySelector('.ev-isle[data-n="1"]')`);
  await sleep(300);
  check('un toque la enciende o la apaga', await isleOn() !== isleBefore && await run(`return document.querySelector('.ev-isle[data-n="1"]').classList.contains('on') === ${!isleBefore}`));
  await setLayer(2, { type: 'hora' });
  await setLayer(3, { type: 'hora' });
  check('con tres, cada una es su número y su icono, y el volumen pasa a ser un botón con su cifra', await until(`document.querySelector('.ev-capas').dataset.many === 'true' && ${evShown('.ev-isle[data-n="3"] .ev-isle-icon')} && !${evShown('.ev-isle[data-n="3"] .ev-isle-name')} && ${evShown('.ev-vol-btn')} && !${evShown('.ev-vol .ev-volume')}`, 8));
  await tapEl(`document.querySelector('.ev-vol-btn')`);
  check('que abre el volumen', await run(`return ${evShown('.modal .ev-volume')}`));
  await clickAt(10, 10);
  await chrome.send('Page.reload', {});
  await sleep(1500);
  check('al abrir la página con capas ya puestas, salen en su orden', await until(`document.querySelectorAll('.ev-isle[data-n]').length === 3`, 10) && await run(`return [...document.querySelectorAll('.ev-isle[data-n]')].map((b) => b.dataset.n).join() === '1,2,3'`));
  for (const n of [1, 2, 3]) await evCall('layers.clear', { n });
  await evCall('time.remove', { id: clockForIsle });
  const juan = await run(`return (await (await fetch('/api/state')).json()).order.items.find((i) => i.title === 'Juan 3:19').id`);
  await evCall('order.show', { id: juan });
  await sleep(500);

  // Un módulo sube entre la vista y la franja, sin fondo oscuro: lo que está al aire y Siguiente siguen vivos.
  // En un módulo, lo mismo: lo que su lista corta no responde (regla 2), y un nombre largo se corta por el medio (regla 9).
  await goTo('biblia');
  await sleep(600);
  const cutVerse = JSON.parse(await run(`const verses = [...document.querySelectorAll('.drawer .verse')].filter((v) => v.getClientRects().length);
    let list = verses[0]; do { list = list.parentElement; } while (!/auto|scroll/.test(getComputedStyle(list).overflowY));
    const end = list.getBoundingClientRect().bottom;
    const v = verses.find((x) => { const r = x.getBoundingClientRect(); return r.top < end - 6 && r.bottom > end + 2; }) || verses.find((x) => x.getBoundingClientRect().bottom > end);
    if (v.getBoundingClientRect().top >= end - 6) list.scrollTop += v.getBoundingClientRect().top - end + 10;
    const r = v.getBoundingClientRect();
    return JSON.stringify({ n: v.dataset.n, x: r.left + r.width / 2, y: (r.top + end) / 2 });`));
  await sleep(400);
  await clickAt(cutVerse.x, cutVerse.y);
  await sleep(300);
  check('un versículo que su lista corta no responde', await run(`return !document.querySelector('.drawer .verse[data-n="${cutVerse.n}"]').classList.contains('sel')`), cutVerse.n);
  await goTo('orden');
  await sleep(500);
  check('un módulo abierto sube entre la vista y la franja, con lo que está al aire y Siguiente a la vista, y sin fondo oscuro', await drawerOpen() && await run(`const d = document.querySelector('.drawer').getBoundingClientRect(); const v = document.querySelector('.ev-screen').getBoundingClientRect(); const n = document.querySelector('.ev-next').getBoundingClientRect(); return d.top >= v.bottom && d.bottom <= n.top && v.width < 200 && ${evShown('.ev-info')} && !document.querySelector('.drawer-backdrop')?.isConnected && !${evShown('.ev-list')}`));
  await tapEl(`[...document.querySelectorAll('.dock-item')].find((b) => b.textContent === 'En vivo')`);
  check('y «En vivo» lo cierra', !await drawerOpen() && await run(`return ${evShown('.ev-list')} && [...document.querySelectorAll('.dock-item')].find((b) => b.textContent === 'En vivo').classList.contains('on')`));
  await goTo('biblia');
  await sleep(600);
  check('en el teléfono, un módulo enseña solo lo esencial', await run(`const d = document.querySelector('.drawer'); return d.classList.contains('compact') && !d.classList.contains('wide')`));
  await click(`document.querySelector('.drawer-wide')`);
  await sleep(200);
  check('ampliado, tapa la vista; Siguiente sigue ahí', await run(`return document.querySelector('.drawer').classList.contains('wide') && !${evShown('.ev-screen')} && ${evShown('.ev-next')}`));
  await click(`document.querySelector('.drawer-wide')`);
  await goTo('ajustes');
  await sleep(500);
  check('Ajustes se abre siempre ampliado, sin el botón de reducir', await run(`const d = document.querySelector('.drawer'); return d.classList.contains('wide') && !d.classList.contains('compact') && document.querySelector('.drawer-wide').hidden`));
  await goTo('biblia');
  await sleep(300);
  check('y al volver a otro módulo, vuelve a su tamaño', await run(`return document.querySelector('.drawer').classList.contains('compact')`));
  await tapEl(`[...document.querySelectorAll('.dock-item')].find((b) => b.textContent === 'En vivo')`);
  await tapEl(`[...document.querySelectorAll('.dock-item')].find((b) => b.textContent === 'Módulos')`);
  check('lo que no cabe en el dock, en «Módulos»', await run(`return [...document.querySelectorAll('.menu button')].some((b) => b.textContent.includes('Tiempo'))`));
  await run(`document.querySelector('.menu')?.remove()`);

  // Acostado: el dock a la izquierda, sin rehacer nada.
  await run(`document.querySelector('.ev-list').dataset.same = 'si'`);
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 812, height: 375, deviceScaleFactor: 1, mobile: true });
  await sleep(500);
  check('al girarlo, las mismas piezas: el dock a la izquierda, la vista, y la lista y Siguiente a la derecha', await run(`const r = (s) => document.querySelector(s).getBoundingClientRect(); return document.documentElement.dataset.disposicion === 'telefono-acostado' && document.querySelector('.ev-list').dataset.same === 'si' && r('.dockbar').right <= r('.ev-screen').left && r('.ev-screen').right <= r('.ev-next').left && r('.ev-mode').bottom <= innerHeight && r('.ev-next').bottom <= innerHeight`));
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
  await sleep(500);

  // Fase 49: en el módulo Orden de un móvil, un toque solo marca (DESIGN.md, 12 ter, regla 2): solo la fila marcada lleva ▶, y
  // poner al aire un paso son dos toques.
  await tapEl(`document.querySelector('.dock-item[data-id=orden]')`);
  await until(`document.querySelector('.ws[data-module=orden] .orow')`, 10);
  await sleep(400);
  const quietRow = `[...document.querySelectorAll('.ws[data-module=orden] .orow')].find((r) => !r.classList.contains('live') && Number(r.querySelector('small')?.textContent.match(/\\d+ vers/)?.[0].split(' ')[0]) >= 2) || [...document.querySelectorAll('.ws[data-module=orden] .orow')].find((r) => !r.classList.contains('live'))`;
  const rowPlay = `(${quietRow}).querySelector('.icon-btn[aria-label^="Proyectar"]')`;
  check('en un móvil, una fila sin marcar del Orden no lleva ▶', await run(`return Boolean(${quietRow}) && !(${rowPlay})?.getClientRects().length`));
  const airBefore = await live();
  await tapEl(quietRow);
  check('al tocarla se marca y lleva su ▶, y lo que está al aire no cambia', await until(`(${quietRow})?.classList.contains('selected') && (${rowPlay})?.getClientRects().length > 0`, 10) && JSON.stringify(await live()) === JSON.stringify(airBefore));
  const stepThumb = `document.querySelector('.ws[data-module=orden] .odetail .slide')`;
  await until(stepThumb, 10);
  await tapEl(stepThumb);
  await sleep(400);
  check('tocar un paso solo lo marca', await run(`return ${stepThumb}.classList.contains('armed')`) && JSON.stringify(await live()) === JSON.stringify(airBefore));
  await tapEl(stepThumb);
  await sleep(500);
  check('y un segundo toque lo pone al aire', (await live()).ref !== airBefore.ref || (await live()).step !== airBefore.step, JSON.stringify(await live()));
  await tapEl(`document.querySelector('.dock-item[aria-label="En vivo"]')`);
  await sleep(400);
  await tapEl(`document.querySelector('.ev-back')`);
  await sleep(500);
  check('«Volver a…» también deshace ese paso', (await live()).ref === airBefore.ref, JSON.stringify(await live()));

  // Al cambiar de red el navegador sigue «en línea» y la conexión vieja queda muerta: el aviso de que volvió la red la
  // rehace en el momento, aunque Manna aún no la diera por perdida (antes esperaba al vigilante, hasta 30 s).
  await run(`window.__abiertas = 0; const ES = window.EventSource; window.EventSource = class extends ES { constructor(...a) { super(...a); window.__abiertas++; } };`);
  await run(`window.dispatchEvent(new Event('online'))`);
  check('al cambiar de red (otro wifi, o de wifi a datos) rehace la conexión en el momento', await until(`window.__abiertas === 1 && document.querySelector('.ev').dataset.state !== 'offline'`, 5));

  // Sin conexión: sin barra nueva, para que nada se mueva. (Lleva 13 s: es lo que tarda en darse por perdida.)
  await run(`window.dispatchEvent(new Event('pagehide'))`); // suelta la conexión: el servidor deja de oírse
  check('sin noticias del servidor en 12 s, la pastilla lo dice en gris, la vista se atenúa y Siguiente se apaga', await until(`document.querySelector('.ev').dataset.state === 'offline' && document.querySelector('.ev-pill').textContent === 'SIN CONEXIÓN' && document.querySelector('.ev-next').disabled && document.querySelector('.ev-next').textContent.includes('Reconectando')`, 45) && await run(`return !${evShown('.offline-bar')} && getComputedStyle(document.querySelector('.ev-screen')).opacity < 1`));
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
  await sleep(1800);

  console.log('\n1. Interfaz · Buscar en todo');
  {
    const layerOpen = () => run(`return !document.querySelector('.finder-layer').hidden && document.body.classList.contains('finding')`);
    const seen = () => run(`return JSON.stringify([...document.querySelectorAll('.finder-list .finder-group, .finder-list .finder-row')].map(e => e.classList.contains('finder-group') ? '# ' + e.textContent : e.querySelector('strong')?.textContent))`).then(JSON.parse);
    const ask = async (q) => { await run(`const i = document.querySelector('.finder-input input'); i.value = ${JSON.stringify(q)}; i.dispatchEvent(new Event('input'));`); await sleep(800); };
    const ctrlK = async () => { for (const t of ['keyDown', 'keyUp']) await chrome.send('Input.dispatchKeyEvent', { type: t, key: 'k', code: 'KeyK', modifiers: 2, windowsVirtualKeyCode: 75 }); await sleep(300); };
    await run(`document.activeElement?.blur()`);
    await ctrlK();
    check('Ctrl K abre «Buscar en todo», con el cursor en su campo', await layerOpen() && await run(`return document.activeElement === document.querySelector('.finder-input input')`));
    await ask('jn 3 16');
    let rows = await seen();
    check('una cita sale en «Biblia»', rows[0] === '# Biblia' && rows[1] === 'Juan 3:16', JSON.stringify(rows));
    await ask('de tal manera amo');
    rows = await seen();
    check('unas palabras buscan el texto de la Biblia, con lo hallado resaltado', rows[1] === 'Juan 3:16' && await run(`return document.querySelector('.finder-row mark')?.textContent === 'de tal manera amó'`), JSON.stringify(rows));
    await ask('3');
    rows = await seen();
    check('un número busca el himno', rows.includes('# Himnario') && rows[rows.indexOf('# Himnario') + 1]?.startsWith('3 · '), JSON.stringify(rows));
    await ask('luz');
    check('en el escritorio, los grupos principales (Biblia, Himnario, Medios) van en columnas, uno al lado de otro', await run(`const c = [...document.querySelectorAll('.finder-col')]; return document.querySelector('.finder').classList.contains('wide') && c.length >= 2 && c.every(e => Math.abs(e.getBoundingClientRect().top - c[0].getBoundingClientRect().top) < 2) && c[1].getBoundingClientRect().left >= c[0].getBoundingClientRect().right`), JSON.stringify(await seen()));
    await ask('sal 23 2');
    await press('Enter');
    check('Intro proyecta el primero y cierra la búsqueda', (await live()).ref === 'Salmos 23:2' && !await layerOpen());
    await tapEl(`document.querySelector('.finder-chip')`);
    await ask('3');
    await tapEl(`[...document.querySelectorAll('.finder-row')].find(r => r.textContent.startsWith('3 · '))`);
    const rowActs = () => run(`const r = [...document.querySelectorAll('.finder-row')].find(r => r.textContent.startsWith('3 · ')); return JSON.stringify({ on: r.classList.contains('on'), marked: document.querySelectorAll('.finder-row.on').length, acts: [...r.querySelectorAll('.finder-acts button')].map((b) => [b.getAttribute('aria-label'), b.getClientRects().length > 0, Math.round(b.getBoundingClientRect().width)]), others: [...document.querySelectorAll('.finder-row:not(.on) .finder-acts button')].filter((b) => b.getClientRects().length > 0).length, prep: Boolean(document.querySelector('.prep')) })`).then(JSON.parse);
    const marked = await rowActs();
    check('un toque marca la fila, con su ▶ y su + a la vista, sin proyectar (y sin tarjeta «Preparado»)', await layerOpen() && marked.on && marked.marked === 1 && marked.acts.length === 2 && marked.acts.every(([, shown]) => shown) && marked.others === 0 && !marked.prep && (await live()).ref === 'Salmos 23:2', JSON.stringify(marked));
    const count = (await live()).order.length;
    await tapEl(`document.querySelector('.finder-row.on .finder-acts button[aria-label^="Añadir"]')`);
    const added = await run(`return (await (await fetch('/api/state')).json()).order.items.at(-1)`);
    check('el + de la fila marcada añade el himno al orden, y la búsqueda sigue abierta', (await live()).order.length === count + 1 && added?.kind === 'song' && added.data.number === 3 && await layerOpen());
    if (added?.id) await run(`await ${post('order.remove', { id: 'ID' })}`.replace('"ID"', JSON.stringify(added.id)));
    await tapEl(`document.querySelector('.finder-row.on .finder-acts button[aria-label^="Proyectar"]')`);
    check('el ▶ de la fila marcada proyecta el himno y cierra la búsqueda', (await live()).kind === 'song' && !await layerOpen(), JSON.stringify(await live()));
    await tapEl(`document.querySelector('.finder-chip')`);
    await ask('3');
    await tapEl(`[...document.querySelectorAll('.finder-row')].find(r => r.textContent.startsWith('3 · '))`);
    await clickAt(20, 780);
    check('tocar fuera cierra la búsqueda', !await layerOpen());
    await tapEl(`document.querySelector('.finder-chip')`);
    await ask('jn 3 16');
    await tapEl(`document.querySelector('.finder-row')`, 2);
    check('doble clic en un resultado lo proyecta y cierra la búsqueda', (await live()).ref === 'Juan 3:16' && !await layerOpen());
    await ctrlK();
    await press('Escape');
    check('Esc cierra la búsqueda', !await layerOpen());
    await run(`await ${post('order.show', { id: 'ID' })}`.replace('"ID"', JSON.stringify(juan)));
    await sleep(400);
  }

  console.log('\n1. Interfaz · Teclado');
  {
    await goTo('orden');
    await sleep(500);
    check('al abrir un módulo, el foco entra en su cajón', await run(`return document.querySelector('.drawer').contains(document.activeElement)`));
    await run(`document.querySelector('.ws[data-module=orden] .orow:not(.selected)').focus()`);
    const rowId = await run(`return document.activeElement.dataset.id`);
    await press('Enter');
    await sleep(500);
    check('una fila del orden del culto se alcanza con Tab y se abre con Intro', await run(`const r = document.querySelector('.ws[data-module=orden] .orow[data-id="${rowId}"]'); return r.getAttribute('role') === 'button' && r.getAttribute('aria-expanded') === 'true' && document.activeElement === r`));
    await press('Escape');
    await sleep(400);
    check('Esc cierra el cajón y el foco vuelve a su botón del dock', await run(`return document.querySelector('.drawer').hidden && document.activeElement === document.querySelector('.dock-item[data-id=orden]')`));
    await goTo('orden');
    await sleep(400);
  }

  console.log('\n1. Interfaz · Biblia: comparar versiones');
  const cmp = `document.querySelector('.ws[data-module=biblia]')`;
  const headBtn = (label) => `[...${cmp}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes(${JSON.stringify(label)}))`;
  check('el Comparador ya no es un módulo del dock: es «Comparar», dentro de la Biblia', await run(`return !document.querySelector('.dock-item[data-id=comparador]')`));
  await goTo('biblia');
  await sleep(800);
  check('«Comparar» empieza apagado: sin segunda versión a la vista', await run(`return ${cmp}.querySelector('.cmp-bar').hidden && !${cmp}.querySelector('.verse.two') && ${headBtn('Comparar')}.getAttribute('aria-pressed') === 'false'`));
  await click(headBtn('Comparar'));
  await sleep(1500);
  check('al encenderlo propone dos versiones distintas', await run(`return ${headBtn('Comparar')}.getAttribute('aria-pressed') === 'true' && !${cmp}.querySelector('.cmp-bar').hidden && ${cmp}.querySelector('.ws-head select').value === ${JSON.stringify(VERSION)} && ${cmp}.querySelector('.cmp-bar select').value === 'version-de-prueba'`));
  await run(`const i = ${cmp}.querySelector('.search input'); i.value = 'jn 3 16'; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));`);
  await sleep(1200);
  check('junto a cada versículo se lee el de la otra versión, y avisa si falta', await run(`const row = (n) => ${cmp}.querySelector('.verse[data-n="' + n + '"]'); return row(16).children.length === 3 && row(16).children[2].textContent.startsWith('Porque tanto amó') && Boolean(row(17).querySelector('.absent'))`));
  await click(`${cmp}.querySelector('.seg [data-layout=rows]')`);
  await sleep(300);
  check('la disposición se elige antes de proyectar', await run(`return ${cmp}.querySelector('.seg [data-layout=rows]').classList.contains('on') && !${cmp}.querySelector('.seg [data-layout=columns]').classList.contains('on')`));
  await click(`${cmp}.querySelector('.abar .btn.primary')`);
  await sleep(700);
  let on = await shown();
  check('proyecta el pasaje en las dos versiones', on.item.kind === 'compare' && on.item.reference === 'Juan 3:16' && on.item.sides[1].verses[0].text.startsWith('Porque tanto amó') && on.live.layout === 'rows' && (await text('.scene-caption')) === 'Juan 3:16 (RV1909 · Versión de prueba)');
  await click(`[...${LIVE}.querySelectorAll('button')].find(b => b.textContent.includes('Lado a lado'))`);
  await sleep(500);
  on = await shown();
  check('la disposición también se cambia al aire', on.live.layout === 'columns' && await run(`return document.querySelector('.scene-bg > .stage .cmp').dataset.layout === 'columns'`));
  await press('ArrowRight');
  on = await shown();
  check('"siguiente" sigue leyendo en las dos, y dice cuándo una no tiene el versículo', on.item.reference === 'Juan 3:17' && on.item.sides[1].verses.length === 0 && await run(`return document.querySelector('.scene-bg > .stage .cmp-absent').textContent === 'Este pasaje no está en Versión de prueba'`));
  await click(`[...${cmp}.querySelectorAll('.abar .btn')].find(b => b.textContent.includes('Añadir'))`);
  await sleep(600);
  on = await shown();
  const added = on.order.find((i) => i.kind === 'compare');
  check('se añade al orden como elemento propio, con sus dos versiones', Boolean(added) && added.subtitle === 'RV1909 · Versión de prueba' && added.data.layout === 'rows');
  await click(headBtn('Comparar'));
  await sleep(1200);
  check('al apagarlo, la Biblia vuelve a una versión', await run(`return ${cmp}.querySelector('.cmp-bar').hidden && !${cmp}.querySelector('.verse.two')`));

  console.log('\n1. Interfaz · Biblia: «Varios»');
  await click(headBtn('Varios'));
  await click(`${cmp}.querySelector('.verse[data-n="3"]')`);
  check('con «Varios», el primer toque marca dónde empieza el tramo y lo dice', await run(`return ${headBtn('Varios')}.getAttribute('aria-pressed') === 'true' && ${cmp}.querySelector('.multi-hint').textContent.startsWith('Desde el 3') && ${cmp}.querySelector('.verse[data-n="3"]').classList.contains('anchor')`));
  await click(`${cmp}.querySelector('.verse[data-n="5"]')`);
  check('y el segundo lo cierra: del 3 al 5', await run(`return ${cmp}.querySelector('.sel-ref').textContent === 'Juan 3:3-5' && ${cmp}.querySelectorAll('.verse.sel').length === 3 && !${cmp}.querySelector('.verse.anchor') && ${cmp}.querySelector('.multi-hint').textContent.startsWith('Toca el primer')`));
  await click(headBtn('Varios'));
  check('apagado, un toque vuelve a elegir un solo versículo', await run(`${cmp}.querySelector('.verse[data-n="7"]').click(); return ${cmp}.querySelector('.multi-hint').hidden && ${cmp}.querySelector('.sel-ref').textContent === 'Juan 3:7'`));

  console.log('\n1. Interfaz · Biblia al aire (versión, comparar y otro versículo desde los mandos)');
  {
    const ref = (book, chapter, a, b = a) => ({ book, chapter, verseStart: a, verseEnd: b });
    const verses = (r) => ({ kind: 'verses', data: { versionId: VERSION, ref: r } });
    // Tres elementos propios en el orden, que se quitan al terminar: uno de un paso, otro de un paso y otro de tres.
    for (const r of [ref(43, 3, 16), ref(19, 23, 1), ref(43, 3, 16, 18)]) await run(`await ${post('order.add', verses(r))}`);
    const [one, next, three] = (await shown()).order.slice(-3).map((i) => i.id);
    const bar = `${LIVE}.querySelector('.bible-bar')`;
    const barBtn = (n) => `${bar}.querySelectorAll('.bar-btn')[${n}]`;
    const menuNow = () => run(`return JSON.stringify([...document.querySelectorAll('.menu button')].map((b) => b.textContent))`).then(JSON.parse);
    const pop = `document.querySelector('.verse-pop')`;
    const cell = (n) => `${pop}.querySelector('.vp-n[data-n="${n}"]')`;
    const liveCells = () => run(`return [...${pop}.querySelectorAll('.vp-n.live')].map((b) => b.textContent).join()`);

    await run(`await ${post('order.show', { id: one })}`);
    await sleep(600);
    check('un pasaje al aire trae tres botones: versión, comparar y versículos', await run(`const b = [...${bar}.querySelectorAll('.bar-btn')]; return b.length === 3 && b[0].textContent.trim() === 'RV1909' && b[2].textContent.trim() === 'Juan 3:16' && !b[1].disabled`));

    // Versión: se cambia al aire sin salir del orden; «Siguiente» sigue por el orden.
    await tapEl(barBtn(0));
    check('«Versión» ofrece las versiones instaladas y marca la que está al aire', JSON.stringify(await menuNow()) === JSON.stringify(['Reina-Valera 1909 (RV1909)al aire', 'Versión de prueba']), JSON.stringify(await menuNow()));
    const uid = (await shown()).item.uid;
    await menuItem('Reina-Valera 1909');
    await sleep(500);
    check('elegir la versión que ya está al aire no hace nada', (await shown()).item.uid === uid);
    await tapEl(barBtn(0));
    await menuItem('Versión de prueba');
    await sleep(600);
    let on = await shown();
    check('elegir otra versión pone el mismo pasaje en ella y sigue en su sitio del orden', on.item.kind === 'verses' && on.item.versionId === 'version-de-prueba' && on.item.source.orderId === one && on.item.source.step === 0 && (await text('.scene-caption')) === 'Juan 3:16 (Versión de prueba)');
    check('el elemento del orden no cambia', on.order.find((i) => i.id === one).data.versionId === VERSION);
    await press('ArrowRight');
    on = await shown();
    check('«Siguiente» sigue por el orden, y el elemento que viene se proyecta en su versión', on.item.source.orderId === next && on.item.versionId === VERSION && on.item.reference === 'Salmos 23:1');

    // Comparar: dentro de un elemento de varios pasos, los pasos siguen en la comparación.
    await run(`await ${post('order.show', { id: three })}`);
    await sleep(500);
    await tapEl(barBtn(1));
    check('«Comparar» ofrece las demás versiones, sin «Una sola» mientras no se compara', JSON.stringify(await menuNow()) === JSON.stringify(['Versión de prueba']), JSON.stringify(await menuNow()));
    await menuItem('Versión de prueba');
    await sleep(600);
    on = await shown();
    check('elegirla pone el pasaje en las dos versiones, sin salir del orden', on.item.kind === 'compare' && on.item.source.orderId === three && on.item.source.step === 0 && on.item.sides[1].versionId === 'version-de-prueba' && await run(`return ${barBtn(1)}.classList.contains('on') && ${barBtn(1)}.textContent.trim() === 'Versión de prueba'`));
    await press('ArrowRight');
    on = await shown();
    check('«Siguiente» sigue por el orden dentro del mismo elemento, en las dos versiones', on.item.kind === 'compare' && on.item.source.orderId === three && on.item.source.step === 1 && on.item.reference === 'Juan 3:17' && on.item.sides[1].verses.length === 0);
    await tapEl(barBtn(1));
    check('con una comparación al aire, el menú añade «Una sola»', JSON.stringify(await menuNow()) === JSON.stringify(['Una sola', 'Versión de pruebaal aire']), JSON.stringify(await menuNow()));
    await menuItem('Una sola');
    await sleep(600);
    on = await shown();
    check('«Una sola» vuelve al pasaje en la primera versión, en el mismo paso del orden', on.item.kind === 'verses' && on.item.versionId === VERSION && on.item.source.orderId === three && on.item.source.step === 1 && on.order.find((i) => i.id === three).kind === 'verses');
    await press('ArrowRight');
    on = await shown();
    check('y «Siguiente» sigue con el versículo 18, del orden', on.item.source.orderId === three && on.item.source.step === 2 && on.item.reference === 'Juan 3:18');

    // Versículos: la capa con los números del capítulo.
    await tapEl(barBtn(2), 2); // un doble clic rápido no abre dos capas
    await sleep(700);
    check('«Versículos» abre una capa con los números del capítulo y marca el que está al aire', await run(`return document.querySelectorAll('.verse-pop').length === 1 && ${pop}.querySelector('.vp-title').textContent === 'Juan 3' && ${pop}.querySelectorAll('.vp-n').length === 36`) && (await liveCells()) === '18');
    check('el foco entra en la capa, en el número que está al aire', await run(`return document.activeElement === ${cell(18)}`));
    await press('ArrowRight');
    check('las flechas mueven el foco por la rejilla, sin pasar el versículo al aire', await run(`return document.activeElement === ${cell(19)}`) && (await shown()).item.reference === 'Juan 3:18');
    await tapEl(cell(20));
    await sleep(600);
    on = await shown();
    check('un toque proyecta ese versículo y lo saca del orden', on.item.kind === 'verses' && on.item.reference === 'Juan 3:20' && on.item.source.orderId === null && (await liveCells()) === '20' && await run(`return Boolean(${pop})`));
    await run(`${cell(22)}.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true }))`);
    await sleep(600);
    on = await shown();
    check('Mayús + clic amplía el tramo desde lo que está al aire: 20 a 22', on.item.reference === 'Juan 3:20-22' && (await liveCells()) === '20,21,22');
    await run(`${cell(25)}.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))`);
    await sleep(700);
    await run(`${cell(25)}.dispatchEvent(new PointerEvent('pointerup', { bubbles: true })); ${cell(25)}.click()`);
    await sleep(600);
    on = await shown();
    check('un toque largo también amplía el tramo (y el clic que lo sigue no lo deshace): 20 a 25', on.item.reference === 'Juan 3:20-25' && (await liveCells()) === '20,21,22,23,24,25');
    await run(`${pop}.querySelector('.icon-btn[aria-label="Capítulo siguiente"]').click()`);
    await sleep(700);
    check('las flechas de la capa cambian de capítulo sin proyectar', await run(`return ${pop}.querySelector('.vp-title').textContent === 'Juan 4' && ${pop}.querySelectorAll('.vp-n.live').length === 0`) && (await shown()).item.reference === 'Juan 3:20-25');
    await press('Escape');
    check('Esc cierra la capa, y no el cajón de la Biblia', await run(`return !${pop} && document.querySelector('.drawer').getClientRects().length > 0`));
    await tapEl(barBtn(2));
    await sleep(600);
    await clickAt(10, 10);
    check('y tocar fuera también', await run(`return !${pop}`));
    // Las flechas de capítulo se apagan en el primero de la Biblia y en el último.
    for (const [r, which] of [[ref(1, 1, 1), 'anterior'], [ref(66, 22, 21), 'siguiente']]) {
      await run(`await ${post('projection.show', verses(r))}`);
      await sleep(400);
      await tapEl(barBtn(2));
      await sleep(600);
      check(`en ${which === 'anterior' ? 'Génesis 1' : 'Apocalipsis 22'}, la flecha «${which}» está apagada y la otra no`, await run(`const b = (n) => ${pop}.querySelector('.icon-btn[aria-label="Capítulo ' + n + '"]'); return b('anterior').disabled === ${which === 'anterior'} && b('siguiente').disabled === ${which === 'siguiente'}`));
      await press('Escape');
    }
    await run(`await ${post('projection.show', verses(ref(43, 3, 20, 25)))}`);
    await sleep(400);
    // «Siguiente», ahora fuera del orden, sigue leyendo por la Biblia.
    await press('ArrowRight');
    check('fuera del orden, «Siguiente» sigue por la Biblia', (await shown()).item.reference === 'Juan 3:26');

    // En el celular, los mismos botones están en la capa de mandos y la rejilla cabe sobre ella.
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
    await sleep(700);
    await openControls();
    await tapEl(`document.querySelector('.controls-pop .bar-btn:nth-child(3)')`);
    await sleep(700);
    check('en el celular, la capa de versículos se abre sobre la de mandos y cabe en la pantalla', await run(`const r = ${pop}?.getBoundingClientRect(); return Boolean(r) && r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight && !document.querySelector('.controls-layer').hidden`));
    await tapEl(cell(30));
    await sleep(600);
    check('con el dedo, un toque proyecta el versículo', (await shown()).item.reference === 'Juan 3:30');
    await clickAt(4, 4);
    check('tocar fuera cierra la capa de versículos y deja la hoja de mandos: una a la vez', await run(`return !${pop} && !document.querySelector('.controls-layer').hidden`));
    await tapEl(`document.querySelector('.controls-pop .bar-btn:nth-child(3)')`);
    await sleep(600);
    await press('Escape');
    check('Esc cierra la capa de versículos y deja abierta la de mandos', await run(`return !${pop} && !document.querySelector('.controls-layer').hidden`));
    await closeControls();
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(600);
    for (const id of [one, next, three]) await run(`await ${post('order.remove', { id })}`);
  }

  }

  // ---- Grupo «biblioteca» (1): imágenes, videos y audios ----
  if (inGroup('biblioteca')) {
  // El Presentador necesita un versículo en el orden del culto (en el grupo «control» lo pone la Biblia).
  await run(`return await ${post('order.add', { kind: 'verses', data: { versionId: VERSION, ref: { book: 43, chapter: 3, verseStart: 19, verseEnd: 19 } } })}`);
  console.log('\n1. Interfaz · Medios (imágenes)');
  await goTo('medios');
  await sleep(500);
  const med = `document.querySelector('.ws[data-module=medios]')`;
  check('sin nada, Medios invita a subir lo que sea y no muestra ningún grupo ni barra', await run(`const g = [...${med}.querySelectorAll('.media-group')]; return ${med}.querySelector('.empty').textContent.includes('Aún no hay nada en Medios') && g.length === 4 && g.every((x) => x.hidden) && ${med}.querySelectorAll('.media-bar').length === 4 && [...${med}.querySelectorAll('.media-bar')].every((b) => b.hidden)`));
  check('la cabecera trae el enlace de YouTube, un solo «Subir» y las categorías, sin pestañas ni campos de archivo por tipo', await run(`const head = ${med}.querySelector('.ws-head'); const input = ${med}.querySelector(':scope > input[type=file]'); const chips = [...${med}.querySelectorAll('.media-cats .chip')].map((c) => c.textContent); return head.querySelector('h1').textContent === 'Medios' && Boolean(head.querySelector('.media-entry .yt-add')) && head.querySelector('.btn.media-upload').textContent.trim() === 'Subir' && !${med}.querySelector('.media-tabs') && Boolean(input) && ['image/png', '.mp4', '.mp3', '.pdf', '.pptx'].every((t) => input.accept.includes(t)) && [...${med}.querySelectorAll('input[type=file]')].filter((i) => !i.accept.includes('.srt')).length === 1 && chips.join() === 'Principal0,Nueva categoría' && ${med}.querySelector('.media-cats .chip.on').dataset.category === ''`), await run(`const input = ${med}.querySelector(':scope > input[type=file]'); const head = ${med}.querySelector('.ws-head'); return JSON.stringify({ h1: head.querySelector('h1').textContent, yt: Boolean(head.querySelector('.media-entry .yt-add')), up: head.querySelector('.btn.media-upload')?.textContent, tabs: Boolean(${med}.querySelector('.media-tabs')), accept: input?.accept, files: ${med}.querySelectorAll('input[type=file]').length, on: ${med}.querySelector('.media-cats .chip.on')?.dataset.category })`));
  // Dos imágenes hechas aquí mismo: una apaisada más grande de lo que se guarda y un cartel vertical.
  const wide = path.join(tmp, 'anuncios_de-octubre.png');
  const tall = path.join(tmp, 'cartel vertical.png');
  fs.writeFileSync(wide, examplePoster(3000, 1000));
  fs.writeFileSync(tall, examplePoster(600, 900, [[15, 118, 110], [202, 138, 4]]));
  await chooseFiles(MEDIA_FILES, [wide, tall]);
  await sleep(600);
  check('al elegir archivos propone un nombre para cada imagen', await run(`return ${modal}.querySelector('h2').textContent === 'Subir 2 imágenes' && [...${modal}.querySelectorAll('.up-row input')].map(i => i.value).join('|') === 'anuncios de octubre|cartel vertical'`));
  check('prepara cada imagen en el propio dispositivo antes de enviarla', await until(`[...${modal}.querySelectorAll('.up-row small')].every(s => s.textContent.startsWith('Lista')) && !${modal}.querySelector('.btn.primary').disabled`));
  await run(`const i = ${modal}.querySelector('.up-row input'); i.value = 'Anuncios de octubre';`);
  // Con campos para escribir: tocar fuera, o soltar fuera al seleccionar lo escrito, no la cierra; Enter la confirma.
  await clickAt(10, 10);
  await sleep(200);
  const nameBox = JSON.parse(await run(`const r = ${modal}.querySelector('.up-row input').getBoundingClientRect(); return JSON.stringify({ x: r.left + 20, y: r.top + r.height / 2 })`));
  await dragMouse(nameBox.x, nameBox.y, 10, 10);
  check('una ventana con campos no se cierra al tocar fuera ni al soltar fuera un arrastre', await run(`return Boolean(${modal}) && ${modal}.querySelector('.up-row input').value === 'Anuncios de octubre'`));
  await run(`${modal}.querySelector('.up-row input').focus()`);
  await press('Enter');
  check('sube las imágenes y cierra la ventana; salen en su grupo, con su título y su cuenta', await until(`!${modal} && ${med}.querySelectorAll('.media-card').length === 2`) && JSON.stringify(await groupsNow()) === JSON.stringify(['Imágenes 2']) && await run(`return ${med}.querySelector('.media-body > :first-child').textContent === ''`));
  let lib = JSON.parse(await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify(s.media.images)`));
  const ad = lib.find((i) => i.name === 'Anuncios de octubre');
  check('la imagen grande llega reducida y con su miniatura; la pequeña, con su tamaño', Boolean(ad) && ad.width === 2560 && ad.height === 853 && Boolean(ad.thumb) && lib.some((i) => i.name === 'cartel vertical' && i.width === 600 && i.height === 900), lib.map((i) => `${i.name} ${i.width}×${i.height}`).join(', '));
  const adCard = `${med}.querySelector('.media-card[data-id="${ad?.id}"]')`;
  await click(`${adCard}.querySelector('.media-pick')`);
  await sleep(500);
  check('al elegir una imagen queda con su borde cian y aparecen sus acciones, sin el ajuste: se elige en la vista previa', await run(`return ${adCard}.classList.contains('selected') && !document.querySelector('.prep') && !${med}.querySelector('.media-bar').hidden && !${med}.querySelector('.media-bar .fit')`));
  const imageSee = `${med}.querySelector('.media-bar[data-panel=imagenes] .deck-see')`;
  const imageSide = `${med}.querySelector('.deck-side[aria-label="Previsualizar imagen"]')`;
  check('la vista previa no se abre sola: la barra ofrece «Previsualizar imagen»', await run(`return ${imageSide}.hidden && ${imageSee}.textContent === 'Previsualizar imagen'`));
  const cardWidth = (card) => run(`return ${card}.getBoundingClientRect().width`);
  const widthBefore = await cardWidth(adCard);
  await click(imageSee);
  check('al abrir la vista previa, las tarjetas de la cuadrícula siguen del mismo tamaño', Math.abs(await cardWidth(adCard) - widthBefore) < 1);
  check('«Previsualizar imagen» la muestra grande, entera y con su ajuste', await until(`${imageSide}.querySelector('.preview-frame img').naturalWidth > 0`, 10) && await run(`return !${imageSide}.hidden && ${imageSide}.querySelector('.preview-frame').dataset.fit === 'contain' && ${imageSide}.querySelector('.fit.on').dataset.fit === 'contain' && ${imageSide}.querySelector('.preview-frame img').getAttribute('src') === ${JSON.stringify(ad?.url)}`));
  await click(`${imageSide}.querySelector('.fit[data-fit=cover]')`);
  await sleep(500);
  check('el ajuste se elige ahí, sobre dos miniaturas de la imagen, y la vista previa lo muestra', await run(`return ${imageSide}.querySelector('.fit.on').dataset.fit === 'cover' && ${imageSide}.querySelector('.preview-frame').dataset.fit === 'cover' && getComputedStyle(${imageSide}.querySelector('.preview-frame img')).objectFit === 'cover' && ${imageSide}.querySelectorAll('.fit-thumb img').length === 2`));
  // Con «Llenar», arrastrar la imagen elige qué parte se ve al proyectarla.
  const frameBox = JSON.parse(await run(`const r = ${imageSide}.querySelector('.preview-frame').getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width })`));
  await dragMouse(frameBox.x, frameBox.y, frameBox.x - frameBox.w * 0.2, frameBox.y);
  await sleep(500);
  const placed = JSON.parse(await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify(s.media.images.find((i) => i.id === ${JSON.stringify(ad?.id)}))`));
  check('con «Llenar», arrastrar la imagen en la vista previa elige qué parte se ve, y no se la lleva', placed.x > 0.55 && placed.y === 0.5 && await run(`const i = ${imageSide}.querySelector('.preview-frame img'); return !i.draggable && i.style.objectPosition && !i.style.objectPosition.startsWith('50%')`), JSON.stringify(placed));
  await click(imageSee);
  await sleep(200);
  check('«Ocultar la vista previa» la cierra y la imagen sigue elegida', await run(`return ${imageSide}.hidden && ${adCard}.classList.contains('selected') && ${imageSee}.textContent === 'Previsualizar imagen'`));
  await click(`${med}.querySelector('.media-bar .btn.primary')`);
  await sleep(900);
  let air = await shown();
  check('"Proyectar" pone la imagen al aire con ese ajuste y esa parte, y la biblioteca lo marca', air.item.kind === 'image' && air.item.title === 'Anuncios de octubre' && air.live.fit === 'cover' && air.live.zoom === 1 && air.live.x === placed.x && await run(`return Boolean(${adCard}.querySelector('.badge.live')) && document.querySelector('.scene-caption').textContent === 'Anuncios de octubre'`));
  // En el escritorio el encuadre se mueve sobre la propia proyección de fondo, con «Mover» (como en el Presentador).
  const moveChip = `document.querySelector('.tb-extra .tool-chip[data-tool=move]')`;
  // Con «Mover» encendido y el cajón cerrado (se ve la proyección entera), arrastrar sobre ella; devuelve cómo queda.
  const dragWithMove = async () => {
    await tapEl(moveChip);
    await run(`document.activeElement?.blur()`);
    await press('Escape');
    await sleep(400);
    const box = JSON.parse(await run(`const r = document.querySelector('.scene-bg > .stage').getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width })`));
    await dragMouse(box.x, box.y, box.x - box.w * 0.05, box.y);
    await sleep(600);
    const { live } = await shown();
    await tapEl(moveChip);
    await goTo('medios');
    await sleep(500);
    return live;
  };
  // Llena, lo que sobra está recortado: se mueve sin acercarla.
  const filled = await dragWithMove();
  check('llena, sin acercarla, «Mover» mueve lo que se ve', filled.fit === 'cover' && filled.zoom === 1 && filled.x > placed.x, JSON.stringify(filled));
  await click(`[...${LIVE}.querySelectorAll('button')].find(b => b.textContent.includes('Vista completa'))`);
  await sleep(400);
  // Otra pantalla de proyección, para ver que sigue el encuadre.
  await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:320px;height:180px;z-index:99;border:0'; document.body.append(f);`);
  await sleep(2500);
  await run(`const s = ${LIVE}.querySelector('input[type=range]'); s.value = 3; s.dispatchEvent(new Event('input'));`);
  await sleep(700);
  air = await shown();
  // Qué parte del ancho de la imagen se ve en cada pantalla: debe ser la misma.
  const seen = `((root) => { const i = root.querySelector('.img-view img'); const scale = Number(/scale\\(([\\d.]+)\\)/.exec(i.style.transform)?.[1]); return root.querySelector('.img-view').clientWidth / (i.naturalWidth * scale); })`;
  const parts = JSON.parse(await run(`return JSON.stringify([${seen}(document.querySelector('.scene-bg > .stage')), ${seen}(document.querySelector('#pantalla').contentDocument)])`));
  // La imagen es más alargada que la pantalla: llenándola ya se ve solo una parte de su ancho, y con el zoom, un tercio de eso.
  const part = (16 / 9) / (ad.width / ad.height) / 3;
  check('el deslizador acerca la imagen, y las dos pantallas muestran la misma parte', air.live.zoom === 3 && Math.abs(parts[0] - part) < 0.01 && Math.abs(parts[0] - parts[1]) < 0.01, `se ve ${(parts[0] * 100).toFixed(1)} % y ${(parts[1] * 100).toFixed(1)} % del ancho`);
  check('con una imagen al aire, la barra trae «Señalar» y «Mover»', await run(`return Boolean(${moveChip}) && !${moveChip}.hidden && !document.querySelector('.tb-extra .tool-chip[data-tool=point]').hidden`));
  await tapEl(moveChip);
  // Con el cajón cerrado se ve la proyección entera (abierto, solo lo que deja).
  await run(`document.activeElement?.blur()`);
  await press('Escape');
  await sleep(400);
  const bgBox = JSON.parse(await run(`const r = document.querySelector('.scene-bg > .stage').getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width })`));
  await dragMouse(bgBox.x, bgBox.y, bgBox.x - bgBox.w * 0.05, bgBox.y);
  await sleep(600);
  air = await shown();
  check('«Mover»: arrastrar sobre la proyección mueve lo que se ve', air.live.x > 0.5 && air.live.zoom === 3 && await run(`return document.querySelector('.scene-bg').dataset.tool === 'move'`), `centro en ${air.live.x}, ${air.live.y}`);
  // Con «Mover» encendido el toque en el fondo es para el encuadre: no esconde la barra de abajo.
  await clickAt(bgBox.x, bgBox.y);
  check('con «Mover» encendido, tocar el fondo no esconde la barra de abajo', await run(`return !document.body.classList.contains('bar-off') && getComputedStyle(document.querySelector('.transport-bar')).pointerEvents !== 'none'`));
  // Varios arrastres hacia la derecha: con el zoom en 3, uno solo no llega al borde de la imagen.
  for (let i = 0; i < 6; i += 1) await dragMouse(bgBox.x - bgBox.w * 0.3, bgBox.y, bgBox.x + bgBox.w * 0.4, bgBox.y);
  await sleep(600);
  air = await shown();
  check('en el borde, el encuadre se detiene sin dejar huecos', Math.abs(air.live.x - part / 2) < 0.01, `centro en ${air.live.x}`);
  await tapEl(moveChip);
  await goTo('medios');
  await sleep(500);
  await click(`[...${LIVE}.querySelectorAll('button')].find(b => b.textContent.includes('Vista completa'))`);
  await sleep(600);
  air = await shown();
  check('"Vista completa" deshace el zoom y el desplazamiento', air.live.zoom === 1 && air.live.x === 0.5 && air.live.fit === 'cover' && await run(`return [...${LIVE}.querySelectorAll('button')].find(b => b.textContent.includes('Vista completa')).disabled`));
  // Completa se ve entera: al acercarla, también se mueve.
  await click(`${LIVE}.querySelector('[data-fit=contain]')`);
  await run(`const s = ${LIVE}.querySelector('input[type=range]'); s.value = 2; s.dispatchEvent(new Event('input'));`);
  await sleep(500);
  const whole = await dragWithMove();
  check('completa, al acercarla, «Mover» también mueve lo que se ve', whole.fit === 'contain' && whole.zoom === 2 && whole.x > 0.5, JSON.stringify(whole));
  await click(`${LIVE}.querySelector('[data-fit=cover]')`);
  await closeControls();
  await run(`document.querySelector('#pantalla').remove()`);
  await click(`[...${med}.querySelectorAll('.media-bar .btn')].find(b => b.textContent.includes('Añadir'))`);
  await sleep(600);
  air = await shown();
  const inOrder = air.order.find((i) => i.kind === 'image');
  check('la imagen se añade al orden del culto como elemento propio, con su ajuste', Boolean(inOrder) && inOrder.title === 'Anuncios de octubre' && inOrder.data.x === placed.x && inOrder.data.fit === 'cover' && inOrder.steps === 1);
  const pickMenu = async (cardJs, label) => { await click(`${cardJs}.querySelector('.media-more')`); await sleep(300); await click(`[...document.querySelectorAll('.menu button')].find(b => b.textContent.includes(${JSON.stringify(label)}))`); await sleep(300); };
  await pickMenu(adCard, 'Cambiar el nombre');
  await run(`${modal}.querySelector('input').value = 'Cartel de la campaña'; [...${modal}.querySelectorAll('.btn')].find(b => b.textContent === 'Guardar').click();`);
  await sleep(600);
  check('el nombre se puede cambiar', await run(`return !${modal} && ${adCard}.querySelector('strong').textContent === 'Cartel de la campaña'`));
  const otherCard = `[...${med}.querySelectorAll('.media-card')].find(c => c.dataset.id !== ${JSON.stringify(ad?.id)})`;
  await pickMenu(otherCard, 'Eliminar');
  await clickAt(10, 10);
  await sleep(200);
  check('una ventana sin campos sí se cierra al tocar fuera', await run(`return !${modal}`));
  await pickMenu(otherCard, 'Eliminar');
  await click(`${modal}.querySelector('.btn.danger')`);
  await sleep(600);
  check('una imagen se puede eliminar de la biblioteca', await run(`return !${modal} && ${med}.querySelectorAll('.media-card').length === 1 && (await fetch(${JSON.stringify(lib.find((i) => i.id !== ad?.id)?.url || '/x')})).status === 404`));
  // En el celular, «En vivo» lleva el dock abajo: ella primero, cinco módulos y lo demás en «Módulos»; Ajustes, en el logo.
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await sleep(1800);
  const dockNames = `[...document.querySelectorAll('.dockbar .dock-item')].map(b => b.querySelector('.dock-name').textContent).join('|')`;
  check('en el celular, el dock va abajo: «En vivo», cinco módulos y «Módulos», con su nombre (Ajustes, en el logo de arriba)', await run(`const r = document.querySelector('.dockbar').getBoundingClientRect(); const logo = document.querySelector('.ev-top .brand-mark[data-id=ajustes]').getBoundingClientRect(); return ${dockNames} === 'En vivo|Orden|Biblia|Himnario|Medios|Textos|Módulos' && logo.width >= 30 && logo.top >= 0 && logo.bottom <= innerHeight && getComputedStyle(document.querySelector('.dock-name')).display !== 'none' && r.bottom > innerHeight - 30 && r.top > innerHeight / 2`), await run(`return ${dockNames}`));
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
  await sleep(1800);

  console.log('\n1. Interfaz · Medios (videos, audios y categorías)');
  if (!HAS_FFMPEG) console.log('  (este equipo no tiene ffmpeg: no se pueden fabricar los videos de ejemplo y esta parte se salta)');
  else {
    const quiet = (frequency, seconds) => ['-f', 'lavfi', '-i', `sine=frequency=${frequency}:duration=${seconds}`, '-af', 'volume=0.05'];
    const welcome = sample('video_de-bienvenida.mp4', ['-f', 'lavfi', '-i', 'testsrc2=size=640x360:rate=25:duration=8', ...quiet(330, 8), '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-shortest']);
    const oldVideo = sample('testimonio.avi', ['-f', 'lavfi', '-i', 'testsrc=size=320x240:rate=15:duration=4', ...quiet(220, 4), '-c:v', 'mpeg4', '-c:a', 'libmp3lame', '-shortest']);
    const track = sample('pista de piano.mp3', [...quiet(440, 5), '-c:a', 'libmp3lame']);
    const notVideo = path.join(tmp, 'falso.mp4');
    const captions = path.join(tmp, 'bienvenida.srt');
    fs.writeFileSync(notVideo, 'esto no es un video '.repeat(200));
    fs.writeFileSync(captions, '1\n00:00:00,000 --> 00:00:08,000\nBienvenidos\n');
    const vids = `${med}.querySelector('.media-list[data-panel=videos]')`;
    const vbar = `document.querySelector('.media-bar[data-panel=videos]')`;
    const controls = LIVE;
    const control = async (label) => { await click(`[...${controls}.querySelectorAll('button')].find(b => (b.textContent + ' ' + (b.getAttribute('aria-label') || '')).includes(${JSON.stringify(label)}))`); await sleep(700); };
    const videosNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).media.videos)`).then(JSON.parse);
    const air = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ item: s.projection.item, live: s.live.state, volume: s.live.volume, sound: s.conexiones.sonido, order: s.order.items })`).then(JSON.parse);

    check('ya no existe el módulo Videos: todo está en Medios', await run(`return !document.querySelector('.dock-item[data-id=videos]') && !document.querySelector('.ws[data-module=videos]') && Boolean(document.querySelector('.dock-item[data-id=medios]'))`));
    await chooseFiles(MEDIA_FILES, [notVideo]);
    await sleep(500);
    await modalButton('Subir');
    check('un archivo que no es un video se rechaza, y lo dice', await until(`${modal}.querySelector('.up-row.error small')?.textContent.includes('no contiene un video')`), await run(`return ${modal}.querySelector('.up-row small')?.textContent`));
    await modalButton('Cancelar');
    await chooseFiles(MEDIA_FILES, [welcome, oldVideo]);
    await sleep(500);
    check('propone un nombre para cada video', await run(`return ${modal}.querySelector('h2').textContent === 'Subir 2 videos' && [...${modal}.querySelectorAll('.up-row input')].map(i => i.value).join('|') === 'video de bienvenida|testimonio'`));
    await modalButton('Subir');
    check('sube los videos y cierra la ventana', await until(`!${modal} && ${vids}.querySelectorAll('.media-card').length === 2`, 80));
    // Pasó el 2026-10-17 con los himnos: si el archivo acaba un poco antes que su reloj, el reproductor le daba
    // «reproducir» al video ya terminado, que volvía a empezar, y sonaba su principio hasta la pausa.
    const replay = await run(`const url = (await (await fetch('/api/state')).json()).media.videos.find((v) => v.url && v.name === 'video de bienvenida')?.url;
      const { createPlayer } = await import('/modules/projection/player.js'); const { serverNow } = await import('/core/api.js');
      const v = document.createElement('video'); document.body.append(v); const p = createPlayer(v); p.load(url);
      await new Promise((r) => { v.addEventListener('loadedmetadata', r, { once: true }); });
      const real = v.duration; let reached = false; let back = null;
      v.addEventListener('timeupdate', () => { if (v.currentTime > real - 0.3) reached = true; else if (reached) back = v.currentTime; });
      p.apply({ playing: true, position: real - 0.8, at: serverNow(), duration: real + 1.5 });
      await new Promise((r) => { setTimeout(r, 2600); });
      p.release();
      return JSON.stringify({ real, reached, back });`).then(JSON.parse);
    check('un video que termina antes que su reloj se queda en el final, sin volver a sonar desde el principio', replay.reached && replay.back === null, JSON.stringify(replay));
    check('el que el navegador no reproduce se convierte solo y queda listo', await until(`${vids}.querySelectorAll('.media-card[data-status=ready]').length === 2`, 100));
    let videos = await videosNow();
    const main = videos.find((v) => v.name === 'video de bienvenida');
    const converted = videos.find((v) => v.name === 'testimonio');
    check('lo habitual se usa tal cual y lo demás queda convertido; los dos con su imagen y su duración', Boolean(main && converted) && !main.converted && converted.converted && converted.url.endsWith('.mp4')
      && Math.round(main.duration) === 8 && await run(`return [...${vids}.querySelectorAll('.media-card')].every(c => c.querySelector('.media-thumb img')?.naturalWidth > 0 && /^0:0\\d$/.test(c.querySelector('.media-duration').textContent))`));
    // Los grupos de Medios van por tipo, y dentro de cada uno, del más antiguo al más reciente.
    const inDom = await run(`return JSON.stringify([...${vids}.querySelectorAll('.media-card')].map((c) => c.dataset.id))`).then(JSON.parse);
    check('cada tipo es un grupo con su título y su cuenta (Imágenes 1, Videos 2), y dentro de cada uno van del más antiguo al más reciente', JSON.stringify(await groupsNow()) === JSON.stringify(['Imágenes 1', 'Videos 2']) && inDom.length === 2
      && inDom.join() === [...videos].sort((x, y) => x.added - y.added).map((v) => v.id).join() && await run(`return ${med}.querySelector('.media-body > :first-child').textContent === ''`), JSON.stringify(inDom));

    // Categorías (fase 22): «Principal» tiene lo que no está en ninguna; cada elemento está en una sola.
    const cats = `${med}.querySelector('.media-cats')`;
    const catChip = (label) => `[...${cats}.querySelectorAll('.chip')].find(c => c.textContent.startsWith(${JSON.stringify(label)}))`;
    const emptyText = `${med}.querySelector('.media-body > :first-child').textContent`;
    const mainOnly = `${vids}.querySelector('.media-card[data-id="${main?.id}"]')`;
    const cardMore = `${mainOnly}.querySelector('.media-more')`;
    const moveFromMenu = async (toLabel) => {
      await click(cardMore);
      await sleep(300);
      await menuItem('Mover a una categoría');
      await sleep(300);
      await menuItem(toLabel);
      await sleep(600);
    };
    await click(catChip('Nueva categoría'));
    await sleep(300);
    await run(`${modal}.querySelector('input').value = 'Niños';`);
    await modalButton('Crear');
    await sleep(600);
    check('«Nueva categoría» la crea con el nombre que se escriba y la deja elegida, aún vacía', await until(`${catChip('Niños')}?.classList.contains('on') && ${emptyText}.includes('«Niños» aún no tiene nada') && [...${med}.querySelectorAll('.media-group')].every((g) => g.hidden)`, 20), await run(`return ${cats}.textContent`));
    await click(catChip('Principal'));
    await sleep(300);
    await moveFromMenu('Niños');
    check('«Mover a una categoría…» del menú lleva el video a ella: sale de Principal y la cuenta de cada una lo dice', (await mediaCats())[0]?.items.join() === main?.id && await run(`return !${mainOnly} && ${catChip('Niños')}.textContent === 'Niños1' && ${catChip('Principal')}.textContent === 'Principal2'`));
    await click(catChip('Niños'));
    await sleep(400);
    check('al elegir la categoría solo se ve lo suyo', JSON.stringify(await groupsNow()) === JSON.stringify(['Videos 1']) && await run(`return ${med}.querySelectorAll('.media-body .media-card').length === 1 && Boolean(${mainOnly})`));
    await click(`${cats}.querySelector('.icon-btn')`);
    await sleep(300);
    await menuItem('Cambiar el nombre');
    await sleep(300);
    await run(`${modal}.querySelector('input').value = 'Niños y adolescentes';`);
    await modalButton('Guardar');
    await sleep(600);
    check('la categoría elegida se renombra desde su menú', (await mediaCats())[0]?.name === 'Niños y adolescentes' && await run(`return Boolean(${catChip('Niños y adolescentes')})`));
    await click(cardMore);
    await sleep(300);
    await menuItem('Sacar de');
    await sleep(600);
    check('«Sacar de…» lo devuelve a Principal sin borrarlo', (await mediaCats())[0]?.items.length === 0 && (await videosNow()).length === 2 && await run(`return ${emptyText}.includes('aún no tiene nada')`));
    // Arrastrar con el ratón de verdad: de Principal hasta el nombre de la categoría.
    await click(catChip('Principal'));
    await sleep(300);
    await dragCard(mainOnly, catChip('Niños y adolescentes'));
    await sleep(300);
    check('arrastrar con el ratón una tarjeta hasta una categoría la lleva a ella, sale de Principal y lo dice', (await mediaCats())[0]?.items.join() === main?.id && (await text('#toast')).includes('video de bienvenida') && (await text('#toast')).includes('está ahora en «Niños y adolescentes»')
      && await run(`return !${mainOnly} && ${catChip('Niños y adolescentes')}.textContent === 'Niños y adolescentes1' && ${catChip('Principal')}.textContent === 'Principal2' && !document.querySelector('.drag-ghost') && !document.documentElement.classList.contains('media-dragging') && !document.querySelector('.drop-on')`), await text('#toast'));
    // Con el dedo: mantener pulsado y mover hasta «Principal»; si se mueve antes de tiempo, es que se desplaza la lista.
    await click(catChip('Niños y adolescentes'));
    await sleep(400);
    let from = await centerOf(mainOnly);
    let to = await centerOf(catChip('Principal'));
    await dragTouch(from.x, from.y, to.x, to.y, 60);
    check('con el dedo, moverse antes de tiempo no arrastra: la tarjeta sigue donde estaba', (await mediaCats())[0]?.items.join() === main?.id && await run(`return !document.querySelector('.drag-ghost') && Boolean(${mainOnly})`));
    from = await centerOf(mainOnly);
    to = await centerOf(catChip('Principal'));
    await dragTouch(from.x, from.y, to.x, to.y);
    check('con el dedo, mantener pulsado y mover hasta «Principal» devuelve la tarjeta, y lo dice', (await mediaCats())[0]?.items.length === 0 && (await text('#toast')).includes('volvió a Principal')
      && await run(`return !${mainOnly} && ${catChip('Principal')}.textContent === 'Principal3' && !document.querySelector('.drag-ghost') && !document.documentElement.classList.contains('media-dragging')`), await text('#toast'));
    await click(catChip('Principal'));
    await sleep(400);
    check('y en Principal vuelve a estar con los otros dos videos', await run(`return Boolean(${mainOnly}) && ${vids}.querySelectorAll('.media-card').length === 2`));
    // S42: ordenar a mano. Con el ratón, soltar una tarjeta sobre otra (en su lado de después) la deja detrás de ella.
    const vidIds = () => run(`return [...${vids}.querySelectorAll('.media-card')].map((c) => c.dataset.id).join()`);
    const was = (await vidIds()).split(',');
    {
      const a = await centerOf(`${vids}.querySelectorAll('.media-card')[0]`);
      const b = JSON.parse(await run(`const r = ${vids}.querySelectorAll('.media-card')[1].getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width * 0.85, y: r.top + r.height * 0.85 })`));
      await dragMouse(a.x, a.y, b.x, b.y);
    }
    await sleep(600);
    const mainOrder = () => run(`return (await (await fetch('/api/state')).json()).media.mainOrder.join()`);
    check('arrastrar una tarjeta sobre otra la deja a su lado, y el orden se guarda', (await vidIds()) === [was[1], was[0]].join() && (await mainOrder()) === [was[1], was[0]].join() && await run(`return !document.querySelector('.drop-before, .drop-after')`),
      `${await vidIds()} · ${await mainOrder()}`);
    // La vista en lista: una fila por elemento, y elegir uno no la cambia.
    await click(`${med}.querySelector('.media-view')`);
    await sleep(300);
    check('«Ver en lista» pone una fila por elemento, con la miniatura pequeña', await run(`const c = [...${vids}.querySelectorAll('.media-card')]; return ${med}.querySelector('.media-body').dataset.view === 'lista' && c.length === 2 && c[1].getBoundingClientRect().top >= c[0].getBoundingClientRect().bottom - 2 && c[0].querySelector('.media-thumb').getBoundingClientRect().width < 100`));
    const rowHeight = `${vids}.querySelector('.media-card').getBoundingClientRect().height`;
    const rowBefore = await run(`return ${rowHeight}`);
    await click(`${vids}.querySelector('.media-card .media-pick')`);
    await sleep(300);
    check('elegir uno no cambia su fila: la lista no se deforma', await run(`return ${vids}.querySelector('.media-card').classList.contains('selected') && Math.abs(${rowHeight} - ${rowBefore}) < 1`));
    // «Previsualizar video»: se ve aquí, se adelanta y empieza sin sonido; lo que está al aire no cambia.
    const clipSee = `${med}.querySelector('.media-bar[data-panel=videos] .deck-see')`;
    const clipSide = `${med}.querySelector('.deck-side[aria-label="Previsualizar video"]')`;
    const clipPlayer = `${clipSide}.querySelector('video')`;
    await click(clipSee);
    check('«Previsualizar video» lo abre con sus controles y sin sonido', await until(`${clipPlayer}.readyState >= 1 && ${clipPlayer}.duration > 0`, 15) && await run(`return !${clipSide}.hidden && ${clipPlayer}.controls && ${clipPlayer}.muted && ${clipPlayer}.paused`));
    await run(`${clipPlayer}.currentTime = 1`);
    check('y se puede adelantar', await until(`Math.abs(${clipPlayer}.currentTime - 1) < 0.2 && !${clipPlayer}.seeking`, 10));
    await run(`await ${clipPlayer}.play()`);
    await click(clipSee);
    await sleep(300);
    check('al ocultarla, deja de reproducirse', await run(`return ${clipSide}.hidden && ${clipPlayer}.paused && !${clipPlayer}.getAttribute('src')`));
    await run(`${vids}.querySelector('.media-card.selected .media-pick').click(); document.activeElement?.blur()`);
    await click(`${med}.querySelector('.media-view')`);
    await sleep(300);
    // Lo que ve un celular (fase 43): el video en movimiento con su copia ligera, sin sonido, las capas de texto y la
    // pantalla que no se apaga. Por la dirección de la red, este Chrome es «otro dispositivo».
    const call = (type, payload = {}) => run(`const r = await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prueba': '1' }, body: JSON.stringify(${JSON.stringify({ type, payload })}) }); return JSON.stringify(await r.json())`).then(JSON.parse);
    const inOrder = (await call('order.add', { kind: main.kind, data: { id: main.id } })).result;
    const aPage = (await call('web.add', { url: `${local}/api/ping`, name: 'Una página de la prueba' })).result;
    const madePreview = () => { try { return fs.readdirSync(path.join(tmp, 'data', 'media', 'vista-previa')).some((f) => f.endsWith('.mp4')); } catch { return false; } };
    for (let i = 0; i < 150 && !madePreview(); i += 1) await sleep(200);
    check('lo que está en el orden en uso tiene su copia de vista previa, hecha de fondo', madePreview());
    const phone = (await call('users.create', { name: 'Celular', pin: '4321', functions: ['control'] })).result;
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
    await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
    await chrome.send('Page.navigate', { url: `${byIp}/api/ping` });
    await sleep(600);
    await run(`await fetch('/api/session', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ role: 'control', user: ${JSON.stringify(phone.id)}, pin: '4321' }) })`);
    await chrome.send('Page.navigate', { url: `${byIp}/control?tactil` });
    await sleep(2500);
    check('en un celular, un video mudo mantiene la pantalla encendida', await until(`document.querySelector('.keep-awake')?.paused === false`, 8) && await run(`return document.querySelector('.keep-awake').muted`));
    check('y dice qué disposición le toca', await run(`return document.documentElement.dataset.disposicion === 'telefono-pie'`));
    await call('projection.show', { kind: main.kind, data: { id: main.id } });
    const phoneVideo = `document.querySelector('.ev-screen video.clip-video')`;
    check('la vista previa del celular muestra el video en movimiento, con la copia ligera y sin sonido', await until(`${phoneVideo}?.getAttribute('src')?.includes('/vista-previa/') && ${phoneVideo}.currentTime > 0.1 && !${phoneVideo}.paused`, 8) && await run(`return ${phoneVideo}.muted`), await run(`const v = ${phoneVideo}; return v ? JSON.stringify({ src: v.getAttribute('src'), t: v.currentTime, paused: v.paused }) : 'sin video'`));
    const clockId = (await call('time.save', { type: 'stopwatch', title: 'Reloj de la prueba' })).result.id;
    await call('layers.set', { n: 1, kind: 'clock', data: { id: clockId } });
    check('y dibuja las capas de texto, como el proyector', await until(`document.querySelector('.ev-screen .stage-layer[data-n="1"] .clk') && getComputedStyle(document.querySelector('.ev-screen .stage-layer[data-n="1"]')).visibility === 'visible'`, 6));
    await call('layers.set', { n: 2, kind: 'web', data: { id: aPage.id } });
    check('una página en una capa no se carga en el celular: se ve una tarjeta que dice cuál es', await until(`document.querySelector('.ev-screen .layer-card')?.textContent === 'Una página de la prueba'`, 6) && await run(`return !document.querySelector('.ev-screen .stage-layer iframe')`));
    await call('layers.clear', { n: 2 });
    await call('layers.clear', { n: 1 });
    await call('time.remove', { id: clockId });
    await call('projection.clear');
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
    await chrome.send('Page.navigate', { url: `${local}/control?v=${Date.now()}#medios` });
    await sleep(2500);
    await call('order.remove', { id: inOrder.id });
    await call('web.remove', { id: aPage.id });
    await call('users.remove', { id: phone.id });
    await sleep(300);
    // Las categorías se ordenan arrastrando su nombre.
    await run(`return await ${post('media.categoryAdd', { name: 'Jóvenes' })}`);
    await until(catChip('Jóvenes'), 10);
    await dragCard(catChip('Jóvenes'), catChip('Niños y adolescentes'));
    await sleep(500);
    check('arrastrar el nombre de una categoría hasta otra la pone antes de ella', (await mediaCats()).map((c) => c.name).join() === 'Jóvenes,Niños y adolescentes'
      && await run(`return [...${cats}.querySelectorAll('.chip[data-category]')].map((c) => c.dataset.category ? c.firstChild.textContent : 'Principal').join() === 'Principal,Jóvenes,Niños y adolescentes'`), JSON.stringify(await mediaCats()));
    await run(`return await ${post('media.categoryRemove', { id: 'ID' })}`.replace('"ID"', JSON.stringify((await mediaCats()).find((c) => c.name === 'Jóvenes')?.id)));
    await sleep(300);
    // Eliminar una categoría devuelve lo suyo a Principal.
    await moveFromMenu('Niños y adolescentes');
    await click(catChip('Niños y adolescentes'));
    await sleep(400);
    await click(`${cats}.querySelector('.icon-btn')`);
    await sleep(300);
    await menuItem('Eliminar la categoría');
    await sleep(300);
    await modalButton('Eliminar');
    await sleep(600);
    check('al eliminar la categoría se vuelve a Principal, con todo lo que tenía de vuelta', (await mediaCats()).length === 0 && (await videosNow()).length === 2 && await run(`return ${catChip('Principal')}.classList.contains('on') && ${catChip('Principal')}.textContent === 'Principal3' && ${vids}.querySelectorAll('.media-card').length === 2 && Boolean(${mainOnly})`));
    // Subir con una categoría elegida deja lo subido en ella (fuera de Principal).
    await click(catChip('Nueva categoría'));
    await sleep(300);
    await run(`${modal}.querySelector('input').value = 'Jóvenes';`);
    await modalButton('Crear');
    await sleep(600);
    // Un video que hay que convertir (viene en otro envoltorio), pero que este equipo reproduce tal
    // cual: se usa al instante, con el original, mientras se le hace la copia para las demás pantallas.
    const wrapped = sample('recien llegado.mkv', ['-f', 'lavfi', '-i', 'testsrc2=size=640x360:rate=25:duration=8', ...quiet(262, 8), '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-shortest']);
    await chooseFiles(MEDIA_FILES, [wrapped]);
    await sleep(500);
    await modalButton('Subir');
    const arrived = `[...${vids}.querySelectorAll('.media-card')].find(c => c.querySelector('strong').textContent === 'recien llegado')`;
    check('un video recién subido que este equipo reproduce tal cual se puede proyectar ya, mientras se le hace la copia', await until(`${arrived}?.dataset.usable === 'true' && ${arrived}.dataset.status === 'converting' && ${arrived}.querySelector('.media-status strong')?.textContent.includes('Ya se puede proyectar')`, 25), await run(`return ${arrived}?.querySelector('.media-status')?.textContent`));
    await until(`(await (await fetch('/api/state')).json()).media.categories[0]?.items.length === 1`, 20);
    const arrivedId = (await videosNow()).find((v) => v.name === 'recien llegado')?.id;
    check('lo que se sube con una categoría elegida queda en ella y no sale en Principal', Boolean(arrivedId) && (await mediaCats())[0]?.name === 'Jóvenes' && (await mediaCats())[0].items.join() === arrivedId
      && await run(`return ${catChip('Jóvenes')}.textContent === 'Jóvenes1' && ${catChip('Principal')}.textContent === 'Principal3'`), JSON.stringify(await mediaCats()));
    await click(`${arrived}.querySelector('.media-pick')`);
    await sleep(300);
    await click(`${vbar}.querySelector('.btn.primary')`);
    await sleep(1500);
    const instant = () => run(`const s = await (await fetch('/api/state')).json(); const v = document.querySelector('.scene-bg > .stage video'); const c = s.media.videos.find(x => x.name === 'recien llegado'); return JSON.stringify({ local: s.projection.item.local, url: s.projection.item.url, uid: s.projection.item.uid, playing: s.live.state.clock.playing, src: v.getAttribute('src'), paused: v.paused, t: v.currentTime, status: c.status, job: s.jobs.list.find(j => j.ref === c.id)?.detail })`).then(JSON.parse);
    const early = await instant();
    check('se reproduce con el archivo original, y la conversión espera a que deje de sonar', Boolean(early.local?.endsWith('.mkv')) && early.url === null && early.src === early.local && !early.paused && early.t > 0.3 && early.status === 'converting' && early.job === 'En pausa mientras se reproduce', JSON.stringify(early));
    await control('Pausar');
    const copied = await until(`${arrived}.dataset.status === 'ready'`, 60);
    const settled = await instant();
    // Al pausar, el video sigue un instante mientras se desvanece y el reproductor lo deja ahí (hasta SEEK_OVER + FADE_MS,
    // 0,75 s, en projection/player.js). Con el equipo ocupado, el desvanecido dura más y pasaba de 0,5 s.
    check('al dejar de reproducirse se termina la copia, y llega a lo que está en pantalla sin interrumpirlo', copied && Boolean(settled.url?.endsWith('.mp4')) && settled.local === early.local && settled.uid === early.uid && settled.src === early.local && Math.abs(settled.t - (await air()).live.clock.position) < 0.75, JSON.stringify(settled));
    await click(`${arrived}.querySelector('.media-more')`);
    await sleep(300);
    await menuItem('Eliminar');
    await sleep(300);
    await modalButton('Eliminar');
    await sleep(600);
    await click(`${cats}.querySelector('.icon-btn')`);
    await sleep(300);
    await menuItem('Eliminar la categoría');
    await sleep(300);
    await modalButton('Eliminar');
    await sleep(600);
    check('una categoría vacía se elimina sin más, y se vuelve a Principal', (await mediaCats()).length === 0 && await run(`return ${catChip('Principal')}.classList.contains('on') && ${vids}.querySelectorAll('.media-card').length === 2`));
    const mainCard = `${vids}.querySelector('.media-card[data-id="${main?.id}"]')`;
    await click(`${mainCard}.querySelector('.media-pick')`);
    await sleep(500);
    check('al elegir un video aparecen sus acciones', await run(`return !${vbar}.hidden`));

    // Otra pantalla de proyección en este mismo equipo: es la que suena.
    await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:320px;height:180px;z-index:99;border:0'; document.body.append(f);`);
    await sleep(2500);
    // La ventana del proyector puede sonar sin que nadie la toque; una pestaña corriente, como esta
    // de la prueba, necesita un toque. Se le da antes de empezar.
    const tap = JSON.parse(await run(`const f = document.querySelector('#pantalla').getBoundingClientRect(); return JSON.stringify({ x: f.left + f.width / 2, y: f.top + f.height / 2 })`));
    for (const kind of ['mousePressed', 'mouseReleased']) await chrome.send('Input.dispatchMouseEvent', { type: kind, x: tap.x, y: tap.y, button: 'left', buttons: kind === 'mouseReleased' ? 0 : 1, clickCount: 1 });
    await click(`${vbar}.querySelector('.btn.primary')`);
    await sleep(1800);
    const far = `document.querySelector('#pantalla').contentDocument`;
    const screens = () => run(`const a = document.querySelector('.scene-bg > .stage video'); const b = ${far}.querySelector('.clip-view video'); return JSON.stringify({ here: { t: a.currentTime, paused: a.paused, muted: a.muted }, there: { t: b.currentTime, paused: b.paused, muted: b.muted, volume: b.volume, subtitles: b.textTracks[0]?.mode }, notice: ${far}.body.textContent.includes('Toca aquí') })`).then(JSON.parse);
    // Apunta, cada pocos milisegundos, cómo va el sonido de un reproductor: para ver que se desvanece.
    const listen = (js) => run(`const v = ${js}; window.__oido = []; clearInterval(window.__reloj); window.__reloj = setInterval(() => window.__oido.push([v.paused, Math.round(v.volume * 1000) / 1000]), 15);`);
    const heard = async () => { const list = JSON.parse(await run(`clearInterval(window.__reloj); return JSON.stringify(window.__oido)`)); const playing = list.filter(([paused]) => !paused).map(([, volume]) => volume); return { steps: new Set(playing).size, min: Math.min(...playing), max: Math.max(...playing), ends: list.at(-1)?.[0] === true }; };
    let on = await air();
    let both = await screens();
    check('"Proyectar" pone el video al aire reproduciéndose', on.item.kind === 'video' && on.live.clock.playing === true && !both.here.paused && !both.there.paused && both.here.t > 0.3);
    check('suena una sola pantalla: la de proyección del equipo. El monitor del control va en silencio, y nada pide tocar la pantalla', Boolean(on.sound) && both.there.muted === false && both.here.muted === true && !both.notice);
    check('las dos pantallas van a la par', Math.abs(both.here.t - both.there.t) < 0.5, `${both.here.t.toFixed(2)} s y ${both.there.t.toFixed(2)} s`);
    await listen(`${far}.querySelector('.clip-view video')`);
    await control('Pausar');
    let sound = await heard();
    both = await screens();
    on = await air();
    check('"Pausar" detiene las dos pantallas en el mismo punto', on.live.clock.playing === false && both.here.paused && both.there.paused && Math.abs(both.here.t - on.live.clock.position) < 0.3 && Math.abs(both.there.t - on.live.clock.position) < 0.45, `${both.here.t.toFixed(2)}, ${both.there.t.toFixed(2)} y ${on.live.clock.position.toFixed(2)} s`);
    check('al pausar, el sonido no se corta de golpe: se desvanece en un instante', sound.ends && sound.steps >= 4 && sound.max > 0.9 && sound.min < 0.3, `${sound.steps} pasos de volumen, de ${sound.max} a ${sound.min}`);
    await run(`const b = ${controls}.querySelector('.clip-seek input'); b.value = 5; b.dispatchEvent(new Event('input')); b.dispatchEvent(new Event('change'));`);
    await sleep(900);
    both = await screens();
    on = await air();
    check('la barra de avance lleva las dos pantallas a ese punto', on.live.clock.position === 5 && Math.abs(both.here.t - 5) < 0.3 && Math.abs(both.there.t - 5) < 0.3 && (await run(`return ${controls}.querySelector('.clip-time').textContent`)) === '0:05');
    await control('−10');
    check('"−10" retrocede sin pasarse del principio', (await air()).live.clock.position === 0 && (await run(`return ${controls}.querySelector('.clip-time').textContent`)) === '0:00');
    await run(`const v = ${controls}.querySelector('.volume input'); v.value = 40; v.dispatchEvent(new Event('input'));`);
    await sleep(700);
    both = await screens();
    check('el volumen de Manna es uno solo y lo sigue la pantalla que suena', (await air()).volume === 0.4 && Math.abs(both.there.volume - 0.4) < 0.01 && (await run(`return ${controls}.querySelector('.vol-amount').textContent`)) === '40 %');
    await control('Silenciar');
    check('se puede silenciar y volver al volumen que había', (await air()).volume === 0 && await (async () => { await control('Quitar el silencio'); return (await air()).volume === 0.4; })());

    // Subtítulos: un archivo .srt junto al video.
    const cardMenu = async (cardJs, label) => { await click(`${cardJs}.querySelector('.media-more')`); await sleep(300); await menuItem(label); await sleep(400); };
    await cardMenu(mainCard, 'Añadir subtítulos');
    await chooseFiles('.media-list[data-panel=videos] input[accept*=".srt"]', [captions]);
    check('se le añaden subtítulos desde un archivo .srt', await until(`${mainCard}.querySelector('.media-cc')`) && (await videosNow()).find((v) => v.id === main.id).subtitles === true);
    await click(`${vbar}.querySelector('.btn.primary')`);
    await sleep(1500);
    await control('Pausar');
    await control('Subtítulos');
    both = await screens();
    check('y se muestran con su mando mientras el video está al aire', (await air()).live.subtitles === 'sub' && both.there.subtitles === 'showing' && await run(`return !${controls}.querySelector('select')`));
    await cardMenu(mainCard, 'Quitar los subtítulos');
    check('los subtítulos se pueden quitar', (await videosNow()).find((v) => v.id === main.id).subtitles === false && await run(`return !${mainCard}.querySelector('.media-cc')`));
    // «Negro» y «Solo fondo» también pausan; "Reproducir" lo vuelve a mostrar.
    await control('Reproducir');
    await sleep(500);
    await listen(`${far}.querySelector('.clip-view video')`);
    await click(`document.querySelector('.scene-modes .mode-btn[aria-label="Negro"]')`);
    await sleep(700);
    sound = await heard();
    on = await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ mode: s.projection.mode, playing: s.live.state.clock.playing })`).then(JSON.parse);
    check('«Negro» pausa lo que suena, también con un desvanecido', on.mode === 'black' && on.playing === false && sound.ends && sound.steps >= 4, `${sound.steps} pasos de volumen`);
    await control('Reproducir');
    on = await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ mode: s.projection.mode, playing: s.live.state.clock.playing })`).then(JSON.parse);
    check('"Reproducir" con la pantalla en negro la vuelve a mostrar', on.mode === 'live' && on.playing === true);
    // Al terminar, la proyección pasa sola a "Solo fondo".
    await run(`const b = ${controls}.querySelector('.clip-seek input'); b.value = Number(b.max) - 1.2; b.dispatchEvent(new Event('input')); b.dispatchEvent(new Event('change'));`);
    const ended = await until(`document.querySelector('.scene-status .live-pill').textContent === 'SOLO FONDO'`, 12);
    on = await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ mode: s.projection.mode, playing: s.live.state.clock.playing, far: ${far}.querySelector('.stage').dataset.mode })`).then(JSON.parse);
    check('al terminar el video, la proyección pasa sola a «Solo fondo»', ended && on.mode === 'clear' && on.playing === false && on.far === 'clear', JSON.stringify(on));
    // Cambiar lo que hay en pantalla: lo nuevo sale al instante y el sonido de lo anterior se desvanece.
    await control('Otra vez');
    await sleep(900);
    await run(`window.__anterior = ${far}.querySelector('.clip-view video');`);
    await listen('window.__anterior');
    await run(`await ${post('projection.show', { kind: 'testcard', data: {} })}`);
    const swapped = await run(`return ${far}.querySelector('.stage .tc') !== null && !${far}.querySelector('.clip-view')`);
    await sleep(700);
    sound = await heard();
    check('al cambiar lo que está en pantalla, lo nuevo sale enseguida y el sonido anterior se desvanece', swapped && sound.ends && sound.steps >= 4 && sound.min < 0.3, `${sound.steps} pasos de volumen`);
    await click(`${vbar}.querySelector('.btn.primary')`);
    await sleep(1500);
    await control('Pausar');
    await run(`document.querySelector('#pantalla').remove()`);
    await control('Reproducir');
    await sleep(900);
    both = JSON.parse(await run(`const a = document.querySelector('.scene-bg > .stage video'); const api = await import('/core/api.js'); return JSON.stringify({ paused: a.paused, muted: a.muted, yo: api.connectionId(), suena: api.state.conexiones.sonido, tocada: navigator.userActivation.hasBeenActive })`));
    on = await air();
    check('sin ventana de proyección, el sonido sale por el control del equipo principal, sin tocar nada', Boolean(on.sound) && !both.paused && both.muted === false && await run(`return ${controls}.querySelector('.vol-nobody').hidden`), JSON.stringify(both));
    await control('Pausar');

    await click(`[...${vbar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Añadir'))`);
    await sleep(600);
    const videoInOrder = (await air()).order.find((i) => i.kind === 'video');
    check('el video se añade al orden del culto como elemento propio, con su duración', Boolean(videoInOrder) && videoInOrder.title === 'video de bienvenida' && videoInOrder.subtitle === 'Video · 0:08');
    await cardMenu(mainCard, 'Cambiar el nombre');
    await run(`${modal}.querySelector('input').value = 'Bienvenida';`);
    await modalButton('Guardar');
    await sleep(600);
    const oldCard = `${vids}.querySelector('.media-card[data-id="${converted?.id}"]')`;
    await cardMenu(oldCard, 'Eliminar');
    await modalButton('Eliminar');
    await sleep(700);
    videos = await videosNow();
    check('un video se renombra y se elimina', videos.length === 1 && videos[0].name === 'Bienvenida' && await run(`return (await fetch(${JSON.stringify(converted?.url || '/x')})).status === 404`));

    await goTo('medios');
    await sleep(400);
    const auds = `${med}.querySelector('.media-list[data-panel=audios]')`;
    await chooseFiles(MEDIA_FILES, [track]);
    await sleep(500);
    await modalButton('Subir');
    check('un audio se sube igual, con el mismo botón, y sale en su grupo', await until(`!${modal} && ${auds}.querySelector('.media-card[data-status=ready]')`, 60) && JSON.stringify(await groupsNow()) === JSON.stringify(['Imágenes 1', 'Videos 1', 'Audios 1']) && await run(`return ${auds}.querySelector('.media-card strong').textContent === 'pista de piano' && ${auds}.querySelector('.media-duration').textContent === '0:05'`));
    await click(`${auds}.querySelector('.media-card .media-pick')`);
    await sleep(300);
    await click(`document.querySelector('.media-bar[data-panel=audios] .btn.primary')`);
    await sleep(1200);
    on = await air();
    check('al proyectarlo suena, y la pantalla muestra su nombre sobre el fondo', on.item.kind === 'audio' && on.live.clock.playing === true && await run(`const m = document.querySelector('.scene-bg > .stage'); return m.querySelector('.clip-audio .stage-ref').textContent === 'pista de piano' && !m.querySelector('audio').paused && m.dataset.fill === 'text'`));
    await control('Pausar');
    check('y se gobierna con los mismos mandos', (await air()).live.clock.playing === false && await run(`return ${controls}.querySelectorAll('button').length >= 5 && document.querySelector('.scene-bg > .stage audio').paused`));

  }
  }

  // ---- Grupo «red» (1): YouTube e himnario (aquí para que los tres grupos tarden parecido) ----
  if (inGroup('red')) {
  console.log('\n1. Interfaz · Medios (YouTube)');
  if (!CAN_YOUTUBE) console.log('  (en este sistema no se puede usar el yt-dlp de mentira: esta parte se salta)');
  else {
    await goTo('medios');
    await sleep(500);
    const controls = LIVE;
    const control = async (label) => { await openControls(); await click(`[...${controls}.querySelectorAll('button')].find(b => (b.textContent + ' ' + (b.getAttribute('aria-label') || '')).includes(${JSON.stringify(label)}))`); await sleep(700); };
    const air = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ item: s.projection.item, live: s.live.state, order: s.order.items })`).then(JSON.parse);
    const cardMenu = async (cardJs, label) => { await click(`${cardJs}.querySelector('.media-more')`); await sleep(300); await menuItem(label); await sleep(400); };
    const tube = `document.querySelector('.ws[data-module=medios] .media-list[data-panel=videos]')`;
    const tubeBar = `document.querySelector('.media-bar[data-panel=videos]')`;
    const linkBox = `document.querySelector('.yt-add input')`;
    const tubeCard = `${tube}.querySelector('.media-card[data-status=ready], .media-card[data-status=downloading]')`;
    const tubesNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).media.youtube)`).then(JSON.parse);
    const paste = async (value) => { await run(`const i = ${linkBox}; i.focus(); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event('input'));`); await click(`document.querySelector('.yt-add .btn')`); await sleep(500); };
    check('Medios pide el enlace de YouTube en su cabecera, junto a «Subir», y sin nada aún lo explica', await run(`const head = document.querySelector('.ws[data-module=medios] .ws-head'); const empty = document.querySelector('.ws[data-module=medios] .media-body > :first-child'); return empty.textContent.includes('Aún no hay nada en Medios') && empty.textContent.includes('YouTube') && head.contains(document.querySelector('.yt-add')) && [...head.querySelectorAll('.btn')].some(b => b.textContent.includes('Subir')) && document.querySelector('.ws-notice').hidden`));
    expectError('no es un enlace de un video de YouTube');
    await paste('https://vimeo.com/123456789');
    check('lo que no es un enlace de YouTube se rechaza, y lo dice', (await text('#toast')).includes('no es un enlace de un video de YouTube') && (await tubesNow()).length === 0, await text('#toast'));
    await paste('https://youtu.be/pruebaManna?si=compartido');
    check('al pegar un enlace empieza a descargarse y lo muestra con su avance, sin detener la app', await until(`${tubeCard}?.dataset.status === 'downloading' && ${tubeCard}.querySelector('.media-status .bar')`, 10)
      && (await text('#toast')).includes('Descargando') && await run(`return ${linkBox}.value === '' && ${tubeBar}.querySelector('.btn.primary').disabled`));
    check('el título llega antes que el video y el avance se mueve en su ficha, con la velocidad, sin salir en la cola del culto', await until(`${tubeCard}.querySelector('strong').textContent === 'Saludo de la iglesia hermana' && Number(${tubeCard}.querySelector('.bar')?.getAttribute('aria-valuenow')) > 0 && ${tubeCard}.querySelector('.media-status small')?.textContent.includes('2,5 MB/s') && ![...document.querySelectorAll('.queue .scene-jobs .job strong')].some(s => s.textContent.startsWith('Descargando'))`, 20),
      await run(`return ${tubeCard}.querySelector('strong').textContent + ' · ' + ${tubeCard}.querySelector('.media-status small')?.textContent`));
    check('queda listo, con su imagen, su duración y sus subtítulos', await until(`${tubeCard}.dataset.status === 'ready' && ${tubeCard}.querySelector('.media-thumb img')?.naturalWidth > 0 && ${tubeCard}.querySelector('.media-duration')?.textContent === '0:06' && ${tubeCard}.querySelector('.media-cc')`, 60));
    const saved = (await tubesNow())[0];
    const asked = JSON.parse(fs.readFileSync(ytAsked, 'utf8'));
    check('a yt-dlp solo le llega la dirección que escribe Manna, con el identificador del video', asked.at(-1) === 'https://www.youtube.com/watch?v=pruebaManna' && asked.at(-2) === '--' && !asked.some((a) => a.includes('compartido')), asked.slice(-2).join(' '));
    check('el video queda guardado en el equipo: después ya no hace falta internet', saved.url === `/media/youtube/${saved.id}.mp4` && await run(`return (await fetch(${JSON.stringify(saved.url)}, { headers: { Range: 'bytes=0-9' } })).status === 206`), saved.url);
    await paste('https://www.youtube.com/watch?v=pruebaManna&t=30s');
    check('el mismo video no se descarga dos veces', (await text('#toast')).includes('ya está en la biblioteca') && (await tubesNow()).length === 1);

    // Al aire, como cualquier video.
    await click(`${tubeCard}.querySelector('.media-pick')`);
    await sleep(300);
    await click(`${tubeBar}.querySelector('.btn.primary')`);
    await sleep(1800);
    const tubeView = () => run(`const v = document.querySelector('.scene-bg > .stage video'); return JSON.stringify({ src: v.getAttribute('src'), paused: v.paused, t: v.currentTime, tracks: [...v.textTracks].map(t => t.language + ':' + t.mode) })`).then(JSON.parse);
    let onTube = await air();
    let viewed = await tubeView();
    check('se proyecta como un video más, reproduciéndose desde el equipo', onTube.item.kind === 'youtube' && onTube.item.title === 'Saludo de la iglesia hermana' && onTube.live.clock.playing === true
      && viewed.src === saved.url && !viewed.paused && viewed.t > 0.3 && await run(`return Boolean(${tubeCard}.querySelector('.badge.live'))`), JSON.stringify(viewed));
    await control('Pausar');
    check('trae sus subtítulos en español y en inglés, y los mandos dejan elegir el idioma', onTube.item.subtitles.map((t) => t.lang).join() === 'es,en' && await run(`return [...${controls}.querySelectorAll('select option')].map(o => o.textContent).join() === 'Español,Inglés'`));
    await control('Subtítulos');
    onTube = await air();
    viewed = await tubeView();
    check('"Subtítulos" muestra los del primer idioma', onTube.live.subtitles === 'es' && viewed.tracks.join() === 'es:showing,en:hidden', viewed.tracks.join());
    await run(`const s = ${controls}.querySelector('select'); s.value = 'en'; s.dispatchEvent(new Event('change'));`);
    await sleep(700);
    onTube = await air();
    viewed = await tubeView();
    check('y al cambiar de idioma cambian en pantalla', onTube.live.subtitles === 'en' && viewed.tracks.join() === 'es:hidden,en:showing', viewed.tracks.join());
    const vtt = await run(`return await (await fetch(${JSON.stringify(onTube.item.subtitles[0].url)})).text()`);
    check('los subtítulos automáticos de YouTube llegan limpios: cada línea, una sola vez', vtt.split('texto de prueba').length === 2 && !vtt.includes('<c>') && !vtt.includes('align:'), vtt.replace(/\n+/g, ' / ').slice(0, 110));
    await control('Subtítulos');
    check('y se pueden quitar', (await air()).live.subtitles === false);
    await click(`[...${tubeBar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Añadir'))`);
    await sleep(600);
    const tubeInOrder = (await air()).order.find((i) => i.kind === 'youtube');
    check('se añade al orden del culto como elemento propio', Boolean(tubeInOrder) && tubeInOrder.title === 'Saludo de la iglesia hermana' && tubeInOrder.subtitle === 'YouTube · 0:06');

    // Un video que YouTube no deja bajar.
    await paste('https://www.youtube.com/watch?v=privado0001');
    const failedCard = `${tube}.querySelector('.media-card[data-status=error]')`;
    check('si YouTube no deja descargarlo, la ficha dice por qué y ofrece reintentar', await until(`${failedCard}?.querySelector('.media-status small')?.textContent.includes('privado o se quitó')`, 30)
      && await run(`return [...${failedCard}.querySelectorAll('.media-status .btn')].map(b => b.textContent).join() === 'Reintentar' && !document.querySelector('.queue .scene-jobs .job.error')`));
    await click(`${failedCard}.querySelector('.media-status .btn')`);
    check('"Reintentar" lo descarga de nuevo', await until(`${tube}.querySelectorAll('.media-card[data-status=downloading]').length === 1`, 10) && await until(`${failedCard}`, 30));
    await cardMenu(failedCard, 'Eliminar');
    await modalButton('Eliminar');
    await sleep(700);
    check('y al eliminarlo no queda ningún aviso suyo', (await tubesNow()).length === 1 && await run(`return !document.querySelector('.queue .scene-jobs .job.error')`));

    // Varios de una vez (fase 28): se pegan como vienen en un mensaje y se revisan antes de descargar.
    const many = `document.querySelector('.review-box')`;
    const manyRows = `[...${many}.querySelectorAll('.review-row')]`;
    await click(`document.querySelector('.yt-many')`);
    await sleep(300);
    await run(`${many}.querySelector('.review-text').value = ${JSON.stringify('*Culto de prueba*\n* Saludo: https://youtu.be/pruebaManna?si=x\n* Segundo: https://youtu.be/pruebaMann2?feature=shared (opción 2)\nTercero https://youtu.be/pruebaMann3, y otra vez https://youtu.be/pruebaMann2\nLista: https://www.youtube.com/playlist?list=PLprueba')};`);
    await click(`[...${many}.querySelectorAll('.btn')].find(b => b.textContent.includes('Buscar los videos'))`);
    check('«Varios» saca los enlaces de un mensaje, cada video una vez y con su nombre del mensaje; lo que ya está (aunque tenga otro nombre) sale sin marcar', await until(`${manyRows}.length === 3`, 20)
      && await run(`const r = ${manyRows}; const already = r[0].querySelector('input'); return r.map(x => x.querySelector('strong').textContent).join('|') === 'Saludo|Segundo (opción 2)|Tercero y otra vez' && already.disabled && !already.checked && r[0].textContent.includes('ya está en la biblioteca como «Saludo de la iglesia hermana»') && r[1].textContent.includes('aparece 2 veces') && ${many}.querySelector('.review-summary').textContent === '3 videos encontrados; 2 marcados.' && ${many}.textContent.includes('lista de reproducción')`),
      await run(`return ${many}?.textContent`));
    await click(`[...${many}.querySelectorAll('.review-actions .btn')].at(-1)`);
    check('«Descargar 2 videos» los pone en cola y bajan de uno en uno, sin parar la app', await until(`!${many} && ${tube}.querySelectorAll('.media-card[data-status=downloading]').length === 2`, 10) && (await text('#toast')).includes('Descargando 2 videos, de uno en uno'), await text('#toast'));
    check('y terminan los dos', await until(`${tube}.querySelectorAll('.media-card[data-status=ready]').length === 3`, 80));
    await run(`const i = ${linkBox}; i.focus(); const d = new DataTransfer(); d.setData('text/plain', ${JSON.stringify('Canto: https://youtu.be/pruebaMann3')}); i.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true }));`);
    check('pegar un enlace con su nombre en el campo abre la misma lista; si ya está, no hay nada que descargar', await until(`${manyRows}?.length === 1`, 20) && await run(`return ${manyRows}[0].querySelector('input').disabled && [...${many}.querySelectorAll('.review-actions .btn')].at(-1).disabled`));
    await press('Escape');
    await run(`${linkBox}.value = '';`);
    await click(`document.querySelector('.yt-add .btn')`);
    check('«Añadir» con el campo vacío abre la ventana para pegar uno o varios (en el celular pequeño no cabe «Varios»)', await until(`${many}?.querySelector('.review-text')`, 10));
    await press('Escape');
    for (const clip of (await tubesNow()).filter((c) => c.id !== saved.id)) await run(`await ${post('media.remove', { id: clip.id })}`);
  }

  console.log('\n1. Interfaz · Himnario');
  {
    const ws = `document.querySelector('.ws[data-module=himnario]')`;
    const hbar = `${ws}.querySelector('.hymn-bar')`;
    const hymnBox = `${ws}.querySelector('.search input')`;
    const tile = (n) => `${ws}.querySelector('.hymn[data-n="${n}"]')`;
    const typeIn = async (value) => { await run(`const i = ${hymnBox}; i.focus(); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event('input'));`); await sleep(800); };
    const hits = () => run(`return JSON.stringify([...${ws}.querySelectorAll('.hymn-hit')].map(r => ({ n: Number(r.dataset.n), title: r.querySelector('.hymn-title').textContent, label: r.querySelector('small b')?.textContent || null, text: r.querySelector('small')?.textContent || null, marks: [...r.querySelectorAll('mark')].map(m => m.textContent) })))`).then(JSON.parse);
    const onAir = () => run(`const s = await (await fetch('/api/state')).json(); const v = document.querySelector('.scene-bg > .stage video'); return JSON.stringify({ item: s.projection.item, live: s.live.state, order: s.order.items, src: v ? decodeURIComponent(v.getAttribute('src') || '') : null, paused: v?.paused, t: v?.currentTime, pos: s.live.state?.clock ? s.live.state.clock.position + (s.live.state.clock.playing ? (Date.now() - s.live.state.clock.at) / 1000 : 0) : null })`).then(JSON.parse);
    const liveBox = LIVE;
    await goTo('himnario');
    check('el himnario lee los videos de su carpeta: una ficha por himno, con su número y su título', await until(`${ws}.querySelectorAll('.hymn').length === 13`, 20)
      && await run(`return document.title === 'Manna · Himnario' && ${tile(1)}.querySelector('.hymn-n').textContent === '1' && ${tile(1)}.querySelector('.hymn-title').textContent === ${JSON.stringify(hymnTitle(1))} && !${tile(HYMN_FACTS.withoutVideo)} && ${hbar}.hidden`));
    check('el título lleva las tildes y los signos del archivo de letras, que el nombre del video no tiene', await run(`return ${tile(13)}.querySelector('.hymn-title').textContent === ${JSON.stringify(hymnTitle(13))} && ${JSON.stringify(hymnTitle(13))}.includes('¡')`));
    check('avisa de lo que conviene revisar en la carpeta', await run(`return !${ws}.querySelector('.hymn-notes').hidden && ${ws}.querySelector('.hymn-notes').textContent === '4 avisos'`), await run(`return ${ws}.querySelector('.hymn-notes')?.textContent`));
    await click(`${ws}.querySelector('.hymn-notes')`);
    await sleep(300);
    check('y lo dice con claridad: videos que faltan, letras que no corresponden a su video, himnos sin letra', await run(`const items = [...${modal}.querySelectorAll('.hymn-notes-list li')].map(l => l.textContent); return items.length === 4 && items[0].includes('Faltan los videos de un himno: 7') && items[1].includes('otro título que su video') && items[1].includes(': 4.') && items[2].includes('No hay letra para un himno: 6') && items[3].includes('sin video') && ${modal}.textContent.includes('13 himnos en video, 11 con letra')`), await run(`return ${modal}.textContent.slice(0, 200)`));
    await modalButton('Entendido');
    await click(`${ws}.querySelector('.hymn-views [data-view=categories]')`);
    await sleep(400);
    const openGroups = () => run(`return [...${ws}.querySelectorAll('.hymn-group')].map(g => g.querySelector('.hymn-grid').hidden ? '-' : '+').join('')`);
    check('las categorías empiezan plegadas', await openGroups() === '---');
    await click(`${ws}.querySelectorAll('.hymn-group-head')[1]`);
    await sleep(300);
    check('tocar una la despliega', await openGroups() === '-+-');
    await click(`${ws}.querySelectorAll('.hymn-group-head')[0]`);
    await sleep(300);
    check('tocar otra la despliega y pliega la anterior', await openGroups() === '+--');
    check('la vista por categorías agrupa los himnos bajo el nombre de cada una', await run(`const g = [...${ws}.querySelectorAll('.hymn-group')]; return g.length === 3 && g.map(x => x.querySelector('h2').textContent).join('|') === 'Cantos de la mañana|Cantos del camino|Cantos de gratitud y esperanza para todos los días' && g.map(x => x.querySelectorAll('.hymn').length).join() === '3,4,6' && g[0].querySelector('small').textContent === '1–3 · 3 himnos'`), await run(`return [...${ws}.querySelectorAll('.hymn-group')].map(x => x.querySelector('h2').textContent + ' ' + x.querySelectorAll('.hymn').length).join(' | ')`));
    check('las categorías de una misma sección van bajo su nombre', await run(`const s = [...${ws}.querySelectorAll('.hymn-section')]; return s.length === 1 && s[0].textContent === 'El día' && s[0].nextElementSibling.classList.contains('hymn-group')`));
    await click(`${ws}.querySelector('.hymn-views [data-view=grid]')`);
    await sleep(300);

    // Buscar: por la letra, por el título y por el número.
    await typeIn('lampara encendida');
    let found = await hits();
    check('busca en la letra mientras se escribe, sin tildes, y muestra el renglón con lo encontrado', found.length === 1 && found[0].n === HYMN_FACTS.phrase.number && found[0].label === 'Estrofa 2' && found[0].marks.join() === 'lámpara encendida' && found[0].text.includes('en la ventana') && await run(`return ${ws}.querySelector('.hymn-level').textContent.startsWith('Frase exacta')`), JSON.stringify(found[0] || null));
    await typeIn('sendero');
    found = await hits();
    check('y en el título', found[0]?.n === 10 && found[0].label === null && found[0].marks.join() === 'Sendero', JSON.stringify(found[0] || null));
    await typeIn('titulo que no es el de su video');
    check('una letra que no corresponde a su video no se encuentra', (await hits()).length === 0 && await run(`return ${ws}.querySelector('.empty').textContent.includes('Ningún himno coincide')`));
    await click(`[...${ws}.querySelectorAll('.empty .btn')].find((b) => b.textContent === 'Borrar la búsqueda')`);
    await sleep(200);
    check('la lista sin resultados ofrece borrar la búsqueda', await run(`return ${ws}.querySelector('input[type=search]').value === '' && !${ws}.querySelector('.empty')`));
    await typeIn('9');
    found = await hits();
    check('un número lleva a ese himno', found.length === 1 && found[0].n === 9 && found[0].title === hymnTitle(9));
    await press('Enter');
    check('Enter lo elige y deja el buscador: queda marcado, con su número en la barra de acciones', await run(`return ${hymnBox}.value === '' && ${tile(9)}.classList.contains('selected') && ${hbar}.querySelector('.hymn-sel-n').textContent === '9' && !${hbar}.hidden && document.activeElement !== ${hymnBox}`));
    await click(`${hbar}.querySelector('.btn')`);
    await sleep(500);
    check('«Letra» muestra la letra del himno, por partes', await run(`return ${modal}.querySelector('h2').textContent === ${JSON.stringify(`9 · ${hymnTitle(9)}`)} && [...${modal}.querySelectorAll('.hymn-lyrics h3')].map(h => h.textContent).join() === 'Estrofa 1,Coro,Estrofa 2' && ${modal}.querySelectorAll('.hymn-lyrics p').length === 10 && ${modal}.querySelector('.hymn-lyrics section:nth-child(2) p').textContent.startsWith(${JSON.stringify(HYMN_FACTS.chorus.text)})`));
    await modalButton('Cerrar');
    // Con más sitio en el cajón, la ficha del elegido va al lado de la rejilla.
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 900, deviceScaleFactor: 1, mobile: false });
    check('con el cajón ancho, la ficha del elegido va al lado de la rejilla, con su letra, y el botón «Letra» sobra', await until(`${ws}.querySelector('.hymn-card').getClientRects().length > 0 && ${ws}.querySelector('.hymn-card-n')?.textContent === '9' && ${ws}.querySelectorAll('.hymn-card .hymn-lyrics h3').length > 0 && ${hbar}.querySelector('.hymn-lyrics-btn').getClientRects().length === 0`, 15));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    check('en uno más estrecho, la ficha no se ve y vuelve «Letra»', await until(`${ws}.querySelector('.hymn-card').getClientRects().length === 0 && ${hbar}.querySelector('.hymn-lyrics-btn').getClientRects().length > 0`, 15));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await click(tile(HYMN_FACTS.withoutLyrics));
    await sleep(300);
    check('un himno sin letra lo dice en su botón', await run(`const b = ${hbar}.querySelector('.btn'); return b.disabled && b.title.includes('No hay letra')`));

    if (!HAS_FFMPEG) console.log('  (este equipo no tiene ffmpeg: los himnos de la prueba no se pueden reproducir y esa parte se salta)');
    else {
      const chip = (id) => `${hbar}.querySelector('.hymn-sound [data-track=${id}]')`;
      check('Manna mira cada video: cuánto dura y si trae pista instrumental', await until(`(await (await fetch('/api/hymns', { headers: { 'X-Prueba': '1' } })).json()).hymns.every(h => h.instrumental != null)`, 50) && await (async () => { await click(tile(HYMN_FACTS.single)); await sleep(400); return run(`return ${hbar}.querySelector('.hint').textContent.endsWith('0:14') && ${chip('instrumental')}.disabled && ${chip('instrumental')}.title.includes('no trae pista') && ${chip('vocal')}.classList.contains('on')`); })(), await run(`return ${hbar}.querySelector('.hint').textContent`));
      await click(tile(9));
      await sleep(300);
      await click(chip('instrumental'));
      await sleep(300);
      check('antes de proyectar se elige el sonido: cantado o pista', await run(`return ${chip('instrumental')}.classList.contains('on') && !${chip('vocal')}.classList.contains('on')`));
      // «Cantado» por defecto (2026-10-29): al elegir otro himno, y al volver a este, el sonido vuelve a cantado.
      await click(tile(HYMN_FACTS.single));
      await sleep(250);
      await click(tile(9));
      await sleep(250);
      check('al elegir otro himno, el sonido vuelve a «Cantado»', await run(`return ${chip('vocal')}.classList.contains('on') && !${chip('instrumental')}.classList.contains('on')`));
      await click(chip('instrumental'));
      await sleep(300);
      await press('Enter');
      await sleep(2200);
      let air = await onAir();
      check('Enter lo proyecta con la pista instrumental, reproduciéndose', air.item.kind === 'song' && air.item.number === 9 && air.live.track === 'instrumental' && air.live.clock.playing === true && /^\/api\/hymns\/9\/pista\.mp4/.test(air.src) && air.paused === false && air.t > 0.3
        && await run(`return ${tile(9)}.classList.contains('live') && document.querySelector('.scene-caption').textContent === ${JSON.stringify(`9 · ${hymnTitle(9)}`)}`), JSON.stringify({ src: air.src, t: air.t, track: air.live?.track }));
      check('los mandos de un himno: cantado o pista, y los de cualquier cosa que suena', await run(`const c = ${liveBox}; return [...c.querySelectorAll('.song-tracks button')].map(b => b.textContent + (b.classList.contains('on') ? '*' : '')).join() === 'Cantado,Pista*,Letra' && Boolean(c.querySelector('.clip-seek input')) && Boolean(c.querySelector('.volume input')) && c.querySelector('.clip-seek .clip-time:last-child').textContent === '0:14'`), await run(`return ${liveBox}.textContent`));
      await click(`${liveBox}.querySelector('.song-tracks [data-track=vocal]')`);
      await sleep(2200);
      air = await onAir();
      check('al aire se pasa de la pista al himno cantado sin perder el punto', air.live.track === 'vocal' && air.src === `/himnos/009 ${hymnTitle(9)}.mp4` && air.paused === false && Math.abs(air.t - air.pos) < 0.7 && air.t > 2, JSON.stringify({ src: air.src, t: air.t, pos: air.pos }));
      await click(`[...${liveBox}.querySelectorAll('button')].find(b => b.textContent.includes('Pausar'))`);
      await sleep(700);
      check('y se pausa como cualquier video', (await onAir()).live.clock.playing === false);
      await click(`${liveBox}.querySelector('.song-lyrics')`);
      await sleep(600);
      check('«Letra» abre la letra entera del himno al aire', await run(`const m = document.querySelector('.modal'); return Boolean(m) && m.querySelector('h2').textContent === ${JSON.stringify(`9 · ${hymnTitle(9)}`)} && m.querySelectorAll('.hymn-lyrics p').length > 2`));
      await modalButton('Cerrar');
    }
    await click(tile(9));
    await sleep(300);
    await click(`[...${hbar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Añadir'))`);
    await sleep(600);
    const inOrder = (await onAir()).order.find((i) => i.kind === 'song');
    check('un himno se añade al orden del culto con el sonido elegido', Boolean(inOrder) && inOrder.title === hymnTitle(9) && inOrder.subtitle === (HAS_FFMPEG ? 'N.º 9 · Pista' : 'N.º 9 · Cantado') && inOrder.steps === 1, JSON.stringify(inOrder || null));
    await press('ArrowDown');
    check('↓ pasa al himno siguiente sin tocar la proyección', await run(`return ${tile(10)}.classList.contains('selected') && ${hbar}.querySelector('.hymn-sel-n').textContent === '10'`));
    // Favoritos: los que más se cantan, a un toque y los mismos en todos los dispositivos.
    const favBtn = `${hbar}.querySelector('.hymn-fav-btn')`;
    const favsNow = () => run(`return (await (await fetch('/api/state')).json()).hymns.favorites.join()`);
    await click(favBtn);
    await sleep(500);
    check('«Favorito» marca el himno elegido para todos, y su ficha lleva una estrella', await favsNow() === '10' && await run(`return ${favBtn}.getAttribute('aria-pressed') === 'true' && Boolean(${tile(10)}.querySelector('.hymn-star'))`), await favsNow());
    await click(`${ws}.querySelector('.hymn-views [data-view=favorites]')`);
    await sleep(400);
    check('la vista «Favoritos» muestra solo esos', await run(`return ${ws}.querySelectorAll('.hymns-body .hymn').length === 1 && Boolean(${tile(10)})`));
    await click(favBtn);
    await sleep(500);
    check('y al quitarlo, la vista lo dice', await favsNow() === '' && await run(`return ${ws}.querySelector('.hymns-body .empty')?.textContent.includes('Aún no hay favoritos') && !${ws}.querySelector('.hymn-star')`));

    // Letras sin música: las diapositivas de cada himno, que se pasan a mano y vuelven a la portada.
    await click(`${ws}.querySelector('.hymn-views [data-view=letras]')`);
    await sleep(400);
    check('«Letras sin música» muestra solo los himnos con diapositivas', await run(`return [...${ws}.querySelectorAll('.hymns-body .hymn')].map(b => b.dataset.n).join() === '1,2,3,9'`), await run(`return [...${ws}.querySelectorAll('.hymns-body .hymn')].map(b => b.dataset.n).join()`));
    await click(tile(9));
    await sleep(400);
    check('elegido uno, no hay sonido que elegir ni escuchar', await run(`return ${hbar}.querySelector('.hymn-sound').hidden && ${hbar}.querySelector('.hymn-lyrics-btn').hidden && [...${hbar}.querySelectorAll('.hymn-act')].every(b => !b.disabled)`));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 900, deviceScaleFactor: 1, mobile: false });
    check('con el cajón ancho, su ficha muestra las diapositivas, empezando por la portada', await until(`${ws}.querySelectorAll('.hymn-card .hymn-slide').length === 4 && ${ws}.querySelector('.hymn-card .hymn-slide').title === 'Portada'`, 15));
    await click(`${ws}.querySelector('.hymn-card .hymn-slide[data-i="2"]')`);
    await sleep(700);
    let words = (await onAir()).item;
    check('tocar una diapositiva la proyecta', words.kind === 'lyrics' && words.number === 9 && words.index === 3 && words.pages === 4, JSON.stringify(words));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await click(`${hbar}.querySelector('.btn.primary.hymn-act')`);
    await sleep(700);
    words = (await onAir()).item;
    check('«Proyectar» la pone desde la portada', words.kind === 'lyrics' && words.index === 1 && words.reference === 'Portada', JSON.stringify(words));
    for (let i = 0; i < 3; i++) { await press('ArrowRight'); await sleep(500); }
    check('se pasa a mano, una a una, hasta la última', (await onAir()).item.index === 4);
    await press('ArrowRight');
    await sleep(600);
    words = (await onAir()).item;
    check('tras la última, «Siguiente» vuelve a la portada del mismo himno', words.kind === 'lyrics' && words.number === 9 && words.index === 1, JSON.stringify(words));
    await press('ArrowLeft');
    await sleep(600);
    check('y en la portada, «Anterior» se queda en ella', (await onAir()).item.index === 1);
    await click(`[...${hbar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Añadir'))`);
    await sleep(600);
    const wordsInOrder = (await onAir()).order.find((i) => i.kind === 'lyrics');
    check('se añade al orden del culto como letra sin música, con sus diapositivas', Boolean(wordsInOrder) && wordsInOrder.title === hymnTitle(9) && wordsInOrder.subtitle === 'N.º 9 · Letra sin música' && wordsInOrder.steps === 4, JSON.stringify(wordsInOrder || null));
    await click(`${ws}.querySelector('.hymn-views [data-view=grid]')`);
  }

  console.log('\n1. Interfaz · Textos');
  {
    const ws = `document.querySelector('.ws[data-module=textos]')`;
    const tbar = `${ws}.querySelector('.text-bar')`;
    const area = `${ws}.querySelector('.text-area')`;
    const textsNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).texts.list)`).then(JSON.parse);
    const air = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).projection.item)`).then(JSON.parse);
    const type = (js, value) => run(`const e = ${js}; e.value = ${JSON.stringify(value)}; e.dispatchEvent(new Event('input'));`);
    await goTo('textos');
    await sleep(500);
    check('Textos empieza vacío, dice para qué sirve y se escribe al lado', await run(`return document.title === 'Manna · Textos' && ${ws}.querySelector('.text-list .empty').textContent.includes('Aún no hay textos') && Boolean(${area}) && ${tbar}.hidden`));
    await click(`[...${ws}.querySelectorAll('.text-list .empty .btn')].find((b) => b.textContent.includes('Escribir un texto'))`);
    check('y su botón lleva a escribir', await run(`return document.activeElement === ${area}`));
    await type(area, 'Bienvenidos al culto\n\nLos esperamos en el salón al terminar');
    await sleep(300);
    check('al escribir dice en cuántas partes se pasa', await run(`return ${ws}.querySelector('.text-info').textContent.startsWith('2 partes') && !${tbar}.hidden`));
    await click(`[...${ws}.querySelectorAll('.text-foot .btn')].find(b => b.textContent.includes('Guardar'))`);
    await sleep(600);
    let list = await textsNow();
    check('«Guardar» lo deja en la lista, elegido', list.length === 1 && list[0].text === 'Bienvenidos al culto\n\nLos esperamos en el salón al terminar' && await run(`return ${ws}.querySelectorAll('.text-card').length === 1 && ${ws}.querySelector('.text-card').classList.contains('selected')`));
    await click(`${tbar}.querySelector('.btn.primary')`);
    await sleep(800);
    let item = await air();
    check('«Proyectar» pone su primera parte', item?.kind === 'text' && item.part === 1 && item.text === 'Bienvenidos al culto', JSON.stringify(item));
    await click(`document.querySelector('.tb-main .btn.next')`);
    await sleep(700);
    item = await air();
    check('y «Siguiente», la segunda', item?.part === 2 && item.text === 'Los esperamos en el salón al terminar', JSON.stringify(item));
    await click(`[...${ws}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes('Nuevo texto'))`);
    await sleep(300);
    await click(`${ws}.querySelector('.text-styles [data-style=quote]')`);
    await sleep(200);
    await type(area, 'Una frase inventada para la prueba');
    await type(`${ws}.querySelector('.text-author input')`, 'Autor de prueba');
    await click(`[...${tbar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Añadir'))`);
    await sleep(700);
    list = await textsNow();
    const inOrder = JSON.parse(await run(`return JSON.stringify((await (await fetch('/api/state')).json()).order.items.filter(i => i.kind === 'text'))`));
    check('una cita lleva su autor; «Añadir al orden» la guarda y la añade', list.length === 2 && list[0].style === 'quote' && list[0].author === 'Autor de prueba' && inOrder.length === 1 && inOrder[0].subtitle === 'Cita · Autor de prueba', JSON.stringify(inOrder));
    await click(`${tbar}.querySelector('.btn.primary')`);
    await sleep(900);
    check('en la proyección, la cita va entre comillas y con su autor debajo', await run(`const i = document.querySelector('.scene-bg .stage-inner'); return i?.querySelector('.stage-message')?.textContent === '«Una frase inventada para la prueba»' && i.querySelector('.stage-ref').textContent === '— Autor de prueba'`),
      await run(`return document.querySelector('.scene-bg .stage-inner')?.textContent`));
    await click(`${ws}.querySelector('.text-card[data-id="${list[1]?.id}"] .text-more')`);
    await sleep(300);
    await menuItem('Eliminar');
    await sleep(300);
    await modalButton('Eliminar');
    await sleep(600);
    check('un texto se elimina desde su menú', (await textsNow()).length === 1 && await run(`return ${ws}.querySelectorAll('.text-card').length === 1`));

    // Texto fijo (2026-10-29): su aspecto y, en una capa, encima de lo que se proyecte, con un color según lo de detrás.
    await click(`[...${ws}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes('Nuevo texto'))`);
    await sleep(300);
    await click(`${ws}.querySelector('.text-styles [data-style=fixed]')`);
    await sleep(200);
    await type(area, 'Silencien sus celulares');
    await sleep(200);
    check('«Fijo» muestra su aspecto (cuatro letras, nueve sitios) y cambia «Proyectar» por «Poner en una capa»', await run(`return !${ws}.querySelector('.text-look').hidden && ${ws}.querySelectorAll('.text-look [data-key=font][data-value]').length === 4 && ${ws}.querySelectorAll('.text-place').length === 9
      && [...${tbar}.querySelectorAll('.btn')].filter((b) => !b.hidden).map((b) => b.textContent.trim()).join() === 'Poner en una capa'`), await run(`return JSON.stringify({ look: !${ws}.querySelector('.text-look').hidden, fonts: ${ws}.querySelectorAll('.text-look [data-key=font][data-value]').length, places: ${ws}.querySelectorAll('.text-place').length, bar: [...${tbar}.querySelectorAll('.btn')].filter((b) => !b.hidden).map((b) => b.textContent.trim()).join() })`));
    for (const [key, value] of [['font', 'atkinson'], ['size', 'xxl'], ['box', 'stripe'], ['place', 'tc'], ['motion', 'scroll']]) await click(`${ws}.querySelector('.text-look [data-key=${key}][data-value=${value}]')`);
    await sleep(200);
    const sample = `${ws}.querySelector('.text-preview .fix')`;
    check('la vista previa lo muestra mientras se elige: su texto, su letra, su tamaño (de seis), su sitio y su recuadro', await run(`return ${sample}?.textContent.includes('Silencien sus celulares') && ${sample}.dataset.size === 'xxl' && ${sample}.dataset.place === 'tc' && ${sample}.dataset.box === 'stripe'
      && getComputedStyle(${sample}.querySelector('.fix-box')).fontFamily.includes('Atkinson') && ${ws}.querySelectorAll('.text-look [data-key=size][data-value]').length === 6`),
      await run(`return ${sample}?.outerHTML.slice(0, 300) || 'nada'`));
    // Sobre el fondo de la proyección, no sobre negro: la píldora y la franja son translúcidas (2026-10-29).
    check('la vista previa lleva el fondo de la proyección detrás, y dice qué es un texto fijo', await run(`return ${ws}.querySelector('.text-preview').dataset.fill === 'text'
      && ${ws}.querySelector('.text-info').textContent.includes('encima de todo')`), await run(`return ${ws}.querySelector('.text-preview').dataset.fill + ' · ' + ${ws}.querySelector('.text-info').textContent`));
    check('«Pasando» ofrece su velocidad', await run(`return !${ws}.querySelector('.text-look-row[data-key=speed]').hidden`));
    await click(`${ws}.querySelector('.text-look [data-key=speed][data-value=fast]')`);
    await click(`[...${tbar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Poner en una capa'))`);
    await sleep(600);
    await menuItem('Capa 4');
    await sleep(700);
    const slot4 = JSON.parse(await run(`return JSON.stringify((await (await fetch('/api/state')).json()).layers.slots[3])`));
    check('«Poner en una capa» lo guarda con su aspecto y lo pone en la capa elegida', slot4.kind === 'fixed' && slot4.title === 'Silencien sus celulares'
      && JSON.stringify(slot4.content?.look) === JSON.stringify({ font: 'atkinson', size: 'xxl', place: 'tc', box: 'stripe', motion: 'scroll', speed: 'fast' }), JSON.stringify(slot4));
    await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:640px;height:360px;z-index:99;border:0'; document.body.append(f);`);
    const fix = `document.querySelector('#pantalla')?.contentDocument?.querySelector('.stage-layer[data-n="4"] .fix')`;
    check('en la proyección va arriba, en una franja, pasando, con su letra y un color que se lee sobre lo de detrás', await until(`${fix}?.dataset.place === 'tc' && ${fix}.dataset.box === 'stripe'
      && getComputedStyle(${fix}.querySelector('.fix-text')).animationName === 'fix-scroll' && getComputedStyle(${fix}.querySelector('.fix-box')).fontFamily.includes('Atkinson') && ['light', 'dark'].includes(${fix}.dataset.tone)`, 25),
      await run(`return ${fix}?.outerHTML.slice(0, 300) || 'nada'`));
    // Cambiado y guardado, la capa que lo tiene lo muestra sin volver a ponerlo en ella.
    await type(area, 'Apaguen sus celulares');
    await click(`[...${ws}.querySelectorAll('.text-foot .btn')].find(b => b.textContent.includes('Guardar'))`);
    check('al guardar un cambio, la capa que lo tiene lo muestra sin volver a ponerlo', await until(`${fix}?.textContent.includes('Apaguen sus celulares')`, 10),
      await run(`return ${fix}?.textContent || 'nada'`));
    await run(`return await ${post('layers.clear', { n: 4 })}`);
    await run(`document.querySelector('#pantalla')?.remove()`);
  }

  console.log('\n1. Interfaz · Tiempo');
  {
    // Fase 32: la hora, un temporizador y un cronómetro; su aspecto, proyectarlo, sus mandos, una capa y el orden.
    // El sonido se comprueba con un sintetizador de mentira en cada página: el tictac y la alarma suenan una vez.
    const ws = `document.querySelector('.ws[data-module=tiempo]')`;
    const rowOf = (name) => `[...${ws}.querySelectorAll('.time-row')].find(r => r.querySelector('.item-text strong').textContent === ${JSON.stringify(name)})`;
    const timersNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).time.timers)`).then(JSON.parse);
    const airNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).projection.item)`).then(JSON.parse);
    const far = `document.querySelector('#pantalla').contentDocument`;
    const liveBtn = (label) => `[...${LIVE}.querySelectorAll('button')].find(b => (b.getAttribute('aria-label') || b.textContent.trim()) === ${JSON.stringify(label)})`;
    const STUB = `w.__audio = []; w.AudioContext = class { constructor() { this.state = 'running'; this.currentTime = 0; this.destination = {}; } resume() { return Promise.resolve(); }
      createOscillator() { const o = { type: 'sine', frequency: { setValueAtTime: (f) => { o.f = f; } }, connect: (x) => x, start: () => w.__audio.push({ type: o.type, f: o.f }), stop() {} }; return o; }
      createGain() { return { gain: { setValueAtTime() {}, exponentialRampToValueAtTime() {} }, connect: (x) => x }; } };`;
    await goTo('tiempo');
    await sleep(600);
    check('Tiempo muestra la hora del equipo y, sin relojes guardados, invita a crear uno', await run(`return document.title === 'Manna · Tiempo' && ${ws}.querySelectorAll('.time-row').length === 1
      && /^\\d{1,2}:\\d{2} [ap]\\. m\\.$/.test(${rowOf('Hora')}.querySelector('.time-digits').textContent) && ${ws}.querySelector('.time-empty').textContent.includes('Nuevo')`),
      await run(`return ${rowOf('Hora')}?.querySelector('.time-digits').textContent`));

    // Un temporizador de 12 s, para oír el final en la prueba.
    await click(`${ws}.querySelector('.ws-head .btn')`);
    await sleep(300);
    await menuItem('Temporizador');
    await sleep(300);
    await run(`const m = ${modal}; m.querySelector('input[aria-label=Nombre]').value = 'Anuncios'; m.querySelector('input[aria-label=Minutos]').value = '0'; m.querySelector('input[aria-label=Segundos]').value = '12';`);
    await modalButton('Guardar');
    await sleep(700);
    let timers = await timersNow();
    const ads = timers.find((t) => t.title === 'Anuncios');
    check('«Nuevo» → «Temporizador» lo crea con su nombre y su duración, y lo deja elegido', ads?.type === 'timer' && ads.seconds === 12 && ads.sound === true
      && await run(`return ${rowOf('Anuncios')}.classList.contains('selected') && ${rowOf('Anuncios')}.querySelector('.time-digits').textContent === '0:12'`), JSON.stringify(timers));

    // El aspecto: anillo, mediano, arriba a la derecha; la vista previa lo muestra.
    await click(`${ws}.querySelector('.time-chips [data-value=anillo]')`);
    await click(`${ws}.querySelector('.time-chips [data-value=m]')`);
    await click(`${ws}.querySelector('.time-place[data-value=tr]')`);
    await sleep(300);
    check('el estilo, el tamaño y el sitio se eligen, y la vista previa los muestra', await run(`const c = ${ws}.querySelector('.time-preview .clk'); return c?.dataset.style === 'anillo' && c.dataset.size === 'm' && c.dataset.place === 'tr' && c.querySelector('.clk-title').textContent === 'Anuncios'`));

    // La otra pantalla de proyección, con su sintetizador de mentira, y el de esta página.
    await run(`const w = window; ${STUB}`);
    await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:640px;height:360px;z-index:99;border:0'; document.body.append(f);`);
    await until(`${far}?.readyState === 'complete'`, 20);
    await run(`const w = document.querySelector('#pantalla').contentWindow; ${STUB}`);

    await click(`${ws}.querySelector('.time-bar .btn.primary')`);
    await sleep(800);
    let air = await airNow();
    check('«Proyectar» lo pone al aire con su aspecto; desde el módulo no empieza solo', air?.kind === 'clock' && air.id === ads.id && air.style === 'anillo' && air.place === 'tr' && !(await timersNow())[0].clock.playing
      && await until(`${far}.querySelector('.stage-content .clk[data-style=anillo] .clk-digits')?.textContent === '0:12'`, 10), JSON.stringify(air));
    await click(liveBtn('Sumar un minuto'));
    await sleep(500);
    check('«+1 min» de los mandos al aire le suma un minuto', (await timersNow())[0].clock.duration === 72);
    await click(liveBtn('Restar un minuto'));
    await sleep(500);
    check('y «−1 min» se lo quita', (await timersNow())[0].clock.duration === 12);
    await click(liveBtn('Empezar'));
    await sleep(500);
    check('«Empezar» de los mandos al aire lo pone en marcha', (await timersNow())[0].clock.playing === true && await until(`${LIVE}.querySelector('.clk-ctl-digits')?.textContent !== '0:12'`, 10));
    // Los últimos 10 segundos: tictac (más marcado en los últimos 5) y, al llegar a cero, la alarma. Suena una sola página.
    const heardTicks = await until(`(document.querySelector('#pantalla').contentWindow.__audio.length + window.__audio.length) > 0 && ${far}.querySelector('.stage-content .clk')?.dataset.done === '1'`, 45);
    await sleep(800);
    const sounds = await run(`return JSON.stringify({ here: window.__audio, far: document.querySelector('#pantalla').contentWindow.__audio })`).then(JSON.parse);
    const played = sounds.here.length ? sounds.here : sounds.far;
    const ticks = played.filter((o) => o.type === 'triangle').length;
    check('en los últimos 10 segundos suena el tictac, y al llegar a cero la alarma, en una sola pantalla', heardTicks && (sounds.here.length === 0 || sounds.far.length === 0)
      && ticks >= 9 && ticks <= 10 && [880, 1108.73, 1318.51].every((f) => played.some((o) => o.f === f)), `${ticks} tics; aquí ${sounds.here.length}, en la otra ${sounds.far.length}`);
    check('al llegar a cero se queda quieto en 0:00', await run(`return ${far}.querySelector('.stage-content .clk-digits').textContent === '0:00'`) && await until(`${rowOf('Anuncios')}.querySelector('.time-digits').textContent === '0:00'`, 5));
    await click(`${rowOf('Anuncios')}.querySelector('[aria-label^="Volver al principio"]')`);
    await sleep(500);
    check('«Volver al principio» de la lista lo deja en su duración', (await timersNow())[0].clock.position === 0 && await until(`${rowOf('Anuncios')}.querySelector('.time-digits').textContent === '0:12'`, 5));

    // Un cronómetro, en una capa: con su botón en «Capas».
    await click(`${ws}.querySelector('.ws-head .btn')`);
    await sleep(300);
    await menuItem('Cronómetro');
    await sleep(300);
    await run(`${modal}.querySelector('input[aria-label=Nombre]').value = 'Alabanza';`);
    await modalButton('Guardar');
    await sleep(700);
    const praise = (await timersNow()).find((t) => t.title === 'Alabanza');
    check('«Nuevo» → «Cronómetro» lo crea, en cero', praise?.type === 'stopwatch' && await run(`return ${rowOf('Alabanza')}.querySelector('.time-digits').textContent === '0:00'`));
    await click(`[...${ws}.querySelectorAll('.time-bar .btn')].find(b => b.textContent.trim() === 'Capa')`);
    await sleep(300);
    await menuItem('Capa 2');
    await sleep(800);
    check('«Capa» lo pone en una capa: lo dibujan la proyección y, en el equipo principal, el fondo del control', await until(`${far}.querySelector('.stage-layer[data-n="2"] .clk')`, 10)
      && await until(`document.querySelector('.scene-bg .stage-layer[data-n="2"] .clk')`, 10) && await run(`return document.querySelector('.scene-status .layers-chip').textContent.trim() === '1'`));
    // Cambiar su aspecto en Tiempo lo cambia en su capa, sin volver a ponerlo en ella (2026-10-29).
    await click(`${ws}.querySelector('.time-chips [data-key=style][data-value=anillo]')`);
    check('cambiar su aspecto en Tiempo lo cambia en la capa que lo tiene', await until(`${far}.querySelector('.stage-layer[data-n="2"] .clk')?.dataset.style === 'anillo'`, 10)
      && (await run(`return (await (await fetch('/api/state')).json()).layers.slots[1].visible`)) === true, await run(`return ${far}.querySelector('.stage-layer[data-n="2"] .clk')?.dataset.style`));
    await goTo('capas');
    await sleep(500);
    await click(`document.querySelector('.ws[data-module=capas] .layer-row[data-n="2"] .layer-play')`);
    await sleep(500);
    check('en «Capas», su botón lo pone en marcha', (await timersNow()).find((t) => t.id === praise.id).clock.playing === true);
    await click(`document.querySelector('.ws[data-module=capas] .layer-row[data-n="2"] .layer-play')`);
    await sleep(400);
    // Fase 34: en la barra de abajo, la isla del cronómetro suelta su burbuja con la cuenta y sus botones (sin +1 min).
    const bubble = `document.querySelector('.tb-layers .island[data-n="2"] .island-extra')`;
    check('en la barra de abajo, la isla del cronómetro lleva su burbuja con la cuenta, sin «+1»', await until(bubble, 10)
      && await run(`const b = ${bubble}; return b.dataset.state === 'paused' && /^\\d+:\\d\\d$/.test(b.querySelector('.ix-digits').textContent) && b.querySelector('.ix-plus').hidden`));
    await click(`${bubble}.querySelector('.ix-play')`);
    await sleep(1500);
    check('su botón lo pone en marcha y la cuenta avanza', (await timersNow()).find((t) => t.id === praise.id).clock.playing === true
      && await until(`${bubble}.dataset.state === 'running' && ${bubble}.querySelector('.ix-digits').textContent !== '0:00'`, 10));
    await click(`${bubble}.querySelector('.ix-play')`);
    await sleep(400);
    await click(`[...${bubble}.querySelectorAll('.ix-btn')].find(b => b.title === 'Volver al principio')`);
    await sleep(600);
    check('lo pausa y lo vuelve al principio', (await timersNow()).find((t) => t.id === praise.id).clock.playing === false && (await timersNow()).find((t) => t.id === praise.id).clock.position === 0
      && await until(`${bubble}.querySelector('.ix-digits').textContent === '0:00'`, 5));
    // Encima de un himno que suena, también al volver de «Negro» (el dueño vio el 2026-10-25 que el video lo tapaba
    // y que solo asomaba durante el fundido).
    if (HAS_FFMPEG) {
      await run(`return await ${post('projection.show', { kind: 'song', data: { number: 9, track: 'vocal' } })}`);
      await run(`return await ${post('projection.control', { playing: true })}`);
      const songOn = await until(`${far}.querySelector('.stage-content .clip-video')`, 15);
      await sleep(700);
      const overSong = songOn && await run(`return ${layerOnTop(far, 2)}`);
      await run(`return await ${post('projection.mode', { mode: 'black' })}`);
      await sleep(600);
      await run(`return await ${post('projection.mode', { mode: 'live' })}`);
      await sleep(900);
      check('con un himno sonando, el reloj de la capa queda encima, también tras «Negro»', overSong && await run(`return ${layerOnTop(far, 2)}`), `himno al aire: ${songOn}, encima: ${overSong}`);
      await run(`return await ${post('projection.clear')}`);
    }
    await run(`return await ${post('layers.clear', { n: 2 })}`);
    await goTo('tiempo');
    await sleep(500);

    // Al orden del culto; proyectado desde ahí, empieza solo si está en su principio.
    await click(`${rowOf('Anuncios')}.querySelector('.time-pick')`);
    await sleep(300);
    await click(`[...${ws}.querySelectorAll('.time-bar .btn')].find(b => b.textContent.includes('Añadir al orden'))`);
    await sleep(600);
    const orderItem = (await run(`return JSON.stringify((await (await fetch('/api/state')).json()).order.items.find(i => i.kind === 'clock'))`).then(JSON.parse));
    check('«Añadir al orden» lo añade con su aspecto', orderItem?.title === 'Anuncios' && orderItem.data.style === 'anillo');
    await run(`return await ${post('order.show', { id: orderItem?.id })}`);
    await sleep(600);
    check('proyectado desde el orden, empieza solo', (await timersNow()).find((t) => t.id === ads.id).clock.playing === true);
    await click(liveBtn('Pausar'));
    await sleep(400);

    // Cambiar y eliminar desde el menú de cada uno.
    await click(`${rowOf('Alabanza')}.querySelector('[aria-label^="Opciones"]')`);
    await sleep(300);
    await menuItem('Cambiar');
    await sleep(300);
    await run(`${modal}.querySelector('input[aria-label=Nombre]').value = 'Alabanza del sábado';`);
    await modalButton('Guardar');
    await sleep(600);
    check('«Cambiar» le cambia el nombre', (await timersNow()).some((t) => t.title === 'Alabanza del sábado'));
    await click(`${rowOf('Alabanza del sábado')}.querySelector('[aria-label^="Opciones"]')`);
    await sleep(300);
    await menuItem('Eliminar');
    await sleep(300);
    await modalButton('Eliminar');
    await sleep(600);
    check('«Eliminar» lo quita de la lista', !(await timersNow()).some((t) => t.id === praise.id) && await run(`return !${rowOf('Alabanza del sábado')}`));
    await run(`document.querySelector('#pantalla').remove()`);
    await run(`return await ${post('projection.mode', { mode: 'clear' })}`);
  }

  console.log('\n1. Interfaz · Orden: citas de un texto o documento');
  {
    // Fase 27: se pega un texto o se elige un Word o un PDF (hechos aquí mismo), se revisan las citas y se añaden de
    // una vez. Los textos son inventados.
    const ow = `document.querySelector('.ws[data-module=orden]')`;
    const box = `document.querySelector('.review-box')`;
    const rows = `[...${box}.querySelectorAll('.review-row')]`;
    const row = (label) => `${rows}.find(r => r.textContent.includes(${JSON.stringify(label)}))`;
    const summary = () => run(`return ${box}.querySelector('.review-summary').textContent`);
    const addButton = `[...${box}.querySelectorAll('.review-actions .btn')].at(-1)`;
    const tail = async (n) => (await run(`return JSON.stringify((await (await fetch('/api/state')).json()).order.items.map(i => (i.kind === 'section' ? '§ ' : '') + i.title))`).then(JSON.parse)).slice(-n);
    const open = async () => { await click(`${ow}.querySelector('.order-add')`); await sleep(250); await menuItem('Citas de un texto'); await sleep(300); };
    const where = (label) => run(`const s = ${box}.querySelector('.citas-where select'); s.value = [...s.options].find(o => o.textContent.includes(${JSON.stringify(label)})).value; s.dispatchEvent(new Event('change'));`);
    await goTo('orden');
    await sleep(500);
    await open();
    check('«Añadir» → «Citas de un texto o documento» abre una ventana para pegar un texto o elegir un documento', await run(`return Boolean(${box}?.querySelector('.review-text')) && ${box}.querySelector('input[type=file]').accept.includes('.docx') && [...${box}.querySelectorAll('.btn')].some(b => b.textContent.includes('Elegir documento'))`));
    await run(`${box}.querySelector('.review-text').value = ${JSON.stringify('Lectura: Efesios 2:8-9 y Romanos 8:28.\nTodos pecaron (Ro 3.23). Fíjense en el v. 18.\nJuan 3 hermanos vinieron. Rut 5 años.')};`);
    await click(`[...${box}.querySelectorAll('.btn')].find(b => b.textContent.includes('Buscar las citas'))`);
    check('encuentra las citas (no «Juan 3 hermanos» ni «Rut 5 años»): las seguras, marcadas; la dudosa, sin marcar, con su porqué y otra opción', await until(`${rows}.length === 4`, 30)
      && await run(`const d = ${box}.querySelector('.review-row.doubt'); return ${rows}.filter(r => r.querySelector('input').checked).length === 3 && !d.querySelector('input').checked && d.querySelector('.review-why') && d.querySelectorAll('select option').length === 2 && ${row('Romanos 3:23')}.querySelector('.review-ctx mark').textContent === 'Ro 3.23'`)
      && (await summary()) === '4 citas encontradas; 3 marcadas.', await run(`return ${box}.textContent`));
    await run(`const s = ${box}.querySelector('.review-row.doubt select'); s.value = '1'; s.dispatchEvent(new Event('change'));`);
    check('elegir la otra opción de una dudosa la marca', (await summary()) === '4 citas encontradas; 4 marcadas.');
    await click(`[...${box}.querySelectorAll('.review-top .link')].find(b => b.textContent === 'Ninguna')`);
    check('«Ninguna» desmarca todas y apaga «Añadir»', (await summary()).endsWith('0 marcadas.') && await run(`return ${addButton}.disabled`));
    await click(`[...${box}.querySelectorAll('.review-top .link')].find(b => b.textContent === 'Marcar todas')`);
    await click(`${box}.querySelector('.review-row.doubt input')`);
    check('«Marcar todas» las marca, y cada una se desmarca sola', (await summary()).endsWith('3 marcadas.') && await run(`return ${addButton}.textContent === 'Añadir 3 al orden'`));
    await run(`const t = ${box}.querySelector('.citas-where input'); t.value = 'Sermón de prueba';`);
    await click(addButton);
    check('«Añadir 3 al orden» las añade en una sección nueva y cierra la ventana', await until(`!${box}`, 20)
      && JSON.stringify(await tail(4)) === JSON.stringify(['§ Sermón de prueba', 'Efesios 2:8-9', 'Romanos 8:28', 'Romanos 3:23']) && (await text('#toast')).includes('Añadidas al orden: 3 citas'), JSON.stringify(await tail(4)));

    const word = path.join(tmp, 'Bosquejo del domingo.docx');
    fs.writeFileSync(word, makeDocx(['Texto: Juan 3:16', 'Repaso: Romanos 8:28']));
    await open();
    await chooseFiles('.review-box input[type=file]', [word]);
    check('un Word se lee en el navegador: lo que ya está en el orden sale sin marcar, y la sección nueva lleva el nombre del documento', await until(`${rows}.length === 2`, 30)
      && await run(`return ${row('Juan 3:16')}.querySelector('input').checked && !${row('Romanos 8:28')}.querySelector('input').checked && ${row('Romanos 8:28')}.textContent.includes('ya está en el orden') && ${box}.querySelector('.citas-where input').value === 'Bosquejo del domingo'`), await run(`return ${box}?.textContent`));
    await where('Al final de «Sermón de prueba»');
    check('elegir una sección que ya existe esconde el nombre de la nueva', await run(`return ${box}.querySelector('.citas-where input').hidden`));
    await click(addButton);
    check('y se añaden al final de esa sección', await until(`!${box}`, 20) && JSON.stringify(await tail(2)) === JSON.stringify(['Romanos 3:23', 'Juan 3:16']), JSON.stringify(await tail(3)));

    const notes = path.join(tmp, 'notas.pdf');
    fs.writeFileSync(notes, makePdf([{ text: 'Lectura Juan 3:16' }, { text: 'Luego Salmos 23:1-3' }]));
    await open();
    await chooseFiles('.review-box input[type=file]', [notes]);
    check('un PDF también, página a página: cada cita dice en qué página está', await until(`${rows}.length === 2`, 40)
      && await run(`return ${row('Salmos 23:1-3')}.querySelector('input').checked && ${row('Salmos 23:1-3')}.textContent.includes('página 2') && !${row('Juan 3:16')}.querySelector('input').checked`), await run(`return ${box}?.textContent`));
    await where('Al final del orden');
    await click(addButton);
    check('«Al final del orden» las pone al final', await until(`!${box}`, 20) && (await tail(1))[0] === 'Salmos 23:1-3', JSON.stringify(await tail(2)));

    // Un PDF de imágenes, sin texto (lo hace una web o un escáner): el equipo principal lee su texto (1.33.1).
    if (CAN_OCR) {
      const jpeg = Buffer.from(await run(`const c = document.createElement('canvas'); c.width = 1400; c.height = 800; const x = c.getContext('2d'); x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); x.fillStyle = '#111'; x.font = 'bold 60px sans-serif'; x.fillText('Lectura: Juan 3:16', 80, 280); x.fillText('Luego Salmos 23:1-3', 80, 460); return c.toDataURL('image/jpeg', 0.92).split(',')[1];`), 'base64');
      const scanned = path.join(tmp, 'escaneado.pdf');
      fs.writeFileSync(scanned, makeImagePdf([{ jpeg, width: 1400, height: 800 }]));
      await open();
      await chooseFiles('.review-box input[type=file]', [scanned]);
      // Leer el texto de una imagen con el equipo cargado (tres grupos a la vez) pasó de 24 s dos veces: hasta un minuto.
      check('un PDF de imágenes, sin texto: el equipo principal lee su texto y salen sus citas', await until(`${rows}.length === 2`, 150) && await run(`return Boolean(${row('Juan 3:16')} && ${row('Salmos 23:1-3')})`), await run(`return ${box}?.textContent`));
      await press('Escape');
    }

    const old = path.join(tmp, 'viejo.doc');
    fs.writeFileSync(old, 'no es un docx');
    expectError('Word antiguo');
    await open();
    await chooseFiles('.review-box input[type=file]', [old]);
    check('un Word antiguo (.doc) se rechaza diciendo cómo guardarlo, sin cerrar la ventana', await until(`document.querySelector('#toast').textContent.includes('.docx')`, 10) && await run(`return Boolean(${box}?.querySelector('.review-text'))`));
    await press('Escape');
    check('Esc cierra la ventana', await until(`!${box}`, 10), await run(`return document.querySelectorAll('.review-box').length + ' ventanas; foco en ' + document.activeElement.className`));

    const quick = `${ow}.querySelector('.search input')`;
    await run(`const i = ${quick}; i.focus(); const d = new DataTransfer(); d.setData('text/plain', ${JSON.stringify('Juan 3:16\nSalmos 23:1')}); i.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true }));`);
    check('pegar varias citas en la cita rápida abre la lista para revisarlas', await until(`${box} && ${rows}.length === 2`, 30) && await run(`return !${quick}.value`),
      await run(`return document.querySelectorAll('.review-box').length + ' ventanas, ' + document.querySelectorAll('.review-row').length + ' filas; ' + (document.querySelector('.review-status')?.textContent || '')`));
    await press('Escape');
    check('Esc cierra la ventana sin añadir nada', await until(`!${box}`, 10) && (await tail(1))[0] === 'Salmos 23:1-3');
    await type('.ws[data-module=orden] .search input', 'Juan 3:16; Romanos 8:28');
    check('y escribirlas separadas por «;», también', await until(`${box} && ${rows}.length === 2`, 30));
    await press('Escape');
  }

  console.log('\n1. Interfaz · Ajustes: espacio en disco y limpiar');
  {
    // Lo que bajó la parte de YouTube ocupa sitio; cada categoría se borra con su botón, tras confirmarlo dos veces
    // (decisión 36; por categoría desde la 1.31).
    await goTo('ajustes');
    await sleep(1200);
    const diskRow = (id) => `document.querySelector('.disk-row[data-id=${id}] strong')`;
    const trash = (id) => `document.querySelector('.disk-row[data-id=${id}] .icon-btn')`;
    check('Ajustes dice cuánto ocupa cada cosa subida o descargada, y lo libre del disco', await until(`${diskRow('youtube')} && ${diskRow('youtube')}.textContent !== '0 MB'`, 20)
      && await run(`return document.querySelectorAll('.disk-row').length === 7 && document.querySelector('.disk-row.total') && /Libre en el disco/.test(document.querySelector('.disk-list').nextElementSibling.textContent)`),
      await run(`return [...document.querySelectorAll('.disk-row')].map(r => r.textContent).join(' | ')`));
    check('cada categoría tiene su botón de borrar, salvo las copias para celulares (se van con su video) y el total',
      await run(`return ![...document.querySelectorAll('.settings .btn')].some(b => b.textContent.includes('Limpiar multimedia')) && ['youtube', 'clips', 'images', 'slides', 'pages'].every((id) => document.querySelector(\`.disk-row[data-id=\${id}] .icon-btn\`)) && !${trash('copies')} && !document.querySelector('.disk-row.total .icon-btn') && !${trash('youtube')}.disabled`));
    await click(trash('youtube'));
    await sleep(400);
    check('antes de borrar, pide confirmarlo y dice qué se borra y qué no', await run(`return ${modal}.textContent.includes('YouTube') && ${modal}.textContent.includes('Contenido')`));
    await modalButton('Borrar');
    await sleep(400);
    check('y lo pregunta una segunda vez: «No se puede deshacer»', await run(`return document.querySelectorAll('.modal').length === 1 && ${modal}.textContent.includes('No se puede deshacer') && ${modal}.textContent.includes('YouTube')`));
    await modalButton('Sí, borrar');
    check('«Sí, borrar» borra los videos de YouTube y lo dice', await until(`!${modal} && document.querySelector('#toast').textContent.includes('se liberaron')`, 20)
      && await run(`const s = await (await fetch('/api/state')).json(); return s.media.youtube.length === 0 && ${diskRow('youtube')}.textContent === '0 MB' && ${trash('youtube')}.disabled`), await text('#toast'));

    // Tamaño de la interfaz (Ajustes, «Este dispositivo»; 1.31): sin números, una A pequeña y una grande; de 1 a 1,08,
    // al instante, y se recuerda en este dispositivo al volver a abrir la página.
    const slider = `document.querySelector('.ui-size input[type=range]')`;
    const zoomNow = () => run(`return getComputedStyle(document.documentElement).zoom`);
    check('«Tamaño de la interfaz» es un deslizador entre una A pequeña y una grande, del tamaño de ahora a un 8 % más', await run(`const s = ${slider}; const a = [...document.querySelectorAll('.ui-size .ui-a')]; return s.min === '1' && s.max === '1.08' && Number(s.value) === 1 && a.length === 2 && a.every((x) => x.textContent === 'A') && parseFloat(getComputedStyle(a[1]).fontSize) > parseFloat(getComputedStyle(a[0]).fontSize) && !/\\d\\s*%/.test(document.querySelector('.ui-size').textContent)`) && (await zoomNow()) === '1');
    await run(`const s = ${slider}; s.value = '1.08'; s.dispatchEvent(new Event('input'));`);
    await sleep(300);
    check('al máximo, toda la interfaz crece al instante', (await zoomNow()) === '1.08' && await run(`return JSON.parse(localStorage.getItem('manna.interfaz.tamano')) === 1.08`));
    await chrome.send('Page.reload');
    await sleep(2200);
    await goTo('ajustes');
    await sleep(500);
    check('y al volver a abrir la página sigue así, sin desbordarse de lado', (await zoomNow()) === '1.08' && await run(`return document.documentElement.scrollWidth <= innerWidth && Number(${slider}?.value) === 1.08`));
    await run(`const s = ${slider}; s.value = '1'; s.dispatchEvent(new Event('input'));`);
    await sleep(300);
    check('y vuelve al tamaño de siempre', (await zoomNow()) === '1' && await run(`return !document.documentElement.style.getPropertyValue('--zoom')`));
  }
  }

  // ---- Grupo «biblioteca» (2): diapositivas, presentador y páginas web ----
  if (inGroup('biblioteca')) {
  console.log('\n1. Interfaz · Presentaciones (grupo de Medios)');
  {
    const ws = `document.querySelector('.ws[data-module=medios]')`;
    const dbar = `document.querySelector('.deck-bar')`;
    const decksNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).slides.decks)`).then(JSON.parse);
    const onAir = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ item: s.projection.item, live: s.live.state, order: s.order.items })`).then(JSON.parse);
    const pickFile = async (file) => { await chooseFiles(MEDIA_FILES, [file]); await sleep(600); };
    const groupsShown = () => run(`return [...document.querySelectorAll('.media-body .media-group')].filter((g) => g.getClientRects().length).map((g) => g.dataset.group).join()`);
    const slide = (n) => `${ws}.querySelector('.slide-pick[data-n="${n}"]')`;
    const deckMenu = async (cardJs, label) => { await click(`${cardJs}.querySelector('.deck-more')`); await sleep(300); await menuItem(label); await sleep(400); };
    const liveBox = LIVE;
    const cats = `document.querySelector('.ws[data-module=medios] .media-cats')`;
    const catChip = (label) => `[...${cats}.querySelectorAll('.chip')].find(c => c.textContent.startsWith(${JSON.stringify(label)}))`;
    // Si se ve (y no solo si existe): el grupo oculto conserva sus tarjetas.
    const seen = (js) => `(${js}?.getClientRects().length > 0)`;
    await openSlides();
    check('las presentaciones son un grupo de Medios (sin botón en el dock): sin ninguna, su grupo y su barra no se ven', await run(`return document.title === 'Manna · Medios' && !document.querySelector('.dock-item[data-id=diapositivas]') && document.querySelector('.media-group[data-group=diapositivas]').hidden && ${dbar}.hidden`));
    const notDeck = path.join(tmp, 'no-es-presentacion.txt');
    fs.writeFileSync(notDeck, 'unas notas');
    await pickFile(notDeck);
    check('un archivo que Manna no sabe usar se rechaza con un aviso, sin abrir ninguna ventana', (await text('#toast')).includes('Manna no sabe usar ese archivo') && await run(`return !${modal}`), await text('#toast'));

    // Un PDF de verdad, de cuatro páginas, hecho aquí mismo. Lo convierte este Chrome con pdf.js.
    const COLORS = [[29, 78, 216], [15, 118, 110], [190, 18, 60], [124, 58, 237]];
    const report = path.join(tmp, 'informe_de-tesoreria.pdf');
    fs.writeFileSync(report, makePdf(COLORS.map((color, i) => ({ text: `Diapositiva ${i + 1}`, color }))));
    await pickFile(report);
    check('al elegir un PDF propone un nombre y dice cuántas diapositivas tiene', await run(`return ${modal}.querySelector('h2').textContent === 'Subir una presentación' && ${modal}.querySelector('input').value === 'informe de tesoreria'`)
      && await until(`${modal}.querySelector('.deck-up-status').textContent.startsWith('4 diapositivas') && !${modal}.querySelector('.btn.primary').disabled`, 40), await run(`return ${modal}.querySelector('.deck-up-status')?.textContent`));
    check('avisa de lo que se pierde: animaciones, transiciones y videos', await run(`return ${modal}.querySelector('.deck-up-note').textContent.includes('animaciones')`));
    await run(`${modal}.querySelector('input').value = 'Informe de tesorería';`);
    await modalButton('Subir');
    check('convierte cada página en una imagen, las sube y cierra la ventana', await until(`!${modal} && ${ws}.querySelectorAll('.slide-pick').length === 4`, 80), await run(`return ${modal}?.querySelector('.deck-up-status')?.textContent || ''`));
    check('queda elegida sin abrir sus diapositivas: la lista no cambia y la barra ofrece «Ver diapositivas»', await groupsShown() === 'imagenes,videos,audios,diapositivas' && await run(`return document.querySelector('.deck-side[aria-label=Diapositivas]').hidden && ${dbar}.querySelector('.deck-see').textContent === 'Ver diapositivas'`), await groupsShown());
    await click(`${dbar}.querySelector('.deck-see')`);
    await sleep(400);
    check('«Ver diapositivas» las pone al lado de la lista, que sigue a la vista con la elegida', await groupsShown() === 'imagenes,videos,audios,diapositivas' && await run(`const side = document.querySelector('.deck-side[aria-label=Diapositivas]'), body = ${ws}.querySelector('.media-body'), b = body.getBoundingClientRect(), card = ${ws}.querySelector('.deck.selected').getBoundingClientRect(); return !side.hidden && side.getBoundingClientRect().left >= b.right - 1 && getComputedStyle(body).visibility === 'visible' && card.top >= b.top - 1 && card.bottom <= b.bottom + 1 && side.querySelector('.deck-side[aria-label=Diapositivas] .deck-side-head strong').textContent === 'Informe de tesorería' && ${dbar}.querySelector('.deck-see').textContent === 'Ocultar diapositivas'`),
      await run(`const s = document.querySelector('.deck-side[aria-label=Diapositivas]').getBoundingClientRect(), b = ${ws}.querySelector('.media-body').getBoundingClientRect(); return JSON.stringify({ side: [s.left, s.width], body: [b.left, b.right] })`));
    check('y se ven grandes, con la imagen entera y no la miniatura; las tarjetas de la cuadrícula no cambian de tamaño', await run(`const p = document.querySelector('.deck-side[aria-label=Diapositivas] .slide-pick'); return p.getBoundingClientRect().width > 300 && !/\\/m\\d+\\./.test(p.querySelector('img').getAttribute('src'))`)
      && Math.abs(await run(`return ${ws}.querySelector('.deck.selected').getBoundingClientRect().width`) - 190) < 1, await run(`const p = document.querySelector('.deck-side[aria-label=Diapositivas] .slide-pick'); return JSON.stringify({ w: p.getBoundingClientRect().width, src: p.querySelector('img').getAttribute('src'), card: ${ws}.querySelector('.deck.selected').getBoundingClientRect().width })`));
    let decks = await decksNow();
    const deck = decks[0] || {};
    check('queda en la biblioteca con sus cuatro diapositivas, grandes y con miniatura', decks.length === 1 && deck.name === 'Informe de tesorería' && deck.pages === 4 && deck.width === 2560 && deck.height === 1440 && deck.thumbs === true && deck.source === 'pdf'
      && await run(`const r = await fetch(${JSON.stringify(`${deck.base}4.jpg`)}); return r.status === 200 && r.headers.get('content-type') === 'image/jpeg'`), JSON.stringify(decks.map((d) => [d.name, d.pages, d.width, d.height, d.thumbs])));
    const deckCard = `${ws}.querySelector('.deck[data-id="${deck.id}"]')`;
    check('elegida, con la miniatura de portada en su tarjeta y sus diapositivas con la imagen entera', await until(`${deckCard}.classList.contains('selected') && ${deckCard}.querySelector('.deck-cover img').naturalWidth === 320 && ${ws}.querySelectorAll('.slide-thumb img').length === 4 && ${ws}.querySelector('.slide-thumb img').naturalWidth === 2560`, 20)
      && await run(`return ${deckCard}.querySelector('small').textContent.startsWith('4 diapositivas · PDF')`));
    await click(slide(2));
    await sleep(500);
    check('al elegir una diapositiva la barra dice cuál es', await run(`return ${slide(2)}.classList.contains('selected') && ${dbar}.querySelector('.sel-ref').textContent === 'Diapositiva 2 de 4' && ${dbar}.querySelector('.hint').textContent === 'Informe de tesorería'`));
    await click(`${deckCard}.querySelector('.deck-pick')`);
    await sleep(300);
    check('volver a tocar la presentación no cambia la diapositiva escogida', await run(`return ${dbar}.querySelector('.sel-ref').textContent === 'Diapositiva 2 de 4' && ${slide(2)}.classList.contains('selected')`), await run(`return ${dbar}.querySelector('.sel-ref').textContent`));
    await press('Enter');
    await sleep(600);
    let air = await onAir();
    check('Enter la proyecta, y la rejilla marca cuál está al aire', air.item.kind === 'slides' && air.item.number === 2 && air.item.pages === 4 && await run(`return Boolean(${slide(2)}.querySelector('.badge.live')) && ${deckCard}.classList.contains('live') && document.querySelector('.scene-caption').textContent === 'Informe de tesorería · 2 de 4'`));
    check('los mandos dicen por dónde va, cuántas quedan y cuál sigue', await run(`const c = ${liveBox}; return c.querySelector('.slide-count strong').textContent === 'Diapositiva 2 de 4' && c.querySelector('.slide-count small').textContent === 'Quedan 2' && c.querySelector('.slide-next img').getAttribute('src') === ${JSON.stringify(`${deck.base}m3.jpg`)} && c.querySelector('.slide-next-text').textContent === 'SigueDiapositiva 3'`), await run(`return ${liveBox}.textContent`));
    // Otra pantalla de proyección: a tamaño completo carga la imagen grande.
    await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:640px;height:360px;z-index:99;border:0'; document.body.append(f);`);
    const far = `document.querySelector('#pantalla').contentDocument`;
    check('la pantalla de proyección muestra la diapositiva a su tamaño completo', await until(`${far}?.querySelector('.img-view img')?.naturalWidth === 2560 && ${far}.querySelector('.img-view img').getAttribute('src') === ${JSON.stringify(`${deck.base}2.jpg`)}`, 30));
    await press('ArrowRight');
    air = await onAir();
    check('→ pasa a la diapositiva siguiente en las dos pantallas, y la selección la acompaña', air.item.number === 3 && await until(`${far}.querySelector('.img-view img').getAttribute('src') === ${JSON.stringify(`${deck.base}3.jpg`)}`, 10) && await run(`return ${slide(3)}.classList.contains('selected') && Boolean(${slide(3)}.querySelector('.badge.live')) && !${slide(2)}.querySelector('.badge')`));
    await run(`const s = ${liveBox}.querySelector('input[type=range]'); s.value = 2; s.dispatchEvent(new Event('input'));`);
    await sleep(800);
    air = await onAir();
    const part = await run(`const root = ${far}; const i = root.querySelector('.img-view img'); const scale = Number(/scale\\(([\\d.]+)\\)/.exec(i.style.transform)?.[1]); return root.querySelector('.img-view').clientWidth / (i.naturalWidth * scale);`);
    check('una diapositiva se acerca como una imagen: la pantalla muestra la mitad de su ancho', air.live.zoom === 2 && Math.abs(part - 0.5) < 0.01 && await run(`return !${liveBox}.querySelector('.nav-frame').hidden && ![...${liveBox}.querySelectorAll('button')].some(b => b.textContent === 'Llenar')`), `se ve ${(part * 100).toFixed(1)} % del ancho`);
    await press('ArrowRight');
    air = await onAir();
    check('la siguiente empieza en vista completa, y en la última los mandos lo dicen', air.item.number === 4 && air.live.zoom === 1 && air.item.next === null && await run(`const c = ${liveBox}; return c.querySelector('.slide-count small').textContent === 'Es la última' && c.querySelector('.slide-next-text').textContent === 'SigueFin de la presentación' && c.querySelector('.slide-next').classList.contains('none')`));
    await press('ArrowRight');
    check('tras la última, → no hace nada', (await onAir()).item.number === 4);
    await press('ArrowUp');
    check('↑ mueve la selección sin tocar lo que está al aire', (await onAir()).item.number === 4 && await run(`return ${slide(3)}.classList.contains('selected') && ${dbar}.querySelector('.sel-ref').textContent === 'Diapositiva 3 de 4'`));
    await run(`document.querySelector('#pantalla').remove()`);

    await click(`[...${dbar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Añadir'))`);
    await sleep(600);
    const inOrder = (await onAir()).order.find((i) => i.kind === 'slides');
    check('la presentación se añade al orden del culto con una diapositiva por paso', Boolean(inOrder) && inOrder.title === 'Informe de tesorería' && inOrder.steps === 4 && inOrder.subtitle === 'PDF');
    await goTo('orden');
    await sleep(500);
    await click(`[...document.querySelectorAll('.ws[data-module=orden] .orow')].find(r => r.textContent.includes('Informe de tesorería'))`);
    const detail = `document.querySelector('.ws[data-module=orden] .odetail')`;
    // Las miniaturas cargan la versión pequeña de cada diapositiva (320 px), no la imagen grande.
    // Se cuentan las imágenes: mientras se ve el esqueleto de carga aún no hay ninguna.
    check('en el orden se ven sus diapositivas en miniatura, rotuladas, con la imagen pequeña de cada una', await until(`${detail}.querySelectorAll('.slide img').length === 4 && [...${detail}.querySelectorAll('.slide img')].every(i => i.naturalWidth === 320 && /\\/m\\d\\.jpg$/.test(i.getAttribute('src')))
      && [...${detail}.querySelectorAll('.slide-cap span')].map(s => s.textContent).join() === 'Diapositiva 1,Diapositiva 2,Diapositiva 3,Diapositiva 4'`, 30)
      && await run(`return ${detail}.querySelector('.odetail-head small').textContent === 'Diapositivas · PDF · 4 diapositivas'`), await run(`return [...${detail}.querySelectorAll('.slide img')].map(i => (i.getAttribute('src') || '').split('/').pop() + ' ' + i.naturalWidth).join(', ')`));
    // Un iPhone triplica los píxeles de cada miniatura: no por eso se pide la imagen grande (decenas de ellas cerraban Safari).
    const pickReport = () => click(`[...document.querySelectorAll('.ws[data-module=orden] .orow')].find(r => r.textContent.includes('Informe de tesorería'))`);
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 3, mobile: true });
    await sleep(1800); // vuelve a abrir la página
    await pickReport();
    await until(`${detail}?.querySelectorAll('.slide img').length === 4 && [...${detail}.querySelectorAll('.slide img')].every(i => i.naturalWidth)`, 20);
    check('en un celular de pantalla densa (iPhone) las miniaturas del orden siguen con la imagen pequeña', await run(`return devicePixelRatio === 3 && ${detail}.querySelectorAll('.slide img').length === 4 && [...${detail}.querySelectorAll('.slide img')].every(i => i.naturalWidth === 320)`),
      await run(`return devicePixelRatio + ' · ' + [...${detail}.querySelectorAll('.slide img')].map(i => i.clientWidth + '>' + i.naturalWidth).join(', ')`));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(1800);
    await pickReport();
    await until(`${detail}?.querySelectorAll('.slide').length >= 4`, 20);
    await click(`${detail}.querySelectorAll('.slide')[1]`);
    await sleep(600);
    air = await onAir();
    check('desde el orden se proyecta la que se toque, y «Siguiente» sigue por ahí', air.item.number === 2 && air.item.source.orderId === inOrder.id && await (async () => { await press('ArrowRight'); return (await onAir()).item.number === 3; })());

    // Un PowerPoint: lo convierte el PowerPoint del equipo principal (aquí, uno de mentira).
    await openSlides();
    await sleep(400);
    const lesson = path.join(tmp, 'escuela sabatica.pptx');
    fs.writeFileSync(lesson, makePptx([{ text: 'Uno', transition: true }, { text: 'Dos' }, { text: 'Tres' }]));
    await pickFile(lesson);
    check('un PowerPoint se sube tal cual: lo convertirá el PowerPoint del equipo', await run(`return ${modal}.querySelector('input').value === 'escuela sabatica' && ${modal}.querySelector('.deck-up-status').textContent.includes('PowerPoint del equipo principal') && !${modal}.querySelector('.btn.primary').disabled`));
    await modalButton('Subir');
    const converting = `${ws}.querySelector('.deck[data-status=converting]')`;
    check('la conversión corre de fondo, con su avance en la tarjeta y en el panel', await until(`!${modal} && ${converting}?.querySelector('.deck-status .bar') && [...document.querySelectorAll('.queue .scene-jobs .job strong')].some(s => s.textContent === 'Convirtiendo «escuela sabatica»')`, 15) && (await text('#toast')).includes('PowerPoint la está convirtiendo')
      && await until(`/Diapositiva \\d de 3/.test(${converting}?.querySelector('.deck-status small')?.textContent || '')`, 15), await run(`return ${converting}?.querySelector('.deck-status small')?.textContent`));
    check('al terminar quedan sus tres diapositivas', await until(`${ws}.querySelectorAll('.deck[data-status=ready]').length === 2`, 40) && await (async () => { decks = await decksNow(); const made = decks.find((d) => d.source === 'powerpoint'); return made?.pages === 3 && made.ext === 'png' && await run(`return ${ws}.querySelector('.deck[data-id="${made.id}"]').classList.contains('selected') && ${ws}.querySelectorAll('.slide-pick').length === 3 && [...${ws}.querySelectorAll('.slide-thumb img')].every(i => i.getAttribute('src').endsWith('.png'))`); })());
    const made = decks.find((d) => d.source === 'powerpoint') || {};

    // PowerPoint en vivo: lo pasa el propio PowerPoint (aquí, el de mentira, que apunta lo que recibe y tiene una
    // animación en la diapositiva 2); Manna pone la foto de cada diapositiva.
    const madeCard = `${ws}.querySelector('.deck[data-id="${made.id}"]')`;
    const pptSaid = () => { try { return fs.readFileSync(path.join(tmp, 'powerpoint', 'pase.jsonl'), 'utf8').trim().split('\n').map((l) => JSON.parse(l)).map((o) => [o.order, o.value].filter(Boolean).join(' ')); } catch { return []; } };
    check('en Windows con PowerPoint, un PowerPoint nuevo con una transición se pasa en vivo sin elegirlo, y la tarjeta lo dice', made.live === true && await run(`return ${madeCard}.querySelector('small').textContent.includes('PowerPoint en vivo')`), await run(`return ${madeCard}?.querySelector('small')?.textContent`));
    await click(slide(1));
    await sleep(400);
    await press('Enter');
    await sleep(800);
    await openControls();
    const pptChip = (t) => `document.querySelector('.tb-extra .tool-chip[data-tool=${t}]')`;
    check('con PowerPoint en vivo, la barra ofrece «Señalar» (el punto va encima del pase) y «Mover»', await run(`return !${pptChip('point')}.hidden && !${pptChip('move')}.hidden`));
    check('al proyectarla, PowerPoint empieza por esa diapositiva, y los mandos dicen que la pasa él', pptSaid().filter((o) => o !== 'punto').at(-1) === 'ir 1' && (await onAir()).item.powerpoint === true
      && await run(`const c = ${liveBox}; return !c.querySelector('.slide-ppt').hidden && c.querySelector('.slide-ppt').textContent.includes('PowerPoint') && !c.querySelector('.live-part').hidden`), pptSaid().join(', '));
    // «Mover» con la rueda sobre la proyección: PowerPoint se aparta mientras está acercada; «Vista completa» lo trae.
    await tapEl(pptChip('move'));
    await run(`document.querySelector('.scene-bg').dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true, cancelable: true }))`);
    await sleep(600);
    check('al acercarla con «Mover», PowerPoint se aparta y se ve la imagen de Manna acercada', pptSaid().at(-1) === 'parar' && (await onAir()).live.zoom > 1, pptSaid().slice(-3).join(', '));
    await tapEl(pptChip('move'));
    await click(`[...${liveBox}.querySelectorAll('button')].find(b => b.textContent.includes('Vista completa'))`);
    await sleep(600);
    check('«Vista completa» la devuelve a PowerPoint, en la misma diapositiva', pptSaid().at(-1) === 'ir 1' && (await onAir()).live.zoom === 1, pptSaid().slice(-3).join(', '));
    await press('ArrowRight');
    await sleep(500);
    const passed = (await onAir()).item.number;
    await press('ArrowRight');
    await sleep(500);
    check('«Siguiente» lo da PowerPoint: pasa la diapositiva y, si tiene, sus animaciones', passed === 2 && (await onAir()).item.number === 2 && pptSaid().filter((o) => o === 'siguiente').length === 2, `${passed} → ${(await onAir()).item.number}: ${pptSaid().join(', ')}`);
    await deckMenu(madeCard, 'Pasar como imágenes');
    check('«Pasar como imágenes» la cierra en PowerPoint y los mandos dejan de decir que la pasa él', await until(`${LIVE}.querySelector('.slide-ppt').hidden`, 10) && pptSaid().at(-1) === 'cerrar' && (await decksNow()).find((d) => d.id === made.id)?.live === false
      && await run(`return !${madeCard}.querySelector('small').textContent.includes('en vivo')`), pptSaid().join(', '));

    // Con una capa a la vista (fase 31), la ventana de PowerPoint la taparía: va como imágenes hasta que se oculte.
    // La capa, por la API (sus botones los pulsa «Capas», más abajo): una página de este mismo Manna.
    await run(`return await ${post('web.add', { url: `${local}/logo.svg`, name: 'Logo en una capa' })}`);
    const logoPage = (await run(`return JSON.stringify((await (await fetch('/api/state')).json()).web.pages)`).then(JSON.parse)).find((p) => p.name === 'Logo en una capa');
    await run(`return await ${post('layers.set', { n: 1, kind: 'web', data: { id: logoPage?.id } })}`);
    await run(`return await ${post('slides.live', { id: made.id, on: true })}`);
    await sleep(800);
    const before = pptSaid().length;
    await run(`return await ${post('projection.show', { kind: 'slides', data: { id: made.id }, step: 0 })}`);
    await sleep(1000);
    check('con una capa a la vista, un PowerPoint en vivo va como imágenes y los mandos lo dicen', pptSaid().length === before && (await onAir()).item.powerpoint === false && (await onAir()).item.covered === true
      && await until(`[...${LIVE}.querySelectorAll('.slide-ppt')].some(p => !p.hidden && p.textContent.includes('Hay una capa a la vista'))`, 10), pptSaid().slice(before).join(', '));
    await run(`return await ${post('layers.visible', { n: 1, visible: false })}`);
    await sleep(1200);
    check('al ocultar la capa, PowerPoint lo pasa en vivo', pptSaid().slice(before).includes('ir 1') && (await onAir()).item.powerpoint === true, pptSaid().slice(before).join(', '));
    await run(`return await ${post('layers.visible', { n: 1, visible: true })}`);
    await sleep(1200);
    check('y al volver a mostrarla, PowerPoint se aparta', pptSaid().at(-1) === 'parar' && (await onAir()).item.powerpoint === false, pptSaid().slice(before).join(', '));
    await run(`return await ${post('layers.clear', { n: 1 })}`);
    await run(`return await ${post('web.remove', { id: logoPage?.id })}`);
    await run(`return await ${post('slides.live', { id: made.id, on: false })}`);
    await run(`return await ${post('projection.show', { kind: 'slides', data: { id: deck.id }, step: 2 })}`);
    await sleep(500);

    // Una presentación también se mueve a una categoría (fase 22): desde su menú y arrastrándola. Hay dos: la otra
    // tiene que quedarse donde estaba.
    // Lo último subido (el PowerPoint) quedó elegido; se eligen el informe y, si no se ven ya, sus diapositivas.
    await click(`${deckCard}.querySelector('.deck-pick')`);
    await sleep(300);
    await run(`if (document.querySelector('.deck-side[aria-label=Diapositivas]').hidden) ${dbar}.querySelector('.deck-see').click()`);
    await sleep(300);
    await click(`${madeCard}.querySelector('.deck-pick')`);
    await sleep(300);
    check('con las diapositivas a la vista, elegir otra presentación muestra las suyas', await run(`const side = document.querySelector('.deck-side[aria-label=Diapositivas]'); return !side.hidden && side.querySelector('.deck-side[aria-label=Diapositivas] .deck-side-head strong').textContent === ${madeCard}.querySelector('strong').textContent && side.querySelectorAll('.slide-pick').length === 3`));
    await click(`${deckCard}.querySelector('.deck-pick')`);
    await sleep(300);
    await click(`${ws}.querySelector('.deck-side[aria-label=Diapositivas] .deck-close')`);
    await sleep(300);
    check('la × cierra sus diapositivas, la presentación sigue elegida y las presentaciones son el último de los grupos', JSON.stringify(await groupsNow()) === JSON.stringify(['Imágenes 1', 'Videos 1', 'Audios 1', 'Presentaciones 2']) && await groupsShown() === 'imagenes,videos,audios,diapositivas'
      && await run(`return document.querySelector('.deck-side[aria-label=Diapositivas]').hidden && ${deckCard}.classList.contains('selected') && ${dbar}.querySelector('.deck-see').textContent === 'Ver diapositivas'`), JSON.stringify(await groupsNow()));
    const slideNow = () => run(`return ${dbar}.querySelector('.sel-ref').textContent`);
    const shut = await slideNow();
    await press('ArrowDown');
    check('con las diapositivas cerradas, ↓ no cambia a escondidas la que se proyectará', (await slideNow()) === shut, `${shut} → ${await slideNow()}`);
    // Cuadrícula o lista (S42), también con las presentaciones.
    check('en cuadrícula, cada presentación lleva su portada grande arriba', await run(`const c = ${ws}.querySelector('.deck .deck-cover').getBoundingClientRect(), t = ${ws}.querySelector('.deck .item-text').getBoundingClientRect(); return c.width > 150 && t.top >= c.bottom - 1`));
    await click(`${ws}.querySelector('.media-view')`);
    await sleep(300);
    check('«Ver en lista» pone una presentación por fila, con la portada pequeña', await run(`const d = [...${ws}.querySelectorAll('.deck-list .deck')].map((e) => e.getBoundingClientRect()); return d.length === 2 && d[1].top >= d[0].bottom - 2 && ${ws}.querySelector('.deck .deck-cover').getBoundingClientRect().width < 100`));
    await click(`${ws}.querySelector('.media-view')`);
    await sleep(300);
    await deckMenu(deckCard, 'Mover a una categoría');
    await menuItem('Nueva categoría');
    await sleep(300);
    await run(`${modal}.querySelector('input').value = 'Escuela sabática';`);
    await modalButton('Crear');
    await sleep(800);
    const moved = (await mediaCats())[0];
    check('«Nueva categoría…» del menú de una presentación la crea y la lleva a ella: sale de Principal y la otra se queda', moved?.name === 'Escuela sabática' && moved.items.join() === deck.id
      && await run(`return !${seen(deckCard)} && ${seen(madeCard)} && ${catChip('Escuela sabática')}.textContent === 'Escuela sabática1' && ${catChip('Principal')}.textContent === 'Principal4'`), JSON.stringify(moved) + ' ' + await run(`return JSON.stringify({ informe: ${seen(deckCard)}, ppt: ${seen(madeCard)}, chips: ${cats}.textContent })`));
    await click(catChip('Escuela sabática'));
    await sleep(400);
    check('al elegir la categoría solo se ve esa presentación', JSON.stringify(await groupsNow()) === JSON.stringify(['Presentaciones 1']) && await run(`return ${seen(deckCard)} && !${seen(madeCard)}`));
    await dragCard(deckCard, catChip('Principal'));
    await sleep(300);
    check('arrastrada con el ratón hasta «Principal», la presentación vuelve y sale de la categoría', (await mediaCats())[0]?.items.length === 0 && (await text('#toast')).includes('volvió a Principal')
      && await run(`return !${seen(deckCard)} && ${catChip('Principal')}.textContent === 'Principal5' && document.querySelector('.ws[data-module=medios] .media-body > :first-child').textContent.includes('aún no tiene nada')`), await text('#toast'));
    await click(catChip('Principal'));
    await sleep(400);
    check('y en Principal vuelve a estar, junto a la otra', await run(`return ${seen(deckCard)} && ${seen(madeCard)}`));

    await deckMenu(deckCard, 'Cambiar el nombre');
    await run(`${modal}.querySelector('input').value = 'Informe del trimestre';`);
    await modalButton('Guardar');
    await sleep(600);
    check('una presentación se renombra, también lo que está al aire', await run(`return !${modal} && ${deckCard}.querySelector('strong').textContent === 'Informe del trimestre' && document.querySelector('.scene-caption').textContent === 'Informe del trimestre · 3 de 4'`), await text('.scene-caption'));
    await deckMenu(`${ws}.querySelector('.deck[data-id="${made.id}"]')`, 'Eliminar');
    await modalButton('Eliminar');
    await sleep(700);
    check('y se elimina con todas sus imágenes', (await decksNow()).length === 1 && await run(`return (await fetch(${JSON.stringify(`${made.base}1.png`)})).status === 404`));

    // Un Keynote se sube igual: Manna lo traduce a PowerPoint al recibirlo; lo que no sabe traducir se dice en su tarjeta.
    await openSlides();
    await sleep(300);
    const keyFile = path.join(tmp, 'mensaje de keynote.key');
    fs.writeFileSync(keyFile, makeKey([{ thumbnail: makePng(4, 4), items: [{ type: 'text', x: 50, y: 50, w: 600, h: 100, text: 'Bienvenidos', font: 'Rockwell-Bold', size: 40 }, { type: 'chart', x: 50, y: 200, w: 300, h: 200 }] }, { items: [] }, { items: [] }]));
    await pickFile(keyFile);
    check('un Keynote se sube como un PowerPoint', await run(`return ${modal}.querySelector('input').value === 'mensaje de keynote' && ${modal}.querySelector('.deck-up-status').textContent.includes('La convertirá')`), await run(`return ${modal}?.textContent`));
    await modalButton('Subir');
    const keyReady = await until(`(await (await fetch('/api/state')).json()).slides.decks.some(d => d.name === 'mensaje de keynote' && d.status === 'ready')`, 40);
    const fromKey = (await decksNow()).find((d) => d.name === 'mensaje de keynote') || {};
    const keyCard = `${ws}.querySelector('.deck[data-id="${fromKey.id}"]')`;
    // Mientras Manna busca sola la letra que le falta (Rockwell, que no está en ningún sitio), la ficha muestra ese avance.
    check('Keynote se convierte, y su tarjeta dice de dónde viene y qué se ve con menos nitidez', keyReady && fromKey.source === 'keynote' && await until(`${keyCard}?.querySelector('.item-text small')?.textContent.includes('Keynote') && [...${keyCard}.querySelectorAll('.deck-status small')].some(t => t.textContent.includes('La diapositiva 1 lleva'))`, 60), JSON.stringify(fromKey));
    await run(`return await ${post('slides.remove', { id: fromKey.id })}`);
    await sleep(500);

    // Con DeckCraft (fase 33) convierte él, sin PowerPoint: la diapositiva oculta se salta y las miniaturas son pequeñas.
    // El de mentira se pone en la carpeta de programas de este servidor y se revisa el equipo; al terminar, se quita.
    if (process.platform !== 'win32') {
      const dcFile = writeFakeDeckCraft(path.join(tmp, 'data', 'herramientas'));
      await run(`return await ${post('tools.scan')}`);
      await until(`(await (await fetch('/api/state')).json()).tools.list.find(t => t.id === 'deckcraft')?.found`, 20);
      await openSlides();
      await sleep(300);
      const welcome = path.join(tmp, 'bienvenida.pptx');
      // Letra de Prueba está instalada; Letra Que Falta, en el Google Fonts de mentira; Letra Comercial, en ningún sitio; y
      // Arial (la del tema), que no está aquí, se ve con su gemela de las mismas medidas.
      fs.writeFileSync(welcome, makePptx([{ text: 'Bienvenidos', font: 'Letra de Prueba' }, { text: 'Oculta', hidden: true, font: 'Letra Comercial' }, { text: 'Anuncios', font: 'Letra Que Falta' }]));
      await pickFile(welcome);
      check('con DeckCraft en el equipo, un PowerPoint lo convertirá DeckCraft', await run(`return ${modal}.querySelector('.deck-up-status').textContent.includes('La convertirá DeckCraft')`), await run(`return ${modal}?.querySelector('.deck-up-status')?.textContent`));
      expectError('no está en Google Fonts');
      await modalButton('Subir');
      const ready = await until(`(await (await fetch('/api/state')).json()).slides.decks.some(d => d.name === 'bienvenida' && d.status === 'ready')`, 40);
      const converted = (await decksNow()).find((d) => d.name === 'bienvenida');
      check('DeckCraft la convierte: sin la oculta, en PNG y con miniaturas pequeñas', ready && converted.pages === 2 && converted.thumbs && converted.thumbExt === 'png' && converted.width === 2560
        && await until(`[...${ws}.querySelectorAll('.deck[data-id="${converted.id}"] img')].some(i => i.naturalWidth === 320 && i.getAttribute('src').endsWith('m1.png'))`, 10), JSON.stringify(converted));
      // Las letras (2026-11-14): al terminar de convertirla, Manna busca solo las que faltan, baja la que está en Google Fonts
      // (el de mentira) y la convierte de nuevo; de la que no está en ningún sitio dice que se puede subir. Arial no falta:
      // se ve con su gemela de las mismas medidas.
      const deckNow = `(await (await fetch('/api/state')).json()).slides.decks.find(d => d.id === ${JSON.stringify(converted.id)})`;
      const card = `${ws}.querySelector('.deck[data-id="${converted.id}"]')`;
      check('al llegar, busca sola las letras que faltan: baja la de Google Fonts, la convierte de nuevo y dice cuál no está en ningún sitio', await until(`(${deckNow})?.redone && (${deckNow}).missingFonts?.join() === 'Letra Comercial'`, 40)
        && fs.existsSync(path.join(fontsDir, 'LetraQueFalta-Regular.ttf'))
        && await until(`${card}?.querySelector('.deck-status.error')?.textContent.includes('Letra Comercial no está en Google Fonts')`, 10)
        && await until(`[...${card}.querySelectorAll('img')].some(i => i.naturalWidth === 320 && i.getAttribute('src').includes('m1.png?v='))`, 10),
        await run(`return JSON.stringify({ deck: ${deckNow}, card: ${card}?.querySelector('.deck-status')?.textContent })`));
      check('Arial no sale como letra que falta: se ve con su gemela, de las mismas medidas', !(await run(`return (${deckNow}).missingFonts.includes('Arial')`))
        && await run(`return ${card}.querySelector('.deck-status').textContent.includes('Arial se ve con Liberation Sans, de las mismas medidas')`));
      const fontsCard = `${card}.querySelector('.deck-fonts')`;
      check('tras el intento, el botón ya no dice «Instalar»: dice «Revisar de nuevo»', await run(`return ${fontsCard}.textContent === 'Revisar de nuevo'`));
      const tries = `(await (await fetch('/api/state')).json()).jobs.list.filter(j => j.ref === ${JSON.stringify(converted.id)} && j.title === 'Instalando sus letras').length`;
      const triedBefore = await run(`return ${tries}`);
      await click(fontsCard);
      check('«Revisar de nuevo» vuelve a buscarla', await until(`${tries} > ${triedBefore}`, 20) && await until(`(await (await fetch('/api/state')).json()).jobs.list.filter(j => j.ref === ${JSON.stringify(converted.id)}).every(j => j.state !== 'running')`, 40));
      // «Subir una letra»: la que alguien tiene (una comercial) se elige en el dispositivo, se instala y la convierte.
      const before = await run(`return (${deckNow}).redone`);
      const upFile = path.join(tmp, 'Letra Comercial.ttf');
      fs.writeFileSync(upFile, makeFont('Letra Comercial'));
      check('la ficha ofrece «Subir una letra»', await run(`return ${card}.querySelector('.deck-font-up')?.textContent === 'Subir una letra'`));
      await chooseFiles(`.deck[data-id="${converted.id}"] .deck-font-actions input[type=file]`, [upFile]);
      check('«Subir una letra» la instala, la convierte de nuevo y quita el aviso', await until(`(${deckNow})?.redone > ${before} && !(${deckNow}).missingFonts?.length && !${card}.querySelector('.deck-status.error')`, 40)
        && fs.readdirSync(fontsDir).some((f) => f.startsWith('letracomercial-')), await run(`return JSON.stringify(${deckNow})`));
      const redone = await run(`return (${deckNow}).redone`);
      await deckMenu(`${ws}.querySelector('.deck[data-id="${converted.id}"]')`, 'Convertir de nuevo');
      check('«Convertir de nuevo» la vuelve a convertir desde el PowerPoint original', await until(`(${deckNow})?.redone > ${redone}`, 40));

      // DeckCraft con animaciones (fase 33, parte 3), con una DeckCraft web de mentira: la pasa la pantalla que suena
      // (aquí, sin ventana de proyección, el control), «Siguiente» le llega como una tecla y Manna sigue por dónde va.
      const airBefore = JSON.parse(await run(`return JSON.stringify((await (await fetch('/api/state')).json()).projection)`));
      const dcWeb = writeFakeDeckCraftWeb(path.join(tmp, 'data', 'herramientas'));
      await run(`return await ${post('tools.scan')}`);
      await until(`(await (await fetch('/api/state')).json()).tools.list.find(t => t.id === 'deckcraft-web')?.found`, 20);
      await deckMenu(`${ws}.querySelector('.deck[data-id="${converted.id}"]')`, 'Pasar con animaciones');
      check('con DeckCraft web, una presentación se pasa «con animaciones»', await until(`(await (await fetch('/api/state')).json()).slides.decks.find(d => d.id === ${JSON.stringify(converted.id)})?.live`, 10)
        && await run(`return ${ws}.querySelector('.deck[data-id="${converted.id}"] small').textContent.includes('Con animaciones')`));
      await run(`return await ${post('projection.show', { kind: 'slides', data: { id: converted.id }, step: 0 })}`);
      const dcFrame = `[...document.querySelectorAll('.deckcraft-frame')].find((f) => !f.hidden)`;
      const dcSaid = `(${dcFrame}?.contentWindow.__dc || [])`;
      const onAirNumber = `(await (await fetch('/api/state')).json()).projection.item?.number`;
      check('en la pantalla que suena la pasa DeckCraft, con el PowerPoint original y las letras del equipo que usa', await until(`${dcSaid}.some((m) => m.deckcraft === 'open' && m.size > 0 && m.fonts === 3)`, 25), // la de prueba, la de Google Fonts y la subida
        await run(`return JSON.stringify({ frames: document.querySelectorAll('.deckcraft-frame').length, item: (await (await fetch('/api/state')).json()).projection.item?.deckcraft, said: ${dcSaid}.filter((m) => m.deckcraft === 'open') })`));
      const nextSays = `(await (await fetch('/api/state')).json()).projection.next`;
      check('mientras DeckCraft la pasa, «Siguiente» dice que lo decide ella (puede ser una animación)', await until(`${nextSays}?.animation === true`, 15));
      const next = () => run(`return await ${post('projection.step', { delta: 1 })}`);
      await next();
      check('«Siguiente» le llega a DeckCraft, y Manna pone la imagen de la diapositiva en que va', await until(`${onAirNumber} === 2 && ${dcSaid}.some((m) => m.deckcraft === 'key' && m.key === 'ArrowRight')`, 15));
      // Lo que llega al aire tras la tecla (sus mandos, antes que ella) no puede devolver DeckCraft a la anterior: así pasó en
      // Windows el 2026-10-29 con la de verdad, que contesta en milésimas.
      await sleep(1500);
      check('…y no la devuelve a la anterior', await run(`const m = ${dcSaid}; const k = m.findLastIndex((x) => x.deckcraft === 'key'); return k >= 0 && !m.slice(k).some((x) => x.deckcraft === 'goto') && ${onAirNumber} === 2`),
        await run(`return JSON.stringify(${dcSaid}.slice(-4))`));
      await next();
      check('una animación de DeckCraft no cambia de diapositiva', await until(`${dcFrame}?.contentDocument.body.textContent.includes('paso 1')`, 10) && (await run(`return ${onAirNumber}`)) === 2);
      await next();
      check('pasada la última, se ve la imagen de la última', await until(`!${dcFrame}`, 10) && (await run(`return ${onAirNumber}`)) === 2);
      check('y «Siguiente» ya no anuncia una animación: sin DeckCraft, es lo de después (S4-3)', await until(`!${nextSays}?.animation`, 10), await run(`return JSON.stringify(${nextSays})`));
      if (airBefore.item) await run(`return await ${post('projection.show', { kind: airBefore.item.source.kind, data: airBefore.item.source.data, step: airBefore.item.source.step })}`);
      await run(`return await ${post('projection.mode', { mode: airBefore.mode })}`);
      fs.rmSync(dcWeb, { recursive: true, force: true });
      await run(`return await ${post('slides.remove', { id: converted?.id })}`);
      fs.rmSync(dcFile, { force: true });
      await run(`return await ${post('tools.scan')}`);
    }

    // La categoría elegida se recuerda en este dispositivo: al recargar la página sigue elegida.
    await click(catChip('Escuela sabática'));
    await sleep(300);
    await chrome.send('Page.navigate', { url: `${local}/control?r=${Date.now()}#medios` });
    await sleep(2500);
    check('la categoría elegida se recuerda en este dispositivo: al recargar la página sigue elegida', await run(`return document.querySelector('.ws[data-module=medios] .media-cats .chip.on')?.textContent.startsWith('Escuela sabática')`), await run(`return document.querySelector('.ws[data-module=medios] .media-cats .chip.on')?.textContent + ' · guardada: ' + localStorage.getItem('manna.medios.categoria')`));
    await click(catChip('Principal'));
    await sleep(300);

    // En el celular: tocar una presentación la elige; sus diapositivas, solo con «Ver diapositivas», aparte, encima
    // de la lista, y «Presentaciones» vuelve a la lista donde estaba.
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
    await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
    await chrome.send('Page.navigate', { url: `${local}/control?m=${Date.now()}#medios` });
    await sleep(2500);
    // Se ve: tiene caja y no está escondido (debajo de las diapositivas, la lista sigue en su sitio, invisible).
    const shownPane = () => run(`const vis = (e) => Boolean(e) && e.getClientRects().length > 0 && getComputedStyle(e).visibility === 'visible'; return JSON.stringify({ list: vis(${ws}.querySelector('.deck-list')), pages: vis(document.querySelector('.deck-side[aria-label=Diapositivas]')), back: vis(${ws}.querySelector('.deck-side[aria-label=Diapositivas] .deck-back')), groups: [...document.querySelectorAll('.media-body .media-group')].filter(vis).map((g) => g.dataset.group).join(), top: ${ws}.querySelector('.media-body').scrollTop })`).then(JSON.parse);
    let pane = await shownPane();
    check('en el celular se ve el cajón de Medios con todos sus grupos y la lista de presentaciones', pane.list && !pane.pages && !pane.back && pane.groups === 'imagenes,videos,audios,diapositivas', JSON.stringify(pane));
    await run(`${ws}.querySelector('.deck-pick').scrollIntoView({ block: 'center' })`);
    await click(`${ws}.querySelector('.deck-pick')`);
    await sleep(400);
    const chosen = await shownPane();
    check('tocar una la elige sin abrir sus diapositivas', chosen.list && !chosen.pages && chosen.groups === 'imagenes,videos,audios,diapositivas' && await run(`return ${ws}.querySelector('.deck').classList.contains('selected') && ${dbar}.querySelector('.sel-ref').textContent === 'Diapositiva 3 de 4'`), JSON.stringify(chosen));
    await click(`${dbar}.querySelector('.deck-see')`);
    await sleep(400);
    pane = await shownPane();
    check('«Ver diapositivas» las abre aparte, encima de la lista, con el botón para volver', !pane.list && pane.pages && pane.back && pane.groups === '' && await run(`return document.querySelectorAll('.deck-side[aria-label=Diapositivas] .slide-pick').length === 4`), JSON.stringify(pane));
    await click(`${ws}.querySelector('.deck-side[aria-label=Diapositivas] .deck-back')`);
    await sleep(300);
    pane = await shownPane();
    check('«Presentaciones» vuelve a la lista donde estaba, con la presentación aún elegida', pane.list && !pane.pages && pane.groups === 'imagenes,videos,audios,diapositivas' && chosen.top > 0 && pane.top === chosen.top
      && await run(`return ${ws}.querySelector('.deck').classList.contains('selected')`), JSON.stringify({ chosen, pane }));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
    await chrome.send('Page.navigate', { url: `${local}/control?d=${Date.now()}#medios` });
    await sleep(2500);
  }

  console.log('\n1. Interfaz · Presentador');
  {
    const pr = `document.querySelector('.ws[data-module=presentador]')`;
    const snap = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ item: s.projection.item && { kind: s.projection.item.kind, number: s.projection.item.number, orderId: s.projection.item.source?.orderId }, mode: s.projection.mode, pointer: s.pointer, view: s.live.state })`).then(JSON.parse);
    const num = async () => (await snap()).item?.number;
    // Un dedo (pointerId) sobre el monitor grande, en fracciones de su ancho y su alto.
    const finger = (kind, id, fx, fy) => run(`const m = ${pr}.querySelector('.pr-live'); const r = m.getBoundingClientRect(); m.dispatchEvent(new PointerEvent(${JSON.stringify(kind)}, { pointerId: ${id}, bubbles: true, clientX: r.left + r.width * ${fx}, clientY: r.top + r.height * ${fy} }))`);
    const button = (label) => `[...${pr}.querySelectorAll('button')].find(b => b.textContent.trim() === ${JSON.stringify(label)})`;
    const sees = (js) => run(`const e = ${js}; return Boolean(e) && !e.hidden && e.getClientRects().length > 0`);
    // Con otra cosa al aire (un versículo del orden), la pantalla dice que no es de la presentación.
    const orderId = (kind) => run(`return (await (await fetch('/api/state')).json()).order.items.find(i => i.kind === ${JSON.stringify(kind)}).id`);
    const verse = await orderId('verses');
    await run(`await ${post('order.show', { id: 'ID' })}`.replace('"ID"', JSON.stringify(verse)));
    await run(`return await ${post('texts.save', { text: 'Texto para el orador', style: 'normal' })}`);
    await chrome.send('Page.navigate', { url: `${local}/orador` });
    await sleep(2500);
    check('/orador trae solo su módulo, titulado «Orador», y no muestra el escenario', await run(`return document.title === 'Manna · Orador' && document.body.classList.contains('full') && [...document.querySelectorAll('.ws')].map(e => e.dataset.module).join() === 'presentador' && document.querySelectorAll('.dockbar, .scene-bg, .scene-status, .queue, .transport-bar, .prep').length === 0`),
      await run(`return document.title + ' · ' + [...document.querySelectorAll('.ws')].map(e => e.dataset.module).join()`));
    check('con la presentación en el orden del culto, se abre en «Del orden» y la ofrece', await run(`return ${pr}.dataset.view === 'choose' && ${pr}.querySelector('.pr-tabs .chip.on').textContent === 'Del orden' && ${pr}.querySelectorAll('.pr-list .deck').length === 1 && ${pr}.querySelector('.pr-list .deck strong').textContent.includes('Informe')`));
    await click(`${pr}.querySelector('.pr-list .deck-pick')`);
    await sleep(500);
    check('al tocarla se abre la vista de presentar, con su grande, su siguiente y la rejilla', await run(`return ${pr}.dataset.view === 'present' && ${pr}.querySelectorAll('.slide-pick').length === 4 && ${pr}.querySelector('.pr-title').textContent.includes('Informe')`));
    check('con otra cosa al aire lo dice, y el botón propone empezar', await run(`const o = ${pr}.querySelector('.pr-onair'); return !o.hidden && o.textContent.startsWith('En pantalla:') && ${pr}.querySelector('.btn.primary.grow').textContent === 'Empezar' && ${pr}.querySelector('.btn[aria-label=Anterior]').disabled`));
    await click(`${pr}.querySelector('.btn.primary.grow')`);
    await sleep(600);
    let now = await snap();
    check('«Empezar» proyecta la primera, desde el orden del culto, y la rejilla la marca', now.item?.kind === 'slides' && now.item.number === 1 && now.item.orderId === await orderId('slides')
      && await run(`return ${pr}.querySelector('.slide-pick[data-n="1"]').classList.contains('live') && ${pr}.querySelector('.pr-onair').hidden && ${pr}.querySelector('.btn.primary.grow').textContent === 'Siguiente'`), JSON.stringify(now.item));
    await click(`${pr}.querySelector('.btn.primary.grow')`);
    await sleep(500);
    check('«Siguiente» pasa a la 2, se ve en la grande y el recuadro «Siguiente» muestra la 3', (await num()) === 2 && await until(`${pr}.querySelector('.pr-live .img-view img')?.getAttribute('src')?.endsWith('/2.jpg')`, 10)
      && await run(`return ${pr}.querySelector('.slide-pick[data-n="2"]').classList.contains('live') && !${pr}.querySelector('.slide-pick[data-n="1"]').classList.contains('live') && /3 de 4/.test(${pr}.querySelector('.pr-around > div:last-child .dock-label').textContent)`));
    check('«Siguiente» es el de todos: no le ofrece «Volver» a quien lleva Control total (S4-1)', await run(`return !(await (await fetch('/api/state')).json()).projection.back`));
    check('a la izquierda de la siguiente, del mismo tamaño, se ve la anterior (la 1)', await run(`const prev = ${pr}.querySelector('.pr-prev'); const next = ${pr}.querySelector('.pr-next'); const a = prev.getBoundingClientRect(); const b = next.getBoundingClientRect(); return /1 de 4/.test(${pr}.querySelector('.pr-around > div:first-child .dock-label').textContent) && !prev.disabled && /m?1\\.(jpg|png)$/.test(prev.querySelector('img').getAttribute('src')) && a.right <= b.left && Math.abs(a.width - b.width) < 2 && Math.abs(a.height - b.height) < 2`));
    await click(`${pr}.querySelector('.slide-pick[data-n="4"]')`);
    await sleep(500);
    check('tocar una miniatura la proyecta; en la última no hay más: «Siguiente» queda desactivado y se ve el fin', (await num()) === 4 && await run(`const e = ${pr}.querySelector('.pr-end'); return ${pr}.querySelector('.btn.primary.grow').disabled && !e.hidden && e.textContent === 'Fin de la presentación' && ${pr}.querySelector('.pr-next').disabled`));
    await click(`${pr}.querySelector('.slide-pick[data-n="2"]')`);
    await sleep(500);

    // El dedo señala: cada toque pone el punto rojo en la proyección, y al soltar se quita.
    await finger('pointerdown', 1, 0.8, 0.2);
    await sleep(500);
    now = await snap();
    check('un dedo sobre la grande señala en la proyección, en las mismas fracciones', now.pointer.x != null && Math.abs(now.pointer.x - 0.8) < 0.03 && Math.abs(now.pointer.y - 0.2) < 0.03, JSON.stringify(now.pointer));
    check('y el punto rojo se ve en la propia grande', await sees(`${pr}.querySelector('.pr-live .stage-pointer')`));
    await finger('pointerup', 1, 0.8, 0.2);
    await sleep(500);
    check('al soltar, el punto se quita', (await snap()).pointer.x === null && !await sees(`${pr}.querySelector('.pr-live .stage-pointer')`));

    // Mover: dos dedos que se separan acercan; uno que arrastra desplaza el encuadre.
    await click(`${pr}.querySelector('[data-tool=move]')`);
    await finger('pointerdown', 1, 0.4, 0.5);
    await finger('pointerdown', 2, 0.6, 0.5);
    await finger('pointermove', 2, 0.8, 0.5);
    await sleep(600);
    await finger('pointerup', 1, 0.4, 0.5);
    await finger('pointerup', 2, 0.8, 0.5);
    now = await snap();
    check('dos dedos que se separan al doble dejan el zoom en 2', now.view.zoom === 2, JSON.stringify(now.view));
    await finger('pointerdown', 3, 0.5, 0.5);
    await finger('pointermove', 3, 0.3, 0.5);
    await sleep(600);
    await finger('pointerup', 3, 0.3, 0.5);
    now = await snap();
    check('un dedo que se desplaza a la izquierda un 20 % del monitor deja el encuadre en x 0,6', Math.abs(now.view.x - 0.6) < 0.03 && Math.abs(now.view.y - 0.5) < 0.03, JSON.stringify(now.view));
    const resetBtn = `${pr}.querySelector('.pr-tools [aria-label="Restablecer el zoom"]')`;
    await click(resetBtn);
    await sleep(500);
    check('«Restablecer» (junto a «Mover») devuelve el zoom a 1 y se apaga', (await snap()).view.zoom === 1 && await run(`return ${resetBtn}.disabled`));
    check('y ya no está el recuadro de zoom de los mandos: se acerca y se mueve sobre la diapositiva', await run(`const f = ${pr}.querySelector('.slide-framing'); return !f || f.getClientRects().length === 0`));
    // Con el ratón, arrastrar sobre la diapositiva no la arrastra como una imagen (pasaba en la 1.14).
    await run(`window.__drags = 0; document.addEventListener('dragstart', () => { window.__drags += 1; }, true);`);
    const big = JSON.parse(await run(`const r = ${pr}.querySelector('.pr-live').getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2 })`));
    await dragMouse(big.x, big.y, big.x + 80, big.y + 40);
    check('con el ratón, arrastrar sobre la diapositiva no la arrastra como una imagen', await run(`return window.__drags === 0`));
    await run(`return await ${post('projection.control', { zoom: 2, x: 0.6, y: 0.5 })}`);
    await sleep(500);
    check('con la imagen acercada, «Restablecer» se puede pulsar', await run(`return !${resetBtn}.disabled`));
    await click(resetBtn);
    await sleep(500);
    const whole = (await snap()).view;
    check('«Restablecer» deja la imagen entera y se apaga', whole.zoom === 1 && Math.abs(whole.x - 0.5) < 0.001 && await run(`return ${resetBtn}.disabled`), JSON.stringify(whole));

    // En el computador, su columna de Biblia (fase 48): la misma lista que su pestaña en un móvil.
    check('a la derecha, los versículos del mensaje con su «Encima»', await until(`document.querySelector('.pr-bible .ev-vrow .ev-vmain small')?.textContent.length > 0`, 12));
    await click(`document.querySelector('.pr-bible .ev-vhead .ev-btn')`);
    await sleep(500);
    check('«Encima» lo pone sobre la diapositiva, sin cambiarla, y se ve en la grande', Boolean((await run(`return (await (await fetch('/api/state')).json()).projection.over?.title ?? ''`))) && await run(`return document.querySelectorAll('.pr-live .stage-layers > *').length > 0`) && await sees(`document.querySelector('.pr-bible .ev-back')`));
    await click(`document.querySelector('.pr-bible .ev-back')`);
    await sleep(400);
    check('y su botón lo quita', !await sees(`document.querySelector('.pr-bible .ev-back')`));
    // Con un versículo «Encima», «Siguiente» pasa el versículo (aquí uno solo: lo quita) y no cambia la diapositiva (S4-1).
    const slideBefore = await num();
    await run(`return await ${post('projection.over', { data: { versionId: VERSION, ref: { book: 43, chapter: 3, verseStart: 19, verseEnd: 19 } } })}`);
    const overHere = await until(`(await import('/core/api.js')).state.projection?.over`, 10); // lo tiene ya la página del Orador
    await click(`${pr}.querySelector('.btn.primary.grow')`);
    check('con un versículo «Encima», «Siguiente» lo pasa sin cambiar la diapositiva', overHere && await until(`!(await (await fetch('/api/state')).json()).projection.over`, 10) && (await num()) === slideBefore, `diapositiva ${await num()} (antes ${slideBefore})`);
    await click(`document.querySelector('.pr-bible .ev-cite')`);
    await sleep(300);
    await click(`document.querySelector('.modal .ev-sheet-book')`);
    for (const key of ['3', ':', '1']) await run(`document.dispatchEvent(new KeyboardEvent('keydown', { key: ${JSON.stringify(key)}, bubbles: true }))`);
    check('«Otra cita» abre la hoja en una ventana, y se escribe con el teclado', await until(`!document.querySelector('.modal .ev-sheet-put').disabled`, 12) && (await run(`return document.querySelector('.modal .ev-sheet-typed').textContent`)).endsWith('3:1'));
    await click(`document.querySelector('.modal .icon-btn')`);
    // En el celular, «En vivo» del Orador completo (fase 46): sus pestañas y la hoja «Versículo».
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
    await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
    await chrome.send('Page.navigate', { url: `${local}/orador?m=${Date.now()}` });
    await sleep(2500);
    const q = (selector) => `document.querySelector(${JSON.stringify(selector)})`;
    const shown = (selector) => sees(q(selector));
    const say = (selector) => run(`return ${q(selector)}?.textContent ?? ''`);
    const overNow = async () => run(`return (await (await fetch('/api/state')).json()).projection.over?.title ?? null`);
    const tab = async (id) => { await tapEl(q(`.ev-seg-btn[data-tab=${id}]`)); await sleep(200); };
    check('en el celular, /orador es «En vivo» con su dock: En vivo, Biblia, Medios y Textos', await run(`return ${q('.ev')}?.dataset.variant === 'orador' && !${pr} && [...document.querySelectorAll('.dock-item')].map((b) => b.getAttribute('aria-label')).join() === 'En vivo,Biblia,Medios,Textos' && document.documentElement.scrollWidth <= innerWidth`));
    await tab('diapositivas');
    check('la pestaña Diapositivas las enseña todas, y dice cuál sale y cuál sigue', await run(`return document.querySelectorAll('.ev-thumb').length === 4 && ${q('.ev-thumb.on small')}.textContent.endsWith('al aire')`) && (await say('.ev-title')).startsWith(`${await num()} de 4 · `) && await shown('.ev-pane-tools'));
    await tapEl(q('.ev-thumb[data-k="2"]'));
    await sleep(500);
    check('tocar una la pone al aire', (await num()) === 3);
    check('Siguiente dice cuál pondrá', (await say('.ev-next small')) === 'Diapositiva 4');
    await tapEl(q('.ev-next'));
    await sleep(500);
    check('Siguiente pasa', (await num()) === 4);
    await tapEl(q('.ev-prev'));
    await sleep(500);
    check('y Anterior vuelve', (await num()) === 3);
    await tapEl(q('.ev-tabs [data-tool=point]'));
    check('«Señalar» enciende el dedo sobre la vista', await run(`return ${q('.ev-vista')}.dataset.tool === 'point'`));
    await tapEl(q('.ev-tabs [data-tool=point]'));
    await tab('versiculos');
    check('la pestaña Versículos trae los del orden, cada uno con su «Encima»', await until(`document.querySelector('.ev-vrow .ev-vmain small')?.textContent.length > 0`, 12) && await run(`return document.querySelector('.ev-vhead .ev-btn').textContent === 'Encima'`));
    await tapEl(q('.ev-vmain'));
    await sleep(200);
    check('al tocar uno se ve su texto entero y «Proyectar»', await shown('.ev-vfull') && (await say('.ev-vput')).startsWith('Proyectar'));
    await tapEl(q('.ev-vmain'));
    await tapEl(q('.ev-vhead .ev-btn'));
    await sleep(500);
    check('«Encima» lo pone sin cambiar lo que está al aire, y la barra lo dice', Boolean(await overNow()) && (await num()) === 3 && (await say('.ev-title')).startsWith('Encima · '));
    check('«Volver a la diapositiva» está en su sitio', (await say('.ev-back span')) === 'Volver a la diapositiva 3' && await shown('.ev-back'));
    await tapEl(q('.ev-back'));
    await sleep(500);
    check('y lo quita; lo leído queda plegado', (await overNow()) === null && await shown('.ev-read') && !(await say('.ev-back span')).includes('diapositiva 3 ') );
    await tapEl(q('.ev-cite'));
    await sleep(300);
    check('«Otra cita» abre la hoja: sin la lista ni la franja, y con la vista', await shown('.ev-sheet') && !await shown('.ev-orador') && !await shown('.ev-next') && await shown('.ev-screen') && await run(`return ${q('.ev-key')}.disabled`));
    await tapEl(q('.ev-sheet-book'));
    for (const key of ['3', ':', '1']) await tapEl(`[...document.querySelectorAll('.ev-key')].find((k) => k.textContent === ${JSON.stringify(key)})`);
    check('con el libro y la cita, enseña el versículo y «Poner» se enciende', await until(`!document.querySelector('.ev-sheet-put').disabled`, 12) && (await say('.ev-sheet-text small')).startsWith('3:1'));
    await tapEl(q('.ev-sheet-close'));
    await sleep(200);
    await tapEl(q('.ev-cite'));
    await sleep(200);
    check('la × no pierde lo escrito', (await say('.ev-sheet-typed')).endsWith('3:1'));
    await tapEl(q('.ev-sheet-put'));
    await sleep(500);
    check('«Poner» lo pone encima y la hoja se cierra', Boolean(await overNow()) && !await shown('.ev-sheet'));
    await run(`return await ${post('projection.overClear')}`);
    await sleep(300);
    await tab('textos');
    const textRow = `[...document.querySelectorAll('.ev-pane[data-pane=textos] .ev-row')].find((r) => r.textContent.includes('Texto para el orador'))`;
    check('la pestaña Textos trae los que hay, sin ▶ hasta marcarlo', await until(textRow, 12) && !await sees(`${textRow}.querySelector('.ev-play')`));
    await tapEl(`${textRow}.querySelector('.ev-row-main')`);
    await sleep(200);
    await tapEl(`${textRow}.querySelector('.ev-play')`);
    await sleep(500);
    check('un toque lo marca y su ▶ lo pone al aire', (await snap()).item?.kind === 'text');
    await tapEl(q('.ev-back'));
    await sleep(600);
    check('«Volver» regresa a la diapositiva', (await num()) === 3);

    // Orador sencillo (fase 47): su control de bolsillo.
    await chrome.send('Page.navigate', { url: `${local}/orador-sencillo?m=${Date.now()}` });
    await sleep(2500);
    check('/orador-sencillo es su control de bolsillo: por cuál va, y Siguiente y Anterior enormes', await run(`return ${q('.ev')}?.dataset.variant === 'sencillo' && ${q('.ev-next')}.getBoundingClientRect().height > 100 && ${q('.ev-prev')}.getBoundingClientRect().height > 100 && document.documentElement.scrollWidth <= innerWidth`) && (await say('.ev-onums')) === '3 de 4' && (await say('.ev-ofollows small')) === 'Sigue la 4');
    // Un nombre largo de lo que sigue se salía del botón y tapaba «Anterior»: su toque avanzaba (auditoría integral, E5-01).
    check('un nombre largo en Siguiente se corta dentro del botón: el toque en «Anterior» llega a «Anterior»', await run(`const n = ${q('.ev-next')}, two = n.querySelector('.ev-two'), s = two.querySelector('small') || two.lastElementChild, was = s.textContent;
      s.textContent = 'Vuelve con 9 · Anuncios de la semana y calendario de actividades de octubre';
      const a = n.getBoundingClientRect(), b = two.getBoundingClientRect(), p = ${q('.ev-prev')}.getBoundingClientRect(), t = s.getBoundingClientRect();
      const hit = document.elementFromPoint(p.left + p.width / 2, t.top + t.height / 2); s.textContent = was;
      return b.left >= a.left - 1 && b.right <= a.right + 1 && Boolean(hit?.closest('.ev-prev'))`));
    await tapEl(q('.ev-next'));
    await sleep(500);
    check('en la última, «Fin»: Siguiente se apaga y no se sale de la presentación', (await num()) === 4 && (await say('.ev-next .ev-two')).startsWith('Fin') && await run(`return ${q('.ev-next')}.disabled`) && (await say('.ev-ofollows small')) === 'Sigue el orden');
    await tapEl(q('.ev-prev'));
    await sleep(500);
    check('y Anterior sigue vivo', (await num()) === 3 && await run(`return !${q('.ev-next')}.disabled`));
    await tapEl(`[...document.querySelectorAll('.ev-tool')].find((b) => b.textContent.includes('Todas'))`);
    await sleep(300);
    check('«Todas» abre la rejilla', await run(`return document.querySelectorAll('.ev-pages .ev-page').length === 4`));
    await tapEl(`[...document.querySelectorAll('.ev-pages .ev-page')][2]`);
    await sleep(400);
    await tapEl(`[...document.querySelectorAll('.ev-tool')].find((b) => b.textContent.includes('Versículo'))`);
    await sleep(300);
    check('«Versículo» abre la misma hoja', await shown('.ev-sheet') && !await shown('.ev-next'));
    await tapEl(q('.ev-sheet-close'));
    await sleep(200);
    await tapEl(q('.ev-lock'));
    await sleep(200);
    check('«Bloquear» deja solo la vista: nada se pasa por accidente', await run(`return ${q('.ev')}.dataset.locked === 'true'`) && await shown('.ev-locked') && !await shown('.ev-next') && await shown('.ev-screen'));
    await run(`${q('.ev-unlock')}.click()`);
    await sleep(200);
    check('y se desbloquea', await shown('.ev-next') && !await shown('.ev-locked'));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
    await chrome.send('Page.navigate', { url: `${local}/control?p=${Date.now()}#medios` });
    await sleep(2500);
    // Lo que señala el Presentador también se ve en el fondo del control.
    await run(`return await ${post('projection.pointer', { x: 0.4, y: 0.4 })}`);
    await sleep(500);
    check('el punto rojo del Presentador se ve en la proyección de fondo del control', await run(`const p = document.querySelector('.scene-bg .stage-pointer'); return Boolean(p) && !p.hidden && p.getClientRects().length > 0`));
    await run(`return await ${post('projection.pointer', { x: null, y: null })}`);
  }

  console.log('\n1. Interfaz · Páginas web');
  {
    // Un sitio de mentira en este equipo, con una página que se deja mostrar dentro de otra y otra que no
    // (X-Frame-Options): nada sale a internet.
    const site = http.createServer((req, res) => {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', ...(req.url.startsWith('/no-se-deja') && { 'X-Frame-Options': 'DENY' }) });
      res.end(req.url.startsWith('/capa') ? LAYER_PAGE : req.url.startsWith('/pizarra') ? `<!doctype html><title>${SHARED_TAB}</title><body style="margin:0;background:rgb(200,30,40)">`
        : '<!doctype html><title>Sitio de prueba</title><body>Sitio de prueba</body>');
    });
    await new Promise((resolve) => site.listen(0, '127.0.0.1', resolve));
    const open = `http://127.0.0.1:${site.address().port}/se-deja`;
    const closed = `http://127.0.0.1:${site.address().port}/no-se-deja`;
    try {
      const ws = `document.querySelector('.ws[data-module=paginas]')`;
      const entry = (name) => `[...${ws}.querySelectorAll('.web-item')].find(i => i.querySelector('strong').textContent === ${JSON.stringify(name)})`;
      const pagesNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).web.pages)`).then(JSON.parse);
      const pickPage = async (name) => { await click(`${entry(name)}.querySelector('.web-pick')`); await sleep(300); };
      const projectPage = async (name) => { await pickPage(name); await click(`${ws}.querySelector('.abar .btn.primary')`); await sleep(600); };
      const pageMenu = async (name, label) => { await click(`${entry(name)}.querySelector('.web-more')`); await sleep(300); await menuItem(label); await sleep(400); };
      // La otra pantalla de proyección, dentro de la prueba; recoge lo que le dice el marco de la página.
      const far = `document.querySelector('#pantalla').contentDocument`;
      const heard = () => run(`return JSON.stringify(document.querySelector('#pantalla').contentWindow.__msgs)`).then(JSON.parse);
      const echoes = async (n) => { await until(`document.querySelector('#pantalla').contentWindow.__msgs.filter(m => m.eco).length >= ${n}`, 15); return (await heard()).filter((m) => m.eco).map((m) => `${m.eco}${m.key === 'ArrowRight' ? '→' : '←'}`).join(' '); };
      const dockKey = (label) => click(`[...${LIVE}.querySelectorAll('.web-keys .btn')].find(b => b.textContent.trim() === ${JSON.stringify(label)})`);

      await goTo('paginas');
      await sleep(500);
      check('Páginas web, sin páginas, invita a agregar una y no muestra la barra', await run(`return document.title === 'Manna · Páginas web' && ${ws}.querySelector('.empty').textContent.includes('Aún no hay páginas') && ${ws}.querySelector('.abar').hidden`));

      // Una dirección mal escrita: el error se dice y la ventana sigue abierta para corregirla.
      await click(`${ws}.querySelector('.ws-head .btn')`);
      await sleep(300);
      const fill = (address, name = '') => run(`const m = ${modal}; m.querySelector('input[type=url]').value = ${JSON.stringify(address)}; m.querySelector('input:not([type=url])').value = ${JSON.stringify(name)};`);
      expectError('Escribe la dirección de la página');
      await fill('esto no es una dirección');
      await modalButton('Agregar');
      await sleep(600);
      check('una dirección mal escrita muestra el error y deja la ventana abierta', (await text('#toast')).includes('Escribe la dirección de la página') && await run(`return Boolean(${modal}) && !${ws}.querySelector('.web-item')`));

      // Una que se deja mostrar: se verá en todas las pantallas.
      await fill(open, 'Presentación del culto');
      await modalButton('Agregar');
      check('una dirección que se deja mostrar se agrega y dice que se verá en todas las pantallas', await until(`${entry('Presentación del culto')}`, 15) && (await text('#toast')).includes('se verá en todas las pantallas') && await run(`return !${modal}`)
        && await run(`return ${entry('Presentación del culto')}.querySelector('small').textContent.trim() === '127.0.0.1' && ${ws}.querySelector('.abar').hidden === false`), await text('#toast'));
      check('el servidor la guardó como mostrable', (await pagesNow()).some((p) => p.name === 'Presentación del culto' && p.source === 'url' && p.framable === true && p.url === open));

      // Una que no: el proyector la abre en su propia ventana, y la lista lo dice.
      await click(`${ws}.querySelector('.ws-head .btn')`);
      await sleep(300);
      await fill(closed, 'Concurso bíblico');
      await modalButton('Agregar');
      check('una dirección que no se deja mostrar avisa de que irá en su propia ventana, y su subtítulo también', await until(`${entry('Concurso bíblico')}`, 15) && (await text('#toast')).includes('su propia ventana')
        && await run(`return ${entry('Concurso bíblico')}.querySelector('small').textContent.includes('en su propia ventana')`), await text('#toast'));
      check('el servidor la guardó como no mostrable', (await pagesNow()).some((p) => p.name === 'Concurso bíblico' && p.framable === false));

      // Un archivo HTML inventado: cuenta las teclas que recibe y, además, intenta dar una orden a Manna
      // desde dentro del marco (una orden de verdad, para que la comprobación no pase en vacío).
      const game = path.join(tmp, 'eco_de-teclas.html');
      fs.writeFileSync(game, `<!doctype html><title>Eco</title><body>Eco<script>
let n = 0;
addEventListener('keydown', (e) => { n += 1; parent.postMessage({ eco: n, key: e.key }, '*'); });
fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'text/plain' }, body: JSON.stringify({ type: 'order.addSection', payload: { title: 'Intruso' } }) })
  .then((r) => parent.postMessage({ orden: r.status }, '*'), () => parent.postMessage({ orden: 'error' }, '*'));
</script></body>`);
      await chooseFiles('.ws[data-module=paginas] input[type=file]', [game]);
      check('«Subir un archivo HTML» lo agrega, con el nombre del archivo, y queda elegido', await until(`${entry('eco de teclas')}`, 15) && (await text('#toast')).includes('«eco de teclas» agregada') && await run(`return ${entry('eco de teclas')}.classList.contains('selected') && ${entry('eco de teclas')}.querySelector('small').textContent.trim() === 'Archivo HTML'`));
      const fileId = (await pagesNow()).find((p) => p.name === 'eco de teclas')?.id;
      check('se sirve encerrado (sandbox) y con el puente de las flechas', await run(`const r = await fetch('/paginas/${fileId}'); const t = await r.text(); return r.headers.get('content-security-policy') === 'sandbox allow-scripts' && t.includes("d.manna!=='tecla'")`));

      // La otra pantalla de proyección escucha lo que diga el marco.
      await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:640px;height:360px;z-index:99;border:0'; document.body.append(f);`);
      await until(`${far}?.readyState === 'complete'`, 20);
      await run(`const w = document.querySelector('#pantalla').contentWindow; w.__msgs = []; w.addEventListener('message', (e) => w.__msgs.push(e.data));`);
      await projectPage('eco de teclas');
      check('proyectarlo pone en la otra pantalla un marco encerrado: solo con scripts, sin origen propio', await until(`${far}.querySelector('iframe.web-frame')`, 20)
        && await run(`const f = ${far}.querySelector('iframe.web-frame'); return f.getAttribute('sandbox') === 'allow-scripts' && f.getAttribute('src') === '/paginas/${fileId}' && ${far}.querySelector('.web-card').hidden`));
      check('«Anterior» y «Siguiente» aparecen en los mandos al aire', await until(`${LIVE}.querySelector('.web-keys') && !${LIVE}.querySelector('.web-keys').hidden`, 15));
      await until(`document.querySelector('#pantalla').contentWindow.__msgs.some(m => 'orden' in m)`, 15);
      const order = (await heard()).find((m) => 'orden' in m)?.orden;
      check('la orden enviada desde dentro del marco no se cumple (sin permiso o sin respuesta) y no cambia nada', (order === 'error' || order === 401 || order === 403) && !(await live()).order.includes('Intruso'), String(order));
      await dockKey('Siguiente');
      await sleep(400);
      await dockKey('Siguiente');
      await sleep(400);
      await dockKey('Anterior');
      await sleep(400);
      const keys = await echoes(3);
      check('«Siguiente» dos veces y «Anterior» una: el marco recibe las tres teclas, en orden', keys === '1→ 2→ 3←' && await run(`return (await (await fetch('/api/state')).json()).live.state.count === 3`), keys);
      await run(`const w = document.querySelector('#pantalla').contentWindow; w.__msgs = []; const f = w.document.querySelector('.web-frame'); f.src = f.src;`);
      const again = await echoes(3);
      check('si el marco se recarga, vuelve a recibir todas las teclas desde el principio', again === '1→ 2→ 3←', again);

      // Una dirección que se deja mostrar: un marco con esa dirección y sin flechas.
      await projectPage('Presentación del culto');
      check('una dirección que se deja mostrar se ve en un marco de la otra pantalla, sin tarjeta y sin flechas', await until(`${far}.querySelector('iframe.web-frame')?.getAttribute('src') === ${JSON.stringify(open)}`, 15)
        && await run(`return ${far}.querySelector('.web-card').hidden && ${LIVE}.querySelector('.web-keys').hidden`));

      // La que no se deja: tarjeta, sin marco.
      await projectPage('Concurso bíblico');
      check('la que no se deja mostrar se ve como una tarjeta que dice que va en su propia ventana, sin marco', await until(`${far}.querySelector('.web-card') && !${far}.querySelector('.web-card').hidden`, 15)
        && await run(`const c = ${far}.querySelector('.web-card'); return c.getClientRects().length > 0 && c.textContent.includes('Se ve en su propia ventana en el proyector') && c.textContent.includes('Concurso bíblico') && !${far}.querySelector('iframe')`), await run(`return ${far}.querySelector('.web-card')?.textContent`));
      // S48: con algo encima de la proyección (aquí, un versículo), sus mandos avisan de que esa ventana lo tapa,
      // por su nombre y sin hablar de «capas», y lo ocultan.
      await run(`return await ${post('layers.set', { n: 1, kind: 'verses', data: { versionId: VERSION, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } } })}`);
      const covers = `${LIVE}.querySelector('.web-covers')`;
      check('una página en su propia ventana avisa de que tapa lo que está encima de la proyección, por su nombre', await until(`${covers} && !${covers}.hidden && ${covers}.textContent.includes('Juan 3:16') && !${covers}.textContent.toLowerCase().includes('capa')`, 15),
        await run(`return ${covers}?.textContent || 'sin aviso'`));
      await click(`${covers}.querySelector('.btn')`);
      check('«Ocultarlos» lo oculta, y el aviso se va', await until(`(await (await fetch('/api/state')).json()).layers.slots[0].visible === false && ${covers}.hidden`, 15));
      await run(`return await ${post('layers.clear', { n: 1 })}`);

      // S35: compartir una pestaña. Chrome la elige sola (SHARED_TAB, roja); la otra pantalla de proyección (#pantalla) la
      // recibe por WebRTC, y el fondo del control, que no es una pantalla de proyección, ve la tarjeta.
      const shareBtn = `[...${ws}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes('Compartir una pestaña'))`;
      check('en el equipo principal, Páginas web ofrece «Compartir una pestaña»', await run(`return Boolean(${shareBtn}) && !${shareBtn}.hidden`));
      const board = (await chrome.send('Target.createTarget', { url: `http://127.0.0.1:${site.address().port}/pizarra` })).result?.targetId;
      await sleep(800);
      await chrome.send('Page.bringToFront');
      await sleep(300);
      const at = await centerOf(shareBtn);
      await clickAt(at.x, at.y);
      const red = `(() => { const v = ${far}.querySelector('video.share-video'); if (!v?.videoWidth) return false; const c = document.createElement('canvas'); c.width = v.videoWidth; c.height = v.videoHeight; const g = c.getContext('2d'); g.drawImage(v, 0, 0); const [r, gr, b] = g.getImageData(c.width >> 1, c.height >> 1, 1, 1).data; return r > 150 && gr < 80 && b < 80; })()`;
      check('la pestaña compartida se pone al aire y la otra pantalla de proyección la ve en vivo', await until(red, 30),
        await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ item: s.projection.item?.kind, share: s.web.share, clic: document.elementFromPoint(${at.x}, ${at.y})?.textContent?.slice(0, 40) })`));
      check('en el fondo del control (no es una pantalla de proyección) se ve su tarjeta', await until(`document.querySelector('.scene-bg .web-card')?.textContent.includes('Se ve en el proyector')`, 15));
      const shareRow = `${ws}.querySelector('.web-share')`;
      check('su ficha va primero en Páginas web, al aire y con «Dejar de compartir»', await until(`${shareRow}?.classList.contains('live') && ${shareRow}.textContent.includes('Dejar de compartir') && ${ws}.querySelector('.web-list').firstElementChild === ${shareRow}`, 15));
      await projectPage('Presentación del culto');
      await click(`[...${shareRow}.querySelectorAll('.btn')].find(b => b.textContent.includes('Proyectar'))`);
      check('se puede volver a proyectar después de otra cosa, y sigue llegando', await until(`(await (await fetch('/api/state')).json()).projection.item?.kind === 'share'`, 15) && await until(red, 30));
      await click(`[...${shareRow}.querySelectorAll('.btn')].find(b => b.textContent.includes('Dejar de compartir'))`);
      check('«Dejar de compartir» la quita del aire y de la lista', await until(`((s) => !s.web.share && !s.projection.item)(await (await fetch('/api/state')).json())`, 15) && await until(`!${shareRow}`, 15));
      if (board) await chrome.send('Target.closeTarget', { targetId: board });
      // Lo que sigue (el Presentador) espera al aire la página que va en su propia ventana, como quedó antes de compartir.
      await projectPage('Concurso bíblico');
      await run(`document.querySelector('#pantalla').remove()`);

      // Al orden del culto: en la miniatura, siempre una tarjeta.
      await pickPage('Presentación del culto');
      await click(`[...${ws}.querySelectorAll('.abar .btn')].find(b => b.textContent.includes('Añadir'))`);
      await sleep(600);
      check('«Añadir al orden» la pone en el orden del culto', (await text('#toast')).includes('añadida al orden del culto') && (await live()).order.includes('Presentación del culto'));
      await goTo('orden');
      await sleep(500);
      await click(`[...document.querySelectorAll('.ws[data-module=orden] .orow')].find(r => r.textContent.includes('Presentación del culto'))`);
      const detail = `document.querySelector('.ws[data-module=orden] .odetail')`;
      check('en el orden, su miniatura es la tarjeta y no carga ningún marco, aunque la página se deje mostrar', await until(`${detail}.querySelector('.slide .web-card')`, 15)
        && await run(`const c = ${detail}.querySelector('.slide .web-card'); return !c.hidden && c.textContent.includes('Presentación del culto') && !${detail}.querySelector('iframe')`));

      // ---- El Presentador con páginas web ----
      // Ya hay tres: el archivo «eco de teclas», «Presentación del culto» (se deja mostrar, y está en el orden del culto) y
      // «Concurso bíblico» (en su propia ventana, al aire ahora).
      console.log('\n1. Interfaz · Presentador · páginas web');
      {
        const pr = `document.querySelector('.ws[data-module=presentador]')`;
        const ids = Object.fromEntries((await pagesNow()).map((p) => [p.name, p.id]));
        const snap = () => run(`const s = await (await fetch('/api/state')).json(); const i = s.projection.item; return JSON.stringify({ item: i && { kind: i.kind, id: i.id, orderId: i.source?.orderId }, pointer: s.pointer, count: s.live.state?.count || 0, orderWeb: s.order.items.filter((o) => o.kind === 'web').map((o) => o.id) })`).then(JSON.parse);
        const rows = () => run(`return JSON.stringify([...${pr}.querySelectorAll('.pr-list .deck')].map((d) => ({ name: d.querySelector('strong').textContent, small: d.querySelector('small').textContent, globe: Boolean(d.querySelector('.deck-cover use[href$="#globe"]')) })))`).then(JSON.parse);
        const seen = (selector) => run(`const e = ${pr}.querySelector(${JSON.stringify(selector)}); return Boolean(e) && e.getClientRects().length > 0`);
        const label = (text) => `[...${pr}.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`;
        const big = `${pr}.querySelector('.btn.primary.grow')`;
        const prev = `${pr}.querySelector('.btn[aria-label=Anterior]')`;
        const pick = (name) => click(`[...${pr}.querySelectorAll('.pr-list .deck')].find((d) => d.querySelector('strong').textContent === ${JSON.stringify(name)}).querySelector('.deck-pick')`);
        // Un dedo sobre la grande, en fracciones del marco de la página (no del monitor).
        const onFrame = (kind, fx, fy) => run(`const m = ${pr}.querySelector('.pr-live'); const r = m.querySelector('iframe.web-frame').getBoundingClientRect(); m.dispatchEvent(new PointerEvent(${JSON.stringify(kind)}, { pointerId: 1, bubbles: true, clientX: r.left + r.width * ${fx}, clientY: r.top + r.height * ${fy} }))`);
        // Dónde dibuja el punto rojo la pantalla de proyección, en fracciones de su marco; null si no se ve.
        const farDot = () => run(`const d = ${far}; const p = d.querySelector('.stage-pointer'); const f = d.querySelector('iframe.web-frame'); if (!p || p.hidden || !f) return 'null'; const a = p.getBoundingClientRect(); const r = f.getBoundingClientRect(); return JSON.stringify({ x: (a.left + a.width / 2 - r.left) / r.width, y: (a.top + a.height / 2 - r.top) / r.height })`).then(JSON.parse);
        const near = (got, x, y) => Boolean(got) && Math.abs(got.x - x) <= 0.02 && Math.abs(got.y - y) <= 0.02;

        // Con una página al aire al entrar, se sigue sola (la de su propia ventana lleva Anterior y Siguiente).
        await chrome.send('Page.navigate', { url: `${local}/orador?w=${Date.now()}` });
        await sleep(2500);
        check('con una página web al aire, al entrar el Presentador la sigue sola, con «Siguiente» y «Anterior»', await run(`return ${pr}.dataset.view === 'present' && ${pr}.querySelector('.pr-title').textContent === 'Concurso bíblico' && ${big}.textContent.trim() === 'Siguiente' && !${big}.disabled && !${prev}.disabled`));
        await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:640px;height:360px;z-index:99;border:0'; document.body.append(f);`);
        await until(`${far}?.readyState === 'complete'`, 20);
        const listen = () => run(`const w = document.querySelector('#pantalla').contentWindow; w.__msgs = []; if (!w.__oye) { w.__oye = true; w.addEventListener('message', (e) => w.__msgs.push(e.data)); }`);
        await listen();

        // Las páginas en las listas.
        await click(label('Presentaciones'));
        await sleep(300);
        let list = await rows();
        check('«Del orden» ofrece la presentación y, con icono de globo y «Página web · …», la página del orden', await run(`return ${pr}.dataset.view === 'choose' && ${pr}.querySelector('.pr-tabs .chip.on').textContent === 'Del orden'`)
          && list.filter((r) => r.globe).length === 1 && list.some((r) => !r.globe && r.name.includes('Informe'))
          && list.find((r) => r.globe).name === 'Presentación del culto' && list.find((r) => r.globe).small === 'Página web · 127.0.0.1', JSON.stringify(list));
        await click(`${pr}.querySelector('.pr-tabs [data-tab=biblioteca]')`);
        await sleep(300);
        list = await rows();
        check('«Biblioteca» da las presentaciones y, detrás, las tres páginas web', list.length > 3 && list.filter((r) => r.globe).length === 3 && list.slice(-3).every((r) => r.globe) && list.slice(0, -3).every((r) => !r.globe)
          && list.slice(-3).every((r) => r.small.startsWith('Página web · ')), JSON.stringify(list));

        // Una página elegida del orden: sin «Mover», sin siguiente ni rejilla; «Proyectar» la pone y lo hace desde su elemento del orden.
        await click(`${pr}.querySelector('.pr-tabs [data-tab=orden]')`);
        await pick('Presentación del culto');
        await sleep(400);
        check('elegir una página abre la vista de presentar sin «Mover», sin siguiente ni rejilla, avisa de lo que hay al aire y el botón dice «Proyectar»',
          await run(`return ${pr}.dataset.view === 'present' && ${pr}.querySelector('.pr-title').textContent === 'Presentación del culto' && ${big}.textContent.trim() === 'Proyectar' && ${prev}.disabled && ${pr}.querySelector('.pr-onair').textContent.startsWith('En pantalla:')`)
          && await seen('[data-tool=point]') && !await seen('[data-tool=move]') && !await seen('.pr-next') && !await seen('.pr-around .dock-label') && !await seen('.pr-grid') && !await seen('.slide-pick')
          && await seen('.pr-onair'));
        await click(big);
        await sleep(700);
        let now = await snap();
        check('«Proyectar» pone la página al aire, desde su elemento del orden', now.item?.kind === 'web' && now.item.id === ids['Presentación del culto'] && now.item.orderId === now.orderWeb[0] && Boolean(now.orderWeb[0]), JSON.stringify(now));

        // Una dirección que se deja mostrar: sin flechas. Las del teclado no mandan nada.
        check('con una dirección que se deja mostrar al aire, «Anterior» y «Siguiente» quedan desactivados y el aviso se quita', await run(`return ${big}.textContent.trim() === 'Siguiente' && ${big}.disabled && ${prev}.disabled && ${pr}.querySelector('.pr-onair').hidden`));
        await press('ArrowRight');
        await press('ArrowLeft');
        check('y las flechas del teclado no mandan nada', (await snap()).count === 0 && await run(`const s = await (await fetch('/api/state')).json(); return !s.live.state`));

        // Señalar: el punto cae en el mismo sitio del marco, en la grande y en la pantalla de proyección.
        await until(`${far}.querySelector('iframe.web-frame')?.getAttribute('src') && ${far}.querySelector('iframe.web-frame').getBoundingClientRect().width > 0`, 20);
        await onFrame('pointerdown', 0.3, 0.7);
        await sleep(500);
        now = await snap();
        let dot = await farDot();
        check('un toque sobre la grande señala en las fracciones del marco, y el punto rojo cae en el mismo sitio de la pantalla de proyección', near(now.pointer, 0.3, 0.7) && near(dot, 0.3, 0.7) && await seen('.pr-live .stage-pointer'), JSON.stringify({ pointer: now.pointer, dot }));
        await onFrame('pointermove', 0.6, 0.4);
        await sleep(500);
        now = await snap();
        dot = await farDot();
        check('al arrastrar, el punto sigue al dedo', near(now.pointer, 0.6, 0.4) && near(dot, 0.6, 0.4), JSON.stringify({ pointer: now.pointer, dot }));
        await onFrame('pointerup', 0.6, 0.4);
        await sleep(500);
        check('al soltar, el punto desaparece de las dos pantallas', (await snap()).pointer.x === null && await farDot() === null && !await seen('.pr-live .stage-pointer'));

        // Un archivo propio, elegido de la biblioteca: «Proyectar» lo pone (sin elemento del orden) y las flechas le llegan al marco.
        await click(label('Presentaciones'));
        await click(`${pr}.querySelector('.pr-tabs [data-tab=biblioteca]')`);
        await pick('eco de teclas');
        await sleep(400);
        check('un archivo HTML elegido de la biblioteca también dice «Proyectar»', await run(`return ${pr}.dataset.view === 'present' && ${big}.textContent.trim() === 'Proyectar'`));
        await listen();
        await click(big);
        await sleep(700);
        now = await snap();
        check('«Proyectar» lo pone al aire, sin elemento del orden', now.item?.kind === 'web' && now.item.id === ids['eco de teclas'] && !now.item.orderId, JSON.stringify(now.item));
        await until(`document.querySelector('#pantalla').contentWindow.__msgs.some((m) => 'orden' in m)`, 20);
        check('con el archivo al aire, «Siguiente» y «Anterior» están activos', await run(`return ${big}.textContent.trim() === 'Siguiente' && !${big}.disabled && !${prev}.disabled`));
        await click(big);
        await sleep(400);
        await click(big);
        await sleep(400);
        await click(prev);
        await sleep(400);
        await press('ArrowRight');
        const keys = await echoes(4);
        check('«Siguiente» dos veces, «Anterior» y la flecha derecha del teclado: el marco de la pantalla de proyección recibe las cuatro, en orden', keys === '1→ 2→ 3← 4→' && (await snap()).count === 4, keys);

        // Volver a una presentación: reaparece todo lo suyo.
        await click(label('Presentaciones'));
        await pick((await rows()).find((r) => !r.globe && r.name.includes('Informe')).name);
        await sleep(400);
        check('al elegir una presentación reaparecen «Mover», el siguiente y la rejilla, y el botón vuelve a «Empezar»', await run(`return ${pr}.dataset.view === 'present' && ${pr}.querySelector('.pr-title').textContent.includes('Informe') && ${big}.textContent.trim() === 'Empezar' && ${pr}.querySelector('.pr-hint').textContent.includes('diapositiva') && ${pr}.querySelectorAll('.slide-pick').length === 4`)
          && await seen('[data-tool=move]') && await seen('.pr-next') && await seen('.pr-around .dock-label') && await seen('.pr-grid') && await seen('.slide-pick'));

        // En el celular, con la página al aire (la sigue sola al entrar).
        await chrome.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
        await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
        await chrome.send('Page.navigate', { url: `${local}/orador?p=${Date.now()}` });
        await sleep(2500);
        await click(`document.querySelector('.ev-seg-btn[data-tab=diapositivas]')`);
        await sleep(200);
        check('en 375 px, con una página, dice cuál es y sus mandos se ven en la misma ranura, sin desbordar', await run(`const r = document.querySelector('.ev-slot').getBoundingClientRect(); return document.querySelector('.ev-title').textContent === 'eco de teclas' && r.height > 0 && r.right <= innerWidth && r.bottom <= innerHeight && document.querySelector('.ev-slot').children.length > 0 && document.documentElement.scrollWidth <= innerWidth`), await run(`return document.documentElement.scrollWidth + ' de ' + innerWidth`));
        await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
        // Lo que sigue elimina «eco de teclas»: que no esté al aire.
        await run(`await ${post('projection.show', { kind: 'web', data: { id: ids['Concurso bíblico'] } })}`);
        await chrome.send('Page.navigate', { url: `${local}/control?q=${Date.now()}#paginas` });
        await sleep(2500);
      }

      // ---- Capas (fase 31): una página transparente que queda encima de todo lo que se proyecte ----
      console.log('\n1. Interfaz · Capas');
      {
        const capas = `document.querySelector('.ws[data-module=capas]')`;
        const row = (n) => `${capas}.querySelector('.layer-row[data-n="${n}"]')`;
        const layerOf = (n) => `${far}.querySelector('.stage-layer[data-n="${n}"]')`;
        const layersNow = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).layers.slots)`).then(JSON.parse);
        const said = async (key) => (await heard()).filter((m) => key in m).map((m) => m[key]);
        const chip = `document.querySelector('.scene-status .layers-chip')`;
        const layerUrl = `http://127.0.0.1:${site.address().port}/capa`;
        await run(`return await ${post('web.add', { url: layerUrl, name: 'Palabra del concurso' })}`);
        await goTo('paginas');
        await sleep(500);
        const layerBtn = `[...${ws}.querySelectorAll('.abar .btn')].find(b => b.textContent.trim() === 'Capa')`;
        await pickPage('Concurso bíblico');
        check('una página que va en su propia ventana no ofrece «Capa» (la taparía)', await run(`return ${layerBtn}.hidden`));
        await pickPage('Palabra del concurso');
        check('una que se deja mostrar ofrece «Capa», junto a «Proyectar»', await run(`return !${layerBtn}.hidden && ${layerBtn}.getClientRects().length > 0`));

        // La pantalla de proyección, dentro de la prueba, escucha lo que le dice la página de la capa.
        await run(`const f = document.createElement('iframe'); f.id = 'pantalla'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:640px;height:360px;z-index:99;border:0'; document.body.append(f);`);
        await until(`${far}?.readyState === 'complete'`, 20);
        await run(`const w = document.querySelector('#pantalla').contentWindow; w.__msgs = []; w.addEventListener('message', (e) => w.__msgs.push(e.data));`);

        await click(layerBtn);
        await sleep(300);
        check('«Capa» ofrece las cuatro capas, vacías', await run(`const b = [...document.querySelectorAll('.menu button')]; return b.length === 4 && b.every((x, i) => x.textContent.includes('Capa ' + (i + 1)) && x.textContent.includes('vacía'))`));
        await menuItem('Capa 2');
        await sleep(600);
        check('elegir «Capa 2» la pone en la capa 2 y lo dice', (await text('#toast')).includes('capa 2') && (await layersNow())[1].title === 'Palabra del concurso' && (await layersNow())[1].visible === true, await text('#toast'));
        check('la proyección la carga en la capa 2, con el marco transparente y a la vista', await until(`${layerOf(2)}?.querySelector('iframe.web-frame')?.getAttribute('src') === ${JSON.stringify(layerUrl)}`, 20)
          && await run(`const l = ${layerOf(2)}; const f = l.querySelector('iframe'); return getComputedStyle(f).backgroundColor === 'rgba(0, 0, 0, 0)' && getComputedStyle(l).visibility === 'visible' && getComputedStyle(f).pointerEvents === 'none' && !${layerOf(1)}.querySelector('iframe')`));
        check('la página se carga una vez y Manna le dice que se ve', await until(`document.querySelector('#pantalla').contentWindow.__msgs.some(m => m.capaVisible === true)`, 15) && (await said('capaCargada')).length === 1);
        check('arriba, junto a «Al aire», la pastilla de capas dice que hay 1 encendida', await until(`!${chip}.hidden && ${chip}.textContent.trim() === '1'`, 10) && await run(`return ${chip}.title.includes('Palabra del concurso')`));

        // Encima de todo lo que se proyecte, también de un video o un audio que suenan (con su z-index, el video la tapaba).
        const lib = await run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ image: s.media.images[0]?.id, slides: s.slides.decks.find(d => d.status === 'ready')?.id, video: s.media.videos[0]?.id, audio: s.media.audios[0]?.id })`).then(JSON.parse);
        const under = HAS_FFMPEG ? ['testcard', 'image', 'slides', 'video', 'audio'] : ['testcard', 'image', 'slides'];
        const covered = [];
        for (const kind of under) {
          const data = kind === 'testcard' ? {} : { id: lib[kind] };
          if (kind !== 'testcard' && !lib[kind]) { covered.push(`${kind} (no hay ninguno)`); continue; }
          await run(`return await ${post('projection.show', { kind, data })}`);
          if (kind === 'video' || kind === 'audio') await run(`return await ${post('projection.control', { playing: true })}`);
          const drawn = await until(`${far}.querySelector('.stage-content ${kind === 'video' ? '.clip-view.on-air .clip-video' : kind === 'audio' ? '.clip-view.on-air' : '> *'}')`, 15)
            && (await run(`return (await (await fetch('/api/state')).json()).projection.item?.kind`)) === kind;
          await sleep(700); // pasado el fundido: durante él, el video no la tapaba
          if (!drawn || !await run(`return ${layerOnTop(far, 2)}`)) covered.push(kind);
        }
        check('la capa queda encima de una imagen, una presentación, un video y un audio que suenan', covered.length === 0, covered.join(', ') || under.join(', '));

        // Fase 34: un pasaje en la capa 1, con su fondo, tapa la presentación al aire sin cambiarla; al apagarla, se ve.
        // Qué recibe un toque abajo a la izquierda, sin la capa 2 (su página ocupa todo el escenario).
        const hit = `(() => { const d = ${far}; const s = d.createElement('style'); s.textContent = '.stage, .stage * { pointer-events: auto !important; } .stage-layers { pointer-events: none !important; } .stage-layer[data-n="2"] { visibility: hidden !important; }'; d.head.append(s);
          const r = d.querySelector('.stage').getBoundingClientRect(); const e = d.elementFromPoint(r.left + r.width * 0.1, r.top + r.height * 0.9); s.remove(); return e?.closest('.stage-layer') ? 'capa ' + e.closest('.stage-layer').dataset.n : e?.closest('.stage-content') ? 'al aire' : String(e?.className); })()`;
        await run(`return await ${post('projection.show', { kind: 'slides', data: { id: lib.slides } })}`);
        await run(`return await ${post('layers.set', { n: 1, kind: 'verses', data: { versionId: VERSION, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } } })}`);
        const verseShown = await until(`${layerOf(1)}?.querySelector('.layer-bg')?.style.background && ${layerOf(1)}.querySelector('.stage-text')?.textContent.trim()`, 10);
        const overSlides = await run(`return ${hit}`);
        await run(`return await ${post('layers.visible', { n: 1, visible: false })}`);
        await sleep(600);
        const underIt = await run(`return ${hit}`);
        check('un pasaje en una capa tapa con su fondo la presentación, que sigue al aire; al apagar la capa, se ve otra vez', verseShown && overSlides === 'capa 1' && underIt === 'al aire' && (await live()).kind === 'slides', `${overSlides} → ${underIt}`);
        await run(`return await ${post('layers.clear', { n: 1 })}`);

        // Un dibujo que falla no congela la proyección (N2-3-1 y N2-3-2 de la auditoría integral): se le rompe a propósito,
        // solo a esa pantalla, el dibujo de un tipo, y «Negro» tiene que seguir funcionando.
        const breakKind = (kind, broken) => run(`const w = document.querySelector('#pantalla').contentWindow; const k = (await w.eval("import('/core/kinds.js')")).kindOf(${JSON.stringify(kind)});
          if (${broken}) { k.__draw ||= k.draw; k.draw = (host, o) => ({ ...k.__draw(host, o), update() { throw new Error('dibujo roto a propósito'); } }); } else if (k.__draw) { k.draw = k.__draw; delete k.__draw; } return true;`);
        const stageMode = `${far}.querySelector('.stage').dataset.mode`;
        await breakKind('clock', true);
        await run(`return await ${post('layers.set', { n: 1, kind: 'clock', data: { type: 'hora' } })}`);
        await sleep(500);
        await run(`return await ${post('projection.mode', { mode: 'black' })}`);
        const blackWithLayer = await until(`${stageMode} === 'black'`, 10);
        check('una capa que falla al dibujarse se oculta, y la proyección sigue: «Negro» funciona', blackWithLayer && await run(`return getComputedStyle(${layerOf(1)}).visibility === 'hidden'`), await run(`return ${stageMode}`));
        await run(`return await ${post('layers.clear', { n: 1 })}`);
        await breakKind('clock', false);
        await run(`return await ${post('projection.mode', { mode: 'live' })}`);
        await breakKind('testcard', true);
        await run(`return await ${post('projection.show', { kind: 'testcard', data: {} })}`);
        const emptied = await until(`${stageMode} === 'live' && ${far}.querySelector('.stage-content').childElementCount === 0`, 10);
        await run(`return await ${post('projection.mode', { mode: 'black' })}`);
        check('si falla lo que se pone al aire, se quita lo de antes (queda el fondo) y «Negro» sigue funcionando', emptied && await until(`${stageMode} === 'black'`, 10));
        await breakKind('testcard', false);
        await run(`return await ${post('projection.show', { kind: 'testcard', data: {} })}`);
        check('y lo siguiente que se pone al aire se dibuja de cero', await until(`${far}.querySelector('.stage-content').childElementCount > 0`, 10));

        // Encenderla y apagarla desde la barra de abajo, sin abrir «Capas» (pedido del dueño, 2026-10-25).
        const sw = (where) => `document.querySelector('${where} .layer-switch[data-n="2"]')`;
        const flips = async (where) => {
          await click(sw(where));
          await sleep(600);
          const off = (await layersNow())[1].visible === false && await run(`return getComputedStyle(${layerOf(2)}).visibility === 'hidden' && !${sw(where)}.classList.contains('on') && ${sw(where)}.getAttribute('aria-pressed') === 'false'`);
          await click(sw(where));
          await sleep(600);
          return off && (await layersNow())[1].visible === true && await run(`return getComputedStyle(${layerOf(2)}).visibility === 'visible' && ${sw(where)}.classList.contains('on')`);
        };
        check('en la barra de abajo, una ficha por capa con algo: la 2, encendida, con su número', await until(`${sw('.tb-layers')}?.classList.contains('on')`, 10)
          && await run(`return document.querySelectorAll('.tb-layers .layer-switch').length === 1 && ${sw('.tb-layers')}.querySelector('.ls-n').textContent === '2' && ${sw('.tb-layers')}.getClientRects().length > 0`));
        check('un clic en ella la apaga en la proyección y otro la enciende', await flips('.tb-layers'));

        // Lo que está al aire cambia por debajo; la capa sigue y no se recarga, también con «Negro» y «Solo fondo».
        await run(`${layerOf(2)}.querySelector('iframe').dataset.marca = 'sigue'`);
        await run(`return await ${post('projection.show', { kind: 'testcard', data: {} })}`);
        await sleep(800);
        await click(`document.querySelector('.scene-modes .mode-btn[aria-label="Negro"]')`);
        await sleep(600);
        check('con «Negro», la capa sigue a la vista encima', await run(`return ${far}.querySelector('.stage').dataset.mode === 'black' && getComputedStyle(${layerOf(2)}).visibility === 'visible'`));
        await click(`document.querySelector('.scene-modes .mode-btn[aria-label="Solo fondo"]')`);
        await sleep(600);
        check('con «Solo fondo», también', await run(`return ${far}.querySelector('.stage').dataset.mode === 'clear' && getComputedStyle(${layerOf(2)}).visibility === 'visible'`));
        await click(`document.querySelector('.scene-modes .mode-btn[aria-label="Solo fondo"]')`);
        await sleep(400);
        check('cambiar lo que está al aire y los modos no recarga la capa', await run(`return ${layerOf(2)}.querySelector('iframe').dataset.marca === 'sigue'`) && (await said('capaCargada')).length === 1);

        // El cajón «Capas»: la 3 arriba, el ojo, recargar y quitar.
        await goTo('capas');
        await sleep(500);
        check('«Capas» muestra las cuatro, la 4 arriba, con lo que tiene la 2 a la vista', await run(`const r = [...${capas}.querySelectorAll('.layer-row')]; return document.title === 'Manna · Capas' && r.map(x => x.dataset.n).join() === '4,3,2,1' && ${row(2)}.classList.contains('shown') && ${row(2)}.textContent.includes('Palabra del concurso') && ${row(2)}.textContent.includes('A la vista') && ${row(3)}.textContent.includes('Vacía')`));
        await click(`${row(2)}.querySelector('.layer-eye')`);
        await sleep(600);
        check('el ojo la oculta: la capa se oculta sin quitarse, la página sabe que ya no se ve y la pastilla se va', (await layersNow())[1].visible === false && await run(`return getComputedStyle(${layerOf(2)}).visibility === 'hidden' && ${layerOf(2)}.querySelector('iframe').dataset.marca === 'sigue' && ${chip}.hidden`)
          && (await said('capaVisible')).at(-1) === false);
        await click(`${row(2)}.querySelector('.layer-eye')`);
        await sleep(600);
        check('y la vuelve a mostrar', (await layersNow())[1].visible === true && await run(`return getComputedStyle(${layerOf(2)}).visibility === 'visible'`) && (await said('capaVisible')).at(-1) === true);

        await click(`${row(2)}.querySelector('.layer-row > .icon-btn.sm')`);
        await sleep(300);
        await menuItem('Recargar');
        check('«Recargar» la vuelve a cargar desde el principio', await until(`document.querySelector('#pantalla').contentWindow.__msgs.filter(m => m.capaCargada).length === 2`, 20)
          && await run(`return !${layerOf(2)}.querySelector('iframe').dataset.marca`));

        // Sin respuesta de la dirección (como sin internet), la capa espera oculta y se carga sola cuando contesta.
        const spare = http.createServer((req, res) => { res.writeHead(200, { 'Content-Type': 'text/html' }); res.end(LAYER_PAGE); });
        await new Promise((resolve) => spare.listen(0, '127.0.0.1', resolve));
        const sparePort = spare.address().port;
        await run(`return await ${post('web.add', { url: `http://127.0.0.1:${sparePort}/capa`, name: 'Sin internet' })}`);
        spare.closeAllConnections();
        await new Promise((resolve) => spare.close(resolve));
        await click(`${row(1)}.querySelector('.btn')`);
        await sleep(300);
        check('«Poner aquí» en la capa vacía ofrece lo que puede ir en una capa', await run(`const b = [...document.querySelectorAll('.menu button')].map(x => x.textContent); return b.some(t => t.includes('Sin internet')) && b.some(t => t.includes('Palabra del concurso')) && !b.some(t => t.includes('Concurso bíblico'))`));
        await menuItem('Sin internet');
        await sleep(1500);
        check('si la dirección no contesta, la capa espera sin cargar nada y el cajón lo dice', (await layersNow())[0].ready === false && await run(`return !${layerOf(1)}.querySelector('iframe') && ${row(1)}.textContent.includes('Esperando')`));
        const back = http.createServer((req, res) => { res.writeHead(200, { 'Content-Type': 'text/html' }); res.end(LAYER_PAGE); });
        await new Promise((resolve) => back.listen(sparePort, '127.0.0.1', resolve));
        try {
          check('cuando vuelve a contestar, se carga sola, sin recargar nada', await until(`${layerOf(1)}?.querySelector('iframe.web-frame')`, 25) && await until(`${row(1)}.textContent.includes('A la vista')`, 10));
        } finally {
          back.closeAllConnections();
          back.close();
        }

        // «Quitar» las vacía; la proyección ya no las tiene.
        for (const n of [1, 2]) {
          await click(`${row(n)}.querySelector('.layer-row > .icon-btn.sm')`);
          await sleep(300);
          await menuItem('Quitar');
          await sleep(600);
        }
        check('«Quitar» vacía las capas y la proyección deja de mostrarlas', (await layersNow()).every((sl) => !sl.kind) && await run(`return !${far}.querySelector('.stage-layer iframe') && ${chip}.hidden && ${capas}.querySelectorAll('.empty-layer').length === 4`));
        await run(`document.querySelector('#pantalla').remove()`);
        await run(`return await ${post('web.remove', { id: (await pagesNow()).find((p) => p.name === 'Sin internet').id })}`);
        await run(`return await ${post('web.remove', { id: (await pagesNow()).find((p) => p.name === 'Palabra del concurso').id })}`);
      }

      // Nombre y eliminación.
      await goTo('paginas');
      await sleep(400);
      // Con un nombre largo, que en el celular tiene que cortarse y no ensanchar la página.
      const longName = 'Presentación de la escuela sabática del domingo con un nombre muy largo';
      await pageMenu('Presentación del culto', 'Cambiar el nombre');
      await run(`${modal}.querySelector('input').value = ${JSON.stringify(longName)};`);
      await modalButton('Guardar');
      await sleep(600);
      check('una página se renombra desde su menú «…»', await run(`return !${modal} && Boolean(${entry(longName)}) && !${entry('Presentación del culto')}`) && (await pagesNow()).some((p) => p.name === longName));
      await pageMenu('eco de teclas', 'Eliminar');
      check('«Eliminar» pide confirmación y dice qué se quita', await run(`return ${modal}.textContent.includes('«eco de teclas» se quitará de la biblioteca')`));
      await modalButton('Eliminar');
      await sleep(700);
      check('al confirmar se elimina de la lista y se borra su archivo', await run(`return !${modal} && !${entry('eco de teclas')} && ${ws}.querySelectorAll('.web-item').length === 2 && (await fetch('/paginas/${fileId}')).status === 404`) && (await pagesNow()).length === 2);

      // En el celular.
      await chrome.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
      await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
      await chrome.send('Page.navigate', { url: `${local}/control?w=${Date.now()}#paginas` });
      await sleep(2500);
      await pickPage(longName);
      check('en 375 px, con un nombre largo, la lista y la barra se ven sin desbordar', await run(`const w = 375; /* el ancho pedido, no innerWidth: una página que desborda ensancha el de Chrome */ const fits = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.left >= 0 && r.right <= w; }; const bar = ${ws}.querySelector('.abar');
        return document.documentElement.scrollWidth <= w && ${ws}.querySelectorAll('.web-item').length === 2 && [...${ws}.querySelectorAll('.web-item')].every(fits) && fits(bar) && bar.getBoundingClientRect().bottom <= innerHeight && [...bar.querySelectorAll('button')].every(fits)`),
      await run(`return document.documentElement.scrollWidth + ' de ' + innerWidth`));
      await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
      await sleep(1500); // pasar del computador al celular, o al revés, vuelve a abrir la página
      await chrome.send('Page.navigate', { url: `${local}/control?g=${Date.now()}#paginas` });
      await sleep(2500);
    } finally {
      site.closeAllConnections();
      site.close();
    }
  }

  }

  // ---- Grupo «control» (2): ajustes, mandos en vivo y alabanza ----
  if (inGroup('control')) {
  console.log('\n1. Interfaz · Ajustes, dispositivos y permisos');
  check('Manna atiende también por https en el mismo puerto', await run(`const s = await (await fetch('/api/state')).json(); return s.system.secure === true`) && await new Promise((resolve) => {
    import('node:https').then(({ default: https }) => https.get({ host: '127.0.0.1', port: PORT, path: '/api/ping', rejectUnauthorized: false, agent: false }, (res) => resolve(res.statusCode === 200)).on('error', () => resolve(false)));
  }));
  await goTo('ajustes');
  await sleep(500);
  await run(`const s = document.querySelector('.settings input[type=range]'); s.value = 60; s.dispatchEvent(new Event('input'));`);
  await sleep(500);
  check('los estilos de proyección se aplican', (await live()).size === 60);
  // El tamaño de los subtítulos (los de un video, YouTube o un himno), en Ajustes (S23).
  await run(`const s = [...document.querySelectorAll('.settings .field')].find(f => f.textContent.includes('Tamaño de los subtítulos')).querySelector('input[type=range]'); s.value = 150; s.dispatchEvent(new Event('input'));`);
  await sleep(500);
  check('«Tamaño de los subtítulos» se guarda y agranda los de la proyección', await run(`const s = await (await fetch('/api/state')).json(); return s.projection.styles.subtitleSize === 150 && document.querySelector('.scene-screen').style.getPropertyValue('--cue') === '1.5'`));
  check('Ajustes lista los programas del equipo principal', await run(`return document.querySelectorAll('.tools .tool').length === 8 && Boolean(document.querySelector('.tools .tool[data-id=deckcraft]')) && Boolean(document.querySelector('.tools .tool[data-id=node]'))`));
  await tapEl(`[...document.querySelectorAll('.set-nav .btn')].find(b => b.textContent === 'Programas')`);
  await sleep(800);
  check('la fila de secciones de Ajustes tiene una por sección y lleva a la elegida', await run(`const s = [...document.querySelectorAll('.settings .set')].find(x => x.querySelector('h2').textContent === 'Programas del equipo principal'); const c = document.querySelector('.settings').getBoundingClientRect(); const r = s.getBoundingClientRect(); return document.querySelectorAll('.set-nav .btn').length === document.querySelectorAll('.settings .set').length && Math.abs(r.top - c.top) < 30`));

  console.log('\n1. Interfaz · Ajustes: carpeta de contenido');
  {
    // La ventana del sistema la sustituye MANNA_CARPETA_PRUEBA: «elige» siempre la misma carpeta, al principio vacía.
    const other = path.join(tmp, 'otra-iglesia');
    fs.mkdirSync(other, { recursive: true });
    const sec = `[...document.querySelectorAll('.settings .set')].find(s => s.querySelector('h2').textContent === 'Carpeta de contenido')`;
    const notice = `[...document.querySelectorAll('.update-bar')].find(b => !b.hidden && b.textContent.includes('carpeta de contenido'))`;
    const counts = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify([s.bible.versions.length, s.hymns.count, s.system.content.dir])`).then(JSON.parse);
    const before = await counts();
    check('Ajustes dice dónde está la carpeta de contenido y qué tiene', await run(`return ${sec}.querySelector('.content-path').textContent === ${JSON.stringify(before[2])} && ${sec}.textContent.includes('${before[0]} versiones de la Biblia · ${before[1]} himnos')`), await run(`return ${sec}.textContent`));
    await click(`[...${sec}.querySelectorAll('.btn')].find(b => b.textContent.includes('Abrir la carpeta'))`);
    await click(`[...${sec}.querySelectorAll('.btn')].find(b => b.textContent.includes('Cambiar'))`);
    check('«Cambiar…»: si la carpeta elegida no lo parece, pregunta antes de usarla', await until(`${modal}?.textContent.includes('no tiene las carpetas Biblias')`, 10));
    await modalButton('Usar esta carpeta');
    check('la usa al momento, sin reiniciar: le añade la 1909 y avisa de que está vacía', await until(`${notice}?.textContent.includes('está vacía') && ${sec}.textContent.includes('1 versión de la Biblia · 0 himnos')`, 30)
      && JSON.stringify(await counts()) === JSON.stringify([1, 0, other]) && fs.existsSync(path.join(other, 'Biblias', 'Reina Valera 1909.xmm')), JSON.stringify(await counts()));
    await click(`${notice}.querySelector('.btn')`);
    check('«Elegir la carpeta» del aviso hace lo mismo (la elegida ya lo parece: no pregunta)', await until(`document.querySelector('#toast').textContent.includes('Manna ya usa la carpeta de contenido «otra-iglesia»')`, 20) && await run(`return !${modal}`));
    // Se copian en ella las biblias y el himnario de la prueba: Manna los ve solo y el aviso se va.
    fs.cpSync(bibles, path.join(other, 'Biblias'), { recursive: true });
    fs.cpSync(hymnal.dir, path.join(other, 'Himnario'), { recursive: true });
    check('al copiar en ella las biblias y el himnario, Manna los ve solo y el aviso se va', await until(`!${notice} && ${sec}.textContent.includes('${before[0]} versiones de la Biblia · ${before[1]} himnos')`, 60), JSON.stringify(await counts()));
  }

  if (CAN_TUNNEL) {
    console.log('\n1. Interfaz · Ajustes: conexión por internet');
    // Un túnel de mentira: la dirección y el «Registered tunnel connection» los escribe el guion de cloudflared-falso.
    // La comprobación desde internet entra por MANNA_TUNEL_PRUEBA (el propio servidor): nada sale a internet.
    const net = `[...document.querySelectorAll('.settings .set')].find((s) => s.querySelector('h2').textContent === 'Conexión por internet')`;
    const netState = () => run(`return JSON.stringify((await (await fetch('/api/state')).json()).internet)`).then(JSON.parse);
    const netButtons = () => run(`return ${net}.querySelectorAll('.set-body .row .btn').length`);
    const netBtn = (label) => `[...${net}.querySelectorAll('.set-body .row .btn')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`;
    const netText = () => run(`return ${net}.querySelector('.set-body > p').textContent`);
    const ownKey = `eyJ${'a1B2'.repeat(15)}`;
    const quickUrl = 'https://manna-de-prueba.trycloudflare.com';
    check('empieza apagada, con sus dos botones', await netText() === 'Apagada.' && await netButtons() === 2 && await run(`return ${netBtn('Encender')}.disabled === false && Boolean(${netBtn('Usar un dominio propio')}) && ${net}.querySelector('.net-address').hidden`));
    await click(netBtn('Encender'));
    check('«Encender» la pasa a encendida y comprobada, con la dirección del túnel y su botón «Copiar»', await until(`${net}.querySelector('.set-body > p').textContent.startsWith('Encendida y comprobada') && ${net}.querySelector('.net-address a').textContent === ${JSON.stringify(quickUrl)}`)
      && await run(`const a = ${net}.querySelector('.net-address'); return !a.hidden && a.querySelector('a').href === ${JSON.stringify(`${quickUrl}/`)} && [...a.querySelectorAll('.btn')].map((b) => b.textContent.trim()).join() === 'Copiar' && ${netBtn('Apagar')} !== undefined`), await netText());
    check('el servidor la da por encendida y la recuerda', (await netState()).status === 'on' && (await netState()).on === true && fs.existsSync(path.join(tmp, 'data', 'tunel.json')));
    // El dominio propio: la clave y la dirección que se le dio en Cloudflare.
    await click(netBtn('Usar un dominio propio'));
    await sleep(300);
    check('«Usar un dominio propio» abre una ventana con la clave y la dirección, sin «Quitar»', await run(`const m = document.querySelector('.modal'); return Boolean(m) && m.querySelector('input[type=password]').getAttribute('aria-label') === 'Clave del túnel' && m.querySelectorAll('.net-own input').length === 2 && ![...m.querySelectorAll('.btn')].some((b) => b.textContent.includes('Quitar'))`));
    await run(`const m = document.querySelector('.modal'); const [k, a] = m.querySelectorAll('.net-own input'); k.value = ${JSON.stringify(ownKey)}; a.value = 'manna.ejemplo.org';`);
    await modalButton('Guardar');
    check('«Guardar» muestra la dirección propia y el botón pasa a «Cambiar el dominio propio»', await until(`${net}.querySelector('.set-body > p').textContent.startsWith('Encendida') && ${net}.querySelector('.net-address a').textContent === 'https://manna.ejemplo.org'`)
      && await run(`return !document.querySelector('.modal') && Boolean(${netBtn('Cambiar el dominio propio')}) && !${netBtn('Usar un dominio propio')}`), await netText());
    const keyAsked = fs.readFileSync(tunnelAsked, 'utf8').trim().split('\n').map((l) => JSON.parse(l)).at(-1);
    check('cloudflared recibió la clave por el entorno, no en los argumentos', keyAsked.token === true && keyAsked.args.join(' ') === 'tunnel --no-autoupdate run');
    check('la clave no aparece en el estado ni en la página', await run(`const raw = await (await fetch('/api/state')).text(); return !raw.includes(${JSON.stringify(ownKey)}) && !document.documentElement.outerHTML.includes(${JSON.stringify(ownKey)})`) && (await netState()).own === true);
    // Una clave que Cloudflare no acepta: lo dice con palabras claras.
    await click(netBtn('Cambiar el dominio propio'));
    await sleep(300);
    check('al cambiarlo, la ventana ofrece «Quitar el dominio propio»', await run(`return [...document.querySelectorAll('.modal .btn')].some((b) => b.textContent.trim() === 'Quitar el dominio propio')`));
    await run(`const m = document.querySelector('.modal'); const [k, a] = m.querySelectorAll('.net-own input'); k.value = ${JSON.stringify(`malo${'z'.repeat(50)}`)}; a.value = 'manna.ejemplo.org';`);
    await modalButton('Guardar');
    check('una clave no válida se ve como error', await until(`${net}.querySelector('.set-body > p').classList.contains('warn') && ${net}.querySelector('.set-body > p').textContent.includes('La clave del túnel no es válida')`) && await run(`return ${net}.querySelector('.net-address').hidden`), await netText());
    // Vuelta al túnel rápido.
    await click(netBtn('Cambiar el dominio propio'));
    await sleep(300);
    await modalButton('Quitar el dominio propio');
    check('«Quitar el dominio propio» vuelve al túnel rápido', await until(`${net}.querySelector('.set-body > p').textContent.startsWith('Encendida') && ${net}.querySelector('.net-address a').textContent === ${JSON.stringify(quickUrl)}`)
      && await run(`return Boolean(${netBtn('Usar un dominio propio')}) && !${netBtn('Cambiar el dominio propio')}`) && (await netState()).own === false, await netText());
    // Desde internet (lo que llega por un túnel lleva estas cabeceras) no se cambia.
    const outside = await run(`return await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prueba': '1', 'Cf-Connecting-Ip': '203.0.113.9', 'X-Forwarded-For': '203.0.113.9' }, body: JSON.stringify({ type: 'internet.set', payload: { on: false } }) }).then((r) => r.status)`);
    check('una orden que llega desde internet no la apaga', outside !== 200 && (await netState()).on === true, `HTTP ${outside}`);
    await click(netBtn('Apagar'));
    check('«Apagar» la deja apagada', await until(`${net}.querySelector('.set-body > p').textContent === 'Apagada.' && ${net}.querySelector('.net-address').hidden && ${netBtn('Encender')}`) && (await netState()).status === 'off' && (await netState()).on === false);
    // El wifi de la barra de arriba (fase 25): sus estados, y encender y apagar desde su tarjeta, sin ir a Ajustes.
    const wifi = `document.querySelector('.topbar-tools .tool-wifi')`;
    const wifiIs = (st, label) => until(`${wifi}.dataset.state === ${JSON.stringify(st)} && ${wifi}.getAttribute('aria-label') === ${JSON.stringify(label)} && ${wifi}.title === ${JSON.stringify(label)}`);
    const sheet = `[...document.querySelectorAll('.tools-card.open')].find((m) => m.querySelector('.tools-title').textContent === 'Conexión por internet')`;
    const sheetText = () => run(`return ${sheet}?.querySelector('.net-text')?.textContent`);
    await goTo('orden');
    await sleep(400);
    check('el wifi empieza apagado, tachado y con su nombre', await wifiIs('off', 'Conexión por internet apagada') && await run(`return getComputedStyle(${wifi}.querySelector('.slash')).display !== 'none'`));
    // Se anotan los estados por los que pasa, para ver «conectando» aunque dure un instante.
    await run(`window.__wifi = []; new MutationObserver(() => window.__wifi.push(${wifi}.dataset.state)).observe(${wifi}, { attributes: true, attributeFilter: ['data-state'] });`);
    await click(wifi);
    await sleep(300);
    check('al tocar el wifi la píldora se abre en su sitio, con el estado, «Encender» y el enlace a Ajustes', await sheetText() === 'Apagada.' && await run(`const b = [...${sheet}.querySelectorAll('.net-actions .btn')].map((x) => x.textContent.trim()); return b.join() === 'Encender,Más opciones en Ajustes' && ${sheet}.querySelector('.net-address').hidden`));
    await cardButton('Encender');
    check('«Encender» desde la hoja pasa por «conectando» y termina en «conectado»', await wifiIs('on', 'Conectado por internet') && await run(`const w = window.__wifi; return w.includes('connecting') && w.indexOf('connecting') < w.lastIndexOf('on')`), await run(`return window.__wifi.join()`));
    check('la hoja se repinta sola: encendida y comprobada, con la dirección, desde cuándo y «Apagar»', await until(`${sheet}.querySelector('.net-text').textContent.startsWith('Encendida y comprobada') && !${sheet}.querySelector('.net-address').hidden`)
      && await run(`const m = ${sheet}; const since = m.querySelector('.net-address + p'); return m.querySelector('.net-address a').textContent === ${JSON.stringify(quickUrl)} && !since.hidden && /^Comprobada desde (hoy|ayer|\\d)/.test(since.textContent) && [...m.querySelectorAll('.btn')].some((x) => x.textContent.trim() === 'Apagar')`), await sheetText());
    check('el servidor apunta desde cuándo está encendida', await run(`const i = (await (await fetch('/api/state')).json()).internet; return Math.abs(i.since - Date.now()) < 60000`));
    // Una clave que Cloudflare rechaza: el wifi lo dice con su punto rojo y la hoja con el motivo.
    await run(`await ${post('internet.own', { token: `malo${'z'.repeat(50)}`, address: 'manna.ejemplo.org' })}`);
    check('con un problema, el wifi se pone en «error» con su punto rojo y la hoja dice el motivo', await wifiIs('error', 'Conexión por internet con un problema')
      && await run(`return getComputedStyle(${wifi}, '::after').content !== 'none' && ${sheet}.querySelector('.net-text').classList.contains('warn') && ${sheet}.querySelector('.net-text').textContent.includes('La clave del túnel no es válida') && ${sheet}.querySelector('.net-address').hidden`), await sheetText());
    await run(`await ${post('internet.own', { token: '' })}`);
    check('quitar el dominio propio lo deja otra vez conectado', await wifiIs('on', 'Conectado por internet'));
    await cardButton('Apagar');
    check('«Apagar» desde la hoja lo deja apagado, y el servidor sin «desde cuándo»', await wifiIs('off', 'Conexión por internet apagada') && await until(`${sheet}.querySelector('.net-text').textContent === 'Apagada.'`)
      && await run(`const i = (await (await fetch('/api/state')).json()).internet; return i.status === 'off' && i.on === false && i.since === null`));
    await cardButton('Más opciones en Ajustes');
    await sleep(500);
    check('«Más opciones en Ajustes» cierra la tarjeta y abre Ajustes', await run(`return !document.querySelector('.tools-card.open') && document.querySelector('.brand-mark[data-id=ajustes]').classList.contains('on')`));
  }

  console.log('\n1. Interfaz · Ajustes: fondos de la proyección');
  // Aquí se rompió la subida del fondo durante cuatro versiones sin que ninguna prueba lo pulsara.
  const sw = `document.querySelector('.settings .swatches')`;
  const styles = () => run(`const p = (await (await fetch('/api/state')).json()).projection; return JSON.stringify({ type: p.styles.backgroundType, image: p.styles.bgImage, saved: p.backgrounds.map(b => b.url) })`).then(JSON.parse);
  check('junto a los colores está el botón para subir una imagen de fondo', await run(`return ${sw}.querySelectorAll('button').length === 7 && Boolean(${sw}.querySelector('.swatch-add')) && ${sw}.querySelectorAll('button.on').length === 1`));
  const bigBackground = path.join(tmp, 'fondo grande.png');
  const smallBackground = path.join(tmp, 'fondo pequeño.png');
  fs.writeFileSync(bigBackground, examplePoster(3200, 1800));
  fs.writeFileSync(smallBackground, examplePoster(640, 360, [[15, 118, 110], [202, 138, 4]]));
  await chooseFiles('.settings input[type=file]', [bigBackground]);
  check('subir una imagen de fondo la guarda junto a los colores y la pone', await until(`${sw}.querySelector('.swatch-image.on')`) && (await text('#toast')).includes('Imagen de fondo añadida'), await text('#toast'));
  let bg = await styles();
  const firstBackground = bg.image;
  check('la proyección usa esa imagen, que llegó reducida', bg.type === 'image' && bg.saved.length === 1 && firstBackground.startsWith('/media/fondos/')
    && await run(`const i = new Image(); i.src = ${JSON.stringify(firstBackground)}; await i.decode(); return i.naturalWidth === 2560 && document.querySelector('.scene-bg > .stage .stage-bg').style.background.includes(${JSON.stringify(firstBackground)})`));
  await click(`${sw}.querySelector('[aria-label="Fondo Negro"]')`);
  await sleep(500);
  bg = await styles();
  check('al elegir un color la imagen sigue guardada', bg.type === 'solid' && bg.saved.length === 1 && await run(`return ${sw}.querySelectorAll('.swatch-image').length === 1 && !${sw}.querySelector('.swatch-image.on') && ${sw}.querySelector('[aria-label="Fondo Negro"]').classList.contains('on') && [...document.querySelectorAll('.settings .btn')].find(b => b.textContent.includes('Eliminar esta imagen')).hidden`));
  await chooseFiles('.settings input[type=file]', [smallBackground]);
  check('se pueden guardar varias', await until(`${sw}.querySelectorAll('.swatch-image').length === 2`) && (await styles()).saved.length === 2);
  await click(`${sw}.querySelector('.swatch-image')`);
  await sleep(500);
  check('una imagen guardada se vuelve a poner con un toque', (await styles()).image === firstBackground && await run(`return ${sw}.querySelector('.swatch-image').classList.contains('on')`));
  // De paso, con un versículo al aire: la Biblia se abre por primera vez en esta página.
  await run(`await ${post('projection.show', { kind: 'verses', data: { versionId: VERSION, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } } })}`);
  await chrome.send('Page.navigate', { url: `${local}/control?fondos=${Date.now()}#ajustes` });
  await sleep(2500);
  check('las imágenes de fondo siguen ahí al volver a abrir el control', await run(`return ${sw}.querySelectorAll('.swatch-image').length === 2 && ${sw}.querySelector('.swatch-image').classList.contains('on')`));
  // Pasó el 2026-10-17: con algo de la Biblia al aire, abrirla fallaba a medio dibujar; ese trozo quedaba encima del módulo abierto, y otro más en cada intento.
  for (const id of ['biblia', 'ajustes', 'biblia']) { await goTo(id); await sleep(500); }
  check('con un versículo al aire, la Biblia se abre bien la primera vez y no se repite al volver a ella', await run(`const ws = document.querySelectorAll('.work .ws[data-module=biblia]'); return ws.length === 1 && !ws[0].hidden && document.querySelector('.ws[data-module=ajustes]').hidden && ws[0].querySelectorAll('.verse').length > 0`));
  await goTo('ajustes');
  await sleep(300);
  await click(`[...document.querySelectorAll('.settings .btn')].find(b => b.textContent.includes('Eliminar esta imagen'))`);
  await sleep(300);
  await modalButton('Eliminar');
  await sleep(700);
  bg = await styles();
  check('una imagen de fondo se puede eliminar, y la proyección vuelve al color', bg.type !== 'image' && bg.image === '' && bg.saved.length === 1 && !bg.saved.includes(firstBackground)
    && await run(`return ${sw}.querySelectorAll('.swatch-image').length === 1 && (await fetch(${JSON.stringify(firstBackground)})).status === 404`));

  console.log('\n1. Interfaz · Mandos en vivo (imagen de prueba)');
  await click(`[...document.querySelectorAll('.settings .btn')].find(b => b.textContent.includes('imagen de prueba'))`);
  await sleep(700);
  const dockControls = LIVE;
  const pressControl = async (label) => { await click(`[...${dockControls}.querySelectorAll('button')].find(b => b.textContent.includes(${JSON.stringify(label)}))`); await sleep(500); };
  check('la imagen de prueba sale al aire y el panel muestra sus mandos', (await live()).kind === 'testcard' && (await text('.scene-caption')) === 'Imagen de prueba' && await run(`return !${dockControls}.hidden && ${dockControls}.querySelectorAll('button').length === 5`));
  check('en el escritorio los mandos van siempre a la vista en la barra de abajo, sin la capa abierta', await run(`const b = document.querySelector('.tb-extra'); return !b.hidden && b.getClientRects().length > 0 && b.querySelectorAll('.live-controls button').length === 5 && document.querySelector('.controls-layer').hidden`));
  // «Más mandos» abre la capa de los mandos, con todo lo que la barra no enseña (el párrafo explicativo) y también en el escritorio.
  await tapEl(`document.querySelector('.tb-more')`);
  check('«Más mandos» abre la capa con todos los mandos, también lo que la barra no muestra', await run(`const l = document.querySelector('.controls-layer'); const c = l.querySelector('.live-controls'); const p = c.querySelector('p'); return !l.hidden && l.querySelector('.controls-pop').getClientRects().length > 0 && c.querySelectorAll('button').length === 5 && [...c.querySelectorAll('button')].every((b) => b.getClientRects().length > 0) && p.getClientRects().length > 0 && document.querySelector('.tb-extra .live-controls p').getClientRects().length === 0`));
  await clickAt(10, 10);
  check('y tocar fuera la cierra', await run(`return document.querySelector('.controls-layer').hidden`));
  await pressControl('Colores');
  check('un mando cambia lo que se ve', (await live()).pattern === 'barras' && await run(`return document.querySelector('.scene-bg .tc').dataset.pattern === 'barras'`));
  // Una segunda pantalla (la de proyección) dentro de un marco: debe ir a la par con el panel.
  await run(`const f = document.createElement('iframe'); f.id = 'otra'; f.src = '/proyeccion'; f.style.cssText = 'position:fixed;right:0;bottom:0;width:320px;height:180px;z-index:99;border:0'; document.body.append(f);`);
  await sleep(2500);
  await pressControl('Cronómetro');
  await sleep(2200);
  const pair = JSON.parse(await run(`const other = document.querySelector('#otra').contentDocument; return JSON.stringify({ here: document.querySelector('.scene-bg .tc-time').textContent, there: other.querySelector('.tc-time')?.textContent, pattern: other.querySelector('.tc')?.dataset.pattern, at: Date.now() })`));
  const { clock } = await live();
  const expected = clock.position + (pair.at - clock.at) / 1000;
  check('la otra pantalla recibe los mandos', pair.pattern === 'barras');
  check('el reloj va a la par en las dos pantallas', Math.abs(seconds(pair.here) - seconds(pair.there)) <= 0.2, `${pair.here} y ${pair.there}`);
  check('y coincide con el del servidor', clock.playing && Math.abs(seconds(pair.here) - expected) <= 0.4, `${pair.here} frente a ${expected.toFixed(1)} s`);
  await pressControl('Pausar');
  const paused = await text('.scene-bg .tc-time');
  await sleep(700);
  check('en pausa el reloj se detiene', (await live()).clock.playing === false && (await text('.scene-bg .tc-time')) === paused);
  await run(`document.querySelector('#otra').remove()`);
  const card = await run(`const r = await fetch('/api/action',{method:'POST',headers:{'Content-Type':'application/json','X-Prueba':'1'},body:JSON.stringify({type:'order.add',payload:{kind:'testcard',data:{}}})}); return (await r.json()).result.id`);
  await run(`await ${post('order.show', { id: 'ID' })}`.replace('"ID"', JSON.stringify(card)));
  await goTo('orden');
  await sleep(900);
  check('los mandos aparecen también en el detalle del elemento al aire', await run(`const c = document.querySelector('.odetail .live-controls'); return Boolean(c) && !c.hidden && c.querySelectorAll('button').length === 5 && document.querySelector('.orow.live').textContent.includes('Imagen de prueba')`));
  await goTo('ajustes');
  await sleep(400);
  // «Dispositivos» ya no está en el dock: es el QR de la barra de arriba (fase 25). Ajustes tampoco: lo abre el logo,
  // y cambiar de función es un botón aparte junto a la versión (1.31).
  check('«Dispositivos» y «Ajustes» ya no están en el dock, ni la ficha de la función arriba', await run(`return !document.querySelector('.dock-item[data-id=dispositivos], .dock-item[data-id=ajustes], .role-chip')`));
  check('el logo abre Ajustes (y se marca)', await run(`const b = document.querySelector('.topbar .brand-mark'); return b.tagName === 'BUTTON' && b.getAttribute('aria-pressed') === 'true' && document.querySelector('.ws[data-module=ajustes]')?.getClientRects().length > 0`));
  await click(`document.querySelector('.topbar .brand-mark')`);
  await sleep(300);
  check('tocar el logo otra vez cierra Ajustes', await run(`return document.querySelector('.drawer').hidden && document.querySelector('.topbar .brand-mark').getAttribute('aria-pressed') === 'false'`));
  await click(`document.querySelector('.topbar .brand-mark')`);
  await sleep(300);
  check('cambiar de función es otro botón, con las flechas, al otro lado de la versión', await run(`const s = document.querySelector('.topbar .brand-switch'); const l = document.querySelector('.topbar .brand-mark').getBoundingClientRect(); const v = document.querySelector('.topbar .brand-version').getBoundingClientRect(); const r = s.getBoundingClientRect(); return s.getAttribute('aria-label') === 'Cambiar de función' && s.querySelector('use').getAttribute('href').endsWith('#arrows-left-right') && r.left >= v.right && v.left >= l.right && r.width >= 26`));
  check('arriba hay un QR (con su icono propio, de 20 px) junto al wifi, en una píldora', await run(`const q = document.querySelector('.topbar-tools .tool-qr'); const u = q.querySelector('use').getAttribute('href'); const r = q.getBoundingClientRect(); const pill = document.querySelector('.topbar-tools').getBoundingClientRect(); return u.endsWith('#qr-mini') && q.getAttribute('aria-label') === 'Conectar dispositivos' && q.querySelector('svg').getAttribute('width') === '20' && r.width >= 30 && Boolean(document.querySelector('.topbar-tools .tool-wifi'))`));
  // La píldora del wifi y el QR se abre en su sitio (pedido del dueño, 2026-10-18): crece hacia la izquierda y abajo, lo
  // de su izquierda se corre, y al cerrarse todo vuelve a su lugar.
  const toolsCard = `document.querySelector('.tools-card')`;
  const searchLeft = () => run(`return Math.round(document.querySelector('.topbar .finder-chip')?.getBoundingClientRect().left ?? -1)`);
  const pillBox = () => run(`const r = document.querySelector('.topbar-tools').getBoundingClientRect(); return JSON.stringify([Math.round(r.right), Math.round(r.top), Math.round(r.height)])`);
  const before = { search: await searchLeft(), pill: await pillBox() };
  await click(`document.querySelector('.topbar-tools .tool-qr')`);
  await sleep(700);
  check('el QR abre la tarjeta en el mismo sitio: crece desde la píldora y lo de su izquierda se corre', await run(`const c = ${toolsCard}.getBoundingClientRect(); const p = document.querySelector('.topbar-tools').getBoundingClientRect(); return ${toolsCard}.classList.contains('open') && Math.abs(c.right - p.right) < 2 && Math.abs(c.top - p.top) < 2 && c.width >= 340 && c.height > 300 && ${toolsCard}.querySelector('.tools-title').textContent === 'Conectar dispositivos' && document.querySelector('.tool-qr').getAttribute('aria-expanded') === 'true' && !document.querySelector('.modal')`)
    && (await searchLeft()) < before.search && (await pillBox()) === before.pill, `${before.search} → ${await searchLeft()}`);
  check('"Dispositivos" muestra un solo QR y ya no el PIN (fase 35: cada persona el suyo, en Ajustes → Usuarios)', await run(`return document.querySelectorAll('.tools-card .qr').length === 1 && !${toolsCard}.querySelector('input') && ${toolsCard}.textContent.includes('Ajustes → Usuarios')`));
  await click(`document.querySelector('.topbar-tools .tool-wifi')`);
  await sleep(500);
  check('con la tarjeta abierta, el wifi cambia lo que dice sin cerrarla', await run(`return ${toolsCard}.classList.contains('open') && ${toolsCard}.querySelector('.tools-title').textContent === 'Conexión por internet' && !${toolsCard}.querySelector('.qr') && document.querySelector('.tool-wifi').getAttribute('aria-expanded') === 'true' && document.querySelector('.tool-qr').getAttribute('aria-expanded') === 'false'`));
  await click(`document.querySelector('.topbar-tools .tool-wifi')`);
  await sleep(500);
  check('pulsar otra vez el mismo botón la cierra, y todo vuelve a su lugar', await run(`return !${toolsCard}.classList.contains('open') && !${toolsCard}.getAttribute('style') && ${toolsCard}.querySelector('.tools-panel').childElementCount === 0`) && (await searchLeft()) === before.search);
  await click(`document.querySelector('.topbar-tools .tool-qr')`);
  await sleep(600);
  await run(`document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
  await sleep(500);
  check('Esc la cierra (y no cierra el cajón)', await run(`return !${toolsCard}.classList.contains('open') && !document.querySelector('.drawer').hidden`));
  await click(`document.querySelector('.topbar-tools .tool-qr')`);
  await sleep(600);
  await run(`document.querySelector('.scene-bg').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))`);
  await sleep(500);
  check('tocar fuera la cierra', await run(`return !${toolsCard}.classList.contains('open')`));
  await click(`document.querySelector('.topbar-tools .tool-qr')`);
  await sleep(600);
  await run(`${toolsCard}.dispatchEvent(new PointerEvent('pointerleave', { pointerType: 'mouse' }))`);
  await sleep(1400);
  const stillOpen = await run(`return ${toolsCard}.classList.contains('open')`);
  await sleep(1200);
  check('con el ratón fuera, sigue abierta un momento y a los 2 s se cierra sola', stillOpen && await run(`return !${toolsCard}.classList.contains('open')`));

  // ---- Usuarios (fase 35): Ajustes → Usuarios, del administrador (el equipo principal entra como él) ----
  await goTo('ajustes');
  await sleep(400);
  const users = () => run(`return [...document.querySelectorAll('.user-row')].map(r => r.querySelector('strong').textContent + ': ' + r.querySelector('small').textContent).join(' | ')`);
  const userButton = (label) => click(`document.querySelector(${JSON.stringify(`.user-row [aria-label="${label}"]`)})`);
  const addUser = () => click(`[...document.querySelectorAll('.settings .btn')].find(b => b.textContent.includes('Añadir usuario'))`);
  const userField = (i, value) => run(`const f = document.querySelectorAll('.modal .user-field input')[${i}]; f.value = ${JSON.stringify(value)}; f.dispatchEvent(new Event('input')); return f.value`);
  const userCheck = (label) => click(`[...document.querySelectorAll('.modal .user-form label')].find(l => l.textContent.startsWith(${JSON.stringify(label)})).querySelector('input')`);
  check('Ajustes trae «Usuarios» con el administrador, marcado «(tú)», que no puede quitarse a sí mismo', (await users()) === 'Administrador (tú): Administrador · todas las funciones'
    && await run(`return document.querySelector('.user-row [aria-label="Quitar a Administrador"]').disabled`), await users());
  await addUser();
  await sleep(300);
  check('«Añadir usuario» pide nombre y PIN, y el PIN solo admite 4 números', (await userField(1, '12a345')) === '1234' && await run(`return document.querySelectorAll('.modal .user-field').length === 2`));
  await userField(0, 'Rut');
  await userField(1, '2468');
  await userCheck('Administrador');
  check('marcado como administrador, tiene todas las funciones', await run(`return [...document.querySelectorAll('.modal .user-functions input')].every(i => i.checked && i.disabled)`));
  await userCheck('Administrador');
  for (const f of ['Alabanza', 'Orador completo']) await userCheck(f);
  await modalButton('Guardar');
  await sleep(600);
  check('lo crea con sus funciones', (await users()).includes('Rut: Control total · Orador sencillo') && (await text('#toast')) === 'Rut ya puede entrar con su nombre y su PIN.', await users());
  await addUser();
  await sleep(300);
  await userField(0, 'rut');
  await userField(1, '1111');
  expectError('Ya hay un usuario que se llama');
  await modalButton('Guardar');
  await sleep(500);
  check('no deja dos con el mismo nombre (sin contar mayúsculas)', (await text('#toast')).startsWith('Ya hay un usuario que se llama «rut»') && await run(`return Boolean(document.querySelector('.modal .user-form'))`));
  await modalButton('Cancelar');
  await userButton('Cambiar a Rut');
  await sleep(300);
  await userCheck('Orador completo');
  await modalButton('Guardar');
  await sleep(600);
  check('«Cambiar» le da otra función (sin pedir su PIN)', (await users()).includes('Rut: Control total · Orador completo · Orador sencillo') && (await text('#toast')) === 'Cambios guardados.', await users());
  await userButton('Cambiar el PIN de Rut');
  await sleep(300);
  await userField(0, '13');
  expectError('El PIN debe tener 4 números');
  await modalButton('Cambiar');
  await sleep(400);
  await userField(0, '1357');
  await modalButton('Cambiar');
  await sleep(600);
  check('el PIN se cambia: con menos de 4 números lo dice, y luego lo guarda', (await text('#toast')).startsWith('PIN cambiado. Rut tendrá que entrar de nuevo') && await run(`return !document.querySelector('.modal')`));
  await addUser();
  await sleep(300);
  await userField(0, 'Temporal');
  await userField(1, '0000');
  await modalButton('Guardar');
  await sleep(600);
  await userButton('Quitar a Temporal');
  await sleep(300);
  await modalButton('Quitar');
  await sleep(600);
  check('«Quitar» lo saca de la lista, tras preguntarlo', !(await users()).includes('Temporal') && (await text('#toast')) === 'Temporal ya no está en la lista.', await users());
  check('sin errores de JavaScript', !chrome.events.some((e) => e.method === 'Runtime.exceptionThrown'));
  await chrome.send('Page.navigate', { url: `${local}/orador` });
  await sleep(2200);
  check('el Orador no ofrece «Buscar en todo»', await run(`return !document.querySelector('.finder-chip')`));
  check('el servidor rechaza una edición desde esa función', (await run(`return await ${post('order.clear')}`)) === 403);
  check('esa función gobierna lo que está al aire, pero no instala programas', (await run(`return await ${post('projection.control', { pattern: 'blanco' })}`)) === 200 && (await live()).pattern === 'blanco' && (await run(`return await ${post('tools.install', { id: 'yt-dlp' })}`)) === 403);
  check('tampoco puede encender ni cambiar la conexión por internet', (await run(`return await ${post('internet.set', { on: true })}`)) === 403 && (await run(`return await ${post('internet.own', { token: '' })}`)) === 403);
  const psalm = await run(`const s = await (await fetch('/api/state')).json(); return s.order.items.find((i) => i.title.includes('Salmos 23')).id`);
  check('pero sí puede proyectar', (await run(`return await ${post('order.show', { id: psalm })}`)) === 200 && (await live()).ref === 'Salmos 23:1');

  console.log('\n1. Interfaz · Alabanza');
  // Una capa, puesta por quien puede: Alabanza solo la enciende y la apaga.
  await chrome.send('Page.navigate', { url: `${local}/control` });
  await sleep(1500);
  await run(`await ${post('layers.set', { n: 1, kind: 'clock', data: { type: 'hora' } })}`);
  await chrome.send('Page.navigate', { url: `${local}/alabanza` });
  await sleep(2200);
  const praise = `document.querySelector('.transport-bar .tb-volume')`;
  const praiseInView = () => run(`const r = ${praise}.getBoundingClientRect(); return r.height > 0 && r.top >= 0 && r.bottom <= innerHeight`);
  check('"Alabanza" trae Himnario, Medios, Orden y Biblia, sin Ajustes', await run(`return [...document.querySelectorAll('.dock-item[data-id]')].map(b => b.dataset.id).join() === 'himnario,medios,orden,biblia'`));
  check('fuera del control, la barra de arriba no lleva el botón del proyector, solo su estado', await run(`return !document.querySelector('.scene-power') && Boolean(document.querySelector('.scene-status .live-pill'))`));
  check('lleva el volumen de Manna a la vista aunque no suene nada', (await live()).kind === 'verses' && await praiseInView());
  await run(`const s = ${praise}.querySelector('input[type=range]'); s.value = 35; s.dispatchEvent(new Event('input'));`);
  await sleep(700);
  check('ese mando es el volumen general', await run(`return (await (await fetch('/api/state')).json()).live.volume === 0.35`));
  check('puede preparar el orden, pero no tocar los ajustes ni instalar programas', (await run(`return await ${post('order.addSection', { title: 'Alabanza' })}`)) === 200
    && (await run(`return await ${post('projection.styles', { fontSize: 50 })}`)) === 403 && (await run(`return await ${post('tools.install', { id: 'yt-dlp' })}`)) === 403);
  // «En vivo» de Alabanza (fase 45): el reproductor, con la lista de la sección.
  console.log('\n1. Interfaz · En vivo de Alabanza (celular, 390 px)');
  const praiseCall = (type, payload = {}) => run(`const r = await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prueba': '1' }, body: JSON.stringify(${JSON.stringify({ type, payload })}) }); return JSON.stringify((await r.json()).result ?? null)`).then(JSON.parse);
  await praiseCall('order.addSection', { title: 'Cantos de la prueba' });
  const songOne = (await praiseCall('order.add', { kind: 'song', data: { number: 1, track: 'vocal' } })).id;
  const songTwo = (await praiseCall('order.add', { kind: 'song', data: { number: 2, track: 'vocal' } })).id;
  await praiseCall('order.show', { id: songOne });
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await sleep(1800); // pasar del computador al celular vuelve a abrir la página
  const praiseShown = (selector) => `document.querySelector(${JSON.stringify(selector)})?.getClientRects().length > 0`;
  check('en el celular, su dock: En vivo, Himnario, Medios y Biblia', await until(praiseShown('.ev-screen.stage'), 12) && await run(`return [...document.querySelectorAll('.dock-item')].map((b) => b.textContent).join() === 'En vivo,Himnario,Medios,Biblia' && !document.querySelector('.scene-bg, .transport-bar, .queue, .story')`));
  check('un himno: Cantado o Pista, la letra, el avance, y el volumen y el transporte en una fila', await until(praiseShown('.ev-seekbox .ev-slider'), 10) && await run(`return ${praiseShown('.ev-seg')} && ${praiseShown('.ev-trans .ev-pause')} && ${praiseShown('.ev-volsteps')} && ${praiseShown('.ev-seekbox .ev-elapsed')} && document.querySelector('.ev-seekbox .ev-time').textContent.startsWith('−')`));
  const praiseRows = () => run(`return JSON.stringify([...document.querySelectorAll('.ev-row')].filter((r) => r.getClientRects().length).map((r) => r.querySelector('.ev-n').textContent + ' ' + r.querySelector('b').textContent))`).then(JSON.parse);
  const praiseNow = await praiseRows();
  check('la lista es la sección del canto al aire, y el número es el del himno', praiseNow.length === 2 && praiseNow[0] === `1 ${hymnTitle(1)}` && praiseNow[1] === `2 ${hymnTitle(2)}`, JSON.stringify(praiseNow));
  const volumeNow = () => run(`return (await (await fetch('/api/state')).json()).live.volume`);
  const volumeBefore = await volumeNow();
  await tapEl(`document.querySelector('.ev-volsteps [aria-label="Bajar el volumen"]')`);
  await sleep(300);
  check('el volumen va a pasos de 5 %, sin bola', Math.abs(await volumeNow() - (volumeBefore - 0.05)) < 0.001 && await run(`return !document.querySelector('.ev-vol .ev-ball')`));
  const clockPlaying = () => run(`return (await (await fetch('/api/state')).json()).live.state.clock.playing`);
  await tapEl(`document.querySelector('.ev-trans .ev-pause')`);
  await sleep(300);
  check('la pausa la da el transporte', await clockPlaying() === false);
  await tapEl(`document.querySelector('.ev-trans .ev-pause')`);
  await sleep(300);
  const chip = `document.querySelector('.ev-row[data-id="${songTwo}"] .ev-pista')`;
  check('el canto que viene dice con qué sonido saldrá', await run(`return ${chip}?.textContent === 'Cantado'`));
  await tapEl(chip);
  await sleep(400);
  check('y se cambia antes de que salga, sin ponerlo al aire', (await run(`return JSON.stringify((await (await fetch('/api/state')).json()).order.items.find((i) => i.id === ${JSON.stringify(songTwo)}).data.track)`)) === '"instrumental"' && await run(`return ${chip}?.textContent === 'Pista'`) && (await run(`return (await (await fetch('/api/state')).json()).projection.item.source.orderId`)) === songOne);
  await tapEl(`document.querySelector('.ev-row[data-id="${songTwo}"] .ev-row-main')`);
  check('tocar una fila la marca: su ▶ ocupa el sitio de la pista', await run(`const r = document.querySelector('.ev-row[data-id="${songTwo}"]'); return r.classList.contains('marked') && getComputedStyle(r.querySelector('.ev-play')).display !== 'none' && getComputedStyle(r.querySelector('.ev-pista')).display === 'none'`));
  await tapEl(`document.querySelector('.ev-row[data-id="${songTwo}"] .ev-play')`);
  await sleep(400);
  check('y el ▶ la pone al aire, con la pista elegida', await run(`const s = (await (await fetch('/api/state')).json()); return s.projection.item.source.orderId === ${JSON.stringify(songTwo)} && s.live.state.track === 'instrumental'`));
  await tapEl(`document.querySelector('.ev-back')`);
  await sleep(400);
  check('las capas son una pastilla que abre una hoja, donde se encienden y se apagan, sin poner ni quitar', await run(`return document.querySelector('.ev-chip-capas').textContent === '1 capa' && !document.querySelector('.ev-add')`), await run(`return document.querySelector('.ev-chip-capas').textContent + ' · ' + document.querySelectorAll('.ev-isle').length`));
  await tapEl(`document.querySelector('.ev-chip-capas')`);
  const isleVisible = () => run(`return (await (await fetch('/api/state')).json()).layers.slots[0].visible`);
  const isleWas = await isleVisible();
  await tapEl(`document.querySelector('.modal .ev-isle[data-n="1"]')`);
  await sleep(300);
  check('un toque en la hoja la cambia', await isleVisible() !== isleWas);
  await clickAt(10, 10);
  await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });
  await sleep(1800);
  await praiseCall('order.remove', { id: songOne });
  await praiseCall('order.remove', { id: songTwo });
  await run(`await ${post('projection.volume', { volume: 1 })}`);
  await chrome.send('Page.navigate', { url: `${local}/control` });
  await sleep(2000);
  await run(`await ${post('layers.clear', { n: 1 })}`);

  // ---- Versión nueva en GitHub ----
  console.log('\n1. Interfaz · Versión nueva');
  {
    await chrome.send('Page.navigate', { url: `${local}/control` });
    await sleep(1500);
    const fresh = `[...document.querySelectorAll('.update-bar')].find((b) => b.dataset.version)`;
    check('con la misma versión en GitHub no hay aviso', await run(`return !${fresh} || ${fresh}.hidden`));
    // «Buscar versión nueva» (Ajustes, «Acerca de»): pregunta ya, sin esperar a la hora.
    const lookNow = `[...document.querySelectorAll('.settings .btn')].find((b) => b.textContent.includes('Buscar versión nueva'))`;
    await goTo('ajustes');
    await sleep(500);
    await click(lookNow);
    check('«Buscar versión nueva» dice que es la más reciente', await until(`document.querySelector('#toast').textContent.startsWith('Tienes la versión más reciente')`, 10), await text('#toast'));
    githubVersion = '99.0.0';
    let shown = false;
    for (let i = 0; i < 20 && !shown; i += 1) {
      await sleep(300);
      shown = await run(`return Boolean(${fresh}) && !${fresh}.hidden`);
    }
    check('con una más nueva, sale el aviso con su versión y «Actualizar ahora»', shown && await run(`return ${fresh}.textContent.includes('Hay una versión nueva de Manna (99.0.0)') && [...${fresh}.querySelectorAll('.btn')].some((b) => b.textContent.includes('Actualizar ahora'))`));
    await click(`[...${fresh}.querySelectorAll('.btn')].find((b) => b.textContent.includes('Actualizar ahora'))`);
    await sleep(300);
    check('pide confirmación antes de abrir el instalador', await run(`return [...document.querySelectorAll('.modal')].some((m) => m.getAttribute('aria-label') === 'Actualizar Manna') && !${JSON.stringify(fs.existsSync(installerOpened))}`));
    await click(`[...document.querySelectorAll('.modal .btn.primary')].find((b) => b.textContent.includes('Actualizar ahora'))`);
    let opened = false;
    for (let i = 0; i < 20 && !opened; i += 1) {
      await sleep(200);
      opened = fs.existsSync(installerOpened);
    }
    check('«Actualizar ahora» abre el instalador', opened);
    await click(`${fresh}.querySelector('.icon-btn')`);
    await sleep(200);
    check('la × cierra el aviso (hasta la próxima versión)', await run(`return ${fresh}.hidden`));
    await click(lookNow);
    check('«Buscar versión nueva» lo encuentra y vuelve a sacar el aviso', await until(`document.querySelector('#toast').textContent === 'Hay una versión nueva de Manna: 99.0.0.' && !${fresh}.hidden`, 10), await text('#toast'));
    githubVersion = ownVersion;
  }
  }

  if (!QUICK && inGroup('control')) {
    // El grupo «control» no pasa por Medios: sube un video corto para escucharlo después desde otro dispositivo.
    if (HAS_FFMPEG) {
      const clip = sample('saludo corto.mp4', ['-f', 'lavfi', '-i', 'testsrc=size=320x180:rate=15:duration=3', '-f', 'lavfi', '-i', 'sine=frequency=262:duration=3', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-shortest']);
      const login = await fetch(`http://127.0.0.1:${PORT}/api/session`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ role: 'control' }) });
      const cookie = (login.headers.get('set-cookie') || '').split(';')[0];
      await fetch(`http://127.0.0.1:${PORT}/api/media/clips?name=${encodeURIComponent('Saludo corto')}&ext=.mp4&duration=3`, { method: 'POST', headers: { cookie }, body: fs.readFileSync(clip) });
    }
    // ================= 2. Paso a la dirección con nombre =================
    console.log('\n2. Paso automático a la dirección con nombre');
    await chrome.send('Page.navigate', { url: `${byIp}/` });
    await sleep(4000);
    check('entra por la IP y termina en el nombre', (await chrome.evaluate('location.origin')) === byName, await chrome.evaluate('location.origin'));

    // Por la dirección de la red, este Chrome es «otro dispositivo»: el Inicio pide el nombre (de una lista) y el PIN
    // de esa persona con su teclado (fase 35).
    console.log('\n2. Inicio, nombre y PIN desde otro dispositivo');
    const roleCard = (name) => `[...document.querySelectorAll('.role')].find(b => b.querySelector('strong').textContent === ${JSON.stringify(name)})`;
    check('el Inicio enseña cada función en una tarjeta con su icono, y las de control dicen «Pide PIN»', await run(`const cards = [...document.querySelectorAll('.role')]; return cards.length === 5 && cards.every(c => c.querySelector('.role-icon svg')) && ${roleCard('Orador sencillo')}.querySelector('.tag').textContent === 'Pide PIN' && ${roleCard('Pantalla de proyección')}.querySelector('.tag').textContent === 'Sin PIN'`));
    const pinKey = (label) => click(`[...document.querySelectorAll('.pin-keys button')].find(b => b.getAttribute('aria-label') === ${JSON.stringify(label)})`);
    await click(roleCard('Orador sencillo'));
    await sleep(300);
    check('al elegir la función salen los nombres de quienes pueden usarla', await run(`return [...document.querySelectorAll('.modal .person .name')].map(n => n.textContent).join() === 'Administrador,Rut' && !document.querySelector('.pin-pad')`));
    await chrome.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', windowsVirtualKeyCode: 27 });
    await sleep(300);
    check('la lista de nombres se cierra con Esc', await run(`return !document.querySelector('.modal')`));
    await click(roleCard('Orador sencillo'));
    await sleep(300);
    await click(`[...document.querySelectorAll('.modal .person')].find(b => b.textContent.endsWith('Rut'))`);
    await sleep(300);
    check('tocar tu nombre abre el teclado del PIN, a tu nombre', await run(`return document.querySelector('.pin-pad p').textContent.startsWith('Rut, escribe tu PIN') && document.querySelectorAll('.modal').length === 1`));
    for (const k of ['1', '2', 'Borrar']) await pinKey(k);
    check('el teclado tiene cuatro puntos, marca cada cifra y borra la última', await run(`return document.querySelectorAll('.pin-dots span').length === 4 && document.querySelectorAll('.pin-dots span.on').length === 1`));
    await pinKey('Borrar');
    const realPin = '1357'; // el que le puso Ajustes → Usuarios (paso 1)
    const wrongPin = '1111';
    for (const k of wrongPin) await pinKey(k);
    await sleep(600);
    check('al teclear la cuarta cifra entra solo: un PIN equivocado lo dice, pone los puntos en rojo y vacía el teclado', await run(`const p = document.querySelector('.pin-pad'); return p.classList.contains('wrong') && p.querySelector('.pin-error').textContent === 'PIN incorrecto.' && !document.querySelector('.pin-dots span.on')`));
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
    await sleep(300);
    check('en 375 px el teclado cabe entero, con teclas grandes', await run(`const m = document.querySelector('.modal').getBoundingClientRect(); return m.left >= 0 && m.right <= innerWidth && m.top >= 0 && m.bottom <= innerHeight && [...document.querySelectorAll('.pin-keys button')].every(b => b.offsetHeight >= 44 && b.offsetWidth >= 44)`));
    for (const k of realPin) await pinKey(k);
    await sleep(1500);
    check('con el PIN bueno entra en la función elegida', (await chrome.evaluate('location.pathname')) === '/orador-sencillo');
    await chrome.send('Page.navigate', { url: `${byName}/` });
    await sleep(1500);
    check('el Inicio dice quién entró, y sus otras funciones ya no piden PIN', await run(`return document.querySelector('#who').textContent.startsWith('Entraste como Rut') && ${roleCard('Control total')}.querySelector('.tag').textContent === 'Sin PIN' && ${roleCard('Alabanza')}.querySelector('.tag').textContent === 'Pide PIN'`));

    // Desde otro dispositivo (Control total, en el celular): escuchar antes de añadir, solo en este dispositivo.
    // En el equipo principal estos botones no salen.
    console.log('\n2. Escuchar en otro dispositivo');
    await click(roleCard('Control total'));
    await sleep(2500);
    check('cambia de función sin volver a escribir el PIN, y sin Ajustes ni wifi (no es administrador)', (await chrome.evaluate('location.pathname')) === '/control'
      && await run(`return !document.querySelector('.ws[data-module=ajustes]') && document.querySelector('.ev-top .brand-mark')?.tagName === 'SPAN' && !document.querySelector('.tool-wifi')`));
    check('el servidor tampoco le deja lo del administrador', (await run(`return await ${post('projection.styles', { fontSize: 50 })}`)) === 403 && (await run(`return await ${post('users.create', { name: 'Otro', pin: '9999', functions: ['orden'] })}`)) === 403);
    await run(`return await ${post('projection.show', { kind: 'song', data: { number: 9, track: 'vocal' } })}`);
    await sleep(1500);
    // «Escuchar aquí» se quitó (2026-10-16: en un celular de verdad se oía a saltos). La proyección de fondo de otro
    // dispositivo muestra la imagen de lo que suena, sin reproducirlo.
    check('en otro dispositivo no hay «Escuchar aquí», y la proyección de fondo no reproduce el himno al aire', await run(`const a = document.querySelector('.scene-screen video'); return !document.querySelector('.listen-btn') && (!a || a.paused || a.muted)`));
    await goTo('himnario');
    await sleep(1200);
    await click(`document.querySelector('.ws[data-module=himnario] .hymn[data-n="3"]')`);
    await sleep(400);
    await tapEl(`document.querySelector('.hymn-listen')`);
    await sleep(1200);
    const pv = () => run(`const b = document.querySelector('.preview-bar'); const a = b.querySelector('audio'); return JSON.stringify({ shown: !b.hidden && b.getClientRects().length > 0, title: b.querySelector('strong').textContent, src: a.getAttribute('src'), paused: a.paused })`).then(JSON.parse);
    let heardBefore = await pv();
    check('en el Himnario, «Escuchar» lo oye solo aquí, en una barra arriba, sin proyectarlo', heardBefore.shown && heardBefore.title.startsWith('3 · ') && /\/himnos\/003/.test(heardBefore.src || '') && heardBefore.paused === false
      && (await run(`return (await (await fetch('/api/state')).json()).projection.item.number`)) === 9, JSON.stringify(heardBefore));
    await tapEl(`document.querySelector('.preview-bar .pv-close')`);
    await sleep(300);
    check('su × la cierra y deja de sonar', !(await pv()).shown && (await pv()).src === null);
    // En Medios, un video ya convertido se puede escuchar aquí.
    await goTo('medios');
    await sleep(800);
    if (HAS_FFMPEG) {
    const clipUrl = await run(`const v = (await (await fetch('/api/state')).json()).media.videos.find((c) => c.url); if (!v) return ''; document.querySelector(\`.media-list[data-panel=videos] .media-card[data-id="\${v.id}"] .media-pick\`).click(); return v.url`);
    await sleep(400);
    await tapEl(`document.querySelector('.media-bar[data-panel=videos] .media-listen')`);
    await sleep(1000);
    heardBefore = await pv();
    check('en Medios, «Escuchar» oye aquí el video elegido', Boolean(clipUrl) && heardBefore.shown && heardBefore.src === clipUrl, JSON.stringify({ clipUrl, heardBefore }));
    }
    // En el orden del culto, un himno se puede escuchar desde su elemento.
    await run(`return await ${post('order.add', { kind: 'song', data: { number: 5, track: 'vocal' } })}`);
    await goTo('orden');
    await sleep(1000);
    // Es su orden (el de Rut), con el himno solo: el cajón ya lo abre, y otro toque lo recogería.
    await run(`const r = [...document.querySelectorAll('.olist .orow')].find((x) => x.textContent.includes(${JSON.stringify(hymnTitle(5))})); if (r.getAttribute('aria-expanded') !== 'true') r.click();`);
    await sleep(800);
    await tapEl(`document.querySelector('.odetail [aria-label="Escuchar en este dispositivo"]')`);
    await sleep(1200);
    heardBefore = await pv();
    check('en el Orden, el elemento de un himno se puede escuchar aquí antes de pasarlo', heardBefore.shown && /\/himnos\/005/.test(heardBefore.src || ''), JSON.stringify(heardBefore));
    await run(`document.querySelector('.drawer-actions [aria-label="Cerrar el cajón"]').click()`);
    await sleep(300);
    check('al cerrar el cajón, la escucha se detiene', !(await pv()).shown);
    // Se sale del control (aceptando el «¿Salir del sitio?») para que lo siguiente empiece sin ventanas abiertas.
    chrome.acceptDialogs = true;
    await chrome.send('Page.navigate', { url: `${byName}/` });
    await sleep(1500);
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: 1360, height: 800, deviceScaleFactor: 1, mobile: false });

    // ================= 3. Confirmación al salir =================
    console.log('\n3. Confirmación al salir del control');
    chrome.acceptDialogs = false;
    await chrome.send('Page.navigate', { url: `${local}/control#biblia` });
    await sleep(2500);
    for (const t of ['mousePressed', 'mouseReleased']) await chrome.send('Input.dispatchMouseEvent', { type: t, x: 700, y: 400, button: 'left', clickCount: 1 });
    await sleep(300);
    const asked = () => chrome.events.some((e) => e.method === 'Page.javascriptDialogOpening');
    harvest();
    chrome.events.length = 0;
    chrome.send('Page.navigate', { url: 'about:blank' });
    await sleep(1000);
    check('pide confirmación al salir tras haber hecho un clic', asked());
    await chrome.send('Page.handleJavaScriptDialog', { accept: false });
    await sleep(500);
    harvest();
    chrome.events.length = 0;
    await click(`document.querySelector('.topbar .brand-switch')`);
    await sleep(1200);
    check('"cambiar de función" no pide confirmación', !asked() && (await chrome.evaluate('location.pathname')) === '/');

  }

  if (!QUICK && inGroup('red')) {
    // ================= 4. Cambio de IP =================
    console.log('\n4. Cambio de IP del equipo principal (IP vieja: 127.0.0.1, IP nueva: la de la red)');
    await stopServer(server);
    server = await startServer('127.0.0.1');
    // Chrome nuevo: el anterior recordaría durante un minuto la dirección del paso 2.
    harvest();
    chrome.close();
    chrome = await startChrome();
    await instrument();
    await sleep(3000);
    await chrome.send('Page.navigate', { url: `${byName}/control#biblia` });
    await sleep(3000);
    await chrome.evaluate('window.__marca = true');
    const shown = await run(`return await ${post('projection.show', { kind: 'verses', data: { versionId: VERSION, ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } } })}`);
    check('conectado por el nombre y proyectando', shown === 200 && await chrome.evaluate('!document.body.classList.contains("offline")'));

    await stopServer(server);
    server = await startServer(ip);
    const t0 = Date.now();
    await sleep(4000);
    check('avisa de la desconexión', await chrome.evaluate('!document.querySelector(".offline-bar").hidden'));
    let seconds = null;
    for (let i = 0; i < 60 && seconds === null; i += 1) {
      await sleep(2500);
      if (await chrome.evaluate('!document.body.classList.contains("offline")')) seconds = Math.round((Date.now() - t0) / 1000);
    }
    check('reconecta sola por el mismo nombre', seconds !== null, seconds === null ? 'no en 150 s' : `${seconds} s`);
    check('sin recargar la página', await chrome.evaluate('window.__marca === true'));
    check('recupera lo que estaba en pantalla', /Salmos 23:1/.test(await text('.scene-caption')));
    check('acepta órdenes sin volver a pedir el PIN', (await run(`return await ${post('projection.mode', { mode: 'black' })}`)) === 200);

    // ================= 5. Un solo Manna a la vez (fase 21) =================
    // Otro Manna con el mismo nombre en la red y otros datos se abre en el puerto siguiente: no funciona y lo dice.
    console.log('\n5. Un solo Manna a la vez');
    await stopServer(server);
    server = await startServer(null);
    await sleep(3000);
    const twin = await startServer(null, { MANNA_DATA: path.join(tmp, 'gemelo') });
    const twinUrl = `http://localhost:${PORT + 1}`;
    let twinUp = false;
    for (let i = 0; i < 60 && !twinUp; i += 1) {
      await sleep(250);
      twinUp = await fetch(`${twinUrl}/api/ping`).then(() => true, () => false);
    }
    // Lo que la pantalla pida sola al abrirse, el segundo lo rechaza.
    expectError('otro en la red');
    await chrome.send('Page.navigate', { url: `${twinUrl}/control` });
    await sleep(3000);
    const notice = `document.querySelector('.blocked')`;
    check('el segundo Manna lo dice en toda la pantalla, con dónde está el otro', await run(`return Boolean(${notice}) && ${notice}.textContent.includes('Ya hay otro Manna funcionando') && ${notice}.textContent.includes('127.0.0.1:${PORT}')`));
    check('y no acepta órdenes', (await run(`return await ${post('projection.mode', { mode: 'black' })}`)) === 409);
    await click(`[...${notice}.querySelectorAll('.btn')].find((b) => b.textContent === 'Volver a comprobar')`);
    await sleep(2000);
    check('«Volver a comprobar», con el otro abierto, lo deja como estaba', await run(`return Boolean(${notice})`));
    await click(`[...${notice}.querySelectorAll('.btn')].find((b) => b.textContent === 'Apagar este Manna')`);
    let twinClosed = false;
    for (let i = 0; i < 40 && !twinClosed; i += 1) {
      await sleep(250);
      twinClosed = twin.proceso.exitCode !== null || twin.proceso.signalCode !== null;
    }
    check('«Apagar este Manna» lo cierra, y el primero sigue funcionando', twinClosed && (await fetch(`${local}/api/ping`).then((res) => res.ok, () => false)));
    await chrome.send('Page.navigate', { url: `${local}/control` });
    await sleep(2000);
  }

  // ---- Grupo «red»: la nube (fase 36) ----
  // Otro servidor, en modo nube y con su clave de alta: el primer administrador (con su PIN, decisión 64), un usuario
  // nuevo y preparar el culto con el PIN de ese usuario, sin proyección.
  if (inGroup('red')) {
    console.log('\n6. La nube: administrar y preparar el culto');
    // El Chrome del paso 4 es otro: que también acepte el «¿Salir del sitio?» (tras un toque de verdad, como «Escuchar»).
    chrome.acceptDialogs = true;
    const cloudPort = PORT + 2;
    // Su himnario y sus biblias, en un R2 de mentira con los de la prueba (la nube los copia al arrancar).
    const r2dir = path.join(tmp, 'r2');
    fs.cpSync(hymnal.dir, path.join(r2dir, 'Himnario'), { recursive: true });
    fs.cpSync(bibles, path.join(r2dir, 'Biblias'), { recursive: true });
    const fakeR2 = await startFakeR2(r2dir);
    const startCloud = () => startServer(null, { MANNA_NUBE: '1', MANNA_CLAVE_ALTA: 'clave-de-alta-de-prueba', MANNA_CLAVE_SUPER: 'clave-super-de-prueba', PORT: String(cloudPort), MANNA_DATA: path.join(tmp, 'nube'), ...fakeR2.env });
    let cloudServer = await startCloud();
    // Por 127.0.0.1: la cookie de la sesión va por nombre de equipo, y así no pisa la del equipo de la iglesia (localhost).
    const cloud = `http://127.0.0.1:${cloudPort}`;
    try {
      let cloudUp = false;
      for (let i = 0; i < 60 && !cloudUp; i += 1) {
        await sleep(250);
        cloudUp = await fetch(`${cloud}/api/ping`).then((res) => res.ok, () => false);
      }
      const roleCard = (name) => click(`[...document.querySelectorAll('#roles .role')].find((b) => b.textContent.includes(${JSON.stringify(name)}))`);
      const formField = (label, value) => run(`const l = [...document.querySelectorAll('.modal .login-field')].find((f) => f.textContent.startsWith(${JSON.stringify(label)})); const i = l.querySelector('input'); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event('input'));`);
      const submit = () => click(`document.querySelector('.modal .login-form button[type=submit]')`);
      const switchUser = async (role) => {
        await chrome.send('Page.navigate', { url: `${cloud}/` });
        await sleep(1500);
        await click(`document.querySelector('#who button')`);
        await roleCard(role);
        await sleep(400);
      };
      await chrome.send('Page.navigate', { url: `${cloud}/` });
      await sleep(1500);
      check('en la nube, la portada ofrece solo preparar el culto y administrar (y, en un computador, instalar Manna)', (await run(`return [...document.querySelectorAll('#roles .role:not(.install-role) strong')].map((s) => s.textContent).join()`)) === 'Preparar el culto,Administrar la iglesia');
      await roleCard('Administrar la iglesia');
      await sleep(400);
      await formField('Clave de alta', 'otra');
      await formField('Tu nombre', 'Ana');
      await formField('Tu PIN', '1234');
      await submit();
      await sleep(600);
      check('la primera vez pide la clave de alta, y una equivocada no sirve', (await text('.modal .pin-error')) === 'La clave de alta no es esa.');
      await formField('Clave de alta', 'clave-de-alta-de-prueba');
      await submit();
      check('con la buena crea el administrador y entra en «Administrar la iglesia»', await until(`location.pathname === '/administrar' && document.querySelector('.user-row strong')?.textContent === 'Ana (tú)'`, 25));
      await click(`[...document.querySelectorAll('.admin-users .btn')].find((b) => b.textContent.includes('Añadir usuario'))`);
      await sleep(300);
      await run(`const f = document.querySelectorAll('.modal .user-field input'); f[0].value = 'Beto'; f[1].value = '4321'; for (const i of f) i.dispatchEvent(new Event('input'));`);
      await modalButton('Guardar');
      await sleep(600);
      check('y crea un usuario', (await run(`return [...document.querySelectorAll('.user-row strong')].map((s) => s.textContent).join()`)) === 'Ana (tú),Beto');

      await switchUser('Administrar la iglesia');
      check('para administrar, solo salen los administradores', (await run(`return [...document.querySelectorAll('.modal .person .name')].map((s) => s.textContent).join()`)) === 'Ana');
      await click(`document.querySelector('.modal .person')`);
      await sleep(300);
      for (const digit of '1234') await click(`document.querySelector('.pin-keys button[aria-label="${digit}"]')`);
      check('y entran con su PIN, el mismo de preparar el culto', await until(`location.pathname === '/administrar'`, 25));

      await switchUser('Preparar el culto');
      await click(`[...document.querySelectorAll('.modal .person')].find((p) => p.textContent.includes('Beto'))`);
      await sleep(300);
      for (const digit of '4321') await click(`document.querySelector('.pin-keys button[aria-label="${digit}"]')`);
      check('preparar el culto: cualquier usuario, con su PIN', await until(`location.pathname === '/preparacion' && document.querySelector('.dock-item')`, 25));
      check('cinco pestañas, sin escenario ni «Proyectar»', (await run(`return [...document.querySelectorAll('.dock-item')].map((b) => b.dataset.id).join()`)) === 'orden,biblia,himnario,medios,textos'
        && await run(`return !document.querySelector('.topbar, .scene-bg') && ![...document.querySelectorAll('button')].some((b) => b.textContent.includes('Proyectar'))`));
      await goTo('medios');
      await sleep(400);
      // Una foto desde casa (decisión 64): se sube a la nube, se añade al orden y la bajará el equipo de la iglesia.
      const photo = path.join(tmp, 'foto de casa.png');
      fs.writeFileSync(photo, examplePoster(800, 450));
      await chooseFiles(MEDIA_FILES, [photo]);
      check('Medios de la nube sube una foto desde casa', await until(`[...document.querySelectorAll('.modal .up-row small')].every((s) => s.textContent.startsWith('Lista')) && document.querySelector('.modal .btn.primary:not(:disabled)')`, 25));
      await click(`document.querySelector('.modal .btn.primary')`);
      check('y queda en su biblioteca', await until(`!document.querySelector('.modal') && document.querySelector('.ws[data-module=medios] .media-card')`, 25));
      await click(`document.querySelector('.ws[data-module=medios] .media-card .media-pick')`);
      await sleep(400);
      check('con «Añadir al orden» como acción principal, sin «Proyectar»', await run(`const bar = document.querySelector('.ws[data-module=medios] .media-bar:not([hidden])'); return bar.querySelector('.btn.primary').textContent.includes('Añadir al orden') && !bar.textContent.includes('Proyectar')`));
      await click(`document.querySelector('.ws[data-module=medios] .media-bar:not([hidden]) .btn.primary')`);
      check('y la añade al orden', await until(`document.querySelector('#toast')?.textContent.startsWith('«foto de casa» añadida al orden')`, 15));
      // Un Keynote desde casa se traduce aquí y lo convierte la iglesia: el orden lo dice, sin pedir miniaturas que no existen.
      const homeKey = path.join(tmp, 'keynote de casa.key');
      fs.writeFileSync(homeKey, makeKey([{ items: [{ type: 'text', x: 50, y: 50, w: 600, h: 100, text: 'Desde casa' }] }, { items: [] }]));
      await chooseFiles(MEDIA_FILES, [homeKey]);
      await sleep(600);
      await modalButton('Subir');
      check('un Keynote se sube desde casa y queda para la iglesia', await until(`(await (await fetch('/api/state')).json()).slides.decks.some(d => d.name === 'keynote de casa' && d.status === 'church' && d.source === 'keynote')`, 20));
      await sleep(400);
      const homeDeck = await run(`return (await (await fetch('/api/state')).json()).slides.decks.find(d => d.name === 'keynote de casa').id`);
      const homeRow = await run(`return (await (await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prueba': '1' }, body: JSON.stringify({ type: 'order.add', payload: { kind: 'slides', data: { id: ${JSON.stringify(homeDeck)} } } }) })).json()).result.id`);
      await goTo('orden');
      await sleep(400);
      await click(`document.querySelector('.ws[data-module=orden] .orow[data-id="${homeRow}"]')`);
      check('y el orden dice que se convierte en la iglesia, sin pedir sus miniaturas', await until(`document.querySelector('.ws[data-module=orden]').textContent.includes('Se convierte en el equipo de la iglesia') && !document.querySelector('.ws[data-module=orden] .slides')`, 10), await text('.ws[data-module=orden]'));
      await run(`await ${post('order.remove', { id: homeRow })}; return await ${post('slides.remove', { id: homeDeck })}`);
      await goTo('medios');
      await sleep(400);
      await run(`const i = document.querySelector('.ws[data-module=medios] .yt-add input'); i.value = 'Canto de entrada: https://youtu.be/dQw4w9WgXcQ'; i.dispatchEvent(new Event('input'));`);
      await click(`document.querySelector('.ws[data-module=medios] .yt-add button[type=submit]')`);
      await sleep(700);
      check('Medios añade al orden un video de YouTube por su enlace', (await text('#toast')).startsWith('«Canto de entrada» añadido al orden del culto'));
      await goTo('himnario');
      check('el himnario de la nube lleva su nota de uso', await until(`document.querySelector('.ws[data-module=himnario] .hymn-note')?.textContent.includes('no comercial')`, 15));
      check('el himnario se lee y un himno se añade al orden', await until(`document.querySelector('.ws[data-module=himnario] .hymn')`, 25)
        && await run(`document.querySelector('.ws[data-module=himnario] .hymn').click(); await new Promise((r) => setTimeout(r, 400)); const b = [...document.querySelectorAll('.hymn-bar .btn')].find((x) => x.textContent.includes('Añadir')); b.click(); await new Promise((r) => setTimeout(r, 700)); return /^Himno \\d+ añadido al orden/.test(document.querySelector('#toast').textContent)`));
      // Con pista, aunque la nube no tenga ffmpeg: el equipo de la iglesia la sacará (decisión 64).
      check('y con pista, aunque aquí no se pueda oír', await run(`const p = document.querySelector('.hymn-bar [data-track=instrumental]'); if (p.disabled) return false; p.click(); await new Promise((r) => setTimeout(r, 200)); [...document.querySelectorAll('.hymn-bar .btn')].find((x) => x.textContent.includes('Añadir')).click(); await new Promise((r) => setTimeout(r, 700));
        const s = await (await fetch('/api/state')).json(); return document.querySelector('#toast').textContent.endsWith('(pista).') && s.orders.items.some((i) => i.kind === 'song' && i.data.track === 'instrumental')`));
      await tapEl(`document.querySelector('.hymn-bar .hymn-listen')`);
      check('un himno se escucha en el dispositivo, pedido a R2 con un enlace que caduca', await until(`document.querySelector('.preview-bar audio')?.currentTime > 0.5`, 25)
        && fakeR2.requests.some((r) => r.method === 'GET' && r.key.startsWith('Himnario/videos/') && r.signed), JSON.stringify(fakeR2.requests.slice(-3)));
      await tapEl(`document.querySelector('.preview-bar .pv-close')`);
      await goTo('orden');
      check('el orden los tiene, y desde aquí no se proyecta', await until(`[...document.querySelectorAll('.orow')].some((r) => r.textContent.includes('Canto de entrada'))`, 15)
        && (await run(`return await ${post('projection.show', { kind: 'testcard', data: {} })}`)) === 403);

      // ---- El equipo oficial (fase 37): el de este grupo se empareja con esta nube; luego otro pasa a ser el oficial ----
      console.log('\n6. La nube: emparejar el equipo oficial');
      const adminCode = async () => {
        await chrome.send('Page.navigate', { url: `${cloud}/administrar#equipo` });
        await until(`document.querySelector('.ws[data-module=equipo] .btn.primary')`, 25);
        await click(`document.querySelector('.ws[data-module=equipo] .btn.primary')`);
        await until(`document.querySelector('.modal .pair-code')`, 15);
        const value = await text('.modal .pair-code');
        await modalButton('Listo');
        return value;
      };
      // Desde la sesión de Beto: el PIN de Ana se comprueba (quien ya entró cambia de función sin escribirlo).
      await switchUser('Administrar la iglesia');
      await click(`document.querySelector('.modal .person')`);
      await sleep(300);
      for (const digit of '0000') await click(`document.querySelector('.pin-keys button[aria-label="${digit}"]')`);
      await sleep(600);
      check('a administrar, un PIN equivocado no entra', (await text('.modal .pin-error')) === 'PIN incorrecto.');
      for (const digit of '1234') await click(`document.querySelector('.pin-keys button[aria-label="${digit}"]')`);
      await until(`location.pathname === '/administrar'`, 25);
      const firstCode = await adminCode();
      check('«Administrar la iglesia» → Equipo da un código de 6 cifras para emparejar', /^\d{6}$/.test(firstCode));
      const cloudSection = `[...document.querySelectorAll('.settings .set')].find((s) => s.textContent.includes('Nube de la iglesia'))`;
      await chrome.send('Page.navigate', { url: `${local}/control#ajustes` });
      await until(cloudSection, 25);
      await run(`const s = ${cloudSection}; const [u, c] = s.querySelectorAll('.cloud-form input'); u.value = ${JSON.stringify(cloud)}; c.value = ${JSON.stringify(firstCode)}; s.querySelector('.cloud-form button[type=submit]').click();`);
      check('Ajustes → Nube empareja este equipo como el oficial', await until(`${cloudSection}.textContent.includes('Conectado')`, 25), await run(`return ${cloudSection}?.textContent`));
      // Cómo tiene el himnario (decisión 64): se elige ahí mismo.
      const hymnalChip = (mode) => `${cloudSection}?.querySelector('.cloud-hymnal [data-mode=${mode}]')`;
      await click(hymnalChip('nube'));
      check('y elige cómo tener el himnario de la nube', await until(`${hymnalChip('nube')}.getAttribute('aria-pressed') === 'true' && (await (await fetch('/api/state')).json()).cloud.hymnal === 'nube'`, 15));
      // Los usuarios (parte 3): los de la nube llegan al equipo, y ahí se ven pero no se cambian.
      const usersSection = `[...document.querySelectorAll('.settings .set')].find((s) => s.querySelector('h2')?.textContent === 'Usuarios')`;
      check('emparejado, Ajustes → Usuarios trae los de la nube y lleva a «Administrar la iglesia» para cambiarlos', await until(`[...${usersSection}.querySelectorAll('.user-row strong')].some((s) => s.textContent.startsWith('Beto'))`, 25)
        && await run(`const s = ${usersSection}; return s.querySelector('p.muted:not([hidden]) a')?.href.endsWith('/administrar') && ![...s.querySelectorAll('button')].some((b) => b.offsetParent && /Añadir usuario|Cambiar a/.test(b.textContent + (b.getAttribute('aria-label') || '')))`),
        await run(`return ${usersSection}?.textContent.slice(0, 300)`));
      // Los órdenes (parte 4): el de Beto, preparado en la nube, llega al equipo. Cambiado en los dos lados sin conexión
      // (la nube apagada mientras tanto), gana el último y el equipo lo avisa en el cajón Orden.
      const betoOrder = `(await (await fetch('/api/state')).json()).orders.list.find((o) => o.ownerName === 'Beto')`;
      check('el orden preparado en la nube llega al equipo de la iglesia', await until(betoOrder, 25));
      check('y la foto subida desde casa, con el mismo identificador que tiene en el orden', await until(`(await (await fetch('/api/state')).json()).media.images.some((i) => i.name === 'foto de casa')`, 40)
        && await run(`const s = await (await fetch('/api/state')).json(); const photo = s.media.images.find((i) => i.name === 'foto de casa'); return s.orders.list.length > 0 && Boolean(photo)`));
      // Y al revés: una imagen de la biblioteca de la iglesia sube a la nube con su miniatura, para añadirla desde casa.
      await run(`const c = document.createElement('canvas'); c.width = 64; c.height = 36; c.getContext('2d').fillRect(0, 0, 64, 36);
        const jpg = await new Promise((r) => c.toBlob(r, 'image/jpeg'));
        const { id } = await (await fetch('/api/media/images?name=Cartel%20de%20la%20iglesia', { method: 'POST', headers: { 'Content-Type': 'image/jpeg' }, body: jpg })).json();
        await fetch('/api/media/images/' + id + '/thumb', { method: 'POST', headers: { 'Content-Type': 'image/jpeg' }, body: jpg });`);
      const people = await (await fetch(`${cloud}/api/session`)).json();
      const login = await fetch(`${cloud}/api/session`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ role: 'preparacion', user: people.users.find((u) => u.name === 'Beto').id, pin: '4321' }) });
      const betoCookie = login.headers.get('set-cookie')?.split(';')[0] || '';
      let mirrored = null;
      for (let i = 0; i < 60 && !mirrored?.thumb; i += 1) {
        await sleep(500);
        mirrored = (await (await fetch(`${cloud}/api/state`, { headers: { cookie: betoCookie } })).json()).media?.images.find((x) => x.name === 'Cartel de la iglesia');
      }
      check('la biblioteca de la iglesia sube a la nube, con su miniatura, como «en la iglesia»', Boolean(mirrored?.atChurch && mirrored.thumb), JSON.stringify(mirrored));
      const betoId = await run(`return ${betoOrder}.id`);
      await stopServer(cloudServer);
      await run(`return await ${post('order.renameOrder', { id: betoId, name: 'Cambiado en la iglesia' })}`);
      await sleep(2500);
      const cloudOrders = path.join(tmp, 'nube', 'orden.json');
      const stored = JSON.parse(fs.readFileSync(cloudOrders, 'utf8'));
      Object.assign(stored.saved.find((o) => o.id === betoId), { name: 'Cambiado en la nube', updated: Date.now() + 1000 });
      fs.writeFileSync(cloudOrders, JSON.stringify(stored));
      cloudServer = await startCloud();
      await chrome.send('Page.navigate', { url: `${local}/control#orden` });
      const conflictNote = `[...document.querySelectorAll('.order-conflicts .order-note')].find((n) => n.textContent.includes('Cambiado en la nube'))`;
      check('cambiado en los dos lados sin conexión: gana el último y el cajón Orden lo avisa', await until(conflictNote, 50)
        && (await run(`return ${betoOrder}.name`)) === 'Cambiado en la nube', await run(`return document.querySelector('.order-conflicts')?.textContent || 'sin aviso'`));
      await click(`${conflictNote}.querySelector('.btn')`);
      check('«Entendido» cierra el aviso', await until(`!${conflictNote}`, 15));

      // Otro equipo (uno de mentira, con un código nuevo) pasa a ser el oficial: este se entera y queda bloqueado.
      // S55: «Administrar» → Equipo dice la versión del equipo de la iglesia, dicho así.
      await chrome.send('Page.navigate', { url: `${cloud}/administrar#equipo` });
      check('«Administrar la iglesia» → Equipo dice la versión del equipo de la iglesia', await until(`document.querySelector('.admin-version')?.textContent === ${JSON.stringify(`Versión del equipo de la iglesia: Manna ${ownVersion}.`)}`, 25),
        await run(`return document.querySelector('.admin-version')?.textContent || 'nada'`));
      const secondCode = await adminCode();
      const other = await fetch(`${cloud}/api/nube/emparejar`, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prueba': '1' }, body: JSON.stringify({ code: secondCode, id: 'f'.repeat(16), name: 'Equipo de prueba', confirm: true }) });
      check('la nube deja que otro equipo pase a ser el oficial', other.ok);
      await chrome.send('Page.navigate', { url: `${local}/control` });
      check('el equipo anterior queda bloqueado en todas sus pantallas', await until(`document.querySelector('.blocked')?.textContent.includes('ya no es el oficial') && document.querySelector('.blocked').textContent.includes('Equipo de prueba')`, 40),
        await run(`return document.querySelector('.blocked')?.textContent || 'sin aviso'`));
      check('y no acepta órdenes', (await run(`return await ${post('projection.mode', { mode: 'black' })}`)) === 409);
      const backCode = await adminCode();
      await chrome.send('Page.navigate', { url: `${local}/control` });
      await until(`document.querySelector('.blocked input')`, 40);
      await run(`const i = document.querySelector('.blocked input'); i.value = ${JSON.stringify(backCode)}; document.querySelector('.blocked button[type=submit]').click();`);
      check('con un código nuevo, vuelve a ser el equipo oficial y se pone en marcha', await until(`!document.querySelector('.blocked') && (await (await fetch('/api/state')).json()).cloud.status === 'on'`, 40),
        await run(`const s = await fetch('/api/state').then((r) => r.json(), () => null); return JSON.stringify({ aviso: document.querySelector('.blocked')?.textContent?.slice(0, 60), toast: document.querySelector('#toast')?.textContent, nube: s?.cloud, bloqueado: s?.system?.blocked })`));

      // Instalar el equipo principal desde la portada de la nube (decisión 64): el instalador se baja emparejado, y lo que
      // deja en los datos del equipo (aquí, a mano: no se instala nada) lo empareja al abrirse. La portada lo reconoce.
      console.log('\n6. La nube: instalar el equipo principal');
      await chrome.send('Page.navigate', { url: `${cloud}/` });
      const card = (title) => `[...document.querySelectorAll('#roles .install-role')].find((b) => b.textContent.includes(${JSON.stringify(title)}))`;
      check('en un computador, la portada de la nube ofrece instalar Manna en este equipo', await until(card('Instalar Manna en este equipo'), 15) && !(await run(`return ${card('Instalar Manna en este equipo')}.disabled`)));
      await click(card('Instalar Manna en este equipo'));
      check('primero avisa de cuál es hoy el equipo principal, y deja elegir el himnario', await until(`document.querySelector('.modal .install-warn')?.textContent.includes('es hoy el equipo principal')`, 15)
        && (await run(`return document.querySelectorAll('.modal .install-choice input').length`)) === 2);
      const downloads = path.join(tmp, 'descargas');
      fs.mkdirSync(downloads, { recursive: true });
      await chrome.send('Page.setDownloadBehavior', { behavior: 'allow', downloadPath: downloads });
      await click(`document.querySelector('.modal .install-choice input[value=completo]')`);
      await click(`[...document.querySelectorAll('.modal .btn.primary')].find((b) => b.textContent.includes('Descargar el instalador'))`);
      const saved = () => fs.readdirSync(downloads).find((f) => /^Instalar-Manna-.+-[a-f0-9]{12}\.(exe|pkg)$/.test(f));
      for (let i = 0; i < 60 && !saved(); i += 1) await sleep(250);
      check('baja el instalador, con la nube y un código de un solo uso en su nombre', Boolean(saved()) && fs.readFileSync(path.join(downloads, saved()), 'utf8') === 'instalador de prueba', fs.readdirSync(downloads).join(', '));
      const installCode = /-([a-f0-9]{12})\./.exec(saved() || '')?.[1];
      fs.writeFileSync(path.join(tmp, 'data', 'emparejar.json'), JSON.stringify({ url: cloud, code: installCode }));
      for (let i = 0; i < 40 && fs.existsSync(path.join(tmp, 'data', 'emparejar.json')); i += 1) await sleep(250);
      check('el equipo se empareja con él al abrirse, sin escribir códigos', !fs.existsSync(path.join(tmp, 'data', 'emparejar.json')));
      check('y la portada pasa a ofrecer «Abrir Manna», con «Instalar» deshabilitado', await until(`document.querySelector('.modal .install-after')?.textContent.startsWith('Listo')`, 25)
        && await run(`return ${card('Abrir Manna en este equipo')} && ${card('Instalar Manna en este equipo')}.disabled`));
      await chrome.send('Page.navigate', { url: `${local}/control#ajustes` });
      check('con el himnario elegido al bajar el instalador', await until(`${hymnalChip('completo')}?.getAttribute('aria-pressed') === 'true'`, 25));
      // Con una versión nueva en la nube, la portada ofrece actualizar. Con el equipo apagado, la nube recuerda la versión
      // que le dijo la última vez: aquí se le dice una vieja, con la clave del equipo.
      await stopServer(server);
      const token = JSON.parse(fs.readFileSync(path.join(tmp, 'data', 'nube.json'), 'utf8')).token;
      // También su dirección en la red de la iglesia (fase 37, parte 6): este navegador habla con la nube desde la misma
      // dirección, como si estuviera en esa red.
      await fetch(`${cloud}/api/nube/estado`, { headers: { authorization: `Bearer ${token}`, 'x-manna-version': '1.0.0', 'x-manna-lan': 'http://192.168.1.20:8000' } });
      await chrome.send('Page.navigate', { url: `${cloud}/` });
      check('con una versión nueva en la nube, la portada ofrece «Actualizar Manna» en lugar de «Instalar»', await until(`${card('Actualizar Manna en este equipo')}?.textContent.includes('este equipo tiene la 1.0.0') && !${card('Instalar Manna en este equipo')}`, 15));
      check('desde la red de la iglesia, ofrece entrar directo en el equipo, y no «Abrir Manna»', await until(`document.querySelector('#roles .church-role')?.getAttribute('href') === 'http://192.168.1.20:8000' && !${card('Abrir Manna en este equipo')}`, 15),
        await run(`return document.querySelector('#roles .church-role, #roles .church-note')?.outerHTML || 'nada'`));
      for (const f of fs.readdirSync(downloads)) fs.rmSync(path.join(downloads, f));
      await click(card('Actualizar Manna en este equipo'));
      const plain = () => fs.readdirSync(downloads).find((f) => /^Instalar-Manna-(Windows\.exe|Mac\.pkg)$/.test(f));
      for (let i = 0; i < 60 && !plain(); i += 1) await sleep(250);
      check('y baja el instalador de siempre, sin código: pone Manna al día sin volver a emparejarlo', Boolean(plain()) && fs.readFileSync(path.join(downloads, plain()), 'utf8') === 'instalador de prueba', fs.readdirSync(downloads).join(', '));
      await modalButton('Entendido');
      server = await startServer(null);
      for (let i = 0; i < 60 && !(await fetch(`${local}/api/ping`).then((res) => res.ok, () => false)); i += 1) await sleep(250);
      // La portada con el equipo de verdad, recién encendido: lo sabe por lo que él mismo le dice. Si tiene una dirección de
      // red local, ofrece entrar por ella; si no (aquí escucha solo en este equipo), dice que está encendido.
      const front = `document.querySelector('#roles .church-role, #roles .church-note')`;
      let entry = null;
      // Hasta que se vea lo que dice él (no la dirección de mentira de arriba).
      const real = (e) => e?.on && (e.href ? /^http:\/\/(10|172|192)\.[\d.]+:\d+$/.test(e.href) && e.href.endsWith(`:${PORT}`) && !e.open : true);
      for (let i = 0; i < 15 && !real(entry); i += 1) {
        if (i) await sleep(1000);
        await chrome.send('Page.navigate', { url: `${cloud}/` });
        await until(front, 15);
        entry = await run(`const a = document.querySelector('#roles .church-role'); return { href: a?.getAttribute('href') || null, on: Boolean(a) || ${front}?.textContent.includes('encendido'), open: Boolean(${card('Abrir Manna en este equipo')}) }`);
      }
      check('con el equipo encendido de verdad, la portada lo sabe', real(entry), JSON.stringify(entry));

      // El superadministrador (fase 39, decisión 64), en su propio servidor y por super.localhost (otro nombre: su sesión
      // no pisa las de la iglesia). Su iglesia es la nube de este paso.
      console.log('\n6. La nube: el superadministrador');
      const superPort = PORT + 6;
      // Google, para las copias en Drive (fase 38): uno de mentira en este equipo.
      const fakeGoogle = await startFakeGoogle();
      const superServer = await startServer(null, { MANNA_NUBE: '1', MANNA_SUPER: '1', MANNA_CLAVE_ALTA: 'alta-del-super', MANNA_CLAVE_SUPER: 'clave-super-de-prueba', PORT: String(superPort), MANNA_DATA: path.join(tmp, 'super'),
        GOOGLE_CLIENT_ID: 'cliente-de-prueba', GOOGLE_CLIENT_SECRET: 'secreto-de-prueba', MANNA_GOOGLE_PRUEBA: fakeGoogle.url });
      const sup = `http://super.localhost:${superPort}`;
      try {
        for (let i = 0; i < 60 && !(await fetch(`http://127.0.0.1:${superPort}/api/ping`).then((res) => res.ok, () => false)); i += 1) await sleep(250);
        await chrome.send('Page.navigate', { url: `${sup}/` });
        await sleep(1200);
        check('su sitio ofrece solo «Superadministrador», con contraseña', (await run(`return [...document.querySelectorAll('#roles .role')].map((r) => r.textContent).join()`)).includes('SuperadministradorLas iglesias')
          && await run(`return document.querySelectorAll('#roles .role').length === 1`));
        await roleCard('Superadministrador');
        await sleep(400);
        await formField('Clave de alta', 'alta-del-super');
        await formField('Tu nombre', 'Ángel');
        await formField('Tu contraseña', 'corta');
        await submit();
        await sleep(500);
        check('la primera vez crea su cuenta, con una contraseña de al menos 10 caracteres', (await text('.modal .pin-error')).includes('al menos 10'));
        await formField('Tu contraseña', 'la contraseña del super');
        await submit();
        check('y entra en su panel', await until(`location.pathname === '/superadmin' && document.querySelector('.ws[data-module=iglesias]')`, 25));
        await click(`[...document.querySelectorAll('.ws[data-module=iglesias] .btn')].find((b) => b.textContent.includes('Añadir iglesia'))`);
        await sleep(300);
        await run(`const i = document.querySelector('.modal input'); i.value = ${JSON.stringify(`127.0.0.1:${cloudPort}`)}; i.dispatchEvent(new Event('input'));`);
        await modalButton('Añadir');
        const row = `document.querySelector('.ws[data-module=iglesias] .super-row[data-host="127.0.0.1:${cloudPort}"]')`;
        check('añade una iglesia: su estado, su equipo principal y su uso', await until(`${row}?.textContent.includes('Activa') && ${row}.textContent.includes('equipo principal')`, 25), await run(`return ${row}?.textContent || 'sin fila'`));
        await click(`[...document.querySelectorAll('.ws[data-module=iglesias] .btn')].find((b) => b.textContent.includes('Actualizar'))`);
        await sleep(600);
        // Lo que puede usar: sin Textos, Himnario primero en Preparar el culto, 2 GB y 25 órdenes.
        await click(row);
        await until(`document.querySelector('.modal .super-edit')`, 15);
        await run(`document.querySelector('.modal .super-check[data-id=textos] input').click();
          document.querySelector('.modal .super-order[data-role=preparacion] [aria-label="Subir Himnario en Preparar el culto"]').click();
          const [space, limit] = document.querySelectorAll('.modal .super-edit input[type=number]'); space.value = '2'; limit.value = '25';`);
        await modalButton('Guardar');
        const church = () => fetch(`${cloud}/api/session`).then((r) => r.json()).then((s) => s.church);
        await sleep(800);
        const after = await church();
        check('apaga un módulo y ordena los de cada función en esa iglesia', after.off.includes('textos') && after.layout.preparacion.indexOf('himnario') < after.layout.preparacion.indexOf('biblia') && after.space === 2 * 1024 ** 3, JSON.stringify(after));
        await click(row);
        await until(`document.querySelector('.modal .super-edit')`, 15);
        await click(`[...document.querySelectorAll('.modal .btn')].find((b) => b.textContent.includes('Recuperar el acceso'))`);
        check('«Recuperar el acceso» da una clave de alta nueva para su administrador', await until(`/^[a-f0-9]{10}$/.test(document.querySelector('.modal .pair-code')?.textContent || '')`, 15)
          && (await fetch(`${cloud}/api/session`).then((r) => r.json())).alta === true);
        await modalButton('Listo');
        await modalButton('Cancelar');
        await sleep(300);
        // El espacio del plan: con su margen, lo que queda para repartir.
        await goTo('espacio');
        await run(`const [total, margin] = document.querySelectorAll('.super-plan input'); total.value = '50'; margin.value = '20';`);
        await click(`document.querySelector('.super-plan .btn.primary')`);
        check('«Espacio» reparte el plan con su margen', await until(`[...document.querySelectorAll('.super-space > div')].slice(0, 3).map((d) => d.textContent).join() === 'Para repartir40 GB,Repartido2,0 GB,Libre para repartir38 GB'`, 15),
          await run(`return [...document.querySelectorAll('.super-space > div')].map((d) => d.textContent).join()`));
        // Las copias en Google Drive (fase 38): conectar la cuenta, hacer una copia y volver a ella.
        await goTo('copias');
        const copies = `document.querySelector('.ws[data-module=copias]')`;
        await click(`[...${copies}.querySelectorAll('.btn')].find((b) => b.textContent.includes('Conectar Google Drive'))`);
        check('«Conectar Google Drive» pasa por Google y vuelve conectado', await until(`location.pathname === '/superadmin' && ${copies}?.textContent.includes('Google Drive conectado') && document.querySelector('#toast').textContent.includes('quedó conectado')`, 25));
        await click(`[...${copies}.querySelectorAll('.ws-head .btn')].find((b) => b.textContent.includes('Hacer una copia ahora'))`);
        const copyRow = `${copies}.querySelector('.super-row[data-host="127.0.0.1:${cloudPort}"]')`;
        check('«Hacer una copia ahora» guarda en Drive la de cada iglesia', await until(`${copyRow}?.textContent.includes('Última copia')`, 25) && [...fakeGoogle.files.values()].some((f) => /^\d{4}-\d{2}-\d{2}\.json$/.test(f.name)),
          await run(`return ${copyRow}?.textContent || 'sin fila'`));
        await click(`${copyRow}.querySelector('.btn')`);
        check('«Copias…» las lista por fecha', await until(`document.querySelectorAll('.modal .super-row').length === 1`, 15));
        await click(`document.querySelector('.modal .super-row .btn')`);
        await sleep(300);
        await modalButton('Continuar');
        await sleep(300);
        await modalButton('Volver a la copia');
        check('volver a una copia pregunta dos veces, y la iglesia vuelve a ella', await until(`document.querySelector('#toast').textContent.includes('volvió a la copia') && !document.querySelector('.modal')`, 25),
          await run(`return document.querySelector('#toast').textContent`));
        await fakeGoogle.stop();

        await goTo('iglesias');
        await click(row);
        await until(`document.querySelector('.modal .super-edit')`, 15);
        await click(`[...document.querySelectorAll('.modal .btn')].find((b) => b.textContent.includes('Quitar del panel'))`);
        check('y quita una iglesia del panel', await until(`!${row}`, 15));
      } finally {
        await stopServer(superServer);
      }
    } finally {
      await stopServer(cloudServer);
      await fakeR2.stop();
    }
  }

  // ---- Grupo «biblioteca»: el cierre ----
  if (inGroup('biblioteca')) {
  // ================= 5. Lo que cierra la sesión =================
  // Un Manna que "arrancó con el código de antes" (huella fingida): debe notarlo y decirlo.
  await stopServer(server);
  // De paso, sin ffmpeg: para ver cómo se comporta Medios en un equipo que no lo tiene.
  server = await startServer(null, { MANNA_HUELLA: 'de-antes', MANNA_REVISAR_CODIGO_MS: '300', MANNA_FALTA: 'ffmpeg,yt-dlp,powerpoint,cloudflared' });
  await sleep(3000);
  await chrome.send('Page.navigate', { url: `${local}/control?fin=${Date.now()}#orden` });
  await sleep(2500);

  // ---- Órdenes (fases 23 y 35): cada uno con nombre, dueño y fecha; el cajón los lleva por semanas ----
  console.log('\n5. Órdenes');
  {
    const ws = `document.querySelector('.ws[data-module=orden]')`;
    const sw = `${ws}.querySelector('.order-name')`;
    const note = `${ws}.querySelector('.order-note')`;
    const queueName = `document.querySelector('.queue-head .queue-name')`;
    const other = `document.querySelector('#otro').contentDocument`;
    const topModal = `[...document.querySelectorAll('.modal')].at(-1)`;
    const tab = (id) => click(`${ws}.querySelector('[data-view=${id}]')`);
    const rowOf = (name) => `[...${ws}.querySelectorAll('.order-saved')].find((r) => r.querySelector('strong').textContent === ${JSON.stringify(name)})`;
    const rowMenu = async (name, label) => { await click(`${rowOf(name)}.querySelector('[aria-label^="Opciones de"]')`); await sleep(300); await menuItem(label); await sleep(400); };
    const inTop = (label) => click(`[...${topModal}.querySelectorAll('.btn')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`);
    const field = (label, value) => run(`const i = ${topModal}.querySelector('input[aria-label=${label}]'); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event('input'));`);
    const stateNow = () => run(`const s = await (await fetch('/api/state')).json(); return JSON.stringify({ name: s.order.name, active: s.order.active, items: s.order.items.length, editing: s.orders.editing, list: s.orders.list.map((o) => o.name + ':' + o.count + ':' + o.date + (o.favorite ? ':★' : '')) })`).then(JSON.parse);
    const names = (expected) => run(`return ${queueName}.textContent === ${JSON.stringify(expected)} && ${other}.querySelector('.queue-head .queue-name').textContent === ${JSON.stringify(expected)}`);
    const day = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const today = day(new Date());
    // El nombre que propone «Nuevo orden»: el de quien lo crea y el de hoy («Orden Ana 25 de oct.», decisión 64).
    const proposal = `Orden ${await run(`return (await (await fetch('/api/session')).json()).user.name`)} ${new Date().getDate()} de ${['ene.', 'feb.', 'mar.', 'abr.', 'may.', 'jun.', 'jul.', 'ago.', 'sept.', 'oct.', 'nov.', 'dic.'][new Date().getMonth()]}`;
    // Uno en uso al empezar, para ver que lo nuevo no lo cambia.
    const first = await run(`const r = await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ type: 'order.create', payload: { name: 'Culto de la mañana' } }) }); return (await r.json()).result.id`);
    await run(`return await ${post('order.use', { id: 'ID' })}`.replace('"ID"', JSON.stringify(first)));
    await run(`return await ${post('order.add', { kind: 'testcard', data: {} })}`);
    // Otra pestaña de control (otro dispositivo): su cola tiene que cambiar con la del primero.
    await run(`const f = document.createElement('iframe'); f.id = 'otro'; f.src = '/control#orden'; f.style.cssText = 'position:fixed;left:0;bottom:0;width:1100px;height:600px;z-index:99;border:0;visibility:hidden;pointer-events:none'; document.body.append(f);`);
    await until(`document.querySelector('#otro').contentDocument.querySelector('.queue-head')`, 30);
    await goTo('orden');
    await sleep(600);
    check('el cajón trae «Este orden», «Órdenes» y «Favoritos», y ya no el Mapa del culto', await run(`return [...${ws}.querySelectorAll('.order-bar [role=tab]')].map((b) => b.textContent).join() === 'Este orden,Órdenes,Favoritos' && !${ws}.querySelector('.omap, [data-view=mapa]')`));
    await tab('ordenes');
    await sleep(400);
    check('«Órdenes» los agrupa por semana, con esta semana arriba, y marca el que está en uso', await run(`const w = ${ws}.querySelector('.orders-week'); return w.querySelector('h3').textContent.startsWith('Esta semana · ') && ${rowOf('Culto de la mañana')}.classList.contains('on') && ${rowOf('Culto de la mañana')}.querySelector('.badge').textContent === 'En uso'`));

    // Nuevo orden: fecha de hoy y el nombre del día propuesto; queda abierto, pero no cambia la cola.
    await click(`${ws}.querySelector('.obrowse-head .btn')`);
    await sleep(400);
    check('«Nuevo orden» pide la fecha (hoy) y propone su nombre y el de hoy', await run(`const m = ${topModal}; return m.querySelector('h2').textContent === 'Nuevo orden' && m.querySelector('input[type=date]').value === ${JSON.stringify(today)} && m.querySelector('input[aria-label=Nombre]').placeholder === ${JSON.stringify(proposal)}`), proposal);
    await field('Nombre', 'Culto de prueba');
    await inTop('Crear');
    await sleep(800);
    let now = await stateNow();
    check('lo crea y lo abre en «Este orden»; la cola sigue con el que estaba en uso, y lo dice', now.name === 'Culto de la mañana' && now.list.includes(`Culto de prueba:0:${today}`) && await run(`return ${ws}.querySelector('[data-view=este]').classList.contains('on') && ${sw}.value === 'Culto de prueba' && !${note}.hidden && ${note}.textContent.includes('No está en uso: la cola del culto muestra «Culto de la mañana»')`) && await names('Culto de la mañana'), JSON.stringify(now));
    for (let i = 0; i < 2; i += 1) await run(`return await ${post('order.add', { kind: 'testcard', data: {} })}`);
    await sleep(500);
    now = await stateNow();
    check('lo que se añade va al orden abierto, no al que está en uso', now.items === 1 && now.list.includes(`Culto de prueba:2:${today}`) && await run(`return ${ws}.querySelectorAll('.olist .orow').length === 2`), JSON.stringify(now));
    await click(`${note}.querySelector('.btn')`);
    await sleep(400);
    check('«Usar este orden» pide confirmación y dice qué cambia para todos', await run(`const t = ${topModal}.querySelector('p').textContent; return ${topModal}.querySelector('h2').textContent === 'Cambiar de orden' && t.includes('«Culto de prueba»') && t.includes('Todos los dispositivos')`));
    await inTop('Cancelar');
    await sleep(300);
    check('«Cancelar» no cambia nada', (await stateNow()).name === 'Culto de la mañana');
    // El nombre, junto al título, se escribe ahí mismo y se guarda al terminar; con Esc vuelve el de antes.
    await run(`${sw}.focus()`);
    await chrome.send('Input.insertText', { text: 'Otro nombre' });
    await press('Escape');
    check('el nombre junto al título: con Esc vuelve el de antes, sin guardar', (await stateNow()).list.includes(`Culto de prueba:2:${today}`) && await run(`return ${sw}.value === 'Culto de prueba'`));
    await run(`${sw}.focus()`);
    await chrome.send('Input.insertText', { text: 'Culto renombrado' });
    await press('Enter');
    await sleep(400);
    check('y con Intro se guarda solo, sin abrir nada', (await stateNow()).list.includes(`Culto renombrado:2:${today}`) && await run(`return document.activeElement !== ${sw} && !document.querySelector('.modal') && ${ws}.querySelector('[data-view=este]').classList.contains('on')`));
    await run(`${sw}.focus()`);
    await chrome.send('Input.insertText', { text: 'Culto de prueba' });
    await run(`${sw}.blur()`);
    await sleep(400);
    check('y también al salir del campo', (await stateNow()).list.includes(`Culto de prueba:2:${today}`));
    await click(`${note}.querySelector('.btn')`);
    await sleep(400);
    await inTop('Usar este orden');
    await sleep(800);
    check('al usarlo, la cola de las dos pestañas lo muestra, con su nombre, y el aviso se va', (await stateNow()).name === 'Culto de prueba' && await names('Culto de prueba') && await run(`return ${note}.hidden`));

    // Favoritos y cambiar el nombre o la fecha.
    await tab('ordenes');
    await sleep(400);
    await click(`${rowOf('Culto de prueba')}.querySelector('.order-star')`);
    await sleep(500);
    check('la estrella lo marca como favorito', (await stateNow()).list.includes(`Culto de prueba:2:${today}:★`) && await run(`return ${rowOf('Culto de prueba')}.querySelector('.order-star').getAttribute('aria-pressed') === 'true'`));
    await tab('favoritos');
    await sleep(300);
    check('«Favoritos» solo trae los marcados', await run(`return [...${ws}.querySelectorAll('.order-saved strong')].map((s) => s.textContent).join() === 'Culto de prueba'`));
    const week = new Date();
    week.setDate(week.getDate() - 7);
    await rowMenu('Culto de prueba', 'Cambiar el nombre o la fecha');
    check('«Cambiar el nombre o la fecha» trae los de ahora', await run(`const m = ${topModal}; return m.querySelector('input[aria-label=Nombre]').value === 'Culto de prueba' && m.querySelector('input[type=date]').value === ${JSON.stringify(today)}`));
    await field('Nombre', 'Culto vespertino');
    await field('Fecha', day(week));
    await inTop('Guardar');
    await sleep(700);
    await tab('ordenes');
    await sleep(400);
    check('el nombre cambia, y con la fecha pasa a «La semana pasada»', (await stateNow()).list.includes(`Culto vespertino:2:${day(week)}:★`) && await run(`const w = ${rowOf('Culto vespertino')}.closest('.orders-week'); return w.querySelector('h3').textContent.startsWith('La semana pasada · ') && w !== ${ws}.querySelector('.orders-week')`) && await names('Culto vespertino'));

    // Abrir otro desde la lista.
    await click(`${rowOf('Culto de la mañana')}.querySelector('.order-open')`);
    await sleep(700);
    check('tocar un orden lo abre en «Este orden», sin cambiar la cola', (await stateNow()).editing === first && await run(`return ${ws}.querySelector('[data-view=este]').classList.contains('on') && ${sw}.value === 'Culto de la mañana' && ${ws}.querySelectorAll('.olist .orow').length === 1 && !${note}.hidden`) && await names('Culto vespertino'));

    // Eliminar el que está en uso: la cola queda vacía.
    await tab('ordenes');
    await sleep(300);
    await rowMenu('Culto vespertino', 'Eliminar');
    check('«Eliminar» pide confirmación y, si está en uso, avisa de que la cola queda vacía', await run(`const t = ${topModal}.querySelector('p').textContent; return ${topModal}.querySelector('h2').textContent === 'Eliminar el orden' && t.includes('Como está en uso, la cola del culto queda vacía')`));
    await inTop('Eliminar');
    await sleep(700);
    now = await stateNow();
    check('al eliminarlo, la cola de las dos pestañas queda vacía y los demás siguen', now.active === null && now.items === 0 && !now.list.some((o) => o.startsWith('Culto vespertino')) && now.list.some((o) => o.startsWith('Culto de la mañana')) && await run(`return ${queueName}.getClientRects().length === 0 && !${rowOf('Culto vespertino')}`), JSON.stringify(now));
    await run(`document.querySelector('#otro').remove()`);

    // Caben 20 órdenes por iglesia: con 5 o menos libres, el cajón pide limpiar los antiguos.
    const extra = [];
    for (let n = (await stateNow()).list.length; n < 16; n += 1) {
      extra.push(await run(`return (await (await fetch('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ type: 'order.create', payload: { name: 'Relleno ${n}' } }) })).json()).result.id`));
    }
    await tab('este');
    await sleep(500);
    check('con 4 órdenes libres de 20, el cajón pide limpiar los antiguos, con un botón a «Órdenes»', await run(`const f = ${ws}.querySelector('.order-full'); return !f.hidden && f.textContent.startsWith('Quedan 4 órdenes libres de 20.') && f.textContent.includes('Limpia los órdenes antiguos')`), await run(`return ${ws}.querySelector('.order-full').textContent`));
    await click(`${ws}.querySelector('.order-full .btn')`);
    await sleep(400);
    check('«Ver los órdenes» lleva a «Órdenes», donde ya no hace falta el botón', await run(`return ${ws}.querySelector('[data-view=ordenes]').classList.contains('on') && !${ws}.querySelector('.order-full .btn')`));
    for (const id of extra) await run(`return await ${post('order.deleteOrder', { id: 'ID' })}`.replace('"ID"', JSON.stringify(id)));
    await sleep(400);
    check('al borrar los que sobran, el aviso se va', await run(`return ${ws}.querySelector('.order-full').hidden`));

    await chrome.send('Page.navigate', { url: `${local}/control?fin2=${Date.now()}#orden` });
    await sleep(2500);
  }
  console.log('\n5. Orden del culto: secciones, quitar y vaciar');
  const ord = `document.querySelector('.ws[data-module=orden]')`;
  const orderRows = () => run(`return ${ord}.querySelectorAll('.orow').length`);
  await run(`return await ${post('order.clear', {})}`);
  for (let i = 0; i < 2; i += 1) await run(`return await ${post('order.add', { kind: 'testcard', data: {} })}`);
  await sleep(500);
  await click(`[...${ord}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes('Añadir'))`);
  await sleep(300);
  check('"Añadir" ofrece Medios en una sola entrada: ya no hay Video, Imagen o audio ni Diapositivas por separado', await run(`const t = [...document.querySelectorAll('.menu button')].map((b) => b.textContent); return t.length >= 5 && t.some((x) => x.startsWith('Medios')) && !t.some((x) => /^(Video|Imagen|Diapositivas)/.test(x))`));
  await menuItem('Medios');
  await sleep(500);
  check('y de ahí se llega a la biblioteca de Medios', (await chrome.evaluate('document.title')) === 'Manna · Medios');
  await goTo('orden');
  await sleep(400);
  await click(`[...${ord}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes('Añadir'))`);
  await sleep(300);
  await menuItem('Página web');
  await sleep(500);
  check('y a las páginas web', (await chrome.evaluate('document.title')) === 'Manna · Páginas web');
  await goTo('orden');
  await sleep(400);
  await click(`[...${ord}.querySelectorAll('.ws-head .btn')].find(b => b.textContent.includes('Añadir'))`);
  await sleep(300);
  await menuItem('Sección');
  await sleep(300);
  await run(`document.querySelector('.modal input').value = 'Despedida';`);
  await modalButton('Guardar');
  await sleep(600);
  check('se añade una sección', await run(`return [...${ord}.querySelectorAll('.osection span')].some(s => s.textContent === 'Despedida')`));
  const before = await orderRows();
  await click(`${ord}.querySelector('.orow .icon-btn[aria-label=Opciones]')`);
  await sleep(300);
  await menuItem('Quitar del orden');
  await sleep(600);
  check('un elemento se quita del orden', before > 1 && (await orderRows()) === before - 1, `de ${before} a ${await orderRows()}`);
  await click(`${ord}.querySelector('.ws-head .icon-btn[aria-label="Más opciones"]')`);
  await sleep(300);
  await menuItem('Vaciar el orden');
  await sleep(300);
  await modalButton('Vaciar');
  await sleep(600);
  check('"Vaciar el orden" lo deja vacío tras confirmar', (await orderRows()) === 0 && await run(`return ${ord}.querySelector('.empty').textContent.includes('está vacío') && (await (await fetch('/api/state')).json()).order.items.length === 0`));

  if (HAS_FFMPEG) {
    console.log('\n5. Medios en un equipo sin ffmpeg');
    await goTo('medios');
    await sleep(400);
    const vids = `document.querySelector('.ws[data-module=medios] .media-list[data-panel=videos]')`;
    const notice = `document.querySelector('.ws-notice')`;
    check('Medios avisa de que sin ffmpeg no podrá convertir (y sin yt-dlp, descargar de YouTube)', await run(`return !${notice}.hidden && /Faltan? ffmpeg/.test(${notice}.textContent) && ${notice}.textContent.includes('convertir') && ${notice}.textContent.includes('YouTube')`), await text('.ws-notice'));
    const before = await run(`return ${vids}.querySelectorAll('.media-card').length`);
    const dummy = path.join(tmp, 'grabacion antigua.avi');
    fs.writeFileSync(dummy, Buffer.alloc(4000, 3));
    await chooseFiles(MEDIA_FILES, [path.join(tmp, 'video_de-bienvenida.mp4'), dummy]);
    await sleep(500);
    await modalButton('Subir');
    check('lo habitual se sube y queda listo, con la imagen y la duración que saca el propio navegador', await until(`!${modal} && ${vids}.querySelectorAll('.media-card').length === ${before} + 2`, 60)
      && await until(`[...${vids}.querySelectorAll('.media-card[data-status=ready]')].some(c => c.querySelector('strong').textContent === 'video de bienvenida' && c.querySelector('.media-thumb img')?.naturalWidth > 0 && c.querySelector('.media-duration')?.textContent === '0:08')`, 20));
    const waiting = `${vids}.querySelector('.media-card[data-status=needs-ffmpeg]')`;
    check('lo que hay que convertir queda a la espera, y dice que hace falta ffmpeg y cómo instalarlo', await run(`const c = ${waiting}; return Boolean(c) && c.querySelector('strong').textContent === 'grabacion antigua' && c.querySelector('.media-status small').textContent.includes('ffmpeg') && [...c.querySelectorAll('.media-status .btn')].map(b => b.textContent).join('|') === 'Reintentar|Instalar ffmpeg'`));
    await click(`${waiting}.querySelector('.media-pick')`);
    await sleep(300);
    check('y no se puede proyectar mientras tanto', await run(`return document.querySelector('.media-bar[data-panel=videos] .btn.primary').disabled`));
    await click(`[...${waiting}.querySelectorAll('.media-status .btn')].find(b => b.textContent === 'Reintentar')`);
    await sleep(700);
    check('"Reintentar" lo vuelve a mirar (sin ffmpeg, sigue esperando)', await run(`return Boolean(${waiting})`));
  }

  console.log('\n5. Himnario en un equipo sin ffmpeg');
  await goTo('himnario');
  check('sin ffmpeg el himnario avisa de que no habrá pista, y los himnos se proyectan cantados', await until(`document.querySelectorAll('.ws[data-module=himnario] .hymn').length === 13`, 20) && await (async () => {
    await click(`document.querySelector('.ws[data-module=himnario] .hymn[data-n="2"]')`);
    await sleep(400);
    return run(`const n = document.querySelector('.ws-notice'); const c = document.querySelector('.hymn-sound [data-track=instrumental]'); return !n.hidden && n.textContent.includes('Falta ffmpeg') && n.textContent.includes('pista instrumental') && c.disabled && c.title.includes('ffmpeg') && document.querySelector('.hymn-sound [data-track=vocal]').classList.contains('on')`);
  })());

  console.log('\n5. Diapositivas en un equipo sin PowerPoint');
  await openSlides();
  const withoutPpt = path.join(tmp, 'sermon del sabado.pptx');
  fs.writeFileSync(withoutPpt, fakePresentation());
  await chooseFiles(MEDIA_FILES, [withoutPpt]);
  await sleep(600);
  check('sin PowerPoint, al elegir uno se explica cómo guardarlo como PDF, sin subir nada, y Medios no avisa por PowerPoint (los PDF sí funcionan)', await run(`return ${modal}.querySelector('h2').textContent === 'Hace falta el PDF de la presentación' && ${modal}.textContent.includes('Exportar') && !${modal}.querySelector('input') && !document.querySelector('.ws-notice').textContent.includes('PowerPoint')`));
  await modalButton('Entendido');
  check('y lo que ya estaba en la biblioteca sigue ahí tras reabrir Manna', await run(`return document.querySelectorAll('.decks[data-panel=diapositivas] .deck[data-status=ready]').length === 1`));

  console.log('\n5. Actualización con Manna abierto, reinicio y apagado');
  const bar = `document.querySelector('.update-bar')`;
  check('si el programa se actualizó con Manna abierto, todas las pantallas de control lo avisan', await until(`!${bar}.hidden`) && await run(`return ${bar}.textContent.includes('Manna se actualizó mientras estaba abierto') && (await (await fetch('/api/state')).json()).system.stale === true`));
  await chrome.evaluate('window.__marca = true');
  await click(`[...${bar}.querySelectorAll('.btn')].find(b => b.textContent.includes('Reiniciar ahora'))`);
  await sleep(300);
  await modalButton('Reiniciar ahora');
  // Manna se cierra y vuelve a abrirse solo; la página nota que el servidor es otro y se carga de nuevo.
  const back = await until(`window.__marca !== true && document.body.classList.contains('app') && !document.body.classList.contains('offline')`, 60);
  const after = back ? JSON.parse(await run(`const s = (await (await fetch('/api/state')).json()).system; return JSON.stringify({ stale: s.stale, build: s.build })`)) : {};
  check('"Reiniciar ahora" lo vuelve a abrir con el código nuevo, y la página se recarga sola', back && after.stale === false && after.build !== 'de-antes' && await run(`return ${bar}.hidden`), JSON.stringify(after));
  await goTo('ajustes');
  await sleep(500);
  check('Ajustes ofrece reiniciar y apagar', await run(`const b = [...document.querySelectorAll('.settings .btn')].map(x => x.textContent); return b.includes('Reiniciar Manna') && b.includes('Apagar Manna')`));
  await click(`[...document.querySelectorAll('.settings .btn')].find(b => b.textContent === 'Apagar Manna')`);
  await sleep(300);
  await modalButton('Apagar Manna');
  await sleep(1500);
  const gone = await fetch(`http://127.0.0.1:${PORT}/api/ping`, { signal: AbortSignal.timeout(800) }).then(() => false, () => true);
  check('"Apagar Manna" lo apaga y lo dice', gone && await run(`return document.querySelector('.goodbye h1')?.textContent === 'Manna está apagado'`));

  }

  // ================= Lo vigilado durante toda la prueba =================
  console.log('\nVigilancia de toda la prueba');
  harvest();
  const surprise = watched.errors.filter((text) => !expectedErrors.some((fragment) => text.includes(fragment)));
  check('ningún botón respondió con un aviso de error que no se esperaba', surprise.length === 0, surprise.join(' | '));
  check('sin errores de JavaScript en ninguna pantalla', watched.exceptions.length === 0, watched.exceptions.join(' | ').slice(0, 300));
  // Todo lo que el servidor ofrece tiene que haberse usado desde la interfaz, pulsando. Lo que no
  // se puede pulsar en esta prueba se declara aquí, con su motivo: así no queda nada sin mirar.
  const offered = checkContract(sourceFiles(path.join(ROOT, 'web')), sourceFiles(path.join(ROOT, 'server')), { root: ROOT });
  const idle = [...offered.actions].filter((name) => !watched.actions.has(name) && !UNTOUCHED[name]).sort();
  const quiet = offered.endpoints.filter(({ method, path: route }) => route.startsWith('/api/') && !UNTOUCHED[`${method} ${route}`]
    && ![...watched.requests].some((used) => used.startsWith(`${method} `) && offered.matches(route, used.slice(method.length + 1)))).map((e) => `${e.method} ${e.path}`).sort();
  const stale = Object.keys(UNTOUCHED).filter((name) => (name.includes(' ') ? !offered.endpoints.some((e) => `${e.method} ${e.path}` === name) : !offered.actions.has(name)));
  check('la lista de lo que no se puede pulsar aquí está al día', stale.length === 0, stale.join(', '));
  // Lo que este grupo no usó: el guion que lanzó los grupos se queda con lo que no usó ninguno.
  fs.writeFileSync(process.env.MANNA_PRUEBA_VIGILANCIA, JSON.stringify({ idle, quiet }));
} catch (err) {
  check('el grupo llegó hasta el final', false, String(err?.stack || err).split('\n').slice(0, 2).join(' '));
} finally {
  chrome.close();
  await stopServer(server);
  await shutdownByPort(server.clave);
  await sleep(800);
  fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5 });
}

console.log(failed ? `\n${failed} comprobación(es) fallaron.` : '\nTodo correcto.');
process.exit(failed ? 1 : 0);
