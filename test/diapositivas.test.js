import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createApp } from '../server/core/app.js';
import system from '../server/modules/system/index.js';
import projection from '../server/modules/projection/index.js';
import order from '../server/modules/order/index.js';
import slides from '../server/modules/slides/index.js';
import { collect, createExporter, explain, exportPlan, isPresentation, LIVE_SCRIPT, livePlan, MAC_SCRIPT, openLive, readLine, readLiveLine, WIN_SCRIPT } from '../server/modules/slides/powerpoint.js';
import { fakePresentation, writeFakePowerPoint } from '../scripts/lib/powerpoint-falso.mjs';
import { makePng } from '../scripts/lib/png.mjs';
import { makeKey } from '../scripts/lib/keynote.mjs';
import { makePptx, zip } from '../scripts/lib/pptx.mjs';
import { makeFont } from '../scripts/lib/letra.mjs';
import { hasMotion, readZip } from '../server/modules/slides/pptx.js';

// Las letras que falten no se buscan en internet: un repositorio que no contesta (Manna las busca solo al convertir una
// presentación desde el 2026-11-14).
process.env.MANNA_LETRAS_URL ??= 'http://127.0.0.1:9';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-diapositivas-'));
test.after(() => fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }));
const sleep = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });
// La imagen JPG más pequeña posible (un punto): para el servidor, una página ya convertida.
const JPG = Buffer.from('/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////wgALCAABAAEBAREA/8QAFBABAAAAAAAAAAAAAAAAAAAAAP/aAAgBAQABPxA=', 'base64');

test('isPresentation reconoce un PowerPoint por su contenido, no por su nombre', () => {
  assert.equal(isPresentation(fakePresentation()), true, 'moderno (.pptx): empieza como un ZIP');
  assert.equal(isPresentation(Buffer.from([0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0, 0])), true, 'antiguo (.ppt)');
  assert.equal(isPresentation(Buffer.from('%PDF-1.7 esto es un PDF')), false);
  assert.equal(isPresentation(JPG), false);
  assert.equal(isPresentation(Buffer.from('PK')), false, 'demasiado corto');
  assert.equal(isPresentation(null), false);
});

test('las órdenes para PowerPoint nunca llevan la ruta pegada en el texto', () => {
  const input = 'C:\\Datos de Manna\\tmp\\presentación "final".pptx';
  const win = exportPlan('win32', { input, dir: 'C:\\salida' });
  assert.equal(win.file, 'powershell.exe');
  assert.equal(win.args.at(-2), '-EncodedCommand');
  const script = Buffer.from(win.args.at(-1), 'base64').toString('utf16le');
  assert.equal(script, WIN_SCRIPT, 'el guion viaja codificado, entero');
  assert.equal(win.args.join(' ').includes('Datos de Manna'), false);
  assert.deepEqual([win.env.MANNA_PPT_ENTRADA, win.env.MANNA_PPT_SALIDA], [input, 'C:\\salida'], 'las rutas van en variables de entorno');
  // Sin ventana, sin cerrar un PowerPoint que ya estuviera en uso, y sin las diapositivas ocultas.
  assert.match(script, /Presentations\.Open\(\$entrada, -1, 0, 0\)/);
  assert.match(script, /\$abiertas -eq 0/);
  assert.match(script, /SlideShowTransition\.Hidden -eq 0/);
  assert.match(script, /"MANNA`ttotal`t"/);

  // El pase en vivo: igual, codificado y con la ruta aparte; solo en Windows.
  const live = livePlan('win32', { input });
  assert.equal(Buffer.from(live.args.at(-1), 'base64').toString('utf16le'), LIVE_SCRIPT);
  assert.equal(live.args.join(' ').includes('Datos de Manna'), false);
  assert.equal(live.env.MANNA_PPT_ENTRADA, input);
  assert.equal(livePlan('darwin', { input }), null, 'en Mac PowerPoint no deja elegir la pantalla');
  assert.match(LIVE_SCRIPT, /Presentations\.Open\(\$env:MANNA_PPT_ENTRADA, -1, 0, -1\)/);
  assert.match(LIVE_SCRIPT, /\$abiertas -eq 0/);
  assert.match(LIVE_SCRIPT, /"MANNA`t\$que`t\$valor`t\$n"/);
  assert.deepEqual(readLiveLine('MANNA\tdiapositiva\t4\t7\r'), { what: 'diapositiva', value: 4, text: '4', n: '7' });
  assert.deepEqual(readLiveLine('MANNA\tfin\t\t'), { what: 'fin', value: 0, text: '', n: '' });
  assert.equal(readLiveLine('WARNING: algo'), null);

  const mac = exportPlan('darwin', { input: '/tmp/a b.pptx', dir: '/tmp/salida' });
  assert.deepEqual([mac.file, mac.args[0], mac.args[1]], ['osascript', '-e', MAC_SCRIPT]);
  assert.deepEqual(mac.args.slice(2), ['/tmp/a b.pptx', '/tmp/salida'], 'las rutas van como argumentos');
  assert.equal(MAC_SCRIPT.includes('/tmp'), false);
  assert.match(MAC_SCRIPT, /if not estabaAbierto then quit/);
  // En Mac se pide un PDF: PowerPoint no exporta imágenes cuando se le pide por AppleScript.
  assert.match(MAC_SCRIPT, /save as PDF/);

  assert.equal(exportPlan('linux', { input: 'a', dir: 'b' }), null);
  const fake = exportPlan('win32', { input: 'a', dir: 'b', fake: '/x/guion.mjs' });
  assert.deepEqual([fake.file, fake.args], [process.execPath, ['/x/guion.mjs']]);
});

