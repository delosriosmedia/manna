// Contrato C1: seguridad del navegador integrado — cabecera Host para contar como equipo principal (sección 5, regla 3 · E7, parte 0).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';
import { sleep } from '../../scripts/lib/chrome.mjs';

const SOLO_RUST = { skip: BAJO_PRUEBA === 'web' && 'Manna web 1.73.2 no revisa la cabecera Host (diferencias.md, punto 4)' };

// node:http permite fijar la cabecera Host a mano (fetch la bloquea por especificación).
function pedirHttp(port, { method = 'GET', path, host, cookie, body } = {}) {
  return new Promise((ok, mal) => {
    const datos = body === undefined ? null : Buffer.from(JSON.stringify(body), 'utf8');
    const headers = {
      ...(host !== undefined ? { host } : {}),
      ...(cookie ? { cookie } : {}),
      ...(datos ? { 'content-type': 'application/json', 'content-length': datos.length } : {}),
      connection: 'close',
    };
    const req = http.request({ hostname: '127.0.0.1', port, method, path, headers }, (res) => {
      const trozos = [];
      res.on('data', (t) => trozos.push(t));
      res.on('end', () => {
        const texto = Buffer.concat(trozos).toString('utf8');
        let json = texto;
        try { json = JSON.parse(texto); } catch { /* texto tal cual */ }
        const setCookie = res.headers['set-cookie'];
        const primeraCookie = Array.isArray(setCookie) ? setCookie[0] : (setCookie || '');
        ok({ status: res.statusCode, headers: res.headers, body: json, cookie: primeraCookie.split(';')[0] });
      });
    });
    req.setTimeout(10_000, () => req.destroy(new Error(`Tiempo agotado en ${method} ${path}`)));
    req.on('error', mal);
    if (datos) req.write(datos);
    req.end();
  });
}

test('desde 127.0.0.1 con Host ajeno no cuenta como equipo principal ni puede apagar Manna', SOLO_RUST, async () => {
  const m = await arrancar();
  try {
    const hostAjeno = `otro.ejemplo:${m.port}`;

    const sesion = await pedirHttp(m.port, { path: '/api/session', host: hostAjeno });
    assert.equal(sesion.status, 200);
    assert.equal(sesion.body.isLocal, false);

    // Entrar a Control total sin PIN falla igual que desde la red local.
    const entrar = await pedirHttp(m.port, {
      method: 'POST',
      path: '/api/session',
      host: hostAjeno,
      body: { role: 'control' },
    });
    assert.equal(entrar.status, 400);
    assert.equal(entrar.body.error, 'Elige tu nombre en la lista.');
    assert.equal(entrar.cookie, '');

    // Sin sesión, system.shutdown es rechazada.
    const apagarSinSesion = await pedirHttp(m.port, {
      method: 'POST',
      path: '/api/action',
      host: hostAjeno,
      body: { type: 'system.shutdown', payload: {} },
    });
    assert.equal(apagarSinSesion.status, 401);

    // Incluso con sesión de administrador y la cookie de arranque, un Host ajeno no puede apagar.
    const adminCookie = await m.entrar();
    const apagarConCookie = await pedirHttp(m.port, {
      method: 'POST',
      path: '/api/action',
      host: hostAjeno,
      cookie: `${adminCookie}; manna-arranque=${m.clave}`,
      body: { type: 'system.shutdown', payload: {} },
    });
    assert.equal(apagarConCookie.status, 403);
    assert.equal(apagarConCookie.body.error, 'Manna solo se puede apagar desde el equipo principal.');

    // Esperar más de los 300 ms del apagado diferido para confirmar que Manna sigue vivo.
    await sleep(450);
    assert.equal(m.proceso.exitCode, null);
    const ping = await m.pedir('/api/ping');
    assert.equal(ping.status, 200);
  } finally {
    await m.parar();
  }
});

test('desde 127.0.0.1 con Host de Manna sí cuenta como equipo principal y entra sin PIN', SOLO_RUST, async () => {
  const m = await arrancar();
  try {
    const ping = await (await m.pedir('/api/ping')).json();
    assert.ok(typeof ping.name === 'string' && ping.name.length > 0);

    for (const host of [`127.0.0.1:${m.port}`, `localhost:${m.port}`, `${ping.name}.local:${m.port}`]) {
      const sesion = await pedirHttp(m.port, { path: '/api/session', host });
      assert.equal(sesion.status, 200, `GET /api/session falló con Host ${host}`);
      assert.equal(sesion.body.isLocal, true, `isLocal debía ser true con Host ${host}`);

      const entrar = await pedirHttp(m.port, {
        method: 'POST',
        path: '/api/session',
        host,
        body: { role: 'control' },
      });
      assert.equal(entrar.status, 200, `POST /api/session falló con Host ${host}`);
      assert.equal(entrar.body.role, 'control');
      assert.equal(entrar.body.user?.admin, true);
      assert.match(entrar.cookie, /^manna_sid=[a-f0-9]+$/);
    }
  } finally {
    await m.parar();
  }
});

