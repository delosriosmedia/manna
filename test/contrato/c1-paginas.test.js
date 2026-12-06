// Contrato C1: módulo Páginas web (web.add, POST /api/web, GET /paginas/:id, web.rename y web.remove).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';

const SIN_PERMISO = 'Esta función no tiene permiso para hacer eso.';

// Servidor local de mentira para probar web.add sin salir a internet (con y sin cabeceras de bloqueo).
async function servidorPaginas() {
  const srv = http.createServer((req, res) => {
    if (req.url === '/bloqueada') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'X-Frame-Options': 'DENY' });
      res.end('<html><body>Solo en su ventana</body></html>');
      return;
    }
    if (req.url === '/pesada') {
      // Contesta enseguida y manda la página sin terminar nunca: lo que decide va en las cabeceras.
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      const goteo = setInterval(() => res.write('<p>relleno</p>'.repeat(500)), 100);
      res.on('close', () => clearInterval(goteo));
      return;
    }
    if (req.url === '/csp') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Content-Security-Policy': "frame-ancestors 'none'" });
      res.end('<html><body>Bloqueada por CSP</body></html>');
      return;
    }
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    res.end('<html><body>Permitida</body></html>');
  });
  await new Promise((ok) => srv.listen(0, '127.0.0.1', ok));
  return {
    base: `http://127.0.0.1:${srv.address().port}`,
    cerrar: () => new Promise((ok) => { srv.close(ok); srv.closeAllConnections(); }),
  };
}

// Pendiente en Manna rust: curl baja la página entera; `--max-filesize` no sirve, porque corta también las redirecciones
// con cuerpo (2026-12-06). Falta leer la salida de curl mientras llega y cortarlo con el primer byte de la página.
const SKIP_CABECERAS = { skip: BAJO_PRUEBA === 'rust' && 'pendiente en Manna rust: cortar tras las cabeceras' };

test('web.add decide con las cabeceras, sin esperar a que termine la página', SKIP_CABECERAS, async () => {
  const srv = await servidorPaginas();
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const t0 = Date.now();
    const r = await m.accion(cookie, 'web.add', { url: `${srv.base}/pesada`, name: 'Pesada' });
    const ms = Date.now() - t0;
    assert.equal(r.status, 200);
    assert.equal(r.body.result.framable, true);
    assert.ok(ms < 4000, `tardó ${ms} ms: bajó la página entera en vez de cortar tras las cabeceras`);
  } finally {
    await m.parar();
    await srv.cerrar();
  }
});

