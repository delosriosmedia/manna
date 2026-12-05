// Contrato C1: módulo Textos (textos normales, citas con autor, texto fijo solo en capa y validaciones).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar } from './arnes.mjs';

test('texts.save y texts.remove: crear, proyectar por pasos, editar cita y eliminar', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const creado = await m.accion(cookie, 'texts.save', {
      style: 'normal',
      text: 'Primera pantalla inventada\n\nSegunda pantalla inventada',
    });
    assert.equal(creado.status, 200);
    const id = creado.body.result.id;
    assert.equal(typeof id, 'string');

    let estado = await (await m.pedir('/api/state', { cookie })).json();
    const ficha = estado.texts.list.find((t) => t.id === id);
    assert.ok(ficha);
    assert.equal(ficha.style, 'normal');

    // Proyectar por pasos y avanzar al segundo.
    const proy = await m.accion(cookie, 'projection.show', { kind: 'text', data: { id }, step: 0 });
    assert.equal(proy.status, 200);
    assert.equal(proy.body.result.part, 1);
    assert.equal(proy.body.result.parts, 2);
    assert.equal(proy.body.result.text, 'Primera pantalla inventada');

    const sig = await m.accion(cookie, 'projection.step', { delta: 1 });
    assert.equal(sig.status, 200);
    assert.equal(sig.body.result.part, 2);
    assert.equal(sig.body.result.text, 'Segunda pantalla inventada');

    // Editar como cita con autor actualiza la lista y refresca lo que está al aire.
    const editado = await m.accion(cookie, 'texts.save', {
      id,
      style: 'quote',
      text: 'Frase inventada para la cita de prueba.',
      author: 'Autor de Prueba',
    });
    assert.equal(editado.status, 200);
    assert.equal(editado.body.result.id, id);

    estado = await (await m.pedir('/api/state', { cookie })).json();
    const cita = estado.texts.list.find((t) => t.id === id);
    assert.equal(cita.style, 'quote');
    assert.equal(cita.author, 'Autor de Prueba');
    assert.equal(estado.projection.item.author, 'Autor de Prueba');

    // Eliminar y comprobar 404 si se intenta de nuevo.
    assert.equal((await m.accion(cookie, 'texts.remove', { id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.texts.list.some((t) => t.id === id), false);

    const borrado = await m.accion(cookie, 'texts.remove', { id });
    assert.equal(borrado.status, 404);
    assert.equal(borrado.body.error, 'Ese texto ya no existe.');
  } finally {
    await m.parar();
  }
});

test('texto fijo (style: fixed): solo entra en una capa, nunca en proyección ni en el orden', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const fijo = await m.accion(cookie, 'texts.save', {
      style: 'fixed',
      text: 'Bienvenidos a la reunión de prueba',
      look: { font: 'lexend', place: 'tc', box: 'stripe' },
    });
    assert.equal(fijo.status, 200);
    const id = fijo.body.result.id;

    const proy = await m.accion(cookie, 'projection.show', { kind: 'fixed', data: { id } });
    assert.equal(proy.status, 400);
    assert.equal(proy.body.error, 'Eso va en una capa, no se proyecta solo.');

    const orden = await m.accion(cookie, 'order.add', { kind: 'fixed', data: { id } });
    assert.equal(orden.status, 404);
    assert.equal(orden.body.error, 'Ese contenido no existe o ya no está disponible.');

    const capa = await m.accion(cookie, 'layers.set', { n: 3, kind: 'fixed', data: { id } });
    assert.equal(capa.status, 200);
    const estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.layers.slots[2].content.text, 'Bienvenidos a la reunión de prueba');
    assert.equal(estado.layers.slots[2].content.look.font, 'lexend');
  } finally {
    await m.parar();
  }
});

test('validaciones de texts.save (vacío, demasiado largo, estilo y edición inexistente)', async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();

    const vacio = await m.accion(cookie, 'texts.save', { style: 'normal', text: '   ' });
    assert.equal(vacio.status, 400);
    assert.equal(vacio.body.error, 'Escribe el texto que quieres proyectar.');

    const largo = await m.accion(cookie, 'texts.save', { style: 'normal', text: 'a'.repeat(4001) });
    assert.equal(largo.status, 400);
    assert.equal(largo.body.error, 'El texto es demasiado largo (4000 letras como mucho). Pártelo en dos.');

    const estiloMal = await m.accion(cookie, 'texts.save', { style: 'inventado', text: 'Hola' });
    assert.equal(estiloMal.status, 400);
    assert.equal(estiloMal.body.error, 'Elige si es un texto, una cita o un texto fijo.');

    const noExiste = await m.accion(cookie, 'texts.save', { id: 'inexistente', style: 'normal', text: 'Hola' });
    assert.equal(noExiste.status, 404);
    assert.equal(noExiste.body.error, 'Ese texto ya no existe.');
  } finally {
    await m.parar();
  }
});
