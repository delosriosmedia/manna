// Contrato C1: módulo Presentaciones (PDF por páginas, conversión con DeckCraft, letras, DeckCraft con animaciones y Keynote).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';
import { sleep } from '../../scripts/lib/chrome.mjs';
import { writeFakeDeckCraft } from '../../scripts/lib/deckcraft-falso.mjs';
import { writeFakeDeckCraftWeb } from '../../scripts/lib/deckcraft-web-falso.mjs';
import { makeKey } from '../../scripts/lib/keynote.mjs';
import { makeFont, serveFonts } from '../../scripts/lib/letra.mjs';
import { makePng } from '../../scripts/lib/png.mjs';
import { makePptx } from '../../scripts/lib/pptx.mjs';

const SIN_PERMISO = 'Esta función no tiene permiso para hacer eso.';
const SOLO_EQUIPO = 'Esto solo lo pide la ventana del proyector del equipo principal.';
const SIN_DECKCRAFT = 'Esa presentación no se pasa con DeckCraft.';
const KEYNOTE_ILEGIBLE = 'Manna no pudo leer esa presentación de Keynote. Si tiene contraseña, quítasela; si es muy antigua, ábrela en Keynote y guárdala de nuevo. También puedes exportarla a PDF (en Keynote, Archivo → Exportar a → PDF) y subir el PDF.';
const FALTA_SIN_DCW = 'navegador,ffmpeg,yt-dlp,node,cloudflared,deckcraft,powerpoint';
// La que espera cada uno: Manna web 1.73.2, la referencia, sigue en la -3; Manna rust ya pide la -4 (sin la pausa al llegar).
const VERSION_DCW = BAJO_PRUEBA === 'rust' ? 'manna-web-0.12.0-4' : 'manna-web-0.12.0-3';

// Cabecera JPEG mínima (16 × 16) para probar la subida de páginas de un PDF sin dependencias.
const JPG_MINIMO = Buffer.from([
  0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x10, 0x00, 0x10, 0x01, 0x01, 0x11, 0x00, 0xff, 0xd9,
]);

const carpetaTemporal = (sufijo) => fs.mkdtempSync(path.join(os.tmpdir(), `manna-c1-pres-${sufijo}-`));
const limpiar = (dir) => { if (dir) fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); };

function prepararHerramientas(datos, { web = false } = {}) {
  const dir = path.join(datos, 'herramientas');
  writeFakeDeckCraft(dir);
  if (web) {
    const dcw = writeFakeDeckCraftWeb(dir);
    // Fija la versión esperada para que Manna web no intente actualizar DeckCraft web por internet al arrancar.
    fs.writeFileSync(path.join(dcw, 'version-manna.txt'), VERSION_DCW);
  }
}

async function esperarFicha(m, cookie, id, cumple, ms = 15_000) {
  for (const fin = Date.now() + ms; Date.now() < fin; await sleep(100)) {
    const estado = await (await m.pedir('/api/state', { cookie })).json();
    const ficha = estado.slides.decks.find((d) => d.id === id);
    if (ficha && cumple(ficha)) return ficha;
  }
  return null;
}

// Simula otro dispositivo: por la IP de la red local si existe, o con X-Forwarded-For cuando no hay interfaz de red.
function pedirDesdeOtro(m, ruta, { cookie, method = 'GET', body } = {}) {
  const headers = { ...(body !== undefined ? { 'content-type': 'application/json' } : {}) };
  if (m.urlRed) {
    return fetch(`${m.urlRed}${ruta}`, {
      method,
      headers: { ...(cookie ? { cookie } : {}), ...headers },
      ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
      signal: AbortSignal.timeout(10_000),
    });
  }
  return m.pedir(ruta, {
    method,
    cookie,
    headers: { 'X-Forwarded-For': '203.0.113.7', ...headers },
    ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
  });
}