test('readLine, collect y explain entienden lo que deja y dice PowerPoint', () => {
  assert.deepEqual(readLine('MANNA\ttotal\t24\r'), { total: 24 });
  assert.deepEqual(readLine('MANNA\tslide\t3'), { slide: 3 });
  assert.equal(readLine('MANNA\tslide\tx'), null);
  assert.equal(readLine('otra cosa'), null);
  // En Mac, PowerPoint deja "Slide1.jpeg"… (con Office en español, "Diapositiva1.jpeg"): manda el número.
  const mac = path.join(tmp, 'mac');
  fs.mkdirSync(mac);
  for (const name of ['Slide10.jpeg', 'Slide2.jpeg', 'Slide1.jpeg', 'notas.txt']) fs.writeFileSync(path.join(mac, name), '');
  assert.deepEqual(collect(mac).map((p) => [path.basename(p.file), p.thumb]), [['Slide1.jpeg', null], ['Slide2.jpeg', null], ['Slide10.jpeg', null]]);
  const win = path.join(tmp, 'win');
  fs.mkdirSync(win);
  for (const name of ['2.jpg', 'm2.jpg', '1.jpg', 'm1.jpg']) fs.writeFileSync(path.join(win, name), '');
  assert.deepEqual(collect(win).map((p) => [path.basename(p.file), path.basename(p.thumb)]), [['1.jpg', 'm1.jpg'], ['2.jpg', 'm2.jpg']]);
  assert.deepEqual(collect(path.join(tmp, 'no-existe')), []);
  assert.match(explain('execution error: Not authorized to send Apple events to Microsoft PowerPoint. (-1743)', 'darwin'), /Automatización/);
  assert.match(explain('Retrieving the COM class factory ... 80040154 Class not registered', 'win32'), /PDF/);
  assert.match(explain('execution error: Microsoft PowerPoint detectó un error: Tiempo límite agotado para un evento Apple. (-1712)', 'darwin'), /acéptalo/);
  assert.match(explain('algo raro', 'win32'), /Guárdala como PDF/);
  assert.match(explain('execution error: MANNA_SIN_PERMISO (-2700)', 'darwin'), /Conceder acceso/);
});

// ---- Contra el servidor de verdad ----
async function start(name, env = {}) {
  Object.assign(process.env, env);
  const dataDir = path.join(tmp, name);
  const app = createApp({ rootDir: ROOT, dataDir, biblesDir: path.join(tmp, 'biblias'), mediaDir: path.join(tmp, `${name}-carpeta`) });
  for (const setup of [system, projection, order, slides]) await setup(app);
  await app.tools.scan();
  for (const key of Object.keys(env)) delete process.env[key];
  const server = http.createServer(app.handle);
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const base = `http://127.0.0.1:${server.address().port}`;
  const login = async (role) => {
    const res = await fetch(`${base}/api/session`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ role }) });
    return res.headers.get('set-cookie').split(';')[0];
  };
  let cookie = await login('control');
  const request = (url, options = {}) => fetch(base + url, { ...options, headers: { ...options.headers, cookie } });
  const json = async (res) => ({ ...(await res.json()), http: res.status });
  const api = {
    app, dataDir, request,
    as: async (role) => { cookie = await login(role); },
    send: async (type, payload = {}) => json(await request('/api/action', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ type, payload }) })),
    put: async (url, body = '') => json(await request(url, { method: 'POST', headers: { 'Content-Type': 'application/octet-stream' }, body })),
    state: async () => (await request('/api/state')).json(),
    decks: async () => (await api.state()).slides.decks,
    async settle(id, status, ms = 15_000) {
      for (let waited = 0; waited < ms; waited += 50) {
        const deck = (await api.decks()).find((d) => d.id === id);
        if (deck?.status === status) return deck;
        await sleep(50);
      }
      return null;
    },
    async stop() {
      await app.close();
      await new Promise((resolve) => server.close(resolve));
    },
  };
  return api;
}

