// Contrato C1: programas del equipo principal y espacio en disco (tools.scan, tools.install, system.clean y GET /api/system/disk).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';
import { makePng } from '../../scripts/lib/png.mjs';

const SIN_PERMISO = 'Esta función no tiene permiso para hacer eso.';
const SKIP_P2 = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: E5, parte 2' };
const SKIP_P4 = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: E5, parte 4' };

test('tools.scan y tools.install: estado inicial, permisos, reescaneo y programa no instalable', SKIP_P2, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const alabanza = await m.entrar({ role: 'alabanza' });

    const estadoInicial = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estadoInicial.tools.checked, true);
    assert.ok(Array.isArray(estadoInicial.tools.list));
    assert.ok(estadoInicial.tools.pending >= 1);
    for (const id of ['ffmpeg', 'yt-dlp', 'node']) {
      const prog = estadoInicial.tools.list.find((t) => t.id === id);
      assert.ok(prog, `debe listar ${id}`);
      assert.equal(prog.found, false);
    }

    // Solo el administrador puede reescanear o instalar programas.
    const scanDenegado = await m.accion(alabanza, 'tools.scan');
    assert.equal(scanDenegado.status, 403);
    assert.equal(scanDenegado.body.error, SIN_PERMISO);

    const instDenegado = await m.accion(alabanza, 'tools.install', { id: 'yt-dlp' });
    assert.equal(instDenegado.status, 403);
    assert.equal(instDenegado.body.error, SIN_PERMISO);

    // Un programa fuera del catálogo o sin descarga automática responde 400.
    const instMalo = await m.accion(cookie, 'tools.install', { id: 'programa-inexistente' });
    assert.equal(instMalo.status, 400);
    assert.equal(instMalo.body.error, 'Ese programa no se puede instalar automáticamente en este equipo. Sigue los pasos para instalarlo a mano.');

    // En Unix se puede dejar un guion ejecutable en herramientas/ para comprobar que tools.scan lo detecta.
    if (process.platform !== 'win32') {
      const dir = path.join(m.datos, 'herramientas');
      fs.mkdirSync(dir, { recursive: true });
      fs.writeFileSync(path.join(dir, 'yt-dlp'), '#!/usr/bin/env node\nconsole.log("2099.01.01");\n', { mode: 0o755 });
    }

    const rescan = await m.accion(cookie, 'tools.scan');
    assert.equal(rescan.status, 200);

    const estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.tools.checked, true);
    if (process.platform !== 'win32') {
      const ytdlp = estado.tools.list.find((t) => t.id === 'yt-dlp');
      assert.equal(ytdlp.found, true);
      assert.equal(ytdlp.version, '2099.01.01');
      assert.equal(ytdlp.detail, 'Instalado por Manna');
    }
  } finally {
    await m.parar();
  }
});

test('GET /api/system/disk y system.clean: permisos, grupos y validaciones', SKIP_P2, async () => {
  const m = await arrancar();
  try {
    const sinSesion = await m.pedir('/api/system/disk');
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const alabanza = await m.entrar({ role: 'alabanza' });
    const discoDenegado = await m.pedir('/api/system/disk', { cookie: alabanza });
    assert.equal(discoDenegado.status, 403);
    assert.equal((await discoDenegado.json()).error, SIN_PERMISO);

    const limpiarDenegado = await m.accion(alabanza, 'system.clean', { group: 'images' });
    assert.equal(limpiarDenegado.status, 403);
    assert.equal(limpiarDenegado.body.error, SIN_PERMISO);

    const cookie = await m.entrar();
    const rDisco = await m.pedir('/api/system/disk', { cookie });
    assert.equal(rDisco.status, 200);
    const disco = await rDisco.json();
    assert.ok(Array.isArray(disco.groups));
    for (const id of ['youtube', 'clips', 'copies', 'images', 'slides', 'pages']) {
      const g = disco.groups.find((x) => x.id === id);
      assert.ok(g, `falta el grupo ${id} en /api/system/disk`);
      assert.equal(typeof g.bytes, 'number');
    }
    assert.equal(typeof disco.total, 'number');

    const grupoMalo = await m.accion(cookie, 'system.clean', { group: 'inventado' });
    assert.equal(grupoMalo.status, 400);
    assert.equal(grupoMalo.body.error, 'Elige qué borrar: YouTube, videos y audios, imágenes, presentaciones o páginas web.');

    const vacio = await m.accion(cookie, 'system.clean', { group: 'images' });
    assert.equal(vacio.status, 200);
    assert.equal(vacio.body.result.removed, 0);
    assert.equal(vacio.body.result.failed, 0);
    assert.equal(vacio.body.result.freed, 0);
  } finally {
    await m.parar();
  }
});

test('system.clean borra imágenes subidas y libera espacio medido en GET /api/system/disk', SKIP_P4, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const subida = await m.pedir('/api/media/images?name=Cartel', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: makePng(32, 24),
    });
    assert.equal(subida.status, 200);

    const antes = await (await m.pedir('/api/system/disk', { cookie })).json();
    const imgAntes = antes.groups.find((g) => g.id === 'images');
    assert.ok(imgAntes.bytes > 0);

    const limpiado = await m.accion(cookie, 'system.clean', { group: 'images' });
    assert.equal(limpiado.status, 200);
    assert.equal(limpiado.body.result.removed, 1);
    assert.equal(limpiado.body.result.failed, 0);
    assert.ok(limpiado.body.result.freed > 0);

    const despues = await (await m.pedir('/api/system/disk', { cookie })).json();
    assert.equal(despues.groups.find((g) => g.id === 'images').bytes, 0);

    const estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.media.images.length, 0);
  } finally {
    await m.parar();
  }
});
