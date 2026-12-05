// Contrato C1: comprueba que toda orden y ruta de fase E3 en inventario.json aparece en las pruebas c1-*.test.js o en SIN_PROBAR.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DIR = path.dirname(fileURLToPath(import.meta.url));
const FASES = new Set(['E3', 'E4', 'E5', 'E6', 'E7', 'E8', 'E9', 'E10', 'despues']);

// Entradas de E3 que no se pueden probar completas sin ventana, hardware, diálogo nativo o apagar el servidor.
const SIN_PROBAR = {
  'projection.display': 'Abrir la ventana de proyección requiere segunda pantalla física y navegador (el arnés corre con MANNA_SIN_VENTANA=1).',
  'system.shutdown': 'Apaga el proceso del servidor bajo prueba; en Manna rust pide además la clave del arranque.',
  'system.restart': 'Cierra el proceso actual y relanza otro; el arnés perdería el control del proceso hijo.',
  'system.contentPick': 'Abre la ventana nativa del sistema (osascript o FolderBrowserDialog) para elegir una carpeta.',
  'system.contentOpen': 'Abre el Explorador o el Finder del sistema (inhibido por MANNA_NO_OPEN=1 en el arnés).',
  'POST /api/bible/ocr': 'El reconocimiento de texto depende de la API nativa del sistema operativo (Apple Vision o Windows.Media.Ocr).',
};

const esc = (texto) => texto.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function apareceEnPruebas(entrada, texto) {
  if (entrada.tipo === 'orden') {
    return new RegExp(`['"\`]${esc(entrada.nombre)}['"\`]`).test(texto);
  }
  const ruta = entrada.nombre.split(' ')[1];
  const patron = ruta.split('/').map((seg) => (seg.startsWith(':') ? `[^'"\`\\s/?]+` : esc(seg))).join('/');
  return new RegExp(patron).test(texto);
}

const inventario = JSON.parse(fs.readFileSync(path.join(DIR, 'inventario.json'), 'utf8'));
const textoPruebas = fs.readdirSync(DIR)
  .filter((nombre) => /^c1-.+\.test\.js$/.test(nombre) && nombre !== 'c1-cobertura.test.js')
  .sort()
  .map((nombre) => fs.readFileSync(path.join(DIR, nombre), 'utf8'))
  .join('\n');

test('inventario.json tiene forma válida y no repite órdenes ni rutas', () => {
  assert.ok(Array.isArray(inventario) && inventario.length > 0);
  const vistos = new Set();
  for (const e of inventario) {
    assert.ok(e.tipo === 'orden' || e.tipo === 'ruta', `tipo no válido: ${JSON.stringify(e)}`);
    assert.equal(typeof e.nombre, 'string');
    assert.ok(e.nombre.length > 0);
    assert.equal(typeof e.modulo, 'string');
    assert.ok(e.modulo.length > 0);
    assert.ok(e.permiso === null || typeof e.permiso === 'string', `permiso no válido en ${e.nombre}`);
    assert.ok(FASES.has(e.fase), `fase no válida en ${e.nombre}: ${e.fase}`);
    const clave = `${e.tipo}:${e.nombre}`;
    assert.equal(vistos.has(clave), false, `entrada repetida en inventario.json: ${clave}`);
    vistos.add(clave);
  }
});

test('toda orden y ruta de fase E3 aparece en algún c1-*.test.js o en SIN_PROBAR', () => {
  const e3 = inventario.filter((e) => e.fase === 'E3');
  assert.ok(e3.length > 0);
  const faltantes = [];
  for (const entrada of e3) {
    if (apareceEnPruebas(entrada, textoPruebas)) continue;
    const motivo = SIN_PROBAR[entrada.nombre];
    if (typeof motivo === 'string' && motivo.trim().length > 0) continue;
    faltantes.push(`${entrada.tipo} ${entrada.nombre}`);
  }
  assert.deepEqual(faltantes, [], `Faltan pruebas C1 de E3 (o su motivo en SIN_PROBAR): ${faltantes.join(', ')}`);
});

test('SIN_PROBAR solo incluye entradas vigentes de fase E3 con motivo', () => {
  const e3 = new Set(inventario.filter((e) => e.fase === 'E3').map((e) => e.nombre));
  for (const [nombre, motivo] of Object.entries(SIN_PROBAR)) {
    assert.ok(e3.has(nombre), `${nombre} en SIN_PROBAR no es una entrada de fase E3`);
    assert.equal(typeof motivo, 'string');
    assert.ok(motivo.trim().length > 0, `${nombre} en SIN_PROBAR no tiene motivo`);
  }
});