test('web.add, web.rename y web.remove: direcciones permitidas, en su propia ventana, errores y permisos', async () => {
  const srv = await servidorPaginas();
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const alabanza = await m.entrar({ role: 'alabanza' });

    assert.equal((await m.accion(alabanza, 'web.add', { url: `${srv.base}/ok` })).status, 403);
    assert.equal((await m.accion(alabanza, 'web.rename', { id: 'x', name: 'A' })).status, 403);
    assert.equal((await m.accion(alabanza, 'web.remove', { id: 'x' })).status, 403);

    const urlMala = await m.accion(cookie, 'web.add', { url: 'esto no es una direccion' });
    assert.equal(urlMala.status, 400);
    assert.equal(urlMala.body.error, 'Escribe la dirección de la página, por ejemplo https://www.canva.com/…');

    const cerrada = await m.accion(cookie, 'web.add', { url: 'http://127.0.0.1:9/nada' });
    assert.equal(cerrada.status, 502);
    assert.equal(cerrada.body.error, 'No se pudo abrir esa dirección. Comprueba que está bien escrita y que el equipo principal tiene internet.');

    // Página que se deja mostrar dentro de Manna.
    const ok = await m.accion(cookie, 'web.add', { url: `${srv.base}/ok`, name: 'Juego bíblico' });
    assert.equal(ok.status, 200);
    const idOk = ok.body.result.id;
    assert.equal(ok.body.result.source, 'url');
    assert.equal(ok.body.result.name, 'Juego bíblico');
    assert.equal(ok.body.result.framable, true);

    // Páginas que prohíben incrustarse (X-Frame-Options y CSP frame-ancestors).
    const bloq = await m.accion(cookie, 'web.add', { url: `${srv.base}/bloqueada`, name: 'Canva bloqueada' });
    assert.equal(bloq.status, 200);
    assert.equal(bloq.body.result.framable, false);
    assert.match(bloq.body.result.subtitle, /en su propia ventana$/);

    const csp = await m.accion(cookie, 'web.add', { url: `${srv.base}/csp`, name: 'Con CSP' });
    assert.equal(csp.status, 200);
    assert.equal(csp.body.result.framable, false);

    // Renombrar y validaciones.
    const nombreVacio = await m.accion(cookie, 'web.rename', { id: idOk, name: '   ' });
    assert.equal(nombreVacio.status, 400);
    assert.equal(nombreVacio.body.error, 'Escribe un nombre.');

    const renMal = await m.accion(cookie, 'web.rename', { id: 'no-existe', name: 'Otro' });
    assert.equal(renMal.status, 404);
    assert.equal(renMal.body.error, 'Esa página ya no está en la biblioteca.');

    assert.equal((await m.accion(cookie, 'web.rename', { id: idOk, name: 'Dinámica inicial' })).status, 200);
    let estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.web.pages.find((p) => p.id === idOk).name, 'Dinámica inicial');

    // Eliminar y comprobar 404 al repetir.
    assert.equal((await m.accion(cookie, 'web.remove', { id: idOk })).status, 200);
    estado = await (await m.pedir('/api/state', { cookie })).json();
    assert.equal(estado.web.pages.some((p) => p.id === idOk), false);

    const borrada = await m.accion(cookie, 'web.remove', { id: idOk });
    assert.equal(borrada.status, 404);
    assert.equal(borrada.body.error, 'Esa página ya no está en la biblioteca.');
  } finally {
    await m.parar();
    await srv.cerrar();
  }
});

test('una página de internet en una capa espera a que su dirección conteste y se carga sola', async () => {
  const srv = await servidorPaginas();
  const puerto = Number(new URL(srv.base).port);
  const m = await arrancar({ env: { MANNA_CAPAS_REINTENTO_MS: '200' } });
  let otro = null;
  try {
    const cookie = await m.entrar();
    const id = (await m.accion(cookie, 'web.add', { url: `${srv.base}/ok`, name: 'Capa' })).body.result.id;
    await srv.cerrar();
    const lista = async () => (await (await m.pedir('/api/state', { cookie })).json()).layers.slots[0]?.ready;
    const hasta = async (fn, ms = 15000) => {
      for (const fin = Date.now() + ms; Date.now() < fin; await new Promise((ok) => setTimeout(ok, 100))) if (await fn()) return true;
      return false;
    };

    assert.equal((await m.accion(cookie, 'layers.set', { n: 1, kind: 'web', data: { id } })).status, 200);
    await new Promise((ok) => setTimeout(ok, 800));
    assert.equal(await lista(), false, 'sin respuesta no se carga: saldría la página de error del navegador');

    // La misma dirección vuelve a contestar: la capa se carga sola, sin tocarla.
    otro = http.createServer((req, res) => res.end('<html><body>Permitida</body></html>'));
    await new Promise((ok) => otro.listen(puerto, '127.0.0.1', ok));
    assert.ok(await hasta(async () => (await lista()) === true), 'cuando vuelve a contestar, se carga sola');
  } finally {
    await m.parar();
    if (otro) await new Promise((ok) => otro.close(ok));
  }
});

