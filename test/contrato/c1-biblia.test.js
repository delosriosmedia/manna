// Contrato C1: módulo Biblia (versiones, libros, capítulos, búsqueda, citas de un texto, OCR y reescaneo).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { arrancar } from './arnes.mjs';

test('versiones iniciales, libros y capítulos (GET /api/bible/:id/books y chapter)', async () => {
  const m = await arrancar();
  try {
    const estado = await (await m.pedir('/api/state')).json();
    const versiones = estado.bible.versions;
    const rv = versiones.find((v) => v.abbr === 'RV1909');
    const prueba = versiones.find((v) => v.name === 'Versión de prueba');
    assert.ok(rv, 'debe estar la Reina-Valera 1909');
    assert.ok(prueba, 'debe estar la Versión de prueba');
    assert.equal(rv.id, 'reina-valera-1909');
    assert.equal(prueba.id, 'version-de-prueba');

    const rLibros = await m.pedir(`/api/bible/${rv.id}/books`);
    assert.equal(rLibros.status, 200);
    const { books } = await rLibros.json();
    assert.equal(books.length, 66);
    assert.equal(books[0].n, 1);
    assert.equal(books[0].name, 'Génesis');
    assert.equal(books.find((b) => b.n === 43).name, 'Juan');

    const rVersionMal = await m.pedir('/api/bible/version-inexistente/books');
    assert.equal(rVersionMal.status, 404);
    assert.equal((await rVersionMal.json()).error, 'No se encontró esa versión o pasaje.');

    const rCap = await m.pedir(`/api/bible/${prueba.id}/chapter/43/3`);
    assert.equal(rCap.status, 200);
    const cap = await rCap.json();
    assert.equal(cap.book, 43);
    assert.equal(cap.name, 'Juan');
    assert.equal(cap.chapter, 3);
    assert.equal(cap.verses.length, 1);
    assert.equal(cap.verses[0].n, 16);
    assert.match(cap.verses[0].text, /Hijo único/);

    const rCapMal = await m.pedir(`/api/bible/${rv.id}/chapter/43/999`);
    assert.equal(rCapMal.status, 404);
    assert.equal((await rCapMal.json()).error, 'No se encontró esa versión o pasaje.');
  } finally {
    await m.parar();
  }
});

test('GET /api/bible/:id/search busca citas, rangos, avisos de límite y texto por testamento', async () => {
  const m = await arrancar();
  try {
    const rCita = await m.pedir(`/api/bible/reina-valera-1909/search?q=${encodeURIComponent('Juan 3:16')}`);
    assert.equal(rCita.status, 200);
    const cita = await rCita.json();
    assert.equal(cita.type, 'ref');
    assert.equal(cita.reference, 'Juan 3:16');
    assert.equal(cita.ref.book, 43);
    assert.equal(cita.ref.chapter, 3);
    assert.equal(cita.ref.verseStart, 16);
    assert.equal(cita.ref.verseEnd, 16);

    const rRango = await m.pedir(`/api/bible/reina-valera-1909/search?q=${encodeURIComponent('Salmos 23:1-3')}`);
    assert.equal(rRango.status, 200);
    const rango = await rRango.json();
    assert.equal(rango.type, 'ref');
    assert.equal(rango.ref.book, 19);
    assert.equal(rango.ref.chapter, 23);
    assert.equal(rango.ref.verseStart, 1);
    assert.equal(rango.ref.verseEnd, 3);

    const rAviso = await m.pedir(`/api/bible/reina-valera-1909/search?q=${encodeURIComponent('Juan 3:99')}`);
    assert.equal(rAviso.status, 200);
    const aviso = await rAviso.json();
    assert.equal(aviso.type, 'text');
    assert.equal(aviso.hint, 'Juan 3 tiene 36 versículos.');

    // Sin RVR1960 instalada, la búsqueda de texto usa la versión elegida.
    const rTexto = await m.pedir(`/api/bible/version-de-prueba/search?q=${encodeURIComponent('mi pastor')}`);
    assert.equal(rTexto.status, 200);
    const texto = await rTexto.json();
    assert.equal(texto.type, 'text');
    assert.equal(texto.scope, 'all');
    assert.ok(texto.total >= 1);
    assert.equal(texto.levels[0].id, 'exact');
    assert.equal(texto.levels[0].results[0].book, 19);
    assert.equal(texto.levels[0].results[0].chapter, 23);
    assert.equal(texto.levels[0].results[0].verse, 1);

    // Filtrando al Nuevo Testamento no aparece Salmos 23:1.
    const rNt = await m.pedir(`/api/bible/version-de-prueba/search?q=${encodeURIComponent('mi pastor')}&en=nt`);
    assert.equal(rNt.status, 200);
    const nt = await rNt.json();
    assert.equal(nt.type, 'text');
    assert.equal(nt.scope, 'nt');
    assert.equal(nt.total, 0);

    const rNoExiste = await m.pedir('/api/bible/no-existe/search?q=pastor');
    assert.equal(rNoExiste.status, 404);
    assert.equal((await rNoExiste.json()).error, 'No se encontró esa versión o pasaje.');
  } finally {
    await m.parar();
  }
});

