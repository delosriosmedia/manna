// Contrato C1: sesiones, funciones, PIN desde la red, bloqueo tras 5 fallos, permisos y restricciones de administrador.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { arrancar } from './arnes.mjs';

async function pedirSesion(base, cuerpo, cookie) {
  const r = await fetch(`${base}/api/session`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...(cookie ? { cookie } : {}) },
    body: JSON.stringify(cuerpo),
    signal: AbortSignal.timeout(10_000),
  });
  return {
    status: r.status,
    headers: r.headers,
    body: await r.json(),
    cookie: (r.headers.get('set-cookie') || '').split(';')[0],
  };
}

async function accionDesde(base, cookie, type, payload = {}) {
  const r = await fetch(`${base}/api/action`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...(cookie ? { cookie } : {}) },
    body: JSON.stringify({ type, payload }),
    signal: AbortSignal.timeout(10_000),
  });
  return { status: r.status, body: await r.json() };
}

test('GET y POST /api/session desde el equipo principal: funciones, usuario administrador y rol desconocido', async () => {
  const m = await arrancar();
  try {
    const r0 = await m.pedir('/api/session');
    assert.equal(r0.status, 200);
    const s0 = await r0.json();
    assert.equal(s0.role, null);
    assert.deepEqual(s0.permissions, []);
    assert.equal(s0.user, null);
    assert.equal(s0.isLocal, true);
    assert.equal(s0.internet, false);
    assert.equal(typeof s0.serverId, 'string');
    assert.ok(s0.serverId.length > 0);
    assert.equal(s0.users.length, 1);
    assert.equal(s0.users[0].name, 'Administrador');
    assert.equal(s0.users[0].admin, true);
    assert.equal('pin' in s0.users[0], false);

    const idsRoles = s0.roles.map((r) => r.id);
    for (const id of ['control', 'alabanza', 'presentador', 'orador-sencillo', 'proyeccion']) {
      assert.ok(idsRoles.includes(id), `falta la función ${id}`);
    }
    assert.equal(s0.roles.find((r) => r.id === 'proyeccion').requiresPin, false);
    assert.equal(s0.roles.find((r) => r.id === 'control').requiresPin, true);

    // En el equipo principal se entra sin PIN como el primer administrador.
    const entrada = await pedirSesion(m.url, { role: 'control' });
    assert.equal(entrada.status, 200);
    assert.equal(entrada.body.role, 'control');
    assert.ok(entrada.body.permissions.includes('*'));
    assert.equal(entrada.body.user.admin, true);
    assert.match(entrada.headers.get('set-cookie') || '', /manna_sid=[a-f0-9]+;.*HttpOnly/);

    const r1 = await m.pedir('/api/session', { cookie: entrada.cookie });
    const s1 = await r1.json();
    assert.equal(s1.role, 'control');
    assert.equal(s1.user.name, 'Administrador');
    assert.equal(s1.user.admin, true);

    const mal = await pedirSesion(m.url, { role: 'inventado' });
    assert.equal(mal.status, 400);
    assert.equal(mal.body.error, 'Manna no reconoce esa función. Si acabas de actualizarlo, ciérralo y vuelve a abrirlo.');
  } finally {
    await m.parar();
  }
});

