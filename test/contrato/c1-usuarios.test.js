// Contrato C1: módulo Usuarios (alta, edición, cambio de PIN, baja, validaciones y cierre de sesiones).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

test('users.create, users.update, users.setPin y users.remove sin exponer el PIN', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.users.list.length, 1);
    assert.equal(estado.users.list[0].name, 'Administrador');
    assert.equal('pin' in estado.users.list[0], false);

    const creado = await m.accion(cookie, 'users.create', { name: 'Lucía', pin: '1234', functions: ['alabanza'], admin: false });
    assert.equal(creado.status, 200);
    const id = creado.body.result.id;

    // Nombre duplicado sin distinguir mayúsculas ni tildes.
    const dup = await m.accion(cookie, 'users.create', { name: 'lucia', pin: '5678', functions: ['alabanza'] });
    assert.equal(dup.status, 409);
    assert.equal(dup.body.error, 'Ya hay un usuario que se llama «lucia».');

    estado = await (await m.pedir('/api/state', { cookie })).json();
    const lucia = estado.users.list.find((u) => u.id === id);
    assert.ok(lucia);
    assert.equal(lucia.admin, false);
    assert.deepEqual(lucia.functions, ['alabanza']);
    assert.equal('pin' in lucia, false);

    assert.equal((await m.accion(cookie, 'users.update', { id, name: 'Lucía Pérez', functions: ['alabanza', 'presentador'] })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    const editada = estado.users.list.find((u) => u.id === id);
    assert.equal(editada.name, 'Lucía Pérez');
    assert.deepEqual(editada.functions, ['alabanza', 'presentador']);

    assert.equal((await m.accion(cookie, 'users.setPin', { id, pin: '4321' })).status, 200);

    assert.equal((await m.accion(cookie, 'users.remove', { id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.users.list.some((u) => u.id === id), false);

    const borrada = await m.accion(cookie, 'users.remove', { id });
    assert.equal(borrada.status, 404);
    assert.equal(borrada.body.error, 'Ese usuario ya no está.');
  } finally {
    await m.parar();
  }
});

test('validaciones de usuarios y protección del último administrador', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const estado = await (await m.pedir('/api/state', { cookie })).json();
    const adminId = estado.users.list[0].id;

    const pinMal = await m.accion(cookie, 'users.create', { name: 'Andrés', pin: '12a4', functions: ['alabanza'] });
    assert.equal(pinMal.status, 400);
    assert.equal(pinMal.body.error, 'El PIN debe tener 4 números.');

    const sinNombre = await m.accion(cookie, 'users.create', { name: '   ', pin: '1234', functions: ['alabanza'] });
    assert.equal(sinNombre.status, 400);
    assert.equal(sinNombre.body.error, 'Escribe el nombre del usuario.');

    const sinFunciones = await m.accion(cookie, 'users.create', { name: 'Andrés', pin: '1234', functions: [] });
    assert.equal(sinFunciones.status, 400);
    assert.equal(sinFunciones.body.error, 'Elige al menos una función para ese usuario.');

    const quitarse = await m.accion(cookie, 'users.remove', { id: adminId });
    assert.equal(quitarse.status, 409);
    assert.equal(quitarse.body.error, 'No puedes quitarte a ti mismo: pídeselo a otro administrador.');

    const ultimoAdmin = await m.accion(cookie, 'users.update', { id: adminId, admin: false });
    assert.equal(ultimoAdmin.status, 409);
    assert.equal(ultimoAdmin.body.error, 'Tiene que quedar al menos un administrador.');

    const pinCambioMal = await m.accion(cookie, 'users.setPin', { id: adminId, pin: '99' });
    assert.equal(pinCambioMal.status, 400);
    assert.equal(pinCambioMal.body.error, 'El PIN debe tener 4 números.');

    const pinNoExiste = await m.accion(cookie, 'users.setPin', { id: 'inexistente', pin: '1234' });
    assert.equal(pinNoExiste.status, 404);
    assert.equal(pinNoExiste.body.error, 'Ese usuario ya no está.');
  } finally {
    await m.parar();
  }
});

test('cambiar el PIN o quitar un usuario cierra sus sesiones en la red y reasigna sus órdenes', async (t) => {
  const m = await arrancar();
  try {
    if (!m.urlRed) { t.skip('sin red local'); return; }
    const adminCookie = await m.entrar();
    const adminId = (await (await m.pedir('/api/state', { cookie: adminCookie })).json()).users.list[0].id;

    const u = await m.accion(adminCookie, 'users.create', { name: 'Daniel', pin: '1122', functions: ['alabanza'], admin: false });
    const danielId = u.body.result.id;

    const cookie1 = await m.entrar({ role: 'alabanza', user: danielId, pin: '1122' }, { desde: m.urlRed });
    // Daniel crea un orden propio desde la red.
    const rOrden = await fetch(`${m.urlRed}/api/action`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', cookie: cookie1 },
      body: JSON.stringify({ type: 'order.create', payload: { name: 'Orden de Daniel' } }),
      signal: AbortSignal.timeout(10_000),
    });
    assert.equal(rOrden.status, 200);

    // Cambiarle el PIN cierra su sesión anterior.
    assert.equal((await m.accion(adminCookie, 'users.setPin', { id: danielId, pin: '3344' })).status, 200);
    const sDespuesPin = await (await fetch(`${m.urlRed}/api/session`, { headers: { cookie: cookie1 }, signal: AbortSignal.timeout(10_000) })).json();
    assert.equal(sDespuesPin.role, null);
    assert.equal(sDespuesPin.user, null);

    // Entra de nuevo con el PIN nuevo y luego se elimina el usuario.
    const cookie2 = await m.entrar({ role: 'alabanza', user: danielId, pin: '3344' }, { desde: m.urlRed });
    assert.equal((await m.accion(adminCookie, 'users.remove', { id: danielId })).status, 200);

    const sDespuesBaja = await (await fetch(`${m.urlRed}/api/session`, { headers: { cookie: cookie2 }, signal: AbortSignal.timeout(10_000) })).json();
    assert.equal(sDespuesBaja.role, null);
    assert.equal(sDespuesBaja.user, null);

    // Su orden no se pierde: pasa al administrador que lo quitó.
    const estado = await (await m.pedir('/api/state', { cookie: adminCookie })).json();
    const ordenDaniel = estado.orders.list.find((o) => o.name === 'Orden de Daniel');
    assert.ok(ordenDaniel, 'el orden de un usuario eliminado debe conservarse');
    assert.equal(ordenDaniel.owner, adminId);
  } finally {
    await m.parar();
  }
});
