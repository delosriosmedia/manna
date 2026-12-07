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
// Todas las partes del explorador (E8, 0 a 4, y los favoritos) corren contra Manna rust.
const rust = { skip: NO_WEB };

const SOLO_VENTANA = 'El explorador solo funciona en la ventana principal de Manna.';
const SIN_LUGAR = 'Ese lugar ya no está.';
const RUTA_MALA = 'Esa ruta no es válida.';
const SIN_CARPETA = 'Esa carpeta ya no está.';
const DESTINO_MALO = 'Elige dónde importar: medios, biblias o letras.';

const cookieVentana = (m, cookie) => `${cookie}; manna-arranque=${m.clave}`;
// En Windows, %TEMP% cuelga de AppData, que está oculta, y un favorito ahí se rechaza a propósito. GitHub da RUNNER_TEMP, fuera de
// ella; en otro Windows, MANNA_PRUEBA_TEMP apunta a una carpeta que no cuelgue de nada oculto.
const BASE = process.env.RUNNER_TEMP || process.env.MANNA_PRUEBA_TEMP || os.tmpdir();
const carpetaTemporal = (sufijo = '') => fs.mkdtempSync(path.join(BASE, `manna-e8-${sufijo}`));
// Sin ninguna de las dos, en Windows no hay carpeta temporal fuera de AppData: las pruebas de favoritos se saltan diciéndolo.
const favs = process.platform === 'win32' && BASE === os.tmpdir() && /[\\/]AppData[\\/]/i.test(BASE)
  ? { skip: 'en este Windows la carpeta temporal cuelga de AppData (oculta) y ahí un favorito se rechaza a propósito; pon MANNA_PRUEBA_TEMP' }
  : null;
const limpiar = (dir) => { if (dir) fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); };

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

    const salida = execFileSync('hdiutil', ['attach', dmg], { encoding: 'utf8' });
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
  const salida = execFileSync('hdiutil', ['attach', dmg], { encoding: 'utf8' });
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

test('favoritos: marcar desde un lugar, abrirlos, quitarlos sin borrar nada y que vuelvan al reiniciar', favs || rust, async () => {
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

test('favoritos: la raíz del disco del sistema y la carpeta de datos se rechazan', favs || rust, async () => {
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

test('las órdenes de favoritos dan 403 desde la red con PIN, sin la clave y desde otro navegador', favs || rust, async (t) => {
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

// --- Revisión de seguridad de V8a (2026-12-07) ---

const ID = 'es.manna-iglesia.manna';
const enlazar = (t, destino, enlace) => {
  try { fs.symlinkSync(destino, enlace, 'dir'); return true; } catch (err) {
    if (process.platform === 'win32' && err?.code === 'EPERM') { t.skip('Windows no permitió crear enlaces simbólicos sin permisos'); return false; }
    throw err;
  }
};

test('un favorito que luego se cambia por un enlace ya no se abre', favs || rust, async (t) => {
  const lugar = carpetaTemporal('fav-enlace-');
  const fuera = carpetaTemporal('fav-fuera-');
  fs.mkdirSync(path.join(lugar, 'fotos'));
  fs.writeFileSync(path.join(fuera, 'secreto.txt'), 'fuera');
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const { id } = (await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'fotos' })).body.result;
    fs.rmSync(path.join(lugar, 'fotos'), { recursive: true });
    if (!enlazar(t, fuera, path.join(lugar, 'fotos'))) return;

    assert.equal((await lugaresDe(m, ventana)).find((l) => l.id === id).disponible, false);
    const r = await m.pedir(`/api/archivos?lugar=${id}`, { cookie: ventana });
    assert.equal(r.status, 404);
    assert.equal((await leerJson(r)).error, SIN_LUGAR);
    // Tampoco se deja marcar de nuevo como favorito por ese camino.
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: id, ruta: '' })).status, 404);
  } finally {
    await m.parar();
    limpiar(lugar);
    limpiar(fuera);
  }
});

test('lo oculto no entra por enlaces internos, ni por un nombre ni por una marca del sistema', rust, async (t) => {
  const lugar = carpetaTemporal('oculto-enlaces-');
  fs.mkdirSync(path.join(lugar, '.privado', 'sub'), { recursive: true });
  fs.writeFileSync(path.join(lugar, '.privado', 'secreto.txt'), 'x');
  fs.mkdirSync(path.join(lugar, 'Privado', 'sub'), { recursive: true });
  fs.writeFileSync(path.join(lugar, 'Privado', 'sub', 'dentro.txt'), 'x');
  fs.writeFileSync(path.join(lugar, 'visible.txt'), 'x');
  const conMarca = process.platform === 'darwin';
  if (conMarca) execFileSync('chflags', ['hidden', path.join(lugar, 'Privado')]);
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    if (!enlazar(t, path.join(lugar, '.privado'), path.join(lugar, 'ver-oculto'))) return;
    fs.symlinkSync(path.join(lugar, '.privado', 'secreto.txt'), path.join(lugar, 'atajo.txt'));
    fs.symlinkSync(path.join(lugar, 'Privado', 'sub'), path.join(lugar, 'ver'), 'dir');
    const ventana = cookieVentana(m, await m.entrar());

    const nombres = (await (await m.pedir('/api/archivos?lugar=lugar-0', { cookie: ventana })).json()).entradas.map((e) => e.nombre);
    assert.deepEqual(nombres.filter((n) => ['atajo.txt', 'ver-oculto'].includes(n)), [], 'un enlace a algo que está en una carpeta oculta no aparece');
    assert.equal(nombres.includes('visible.txt'), true);
    const entra = await m.pedir('/api/archivos?lugar=lugar-0&ruta=ver-oculto', { cookie: ventana });
    assert.equal(entra.status, 404);
    if (conMarca) { // «Privado» lleva la marca de oculto de macOS (UF_HIDDEN), no un punto
      assert.equal(nombres.includes('ver'), false, 'un enlace a algo dentro de una carpeta con la marca de oculto no aparece');
      assert.equal((await m.pedir('/api/archivos?lugar=lugar-0&ruta=ver', { cookie: ventana })).status, 404);
      assert.equal((await m.pedir('/api/archivos?lugar=lugar-0&ruta=Privado/sub', { cookie: ventana })).status, 404);
    }
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('el perfil real del navegador no aparece y la carpeta personal entera no se marca', favs || rust, async () => {
  const casa = carpetaTemporal('casa-');
  const perfiles = ['Library/WebKit', 'Library/HTTPStorages', 'Library/Caches', 'Library/Application Support', 'AppData/Local'];
  for (const dir of perfiles) {
    fs.mkdirSync(path.join(casa, dir, ID), { recursive: true });
    fs.mkdirSync(path.join(casa, dir, 'otra'));
  }
  // Sin LOCALAPPDATA, Windows cae en «<carpeta personal>\AppData\Local».
  const m = await arrancar({ env: { MANNA_LUGARES: casa, HOME: casa, USERPROFILE: casa, LOCALAPPDATA: '' } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    for (const dir of perfiles) {
      const r = await (await m.pedir(`/api/archivos?lugar=lugar-0&ruta=${encodeURIComponent(dir)}`, { cookie: ventana })).json();
      assert.deepEqual(r.entradas.map((e) => e.nombre), ['otra'], dir);
      const dentro = await m.pedir(`/api/archivos?lugar=lugar-0&ruta=${encodeURIComponent(`${dir}/${ID}`)}`, { cookie: ventana });
      assert.equal(dentro.status, 404, `${dir}/${ID}`);
    }
    const casaEntera = await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: '' });
    assert.equal(casaEntera.status, 400, JSON.stringify(casaEntera.body));
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'Library' })).status, 200, 'una carpeta dentro de ella sí');
  } finally {
    await m.parar();
    limpiar(casa);
  }
});

