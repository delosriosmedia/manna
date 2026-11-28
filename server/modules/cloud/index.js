import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { HttpError } from '../../core/router.js';
import { cleanName } from '../../core/names.js';
import { changesOf, mergeSets, setVersion } from '../../core/sync.js';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { createContent } from './contenido.js';

// El equipo oficial y su nube (fase 37, partes 1 y 2; decisión 63). El mismo módulo en los dos lados:
// - en la nube (app.cloud), «Administrar la iglesia» da un código de 6 cifras que dura 10 minutos; con él, un equipo
//   se empareja y recibe una clave propia (de la que la nube guarda solo la huella). Emparejar otro equipo lo hace el
//   oficial, y el anterior queda bloqueado;
// - en el equipo de la iglesia, Ajustes → Nube empareja, guarda la clave en data/nube.json (nunca en el estado) y
//   pregunta cada minuto si sigue siendo el oficial. Si ya no lo es, arranca de nuevo bloqueado, como cuando hay otro
//   Manna en la red (fase 21), hasta que se vuelva a emparejar. Sin internet no se entera y sigue funcionando.
// Los usuarios (parte 3, decisión 63) viven en la nube: al emparejarse por primera vez, el equipo sube los suyos (los
// que tengan el nombre de uno de la nube pasan a ser ese, con sus órdenes); después el equipo guarda una copia (para
// dejar entrar sin internet) y la trae cuando cambia, y ahí ya no se cambian.
// Los órdenes, los textos y los favoritos del himnario (parte 4, core/sync.js) van en los dos sentidos: el equipo manda
// lo suyo, la nube lo junta con lo suyo (de cada uno gana el último cambio) y le devuelve el resultado. Con los dos
// encendidos, un cambio llega al otro lado en segundos: el del equipo, a los 2 s; el de la nube, porque el equipo le
// deja hecha una pregunta («avísame si algo cambia») que ella contesta en cuanto cambia.
// El equipo llama siempre a la nube (está detrás del router de la iglesia); la nube nunca lo llama a él.

const CODE_MS = 10 * 60_000;
const CODE_TRIES = 10; // fallos con un mismo código antes de anularlo
const ONLINE_MS = 150_000; // sin noticias del equipo en 2,5 minutos, se da por apagado
const WAIT_MS = 25_000; // lo que la nube espera, como mucho, a que algo cambie antes de contestar
const PUSH_MS = 2000; // un cambio del equipo sale a los 2 s (si llegan varios seguidos, juntos)
const INSTALL_MS = 24 * 3600_000; // lo que dura el código del instalador emparejado (decisión 64)
const INSTALLERS = { windows: 'Instalar-Manna-Windows.exe', mac: 'Instalar-Manna-Mac.pkg' };
export const HYMNALS = ['nube', 'completo'];
// El «idioma» de lo que va y viene entre el equipo y su nube (fase 37, parte 7): se sube cuando cambia su forma. Con
// uno distinto no se sincroniza: el equipo lo dice y sigue en local (decisiones 57 y 58). El himnario sigue sirviendo.
export const PROTOCOL = 1;
// Lo que el equipo oficial puede bajar de R2: las biblias y el himnario, nada más.
export const contentKey = (key) => typeof key === 'string' && /^(Biblias|Himnario\/(videos|letras|diapositivas))\//.test(key) && !key.split('/').some((p) => !p || p === '.' || p === '..');
// El equipo de una iglesia desde internet (regla del dueño, 2026-10-29): servidor-<iglesia> en el dominio de su nube
// (nv.manna-iglesia.es → https://servidor-nv.manna-iglesia.es). Sin dominio (una IP o localhost), ninguna.
// Si la hora del equipo va desfasada más de 5 minutos de la de la nube (contando la ida y la vuelta), qué decir: en la
// sincronización gana el cambio más reciente, y con el reloj atrasado una edición de la iglesia perdía (S5-12).
export function clockWarning(cloudNow, sentAt, receivedAt) {
  if (!Number.isFinite(cloudNow)) return null;
  const off = (sentAt + receivedAt) / 2 - cloudNow;
  if (Math.abs(off) < 5 * 60_000) return null;
  return `La hora de este equipo va ${Math.round(Math.abs(off) / 60_000)} minutos ${off < 0 ? 'atrasada' : 'adelantada'}: corrígela en el sistema, o un cambio del orden puede perderse al sincronizar.`;
}

export function serverUrl(host) {
  const m = /^([a-z0-9-]+)\.((?:[a-z0-9-]+\.)*[a-z]{2,})$/i.exec(String(host).split(':')[0]);
  return m ? `https://servidor-${m[1]}.${m[2]}` : null;
}
// Lo que se sincroniza y el módulo que lo tiene (cada uno ofrece sync: { export, apply }).
const SETS = { orders: (app) => app.services.order?.sync, texts: (app) => app.services.texts?.sync, favorites: (app) => app.services.hymns?.sync };
// Lo que se sube desde casa y baja el equipo (decisión 64): imágenes, videos y audios, y presentaciones.
const transfers = (app) => [app.services.media?.transfer, app.services.slides?.transfer].filter(Boolean);
const LABELS = { orders: 'órdenes', texts: 'textos', favorites: 'favoritos' };
// Para el registro (manna.log): por qué falló algo que se pidió a la nube.
const reasonOf = (err) => (err?.name === 'TimeoutError' ? 'no contestó a tiempo' : [err?.message, err?.cause?.code].filter(Boolean).join(' · ') || 'sin detalle');
const exportAll = (app) => Object.fromEntries(Object.entries(SETS).map(([name, of]) => [name, of(app)?.export()]).filter(([, set]) => set));
const CHECK_MS = 60_000;
const hash = (text) => crypto.createHash('sha256').update(String(text)).digest('hex');
// La huella de la lista de usuarios: si cambia, el equipo trae la lista.
const versionOf = (records) => hash(JSON.stringify(records)).slice(0, 16);
const same = (a, b) => typeof a === 'string' && typeof b === 'string' && a.length === b.length && crypto.timingSafeEqual(Buffer.from(a), Buffer.from(b));

export default function setup(app) {
  if (app.cloud) cloudSide(app);
  else churchSide(app);
}

