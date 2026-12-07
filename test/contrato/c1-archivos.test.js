// Contrato C1: explorador de archivos, discos externos y favoritos (solo Manna rust, fase E8).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';
import { makePng } from '../../scripts/lib/png.mjs';
import { sleep } from '../../scripts/lib/chrome.mjs';

const NO_WEB = BAJO_PRUEBA === 'web' && 'Manna web no tiene explorador (nuevo en Manna rust, E8)';
const parte = (n) => ({ skip: NO_WEB || (BAJO_PRUEBA === 'rust' && `pendiente en Manna rust: E8, parte ${n}`) });
// Las partes 1 y 2 (lugares, discos, favoritos y recorrer carpetas) ya corren contra Manna rust.
const rust = { skip: NO_WEB };

const SOLO_VENTANA = 'El explorador solo funciona en la ventana principal de Manna.';
const SIN_LUGAR = 'Ese lugar ya no está.';
const RUTA_MALA = 'Esa ruta no es válida.';
const SIN_CARPETA = 'Esa carpeta ya no está.';
const DESTINO_MALO = 'Elige dónde importar: medios, biblias o letras.';

const cookieVentana = (m, cookie) => `${cookie}; manna-arranque=${m.clave}`;
const carpetaTemporal = (sufijo = '') => fs.mkdtempSync(path.join(os.tmpdir(), `manna-e8-${sufijo}`));
const limpiar = (dir) => { if (dir) fs.rmSync(dir, { recursive: true, force: true }); };

async function leerJson(r) {
  const t = await r.text();
  try { return JSON.parse(t); } catch { return t; }
}

async function pedirDesde(base, ruta, { cookie, method = 'GET', body, headers } = {}) {
  const r = await fetch(`${base}${ruta}`, {
    method,
    headers: { ...(cookie ? { cookie } : {}), ...(body ? { 'content-type': 'application/json' } : {}), ...headers },
    ...(body ? { body: JSON.stringify(body) } : {}),
    signal: AbortSignal.timeout(10_000),
  });
  return { status: r.status, body: await leerJson(r) };
}

async function esperar(cumple, ms = 3000, paso = 50) {
  for (const fin = Date.now() + ms; Date.now() < fin; await sleep(paso)) {
    const res = await cumple();
    if (res) return res;
  }
  return await cumple();
}