test('PDF por páginas: subir, publicar con slides.finish, proyectar, renombrar, quitar y permisos', async () => {
  const m = await arrancar();
  try {
    const sinSesion = await m.pedir('/api/slides?name=Sin+sesion&pages=1', { method: 'POST' });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const proyeccion = await m.entrar({ role: 'proyeccion' });
    const denegado = await m.pedir('/api/slides?name=Denegada&pages=1', { method: 'POST', cookie: proyeccion });
    assert.equal(denegado.status, 403);
    assert.equal((await denegado.json()).error, SIN_PERMISO);

    assert.equal((await m.accion(proyeccion, 'slides.finish', { id: 'x' })).status, 403);
    assert.equal((await m.accion(proyeccion, 'slides.rename', { id: 'x', name: 'A' })).status, 403);
    assert.equal((await m.accion(proyeccion, 'slides.live', { id: 'x', on: true })).status, 403);
    assert.equal((await m.accion(proyeccion, 'slides.reconvert', { id: 'x' })).status, 403);
    assert.equal((await m.accion(proyeccion, 'slides.remove', { id: 'x' })).status, 403);

    const cookie = await m.entrar();

    const cero = await m.pedir('/api/slides?name=Vacio&pages=0', { method: 'POST', cookie });
    assert.equal(cero.status, 400);
    assert.equal((await cero.json()).error, 'Ese PDF no tiene páginas.');

    const demasiadas = await m.pedir('/api/slides?name=Largo&pages=501', { method: 'POST', cookie });
    assert.equal(demasiadas.status, 413);
    assert.equal((await demasiadas.json()).error, 'Esa presentación tiene 501 páginas; Manna admite hasta 500.');

    // Crear la presentación: mientras recibe páginas no aparece en el estado.
    const rCrear = await m.pedir('/api/slides?name=Informe%20de%20prueba&pages=2', { method: 'POST', cookie });
    assert.equal(rCrear.status, 200);
    const { id } = await rCrear.json();
    assert.match(id, /^[0-9a-f]{12}$/);

    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.slides.decks.some((d) => d.id === id), false);

    // Permiso y validaciones de POST /api/slides/:id/pages/:n.
    assert.equal((await m.pedir(`/api/slides/${id}/pages/1`, { method: 'POST', cookie: proyeccion, body: JPG_MINIMO })).status, 403);

    const pngMal = await m.pedir(`/api/slides/${id}/pages/1`, { method: 'POST', cookie, body: makePng(8, 8) });
    assert.equal(pngMal.status, 415);
    assert.equal((await pngMal.json()).error, 'Cada página debe llegar como una imagen JPG.');

    const fueraRango = await m.pedir(`/api/slides/${id}/pages/9`, { method: 'POST', cookie, body: JPG_MINIMO });
    assert.equal(fueraRango.status, 400);
    assert.equal((await fueraRango.json()).error, 'Esa página no corresponde a esta presentación.');

    assert.equal((await m.pedir(`/api/slides/${id}/pages/1`, { method: 'POST', cookie, body: JPG_MINIMO })).status, 200);
    assert.equal((await m.pedir(`/api/slides/${id}/pages/1?mini=1`, { method: 'POST', cookie, body: JPG_MINIMO })).status, 200);

    // No se puede publicar mientras falten páginas.
    const incompleta = await m.accion(cookie, 'slides.finish', { id });
    assert.equal(incompleta.status, 409);
    assert.equal(incompleta.body.error, 'Faltan páginas por llegar. Vuelve a subir la presentación.');

    assert.equal((await m.pedir(`/api/slides/${id}/pages/2`, { method: 'POST', cookie, body: JPG_MINIMO })).status, 200);
    assert.equal((await m.pedir(`/api/slides/${id}/pages/2?mini=1`, { method: 'POST', cookie, body: JPG_MINIMO })).status, 200);

    const publicada = await m.accion(cookie, 'slides.finish', { id });
    assert.equal(publicada.status, 200);
    const ficha = publicada.body.result;
    assert.equal(ficha.status, 'ready');
    assert.equal(ficha.source, 'pdf');
    assert.equal(ficha.pages, 2);
    assert.equal(ficha.ext, 'jpg');
    assert.equal(ficha.thumbs, true);
    assert.equal(ficha.width, 16);
    assert.equal(ficha.height, 16);
    assert.equal(ficha.base, `/media/diapositivas/${id}/`);

    // Ya publicada, sus imágenes se sirven y no acepta más páginas.
    assert.equal((await m.pedir(`${ficha.base}1.jpg`)).status, 200);
    assert.equal((await m.pedir(`${ficha.base}2.jpg`)).status, 200);
    assert.equal((await m.pedir(`${ficha.base}m1.jpg`)).status, 200);
    const tarde = await m.pedir(`/api/slides/${id}/pages/1`, { method: 'POST', cookie, body: JPG_MINIMO });
    assert.equal(tarde.status, 400);
    assert.equal((await tarde.json()).error, 'Esa página no corresponde a esta presentación.');

    // Proyectable como tipo slides, con sus pasos y en el orden del culto.
    const proy = await m.accion(cookie, 'projection.show', { kind: 'slides', data: { id }, step: 0 });
    assert.equal(proy.status, 200);
    assert.equal(proy.body.result.kind, 'slides');
    assert.equal(proy.body.result.number, 1);
    assert.equal(proy.body.result.pages, 2);
    assert.equal(proy.body.result.reference, 'Diapositiva 1');
    assert.equal(proy.body.result.url, `${ficha.base}1.jpg`);
    assert.equal(proy.body.result.thumb, `${ficha.base}m1.jpg`);
    assert.deepEqual(proy.body.result.next, { number: 2, thumb: `${ficha.base}m2.jpg` });

    const paso = await m.accion(cookie, 'projection.step', { delta: 1 });
    assert.equal(paso.status, 200);
    assert.equal(paso.body.result.number, 2);
    assert.equal(paso.body.result.next, null);

    const enOrden = await m.accion(cookie, 'order.add', { kind: 'slides', data: { id } });
    assert.equal(enOrden.status, 200);
    assert.equal(enOrden.body.result.kind, 'slides');
    assert.equal(enOrden.body.result.subtitle, 'PDF');
    assert.equal(enOrden.body.result.steps, 2);
    const rPasos = await m.pedir(`/api/order/${enOrden.body.result.id}/steps`, { cookie });
    assert.equal(rPasos.status, 200);
    assert.deepEqual((await rPasos.json()).steps.map((s) => s.thumb), [`${ficha.base}m1.jpg`, `${ficha.base}m2.jpg`]);

    // Un PDF no tiene original para reconvertir ni pasar con animaciones.
    const recPdf = await m.accion(cookie, 'slides.reconvert', { id });
    assert.equal(recPdf.status, 409);
    assert.equal(recPdf.body.error, 'Esta presentación no se puede convertir de nuevo: no se guardó su PowerPoint.');

    const liveSinMotor = await m.accion(cookie, 'slides.live', { id, on: true });
    assert.equal(liveSinMotor.status, 409);

    // Renombrar y validaciones.
    const nombreVacio = await m.accion(cookie, 'slides.rename', { id, name: '   ' });
    assert.equal(nombreVacio.status, 400);
    assert.equal(nombreVacio.body.error, 'Escribe un nombre.');

    const renNoExiste = await m.accion(cookie, 'slides.rename', { id: 'no-existe', name: 'Otro' });
    assert.equal(renNoExiste.status, 404);
    assert.equal(renNoExiste.body.error, 'Esa presentación ya no está en la biblioteca.');

    assert.equal((await m.accion(cookie, 'slides.rename', { id, name: '  Informe   final ' })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.slides.decks.find((d) => d.id === id).name, 'Informe final');
    assert.equal(estado.projection.item.title, 'Informe final');

    // Quitar y comprobar que desaparecen ficha e imágenes.
    assert.equal((await m.accion(cookie, 'slides.remove', { id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.slides.decks.some((d) => d.id === id), false);
    assert.equal((await m.pedir(`${ficha.base}1.jpg`)).status, 404);

    const yaNo = await m.accion(cookie, 'slides.remove', { id });
    assert.equal(yaNo.status, 404);
    assert.equal(yaNo.body.error, 'Esa presentación ya no está en la biblioteca.');
  } finally {
    await m.parar();
  }
});

test('POST /api/slides/powerpoint: permisos, extensión y 409 sin convertidor instalado', async () => {
  const m = await arrancar();
  try {
    const pptx = makePptx([{ text: 'Uno' }]);
    const sinSesion = await m.pedir('/api/slides/powerpoint?name=Sin+sesion&ext=.pptx', { method: 'POST', body: pptx });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const proyeccion = await m.entrar({ role: 'proyeccion' });
    const denegado = await m.pedir('/api/slides/powerpoint?name=Denegada&ext=.pptx', { method: 'POST', cookie: proyeccion, body: pptx });
    assert.equal(denegado.status, 403);
    assert.equal((await denegado.json()).error, SIN_PERMISO);

    const cookie = await m.entrar();
    const extMala = await m.pedir('/api/slides/powerpoint?name=Otra&ext=.odp', { method: 'POST', cookie, body: pptx });
    assert.equal(extMala.status, 415);
    assert.equal((await extMala.json()).error, 'Manna admite presentaciones de PowerPoint (.pptx, .ppt, .ppsx), de Keynote (.key) y PDF.');

    const sinMotor = await m.pedir('/api/slides/powerpoint?name=Sin+motor&ext=.pptx', { method: 'POST', cookie, body: pptx });
    assert.equal(sinMotor.status, 409);
    assert.equal(
      (await sinMotor.json()).error,
      'Este equipo no tiene con qué convertir la presentación: instala DeckCraft desde la revisión del equipo, o guárdala como PDF (en PowerPoint, Archivo → Exportar) y sube el PDF.',
    );
  } finally {
    await m.parar();
  }
});

test('PowerPoint con DeckCraft de mentira: salta diapositivas ocultas, reconvierte y maneja errores', {
  skip: process.platform === 'win32' && 'el DeckCraft de mentira es un guion Unix y no corre en Windows',
}, async () => {
  const base = carpetaTemporal('deckcraft');
  const datos = path.join(base, 'data');
  const letras = path.join(base, 'letras');
  fs.mkdirSync(letras, { recursive: true });
  prepararHerramientas(datos);
  const m = await arrancar({ datos, env: { MANNA_LETRAS: letras } });
  try {
    const cookie = await m.entrar();

    const noEsPptx = await m.pedir('/api/slides/powerpoint?name=Falsa&ext=.pptx', {
      method: 'POST',
      cookie,
      body: 'esto no es un powerpoint',
    });
    assert.equal(noEsPptx.status, 415);
    assert.equal((await noEsPptx.json()).error, 'Ese archivo no es una presentación de PowerPoint.');

    const rSubida = await m.pedir('/api/slides/powerpoint?name=Bienvenida&ext=.pptx', {
      method: 'POST',
      cookie,
      body: makePptx([{ text: 'Bienvenidos' }, { text: 'Oculta', hidden: true }, { text: 'Anuncios' }]),
    });
    assert.equal(rSubida.status, 200);
    const inicial = await rSubida.json();
    assert.equal(inicial.status, 'converting');
    assert.equal(inicial.source, 'powerpoint');

    const lista = await esperarFicha(m, cookie, inicial.id, (d) => d.status !== 'converting');
    assert.ok(lista, 'la conversión con DeckCraft debía terminar');
    assert.equal(lista.status, 'ready');
    assert.equal(lista.pages, 2);
    assert.equal(lista.ext, 'png');
    assert.equal(lista.thumbs, true);
    assert.equal(lista.thumbExt, 'png');
    assert.equal(lista.width, 2560);
    assert.equal(lista.height, 1440);
    assert.equal((await m.pedir(`${lista.base}1.png`)).status, 200);
    assert.equal((await m.pedir(`${lista.base}2.png`)).status, 200);
    assert.equal((await m.pedir(`${lista.base}m1.png`)).status, 200);
    assert.equal((await m.pedir(`${lista.base}3.png`)).status, 404);

    // Reconvertir desde el original actualiza redone.
    assert.equal((await m.accion(cookie, 'slides.reconvert', { id: lista.id })).status, 200);
    const reconvertida = await esperarFicha(m, cookie, lista.id, (d) => Boolean(d.redone));
    assert.ok(reconvertida?.redone, 'slides.reconvert debe marcar redone tras reconvertir');

    // Todas ocultas y archivo dañado terminan en error con sus mensajes.
    const rOcultas = await m.pedir('/api/slides/powerpoint?name=Escondida&ext=.pptx', {
      method: 'POST',
      cookie,
      body: makePptx([{ text: 'Oculta', hidden: true }]),
    });
    assert.equal(rOcultas.status, 200);
    const errOcultas = await esperarFicha(m, cookie, (await rOcultas.json()).id, (d) => d.status !== 'converting');
    assert.equal(errOcultas.status, 'error');
    assert.equal(errOcultas.error, 'La presentación no tiene diapositivas que se vean (todas están ocultas).');

    const rRota = await m.pedir('/api/slides/powerpoint?name=Rota&ext=.pptx', {
      method: 'POST',
      cookie,
      body: makePptx([{ text: 'ROTA' }]),
    });
    assert.equal(rRota.status, 200);
    const errRota = await esperarFicha(m, cookie, (await rRota.json()).id, (d) => d.status !== 'converting');
    assert.equal(errRota.status, 'error');
    assert.equal(errRota.error, 'DeckCraft no pudo convertir esta presentación. Guárdala como PDF (en PowerPoint, Archivo → Exportar) y sube el PDF.');

    assert.equal((await m.accion(cookie, 'slides.remove', { id: lista.id })).status, 200);
  } finally {
    await m.parar();
    limpiar(base);
  }
});

test('POST /api/slides/letra y slides.installFonts: permisos, validaciones y subida de una letra', async () => {
  const letras = carpetaTemporal('letras-solo');
  const m = await arrancar({ env: { MANNA_LETRAS: letras } });
  try {
    const sinSesion = await m.pedir('/api/slides/letra', { method: 'POST', body: makeFont('Sin Sesion') });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const alabanza = await m.entrar({ role: 'alabanza' });
    const denegada = await m.pedir('/api/slides/letra', { method: 'POST', cookie: alabanza, body: makeFont('Sin Permiso') });
    assert.equal(denegada.status, 403);
    assert.equal((await denegada.json()).error, SIN_PERMISO);

    assert.equal((await m.accion(alabanza, 'slides.installFonts', { id: 'x' })).status, 403);

    const cookie = await m.entrar();

    const noLetra = await m.pedir('/api/slides/letra', { method: 'POST', cookie, body: 'esto no es una letra' });
    assert.equal(noLetra.status, 415);
    assert.equal((await noLetra.json()).error, 'Ese archivo no es una letra: elige uno .ttf u .otf.');

    const subida = await m.pedir('/api/slides/letra', { method: 'POST', cookie, body: makeFont('Letra Independiente') });
    assert.equal(subida.status, 200);
    const body = await subida.json();
    assert.deepEqual(body.families, ['letra independiente']);
    assert.deepEqual(body.fixed, []);

    const noExiste = await m.accion(cookie, 'slides.installFonts', { id: 'no-existe' });
    assert.equal(noExiste.status, 404);
    assert.equal(noExiste.body.error, 'Esa presentación ya no está en la biblioteca.');

    // Un PDF nunca tiene letras faltantes.
    const { id } = await (await m.pedir('/api/slides?name=Sin+letras&pages=1', { method: 'POST', cookie })).json();
    assert.equal((await m.pedir(`/api/slides/${id}/pages/1`, { method: 'POST', cookie, body: JPG_MINIMO })).status, 200);
    assert.equal((await m.accion(cookie, 'slides.finish', { id })).status, 200);

    const sinFaltantes = await m.accion(cookie, 'slides.installFonts', { id });
    assert.equal(sinFaltantes.status, 409);
    assert.equal(sinFaltantes.body.error, 'A esta presentación no le falta ninguna letra en este equipo.');
  } finally {
    await m.parar();
    limpiar(letras);
  }
});

test('letras faltantes en la ficha, subir una letra y GET /api/slides/:id/fuentes solo para el equipo principal', {
  skip: process.platform === 'win32' && 'el DeckCraft de mentira es un guion Unix y no corre en Windows',
}, async () => {
  const base = carpetaTemporal('letras');
  const datos = path.join(base, 'data');
  const letras = path.join(base, 'letras');
  fs.mkdirSync(letras, { recursive: true });
  prepararHerramientas(datos, { web: true });
  const repos = await serveFonts(['Letra Libre']);
  const m = await arrancar({
    datos,
    env: { MANNA_FALTA: FALTA_SIN_DCW, MANNA_LETRAS: letras, MANNA_LETRAS_URL: repos.url },
  });
  try {
    const cookie = await m.entrar();

    // Letra Libre sale del repositorio de mentira; Letra Inventada falta; Helvetica va con su gemela; system-ui no cuenta.
    const rSubida = await m.pedir('/api/slides/powerpoint?name=Mensaje+con+letras&ext=.pptx', {
      method: 'POST',
      cookie,
      body: makePptx([
        { text: 'Uno', font: 'Letra Libre' },
        { text: 'Dos', font: 'Letra Inventada' },
        { text: 'Tres', font: 'Helvetica' },
        { text: 'Cuatro', font: 'system-ui' },
      ]),
    });
    assert.equal(rSubida.status, 200);
    const { id } = await rSubida.json();

    // Tras instalarse Letra Libre sola y reconvertirse, solo queda faltando Letra Inventada.
    const conFaltante = await esperarFicha(
      m,
      cookie,
      id,
      (d) => d.status === 'ready' && Boolean(d.redone) && d.missingFonts?.length === 1 && d.missingFonts[0] === 'Letra Inventada',
    );
    assert.ok(conFaltante, 'debía instalarse Letra Libre y quedar solo Letra Inventada como faltante');
    assert.deepEqual(conFaltante.missingFonts, ['Letra Inventada']);
    assert.ok(conFaltante.replacedFonts.some((r) => r.name === 'Helvetica' && r.as === 'Arial'));

    // Pedir slides.installFonts con una letra faltante responde 200 (corre en la cola).
    assert.equal((await m.accion(cookie, 'slides.installFonts', { id })).status, 200);

    // Subir la letra comercial que faltaba la instala y quita el aviso de la ficha.
    const rLetra = await m.pedir('/api/slides/letra', { method: 'POST', cookie, body: makeFont('Letra Inventada') });
    assert.equal(rLetra.status, 200);
    const sub = await rLetra.json();
    assert.deepEqual(sub.families, ['letra inventada']);
    assert.deepEqual(sub.fixed, ['Letra Inventada']);

    const completa = await esperarFicha(m, cookie, id, (d) => d.status === 'ready' && !d.missingFonts);
    assert.ok(completa, 'tras subir la letra no debe quedar ninguna faltante');

    const yaSinFaltantes = await m.accion(cookie, 'slides.installFonts', { id });
    assert.equal(yaSinFaltantes.status, 409);
    assert.equal(yaSinFaltantes.body.error, 'A esta presentación no le falta ninguna letra en este equipo.');

    // GET /api/slides/:id/fuentes: 404 si no se pasa con DeckCraft, 200 en el equipo principal y 403 desde otro dispositivo.
    const sinLive = await m.pedir(`/api/slides/${id}/fuentes`);
    assert.equal(sinLive.status, 404);
    assert.equal((await sinLive.json()).error, SIN_DECKCRAFT);

    assert.equal((await m.accion(cookie, 'slides.live', { id, on: true })).status, 200);

    const rFuentes = await m.pedir(`/api/slides/${id}/fuentes`);
    assert.equal(rFuentes.status, 200);
    const { fonts } = await rFuentes.json();
    assert.ok(Array.isArray(fonts) && fonts.length >= 2);
    assert.equal(Buffer.from(fonts[0], 'base64').subarray(0, 4).toString('hex'), '00010000');

    const otro = await pedirDesdeOtro(m, `/api/slides/${id}/fuentes`, { cookie });
    assert.equal(otro.status, 403);
    assert.equal((await otro.json()).error, SOLO_EQUIPO);
  } finally {
    await m.parar();
    repos.closeAllConnections();
    await new Promise((ok) => repos.close(ok));
    limpiar(base);
  }
});

test('DeckCraft con animaciones: original, estado por POST /api/slides/deckcraft y bloqueo fuera del equipo principal', {
  skip: process.platform === 'win32' && 'el DeckCraft de mentira es un guion Unix y no corre en Windows',
}, async () => {
  const base = carpetaTemporal('dc-web');
  const datos = path.join(base, 'data');
  const letras = path.join(base, 'letras');
  fs.mkdirSync(letras, { recursive: true });
  prepararHerramientas(datos, { web: true });
  const m = await arrancar({ datos, env: { MANNA_FALTA: FALTA_SIN_DCW, MANNA_LETRAS: letras } });
  try {
    const cookie = await m.entrar();

    assert.equal((await m.pedir('/deckcraft/index.html')).status, 200);
    const origNoExiste = await m.pedir('/api/slides/no-existe/original');
    assert.equal(origNoExiste.status, 404);
    assert.equal((await origNoExiste.json()).error, SIN_DECKCRAFT);

    const estadoNoExiste = await m.pedir('/api/slides/deckcraft', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ id: 'no-existe', page: 1, step: 0 }),
    });
    assert.equal(estadoNoExiste.status, 200);
    assert.equal((await estadoNoExiste.json()).ok, false);

    // Con transición, se marca sola para pasarse con animaciones.
    const pptx = makePptx([{ text: 'Uno', transition: true }, { text: 'Dos' }]);
    const rSubida = await m.pedir('/api/slides/powerpoint?name=Animada&ext=.pptx', { method: 'POST', cookie, body: pptx });
    assert.equal(rSubida.status, 200);
    const deck = await esperarFicha(m, cookie, (await rSubida.json()).id, (d) => d.status === 'ready');
    assert.ok(deck);
    assert.equal(deck.live, true);
    assert.equal(deck.liveable, true);

    // En un PDF, slides.live con on: true rechaza porque no se guardó el PowerPoint original.
    const { id: pdfId } = await (await m.pedir('/api/slides?name=Solo+PDF&pages=1', { method: 'POST', cookie })).json();
    assert.equal((await m.pedir(`/api/slides/${pdfId}/pages/1`, { method: 'POST', cookie, body: JPG_MINIMO })).status, 200);
    assert.equal((await m.accion(cookie, 'slides.finish', { id: pdfId })).status, 200);
    const livePdf = await m.accion(cookie, 'slides.live', { id: pdfId, on: true });
    assert.equal(livePdf.status, 409);
    assert.equal(livePdf.body.error, 'De esta presentación no se guardó el PowerPoint original (se subió como PDF o antes de la versión 1.14). Súbela de nuevo como PowerPoint.');

    // El original solo se entrega al equipo principal y mientras live está encendido.
    const rOrig = await m.pedir(`/api/slides/${deck.id}/original`);
    assert.equal(rOrig.status, 200);
    assert.equal(Buffer.from(await rOrig.arrayBuffer()).equals(pptx), true);

    const origOtro = await pedirDesdeOtro(m, `/api/slides/${deck.id}/original`, { cookie });
    assert.equal(origOtro.status, 403);
    assert.equal((await origOtro.json()).error, SOLO_EQUIPO);

    const dcOtro = await pedirDesdeOtro(m, '/api/slides/deckcraft', {
      method: 'POST',
      cookie,
      body: { id: deck.id, page: 1, step: 0 },
    });
    assert.equal(dcOtro.status, 403);
    assert.equal((await dcOtro.json()).error, SOLO_EQUIPO);

    // Al aire en un orden seguido de testcard: sin noticias va como imágenes; con noticias, recibe las teclas.
    const enOrden = (await m.accion(cookie, 'order.add', { kind: 'slides', data: { id: deck.id } })).body.result;
    await m.accion(cookie, 'order.add', { kind: 'testcard', data: {} });
    await m.accion(cookie, 'order.show', { id: enOrden.id, step: 0 });

    const verEstado = async () => (await m.pedir('/api/state', { cookie })).json();
    let est = await verEstado();
    assert.equal(est.projection.item.deckcraft, true);
    assert.equal(est.projection.item.powerpoint, false);

    // Sin noticias de la ventana del proyector, «Siguiente» pasa como imágenes.
    await m.accion(cookie, 'projection.step', { delta: 1 });
    assert.equal((await verEstado()).projection.item.number, 2);

    await m.accion(cookie, 'order.show', { id: enOrden.id, step: 0 });
    const avisar = (body) => m.pedir('/api/slides/deckcraft', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
    });

    const rAviso = await avisar({ id: deck.id, page: 1, step: 0 });
    assert.equal(rAviso.status, 200);
    assert.equal((await rAviso.json()).ok, true);

    const cuentaAntes = (await verEstado()).deckcraft.count;
    await m.accion(cookie, 'projection.step', { delta: 1 });
    est = await verEstado();
    assert.equal(est.projection.item.number, 1);
    assert.equal(est.deckcraft.count, cuentaAntes + 1);
    assert.equal(est.deckcraft.key, 'ArrowRight');

    await avisar({ id: deck.id, page: 1, step: 1 });
    assert.equal((await verEstado()).projection.item.number, 1);

    await avisar({ id: deck.id, page: 2, step: 0 });
    assert.equal((await verEstado()).projection.item.number, 2);

    await m.accion(cookie, 'projection.step', { delta: -1 });
    assert.equal((await verEstado()).deckcraft.key, 'ArrowLeft');

    await avisar({ id: deck.id, page: 1, step: 0 });
    const cuentaPrincipio = (await verEstado()).deckcraft.count;
    await m.accion(cookie, 'projection.step', { delta: -1 });
    assert.equal((await verEstado()).deckcraft.count, cuentaPrincipio);

    // Equipo justo (E6, parte 6): la ventana deja de pasarla con DeckCraft (`off`); «Siguiente» ya no es una animación y avanza
    // la diapositiva. Manna web 1.73.2, la referencia, no lo tiene: llega en su próxima versión (diferencias.md).
    if (BAJO_PRUEBA === 'rust') {
      assert.deepEqual((await verEstado()).projection.next, { animation: true });
      const rApagar = await avisar({ id: deck.id, off: true });
      assert.equal(rApagar.status, 200);
      assert.equal((await rApagar.json()).ok, true);
      est = await verEstado();
      assert.notDeepEqual(est.projection.next, { animation: true });
      await m.accion(cookie, 'projection.step', { delta: 1 });
      est = await verEstado();
      assert.equal(est.projection.item.number, 2);
      assert.equal(est.deckcraft.count, cuentaPrincipio);
    }

    await avisar({ id: deck.id, page: 2, step: 0, ended: true });
    assert.equal((await verEstado()).projection.item.kind, 'testcard');

    // Apagar animaciones quita deckcraft y cierra /original.
    assert.equal((await m.accion(cookie, 'slides.live', { id: deck.id, on: false })).status, 200);
    assert.equal((await m.pedir(`/api/slides/${deck.id}/original`)).status, 404);
    await m.accion(cookie, 'order.show', { id: enOrden.id, step: 0 });
    assert.equal((await verEstado()).projection.item.deckcraft, false);
  } finally {
    await m.parar();
    limpiar(base);
  }
});