test('una letra que no está en ningún repositorio la sube el administrador, y se convierte de nuevo la que la pedía', async () => {
  const fake = writeFakePowerPoint(path.join(tmp, 'falso-letras'), { slides: 1 });
  const fonts = path.join(tmp, 'letras-del-equipo');
  const s = await start('letra', { MANNA_POWERPOINT_PRUEBA: fake, MANNA_FALTA: 'deckcraft', MANNA_LETRAS: fonts });
  process.env.MANNA_LETRAS = fonts;
  try {
    process.env.MANNA_POWERPOINT_PRUEBA = fake;
    const added = await s.put('/api/slides/powerpoint?name=Mensaje&ext=.pptx', makePptx([{ text: 'Uno', font: 'Letra Comercial' }]));
    let deck = await s.settle(added.id, 'ready');
    assert.deepEqual(deck.missingFonts, ['Letra Comercial'], 'falta, y la búsqueda sola no la encuentra');
    const font = makeFont('Letra Comercial');
    await s.as('alabanza');
    assert.equal((await s.put('/api/slides/letra', font)).http, 403, 'solo el administrador');
    await s.as('control');
    assert.equal((await s.put('/api/slides/letra', 'esto no es una letra')).http, 415);
    const up = await s.put('/api/slides/letra', font);
    assert.deepEqual([up.http, up.families, up.fixed], [200, ['letra comercial'], ['Letra Comercial']]);
    assert.equal(fs.readdirSync(fonts).length, 1, 'en la carpeta de letras de quien usa el equipo');
    for (let waited = 0; waited < 15_000 && !deck?.redone; waited += 50) {
      deck = (await s.decks()).find((d) => d.id === added.id);
      await sleep(50);
    }
    assert.ok(deck.redone && !deck.missingFonts, 'se convierte de nuevo, ya sin el aviso');
  } finally {
    delete process.env.MANNA_POWERPOINT_PRUEBA;
    delete process.env.MANNA_LETRAS;
    await s.stop();
  }
});

test('un PDF llega ya convertido en imágenes, página a página, y se proyecta diapositiva a diapositiva', async () => {
  const s = await start('pdf');
  try {
    assert.equal((await s.put('/api/slides?name=x&pages=0')).http, 400);
    assert.equal((await s.put('/api/slides?name=x&pages=9999')).http, 413);
    const { id } = await s.put('/api/slides?name=Informe%20de%20tesorer%C3%ADa&pages=3');
    assert.match(id, /^[0-9a-f]{12}$/);
    assert.deepEqual(await s.decks(), [], 'mientras llegan las páginas no se ve en la biblioteca');

    assert.equal((await s.put(`/api/slides/${id}/pages/1`, JPG)).http, 200);
    assert.equal((await s.put(`/api/slides/${id}/pages/1?mini=1`, JPG)).http, 200);
    assert.equal((await s.put(`/api/slides/${id}/pages/2`, makePng(4, 4))).http, 415, 'una página que no es JPG se rechaza');
    assert.equal((await s.put(`/api/slides/${id}/pages/2`, 'esto no es una imagen')).http, 415);
    assert.equal((await s.put(`/api/slides/${id}/pages/9`, JPG)).http, 400, 'una página que la presentación no tiene');
    assert.equal((await s.send('slides.finish', { id })).http, 409, 'no se da por terminada si faltan páginas');
    for (const n of [2, 3]) {
      assert.equal((await s.put(`/api/slides/${id}/pages/${n}`, JPG)).http, 200);
      assert.equal((await s.put(`/api/slides/${id}/pages/${n}?mini=1`, JPG)).http, 200);
    }
    const done = await s.send('slides.finish', { id });
    assert.deepEqual([done.http, done.result.status, done.result.pages, done.result.thumbs, done.result.ext, done.result.source], [200, 'ready', 3, true, 'jpg', 'pdf']);
    const [deck] = await s.decks();
    assert.deepEqual([deck.name, deck.base, deck.width, deck.height], ['Informe de tesorería', `/media/diapositivas/${id}/`, 1, 1]);
    assert.equal((await s.request(`${deck.base}3.${deck.ext}`)).status, 200);
    assert.equal((await s.request(`${deck.base}m3.jpg`)).status, 200);
    assert.equal((await s.put(`/api/slides/${id}/pages/1`, JPG)).http, 400, 'ya publicada, no admite más páginas');

    // Al aire: cada diapositiva es un paso, con la que viene a la vista.
    let shown = await s.send('projection.show', { kind: 'slides', data: { id }, step: 1 });
    assert.deepEqual([shown.result.kind, shown.result.number, shown.result.pages, shown.result.url, shown.result.thumb, shown.result.reference], ['slides', 2, 3, `${deck.base}2.jpg`, `${deck.base}m2.jpg`, 'Diapositiva 2']);
    assert.deepEqual(shown.result.next, { number: 3, thumb: `${deck.base}m3.jpg` });
    await s.send('projection.control', { zoom: 2.5, x: 0.2, fit: 'cover' });
    assert.deepEqual((await s.state()).live.state, { fit: 'contain', zoom: 2.5, x: 0.2, y: 0.5 }, 'se acerca y se desplaza; siempre completa');
    shown = await s.send('projection.step', { delta: 1 });
    assert.deepEqual([shown.result.number, shown.result.next], [3, null]);
    assert.equal((await s.state()).live.state.zoom, 1, 'cada diapositiva empieza en vista completa');
    assert.equal((await s.send('projection.step', { delta: 1 })).result, null, 'tras la última no hay más');
    assert.equal((await s.send('projection.step', { delta: -1 })).result.number, 2);

    // En el orden del culto: un elemento con tantos pasos como diapositivas.
    const item = (await s.send('order.add', { kind: 'slides', data: { id } })).result;
    assert.deepEqual([item.kind, item.title, item.subtitle, item.steps], ['slides', 'Informe de tesorería', 'PDF', 3]);
    const steps = await (await s.request(`/api/order/${item.id}/steps`)).json();
    assert.deepEqual(steps.steps.map((step) => step.thumb), [1, 2, 3].map((n) => `${deck.base}m${n}.jpg`));
    assert.equal((await s.send('order.show', { id: item.id })).result.number, 1);
    assert.equal((await s.send('projection.step', { delta: 1 })).result.number, 2);

    // Una función sin permiso de edición no sube ni borra.
    await s.as('proyeccion');
    assert.equal((await s.put('/api/slides?name=x&pages=2')).http, 403);
    assert.equal((await s.send('slides.remove', { id })).http, 403);
    await s.as('presentador');
    assert.equal((await s.send('projection.show', { kind: 'slides', data: { id }, step: 0 })).http, 200, 'el orador proyecta');
    await s.as('control');

    await s.send('slides.rename', { id, name: '  Informe   del trimestre ' });
    assert.equal((await s.decks())[0].name, 'Informe del trimestre');
    assert.equal((await s.state()).projection.item.title, 'Informe del trimestre', 'lo que está al aire recibe el nombre nuevo');
    assert.equal((await s.send('slides.rename', { id, name: '  ' })).http, 400);
    assert.equal((await s.send('slides.remove', { id })).http, 200);
    assert.deepEqual(await s.decks(), []);
    assert.equal(fs.existsSync(path.join(s.dataDir, 'media', 'diapositivas', id)), false, 'se borran sus imágenes');
    assert.equal((await s.send('projection.show', { kind: 'slides', data: { id }, step: 0 })).http, 404);
  } finally {
    await s.stop();
  }
});

