// La espera entre reintentos del tiempo real (sección 8, punto 1, de docs/plan-escritorio-rust.md): crece hasta 2 s y
// lleva azar, para que treinta celulares no vuelvan a la vez cuando se reinicia el enrutador.
import test from 'node:test';
import assert from 'node:assert/strict';
import { esperaReconexion, direccionesCandidatas } from '../web/core/api.js';

test('crece de 250 ms a 2 s, con tope', () => {
  assert.deepEqual([0, 1, 2, 3, 4, 50].map((i) => esperaReconexion(i, () => 0.5)), [250, 500, 1000, 2000, 2000, 2000]);
});

test('el azar la mueve entre 0,75 y 1,25 veces', () => {
  assert.equal(esperaReconexion(3, () => 0), 1500);
  assert.equal(esperaReconexion(3, () => 1), 2500);
  const veces = new Set(Array.from({ length: 50 }, () => esperaReconexion(0)));
  assert.ok(veces.size > 10, 'sin azar, todos reintentarían a la vez');
});

test('direccionesCandidatas quita el origen actual, no repite y deja el nombre al final', () => {
  const system = {
    addresses: ['http://192.168.1.8', 'http://192.168.1.9', 'http://192.168.1.9', 'http://manna.local'],
    nameUrl: 'http://manna.local',
  };
  assert.deepEqual(direccionesCandidatas(system, 'http://192.168.1.8'), ['http://192.168.1.9', 'http://manna.local']);
  assert.deepEqual(
    direccionesCandidatas({ addresses: ['http://192.168.1.8', 'http://192.168.1.9'], nameUrl: 'http://manna.local' }, 'http://192.168.1.8'),
    ['http://192.168.1.9', 'http://manna.local'],
  );
  assert.deepEqual(
    direccionesCandidatas({ addresses: ['http://192.168.1.8'], nameUrl: 'http://manna.local' }, 'http://manna.local'),
    ['http://192.168.1.8'],
  );
  assert.deepEqual(direccionesCandidatas(null, 'http://192.168.1.8'), []);
  assert.deepEqual(direccionesCandidatas(undefined, 'http://192.168.1.8'), []);
});
