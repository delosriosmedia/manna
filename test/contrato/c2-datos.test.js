// Contrato C2 (fase E2 de docs/plan-escritorio-rust.md): los datos en disco.
// Comprueba la forma de los JSON que escribe Manna, la huella de la lista de usuarios, la ida y vuelta al
// reabrir la misma carpeta, la lectura de datos mínimos de la 1.73.2 y las garantías extra de Manna rust.
// No importa nada de server/ ni de web/: habla solo por HTTP con el arnés y lee los archivos del disco.
import { after, describe, test } from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { arrancar, BAJO_PRUEBA } from './arnes.mjs';

const FUNCIONES = ['control', 'alabanza', 'presentador', 'orador-sencillo'];
const HEX = (n) => new RegExp(`^[a-f0-9]{${n}}$`);
const esperar = (ms) => new Promise((r) => { setTimeout(r, ms); });

// Misma huella que server/modules/cloud/index.js (~67, ~591): SHA-256 del JSON de la lista tal cual la escribe Node.
const huellaUsuarios = (lista) => crypto.createHash('sha256').update(JSON.stringify(lista)).digest('hex').slice(0, 16);

// Mismo sello scrypt con sal que server/core/users.js (~11-15), copiado aquí para no importar server/.
const sellarPin = (pin, salt = crypto.randomBytes(16).toString('hex')) => ({
  salt,
  hash: crypto.scryptSync(pin, salt, 32).toString('hex'),
});

const leerJson = (archivo) => JSON.parse(fs.readFileSync(archivo, 'utf8'));
const escribirJson = (archivo, valor) => fs.writeFileSync(archivo, JSON.stringify(valor, null, 2));

// En Windows proceso.kill() no dispara SIGTERM, así que esperamos a que el guardado diferido (200 ms) llegue al disco.
async function esperarEnDisco(archivo, cumple, ms = 3000) {
  for (const hasta = Date.now() + ms; Date.now() < hasta; await esperar(50)) {
    try {
      const dato = leerJson(archivo);
      if (cumple(dato)) return dato;
    } catch { /* todavía se está escribiendo */ }
  }
  throw new Error(`No se guardó lo esperado en ${path.basename(archivo)} en ${ms} ms`);
}

async function estadoDe(m, cookie) {
  const r = await m.pedir('/api/state', { cookie });
  assert.equal(r.status, 200);
  return r.json();
}

async function ordenar(m, cookie, type, payload = {}) {
  const res = await m.accion(cookie, type, payload);
  assert.equal(res.status, 200, `${type} falló (${res.status}): ${JSON.stringify(res.body)}`);
  return res.body?.result;
}

// Desde la red local (o con X-Forwarded-For si no hay interfaz LAN), Manna pide usuario y PIN en vez de entrar local.
async function intentarPin(m, cuerpo) {
  if (m.urlRed) {
    const r = await fetch(`${m.urlRed}/api/session`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(cuerpo),
      signal: AbortSignal.timeout(10_000),
    });
    return { status: r.status, body: await r.json().catch(() => null), cookie: (r.headers.get('set-cookie') || '').split(';')[0] };
  }
  const r = await m.pedir('/api/session', {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-forwarded-for': '198.51.100.1' },
    body: JSON.stringify(cuerpo),
  });
  return { status: r.status, body: await r.json().catch(() => null), cookie: (r.headers.get('set-cookie') || '').split(';')[0] };
}

