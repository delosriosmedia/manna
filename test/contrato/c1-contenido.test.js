// Contrato C1: la carpeta de contenido, elegirla (system.contentPick) y abrirla (system.contentOpen) en el equipo principal.
// El arnés corre con MANNA_NO_OPEN (no abre nada) y, aquí, con MANNA_CARPETA_PRUEBA: la ruta que «elige» la persona.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { arrancar } from './arnes.mjs';

const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'manna-c1-pick-'));

test('system.contentPick devuelve la carpeta elegida, si parece de contenido y propone la «Contenido» de dentro', async () => {
  const conBiblias = tmp();
  const envuelta = tmp();
  const vacia = tmp();
  fs.mkdirSync(path.join(conBiblias, 'Biblias'));
  fs.mkdirSync(path.join(envuelta, 'Contenido', 'Himnario'), { recursive: true });
  const casos = [[conBiblias, { dir: conBiblias, looks: true }], [envuelta, { dir: path.join(envuelta, 'Contenido'), looks: true }], [vacia, { dir: vacia, looks: false }]];
  try {
    for (const [elegida, esperado] of casos) {
      const m = await arrancar({ env: { MANNA_CARPETA_PRUEBA: elegida } });
      try {
        const alabanza = await m.entrar({ role: 'alabanza' });
        const denegado = await m.accion(alabanza, 'system.contentPick');
        assert.equal(denegado.status, 403);
        assert.equal(denegado.body.error, 'Esta función no tiene permiso para hacer eso.');

        const r = await m.accion(await m.entrar(), 'system.contentPick');
        assert.equal(r.status, 200);
        assert.deepEqual(r.body.result, esperado);
      } finally {
        await m.parar();
      }
    }
  } finally {
    for (const d of [conBiblias, envuelta, vacia]) fs.rmSync(d, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
});

test('system.contentOpen: no abre nada con MANNA_NO_OPEN y avisa si la carpeta no está', async () => {
  const m = await arrancar();
  const dir = tmp();
  try {
    const cookie = await m.entrar();
    const alabanza = await m.entrar({ role: 'alabanza' });
    const denegado = await m.accion(alabanza, 'system.contentOpen');
    assert.equal(denegado.status, 403);
    assert.equal(denegado.body.error, 'Esta función no tiene permiso para hacer eso.');

    assert.equal((await m.accion(cookie, 'system.contentSet', { dir })).status, 200);
    const abre = await m.accion(cookie, 'system.contentOpen');
    assert.equal(abre.status, 200);

    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    const falta = await m.accion(cookie, 'system.contentOpen');
    assert.equal(falta.status, 404);
    assert.equal(falta.body.error, 'No se encuentra la carpeta de contenido.');
  } finally {
    await m.parar();
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
});