test('POST /api/web y GET /paginas/:id: archivo HTML encerrado, puente de flechas y permisos', async () => {
  const m = await arrancar();
  try {
    const sinSesion = await m.pedir('/api/web?name=Sin+sesion', {
      method: 'POST',
      body: '<!doctype html><html><body>Hola</body></html>',
    });
    assert.equal(sinSesion.status, 401);
    assert.equal((await sinSesion.json()).error, SIN_PERMISO);

    const alabanza = await m.entrar({ role: 'alabanza' });
    const denegado = await m.pedir('/api/web?name=Denegada', {
      method: 'POST',
      cookie: alabanza,
      body: '<!doctype html><html><body>Hola</body></html>',
    });
    assert.equal(denegado.status, 403);
    assert.equal((await denegado.json()).error, SIN_PERMISO);

    const cookie = await m.entrar();

    const noHtml = await m.pedir('/api/web?name=Texto', {
      method: 'POST',
      cookie,
      body: 'solo texto plano sin etiquetas',
    });
    assert.equal(noHtml.status, 415);
    assert.equal((await noHtml.json()).error, 'Ese archivo no es una página HTML.');

    const vacio = await m.pedir('/api/web?name=Vacia', { method: 'POST', cookie, body: '' });
    assert.equal(vacio.status, 400);
    assert.equal((await vacio.json()).error, 'El archivo está vacío.');

    const subida = await m.pedir('/api/web?name=Presentaci%C3%B3n+HTML', {
      method: 'POST',
      cookie,
      body: '<!doctype html><html><body><h1>Saludo</h1></body></html>',
    });
    assert.equal(subida.status, 200);
    const pagina = await subida.json();
    assert.equal(pagina.source, 'file');
    assert.equal(pagina.name, 'Presentación HTML');
    assert.equal(pagina.framable, true);
    assert.equal(pagina.url, `/paginas/${pagina.id}`);
    assert.equal(pagina.subtitle, 'Archivo HTML');

    // GET /paginas/:id sirve el archivo encerrado con sandbox y el puente de teclado.
    const servida = await m.pedir(`/paginas/${pagina.id}`);
    assert.equal(servida.status, 200);
    assert.match(servida.headers.get('content-type') || '', /text\/html;\s*charset=utf-8/i);
    assert.equal(servida.headers.get('content-security-policy'), 'sandbox allow-scripts');
    assert.equal(servida.headers.get('x-content-type-options'), 'nosniff');
    const html = await servida.text();
    assert.match(html, /<h1>Saludo<\/h1>/);
    assert.match(html, /ArrowRight/);

    const noExiste = await m.pedir('/paginas/inexistente');
    assert.equal(noExiste.status, 404);
    assert.equal((await noExiste.json()).error, 'Esa página ya no está.');

    // Proyectar el archivo y pasar con flechas.
    const proy = await m.accion(cookie, 'projection.show', { kind: 'web', data: { id: pagina.id } });
    assert.equal(proy.status, 200);
    assert.equal(proy.body.result.file, true);

    const flecha = await m.accion(cookie, 'projection.control', { key: 'ArrowRight' });
    assert.equal(flecha.status, 200);
    // La orden no devuelve nada: las teclas pulsadas quedan en los mandos en vivo, como las ve la interfaz.
    const vivo = (await (await m.pedir('/api/state', { cookie })).json()).live.state;
    assert.equal(vivo.count, 1);
    assert.deepEqual(vivo.presses, ['ArrowRight']);

    const teclaMala = await m.accion(cookie, 'projection.control', { key: 'Enter' });
    assert.equal(teclaMala.status, 400);
    assert.equal(teclaMala.body.error, 'Esa página no se puede pasar desde aquí.');

    // Al borrarla, /paginas/:id deja de existir.
    assert.equal((await m.accion(cookie, 'web.remove', { id: pagina.id })).status, 200);
    assert.equal((await m.pedir(`/paginas/${pagina.id}`)).status, 404);
  } finally {
    await m.parar();
  }
});

test('system.clean de páginas: borra los archivos HTML subidos y deja las direcciones', async () => {
  const srv = await servidorPaginas();
  const m = await arrancar();
  try {
    const cookie = await m.entrar();
    const url = (await m.accion(cookie, 'web.add', { url: `${srv.base}/ok`, name: 'Dirección' })).body.result.id;
    const subida = await m.pedir('/api/web?name=Archivo', { method: 'POST', cookie, body: '<!doctype html><html><body>Hola</body></html>' });
    const archivo = (await subida.json()).id;

    assert.equal((await m.accion(cookie, 'system.clean', { group: 'pages' })).status, 200);
    const ids = (await (await m.pedir('/api/state', { cookie })).json()).web.pages.map((p) => p.id);
    assert.deepEqual(ids, [url]);
    assert.equal((await m.pedir(`/paginas/${archivo}`)).status, 404);
  } finally {
    await m.parar();
    await srv.cerrar();
  }
});