// E7, parte 1: las pestañas son de la app con ventana. Sin ella (el arnés), las órdenes revisan lo que llega y responden 409.
const SIN_APP = 'El navegador solo funciona en la app de Manna, con su ventana.';
const SOLO_VENTANA = 'El navegador solo funciona en la ventana principal de Manna.';

test('las órdenes del navegador: solo la ventana principal, revisan lo que llega y sin app responden 409', SOLO_RUST, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const ventana = `${cookie}; manna-arranque=${m.clave}`;
    const ordenes = {
      'navegador.abrir': { url: 'https://example.org' },
      'navegador.cerrar': { id: 1 },
      'navegador.elegir': { id: 1 },
      'navegador.ir': { id: 1, url: 'example.org' },
      'navegador.atras': { id: 1 },
      'navegador.adelante': { id: 1 },
      'navegador.recargar': { id: 1 },
      'navegador.hueco': { x: 0, y: 48, ancho: 1280, alto: 720 },
      'navegador.espejo': { x: 900, y: 60, ancho: 640, alto: 360 },
      'navegador.mostrar': { visible: true },
      'navegador.compartir': { id: 1 },
    };
    for (const [tipo, datos] of Object.entries(ordenes)) {
      assert.equal((await m.accion(null, tipo, datos)).status, 401, `${tipo} sin sesión`);
      // El mismo equipo y administrador, pero sin la clave del arranque (otro navegador): 403.
      const otro = await m.accion(cookie, tipo, datos);
      assert.deepEqual([otro.status, otro.body.error], [403, SOLO_VENTANA], `${tipo} sin la ventana`);
      const r = await m.accion(ventana, tipo, datos);
      assert.deepEqual([r.status, r.body.error], [409, SIN_APP], `${tipo} sin app`);
    }
    assert.equal((await m.accion(null, 'navegador.dejarDeCompartir', {})).status, 401, 'navegador.dejarDeCompartir sin sesión');
    const dejarOtro = await m.accion(cookie, 'navegador.dejarDeCompartir', {});
    assert.deepEqual([dejarOtro.status, dejarOtro.body.error], [403, SOLO_VENTANA], 'navegador.dejarDeCompartir sin la ventana');
    assert.equal((await m.accion(ventana, 'navegador.dejarDeCompartir', {})).status, 200, 'navegador.dejarDeCompartir sin app');
    // Lo que llega se revisa antes de mirar si hay app.
    const malas = [
      ['navegador.abrir', {}, 'Esa dirección no es válida: escribe una como «ejemplo.org» o «https://ejemplo.org».'],
      ['navegador.abrir', { url: 'file:///etc/passwd' }, 'Esa dirección no es válida: escribe una como «ejemplo.org» o «https://ejemplo.org».'],
      ['navegador.abrir', { url: `http://127.0.0.1:${m.port}/control` }, 'Las direcciones de Manna no se abren en el navegador.'],
      ['navegador.ir', { id: 1, url: `localhost:${m.port}` }, 'Las direcciones de Manna no se abren en el navegador.'],
      ['navegador.ir', { url: 'https://example.org' }, 'Falta la pestaña: su número.'],
      ['navegador.cerrar', { id: 'uno' }, 'Falta la pestaña: su número.'],
      ['navegador.compartir', { id: 'uno' }, 'Falta la pestaña: su número.'],
      ['navegador.hueco', { x: -1, y: 0, ancho: 10, alto: 10 }, 'El hueco del navegador no es válido: x, y, ancho y alto en píxeles, sin negativos.'],
      ['navegador.hueco', { x: 0, y: 0, ancho: '10', alto: 10 }, 'El hueco del navegador no es válido: x, y, ancho y alto en píxeles, sin negativos.'],
      ['navegador.mostrar', { visible: 'sí' }, 'Falta si el navegador se ve: verdadero o falso.'],
      ['navegador.espejo', { x: 0, y: -1, ancho: 10, alto: 10 }, 'El sitio del espejo no es válido: x, y, ancho y alto en píxeles, sin negativos, o null.'],
    ];
    for (const [tipo, datos, error] of malas) {
      const r = await m.accion(ventana, tipo, datos);
      assert.deepEqual([r.status, r.body.error], [400, error], `${tipo} ${JSON.stringify(datos)}`);
    }
  } finally {
    await m.parar();
  }
});

