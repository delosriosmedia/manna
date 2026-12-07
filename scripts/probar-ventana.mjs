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
import http from 'node:http';
import os from 'node:os';
import { execFileSync, spawnSync } from 'node:child_process';
import { deadline, sleep, startChrome } from './lib/chrome.mjs';
import { seedHymnal } from './lib/himnario-falso.mjs';
import { makePdf } from './lib/pdf.mjs';
import { examplePoster } from './lib/png.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
process.env.MANNA_CONTRATO ||= path.join(ROOT, 'rust', 'target', 'debug', process.platform === 'win32' ? 'manna.exe' : 'manna');
if (!fs.existsSync(process.env.MANNA_CONTRATO)) {
  console.error(`No está ${process.env.MANNA_CONTRATO}. Compílalo antes: cd rust && cargo build -p manna-servidor`);
  process.exit(2);
}
const { arrancar } = await import('../test/contrato/arnes.mjs');
const CAPTURAS = process.argv.includes('capturas');
let paso = 'arrancar';
deadline(6, 'probar-ventana', () => paso);

let fallos = 0;
const check = (nombre, ok, detalle = '') => {
  if (!ok) fallos += 1;
  console.log(`${ok ? '✔' : '✖'} ${nombre}${!ok && detalle ? `\n    ${String(detalle).slice(0, 400)}` : ''}`);
};

// Lo que necesitan los módulos del encargo 2, hecho en el momento: el himnario de mentira (videos con ffmpeg), una
// imagen, un video corto y un PDF de tres páginas, y un sitio local con una página que se deja enmarcar y otra que no.
// VENTANA_WEB=<carpeta> sirve otra interfaz (la de un commit anterior): así se ve fallar cada prueba antes de su parte.
// En Windows, %TEMP% cuelga de AppData (oculta) y ahí un favorito se rechaza a propósito: MANNA_PRUEBA_TEMP lleva la prueba fuera.
const TMP = fs.mkdtempSync(path.join(process.env.MANNA_PRUEBA_TEMP || os.tmpdir(), 'manna-ventana-'));
seedHymnal(path.join(TMP, 'himnario'), { count: 10, seconds: 30 }); // 30 s: un himno sigue sonando mientras se prueban sus mandos
const ARCH = {
  png: path.join(TMP, 'Logo de la iglesia.png'),
  mp4: path.join(TMP, 'Bienvenida.mp4'),
  pdf: path.join(TMP, 'Anuncios.pdf'),
  vtt: path.join(TMP, 'Bienvenida.vtt'),
};
fs.writeFileSync(ARCH.vtt, 'WEBVTT\n\n00:00.000 --> 00:01.500\nBienvenidos\n');
fs.writeFileSync(ARCH.png, examplePoster(640, 360));
const conFfmpeg = spawnSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc2=size=320x180:rate=15:duration=2', '-pix_fmt', 'yuv420p', ARCH.mp4]).status === 0;
fs.writeFileSync(ARCH.pdf, makePdf([{ text: 'Anuncios 1', color: [29, 78, 216] }, { text: 'Anuncios 2', color: [147, 51, 234] }, { text: 'Anuncios 3', color: [21, 128, 61] }]));
const sitio = http.createServer((req, res) => {
  if (req.url === '/bloqueada') res.setHeader('X-Frame-Options', 'DENY');
  res.setHeader('Content-Type', 'text/html; charset=utf-8');
  res.end(`<!doctype html><title>Sitio ${req.url}</title><body style="background:#f4f4f6;font:48px sans-serif">Sitio de prueba ${req.url}</body>`);
});
await new Promise((ok) => { sitio.listen(0, '127.0.0.1', ok); });
const SITIO = `http://127.0.0.1:${sitio.address().port}`;
// El sitio de descargas de los programas, que tarda y falla: «Instalar» (Ajustes → Programas) muestra el avance y el error en su fila.
const descargas = http.createServer((req, res) => { setTimeout(() => { res.writeHead(500); res.end(); }, 1500); });
await new Promise((ok) => { descargas.listen(0, '127.0.0.1', ok); });
const DESCARGAS = `http://127.0.0.1:${descargas.address().port}`;
// Sesiones abiertas en el navegador y Manna cerrado de golpe (E7 parte 4): al abrir, recordarSesiones lo avisa.
fs.mkdirSync(path.join(TMP, 'data'), { recursive: true });
fs.writeFileSync(path.join(TMP, 'data', 'navegador.json'), JSON.stringify({ historial: [], descargas: [], sesiones: true }));
// Los lugares del Explorador: carpetas temporales (MANNA_LUGARES, solo de pruebas) con fotos, un video, una Biblia, una subcarpeta
// y un archivo oculto (que no debe verse); y Descargas, con una carpeta de 130 archivos, una vacía y otra que se quitará.
const LUG = path.join(TMP, 'lugares');
const FOTOS = path.join(LUG, 'Imágenes');
const DESC = path.join(LUG, 'Descargas');
for (const d of [path.join(FOTOS, 'Culto'), path.join(DESC, 'Muchas'), path.join(DESC, 'Vacía'), path.join(DESC, 'Fantasma')]) fs.mkdirSync(d, { recursive: true });
for (const n of ['Alabanza', 'Bienvenida', 'Cena']) fs.writeFileSync(path.join(FOTOS, `${n}.png`), examplePoster(640, 360));
fs.writeFileSync(path.join(FOTOS, 'Culto', 'Mensaje.png'), examplePoster(640, 360));
fs.writeFileSync(path.join(FOTOS, '.oculta.png'), examplePoster(64, 36));
fs.writeFileSync(path.join(FOTOS, 'Notas.txt'), 'notas');
fs.writeFileSync(path.join(FOTOS, 'Versión de prueba.xmm'), '<bible></bible>'); // dañada: «Importar a Biblias» la rechaza y lo dice
fs.writeFileSync(path.join(FOTOS, 'Prueba Explorador.xmm'), '<bible>\n  <b n="Salmos"><c n="117"><v n="1">Alabad a Jehová, naciones todas.</v></c></b>\n</bible>');
if (conFfmpeg) fs.copyFileSync(ARCH.mp4, path.join(FOTOS, 'Bienvenida.mp4'));
for (let i = 0; i < 130; i += 1) fs.writeFileSync(path.join(DESC, 'Muchas', `a${String(i).padStart(3, '0')}.txt`), '');
// Un disco de mentira, como el del contrato: una imagen ExFAT montada en /Volumes (sin -nobrowse). Solo en Mac.
// (ExFAT admite 11 letras como mucho en el nombre del volumen.)
const montarDisco = (nombre) => {
  const dmg = path.join(TMP, `${nombre}.dmg`);
  execFileSync('hdiutil', ['create', '-size', '20m', '-fs', 'ExFAT', '-volname', nombre, dmg], { stdio: 'ignore' });
  const linea = execFileSync('hdiutil', ['attach', dmg], { encoding: 'utf8' }).split('\n').find((l) => l.includes('/Volumes/'));
  return linea.slice(linea.indexOf('/Volumes/')).trim();
};
const discos = new Set(); // lo montado, para soltarlo pase lo que pase
const soltarDisco = (punto) => { try { execFileSync('hdiutil', ['detach', punto, '-force'], { stdio: 'ignore' }); } catch { /* ya desmontado */ } discos.delete(punto); };
// Lo que «elige» la persona al pulsar «Cambiar…» de la carpeta de contenido, sin abrir la ventana del sistema.
const ELEGIDA = path.join(TMP, 'Contenido elegido');
fs.mkdirSync(path.join(ELEGIDA, 'Biblias'), { recursive: true });
fs.mkdirSync(path.join(TMP, 'Contenido')); // Manna la busca junto a los datos: sin ella, la ventana avisaría que no la encuentra
const m = await arrancar({ datos: path.join(TMP, 'data'), env: { MANNA_HIMNARIO: path.join(TMP, 'himnario'), MANNA_CARPETA_PRUEBA: ELEGIDA, MANNA_CARPETA_PRUEBA_DEMORA: '1500', MANNA_LUGARES: [FOTOS, DESC].join(path.delimiter),
  MANNA_DESCARGAS: JSON.stringify({ 'yt-dlp': { url: `${DESCARGAS}/yt-dlp-prueba`, sums: `${DESCARGAS}/SUMAS`, file: 'yt-dlp', size: '60 KB' } }), ...(process.env.VENTANA_WEB ? { MANNA_WEB: process.env.VENTANA_WEB } : {}) } });