function crearCarpetaLegada({ conExtras = false } = {}) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-c2-legado-'));
  const datos = path.join(base, 'data');
  fs.mkdirSync(datos, { recursive: true });
  const cuando = 1764900000000;
  const adminId = '112233445566';
  const anaId = 'aabbccddeeff';
  const textoNormalId = 'a1b2c3d4e5';
  const textoFijoId = 'f1e2d3c4b5';
  const ordenId = '11111111-2222-4333-8444-555555555555';
  const itemPasajeId = 'aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee';
  const itemTextoId = 'bbbbbbbb-cccc-4ddd-8eee-ffffffffffff';
  const timerId = '0102030405';
  const instalacionId = 'a1b2c3d4e5f60718';

  escribirJson(path.join(datos, 'ajustes.json'), {
    id: instalacionId,
    campoDesconocido: { origen: '1.73.2', marca: 1 },
  });
  escribirJson(path.join(datos, 'usuarios.json'), {
    list: [
      {
        id: adminId,
        name: 'Administrador',
        admin: true,
        functions: [...FUNCIONES],
        pin: sellarPin('1357', '00112233445566778899aabbccddeeff'),
        added: cuando,
      },
      {
        id: anaId,
        name: 'Lucía Legado',
        admin: false,
        functions: ['control', 'alabanza'],
        pin: sellarPin('2468', 'ffeeddccbbaa99887766554433221100'),
        added: cuando + 1000,
      },
    ],
    campoDesconocido: 'extra-usuarios',
  });
  escribirJson(path.join(datos, 'textos.json'), {
    texts: [
      { id: textoNormalId, style: 'normal', text: 'Saludo legado de prueba', author: '', updated: cuando, added: cuando },
      {
        id: textoFijoId,
        style: 'fixed',
        text: 'Franja legada de prueba',
        author: '',
        look: { font: 'sora', size: 'm', place: 'bc', box: 'pill', motion: 'still', speed: 'normal' },
        updated: cuando,
        added: cuando,
      },
    ],
    deleted: [],
    campoDesconocido: 'extra-textos',
  });
  escribirJson(path.join(datos, 'orden.json'), {
    version: 2,
    limit: 20,
    active: null,
    editing: {},
    deleted: [],
    conflicts: [],
    campoDesconocido: 'extra-orden',
    saved: [
      {
        id: ordenId,
        name: 'Culto legado de prueba',
        owner: adminId,
        date: '2026-12-05',
        favorite: true,
        updated: cuando,
        items: [
          {
            id: itemPasajeId,
            kind: 'verses',
            title: 'Salmos 23:1',
            subtitle: 'Versión de prueba',
            steps: 1,
            data: { versionId: 'version-de-prueba', ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } },
          },
          {
            id: itemTextoId,
            kind: 'text',
            title: 'Saludo legado de prueba',
            subtitle: 'Texto',
            steps: 1,
            data: { id: textoNormalId },
          },
        ],
      },
    ],
  });
  escribirJson(path.join(datos, 'tiempo.json'), {
    timers: [
      {
        id: timerId,
        type: 'timer',
        title: 'Reloj legado',
        seconds: 180,
        sound: true,
        added: cuando,
        updated: cuando,
        clock: { playing: false, position: 0, at: cuando, duration: 180 },
      },
    ],
    campoDesconocido: 'extra-tiempo',
  });
  escribirJson(path.join(datos, 'capas.json'), {
    slots: [{ kind: 'fixed', data: { id: textoFijoId }, visible: true }, null, null, null],
    campoDesconocido: 'extra-capas',
  });
  escribirJson(path.join(datos, 'proyeccion.json'), {
    styles: { fontSize: 60, textColor: '#eeeeee', backgroundType: 'solid', bgColor: '#102030' },
    displayOn: true,
    volume: 0.5,
    backgrounds: [],
    campoDesconocido: 'extra-proyeccion',
  });

  if (conExtras) {
    fs.mkdirSync(path.join(datos, 'certificado'), { recursive: true });
    fs.writeFileSync(path.join(datos, 'certificado', 'prueba.pem'), 'CERT-PRUEBA');
    fs.mkdirSync(path.join(datos, 'paginas'), { recursive: true });
    fs.writeFileSync(path.join(datos, 'paginas', 'demo.html'), '<!doctype html><p>Demo</p>');
    // Carpetas que el plan (sección 11) deja fuera del respaldo automático.
    fs.mkdirSync(path.join(datos, 'media'), { recursive: true });
    fs.writeFileSync(path.join(datos, 'media', 'no-copiar.bin'), 'NO-COPIAR');
    fs.mkdirSync(path.join(datos, 'tmp'), { recursive: true });
    fs.writeFileSync(path.join(datos, 'tmp', 'no-copiar.txt'), 'TEMP');
  }

  return { base, datos, instalacionId, adminId, anaId, textoNormalId, textoFijoId, ordenId, itemPasajeId, itemTextoId, timerId };
}

