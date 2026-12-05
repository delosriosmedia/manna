// Contrato C1: canal en tiempo real (GET /api/events), estado inicial (GET /api/state) y selección de pantalla con sonido.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

test('GET /api/events envía cabeceras SSE y los eventos hello, state y ping al conectar', async () => {
  const m = await arrancar();
  const corte = new AbortController();
  let ev;
  try {
    const cookie = await m.entrar();

    // Cabeceras HTTP de Server-Sent Events en GET /api/events.
    const res = await m.pedir('/api/events?rol=control', { cookie, signal: corte.signal });
    assert.equal(res.status, 200);
    assert.match(res.headers.get('content-type') || '', /^text\/event-stream/);
    assert.equal(res.headers.get('cache-control'), 'no-store');
    await res.body?.cancel().catch(() => {});
    corte.abort();

    ev = m.eventos(cookie, 'control');
    const hello = await ev.esperar((e) => e.event === 'hello');
    assert.equal(typeof hello.data.id, 'string');
    assert.equal(hello.data.local, true);

    const estado = await ev.esperar((e) => e.event === 'state');
    for (const espacio of ['system', 'users', 'bible', 'projection', 'live', 'pointer', 'order', 'orders', 'texts', 'time', 'layers', 'conexiones', 'jobs']) {
      assert.equal(typeof estado.data[espacio], 'object', `falta el espacio ${espacio}`);
    }

    const ping = await ev.esperar((e) => e.event === 'ping');
    assert.equal(typeof ping.data.t, 'number');
    assert.ok(ping.data.t > 0);
  } finally {
    corte.abort();
    ev?.cerrar();
    await m.parar();
  }
});

test('una orden emite un evento patch y coincide con GET /api/state', async () => {
  const m = await arrancar();
  let ev;
  try {
    const cookie = await m.entrar();
    ev = m.eventos(cookie, 'control');
    await ev.esperar((e) => e.event === 'state');

    const guardo = await m.accion(cookie, 'texts.save', { style: 'normal', text: 'Mensaje de prueba en tiempo real' });
    assert.equal(guardo.status, 200);
    const id = guardo.body.result.id;

    const patch = await ev.esperar((e) => e.event === 'patch' && e.data?.ns === 'texts' && e.data.state?.list?.some((t) => t.id === id));
    assert.equal(patch.data.ns, 'texts');
    assert.equal(patch.data.state.list.find((t) => t.id === id).text, 'Mensaje de prueba en tiempo real');

    const r = await m.pedir('/api/state', { cookie });
    assert.equal(r.status, 200);
    const estado = await r.json();
    assert.ok(estado.texts.list.some((t) => t.id === id));
    assert.ok(Array.isArray(estado.orders.list));
  } finally {
    ev?.cerrar();
    await m.parar();
  }
});

test('POST /api/events/sound pasa el sonido a otra pantalla local si la de proyección no puede sonar', async () => {
  const m = await arrancar();
  let evProy;
  let evCtrl;
  try {
    const cookie = await m.entrar();
    evProy = m.eventos(cookie, 'proyeccion');
    evCtrl = m.eventos(cookie, 'control');

    const idProy = (await evProy.esperar((e) => e.event === 'hello')).data.id;
    const idCtrl = (await evCtrl.esperar((e) => e.event === 'hello')).data.id;

    // En el equipo principal tiene prioridad la pantalla de proyección.
    await evCtrl.esperar((e) => e.event === 'patch' && e.data?.ns === 'conexiones' && e.data.state?.sonido === idProy);

    const r = await m.pedir('/api/events/sound', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ id: idProy, able: false }),
    });
    assert.equal(r.status, 200);
    assert.equal((await r.json()).sonido, idCtrl);

    await evCtrl.esperar((e) => e.event === 'patch' && e.data?.ns === 'conexiones' && e.data.state?.sonido === idCtrl);
  } finally {
    evProy?.cerrar();
    evCtrl?.cerrar();
    await m.parar();
  }
});
