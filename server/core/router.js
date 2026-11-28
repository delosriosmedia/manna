import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

export class HttpError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.vtt': 'text/vtt; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.gif': 'image/gif',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.pdf': 'application/pdf',
  '.wasm': 'application/wasm',
  // Chrome reproduce un .mov con H.264 si se le entrega como MP4.
  '.mp4': 'video/mp4',
  '.m4v': 'video/mp4',
  '.mov': 'video/mp4',
  '.webm': 'video/webm',
  // Estos no los reproduce cualquier navegador, pero el del equipo principal a veces sí (ver Medios).
  '.mkv': 'video/x-matroska',
  '.3gp': 'video/3gpp',
  '.mp3': 'audio/mpeg',
  '.m4a': 'audio/mp4',
  '.aac': 'audio/aac',
  '.wav': 'audio/wav',
  '.ogg': 'audio/ogg',
  '.oga': 'audio/ogg',
  '.opus': 'audio/ogg',
  '.flac': 'audio/flac',
};

export const LOOPBACK = new Set(['127.0.0.1', '::1', '::ffff:127.0.0.1']);
// Un túnel o un proxy abierto en este mismo equipo (cloudflared) entrega desde 127.0.0.1 lo que en
// realidad llega de fuera, y lo marca con estas cabeceras: eso no es el equipo principal.
const FORWARDED = ['x-forwarded-for', 'x-forwarded-proto', 'forwarded', 'x-real-ip', 'cf-connecting-ip', 'cf-ray'];
const TOO_BIG = 'El archivo o la petición es demasiado grande.';
// Desde internet (lo que llega reenviado por el túnel) todo pide sesión, salvo la interfaz misma y lo
// necesario para entrar con el PIN: así nadie de fuera ve el contenido de la iglesia.
const OPEN_FROM_INTERNET = new Set(['/api/session', '/api/session/alta', '/api/ping']);
const LOGIN = 'Escribe el PIN de Manna para entrar.';