test('un PowerPoint lo convierte el PowerPoint del equipo principal, como tarea con avance', async () => {
  const fake = writeFakePowerPoint(path.join(tmp, 'falso'), { slides: 3, pause: 40 });
  const s = await start('powerpoint', { MANNA_POWERPOINT_PRUEBA: fake, MANNA_FALTA: 'deckcraft' });
  try {
    assert.equal(s.app.tools.has('powerpoint'), true);
    assert.equal((await s.put('/api/slides/powerpoint?name=x&ext=.odp', fakePresentation())).http, 415, 'solo PowerPoint y Keynote');
    assert.equal((await s.put('/api/slides/powerpoint?name=x&ext=.pptx', 'esto no es un PowerPoint')).http, 415, 'se reconoce por su contenido');
    process.env.MANNA_POWERPOINT_PRUEBA = fake;
    const added = await s.put('/api/slides/powerpoint?name=Escuela%20sab%C3%A1tica&ext=.pptx', fakePresentation());
    assert.deepEqual([added.http, added.status, added.source, added.pages], [200, 'converting', 'powerpoint', 0]);
    assert.equal((await s.send('projection.show', { kind: 'slides', data: { id: added.id }, step: 0 })).http, 409, 'mientras se convierte no se puede proyectar');
    assert.equal((await s.send('order.add', { kind: 'slides', data: { id: added.id } })).http, 404);
    const deck = await s.settle(added.id, 'ready');
    assert.ok(deck, 'termina de convertirse');
    // El de mentira entrega PNG y sin miniaturas: la interfaz usará la propia imagen.
    assert.deepEqual([deck.pages, deck.ext, deck.thumbs, deck.width, deck.height], [3, 'png', false, 640, 360]);
    assert.equal((await s.request(`${deck.base}3.png`)).headers.get('content-type'), 'image/png');
    const shown = await s.send('projection.show', { kind: 'slides', data: { id: deck.id }, step: 0 });
    assert.deepEqual([shown.result.thumb, shown.result.next.thumb], [`${deck.base}1.png`, `${deck.base}2.png`]);
    assert.equal((await s.send('order.add', { kind: 'slides', data: { id: deck.id } })).result.subtitle, 'PowerPoint');
    assert.deepEqual(fs.readdirSync(path.join(s.dataDir, 'tmp')), [], 'no quedan restos de la conversión');

    // Un Keynote se traduce al recibirlo y sigue como un PowerPoint; uno que no se puede leer, se dice.
    const keyBad = await s.put('/api/slides/powerpoint?name=x&ext=.key', fakePresentation());
    assert.deepEqual([keyBad.http, /Keynote/.test(keyBad.error), /PDF/.test(keyBad.error)], [415, true, true]);
    const keyAdded = await s.put('/api/slides/powerpoint?name=Keynote%20de%20prueba&ext=.key', makeKey([{ thumbnail: makePng(4, 4), items: [{ type: 'text', x: 0, y: 0, w: 300, h: 40, text: 'Hola' }, { type: 'chart', x: 0, y: 50, w: 100, h: 50 }] }, { items: [] }]));
    assert.deepEqual([keyAdded.http, keyAdded.status, keyAdded.source, keyAdded.soft], [200, 'converting', 'keynote', [1]]);
    const keyDeck = await s.settle(keyAdded.id, 'ready');
    assert.ok(keyDeck, 'un Keynote termina de convertirse');
    assert.ok(readZip(path.join(s.dataDir, 'presentaciones', `${keyDeck.id}.pptx`), (n) => n === 'ppt/presentation.xml').size, 'lo que queda es un PowerPoint');
    assert.equal((await s.send('order.add', { kind: 'slides', data: { id: keyDeck.id } })).result.subtitle, 'Keynote');
    assert.deepEqual(fs.readdirSync(path.join(s.dataDir, 'tmp')), [], 'no queda el .key ni otros restos');
    await s.send('slides.remove', { id: keyDeck.id });

    // Una que PowerPoint no puede abrir: se dice, y se propone el PDF.
    const broken = await s.put('/api/slides/powerpoint?name=Da%C3%B1ada&ext=.pptx', fakePresentation('ROTA'));
    const failed = await s.settle(broken.id, 'error');
    assert.match(failed.error, /Guárdala como PDF/);
    assert.equal((await s.state()).jobs.list.filter((j) => j.ref === broken.id && j.state === 'error').length, 1);
    assert.equal((await s.send('slides.remove', { id: broken.id })).http, 200);
    assert.equal((await s.state()).jobs.list.some((j) => j.ref === broken.id), false, 'al eliminarla se va su aviso');
  } finally {
    delete process.env.MANNA_POWERPOINT_PRUEBA;
    await s.stop();
  }
});

