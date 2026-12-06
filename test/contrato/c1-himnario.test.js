// Contrato C1: módulo Himnario (catálogo, búsqueda, letra, favoritos, pista en el orden y pista.mp4).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';
import { HYMN_FACTS, hymnTitle, seedHymnal } from '../../scripts/lib/himnario-falso.mjs';

const SIN_PERMISO = 'Esta función no tiene permiso para hacer eso.';
const SKIP_P3 = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: E5, parte 3' };

function prepararHimnario() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-c1-himnario-'));
  seedHymnal(dir, { count: 10, seconds: 1 });
  return dir;
}

test('GET /api/hymns, /api/hymns/search y /api/hymns/:number: catálogo, búsqueda, letras y permisos', SKIP_P3, async () => {
  const himnario = prepararHimnario();
  const m = await arrancar({ env: { MANNA_HIMNARIO: himnario } });
  try {
    const sinSesion = await m.pedir('/api/hymns');
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const proyeccion = await m.entrar({ role: 'proyeccion' });
    for (const ruta of ['/api/hymns', '/api/hymns/search?q=1', '/api/hymns/1']) {
      const denegado = await m.pedir(ruta, { cookie: proyeccion });
      assert.equal(denegado.status, 403);
      assert.equal((await denegado.json()).error, SIN_PERMISO);
    }

    const cookie = await m.entrar();
    const estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.hymns.ready, true);
    assert.equal(estado.hymns.count, 9);
    assert.ok(estado.hymns.issues > 0);

    const rLista = await m.pedir('/api/hymns', { cookie });
    assert.equal(rLista.status, 200);
    const lista = await rLista.json();
    assert.equal(lista.hymns.length, 9);
    assert.equal(lista.hymns[0].number, 1);
    assert.equal(lista.hymns[0].title, hymnTitle(1));
    assert.equal(lista.hymns[0].lyrics, true);
    assert.equal(lista.hymns[0].slides, HYMN_FACTS.slides[1]);
    assert.equal(lista.hymns[0].instrumentalUrl, null);
    assert.equal(lista.hymns.find((h) => h.number === HYMN_FACTS.mismatched).lyrics, false);
    assert.equal(lista.hymns.find((h) => h.number === HYMN_FACTS.withoutLyrics).lyrics, false);
    assert.equal(lista.hymns.some((h) => h.number === HYMN_FACTS.withoutVideo), false);
    assert.ok(Array.isArray(lista.categories) && lista.categories.length >= 2);
    assert.equal(lista.report.total, 9);
    assert.ok(lista.report.missing.includes(HYMN_FACTS.withoutVideo));
    assert.ok(lista.report.mismatched.includes(HYMN_FACTS.mismatched));
    assert.ok(lista.report.withoutVideo.includes(HYMN_FACTS.withoutVideo));
    assert.ok(Array.isArray(lista.report.notes) && lista.report.notes.length > 0);

    // Búsqueda por número, por frase de estrofa, por coro y vacía.
    const rNum = await m.pedir('/api/hymns/search?q=1', { cookie });
    assert.equal(rNum.status, 200);
    const porNum = await rNum.json();
    assert.equal(porNum.type, 'number');
    assert.equal(porNum.results[0].number, 1);
    assert.ok(porNum.results.some((r) => r.number === 10));

    const rFrase = await m.pedir(`/api/hymns/search?q=${encodeURIComponent(HYMN_FACTS.phrase.text)}`, { cookie });
    assert.equal(rFrase.status, 200);
    const porFrase = await rFrase.json();
    assert.equal(porFrase.type, 'text');
    assert.ok(porFrase.total >= 1);
    assert.equal(porFrase.levels[0].id, 'exact');
    assert.equal(porFrase.levels[0].results[0].number, HYMN_FACTS.phrase.number);
    assert.equal(porFrase.levels[0].results[0].label, HYMN_FACTS.phrase.label);

    const rCoro = await m.pedir(`/api/hymns/search?q=${encodeURIComponent(HYMN_FACTS.chorus.text)}`, { cookie });
    assert.equal(rCoro.status, 200);
    const porCoro = await rCoro.json();
    assert.equal(porCoro.levels[0].results[0].number, HYMN_FACTS.chorus.number);
    assert.equal(porCoro.levels[0].results[0].label, HYMN_FACTS.chorus.label);

    const rVacia = await m.pedir('/api/hymns/search?q=', { cookie });
    assert.equal(rVacia.status, 200);
    const vacia = await rVacia.json();
    assert.equal(vacia.type, 'text');
    assert.equal(vacia.total, 0);

    // Detalle con letra, sin letra e inexistente.
    const rUno = await m.pedir('/api/hymns/1', { cookie });
    assert.equal(rUno.status, 200);
    const uno = await rUno.json();
    assert.equal(uno.number, 1);
    assert.equal(uno.parts.length, 3);
    assert.equal(uno.parts[0].label, 'Estrofa 1');

    const rSinLetra = await m.pedir(`/api/hymns/${HYMN_FACTS.withoutLyrics}`, { cookie });
    assert.equal(rSinLetra.status, 200);
    const sinLetra = await rSinLetra.json();
    assert.equal(sinLetra.lyrics, false);
    assert.equal(sinLetra.parts.length, 0);

    const rNoExiste = await m.pedir('/api/hymns/999', { cookie });
    assert.equal(rNoExiste.status, 404);
    assert.equal((await rNoExiste.json()).error, 'Ese himno no está en la carpeta del himnario.');
  } finally {
    await m.parar();
    fs.rmSync(himnario, { recursive: true, force: true });
  }
});

