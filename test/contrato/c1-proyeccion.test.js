// Contrato C1: módulo Proyección (mostrar, paso, modos, swap, back, over, mandos, puntero, volumen, estilos y fondos).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

const PNG_1X1 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
  'base64',
);

const refJuan316 = { versionId: 'reina-valera-1909', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } };
const refSalmos231 = { versionId: 'reina-valera-1909', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } };

test('projection.show, projection.step (con uid repetido), projection.mode y projection.clear', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const rShow = await m.accion(cookie, 'projection.show', { kind: 'verses', data: refJuan316 });
    assert.equal(rShow.status, 200);
    const uid1 = rShow.body.result.uid;
    assert.equal(rShow.body.result.kind, 'verses');
    assert.equal(rShow.body.result.reference, 'Juan 3:16');

    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.mode, 'live');
    assert.equal(estado.projection.item.uid, uid1);
    assert.equal(estado.projection.next.title, 'Juan 3:17');

    // Siguiente con el uid actual avanza al versículo siguiente.
    const rSig = await m.accion(cookie, 'projection.step', { delta: 1, uid: uid1 });
    assert.equal(rSig.status, 200);
    const uid2 = rSig.body.result.uid;
    assert.ok(uid2 > uid1);
    assert.equal(rSig.body.result.reference, 'Juan 3:17');

    // Un segundo toque que todavía veía uid1 no vuelve a avanzar.
    const rDup = await m.accion(cookie, 'projection.step', { delta: 1, uid: uid1 });
    assert.equal(rDup.status, 200);
    assert.equal(rDup.body.result.uid, uid2);
    assert.equal(rDup.body.result.reference, 'Juan 3:17');

    // Anterior vuelve a Juan 3:16.
    const rAnt = await m.accion(cookie, 'projection.step', { delta: -1, uid: uid2 });
    assert.equal(rAnt.status, 200);
    assert.equal(rAnt.body.result.reference, 'Juan 3:16');

    // Modos: negro, solo fondo y al aire.
    assert.equal((await m.accion(cookie, 'projection.mode', { mode: 'black' })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.mode, 'black');

    assert.equal((await m.accion(cookie, 'projection.mode', { mode: 'clear' })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.mode, 'clear');

    assert.equal((await m.accion(cookie, 'projection.mode', { mode: 'live' })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.mode, 'live');

    const modoMal = await m.accion(cookie, 'projection.mode', { mode: 'desconocido' });
    assert.equal(modoMal.status, 400);
    assert.equal(modoMal.body.error, 'Modo no válido.');

    const noExiste = await m.accion(cookie, 'projection.show', {
      kind: 'verses',
      data: { versionId: 'no-existe', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } },
    });
    assert.equal(noExiste.status, 404);
    assert.equal(noExiste.body.error, 'Ese contenido ya no está disponible.');

    // Limpiar deja la pantalla sin elemento y en solo fondo.
    assert.equal((await m.accion(cookie, 'projection.clear')).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.item, null);
    assert.equal(estado.projection.mode, 'clear');
    assert.equal(estado.projection.back, null);
    assert.equal(estado.projection.next, null);
  } finally {
    await m.parar();
  }
});