test('PowerPoint en vivo: la pasa el propio PowerPoint, que da los pasos (también las animaciones), y Manna lo sigue', async () => {
  const dir = path.join(tmp, 'falso-vivo');
  const fake = writeFakePowerPoint(dir, { slides: 3, pause: 0 });
  const s = await start('vivo', { MANNA_POWERPOINT_PRUEBA: fake, MANNA_FALTA: 'deckcraft' });
  process.env.MANNA_POWERPOINT_PRUEBA = fake;
  // Lo que recibió PowerPoint, en orden; el de mentira tiene una animación en la diapositiva 2.
  const log = path.join(dir, 'pase.jsonl');
  const orders = () => (fs.existsSync(log) ? fs.readFileSync(log, 'utf8').trim().split('\n').map((l) => JSON.parse(l)).map((o) => [o.order, o.value].filter(Boolean).join(' ')) : []);
  const until = async (fn, ms = 5000) => { for (let t = 0; t < ms; t += 50) { if (await fn()) return true; await sleep(50); } return false; };
  const onAir = async () => (await s.state()).projection.item;
  const step = (delta) => s.send('projection.step', { delta });
  try {
    // Una sin nada que se mueva va como imágenes; con una transición (o animaciones, video o sonido), en vivo.
    const still = await s.settle((await s.put('/api/slides/powerpoint?name=Quieta&ext=.pptx', makePptx([{ text: 'Uno' }]))).id, 'ready');
    assert.deepEqual([still.live, still.liveable], [false, true], 'sin nada que se mueva, como imágenes');
    await s.send('slides.remove', { id: still.id });
    const added = await s.put('/api/slides/powerpoint?name=Misiones&ext=.pptx', makePptx([{ text: 'Uno', transition: true }, { text: 'Dos' }, { text: 'Tres' }]));
    const deck = await s.settle(added.id, 'ready');
    assert.deepEqual([deck.live, deck.liveable], [true, true], 'con algo que se mueve, se pasa en vivo sin elegirlo');
    assert.deepEqual(fs.readdirSync(path.join(s.dataDir, 'presentaciones')), [`${deck.id}.pptx`], 'se guarda el original, fuera de lo que se sirve');
    const inOrder = (await s.send('order.add', { kind: 'slides', data: { id: deck.id } })).result;
    await s.send('order.add', { kind: 'testcard', data: {} });

    await s.send('order.show', { id: inOrder.id, step: 0 });
    assert.ok(await until(() => orders().includes('ir 1')), 'al ponerla al aire, PowerPoint empieza por la misma diapositiva');
    assert.equal((await onAir()).powerpoint, true, 'y los mandos saben que la pasa PowerPoint');
    // «Señalar»: el punto lo dibuja una capa encima del pase (S39); al soltar, se quita.
    await s.send('projection.pointer', { x: 0.25, y: 0.5 });
    assert.ok(await until(() => orders().at(-1) === 'punto 0.2500 0.5000'), orders().slice(-2).join());
    await s.send('projection.pointer', {});
    assert.ok(await until(() => orders().at(-1) === 'punto'));
    // «Mover»: acercada, PowerPoint se aparta y se ve la imagen de Manna; con la vista completa, vuelve por la misma.
    await s.send('projection.control', { zoom: 2 });
    assert.ok(await until(() => orders().at(-1) === 'parar'), 'al acercarla, PowerPoint deja de pasarla');
    await s.send('projection.control', { zoom: 2.5 });
    await s.send('projection.control', { reset: true });
    assert.ok(await until(() => orders().at(-1) === 'ir 1'), orders().slice(-3).join());
    assert.equal(orders().filter((o) => o === 'parar').length, 1, 'acercar más no le vuelve a pedir nada');
    const sent = orders().length;
    await step(1);
    assert.equal((await onAir()).number, 2, '«Siguiente» lo da PowerPoint y Manna pone su foto');
    await step(1);
    assert.equal((await onAir()).number, 2, 'una animación no cambia de diapositiva');
    await step(1);
    assert.equal((await onAir()).number, 3);
    await step(-1);
    assert.equal((await onAir()).number, 2, '«Anterior», igual');
    await step(1);
    await step(1);
    assert.deepEqual(orders().filter((o) => o === 'siguiente' || o === 'anterior').length, 6);
    assert.ok(!orders().slice(sent).some((o) => o.startsWith('ir ')), 'al pasar, Manna no le reenvía la diapositiva');
    assert.equal((await onAir()).kind, 'testcard', 'al acabar la presentación, Manna sigue con el orden del culto');
    assert.ok(await until(() => orders().at(-1) === 'parar'), 'y PowerPoint deja de pasarla');

    await step(-1);
    assert.equal((await onAir()).number, 3);
    assert.ok(await until(() => orders().at(-1) === 'ir 3'), 'al volver a ella, PowerPoint vuelve sin abrirla otra vez');
    fs.writeFileSync(`${log}.mover`, '1');
    assert.ok(await until(async () => (await onAir()).number === 1), 'si alguien la pasa en el equipo, los demás lo ven');
    fs.writeFileSync(`${log}.mover`, 'fin');
    assert.ok(await until(async () => (await onAir()).kind === 'testcard'), 'y si pasa de la última, Manna sigue con el orden');

    await s.send('order.show', { id: inOrder.id, step: 0 });
    assert.equal((await s.send('slides.live', { id: deck.id, on: false })).http, 200);
    assert.ok(await until(() => orders().at(-1) === 'cerrar'), '«Pasar como imágenes» cierra la presentación en PowerPoint');
    assert.deepEqual([(await onAir()).powerpoint, (await s.decks())[0].live], [false, false]);
    await step(1);
    assert.equal((await onAir()).number, 2, 'y Manna vuelve a pasarla como imágenes');
    assert.equal(orders().at(-1), 'cerrar');

    // Si PowerPoint no puede abrirla, va como imágenes, se avisa y el menú ofrece volver a intentarlo.
    fs.writeFileSync(path.join(s.dataDir, 'presentaciones', `${deck.id}.pptx`), fakePresentation('ROTA'));
    assert.equal((await s.send('slides.live', { id: deck.id, on: true })).http, 200);
    assert.ok(await until(async () => (await s.decks())[0].live === false), 'al fallar, deja de ir en vivo');
    assert.equal((await onAir()).powerpoint, false);
    assert.equal((await s.state()).jobs.list.filter((j) => j.ref === deck.id && j.state === 'error' && j.error?.includes('se ve como imágenes')).length, 1, (await s.state()).jobs.list.map((j) => j.error).join());
    await step(1);
    assert.equal((await onAir()).number, 3, 'y se sigue pasando como imágenes');

    assert.equal((await s.send('slides.remove', { id: deck.id })).http, 200);
    assert.deepEqual(fs.readdirSync(path.join(s.dataDir, 'presentaciones')), [], 'al eliminarla se borra el original');
    await s.as('proyeccion');
    assert.equal((await s.send('slides.live', { id: deck.id, on: true })).http, 403);
  } finally {
    delete process.env.MANNA_POWERPOINT_PRUEBA;
    await s.stop();
  }
});

