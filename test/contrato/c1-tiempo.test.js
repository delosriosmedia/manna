// Contrato C1: módulo Tiempo (temporizadores, cronómetros, hora, arranque automático desde el orden y validaciones).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

test('time.save, time.start, time.adjust, time.pause, time.reset y time.remove', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const creado = await m.accion(cookie, 'time.save', { type: 'timer', title: 'Cuenta regresiva de prueba', seconds: 300, sound: true });
    assert.equal(creado.status, 200);
    const id = creado.body.result.id;

    let estado = await (await m.pedir('/api/state', { cookie })).json();
    let reloj = estado.time.timers.find((t) => t.id === id);
    assert.ok(reloj);
    assert.equal(reloj.type, 'timer');
    assert.equal(reloj.seconds, 300);
    assert.equal(reloj.clock.playing, false);
    assert.equal(reloj.clock.duration, 300);
    assert.equal(reloj.clock.position, 0);

    assert.equal((await m.accion(cookie, 'time.start', { id })).status, 200);
    assert.equal((await m.accion(cookie, 'time.adjust', { id, minutes: 2 })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    reloj = estado.time.timers.find((t) => t.id === id);
    assert.equal(reloj.clock.playing, true);
    assert.equal(reloj.clock.duration, 420);

    assert.equal((await m.accion(cookie, 'time.pause', { id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.time.timers.find((t) => t.id === id).clock.playing, false);

    assert.equal((await m.accion(cookie, 'time.reset', { id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    reloj = estado.time.timers.find((t) => t.id === id);
    assert.equal(reloj.clock.playing, false);
    assert.equal(reloj.clock.position, 0);

    // Editar la duración reinicia el reloj del temporizador a su nueva duración.
    assert.equal((await m.accion(cookie, 'time.save', { id, title: 'Cuenta editada', seconds: 180, sound: false })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    reloj = estado.time.timers.find((t) => t.id === id);
    assert.equal(reloj.title, 'Cuenta editada');
    assert.equal(reloj.seconds, 180);
    assert.equal(reloj.sound, false);
    assert.equal(reloj.clock.duration, 180);

    // Cronómetro y ajuste de minutos.
    const crono = await m.accion(cookie, 'time.save', { type: 'stopwatch', title: 'Cronómetro de prueba' });
    assert.equal(crono.status, 200);
    const swId = crono.body.result.id;
    assert.equal((await m.accion(cookie, 'time.adjust', { id: swId, minutes: 1 })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    const sw = estado.time.timers.find((t) => t.id === swId);
    assert.equal(sw.seconds, null);
    assert.ok(sw.clock.position >= 60);

    assert.equal((await m.accion(cookie, 'time.remove', { id: swId })).status, 200);
    const yaNo = await m.accion(cookie, 'time.remove', { id: swId });
    assert.equal(yaNo.status, 404);
    assert.equal(yaNo.body.error, 'Ese reloj ya no está.');
  } finally {
    await m.parar();
  }
});

test('proyectar un temporizador desde el orden lo arranca solo y proyectar la hora funciona', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const t = await m.accion(cookie, 'time.save', { type: 'timer', title: 'Inicio del culto', seconds: 120 });
    const timerId = t.body.result.id;

    const item = await m.accion(cookie, 'order.add', { kind: 'clock', data: { id: timerId } });
    assert.equal(item.status, 200);
    assert.equal((await m.accion(cookie, 'order.show', { id: item.body.result.id })).status, 200);

    const estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.projection.item.kind, 'clock');
    assert.equal(estado.time.timers.find((x) => x.id === timerId).clock.playing, true);

    const hora = await m.accion(cookie, 'projection.show', { kind: 'clock', data: { type: 'hora', format: '24' } });
    assert.equal(hora.status, 200);
    assert.equal(hora.body.result.type, 'hora');
    assert.equal(hora.body.result.format, '24');
  } finally {
    await m.parar();
  }
});

test('validaciones de Tiempo (tipo, duración, minutos y reloj inexistente)', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const tipoMal = await m.accion(cookie, 'time.save', { type: 'alarma', seconds: 60 });
    assert.equal(tipoMal.status, 400);
    assert.equal(tipoMal.body.error, 'Elige si es un temporizador o un cronómetro.');

    const cero = await m.accion(cookie, 'time.save', { type: 'timer', seconds: 0 });
    assert.equal(cero.status, 400);
    assert.equal(cero.body.error, 'Escribe cuánto dura el temporizador.');

    const muyLargo = await m.accion(cookie, 'time.save', { type: 'timer', seconds: 90_000 });
    assert.equal(muyLargo.status, 400);
    assert.equal(muyLargo.body.error, 'Un temporizador puede durar 24 horas como mucho.');

    const creado = await m.accion(cookie, 'time.save', { type: 'timer', seconds: 60 });
    const ajusteMal = await m.accion(cookie, 'time.adjust', { id: creado.body.result.id, minutes: 0 });
    assert.equal(ajusteMal.status, 400);
    assert.equal(ajusteMal.body.error, 'Se suma o se resta de minuto en minuto.');

    const noExiste = await m.accion(cookie, 'time.start', { id: 'inexistente' });
    assert.equal(noExiste.status, 404);
    assert.equal(noExiste.body.error, 'Ese reloj ya no está.');
  } finally {
    await m.parar();
  }
});
