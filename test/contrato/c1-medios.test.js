// Contrato C1: módulo Medios (imágenes, categorías, orden, videos y audios, subtítulos y YouTube).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';
import { makePng } from '../../scripts/lib/png.mjs';

const SIN_PERMISO = 'Esta función no tiene permiso para hacer eso.';
const SKIP_P4 = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: E5, parte 4' };
const SKIP_P5 = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: E5, parte 5' };
const SKIP_P6 = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: E5, parte 6' };

// Cabecera JPEG mínima (SOI + SOF0 de 16 × 16 + EOI) para probar las rutas de miniatura sin dependencias.
const JPG_MINIMO = Buffer.from([
  0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x10, 0x00, 0x10, 0x01, 0x01, 0x11, 0x00, 0xff, 0xd9,
]);

test('imágenes: subir, miniatura, renombrar, ajuste, permisos y quitar', SKIP_P4, async () => {
  const m = await arrancar();
  try {
    const sinSesion = await m.pedir('/api/media/images?name=Sin+sesion', {
      method: 'POST',
      headers: { 'content-type': 'image/png' },
      body: makePng(16, 16),
    });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const presentador = await m.entrar({ role: 'presentador' });
    const imgDenegada = await m.pedir('/api/media/images?name=Denegada', {
      method: 'POST',
      cookie: presentador,
      headers: { 'content-type': 'image/png' },
      body: makePng(16, 16),
    });
    assert.equal(imgDenegada.status, 403);
    assert.equal((await imgDenegada.json()).error, SIN_PERMISO);

    assert.equal((await m.accion(presentador, 'media.rename', { id: 'x', name: 'A' })).status, 403);
    assert.equal((await m.accion(presentador, 'media.fit', { id: 'x', fit: 'cover' })).status, 403);
    assert.equal((await m.accion(presentador, 'media.remove', { id: 'x' })).status, 403);

    const cookie = await m.entrar();

    // Validación de tipo declarado y de contenido real.
    const tipoMal = await m.pedir('/api/media/images?name=Malo', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'text/plain' },
      body: 'texto',
    });
    assert.equal(tipoMal.status, 415);
    assert.equal((await tipoMal.json()).error, 'Usa una imagen JPG, PNG, WebP o GIF.');

    const falsa = await m.pedir('/api/media/images?name=Falsa', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: 'esto no es un png',
    });
    assert.equal(falsa.status, 415);
    assert.equal((await falsa.json()).error, 'Ese archivo no es una imagen que Manna pueda mostrar. Usa JPG, PNG, WebP o GIF.');

    // Subir PNG real, comprobar respuesta y que el archivo se sirve.
    const rSubida = await m.pedir('/api/media/images?name=Anuncio+domingo', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: makePng(32, 24),
    });
    assert.equal(rSubida.status, 200);
    const img = await rSubida.json();
    assert.equal(img.name, 'Anuncio domingo');
    assert.equal(img.width, 32);
    assert.equal(img.height, 24);
    assert.equal(img.fit, 'contain');
    assert.equal(img.thumb, null);
    assert.equal((await m.pedir(img.url)).status, 200);

    // Miniatura: rechaza PNG y acepta JPG.
    const thumbMal = await m.pedir(`/api/media/images/${img.id}/thumb`, {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/png' },
      body: makePng(16, 16),
    });
    assert.equal(thumbMal.status, 415);
    assert.equal((await thumbMal.json()).error, 'La miniatura debe ser un JPG.');

    const thumbOk = await m.pedir(`/api/media/images/${img.id}/thumb`, {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/jpeg' },
      body: JPG_MINIMO,
    });
    assert.equal(thumbOk.status, 200);
    const conThumb = await thumbOk.json();
    assert.ok(conThumb.thumb && conThumb.thumb.endsWith('.mini.jpg'));

    // Renombrar y ajustar encuadre.
    const nombreVacio = await m.accion(cookie, 'media.rename', { id: img.id, name: '   ' });
    assert.equal(nombreVacio.status, 400);
    assert.equal(nombreVacio.body.error, 'Escribe un nombre.');

    assert.equal((await m.accion(cookie, 'media.rename', { id: img.id, name: 'Cartel principal' })).status, 200);

    const fitMal = await m.accion(cookie, 'media.fit', { id: img.id, fit: 'estirar' });
    assert.equal(fitMal.status, 400);
    assert.equal(fitMal.body.error, 'Ajuste no válido.');

    assert.equal((await m.accion(cookie, 'media.fit', { id: img.id, fit: 'cover', x: 0.3, y: 0.7 })).status, 200);

    let estado = await (await m.pedir('/api/state', { cookie })).json();
    const ficha = estado.media.images.find((i) => i.id === img.id);
    assert.equal(ficha.name, 'Cartel principal');
    assert.equal(ficha.fit, 'cover');
    assert.equal(ficha.x, 0.3);
    assert.equal(ficha.y, 0.7);

    // Quitar y comprobar 404 si se intenta otra vez.
    assert.equal((await m.accion(cookie, 'media.remove', { id: img.id })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.media.images.some((i) => i.id === img.id), false);

    const yaNo = await m.accion(cookie, 'media.remove', { id: img.id });
    assert.equal(yaNo.status, 404);
    assert.equal(yaNo.body.error, 'Esa imagen ya no está en la biblioteca.');
  } finally {
    await m.parar();
  }
});