test('projection.swap cambia de versión y a comparador sin salir del orden y rechaza desajustes', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const sinAire = await m.accion(cookie, 'projection.swap', { kind: 'verses', data: refSalmos231 });
    assert.equal(sinAire.status, 409);
    assert.equal(sinAire.body.error, 'No hay nada al aire.');

    // Pasaje de 2 versículos en el orden: Versión de prueba solo tiene el versículo 1.
    const dos = await m.accion(cookie, 'order.add', {
      kind: 'verses',
      data: { versionId: 'reina-valera-1909', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 2 } },
    });
    assert.equal(dos.status, 200);
    await m.accion(cookie, 'order.show', { id: dos.body.result.id, step: 0 });

    const desajuste = await m.accion(cookie, 'projection.swap', {
      kind: 'verses',
      data: { versionId: 'version-de-prueba', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 2 } },
    });
    assert.equal(desajuste.status, 409);
    assert.equal(desajuste.body.error, 'Esa versión no tiene los mismos versículos que este pasaje del orden: proyéctalo desde la Biblia.');

    // Pasaje de 1 versículo presente en ambas versiones: sí cambia conservando el sitio en el orden.
    const uno = await m.accion(cookie, 'order.add', { kind: 'verses', data: refSalmos231 });
    const orderId = uno.body.result.id;
    await m.accion(cookie, 'order.show', { id: orderId, step: 0 });

    const cambiado = await m.accion(cookie, 'projection.swap', {
      kind: 'verses',
      data: { versionId: 'version-de-prueba', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } },
    });
    assert.equal(cambiado.status, 200);
    assert.equal(cambiado.body.result.versionId, 'version-de-prueba');
    assert.equal(cambiado.body.result.source.orderId, orderId);
    assert.equal(cambiado.body.result.source.step, 0);

    // También cambia a comparador de dos versiones conservando orderId.
    const comp = await m.accion(cookie, 'projection.swap', {
      kind: 'compare',
      data: { versions: ['reina-valera-1909', 'version-de-prueba'], ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 }, layout: 'columns' },
    });
    assert.equal(comp.status, 200);
    assert.equal(comp.body.result.kind, 'compare');
    assert.equal(comp.body.result.sides.length, 2);
    assert.equal(comp.body.result.source.orderId, orderId);

    const formaMal = await m.accion(cookie, 'projection.swap', { kind: 42, data: null });
    assert.equal(formaMal.status, 400);
    assert.equal(formaMal.body.error, 'Ese contenido no es válido.');

    // Un tipo sin stepIds (testcard) no admite swap.
    await m.accion(cookie, 'projection.show', { kind: 'testcard', data: {} });
    const noSwapeable = await m.accion(cookie, 'projection.swap', { kind: 'verses', data: refSalmos231 });
    assert.equal(noSwapeable.status, 400);
    assert.equal(noSwapeable.body.error, 'Lo que está al aire no se puede cambiar así.');
  } finally {
    await m.parar();
  }
});

test('projection.back deshace un salto y rechaza cuando ya no aplica', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    await m.accion(cookie, 'projection.show', { kind: 'verses', data: refSalmos231 });
    const salto = await m.accion(cookie, 'projection.show', { kind: 'verses', data: refJuan316 });
    assert.equal(salto.status, 200);

    const estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.ok(estado.projection.back);
    assert.equal(estado.projection.back.title, 'Salmos 23:1');
    assert.equal(estado.projection.back.kind, 'verses');
    assert.equal(estado.projection.back.uid, salto.body.result.uid);

    const vuelto = await m.accion(cookie, 'projection.back');
    assert.equal(vuelto.status, 200);
    assert.equal(vuelto.body.result.reference, 'Salmos 23:1');

    // Al volver no queda otro salto que deshacer.
    const repetido = await m.accion(cookie, 'projection.back');
    assert.equal(repetido.status, 409);
    assert.equal(repetido.body.error, 'Ya cambió lo que está al aire.');
  } finally {
    await m.parar();
  }
});

test('projection.over y projection.overClear ponen, recorren y quitan un pasaje encima', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    // Sin nada al aire, projection.over proyecta el pasaje directamente.
    const directo = await m.accion(cookie, 'projection.over', { data: refSalmos231 });
    assert.equal(directo.status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.item.reference, 'Salmos 23:1');
    assert.equal(estado.projection.over, null);

    // Con algo al aire, pone el pasaje encima sin cambiar lo de abajo.
    const encima = await m.accion(cookie, 'projection.over', {
      data: { versionId: 'reina-valera-1909', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 17 } },
      step: 0,
    });
    assert.equal(encima.status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.item.reference, 'Salmos 23:1');
    assert.equal(estado.projection.over.title, 'Juan 3:16-17');
    assert.equal(estado.projection.over.step, 0);
    assert.equal(estado.projection.over.steps, 2);
    assert.equal(estado.projection.over.content.reference, 'Juan 3:16');
    assert.equal(estado.projection.next.over, true);
    assert.equal(estado.projection.next.step, 1);

    // Siguiente recorre los versículos de encima y tras el último la quita.
    await m.accion(cookie, 'projection.step', { delta: 1 });
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.over.step, 1);
    assert.equal(estado.projection.over.content.reference, 'Juan 3:17');

    await m.accion(cookie, 'projection.step', { delta: 1 });
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.over, null);
    assert.equal(estado.projection.item.reference, 'Salmos 23:1');

    // Quitar a mano con projection.overClear.
    await m.accion(cookie, 'projection.over', { data: refJuan316 });
    assert.equal((await m.accion(cookie, 'projection.overClear')).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.over, null);

    const sinDatos = await m.accion(cookie, 'projection.over', { data: null });
    assert.equal(sinDatos.status, 400);
    assert.equal(sinDatos.body.error, 'Falta qué poner encima.');

    const noEsta = await m.accion(cookie, 'projection.over', {
      data: { versionId: 'no-existe', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } },
    });
    assert.equal(noEsta.status, 404);
    assert.equal(noEsta.body.error, 'Ese pasaje no está en esa versión.');
  } finally {
    await m.parar();
  }
});