test('Keynote fabricado: se traduce a PowerPoint con source keynote, salta la oculta y avisa diapositivas de miniatura', {
  skip: process.platform === 'win32' && 'el DeckCraft de mentira es un guion Unix y no corre en Windows',
}, async () => {
  const base = carpetaTemporal('keynote');
  const datos = path.join(base, 'data');
  const letras = path.join(base, 'letras');
  fs.mkdirSync(letras, { recursive: true });
  prepararHerramientas(datos, { web: true });
  const m = await arrancar({ datos, env: { MANNA_FALTA: FALTA_SIN_DCW, MANNA_LETRAS: letras } });
  try {
    const cookie = await m.entrar();

    const ilegible = await m.pedir('/api/slides/powerpoint?name=Roto&ext=.key', {
      method: 'POST',
      cookie,
      body: makePptx([{ text: 'No es Keynote' }]),
    });
    assert.equal(ilegible.status, 415);
    assert.equal((await ilegible.json()).error, KEYNOTE_ILEGIBLE);

    const key = makeKey([
      {
        thumbnail: makePng(4, 4),
        items: [
          { type: 'text', x: 0, y: 0, w: 300, h: 40, text: 'Bienvenidos' },
          { type: 'chart', x: 0, y: 50, w: 100, h: 50 },
        ],
      },
      { hidden: true, items: [{ type: 'text', x: 0, y: 0, w: 200, h: 40, text: 'Oculta' }] },
      { items: [{ type: 'text', x: 0, y: 0, w: 300, h: 40, text: 'Cierre' }] },
    ]);

    const rSubida = await m.pedir('/api/slides/powerpoint?name=Serm%C3%B3n%20Keynote&ext=.key', {
      method: 'POST',
      cookie,
      body: key,
    });
    assert.equal(rSubida.status, 200);
    const inicial = await rSubida.json();
    assert.equal(inicial.status, 'converting');
    assert.equal(inicial.source, 'keynote');
    assert.deepEqual(inicial.soft, [1]);

    const lista = await esperarFicha(m, cookie, inicial.id, (d) => d.status !== 'converting');
    assert.ok(lista, 'el Keynote traducido debía convertirse con DeckCraft');
    assert.equal(lista.status, 'ready');
    assert.equal(lista.source, 'keynote');
    assert.equal(lista.pages, 2);
    assert.deepEqual(lista.soft, [1]);

    const enOrden = await m.accion(cookie, 'order.add', { kind: 'slides', data: { id: lista.id } });
    assert.equal(enOrden.status, 200);
    assert.equal(enOrden.body.result.subtitle, 'Keynote');
    assert.equal(enOrden.body.result.steps, 2);

    // El original guardado es un .pptx (empieza con cabecera ZIP).
    assert.equal((await m.accion(cookie, 'slides.live', { id: lista.id, on: true })).status, 200);
    const rOrig = await m.pedir(`/api/slides/${lista.id}/original`);
    assert.equal(rOrig.status, 200);
    const bytes = Buffer.from(await rOrig.arrayBuffer());
    assert.equal(bytes.subarray(0, 4).toString('hex'), '504b0304');
  } finally {
    await m.parar();
    limpiar(base);
  }
});
