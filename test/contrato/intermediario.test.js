// El intermediario del banco de red (scripts/lib/intermediario.mjs), probado contra un servidor de eco.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import net from 'node:net';
import { intermediario } from '../../scripts/lib/intermediario.mjs';
import { sleep } from '../../scripts/lib/chrome.mjs';

// Espera a que se cumpla, con tope: una espera fija se quedaba corta con el equipo cargado (el contrato completo, 2026-12-05).
const esperar = async (cumple, ms = 3000) => { for (const fin = Date.now() + ms; !cumple() && Date.now() < fin;) await sleep(10); };

// Un servidor que devuelve lo que recibe.
const eco = () => new Promise((ok) => {
  const s = net.createServer((c) => c.pipe(c));
  s.listen(0, '127.0.0.1', () => ok(s));
});

// Un cliente que junta lo recibido y cuenta si se cerró.
async function cliente(url) {
  const { port, hostname } = new URL(url);
  const c = net.connect(Number(port), hostname);
  const r = { texto: '', cerrado: false, c };
  c.setEncoding('utf8');
  c.on('data', (t) => { r.texto += t; });
  c.on('close', () => { r.cerrado = true; });
  await new Promise((ok, mal) => { c.once('connect', ok); c.once('error', mal); });
  c.on('error', () => {});
  return r;
}

async function banco(prueba) {
  const servidor = await eco();
  const p = await intermediario({ destino: { host: '127.0.0.1', puerto: servidor.address().port } });
  try { await prueba(p, servidor); } finally { await p.cerrar(); servidor.close(); }
}

test('pasa los datos en los dos sentidos', () => banco(async (p) => {
  const c = await cliente(p.url);
  c.c.write('hola');
  await esperar(() => c.texto === 'hola');
  assert.equal(c.texto, 'hola');
  c.c.destroy();
}));

test('demorar suma ms a cada trozo', () => banco(async (p) => {
  p.demorar(150);
  const c = await cliente(p.url);
  const t0 = Date.now();
  c.c.write('x');
  while (!c.texto && Date.now() - t0 < 3000) await sleep(10);
  assert.equal(c.texto, 'x');
  assert.ok(Date.now() - t0 >= 280, `ida y vuelta de ${Date.now() - t0} ms: debía sumar dos demoras de 150`);
  c.c.destroy();
}));

test('congelar retiene sin cerrar y descongelar entrega en orden', () => banco(async (p) => {
  const c = await cliente(p.url);
  p.congelar();
  c.c.write('uno');
  c.c.write('dos');
  await sleep(300);
  assert.equal(c.texto, '');
  assert.equal(c.cerrado, false);
  p.descongelar();
  await esperar(() => c.texto === 'unodos');
  assert.equal(c.texto, 'unodos');
  c.c.destroy();
}));

test('congelar solo la vuelta deja llegar al servidor pero no a la pantalla', () => banco(async (p) => {
  const recibido = [];
  const c = await cliente(p.url);
  p.congelar(['vuelta']);
  c.c.write('orden');
  await sleep(200);
  assert.equal(c.texto, '', 'la respuesta no debía llegar');
  recibido.push(p.conexiones);
  p.descongelar();
  await esperar(() => c.texto === 'orden');
  assert.equal(c.texto, 'orden');
  assert.deepEqual(recibido, [1]);
  c.c.destroy();
}));

test('cortar cierra todas las conexiones, y se puede volver a conectar', () => banco(async (p) => {
  const a = await cliente(p.url);
  const b = await cliente(p.url);
  await esperar(() => p.conexiones === 2); // que el intermediario los haya aceptado
  p.cortar();
  await esperar(() => a.cerrado && b.cerrado && p.conexiones === 0);
  assert.ok(a.cerrado && b.cerrado);
  assert.equal(p.conexiones, 0);
  const c = await cliente(p.url);
  c.c.write('otra vez');
  await esperar(() => c.texto === 'otra vez');
  assert.equal(c.texto, 'otra vez');
  c.c.destroy();
}));

test('perder demora al azar sin tirar ni desordenar nada', () => banco(async (p) => {
  p.perder(50, 80);
  const c = await cliente(p.url);
  const trozos = Array.from({ length: 40 }, (_, i) => `[${i}]`);
  for (const t of trozos) { c.c.write(t); await sleep(2); }
  const hasta = Date.now() + 5000;
  while (c.texto.length < trozos.join('').length && Date.now() < hasta) await sleep(20);
  assert.equal(c.texto, trozos.join(''));
  c.c.destroy();
}));

test('escuchar pasa a otro puerto y apuntar cambia el destino', () => banco(async (p) => {
  const viejo = p.url;
  const a = await cliente(viejo);
  const nuevo = await p.escuchar();
  assert.notEqual(nuevo, viejo);
  await esperar(() => a.cerrado);
  assert.ok(a.cerrado, 'lo abierto en la dirección vieja se cierra');
  await assert.rejects(cliente(viejo));
  const otro = await eco();
  try {
    p.apuntar({ host: '127.0.0.1', puerto: otro.address().port });
    const c = await cliente(nuevo);
    c.c.write('ping');
    await esperar(() => c.texto === 'ping');
    assert.equal(c.texto, 'ping');
    c.c.destroy();
  } finally { otro.close(); }
}));

test('un cierre ordenado llega después de lo que estaba retenido', () => banco(async (p, servidor) => {
  const recibido = [];
  servidor.removeAllListeners('connection');
  servidor.on('connection', (c) => { c.on('data', (t) => recibido.push(String(t))); c.on('end', () => recibido.push('FIN')); });
  const c = await cliente(p.url);
  p.congelar(['ida']);
  c.c.end('pedido'); // se manda y se cierra con la red dormida
  await sleep(200);
  assert.deepEqual(recibido, []);
  p.descongelar();
  await esperar(() => recibido.length === 2);
  assert.deepEqual(recibido, ['pedido', 'FIN']);
}));