test('POST /api/bible/citas detecta citas de un bosquejo y POST /api/bible/ocr valida permisos e imagen', async () => {
  const m = await arrancar();
  try {
    const sinSesion = await m.pedir('/api/bible/citas', {
      method: 'POST',
      headers: { 'content-type': 'text/plain; charset=utf-8' },
      body: 'Juan 3:16',
    });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, 'Esta función no tiene permiso para hacer eso.');

    const cookie = await m.entrar();

    const vacio = await m.pedir('/api/bible/citas', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'text/plain; charset=utf-8' },
      body: '   \n  ',
    });
    assert.equal(vacio.status, 400);
    assert.equal((await vacio.json()).error, 'No hay texto en el que buscar citas.');

    const bosquejo = 'Bosquejo de ejemplo para la reunión.\nLeer Salmos 23:1 y después Juan 3:16.';
    const rCitas = await m.pedir('/api/bible/citas', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'text/plain; charset=utf-8' },
      body: bosquejo,
    });
    assert.equal(rCitas.status, 200);
    const citas = await rCitas.json();
    assert.equal(citas.pages, 1);
    assert.equal(citas.items.length, 2);
    assert.equal(citas.items[0].choices[0].label, 'Salmos 23:1');
    assert.equal(citas.items[1].choices[0].label, 'Juan 3:16');

    const ocrSinSesion = await m.pedir('/api/bible/ocr', {
      method: 'POST',
      headers: { 'content-type': 'application/octet-stream' },
      body: 'no-imagen',
    });
    assert.equal(ocrSinSesion.status, 401);
    assert.equal((await ocrSinSesion.json()).error, 'Esta función no tiene permiso para hacer eso.');

    const ocrMalo = await m.pedir('/api/bible/ocr', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/octet-stream' },
      body: 'esto no es una imagen',
    });
    assert.equal(ocrMalo.status, 400);
    assert.equal((await ocrMalo.json()).error, 'Eso no es la imagen de una página.');
  } finally {
    await m.parar();
  }
});

test('bible.rescan detecta una versión añadida a la carpeta y exige permiso bible.manage', async () => {
  const m = await arrancar();
  try {
    const cookieControl = await m.entrar({ role: 'control' });
    const cookieAlabanza = await m.entrar({ role: 'alabanza' });

    const denegado = await m.accion(cookieAlabanza, 'bible.rescan');
    assert.equal(denegado.status, 403);
    assert.equal(denegado.body.error, 'Esta función no tiene permiso para hacer eso.');

    const carpetaBiblias = path.join(path.dirname(m.datos), 'biblias');
    fs.writeFileSync(
      path.join(carpetaBiblias, 'Biblia Inventada.xmm'),
      '<bible><b n="Salmos"><c n="1"><v n="1">Texto inventado para probar el reescaneo.</v></c></b></bible>',
    );

    const res = await m.accion(cookieControl, 'bible.rescan');
    assert.equal(res.status, 200);

    const estado = await (await m.pedir('/api/state', { cookie: cookieControl })).json();
    const nueva = estado.bible.versions.find((v) => v.id === 'biblia-inventada');
    assert.ok(nueva, 'bible.rescan debe publicar la versión nueva');
    assert.equal(nueva.name, 'Biblia Inventada');
  } finally {
    await m.parar();
  }
});
