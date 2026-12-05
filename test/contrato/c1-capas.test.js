// Contrato C1: módulo Capas (poner, mostrar/ocultar, recargar, quitar, validaciones y permisos).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

test('layers.set, layers.visible, layers.reload y layers.clear sobre las 4 capas', async () => {
  const m = await arrancar();
  let ev;
  try {
    const cookie = await m.entrar();
    ev = m.eventos(cookie, 'control');
    const inicio = await ev.esperar((e) => e.event === 'state');
    assert.equal(inicio.data.layers.slots.length, 4);
    assert.equal(inicio.data.layers.slots[0].n, 1);
    assert.equal(inicio.data.layers.slots[0].kind, undefined);

    const rSet = await m.accion(cookie, 'layers.set', { n: 1, kind: 'clock', data: { type: 'hora', format: '24' } });
    assert.equal(rSet.status, 200);
    assert.equal(rSet.body.result.n, 1);

    // check() marca la capa lista de forma asíncrona tras publicarla.
    const lista = await ev.esperar((e) => e.event === 'patch' && e.data?.ns === 'layers' && e.data.state?.slots?.[0]?.ready === true);
    const capa1 = lista.data.state.slots[0];
    assert.equal(capa1.kind, 'clock');
    assert.equal(capa1.visible, true);
    assert.equal(capa1.content.type, 'hora');
    assert.equal(capa1.content.format, '24');
    const uid1 = capa1.uid;

    // Ocultar conserva el mismo uid.
    assert.equal((await m.accion(cookie, 'layers.visible', { n: 1, visible: false })).status, 200);
    const oculta = await ev.esperar((e) => e.event === 'patch' && e.data?.ns === 'layers' && e.data.state?.slots?.[0]?.visible === false);
    assert.equal(oculta.data.state.slots[0].uid, uid1);

    // Recargar asigna un uid nuevo y vuelve a quedar lista.
    assert.equal((await m.accion(cookie, 'layers.reload', { n: 1 })).status, 200);
    const recargada = await ev.esperar((e) => e.event === 'patch' && e.data?.ns === 'layers' && e.data.state?.slots?.[0]?.uid > uid1 && e.data.state.slots[0].ready === true);
    assert.ok(recargada.data.state.slots[0].uid > uid1);

    // Poner versículo en capa 2 ya oculta (visible: false).
    const r2 = await m.accion(cookie, 'layers.set', {
      n: 2,
      kind: 'verses',
      data: { versionId: 'reina-valera-1909', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } },
      visible: false,
    });
    assert.equal(r2.status, 200);
    const estado2 = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado2.layers.slots[1].kind, 'verses');
    assert.equal(estado2.layers.slots[1].visible, false);

    // Quitar capa 1 la deja vacía.
    assert.equal((await m.accion(cookie, 'layers.clear', { n: 1 })).status, 200);
    const estadoFinal = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estadoFinal.layers.slots[0].n, 1);
    assert.equal(estadoFinal.layers.slots[0].kind, undefined);
  } finally {
    ev?.cerrar();
    await m.parar();
  }
});

test('validaciones y permisos de capas (Alabanza enciende/apaga, no edita)', async () => {
  const m = await arrancar();
  try {
    const cookieControl = await m.entrar({ role: 'control' });

    const fuera = await m.accion(cookieControl, 'layers.set', { n: 5, kind: 'clock', data: { type: 'hora' } });
    assert.equal(fuera.status, 400);
    assert.equal(fuera.body.error, 'Esa capa no existe: son de la 1 a la 4.');

    const noAdmitido = await m.accion(cookieControl, 'layers.set', { n: 1, kind: 'testcard', data: {} });
    assert.equal(noAdmitido.status, 400);
    assert.equal(noAdmitido.body.error, 'Eso no se puede poner en una capa.');

    const sinDatos = await m.accion(cookieControl, 'layers.set', { n: 1, kind: 'clock', data: null });
    assert.equal(sinDatos.status, 400);
    assert.equal(sinDatos.body.error, 'Falta qué poner en la capa.');

    const noExiste = await m.accion(cookieControl, 'layers.set', {
      n: 1,
      kind: 'verses',
      data: { versionId: 'no-existe', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } },
    });
    assert.equal(noExiste.status, 404);
    assert.equal(noExiste.body.error, 'Eso ya no está.');

    for (const orden of ['layers.visible', 'layers.reload', 'layers.clear']) {
      const vacia = await m.accion(cookieControl, orden, { n: 4, visible: true });
      assert.equal(vacia.status, 409, `${orden} en capa vacía debe dar 409`);
      assert.equal(vacia.body.error, 'La capa 4 está vacía.');
    }

    // Alabanza tiene projection.control (puede mostrar/ocultar), pero no layers.edit.
    assert.equal((await m.accion(cookieControl, 'layers.set', { n: 1, kind: 'clock', data: { type: 'hora' } })).status, 200);
    const cookieAlabanza = await m.entrar({ role: 'alabanza' });

    assert.equal((await m.accion(cookieAlabanza, 'layers.visible', { n: 1, visible: false })).status, 200);

    for (const [orden, datos] of [
      ['layers.set', { n: 2, kind: 'clock', data: { type: 'hora' } }],
      ['layers.reload', { n: 1 }],
      ['layers.clear', { n: 1 }],
    ]) {
      const res = await m.accion(cookieAlabanza, orden, datos);
      assert.equal(res.status, 403, `Alabanza no debe poder ${orden}`);
      assert.equal(res.body.error, 'Esta función no tiene permiso para hacer eso.');
    }
  } finally {
    await m.parar();
  }
});