// ---- En la nube ----
function cloudSide(app) {
  const { store } = app;
  const saved = app.storage('equipos', { official: null, former: [], code: null, installs: [] });
  saved.data.installs ||= [];
  const view = () => {
    const o = saved.data.official;
    return {
      official: o && { name: o.name, paired: o.paired, lastSeen: o.lastSeen, version: o.version, online: Date.now() - o.lastSeen < ONLINE_MS },
      codeUntil: saved.data.code?.until > Date.now() ? saved.data.code.until : null,
    };
  };
  store.register('cloud', view());
  // Solo se publica si la vista cambió: el reloj la mira cada minuto aunque nada haya pasado.
  let published = JSON.stringify(store.get('cloud'));
  const publish = () => {
    const now = view();
    const text = JSON.stringify(now);
    if (text === published) return;
    published = text;
    store.set('cloud', now);
  };
  // «Conectado» depende del reloj: se vuelve a mirar cada minuto.
  const timer = setInterval(publish, 60_000);
  timer.unref();
  app.onClose(() => clearInterval(timer));
  const host = (ctx) => String(ctx.req.headers.host || '').trim().slice(0, 100);
  // La clave del túnel del equipo de la iglesia (S56): la pone el dueño en el hosting y el equipo oficial la recibe al
  // emparejarse y en cada comprobación, con la dirección de la regla servidor-<iglesia>.
  const tunnelOf = (ctx) => (process.env.MANNA_TUNEL_CLAVE ? { token: process.env.MANNA_TUNEL_CLAVE, url: serverUrl(host(ctx)) || '' } : null);

  app.action('cloud.code', { permission: 'users.manage' }, () => {
    const code = String(crypto.randomInt(0, 1_000_000)).padStart(6, '0');
    saved.data.code = { hash: hash(code), until: Date.now() + CODE_MS, fails: 0 };
    saved.save();
    publish();
    return { code, until: saved.data.code.until };
  });

  // El instalador emparejado (decisión 64): el de la última versión publicada, con la dirección de esta nube y un código
  // de un solo uso (dura un día) en su nombre. El instalador se lo deja al equipo, que se empareja con él al abrirse,
  // sin preguntar por el equipo oficial anterior: el administrador ya vio el aviso al bajarlo.
  const fetched = new Map(); // sistema → { at, body }: lo traído de GitHub, durante una hora
  async function installer(so) {
    const got = fetched.get(so);
    if (got && Date.now() - got.at < 3600_000) return got.body;
    const base = process.env.MANNA_INSTALADORES_URL || 'https://github.com/delosriosmedia/manna/releases/latest/download';
    const res = await fetch(`${base}/${INSTALLERS[so]}`, { signal: AbortSignal.timeout(60_000) }).catch(() => null);
    if (!res?.ok) throw new HttpError(502, 'No se pudo traer el instalador de Manna. Vuelve a intentarlo en un momento.');
    const body = Buffer.from(await res.arrayBuffer());
    fetched.set(so, { at: Date.now(), body });
    return body;
  }
  app.route('GET', '/api/nube/instalador', async (ctx) => {
    ctx.require('users.manage');
    const so = ctx.query.get('so');
    const hymnal = ctx.query.get('himnario');
    const id = String(ctx.query.get('id') || '');
    if (!INSTALLERS[so] || !HYMNALS.includes(hymnal) || !/^[a-f0-9]{16,64}$/.test(id)) throw new HttpError(400, 'Falta elegir el sistema o el himnario.');
    const body = await installer(so);
    const code = crypto.randomBytes(6).toString('hex');
    saved.data.installs = [...saved.data.installs.filter((i) => i.until > Date.now() && i.id !== id), { id, hash: hash(code), until: Date.now() + INSTALL_MS, hymnal }].slice(-20);
    saved.save();
    ctx.res.writeHead(200, {
      'Content-Type': 'application/octet-stream', 'Content-Length': body.length, 'Cache-Control': 'no-store',
      'Content-Disposition': `attachment; filename="Instalar-Manna-${host(ctx).replace(/[^a-z0-9.-]/gi, '')}-${code}${path.extname(INSTALLERS[so])}"`,
    });
    ctx.res.end(body);
  });
  // La portada (fase 37, parte 6): ¿está encendido el equipo de la iglesia? Si quien pregunta sale a internet por la misma
  // dirección que el equipo, está en la red de la iglesia: se le da la dirección de dentro; si no, la de internet, si la hay.
  app.route('GET', '/api/nube/portada', (ctx) => {
    const o = saved.data.official;
    if (!o || Date.now() - o.lastSeen > ONLINE_MS) return { online: false };
    return { online: true, here: o.ip && o.ip === ctx.ip ? o.lan || null : null, tunnel: o.tunnel || null };
  });

  // ¿Se instaló con el instalador que bajó ese navegador, y ese equipo sigue siendo el oficial? Con su versión y la de
  // la nube: si la de la nube es más nueva, la portada ofrece actualizarlo.
  app.route('GET', '/api/nube/instalado', (ctx) => {
    const o = saved.data.official;
    const installed = Boolean(o?.install) && o.install === ctx.query.get('id');
    return { installed, version: installed ? o.version || null : null, latest: store.get('system')?.version || null };
  });
  // El instalador de siempre, sin código: pone al día el Manna ya instalado y no lo vuelve a emparejar.
  app.route('GET', '/api/nube/actualizador', async (ctx) => {
    const so = ctx.query.get('so');
    if (!INSTALLERS[so]) throw new HttpError(400, 'Falta el sistema del equipo.');
    const body = await installer(so);
    ctx.res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': body.length, 'Cache-Control': 'no-store', 'Content-Disposition': `attachment; filename="${INSTALLERS[so]}"` });
    ctx.res.end(body);
  });

  // Lo pide el equipo, sin sesión: lo autoriza el código (o el del instalador). Con otro equipo ya oficial, primero
  // pregunta (conflict).
  app.route('POST', '/api/nube/emparejar', async (ctx) => {
    const { code, install, id, name, version, confirm } = await ctx.json();
    let installed = null;
    if (install != null) {
      installed = saved.data.installs.find((i) => i.until > Date.now() && same(hash(String(install).trim()), i.hash));
      if (!installed) throw new HttpError(410, 'Ese instalador ya se usó o caducó: baja otro desde la nube de tu iglesia.');
    } else {
      const pending = saved.data.code;
      if (!pending || pending.until < Date.now()) throw new HttpError(410, 'Ese código ya no sirve: pide otro en «Administrar la iglesia» → Equipo.');
      if (!same(hash(String(code ?? '').trim()), pending.hash)) {
        pending.fails += 1;
        if (pending.fails >= CODE_TRIES) saved.data.code = null;
        saved.save();
        publish();
        throw new HttpError(401, 'Ese no es el código que da «Administrar la iglesia».');
      }
    }
    if (typeof id !== 'string' || !/^[a-f0-9]{8,64}$/.test(id)) throw new HttpError(400, 'Falta el identificador del equipo.');
    const current = saved.data.official;
    if (current && current.id !== id && confirm !== true && !installed) return { conflict: { name: current.name, paired: current.paired } };
    const token = crypto.randomBytes(32).toString('hex');
    const now = Date.now();
    const label = cleanName(name, 60) || 'Equipo de la iglesia';
    if (current && current.id !== id) saved.data.former.push({ id: current.id, name: current.name, tokenHash: current.tokenHash, replaced: now, by: label });
    saved.data.former = saved.data.former.filter((f) => f.id !== id).slice(-20);
    saved.data.official = { id, name: label, tokenHash: hash(token), paired: now, lastSeen: now, version: String(version ?? '').slice(0, 20), install: installed?.id };
    if (installed) saved.data.installs = saved.data.installs.filter((i) => i !== installed);
    else saved.data.code = null;
    saved.save();
    publish();
    return { token, church: host(ctx), hymnal: installed?.hymnal || null, tunnel: tunnelOf(ctx) };
  });

  // ¿Lo pide el equipo oficial? Por su clave.
  const keyOf = (ctx) => {
    const key = /^Bearer ([a-f0-9]{64})$/.exec(ctx.req.headers.authorization || '')?.[1];
    return key ? hash(key) : '';
  };
  const official = (ctx) => {
    const o = saved.data.official;
    if (!o || !same(keyOf(ctx), o.tokenHash)) throw new HttpError(401, 'La nube no reconoce este equipo: vuelve a emparejarlo.');
    return o;
  };
  // Pruebas: MANNA_NUBE_PROTOCOLO y MANNA_NUBE_VERSION hacen hablar a la nube otro idioma o tener otra versión.
  const speaks = () => Number(process.env.MANNA_NUBE_PROTOCOLO) || PROTOCOL;
  // Lo que se sincroniza, solo con el mismo idioma (sin la cabecera, un equipo de antes de la 1.55: el 1).
  const speaking = (ctx) => {
    const o = official(ctx);
    if ((Number(ctx.req.headers['x-manna-protocolo']) || 1) !== speaks()) throw new HttpError(409, 'Este equipo y la nube tienen versiones distintas de Manna: se sincronizarán cuando tengan la misma.');
    return o;
  };
  const users = app.sessions.users;

  // Lo pregunta el equipo cada minuto, con su clave: ¿sigo siendo el oficial? Con la huella de los usuarios.
  app.route('GET', '/api/nube/estado', (ctx) => {
    const mine = keyOf(ctx);
    const o = saved.data.official;
    if (o && same(mine, o.tokenHash)) {
      // Suspendida por el superadministrador (fase 39): el equipo sigue en local, sin sincronizar.
      if (app.suspended) return { official: true, suspended: true, church: host(ctx) };
      o.lastSeen = Date.now();
      o.version = String(ctx.req.headers['x-manna-version'] || o.version).slice(0, 20);
      // Para la portada (fase 37, parte 6): por dónde se llega al equipo dentro de la iglesia (una dirección de red local)
      // y desde internet (su conexión por internet, si está encendida), y desde qué dirección pública habla con la nube.
      const lan = String(ctx.req.headers['x-manna-lan'] || '');
      const tunnel = String(ctx.req.headers['x-manna-tunel'] || '');
      o.lan = /^http:\/\/(10|172\.(1[6-9]|2\d|3[01])|192\.168)(\.\d{1,3}){2,3}(:\d{2,5})?$/.test(lan) ? lan : null;
      o.tunnel = /^https:\/\/[a-z0-9.-]+$/i.test(tunnel) ? tunnel : null;
      o.ip = ctx.ip;
      saved.save();
      publish();
      return { now: Date.now(), official: true, church: host(ctx), users: versionOf(users.records()), data: versionNow(), settings: app.services.church?.settings(), tunnel: tunnelOf(ctx),
        version: process.env.MANNA_NUBE_VERSION || store.get('system')?.version, protocol: speaks() };
    }
    const former = saved.data.former.find((f) => same(mine, f.tokenHash));
    if (former) return { official: false, replaced: { by: former.by, at: former.replaced }, church: host(ctx) };
    throw new HttpError(401, 'La nube no reconoce este equipo: vuelve a emparejarlo.');
  });

  // Lo que se sincroniza: el equipo manda lo suyo y la última vez que se pusieron de acuerdo; la nube lo junta con lo
  // suyo, se queda el resultado y se lo devuelve, con los conflictos (decisión 63, C).
  const versionNow = () => setVersion(exportAll(app));
  app.route('POST', '/api/nube/sincronizar', async (ctx) => {
    speaking(ctx);
    const { since, sets } = await ctx.json();
    const out = {};
    let conflicts = [];
    for (const [name, of] of Object.entries(SETS)) {
      const service = of(app);
      if (!service || !sets?.[name]) continue;
      const mine = service.export();
      const merged = mergeSets(mine, sets[name], { since: Number(since) || 0 });
      const found = name === 'orders' ? merged.conflicts.map((c) => ({ id: c.id, where: c.kept === 'mine' ? 'la nube' : 'la iglesia' })) : [];
      if (setVersion({ x: mine }) !== setVersion({ x: merged }) || found.length) {
        service.apply({ records: merged.records, deleted: merged.deleted }, found);
        const said = changesOf(LABELS[name], mine, merged, name === 'orders');
        if (said) console.log(`Del equipo de la iglesia: ${said}${found.length ? ` (${found.length} con conflicto)` : ''}.`);
      }
      out[name] = { records: merged.records, deleted: merged.deleted };
      conflicts = conflicts.concat(found);
    }
    return { sets: out, conflicts, version: versionNow() };
  });
  // «Avísame si algo cambia»: contesta en cuanto lo sincronizado cambia, o a los 25 s con lo mismo.
  const waiting = new Set();
  app.route('GET', '/api/nube/esperar', async (ctx) => {
    speaking(ctx);
    const seen = String(ctx.query.get('v') || '');
    if (versionNow() !== seen) return { version: versionNow() };
    return new Promise((resolve) => {
      const done = () => { waiting.delete(done); clearTimeout(timer); resolve({ version: versionNow() }); };
      const timer = setTimeout(done, WAIT_MS);
      waiting.add(done);
      ctx.req.on('close', () => { waiting.delete(done); clearTimeout(timer); });
    });
  });
  let last = null;
  store.on('change', (ns) => {
    if (!['orders', 'texts', 'hymns'].includes(ns) || !waiting.size) return;
    const now = versionNow();
    if (now === last) return;
    last = now;
    for (const done of [...waiting]) done();
  });

  // El himnario y las biblias para el equipo oficial (decisión 64): la lista de R2 (se guarda una hora: listar tarda
  // unos 20 s) y enlaces que caducan para bajarlos.
  let listing = null;
  app.route('GET', '/api/nube/contenido', async (ctx) => {
    official(ctx);
    if (!app.r2) throw new HttpError(404, 'Esta nube no tiene el himnario.');
    if (!listing || Date.now() - listing.at > 3600_000) {
      listing = { at: Date.now(), files: app.r2.list().then((all) => all.filter(({ key }) => contentKey(key)).map(({ key, size }) => ({ key, size }))) };
      listing.files.catch(() => { listing = null; });
    }
    return { files: await listing.files };
  });
  app.route('POST', '/api/nube/enlaces', async (ctx) => {
    official(ctx);
    if (!app.r2) throw new HttpError(404, 'Esta nube no tiene el himnario.');
    const { keys } = await ctx.json();
    if (!Array.isArray(keys) || keys.length > 100 || !keys.every(contentKey)) throw new HttpError(400, 'Esos archivos no son del himnario ni de las biblias.');
    return { links: Object.fromEntries(keys.map((key) => [key, app.r2.link(key)])) };
  });

  // Lo que se subió desde casa y espera al equipo (decisión 64): la lista, cada archivo (solo los de esa lista) y el
  // «recibido», tras el que la nube borra lo que pesa y se queda con la ficha y la miniatura.
  const pendingItems = () => transfers(app).flatMap((t) => t.pending()).map((item) => ({
    ...item, files: Object.entries(item.files).filter(([, file]) => file).map(([name, file]) => ({ name, path: file, size: fs.statSync(path.join(app.dataDir, file), { throwIfNoEntry: false })?.size ?? 0 })),
  }));
  app.route('GET', '/api/nube/archivos', (ctx) => {
    speaking(ctx);
    return { items: pendingItems() };
  });
  app.route('GET', '/api/nube/archivo', (ctx) => {
    speaking(ctx);
    const wanted = String(ctx.query.get('ruta') || '');
    if (!pendingItems().some((item) => item.files.some((f) => f.path === wanted))) throw new HttpError(404, 'Ese archivo no espera a la iglesia.');
    ctx.file(path.join(app.dataDir, wanted));
  });
  app.route('POST', '/api/nube/archivos/recibidos', async (ctx) => {
    speaking(ctx);
    const { ids } = await ctx.json();
    if (!Array.isArray(ids) || ids.length > 500) throw new HttpError(400, 'Falta la lista de lo recibido.');
    for (const id of ids) for (const t of transfers(app)) if (typeof id === 'string' && t.has(id)) t.delivered(id);
    return { ok: true };
  });

  // La biblioteca del equipo (decisión 64): la lista, con las categorías, y las miniaturas que falten. La nube la muestra
  // como «en la iglesia», para añadirla al orden desde casa; los archivos se quedan en la iglesia.
  app.route('POST', '/api/nube/biblioteca', async (ctx) => {
    speaking(ctx);
    const { items, categories } = await ctx.json();
    if (!Array.isArray(items) || items.length > 5000) throw new HttpError(400, 'Falta la lista de la biblioteca.');
    const valid = items.filter((x) => typeof x?.id === 'string' && /^[a-f0-9]{6,32}$/.test(x.id) && typeof x.type === 'string' && x.entry && typeof x.entry === 'object');
    for (const t of transfers(app)) t.mirror(valid.filter((x) => t.types.includes(x.type)));
    if (Array.isArray(categories)) app.services.media?.categories.replace(categories);
    return { want: transfers(app).flatMap((t) => t.lacking()) };
  });
  app.route('POST', '/api/nube/biblioteca/miniatura', async (ctx) => {
    speaking(ctx);
    const id = String(ctx.query.get('id') || '');
    const buffer = await ctx.raw(600 * 1024);
    if (!transfers(app).some((t) => t.has(id) && t.thumb(id, buffer))) throw new HttpError(415, 'Esa miniatura no es de nada que esté en la iglesia.');
    return { ok: true };
  });

  // Los usuarios: la copia del equipo, y los que sube el equipo la primera vez que se empareja.
  app.route('GET', '/api/nube/usuarios', (ctx) => {
    speaking(ctx);
    const list = users.records();
    // claimed: si ya tiene administrador; una lista de fábrica (se le perdió o se le dañó la suya) no se copia (N1-3-1).
    return { version: versionOf(list), list, claimed: users.claimed() };
  });
  app.route('POST', '/api/nube/usuarios', async (ctx) => {
    speaking(ctx);
    const { list } = await ctx.json();
    if (!Array.isArray(list) || list.length > 500) throw new HttpError(400, 'Falta la lista de usuarios.');
    const same = users.merge(list);
    app.services.users?.publish();
    return { same };
  });
}