test('desde la red (urlRed): proyección sin PIN, funciones con nombre y PIN, permisos y solo administrador', async (t) => {
  const m = await arrancar();
  try {
    if (!m.urlRed) { t.skip('sin red local'); return; }
    const adminCookie = await m.entrar();

    const uElena = await m.accion(adminCookie, 'users.create', { name: 'Elena', pin: '2468', functions: ['alabanza', 'presentador'], admin: false });
    assert.equal(uElena.status, 200);
    const elenaId = uElena.body.result.id;

    // Marco tiene la función «Control total» (permiso '*'), pero no es administrador.
    const uMarco = await m.accion(adminCookie, 'users.create', { name: 'Marco', pin: '1357', functions: ['control'], admin: false });
    assert.equal(uMarco.status, 200);
    const marcoId = uMarco.body.result.id;

    const uSofia = await m.accion(adminCookie, 'users.create', { name: 'Sofía', pin: '4321', admin: true });
    assert.equal(uSofia.status, 200);
    const sofiaId = uSofia.body.result.id;

    const rRed = await fetch(`${m.urlRed}/api/session`, { signal: AbortSignal.timeout(10_000) });
    assert.equal(rRed.status, 200);
    assert.equal((await rRed.json()).isLocal, false);

    // Pantalla de proyección entra sin PIN en la red local.
    const proy = await pedirSesion(m.urlRed, { role: 'proyeccion' });
    assert.equal(proy.status, 200);
    assert.equal(proy.body.role, 'proyeccion');
    assert.equal(proy.body.user, null);

    // Función con PIN sin elegir usuario.
    const sinUsuario = await pedirSesion(m.urlRed, { role: 'alabanza' });
    assert.equal(sinUsuario.status, 400);
    assert.equal(sinUsuario.body.error, 'Elige tu nombre en la lista.');

    // Función que esa persona no tiene asignada.
    const noPermitida = await pedirSesion(m.urlRed, { role: 'control', user: elenaId, pin: '2468' });
    assert.equal(noPermitida.status, 403);
    assert.equal(noPermitida.body.error, 'Elena no puede usar «Control total». Se lo da el administrador, en Ajustes → Usuarios.');

    // Entrada válida con nombre y PIN.
    const elenaAlab = await pedirSesion(m.urlRed, { role: 'alabanza', user: elenaId, pin: '2468' });
    assert.equal(elenaAlab.status, 200);
    assert.equal(elenaAlab.body.role, 'alabanza');
    assert.equal(elenaAlab.body.user.id, elenaId);
    assert.equal(elenaAlab.body.user.admin, false);

    // Quien ya entró cambia a otra función suya sin repetir el PIN.
    const elenaPres = await pedirSesion(m.urlRed, { role: 'presentador', user: elenaId }, elenaAlab.cookie);
    assert.equal(elenaPres.status, 200);
    assert.equal(elenaPres.body.role, 'presentador');

    // Permisos: una función sin permiso recibe 403; sin sesión, 401.
    const sinSesion = await accionDesde(m.urlRed, null, 'texts.save', { style: 'normal', text: 'Texto sin sesión' });
    assert.equal(sinSesion.status, 401);
    assert.equal(sinSesion.body.error, 'Esta función no tiene permiso para hacer eso.');

    const sinPermisoTexto = await accionDesde(m.urlRed, elenaPres.cookie, 'texts.save', { style: 'normal', text: 'Texto prohibido' });
    assert.equal(sinPermisoTexto.status, 403);
    assert.equal(sinPermisoTexto.body.error, 'Esta función no tiene permiso para hacer eso.');

    const sinPermisoJobs = await accionDesde(m.urlRed, elenaPres.cookie, 'jobs.dismiss', { id: 'ninguna' });
    assert.equal(sinPermisoJobs.status, 403);
    assert.equal(sinPermisoJobs.body.error, 'Esta función no tiene permiso para hacer eso.');

    // Solo del administrador (ADMIN_ONLY), aunque la función sea Control total.
    const marco = await pedirSesion(m.urlRed, { role: 'control', user: marcoId, pin: '1357' });
    assert.equal(marco.status, 200);
    assert.equal(marco.body.user.admin, false);

    for (const [tipo, datos] of [
      ['projection.styles', { fontSize: 52 }],
      ['users.create', { name: 'Otro', pin: '1111', functions: ['alabanza'] }],
      ['projection.display', { on: false }],
    ]) {
      const res = await accionDesde(m.urlRed, marco.cookie, tipo, datos);
      assert.equal(res.status, 403, `${tipo} debe exigir administrador`);
      assert.equal(res.body.error, 'Esta función no tiene permiso para hacer eso.');
    }

    // Marco sí puede usar lo que no es solo del administrador.
    const marcoTexto = await accionDesde(m.urlRed, marco.cookie, 'texts.save', { style: 'normal', text: 'Texto de Marco' });
    assert.equal(marcoTexto.status, 200);

    // Un administrador desde la red puede cambiar estilos, pero no acciones solo del equipo principal.
    const sofia = await pedirSesion(m.urlRed, { role: 'control', user: sofiaId, pin: '4321' });
    assert.equal(sofia.status, 200);
    assert.equal(sofia.body.user.admin, true);

    const sofiaEstilos = await accionDesde(m.urlRed, sofia.cookie, 'projection.styles', { fontSize: 54 });
    assert.equal(sofiaEstilos.status, 200);

    const sofiaContenido = await accionDesde(m.urlRed, sofia.cookie, 'system.contentSet', { dir: os.tmpdir() });
    assert.equal(sofiaContenido.status, 403);
    assert.equal(sofiaContenido.body.error, 'Cambiar la carpeta de contenido solo se puede desde el equipo principal.');

    for (const [tipo, que] of [['system.contentPick', 'Elegir'], ['system.contentOpen', 'Abrir']]) {
      const res = await accionDesde(m.urlRed, sofia.cookie, tipo);
      assert.equal(res.status, 403, `${tipo} es solo del equipo principal`);
      assert.equal(res.body.error, `${que} la carpeta de contenido solo se puede desde el equipo principal.`);
    }

    const sofiaApagar = await accionDesde(m.urlRed, sofia.cookie, 'system.shutdown');
    assert.equal(sofiaApagar.status, 403);
    assert.equal(sofiaApagar.body.error, 'Manna solo se puede apagar desde el equipo principal.');

    const sofiaReiniciar = await accionDesde(m.urlRed, sofia.cookie, 'system.restart');
    assert.equal(sofiaReiniciar.status, 403);
    assert.equal(sofiaReiniciar.body.error, 'Manna solo se puede reiniciar desde el equipo principal.');
  } finally {
    await m.parar();
  }
});