test('DeckCraft con animaciones: la pasa la ventana del proyector, que da los pasos, y Manna la sigue (fase 33, parte 3)', async () => {
  const dir = path.join(tmp, 'falso-dc');
  const fake = writeFakePowerPoint(dir, { slides: 3, pause: 0 });
  // DeckCraft web instalado por Manna: una carpeta con su página (aquí basta que esté).
  const web = path.join(tmp, 'dc', 'herramientas', 'deckcraft-web');
  fs.mkdirSync(web, { recursive: true });
  fs.writeFileSync(path.join(web, 'index.html'), '<!doctype html><title>DeckCraft</title>');
  const s = await start('dc', { MANNA_POWERPOINT_PRUEBA: fake, MANNA_FALTA: 'deckcraft' });
  process.env.MANNA_POWERPOINT_PRUEBA = fake;
  const onAir = async () => (await s.state()).projection.item;
  const presses = async () => (await s.state()).deckcraft;
  const step = (delta) => s.send('projection.step', { delta });
  const report = (body, headers = {}) => s.request('/api/slides/deckcraft', { method: 'POST', headers: { 'Content-Type': 'application/json', ...headers }, body: JSON.stringify(body) });
  try {
    assert.equal((await s.request('/deckcraft/index.html')).status, 200, 'su página se sirve en /deckcraft/');
    const added = await s.put('/api/slides/powerpoint?name=Misiones&ext=.pptx', fakePresentation());
    const deck = await s.settle(added.id, 'ready');
    assert.equal((await s.send('slides.live', { id: deck.id, on: true })).http, 200);
    const inOrder = (await s.send('order.add', { kind: 'slides', data: { id: deck.id } })).result;
    await s.send('order.add', { kind: 'testcard', data: {} });
    await s.send('order.show', { id: inOrder.id, step: 0 });
    assert.deepEqual([(await onAir()).deckcraft, (await onAir()).powerpoint], [true, false], 'con DeckCraft web, la pasa DeckCraft y no PowerPoint');
    const original = await s.request(`/api/slides/${deck.id}/original`);
    assert.deepEqual([original.status, Buffer.from(await original.arrayBuffer()).equals(fakePresentation())], [200, true], 'la ventana del proyector recibe el PowerPoint original');
    assert.equal((await s.request(`/api/slides/${deck.id}/original`, { headers: { 'X-Forwarded-For': '203.0.113.7' } })).status, 403, 'solo el equipo principal');
    assert.equal((await report({ id: deck.id, page: 1, step: 0 }, { 'X-Forwarded-For': '203.0.113.7' })).status, 403);

    // Sin noticias de la ventana del proyector, va como imágenes.
    await step(1);
    assert.equal((await onAir()).number, 2, 'si DeckCraft no está pasándola, «Siguiente» va como imágenes');
    await s.send('order.show', { id: inOrder.id, step: 0 });
    // La ventana dice que la está pasando: «Siguiente» y «Anterior» son teclas para ella, y Manna sigue lo que dice.
    assert.equal((await report({ id: deck.id, page: 1, step: 0 })).status, 200);
    const before = (await presses()).count;
    await step(1);
    assert.deepEqual([(await onAir()).number, (await presses()).count - before, (await presses()).key], [1, 1, 'ArrowRight'], '«Siguiente» se lo pasa a DeckCraft');
    await report({ id: deck.id, page: 1, step: 1 });
    assert.equal((await onAir()).number, 1, 'una animación no cambia de diapositiva');
    await report({ id: deck.id, page: 2, step: 0 });
    assert.equal((await onAir()).number, 2, 'Manna pone la imagen de la diapositiva en que va');
    await step(-1);
    assert.equal((await presses()).key, 'ArrowLeft');
    await report({ id: deck.id, page: 1, step: 0 });
    const count = (await presses()).count;
    await step(-1);
    assert.deepEqual([(await onAir()).number, (await presses()).count], [1, count], '«Anterior» en el principio no se le pasa');
    // Equipo justo (E6, parte 6): la ventana deja de pasarla con DeckCraft y desde ahí los pasos van por imágenes.
    assert.equal((await report({ id: deck.id, off: true })).status, 200);
    await step(1);
    assert.deepEqual([(await onAir()).number, (await presses()).count], [2, count], 'tras «off», «Siguiente» avanza la imagen');
    await s.send('order.show', { id: inOrder.id, step: 0 });
    await report({ id: deck.id, page: 1, step: 0 });
    await report({ id: deck.id, page: 3, step: 0, ended: true });
    assert.equal((await onAir()).kind, 'testcard', 'al pasar de la última, Manna sigue con el orden del culto');
    assert.ok(!fs.existsSync(path.join(dir, 'pase.jsonl')), 'PowerPoint no se abrió');

    await s.send('slides.live', { id: deck.id, on: false });
    await s.send('order.show', { id: inOrder.id, step: 0 });
    assert.equal((await onAir()).deckcraft, false, '«Pasar como imágenes» la quita de DeckCraft');
  } finally {
    delete process.env.MANNA_POWERPOINT_PRUEBA;
    await s.stop();
  }
});

