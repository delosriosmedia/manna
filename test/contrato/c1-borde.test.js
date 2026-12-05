// Contrato C1: borde HTTP (Range 206/416, http y https en el mismo puerto, 404, redirecciones y rechazo de origen ajeno).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import https from 'node:https';
import { arrancar } from './arnes.mjs';

// PNG válido mínimo de 1×1 píxel (67 bytes), sin archivos externos.
const PNG_1X1 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
  'base64',
);

function pedirHttps(port, ruta) {
  return new Promise((resolve, reject) => {
    const req = https.request({ hostname: '127.0.0.1', port, path: ruta, method: 'GET', rejectUnauthorized: false, agent: false, timeout: 5000 }, (res) => {
      const trozos = [];
      res.on('data', (c) => trozos.push(c));
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body: JSON.parse(Buffer.concat(trozos).toString('utf8')) }));
    });
    req.on('error', reject);
    req.on('timeout', () => req.destroy(new Error('Tiempo agotado en HTTPS')));
    req.end();
  });
}

test('archivos por trozos (Range): devuelve 206 con Content-Range y 416 si el rango no existe', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const subida = await m.pedir('/api/projection/background', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: PNG_1X1,
    });
    assert.equal(subida.status, 200);
    const { url } = await subida.json();

    const entero = await m.pedir(url);
    assert.equal(entero.status, 200);
    assert.equal(entero.headers.get('accept-ranges'), 'bytes');
    assert.equal((await entero.arrayBuffer()).byteLength, PNG_1X1.length);

    const parcial = await m.pedir(url, { headers: { range: 'bytes=0-9' } });
    assert.equal(parcial.status, 206);
    assert.equal(parcial.headers.get('content-range'), `bytes 0-9/${PNG_1X1.length}`);
    assert.equal(parcial.headers.get('content-length'), '10');
    const bytes = Buffer.from(await parcial.arrayBuffer());
    assert.deepEqual(bytes, PNG_1X1.subarray(0, 10));

    const fuera = await m.pedir(url, { headers: { range: 'bytes=9999-10000' } });
    assert.equal(fuera.status, 416);
    assert.equal(fuera.headers.get('content-range'), `bytes */${PNG_1X1.length}`);
  } finally {
    await m.parar();
  }
});

test('http y https contestan GET /api/ping en el mismo puerto', async () => {
  const m = await arrancar();
  try {
    const rHttp = await m.pedir('/api/ping');
    assert.equal(rHttp.status, 200);
    assert.equal(rHttp.headers.get('access-control-allow-origin'), '*');
    const pingHttp = await rHttp.json();
    assert.equal(pingHttp.app, 'manna');
    assert.equal(typeof pingHttp.id, 'string');

    const rHttps = await pedirHttps(m.port, '/api/ping');
    assert.equal(rHttps.status, 200);
    assert.equal(rHttps.body.app, 'manna');
    assert.equal(rHttps.body.id, pingHttp.id);
  } finally {
    await m.parar();
  }
});

test('404 en rutas desconocidas y redirecciones heredadas (/presentador, /orden, /guion)', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const api404 = await m.pedir('/api/ruta-desconocida');
    assert.equal(api404.status, 404);
    assert.equal((await api404.json()).error, 'Manna no reconoce esa orden. Si acabas de actualizarlo, reinícialo desde Ajustes.');

    const estatico404 = await m.pedir('/no-existe-esta-pagina');
    assert.equal(estatico404.status, 404);
    assert.equal((await estatico404.json()).error, 'No encontrado.');

    const accion404 = await m.accion(cookie, 'modulo.inexistente');
    assert.equal(accion404.status, 404);
    assert.equal(accion404.body.error, 'Manna no reconoce la orden «modulo.inexistente». Si acabas de actualizarlo, reinícialo desde Ajustes.');

    for (const [desde, destino] of [['/presentador', '/orador'], ['/orden', '/'], ['/guion', '/']]) {
      const r = await m.pedir(desde, { redirect: 'manual' });
      assert.equal(r.status, 302, `${desde} debe redirigir con 302`);
      assert.equal(r.headers.get('location'), destino);
    }
  } finally {
    await m.parar();
  }
});

test('POST /api/action rechaza Origin: null, Sec-Fetch-Site: cross-site y cuerpos no válidos', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const origenNulo = await m.pedir('/api/action', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json', origin: 'null' },
      body: JSON.stringify({ type: 'projection.clear', payload: {} }),
    });
    assert.equal(origenNulo.status, 403);
    assert.equal((await origenNulo.json()).error, 'Esa orden no viene de Manna.');

    const otroSitio = await m.pedir('/api/action', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json', 'sec-fetch-site': 'cross-site' },
      body: JSON.stringify({ type: 'projection.clear', payload: {} }),
    });
    assert.equal(otroSitio.status, 403);
    assert.equal((await otroSitio.json()).error, 'Esa orden no viene de Manna.');

    const sinJson = await m.pedir('/api/action', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'text/plain' },
      body: '{}',
    });
    assert.equal(sinJson.status, 415);
    assert.equal((await sinJson.json()).error, 'Se esperaba JSON.');

    const jsonRoto = await m.pedir('/api/action', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json' },
      body: '{no-es-json',
    });
    assert.equal(jsonRoto.status, 400);
    assert.equal((await jsonRoto.json()).error, 'JSON no válido.');
  } finally {
    await m.parar();
  }
});