test('hymns.favorite, order.setTrack, letras sin música y pista.mp4 sin ffmpeg', SKIP_P3, async () => {
  const himnario = prepararHimnario();
  const m = await arrancar({ env: { MANNA_HIMNARIO: himnario } });
  try {
    const cookie = await m.entrar();
    const presentador = await m.entrar({ role: 'presentador' });

    // Permisos: el orador puede leer el himnario, pero no marcar favoritos ni editar el orden.
    const favDenegado = await m.accion(presentador, 'hymns.favorite', { number: 1, on: true });
    assert.equal(favDenegado.status, 403);
    assert.equal(favDenegado.body.error, SIN_PERMISO);

    const pistaDenegada = await m.accion(presentador, 'order.setTrack', { id: 'ninguno', track: 'vocal' });
    assert.equal(pistaDenegada.status, 403);
    assert.equal(pistaDenegada.body.error, SIN_PERMISO);

    // Favoritos ordenados por número y 404 en himno inexistente.
    assert.equal((await m.accion(cookie, 'hymns.favorite', { number: 9, on: true })).status, 200);
    assert.equal((await m.accion(cookie, 'hymns.favorite', { number: 2, on: true })).status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.deepEqual(estado.hymns.favorites, [2, 9]);

    assert.equal((await m.accion(cookie, 'hymns.favorite', { number: 2, on: false })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.deepEqual(estado.hymns.favorites, [9]);

    const favMal = await m.accion(cookie, 'hymns.favorite', { number: 999, on: true });
    assert.equal(favMal.status, 404);
    assert.equal(favMal.body.error, 'Ese himno no está en la carpeta del himnario.');

    // Himno en el orden y cambio de sonido con order.setTrack.
    const sec = await m.accion(cookie, 'order.addSection', { title: 'Alabanza' });
    const canto = await m.accion(cookie, 'order.add', { kind: 'song', data: { number: 1, track: 'vocal' } });
    assert.equal(canto.status, 200);
    assert.equal(canto.body.result.title, hymnTitle(1));
    assert.equal(canto.body.result.subtitle, 'N.º 1 · Cantado');

    const noEsCanto = await m.accion(cookie, 'order.setTrack', { id: sec.body.result.id, track: 'vocal' });
    assert.equal(noEsCanto.status, 400);
    assert.equal(noEsCanto.body.error, 'Eso no es un canto.');

    const vocal = await m.accion(cookie, 'order.setTrack', { id: canto.body.result.id, track: 'vocal' });
    assert.equal(vocal.status, 200);
    assert.equal(vocal.body.result.data.track, 'vocal');

    const sinFfmpeg = await m.accion(cookie, 'order.setTrack', { id: canto.body.result.id, track: 'instrumental' });
    assert.equal(sinFfmpeg.status, 409);
    assert.equal(sinFfmpeg.body.error, 'Para la pista instrumental hace falta ffmpeg en el equipo principal. Proyecta el himno cantado, o instala ffmpeg desde Ajustes.');

    // GET /api/hymns/:number/pista.mp4: 404 si no existe, 409 sin ffmpeg.
    const pistaNoExiste = await m.pedir('/api/hymns/999/pista.mp4');
    assert.equal(pistaNoExiste.status, 404);
    assert.equal((await pistaNoExiste.json()).error, 'Ese himno no está en la carpeta del himnario.');

    const pistaSinFfmpeg = await m.pedir('/api/hymns/1/pista.mp4');
    assert.equal(pistaSinFfmpeg.status, 409);
    assert.equal((await pistaSinFfmpeg.json()).error, 'Para la pista instrumental hace falta ffmpeg en el equipo principal.');

    // Letras sin música (diapositivas): proyectar portada y avanzar.
    const letras = await m.accion(cookie, 'projection.show', { kind: 'lyrics', data: { number: 1 }, step: 0 });
    assert.equal(letras.status, 200);
    assert.equal(letras.body.result.reference, 'Portada');
    assert.equal(letras.body.result.pages, HYMN_FACTS.slides[1]);

    const sig = await m.accion(cookie, 'projection.step', { delta: 1 });
    assert.equal(sig.status, 200);
    assert.equal(sig.body.result.index, 2);
  } finally {
    await m.parar();
    fs.rmSync(himnario, { recursive: true, force: true });
  }
});
