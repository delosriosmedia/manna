// El propio arnés: arranca, contesta, entra, recibe el estado y se apaga.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';

test(`el arnés arranca Manna (${BAJO_PRUEBA}) y le habla por su dirección`, async () => {
  const m = await arrancar();
  try {
    const ping = await (await m.pedir('/api/ping')).json();
    assert.equal(ping.app, 'manna');
    if (BAJO_PRUEBA === 'web') assert.equal(ping.version, '1.73.2');
    const cookie = await m.entrar();
    assert.match(cookie, /=/);
    const ev = m.eventos(cookie);
    const estado = await ev.esperar((e) => e.event === 'state');
    assert.equal(typeof estado.data, 'object');
    ev.cerrar();
  } finally {
    await m.parar();
  }
  await assert.rejects(m.pedir('/api/ping', { signal: AbortSignal.timeout(1000) }));
});