test('mandos en vivo, puntero, volumen, estilos, fondos y projection.display sin segunda pantalla', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    // Sin mandos en vivo al aire.
    const sinMandos = await m.accion(cookie, 'projection.control', { pattern: 'barras' });
    assert.equal(sinMandos.status, 409);
    assert.equal(sinMandos.body.error, 'Lo que está en pantalla no tiene mandos.');

    // Imagen de prueba (testcard): mandos en vivo y puntero.
    const tc = await m.accion(cookie, 'projection.show', { kind: 'testcard', data: {} });
    assert.equal(tc.status, 200);
    assert.equal((await m.accion(cookie, 'projection.control', { pattern: 'barras' })).status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.live.state.pattern, 'barras');

    const patronMal = await m.accion(cookie, 'projection.control', { pattern: 'inventado' });
    assert.equal(patronMal.status, 400);
    assert.equal(patronMal.body.error, 'Esa imagen de prueba no existe.');

    assert.equal((await m.accion(cookie, 'projection.pointer', { x: 0.25, y: 0.75 })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.pointer.uid, tc.body.result.uid);
    assert.equal(estado.pointer.x, 0.25);
    assert.equal(estado.pointer.y, 0.75);

    assert.equal((await m.accion(cookie, 'projection.pointer', { x: null, y: null })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.pointer.uid, 0);
    assert.equal(estado.pointer.x, null);

    // Volumen general.
    assert.equal((await m.accion(cookie, 'projection.volume', { volume: 0.4 })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.live.volume, 0.4);

    const volMal = await m.accion(cookie, 'projection.volume', { volume: 1.5 });
    assert.equal(volMal.status, 400);
    assert.equal(volMal.body.error, 'El volumen va de 0 a 1.');

    // Estilos de proyección.
    assert.equal((await m.accion(cookie, 'projection.styles', { fontSize: 60, fontFamily: 'serif', backgroundType: 'solid', bgColor: '#112233' })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.styles.fontSize, 60);
    assert.equal(estado.projection.styles.fontFamily, 'serif');
    assert.equal(estado.projection.styles.backgroundType, 'solid');
    assert.equal(estado.projection.styles.bgColor, '#112233');

    // Subir, elegir y eliminar imagen de fondo (POST /api/projection/background).
    const tipoMal = await m.pedir('/api/projection/background', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'text/plain' },
      body: 'texto',
    });
    assert.equal(tipoMal.status, 415);
    assert.equal((await tipoMal.json()).error, 'Usa una imagen JPG, PNG, WebP o GIF.');

    const pngFalso = await m.pedir('/api/projection/background', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: 'no es un png valido',
    });
    assert.equal(pngFalso.status, 415);
    assert.equal((await pngFalso.json()).error, 'Ese archivo no es una imagen que Manna pueda mostrar. Usa JPG, PNG, WebP o GIF.');

    const subida = await m.pedir('/api/projection/background', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: PNG_1X1,
    });
    assert.equal(subida.status, 200);
    const fondo = await subida.json();
    assert.match(fondo.url, /^\/media\/fondos\//);

    // Cambiar a sólido y volver a elegir la imagen guardada.
    await m.accion(cookie, 'projection.styles', { backgroundType: 'solid' });
    assert.equal((await m.accion(cookie, 'projection.background', { id: fondo.id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.styles.backgroundType, 'image');
    assert.equal(estado.projection.styles.bgImage, fondo.url);

    const fondoInexistente = await m.accion(cookie, 'projection.background', { id: 'no-existe' });
    assert.equal(fondoInexistente.status, 404);
    assert.equal(fondoInexistente.body.error, 'Esa imagen de fondo ya no está.');

    assert.equal((await m.accion(cookie, 'projection.backgroundRemove', { id: fondo.id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.backgrounds.some((b) => b.id === fondo.id), false);
    assert.equal(estado.projection.styles.bgImage, '');

    // Sin segunda pantalla (MANNA_SIN_VENTANA=1), encenderla devuelve 409 y apagarla responde 200.
    const sinPantalla = await m.accion(cookie, 'projection.display', { on: true });
    assert.equal(sinPantalla.status, 409);
    assert.equal(sinPantalla.body.error, 'No hay una segunda pantalla conectada al equipo principal.');

    const apagarPantalla = await m.accion(cookie, 'projection.display', { on: false });
    assert.equal(apagarPantalla.status, 200);
  } finally {
    await m.parar();
  }
});