describe(`contrato C2: datos en disco (${BAJO_PRUEBA})`, () => {
  const carpetasTemporales = [];
  let compartido = null;

  after(() => {
    for (const dir of carpetasTemporales) fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  });

  test('1. La forma de cada archivo JSON escrito en disco', async () => {
    const m = await arrancar();
    carpetasTemporales.push(path.dirname(m.datos));
    let ids;
    try {
      const ping = await (await m.pedir('/api/ping')).json();
      const cookie = await m.entrar();
      const inicial = await estadoDe(m, cookie);
      const bibliaPrueba = inicial.bible.versions.find((v) => v.name === 'Versión de prueba');
      assert.ok(bibliaPrueba, 'Falta la «Versión de prueba» en el catálogo de biblias');
      const adminId = inicial.users.list.find((u) => u.admin)?.id;
      assert.ok(adminId, 'Falta el administrador inicial');

      const ana = await ordenar(m, cookie, 'users.create', {
        name: 'Ana Prueba',
        pin: '4821',
        functions: ['control', 'alabanza'],
        admin: false,
      });
      const mateo = await ordenar(m, cookie, 'users.create', {
        name: 'Mateo Prueba',
        pin: '7395',
        functions: ['presentador'],
        admin: false,
      });

      const textoNormal = await ordenar(m, cookie, 'texts.save', {
        style: 'normal',
        text: 'Bienvenidos a la reunión\n\nGracias por acompañarnos',
      });
      const textoCita = await ordenar(m, cookie, 'texts.save', {
        style: 'quote',
        text: 'La constancia abre caminos',
        author: 'Autor inventado',
      });
      const textoFijo = await ordenar(m, cookie, 'texts.save', {
        style: 'fixed',
        text: 'Aviso de prueba en capa',
        look: { font: 'lexend', size: 'l', place: 'tc', box: 'stripe', motion: 'still', speed: 'normal' },
      });

      const orden1 = await ordenar(m, cookie, 'order.create', { name: 'Culto de prueba A', date: '2026-12-06' });
      const seccion1 = await ordenar(m, cookie, 'order.addSection', { title: 'Apertura' });
      const pasaje1 = await ordenar(m, cookie, 'order.add', {
        kind: 'verses',
        data: { versionId: bibliaPrueba.id, ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } },
      });
      const itemTexto1 = await ordenar(m, cookie, 'order.add', { kind: 'text', data: { id: textoNormal.id } });
      await ordenar(m, cookie, 'order.favorite', { id: orden1.id, on: true });

      const orden2 = await ordenar(m, cookie, 'order.create', { name: 'Culto de prueba B', date: '2026-12-13' });
      const pasaje2 = await ordenar(m, cookie, 'order.add', {
        kind: 'verses',
        data: { versionId: bibliaPrueba.id, ref: { book: 43, chapter: 3, verseStart: 16, verseEnd: 16 } },
      });
      const itemTexto2 = await ordenar(m, cookie, 'order.add', { kind: 'text', data: { id: textoCita.id } });

      const timer = await ordenar(m, cookie, 'time.save', {
        type: 'timer',
        title: 'Cuenta de prueba',
        seconds: 300,
        sound: true,
      });
      await ordenar(m, cookie, 'layers.set', { n: 1, kind: 'fixed', data: { id: textoFijo.id }, visible: true });
      await ordenar(m, cookie, 'projection.styles', {
        fontSize: 56,
        textColor: '#f8fafc',
        backgroundType: 'solid',
        bgColor: '#112233',
      });
      await ordenar(m, cookie, 'projection.volume', { volume: 0.75 });

      await esperarEnDisco(path.join(m.datos, 'usuarios.json'), (d) => d.list?.length === 3);
      await esperarEnDisco(path.join(m.datos, 'orden.json'), (d) => d.saved?.length === 2 && d.saved[1].items?.length === 2);
      await esperarEnDisco(path.join(m.datos, 'textos.json'), (d) => d.texts?.length === 3);
      await esperarEnDisco(path.join(m.datos, 'tiempo.json'), (d) => d.timers?.length === 1);
      await esperarEnDisco(path.join(m.datos, 'capas.json'), (d) => d.slots?.[0]?.kind === 'fixed');
      await esperarEnDisco(path.join(m.datos, 'proyeccion.json'), (d) => d.volume === 0.75 && d.styles?.fontSize === 56);

      ids = {
        datos: m.datos,
        instalacionId: ping.id,
        adminId,
        anaId: ana.id,
        mateoId: mateo.id,
        textoNormalId: textoNormal.id,
        textoCitaId: textoCita.id,
        textoFijoId: textoFijo.id,
        orden1Id: orden1.id,
        orden2Id: orden2.id,
        seccion1Id: seccion1.id,
        pasaje1Id: pasaje1.id,
        itemTexto1Id: itemTexto1.id,
        pasaje2Id: pasaje2.id,
        itemTexto2Id: itemTexto2.id,
        timerId: timer.id,
        bibliaPruebaId: bibliaPrueba.id,
      };
    } finally {
      await m.parar();
    }

    const archivos = fs.readdirSync(ids.datos).filter((f) => f.endsWith('.json')).sort();
    for (const requerido of ['ajustes.json', 'usuarios.json', 'orden.json', 'textos.json', 'tiempo.json', 'capas.json', 'proyeccion.json', 'sesiones.json']) {
      assert.ok(archivos.includes(requerido), `Falta ${requerido} en ${ids.datos} (encontrados: ${archivos.join(', ')})`);
    }
    for (const f of archivos) {
      assert.doesNotThrow(() => leerJson(path.join(ids.datos, f)), `${f} no es JSON válido`);
    }

    // ajustes.json
    const ajustes = leerJson(path.join(ids.datos, 'ajustes.json'));
    assert.equal(typeof ajustes.id, 'string');
    assert.equal(ajustes.id, ids.instalacionId);
    if (BAJO_PRUEBA === 'web') assert.match(ajustes.id, HEX(16));

    // usuarios.json: nunca guarda el PIN en claro, solo el sello scrypt con sal.
    const textoUsuarios = fs.readFileSync(path.join(ids.datos, 'usuarios.json'), 'utf8');
    // Se comparan valores enteros: las cuatro cifras pueden salir por azar dentro de una huella, una sal o una fecha.
    const valores = [];
    JSON.parse(textoUsuarios, (_, v) => { valores.push(String(v)); return v; });
    assert.ok(!valores.includes('4821'), 'El PIN de Ana apareció en claro en usuarios.json');
    assert.ok(!valores.includes('7395'), 'El PIN de Mateo apareció en claro en usuarios.json');
    const usuarios = JSON.parse(textoUsuarios);
    assert.ok(Array.isArray(usuarios.list));
    assert.equal(usuarios.list.length, 3);
    for (const u of usuarios.list) {
      assert.match(u.id, HEX(12));
      assert.equal(typeof u.name, 'string');
      assert.equal(typeof u.admin, 'boolean');
      assert.ok(Array.isArray(u.functions) && u.functions.every((f) => FUNCIONES.includes(f)));
      assert.equal(typeof u.pin, 'object');
      assert.match(u.pin.salt, HEX(32));
      assert.match(u.pin.hash, HEX(64));
      assert.ok(Number.isFinite(u.added));
    }
    const uAna = usuarios.list.find((u) => u.id === ids.anaId);
    const uMateo = usuarios.list.find((u) => u.id === ids.mateoId);
    assert.equal(sellarPin('4821', uAna.pin.salt).hash, uAna.pin.hash);
    assert.equal(sellarPin('7395', uMateo.pin.salt).hash, uMateo.pin.hash);

    // orden.json (version 2)
    const orden = leerJson(path.join(ids.datos, 'orden.json'));
    assert.equal(orden.version, 2);
    assert.ok(Number.isInteger(orden.limit) && orden.limit >= 1);
    assert.equal(orden.active, ids.orden1Id);
    assert.equal(typeof orden.editing, 'object');
    assert.equal(orden.editing[ids.adminId], ids.orden2Id);
    assert.ok(Array.isArray(orden.deleted));
    assert.ok(Array.isArray(orden.conflicts));
    assert.ok(Array.isArray(orden.saved) && orden.saved.length === 2);
    for (const o of orden.saved) {
      assert.equal(typeof o.id, 'string');
      assert.equal(typeof o.name, 'string');
      assert.equal(o.owner, ids.adminId);
      assert.match(o.date, /^\d{4}-\d{2}-\d{2}$/);
      assert.equal(typeof o.favorite, 'boolean');
      assert.ok(Number.isFinite(o.updated));
      assert.ok(Array.isArray(o.items));
      for (const it of o.items) {
        assert.equal(typeof it.id, 'string');
        assert.equal(typeof it.kind, 'string');
        assert.equal(typeof it.title, 'string');
        if (it.kind !== 'section') {
          assert.equal(typeof it.subtitle, 'string');
          assert.ok(Number.isInteger(it.steps) && it.steps >= 1);
          assert.equal(typeof it.data, 'object');
        }
      }
    }
    const o1 = orden.saved.find((o) => o.id === ids.orden1Id);
    assert.equal(o1.favorite, true);
    assert.deepEqual(o1.items.map((i) => i.kind), ['section', 'verses', 'text']);
    assert.deepEqual(o1.items[1].data, { versionId: ids.bibliaPruebaId, ref: { book: 19, chapter: 23, verseStart: 1, verseEnd: 1 } });
    assert.deepEqual(o1.items[2].data, { id: ids.textoNormalId });

    // orden-latido.json (si el servidor lo escribe)
    if (archivos.includes('orden-latido.json')) {
      const latido = leerJson(path.join(ids.datos, 'orden-latido.json'));
      assert.ok(Number.isFinite(latido.alive) && latido.alive >= 0);
    }

    // textos.json
    const textos = leerJson(path.join(ids.datos, 'textos.json'));
    assert.ok(Array.isArray(textos.texts) && textos.texts.length === 3);
    assert.ok(Array.isArray(textos.deleted));
    for (const t of textos.texts) {
      assert.equal(typeof t.id, 'string');
      assert.ok(['normal', 'quote', 'fixed'].includes(t.style));
      assert.equal(typeof t.text, 'string');
      assert.equal(typeof t.author, 'string');
      assert.ok(Number.isFinite(t.added));
      assert.ok(Number.isFinite(t.updated));
      if (t.style === 'fixed') {
        assert.equal(typeof t.look, 'object');
        for (const k of ['font', 'size', 'place', 'box', 'motion', 'speed']) assert.equal(typeof t.look[k], 'string');
      } else {
        assert.equal(t.look, undefined);
      }
    }

    // tiempo.json
    const tiempo = leerJson(path.join(ids.datos, 'tiempo.json'));
    assert.ok(Array.isArray(tiempo.timers) && tiempo.timers.length === 1);
    const tm = tiempo.timers[0];
    assert.equal(tm.id, ids.timerId);
    assert.equal(tm.type, 'timer');
    assert.equal(tm.title, 'Cuenta de prueba');
    assert.equal(tm.seconds, 300);
    assert.equal(tm.sound, true);
    assert.ok(Number.isFinite(tm.added) && Number.isFinite(tm.updated));
    assert.equal(typeof tm.clock, 'object');
    assert.equal(typeof tm.clock.playing, 'boolean');
    assert.equal(typeof tm.clock.position, 'number');
    assert.ok(Number.isFinite(tm.clock.at));
    assert.equal(tm.clock.duration, 300);

    // capas.json
    const capas = leerJson(path.join(ids.datos, 'capas.json'));
    assert.ok(Array.isArray(capas.slots) && capas.slots.length === 4);
    assert.deepEqual(capas.slots[0], { kind: 'fixed', data: { id: ids.textoFijoId }, visible: true });
    assert.deepEqual(capas.slots.slice(1), [null, null, null]);

    // proyeccion.json
    const proyeccion = leerJson(path.join(ids.datos, 'proyeccion.json'));
    assert.equal(typeof proyeccion.styles, 'object');
    assert.equal(proyeccion.styles.fontSize, 56);
    assert.equal(proyeccion.styles.textColor, '#f8fafc');
    assert.equal(proyeccion.styles.backgroundType, 'solid');
    assert.equal(proyeccion.styles.bgColor, '#112233');
    assert.equal(typeof proyeccion.displayOn, 'boolean');
    assert.equal(proyeccion.volume, 0.75);
    assert.ok(Array.isArray(proyeccion.backgrounds));

    // sesiones.json
    const sesiones = leerJson(path.join(ids.datos, 'sesiones.json'));
    assert.equal(typeof sesiones.list, 'object');
    const entradas = Object.values(sesiones.list);
    assert.ok(entradas.length >= 1);
    for (const s of entradas) {
      assert.equal(typeof s.role, 'string');
      assert.ok(s.user === null || typeof s.user === 'string');
      assert.ok(Number.isFinite(s.created));
    }

    compartido = ids;
  });

  test('2. La huella de la lista de usuarios respeta el orden exacto de campos de Node', async () => {
    // 2a. Comprueba la lista ya escrita por el servidor en la prueba 1: JSON.parse preserva el orden en disco.
    // Sin ella no vale saltarla: el orden al crear usuarios solo se ve aquí (2b reescribe usuarios que ya existen).
    assert.ok(compartido, 'Necesita los datos generados en la prueba 1');
    {
      const disco = leerJson(path.join(compartido.datos, 'usuarios.json'));
      const canonica = disco.list.map((u) => ({
        id: u.id,
        name: u.name,
        admin: u.admin,
        functions: [...u.functions],
        pin: { salt: u.pin.salt, hash: u.pin.hash },
        added: u.added,
      }));
      assert.equal(huellaUsuarios(disco.list), huellaUsuarios(canonica));
    }

    // 2b. Lista fija escrita a mano: el servidor la carga, la vuelve a escribir y debe dar exactamente la misma huella.
    const listaFija = [
      {
        id: '112233445566',
        name: 'Administrador',
        admin: true,
        functions: ['control', 'alabanza', 'presentador', 'orador-sencillo'],
        pin: { salt: '00112233445566778899aabbccddeeff', hash: sellarPin('1357', '00112233445566778899aabbccddeeff').hash },
        added: 1764900000000,
      },
      {
        id: 'aabbccddeeff',
        name: 'Elena Huella',
        admin: false,
        functions: ['alabanza'],
        pin: { salt: 'ffeeddccbbaa99887766554433221100', hash: sellarPin('9042', 'ffeeddccbbaa99887766554433221100').hash },
        added: 1764900001000,
      },
    ];
    // Comprueba que alterar el orden de un campo cambia la huella (el detector realmente vigila el orden).
    const desordenada = listaFija.map((u) => ({ ...u, pin: { hash: u.pin.hash, salt: u.pin.salt } }));
    assert.notEqual(huellaUsuarios(listaFija), huellaUsuarios(desordenada));

    const base = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-c2-huella-'));
    carpetasTemporales.push(base);
    const datos = path.join(base, 'data');
    fs.mkdirSync(datos, { recursive: true });
    escribirJson(path.join(datos, 'usuarios.json'), { list: listaFija });

    const m = await arrancar({ datos });
    try {
      const cookie = await m.entrar();
      // Forzamos una escritura sin cambiar ningún valor para ver en qué orden serializa el servidor.
      await ordenar(m, cookie, 'users.update', { id: 'aabbccddeeff', name: 'Elena Huella', functions: ['alabanza'], admin: false });
      await esperar(300);
    } finally {
      await m.parar();
    }

    const reescrito = leerJson(path.join(datos, 'usuarios.json'));
    assert.equal(huellaUsuarios(reescrito.list), huellaUsuarios(listaFija));
  });

  test('3. Ida y vuelta: reabrir los datos conserva todo con los mismos identificadores', async () => {
    assert.ok(compartido, 'Necesita los datos generados en la prueba 1');
    const m = await arrancar({ datos: compartido.datos });
    try {
      const ping = await (await m.pedir('/api/ping')).json();
      assert.equal(ping.id, compartido.instalacionId);

      const cookie = await m.entrar();
      const estado = await estadoDe(m, cookie);

      // Usuarios y acceso real con PIN (un PIN malo se rechaza y el bueno entra).
      const uAna = estado.users.list.find((u) => u.id === compartido.anaId);
      const uMateo = estado.users.list.find((u) => u.id === compartido.mateoId);
      assert.equal(uAna?.name, 'Ana Prueba');
      assert.deepEqual(uAna?.functions, ['control', 'alabanza']);
      assert.equal(uMateo?.name, 'Mateo Prueba');
      assert.deepEqual(uMateo?.functions, ['presentador']);

      const malPin = await intentarPin(m, { role: 'control', user: compartido.anaId, pin: '0000' });
      assert.equal(malPin.status, 401);
      const okAna = await intentarPin(m, { role: 'control', user: compartido.anaId, pin: '4821' });
      assert.equal(okAna.status, 200);
      assert.equal(okAna.body?.user?.id, compartido.anaId);
      const okMateo = await intentarPin(m, { role: 'presentador', user: compartido.mateoId, pin: '7395' });
      assert.equal(okMateo.status, 200);
      assert.equal(okMateo.body?.user?.id, compartido.mateoId);

      // Órdenes con sus elementos e identificadores intactos.
      assert.equal(estado.orders.list.length, 2);
      const r1 = estado.orders.list.find((o) => o.id === compartido.orden1Id);
      const r2 = estado.orders.list.find((o) => o.id === compartido.orden2Id);
      assert.equal(r1?.name, 'Culto de prueba A');
      assert.equal(r1?.favorite, true);
      assert.equal(r2?.name, 'Culto de prueba B');

      await ordenar(m, cookie, 'order.open', { id: compartido.orden1Id });
      const conO1 = await estadoDe(m, cookie);
      assert.deepEqual(conO1.orders.items.map((i) => i.id), [compartido.seccion1Id, compartido.pasaje1Id, compartido.itemTexto1Id]);

      await ordenar(m, cookie, 'order.open', { id: compartido.orden2Id });
      const conO2 = await estadoDe(m, cookie);
      assert.deepEqual(conO2.orders.items.map((i) => i.id), [compartido.pasaje2Id, compartido.itemTexto2Id]);

      // Textos.
      const tNormal = estado.texts.list.find((t) => t.id === compartido.textoNormalId);
      const tCita = estado.texts.list.find((t) => t.id === compartido.textoCitaId);
      const tFijo = estado.texts.list.find((t) => t.id === compartido.textoFijoId);
      assert.equal(tNormal?.style, 'normal');
      assert.equal(tCita?.author, 'Autor inventado');
      assert.equal(tFijo?.look?.font, 'lexend');

      // Temporizador.
      const tm = estado.time.timers.find((t) => t.id === compartido.timerId);
      assert.equal(tm?.title, 'Cuenta de prueba');
      assert.equal(tm?.seconds, 300);

      // Capa con texto fijo.
      const capa1 = estado.layers.slots.find((s) => s.n === 1);
      assert.equal(capa1?.kind, 'fixed');
      assert.deepEqual(capa1?.data, { id: compartido.textoFijoId });
      assert.equal(capa1?.visible, true);
      assert.equal(capa1?.content?.text, 'Aviso de prueba en capa');

      // Ajustes de proyección y volumen.
      assert.equal(estado.projection.styles.fontSize, 56);
      assert.equal(estado.projection.styles.bgColor, '#112233');
      assert.equal(estado.live.volume, 0.75);
    } finally {
      await m.parar();
    }
  });

  test('4. Datos de una versión anterior (1.73.2) con campos desconocidos se abren sin fallo', async () => {
    const legado = crearCarpetaLegada();
    carpetasTemporales.push(legado.base);

    const m = await arrancar({ datos: legado.datos });
    try {
      const ping = await (await m.pedir('/api/ping')).json();
      assert.equal(ping.id, legado.instalacionId);

      const cookie = await m.entrar();
      const estado = await estadoDe(m, cookie);

      assert.equal(estado.users.list.find((u) => u.id === legado.anaId)?.name, 'Lucía Legado');
      const okPin = await intentarPin(m, { role: 'alabanza', user: legado.anaId, pin: '2468' });
      assert.equal(okPin.status, 200);
      assert.equal(okPin.body?.user?.id, legado.anaId);

      assert.equal(estado.orders.list.find((o) => o.id === legado.ordenId)?.name, 'Culto legado de prueba');
      await ordenar(m, cookie, 'order.open', { id: legado.ordenId });
      const conOrden = await estadoDe(m, cookie);
      assert.deepEqual(conOrden.orders.items.map((i) => i.id), [legado.itemPasajeId, legado.itemTextoId]);

      assert.equal(estado.texts.list.find((t) => t.id === legado.textoNormalId)?.text, 'Saludo legado de prueba');
      assert.equal(estado.time.timers.find((t) => t.id === legado.timerId)?.seconds, 180);

      const capa1 = estado.layers.slots.find((s) => s.n === 1);
      assert.equal(capa1?.kind, 'fixed');
      assert.equal(capa1?.content?.text, 'Franja legada de prueba');
      assert.equal(estado.projection.styles.fontSize, 60);
      assert.equal(estado.live.volume, 0.5);
    } finally {
      await m.parar();
    }
  });

  test(
    '5. Manna rust conserva campos desconocidos y crea respaldo-<fecha>/ antes de su primera escritura',
    { skip: BAJO_PRUEBA === 'web' && 'lo pide el plan a Manna rust; Manna web no lo hace' },
    async () => {
      const legado = crearCarpetaLegada({ conExtras: true });
      carpetasTemporales.push(legado.base);

      const m = await arrancar({ datos: legado.datos });
      try {
        const cookie = await m.entrar();
        // Provoca una escritura en cada archivo principal para comprobar que no pierde los campos desconocidos.
        await ordenar(m, cookie, 'users.update', { id: legado.anaId, name: 'Lucía Legado', functions: ['control', 'alabanza'], admin: false });
        await ordenar(m, cookie, 'texts.save', { style: 'normal', text: 'Texto nuevo tras respaldo' });
        await ordenar(m, cookie, 'order.favorite', { id: legado.ordenId, on: false });
        await ordenar(m, cookie, 'time.save', { id: legado.timerId, type: 'timer', title: 'Reloj legado', seconds: 180, sound: true });
        await ordenar(m, cookie, 'layers.visible', { n: 1, visible: false });
        await ordenar(m, cookie, 'projection.volume', { volume: 0.6 });
        await esperarEnDisco(path.join(legado.datos, 'textos.json'), (d) => d.texts?.length === 3);
      } finally {
        await m.parar();
      }

      // Campos desconocidos conservados al reescribir cada archivo.
      assert.deepEqual(leerJson(path.join(legado.datos, 'ajustes.json')).campoDesconocido, { origen: '1.73.2', marca: 1 });
      assert.equal(leerJson(path.join(legado.datos, 'usuarios.json')).campoDesconocido, 'extra-usuarios');
      assert.equal(leerJson(path.join(legado.datos, 'textos.json')).campoDesconocido, 'extra-textos');
      assert.equal(leerJson(path.join(legado.datos, 'orden.json')).campoDesconocido, 'extra-orden');
      assert.equal(leerJson(path.join(legado.datos, 'tiempo.json')).campoDesconocido, 'extra-tiempo');
      assert.equal(leerJson(path.join(legado.datos, 'capas.json')).campoDesconocido, 'extra-capas');
      assert.equal(leerJson(path.join(legado.datos, 'proyeccion.json')).campoDesconocido, 'extra-proyeccion');

      // Respaldo creado antes de la primera escritura, con .json, certificado/ y paginas/, sin media/ ni tmp/.
      const respaldos = fs.readdirSync(legado.datos, { withFileTypes: true })
        .filter((e) => e.isDirectory() && /^respaldo-\d{4}-\d{2}-\d{2}/.test(e.name))
        .map((e) => e.name);
      assert.equal(respaldos.length, 1, `Se esperaba una carpeta respaldo-<fecha>/ (encontradas: ${respaldos.join(', ')})`);

      const respaldoDir = path.join(legado.datos, respaldos[0]);
      for (const f of ['ajustes.json', 'usuarios.json', 'orden.json', 'textos.json', 'tiempo.json', 'capas.json', 'proyeccion.json']) {
        assert.ok(fs.existsSync(path.join(respaldoDir, f)), `Falta ${f} en ${respaldos[0]}`);
      }
      // En el respaldo, textos.json tiene los 2 textos originales (antes de escribir el tercero).
      assert.equal(leerJson(path.join(respaldoDir, 'textos.json')).texts.length, 2);
      assert.equal(fs.readFileSync(path.join(respaldoDir, 'certificado', 'prueba.pem'), 'utf8'), 'CERT-PRUEBA');
      assert.equal(fs.readFileSync(path.join(respaldoDir, 'paginas', 'demo.html'), 'utf8'), '<!doctype html><p>Demo</p>');
      assert.equal(fs.existsSync(path.join(respaldoDir, 'media')), false);
      assert.equal(fs.existsSync(path.join(respaldoDir, 'tmp')), false);
    },
  );
});