test('sin PowerPoint en el equipo, una presentación se rechaza diciendo que se suba el PDF', async () => {
  const s = await start('sin-powerpoint', { MANNA_FALTA: 'powerpoint,deckcraft' });
  try {
    assert.equal(s.app.tools.has('powerpoint'), false);
    const res = await s.put('/api/slides/powerpoint?name=x&ext=.pptx', fakePresentation());
    assert.equal(res.http, 409);
    assert.match(res.error, /sube el PDF/);
  } finally {
    await s.stop();
  }
});

test('al volver a abrir Manna, una subida a medias desaparece y una conversión cortada se dice', async () => {
  const dataDir = path.join(tmp, 'reinicio');
  fs.mkdirSync(path.join(dataDir, 'media', 'diapositivas', 'a-medias'), { recursive: true });
  fs.mkdirSync(path.join(dataDir, 'media', 'diapositivas', 'lista'), { recursive: true });
  const deck = (id, status) => ({ id, name: id, source: 'pdf', pages: 2, ext: 'jpg', thumbs: false, width: 1, height: 1, added: 1, status, error: null });
  fs.writeFileSync(path.join(dataDir, 'diapositivas.json'), JSON.stringify({ decks: [deck('a-medias', 'receiving'), deck('lista', 'ready'), deck('borrada', 'ready'), deck('cortada', 'converting')] }));
  const s = await start('reinicio');
  try {
    const decks = await s.decks();
    assert.deepEqual(decks.map((d) => [d.id, d.status]).sort(), [['cortada', 'error'], ['lista', 'ready']]);
    assert.match(decks.find((d) => d.id === 'cortada').error, /se interrumpió/);
    assert.equal(fs.existsSync(path.join(dataDir, 'media', 'diapositivas', 'a-medias')), false);
  } finally {
    await s.stop();
  }
});