test('el estado navegador solo le llega a la ventana principal', SOLO_RUST, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const ventana = `${cookie}; manna-arranque=${m.clave}`;
    const estado = async (c) => (await m.pedir('/api/state', { cookie: c })).json();
    assert.deepEqual((await estado(ventana)).navegador, {
      disponible: false, visible: false, activa: null, compartida: null, tecla: null, pestanas: [], descargas: [], emergentes: [], sesiones: false, recordarSesiones: false, espejoFallo: null,
    });
    assert.equal('navegador' in (await estado(cookie)), false);
    assert.equal('navegador' in (await estado()), false);
    const deLaVentana = m.eventos(ventana);
    const deOtro = m.eventos(cookie);
    try {
      const inicial = await deLaVentana.esperar((e) => e.event === 'state');
      assert.equal(inicial.data.navegador.disponible, false);
      assert.equal(typeof inicial.data._revs.navegador, 'number');
      const otro = await deOtro.esperar((e) => e.event === 'state');
      assert.equal('navegador' in otro.data, false);
      assert.equal('navegador' in otro.data._revs, false);
    } finally {
      deLaVentana.cerrar();
      deOtro.cerrar();
    }
  } finally {
    await m.parar();
  }
});

// E7, parte 3: el historial y las descargas no necesitan la app (son datos de Manna), pero sí la ventana principal.
test('historial y descargas: solo la ventana principal y revisan lo que llega', SOLO_RUST, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const ventana = `${cookie}; manna-arranque=${m.clave}`;
    const historial = async (c, consulta = '') => {
      const r = await m.pedir(`/api/navegador/historial${consulta}`, { cookie: c });
      return { status: r.status, body: await r.json() };
    };
    assert.equal((await historial(undefined)).status, 401);
    assert.deepEqual(await historial(cookie), { status: 403, body: { error: SOLO_VENTANA } });
    assert.deepEqual(await historial(ventana, '?desde=0&max=20'), { status: 200, body: { entradas: [], total: 0, siguiente: null } });
    const PAGINA_MALA = 'La página del historial no es válida: «desde» desde 0 y «max» de 1 a 200.';
    for (const consulta of ['?max=0', '?max=201', '?desde=-1', '?desde=uno']) {
      assert.deepEqual(await historial(ventana, consulta), { status: 400, body: { error: PAGINA_MALA } }, consulta);
    }
    for (const [tipo, datos] of [['navegador.borrarHistorial', {}], ['navegador.quitarDescarga', { id: 1 }], ['navegador.importar', { id: 1 }]]) {
      assert.equal((await m.accion(null, tipo, datos)).status, 401, `${tipo} sin sesión`);
      const otro = await m.accion(cookie, tipo, datos);
      assert.deepEqual([otro.status, otro.body.error], [403, SOLO_VENTANA], `${tipo} sin la ventana`);
    }
    assert.equal((await m.accion(ventana, 'navegador.borrarHistorial', {})).status, 200);
    for (const tipo of ['navegador.quitarDescarga', 'navegador.importar']) {
      const falta = await m.accion(ventana, tipo, { id: 1 });
      assert.deepEqual([falta.status, falta.body.error], [404, 'Esa descarga ya no está.'], tipo);
      const mala = await m.accion(ventana, tipo, { id: 'uno' });
      assert.deepEqual([mala.status, mala.body.error], [400, 'Falta la descarga: su número.'], tipo);
    }
  } finally {
    await m.parar();
  }
});

// E7, parte 4: las sesiones. Sin la app, cerrarlas y cerrar una emergente responden 409; apagar sin elegir, como siempre.
test('sesiones: cerrar, dejar, cerrar una emergente y lo que se elige al apagar', SOLO_RUST, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const ventana = `${cookie}; manna-arranque=${m.clave}`;
    for (const [tipo, datos] of [['navegador.cerrarSesiones', {}], ['navegador.dejarSesiones', {}], ['navegador.cerrarEmergente', { de: 1 }]]) {
      const otro = await m.accion(cookie, tipo, datos);
      assert.deepEqual([otro.status, otro.body.error], [403, SOLO_VENTANA], `${tipo} sin la ventana`);
    }
    for (const [tipo, datos] of [['navegador.cerrarSesiones', {}], ['navegador.cerrarEmergente', { de: 1 }]]) {
      const r = await m.accion(ventana, tipo, datos);
      assert.deepEqual([r.status, r.body.error], [409, SIN_APP], `${tipo} sin app`);
    }
    const mala = await m.accion(ventana, 'navegador.cerrarEmergente', { de: 'una' });
    assert.deepEqual([mala.status, mala.body.error], [400, 'Falta la pestaña: su número.']);
    assert.equal((await m.accion(ventana, 'navegador.dejarSesiones', {})).status, 200);
    // Apagar: una elección que no es «cerrar» ni «dejar» no apaga; «cerrar» sin app tampoco.
    const rara = await m.accion(ventana, 'system.shutdown', { sesiones: 'quizas' });
    assert.deepEqual([rara.status, rara.body.error], [400, 'Elige qué hacer con las sesiones del navegador al apagar: «cerrar» o «dejar».']);
    const cerrar = await m.accion(ventana, 'system.shutdown', { sesiones: 'cerrar' });
    assert.deepEqual([cerrar.status, cerrar.body.error], [409, SIN_APP]);
    await sleep(450);
    assert.equal(m.proceso.exitCode, null);
    assert.equal((await m.pedir('/api/ping')).status, 200);
  } finally {
    await m.parar();
  }
});
