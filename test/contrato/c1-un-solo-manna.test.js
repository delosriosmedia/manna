// Contrato C1: un solo Manna a la vez con el mismo nombre (MANNA_NAME).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

const BLOQUEADO = 'Este Manna no funciona mientras haya otro en la red: usa ese, o apágalo y pulsa «Volver a comprobar».';

test('un segundo Manna con el mismo nombre queda bloqueado, rechaza órdenes con 409 y permite system.recheck', async () => {
  const nombre = `manna-rival-${process.pid}`;
  const a = await arrancar({ env: { MANNA_NAME: nombre } });
  let b;
  try {
    // PORT apunta al puerto de A para que A quede entre los puertos candidatos que B revisa en 127.0.0.1;
    // al estar ocupado, B abre en A.port + 1, que es donde le habla el arnés.
    b = await arrancar({ puerto: a.port + 1, env: { MANNA_NAME: nombre, PORT: String(a.port) } });

    const estadoA = await (await a.pedir('/api/state')).json();
    const estadoB = await (await b.pedir('/api/state')).json();
    assert.equal(estadoA.system.blocked, null);
    assert.notEqual(estadoB.system.blocked, null, `B no vio a A al arrancar. Lo último que dijo B:\n${b.salida().slice(-800)}`);
    assert.equal(estadoB.system.blocked.here, true);
    assert.ok(String(estadoB.system.blocked.where).includes(String(a.port)), `where debe llevar el puerto de A: ${estadoB.system.blocked.where}`);

    const cookie = await b.entrar();
    const rechazada = await b.accion(cookie, 'texts.save', { style: 'normal', text: 'Bloqueado' });
    assert.equal(rechazada.status, 409);
    assert.equal(rechazada.body.error, BLOQUEADO);

    const revision = await b.accion(null, 'system.recheck');
    assert.equal(revision.status, 200);
    assert.deepEqual(revision.body.result, { blocked: true });
  } finally {
    await b?.parar();
    await a.parar();
  }
});