const chrome = await startChrome();
try {
  // La clave del arranque, como la deja /arranque en la ventana principal de la app: con ella llega el estado «navegador».
  await chrome.send('Network.setCookie', { name: 'manna-arranque', value: m.clave, url: m.url, httpOnly: true, sameSite: 'Strict' });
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

  // Ayudas de uso: el estado de Manna, una tecla de verdad y esperar a que el servidor diga algo.
  const MOD = { shift: 8, ctrl: 2, meta: 4 };
  const tecla = async (key, { shift = false, ctrl = false } = {}) => {
    const code = key === ' ' ? 'Space' : key.length === 1 ? `Key${key.toUpperCase()}` : key;
    const vk = { ' ': 32, Backspace: 8, ArrowRight: 39, ArrowLeft: 37, ArrowDown: 40, ArrowUp: 38, Enter: 13, Escape: 27, PageDown: 34, PageUp: 33, ContextMenu: 93 }[key] || key.toUpperCase().charCodeAt(0);
    const modifiers = (shift ? MOD.shift : 0) | (ctrl ? MOD.ctrl : 0);
    const text = key === 'Enter' ? '\r' : key.length === 1 ? (shift ? key.toUpperCase() : key) : undefined;
    await chrome.send('Input.dispatchKeyEvent', { type: 'keyDown', key: shift && key.length === 1 ? key.toUpperCase() : key, code, windowsVirtualKeyCode: vk, modifiers, text });
    await chrome.send('Input.dispatchKeyEvent', { type: 'keyUp', key: shift && key.length === 1 ? key.toUpperCase() : key, code, windowsVirtualKeyCode: vk, modifiers });
    await sleep(150);
  };
  const aire = async () => (await estado()).projection;
  const hastaQue = async (fn, ms = 5000) => { for (const fin = Date.now() + ms; Date.now() < fin; await sleep(100)) { const s = await estado(); if (fn(s)) return true; } return false; };
  // Un elemento que falta al tocarlo cuesta un ✖ con su selector (si no, la comprobación siguiente fallaría sin decir por qué).
  const pulsar = async (sel) => {
    const ok = await run(`const el = document.querySelector(${JSON.stringify(sel)}); if (!el) return false; el.click(); return true;`);
    if (!ok) check(`se puede pulsar ${sel}`, false, chrome.lastError);
    return ok;
  };
  const enAire = (id, step) => (s) => s.projection.item?.source?.orderId === id && (step === undefined || s.projection.item.source.step === step);
  // El ratón de verdad (movimiento, pulsar y soltar, rueda), no un .click() de JavaScript: lo que pasa por pointerdown solo se prueba así.
  const real = (type, x, y, boton = 'none', extra = {}) => chrome.send('Input.dispatchMouseEvent', { type, x, y, button: boton, clickCount: boton === 'none' ? 0 : 1, ...extra });
  const clicReal = async (x, y) => { await real('mouseMoved', x, y); await real('mousePressed', x, y, 'left'); await real('mouseReleased', x, y, 'left'); };
  const subtituloAire = () => run("return document.querySelector('.air-h .air-t span')?.textContent || ''");

  // ---- T1: el armazón y lo que está al aire, dibujado con el código de la proyección ----
  paso = 'T1';
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  // Una pantalla de proyección de verdad, dentro de la página: lo que dibuja tiene que ser lo mismo que la vista.
  await run("const f = document.createElement('iframe'); f.id = 'pp'; f.src = '/proyeccion'; f.style = 'position:fixed;left:0;top:0;width:640px;height:360px;opacity:0;pointer-events:none'; document.body.append(f); return true;");
  const texto = (doc) => `${doc}.querySelector('.stage-content')?.innerText.trim()`;
  await hasta(`document.getElementById('pp').contentDocument?.querySelector('#stage .stage-content')?.innerText.includes('Porque de tal manera')`);
  const igual = await run(`const p = document.getElementById('pp').contentDocument.querySelector('#stage'); const v = document.querySelector('.air-view .stage');
    return { p: ${texto('p')}, v: ${texto('v')}, modo: [p.dataset.mode, v.dataset.mode], fondo: [p.querySelector('.stage-bg').style.background, v.querySelector('.stage-bg').style.background] };`);
  check('lo que está al aire se ve igual que en /proyeccion (texto, modo y fondo)', igual && igual.v && igual.p === igual.v && igual.modo[0] === igual.modo[1] && igual.fondo[0] === igual.fondo[1], JSON.stringify(igual));
  check('con una pantalla de proyección conectada, «AL AIRE» en rojo y el título de lo que sale', await hasta("document.querySelector('.air-h .st-aire') && document.getElementById('air-t').textContent.includes('Juan 3:16')"));
  await pulsar('#tab-explorador');
  check('la pestaña Explorador ocupa la ventana, con sus lugares, y deja la vista pequeña de lo que está al aire', await hasta("document.getElementById('app').dataset.tab === 'explorador' && document.querySelector('#r-panel .ex-side .place') && document.getElementById('r-air').classList.contains('compact')"));
  await tecla('3', { ctrl: true });
  check('Ctrl+3 abre el Navegador', await hasta("document.getElementById('app').dataset.tab === 'navegador'"));
  await tecla('1', { ctrl: true });
  check('Ctrl+1 vuelve a Control', await hasta("document.getElementById('app').dataset.tab === 'control'"));
  await pulsar('[data-act="settings"]');
  await hasta("document.getElementById('ajustes').matches(':popover-open')");
  await pulsar('#ajustes [data-opcion="oscuro"]');
  check('Ajustes cambia el tema (oscuro)', await hasta("document.documentElement.dataset.theme === 'dark'"));
  await pulsar('#ajustes [data-opcion="claro"]');
  check('… y claro, y se recuerda en la dirección', await hasta("document.documentElement.dataset.theme === 'light' && location.hash.includes('tema=claro')"));
  await tecla('Escape');

  // ---- T2: la zona de mandos (V5), con las órdenes reales ----
  paso = 'T2';
  await pulsar('[data-modulo="orden"]');
  const LEC = (n) => `#r-zona .lec[data-n="${n}"]`;
  check('la lectura muestra el capítulo con el texto entero de los de antes y los de después, y marca el que está al aire',
    await hasta(`document.querySelector('${LEC(16)}.cur .tag.live') && document.querySelector('${LEC(15)}.prev .x')?.textContent.includes('Para que todo aquel que en él creyere') && document.querySelector('${LEC(18)}.next .x')?.textContent.includes('no es condenado') && getComputedStyle(document.querySelector('${LEC(18)} .x')).whiteSpace !== 'nowrap' && document.querySelector('${LEC(17)} kbd')?.textContent === '→'`),
    await run("return document.querySelector('#r-zona .vivo')?.innerText.slice(0, 300)"));
  await pulsar(LEC(17));
  check('tocar el versículo siguiente lo pone al aire, dentro del orden (projection.step)', await hastaQue(enAire(juan.id, 1)));
  check('en el último paso no se ofrece pasar a otro elemento del orden', await hasta(`document.querySelector('${LEC(17)}.cur') && !document.querySelector('${LEC(18)} kbd') && document.querySelector('${LEC(16)} kbd')?.textContent === '←'`));
  await run("document.activeElement?.blur(); return true;");
  await tecla('ArrowRight');
  await sleep(400);
  check('→ tampoco salta: sigue Juan 3:17', enAire(juan.id, 1)(await estado()));
  await tecla('ArrowLeft');
  check('← vuelve al versículo anterior', await hastaQue(enAire(juan.id, 0)));
  await pulsar(LEC(17));
  check('tocar una fila de la lectura la pone al aire', await hastaQue(enAire(juan.id, 1)));
  await tecla('b', { shift: true });
  check('Mayús+B pone la pantalla en negro', await hastaQue((s) => s.projection.mode === 'black'));
  check('… y la vista, la tecla, la base de la pila y la lectura lo dicen, sin rojo', await hasta(`document.querySelector('.air-h .st-negro') && !document.querySelector('.air-h .st-aire') && document.querySelector('.key[data-mode="black"]')?.getAttribute('aria-pressed') === 'true' && document.querySelector('.key[data-mode="black"] .ex')?.textContent.startsWith('Activo') && document.querySelector('#r-zona .base')?.textContent.startsWith('Negro') && !document.querySelector('#r-zona .tag.live')`));
  await tecla('b', { shift: true });
  check('Mayús+B otra vez vuelve al aire', await hastaQue((s) => s.projection.mode === 'live'));
  await pulsar('.key[data-mode="clear"]');
  check('la tecla «Solo fondo» deja solo el fondo', await hastaQue((s) => s.projection.mode === 'clear') && await hasta("document.querySelector('#r-zona .base')?.textContent.startsWith('Solo fondo')"));
  await tecla('c', { shift: true });
  check('Mayús+C lo quita', await hastaQue((s) => s.projection.mode === 'live'));
  await pulsar('.key[data-mode="black"]');
  check('la tecla «Negro» pone la pantalla en negro', await hastaQue((s) => s.projection.mode === 'black'));
  await pulsar('.key[data-mode="black"]');
  check('… y otro toque vuelve al aire', await hastaQue((s) => s.projection.mode === 'live'));
  await m.accion(cookie, 'projection.show', verso(45, 8, 28));
  await hasta(`document.querySelector('${LEC(28)}.cur')`);
  check('tras un salto, la ventana no ofrece «Volver» (lo deshace el celular)', !(await run("return [...document.querySelectorAll('#r-air, #r-zona')].some((e) => /Volver a |Nada que deshacer/.test(e.textContent))")));
  await tecla('v', { shift: true });
  await sleep(300);
  check('… y Mayús+V no cambia nada de lo que está al aire (es una letra más: abre «Buscar en todo», que Esc cierra)', (await aire()).item?.reference === 'Romanos 8:28' && await hasta("document.getElementById('buscar').open && document.getElementById('q').value === 'V'"));
  await tecla('Escape');
  await hasta("!document.getElementById('buscar').open");
  await pulsar(LEC(30));
  check('desde la lectura se pasa a otro versículo del capítulo (projection.show, fuera del orden)', await hastaQue((s) => s.projection.item?.reference === 'Romanos 8:30' && !s.projection.item.source.orderId));
  await pulsar(LEC(29));
  check('… y se vuelve a uno anterior', await hastaQue((s) => s.projection.item?.reference === 'Romanos 8:29'));
  await m.accion(cookie, 'order.show', { id: juan.id, step: 1 });
  await hastaQue(enAire(juan.id, 1));
  // El volumen vertical: las flechas, el altavoz y un clic de ratón de verdad en la barra.
  const vol0 = Math.round(((await estado()).live?.volume ?? 1) * 100);
  await run("document.querySelector('#r-zona .vol').focus(); return true;");
  await tecla('ArrowDown');
  check('el volumen vertical baja con ↓ (projection.volume)', await hastaQue((s) => Math.round((s.live.volume ?? 1) * 100) === vol0 - 5), JSON.stringify((await estado()).live));
  check('… y lo dice (aria-valuenow)', await hasta(`document.querySelector('#r-zona .vol').getAttribute('aria-valuenow') === '${vol0 - 5}'`));
  await pulsar('#r-zona .mute');
  check('el altavoz lo silencia', await hastaQue((s) => s.live.volume === 0) && await hasta("document.querySelector('#r-zona .vol').getAttribute('aria-valuetext') === 'Silencio'"));
  await pulsar('#r-zona .mute');
  check('… y otro toque lo devuelve a donde estaba', await hastaQue((s) => Math.round(s.live.volume * 100) === vol0 - 5));
  const barraVol = await run("const r = document.querySelector('#r-zona .vol').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height * 0.6 };");
  await chrome.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: barraVol.x, y: barraVol.y, button: 'left', clickCount: 1 });
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: barraVol.x, y: barraVol.y, button: 'left', clickCount: 1 });
  check('un clic en la barra pone el volumen a esa altura (40 %)', await hastaQue((s) => Math.abs(s.live.volume - 0.4) < 0.03), JSON.stringify((await estado()).live));
  // Un puntero que no es de verdad (clic simulado, sin puntero activo que capturar) lanzaba y dejaba la barra muerta y sin foco.
  const enBarra = (f) => run(`const r = document.querySelector('#r-zona .vol').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height * ${f} };`);
  await run("const b = document.querySelector('#r-zona .vol'); const r = b.getBoundingClientRect(); const o = { pointerId: 777, bubbles: true, clientX: r.left + r.width / 2, clientY: r.top + r.height * 0.8 }; b.dispatchEvent(new PointerEvent('pointerdown', o)); b.dispatchEvent(new PointerEvent('pointerup', o)); return true;");
  check('un puntero simulado (que no se puede capturar) también mueve el volumen (20 %) y deja el foco en la barra', await hastaQue((s) => Math.abs(s.live.volume - 0.2) < 0.03) && await run("return document.activeElement === document.querySelector('#r-zona .vol')"), JSON.stringify((await estado()).live));
  await tecla('ArrowUp');
  check('… y con ese foco, ↑ lo sube 5 puntos sin pulsar nada más', await hastaQue((s) => Math.abs(s.live.volume - 0.25) < 0.03), JSON.stringify((await estado()).live));
  const ini = await enBarra(0.7);
  await real('mouseMoved', ini.x, ini.y);
  await real('mousePressed', ini.x, ini.y, 'left');
  const fin = await enBarra(0.2);
  await real('mouseMoved', fin.x, fin.y, 'left');
  await real('mouseReleased', fin.x, fin.y, 'left');
  check('arrastrar con el ratón de verdad lleva el volumen de 30 % a 80 % (projection.volume)', await hastaQue((s) => Math.abs(s.live.volume - 0.8) < 0.03), JSON.stringify((await estado()).live));
  await real('mouseWheel', fin.x, fin.y, 'none', { deltaX: 0, deltaY: -240 });
  check('la rueda lo sube', await hastaQue((s) => s.live.volume > 0.805), JSON.stringify((await estado()).live));
  await real('mouseWheel', fin.x, fin.y, 'none', { deltaX: 0, deltaY: 240 });
  await real('mouseWheel', fin.x, fin.y, 'none', { deltaX: 0, deltaY: 240 });
  check('… y la rueda al otro lado lo baja', await hastaQue((s) => s.live.volume < 0.8), JSON.stringify((await estado()).live));
  // Las capas: la pila, de la 4 arriba a la 1, con lo que está al aire debajo; cada una con su interruptor.
  await m.accion(cookie, 'layers.set', { n: 1, kind: 'clock', data: { type: 'hora' }, visible: true });
  await m.accion(cookie, 'layers.set', { n: 3, kind: 'clock', data: { type: 'hora' }, visible: true });
  await hasta("document.querySelector('.lay[data-capa=\"3\"][aria-checked]')");
  check('la pila de capas va de la 4 (encima) a la 1, y debajo lo que está al aire', await run("return [...document.querySelectorAll('#r-zona .pile .lay')].map((e) => e.dataset.capa).join() === '4,3,2,1' && document.querySelector('#r-zona .pile > :last-child').classList.contains('base') && document.querySelector('#r-zona .base').textContent.includes('Juan 3:17')"));
  for (const n of [1, 3]) {
    await pulsar(`.lay[data-capa="${n}"]`);
    check(`el interruptor de la capa ${n} la apaga (layers.visible)`, await hastaQue((s) => s.layers.slots[n - 1].visible === false) && await hasta(`document.querySelector('.lay[data-capa="${n}"]')?.getAttribute('aria-checked') === 'false'`));
    await pulsar(`.lay[data-capa="${n}"]`);
    check(`… y la vuelve a encender`, await hastaQue((s) => s.layers.slots[n - 1].visible === true));
  }
  await pulsar('.lay.empty[data-capa="2"]');
  check('una capa vacía ofrece poner algo (lo de «Poner aquí» del módulo Capas)', await hasta("[...document.querySelectorAll('.menu button')].some((b) => b.textContent.includes('Hora'))"));
  await run("[...document.querySelectorAll('.menu button')].find((b) => b.textContent.includes('Hora'))?.click(); return true;");
  check('… y lo pone en esa capa (layers.set)', await hastaQue((s) => s.layers.slots[1].kind === 'clock'));
  await m.accion(cookie, 'layers.clear', { n: 2 });
  await m.accion(cookie, 'layers.clear', { n: 3 });
  // El ⋯ de una capa es un menú flotante más: se cierra al tocar fuera (con el ratón de verdad) y con Esc, no solo al elegir algo.
  const masCapa = await run("const b = document.querySelector('#r-zona .lay-mas[data-capa=\"1\"]'); if (!b) return null; const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 };");
  const abrirMas = async () => { await clicReal(masCapa?.x ?? 0, masCapa?.y ?? 0); const ok = await hasta("document.querySelector('.menu') && ['Poner otra cosa', 'Quitar'].every((x) => document.querySelector('.menu').textContent.includes(x))"); await sleep(250); return ok; }; // menu() engancha su cierre un instante después de abrirse
  check('el ⋯ de la capa 1 abre su menú (Poner otra cosa, Quitar…)', await abrirMas(), masCapa);
  await clicReal(20, 20);
  check('… un clic fuera lo cierra, sin elegir nada', await hasta("!document.querySelector('.menu')") && (await estado()).layers.slots[0].kind === 'clock');
  await abrirMas();
  await tecla('Escape');
  check('… y Esc también', await hasta("!document.querySelector('.menu')"));
  await pulsar('.lay[data-capa="1"]');
  await hastaQue((s) => s.layers.slots[0].visible === false);
  check('los mandos del pasaje están en la zona (versión, comparar, otro versículo)', await run("return Boolean(document.querySelector('#r-zona .vivo .live-controls .bible-bar'))"));

  // ---- «Sin conexión con Manna»: no sale al instante ni con la ventana oculta ----
  // macOS frena los temporizadores de una ventana tapada y la conexión en tiempo real se da por perdida sin estarlo (web/core/api.js,
  // 25 s sin nada); al volver, se rehace sola. La ventana espera 2 s a la vista antes de avisar. El corte se finge desde la página:
  // un EventSource que, mientras `__red` sea true, apunta a un puerto cerrado (y el evento «online» obliga a abrir uno nuevo).
  paso = 'conexión perdida';
  await run("window.__red = false; const Real = window.EventSource; window.EventSource = class extends Real { constructor(u, o) { super(window.__red ? 'http://127.0.0.1:9/x' : u, o); } }; return true;");
  const sinConexion = "[...document.querySelectorAll('.air-h .toast .tx')].some((e) => e.textContent.startsWith('Sin conexión'))";
  const cortar = () => run("window.__red = true; window.dispatchEvent(new Event('online')); return true;");
  const devolver = () => run("window.__red = false; return true;");
  await cortar();
  await sleep(600);
  check('un corte a la vista no avisa al instante (espera 2 s por si vuelve solo)', !(await run(`return ${sinConexion}`)));
  check('… y si sigue, avisa «Sin conexión con Manna: reconectando…»', await hasta(sinConexion, 6000));
  await devolver();
  check('… y el aviso se va al volver la conexión', await hasta(`!(${sinConexion})`, 15000));
  await run("Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' }); return true;");
  await cortar();
  await sleep(3500);
  check('con la ventana oculta, perder la conexión no muestra el aviso', !(await run(`return ${sinConexion}`)));
  await run("delete document.visibilityState; document.dispatchEvent(new Event('visibilitychange')); return true;");
  check('… al volver a primer plano con la conexión aún caída, avisa a los 2 s', await hasta(sinConexion, 6000));
  await devolver();
  check('… y se va cuando la conexión vuelve', await hasta(`!(${sinConexion})`, 15000));

  // ---- T3: Orden, Biblia y Buscar ----
  paso = 'T3 Orden';
  check('el Orden muestra el orden en uso como línea de tiempo, con sus secciones', await hasta(`document.querySelectorAll('.tl-it').length === 3 && document.querySelectorAll('.tl-sec').length === 2 && document.querySelector('.tl-it.on .tag.live')`));
  await pulsar(`.tl-main[data-id="${romanos.id}"]`);
  check('un toque prepara la fila, con su «Proyectar» y sin cambiar lo que está al aire', await hasta(`document.querySelector('.tl-it.marked .tl-go')`) && enAire(juan.id)(await estado()));
  await pulsar('.tl-it.marked .tl-go');
  check('«Proyectar» la pone al aire (order.show)', await hastaQue(enAire(romanos.id)));
  await run(`document.querySelector('.tl-main[data-id="${salmo.id}"]').click(); await new Promise((r) => setTimeout(r, 120)); document.querySelector('.tl-main[data-id="${salmo.id}"]').click(); return true;`);
  check('doble toque proyecta', await hastaQue(enAire(salmo.id)));
  await run(`document.querySelector('.tl-main[data-id="${juan.id}"]').focus(); return true;`);
  await tecla('Enter');
  check('Intro sobre la fila proyecta', await hastaQue(enAire(juan.id)));

  paso = 'T3 Biblia';
  await pulsar('[data-modulo="biblia"]');
  await hasta("document.getElementById('cita')");
  await run("const i = document.getElementById('cita'); i.value = 'jn 3 16'; i.dispatchEvent(new Event('input', { bubbles: true })); i.closest('form').requestSubmit(); return true;");
  check('una cita escrita abre el capítulo, elige el versículo y muestra su texto', await hasta("document.querySelector('.vrow[data-verso=\"16\"][aria-pressed=\"true\"]')?.textContent.includes('Porque de tal manera') && document.querySelector('[data-cap=\"3\"][aria-pressed=\"true\"]')"));
  await pulsar('[data-act="proyectar"]');
  check('«Proyectar» pone el pasaje al aire, fuera del orden (projection.show)', await hastaQue((s) => s.projection.item?.reference === 'Juan 3:16' && !s.projection.item.source.orderId));
  const antes = (await estado()).order.items.length;
  await pulsar('[data-act="alorden"]');
  check('«Añadir al orden» lo pone al final (order.add)', await hastaQue((s) => s.order.items.length === antes + 1));
  await hasta("document.querySelector('[data-act=\"deshacer\"]')");
  await pulsar('[data-act="deshacer"]');
  check('«Deshacer» lo quita (order.remove)', await hastaQue((s) => s.order.items.length === antes));
  await run("const i = document.getElementById('cita'); i.value = 'jn 3 99'; i.closest('form').requestSubmit(); return true;");
  check('un versículo que no existe no da resultados y dice por qué (el servidor lo explica)', await hasta("document.querySelector('.der .lempty')?.textContent.includes('Juan 3 tiene 36 versículos')"), await run("return document.querySelector('.der')?.textContent"));

  paso = 'T3 Buscar';
  await run("document.activeElement?.blur(); return true;");
  await tecla('k', { ctrl: true });
  check('Ctrl+K abre «Buscar en todo»', await hasta("document.getElementById('buscar').open && document.activeElement?.id === 'q'"));
  await run("const q = document.getElementById('q'); q.value = 'sal 23'; q.dispatchEvent(new Event('input', { bubbles: true })); return true;");
  check('encuentra la cita en la Biblia', await hasta("document.querySelector('#res .ri')?.textContent.includes('Salmos 23')"));
  await tecla('Enter', { shift: true });
  check('Mayús+Intro la proyecta y cierra', await hastaQue((s) => s.projection.item?.reference?.startsWith('Salmos 23')) && !(await run("return document.getElementById('buscar').open")));
  await tecla('k', { ctrl: true });
  await run("const q = document.getElementById('q'); q.value = 'romanos'; q.dispatchEvent(new Event('input', { bubbles: true })); return true;");
  check('encuentra lo del orden de hoy', await hasta("document.querySelector('#res .rg')?.textContent.includes('Orden de hoy')"));
  await tecla('Enter');
  check('Intro lo prepara en el Orden, sin proyectarlo', await hasta(`document.querySelector('.tl-it.marked .tl-main[data-id="${romanos.id}"]')`) && (await aire()).item?.reference?.startsWith('Salmos 23'));
  await tecla('k', { ctrl: true });
  await tecla('Escape');
  check('Esc cierra «Buscar en todo»', !(await run("return document.getElementById('buscar').open")));
  await sleep(300);
  check('las pruebas de uso, sin errores de JavaScript', !errores().length, errores());
  limpiar();


  // ---- Encargo 2 ----
  // Elegir archivos en un campo, como en la ventana del sistema; pulsar una entrada de un menú por su texto.
  const elegirArchivos = async (sel, files) => {
    const doc = await chrome.send('DOM.getDocument', {});
    const input = await chrome.send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: sel });
    if (!input.result?.nodeId) throw new Error(`no está ${sel}`);
    await chrome.send('DOM.setFileInputFiles', { nodeId: input.result.nodeId, files });
  };
  // Espera a que el menú tenga esa entrada (puede abrirse tras una orden al servidor) y la pulsa; si no llega, falla.
  const menuItem = async (texto) => {
    const sel = `[...document.querySelectorAll('.menu button')].find((x) => x.textContent.includes(${JSON.stringify(texto)}))`;
    if (!await hasta(sel)) throw new Error(`no está en el menú: ${texto} (menú: ${await run("return document.querySelector('.menu')?.textContent || 'ninguno'")})`);
    await run(`${sel}.click(); return true;`);
  };
  const escribir = (sel, valor) => run(`const i = document.querySelector(${JSON.stringify(sel)}); if (!i) throw new Error('no está ${sel.replace(/'/g, '')}'); i.focus(); i.value = ${JSON.stringify(valor)}; i.dispatchEvent(new Event('input', { bubbles: true })); return true;`);
  const enAireTipo = (kind) => (s) => s.projection.item?.kind === kind;
  const raton = (type, x, y, boton = 'none', modifiers = 0) => chrome.send('Input.dispatchMouseEvent', { type, x, y, button: boton, clickCount: boton === 'none' ? 0 : 1, modifiers });
  const clic = async (x, y, modifiers = 0) => { await raton('mousePressed', x, y, 'left', modifiers); await raton('mouseReleased', x, y, 'left', modifiers); };
  const caja = (sel) => run(`const r = document.querySelector(${JSON.stringify(sel)})?.getBoundingClientRect(); return r && { x: r.left + r.width / 2, y: r.top + r.height / 2, l: r.left, t: r.top, r: r.right, b: r.bottom };`);

  // ---- Orden: prepararlo aquí mismo (V2) ----
  // Cada orden y botón nuevo se pulsa de verdad: añadir, nombre, subir y bajar, quitar, arrastrar, cita rápida, «Todo» y los
  // órdenes guardados. Al terminar, el orden en uso es el de antes y queda como estaba (lo siguen usando las capturas).
  paso = 'Orden: preparar';
  const raton0 = (type, x, y, boton = 'none') => chrome.send('Input.dispatchMouseEvent', { type, x, y, button: boton, clickCount: boton === 'none' ? 0 : 1 });
  const caja0 = (sel) => run(`const r = document.querySelector(${JSON.stringify(sel)})?.getBoundingClientRect(); return r && { x: r.left + r.width / 2, y: r.top + r.height / 2, l: r.left, t: r.top, r: r.right, b: r.bottom };`);
  const ids = (s) => s.order.items.map((i) => i.id);
  const nombre0 = (await estado()).order.name;
  const orig = (await estado()).order.active;
  await pulsar('[data-modulo="orden"]');
  check('Orden: el título es el nombre del orden, con su fecha, sus elementos y «En uso»', await hasta(`document.querySelector('.ord-tit .pt')?.textContent === ${JSON.stringify(nombre0)} && /3 elementos/.test(document.querySelector('.ord-sub')?.textContent) && document.querySelector('.ord-sub .tag')?.textContent === 'En uso'`));
  check('… con «Este orden», «Órdenes» y «Favoritos» y «Añadir»', await run("return [...document.querySelectorAll('.ord-bar .seg button')].map((b) => b.textContent).join('|') === 'Este orden|Órdenes|Favoritos' && Boolean(document.querySelector('[data-act=\"anadir\"]'))"));
  await pulsar('[data-act="anadir"]');
  check('«Añadir» ofrece la cita, Biblia, Himnario, Medios, Textos, Sitios, una sección y las citas de un texto', await hasta("document.querySelector('.menu')") && await run("const t = [...document.querySelectorAll('.menu button')].map((b) => b.textContent).join('|'); return ['Una cita bíblica', 'Desde la Biblia', 'Desde el Himnario', 'Desde Medios', 'Desde Textos', 'Desde Sitios', 'Una sección', 'Citas de un texto o documento'].every((x) => t.includes(x));"));
  await menuItem('Desde el Himnario');
  check('… «Desde el Himnario» abre ese módulo', await hasta("document.querySelector('#hymq')"));
  await pulsar('[data-modulo="orden"]');
  await hasta("document.querySelector('[data-act=\"anadir\"]')");
  await pulsar('[data-act="anadir"]');
  await menuItem('Una cita bíblica');
  check('… «Una cita bíblica» lleva el foco al campo de abajo', await hasta("document.activeElement?.id === 'ord-cita'"));
  await pulsar('[data-act="anadir"]');
  await menuItem('Una sección');
  await hasta("document.querySelector('.modal input')");
  await escribir('.modal input', 'Despedida');
  await pulsar('.modal .btn.primary');
  check('… «Una sección» la pone al final (order.addSection)', await hastaQue((s) => s.order.items.at(-1)?.kind === 'section' && s.order.items.at(-1).title === 'Despedida'));
  const despedida = (await estado()).order.items.at(-1);
  check('… y sale en la línea con su ⋯', await hasta(`document.querySelector('.tl-sec .mas[data-id="${despedida.id}"]')`));

  await pulsar(`.tl-it .mas[data-id="${romanos.id}"]`);
  await menuItem('Cambiar el nombre');
  await hasta("document.querySelector('.modal input')");
  await escribir('.modal input', 'Confianza');
  await pulsar('.modal .btn.primary');
  check('el ⋯ de una fila cambia su nombre (order.rename)', await hastaQue((s) => s.order.items.find((i) => i.id === romanos.id)?.title === 'Confianza') && await hasta(`document.querySelector('.tl-main[data-id="${romanos.id}"] b')?.textContent === 'Confianza'`));
  await pulsar(`.tl-it .mas[data-id="${romanos.id}"]`);
  await menuItem('Cambiar el nombre');
  await hasta("document.querySelector('.modal input')");
  await escribir('.modal input', '');
  await pulsar('.modal .btn.primary');
  check('… y vacío vuelve al nombre original', await hastaQue((s) => s.order.items.find((i) => i.id === romanos.id)?.title === romanos.title), romanos.title);
  await pulsar(`.tl-it .mas[data-id="${juan.id}"]`);
  await menuItem('Bajar');
  check('«Bajar» lo pasa detrás del siguiente (order.move)', await hastaQue((s) => ids(s).indexOf(juan.id) === ids(s).indexOf(romanos.id) + 1));
  await pulsar(`.tl-it .mas[data-id="${juan.id}"]`);
  await menuItem('Subir');
  check('«Subir» lo devuelve a su sitio', await hastaQue((s) => ids(s).indexOf(juan.id) === ids(s).indexOf(romanos.id) - 1));

  // La cita rápida: al final, sin salir de la línea; con «;», la lista para revisarlas; si no la entiende, lo dice.
  await escribir('#ord-cita', 'sal 23 1');
  await run("document.getElementById('ord-cita').closest('form').requestSubmit(); return true;");
  check('la cita rápida añade al final del orden (order.add) y vacía el campo', await hastaQue((s) => /Salmos 23:1/.test(s.order.items.at(-1)?.title || '')) && await hasta("document.getElementById('ord-cita').value === ''"));
  const extra = (await estado()).order.items.at(-1);
  await escribir('#ord-cita', 'zzz 9');
  await run("document.getElementById('ord-cita').closest('form').requestSubmit(); return true;");
  check('… una cita que no entiende, lo dice con un aviso', await hasta("document.getElementById('toast')?.textContent.includes('No reconozco')"));
  await escribir('#ord-cita', 'jn 3 16; sal 23 1');
  await run("document.getElementById('ord-cita').closest('form').requestSubmit(); return true;");
  check('… con «;» abre la lista para revisar las citas', await hasta("document.querySelector('.modal .review-box, .review-box')"));
  await tecla('Escape');
  await hasta("!document.querySelector('.modal-backdrop')");
  await run("const i = document.getElementById('ord-cita'); i.value = ''; return true;");

  // Arrastrar: la última fila, antes de la de Romanos (la raya de «antes» se ve mientras se arrastra).
  await run(`document.querySelector('.tl-it[data-drag="${extra.id}"]').scrollIntoView({ block: 'end' }); return true;`);
  await sleep(200);
  const de0 = await caja0(`.tl-it[data-drag="${extra.id}"] .tl-main`);
  const hacia0 = await caja0(`.tl-it[data-drag="${romanos.id}"]`);
  await raton0('mousePressed', de0.x, de0.y, 'left');
  const ayY = hacia0.t + 8;
  for (let i = 1; i <= 8; i += 1) await raton0('mouseMoved', de0.x + ((hacia0.x - de0.x) * i) / 8, de0.y + ((ayY - de0.y) * i) / 8, 'left');
  check('arrastrar una fila: la etiqueta la sigue y la raya de «antes» marca dónde cae', await hasta(`document.querySelector('.drag-ghost') && document.querySelector('.tl-it.drop-before[data-drag="${romanos.id}"].drop-column')`));
  await raton0('mouseReleased', hacia0.x, ayY, 'left');
  await sleep(500); // tras soltar, drag.js ignora los clics 400 ms
  check('… soltarla la pone antes de Romanos (order.move con su puesto)', await hastaQue((s) => ids(s).indexOf(extra.id) === ids(s).indexOf(romanos.id) - 1), JSON.stringify(ids(await estado())));

  // Quitar: lo que está al aire no se puede quitar, con su motivo; lo demás, sí.
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  await hasta(`document.querySelector('.tl-it.on[data-drag="${juan.id}"]')`);
  await pulsar(`.tl-it .mas[data-id="${juan.id}"]`);
  await hasta("document.querySelector('.menu')");
  check('«Quitar» sale desactivado en lo que está al aire, y dice por qué', await run("const b = [...document.querySelectorAll('.menu button')].find((x) => x.textContent.includes('Quitar')); return Boolean(b?.disabled && b.textContent.includes('Está al aire'));"));
  await tecla('Escape');
  await pulsar(`.tl-it .mas[data-id="${extra.id}"]`);
  await menuItem('Quitar');
  check('«Quitar» saca la fila (order.remove)', await hastaQue((s) => !ids(s).includes(extra.id)));
  await pulsar(`.tl-sec .mas[data-id="${despedida.id}"]`);
  await menuItem('Quitar');
  check('… y también una sección', await hastaQue((s) => !ids(s).includes(despedida.id)));

  // La tecla de menú abre el ⋯ de la fila con el foco; el campo de la cita vacío deja pasar ← →; «Todo» prepara el elemento entero.
  await run(`document.querySelector('.tl-main[data-id="${salmo.id}"]').focus(); return true;`);
  await tecla('ContextMenu');
  check('con el foco en una fila, la tecla de menú abre su ⋯ (Subir, Bajar, Quitar…)', await hasta("document.querySelector('.menu') && ['Cambiar el nombre', 'Subir', 'Bajar', 'Quitar'].every((x) => document.querySelector('.menu').textContent.includes(x))"));
  await tecla('Escape');
  await run("document.activeElement?.blur(); return true;");
  await run("document.getElementById('ord-cita').focus(); return true;");
  await tecla('ArrowRight');
  check('el campo de la cita, vacío, deja pasar → a lo que está al aire', await hastaQue(enAire(juan.id, 1)));
  await tecla('ArrowLeft');
  await hastaQue(enAire(juan.id, 0));
  await run("document.activeElement?.blur(); return true;");
  await pulsar(`.tl-step[data-todo][data-id="${juan.id}"]`);
  check('«Todo» (antes del 1) prepara el elemento entero, con «Proyectar»', await hasta(`document.querySelector('.tl-it.marked .tl-go') && document.querySelector('.tl-todo.marked .tag.prep')`) && enAire(juan.id, 0)(await estado()));
  await pulsar('.tl-it.marked .tl-go');
  check('… y «Proyectar» lo pone al aire entero (order.show sin paso)', await hastaQue((s) => s.projection.item?.source?.orderId === juan.id && s.projection.item.source.step == null));
  await m.accion(cookie, 'order.show', { id: juan.id, step: 1 });
  await hasta(`document.querySelector('.tl-todo:not(.cur)')`);
  await run(`document.querySelector('.tl-step[data-todo][data-id="${juan.id}"]').focus(); return true;`);
  await tecla('Enter');
  check('… y con Intro sobre «Todo», igual', await hastaQue((s) => s.projection.item?.source?.orderId === juan.id && s.projection.item.source.step == null));
  check('… y «Todo» queda marcado como lo que está al aire', await hasta(`document.querySelector('.tl-todo.cur')`));

  // «Órdenes» y «Favoritos»: «Nuevo orden», la estrella, abrir otro y «Usar este orden».
  await pulsar('[data-vista="ordenes"]');
  check('«Órdenes» muestra los órdenes por semanas, con el abierto marcado y «En uso»', await hasta(`document.querySelector('.ord-sem h3') && document.querySelector('.ord-fila.open .tag')?.textContent === 'En uso' && document.querySelector('.ord-fila.open .ord-main b')?.textContent === ${JSON.stringify(nombre0)}`));
  await pulsar('[data-act="nuevoorden"]');
  await hasta("document.querySelector('.ord-form')");
  await escribir('.ord-form input:not([type=date])', 'Culto de jóvenes');
  await pulsar('.ord-form .btn.primary');
  check('«Nuevo orden» lo crea (order.create) y pasa a «Este orden»', await hastaQue((s) => s.orders.list.some((o) => o.name === 'Culto de jóvenes' && o.id === s.orders.editing)) && await hasta("document.querySelector('[data-vista=\"este\"][aria-pressed=\"true\"]')"));
  const otro = (await estado()).orders.editing;
  check('… como no está en uso, dice «Estás preparando…» y el que sí lo está, sin AL AIRE', await hasta(`document.querySelector('.ord-nota')?.textContent.includes('Estás preparando «Culto de jóvenes»') && document.querySelector('.ord-nota').textContent.includes(${JSON.stringify(`«${nombre0}»`)}) && !document.querySelector('#r-panel .tag.live, #r-panel .tl-it.on')`));
  check('… vacío, dice cómo empezar (Añadir, la cita y «Órdenes»), sin la interfaz anterior', await hasta("document.querySelector('.lempty')?.textContent.includes('Añadir') && document.querySelector('.lempty').textContent.includes('Órdenes') && !document.querySelector('.lempty').textContent.includes('anterior')"));
  await pulsar('[data-act="veruso"]');
  check('«Ver el que está en uso» abre el que lo está (order.open)', await hastaQue((s) => s.orders.editing === orig) && await hasta("!document.querySelector('.ord-nota')"));
  await pulsar('[data-vista="ordenes"]');
  await hasta(`document.querySelector('[data-act="favorito"][data-id="${otro}"]')`);
  await pulsar(`[data-act="favorito"][data-id="${otro}"]`);
  check('la estrella lo marca como favorito (order.favorite)', await hastaQue((s) => s.orders.list.find((o) => o.id === otro)?.favorite === true) && await hasta(`document.querySelector('[data-act="favorito"][data-id="${otro}"]')?.getAttribute('aria-pressed') === 'true'`));
  await pulsar('[data-vista="favoritos"]');
  check('«Favoritos» muestra solo los marcados', await hasta(`document.querySelectorAll('.ord-fila').length === 1 && document.querySelector('.ord-main[data-id="${otro}"]')`));
  await pulsar(`.ord-main[data-id="${otro}"]`);
  check('un toque en la fila lo abre para prepararlo (order.open) y pasa a «Este orden»', await hastaQue((s) => s.orders.editing === otro) && await hasta("document.querySelector('[data-vista=\"este\"][aria-pressed=\"true\"]') && document.querySelector('.ord-nota')"));
  await pulsar('.ord-nota [data-act="usar"]');
  await hasta("document.querySelector('.modal [data-act=\"confirmar\"]')");
  await pulsar('.modal [data-act="confirmar"]');
  check('«Usar este orden» pregunta y lo pone en uso (order.use)', await hastaQue((s) => s.order.active === otro) && await hasta("!document.querySelector('.ord-nota') && document.querySelector('.ord-sub .tag')?.textContent === 'En uso'"));
  await pulsar('[data-vista="ordenes"]');
  await hasta(`document.querySelector('[data-act="usarorden"][data-id="${orig}"]')`);
  await pulsar(`[data-act="usarorden"][data-id="${orig}"]`);
  await hasta("document.querySelector('.modal [data-act=\"confirmar\"]')");
  await pulsar('.modal [data-act="confirmar"]');
  check('«Usar» en la fila devuelve el de antes a la cola', await hastaQue((s) => s.order.active === orig));
  await pulsar(`.ord-main[data-id="${orig}"]`);
  await hastaQue((s) => s.orders.editing === orig);
  await hasta("document.querySelector('[data-vista=\"este\"][aria-pressed=\"true\"]')");
  await pulsar('[data-vista="ordenes"]');
  await hasta(`document.querySelector('[data-act="mas"][data-id="${otro}"]')`);
  await pulsar(`[data-act="mas"][data-id="${otro}"]`);
  await menuItem('Eliminar');
  await hasta("document.querySelector('.modal [data-act=\"confirmar\"]')");
  await pulsar('.modal [data-act="confirmar"]');
  check('«Eliminar» pregunta y borra el orden (order.deleteOrder)', await hastaQue((s) => !s.orders.list.some((o) => o.id === otro)));
  await pulsar('[data-vista="este"]');
  await hasta(`document.querySelector('.tl-it')`);
  await sleep(300);
  check('el orden queda como estaba y la línea de tiempo sigue con sus 3 elementos y 2 secciones', await run("return document.querySelectorAll('.tl-it').length === 3 && document.querySelectorAll('.tl-sec').length === 2"));
  check('Orden: preparar, sin errores de JavaScript', !errores().length, errores());
  limpiar();

  paso = 'encargo 2: módulos';
  for (const mod of ['himnario', 'medios', 'textos', 'web', 'atajos']) {
    await pulsar(`[data-modulo="${mod}"]`);
    check(`el módulo ${mod} abre con su cabecera, sin «próxima entrega»`, await hasta("document.getElementById('mod-t') && !document.getElementById('r-panel').textContent.includes('próxima entrega')"));
  }

  paso = 'Biblia';
  // La Biblia completa: libro y capítulos a la izquierda (quietos), la lista de versículos a la derecha, buscar palabras,
  // tramos, teclado, comparar y poner en una capa. Cada toque, con el ratón de verdad.
  const versiones = (await estado()).bible.versions;
  const otraVersion = versiones.find((x) => x.id !== biblia);
  const ayuda = (sel) => run(`document.querySelector(${JSON.stringify(sel)})?.scrollIntoView({ block: 'nearest' }); return true;`);
  const tocarVerso = async (n, mod = 0) => { await ayuda(`[data-verso="${n}"]`); const c = await caja(`[data-verso="${n}"]`); await clic(c.x, c.y, mod); };
  const elegidos = "[...document.querySelectorAll('.vrow[aria-pressed=\"true\"]')].map((b) => b.dataset.verso).join(',')";
  const titulo = "document.querySelector('.pf-t b')?.textContent";
  const buscarPalabras = async (texto) => { await escribir('#cita', texto); await run("document.getElementById('cita').closest('form').requestSubmit(); return true;"); };
  await pulsar('[data-modulo="biblia"]');
  await pulsar('[data-quitar="libro"]');
  check('Biblia sin libro: Antiguo y Nuevo con los libros a la izquierda, y a la derecha la ayuda de cómo buscar', await hasta("document.querySelector('.bib-body .izq [data-testamento]') && document.querySelector('.bib-body .izq [data-libro]') && document.querySelector('.bib-body .der').textContent.includes('Cómo buscar')"));
  check('… y los recientes, que ya tienen algo', await hasta("document.querySelector('.der [data-reciente]')"));
  await pulsar('[data-testamento="nt"]');
  await pulsar('[data-libro="43"]');
  check('un libro deja a la izquierda solo sus capítulos, en botones de 48 px o más, con el libro y su ×', await hasta("document.querySelectorAll('.izq [data-cap]').length === 21 && document.querySelector('.izq [data-quitar=\"libro\"]') && ![...document.querySelectorAll('.izq [data-cap]')].some((b) => b.getBoundingClientRect().height < 48) && !document.querySelector('.izq [data-libro]')"));
  check('… y a la derecha dice «Elige un capítulo»', await run("return document.querySelector('.der').textContent.includes('Elige un capítulo')"));
  const pos0 = await caja('[data-cap="8"]');
  const c3 = await caja('[data-cap="3"]');
  await clic(c3.x, c3.y);
  check('elegir un capítulo pone a la derecha todos sus versículos, con su texto entero', await hasta("document.querySelectorAll('.der [data-verso]').length === 36 && document.querySelector('.der [data-verso=\"16\"]').textContent.includes('Porque de tal manera amó Dios al mundo') && document.querySelector('[data-cap=\"3\"][aria-pressed=\"true\"]')"));
  const pos1 = await caja('[data-cap="8"]');
  check('… y los capítulos no se mueven de sitio', pos0 && pos1 && Math.abs(pos0.l - pos1.l) < 1 && Math.abs(pos0.t - pos1.t) < 1);
  check('… ya no están la rejilla de números ni «Otro capítulo»', await run("return !document.querySelector('.ngrid.big, [data-otro], .preview')"));
  check('… cada columna se desplaza por su cuenta', await run("const a = document.querySelector('.izq .bscroll'), b = document.querySelector('.der .bscroll'); return getComputedStyle(a).overflowY === 'auto' && getComputedStyle(b).overflowY === 'auto' && b.scrollHeight > b.clientHeight"));
  await tocarVerso(16);
  check('un toque elige un versículo', await hasta(`${elegidos} === '16' && ${titulo} === 'Juan 3:16'`), await run(`return ${elegidos}`));
  await tocarVerso(18, 8);
  check('Mayús+clic elige un tramo', await hasta(`${elegidos} === '16,17,18' && ${titulo} === 'Juan 3:16-18'`), await run(`return ${elegidos}`));
  await pulsar('[data-act="varios"]');
  await tocarVerso(5);
  check('«Varios»: el primer toque marca el inicio y lo dice', await hasta(`${elegidos} === '5' && document.querySelector('.vt').textContent.includes('Desde el 5')`));
  await tocarVerso(7);
  check('… y el segundo, el final del tramo', await hasta(`${elegidos} === '5,6,7' && ${titulo} === 'Juan 3:5-7'`));
  await pulsar('[data-act="mas"]');
  check('«+» suma un versículo al final', await hasta(`${elegidos} === '5,6,7,8'`));
  await pulsar('[data-act="menos"]');
  check('«−» quita el último', await hasta(`${elegidos} === '5,6,7'`));
  await pulsar('[data-act="varios"]');
  await run("const a = document.querySelector('[data-verso=\"16\"]'); a.click(); await new Promise((r) => setTimeout(r, 120)); document.querySelector('[data-verso=\"16\"]').click(); return true;");
  check('doble toque en un versículo lo proyecta (projection.show)', await hastaQue((s) => s.projection.item?.reference === 'Juan 3:16' && !s.projection.item.source.orderId));
  check('… y la lista lo marca «AL AIRE»', await hasta("document.querySelector('.der [data-verso=\"16\"] .tag.live')"));
  await run("document.querySelector('[data-verso=\"16\"]').focus(); return true;");
  await tecla('ArrowDown');
  check('↓ pasa al versículo siguiente', await hasta(`${elegidos} === '17'`));
  await tecla('Enter');
  check('Intro proyecta lo elegido', await hastaQue((s) => s.projection.item?.reference === 'Juan 3:17' && !s.projection.item.source.orderId));
  await tocarVerso(36);
  await run("document.querySelector('[data-verso=\"36\"]').focus(); return true;");
  await tecla('ArrowDown');
  check('↓ desde el último versículo pasa al capítulo siguiente', await hasta(`document.querySelector('[data-cap="4"][aria-pressed="true"]') && ${elegidos} === '1' && ${titulo} === 'Juan 4:1'`), await run(`return ${elegidos}`));
  await tecla('ArrowUp');
  check('↑ desde el primero vuelve al último del capítulo anterior', await hasta(`document.querySelector('[data-cap="3"][aria-pressed="true"]') && ${elegidos} === '36'`));
  await run("document.activeElement?.blur(); return true;");
  await tecla('/');
  check('«/» lleva el foco al campo de la cita', await hasta("document.activeElement?.id === 'cita'"));
  await tecla('Escape');
  await run("document.activeElement?.blur(); return true;");

  paso = 'Biblia: buscar';
  await buscarPalabras('Dios');
  check('buscar una palabra muestra los resultados a la derecha, con lo encontrado resaltado', await hasta("document.querySelectorAll('.der [data-hit]').length > 5 && document.querySelector('.der [data-hit] mark') && document.querySelector('.der [data-en=\"all\"][aria-pressed=\"true\"]') && !document.querySelector('.der [data-verso]')"));
  check('… dice en qué versión busca', await run("return document.querySelector('.der .list > .ps')?.textContent.includes('Reina') || false"));
  const sinFiltro = await run("return document.querySelectorAll('.der [data-hit]').length");
  await pulsar('[data-en="nt"]');
  check('el filtro «Nuevo» deja solo resultados del Nuevo Testamento', await hasta("document.querySelector('.der [data-en=\"nt\"][aria-pressed=\"true\"]') && document.querySelectorAll('.der [data-hit]').length > 0 && [...document.querySelectorAll('.der [data-hit]')].every((b) => Number(b.dataset.hit.split('.')[0]) >= 40)"));
  await pulsar('[data-en="ot"]');
  check('… y «Antiguo», solo los del Antiguo', await hasta("document.querySelector('.der [data-en=\"ot\"][aria-pressed=\"true\"]') && document.querySelectorAll('.der [data-hit]').length > 0 && [...document.querySelectorAll('.der [data-hit]')].every((b) => Number(b.dataset.hit.split('.')[0]) < 40)"));
  await pulsar('[data-en="all"]');
  await hasta("document.querySelector('.der [data-en=\"all\"][aria-pressed=\"true\"]') && document.querySelector('[data-act=\"ver-mas\"]')");
  const pocos = await run("return document.querySelectorAll('.der [data-hit]').length");
  await pulsar('[data-act="ver-mas"]');
  check('«Ver más» trae más resultados', await hasta(`document.querySelectorAll('.der [data-hit]').length > ${pocos}`), `${sinFiltro} → ${pocos}`);
  const hit = await run("const b = document.querySelectorAll('.der [data-hit]')[2]; return b.dataset.hit;");
  const [, hc, hv] = hit.split('.').map(Number);
  await pulsar(`[data-hit="${hit}"]`);
  check('un toque en un resultado va a su capítulo con ese versículo elegido', await hasta(`document.querySelector('[data-cap="${hc}"][aria-pressed="true"]') && ${elegidos} === '${hv}' && !document.querySelector('.der [data-hit]')`), hit);
  await buscarPalabras('Dios');
  await hasta("document.querySelector('.der [data-hit]')");
  const hit2 = await run("return document.querySelectorAll('.der [data-hit]')[1].dataset.hit");
  const ref2 = await run("return document.querySelectorAll('.der [data-hit]')[1].title");
  await run(`const sel = '[data-hit="${hit2}"]'; document.querySelector(sel).click(); await new Promise((r) => setTimeout(r, 120)); (document.querySelector(sel) || document.querySelector('.vrow[aria-pressed="true"]')).click(); return true;`);
  check('doble toque en un resultado lo proyecta', await hastaQue((s) => s.projection.item?.reference === ref2 && !s.projection.item.source.orderId), ref2);
  await buscarPalabras('Dios');
  await hasta("document.querySelector('.der [data-hit]')");
  const hit3 = await run("return document.querySelectorAll('.der [data-hit]')[3].dataset.hit");
  const ref3 = await run("return document.querySelectorAll('.der [data-hit]')[3].title");
  await run(`document.querySelector('[data-hit="${hit3}"]').focus(); return true;`);
  await tecla('Enter');
  check('Intro sobre un resultado lo proyecta', await hastaQue((s) => s.projection.item?.reference === ref3 && !s.projection.item.source.orderId), ref3);
  await buscarPalabras('zzzqq');
  check('buscar lo que no existe lo dice, sin resultados', await hasta("document.querySelector('.der .lempty')?.textContent.includes('Sin resultados')"));
  await pulsar('[data-act="cerrar-busqueda"]');
  await buscarPalabras('jn 3:16-4:2');
  check('una cita que cruza de capítulo llega en trozos, uno por capítulo', await hasta("document.querySelectorAll('.der [data-pieza]').length === 2"));
  await pulsar('.der [data-pieza="Juan 4:1-2"]');
  check('… y cada trozo lleva a su capítulo con sus versículos elegidos', await hasta(`document.querySelector('[data-cap="4"][aria-pressed="true"]') && ${elegidos} === '1,2'`));
  await buscarPalabras('zzzqq');
  await hasta("document.querySelector('.der .lempty')");
  await pulsar('[data-act="cerrar-busqueda"]');
  check('cerrar los resultados vuelve a la lectura', await hasta("document.querySelector('.der [data-verso]') && !document.querySelector('.der [data-en]')"));

  paso = 'Biblia: comparar y capa';
  check('hay dos versiones para comparar (la RV1909 y la de prueba)', Boolean(otraVersion), versiones.map((x) => x.id));
  if (otraVersion) {
    await run("const i = document.getElementById('cita'); i.value = 'jn 3 16'; i.closest('form').requestSubmit(); return true;");
    await hasta("document.querySelector('.vrow[data-verso=\"16\"][aria-pressed=\"true\"]')");
    await pulsar('[data-act="comparar"]');
    check('«Comparar» pide la segunda versión y la disposición', await hasta("document.querySelector('.cmpbar [data-act=\"version2\"]') && document.querySelectorAll('.cmpbar [data-disp]').length === 2"));
    check('… y bajo el versículo elegido sale el de la segunda versión', await hasta("document.querySelector('.der [data-verso=\"16\"] .tx.cmp')?.textContent.includes('Porque tanto amó Dios')"), await run("return document.querySelector('.der [data-verso=\"16\"]')?.textContent"));
    await pulsar('[data-disp="rows"]');
    check('… «Una sobre otra» se recuerda', await hasta("document.querySelector('[data-disp=\"rows\"][aria-pressed=\"true\"]')"));
    await pulsar('[data-act="proyectar"]');
    check('con Comparar, «Proyectar» pone al aire el tipo compare con su disposición', await hastaQue((s) => s.projection.item?.kind === 'compare' && s.projection.item.layout === 'rows' && s.projection.item.sides?.length === 2));
    const nOrden = (await estado()).order.items.length;
    await pulsar('[data-act="alorden"]');
    check('… y «Añadir al orden» manda compare', await hastaQue((s) => s.order.items.length === nOrden + 1 && s.order.items.at(-1).kind === 'compare'));
    await hasta("document.querySelector('[data-act=\"deshacer\"]')");
    await pulsar('[data-act="deshacer"]');
    await hastaQue((s) => s.order.items.length === nOrden);
  }
  await pulsar('[data-act="capa"]');
  await menuItem('Capa 2');
  check('«Poner en una capa» llama a layers.set con el pasaje', await hastaQue((s) => s.layers.slots[1].kind === 'verses' && s.layers.slots[1].data?.ref?.verseStart === 16));
  await m.accion(cookie, 'layers.clear', { n: 2 });
  if (otraVersion) await pulsar('[data-act="comparar"]');
  await hasta("!document.querySelector('.cmpbar')");
  check('la Biblia, sin errores de JavaScript', !errores().length, errores());
  limpiar();

  paso = 'Himnario';
  await pulsar('[data-modulo="himnario"]');
  check('Himnario: el catálogo de /api/hymns (9 himnos con video)', await hasta("document.querySelectorAll('#r-panel .hrow').length === 9"), await run("return document.querySelectorAll('#r-panel .hrow').length"));
  await escribir('#hymq', 'brilla la lámpara');
  check('… la búsqueda encuentra un himno por su letra', await hasta(`document.querySelector('#r-panel .hrow')?.dataset.n === '2'`));
  await pulsar('#r-panel .hrow[data-n="2"]');
  check('… elegir uno muestra su letra en la ficha', await hasta("document.querySelector('.dtl .parts')?.textContent.includes('brilla la lámpara encendida')"));
  check('… la pista sale desactivada sin ffmpeg, diciendo por qué', await run("const b = document.querySelector('[data-pista=\"instrumental\"]'); return b?.disabled && b.title.includes('ffmpeg')"));
  await pulsar('#r-panel [data-act="proyectar"]');
  check('… «Proyectar» pone el himno cantado al aire (projection.show, song)', await hastaQue((s) => s.projection.item?.kind === 'song' && s.projection.item.number === 2));
  check('… y su fila dice AL AIRE', await hasta("document.querySelector('.hrow[data-n=\"2\"] .tag.live')"));
  check('… sus mandos en la zona no repiten el volumen (el fijo ya está a la derecha)', await hasta("!!document.querySelector('.air-view .vmandos .clip-time') && !!document.querySelector('#r-zona .fx .vol') && ![...document.querySelectorAll('#r-zona .volume')].some((v) => v.offsetParent)"));
  check('… y su letra para seguirla, con la última estrofa marcada', await hasta("document.querySelector('#r-zona .lyrs')?.textContent.includes('brilla la lámpara encendida') && document.querySelector('#r-zona .stz.last .tag')?.textContent === 'Última'"), await run("return document.querySelector('#r-zona .vivo')?.innerText.slice(0, 200)"));
  check('… Cantado y Pista a lo ancho, la pista desactivada sin ffmpeg', await run("const b = document.querySelector('#r-zona [data-track=\"instrumental\"]'); return document.querySelector('#r-zona [data-track=\"vocal\"]')?.getAttribute('aria-pressed') === 'true' && b?.disabled"));
  await pulsar('[data-act="fav"]');
  check('… la estrella lo marca como favorito (hymns.favorite)', await hastaQue((s) => (s.hymns.favorites || []).includes(2)));
  await escribir('#hymq', '');
  await pulsar('[data-act="avisos"]');
  check('… «N avisos» abre la lista de lo que conviene revisar en la carpeta', await hasta("document.querySelectorAll('.modal li').length > 0"));
  await tecla('Escape');
  await hasta("!document.querySelector('.modal')");
  await pulsar('[data-vista="favoritos"]');
  check('… y la vista Favoritos lo muestra', await hasta("document.querySelectorAll('#r-panel .hrow').length === 1 && document.querySelector('#r-panel .hrow').dataset.n === '2'"));
  const ordenAntes = (await estado()).order.items.length;
  await pulsar('#r-panel [data-act="alorden"]');
  check('… «Añadir al orden» lo pone al final (order.add, song)', await hastaQue((s) => s.order.items.length === ordenAntes + 1 && s.order.items.at(-1).kind === 'song'));
  await pulsar('[data-vista="letras"]');
  check('… «Letras sin música» lista solo los que tienen diapositivas', await hasta("document.querySelectorAll('#r-panel .hrow').length === 4"));
  await pulsar('#r-panel .hrow[data-n="9"]');
  check('… con sus diapositivas en la ficha', await hasta("document.querySelectorAll('.lthumbs .lthumb').length === 4"));
  await pulsar('.lthumb[data-i="1"]');
  check('… y tocar una la proyecta desde ahí (lyrics)', await hastaQue((s) => s.projection.item?.kind === 'lyrics' && s.projection.item.number === 9 && s.projection.item.source?.step === 1));
  // La cabecera sigue el paso: el título dice «N de 4» y el subtítulo, lo mismo (antes decía siempre el número del himno).
  check('la cabecera de «Letras sin música» dice «Diapositiva 2 de 4», igual que el título', await hasta("document.getElementById('air-t').textContent.endsWith('· 2 de 4') && document.querySelector('.air-h .air-t span').textContent.startsWith('Diapositiva 2 de 4 ')"), await subtituloAire());
  await pulsar('.lthumb[data-i="2"]');
  check('… y con la siguiente, «3 de 4»', await hasta("document.getElementById('air-t').textContent.endsWith('· 3 de 4') && document.querySelector('.air-h .air-t span').textContent.startsWith('Diapositiva 3 de 4 ')"), await subtituloAire());
  const letraOrden = (await m.accion(cookie, 'order.add', { kind: 'lyrics', data: { number: 9 } })).body.result;
  await m.accion(cookie, 'order.show', { id: letraOrden.id, step: 3 });
  check('… y dentro del orden, igual: «Diapositiva 4 de 4 · del orden»', await hasta("document.querySelector('.air-h .air-t span').textContent === 'Diapositiva 4 de 4 · del orden'"), await subtituloAire());
  await m.accion(cookie, 'order.remove', { id: letraOrden.id });
  await pulsar('[data-vista="categorias"]');
  check('… «Categorías»: cabeceras plegables con su rango y su cuenta, y la sección encima', await hasta("document.querySelectorAll('#r-panel .hcat-h[aria-expanded]').length > 1 && /\\d{3}/.test(document.querySelector('#r-panel .hcat-h .num')?.textContent || '') && document.querySelector('#r-panel .hcat-sec')"));
  const abiertasAntes = await run("return document.querySelectorAll('#r-panel .hcat-h[aria-expanded=\"true\"]').length");
  await pulsar('#r-panel .hcat-h[aria-expanded="false"]');
  check('… tocar una cerrada la abre y muestra sus himnos', await hasta(`document.querySelectorAll('#r-panel .hcat-h[aria-expanded="true"]').length === ${abiertasAntes} + 1`));
  await pulsar('#r-panel [data-act="todas"]');
  check('… «Abrir todas» / «Cerrar todas»', await hasta(`document.querySelectorAll('#r-panel .hcat-h[aria-expanded="true"]').length !== ${abiertasAntes} + 1`));
  await pulsar('[data-vista="todos"]');
  await run("document.activeElement?.blur(); return true;");
  await tecla('7');
  check('… teclear una cifra la lleva al buscador', await hasta("document.activeElement?.id === 'hymq' && document.getElementById('hymq').value === '7'"));
  await escribir('#hymq', '');

  // ---- Los mandos sobre la vista (reproducir y pausar, y el avance de lo que suena), con el ratón de verdad ----
  paso = 'mandos sobre la vista';
  await m.accion(cookie, 'projection.show', { kind: 'song', data: { number: 3 } });
  await m.accion(cookie, 'projection.control', { playing: true });
  await hastaQue((s) => s.projection.item?.number === 3 && s.live?.state?.clock?.playing);
  const VM = "document.querySelector('.air-view .vmandos')";
  const seVen = `(${VM} && !${VM}.hidden && getComputedStyle(${VM}).opacity === '1')`;
  const escondidos = `(${VM} && !${VM}.hidden && getComputedStyle(${VM}).opacity === '0')`;
  const vista = await caja('.air-view');
  await raton('mouseMoved', 5, 5);
  await raton('mouseMoved', vista.x - 40, vista.y - 30);
  check('mandos sobre la vista: aparecen al mover el puntero sobre ella', await hasta(seVen));
  check('… con reproducir y pausar y el avance con su tiempo', await run(`const v = ${VM}; return Boolean(v && /^(Pausar|Reproducir|Otra vez)$/.test(v.querySelector('button')?.getAttribute('aria-label')) && v.querySelector('input[type=range][aria-label="Avance"]') && v.querySelectorAll('.clip-time').length === 2)`));
  await clic(vista.x - 40, vista.y - 30);
  check('… un clic dentro del video los esconde', await hasta(escondidos));
  check('… y no cambia nada al aire: sigue sonando', (await estado()).live?.state?.clock?.playing === true && (await aire()).mode === 'live');
  await raton('mouseMoved', vista.x - 39, vista.y - 30); // el temblor de la mano al soltar el clic
  await sleep(350);
  check('… siguen escondidos con el puntero quieto (un temblor de 1 px no cuenta)', await run(`return ${escondidos}`));
  await raton('mouseMoved', vista.x, vista.y - 20);
  check('… moverlo los vuelve a mostrar', await hasta(seVen));
  await raton('mouseMoved', 5, 5);
  check('… y salir de la vista los esconde', await hasta(escondidos));
  await raton('mouseMoved', vista.x, vista.y);
  await hasta(seVen);
  const pausa = await caja('.air-view .vmandos button');
  const sonaba = (await estado()).live?.state?.clock?.playing === true;
  if (pausa) await clic(pausa.x, pausa.y);
  check('… pausar desde la vista (projection.control)', sonaba && Boolean(pausa) && await hastaQue((s) => s.live?.state?.clock?.playing === false), JSON.stringify({ sonaba, live: (await estado()).live?.state }));
  check('… y el botón lo dice: Reproducir', await hasta(`${VM}.querySelector('button')?.getAttribute('aria-label') === 'Reproducir'`));
  // Lo que se ve en cada sitio, por su nombre: nada se repite, y la zona se queda con lo que complementa.
  const nombres = (sel) => `[...document.querySelectorAll('${sel} :is(button, input, select)')].filter((el) => el.getClientRects().length).map((el) => el.getAttribute('aria-label') || el.textContent.trim() || el.title)`;
  const reparto = await run(`return { vista: ${nombres('.air-view')}, zona: ${nombres('#r-zona')} };`);
  check('ningún mando aparece a la vez en la vista y en la zona', reparto && reparto.vista.length >= 2 && !reparto.vista.some((n) => reparto.zona.includes(n)) && !reparto.zona.some((n) => /^(Pausar|Reproducir|Otra vez|Avance)$/.test(n)), JSON.stringify(reparto));
  check('… la zona se queda con Cantado o Pista, sin el principio ni ±10 s (el avance ya está en la vista)', reparto && ['Cantado', 'Pista'].every((n) => reparto.zona.includes(n)) && !['Volver al principio', '−10', '+10'].some((n) => reparto.zona.includes(n)), JSON.stringify(reparto?.zona));
  await raton('mouseMoved', 5, 5);
  await hasta(escondidos);
  await run("document.querySelector('#r-zona button:not([disabled])')?.focus(); return true;");
  await chrome.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, modifiers: MOD.shift });
  await chrome.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, modifiers: MOD.shift });
  check('… con el teclado se llega a ellos (Mayús+Tab desde la zona), y con el foco dentro se ven', await hasta(`document.activeElement?.closest('.vmandos') && ${seVen}`), await run("return document.activeElement?.outerHTML.slice(0, 120)"));
  // Sobre un video blanco y sobre uno negro: el texto a 4,5:1 y los iconos a 3:1, en los dos temas.
  const contraste = `(() => {
    const v = ${VM}; const rgba = (c) => { const n = c.match(/[\\d.]+/g).map(Number); return [n[0], n[1], n[2], n[3] ?? 1]; };
    const lum = (c) => { const [r, g, b] = c.slice(0, 3).map((x) => { x /= 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    const razon = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
    const fondo = rgba(getComputedStyle(v).backgroundColor);
    const sobre = (base) => base.map((c, i) => fondo[i] * fondo[3] + c * (1 - fondo[3]));
    const texto = rgba(getComputedStyle(v.querySelector('.clip-time')).color);
    const icono = rgba(getComputedStyle(v.querySelector('button')).color);
    return [[255, 255, 255], [0, 0, 0]].map((base) => [razon(texto, sobre(base)), razon(icono, sobre(base))]);
  })()`;
  const medidas = [];
  for (const tema of ['light', 'dark']) medidas.push(await run(`document.documentElement.dataset.theme = '${tema}'; return ${contraste};`));
  await run("document.documentElement.dataset.theme = 'light'; return true;");
  check('… se leen sobre un video blanco y uno negro, en claro y en oscuro (texto 4,5:1, iconos 3:1)', medidas.every((t) => t && t.every(([tx, ico]) => tx >= 4.5 && ico >= 3)), JSON.stringify(medidas));
  await tecla('2', { ctrl: true });
  await hasta("document.getElementById('app').dataset.tab === 'explorador'");
  await sleep(300);
  const chica = await caja('.air-view');
  await raton('mouseMoved', chica.x - 10, chica.y - 10);
  check('… en la vista pequeña del Explorador también aparecen, y caben en ella', await hasta(seVen) && await run(`const a = document.querySelector('.air-view').getBoundingClientRect(); const b = ${VM}.getBoundingClientRect(); return b.width > 120 && b.left >= a.left && b.right <= a.right && b.top >= a.top && b.bottom <= a.bottom;`));
  await clic(chica.x - 10, chica.y - 10);
  check('… y un clic los esconde', await hasta(escondidos));
  await tecla('3', { ctrl: true });
  await hasta("document.getElementById('app').dataset.tab === 'navegador'");
  await sleep(300);
  const nave = await caja('.air-view');
  await raton('mouseMoved', nave.x + 20, nave.y); // en el mismo sitio que el clic de antes no contaría: no se movió
  check('… y en la del Navegador', await hasta(seVen));
  await raton('mouseMoved', 5, 5);
  await tecla('1', { ctrl: true });
  await hasta("document.getElementById('app').dataset.tab === 'control'");

  paso = 'Medios';
  await pulsar('[data-modulo="medios"]');
  check('Medios: sin nada, lo dice', await hasta("document.querySelector('#r-panel .lempty')"));
  await elegirArchivos('#m-subir', [ARCH.png]);
  await hasta("document.querySelector('.modal .btn.primary:not(:disabled)')", 10000);
  await pulsar('.modal .btn.primary');
  check('… «Subir» una imagen la deja en Medios', await hastaQue((s) => s.media.images.length === 1, 15000));
  const imagen = (await estado()).media.images[0];
  check('… con su tarjeta y su vista', await hasta(`document.querySelector('.mcard[data-id="${imagen.id}"] .proj')`));
  check('… en su sección, «Imágenes»', await hasta(`document.querySelector('.msec[aria-label="Imágenes"] .mcard[data-id="${imagen.id}"]')`));
  await pulsar('[data-act="vista"]');
  check('… «Ver en lista»', await hasta("document.querySelector('.msecs[data-vista=\"lista\"]')"));
  await pulsar('[data-act="vista"]');
  check('… y de vuelta en cuadrícula', await hasta("document.querySelector('.msecs[data-vista=\"cuadricula\"]')"));
  await pulsar('[data-act="youtube"]');
  check('… «YouTube» abre la ventana para pegar los enlaces', await hasta("document.querySelector('.modal textarea')"));
  await tecla('Escape');
  await hasta("!document.querySelector('.modal')");
  await pulsar(`.mcard[data-id="${imagen.id}"]`);
  await pulsar('#r-panel [data-act="proyectar"]');
  check('… «Proyectar» la pone al aire (image)', await hastaQue(enAireTipo('image')));
  check('… y la zona tiene sus mandos de imagen (el mapa con el encuadre, el zoom y Completa o Llenar)', await hasta("document.querySelector('#r-zona .vivo .zctl .nav') && document.querySelector('#r-zona .vivo .zctl [data-fit=\"cover\"]')"));
  await pulsar('#r-zona [data-fit="cover"]');
  check('… «Llenar» desde la zona (projection.control)', await hastaQue((s) => s.live?.state?.fit === 'cover'), JSON.stringify((await estado()).live?.state));
  await pulsar(`[data-act="mas"][data-id="${imagen.id}"]`);
  await menuItem('Cambiar el nombre');
  await hasta("document.querySelector('.modal input')");
  await escribir('.modal input', 'Logo de Nueva Vida');
  await pulsar('.modal .btn.primary');
  check('… «Cambiar el nombre» (media.rename)', await hastaQue((s) => s.media.images[0].name === 'Logo de Nueva Vida'));
  await pulsar('[data-act="nuevacat"]');
  await hasta("document.querySelector('.modal input')");
  await escribir('.modal input', 'Anuncios');
  await pulsar('.modal .btn.primary');
  check('… una categoría nueva (media.categoryAdd)', await hastaQue((s) => s.media.categories.length === 1));
  await pulsar(`[data-act="mas"][data-id="${imagen.id}"]`);
  await menuItem('Anuncios');
  check('… y mover a ella (media.categoryMove)', await hastaQue((s) => s.media.categories[0].items.includes(imagen.id)));
  // Otra imagen, en Principal, arrastrada hasta la ficha de «Anuncios»; allí, «Mover antes» la pone primera.
  await elegirArchivos('#m-subir', [ARCH.png]);
  await hasta("document.querySelector('.modal .btn.primary:not(:disabled)')", 10000);
  await pulsar('.modal .btn.primary');
  await hastaQue((s) => s.media.images.length === 2, 15000);
  const imagen2 = (await estado()).media.images.find((x) => x.id !== imagen.id);
  await hasta(`document.querySelector('.mcard[data-id="${imagen2.id}"]')`);
  const de = await caja(`.mcard[data-id="${imagen2.id}"]`);
  const hacia = await caja('.fchip[data-category]:not([data-category=""])');
  await raton('mousePressed', de.x, de.y, 'left');
  for (let i = 1; i <= 8; i += 1) await raton('mouseMoved', de.x + ((hacia.x - de.x) * i) / 8, de.y + ((hacia.y - de.y) * i) / 8, 'left');
  await raton('mouseReleased', hacia.x, hacia.y, 'left');
  await sleep(500); // tras soltar, drag.js ignora los clics 400 ms
  check('… arrastrar una tarjeta hasta una categoría la lleva a ella (media.categoryMove)', await hastaQue((s) => s.media.categories[0].items.includes(imagen2.id)), JSON.stringify((await estado()).media.categories));
  await pulsar('.fchip[data-category]:not([data-category=""])');
  await pulsar(`[data-act="mas"][data-id="${imagen2.id}"]`);
  await menuItem('Mover antes');
  check('… «Mover antes» la pone primera (media.order)', await hastaQue((s) => s.media.categories[0].items[0] === imagen2.id), JSON.stringify((await estado()).media.categories));
  await pulsar('.fchip[data-category=""]');
  if (conFfmpeg) {
    await elegirArchivos('#m-subir', [ARCH.mp4]);
    await hasta("document.querySelector('.modal .btn.primary:not(:disabled)')", 10000);
    await pulsar('.modal .btn.primary');
    check('… «Subir» un video lo deja en Medios', await hastaQue((s) => s.media.videos.length === 1 && s.media.videos[0].status === 'ready', 20000), JSON.stringify((await estado()).media.videos));
    const video = (await estado()).media.videos[0];
    await pulsar('[data-filtro="videos"]');
    await hasta(`document.querySelector('.mcard[data-id="${video.id}"]')`);
    await pulsar(`.mcard[data-id="${video.id}"]`);
    check('… elegido, su vista previa muda y «Añadir subtítulos»', await hasta("document.querySelector('#r-panel .mprev video') && document.querySelector('#r-panel [data-act=\"subtitulos\"]')"));
    await elegirArchivos('#r-panel .melg input[type=file]', [ARCH.vtt]);
    check('… subir un .vtt le pone subtítulos, con la marca CC', await hastaQue((s) => Boolean(s.media.videos[0].subtitles), 8000) && await hasta(`document.querySelector('.mcard[data-id="${video.id}"] .bdg')?.textContent.includes('CC')`));
    await pulsar('#r-panel [data-act="quitarsubs"]');
    check('… «Quitar los subtítulos» (media.subtitlesRemove)', await hastaQue((s) => !s.media.videos[0].subtitles));
    await pulsar('#r-panel [data-act="proyectar"]');
    check('… un video al aire (video): reproducir y el avance sobre la vista y, sin subtítulos, nada más en la zona', await hastaQue(enAireTipo('video')) && await hasta("document.querySelector('.air-view .vmandos button') && document.getElementById('r-zona').classList.contains('sinvivo')"));
    await pulsar(`[data-act="mas"][data-id="${video.id}"]`);
    await menuItem('Quitar');
    await hasta("document.querySelector('.modal .btn.danger')");
    await pulsar('.modal .btn.danger');
    check('… «Quitar» lo saca de Medios (media.remove)', await hastaQue((s) => s.media.videos.length === 0), JSON.stringify({ videos: (await estado()).media.videos.length, aviso: await run("return document.getElementById('toast')?.textContent"), modal: await run("return document.querySelector('.modal')?.textContent") }));
  } else console.log('… (sin ffmpeg en este equipo: se salta el video)');
  await pulsar('[data-filtro="presentaciones"]');
  await elegirArchivos('#m-subir', [ARCH.pdf]);
  await hasta("document.querySelector('.modal .btn.primary:not(:disabled)')", 15000);
  await pulsar('.modal .btn.primary');
  check('… «Subir» un PDF lo deja como presentación de 3 diapositivas', await hastaQue((s) => s.slides.decks.length === 1 && s.slides.decks[0].pages === 3, 30000));
  const deck = (await estado()).slides.decks[0];
  await hasta(`document.querySelector('.mcard[data-id="${deck.id}"]')`);
  await pulsar(`.mcard[data-id="${deck.id}"]`);
  check('… elegirla muestra sus diapositivas', await hasta("document.querySelectorAll('#r-panel .lthumb').length === 3"));
  await pulsar('#r-panel .lthumb[data-i="1"]');
  check('… y tocar una la proyecta desde ahí (slides)', await hastaQue((s) => s.projection.item?.kind === 'slides' && s.projection.item.source?.step === 1));
  check('… la zona muestra la de antes y la de después, del mismo tamaño', await hasta("document.querySelectorAll('#r-zona .sth img').length === 2") && await run("const [a, b] = [...document.querySelectorAll('#r-zona .sth .th')].map((e) => e.getBoundingClientRect()); return a.width > 80 && Math.abs(a.width - b.width) < 1 && Math.abs(a.height - b.height) < 1"));
  await pulsar('#r-zona .sth[data-dir="1"]');
  check('… «Después» pasa a la siguiente diapositiva', await hastaQue((s) => s.projection.item?.kind === 'slides' && s.projection.item.source?.step === 2));
  check('… y en la última no hay después', await hasta("document.querySelector('#r-zona .sth[data-dir=\"1\"]')?.disabled"));
  await pulsar('#r-zona .sth[data-dir="-1"]');
  check('… «Antes» vuelve a la anterior', await hastaQue((s) => s.projection.item?.kind === 'slides' && s.projection.item.source?.step === 1));
  check('la cabecera de una presentación dice por cuál diapositiva va (2 de 3)', await hasta("document.getElementById('air-t').textContent.endsWith('2 de 3') && document.querySelector('.air-h .air-t span').textContent.startsWith('Diapositiva 2 de 3')"), await subtituloAire());

  paso = 'Textos';
  await pulsar('[data-modulo="textos"]');
  await pulsar('[data-act="nuevo"]');
  await hasta("document.getElementById('t-texto')");
  const guardarOff = "document.querySelector('[data-act=\"guardar\"]').disabled";
  check('Textos: «Guardar» está desactivado mientras no hay cambios sin guardar', await run(`return ${guardarOff}`));
  await escribir('#t-texto', 'Bienvenidos a casa\n\nHoy celebramos juntos');
  check('… y se activa al cambiar algo', await run(`return !${guardarOff}`));
  await pulsar('[data-act="guardar"]');
  check('Textos: escribir y «Guardar» (texts.save)', await hastaQue((s) => s.texts.list.length === 1));
  check('… y «Guardar» vuelve a desactivarse al guardar', await hasta(guardarOff));
  check('… con sus dos partes a la vista', await hasta("document.querySelectorAll('#r-panel .txtprev p').length === 2"));
  await pulsar('#r-panel [data-act="proyectar"]');
  check('… «Proyectar» lo pone al aire (text)', await hastaQue(enAireTipo('text')));
  check('… la zona lee sus partes con el texto entero, y «Todo junto»', await hasta("document.querySelectorAll('#r-zona .lec').length === 2 && document.querySelector('#r-zona .lec[data-n=\"2\"] .x')?.textContent === 'Hoy celebramos juntos' && document.querySelector('#r-zona [data-act=\"todo\"]')"));
  await pulsar('#r-zona .lec[data-n="2"]');
  check('… tocar la segunda parte la pone al aire', await hastaQue((s) => s.projection.item?.kind === 'text' && s.projection.item.source?.step === 1));
  await pulsar('#r-zona [data-act="todo"]');
  check('… y «Todo junto», el texto entero', await hastaQue((s) => s.projection.item?.kind === 'text' && s.projection.item.source?.step == null));
  await pulsar('[data-act="nuevo"]');
  await pulsar('[data-estilo="fixed"]');
  await escribir('#t-texto', 'Culto en vivo');
  await pulsar('[data-act="capa"]');
  await menuItem('Capa 2');
  check('… un texto fijo va en una capa (layers.set, fixed)', await hastaQue((s) => s.layers.slots[1]?.kind === 'fixed'));
  const textoFijo = (await estado()).texts.list.find((t) => t.style === 'fixed');
  await pulsar(`[data-act="mas"][data-id="${textoFijo.id}"]`);
  await menuItem('Eliminar');
  await hasta("document.querySelector('.modal .btn.danger')");
  await pulsar('.modal .btn.danger');
  check('… y «Eliminar» lo quita (texts.remove)', await hastaQue((s) => s.texts.list.length === 1));
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  await hastaQue(enAireTipo('verses'));
  await sleep(500); // el panel se repinta con lo que llega de capas y de lo al aire: el foco, después
  await run("document.querySelector('#r-panel .prow').focus(); return true;");
  await tecla('Enter');
  check('Textos: Intro sobre un texto de la lista lo proyecta', await hastaQue(enAireTipo('text')));

  paso = 'Sitios';
  await pulsar('[data-modulo="web"]');
  await pulsar('[data-act="agregar"]');
  await hasta("document.getElementById('w-url')");
  await escribir('#w-url', `${SITIO}/ok`);
  await escribir('#w-nombre', 'Anuncios en línea');
  await pulsar('.modal .btn.primary');
  check('Sitios: «Agregar» una página (web.add)', await hastaQue((s) => s.web.pages.length === 1));
  await pulsar('[data-act="agregar"]');
  await hasta("document.getElementById('w-url')");
  await escribir('#w-url', `${SITIO}/bloqueada`);
  await pulsar('.modal .btn.primary');
  check('… una que no se deja mostrar dentro dice que va en su propia ventana', await hastaQue((s) => s.web.pages.length === 2) && await hasta("[...document.querySelectorAll('#r-panel .prow')].some((r) => r.textContent.includes('en su propia ventana'))"));
  const pagina = (await estado()).web.pages.find((x) => x.name === 'Anuncios en línea');
  await pulsar(`.prow[data-id="${pagina.id}"]`);
  check('… elegirla la muestra en 16:9', await hasta("document.querySelector('#r-panel .side-sticky .proj')"));
  await pulsar('#r-panel [data-act="proyectar"]');
  check('… «Proyectar» la pone al aire (web)', await hastaQue(enAireTipo('web')));
  check('… una página que se maneja con el ratón no tiene mandos en la zona: la ocupa el bloque fijo', await hasta("document.getElementById('r-zona').classList.contains('sinvivo')"));

  paso = 'Temporizador en la zona';
  const reloj = (await m.accion(cookie, 'time.save', { type: 'timer', title: 'Ofrenda', seconds: 300 })).body.result?.id;
  const elReloj = (st) => (st.time?.timers || []).find((t) => t.id === reloj);
  await m.accion(cookie, 'projection.show', { kind: 'clock', data: { id: reloj } });
  check('un temporizador al aire: cuatro teclas grandes en la zona, sin repetir su cuenta (ya está en la vista)', await hasta("document.querySelectorAll('#r-zona .tiles .tbtn').length === 4 && !/\\d:\\d\\d/.test(document.querySelector('#r-zona .tiles').textContent)"), await run("return document.querySelector('#r-zona .vivo')?.innerText"));
  const corria = Boolean(elReloj(await estado())?.clock?.playing);
  await pulsar('#r-zona [data-act="reloj"]');
  check(`… «${corria ? 'Pausar' : 'Empezar'}» (time.${corria ? 'pause' : 'start'})`, await hastaQue((st) => Boolean(elReloj(st)?.clock?.playing) !== corria));
  const dur = elReloj(await estado())?.clock?.duration;
  await pulsar('#r-zona [data-act="mas"]');
  check('… y +1 min (time.adjust)', await hastaQue((st) => elReloj(st)?.clock?.duration !== dur), JSON.stringify(elReloj(await estado())?.clock));
  await pulsar('#r-zona [data-act="reiniciar"]');
  check('… y «Reiniciar» (time.reset)', await hastaQue((st) => elReloj(st)?.clock?.playing === false || elReloj(st)?.clock?.position === 0), JSON.stringify(elReloj(await estado())?.clock));
  await m.accion(cookie, 'projection.show', { kind: 'clock', data: { type: 'hora' } });
  check('la hora no tiene mandos: lo vivo desaparece', await hasta("document.getElementById('r-zona').classList.contains('sinvivo')"));
  await m.accion(cookie, 'projection.show', { kind: 'web', data: { id: pagina.id } });
  await hastaQue(enAireTipo('web'));

  // ---- Tiempo (V10): el módulo, el aspecto con su vista previa y el manejo de las capas en la pila ----
  paso = 'Tiempo';
  await pulsar('[data-modulo="tiempo"]');
  const tm = (st, titulo) => (st.time?.timers || []).find((t) => t.title === titulo);
  const cnt = (id) => `document.querySelector('#r-panel .prow[data-id="${id}"] .cnt')?.textContent`;
  const cifras = (js) => `/^\\d+:\\d\\d/.test(${js})`;
  check('Tiempo: la lista trae la hora y los temporizadores, cada uno con su cuenta en cifras', await hasta(`${cifras(cnt('hora'))} && ${cifras(cnt(reloj))}`));
  await pulsar('[data-act="nuevo"]');
  await menuItem('Temporizador nuevo');
  await hasta("document.getElementById('tm-nombre')");
  await escribir('#tm-nombre', 'Prédica');
  await escribir('#tm-min', '2');
  await escribir('#tm-seg', '30');
  await pulsar('.modal .btn.primary');
  check('Tiempo: «Temporizador nuevo» lo crea con su duración (time.save)', await hastaQue((s) => tm(s, 'Prédica')?.type === 'timer' && tm(s, 'Prédica').seconds === 150));
  const predica = tm(await estado(), 'Prédica')?.id;
  const suyo = (st) => (st.time?.timers || []).find((t) => t.id === predica);
  check('… su fila muestra 2:30 y queda elegido', await hasta(`${cnt(predica)} === '2:30' && document.querySelector('#r-panel .prow[data-id="${predica}"]').getAttribute('aria-pressed') === 'true'`));
  await pulsar('[data-act="nuevo"]');
  await menuItem('Cronómetro nuevo');
  await hasta("document.getElementById('tm-nombre')");
  await escribir('#tm-nombre', 'Alabanza');
  await pulsar('.modal .btn.primary');
  check('… y «Cronómetro nuevo» (time.save, stopwatch)', await hastaQue((s) => tm(s, 'Alabanza')?.type === 'stopwatch'));
  const crono = tm(await estado(), 'Alabanza')?.id;
  await pulsar(`[data-act="reloj-play"][data-id="${predica}"]`);
  check('… «Empezar» desde la lista (time.start) y la cuenta baja sola, con el reloj del servidor', await hastaQue((s) => suyo(s)?.clock?.playing === true) && await hasta(`${cnt(predica)} !== '2:30'`, 4000), await run(`return ${cnt(predica)}`));
  await pulsar(`[data-act="mas"][data-id="${predica}"]`);
  await menuItem('Sumar 1 minuto');
  check('… «Sumar 1 minuto» desde su ⋯ (time.adjust)', await hastaQue((s) => suyo(s)?.clock?.duration === 210), JSON.stringify(suyo(await estado())?.clock));
  await pulsar(`[data-act="mas"][data-id="${predica}"]`);
  await menuItem('Reiniciar');
  check('… y «Reiniciar» (time.reset)', await hastaQue((s) => suyo(s)?.clock?.playing === false && suyo(s)?.clock?.position === 0), JSON.stringify(suyo(await estado())?.clock));
  await run(`document.querySelector('#r-panel .prow[data-id="${predica}"]').focus(); return true;`);
  await tecla('ContextMenu');
  check('… la tecla de menú abre el ⋯ de la fila con el foco', await hasta("document.querySelector('.menu')"));
  await tecla('Escape');
  // El aspecto: se ve en la vista previa (el tipo clock de verdad) y se recuerda.
  await pulsar(`.prow[data-id="${predica}"]`);
  await pulsar('[data-aspecto="style:anillo"]');
  check('Tiempo: cambiar el estilo se ve en la vista previa y este equipo lo recuerda', await hasta("document.querySelector('#r-panel .proj .clk')?.dataset.style === 'anillo'") && await run(`return localStorage.getItem('manna.tiempo.aspecto.${predica}')?.includes('anillo')`));
  await pulsar('[data-aspecto="size:m"]');
  await pulsar('[data-aspecto="place:tl"]');
  await pulsar('[data-aspecto="look:sutil"]');
  check('… y el tamaño, el sitio y el aspecto también', await hasta("(() => { const c = document.querySelector('#r-panel .proj .clk'); return c?.dataset.size === 'm' && c.dataset.place === 'tl' && c.dataset.look === 'sutil'; })()"));
  check('… los cinco estilos, los tres tamaños, los nueve sitios y los dos aspectos están a la mano', await run("return document.querySelectorAll('[data-aspecto^=\"style:\"]').length === 5 && document.querySelectorAll('[data-aspecto^=\"size:\"]').length === 3 && document.querySelectorAll('[data-aspecto^=\"place:\"]').length === 9 && document.querySelectorAll('[data-aspecto^=\"look:\"]').length === 2"));
  await pulsar('#r-panel [data-act="proyectar"]');
  check('… «Proyectar» lo pone al aire con ese aspecto en su data (projection.show, clock)', await hastaQue((s) => s.projection.item?.kind === 'clock' && s.projection.item.id === predica && s.projection.item.style === 'anillo' && s.projection.item.size === 'm'), JSON.stringify((await aire()).item));
  const nAntesOrden = (await estado()).order.items.length;
  await pulsar('#r-panel [data-act="alorden"]');
  check('… «Añadir al orden» lo pone al final (order.add)', await hastaQue((s) => s.order.items.length === nAntesOrden + 1 && s.order.items.at(-1).kind === 'clock'));
  await m.accion(cookie, 'order.remove', { id: (await estado()).order.items.at(-1).id });
  await pulsar('.prow[data-id="hora"]');
  await pulsar('[data-aspecto="format:24"]');
  check('Tiempo: la hora se ve en 24 h (sin «a. m.») y en 12 h (con ella)', await hasta(`!/m\\./.test(${cnt('hora')})`) && await (async () => { await pulsar('[data-aspecto="format:12"]'); return hasta(`/m\\./.test(${cnt('hora')})`); })());
  await pulsar(`.prow[data-id="${predica}"]`);
  // Poner en una capa y manejarlo desde la pila.
  await pulsar('#r-panel [data-act="capa"]');
  await menuItem('Capa 4');
  check('Capas: «Poner en una capa» lo pone en la 4 (layers.set)', await hastaQue((s) => s.layers.slots[3]?.kind === 'clock' && s.layers.slots[3].data?.id === predica));
  await m.accion(cookie, 'layers.visible', { n: 4, visible: true });
  const mas4 = '[data-act="capa-mas"][data-capa="4"]';
  check('… su fila de la pila muestra la cuenta en vivo (cifras), sin repetir lo de la lista', await hasta(cifras("document.querySelector('.lay[data-capa=\"4\"] [data-cuenta]')?.textContent")));
  await pulsar(mas4);
  await menuItem('Empezar');
  check('… su ⋯ empieza el temporizador (time.start) y la cuenta de la fila avanza', await hastaQue((s) => suyo(s)?.clock?.playing === true) && await hasta("document.querySelector('.lay[data-capa=\"4\"] [data-cuenta]')?.textContent !== '3:30'", 4000));
  await pulsar(mas4);
  await menuItem('Sumar 1 minuto');
  check('… «Sumar 1 minuto» (time.adjust)', await hastaQue((s) => suyo(s)?.clock?.duration === 270));
  await pulsar(mas4);
  await menuItem('Pausar');
  check('… «Pausar» (time.pause)', await hastaQue((s) => suyo(s)?.clock?.playing === false));
  await pulsar(mas4);
  await menuItem('Reiniciar');
  check('… y «Reiniciar» (time.reset)', await hastaQue((s) => suyo(s)?.clock?.position === 0));
  check('… la pila sigue de la 4 (encima) a la 1, con lo que está al aire debajo', await run("return [...document.querySelectorAll('#r-zona .pile .lay')].map((e) => e.dataset.capa).join() === '4,3,2,1' && document.querySelector('#r-zona .pile > :last-child').classList.contains('base')"));
  await pulsar(mas4);
  await menuItem('Quitar');
  check('… «Quitar» pregunta antes si está a la vista y no la quita todavía', await hasta("document.querySelector('.modal [data-act=\"quitar-capa\"]')") && (await estado()).layers.slots[3].kind === 'clock');
  await pulsar('.modal [data-act="quitar-capa"]');
  check('… y la quita al confirmar (layers.clear)', await hastaQue((s) => !s.layers.slots[3].kind));
  await m.accion(cookie, 'layers.set', { n: 3, kind: 'clock', data: { type: 'hora' }, visible: false });
  await hasta('document.querySelector(\'.lay[data-capa="3"]\')?.getAttribute(\'aria-checked\') === \'false\'');
  await pulsar('[data-act="capa-mas"][data-capa="3"]');
  await menuItem('Quitar');
  check('… una capa apagada se quita sin preguntar', await hastaQue((s) => !s.layers.slots[2].kind) && await run("return !document.querySelector('.modal')"));
  // Una página: «Recargar» (layers.reload) y el aviso de que su dirección no contesta.
  const efimero = http.createServer((req, res) => { res.setHeader('Content-Type', 'text/html; charset=utf-8'); res.end('<!doctype html><title>Efímera</title><body>Efímera</body>'); });
  await new Promise((ok) => { efimero.listen(0, '127.0.0.1', ok); });
  const sePerdio = (await m.accion(cookie, 'web.add', { url: `http://127.0.0.1:${efimero.address().port}/ok`, name: 'Se va' })).body.result;
  await m.accion(cookie, 'layers.set', { n: 3, kind: 'web', data: { id: sePerdio.id }, visible: true });
  await hastaQue((s) => s.layers.slots[2].ready === true);
  const uid0 = (await estado()).layers.slots[2].uid;
  await pulsar('[data-act="capa-mas"][data-capa="3"]');
  await menuItem('Recargar');
  check('Capas: «Recargar» una página (layers.reload) la carga otra vez', await hastaQue((s) => s.layers.slots[2].uid !== uid0));
  await pulsar('[data-act="capa-mas"][data-capa="1"]');
  check('… y «Recargar» no se ofrece en lo que no es una página web', await hasta("document.querySelector('.menu')") && await run("return ![...document.querySelectorAll('.menu button')].some((b) => b.textContent.includes('Recargar'))"));
  await tecla('Escape');
  efimero.close();
  efimero.closeAllConnections();
  await m.accion(cookie, 'layers.reload', { n: 3 });
  check('… una página que espera porque su dirección no contesta lo dice en su fila, con texto', await hasta("document.querySelector('.lay[data-capa=\"3\"] .aviso')?.textContent.includes('Esperando') && document.querySelector('.lay[data-capa=\"3\"]').title.includes('Esperando a que la página conteste')"), await run("return document.querySelector('.lay[data-capa=\"3\"]')?.textContent"));
  const efimeroTexto = (await m.accion(cookie, 'texts.save', { style: 'fixed', text: 'Se quitará', author: '' })).body.result?.id;
  await m.accion(cookie, 'layers.set', { n: 2, kind: 'fixed', data: { id: efimeroTexto }, visible: true });
  await m.accion(cookie, 'texts.remove', { id: efimeroTexto });
  check('… y lo que ya no está también', await hasta("document.querySelector('.lay[data-capa=\"2\"] .aviso') && document.querySelector('.lay[data-capa=\"2\"]').textContent.includes('Ya no está')"), await run("return document.querySelector('.lay[data-capa=\"2\"]')?.textContent"));
  for (const n of [2, 3]) await m.accion(cookie, 'layers.clear', { n });
  await m.accion(cookie, 'web.remove', { id: sePerdio.id });
  // Intro sobre un reloj de la lista lo proyecta; ⋯ → «Eliminar» pregunta antes.
  await m.accion(cookie, 'projection.show', { kind: 'web', data: { id: pagina.id } });
  await hastaQue(enAireTipo('web'));
  await run(`document.querySelector('#r-panel .prow[data-id="${reloj}"]').focus(); return true;`);
  await tecla('Enter');
  check('Tiempo: Intro sobre un reloj de la lista lo proyecta', await hastaQue((s) => s.projection.item?.kind === 'clock' && s.projection.item.id === reloj));
  await pulsar(`[data-act="mas"][data-id="${crono}"]`);
  await menuItem('Eliminar');
  check('… ⋯ → «Eliminar» pregunta antes', await hasta("document.querySelector('.modal .btn.danger')") && Boolean(tm(await estado(), 'Alabanza')));
  await pulsar('.modal .btn.danger');
  check('… y lo quita (time.remove)', await hastaQue((s) => !tm(s, 'Alabanza')));
  await m.accion(cookie, 'time.remove', { id: predica });
  check('Tiempo y capas, sin errores de JavaScript', !errores().length, errores());
  limpiar();
  await m.accion(cookie, 'projection.show', { kind: 'web', data: { id: pagina.id } });
  await hastaQue(enAireTipo('web'));

  paso = 'Atajos';
  await pulsar('[data-modulo="atajos"]');
  check('Atajos: ofrece el logo, los anuncios, la oración, la cuenta regresiva y la bienvenida', await hasta("['Logo de la iglesia', 'Anuncios', 'Oración', 'Cuenta regresiva', 'Bienvenida'].every((t) => document.getElementById('r-panel').textContent.includes(t))"));
  await pulsar('[data-atajo="Bienvenida"]');
  check('… guardar lo que está al aire como «Bienvenida»', await hasta("document.querySelector('.ata[data-id]')"));
  await m.accion(cookie, 'projection.show', verso(43, 3, 16));
  await pulsar('.ata[data-id]');
  check('… y tocarlo lo vuelve a poner al aire', await hastaQue(enAireTipo('web')));
  await ir('/ventana#pestana=control&modulo=atajos');
  await hasta("document.documentElement.dataset.listo === '1'");
  check('… sigue ahí al volver a abrir la ventana', await hasta("document.querySelector('.ata[data-id]')?.textContent.includes('Bienvenida')"));
  await m.accion(cookie, 'projection.show', verso(19, 23, 1));
  await hasta("!document.querySelector('[data-act=\"agregar-aire\"]')?.disabled");
  await pulsar('[data-act="agregar-aire"]');
  check('… «+ Agregar lo que está al aire»', await hasta("document.querySelectorAll('.ata[data-id]').length === 2"));
  await pulsar('.ata-w [data-act="quitar"]');
  check('… y quitar un atajo', await hasta("document.querySelectorAll('.ata[data-id]').length === 1"));

  paso = 'Explorador';
  limpiar();
  await tamano(1366, 768);
  await tecla('1', { ctrl: true });
  const A = async (ruta, opciones) => run(`const r = await fetch(${JSON.stringify(ruta)}, ${JSON.stringify(opciones || {})}); return { s: r.status, j: await r.json().catch(() => null) };`);
  const NOMBRES = "[...document.querySelectorAll('.xgrid .fcell')].map((c) => c.dataset.nombre)";
  const MARCADOS = "[...document.querySelectorAll('.xgrid .fcell[aria-pressed=\"true\"]')].map((c) => c.dataset.nombre)";
  const celda = (n) => `.xgrid .fcell[data-nombre=${JSON.stringify(n)}]`;
  const clicEn = async (n, modifiers = 0) => { await run(`document.querySelector(${JSON.stringify(celda(n))}).scrollIntoView({ block: 'nearest' }); return true;`); const c = await caja(celda(n)); await clic(c.x, c.y, modifiers); await sleep(80); };
  const doble = (n) => run(`document.querySelector(${JSON.stringify(celda(n))}).dispatchEvent(new MouseEvent('dblclick', { bubbles: true })); return true;`);
  const miga = "document.querySelector('.crumbs')?.textContent";
  const lugarAbierto = (nombre) => hasta(`${miga}?.startsWith(${JSON.stringify(nombre)}) && document.querySelector('.xgrid, .lempty')`);
  // Los discos que ve el servidor ahora, contra los de la pantalla: otras pruebas montan y sueltan discos a la vez, así que se compara con lo de ahora, sin esperar un número fijo.
  const discosApi = async () => (await A('/api/archivos/lugares')).j.lugares.filter((l) => l.tipo === 'disco').map((l) => l.nombre).sort();
  const discosPantalla = `[...document.querySelectorAll('.ex-side [data-grupo="discos"] .place')].map((p) => p.textContent).sort()`;
  await tecla('2', { ctrl: true });
  check('Explorador: se abre con los tres grupos y los lugares de prueba', await hasta(`[...document.querySelectorAll('.ex-side .grp')].map((g) => g.textContent).join() === 'Lugares,Discos,Favoritos' && [...document.querySelectorAll('.ex-side [data-grupo="lugares"] .place')].map((p) => p.textContent).join() === 'Imágenes,Descargas'`), await run("return document.querySelector('.ex-side').textContent"));
  let discosOk = false;
  for (let n = 0; n < 40 && !discosOk; n += 1, await sleep(200)) {
    const api = await discosApi();
    discosOk = await run(`const ui = ${discosPantalla}; return ${JSON.stringify(api)}.length ? ui.join('|') === ${JSON.stringify(api.join('|'))} : document.querySelector('.ex-side [data-grupo="discos"]').textContent.includes('Conecta una memoria o un disco');`);
  }
  check('… sin discos, una línea dice cómo conectar uno; con discos, los muestra con su nombre', discosOk, `${await discosApi()} / ${await run(discosPantalla)}`);
  check('… abre el primer lugar: las carpetas primero y lo oculto no aparece', await hasta(`${NOMBRES}.includes('Alabanza.png')`) && await run(`const n = ${NOMBRES}; return n[0] === 'Culto' && !n.some((x) => x.startsWith('.')) && !n.includes('.oculta.png');`), await run(`return ${NOMBRES}`));
  await run('performance.clearResourceTimings(); return true'); // el búfer de la página ya está lleno de lo anterior
  await doble('Culto');
  check('Explorador: una subcarpeta se abre con doble toque y la ruta lo dice', await hasta(`${miga} === 'ImágenesCulto' && ${NOMBRES}.join() === 'Mensaje.png'`), await run(`return ${miga}`));
  check('… pide las miniaturas y, si no llegan, deja el icono del tipo', await hasta("performance.getEntriesByType('resource').some((r) => r.name.includes('/api/archivos/miniatura') && r.name.includes('Culto'))") && await run("return [...document.querySelectorAll('.fcell[data-tipo=\"imagen\"]')].every((c) => c.querySelector('.fico .ic'))"));
  await pulsar('[data-act="atras"]');
  check('… «Atrás» vuelve y deja el foco en la carpeta de la que se salió', await hasta(`${miga} === 'Imágenes' && document.activeElement.dataset.nombre === 'Culto'`));
  await tecla('Enter');
  check('… Intro abre la carpeta con el foco, y Retroceso vuelve', await hasta(`${miga} === 'ImágenesCulto'`));
  await tecla('Backspace');
  check('… (Retroceso)', await hasta(`${miga} === 'Imágenes'`));
  await doble('Culto');
  await hasta(`${miga} === 'ImágenesCulto'`);
  await pulsar('[data-nivel="0"]');
  check('… y se vuelve tocando un nivel de la ruta', await hasta(`${miga} === 'Imágenes'`));
  await pulsar('[data-filtro="imagen"]');
  check('Explorador: el filtro por tipo deja las carpetas y solo las imágenes', await hasta(`${NOMBRES}.join() === 'Culto,Alabanza.png,Bienvenida.png,Cena.png'`), await run(`return ${NOMBRES}`));
  await pulsar('[data-filtro="todo"]');
  await hasta(`${NOMBRES}.includes('Notas.txt')`);
  const TODO = await run(`return ${NOMBRES}`);
  const UTILES = TODO.filter((n) => !['Culto', 'Notas.txt'].includes(n));
  check('… «Todo» los vuelve a mostrar', TODO.includes('Notas.txt') && TODO.includes('Culto'), TODO.join());
  // Elegir: un toque, Mayús (un tramo), Cmd (uno más) y «Elegir todo».
  await clicEn('Alabanza.png');
  check('Elegir: un toque elige un archivo y el pie lo cuenta', await run(`return ${MARCADOS}.join() === 'Alabanza.png' && document.querySelector('.ex-foot .pf-t b').textContent === '1 elegido'`));
  await clicEn('Cena.png', MOD.shift);
  const tramo = UTILES.slice(0, UTILES.indexOf('Cena.png') + 1);
  check('… Mayús elige el tramo hasta ahí', await run(`return ${MARCADOS}.join() === ${JSON.stringify(tramo.join())}`), await run(`return ${MARCADOS}`));
  await clicEn('Versión de prueba.xmm', MOD.meta);
  check('… Cmd suma uno más, y el pie ofrece cada destino con lo que le vale', await run(`return ${MARCADOS}.length === ${tramo.length + 1} && ['medios', 'biblias'].every((d) => document.querySelector('.ex-foot [data-act="importar-' + d + '"]'))`));
  await clicEn('Versión de prueba.xmm', MOD.meta);
  check('… Cmd sobre uno elegido lo quita', await run(`return ${MARCADOS}.length === ${tramo.length} && !document.querySelector('.ex-foot [data-act="importar-biblias"]')`));
  await clicEn('Bienvenida.png');
  check('… un toque sin teclas deja solo ese', await run(`return ${MARCADOS}.join() === 'Bienvenida.png'`));
  await clicEn('Notas.txt');
  check('… lo que no se importa (un .txt) no se elige y lo dice', await run(`const c = document.querySelector(${JSON.stringify(celda('Notas.txt'))}); return c.getAttribute('aria-disabled') === 'true' && !c.hasAttribute('aria-pressed') && c.title.includes('no se importa') && ${MARCADOS}.join() === 'Bienvenida.png'`));
  await pulsar('[data-act="todo"]');
  check('… «Elegir todo» elige todo lo que se puede importar', await run(`return ${MARCADOS}.length === ${UTILES.length}`), await run(`return ${MARCADOS}`));
  await pulsar('[data-act="quitar-eleccion"]');
  check('… «Quitar la elección» la deja vacía y el pie vuelve a «Nada elegido»', await run(`return ${MARCADOS}.length === 0 && document.querySelector('.ex-foot .pf-t b').textContent === 'Nada elegido' && document.querySelector('.ex-foot [data-act="importar-medios"]').disabled`));
  await run(`document.querySelector(${JSON.stringify(celda('Alabanza.png'))}).focus(); return true;`);
  await tecla('Enter');
  check('Teclado: Intro elige un archivo y Espacio lo quita', await run(`return ${MARCADOS}.join() === 'Alabanza.png'`));
  await tecla(' ');
  check('… (Espacio)', await run(`return ${MARCADOS}.length === 0`));
  await tecla('a', { ctrl: true });
  check('… Ctrl+A elige todo', await run(`return ${MARCADOS}.length === ${UTILES.length}`));
  // El aviso para lectores de pantalla («N elegidos», «Elegido: …») dice su texto y no se ve: 1 × 1 px, recortado, y ningún texto suelto igual a la vista.
  check('el aviso para lectores de pantalla se dice y no se ve en esta pestaña', await hasta("document.getElementById('aviso').textContent.includes('elegido')") && await run("const a = document.getElementById('aviso'); const r = a.getBoundingClientRect(); return a.classList.contains('sr') && r.width <= 1 && r.height <= 1 && getComputedStyle(a).clip !== 'auto' && ![...document.querySelectorAll('body *')].some((e) => !e.closest('.sr') && e.childElementCount === 0 && /^(Elegido|\\d+ elegidos?)$/.test(e.textContent.trim()) && e.closest('.ex-foot') === null && e.offsetParent !== null)"), await run("const a = document.getElementById('aviso'); const r = a.getBoundingClientRect(); return { texto: a.textContent, clase: a.className, r: [r.left, r.top, r.width, r.height], clip: getComputedStyle(a).clip }"));
  await tecla('ArrowRight');
  check('… la rejilla es una sola parada de Tab y las flechas la recorren', await run("const f = document.activeElement; return document.querySelectorAll('.xgrid [tabindex=\"0\"]').length === 1 && f.classList.contains('fcell') && f !== document.querySelector('.xgrid .fcell')"));
  // Importar, con el servidor de verdad: 2 fotos y un video a Medios (con su avance), «Ver en Medios» los muestra elegidos, y una
  // Biblia buena y otra dañada a Biblias: la buena entra y la mala se dice con su nombre y su motivo (signal «importacion»).
  await pulsar('[data-act="quitar-eleccion"]');
  await clicEn('Alabanza.png');
  await clicEn('Cena.png', MOD.meta);
  if (conFfmpeg) await clicEn('Bienvenida.mp4', MOD.meta);
  const idsMedios = (s) => ['images', 'videos', 'audios'].flatMap((k) => s.media[k].map((x) => x.id));
  const antesMedios = idsMedios(await estado());
  await run("window.__avance = false; window.__orig = 0; const pie = document.querySelector('.ex-foot'); new MutationObserver(() => { if (pie.querySelector('[role=\"progressbar\"]')) window.__avance = true; window.__orig = Math.max(window.__orig, (pie.textContent.match(/el original no se toca/g) || []).length); }).observe(pie, { childList: true, subtree: true }); return true;");
  await pulsar('.ex-foot [data-act="importar-medios"]');
  check('Importar: 2 fotos y un video a Medios muestran su avance y terminan', await hasta("/^Listo/.test(document.querySelector('.ex-foot .pf-t b')?.textContent || '')", 30000) && await run('return window.__avance === true'), await run("return document.querySelector('.ex-foot').textContent"));
  check('… el pie dice «el original no se toca» una sola vez, antes, durante y al terminar', await run("return window.__orig === 1 && (document.querySelector('.ex-foot').textContent.match(/el original no se toca/g) || []).length === 1"), await run('return window.__orig'));
  check('… y al terminar, la elección se vacía y el pie dice «Listo» con «Ver en Medios»', await run(`return ${MARCADOS}.length === 0 && /^Listo/.test(document.querySelector('.ex-foot .pf-t b').textContent) && Boolean(document.querySelector('.ex-foot [data-act="ver-medios"]')) && !/elegido/.test(document.querySelector('.ex-foot').textContent)`), await run("return document.querySelector('.ex-foot').textContent"));
  const nuevosMedios = await hastaQue((st) => idsMedios(st).length >= antesMedios.length + (conFfmpeg ? 3 : 2), 20000);
  check('… quedan en Medios y los originales no se tocaron', nuevosMedios && fs.existsSync(path.join(FOTOS, 'Alabanza.png')) && fs.existsSync(path.join(FOTOS, 'Cena.png')));
  const nuevoId = idsMedios(await estado()).filter((id) => !antesMedios.includes(id));
  await pulsar('.ex-foot [data-act="ver-medios"]');
  check('… «Ver en Medios» abre Medios con lo importado elegido', await hasta("document.getElementById('app').dataset.tab === 'control' && document.querySelector('[data-modulo=\"medios\"]')?.getAttribute('aria-pressed') === 'true' && document.querySelector('.mcard[aria-pressed=\"true\"]')") && await run(`return ${JSON.stringify(nuevoId)}.includes(document.querySelector('.mcard[aria-pressed="true"]').dataset.id)`));
  await tecla('2', { ctrl: true });
  await hasta("document.querySelector('.xgrid .fcell')");
  await clicEn('Prueba Explorador.xmm');
  await clicEn('Versión de prueba.xmm', MOD.meta);
  await pulsar('.ex-foot [data-act="importar-biblias"]');
  check('Importar a Biblias: la buena entra y la dañada se dice con su nombre y su motivo', await hasta("(document.querySelector('.ex-foot .ex-err')?.textContent || '').includes('Se importaron 1 de 2') && (document.querySelector('.ex-foot .ex-err li')?.textContent || '').startsWith('Versión de prueba.xmm: ')", 20000) && fs.existsSync(path.join(TMP, 'biblias', 'Prueba Explorador.xmm')), await run("return document.querySelector('.ex-foot').textContent"));
  fs.rmSync(path.join(TMP, 'biblias', 'Prueba Explorador.xmm'), { force: true });
  check('… y lo elegido sigue ahí, con sus botones a mano', await run("return document.querySelectorAll('.xgrid .fcell[aria-pressed=\"true\"]').length === 2 && Boolean(document.querySelector('.ex-foot [data-act=\"importar-biblias\"]')) && Boolean(document.querySelector('.ex-foot [data-act=\"quitar-eleccion\"]'))"));
  await pulsar('[data-act="quitar-eleccion"]');

  // La vista de lista se recuerda.
  await pulsar('[data-act="vista"]');
  check('Explorador: la vista de lista se recuerda', await hasta("document.querySelector('.xgrid')?.dataset.vista === 'lista' && localStorage.getItem('manna.ventana.explorador.vista') === '\"lista\"'"));
  await pulsar('[data-act="vista"]');
  await hasta("document.querySelector('.xgrid')?.dataset.vista === 'cuadricula'");
  // Favoritos: añadir la carpeta abierta, abrirlo y quitarlo.
  await doble('Culto');
  await hasta(`${miga} === 'ImágenesCulto'`);
  await pulsar('[data-act="favorita"]');
  check('Favoritos: «Añadir a favoritos» pone la carpeta abierta en su grupo', await hasta("[...document.querySelectorAll('.ex-side [data-grupo=\"favoritos\"] .place:not(.add)')].map((p) => p.textContent).join() === 'Culto'"));
  await pulsar('[data-nivel="0"]');
  await hasta(`${miga} === 'Imágenes'`);
  await pulsar('.ex-side [data-grupo="favoritos"] .place:not(.add)');
  check('… un favorito se abre desde su lugar', await hasta(`${miga} === 'Culto' && ${NOMBRES}.join() === 'Mensaje.png'`));
  await pulsar('.ex-side [data-act="mas"]');
  await hasta("document.querySelector('.menu')");
  await pulsar('.menu button');
  check('… «Quitar de favoritos» lo quita, y si estaba abierto vuelve al primer lugar', await hasta(`!document.querySelector('.ex-side [data-grupo="favoritos"] .place:not(.add)') && ${miga} === 'Imágenes'`) && !(await A('/api/archivos/lugares')).j.lugares.some((l) => l.tipo === 'favorito'));
  // «Añadir una carpeta…» (MANNA_CARPETA_PRUEBA hace de ventana del sistema, y tarda 1,5 s en «elegir»): mientras está abierta, el botón se apaga y otra orden recibe 409.
  await pulsar('.ex-side [data-act="anadir"]');
  check('Favoritos: «Añadir una carpeta…» se apaga mientras la ventana del sistema está abierta', await hasta("document.querySelector('.ex-side [data-act=\"anadir\"]')?.getAttribute('aria-disabled') === 'true'"));
  const otra = await A('/api/action', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ type: 'archivos.favoritoElegir', payload: {} }) });
  check('… y otra ventana a la vez la rechaza con 409', otra.s === 409 && String(otra.j?.error).includes('ventana abierta'), JSON.stringify(otra));
  check('… al cerrarse, la carpeta elegida queda en favoritos y el botón vuelve', await hasta(`[...document.querySelectorAll('.ex-side [data-grupo="favoritos"] .place:not(.add)')].map((p) => p.textContent).join() === ${JSON.stringify(path.basename(ELEGIDA))} && !document.querySelector('.ex-side [data-act="anadir"]').hasAttribute('aria-disabled')`, 8000));
  await pulsar('.ex-side [data-act="mas"]');
  await hasta("document.querySelector('.menu')");
  await pulsar('.menu button');
  await hasta("!document.querySelector('.ex-side [data-grupo=\"favoritos\"] .place:not(.add)')");
  // Un favorito cuya carpeta ya no está se ve apagado y no se abre.
  const EFIMERA = path.join(DESC, 'Efímera');
  fs.mkdirSync(EFIMERA);
  const fav = await A('/api/action', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ type: 'archivos.favorito', payload: { lugar: 'lugar-1', ruta: 'Efímera' } }) });
  fs.rmSync(EFIMERA, { recursive: true });
  await ir('/ventana?recarga=explorador#pestana=explorador'); // otra consulta: con solo otro # no se vuelve a cargar
  await hasta("document.documentElement.dataset.listo === '1'");
  check('Favoritos: uno que no está conectado se ve apagado, dice por qué y no se abre', fav.s === 200 && await hasta("(() => { const p = document.querySelector('.ex-side [data-grupo=\"favoritos\"] .place[aria-disabled=\"true\"]'); return p && p.textContent.includes('No está conectado'); })()") && await run("document.querySelector('.ex-side [data-grupo=\"favoritos\"] .place[aria-disabled=\"true\"]').click(); return document.querySelector('.ex-side [data-grupo=\"favoritos\"] .place[aria-current=\"true\"]') === null"));
  await pulsar('.ex-side [data-act="mas"]');
  await hasta("document.querySelector('.menu')");
  await pulsar('.menu button');
  await hasta("!document.querySelector('.ex-side [data-grupo=\"favoritos\"] .place:not(.add)')");
  // Páginas, carpeta vacía y carpeta que desaparece.
  await pulsar('.ex-side [data-grupo="lugares"] .place:nth-child(2)');
  await lugarAbierto('Descargas');
  await doble('Muchas');
  check('Explorador: una carpeta grande llega por páginas con «Ver más»', await hasta(`${NOMBRES}.length === 100 && document.querySelector('[data-act="vermas"]')?.textContent === 'Ver más · 100 de 130'`));
  await pulsar('[data-act="vermas"]');
  check('… y las trae sin repetir ni perder el sitio', await hasta(`${NOMBRES}.length === 130 && new Set(${NOMBRES}).size === 130 && !document.querySelector('[data-act="vermas"]')`));
  await pulsar('[data-nivel="0"]');
  await hasta(`${miga} === 'Descargas'`);
  await doble('Vacía');
  check('… una carpeta vacía lo dice', await hasta("document.querySelector('.ex-grid .lempty')?.textContent.includes('Esta carpeta está vacía')"));
  await pulsar('[data-nivel="0"]');
  await hasta(`${miga} === 'Descargas'`);
  fs.rmSync(path.join(DESC, 'Fantasma'), { recursive: true });
  await doble('Fantasma');
  check('… una carpeta que ya no existe avisa y vuelve al lugar', await hasta(`${miga} === 'Descargas' && document.getElementById('toast')?.textContent.includes('ya no está')`));
  await pulsar('.ex-side [data-grupo="lugares"] .place:nth-child(1)');
  await lugarAbierto('Imágenes');
  // Discos: montar uno de mentira lo hace aparecer (con su aviso desde otra pestaña) y desmontarlo lo quita.
  if (process.platform === 'darwin') {
    await tecla('1', { ctrl: true });
    await hasta("document.getElementById('app').dataset.tab === 'control'");
    const punto = montarDisco('MANNAVENT');
    discos.add(punto);
    fs.writeFileSync(path.join(punto, 'Del disco.png'), examplePoster(320, 180));
    check('Discos: al conectar uno, aparece un aviso corto desde cualquier pestaña, con «Abrirlo»', await hasta("[...document.querySelectorAll('.toast')].some((t) => t.textContent.includes('Se conectó MANNAVENT') && t.querySelector('button')?.textContent === 'Abrirlo')", 10000));
    await run("[...document.querySelectorAll('.toast button')].find((b) => b.textContent === 'Abrirlo').click(); return true;");
    check('… «Abrirlo» lleva al Explorador con ese disco abierto', await hasta(`document.getElementById('app').dataset.tab === 'explorador' && ${miga}?.startsWith('MANNAVENT') && ${NOMBRES}.join() === 'Del disco.png'`), await run(`return ${miga}`));
    check('… y el aviso no se queda ni se repite', await run("return ![...document.querySelectorAll('.toast')].some((t) => t.textContent.includes('Se conectó'))"));
    check('… el disco está en su grupo, con su nombre', await run("return [...document.querySelectorAll('.ex-side [data-grupo=\"discos\"] .place')].some((p) => p.textContent === 'MANNAVENT')"));
    soltarDisco(punto);
    check('Discos: al desmontarlo, desaparece solo de la lista y la pantalla vuelve al primer lugar', await hasta(`![...document.querySelectorAll('.ex-side [data-grupo="discos"] .place')].some((p) => p.textContent === 'MANNAVENT') && ${miga} === 'Imágenes'`, 10000));
  } else console.log('… Discos: se salta, solo en Mac (usa hdiutil)');
  // Las miniaturas de verdad piden ffmpeg y este Manna lo declara ausente (MANNA_FALTA): otro, aparte, que sí lo tiene.
  if (conFfmpeg) {
    const m2 = await arrancar({ env: { MANNA_LUGARES: FOTOS, MANNA_FALTA: 'navegador,yt-dlp,node,cloudflared,deckcraft,deckcraft-web,powerpoint' } });
    try {
      await chrome.send('Network.setCookie', { name: 'manna-arranque', value: m2.clave, url: m2.url, httpOnly: true, sameSite: 'Strict' });
      await chrome.send('Page.navigate', { url: `${m2.url}/ventana#pestana=explorador` });
      await sleep(300);
      await hasta("document.documentElement.dataset.listo === '1'");
      check('Miniaturas: cada foto y cada video muestran su miniatura de verdad', await hasta("(() => { const c = [...document.querySelectorAll('.fcell[data-tipo=\"imagen\"], .fcell[data-tipo=\"video\"]')]; return c.length >= 4 && c.every((x) => x.querySelector('img')?.complete && x.querySelector('img').naturalWidth > 0); })()", 20000), await run("return document.querySelector('.ex-grid').innerHTML.slice(0, 400)"));
    } finally {
      await m2.parar();
      await chrome.send('Network.setCookie', { name: 'manna-arranque', value: m.clave, url: m.url, httpOnly: true, sameSite: 'Strict' });
      await ir('/ventana#pestana=control&modulo=orden');
      await hasta("document.documentElement.dataset.listo === '1'");
    }
  }
  // Lo que dejaron las importaciones (la que falló queda como aviso) no es de las pruebas de «Tareas» que siguen.
  for (const t of (await estado()).jobs.list.filter((j) => j.owner === 'archivos')) await m.accion(cookie, 'jobs.dismiss', { id: t.id });
  check('Explorador: sin errores de JavaScript', !errores().length, errores());
  limpiar();
  await tecla('1', { ctrl: true });

  paso = 'Navegador';
  const nav = async () => (await (await m.pedir('/api/state', { cookie: `${cookie}; manna-arranque=${m.clave}` })).json()).navegador;
  check('con sesiones que quedaron abiertas, la ventana lo avisa (recordarSesiones)', await hasta("document.querySelector('.air-h, .air-tip')?.textContent.includes('Quedaron sesiones abiertas')"));
  check('… y el aviso no aprieta el título de lo que está al aire (se recorta el aviso)', await hasta("(() => { const t = document.querySelector('.air-h #air-t'); return !!document.querySelector('.air-h .toast') && !!t && t.scrollWidth <= t.clientWidth + 1; })()"));
  await run("window.__ordenes = []; const f = window.fetch; window.fetch = (u, o) => { if (String(u).includes('/api/action')) { try { window.__ordenes.push(JSON.parse(o.body).type); } catch {} } return f(u, o); }; return true;");
  await tecla('3', { ctrl: true });
  check('Navegador: sin la app, lo dice con calma', await hasta("document.getElementById('r-panel').textContent.includes('El navegador solo funciona en la app de Manna')"));
  check('… el aviso de sesiones no sale repetido arriba (ya está en la página)', await hasta("![...document.querySelectorAll('.air-h, .air-tip')].some((e) => e.textContent.includes('Quedaron sesiones abiertas'))"));
  check('… «Cerrar todas las sesiones» siempre a la vista', await hasta("document.querySelector('[data-act=\"sesiones\"]')?.offsetParent"));
  check('… y el área de la página en 16:9', await run("const r = document.querySelector('.br-frame')?.getBoundingClientRect(); return r && r.width > 200 && Math.abs(r.width / r.height - 16 / 9) < 0.02"));
  await pulsar('[data-act="sesiones"]');
  check('… pide confirmarlo en su propia ventana, que dice lo que se pierde', await hasta("document.getElementById('sesiones')?.open && document.getElementById('sesiones').textContent.includes('No se puede deshacer')"));
  await pulsar('#sesiones [data-act="si"]');
  check('… y si la orden falla (sin la app, 409), lo dice con calma en la misma ventana', await hasta("document.querySelector('#sesiones .ses-err')?.textContent.length > 10 && document.getElementById('sesiones').open"), await run("return document.getElementById('sesiones').textContent.slice(-200)"));
  await pulsar('#sesiones [data-act="no"]');
  check('… y «Cancelar» la cierra', !(await run("return document.getElementById('sesiones').open")));
  await pulsar('[data-act="historial"]');
  check('… el Historial abre (GET /api/navegador/historial)', await hasta("document.getElementById('br-historial')?.textContent.includes('historial')"));
  await pulsar('[data-act="descargas"]');
  check('… y las Descargas', await hasta("document.getElementById('br-descargas')?.textContent.includes('descarga')"));
  check('… dice que hay sesiones guardadas y pregunta qué hacer con ellas', await hasta("document.querySelector('.br-ses') && document.querySelector('[data-act=\"dejar-sesiones\"]') && document.querySelector('[data-act=\"cerrar-sesiones-ya\"]')"));
  await pulsar('[data-act="dejar-sesiones"]');
  check('… «Dejarlas» quita el aviso (navegador.dejarSesiones)', await (async () => { for (const fin = Date.now() + 5000; Date.now() < fin; await sleep(100)) if ((await nav()).recordarSesiones === false) return true; return false; })() && await hasta("!document.querySelector('[data-act=\"dejar-sesiones\"]')"));
  check('… sin la app no manda órdenes que fallarían', !(await run("return window.__ordenes.some((t) => /^navegador\\.(hueco|mostrar|abrir|ir|espejo)/.test(t))")), await run('return window.__ordenes'));
  // Compartir la pestaña viva (E7 parte 5): sin la app no hay pestañas, así que se simula una en el estado de la página.
  const conPestana = async (compartida) => {
    await run(`const { state } = await import('/core/api.js'); window.__navAntes ??= state.navegador; state.navegador = { ...window.__navAntes, disponible: true, activa: 7, pestanas: [{ id: 7, url: 'https://ejemplo.org/', titulo: 'Ejemplo' }], compartida: ${compartida} }; return true;`);
    await tecla('1', { ctrl: true });
    await tecla('3', { ctrl: true });
  };
  await conPestana('null');
  await pulsar('[data-act="proyectar"]');
  check('… «Proyectar esta pestaña» la comparte viva (navegador.compartir)', await hasta("window.__ordenes.includes('navegador.compartir')"), await run('return window.__ordenes'));
  check('… y solo la dirección queda como «Añadir al orden»', await hasta("document.querySelector('[data-act=\"al-orden\"]') && !document.querySelector('[data-act=\"al-orden\"]').disabled"));
  await conPestana('7');
  check('… compartiéndola, el botón dice «Compartiendo» y la barra lo avisa', await hasta("document.querySelector('[data-act=\"proyectar\"]')?.disabled && document.querySelector('[data-act=\"proyectar\"]').textContent.includes('Compartiendo') && document.querySelector('.br-pop[data-compartida]')?.textContent.includes('Se comparte «Ejemplo»')"));
  await pulsar('[data-act="dejar-de-compartir"]');
  check('… «Dejar de compartir» (navegador.dejarDeCompartir)', await hasta("window.__ordenes.includes('navegador.dejarDeCompartir')"));
  // V9: con la pestaña compartida al aire y Control delante, la web le dice a la app dónde pintar el espejo (el rectángulo de
  // la vista al aire), y null mientras algo de la página cae encima. Sin la app, lo que está al aire también se simula.
  await run("window.__espejo = []; const f = window.fetch; window.fetch = (u, o) => { if (String(u).includes('/api/action')) { try { const b = JSON.parse(o.body); if (b.type === 'navegador.espejo') window.__espejo.push(b.payload); } catch {} } return f(u, o); }; return true;");
  await run("const { state } = await import('/core/api.js'); window.__proyAntes = state.projection; state.projection = { ...state.projection, mode: 'live', item: { kind: 'share', id: 7, nativa: true, uid: 'espejo-prueba', title: 'Pestaña compartida' } }; return true;");
  await tecla('1', { ctrl: true });
  const sitioDeLaVista = "(() => { const e = window.__espejo.at(-1); const r = document.querySelector('.air-view').getBoundingClientRect(); return Boolean(e) && Math.abs(e.x - r.left) <= 1 && Math.abs(e.y - r.top) <= 1 && Math.abs(e.ancho - r.width) <= 1 && Math.abs(e.alto - r.height) <= 1; })()";
  check('Espejo: con la pestaña compartida al aire y Control delante, manda el rectángulo de la vista (navegador.espejo)', await hasta(sitioDeLaVista), await run('return window.__espejo'));
  await pulsar('[data-act="settings"]');
  check('… al abrir Ajustes manda null', await hasta("document.getElementById('ajustes').matches(':popover-open') && window.__espejo.length > 1 && window.__espejo.at(-1) === null"), await run('return window.__espejo'));
  await pulsar('[data-act="settings"]');
  check('… y al cerrarlo, otra vez el rectángulo', await hasta(`!document.getElementById('ajustes').matches(':popover-open') && ${sitioDeLaVista}`), await run('return window.__espejo'));
  await tecla('3', { ctrl: true });
  check('… y fuera de Control, null', await hasta("window.__espejo.at(-1) === null"), await run('return window.__espejo'));
  await run("const { state } = await import('/core/api.js'); state.projection = window.__proyAntes; return true;");
  await run("const { state } = await import('/core/api.js'); state.navegador = window.__navAntes; return true;");
  await tecla('1', { ctrl: true });

  paso = 'Ajustes';
  await pulsar('[data-act="settings"]');
  await hasta("document.getElementById('ajustes').matches(':popover-open')");
  const secciones = await run("return [...document.querySelectorAll('#ajustes .set h2')].map((x) => x.textContent)");
  check('Ajustes: todas las secciones de /control y las de la ventana', ['Esta ventana', 'Apariencia', 'Proyector', 'Este equipo', 'Dispositivos', 'Usuarios', 'Internet', 'Programas', 'Apagar', 'Acerca de'].every((t) => (secciones || []).some((x) => x.startsWith(t))), secciones);
  check('… Este equipo, con sus tres filas', await run("return document.querySelectorAll('#ajustes .equipo-fila').length === 3"));
  check('… los programas del equipo', await hasta("document.querySelectorAll('#ajustes .tool').length > 0"));
  check('… sin «Abrir la interfaz anterior» ni «Cambiar de función», que sacan de la ventana', await run("const a = document.getElementById('ajustes'); return !a.textContent.includes('Abrir la interfaz anterior') && !a.textContent.includes('Cambiar de función') && !a.querySelector('a[href=\"/control\"], a[href=\"/\"], [data-act=\"anterior\"]')"));
  const yt = "document.querySelector('#ajustes .tool[data-id=\"yt-dlp\"]')";
  await run(`[...${yt}.querySelectorAll('button')].find((b) => b.textContent.includes('Instalar')).click(); return true;`);
  check('Instalar un programa: el aviso no manda a la cola del culto (la ventana no la tiene)', await hasta("document.getElementById('toast')?.textContent === 'Instalando yt-dlp.'"), await run("return document.getElementById('toast')?.textContent"));
  check('… y su avance sale en la propia fila del programa', await hasta(`${yt}.querySelector('.job')`));
  check('… si falla, la fila lo dice con su error, y el aviso se puede quitar', await hasta(`${yt}.querySelector('.job.error small')?.textContent.length > 5`, 10000) && (await run(`${yt}.querySelector('.job.error .icon-btn').click(); return true;`)) && await hasta(`!${yt}.querySelector('.job')`));
  await run("[...document.querySelectorAll('#ajustes button')].find((b) => b.textContent.includes('Revisar el equipo')).click(); return true;");
  check('«Revisar el equipo» se abre dentro de Ajustes, sin salir de /ventana', await hasta("document.querySelector('#ajustes .rev .mod') && document.querySelectorAll('#ajustes .rev .req').length > 3") && await run("return location.pathname === '/ventana' && document.getElementById('ajustes').matches(':popover-open')"));
  check('… dice qué funcionará en cada módulo (con su texto, no solo el color) y qué hacer con cada programa', await run("const r = document.querySelector('#ajustes .rev'); const m = r.querySelector('.mod.limited'); const f = r.querySelector('.req.missing'); return Boolean(m && m.querySelector('.ic') && m.textContent.includes('No se podrá') && f && f.querySelector('.req-state').textContent === 'Falta' && f.querySelector('.req-fix a[href]') && f.querySelector('.req-fix details code') && r.querySelector('.rev-lead').textContent.startsWith('Manna funciona'))"));
  check('… no lleva «Abrir Manna»', await run("return !document.querySelector('#ajustes .rev').textContent.includes('Abrir Manna') && !document.querySelector('#ajustes .rev a[href=\"/control\"]')"));
  await run("[...document.querySelectorAll('#ajustes .rev button')].find((b) => b.textContent.includes('Volver a comprobar')).click(); return true;");
  check('… «Volver a comprobar» revisa el equipo (tools.scan)', await hasta("document.getElementById('toast')?.textContent === 'Equipo revisado'"), await run("return document.getElementById('toast')?.textContent"));
  await run("[...document.querySelectorAll('#ajustes .rev button')].find((b) => b.textContent.includes('Volver a los programas')).click(); return true;");
  check('… y «Volver a los programas» deja la lista de antes', await hasta("document.querySelector('#ajustes .tool') && !document.querySelector('#ajustes .rev')"));
  await pulsar('#ajustes [data-opcion="oscuro"]');
  check('… el tema oscuro, desde Ajustes', await hasta("document.documentElement.dataset.theme === 'dark'"));
  await pulsar('#ajustes [data-opcion="claro"]');
  await run("[...document.querySelectorAll('#ajustes button')].find((b) => b.textContent.includes('Apagar Manna')).click(); return true;");
  check('… «Apagar» con sesiones abiertas pregunta si se cierran o se dejan', await hasta("document.querySelector('.modal [data-sesiones]') && document.querySelector('.modal [data-apagar=\"dejar\"]') && document.querySelector('.modal [data-apagar=\"cerrar\"]')"));
  await run("[...document.querySelectorAll('.modal .btn')].find((b) => b.textContent === 'Cancelar').click(); return true;");
  check('… sin «Abrir la interfaz nueva», que es la de /control', !(await run("return Boolean(document.querySelector('#ajustes a[href=\"/ventana\"]'))")));
  await tecla('Escape');

  paso = '/control: volver a la interfaz nueva';
  await ir('/control#ajustes');
  check('/control (en la ventana principal) ofrece «Abrir la interfaz nueva» en Ajustes', await hasta("document.querySelector('a[href=\"/ventana\"]')?.textContent.includes('Abrir la interfaz nueva')"));
  await chrome.send('Network.deleteCookies', { name: 'manna-arranque', domain: new URL(m.url).hostname, path: '/' });
  await ir('/control?sin-clave#ajustes'); // otra dirección: con solo otro # no se vuelve a cargar
  await hasta("document.querySelector('.set-nav')");
  await sleep(800);
  check('… y en un navegador cualquiera (sin la clave del arranque) no lo ofrece', !(await run("const a = document.querySelector('a[href=\"/ventana\"]'); return Boolean(a && a.offsetParent)")));
  await chrome.send('Network.setCookie', { name: 'manna-arranque', value: m.clave, url: m.url, httpOnly: true, sameSite: 'Strict' });
  await ir('/ventana');
  await hasta("document.documentElement.dataset.listo === '1'");
  await sleep(300);
  check('las pruebas del encargo 2, sin errores de JavaScript', !errores().length, errores());
  limpiar();

  // ---- V6: lo de arriba (proyector, dispositivos, tareas, Señalar y Mover, avisos, escribe y busca y Buscar en todo) ----
  paso = 'V6';
  await tamano(1366, 768);
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  await m.accion(cookie, 'projection.mode', { mode: 'live' });
  await ir('/ventana#pestana=control&modulo=orden');
  await hasta("document.documentElement.dataset.listo === '1'");
  const abierta = (id) => `document.getElementById('${id}')?.matches(':popover-open')`;
  const enfocado = (sel) => `document.activeElement === document.querySelector('${sel}')`;
  // Proyector: abrir, apagar (sin segunda pantalla en la prueba, encender no se puede: el botón lo dice) e imagen de prueba.
  const pantalla0 = (await estado()).projection.display;
  await pulsar('[data-act="proyector"]');
  check('Proyector: la píldora abre su tarjeta, con el estado, «Apagar» y «Imagen de prueba»', await hasta(`${abierta('tc-proyector')} && document.querySelector('#tc-proyector [data-act="encender"]')?.textContent.includes('${pantalla0.on ? 'Apagar' : 'Encender'}') && document.querySelector('#tc-proyector [data-act="prueba"]')`));
  await tecla('Escape');
  check('… Esc la cierra y el foco vuelve a la píldora', await hasta(`!${abierta('tc-proyector')} && ${enfocado('[data-act="proyector"]')}`));
  await pulsar('[data-act="proyector"]');
  await hasta(abierta('tc-proyector'));
  const fuera = await caja('#air-t');
  await clic(fuera.x, fuera.y);
  check('… tocar fuera también la cierra', await hasta(`!${abierta('tc-proyector')}`));
  await pulsar('[data-act="proyector"]');
  await pulsar('#tc-proyector [data-act="prueba"]');
  check('… «Imagen de prueba» pone la imagen de prueba al aire (projection.show)', await hastaQue(enAireTipo('testcard')) && await hasta(`!${abierta('tc-proyector')}`));
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  if (pantalla0.on) {
    await pulsar('[data-act="proyector"]');
    await pulsar('#tc-proyector [data-act="encender"]');
    check('… «Apagar» apaga la proyección (projection.display) y la píldora lo dice', await hastaQue((st) => st.projection.display.on === false) && await hasta("document.querySelector('[data-act=\"proyector\"]').title.includes('apagado') && document.querySelector('[data-act=\"encender\"]').textContent.includes('Encender')"));
    check('… sin segunda pantalla, «Encender» está desactivado y la tarjeta dice por qué', await run("const b = document.querySelector('#tc-proyector [data-act=\"encender\"]'); return b.disabled && document.getElementById('tc-proyector').textContent.includes('segunda pantalla')"));
    await tecla('Escape');
  }
  // Dispositivos: la tarjeta con el QR y las direcciones.
  await pulsar('[data-act="dispositivos"]');
  check('Dispositivos: la píldora abre la tarjeta con el código QR (blanco) y las direcciones', await hasta(`${abierta('tc-dispositivos')} && document.querySelector('#tc-dispositivos .qr svg') && document.querySelector('#tc-dispositivos code')`));
  check('… el QR se ve entero (más de 120 px) y sobre blanco', await run("const q = document.querySelector('#tc-dispositivos .qr'); const r = q.getBoundingClientRect(); return r.width > 120 && r.height > 120 && getComputedStyle(q).backgroundColor === 'rgb(255, 255, 255)'"));
  await tecla('Escape');
  check('… Esc la cierra y el foco vuelve a la píldora', await hasta(`!${abierta('tc-dispositivos')} && ${enfocado('[data-act="dispositivos"]')}`));
  // Tareas: una real (instalar yt-dlp, que tarda y falla contra el sitio de la prueba).
  check('Tareas: sin ninguna, la píldora no ocupa sitio', await run("return !document.querySelector('[data-act=\"tareas\"]')"));
  await m.accion(cookie, 'tools.install', { id: 'yt-dlp' });
  check('… con una en curso aparece «1 tarea»', await hasta("document.querySelector('.air-h [data-act=\"tareas\"]')?.title.startsWith('1 tarea')"), await run("return document.querySelector('[data-act=\"tareas\"]')?.title"));
  await pulsar('[data-act="tareas"]');
  check('… al tocarla se abre la lista con su avance (createJobsList)', await hasta(`${abierta('tc-tareas')} && document.querySelector('#tc-tareas .job .bar') && document.querySelector('#tc-tareas').textContent.includes('yt-dlp')`));
  check('… falla, la píldora dice «1 con error» y la lista, «Falló:» con su motivo y «Quitar el aviso»', await hasta("document.querySelector('[data-act=\"tareas\"]')?.title === '1 con error' && document.querySelector('#tc-tareas .job.error small')?.textContent.length > 5 && document.querySelector('#tc-tareas .job.error [aria-label=\"Quitar el aviso\"]')", 10000));
  for (const [w, hh] of [[1024, 700], [1366, 768], [1920, 1080]]) {
    await tamano(w, hh);
    await sleep(300);
    check(`… a ${w}×${hh} las píldoras no cortan el título de lo que está al aire ni sobran de la cabecera`, await run("const c = document.querySelector('.air-h'); const t = c.querySelector('#air-t'); const s = c.querySelector('.status'); return t.scrollWidth <= t.clientWidth + 1 && s.getBoundingClientRect().right <= c.getBoundingClientRect().right + 1 && s.querySelectorAll('.dev').length === 3"), await run("const c = document.querySelector('.air-h'); const t = c.querySelector('#air-t'); return { t: [t.scrollWidth, t.clientWidth], nivel: c.querySelector('.status').dataset.nivel }"));
  }
  await tamano(1366, 768);
  await pulsar('#tc-tareas [aria-label="Quitar el aviso"]');
  check('… «Quitar el aviso» la descarta (jobs.dismiss): la píldora se va y la tarjeta se cierra', await hastaQue((st) => !(st.jobs?.list || []).length) && await hasta(`!document.querySelector('[data-act="tareas"]') && !${abierta('tc-tareas')}`));
  // Un título largo: la mitad de la fila, como mínimo.
  const largo = (await m.accion(cookie, 'texts.save', { style: 'normal', text: 'Culto de acción de gracias por los cincuenta años de nuestra iglesia en la ciudad\n\nSegunda parte', author: '' })).body.result?.id;
  await m.accion(cookie, 'projection.show', { kind: 'text', data: { id: largo }, step: 0 });
  check('la cabecera de un texto de dos partes dice «Parte 1 de 2»', await hasta("document.querySelector('.air-h .air-t span').textContent.startsWith('Parte 1 de 2')"), await subtituloAire());
  await m.accion(cookie, 'projection.show', { kind: 'text', data: { id: largo }, step: 1 });
  check('… y con la segunda, «Parte 2 de 2»', await hasta("document.querySelector('.air-h .air-t span').textContent.startsWith('Parte 2 de 2')"), await subtituloAire());
  await m.accion(cookie, 'projection.show', { kind: 'text', data: { id: largo }, step: 0 });
  await tamano(1024, 700);
  check('Cabecera: con un título largo, a 1024 ocupa al menos la mitad de la fila y las píldoras se hacen icono', await hasta("(() => { const c = document.querySelector('.air-h'); const t = c.querySelector('.air-t'); return t.getBoundingClientRect().width >= c.clientWidth / 2 - 2 && c.querySelector('.status').dataset.nivel === '2'; })()"),
    await run("const c = document.querySelector('.air-h'); return { t: c.querySelector('.air-t').getBoundingClientRect().width, c: c.clientWidth, nivel: c.querySelector('.status').dataset.nivel }"));
  await tamano(1366, 768);
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  await m.accion(cookie, 'texts.remove', { id: largo });
  // Señalar y Mover sobre la vista, con una imagen al aire (lo que verso no se puede señalar).
  await m.accion(cookie, 'projection.show', { kind: 'image', data: { id: imagen.id, fit: 'contain' } });
  await hasta("document.querySelector('.air-view .vtools:not([hidden])')");
  const vistaAire = await caja('.air-view .proj');
  await raton('mouseMoved', vistaAire.x, vistaAire.y);
  await hasta("getComputedStyle(document.querySelector('.air-view .vtools')).opacity === '1'");
  check('Señalar: sale al pasar el puntero, en la esquina, sin tapar los mandos de abajo', await run("const t = document.querySelector('.vtools').getBoundingClientRect(); const v = document.querySelector('.air-view').getBoundingClientRect(); return t.top < v.top + 40 && t.right > v.right - 40 && getComputedStyle(document.querySelector('.vtools')).opacity === '1' && !!document.querySelector('.vtool[data-tool=\"point\"]') && !!document.querySelector('.vtool[data-tool=\"move\"]')"));
  const bSenalar = await caja('.vtool[data-tool="point"]');
  await clic(bSenalar.x, bSenalar.y);
  check('… un clic lo enciende (aria-pressed) y sigue a la vista', await hasta("document.querySelector('.vtool[data-tool=\"point\"]').getAttribute('aria-pressed') === 'true' && document.querySelector('.air-view').dataset.tool === 'point'"));
  await raton('mouseMoved', vistaAire.x - 40, vistaAire.y - 20);
  await raton('mousePressed', vistaAire.x - 40, vistaAire.y - 20, 'left');
  await raton('mouseMoved', vistaAire.x, vistaAire.y);
  check('… el puntero sobre la vista llega al servidor (projection.pointer) y se pinta el punto', await hastaQue((st) => st.pointer?.x != null && st.pointer.x > 0 && st.pointer.x < 1) && await hasta("!document.querySelector('.air-view .stage-pointer').hidden"), JSON.stringify((await estado()).pointer));
  await raton('mouseReleased', vistaAire.x, vistaAire.y, 'left');
  check('… al soltar, se quita', await hastaQue((st) => st.pointer?.x == null));
  await tecla('Escape');
  check('… Esc lo apaga', await hasta("!document.querySelector('.air-view').dataset.tool && document.querySelector('.vtool[data-tool=\"point\"]').getAttribute('aria-pressed') === 'false'"));
  const bMover = await caja('.vtool[data-tool="move"]');
  await raton('mouseMoved', bMover.x, bMover.y);
  await clic(bMover.x, bMover.y);
  const zoom0 = (await estado()).live?.state?.zoom || 1;
  await raton('mouseMoved', vistaAire.x, vistaAire.y);
  await chrome.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: vistaAire.x, y: vistaAire.y, deltaX: 0, deltaY: -240 });
  check('Mover: con una imagen, la rueda sobre la vista la acerca (projection.control)', await hastaQue((st) => (st.live?.state?.zoom || 1) > zoom0), JSON.stringify((await estado()).live));
  await run("document.querySelector('.vtool[data-tool=\"move\"]').click(); return true;");
  check('… el mismo botón lo apaga', await hasta("!document.querySelector('.air-view').dataset.tool"));
  await m.accion(cookie, 'projection.control', { zoom: 1, x: 0.5, y: 0.5 });
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  check('… con un pasaje (que no se señala) no hay herramientas', await hasta("document.querySelector('.air-view .vtools').hidden"));
  // La versión de Manna, sin entrar a Ajustes.
  const version = (await estado()).system.version;
  check('La versión de Manna está en la ayuda del botón de Ajustes del riel', await run(`return document.querySelector('[data-act="settings"]').title.includes(${JSON.stringify(version)})`));
  await pulsar('[data-act="settings"]');
  check('… y en la cabecera de Ajustes', await hasta(`document.querySelector('#ajustes .aj-v')?.textContent === ${JSON.stringify(`Manna ${version}`)}`));
  await tecla('Escape');
  // Avisos: los programas que faltan para el módulo abierto.
  await pulsar('[data-modulo="medios"]');
  check('Avisos: en Medios, lo que falta (ffmpeg…) sale en el hueco del estado, con «Instalar» y la ×', await hasta("(() => { const t = document.querySelector('.air-h .toast'); return t && t.textContent.includes('ffmpeg') && t.title.includes('no se podrá') && t.querySelector('[aria-label=\"Cerrar el aviso\"]'); })()"), await run("return document.querySelector('.air-h')?.textContent"));
  check('… con el aviso, las píldoras no empujan al título', await run("const t = document.querySelector('.air-h #air-t'); return t.scrollWidth <= t.clientWidth + 1"));
  await pulsar('.air-h .toast [aria-label="Cerrar el aviso"]');
  check('… la × lo cierra y no vuelve mientras no cambie', await hasta("!document.querySelector('.air-h .toast') && document.querySelectorAll('.air-h .dev').length >= 2"));
  await pulsar('[data-modulo="orden"]');
  // Escribe y busca: una letra fuera de un campo va al buscador del módulo o a «Buscar en todo».
  await pulsar('[data-modulo="himnario"]');
  await run("document.activeElement?.blur(); return true;");
  await tecla('a');
  check('Escribe y busca: en el Himnario, una letra va a su buscador y entra en él', await hasta("document.activeElement?.id === 'hymq' && document.activeElement.value === 'a'"), await run("return [document.activeElement?.id, document.activeElement?.value]"));
  await run("document.activeElement?.blur(); document.getElementById('hymq').value = ''; document.getElementById('hymq').dispatchEvent(new Event('input')); return true;");
  await pulsar('[data-modulo="medios"]');
  await run("document.activeElement?.blur(); return true;");
  await tecla('z');
  check('… en Medios (sin buscador) abre «Buscar en todo» con esa letra', await hasta("document.getElementById('buscar').open && document.getElementById('q').value === 'z'"));
  await tecla('Escape');
  await run("document.activeElement?.blur(); return true;");
  await tecla('1');
  check('… una cifra en Medios hace lo mismo', await hasta("document.getElementById('buscar').open && document.getElementById('q').value === '1'"));
  await tecla('Escape');
  await pulsar('[data-modulo="himnario"]');
  await run("document.activeElement?.blur(); return true;");
  await tecla('7');
  check('… y una cifra en el Himnario sigue yendo a su campo (V4)', await hasta("document.activeElement?.id === 'hymq' && document.activeElement.value === '7'"));
  await run("document.activeElement?.blur(); document.getElementById('hymq').value = ''; document.getElementById('hymq').dispatchEvent(new Event('input')); return true;");
  await run("document.querySelector('[data-act=\"proyector\"]').click(); return true;");
  await hasta(abierta('tc-proyector'));
  await tecla('x');
  check('… con una tarjeta abierta, no abre «Buscar en todo»', !(await run("return document.getElementById('buscar').open")));
  await tecla('Escape');
  await run("document.activeElement?.blur(); return true;");
  await tecla('ArrowRight');
  await sleep(300);
  check('… y las teclas de la ventana siguen igual (→ pasa lo que está al aire)', (await aire()).item?.source?.step === 1 || (await aire()).item?.source?.step === 0);
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  // Buscar en todo: el «+», Textos y Sitios con lo elegido, y Tiempo.
  const textoBuscar = (await m.accion(cookie, 'texts.save', { style: 'normal', text: 'Anuncio de la semana especial de jóvenes', author: '' })).body.result?.id;
  const buscarEn = async (q) => {
    await tecla('k', { ctrl: true });
    await hasta("document.getElementById('buscar').open");
    await run(`const q = document.getElementById('q'); q.value = ${JSON.stringify(q)}; q.dispatchEvent(new Event('input', { bubbles: true })); return true;`);
  };
  const nOrden = async () => (await estado()).order.items.length;
  const nAntes = await nOrden();
  await buscarEn('sal 23');
  await hasta("document.querySelector('#res .ri [data-act=\"mas\"]')");
  await pulsar('#res .ri [data-act="mas"]');
  check('Buscar en todo: el «+» de un resultado lo añade al final del orden (order.add)', await (async () => { for (const fin = Date.now() + 5000; Date.now() < fin; await sleep(100)) if (await nOrden() === nAntes + 1) return true; return false; })());
  check('… y la fila lo dice (✓) sin cerrar la búsqueda', await run("return document.getElementById('buscar').open && document.querySelector('#res .ri [data-act=\"mas\"]').title.startsWith('Añadido')"));
  await tecla('Enter', { ctrl: true });
  check('… Ctrl+Intro lo añade desde el teclado', await (async () => { for (const fin = Date.now() + 5000; Date.now() < fin; await sleep(100)) if (await nOrden() === nAntes + 2) return true; return false; })());
  await tecla('Escape');
  const items = (await estado()).order.items;
  for (const it of items.slice(nAntes)) await m.accion(cookie, 'order.remove', { id: it.id });
  await buscarEn('semana especial');
  await hasta("[...document.querySelectorAll('#res .ri')].some((r) => r.textContent.includes('Anuncio de la semana'))");
  await run("[...document.querySelectorAll('#res .ri')].find((r) => r.textContent.includes('Anuncio de la semana')).click(); return true;");
  check('Un Texto abierto desde «Buscar en todo» queda elegido en su módulo', await hasta(`document.querySelector('[data-modulo="textos"]').getAttribute('aria-pressed') === 'true' && document.querySelector('#r-panel .prow[data-id="${textoBuscar}"]')?.getAttribute('aria-pressed') === 'true' && document.getElementById('t-texto')?.value.includes('Anuncio de la semana')`));
  await buscarEn('anuncios en');
  await hasta("[...document.querySelectorAll('#res .ri')].some((r) => r.textContent.includes('Anuncios en línea'))");
  await run("[...document.querySelectorAll('#res .ri')].find((r) => r.textContent.includes('Anuncios en línea')).click(); return true;");
  check('… y un Sitio, igual', await hasta(`document.querySelector('[data-modulo="web"]').getAttribute('aria-pressed') === 'true' && document.querySelector('#r-panel .prow[data-id="${pagina.id}"]')?.getAttribute('aria-pressed') === 'true'`));
  await buscarEn('ofrenda');
  const filaReloj = "[...document.querySelectorAll('#res .ri')].find((r) => r.textContent.includes('Temporizador'))";
  await hasta(filaReloj);
  await run(`${filaReloj}.click(); return true;`);
  check('… y un reloj abre Tiempo con ese reloj elegido, sin proyectarlo', await hasta(`document.querySelector('[data-modulo="tiempo"]').getAttribute('aria-pressed') === 'true' && document.querySelector('#r-panel .prow[data-id="${reloj}"]')?.getAttribute('aria-pressed') === 'true' && !document.getElementById('buscar').open`) && (await aire()).item?.kind !== 'clock');
  await buscarEn('ofrenda');
  await hasta(filaReloj);
  await run(`${filaReloj}.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })); return true;`);
  check('… y con Mayús lo proyecta, sin saltar a Atajos', await hastaQue(enAireTipo('clock')) && await run("return document.querySelector('[data-modulo=\"atajos\"]').getAttribute('aria-pressed') === 'false' && !document.getElementById('buscar').open"));
  await m.accion(cookie, 'texts.remove', { id: textoBuscar });
  await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
  await sleep(300);
  check('V6, sin errores de JavaScript', !errores().length, errores());
  limpiar();

  // ---- Capturas ----
  if (CAPTURAS) {
    paso = 'capturas';
    // Como en un culto: Juan 3:16 al aire desde el orden, el reloj en la capa 1 y una pantalla de proyección conectada.
    await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
    await m.accion(cookie, 'layers.visible', { n: 1, visible: true });
    // La pila de capas (V10): la hora en la 1, un temporizador que corre en la 3 y, en la 4, un texto fijo que ya no está.
    const predicador = (await m.accion(cookie, 'time.save', { type: 'timer', title: 'Predicador', seconds: 1800 })).body.result?.id;
    const fijoPerdido = (await m.accion(cookie, 'texts.save', { style: 'fixed', text: 'Culto en vivo', author: '' })).body.result?.id;
    for (const n of [2, 3, 4]) await m.accion(cookie, 'layers.clear', { n });
    await m.accion(cookie, 'layers.set', { n: 3, kind: 'clock', data: { id: predicador }, visible: true });
    await m.accion(cookie, 'layers.set', { n: 4, kind: 'fixed', data: { id: fijoPerdido }, visible: true });
    await m.accion(cookie, 'texts.remove', { id: fijoPerdido });
    await m.accion(cookie, 'time.start', { id: predicador });
    await m.accion(cookie, 'projection.volume', { volume: 0.8 });
    await chrome.send('Target.createTarget', { url: `${m.url}/proyeccion`, background: true });
    await sleep(1500);
    const dir = path.join(ROOT, 'capturas-ui-ventana');
    fs.mkdirSync(dir, { recursive: true });
    // Lo que suena al aire, en pausa y con el puntero encima (sus mandos a la vista): un himno y un video blanco y uno negro.
    const videos = {};
    if (conFfmpeg) {
      await ir('/ventana#pestana=control&modulo=medios');
      await hasta("document.documentElement.dataset.listo === '1'");
      for (const [tono, color] of [['claro', 'white'], ['oscuro', 'black']]) {
        const archivo = path.join(TMP, `Video ${tono}.mp4`);
        spawnSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', `color=c=${color}:size=320x180:rate=15:duration=6`, '-pix_fmt', 'yuv420p', archivo]);
        const antes = new Set((await estado()).media.videos.map((v) => v.id));
        await elegirArchivos('#m-subir', [archivo]);
        await hasta("document.querySelector('.modal .btn.primary:not(:disabled)')", 10000);
        await pulsar('.modal .btn.primary');
        await hastaQue((s) => s.media.videos.some((v) => !antes.has(v.id) && v.status === 'ready'), 20000);
        videos[tono] = (await estado()).media.videos.find((v) => !antes.has(v.id))?.id;
      }
    }
    // Órdenes guardados para «Órdenes» y «Favoritos» (uno largo, uno favorito, uno de la semana pasada); «Culto de jóvenes»,
    // abierto sin estar en uso, es el de «orden-nota». Los demás se ven con el orden de antes abierto.
    const crear = async (name, date) => (await m.accion(cookie, 'order.create', { name, date })).body.result.id;
    const dia = (dias) => new Date(Date.now() - dias * 86_400_000).toLocaleDateString('sv'); // AAAA-MM-DD, del equipo
    await crear('Santa Cena', dia(7)).then((id) => m.accion(cookie, 'order.favorite', { id, on: true }));
    await crear('Culto de acción de gracias por los cincuenta años de la iglesia', dia(14));
    await crear('Vigilia de oración', dia(0));
    const jovenes = await crear('Culto de jóvenes', dia(0));
    let abierto = null;
    const himno = { kind: 'song', data: { number: 3 }, en: 12 };
    const EX_CUADRICULA = `if (document.querySelector('.xgrid')?.dataset.vista === 'lista') document.querySelector('[data-act="vista"]').click()`; // la vista se recuerda en el equipo
    const MEDIOS_CUADRICULA = "if (document.querySelector('.msecs[data-vista=\"lista\"]')) document.querySelector('[data-act=\"vista\"]')?.click()";
    // Cada vista con algo elegido, como la vería el voluntario. CAPTURAS_SOLO=himnario,medios y
    // CAPTURAS_TAMANOS=1366x768 acotan la tanda (para corregir, una pasada rápida; las seis, al cerrar).
    const BIBLIA_CITA = (q) => `const ci = document.getElementById('cita'); ci.value = ${JSON.stringify(q)}; ci.closest('form').requestSubmit(); await new Promise((r) => setTimeout(r, 700))`;
    // «Comparar» se recuerda en este equipo: cada vista de la Biblia parte de lo que quiere, no de lo que dejó la anterior.
    const BIBLIA_SIN_COMPARAR = "document.querySelector('[data-act=\"comparar\"][aria-pressed=\"true\"]')?.click()";
    const textoId = (await estado()).texts.list.find((t) => t.style !== 'fixed')?.id;
    // Lo de arriba (V6): las tarjetas de las píldoras y la de tareas con una que corre (1,5 s) y otra que falla.
    const SIN_TAREAS = "const { action: orden, state: est } = await import('/core/api.js'); for (const j of est.jobs?.list || []) await orden('jobs.dismiss', { id: j.id });";
    const TAREA = `${SIN_TAREAS} await orden('tools.install', { id: 'yt-dlp' });`;
    const PILDORA = (act) => `document.querySelector('[data-act="${act}"]')?.click()`;
    const VISTAS = [
      ['orden', 'pestana=control&modulo=orden', ''],
      ['orden-preparar', 'pestana=control&modulo=orden', "document.querySelector('.tl-it:not(.on):not(.past) .tl-main')?.click()"],
      ['orden-menu', 'pestana=control&modulo=orden', "document.querySelector('.tl-it:not(.on):not(.past) .mas')?.click()"],
      ['orden-anadir', 'pestana=control&modulo=orden', "document.querySelector('[data-act=\"anadir\"]')?.click()"],
      ['orden-ordenes', 'pestana=control&modulo=orden', "document.querySelector('[data-vista=\"ordenes\"]')?.click()"],
      ['orden-favoritos', 'pestana=control&modulo=orden', "document.querySelector('[data-vista=\"favoritos\"]')?.click()"],
      ['orden-nota', 'pestana=control&modulo=orden', ''],
      ['biblia', 'pestana=control&modulo=biblia', BIBLIA_SIN_COMPARAR],
      // Biblia: un capítulo abierto con un tramo elegido, una búsqueda de palabras y la comparación de dos versiones.
      ['biblia-capitulo', 'pestana=control&modulo=biblia', `${BIBLIA_SIN_COMPARAR}; ${BIBLIA_CITA('jn 3 16')}; document.querySelector('[data-verso="18"]')?.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true }))`],
      ['biblia-buscar', 'pestana=control&modulo=biblia', `${BIBLIA_SIN_COMPARAR}; ${BIBLIA_CITA('amor eterno')}`],
      ['biblia-comparar', 'pestana=control&modulo=biblia', `document.querySelector('[data-act="comparar"][aria-pressed="false"]:not(:disabled)')?.click(); ${BIBLIA_CITA('jn 3 16')}`],
      ['himnario', 'pestana=control&modulo=himnario', "document.querySelector('.hrow[data-n=\"2\"]')?.click()"],
      ['himnario-categorias', 'pestana=control&modulo=himnario', "document.querySelector('[data-vista=\"categorias\"]')?.click(); document.querySelector('.hcat-h[aria-expanded=\"false\"]')?.click()"],
      // Medios: la imagen (en la categoría «Anuncios»), un video y la presentación (en Principal) y la vista de lista.
      ['medios', 'pestana=control&modulo=medios', `${MEDIOS_CUADRICULA}; document.querySelector('[data-category]:not([data-category=""])')?.click(); document.querySelector('.msec[aria-label="Imágenes"] .mcard')?.click()`],
      ['medios-video', 'pestana=control&modulo=medios', `${MEDIOS_CUADRICULA}; document.querySelector('[data-category=""]')?.click(); document.querySelector('.msec[aria-label="Videos"] .mcard')?.click()`],
      ['medios-deck', 'pestana=control&modulo=medios', `${MEDIOS_CUADRICULA}; document.querySelector('[data-category=""]')?.click(); document.querySelector('.msec[aria-label="Presentaciones"] .mcard')?.click()`],
      ['medios-lista', 'pestana=control&modulo=medios', `document.querySelector('[data-category=""]')?.click(); if (!document.querySelector('.msecs[data-vista="lista"]')) document.querySelector('[data-act="vista"]')?.click(); document.querySelector('.msec[aria-label="Videos"] .mcard')?.click()`],
      ['textos', 'pestana=control&modulo=textos', "document.querySelector('#r-panel .prow')?.click()"],
      // Tiempo: un temporizador elegido, con su aspecto a la vista; y la pila de capas con un reloj que corre y un aviso.
      ['tiempo', 'pestana=control&modulo=tiempo', `document.querySelector('#r-panel .prow[data-id="${reloj}"]')?.click()`],
      ['pila-capas', 'pestana=control&modulo=orden', ''],
      ['sitios', 'pestana=control&modulo=web', "document.querySelector('#r-panel .prow')?.click()"],
      ['atajos', 'pestana=control&modulo=atajos', ''],
      ['ajustes', 'pestana=control&modulo=orden', "document.querySelector('[data-act=\"settings\"]')?.click()"],
      // Ajustes con «Revisar el equipo» abierta dentro de Programas.
      ['ajustes-revision', 'pestana=control&modulo=orden', "document.querySelector('[data-act=\"settings\"]')?.click(); await new Promise((r) => setTimeout(r, 500)); [...document.querySelectorAll('#ajustes button')].find((b) => b.textContent.includes('Revisar el equipo'))?.click(); await new Promise((r) => setTimeout(r, 600)); document.querySelector('#ajustes .rev')?.closest('.set').scrollIntoView({ block: 'start' })"],
      // Explorador: la carpeta de fotos, con varias elegidas y con un disco abierto.
      ['explorador', 'pestana=explorador', `await new Promise((r) => setTimeout(r, 900)); ${EX_CUADRICULA}`],
      ['explorador-elegidas', 'pestana=explorador', `await new Promise((r) => setTimeout(r, 900)); ${EX_CUADRICULA}; for (const c of [...document.querySelectorAll('.xgrid .fcell[data-tipo="imagen"]')].slice(0, 3)) c.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1, metaKey: true }))`],
      ['explorador-disco', 'pestana=explorador', `await new Promise((r) => setTimeout(r, 900)); ${EX_CUADRICULA}; [...document.querySelectorAll('.ex-side [data-grupo="discos"] .place')].find((p) => p.textContent.includes('MANNACAPT'))?.click(); await new Promise((r) => setTimeout(r, 900))`],
      // Tras importar: la elección vacía y el pie en «Listo» con «Ver en Medios».
      ['explorador-listo', 'pestana=explorador', `await new Promise((r) => setTimeout(r, 900)); ${EX_CUADRICULA}; document.querySelector('.xgrid .fcell[data-tipo="imagen"]').dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 })); await new Promise((r) => setTimeout(r, 200)); document.querySelector('.ex-foot [data-act="importar-medios"]').click(); for (let i = 0; i < 100 && !/^Listo/.test(document.querySelector('.ex-foot .pf-t b')?.textContent || ''); i += 1) await new Promise((r) => setTimeout(r, 100))`],
      ['explorador-lista', 'pestana=explorador', `await new Promise((r) => setTimeout(r, 900)); if (document.querySelector('.xgrid')?.dataset.vista !== 'lista') document.querySelector('[data-act="vista"]').click(); for (const c of [...document.querySelectorAll('.xgrid .fcell[data-tipo="imagen"]')].slice(1, 3)) c.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1, metaKey: true }))`],
      ['navegador', 'pestana=navegador', ''],
      ['himno', 'pestana=control&modulo=himnario', '', himno],
      // Lo vivo de cada tipo al aire (V5), con el módulo que lo pone al aire abierto al lado.
      ['aire-pasaje', 'pestana=control&modulo=biblia', ''],
      ...(otraVersion ? [['aire-comparar', 'pestana=control&modulo=biblia', '', { kind: 'compare', data: { versions: [biblia, otraVersion.id], ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 }, layout: 'columns' } }]] : []),
      ['aire-letras', 'pestana=control&modulo=himnario', '', { kind: 'lyrics', data: { number: 9 }, step: 1 }],
      ['aire-imagen', 'pestana=control&modulo=medios', '', { kind: 'image', data: { id: imagen.id, fit: 'contain' } }],
      ['aire-presentacion', 'pestana=control&modulo=medios', '', { kind: 'slides', data: { id: deck.id }, step: 1 }],
      ['aire-texto', 'pestana=control&modulo=textos', '', { kind: 'text', data: { id: textoId }, step: 0 }],
      ['aire-web', 'pestana=control&modulo=web', '', { kind: 'web', data: { id: pagina.id } }],
      ['aire-reloj', 'pestana=control&modulo=orden', '', { kind: 'clock', data: { id: reloj } }],
      ['aire-hora', 'pestana=control&modulo=orden', '', { kind: 'clock', data: { type: 'hora' } }],
      ['aire-nada', 'pestana=control&modulo=orden', '', { nada: true }],
      ['aire-negro', 'pestana=control&modulo=biblia', '', { kind: 'verses', data: { versionId: biblia, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } }, mode: 'black' }],
      ['aire-fondo', 'pestana=control&modulo=biblia', '', { kind: 'verses', data: { versionId: biblia, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } }, mode: 'clear' }],
      ...Object.entries(videos).map(([tono, id]) => [`video-${tono}`, 'pestana=control&modulo=medios', '', { kind: 'video', data: { id }, en: 2 }]),
      ['arriba-proyector', 'pestana=control&modulo=orden', PILDORA('proyector')],
      ['arriba-dispositivos', 'pestana=control&modulo=orden', PILDORA('dispositivos')],
      ['arriba-tareas', 'pestana=control&modulo=orden', `${TAREA} await new Promise((r) => setTimeout(r, 300)); ${PILDORA('tareas')}`],
      ['arriba-tareas-error', 'pestana=control&modulo=orden', `${TAREA} await new Promise((r) => setTimeout(r, 2100)); ${PILDORA('tareas')}`],
      ['arriba-compacto', 'pestana=explorador', `${SIN_TAREAS} ${PILDORA('dispositivos')}`],
      ['arriba-aviso', 'pestana=control&modulo=medios', SIN_TAREAS],
      ['aire-senalar', 'pestana=control&modulo=medios', "document.querySelector('.vtool[data-tool=\"point\"]')?.click()", { kind: 'image', data: { id: imagen.id, fit: 'contain' } }],
      ['explorador-himno', 'pestana=explorador', '', himno],
      ['navegador-himno', 'pestana=navegador', '', himno],
    ].filter(([n]) => !process.env.CAPTURAS_SOLO || process.env.CAPTURAS_SOLO.split(',').includes(n));
    // Un disco de mentira con fotos para «explorador-disco» (solo en Mac); se suelta al terminar la tanda.
    let discoCaptura = null;
    if (process.platform === 'darwin' && VISTAS.some(([n]) => n === 'explorador-disco')) {
      discoCaptura = montarDisco('MANNACAPT');
      discos.add(discoCaptura);
      fs.mkdirSync(path.join(discoCaptura, 'Culto del domingo'));
      for (const n of ['Portada', 'Alabanza', 'Mensaje', 'Despedida']) fs.writeFileSync(path.join(discoCaptura, `${n}.png`), examplePoster(640, 360));
      await sleep(3000); // el servidor mira los discos cada 2 s
    }
    const TAMANOS = [[1024, 700], [1366, 768], [1920, 1080]].filter(([w, hh]) => !process.env.CAPTURAS_TAMANOS || process.env.CAPTURAS_TAMANOS.split(',').includes(`${w}x${hh}`));
    let puesto = 'juan';
    for (const [w, hgt] of TAMANOS) {
      for (const tema of ['claro', 'oscuro']) {
        await tamano(w, hgt);
        for (const [nombre, hash, preparar, suena] of VISTAS) {
          const quiero = suena ? JSON.stringify(suena) : 'juan';
          if (quiero !== puesto) {
            puesto = quiero;
            if (!suena) await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
            else if (suena.nada) await m.accion(cookie, 'projection.clear');
            else {
              await m.accion(cookie, 'projection.show', { kind: suena.kind, data: suena.data, ...(suena.step != null ? { step: suena.step } : {}) });
              if (suena.en != null) await m.accion(cookie, 'projection.control', { playing: false, position: suena.en });
            }
            await m.accion(cookie, 'projection.mode', { mode: suena?.mode || 'live' });
          }
          const abre = nombre === 'orden-nota' ? jovenes : orig;
          if (abierto !== abre) { abierto = abre; await m.accion(cookie, 'order.open', { id: abre }); }
          await ir(`/ventana?captura=${w}${tema}${nombre}#${hash}&tema=${tema}`);
          await hasta("document.documentElement.dataset.listo === '1'");
          // La vista del Orden se recuerda en el dispositivo: cada captura de «orden» parte de «Este orden».
          const parte = nombre.startsWith('orden') ? `document.querySelector('[data-vista="este"]')?.click(); ${preparar}` : preparar;
          if (parte) await run(`${parte}; return true;`);
          await raton('mouseMoved', 1, 1);
          if (suena) { await sleep(500); const v = await caja('.air-view'); if (v) await raton('mouseMoved', v.x, v.y - 20); }
          await sleep(700);
          const { data } = (await chrome.send('Page.captureScreenshot', { format: 'png' })).result;
          fs.writeFileSync(path.join(dir, `${nombre}-${w}x${hgt}-${tema}.png`), Buffer.from(data, 'base64'));
        }
      }
    }
    if (discoCaptura) soltarDisco(discoCaptura);
    for (const j of (await estado()).jobs?.list || []) await m.accion(cookie, 'jobs.dismiss', { id: j.id }); // las tareas de «arriba-…»
    console.log(`Capturas en ${dir}`);
  }

  // ---- Ajustes: el tamaño de la interfaz y la carpeta de contenido ----
  // Al final: cambiar la carpeta de contenido deja sin el himnario de mentira (MANNA_HIMNARIO) a lo que viniera después.
  paso = 'Ajustes: tamaño y carpeta de contenido';
  await tamano(1366, 768);
  await ir('/ventana');
  await hasta("document.documentElement.dataset.listo === '1'");
  await pulsar('[data-act="settings"]');
  await hasta("document.getElementById('ajustes').matches(':popover-open')");
  check('Ajustes de la ventana no ofrece «Tamaño de la interfaz» (la ventana se adapta sola)', await run("return !document.querySelector('#ajustes input[aria-label=\"Tamaño de la interfaz\"]')"));
  await hasta("document.getElementById('ajustes').matches(':popover-open')");
  // Lo que la página manda al servidor, para ver que «Abrir la carpeta» y «Cambiar…» hicieron su pedido y no fallaron.
  await run("window.__acc = []; const f = window.fetch; window.fetch = async (...a) => { const r = await f(...a); if (String(a[0]).includes('/api/action')) window.__acc.push({ cuerpo: String(a[1]?.body), estado: r.status }); return r; }; return true;");
  const pidio = (tipo) => `window.__acc.some((x) => x.cuerpo.includes('${tipo}') && x.estado === 200)`;
  const boton = (texto) => `[...document.querySelectorAll('#ajustes button')].find((b) => b.textContent.trim() === ${JSON.stringify(texto)})`;
  await run(`${boton('Cambiar…')}.click(); return true;`);
  check('Carpeta de contenido: «Cambiar…» elige la carpeta (system.contentPick) y la usa (system.contentSet)', await hasta(`${pidio('system.contentPick')} && ${pidio('system.contentSet')}`));
  check('… Manna usa la carpeta elegida y Ajustes la muestra', await hastaQue((st) => st.system.content.dir === ELEGIDA) && await hasta(`document.querySelector('#ajustes .content-path').textContent === ${JSON.stringify(ELEGIDA)}`));
  await run(`${boton('Abrir la carpeta')}.click(); return true;`);
  check('… «Abrir la carpeta» funciona en la ventana (system.contentOpen)', await hasta(pidio('system.contentOpen')));
  // La carpeta elegida está vacía: la ventana lo avisa en el hueco del estado, con «Elegir la carpeta…».
  check('Avisos: con la carpeta de contenido vacía, la ventana lo dice y ofrece «Elegir la carpeta…»', await hasta("(() => { const t = document.querySelector('.air-h .toast'); return t && t.textContent.includes('vacía') && [...t.querySelectorAll('button')].some((b) => b.textContent === 'Elegir la carpeta…'); })()"), await run("return document.querySelector('.air-h')?.textContent"));
  await run("window.__acc = []; return true;");
  await run("[...document.querySelectorAll('.air-h .toast button')].find((b) => b.textContent === 'Elegir la carpeta…').click(); return true;");
  check('… «Elegir la carpeta…» abre la ventana del sistema (system.contentPick)', await hasta(pidio('system.contentPick')));
  await run("document.querySelector('.air-h .toast [aria-label=\"Cerrar el aviso\"]').click(); return true;");
  check('… y la × lo cierra', await hasta("!document.querySelector('.air-h .toast')"));
  check('… sin errores de JavaScript', !errores().length, errores());
  limpiar();
} catch (err) {
  check(`sin fallos inesperados (${paso})`, false, err.stack || err);
} finally {
  for (const d of discos) soltarDisco(d);
  sitio.close();
  descargas.close();
  chrome.close();
  await m.parar();
  // Después de parar Manna: en Windows, con sus archivos abiertos, no se deja borrar (EPERM).
  try { fs.rmSync(TMP, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 }); } catch (err) { console.log(`No se pudo borrar ${TMP}: ${err.message}`); }
}
console.log(fallos ? `\n${fallos} comprobaciones fallaron.` : '\nTodo correcto.');
process.exit(fallos ? 1 : 0);
