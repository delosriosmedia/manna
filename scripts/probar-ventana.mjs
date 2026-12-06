// La ventana principal nueva de Manna rust (web/ventana.html, tarea odd/tasks/ui-ventana.md) contra un Manna rust de
// verdad, en un Chrome sin ventana. Red de seguridad (T0): /ventana abre sin errores de JavaScript, y /control (en el
// computador y en el celular) y /proyeccion siguen abriendo igual. Después, las pruebas de uso de cada parte.
//
// Uso:  node scripts/probar-ventana.mjs [capturas]
//   MANNA_CONTRATO=<ejecutable>  el Manna rust que se prueba (por defecto, rust/target/debug/manna:
//                                antes, `cd rust && cargo build -p manna-servidor`)
//   capturas                     guarda además capturas a 1024×700, 1366×768 y 1920×1080, en claro y en oscuro, en
//                                capturas-ui-ventana/ (fuera de git)
// Datos temporales, sin ventana de proyección ni navegador (lo pone el arnés del contrato). Unos 40 s; se corta a los 4 min.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { deadline, sleep, startChrome } from './lib/chrome.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
process.env.MANNA_CONTRATO ||= path.join(ROOT, 'rust', 'target', 'debug', process.platform === 'win32' ? 'manna.exe' : 'manna');
if (!fs.existsSync(process.env.MANNA_CONTRATO)) {
  console.error(`No está ${process.env.MANNA_CONTRATO}. Compílalo antes: cd rust && cargo build -p manna-servidor`);
  process.exit(2);
}
const { arrancar } = await import('../test/contrato/arnes.mjs');
const CAPTURAS = process.argv.includes('capturas');
let paso = 'arrancar';
deadline(4, 'probar-ventana', () => paso);

let fallos = 0;
const check = (nombre, ok, detalle = '') => {
  if (!ok) fallos += 1;
  console.log(`${ok ? '✔' : '✖'} ${nombre}${!ok && detalle ? `\n    ${String(detalle).slice(0, 400)}` : ''}`);
};

const m = await arrancar();
const chrome = await startChrome();
try {
  const cookie = await m.entrar();
  const estado = async () => (await m.pedir('/api/state', { cookie })).json();
  const run = async (js) => chrome.evaluate(`(async () => { ${js} })()`);
  const hasta = async (js, ms = 8000) => {
    for (const fin = Date.now() + ms; Date.now() < fin; await sleep(100)) if (await run(`return Boolean(${js})`)) return true;
    return false;
  };
  const tamano = (width, height) => chrome.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  const ir = async (ruta) => { await chrome.send('Page.navigate', { url: `${m.url}${ruta}` }); await sleep(300); };
  // Los errores de JavaScript de la página: excepciones y console.error. La vigilancia se prueba a sí misma.
  await chrome.send('Runtime.enable');
  chrome.acceptDialogs = true; // /control pregunta «¿Salir del sitio?» al irse
  const errores = () => chrome.events.filter((e) => e.method === 'Runtime.exceptionThrown' || (e.method === 'Runtime.consoleAPICalled' && e.params.type === 'error'))
    .map((e) => e.params.exceptionDetails?.exception?.description || e.params.exceptionDetails?.text || e.params.args?.map((a) => a.value ?? a.description).join(' ') || 'error');
  const limpiar = () => { chrome.events.length = 0; };
  await run('setTimeout(() => { throw new Error("sonda-de-la-prueba"); })');
  await sleep(200);
  check('la prueba ve los errores de JavaScript de la página', errores().some((e) => e.includes('sonda-de-la-prueba')), errores());
  limpiar();

  // ---- Datos de ejemplo, por la API ----
  paso = 'datos';
  const biblia = 'reina-valera-1909';
  const verso = (book, chapter, verseStart, verseEnd = verseStart) => ({ kind: 'verses', data: { versionId: biblia, ref: { book, chapter, verseStart, verseEnd } } });
  await m.accion(cookie, 'order.addSection', { title: 'Apertura' });
  const salmo = (await m.accion(cookie, 'order.add', verso(19, 100, 1, 5))).body.result;
  await m.accion(cookie, 'order.addSection', { title: 'Mensaje' });
  const juan = (await m.accion(cookie, 'order.add', verso(43, 3, 16, 17))).body.result;
  const romanos = (await m.accion(cookie, 'order.add', verso(45, 8, 28))).body.result;
  check('el orden de ejemplo se creó', Boolean(salmo?.id && juan?.id && romanos?.id));

  // ---- T0: /control y lo que usan los celulares siguen igual ----
  paso = '/control en el computador';
  await tamano(1366, 768);
  await ir('/control');
  check('/control abre en el computador (dock y barra de transporte)', await hasta("document.querySelector('.dockbar') && document.querySelector('.transport-bar')"));
  await sleep(500);
  check('/control sin errores de JavaScript', !errores().length, errores());
  limpiar();
  paso = '/control en el celular';
  await tamano(390, 844);
  await ir('/control?tactil');
  check('/control abre en el celular («En vivo»)', await hasta("document.querySelector('.ev')"));
  await sleep(500);
  check('/control en el celular sin errores de JavaScript', !errores().length, errores());
  limpiar();
  paso = '/proyeccion';
  await tamano(1280, 720);
  await ir('/proyeccion');
  check('/proyeccion abre', await hasta("document.querySelector('#stage.stage')"));
  check('/proyeccion sin errores de JavaScript', !errores().length, errores());
  limpiar();

  // ---- T0: /ventana abre ----
  paso = '/ventana';
  await tamano(1366, 768);
  await ir('/ventana');
  const abre = await hasta("document.documentElement.dataset.listo === '1'");
  check('/ventana abre con el estado de Manna', abre, await run('return document.body.innerText.slice(0, 200)'));
  await sleep(500);
  check('/ventana sin errores de JavaScript', !errores().length, errores());
  limpiar();
  if (!abre) throw new Error('Sin /ventana no se puede seguir.');

  // ---- Capturas ----
  if (CAPTURAS) {
    paso = 'capturas';
    const dir = path.join(ROOT, 'capturas-ui-ventana');
    fs.mkdirSync(dir, { recursive: true });
    for (const [w, hgt] of [[1024, 700], [1366, 768], [1920, 1080]]) {
      for (const tema of ['claro', 'oscuro']) {
        await tamano(w, hgt);
        await ir(`/ventana#pestana=control&tema=${tema}`);
        await hasta("document.documentElement.dataset.listo === '1'");
        await sleep(700);
        const { data } = (await chrome.send('Page.captureScreenshot', { format: 'png' })).result;
        fs.writeFileSync(path.join(dir, `control-${w}x${hgt}-${tema}.png`), Buffer.from(data, 'base64'));
      }
    }
    console.log(`Capturas en ${dir}`);
  }
} catch (err) {
  check(`sin fallos inesperados (${paso})`, false, err.stack || err);
} finally {
  chrome.close();
  await m.parar();
}
console.log(fallos ? `\n${fallos} comprobaciones fallaron.` : '\nTodo correcto.');
process.exit(fallos ? 1 : 0);
