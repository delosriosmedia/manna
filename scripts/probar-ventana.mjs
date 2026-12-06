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

  // Ayudas de uso: el estado de Manna, una tecla de verdad y esperar a que el servidor diga algo.
  const MOD = { shift: 8, ctrl: 2, meta: 4 };
  const tecla = async (key, { shift = false, ctrl = false } = {}) => {
    const code = key.length === 1 ? `Key${key.toUpperCase()}` : key;
    const vk = { ArrowRight: 39, ArrowLeft: 37, Enter: 13, Escape: 27, PageDown: 34, PageUp: 33 }[key] || key.toUpperCase().charCodeAt(0);
    const modifiers = (shift ? MOD.shift : 0) | (ctrl ? MOD.ctrl : 0);
    const text = key === 'Enter' ? '\r' : key.length === 1 ? (shift ? key.toUpperCase() : key) : undefined;
    await chrome.send('Input.dispatchKeyEvent', { type: 'keyDown', key: shift && key.length === 1 ? key.toUpperCase() : key, code, windowsVirtualKeyCode: vk, modifiers, text });
    await chrome.send('Input.dispatchKeyEvent', { type: 'keyUp', key: shift && key.length === 1 ? key.toUpperCase() : key, code, windowsVirtualKeyCode: vk, modifiers });
    await sleep(150);
  };
  const aire = async () => (await estado()).projection;
  const hastaQue = async (fn, ms = 5000) => { for (const fin = Date.now() + ms; Date.now() < fin; await sleep(100)) { const s = await estado(); if (fn(s)) return true; } return false; };
  const pulsar = (sel) => run(`const el = document.querySelector(${JSON.stringify(sel)}); if (!el) throw new Error('no está ${sel.replace(/'/g, '')}'); el.click(); return true;`);
  const enAire = (id, step) => (s) => s.projection.item?.source?.orderId === id && (step === undefined || s.projection.item.source.step === step);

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
  check('la pestaña Explorador ocupa la ventana y dice que llega en la próxima entrega', await hasta("document.getElementById('app').dataset.tab === 'explorador' && document.querySelector('#r-panel .lempty')?.textContent.includes('próxima entrega') && document.getElementById('r-air').classList.contains('compact')"));
  await tecla('3', { ctrl: true });
  check('Ctrl+3 abre el Navegador', await hasta("document.getElementById('app').dataset.tab === 'navegador'"));
  await tecla('1', { ctrl: true });
  check('Ctrl+1 vuelve a Control', await hasta("document.getElementById('app').dataset.tab === 'control'"));
  await pulsar('[data-modulo="himnario"]');
  check('un módulo de la próxima entrega lo dice y lleva a la interfaz anterior', await hasta("document.querySelector('#r-panel a[href=\"/control#himnario\"]') && document.querySelector('#r-panel .ps').textContent.includes('próxima entrega')"));
  await pulsar('[data-act="settings"]');
  await hasta("document.getElementById('ajustes').matches(':popover-open')");
  await pulsar('#ajustes [data-opcion="oscuro"]');
  check('Ajustes cambia el tema (oscuro)', await hasta("document.documentElement.dataset.theme === 'dark'"));
  await pulsar('#ajustes [data-opcion="claro"]');
  check('… y claro, y se recuerda en la dirección', await hasta("document.documentElement.dataset.theme === 'light' && location.hash.includes('tema=claro')"));
  check('Ajustes lleva a la interfaz anterior (/control)', await run("return Boolean(document.querySelector('#ajustes a[href=\"/control\"]'))"));
  await tecla('Escape');

  // ---- T2: la zona de mandos, con las órdenes reales ----
  paso = 'T2';
  await pulsar('[data-modulo="orden"]');
  await hasta("document.querySelector('.stepper')");
  await pulsar('[data-act="step"][data-d="1"]');
  check('› pasa al versículo siguiente (projection.step)', await hastaQue(enAire(juan.id, 1)));
  check('en el último paso, › no salta a otro elemento del orden', await hasta("document.querySelector('[data-act=\"step\"][data-d=\"1\"]')?.getAttribute('aria-disabled') === 'true' && document.querySelector('.stepper .end')?.textContent.includes('Romanos')"));
  await run("document.activeElement?.blur(); return true;");
  await tecla('ArrowRight');
  await sleep(400);
  check('→ tampoco salta: sigue Juan 3:17', enAire(juan.id, 1)(await estado()));
  await tecla('ArrowLeft');
  check('← vuelve al versículo anterior', await hastaQue(enAire(juan.id, 0)));
  await pulsar('.srow[data-paso="1"]');
  check('tocar una fila de los pasos la pone al aire', await hastaQue(enAire(juan.id, 1)));
  await tecla('b', { shift: true });
  check('Mayús+B pone la pantalla en negro', await hastaQue((s) => s.projection.mode === 'black'));
  check('… y la vista y el estado lo dicen, sin rojo', await hasta("document.querySelector('.air-h .st-negro') && !document.querySelector('.air-h .st-aire') && document.querySelector('.mt[aria-pressed=\"true\"]')?.textContent.includes('Negro')"));
  await tecla('b', { shift: true });
  check('Mayús+B otra vez vuelve al aire', await hastaQue((s) => s.projection.mode === 'live'));
  await pulsar('.mt[aria-keyshortcuts="Shift+C"]');
  check('«Solo fondo» deja solo el fondo', await hastaQue((s) => s.projection.mode === 'clear'));
  await tecla('c', { shift: true });
  check('Mayús+C lo quita', await hastaQue((s) => s.projection.mode === 'live'));
  await m.accion(cookie, 'projection.show', verso(45, 8, 28));
  check('tras un salto, «Volver» ofrece lo de antes con su cuenta', await hasta("document.querySelector('.undo-b.on')?.textContent.includes('Volver a Juan 3:16') && /\\d s/.test(document.querySelector('.undo-b .cnt').textContent)"));
  await pulsar('.undo-b');
  check('«Volver» lo deshace (projection.back)', await hastaQue(enAire(juan.id, 1)));
  await run("const r = document.querySelector('.blk .volume input[type=range]'); r.value = 40; r.dispatchEvent(new Event('input', { bubbles: true })); return true;");
  check('el volumen de Manna cambia (projection.volume)', await hastaQue((s) => Math.abs((s.live.volume ?? 1) - 0.4) < 0.01));
  await m.accion(cookie, 'layers.set', { n: 1, kind: 'clock', data: { type: 'hora' }, visible: true });
  await hasta("document.querySelector('.cchip[data-capa=\"1\"]')");
  await pulsar('.cchip[data-capa="1"]');
  check('el interruptor de una capa la apaga (layers.visible)', await hastaQue((s) => s.layers.slots[0].visible === false));
  check('… y lo dice', await hasta("document.querySelector('.cchip[data-capa=\"1\"]')?.getAttribute('aria-checked') === 'false'"));
  check('los mandos del tipo al aire están en la zona (versión del pasaje)', await run("return Boolean(document.querySelector('#r-zona .live-controls .bible-bar'))"));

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
  check('una cita escrita elige el pasaje y muestra su texto', await hasta("document.querySelector('.preview .vrow')?.textContent.includes('Porque de tal manera') && document.querySelector('.nb[aria-pressed=\"true\"]')?.textContent === '16'"));
  await pulsar('[data-act="proyectar"]');
  check('«Proyectar» pone el pasaje al aire, fuera del orden (projection.show)', await hastaQue((s) => s.projection.item?.reference === 'Juan 3:16' && !s.projection.item.source.orderId));
  const antes = (await estado()).order.items.length;
  await pulsar('[data-act="alorden"]');
  check('«Añadir al orden» lo pone al final (order.add)', await hastaQue((s) => s.order.items.length === antes + 1));
  await hasta("document.querySelector('[data-act=\"deshacer\"]')");
  await pulsar('[data-act="deshacer"]');
  check('«Deshacer» lo quita (order.remove)', await hastaQue((s) => s.order.items.length === antes));
  await run("const i = document.getElementById('cita'); i.value = 'zzz 9'; i.closest('form').requestSubmit(); return true;");
  check('una cita que no se entiende avisa bajo el campo', await hasta("document.getElementById('cita-err').textContent.includes('No encontré')"));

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

  // ---- Capturas ----
  if (CAPTURAS) {
    paso = 'capturas';
    // Como en un culto: Juan 3:16 al aire desde el orden, el reloj en la capa 1 y una pantalla de proyección conectada.
    await m.accion(cookie, 'order.show', { id: juan.id, step: 0 });
    await m.accion(cookie, 'layers.visible', { n: 1, visible: true });
    await m.accion(cookie, 'projection.volume', { volume: 0.8 });
    await chrome.send('Target.createTarget', { url: `${m.url}/proyeccion`, background: true });
    await sleep(1500);
    const dir = path.join(ROOT, 'capturas-ui-ventana');
    fs.mkdirSync(dir, { recursive: true });
    for (const [w, hgt] of [[1024, 700], [1366, 768], [1920, 1080]]) {
      for (const tema of ['claro', 'oscuro']) {
        await tamano(w, hgt);
        await ir(`/ventana?captura=${w}${tema}#pestana=control&modulo=orden&tema=${tema}`);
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
