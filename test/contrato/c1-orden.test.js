// Contrato C1: módulo Orden del culto (órdenes guardados, elementos, secciones, pasos y proyección desde el orden).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

const salmos23 = { versionId: 'reina-valera-1909', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 2 } };
const juan316 = { versionId: 'reina-valera-1909', ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } };

test('gestión de órdenes: crear, abrir, poner en uso, renombrar, favoritos, conflictos y eliminar', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const c1 = await m.accion(cookie, 'order.create', { name: 'Culto dominical', date: '2026-12-06' });
    assert.equal(c1.status, 200);
    const id1 = c1.body.result.id;
    assert.equal(c1.body.result.name, 'Culto dominical');
    assert.equal(c1.body.result.left, 19);

    // Con nada en uso, el primer orden creado pasa a estar en uso.
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.order.active, id1);
    assert.equal(estado.orders.editing, id1);

    const duplicado = await m.accion(cookie, 'order.create', { name: 'Culto dominical' });
    assert.equal(duplicado.status, 409);
    assert.equal(duplicado.body.error, 'Ya hay otro orden «Culto dominical» de Administrador.');

    const fechaMal = await m.accion(cookie, 'order.create', { name: 'Fecha mala', date: '2026-02-30' });
    assert.equal(fechaMal.status, 400);
    assert.equal(fechaMal.body.error, 'Esa fecha no es válida.');

    const c2 = await m.accion(cookie, 'order.create', { name: 'Reunión de oración', date: '2026-12-09' });
    assert.equal(c2.status, 200);
    const id2 = c2.body.result.id;
    assert.equal(c2.body.result.left, 18);

    // Abrir otro orden solo cambia el que se edita, no el que está en uso.
    assert.equal((await m.accion(cookie, 'order.open', { id: id1 })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.orders.editing, id1);
    assert.equal(estado.order.active, id1);

    // Poner en uso cambia el orden de la cola.
    const enUso = await m.accion(cookie, 'order.use', { id: id2 });
    assert.equal(enUso.status, 200);
    assert.equal(enUso.body.result.removed, 0);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.order.active, id2);
    assert.equal(estado.orders.editing, id2);

    // Renombrar y cambiar fecha.
    assert.equal((await m.accion(cookie, 'order.renameOrder', { id: id2, name: 'Oración semanal', date: '2026-12-10' })).status, 200);
    const nombreVacio = await m.accion(cookie, 'order.renameOrder', { id: id2, name: '   ' });
    assert.equal(nombreVacio.status, 400);
    assert.equal(nombreVacio.body.error, 'Escribe un nombre para el orden.');

    // Favorito y descartar aviso de conflicto.
    assert.equal((await m.accion(cookie, 'order.favorite', { id: id2, on: true })).status, 200);
    assert.equal((await m.accion(cookie, 'order.dismissConflict', { id: 'ninguno' })).status, 200);

    estado = await (await m.pedir('/api/state', { cookie })).json();
    const o2 = estado.orders.list.find((o) => o.id === id2);
    assert.equal(o2.name, 'Oración semanal');
    assert.equal(o2.date, '2026-12-10');
    assert.equal(o2.favorite, true);

    // Eliminar un orden y comprobar 404 al intentar abrirlo.
    assert.equal((await m.accion(cookie, 'order.deleteOrder', { id: id1 })).status, 200);
    const yaNoEsta = await m.accion(cookie, 'order.open', { id: id1 });
    assert.equal(yaNoEsta.status, 404);
    assert.equal(yaNoEsta.body.error, 'Ese orden ya no está.');
  } finally {
    await m.parar();
  }
});