// Una presentación trucada (S2-3 de la auditoría integral): ocupa poco y una parte se descomprime en 70 MB. Esa parte
// se salta sin cargarla, y lo demás se lee igual. Un tamaño que miente no se reserva.
test('una parte que se descomprime en demasiado se salta, y un tamaño que miente no se reserva', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-zip-'));
  try {
    const file = path.join(dir, 'trucada.pptx');
    fs.writeFileSync(file, zip([['ppt/slides/slide1.xml', '<p:sld><p:transition/></p:sld>'], ['ppt/slides/slide2.xml', Buffer.alloc(70 * 2 ** 20, 32)]]));
    assert.ok(fs.statSync(file).size < 2 ** 20, 'el archivo ocupa poco');
    assert.deepEqual([...readZip(file, (n) => n.startsWith('ppt/slides/')).keys()], ['ppt/slides/slide1.xml']);
    assert.equal(hasMotion(file), true, 'la diapositiva que sí se lee dice que se mueve');
    const lying = Buffer.from(zip([['ppt/slides/slide1.xml', '<p:sld/>']]));
    lying.writeUInt32LE(0xfffffff0, lying.readUInt32LE(lying.length - 22 + 16) + 20); // su tamaño, en el índice del .zip
    fs.writeFileSync(file, lying);
    assert.throws(() => readZip(file, () => true), /cortado/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('PowerPoint baja la prioridad al convertir a imágenes, pero nunca en el pase en vivo (S5-13)', async (t) => {
  const fake = writeFakePowerPoint(path.join(tmp, 'prio-ppt'), { slides: 1, pause: 40 });
  const dataDir = fs.mkdtempSync(path.join(tmp, 'prio-ppt-data-'));
  const input = path.join(dataDir, 'in.pptx');
  fs.writeFileSync(input, fakePresentation());
  const prev = process.env.MANNA_POWERPOINT_PRUEBA;
  process.env.MANNA_POWERPOINT_PRUEBA = fake;
  const calls = [];
  t.mock.method(os, 'setPriority', (pid, priority) => { calls.push({ pid, priority }); });
  try {
    const exporter = createExporter({
      dataDir,
      tools: { has: () => false },
      jobs: { start: () => ({ update() {}, done() {}, fail() {} }), list: () => [] },
    });
    const done = await new Promise((resolve) => {
      exporter.run({ id: 'p1', name: 'P1', input, dir: path.join(dataDir, 'out'), onDone: resolve });
    });
    assert.equal(done.ok, true);
    assert.equal(calls.length, 1, 'la conversión baja la prioridad');
    assert.equal(calls[0].priority, os.constants.priority.PRIORITY_LOW);

    // El pase en vivo (openLive) NO debe bajar su prioridad.
    calls.length = 0;
    const closed = new Promise((resolve) => {
      const live = openLive({
        input,
        onEvent(ev) { if (ev.what === 'cerrado') resolve(); },
      });
      live.send('ir', 1).then(() => live.close());
    });
    await closed;
    assert.equal(calls.length, 0, 'el pase en vivo mantiene su prioridad normal');
  } finally {
    if (prev === undefined) delete process.env.MANNA_POWERPOINT_PRUEBA;
    else process.env.MANNA_POWERPOINT_PRUEBA = prev;
  }
});