test('topes: 50 favoritos y 20 000 entradas leídas por carpeta', favs || rust, async () => {
  const lugar = carpetaTemporal('topes-');
  for (let i = 0; i < 51; i += 1) fs.mkdirSync(path.join(lugar, `c${String(i).padStart(2, '0')}`));
  const grande = path.join(lugar, 'grande');
  fs.mkdirSync(grande);
  for (let i = 0; i < 20_001; i += 1) fs.writeFileSync(path.join(grande, `f${i}`), '');
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const g = await (await m.pedir('/api/archivos?lugar=lugar-0&ruta=grande', { cookie: ventana })).json();
    assert.equal(g.truncado, true);
    assert.ok(g.total <= 20_000, `total ${g.total}`);
    assert.equal(g.entradas.length, 100);
    const normal = await (await m.pedir('/api/archivos?lugar=lugar-0', { cookie: ventana })).json();
    assert.equal(normal.truncado, false);

    for (let i = 0; i < 50; i += 1) {
      const r = await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: `c${String(i).padStart(2, '0')}` });
      assert.equal(r.status, 200, `favorito ${i}: ${JSON.stringify(r.body)}`);
    }
    const de_mas = await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'c50' });
    assert.equal(de_mas.status, 409);
    assert.match(de_mas.body.error, /50 favoritos/);
    // Uno que ya está sigue contestando bien, aunque se llegó al tope.
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: 'lugar-0', ruta: 'c00' })).status, 200);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('con un Host ajeno (DNS rebinding) no hay lugares, ni listado, ni el aviso de discos', rust, async (t) => {
  const lugar = carpetaTemporal('host-');
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  let tmp;
  let punto = null;
  let flujo;
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const pedirConHost = (ruta) => new Promise((ok, mal) => {
      http.get({ host: '127.0.0.1', port: m.port, path: ruta, headers: { host: 'ajeno.example', cookie: ventana } }, (res) => { res.resume(); ok(res.statusCode); }).on('error', mal);
    });
    assert.equal(await pedirConHost('/api/archivos/lugares'), 403);
    assert.equal(await pedirConHost('/api/archivos?lugar=lugar-0'), 403);
    // Con el Host de Manna, la misma cookie sí pasa.
    assert.equal((await m.pedir('/api/archivos/lugares', { cookie: ventana })).status, 200);

    if (process.platform !== 'darwin') { t.diagnostic('el aviso de discos solo se prueba en Mac'); return; }
    let texto = '';
    await new Promise((ok, mal) => {
      flujo = http.get({ host: '127.0.0.1', port: m.port, path: '/api/events?rol=control', headers: { host: 'ajeno.example', cookie: ventana } }, (res) => {
        res.on('data', (c) => { texto += c; });
        ok();
      }).on('error', mal);
    });
    tmp = carpetaTemporal('host-disco-');
    punto = montarDisco(tmp, 'MANNAHOST');
    await sleep(4500); // más que el intervalo de 2 s del vigilante
    assert.equal(texto.includes('event: signal'), false, `una conexión con otro Host recibió el aviso:\n${texto}`);
    assert.equal(texto.includes('"archivos"'), false);
  } finally {
    flujo?.destroy();
    if (punto) soltarDisco(punto);
    await m.parar();
    limpiar(lugar);
    limpiar(tmp);
  }
});

test('un disco con un nombre raro se ofrece con su nombre, con un id seguro, y se abre', rust, async (t) => {
  if (process.platform !== 'darwin') { t.skip('solo en Mac'); return; }
  const tmp = carpetaTemporal('raro-');
  const nombre = 'R+&%20 ñ';
  let punto = null;
  let m;
  try {
    punto = montarDisco(tmp, nombre);
    fs.writeFileSync(path.join(punto, 'hola.txt'), 'hola');
    m = await arrancar({ env: { MANNA_LUGARES: tmp } });
    const ventana = cookieVentana(m, await m.entrar());
    const disco = (await lugaresDe(m, ventana)).find((l) => l.tipo === 'disco' && l.nombre === nombre);
    assert.ok(disco, 'el disco debía salir con el nombre que ve la persona');
    assert.match(disco.id, /^disco-[0-9a-f]{8}$/);
    const r = await (await m.pedir(`/api/archivos?lugar=${encodeURIComponent(disco.id)}`, { cookie: ventana })).json();
    assert.deepEqual(r.entradas.map((e) => e.nombre), ['hola.txt']);
    assert.equal((await m.accion(ventana, 'archivos.favorito', { lugar: disco.id, ruta: '' })).status, 200);
    const fav = (await lugaresDe(m, ventana)).find((l) => l.tipo === 'favorito');
    assert.equal(fav.nombre, nombre, 'el favorito de la raíz de un disco lleva el nombre del disco');
  } finally {
    if (punto) soltarDisco(punto);
    if (m) await m.parar();
    limpiar(tmp);
  }
});

// --- V8b: importar, miniaturas y «Añadir una carpeta…» ---

const SIN_ARCHIVO = 'Ese archivo ya no está.';
const SIN_ELEGIR = 'Elige los archivos que quieres importar.';
const MUCHOS = 'Son demasiados archivos: importa hasta 200 a la vez.';
const SIN_FFMPEG = 'Hace falta ffmpeg en el equipo principal para preparar miniaturas.';
const conFfmpeg = 'navegador,yt-dlp,node,cloudflared,deckcraft,deckcraft-web,powerpoint'; // el arnés oculta ffmpeg salvo que se le deje ver

const hayFfmpeg = () => { try { execFileSync('ffmpeg', ['-version'], { stdio: 'ignore' }); return true; } catch { return false; } };
const sha = (ruta) => crypto.createHash('sha256').update(fs.readFileSync(ruta)).digest('hex');
const estadoDe = async (m, cookie) => (await m.pedir('/api/state', { cookie })).json();
const biblia = (texto) => `<bible><b n="Salmos"><c n="1"><v n="1">${texto}</v></c></b></bible>`;
const letra = (titulo) => `# Himnario\n## Pruebas\n### 1. ${titulo}\n**Estrofa 1**\nTexto inventado para probar.\n`;
const mp4Falso = () => Buffer.concat([Buffer.from([0, 0, 0, 0x18]), Buffer.from('ftypmp42'), Buffer.alloc(4), Buffer.from('mp42isom'), Buffer.alloc(2048, 7)]);

// Espera a que una tarea deje de estar en marcha: devuelve su ficha (o { state: 'done' } si ya se retiró de la lista).
async function terminar(m, cookie, tarea, vistos = [], ms = 30_000) {
  for (const fin = Date.now() + ms; Date.now() < fin; await sleep(50)) {
    const t = (await estadoDe(m, cookie)).jobs.list.find((j) => j.id === tarea);
    if (!t) return { state: 'done' };
    vistos.push(JSON.stringify(t));
    if (t.state !== 'running') return t;
  }
  throw new Error('La tarea no terminó en el tiempo dado');
}