test('elementos del orden: añadir, varios, secciones, renombrar, mover, pasos, proyectar, quitar y vaciar', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const sec = await m.accion(cookie, 'order.addSection', { title: 'Apertura' });
    assert.equal(sec.status, 200);
    const secId = sec.body.result.id;
    assert.equal(sec.body.result.kind, 'section');
    assert.equal(sec.body.result.title, 'Apertura');

    const elem = await m.accion(cookie, 'order.add', { kind: 'verses', data: salmos23 });
    assert.equal(elem.status, 200);
    const salmosId = elem.body.result.id;
    assert.equal(elem.body.result.title, 'Salmos 23:1-2');
    assert.equal(elem.body.result.steps, 2);

    const malo = await m.accion(cookie, 'order.add', { kind: 'verses', data: { versionId: 'no-existe', ref: salmos23.ref } });
    assert.equal(malo.status, 404);
    assert.equal(malo.body.error, 'Ese contenido no existe o ya no está disponible.');

    // Añadir varios dentro de una sección existente.
    const varios = await m.accion(cookie, 'order.addMany', {
      items: [{ kind: 'verses', data: juan316 }],
      section: { id: secId },
    });
    assert.equal(varios.status, 200);
    assert.equal(varios.body.result.added, 1);

    const vacio = await m.accion(cookie, 'order.addMany', { items: [] });
    assert.equal(vacio.status, 400);
    assert.equal(vacio.body.error, 'No hay nada que añadir.');

    const secMala = await m.accion(cookie, 'order.addMany', {
      items: [{ kind: 'verses', data: juan316 }],
      section: { id: 'seccion-inexistente' },
    });
    assert.equal(secMala.status, 404);
    assert.equal(secMala.body.error, 'Esa sección ya no está en el orden.');

    // Renombrar elemento y volver al nombre original al dejarlo vacío.
    const ren = await m.accion(cookie, 'order.rename', { id: salmosId, title: 'Lectura inicial' });
    assert.equal(ren.status, 200);
    assert.equal(ren.body.result.title, 'Lectura inicial');
    assert.equal(ren.body.result.original, 'Salmos 23:1-2');

    const restaurado = await m.accion(cookie, 'order.rename', { id: salmosId, title: '' });
    assert.equal(restaurado.status, 200);
    assert.equal(restaurado.body.result.title, 'Salmos 23:1-2');
    assert.equal(restaurado.body.result.original, undefined);

    // Mover un puesto abajo y rechazar saltos mayores de 1 con delta.
    const deltaMal = await m.accion(cookie, 'order.move', { id: salmosId, delta: 2 });
    assert.equal(deltaMal.status, 400);
    assert.equal(deltaMal.body.error, 'Se sube o se baja de un puesto en un puesto.');

    assert.equal((await m.accion(cookie, 'order.move', { id: salmosId, delta: 1 })).status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.order.items.at(-1).id, salmosId);

    // GET /api/order/:id/steps devuelve los pasos resueltos y el elemento entero.
    const rPasos = await m.pedir(`/api/order/${salmosId}/steps`, { cookie });
    assert.equal(rPasos.status, 200);
    const pasos = await rPasos.json();
    assert.equal(pasos.steps.length, 2);
    assert.equal(pasos.steps[0].reference, 'Salmos 23:1');
    assert.equal(pasos.steps[1].reference, 'Salmos 23:2');
    assert.equal(pasos.whole.reference, 'Salmos 23:1-2');

    const rPasosMal = await m.pedir('/api/order/inexistente/steps', { cookie });
    assert.equal(rPasosMal.status, 404);
    assert.equal((await rPasosMal.json()).error, 'Ese elemento ya no está en el orden del culto.');

    // Proyectar una sección se rechaza; proyectar un elemento del orden permite avanzar sus pasos.
    const showSec = await m.accion(cookie, 'order.show', { id: secId });
    assert.equal(showSec.status, 400);
    assert.equal(showSec.body.error, 'Una sección no se proyecta.');

    const showItem = await m.accion(cookie, 'order.show', { id: salmosId, step: 0 });
    assert.equal(showItem.status, 200);
    assert.equal(showItem.body.result.reference, 'Salmos 23:1');
    assert.equal(showItem.body.result.source.orderId, salmosId);
    assert.equal(showItem.body.result.source.step, 0);

    const sig = await m.accion(cookie, 'projection.step', { delta: 1 });
    assert.equal(sig.status, 200);
    assert.equal(sig.body.result.reference, 'Salmos 23:2');
    assert.equal(sig.body.result.source.orderId, salmosId);
    assert.equal(sig.body.result.source.step, 1);

    // Quitar un elemento y vaciar el resto.
    assert.equal((await m.accion(cookie, 'order.remove', { id: salmosId })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.order.items.some((i) => i.id === salmosId), false);

    assert.equal((await m.accion(cookie, 'order.clear')).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.order.items.length, 0);
  } finally {
    await m.parar();
  }
});