test('PIN equivocado avisa desde el tercero y bloquea tras 5 fallos desde la red', async (t) => {
  const m = await arrancar();
  try {
    if (!m.urlRed) { t.skip('sin red local'); return; }
    const adminCookie = await m.entrar();
    const u = await m.accion(adminCookie, 'users.create', { name: 'Mateo', pin: '5678', functions: ['alabanza'], admin: false });
    const mateoId = u.body.result.id;

    const esperados = [
      'PIN incorrecto.',
      'PIN incorrecto.',
      'PIN incorrecto. Te quedan 2 intentos.',
      'PIN incorrecto. Te queda 1 intento.',
      'PIN incorrecto. Este nombre quedó bloqueado 15 minutos: el administrador lo destraba cambiándole el PIN.',
    ];
    for (let i = 0; i < esperados.length; i += 1) {
      const r = await pedirSesion(m.urlRed, { role: 'alabanza', user: mateoId, pin: '0000' });
      assert.equal(r.status, 401);
      assert.equal(r.body.error, esperados[i]);
    }

    // Sexto intento, incluso con el PIN bueno: responde 429 por el bloqueo de 15 minutos del usuario.
    const bloqueado = await pedirSesion(m.urlRed, { role: 'alabanza', user: mateoId, pin: '5678' });
    assert.equal(bloqueado.status, 429);
    assert.match(bloqueado.body.error, /^Este nombre quedó bloqueado por demasiados intentos: espera \d+ minutos o pídele al administrador que te cambie el PIN\.$/);

    // Cambiarle el PIN destraba el usuario; desde la misma IP sigue el bloqueo corto de IP.
    const cambio = await m.accion(adminCookie, 'users.setPin', { id: mateoId, pin: '9012' });
    assert.equal(cambio.status, 200);
    const trasCambio = await pedirSesion(m.urlRed, { role: 'alabanza', user: mateoId, pin: '9012' });
    assert.equal(trasCambio.status, 429);
    assert.match(trasCambio.body.error, /^Demasiados intentos\. Espera \d+ segundos\.$/);
  } finally {
    await m.parar();
  }
});

test('permisos en local (proyección, presentador, jobs.dismiss) y system.contentSet', async () => {
  const m = await arrancar();
  const dirContenido = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-c1-contenido-'));
  try {
    const cookieControl = await m.entrar({ role: 'control' });
    const cookieProy = await m.entrar({ role: 'proyeccion' });
    const cookiePres = await m.entrar({ role: 'presentador' });

    const proyDenegado = await m.accion(cookieProy, 'texts.save', { style: 'normal', text: 'No permitido' });
    assert.equal(proyDenegado.status, 403);
    assert.equal(proyDenegado.body.error, 'Esta función no tiene permiso para hacer eso.');

    const presJobs = await m.accion(cookiePres, 'jobs.dismiss', { id: 'ninguna' });
    assert.equal(presJobs.status, 403);
    assert.equal(presJobs.body.error, 'Esta función no tiene permiso para hacer eso.');

    const okJobs = await m.accion(cookieControl, 'jobs.dismiss', { id: 'ninguna' });
    assert.equal(okJobs.status, 200);

    // Validaciones de system.contentSet en el equipo principal.
    const relativa = await m.accion(cookieControl, 'system.contentSet', { dir: 'carpeta-relativa' });
    assert.equal(relativa.status, 400);
    assert.equal(relativa.body.error, 'Esa carpeta no es válida.');

    const inexistente = await m.accion(cookieControl, 'system.contentSet', { dir: path.join(dirContenido, 'no-existe') });
    assert.equal(inexistente.status, 404);
    assert.equal(inexistente.body.error, 'Esa carpeta no existe.');

    const enDatos = await m.accion(cookieControl, 'system.contentSet', { dir: m.datos });
    assert.equal(enDatos.status, 400);
    assert.equal(enDatos.body.error, 'Esa es la carpeta de los datos de Manna, no la del contenido.');

    const okDir = await m.accion(cookieControl, 'system.contentSet', { dir: dirContenido });
    assert.equal(okDir.status, 200);
    assert.equal(okDir.body.result.dir, dirContenido);
    assert.equal(okDir.body.result.exists, true);
    assert.equal(okDir.body.result.chosen, true);
  } finally {
    await m.parar();
    fs.rmSync(dirContenido, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
});