// ---- En el equipo de la iglesia ----
function churchSide(app) {
  const { store } = app;
  const { version } = JSON.parse(fs.readFileSync(path.join(app.rootDir, 'package.json'), 'utf8'));
  const saved = app.storage('nube', { url: '', token: '', church: '', paired: 0, replaced: null, usersUp: false, users: '', syncedAt: 0, synced: '', cloudData: '', hymnal: null });
  // status: off (sin emparejar), on, offline (sin conexión con la nube), unknown (la nube no lo reconoce), replaced,
  // suspended, version (versiones distintas: no sincroniza) y updating (poniéndose al día con la versión de la nube).
  // hymnal: cómo tiene el himnario (nube o completo, decisión 64); content: lo que está bajando ({ done, total, failed }).
  store.register('cloud', { church: saved.data.token ? saved.data.church : '', url: saved.data.token ? saved.data.url : '', paired: saved.data.token ? saved.data.paired : 0,
    status: saved.data.replaced ? 'replaced' : saved.data.token ? 'offline' : 'off', lastSeen: null, error: null, hymnal: saved.data.hymnal, content: null });
  const set = (patch) => store.set('cloud', patch);
  // Cómo se presenta ante su nube: su clave, su versión y el idioma de la sincronización.
  const auth = () => ({ authorization: `Bearer ${saved.data.token}`, 'x-manna-version': version, 'x-manna-protocolo': String(PROTOCOL) });
  // Bloqueado porque otro equipo pasó a ser el oficial (lo lee server/app.js al arrancar).
  const blocked = () => saved.data.replaced && { replaced: true, church: saved.data.church, by: saved.data.replaced.by, at: saved.data.replaced.at };

  // Arranca de nuevo para que lo bloqueado (o lo desbloqueado) valga entero: proyección, nombre en la red, túnel.
  const restartAs = (state) => {
    if (app.restart) setTimeout(() => app.restart(), 300);
    else app.services.network?.publishBlocked(state);
  };

  const ask = (method, route, body, ms = 20_000) => fetch(`${saved.data.url}${route}`, {
    method, headers: { ...auth(), ...(body && { 'content-type': 'application/json' }) },
    ...(body && { body: JSON.stringify(body) }), signal: AbortSignal.timeout(ms),
  }).then(async (res) => {
    const out = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(out.error || `La nube respondió ${res.status}.`);
    return out;
  });
  // El himnario y las biblias de la nube (decisión 64, cloud/contenido.js).
  // Con un tope corto: un himno que se proyecta desde la nube espera este enlace, y con internet lento esperaba de más (S5-09).
  const link = async (key) => (await ask('POST', '/api/nube/enlaces', { keys: [key] }, 8000)).links[key];
  const content = createContent(app, { ask, link, mode: () => saved.data.hymnal, onProgress: (progress) => set({ content: progress }) });
  let filled = 0; // cuándo se puso al día por última vez (cada media hora, o en cuanto algo lo pide)
  const fillSoon = () => { filled = 0; };
  const users = app.sessions.users;
  // La primera vez, los del equipo suben (el que ya está en la nube con su nombre se queda, y sus órdenes pasan a él);
  // luego, la lista de la nube pasa a ser la del equipo. Los órdenes de quien ya no está pasan al administrador.
  async function syncUsers() {
    let cloudList = await ask('GET', '/api/nube/usuarios');
    // Una nube sin administrador (se le perdió o se le dañó la lista): copiarla dejaría a todos sin poder entrar en un
    // minuto. El equipo se queda con la suya y lo dice (N1-3-1 de la auditoría integral).
    if (cloudList.claimed === false) {
      console.error('Nube: su lista de usuarios no tiene administrador; no se copia.');
      return 'La nube no tiene administrador: revisa «Administrar la iglesia». Este equipo sigue con sus usuarios.';
    }
    // Una nube rehecha (ninguna persona en común con el equipo): los del equipo suben otra vez, en vez de borrarse (N1-3-2).
    const mine = users.records();
    if (saved.data.usersUp && !cloudList.list?.some((u) => mine.some((m) => m.id === u.id))) saved.data.usersUp = false;
    if (!saved.data.usersUp) {
      const { same } = await ask('POST', '/api/nube/usuarios', { list: mine });
      for (const [from, to] of Object.entries(same || {})) app.services.order?.reassign(from, to);
      saved.data.usersUp = true;
      saved.save();
      console.log(`Nube: los usuarios de este equipo subieron a la nube (${users.list().length}).`);
      cloudList = await ask('GET', '/api/nube/usuarios');
    }
    const { version: theirs, list } = cloudList;
    const before = users.list();
    const { gone, repinned } = users.replace(list);
    for (const id of gone) app.services.order?.reassign(id, users.firstAdmin().id);
    for (const id of repinned) app.sessions.closeUser(id); // le cambiaron el PIN en la nube: vuelve a escribirlo (N1-3-3)
    const names = (some) => some.map((u) => `«${u.name}»`).join(', ');
    const added = users.list().filter((u) => !before.some((b) => b.id === u.id));
    const removed = before.filter((b) => gone.includes(b.id));
    console.log(`Nube: usuarios copiados de la nube (${users.list().length})${added.length ? `; entraron ${names(added)}` : ''}${removed.length ? `; se quitaron ${names(removed)} (sus órdenes pasan a «${users.firstAdmin().name}»)` : ''}.`);
    saved.data.users = theirs;
    saved.save();
    app.services.users?.publish();
  }

  // Los órdenes, los textos y los favoritos: manda lo suyo, recibe lo juntado y lo vuelve a juntar con lo de aquí (por si
  // algo cambió mientras tanto). Una sincronización a la vez; si se pide otra durante, se hace al terminar.
  let syncing = null;
  let again = false;
  const live = () => Boolean(saved.data.token) && !saved.data.replaced;
  let apart = null; // con versiones distintas de la nube, lo que se dice (parte 7)
  const syncs = () => live() && !apart;
  // motive: por qué, para el registro (la revisión de cada minuto, un aviso de la nube, un cambio aquí).
  function syncData(motive = 'hubo un cambio durante la anterior') {
    if (!syncs()) return Promise.resolve();
    if (syncing) { again = true; return syncing; }
    syncing = (async () => {
      const sentAt = Date.now();
      const res = await ask('POST', '/api/nube/sincronizar', { since: saved.data.syncedAt, sets: exportAll(app) });
      const said = [];
      for (const [name, of] of Object.entries(SETS)) {
        const service = of(app);
        if (!service || !res.sets?.[name]) continue;
        const here = service.export();
        const merged = mergeSets(here, res.sets[name]);
        const found = name === 'orders' ? res.conflicts || [] : [];
        if (setVersion({ x: here }) !== setVersion({ x: merged }) || found.length) {
          service.apply({ records: merged.records, deleted: merged.deleted }, found);
          // Si el servicio conservó algo (el orden en uso que se borró desde la nube, N1-2-1), otra vuelta lo sube.
          if (setVersion({ x: service.export() }) !== setVersion({ x: merged })) again = true;
          said.push(changesOf(LABELS[name], here, merged, name === 'orders') + (found.length ? ` (${found.length} con conflicto)` : ''));
        }
      }
      Object.assign(saved.data, { syncedAt: sentAt, synced: setVersion(exportAll(app)), cloudData: res.version });
      saved.save();
      fillSoon();
      const changes = said.filter(Boolean);
      console.log(`Nube: sincronizado (${motive}) en ${Date.now() - sentAt} ms${changes.length ? `: ${changes.join(' · ')}` : ', sin cambios aquí'}.`);
    })().catch((err) => {
      console.error(`Nube: no se pudo sincronizar (${motive}): ${reasonOf(err)}`);
      throw err;
    }).finally(() => {
      syncing = null;
      if (again) { again = false; syncData().catch(() => {}); }
    });
    return syncing;
  }
  // Un cambio de aquí sale a los 2 s (si de verdad cambió algo desde la última vez).
  let pushTimer = null;
  store.on('change', (ns) => {
    if (!['orders', 'texts', 'hymns'].includes(ns) || !syncs()) return;
    clearTimeout(pushTimer);
    pushTimer = setTimeout(() => {
      if (setVersion(exportAll(app)) !== saved.data.synced) syncData('cambio en este equipo').catch(() => {});
    }, PUSH_MS);
    pushTimer.unref?.();
  });
  // Lo de la nube llega en cuanto cambia: el equipo le deja hecha la pregunta y la repite al recibir la respuesta.
  let waitingFor = null;
  async function waitLoop() {
    if (waitingFor) return;
    waitingFor = new AbortController();
    const { signal } = waitingFor;
    let failed = false; // para apuntar solo el primer fallo seguido, no uno cada 30 s
    while (syncs() && !signal.aborted) {
      try {
        const res = await fetch(`${saved.data.url}/api/nube/esperar?v=${encodeURIComponent(saved.data.cloudData)}`, {
          headers: auth(), signal: AbortSignal.any([signal, AbortSignal.timeout(WAIT_MS + 15_000)]),
        });
        const body = await res.json().catch(() => ({}));
        if (!res.ok) throw new Error(body.error || String(res.status));
        if (failed) console.log('Nube: el aviso de cambios volvió a funcionar.');
        failed = false;
        if (body.version && body.version !== saved.data.cloudData) await syncData('aviso de la nube');
      } catch (err) {
        if (signal.aborted) break;
        if (!failed) console.error(`Nube: el aviso de cambios falló (${reasonOf(err)}): se reintenta cada 30 s.`);
        failed = true;
        await new Promise((resolve) => { setTimeout(resolve, 30_000).unref?.(); });
      }
    }
    waitingFor = null;
  }
  app.onClose(() => waitingFor?.abort());

  let starting = true; // la primera comprobación de este arranque
  async function check() {
    const atStart = starting;
    starting = false;
    await pairFromInstaller();
    if (!saved.data.token || saved.data.replaced) return;
    const started = Date.now();
    const took = () => `${Date.now() - started} ms`;
    try {
      // Con sus direcciones, para la portada de la nube: la de la red de la iglesia y, si está encendida, la de internet.
      const { addresses } = store.get('system') || {};
      const net = store.get('internet') || {};
      const res = await fetch(`${saved.data.url}/api/nube/estado`, {
        headers: { ...auth(), 'x-manna-lan': addresses?.[0] || '', 'x-manna-tunel': net.status === 'on' ? net.url || '' : '' },
        signal: AbortSignal.timeout(15_000),
      });
      const body = await res.json().catch(() => ({}));
      const clock = clockWarning(body.now, started, Date.now());
      if (res.status === 401) {
        console.log(`Nube: la nube no reconoce este equipo (${took()}).`);
        return set({ status: 'unknown', error: body.error || 'La nube no reconoce este equipo: vuelve a emparejarlo.' });
      }
      if (!res.ok) {
        console.log(`Nube: la nube respondió ${res.status} (${took()})${body.error ? `: ${body.error}` : '.'}`);
        return set({ status: 'offline', error: body.error || `La nube respondió ${res.status}.` });
      }
      if (body.replaced) {
        saved.data.replaced = { by: cleanName(body.replaced.by, 60), at: Number(body.replaced.at) || Date.now() };
        saved.save();
        saved.flush();
        console.log(`Otro equipo («${saved.data.replaced.by}») es ahora el oficial de ${saved.data.church}: este queda bloqueado hasta que se vuelva a emparejar.`);
        set({ status: 'replaced', error: null });
        return restartAs(blocked());
      }
      if (body.suspended) {
        console.log(`Nube: la iglesia está suspendida; este equipo sigue en local (${took()}).`);
        return set({ status: 'suspended', lastSeen: Date.now(), error: null });
      }
      console.log(`Nube: revisión${atStart ? ' al arrancar' : ''} bien en ${took()} (la nube tiene la ${body.version || '?'}).`);
      // La misma versión (parte 7, decisiones 57 y 58): si la nube tiene una más nueva, el equipo se pone al día al
      // encenderse, antes de que lo use nadie, como con «Actualizar ahora» pero sin preguntar. Nunca con Manna abierto
      // (ni tras un reinicio o con algo al aire), y una vez por versión, por si el instalador no pudo.
      const updates = app.services.updates;
      if (atStart && body.version && updates?.newer(body.version) && saved.data.updateTried !== body.version && !process.env.MANNA_REINICIO && !store.get('projection')?.item) {
        saved.data.updateTried = body.version;
        saved.save();
        saved.flush();
        try {
          updates.install(body.version);
          console.log(`La nube tiene Manna ${body.version}: este equipo se pone al día.`);
          return set({ status: 'updating', lastSeen: Date.now(), error: null });
        } catch (err) {
          console.error(`No se pudo poner al día con la versión de la nube (${body.version}): ${err.message}`);
        }
      }
      // El aviso de versión nueva sigue a la nube, no a GitHub (decisión 58): «Actualizar ahora» pide esa versión.
      if (body.version && updates?.newer(body.version) && store.get('system').update?.version !== body.version) store.set('system', { update: { version: body.version } });
      const wasApart = apart;
      apart = (Number(body.protocol) || 1) === PROTOCOL ? null
        : `La nube tiene Manna ${body.version || 'de otra versión'} y este equipo, la ${version}: hasta que tengan la misma, este equipo sigue en local, sin sincronizar.${updates?.newer(body.version) ? ' Se pondrá al día al volver a abrir Manna.' : ''}`;
      // Lo que el superadministrador dejó a esta iglesia (fase 39): módulos, su orden y el máximo de órdenes.
      if (apart && apart !== wasApart) console.log(`Nube: ${apart}`);
      if (body.settings) app.services.church?.apply(body.settings);
      useTunnel(body.tunnel);
      // También si la lista del equipo ya no es la de la nube (se dañó aquí): se cura sola (N1-3-4).
      const usersWarning = !apart && body.users && (body.users !== saved.data.users || body.users !== versionOf(users.records())) ? await syncUsers() : null;
      // Por si se perdió un aviso: si la nube o el equipo tienen algo distinto de lo último que se juntó.
      if (!apart && (body.data !== saved.data.cloudData || setVersion(exportAll(app)) !== saved.data.synced)) await syncData(atStart ? 'al arrancar' : 'revisión de cada minuto');
      set({ status: apart ? 'version' : 'on', lastSeen: Date.now(), error: apart || usersWarning || clock || null });
      if (!apart) {
        waitLoop();
        receive().then(pushLibrary).catch((err) => console.error('No se pudo poner al día lo de Medios con la nube:', err.message));
      }
      if (Date.now() - filled > 30 * 60_000) {
        filled = Date.now();
        content.fill().catch((err) => console.error('No se pudo bajar el himnario de la nube:', err.message));
      }
    } catch (err) {
      console.error(`Nube: la revisión falló (${took()}): ${reasonOf(err)}`);
      set({ status: 'offline', error: null });
    }
  }
  // Lo subido desde casa (decisión 64): el equipo lo baja y lo adopta con el mismo identificador (primero lo que está
  // en un orden), y avisa a la nube. Los videos de YouTube añadidos por su enlace se descargan aquí y en el orden pasan a
  // ser el video de la biblioteca. Una vez a la vez.
  let receiving = null;
  const stuck = new Set(); // los videos de YouTube que no pudieron empezar a bajar (ya apuntados)
  function receive() {
    if (receiving || !syncs()) return receiving || Promise.resolve();
    receiving = (async () => {
      const { items } = await ask('GET', '/api/nube/archivos');
      const used = new Set((app.services.order?.sync.export().records || []).flatMap((o) => o.items.map((i) => i.data?.id)));
      const fresh = items.filter((item) => !transfers(app).some((t) => t.has(item.id))).sort((a, b) => used.has(b.id) - used.has(a.id));
      fs.mkdirSync(app.tmpDir, { recursive: true });
      for (const item of fresh) {
        const work = fs.mkdtempSync(path.join(app.tmpDir, 'nube-'));
        const from = Date.now();
        try {
          const files = {};
          for (const f of item.files) {
            const res = await fetch(`${saved.data.url}/api/nube/archivo?ruta=${encodeURIComponent(f.path)}`, { headers: auth(), signal: AbortSignal.timeout(30 * 60_000) });
            if (!res.ok) throw new Error(`La nube respondió ${res.status}.`);
            files[f.name] = path.join(work, path.basename(f.name));
            await pipeline(Readable.fromWeb(res.body), fs.createWriteStream(files[f.name]));
          }
          await transfers(app).find((t) => t.types.includes(item.type))?.adopt(item, files);
          const size = item.files.reduce((sum, f) => sum + (f.size || 0), 0);
          const type = { image: 'imagen', slides: 'presentación' }[item.type] || item.type;
          console.log(`Nube: llegó «${item.entry?.name}» (${type}, ${(size / 1e6).toFixed(1).replace('.', ',')} MB) en ${Math.round((Date.now() - from) / 1000)} s.`);
        } catch (err) {
          console.error(`No se pudo traer de la nube «${item.entry?.name}»:`, err.message);
        } finally {
          fs.rmSync(work, { recursive: true, force: true });
        }
      }
      const ids = items.filter((item) => transfers(app).some((t) => t.has(item.id))).map((item) => item.id);
      if (ids.length) await ask('POST', '/api/nube/archivos/recibidos', { ids });
      app.services.order?.convert('ytlink', (item) => {
        try {
          const { id } = app.run('media.youtube', { link: `https://youtu.be/${item.data.videoId}` });
          console.log(`Nube: «${item.title}», de YouTube, empieza a bajar.`);
          return { kind: 'youtube', data: { id } };
        } catch (err) {
          // Sin yt-dlp: se intenta en la próxima vuelta (y se apunta una vez).
          if (!stuck.has(item.data.videoId)) console.error(`Nube: «${item.title}», de YouTube, no pudo empezar a bajar: ${err.message}`);
          stuck.add(item.data.videoId);
          return null;
        }
      });
    })().finally(() => { receiving = null; });
    return receiving;
  }

  // La biblioteca del equipo sube a la nube (decisión 64): la lista con sus categorías y, después, las miniaturas que la
  // nube dice que le faltan. Solo cuando hace falta (ver sendLibrary).
  let librarySent = 0;
  async function pushLibrary() {
    if (!syncs()) return;
    const items = transfers(app).flatMap((t) => t.summary());
    const body = { items: items.map(({ type, id, entry }) => ({ type, id, entry })), categories: app.services.media?.categories.export() || [] };
    const signature = hash(JSON.stringify(body)).slice(0, 16);
    if (!sendLibrary(signature, saved.data.librarySig, Date.now() - librarySent)) return;
    const { want } = await ask('POST', '/api/nube/biblioteca', body, 60_000);
    for (const id of want || []) {
      const thumb = items.find((x) => x.id === id)?.thumb;
      if (!thumb || !fs.existsSync(thumb)) continue;
      await fetch(`${saved.data.url}/api/nube/biblioteca/miniatura?id=${encodeURIComponent(id)}`, {
        method: 'POST', headers: { ...auth(), 'content-type': 'application/octet-stream' }, body: fs.readFileSync(thumb), signal: AbortSignal.timeout(60_000),
      }).catch(() => null);
    }
    saved.data.librarySig = signature;
    saved.save();
    librarySent = Date.now();
  }
  // ¿Hay que mandar la biblioteca? signature: la de ahora; last: la última que se mandó (undefined, nunca); since: ms
  // desde que se mandó por última vez en este arranque.
  function sendLibrary(signature, last, since) {
    // Cuando cambió algo; y, aunque no cambie, al encender el equipo y cada media hora: así se recupera una miniatura que
    // se perdió por un corte, o una nube que se reinició sin ellas.
    return signature !== last || since > 30 * 60_000;
  }

  // Emparejado (y no sustituido), los usuarios se cambian en la nube (decisión 63).
  const managedBy = () => (saved.data.token && !saved.data.replaced ? saved.data.church : null);
  // Para el himnario: lo que está en la nube y no en la carpeta, un enlace para verlo ya y bajarlo (decisión 64).
  app.services.cloud = { blocked, check, managedBy, sync: syncData, missing: () => (live() ? content.missing() : []), link, fetch: content.fetch };
  store.on('listening', () => {
    check();
    const timer = setInterval(check, Number(process.env.MANNA_NUBE_COMPROBAR_MS) || CHECK_MS);
    timer.unref();
    app.onClose(() => clearInterval(timer));
  });

  // La dirección de la nube: https siempre, salvo en este mismo equipo (las pruebas). Sin ruta ni credenciales.
  function cleanUrl(text) {
    const raw = String(text ?? '').trim();
    let url;
    try { url = new URL(/^[a-z]+:\/\//i.test(raw) ? raw : `https://${raw}`); } catch { url = null; }
    const local = url && ['localhost', '127.0.0.1'].includes(url.hostname);
    if (!url || url.username || url.password || !(url.protocol === 'https:' || (local && url.protocol === 'http:'))) {
      throw new HttpError(400, 'Escribe la dirección de la nube de tu iglesia, por ejemplo nv.manna-iglesia.es.');
    }
    return url.origin;
  }

  const useTunnel = (tunnel) => {
    if (!tunnel) return;
    try { app.services.internet?.useTunnel(tunnel); } catch (err) { console.error(err.message); }
  };
  // Emparejar con el código que da «Administrar la iglesia» (code) o con el del instalador emparejado (install, decisión
  // 64). Si ya hay otro equipo oficial, la nube devuelve { conflict } para preguntarlo (con install no pregunta).
  async function pair({ base, code, install, confirm }) {
    const res = await fetch(`${base}/api/nube/emparejar`, {
      method: 'POST', headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code, install, id: app.settings.data.id, name: os.hostname(), version, confirm: confirm === true }),
      signal: AbortSignal.timeout(20_000),
    }).catch(() => null);
    if (!res) throw new HttpError(502, 'No se pudo llegar a la nube: revisa la dirección y la conexión a internet.');
    const body = await res.json().catch(() => ({}));
    // 400 y no 401: un 401 haría volver a la pantalla de inicio, como si se hubiera perdido la sesión.
    if (!res.ok) throw new HttpError(res.status === 401 || res.status === 410 ? 400 : 502, body.error || `La nube respondió ${res.status}.`);
    if (body.conflict) return { conflict: { name: cleanName(body.conflict.name, 60), paired: Number(body.conflict.paired) || null } };
    if (!/^[a-f0-9]{64}$/.test(body.token || '')) throw new HttpError(502, 'La nube no dio una clave válida.');
    const wasBlocked = Boolean(saved.data.replaced);
    Object.assign(saved.data, { url: base, token: body.token, church: cleanName(body.church, 100) || new URL(base).host, paired: Date.now(), replaced: null });
    if (HYMNALS.includes(body.hymnal)) saved.data.hymnal = body.hymnal;
    saved.save();
    saved.flush();
    useTunnel(body.tunnel);
    set({ church: saved.data.church, url: base, paired: saved.data.paired, status: 'on', lastSeen: Date.now(), error: null, hymnal: saved.data.hymnal });
    await syncUsers().catch((err) => console.error('No se pudieron traer los usuarios de la nube:', err.message));
    fillSoon();
    if (wasBlocked) restartAs(null);
    return { church: saved.data.church };
  }

  // Emparejar (también «Volver a ser el equipo oficial», desde la pantalla de bloqueado): con la dirección y el código
  // que da «Administrar la iglesia».
  app.action('cloud.pair', { permission: 'system.admin' }, async ({ url, code, confirm } = {}) => {
    const base = cleanUrl(url || saved.data.url);
    if (!/^\d{6}$/.test(String(code ?? '').trim())) throw new HttpError(400, 'El código tiene 6 números: lo da «Administrar la iglesia» → Equipo.');
    return pair({ base, code: String(code).trim(), confirm });
  });

  // El instalador que se bajó de la nube de una iglesia deja su dirección y su código en datos/emparejar.json
  // (instalacion/ordenar.mjs): al abrirse, Manna se empareja con ellos, una vez. Sin internet, lo vuelve a intentar.
  const pending = path.join(app.dataDir, 'emparejar.json');
  async function pairFromInstaller() {
    let job;
    try { job = JSON.parse(fs.readFileSync(pending, 'utf8')); } catch { return; }
    try {
      await pair({ base: cleanUrl(job.url), install: String(job.code || '') });
      console.log(`Emparejado con ${saved.data.church}, como se pidió al bajar el instalador.`);
    } catch (err) {
      if (err.status === 502) return;
      set({ error: `No se pudo emparejar con ${job.url} como se pidió al instalar: ${err.message}` });
    }
    fs.rmSync(pending, { force: true });
  }

  // Cómo tiene el himnario este equipo (decisión 64): desde la nube (los himnos del orden se bajan antes del culto; los
  // demás, al usarlos) o completo (todo, en segundo plano).
  app.action('cloud.hymnal', { permission: 'system.admin' }, ({ mode } = {}) => {
    if (!HYMNALS.includes(mode)) throw new HttpError(400, 'Elige «Desde la nube» o «Completo en este equipo».');
    saved.data.hymnal = mode;
    saved.save();
    set({ hymnal: mode });
    if (live()) {
      filled = Date.now();
      content.fill().catch((err) => console.error('No se pudo bajar el himnario de la nube:', err.message));
    }
  });
}