test('solo la ventana principal puede consultar lugares, listar e importar', rust, async (t) => {
  const lugar = carpetaTemporal('ventana-');
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);

    // Sin sesión: 403 con el mismo mensaje en las tres vías.
    for (const ruta of ['/api/archivos/lugares', '/api/archivos?lugar=lugar-0']) {
      const r = await m.pedir(ruta);
      assert.equal(r.status, 403);
      assert.equal((await leerJson(r)).error, SOLO_VENTANA);
    }
    const impSinSesion = await m.accion(null, 'archivos.importar', { lugar: 'lugar-0', rutas: [], destino: 'medios' });
    assert.equal(impSinSesion.status, 403);
    assert.equal(impSinSesion.body.error, SOLO_VENTANA);

    // Desde el equipo principal pero sin la clave del arranque (otro navegador): 403.
    for (const ruta of ['/api/archivos/lugares', '/api/archivos?lugar=lugar-0']) {
      const r = await m.pedir(ruta, { cookie });
      assert.equal(r.status, 403);
      assert.equal((await leerJson(r)).error, SOLO_VENTANA);
    }
    const impSinClave = await m.accion(cookie, 'archivos.importar', { lugar: 'lugar-0', rutas: [], destino: 'medios' });
    assert.equal(impSinClave.status, 403);
    assert.equal(impSinClave.body.error, SOLO_VENTANA);

    // Con la cookie de la ventana principal: los dos GET responden 200.
    assert.equal((await m.pedir('/api/archivos/lugares', { cookie: ventana })).status, 200);
    assert.equal((await m.pedir('/api/archivos?lugar=lugar-0', { cookie: ventana })).status, 200);

    // Desde la red local, incluso con un administrador y su PIN: 403 en los tres.
    if (!m.urlRed) { t.skip('sin red local'); return; }
    const u = await m.accion(cookie, 'users.create', { name: 'Admin red', pin: '4321', admin: true });
    assert.equal(u.status, 200);
    const cookieRed = await m.entrar({ role: 'control', user: u.body.result.id, pin: '4321' }, { desde: m.urlRed });

    for (const ruta of ['/api/archivos/lugares', '/api/archivos?lugar=lugar-0']) {
      const r = await pedirDesde(m.urlRed, ruta, { cookie: cookieRed });
      assert.equal(r.status, 403);
      assert.equal(r.body.error, SOLO_VENTANA);
    }
    const impRed = await pedirDesde(m.urlRed, '/api/action', {
      method: 'POST',
      cookie: cookieRed,
      body: { type: 'archivos.importar', payload: { lugar: 'lugar-0', rutas: [], destino: 'medios' } },
    });
    assert.equal(impRed.status, 403);
    assert.equal(impRed.body.error, SOLO_VENTANA);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('lo que nunca aparece: carpeta de datos, perfil del navegador y archivos ocultos', rust, async () => {
  const lugar = carpetaTemporal('ocultos-');
  const datos = path.join(lugar, 'datos');
  fs.mkdirSync(path.join(datos, 'navegador-proyeccion'), { recursive: true });
  fs.writeFileSync(path.join(lugar, '.oculto.txt'), 'oculto');
  const png = makePng(16, 16);
  fs.writeFileSync(path.join(lugar, 'foto.png'), png);
  fs.writeFileSync(path.join(lugar, 'notas.txt'), 'hola');

  const m = await arrancar({ env: { MANNA_DATA: datos, MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());

    const r = await m.pedir('/api/archivos?lugar=lugar-0', { cookie: ventana });
    assert.equal(r.status, 200);
    const body = await r.json();
    const nombres = body.entradas.map((e) => e.nombre);
    assert.equal(nombres.includes('datos'), false);
    assert.equal(nombres.includes('.oculto.txt'), false);
    assert.deepEqual(nombres, ['foto.png', 'notas.txt']);
    assert.equal(body.total, 2);
    assert.equal(body.siguiente, null);

    const foto = body.entradas.find((e) => e.nombre === 'foto.png');
    assert.equal(foto.carpeta, false);
    assert.equal(foto.tipo, 'imagen');
    assert.equal(foto.tamano, png.length);
    assert.equal(foto.nube, false);

    const notas = body.entradas.find((e) => e.nombre === 'notas.txt');
    assert.equal(notas.carpeta, false);
    assert.equal(notas.tipo, 'otro');
    assert.equal(notas.tamano, 4);
    assert.equal(notas.nube, false);

    const rDatos = await m.pedir('/api/archivos?lugar=lugar-0&ruta=datos', { cookie: ventana });
    assert.equal(rDatos.status, 404);
    assert.equal((await leerJson(rDatos)).error, SIN_CARPETA);

    const rNav = await m.pedir('/api/archivos?lugar=lugar-0&ruta=datos/navegador-proyeccion', { cookie: ventana });
    assert.equal(rNav.status, 404);
    assert.equal((await leerJson(rNav)).error, SIN_CARPETA);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('enlaces simbólicos: los que salen del lugar no aparecen ni se abren; los internos sí', rust, async (t) => {
  const lugar = carpetaTemporal('enlaces-');
  const exterior = carpetaTemporal('afuera-');
  let m;
  try {
    fs.writeFileSync(path.join(exterior, 'secreto.txt'), 'fuera');
    const interior = path.join(lugar, 'interior');
    fs.mkdirSync(interior);
    fs.writeFileSync(path.join(interior, 'adentro.txt'), 'ok');

    try {
      fs.symlinkSync(exterior, path.join(lugar, 'afuera'), 'dir');
      fs.symlinkSync(interior, path.join(lugar, 'atajo'), 'dir');
    } catch (err) {
      if (process.platform === 'win32' && err?.code === 'EPERM') {
        t.skip('Windows no permitió crear enlaces simbólicos sin permisos');
        return;
      }
      throw err;
    }

    m = await arrancar({ env: { MANNA_LUGARES: lugar } });
    const ventana = cookieVentana(m, await m.entrar());

    const r = await m.pedir('/api/archivos?lugar=lugar-0', { cookie: ventana });
    assert.equal(r.status, 200);
    const body = await r.json();
    const nombres = body.entradas.map((e) => e.nombre);
    assert.equal(nombres.includes('afuera'), false);
    assert.equal(nombres.includes('atajo'), true);
    assert.equal(nombres.includes('interior'), true);

    const atajo = body.entradas.find((e) => e.nombre === 'atajo');
    assert.equal(atajo.carpeta, true);
    assert.equal(atajo.tipo, null);
    assert.equal(atajo.tamano, null);

    const rAfuera = await m.pedir('/api/archivos?lugar=lugar-0&ruta=afuera', { cookie: ventana });
    assert.equal(rAfuera.status, 404);
    assert.equal((await leerJson(rAfuera)).error, SIN_CARPETA);

    const rAtajo = await m.pedir('/api/archivos?lugar=lugar-0&ruta=atajo', { cookie: ventana });
    assert.equal(rAtajo.status, 200);
    const dentro = await rAtajo.json();
    assert.deepEqual(dentro.entradas.map((e) => e.nombre), ['adentro.txt']);
  } finally {
    if (m) await m.parar();
    limpiar(lugar);
    limpiar(exterior);
  }
});

test('rutas no válidas y lugar o carpeta desconocidos devuelven 400 y 404 con sus textos', rust, async () => {
  const lugar = carpetaTemporal('rutas-');
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());

    for (const mala of ['../', '/etc', 'a\\b', 'a\0b']) {
      const r = await m.pedir(`/api/archivos?lugar=lugar-0&ruta=${encodeURIComponent(mala)}`, { cookie: ventana });
      assert.equal(r.status, 400, `ruta ${JSON.stringify(mala)} debía dar 400`);
      assert.equal((await leerJson(r)).error, RUTA_MALA);
    }

    const rLugar = await m.pedir('/api/archivos?lugar=lugar-inventado', { cookie: ventana });
    assert.equal(rLugar.status, 404);
    assert.equal((await leerJson(rLugar)).error, SIN_LUGAR);

    const rCarpeta = await m.pedir('/api/archivos?lugar=lugar-0&ruta=no-existe', { cookie: ventana });
    assert.equal(rCarpeta.status, 404);
    assert.equal((await leerJson(rCarpeta)).error, SIN_CARPETA);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('listar por páginas, tope de 500 y filtro por tipo manteniendo carpetas', rust, async () => {
  const lugar = carpetaTemporal('paginas-');
  const carpetas = ['carpeta-b', 'Carpeta-a', 'carpeta-c'];
  for (const c of carpetas) fs.mkdirSync(path.join(lugar, c));
  for (let i = 0; i < 250; i += 1) {
    fs.writeFileSync(path.join(lugar, `f${String(i).padStart(3, '0')}.txt`), '');
  }
  // Subcarpeta con más de 500 archivos para comprobar el tope real de max=1000.
  for (let i = 0; i < 520; i += 1) {
    fs.writeFileSync(path.join(lugar, 'carpeta-c', `m${String(i).padStart(3, '0')}.txt`), '');
  }

  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());

    const p1 = await (await m.pedir('/api/archivos?lugar=lugar-0&desde=0&max=100', { cookie: ventana })).json();
    assert.equal(p1.total, 253);
    assert.equal(p1.siguiente, 100);
    assert.equal(p1.entradas.length, 100);

    const p2 = await (await m.pedir('/api/archivos?lugar=lugar-0&desde=100&max=100', { cookie: ventana })).json();
    assert.equal(p2.total, 253);
    assert.equal(p2.siguiente, 200);
    assert.equal(p2.entradas.length, 100);

    const p3 = await (await m.pedir('/api/archivos?lugar=lugar-0&desde=200&max=100', { cookie: ventana })).json();
    assert.equal(p3.total, 253);
    assert.equal(p3.siguiente, null);
    assert.equal(p3.entradas.length, 53);

    const todas = [...p1.entradas, ...p2.entradas, ...p3.entradas];
    const nombres = todas.map((e) => e.nombre);
    assert.equal(new Set(nombres).size, 253, 'no debe repetir ni saltarse entradas');

    const esperadas = [
      'Carpeta-a', 'carpeta-b', 'carpeta-c',
      ...Array.from({ length: 250 }, (_, i) => `f${String(i).padStart(3, '0')}.txt`),
    ];
    assert.deepEqual(nombres, esperadas);
    assert.equal(todas.slice(0, 3).every((e) => e.carpeta === true && e.tipo === null && e.tamano === null), true);
    assert.equal(todas.slice(3).every((e) => e.carpeta === false), true);

    const tope = await (await m.pedir('/api/archivos?lugar=lugar-0&ruta=carpeta-c&max=1000', { cookie: ventana })).json();
    assert.equal(tope.total, 520);
    assert.equal(tope.entradas.length, 500);
    assert.equal(tope.siguiente, 500);

    // Con 2 PNG añadidos y tipo=imagen, salen las 3 carpetas y los 2 PNG.
    fs.writeFileSync(path.join(lugar, 'uno.png'), makePng(8, 8));
    fs.writeFileSync(path.join(lugar, 'dos.png'), makePng(8, 8));
    const filtradas = await (await m.pedir('/api/archivos?lugar=lugar-0&tipo=imagen', { cookie: ventana })).json();
    assert.equal(filtradas.total, 5);
    assert.equal(filtradas.siguiente, null);
    assert.deepEqual(filtradas.entradas.map((e) => e.nombre), ['Carpeta-a', 'carpeta-b', 'carpeta-c', 'dos.png', 'uno.png']);
    assert.equal(filtradas.entradas.slice(3).every((e) => e.tipo === 'imagen' && e.carpeta === false), true);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('importar copia a Medios, deja el original intacto y valida el destino', parte(4), async () => {
  const lugar = carpetaTemporal('importar-');
  const rutaFoto = path.join(lugar, 'foto.png');
  const bytes = makePng(32, 32);
  fs.writeFileSync(rutaFoto, bytes);
  const huellaAntes = crypto.createHash('sha256').update(bytes).digest('hex');

  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);

    const antes = (await (await m.pedir('/api/state', { cookie })).json()).media.images.length;
    const imp = await m.accion(ventana, 'archivos.importar', {
      lugar: 'lugar-0',
      rutas: ['foto.png'],
      destino: 'medios',
    });
    assert.equal(imp.status, 200);
    assert.ok(imp.body.result?.tarea, 'debe devolver el identificador de tarea');

    const nueva = await esperar(async () => {
      const est = await (await m.pedir('/api/state', { cookie })).json();
      return est.media.images.length > antes ? est.media.images : null;
    }, 10_000, 100);
    assert.ok(nueva, 'la imagen importada debe aparecer en media.images en menos de 10 s');

    const huellaDespues = crypto.createHash('sha256').update(fs.readFileSync(rutaFoto)).digest('hex');
    assert.equal(huellaDespues, huellaAntes);

    const destinoMalo = await m.accion(ventana, 'archivos.importar', {
      lugar: 'lugar-0',
      rutas: ['foto.png'],
      destino: 'otro',
    });
    assert.equal(destinoMalo.status, 400);
    assert.equal(destinoMalo.body.error, DESTINO_MALO);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('lugares sin rutas del equipo y nada del explorador en /api/state', rust, async () => {
  const base = carpetaTemporal('lugares-');
  const dirA = path.join(base, 'EscritorioPrueba');
  const dirB = path.join(base, 'DescargasPrueba');
  fs.mkdirSync(dirA);
  fs.mkdirSync(dirB);

  const m = await arrancar({ env: { MANNA_LUGARES: [dirA, dirB].join(path.delimiter) } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);

    const r = await m.pedir('/api/archivos/lugares', { cookie: ventana });
    assert.equal(r.status, 200);
    const texto = await r.text();
    const body = JSON.parse(texto);

    const l0 = body.lugares.find((l) => l.id === 'lugar-0');
    const l1 = body.lugares.find((l) => l.id === 'lugar-1');
    assert.ok(l0);
    assert.ok(l1);
    assert.equal(l0.nombre, 'EscritorioPrueba');
    assert.equal(l0.tipo, 'carpeta');
    assert.equal(l1.nombre, 'DescargasPrueba');
    assert.equal(l1.tipo, 'carpeta');

    for (const l of body.lugares) {
      assert.equal('ruta' in l, false);
      for (const v of Object.values(l)) {
        if (typeof v === 'string') {
          assert.equal(v.startsWith('/'), false, `valor con ruta absoluta: ${v}`);
          assert.equal(/^[a-zA-Z]:[/\\]/.test(v), false, `valor con letra de unidad: ${v}`);
        }
      }
    }
    const baseReal = fs.realpathSync(base);
    for (const prohibida of [base, baseReal, base.replace(/\\/g, '/'), baseReal.replace(/\\/g, '/')]) {
      assert.equal(texto.includes(prohibida), false, 'la respuesta no debe filtrar la ruta temporal');
    }

    const estadoNormal = await (await m.pedir('/api/state', { cookie })).json();
    const estadoVentana = await (await m.pedir('/api/state', { cookie: ventana })).json();
    assert.equal('archivos' in estadoNormal, false);
    assert.equal('archivos' in estadoVentana, false);
  } finally {
    await m.parar();
    limpiar(base);
  }
});

test('un disco de mentira aparece y desaparece en menos de 3 s y avisa solo a la ventana', rust, async (t) => {
  if (process.platform !== 'darwin') { t.skip('solo en Mac'); return; }

  const tmp = carpetaTemporal('memoria-');
  const dmg = path.join(tmp, 'm.dmg');
  let puntoMontaje = null;
  let m;
  let evVentana;
  let evOtra;
  try {
    execFileSync('hdiutil', ['create', '-size', '20m', '-fs', 'ExFAT', '-volname', 'MANNAPRUEBA', dmg], { stdio: 'ignore' });

    m = await arrancar({ env: { MANNA_LUGARES: tmp } });
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);

    evVentana = m.eventos(ventana);
    evOtra = m.eventos(cookie);
    await evVentana.esperar((e) => e.event === 'state', 5000);
    await evOtra.esperar((e) => e.event === 'state', 5000);

    const salida = execFileSync('hdiutil', ['attach', dmg, '-nobrowse'], { encoding: 'utf8' });
    const linea = salida.split('\n').find((l) => l.includes('/Volumes/'));
    puntoMontaje = linea ? linea.slice(linea.indexOf('/Volumes/')).trim() : null;
    assert.ok(puntoMontaje, `hdiutil attach no devolvió punto de montaje:\n${salida}`);

    const buscarMemoria = async () => {
      const r = await m.pedir('/api/archivos/lugares', { cookie: ventana });
      if (!r.ok) return null;
      const { lugares } = await r.json();
      return lugares.find((l) => l.nombre === 'MANNAPRUEBA' && l.tipo === 'disco') || null;
    };

    const conectada = await esperar(buscarMemoria, 3000, 100);
    assert.ok(conectada, 'la memoria MANNAPRUEBA debía aparecer en menos de 3 s');

    await evVentana.esperar((e) => e.event === 'signal' && e.data?.archivos === 'memorias', 3000);
    await sleep(300);
    assert.equal(
      evOtra.recibidos.some((e) => e.event === 'signal' && e.data?.archivos === 'memorias'),
      false,
      'una conexión sin la clave del arranque no debe recibir el aviso de memorias',
    );

    execFileSync('hdiutil', ['detach', puntoMontaje, '-force'], { stdio: 'ignore' });
    puntoMontaje = null;

    const quitada = await esperar(async () => !(await buscarMemoria()), 3000, 100);
    assert.ok(quitada, 'la memoria MANNAPRUEBA debía desaparecer en menos de 3 s');
  } finally {
    evVentana?.cerrar();
    evOtra?.cerrar();
    if (puntoMontaje) {
      try { execFileSync('hdiutil', ['detach', puntoMontaje, '-force'], { stdio: 'ignore' }); } catch { /* ya desmontada */ }
    }
    if (m) await m.parar();
    limpiar(tmp);
  }
});

// --- Discos externos y favoritos (pedido del dueño, 2026-12-06) ---

const lugaresDe = async (m, cookie) => (await (await m.pedir('/api/archivos/lugares', { cookie })).json()).lugares;

// Una imagen de disco ExFAT montada en /Volumes: sysinfo no la tiene por «extraíble», y aun así es un disco externo.
function montarDisco(tmp, nombre) {
  const dmg = path.join(tmp, `${nombre}.dmg`);
  execFileSync('hdiutil', ['create', '-size', '20m', '-fs', 'ExFAT', '-volname', nombre, dmg], { stdio: 'ignore' });
  const salida = execFileSync('hdiutil', ['attach', dmg, '-nobrowse'], { encoding: 'utf8' });
  const linea = salida.split('\n').find((l) => l.includes('/Volumes/'));
  assert.ok(linea, `hdiutil attach no devolvió punto de montaje:\n${salida}`);
  return linea.slice(linea.indexOf('/Volumes/')).trim();
}
const soltarDisco = (punto) => { try { execFileSync('hdiutil', ['detach', punto, '-force'], { stdio: 'ignore' }); } catch { /* ya desmontado */ } };

test('un disco que sysinfo no marca como extraíble también aparece, se recorre, y el del sistema no se ofrece', rust, async (t) => {
  if (process.platform !== 'darwin') { t.skip('solo en Mac'); return; }
  const tmp = carpetaTemporal('disco-');
  let punto = null;
  let m;
  try {
    punto = montarDisco(tmp, 'MANNADISCO');
    fs.mkdirSync(path.join(punto, 'fotos'));
    fs.writeFileSync(path.join(punto, 'fotos', 'hola.txt'), 'hola');
    m = await arrancar({ env: { MANNA_LUGARES: tmp } });
    const ventana = cookieVentana(m, await m.entrar());

    const lugares = await lugaresDe(m, ventana);
    const disco = lugares.find((l) => l.nombre === 'MANNADISCO');
    assert.ok(disco, 'el disco debía aparecer');
    assert.equal(disco.tipo, 'disco');
    assert.equal(JSON.stringify(lugares).includes('/Volumes'), false, 'sin rutas del equipo');
    for (const l of lugares.filter((x) => x.tipo === 'disco')) {
      assert.notEqual(fs.realpathSync(path.join('/Volumes', l.nombre)), '/', `«${l.nombre}» es el disco del sistema`);
    }

    const r = await (await m.pedir(`/api/archivos?lugar=${disco.id}&ruta=fotos`, { cookie: ventana })).json();
    assert.deepEqual(r.entradas.map((e) => e.nombre), ['hola.txt']);

    // Un favorito dentro del disco: al quitar el disco sigue en la lista, no disponible y sin abrirse.
    const fav = await m.accion(ventana, 'archivos.favorito', { lugar: disco.id, ruta: 'fotos' });
    assert.equal(fav.status, 200, JSON.stringify(fav.body));
    soltarDisco(punto);
    punto = null;
    const sinDisco = await esperar(async () => {
      const ls = await lugaresDe(m, ventana);
      return ls.some((l) => l.id === disco.id) ? null : ls;
    }, 4000, 100);
    assert.ok(sinDisco, 'el disco debía desaparecer');
    const guardado = sinDisco.find((l) => l.tipo === 'favorito');
    assert.equal(guardado.nombre, 'fotos');
    assert.equal(guardado.disponible, false);
    const abrir = await m.pedir(`/api/archivos?lugar=${guardado.id}`, { cookie: ventana });
    assert.equal(abrir.status, 404);
    assert.equal((await leerJson(abrir)).error, SIN_LUGAR);
  } finally {
    if (punto) soltarDisco(punto);
    if (m) await m.parar();
    limpiar(tmp);
  }
});

test('favoritos: marcar desde un lugar, abrirlos, quitarlos sin borrar nada y que vuelvan al reiniciar', rust, async () => {
  const lugar = carpetaTemporal('favoritos-');
  const datos = path.join(lugar, 'datos');
  fs.mkdirSync(path.join(lugar, 'fotos', 'viejas'), { recursive: true });
  fs.writeFileSync(path.join(lugar, 'fotos', 'a.png'), makePng(8, 8));
  fs.mkdirSync(path.join(lugar, 'bodas'));
  const env = { MANNA_DATA: datos, MANNA_LUGARES: lugar };
  let m = await arrancar({ env });
  try {
    let ventana = cookieVentana(m, await m.entrar());
    const antes = (await lugaresDe(m, ventana)).length;

    const fav = await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'fotos' });
    assert.equal(fav.status, 200, JSON.stringify(fav.body));
    const id = fav.body.result.id;
    // Marcar dos veces la misma carpeta no la duplica.
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'fotos' })).body.result.id, id);
    const subfav = await m.accion(ventana, 'archivos.favorito', { lugar: id, ruta: 'viejas' });
    assert.equal(subfav.status, 200, JSON.stringify(subfav.body));

    let lugares = await lugaresDe(m, ventana);
    assert.equal(lugares.length, antes + 2);
    const f = lugares.find((l) => l.id === id);
    assert.deepEqual({ ...f }, { id, nombre: 'fotos', tipo: 'favorito', disponible: true });
    assert.equal(JSON.stringify(lugares).includes(fs.realpathSync(lugar)), false, 'sin rutas del equipo');

    // Se recorre como un lugar, y sin salir de él.
    const dentro = await (await m.pedir(`/api/archivos?lugar=${id}`, { cookie: ventana })).json();
    assert.deepEqual(dentro.entradas.map((e) => e.nombre), ['viejas', 'a.png']);
    assert.equal((await m.pedir(`/api/archivos?lugar=${id}&ruta=${encodeURIComponent('../bodas')}`, { cookie: ventana })).status, 400);

    // Vuelven al reiniciar.
    await m.parar();
    m = await arrancar({ datos, env });
    ventana = cookieVentana(m, await m.entrar());
    lugares = await lugaresDe(m, ventana);
    assert.equal(lugares.filter((l) => l.tipo === 'favorito').length, 2);
    assert.equal(lugares.find((l) => l.id === id).disponible, true);

    // Una carpeta que ya no existe sigue en la lista, no disponible y sin abrirse.
    fs.renameSync(path.join(lugar, 'fotos'), path.join(lugar, 'fotos-movida'));
    lugares = await lugaresDe(m, ventana);
    assert.equal(lugares.find((l) => l.id === id).disponible, false);
    const cerrada = await m.pedir(`/api/archivos?lugar=${id}`, { cookie: ventana });
    assert.equal(cerrada.status, 404);
    assert.equal((await leerJson(cerrada)).error, SIN_LUGAR);
    fs.renameSync(path.join(lugar, 'fotos-movida'), path.join(lugar, 'fotos'));

    // Quitar el favorito nunca borra nada del disco, y lo que no es favorito no se quita.
    assert.equal((await m.accion(ventana, 'archivos.quitarFavorito', { lugar: id })).status, 200);
    assert.equal((await m.accion(ventana, 'archivos.quitarFavorito', { lugar: 'lugar-0' })).status, 404);
    assert.equal((await m.accion(ventana, 'archivos.quitarFavorito', { lugar: id })).status, 404);
    assert.equal(fs.existsSync(path.join(lugar, 'fotos', 'a.png')), true);
    assert.equal((await lugaresDe(m, ventana)).some((l) => l.id === id), false);
    assert.equal((await lugaresDe(m, ventana)).some((l) => l.id === 'lugar-0'), true);

    // Ni lugares inventados ni rutas malas se marcan.
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-inventado', ruta: '' })).status, 404);
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'no-existe' })).body.error, SIN_CARPETA);
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: '../' })).body.error, RUTA_MALA);
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'fotos/a.png' })).body.error, SIN_CARPETA);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('favoritos: la raíz del disco del sistema y la carpeta de datos se rechazan', rust, async () => {
  const lugar = carpetaTemporal('favoritos-raiz-');
  const datos = path.join(lugar, 'datos');
  fs.mkdirSync(path.join(datos, 'navegador-proyeccion'), { recursive: true });
  const raiz = process.platform === 'win32' ? `${process.env.SystemDrive || 'C:'}\\` : '/';
  const m = await arrancar({ env: { MANNA_DATA: datos, MANNA_LUGARES: [lugar, raiz].join(path.delimiter) } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const antes = await lugaresDe(m, ventana);

    // lugar-1 es la raíz del sistema (solo en pruebas): no se puede marcar entera.
    const r = await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-1', ruta: '' });
    assert.equal(r.status, 400, JSON.stringify(r.body));
    assert.match(r.body.error, /disco del sistema/);

    // La carpeta de datos y el perfil del navegador ni se ven ni se marcan.
    for (const ruta of ['datos', 'datos/navegador-proyeccion']) {
      const d = await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta });
      assert.equal(d.status, 404, ruta);
      assert.equal(d.body.error, SIN_CARPETA);
    }
    assert.deepEqual(await lugaresDe(m, ventana), antes, 'no debía guardarse nada');
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('las órdenes de favoritos dan 403 desde la red con PIN, sin la clave y desde otro navegador', rust, async (t) => {
  const lugar = carpetaTemporal('favoritos-403-');
  fs.mkdirSync(path.join(lugar, 'fotos'));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const ordenes = [['archivos.favorito', { lugar: 'lugar-0', ruta: 'fotos' }], ['archivos.quitarFavorito', { lugar: 'lugar-0' }]];

    for (const c of [null, cookie]) { // sin sesión y con sesión pero sin la clave del arranque
      for (const [tipo, datos] of ordenes) {
        const r = await m.accion(c, tipo, datos);
        assert.equal(r.status, 403, `${tipo} (${c ? 'sin clave' : 'sin sesión'})`);
        assert.equal(r.body.error, SOLO_VENTANA);
      }
    }

    // Con la cookie de la ventana, pero con un Host que no es de Manna (DNS rebinding): 403.
    const { status } = await new Promise((ok, mal) => {
      const cuerpo = JSON.stringify({ type: 'archivos.favorito', payload: { lugar: 'lugar-0', ruta: 'fotos' } });
      const req = http.request({ host: '127.0.0.1', port: m.port, path: '/api/action', method: 'POST',
        headers: { host: 'ajeno.example', cookie: ventana, 'content-type': 'application/json', 'content-length': Buffer.byteLength(cuerpo) } },
      (res) => { res.resume(); ok({ status: res.statusCode }); });
      req.on('error', mal).end(cuerpo);
    });
    assert.equal(status, 403);

    if (m.urlRed) {
      const u = await m.accion(cookie, 'users.create', { name: 'Admin red', pin: '4321', admin: true });
      const cookieRed = await m.entrar({ role: 'control', user: u.body.result.id, pin: '4321' }, { desde: m.urlRed });
      for (const [tipo, payload] of ordenes) {
        const r = await pedirDesde(m.urlRed, '/api/action', { method: 'POST', cookie: cookieRed, body: { type: tipo, payload } });
        assert.equal(r.status, 403, `${tipo} desde la red`);
        assert.equal(r.body.error, SOLO_VENTANA);
      }
    } else t.diagnostic('sin red local: falta el caso de la red con PIN');

    // Nada se guardó, y la ventana sí puede.
    assert.equal((await lugaresDe(m, ventana)).some((l) => l.tipo === 'favorito'), false);
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'fotos' })).status, 200);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('GET /api/system/disk dice lo libre y el tamaño del disco de los datos', rust, async () => {
  const m = await arrancar();
  try {
    const disco = await (await m.pedir('/api/system/disk', { cookie: await m.entrar() })).json();
    assert.ok(Number.isInteger(disco.free) && disco.free > 0, JSON.stringify(disco));
    assert.ok(Number.isInteger(disco.size) && disco.size >= disco.free, JSON.stringify(disco));
  } finally {
    await m.parar();
  }
});
