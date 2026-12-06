import test from 'node:test';
import assert from 'node:assert/strict';
import { rachaLenta, ventanaCuadros } from '../web/core/ajustes-equipo.js';

// Una muestra por segundo, a 30 cuadros por segundo, con los perdidos que se indiquen por segundo.
function medir(perdidosPorSegundo, { segundos = 11, porSegundo = 30 } = {}) {
  const ventana = ventanaCuadros();
  let ultimo;
  for (let s = 0; s <= segundos; s++) ultimo = ventana.muestra({ t: s * 1000, total: s * porSegundo, perdidos: Math.round(s * perdidosPorSegundo) });
  return ultimo;
}

test('menos del 2 % de cuadros perdidos no ajusta nada', () => {
  const r = medir(0.5); // 1,67 %
  assert.equal(r.decide, true);
  assert.equal(r.ajusta, false);
});

test('más del 2 % durante 10 s ajusta', () => {
  const r = medir(0.9); // 3 %
  assert.equal(r.ajusta, true);
  assert.ok(r.porcentaje > 2);
});

test('antes de cumplirse los 10 s no decide', () => {
  const ventana = ventanaCuadros();
  let r;
  for (let s = 0; s <= 9; s++) r = ventana.muestra({ t: s * 1000, total: s * 30, perdidos: s * 3 });
  assert.equal(r.decide, false);
  assert.equal(r.ajusta, false);
});

test('con menos de 60 cuadros en la ventana no decide', () => {
  const r = medir(0.5, { porSegundo: 5 }); // 50 cuadros en 10 s
  assert.equal(r.decide, false);
  assert.equal(r.ajusta, false);
});

test('un video nuevo (contadores a cero) reinicia la ventana', () => {
  const ventana = ventanaCuadros();
  for (let s = 0; s <= 10; s++) ventana.muestra({ t: s * 1000, total: s * 30, perdidos: s * 5 });
  const r = ventana.muestra({ t: 11000, total: 10, perdidos: 0 });
  assert.equal(r.decide, false);
});

test('4 cuadros sueltos en 10 s (1,1 %), como en el PC de Leidy, no ajustan', () => {
  const ventana = ventanaCuadros();
  let r;
  for (let s = 0; s <= 10; s++) r = ventana.muestra({ t: s * 1000, total: s * 35, perdidos: (s >= 4 ? 2 : 0) + (s >= 8 ? 2 : 0) });
  assert.equal(r.decide, true);
  assert.equal(r.ajusta, false);
});

test('9 cuadros lentos seguidos no bastan', () => {
  const racha = rachaLenta();
  for (let i = 0; i < 9; i++) assert.equal(racha.cuadro(50), false);
});

test('10 cuadros lentos seguidos sí', () => {
  const racha = rachaLenta();
  const resultados = Array.from({ length: 10 }, () => racha.cuadro(50));
  assert.equal(resultados.at(-1), true);
  assert.equal(resultados.slice(0, 9).includes(true), false);
});

test('un cuadro normal en medio reinicia la racha', () => {
  const racha = rachaLenta();
  for (let i = 0; i < 9; i++) racha.cuadro(50);
  assert.equal(racha.cuadro(16), false);
  for (let i = 0; i < 9; i++) assert.equal(racha.cuadro(50), false);
  assert.equal(racha.cuadro(50), true);
});
