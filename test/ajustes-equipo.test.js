import test from 'node:test';
import assert from 'node:assert/strict';
import { fluidez, rachaAnimaciones, rachaLenta, ventanaCuadros } from '../web/core/ajustes-equipo.js';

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

// Instantes de requestAnimationFrame a los cuadros por segundo dados, durante `ms`.
const instantes = (fps, ms = 1000) => Array.from({ length: Math.floor((ms * fps) / 1000) + 1 }, (_, i) => (i * 1000) / fps);

test('la fluidez sale de los cuadros y el tiempo medido', () => {
  assert.ok(Math.abs(fluidez(instantes(60)) - 60) < 0.01);
  assert.ok(Math.abs(fluidez(instantes(24)) - 24) < 0.01);
});

test('una medición muy corta o de un solo cuadro no cuenta', () => {
  assert.equal(fluidez(instantes(60, 400)), null);
  assert.equal(fluidez([0]), null);
  assert.equal(fluidez([]), null);
});

test('dos animaciones seguidas por debajo de 30 cuadros por segundo encienden', () => {
  const racha = rachaAnimaciones();
  assert.equal(racha.animacion(20), false);
  assert.equal(racha.animacion(25), true);
});

test('una animación fluida entre dos lentas reinicia la cuenta', () => {
  const racha = rachaAnimaciones();
  assert.equal(racha.animacion(20), false);
  assert.equal(racha.animacion(58), false);
  assert.equal(racha.animacion(20), false);
  assert.equal(racha.animacion(20), true);
});

test('30 cuadros por segundo justos no son lentos', () => {
  const racha = rachaAnimaciones();
  assert.equal(racha.animacion(29.9), false);
  assert.equal(racha.animacion(30), false);
  assert.equal(racha.animacion(29.9), false);
});

test('una medición sin medida ni suma ni reinicia', () => {
  const racha = rachaAnimaciones();
  assert.equal(racha.animacion(20), false);
  assert.equal(racha.animacion(fluidez(instantes(60, 300))), false);
  assert.equal(racha.animacion(20), true);
});