test('categorías y orden de medios: crear, renombrar, mover, ordenar y quitar', SKIP_P4, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const presentador = await m.entrar({ role: 'presentador' });
    assert.equal((await m.accion(presentador, 'media.categoryAdd', { name: 'Sin permiso' })).status, 403);

    const subir = async (name) => {
      const r = await m.pedir(`/api/media/images?name=${encodeURIComponent(name)}`, {
        method: 'POST',
        cookie,
        headers: { 'content-type': 'image/png' },
        body: makePng(20, 20),
      });
      return (await r.json()).id;
    };
    const img1 = await subir('Primera');
    const img2 = await subir('Segunda');

    const catVacia = await m.accion(cookie, 'media.categoryAdd', { name: '   ' });
    assert.equal(catVacia.status, 400);
    assert.equal(catVacia.body.error, 'Escribe un nombre para la categoría.');

    const c1 = await m.accion(cookie, 'media.categoryAdd', { name: 'Anuncios' });
    assert.equal(c1.status, 200);
    const cat1 = c1.body.result.id;

    const duplicada = await m.accion(cookie, 'media.categoryAdd', { name: 'anuncios' });
    assert.equal(duplicada.status, 409);
    assert.equal(duplicada.body.error, 'Ya hay una categoría «anuncios».');

    const c2 = await m.accion(cookie, 'media.categoryAdd', { name: 'Fondos' });
    assert.equal(c2.status, 200);
    const cat2 = c2.body.result.id;

    assert.equal((await m.accion(cookie, 'media.categoryRename', { id: cat2, name: 'Banners' })).status, 200);
    const renMal = await m.accion(cookie, 'media.categoryRename', { id: 'no-existe', name: 'X' });
    assert.equal(renMal.status, 404);
    assert.equal(renMal.body.error, 'Esa categoría ya no existe.');

    // Ordenar categorías.
    const ordCatMal = await m.accion(cookie, 'media.categoryOrder', { ids: [cat1] });
    assert.equal(ordCatMal.status, 400);
    assert.equal(ordCatMal.body.error, 'Ese orden no tiene todas las categorías.');

    assert.equal((await m.accion(cookie, 'media.categoryOrder', { ids: [cat2, cat1] })).status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.deepEqual(estado.media.categories.map((c) => c.id), [cat2, cat1]);
    assert.equal(estado.media.categories[0].name, 'Banners');

    // Ordenar elementos en Principal y luego dentro de una categoría.
    const ordVacio = await m.accion(cookie, 'media.order', { items: [] });
    assert.equal(ordVacio.status, 400);
    assert.equal(ordVacio.body.error, 'Ese orden no es válido.');

    assert.equal((await m.accion(cookie, 'media.order', { items: [img2, img1] })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.deepEqual(estado.media.mainOrder, [img2, img1]);

    const moverMal = await m.accion(cookie, 'media.categoryMove', { item: 'no-existe', to: cat1 });
    assert.equal(moverMal.status, 404);
    assert.equal(moverMal.body.error, 'Eso ya no está en la biblioteca.');

    assert.equal((await m.accion(cookie, 'media.categoryMove', { item: img1, to: cat1 })).status, 200);
    assert.equal((await m.accion(cookie, 'media.categoryMove', { item: img2, to: cat1 })).status, 200);

    const ordEnPrincipal = await m.accion(cookie, 'media.order', { items: [img1] });
    assert.equal(ordEnPrincipal.status, 409);
    assert.equal(ordEnPrincipal.body.error, 'Algo de eso ya está en una categoría.');

    const ordEnOtra = await m.accion(cookie, 'media.order', { category: cat2, items: [img1] });
    assert.equal(ordEnOtra.status, 409);
    assert.equal(ordEnOtra.body.error, 'Algo de eso ya no está en esa categoría.');

    assert.equal((await m.accion(cookie, 'media.order', { category: cat1, items: [img2, img1] })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.deepEqual(estado.media.categories.find((c) => c.id === cat1).items, [img2, img1]);

    // Sacar un elemento al principal y borrar la categoría.
    assert.equal((await m.accion(cookie, 'media.categoryMove', { item: img1, to: '' })).status, 200);
    assert.equal((await m.accion(cookie, 'media.categoryRemove', { id: cat1 })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.media.categories.some((c) => c.id === cat1), false);

    const borrada = await m.accion(cookie, 'media.categoryRemove', { id: cat1 });
    assert.equal(borrada.status, 404);
    assert.equal(borrada.body.error, 'Esa categoría ya no existe.');
  } finally {
    await m.parar();
  }
});

test('videos y audios sin ffmpeg: subir, miniatura, subtítulos, original y reintentar', SKIP_P5, async () => {
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const presentador = await m.entrar({ role: 'presentador' });

    const clipDenegado = await m.pedir('/api/media/clips?ext=.mp4&name=Denegado', {
      method: 'POST',
      cookie: presentador,
      body: 'datos-mp4',
    });
    assert.equal(clipDenegado.status, 403);
    assert.equal((await clipDenegado.json()).error, SIN_PERMISO);

    const extMala = await m.pedir('/api/media/clips?ext=.txt&name=Texto', {
      method: 'POST',
      cookie,
      body: 'no es video',
    });
    assert.equal(extMala.status, 415);
    assert.equal((await extMala.json()).error, 'Manna no reconoce ese tipo de archivo. Sube un video (MP4, MOV, AVI…) o un audio (MP3, M4A, WAV…).');

    // Sin ffmpeg, Manna acepta MP4 y MP3 como listos por extensión y marca MKV como needs-ffmpeg.
    const rVideo = await m.pedir('/api/media/clips?ext=.mp4&name=Video+de+prueba&duration=12', {
      method: 'POST',
      cookie,
      body: 'datos-mp4-de-prueba',
    });
    assert.equal(rVideo.status, 200);
    const video = await rVideo.json();
    assert.equal(video.kind, 'video');
    assert.equal(video.name, 'Video de prueba');
    assert.equal(video.status, 'ready');
    assert.equal(video.duration, 12);
    assert.equal(video.usable, true);

    const rAudio = await m.pedir('/api/media/clips?ext=.mp3&name=Audio+de+prueba', {
      method: 'POST',
      cookie,
      body: 'datos-mp3-de-prueba',
    });
    assert.equal(rAudio.status, 200);
    const audio = await rAudio.json();
    assert.equal(audio.kind, 'audio');
    assert.equal(audio.status, 'ready');

    const rMkv = await m.pedir('/api/media/clips?ext=.mkv&name=Video+MKV', {
      method: 'POST',
      cookie,
      body: 'datos-mkv-de-prueba',
    });
    assert.equal(rMkv.status, 200);
    const mkv = await rMkv.json();
    assert.equal(mkv.status, 'needs-ffmpeg');
    assert.equal(mkv.error, 'Este formato hay que convertirlo, y para eso hace falta ffmpeg en el equipo principal.');
    assert.equal(mkv.usable, false);

    // Miniatura de video (sin ffmpeg se acepta la que envía quien sube).
    const thumbMal = await m.pedir(`/api/media/clips/${video.id}/thumb`, {
      method: 'POST',
      cookie,
      body: makePng(16, 16),
    });
    assert.equal(thumbMal.status, 415);
    assert.equal((await thumbMal.json()).error, 'La miniatura debe ser un JPG.');

    const thumbOk = await m.pedir(`/api/media/clips/${video.id}/thumb`, {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'image/jpeg' },
      body: JPG_MINIMO,
    });
    assert.equal(thumbOk.status, 200);
    assert.ok((await thumbOk.json()).poster.startsWith('/media/miniaturas/'));

    // Subtítulos: solo para videos, en .srt o .vtt, y quitarlos con media.subtitlesRemove.
    const subAudio = await m.pedir(`/api/media/clips/${audio.id}/subtitles`, {
      method: 'POST',
      cookie,
      body: '1\n00:00:01,000 --> 00:00:02,000\nHola\n',
    });
    assert.equal(subAudio.status, 400);
    assert.equal((await subAudio.json()).error, 'Los subtítulos son para los videos.');

    const subMal = await m.pedir(`/api/media/clips/${video.id}/subtitles`, {
      method: 'POST',
      cookie,
      body: 'esto no tiene marcas de tiempo',
    });
    assert.equal(subMal.status, 415);
    assert.equal((await subMal.json()).error, 'Ese archivo no tiene subtítulos que Manna entienda. Usa un archivo .srt o .vtt.');

    const subOk = await m.pedir(`/api/media/clips/${video.id}/subtitles`, {
      method: 'POST',
      cookie,
      body: '1\n00:00:01,000 --> 00:00:03,000\nTexto de subtítulo\n',
    });
    assert.equal(subOk.status, 200);
    assert.equal((await subOk.json()).subtitles, true);

    assert.equal((await m.accion(presentador, 'media.subtitlesRemove', { id: video.id })).status, 403);
    assert.equal((await m.accion(cookie, 'media.subtitlesRemove', { id: video.id })).status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.media.videos.find((v) => v.id === video.id).subtitles, false);

    // POST /api/media/clips/:id/original: el equipo principal informa si reproduce el original y proyección manda.
    const origControl = await m.pedir(`/api/media/clips/${mkv.id}/original`, {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ ok: true, by: 'control' }),
    });
    assert.equal(origControl.status, 200);
    const trasControl = await origControl.json();
    assert.equal(trasControl.original.playable, true);
    assert.equal(trasControl.original.by, 'control');
    assert.equal(trasControl.usable, true);

    const origProy = await m.pedir(`/api/media/clips/${mkv.id}/original`, {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ ok: false, by: 'proyeccion' }),
    });
    assert.equal(origProy.status, 200);
    const trasProy = await origProy.json();
    assert.equal(trasProy.original.playable, false);
    assert.equal(trasProy.original.by, 'proyeccion');

    // Control ya no puede pisar lo que informó la pantalla de proyección.
    const origIgnorado = await m.pedir(`/api/media/clips/${mkv.id}/original`, {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ ok: true, by: 'control' }),
    });
    assert.equal(origIgnorado.status, 200);
    assert.equal((await origIgnorado.json()).original.playable, false);

    // media.retry: exige permiso, responde 404 si no existe y 200 sobre un clip pendiente de ffmpeg.
    assert.equal((await m.accion(presentador, 'media.retry', { id: mkv.id })).status, 403);
    const retryNoExiste = await m.accion(cookie, 'media.retry', { id: 'no-existe' });
    assert.equal(retryNoExiste.status, 404);
    assert.equal(retryNoExiste.body.error, 'Ese archivo ya no está en la biblioteca.');

    assert.equal((await m.accion(cookie, 'media.retry', { id: mkv.id })).status, 200);
  } finally {
    await m.parar();
  }
});