async function importar(m, ventana, rutas, destino, lugar = 'lugar-0') {
  const r = await m.accion(ventana, 'archivos.importar', { lugar, rutas, destino });
  if (r.status !== 200) return { r };
  const vistos = [];
  const fin = await terminar(m, ventana, r.body.result.tarea, vistos);
  // La tarea la ve toda la red: nunca lleva los nombres de los archivos de la persona.
  for (const ruta of rutas) assert.equal(vistos.join('\n').includes(path.basename(ruta)), false, `la tarea dejó ver «${ruta}»`);
  return { r, fin };
}

test('importar: 20 fotos y un video a Medios, con los originales intactos y ningún archivo abierto', rust, async () => {
  const lugar = carpetaTemporal('importar-medios-');
  const rutas = [];
  const huellas = new Map();
  for (let i = 0; i < 20; i += 1) {
    const nombre = `foto-${String(i).padStart(2, '0')}.png`;
    fs.writeFileSync(path.join(lugar, nombre), makePng(16 + i, 16));
    rutas.push(nombre);
  }
  fs.mkdirSync(path.join(lugar, 'video'));
  fs.writeFileSync(path.join(lugar, 'video', 'Culto.mp4'), mp4Falso());
  rutas.push('video/Culto.mp4');
  for (const r of rutas) huellas.set(r, sha(path.join(lugar, r)));

  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const antes = await estadoDe(m, cookie);
    const { r, fin } = await importar(m, ventana, rutas, 'medios');
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.equal(fin.state, 'done', JSON.stringify(fin));

    const despues = await estadoDe(m, cookie);
    assert.equal(despues.media.images.length, antes.media.images.length + 20);
    assert.equal(despues.media.videos.length, antes.media.videos.length + 1);
    assert.equal(despues.media.videos.find((c) => c.name === 'Culto')?.kind, 'video');
    for (const [rel, huella] of huellas) assert.equal(sha(path.join(lugar, rel)), huella, `${rel} debe quedar intacto`);

    // Al terminar, el disco se puede quitar: Manna ya no tiene abierto ningún archivo de él.
    if (process.platform !== 'win32') {
      const abiertos = execFileSync('lsof', ['-p', String(m.proceso.pid), '-Fn'], { encoding: 'utf8' });
      assert.equal(abiertos.includes(fs.realpathSync(lugar)), false, 'quedó un archivo del lugar abierto');
    }
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('importar: una Biblia y una letra van a Contenido y se vuelven a leer solas; un nombre repetido nunca se sobrescribe', rust, async () => {
  const lugar = carpetaTemporal('importar-contenido-');
  fs.writeFileSync(path.join(lugar, 'Biblia Inventada.xmm'), biblia('Texto B, el que se importa.'));
  fs.writeFileSync(path.join(lugar, 'Titulos.md'), letra('Himno inventado'));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const base = path.dirname(m.datos);
    const dirBiblias = path.join(base, 'biblias');
    const original = path.join(lugar, 'Biblia Inventada.xmm');
    const huella = sha(original);

    let { r, fin } = await importar(m, ventana, ['Biblia Inventada.xmm'], 'biblias');
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.equal(fin.state, 'done', JSON.stringify(fin));
    assert.equal(sha(path.join(dirBiblias, 'Biblia Inventada.xmm')), huella);
    const version = await esperar(async () => (await estadoDe(m, cookie)).bible.versions.find((v) => v.id === 'biblia-inventada'), 8000, 100);
    assert.ok(version, 'la versión nueva debe aparecer sola en la lista de biblias');

    // Un nombre repetido: la que ya estaba no se toca y la nueva lleva « (2)», y luego « (3)».
    const previa = path.join(dirBiblias, 'Reina de prueba.xmm');
    fs.writeFileSync(previa, biblia('Texto A, el que ya estaba.'));
    fs.copyFileSync(original, path.join(lugar, 'Reina de prueba.xmm'));
    const antesA = sha(previa);
    for (const sufijo of [' (2)', ' (3)']) {
      ({ fin } = await importar(m, ventana, ['Reina de prueba.xmm'], 'biblias'));
      assert.equal(fin.state, 'done', JSON.stringify(fin));
      assert.equal(sha(path.join(dirBiblias, `Reina de prueba${sufijo}.xmm`)), huella);
    }
    assert.equal(sha(previa), antesA, 'lo que ya estaba no se sobrescribe');
    assert.equal(fs.readdirSync(dirBiblias).some((n) => n.endsWith('.parcial')), false, 'no deben quedar restos');
    assert.equal(sha(original), huella);

    // Una letra va a Himnario/letras.
    ({ fin } = await importar(m, ventana, ['Titulos.md'], 'letras'));
    assert.equal(fin.state, 'done', JSON.stringify(fin));
    assert.equal(fs.readFileSync(path.join(base, 'himnario', 'letras', 'Titulos.md'), 'utf8'), letra('Himno inventado'));
    ({ fin } = await importar(m, ventana, ['Titulos.md'], 'letras'));
    assert.equal(fs.existsSync(path.join(base, 'himnario', 'letras', 'Titulos (2).md')), true);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('importar: lo que no es del tipo del destino se rechaza con su motivo y no se copia nada', rust, async () => {
  const lugar = carpetaTemporal('importar-tipos-');
  const escribir = (n, c) => fs.writeFileSync(path.join(lugar, n), c);
  escribir('programa.xmm', Buffer.from('MZ\x90\0\x03\0\0\0\x04\0\0\0\xff\xff\0\0'));
  escribir('notas.txt', 'unas notas');
  escribir('foto.png', makePng(8, 8));
  escribir('Falso.png', 'esto no es una imagen');
  escribir('sin-himnos.md', 'Solo un texto cualquiera, sin himnos.');
  escribir('Informe.pdf', '%PDF-1.4\n');
  escribir('bueno.png', makePng(9, 9));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const base = path.dirname(m.datos);
    const antes = await estadoDe(m, cookie);
    const ev = m.eventos(ventana); // los nombres de lo rechazado le llegan solo a la ventana principal
    const nombresRechazados = async (tarea) => (await ev.esperar((e) => e.event === 'signal' && e.data?.archivos === 'importacion' && e.data.tarea === tarea)).data.fallidos;
    const MEDIO = /no es una imagen, un video ni un audio/;
    const casos = [
      ['programa.xmm', 'biblias', /una Biblia/], ['notas.txt', 'biblias', /una Biblia/], ['foto.png', 'biblias', /una Biblia/],
      ['programa.xmm', 'letras', /una letra/], ['sin-himnos.md', 'letras', /una letra/],
      ['notas.txt', 'medios', MEDIO], ['Falso.png', 'medios', MEDIO], ['programa.xmm', 'medios', MEDIO],
      ['Informe.pdf', 'medios', /Diapositivas/],
    ];
    for (const [archivo, destino, motivo] of casos) {
      const { r, fin } = await importar(m, ventana, [archivo], destino);
      assert.equal(r.status, 200, `${archivo} → ${destino}: ${JSON.stringify(r.body)}`);
      assert.equal(fin.state, 'error', `${archivo} → ${destino} debía rechazarse`);
      assert.match(fin.error, motivo, `${archivo} → ${destino}`);
      assert.deepEqual((await nombresRechazados(r.body.result.tarea)).map((f) => f.nombre), [archivo]);
    }
    assert.deepEqual(fs.readdirSync(path.join(base, 'biblias')).sort(), ['Reina Valera 1909.xmm', 'Versión de prueba.xmm']);
    assert.deepEqual(fs.readdirSync(path.join(base, 'himnario', 'letras')), []);
    const despues = await estadoDe(m, cookie);
    assert.equal(despues.media.images.length, antes.media.images.length);
    assert.equal(despues.media.videos.length, antes.media.videos.length);

    // En una orden con uno bueno y uno malo, el bueno entra y la tarea cuenta lo que falló.
    const { r, fin } = await importar(m, ventana, ['bueno.png', 'Falso.png'], 'medios');
    assert.equal(fin.state, 'error');
    assert.match(fin.error, /Se importaron 1 de 2/);
    assert.deepEqual((await nombresRechazados(r.body.result.tarea)).map((f) => f.nombre), ['Falso.png']);
    ev.cerrar();
    assert.equal((await estadoDe(m, cookie)).media.images.length, antes.media.images.length + 1);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('importar: rutas malas, ocultas, que salen del lugar o que no son archivos se rechazan antes de copiar', rust, async (t) => {
  const lugar = carpetaTemporal('importar-seguridad-');
  const fuera = carpetaTemporal('importar-fuera-');
  const datos = path.join(lugar, 'datos');
  fs.mkdirSync(datos);
  fs.writeFileSync(path.join(datos, 'secreto.png'), makePng(8, 8));
  fs.writeFileSync(path.join(lugar, '.oculto.png'), makePng(8, 8));
  fs.writeFileSync(path.join(fuera, 'ajena.png'), makePng(8, 8));
  fs.mkdirSync(path.join(lugar, 'carpeta'));
  fs.writeFileSync(path.join(lugar, 'foto.png'), makePng(8, 8));
  let enlaces = false;
  try { fs.symlinkSync(path.join(fuera, 'ajena.png'), path.join(lugar, 'atajo.png')); enlaces = true; } catch { /* sin permisos */ }
  let fifo = false;
  if (process.platform !== 'win32') { try { execFileSync('mkfifo', [path.join(lugar, 'tuberia.png')]); fifo = true; } catch { /* sin mkfifo */ } }

  const m = await arrancar({ env: { MANNA_DATA: datos, MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const antes = (await estadoDe(m, cookie)).media.images.length;
    const pedir = (payload) => m.accion(ventana, 'archivos.importar', { lugar: 'lugar-0', destino: 'medios', ...payload });
    const rechaza = async (payload, estado, texto, que) => {
      const r = await pedir(payload);
      assert.equal(r.status, estado, `${que}: ${JSON.stringify(r.body)}`);
      assert.equal(r.body.error, texto, que);
    };

    await rechaza({ rutas: [] }, 400, SIN_ELEGIR, 'sin rutas');
    await rechaza({ rutas: 'foto.png' }, 400, SIN_ELEGIR, 'rutas que no es una lista');
    await rechaza({ rutas: ['foto.png'], destino: 'otro' }, 400, DESTINO_MALO, 'destino malo');
    await rechaza({ rutas: Array.from({ length: 201 }, () => 'foto.png') }, 400, MUCHOS, '201 archivos');
    await rechaza({ rutas: ['../ajena.png'] }, 400, RUTA_MALA, 'subir de nivel');
    await rechaza({ rutas: ['/etc/hosts'] }, 400, RUTA_MALA, 'ruta absoluta');
    await rechaza({ rutas: [7] }, 400, RUTA_MALA, 'una ruta que no es texto');
    await rechaza({ rutas: [''] }, 400, RUTA_MALA, 'ruta vacía');
    await rechaza({ rutas: ['foto.png'], lugar: 'lugar-9' }, 404, SIN_LUGAR, 'lugar que no existe');
    await rechaza({ rutas: ['.oculto.png'] }, 404, SIN_ARCHIVO, 'archivo oculto');
    await rechaza({ rutas: ['datos/secreto.png'] }, 404, SIN_ARCHIVO, 'la carpeta de datos');
    await rechaza({ rutas: ['carpeta'] }, 404, SIN_ARCHIVO, 'una carpeta');
    await rechaza({ rutas: ['no-esta.png'] }, 404, SIN_ARCHIVO, 'un archivo que no existe');
    // Una sola mala echa atrás toda la orden: nada se copia.
    await rechaza({ rutas: ['foto.png', '.oculto.png'] }, 404, SIN_ARCHIVO, 'una buena y una oculta');
    if (enlaces) await rechaza({ rutas: ['atajo.png'] }, 404, SIN_ARCHIVO, 'un enlace que sale del lugar');
    else t.diagnostic('sin permisos para crear enlaces: falta el caso del enlace');
    if (fifo) await rechaza({ rutas: ['tuberia.png'] }, 404, SIN_ARCHIVO, 'una tubería (leerla dejaría a Manna esperando)');
    assert.equal((await estadoDe(m, cookie)).media.images.length, antes, 'no debía importarse nada');
    assert.equal(fs.readFileSync(path.join(fuera, 'ajena.png')).length > 0, true);
  } finally {
    await m.parar();
    limpiar(lugar);
    limpiar(fuera);
  }
});

test('importar: la misma ruta dos veces en una orden se copia una sola vez', rust, async () => {
  const lugar = carpetaTemporal('importar-repetida-');
  fs.writeFileSync(path.join(lugar, 'foto.png'), makePng(8, 8));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const antes = (await estadoDe(m, cookie)).media.images.length;
    const { fin } = await importar(m, ventana, ['foto.png', 'foto.png'], 'medios');
    assert.equal(fin.state, 'done');
    assert.equal((await estadoDe(m, cookie)).media.images.length, antes + 1);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

const medidasJpeg = (b) => {
  assert.equal(b[0] === 0xff && b[1] === 0xd8, true, 'no es un JPEG');
  for (let i = 2; i + 9 < b.length; i += 2 + b.readUInt16BE(i + 2)) {
    if (b[i] !== 0xff) break;
    if ([0xc0, 0xc1, 0xc2].includes(b[i + 1])) return { alto: b.readUInt16BE(i + 5), ancho: b.readUInt16BE(i + 7) };
  }
  throw new Error('JPEG sin medidas');
};
const traer = async (m, cookie, lugar, ruta, ancho) => {
  const r = await m.pedir(`/api/archivos/miniatura?lugar=${lugar}&ruta=${encodeURIComponent(ruta)}${ancho === undefined ? '' : `&ancho=${ancho}`}`, { cookie });
  return { status: r.status, tipo: r.headers.get('content-type'), cuerpo: Buffer.from(await r.arrayBuffer()) };
};
const textoDe = ({ cuerpo }) => { try { return JSON.parse(cuerpo.toString()).error; } catch { return cuerpo.toString(); } };

test('miniaturas: solo la ventana principal; sin la clave, desde otro navegador o desde la red es 403', rust, async (t) => {
  const lugar = carpetaTemporal('miniatura-403-');
  fs.writeFileSync(path.join(lugar, 'foto.png'), makePng(8, 8));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const ruta = '/api/archivos/miniatura?lugar=lugar-0&ruta=foto.png';
    for (const c of [undefined, cookie]) {
      const r = await m.pedir(ruta, { cookie: c });
      assert.equal(r.status, 403, c ? 'sin la clave' : 'sin sesión');
      assert.equal((await leerJson(r)).error, SOLO_VENTANA);
    }
    const { status } = await new Promise((ok, mal) => {
      http.get({ host: '127.0.0.1', port: m.port, path: ruta, headers: { host: 'ajeno.example', cookie: ventana } }, (res) => { res.resume(); ok({ status: res.statusCode }); }).on('error', mal);
    });
    assert.equal(status, 403, 'con un Host ajeno');
    if (m.urlRed) {
      const u = await m.accion(cookie, 'users.create', { name: 'Admin red', pin: '4321', admin: true });
      const cookieRed = await m.entrar({ role: 'control', user: u.body.result.id, pin: '4321' }, { desde: m.urlRed });
      const r = await pedirDesde(m.urlRed, ruta, { cookie: cookieRed });
      assert.equal(r.status, 403, 'desde la red con PIN');
      assert.equal(r.body.error, SOLO_VENTANA);
    } else t.diagnostic('sin red local: falta el caso de la red con PIN');
    // Con la ventana pasa la puerta: sin ffmpeg, el texto claro y 503.
    const sin = await traer(m, ventana, 'lugar-0', 'foto.png');
    assert.equal(sin.status, 503);
    assert.equal(textoDe(sin), SIN_FFMPEG);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('miniaturas: una imagen y un video, con ancho por defecto y tope, y la caché por ruta, tamaño y fecha', rust, async (t) => {
  if (!hayFfmpeg()) { t.skip('no hay ffmpeg en este equipo'); return; }
  const lugar = carpetaTemporal('miniatura-');
  fs.writeFileSync(path.join(lugar, 'grande.png'), makePng(1000, 600));
  fs.writeFileSync(path.join(lugar, 'chica.png'), makePng(100, 60));
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'testsrc=size=640x360:rate=10:duration=3', '-pix_fmt', 'yuv420p', path.join(lugar, 'culto.mp4')]);
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'testsrc=size=320x180:rate=10:duration=0.5', '-pix_fmt', 'yuv420p', path.join(lugar, 'corto.mp4')]);
  const m = await arrancar({ env: { MANNA_LUGARES: lugar, MANNA_FALTA: conFfmpeg } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const p = await traer(m, ventana, 'lugar-0', 'grande.png');
    assert.equal(p.status, 200, textoDe(p));
    assert.equal(p.tipo, 'image/jpeg');
    assert.equal(medidasJpeg(p.cuerpo).ancho, 320, 'el ancho por defecto');
    assert.equal(medidasJpeg((await traer(m, ventana, 'lugar-0', 'grande.png', 640)).cuerpo).ancho, 640);
    assert.equal(medidasJpeg((await traer(m, ventana, 'lugar-0', 'grande.png', 5000)).cuerpo).ancho, 640, 'tope de 640');
    assert.equal(medidasJpeg((await traer(m, ventana, 'lugar-0', 'grande.png', 'abc')).cuerpo).ancho, 320, 'un ancho que no es número usa el de siempre');
    assert.equal(medidasJpeg((await traer(m, ventana, 'lugar-0', 'chica.png', 640)).cuerpo).ancho, 100, 'no se agranda');

    // Un video: un cuadro hacia el segundo 1; si dura menos, el primero.
    for (const v of ['culto.mp4', 'corto.mp4']) {
      const r = await traer(m, ventana, 'lugar-0', v);
      assert.equal(r.status, 200, `${v}: ${textoDe(r)}`);
      assert.ok(medidasJpeg(r.cuerpo).ancho <= 320);
    }

    // La caché: la segunda vez sale sin ffmpeg, aunque ya no esté en el disco; si el original cambia, es otra miniatura.
    const cache = path.join(m.datos, 'tmp', 'miniaturas');
    assert.ok(fs.readdirSync(cache).filter((n) => n.endsWith('.jpg')).length >= 5, 'debe haber guardado en la caché');
    assert.equal(fs.readdirSync(cache).some((n) => n.endsWith('.parcial')), false);
    const igual = await traer(m, ventana, 'lugar-0', 'grande.png');
    assert.deepEqual(igual.cuerpo, p.cuerpo);
    fs.writeFileSync(path.join(lugar, 'grande.png'), makePng(900, 900));
    const otra = await traer(m, ventana, 'lugar-0', 'grande.png');
    assert.equal(medidasJpeg(otra.cuerpo).alto, 320);
    assert.notDeepEqual(otra.cuerpo, p.cuerpo);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('miniaturas: las mismas reglas que listar (oculto, datos, enlaces) y nada de lo que no es imagen ni video', rust, async (t) => {
  if (!hayFfmpeg()) { t.skip('no hay ffmpeg en este equipo'); return; }
  const lugar = carpetaTemporal('miniatura-reglas-');
  const fuera = carpetaTemporal('miniatura-fuera-');
  const datos = path.join(lugar, 'datos');
  fs.mkdirSync(datos);
  fs.writeFileSync(path.join(datos, 'secreto.png'), makePng(8, 8));
  fs.writeFileSync(path.join(lugar, '.oculta.png'), makePng(8, 8));
  fs.writeFileSync(path.join(fuera, 'ajena.png'), makePng(8, 8));
  fs.writeFileSync(path.join(lugar, 'notas.txt'), 'hola');
  fs.writeFileSync(path.join(lugar, 'Falsa.png'), 'esto no es una imagen');
  // Una lista de reproducción que dice ser un video: ffmpeg la seguiría a otros archivos o a la red.
  fs.writeFileSync(path.join(lugar, 'lista.mp4'), `#EXTM3U\n#EXTINF:1,\nfile://${path.join(fuera, 'ajena.png')}\n`);
  fs.mkdirSync(path.join(lugar, 'carpeta'));
  let enlaces = false;
  try { fs.symlinkSync(path.join(fuera, 'ajena.png'), path.join(lugar, 'atajo.png')); enlaces = true; } catch { /* sin permisos */ }
  const m = await arrancar({ env: { MANNA_DATA: datos, MANNA_LUGARES: lugar, MANNA_FALTA: conFfmpeg } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const casos = [
      ['.oculta.png', 404, SIN_ARCHIVO], ['datos/secreto.png', 404, SIN_ARCHIVO], ['carpeta', 404, SIN_ARCHIVO], ['no-esta.png', 404, SIN_ARCHIVO],
      ['../ajena.png', 400, RUTA_MALA], ['', 400, RUTA_MALA],
      ['notas.txt', 415, 'De ese tipo de archivo no se hace miniatura.'], ['Falsa.png', 415, 'Ese archivo no es una imagen ni un video que Manna conozca.'],
      ['lista.mp4', 415, 'Ese archivo no es una imagen ni un video que Manna conozca.'],
    ];
    if (enlaces) casos.push(['atajo.png', 404, SIN_ARCHIVO]);
    for (const [ruta, estado, texto] of casos) {
      const r = await traer(m, ventana, 'lugar-0', ruta);
      assert.equal(r.status, estado, `${ruta}: ${textoDe(r)}`);
      assert.equal(textoDe(r), texto, ruta);
    }
    const lugarMalo = await traer(m, ventana, 'lugar-9', 'x.png');
    assert.equal(lugarMalo.status, 404);
    assert.equal(textoDe(lugarMalo), SIN_LUGAR);
    assert.equal(fs.existsSync(path.join(m.datos, 'tmp', 'miniaturas')) ? fs.readdirSync(path.join(m.datos, 'tmp', 'miniaturas')).length : 0, 0, 'lo rechazado no deja nada en la caché');
  } finally {
    await m.parar();
    limpiar(lugar);
    limpiar(fuera);
  }
});

// «Añadir una carpeta…»: con MANNA_CARPETA_PRUEBA la persona «elige» sola, sin abrir ninguna ventana.
async function elegir(carpeta, comprobar, { datos } = {}) {
  const lugar = carpetaTemporal('elegir-');
  const m = await arrancar({ datos, env: { MANNA_LUGARES: lugar, MANNA_CARPETA_PRUEBA: carpeta(lugar) } });
  try {
    await comprobar(m, cookieVentana(m, await m.entrar()), lugar);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
}

test('archivos.favoritoElegir: la carpeta elegida en la ventana del sistema se guarda como favorita', favs || rust, async () => {
  await elegir((lugar) => { fs.mkdirSync(path.join(lugar, 'Bodas')); fs.writeFileSync(path.join(lugar, 'Bodas', 'a.png'), makePng(8, 8)); return path.join(lugar, 'Bodas'); }, async (m, ventana) => {
    const antes = (await lugaresDe(m, ventana)).length;
    const r = await m.accion(ventana, 'archivos.favoritoElegir');
    assert.equal(r.status, 200, JSON.stringify(r.body));
    const { id } = r.body.result;
    assert.deepEqual({ ...r.body.result }, { id, nombre: 'Bodas', tipo: 'favorito', disponible: true });
    // Elegir la misma otra vez no la duplica, y se recorre como cualquier lugar.
    assert.equal((await m.accion(ventana, 'archivos.favoritoElegir')).body.result.id, id);
    const lugares = await lugaresDe(m, ventana);
    assert.equal(lugares.length, antes + 1);
    assert.equal(JSON.stringify(lugares).includes(fs.realpathSync(BASE)), false, 'sin rutas del equipo');
    const dentro = await (await m.pedir(`/api/archivos?lugar=${id}`, { cookie: ventana })).json();
    assert.deepEqual(dentro.entradas.map((e) => e.nombre), ['a.png']);
  });
});

test('archivos.favoritoElegir: la raíz, la carpeta personal, lo oculto, los datos y lo que no es una carpeta se rechazan', favs || rust, async () => {
  const raiz = process.platform === 'win32' ? `${process.env.SystemDrive || 'C:'}\\` : '/';
  const casa = process.env.HOME || process.env.USERPROFILE;
  const rechazos = [
    [() => raiz, 400, /disco del sistema/],
    [() => casa, 400, /carpeta personal/],
    [(lugar) => { fs.mkdirSync(path.join(lugar, '.privada')); return path.join(lugar, '.privada'); }, 404, SIN_CARPETA],
    [(lugar) => { fs.writeFileSync(path.join(lugar, 'a.txt'), 'x'); return path.join(lugar, 'a.txt'); }, 404, SIN_CARPETA],
    [(lugar) => path.join(lugar, 'no-existe'), 404, SIN_CARPETA],
    [() => 'carpeta/relativa', 400, RUTA_MALA],
  ];
  for (const [carpeta, estado, texto] of rechazos) {
    await elegir(carpeta, async (m, ventana) => {
      const antes = await lugaresDe(m, ventana);
      const r = await m.accion(ventana, 'archivos.favoritoElegir');
      assert.equal(r.status, estado, JSON.stringify(r.body));
      assert.match(r.body.error, texto instanceof RegExp ? texto : new RegExp(`^${texto}$`));
      assert.deepEqual(await lugaresDe(m, ventana), antes, 'no debía guardarse nada');
    });
  }
  // La carpeta de datos de Manna y el perfil del navegador, aunque la persona los elija a mano.
  const lugar = carpetaTemporal('elegir-datos-');
  const datos = path.join(lugar, 'datos');
  fs.mkdirSync(path.join(datos, 'navegador-proyeccion'), { recursive: true });
  for (const sub of ['', 'navegador-proyeccion']) {
    const m = await arrancar({ datos, env: { MANNA_LUGARES: lugar, MANNA_CARPETA_PRUEBA: path.join(datos, sub) } });
    try {
      const ventana = cookieVentana(m, await m.entrar());
      const r = await m.accion(ventana, 'archivos.favoritoElegir');
      assert.equal(r.status, 404, `datos/${sub}`);
      assert.equal(r.body.error, SIN_CARPETA);
    } finally {
      await m.parar();
    }
  }
  limpiar(lugar);
});

test('archivos.favoritoElegir da 403 desde la red con PIN, sin la clave, con un Host ajeno y sin sesión', favs || rust, async (t) => {
  const lugar = carpetaTemporal('elegir-403-');
  fs.mkdirSync(path.join(lugar, 'fotos'));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar, MANNA_CARPETA_PRUEBA: path.join(lugar, 'fotos') } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    for (const c of [null, cookie]) {
      const r = await m.accion(c, 'archivos.favoritoElegir');
      assert.equal(r.status, 403, c ? 'sin la clave' : 'sin sesión');
      assert.equal(r.body.error, SOLO_VENTANA);
    }
    const { status } = await new Promise((ok, mal) => {
      const cuerpo = JSON.stringify({ type: 'archivos.favoritoElegir', payload: {} });
      const req = http.request({ host: '127.0.0.1', port: m.port, path: '/api/action', method: 'POST',
        headers: { host: 'ajeno.example', cookie: ventana, 'content-type': 'application/json', 'content-length': Buffer.byteLength(cuerpo) } },
      (res) => { res.resume(); ok({ status: res.statusCode }); });
      req.on('error', mal).end(cuerpo);
    });
    assert.equal(status, 403);
    if (m.urlRed) {
      const u = await m.accion(cookie, 'users.create', { name: 'Admin red', pin: '4321', admin: true });
      const cookieRed = await m.entrar({ role: 'control', user: u.body.result.id, pin: '4321' }, { desde: m.urlRed });
      const r = await pedirDesde(m.urlRed, '/api/action', { method: 'POST', cookie: cookieRed, body: { type: 'archivos.favoritoElegir', payload: {} } });
      assert.equal(r.status, 403, 'desde la red');
      assert.equal(r.body.error, SOLO_VENTANA);
    } else t.diagnostic('sin red local: falta el caso de la red con PIN');
    assert.equal((await lugaresDe(m, ventana)).some((l) => l.tipo === 'favorito'), false, 'nada se guardó');
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('miniaturas: no se preparan más de dos a la vez', rust, async (t) => {
  if (process.platform === 'win32') { t.skip('el ffmpeg de mentira es un guion de sh'); return; }
  const base = carpetaTemporal('miniatura-cola-');
  const datos = path.join(base, 'data');
  const herramientas = path.join(datos, 'herramientas');
  fs.mkdirSync(herramientas, { recursive: true });
  // Un ffmpeg de mentira, en la carpeta propia de Manna: apunta cuántos hay vivos a la vez y escribe un JPEG mínimo.
  fs.writeFileSync(path.join(herramientas, 'ffmpeg'), `#!/bin/sh
case "$1" in -version) echo "ffmpeg version 7.0 Copyright"; exit 0;; esac
aqui="$(dirname "$0")"
mkdir -p "$aqui/vivos"; : > "$aqui/vivos/$$"
ls "$aqui/vivos" | wc -l >> "$aqui/maximos.txt"
sleep 0.5
for ultimo; do :; done
printf '\\377\\330\\377\\331' > "$ultimo"
rm -f "$aqui/vivos/$$"
`, { mode: 0o755 });
  fs.writeFileSync(path.join(herramientas, 'ffprobe'), '#!/bin/sh\necho "ffprobe version 7.0 Copyright"\n', { mode: 0o755 });
  const lugar = path.join(base, 'fotos');
  fs.mkdirSync(lugar);
  for (let i = 0; i < 6; i += 1) fs.writeFileSync(path.join(lugar, `f${i}.png`), makePng(8 + i, 8));
  const m = await arrancar({ datos, env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const respuestas = await Promise.all([0, 1, 2, 3, 4, 5].map((i) => traer(m, ventana, 'lugar-0', `f${i}.png`)));
    for (const r of respuestas) assert.equal(r.status, 200, textoDe(r));
    const maximos = fs.readFileSync(path.join(herramientas, 'maximos.txt'), 'utf8').trim().split('\n').map(Number);
    assert.equal(maximos.length, 6);
    assert.equal(Math.max(...maximos), 2, `los vivos a la vez: ${maximos}`);
  } finally {
    await m.parar();
    limpiar(base);
  }
});

// --- Revisión de seguridad de V8b (2026-12-07) ---

// Un ffmpeg de mentira en la carpeta propia de Manna: `cuerpo` es lo que hace con su salida (último argumento).
function ffmpegDeMentira(base, cuerpo) {
  const datos = path.join(base, 'data');
  const herramientas = path.join(datos, 'herramientas');
  fs.mkdirSync(herramientas, { recursive: true });
  fs.writeFileSync(path.join(herramientas, 'ffmpeg'), `#!/bin/sh
case "$1" in -version) echo "ffmpeg version 7.0 Copyright"; exit 0;; esac
aqui="$(dirname "$0")"
${cuerpo}
`, { mode: 0o755 });
  fs.writeFileSync(path.join(herramientas, 'ffprobe'), '#!/bin/sh\necho "ffprobe version 7.0 Copyright"\n', { mode: 0o755 });
  return { datos, herramientas };
}
const CUENTA = `mkdir -p "$aqui/vivos"; : > "$aqui/vivos/$$"
ls "$aqui/vivos" | wc -l >> "$aqui/maximos.txt"
sleep 0.6
for ultimo; do :; done
printf '\\377\\330\\377\\331' > "$ultimo"
rm -f "$aqui/vivos/$$"`;

test('miniaturas: un nombre con «%02d» no deja que ffmpeg abra otros archivos', rust, async (t) => {
  if (!hayFfmpeg()) { t.skip('no hay ffmpeg en este equipo'); return; }
  const lugar = carpetaTemporal('miniatura-patron-');
  const fuera = carpetaTemporal('miniatura-patron-fuera-');
  fs.writeFileSync(path.join(lugar, 'foto%02d.png'), makePng(100, 60));
  fs.writeFileSync(path.join(fuera, 'ajena.png'), makePng(150, 90));
  // Con el demuxer de imágenes sin forzar, ffmpeg expande «%02d» y abre este enlace, que sale del lugar.
  try { fs.symlinkSync(path.join(fuera, 'ajena.png'), path.join(lugar, 'foto00.png')); } catch { t.skip('sin permisos para crear enlaces'); return; }
  const m = await arrancar({ env: { MANNA_LUGARES: lugar, MANNA_FALTA: conFfmpeg } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const r = await traer(m, ventana, 'lugar-0', 'foto%02d.png', 640);
    assert.equal(r.status, 200, textoDe(r));
    assert.equal(medidasJpeg(r.cuerpo).ancho, 100, 'la miniatura es de su archivo, no de otro');
  } finally {
    await m.parar();
    limpiar(lugar);
    limpiar(fuera);
  }
});

test('miniaturas: las peticiones canceladas no dejan pasar a más de dos ffmpeg a la vez', rust, async (t) => {
  if (process.platform === 'win32') { t.skip('el ffmpeg de mentira es un guion de sh'); return; }
  const base = carpetaTemporal('miniatura-cancelar-');
  const { datos, herramientas } = ffmpegDeMentira(base, CUENTA);
  const lugar = path.join(base, 'fotos');
  fs.mkdirSync(lugar);
  for (let i = 0; i < 6; i += 1) fs.writeFileSync(path.join(lugar, `f${i}.png`), makePng(8 + i, 8));
  const m = await arrancar({ datos, env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const url = (i) => `/api/archivos/miniatura?lugar=lugar-0&ruta=f${i}.png`;
    // Dos arrancan ffmpeg y el navegador las cancela; otras dos llegan justo después.
    const corte = new AbortController();
    const canceladas = [0, 1].map((i) => m.pedir(url(i), { cookie: ventana, signal: corte.signal }).catch(() => null));
    await sleep(250);
    corte.abort();
    await Promise.all(canceladas);
    const nuevas = await Promise.all([2, 3].map((i) => traer(m, ventana, 'lugar-0', `f${i}.png`)));
    for (const r of nuevas) assert.equal(r.status, 200, textoDe(r));
    await sleep(1500);
    const maximos = fs.readFileSync(path.join(herramientas, 'maximos.txt'), 'utf8').trim().split('\n').map(Number);
    assert.equal(maximos.length, 4);
    assert.ok(Math.max(...maximos) <= 2, `los vivos a la vez: ${maximos}`);
  } finally {
    await m.parar();
    limpiar(base);
  }
});

test('miniaturas: al cerrar Manna no queda ningún ffmpeg vivo', rust, async (t) => {
  if (process.platform === 'win32') { t.skip('el ffmpeg de mentira es un guion de sh'); return; }
  const base = carpetaTemporal('miniatura-cierre-');
  const { datos, herramientas } = ffmpegDeMentira(base, 'echo $$ > "$aqui/pid"\nsleep 30');
  const lugar = path.join(base, 'fotos');
  fs.mkdirSync(lugar);
  fs.writeFileSync(path.join(lugar, 'f.png'), makePng(8, 8));
  const m = await arrancar({ datos, env: { MANNA_LUGARES: lugar } });
  let pid;
  try {
    const ventana = cookieVentana(m, await m.entrar());
    m.pedir('/api/archivos/miniatura?lugar=lugar-0&ruta=f.png', { cookie: ventana }).catch(() => null);
    pid = Number(await esperar(() => { try { return fs.readFileSync(path.join(herramientas, 'pid'), 'utf8').trim(); } catch { return null; } }, 5000));
    assert.ok(pid > 0, 'ffmpeg debía haber arrancado');
  } finally {
    await m.parar();
  }
  const vivo = await esperar(() => { try { process.kill(pid, 0); return false; } catch { return true; } }, 3000);
  if (!vivo) { try { process.kill(pid, 'SIGKILL'); } catch { /* ya no */ } }
  assert.equal(vivo, true, 'quedó un ffmpeg vivo después de cerrar Manna');
  limpiar(base);
});

test('importar: lo que supera el tope de imagen, de Biblia o de letra se rechaza', rust, async () => {
  const lugar = carpetaTemporal('importar-topes-');
  const grande = (nombre, cabeza, bytes) => { const b = Buffer.alloc(bytes); cabeza.copy(b); fs.writeFileSync(path.join(lugar, nombre), b); };
  grande('enorme.png', makePng(8, 8).subarray(0, 33), 31 << 20);
  grande('enorme.xmm', Buffer.from(biblia('x')), 65 << 20);
  grande('enorme.md', Buffer.from(letra('x')), 5 << 20);
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    for (const [archivo, destino] of [['enorme.png', 'medios'], ['enorme.xmm', 'biblias'], ['enorme.md', 'letras']]) {
      const { r, fin } = await importar(m, ventana, [archivo], destino);
      assert.equal(r.status, 200);
      assert.equal(fin.state, 'error', `${archivo} debía rechazarse`);
      assert.match(fin.error, /demasiado|pesa/, archivo);
    }
    const base = path.dirname(m.datos);
    assert.equal(fs.readdirSync(path.join(base, 'biblias')).some((n) => n.startsWith('enorme')), false);
    assert.deepEqual(fs.readdirSync(path.join(base, 'himnario', 'letras')), []);
    assert.equal((await estadoDe(m, cookie)).media.images.length, 0);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('importar: el nombre con el que se copia a Contenido se limpia (reservados de Windows, controles, dirección del texto)', rust, async () => {
  const lugar = carpetaTemporal('importar-nombres-');
  // «:» no cabe en un nombre de Windows (abre un flujo alterno de NTFS): ese caso solo se prueba en Mac.
  const nombres = ['AUX.xmm', 'con.tabla.xmm', 'Bi‮bl‏ia.xmm', ...(process.platform === 'win32' ? [] : ['Salmos:1.xmm']), 'Punto. .xmm'];
  for (const n of nombres) fs.writeFileSync(path.join(lugar, n), biblia(`Texto de ${n}`));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const dir = path.join(path.dirname(m.datos), 'biblias');
    const antes = new Set(fs.readdirSync(dir));
    const { fin } = await importar(m, ventana, nombres, 'biblias');
    assert.equal(fin.state, 'done', JSON.stringify(fin));
    const nuevos = fs.readdirSync(dir).filter((n) => !antes.has(n));
    assert.equal(nuevos.length, nombres.length, nuevos.join('|'));
    for (const n of nuevos) {
      assert.doesNotMatch(n, /[\u0000-\u001f‎‏‪-‮⁦-⁩:<>"|?*\\]/u, n);
      assert.doesNotMatch(n, /^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i, n);
      assert.doesNotMatch(n, /[. ]\.xmm$/, n);
      assert.ok(n.endsWith('.xmm'), n);
    }
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('la señal con los nombres de lo que no se importó solo llega a la ventana principal', rust, async () => {
  const lugar = carpetaTemporal('importar-senal-');
  fs.writeFileSync(path.join(lugar, 'Secreto personal.png'), 'esto no es una imagen');
  const m = await arrancar({ env: { MANNA_LUGARES: lugar } });
  try {
    const cookie = await m.entrar();
    const ventana = cookieVentana(m, cookie);
    const otra = m.eventos(cookie); // el mismo equipo, pero sin la clave del arranque
    const propia = m.eventos(ventana);
    await sleep(300);
    const { r, fin } = await importar(m, ventana, ['Secreto personal.png'], 'medios');
    assert.equal(fin.state, 'error');
    const ev = await propia.esperar((e) => e.event === 'signal' && e.data?.archivos === 'importacion' && e.data.tarea === r.body.result.tarea);
    assert.equal(ev.data.fallidos[0].nombre, 'Secreto personal.png');
    await sleep(500);
    assert.equal(JSON.stringify(otra.recibidos).includes('Secreto personal'), false, 'una conexión sin la clave vio el nombre');
    assert.equal(otra.recibidos.some((e) => e.event === 'signal' && e.data?.archivos === 'importacion'), false);
    otra.cerrar();
    propia.cerrar();
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('archivos.favoritoElegir: dos llamadas a la vez abren una sola ventana', favs || rust, async () => {
  const lugar = carpetaTemporal('elegir-vez-');
  fs.mkdirSync(path.join(lugar, 'fotos'));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar, MANNA_CARPETA_PRUEBA: path.join(lugar, 'fotos'), MANNA_CARPETA_PRUEBA_DEMORA: '1500' } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const rs = await Promise.all([m.accion(ventana, 'archivos.favoritoElegir'), m.accion(ventana, 'archivos.favoritoElegir')]);
    assert.deepEqual(rs.map((r) => r.status).sort(), [200, 409], JSON.stringify(rs.map((r) => r.body)));
    assert.equal(rs.find((r) => r.status === 409).body.error, 'Ya hay una ventana abierta para elegir la carpeta.');
    // Al cerrarse la primera, se puede volver a abrir.
    assert.equal((await m.accion(ventana, 'archivos.favoritoElegir')).status, 200);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});

test('archivos.favoritoElegir: una carpeta dentro de otra oculta por el sistema se rechaza', favs || rust, async (t) => {
  if (process.platform !== 'darwin') { t.skip('la marca de oculto de macOS (UF_HIDDEN) solo se prueba en Mac'); return; }
  await elegir((lugar) => {
    fs.mkdirSync(path.join(lugar, 'Privado', 'sub', 'hondo'), { recursive: true });
    execFileSync('chflags', ['hidden', path.join(lugar, 'Privado')]);
    return path.join(lugar, 'Privado', 'sub', 'hondo');
  }, async (m, ventana) => {
    const r = await m.accion(ventana, 'archivos.favoritoElegir');
    assert.equal(r.status, 404, JSON.stringify(r.body));
    assert.equal(r.body.error, SIN_CARPETA);
  });
});

test('archivos.favoritoElegir: si se cancela la petición, la ventana sigue contando como abierta', favs || rust, async () => {
  const lugar = carpetaTemporal('elegir-cancelar-');
  fs.mkdirSync(path.join(lugar, 'fotos'));
  const m = await arrancar({ env: { MANNA_LUGARES: lugar, MANNA_CARPETA_PRUEBA: path.join(lugar, 'fotos'), MANNA_CARPETA_PRUEBA_DEMORA: '2000' } });
  try {
    const ventana = cookieVentana(m, await m.entrar());
    const corte = new AbortController();
    const primera = m.pedir('/api/action', { method: 'POST', cookie: ventana, headers: { 'content-type': 'application/json' }, body: JSON.stringify({ type: 'archivos.favoritoElegir', payload: {} }), signal: corte.signal }).catch(() => null);
    await sleep(300);
    corte.abort(); // el navegador cancela o recarga con la ventana todavía abierta
    await primera;
    await sleep(200);
    const segunda = await m.accion(ventana, 'archivos.favoritoElegir');
    assert.equal(segunda.status, 409, JSON.stringify(segunda.body));
    await sleep(2200); // al cerrarse de verdad, se puede abrir otra
    assert.equal((await m.accion(ventana, 'archivos.favoritoElegir')).status, 200);
  } finally {
    await m.parar();
    limpiar(lugar);
  }
});