function readBody(req, res, limit) {
  return new Promise((resolve, reject) => {
    // Lo que dice de entrada que pasa del límite no se lee: se responde y se corta la conexión, como en saveBody. Si se
    // cortaba antes de responder, el navegador no recibía el aviso, solo «se cerró la conexión».
    if (Number(req.headers['content-length']) > limit) {
      res.setHeader('Connection', 'close');
      reject(new HttpError(413, TOO_BIG));
      return;
    }
    const chunks = [];
    let size = 0;
    req.on('data', (chunk) => {
      size += chunk.length;
      if (size > limit) {
        reject(new HttpError(413, TOO_BIG));
        req.destroy();
      } else chunks.push(chunk);
    });
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

// Guarda el cuerpo de la petición directamente en disco, sin tenerlo entero en memoria:
// así se puede subir un video de varios gigas. Escribe en un archivo provisional y solo al
// terminar le da su nombre, para que nunca quede un archivo a medias. Devuelve el tamaño.
function saveBody(req, res, file, limit) {
  return new Promise((resolve, reject) => {
    if (Number(req.headers['content-length']) > limit) {
      // No se lee lo que falta por llegar: se responde y se corta la conexión.
      res.setHeader('Connection', 'close');
      reject(new HttpError(413, TOO_BIG));
      return;
    }
    const partial = `${file}.parcial`;
    fs.mkdirSync(path.dirname(file), { recursive: true });
    const out = fs.createWriteStream(partial);
    let size = 0;
    let failed = false;
    const fail = (err) => {
      if (failed) return;
      failed = true;
      req.unpipe(out);
      out.destroy();
      fs.rm(partial, { force: true }, () => {});
      reject(err);
    };
    req.on('data', (chunk) => {
      size += chunk.length;
      if (size > limit) {
        res.setHeader('Connection', 'close');
        fail(new HttpError(413, TOO_BIG));
      }
    });
    req.on('aborted', () => fail(new HttpError(400, 'La subida se interrumpió.')));
    req.on('error', fail);
    out.on('error', fail);
    out.on('finish', () => {
      if (failed) return;
      if (!size) {
        fail(new HttpError(400, 'El archivo está vacío.'));
        return;
      }
      fs.rename(partial, file, (err) => (err ? fail(err) : resolve(size)));
    });
    req.pipe(out);
  });
}

// Interpreta la cabecera Range ("bytes=0-499", "bytes=500-", "bytes=-500"), que es lo que
// usa un video para saltar a un punto sin descargar el archivo entero.
// Devuelve { start, end } (ambos incluidos); null si no pide un trozo (se envía entero);
// false si pide un trozo que no existe.
export function parseRange(header, size) {
  const m = /^bytes=(\d*)-(\d*)$/.exec(String(header || '').trim());
  if (!m || (!m[1] && !m[2])) return null;
  if (!m[1]) {
    const last = Number(m[2]);
    return last > 0 && size > 0 ? { start: Math.max(0, size - last), end: size - 1 } : false;
  }
  const start = Number(m[1]);
  const end = m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
  return start < size && start <= end ? { start, end } : false;
}

// La interfaz (texto) se envía comprimida si el navegador lo acepta (S3-6). Se comprime una vez por archivo: la entrada
// guarda su tamaño y fecha, y se rehace si cambian, así nunca queda una versión vieja.
const COMPRESSIBLE = new Set(['.js', '.mjs', '.css', '.html', '.json', '.svg']);
const MIN_GZIP = 1024;
const gzipped = new Map(); // ruta → { stamp, body }
function gzipOf(file, stat) {
  const stamp = `${stat.size}-${stat.mtimeMs}`;
  const hit = gzipped.get(file);
  if (hit?.stamp === stamp) return hit.body;
  const body = zlib.gzipSync(fs.readFileSync(file));
  gzipped.set(file, { stamp, body });
  return body;
}

// Envía un archivo. Atiende trozos (Range) y evita reenviar lo que el navegador ya tiene (ETag).
// Devuelve false si el archivo no existe.
function sendFile(req, res, file) {
  let stat;
  try { stat = fs.statSync(file); } catch { return false; }
  if (!stat.isFile()) return false;
  const etag = `"${stat.size.toString(16)}-${Math.round(stat.mtimeMs).toString(16)}"`;
  const headers = {
    'Content-Type': MIME[path.extname(file).toLowerCase()] || 'application/octet-stream',
    'Cache-Control': 'no-cache',
    'X-Content-Type-Options': 'nosniff',
    'Accept-Ranges': 'bytes',
    ETag: etag,
  };
  const text = COMPRESSIBLE.has(path.extname(file).toLowerCase());
  if (text) headers.Vary = 'Accept-Encoding';
  let packed = null;
  // Sin Range (un trozo no se comprime), no es la API y pesa lo bastante para que valga la pena.
  if (text && !req.headers.range && !String(req.url).startsWith('/api/') && stat.size > MIN_GZIP && /\bgzip\b/.test(req.headers['accept-encoding'] || '')) {
    try { packed = gzipOf(file, stat); } catch { /* sigue sin comprimir */ }
    if (packed) Object.assign(headers, { ETag: `${etag.slice(0, -1)}-gz"`, 'Content-Encoding': 'gzip' });
  }
  if (req.headers['if-none-match'] === headers.ETag) {
    res.writeHead(304, headers);
    res.end();
    return true;
  }
  if (packed) {
    res.writeHead(200, { ...headers, 'Content-Length': packed.length });
    res.end(req.method === 'HEAD' ? undefined : packed);
    return true;
  }
  // Si el archivo cambió desde que el navegador pidió el primer trozo, se envía entero.
  const stale = req.headers['if-range'] && req.headers['if-range'] !== etag;
  const range = stale ? null : parseRange(req.headers.range, stat.size);
  if (range === false) {
    res.writeHead(416, { ...headers, 'Content-Range': `bytes */${stat.size}` });
    res.end();
    return true;
  }
  if (range) {
    res.writeHead(206, { ...headers, 'Content-Range': `bytes ${range.start}-${range.end}/${stat.size}`, 'Content-Length': range.end - range.start + 1 });
  } else {
    res.writeHead(200, { ...headers, 'Content-Length': stat.size });
  }
  if (req.method === 'HEAD') {
    res.end();
    return true;
  }
  // Nunca más bytes de los anunciados: si el archivo creció entre stat y la lectura (alguien lo reescribió), la
  // respuesta seguiría siendo válida. Pasó en las pruebas el 2026-10-17 («Response does not match the HTTP/1.1 protocol»).
  if (!stat.size) {
    res.end();
    return true;
  }
  const stream = fs.createReadStream(file, range || { start: 0, end: stat.size - 1 });
  stream.on('error', () => res.destroy());
  // Al saltar dentro de un video el navegador abandona la petición anterior: se suelta el archivo.
  res.on('close', () => stream.destroy());
  stream.pipe(res);
  return true;
}

// refuse(): con un texto, se rechaza (409) todo lo que no es una lectura, salvo abrir sesión, el aviso del sonido y
// las órdenes (que filtra la propia ruta de órdenes). Lo usa el bloqueo de «otro Manna en la red».
// (Lo del superadministrador, también con la iglesia suspendida: para volver a activarla, fase 39.)
const OPEN_WHILE_REFUSED = new Set(['/api/session', '/api/events/sound', '/api/action', '/api/nube/super/ajustes', '/api/nube/super/acceso']);
export function createRouter({ webDir, sessions, cloud = false, refuse = () => null }) {
  const routes = [];
  const mounts = []; // carpetas de contenido servidas bajo un prefijo: { prefix: '/media/', dir }

  // route('GET', '/api/bible/:id/books', handler). El handler devuelve un objeto (se envía como JSON)
  // o undefined si ya respondió por su cuenta.
  function route(method, pattern, handler) {
    const keys = [];
    const rx = new RegExp(`^${pattern.replace(/:([a-zA-Z]+)/g, (_, k) => { keys.push(k); return '([^/]+)'; })}$`);
    routes.push({ method, rx, keys, handler });
  }

  // mount('/himnario/', carpeta): sirve los archivos de esa carpeta bajo ese prefijo. La carpeta puede ser una función
  // que la dice en cada petición: la de contenido se puede cambiar con Manna abierto (fase 29).
  function mount(prefix, dir) {
    mounts.push({ prefix, dir });
  }

  function sendJson(res, status, body) {
    res.writeHead(status, { 'Content-Type': MIME['.json'], 'Cache-Control': 'no-store' });
    res.end(JSON.stringify(body));
  }

  function serveFrom(req, res, baseDir, relPath) {
    const file = path.join(baseDir, relPath);
    if (!file.startsWith(baseDir + path.sep)) return false;
    // Un enlace simbólico que lleve fuera de la carpeta no se sigue (auditoría de la fase 9, cerrado en la 36).
    let real;
    try { real = fs.realpathSync(file); } catch { return false; }
    if (!real.startsWith(fs.realpathSync(baseDir) + path.sep)) return false;
    return sendFile(req, res, file);
  }

  function serveStatic(pathname, req, res, locked) {
    let rel;
    try { rel = decodeURIComponent(pathname); } catch { return false; }
    const mounted = mounts.find((m) => rel.startsWith(m.prefix));
    if (mounted && locked) throw new HttpError(401, LOGIN);
    if (mounted) return serveFrom(req, res, path.resolve(typeof mounted.dir === 'function' ? mounted.dir() : mounted.dir), rel.slice(mounted.prefix.length));
    if (rel === '/') rel = '/index.html';
    else if (!path.extname(rel)) rel += '.html';
    return serveFrom(req, res, webDir, rel.slice(1));
  }

  async function handle(req, res) {
    // Una dirección que no se puede leer («//», con una barra de más) lanzaba aquí, fuera del try, y cerraba Manna
    // entero, antes de mirar ninguna sesión (auditoría integral, S5-02).
    let url;
    try { url = new URL(req.url, 'http://localhost'); } catch { return sendJson(res, 400, { error: 'Dirección no válida.' }); }
    // En la nube todo llega de internet, aunque no traiga las cabeceras: no hay equipo principal y todo pide ingreso.
    const internet = cloud || FORWARDED.some((name) => name in req.headers);
    const isLocal = !internet && LOOPBACK.has(req.socket.remoteAddress);
    const reads = req.method === 'GET' || req.method === 'HEAD';
    const session = sessions.fromRequest(req);
    try {
      // Una página de otro sitio (también de otro puerto o subdominio: «same-site»), o una de las encerradas que sirve
      // Manna (origen «null»), no da órdenes.
      if (!reads && (req.headers.origin === 'null' || ['cross-site', 'same-site'].includes(req.headers['sec-fetch-site']))) throw new HttpError(403, 'Esa orden no viene de Manna.');
      if (!reads && !OPEN_WHILE_REFUSED.has(url.pathname) && refuse()) throw new HttpError(409, refuse());
      for (const r of routes) {
        if (r.method !== req.method) continue;
        const m = r.rx.exec(url.pathname);
        if (!m) continue;
        // Lo de /api/nube/ lo pide el equipo de la iglesia a su nube, sin sesión: se autoriza con su código o su clave.
        if (internet && !session && !OPEN_FROM_INTERNET.has(url.pathname) && !url.pathname.startsWith('/api/nube/')) throw new HttpError(401, LOGIN);
        const params = {};
        r.keys.forEach((k, i) => { params[k] = decodeURIComponent(m[i + 1]); });
        const ctx = {
          req, res, params,
          query: url.searchParams,
          isLocal,
          internet,
          // Lo que llega por el túnel viene de 127.0.0.1: se usa la dirección que dice Cloudflare (para el bloqueo del PIN).
          // En la nube, la última que añadió el proxy del hosting: las anteriores las puede escribir cualquiera.
          ip: (cloud ? String(req.headers['x-forwarded-for'] || '').split(',').pop().trim() : internet && String(req.headers['cf-connecting-ip'] || '').trim()) || req.socket.remoteAddress,
          session,
          async json() {
            if (!/^application\/json/.test(req.headers['content-type'] || '')) throw new HttpError(415, 'Se esperaba JSON.');
            const raw = await readBody(req, res, 1024 * 1024);
            try { return JSON.parse(raw.toString('utf8') || '{}'); } catch { throw new HttpError(400, 'JSON no válido.'); }
          },
          // Cuerpo pequeño, en memoria. Para archivos, save().
          raw: (limit) => readBody(req, res, limit),
          // Guarda el cuerpo en un archivo, sin límite de memoria. Devuelve el tamaño en bytes.
          save: (file, limit) => saveBody(req, res, file, limit),
          // Responde con un archivo del equipo (con saltos, para video y audio).
          file(absolute) {
            if (!sendFile(req, res, absolute)) throw new HttpError(404, 'Ese archivo ya no está disponible.');
          },
          require(permission) {
            if (!permission) return;
            if (!sessions.can(ctx.session, permission)) {
              throw new HttpError(ctx.session ? 403 : 401, 'Esta función no tiene permiso para hacer eso.');
            }
          },
        };
        const body = await r.handler(ctx);
        if (body !== undefined && !res.headersSent) sendJson(res, 200, body);
        return;
      }
      if (reads && !url.pathname.startsWith('/api/') && serveStatic(url.pathname, req, res, internet && !session)) return;
      // Una dirección de /api/ que no existe suele ser una interfaz más nueva que el servidor abierto.
      sendJson(res, 404, { error: url.pathname.startsWith('/api/') ? 'Manna no reconoce esa orden. Si acabas de actualizarlo, reinícialo desde Ajustes.' : 'No encontrado.' });
    } catch (err) {
      if (!(err instanceof HttpError)) console.error(err);
      if (!res.headersSent) sendJson(res, err.status || 500, { error: err.status ? err.message : 'Algo falló en Manna. Inténtalo de nuevo; si sigue pasando, reinicia Manna desde Ajustes.' });
    }
  }

  return { route, mount, handle };
}
