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