test('YouTube: detectar enlaces y respuestas de media.youtube y media.youtubeMany sin yt-dlp', SKIP_P6, async () => {
  const m = await arrancar();
  try {
    const sinSesion = await m.pedir('/api/media/youtube/enlaces', {
      method: 'POST',
      body: 'https://youtu.be/dQw4w9WgXcQ',
    });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const presentador = await m.entrar({ role: 'presentador' });
    assert.equal((await m.pedir('/api/media/youtube/enlaces', { method: 'POST', cookie: presentador, body: 'https://youtu.be/dQw4w9WgXcQ' })).status, 403);
    assert.equal((await m.accion(presentador, 'media.youtube', { link: 'https://youtu.be/dQw4w9WgXcQ' })).status, 403);
    assert.equal((await m.accion(presentador, 'media.youtubeMany', { videoIds: ['dQw4w9WgXcQ'] })).status, 403);

    const cookie = await m.entrar();

    // Extraer varios enlaces de un texto pegado, deduplicar y señalar listas de reproducción.
    const texto = [
      'Canto de apertura: https://youtu.be/dQw4w9WgXcQ',
      'Repetido: https://www.youtube.com/watch?v=dQw4w9WgXcQ',
      'Lista: https://www.youtube.com/playlist?list=PL12345',
      'Segundo: https://www.youtube.com/watch?v=abcdefghijk',
    ].join('\n');
    const rEnlaces = await m.pedir('/api/media/youtube/enlaces', {
      method: 'POST',
      cookie,
      headers: { 'content-type': 'text/plain; charset=utf-8' },
      body: texto,
    });
    assert.equal(rEnlaces.status, 200);
    const enlaces = await rEnlaces.json();
    assert.equal(enlaces.items.length, 2);
    assert.equal(enlaces.items[0].videoId, 'dQw4w9WgXcQ');
    assert.equal(enlaces.items[0].label, 'Canto de apertura');
    assert.equal(enlaces.items[0].times, 2);
    assert.equal(enlaces.items[0].already, null);
    assert.equal(enlaces.items[1].videoId, 'abcdefghijk');
    assert.equal(enlaces.more, 0);
    assert.equal(enlaces.skipped.length, 1);
    assert.equal(enlaces.skipped[0].why, 'es una lista de reproducción (pega el enlace de cada video)');

    // Validaciones y 409 cuando falta yt-dlp en el equipo principal.
    const enlaceMal = await m.accion(cookie, 'media.youtube', { link: 'https://ejemplo.com/video' });
    assert.equal(enlaceMal.status, 400);
    assert.equal(enlaceMal.body.error, 'Eso no es un enlace de un video de YouTube. Cópialo desde «Compartir», en YouTube.');

    const sinYtdlp = await m.accion(cookie, 'media.youtube', { link: 'https://youtu.be/dQw4w9WgXcQ' });
    assert.equal(sinYtdlp.status, 409);
    assert.equal(sinYtdlp.body.error, 'Falta yt-dlp en el equipo principal: hace falta para descargar de YouTube. Se instala desde Ajustes, en «Programas del equipo principal».');

    const muchosMal = await m.accion(cookie, 'media.youtubeMany', { videoIds: [] });
    assert.equal(muchosMal.status, 400);
    assert.equal(muchosMal.body.error, 'Elige de 1 a 50 videos de YouTube.');

    const muchosSinYtdlp = await m.accion(cookie, 'media.youtubeMany', { videoIds: ['dQw4w9WgXcQ'] });
    assert.equal(muchosSinYtdlp.status, 409);
    assert.equal(muchosSinYtdlp.body.error, 'Falta yt-dlp en el equipo principal: hace falta para descargar de YouTube. Se instala desde Ajustes, en «Programas del equipo principal».');
  } finally {
    await m.parar();
  }
});
