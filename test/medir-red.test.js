// El veredicto de «Probar la conexión»: sus tres niveles, sus bordes y el caso sin tiempos.
import test from 'node:test';
import assert from 'node:assert/strict';
import { veredicto } from '../web/core/medir-red.js';

const tiempos = (valor, veces = 60) => Array(veces).fill(valor);

test('sirve: sin fallos ni cortes y p95 de 150 ms o menos', () => {
  const r = veredicto({ tiempos: tiempos(40), fallos: 0, cortes: 0 });
  assert.equal(r.nivel, 'sirve');
  assert.equal(r.frase, 'Esta wifi sirve para el culto.');
  assert.equal(r.consejo, '');
});

test('el borde de 150 ms todavía sirve y 151 va lenta', () => {
  assert.equal(veredicto({ tiempos: tiempos(150) }).nivel, 'sirve');
  assert.equal(veredicto({ tiempos: tiempos(151) }).nivel, 'lenta');
});

test('lenta: p95 entre 150 y 500 ms, con su consejo', () => {
  const r = veredicto({ tiempos: tiempos(300) });
  assert.equal(r.nivel, 'lenta');
  assert.equal(r.frase, 'Esta wifi sirve, pero va lenta.');
  assert.match(r.consejo, /Acerca el enrutador/);
});

test('el borde de 500 ms va lenta y 501 no sirve', () => {
  assert.equal(veredicto({ tiempos: tiempos(500) }).nivel, 'lenta');
  assert.equal(veredicto({ tiempos: tiempos(501) }).nivel, 'no-sirve');
});

test('uno o dos fallos van lentos aunque los tiempos sean buenos; tres no sirven', () => {
  assert.equal(veredicto({ tiempos: tiempos(40), fallos: 1 }).nivel, 'lenta');
  assert.equal(veredicto({ tiempos: tiempos(40), fallos: 2 }).nivel, 'lenta');
  assert.equal(veredicto({ tiempos: tiempos(40), fallos: 3 }).nivel, 'no-sirve');
});

test('un solo corte no sirve', () => {
  const r = veredicto({ tiempos: tiempos(40), cortes: 1 });
  assert.equal(r.nivel, 'no-sirve');
  assert.equal(r.frase, 'Esta wifi no sirve para el culto.');
  assert.match(r.consejo, /perderían la conexión/);
});

test('sin ningún tiempo no sirve', () => {
  assert.equal(veredicto({ tiempos: [], fallos: 0, cortes: 0 }).nivel, 'no-sirve');
  assert.equal(veredicto({ tiempos: [], fallos: 60 }).nivel, 'no-sirve');
});

test('la mediana, la máxima y el percentil 95', () => {
  const lista = Array.from({ length: 20 }, (_, i) => (i + 1) * 10); // 10 … 200
  const r = veredicto({ tiempos: lista });
  assert.equal(r.tipica, 105);
  assert.equal(r.lenta, 200);
  assert.equal(r.p95, 190);
});

test('un pico aislado entre muchos tiempos buenos no pasa del percentil 95', () => {
  const r = veredicto({ tiempos: [...tiempos(30, 59), 900] });
  assert.equal(r.lenta, 900);
  assert.equal(r.p95, 30);
  assert.equal(r.nivel, 'sirve');
});

test('no cambia la lista que recibe', () => {
  const lista = [300, 10, 200];
  veredicto({ tiempos: lista });
  assert.deepEqual(lista, [300, 10, 200]);
});
