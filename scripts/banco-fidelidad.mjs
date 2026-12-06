// Banco de fidelidad (fase E2 de docs/plan-escritorio-rust.md, sección 10): con la misma presentación, la misma versión de
// DeckCraft y las mismas letras, Manna rust tiene que dar lo que da Manna web. Este guion sube presentaciones inventadas
// (y las reales de MANNA_PRESENTACIONES_REALES) a un Manna con DeckCraft de verdad, espera la conversión y guarda por
// diapositiva: número, si se saltó (oculta), tamaño de la imagen y su sha256; por presentación, las letras faltantes y
// reemplazadas de la ficha.
//
//   node scripts/banco-fidelidad.mjs               guarda la referencia (solo con Manna web; con MANNA_CONTRATO no escribe)
//   node scripts/banco-fidelidad.mjs --comparar    vuelve a correr y dice qué diapositiva cambió (sha256 y, con ffmpeg, ssim)
//   MANNA_PRESENTACIONES_REALES=<carpeta> ...      suma las reales: todo lo suyo va a data/fidelidad/reales/, nunca a git
//
// Referencias (en git, solo datos): test/contrato/fidelidad/referencia-<sistema>-<arquitectura>.json. Imágenes (fuera de
// git): data/fidelidad/<sistema>-<arquitectura>/<presentación>/NN.<ext>. Dibujan distinto en cada sistema (letras): una
// referencia por sistema.
import { execFileSync, spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { arrancar, BAJO_PRUEBA } from '../test/contrato/arnes.mjs';
import { sleep } from './lib/chrome.mjs';
import { makeKey } from './lib/keynote.mjs';
import { makeFont } from './lib/letra.mjs';
import { makePptx } from './lib/pptx.mjs';
import { readZip, writeZip } from '../server/modules/slides/pptx.js';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const PLATAFORMA = `${process.platform}-${process.arch}`;
const REFERENCIA = path.join(ROOT, 'test', 'contrato', 'fidelidad', `referencia-${PLATAFORMA}.json`);
const IMAGENES = path.join(ROOT, 'data', 'fidelidad', PLATAFORMA);
const REALES = path.join(ROOT, 'data', 'fidelidad', 'reales');
// El deckcraft-cli de la versión de Manna web (tools.js lo busca en <datos>/herramientas/); no se cambia.
// Desde una copia de .claude/worktrees/, el de la carpeta principal del repositorio, que es donde Manna lo instaló.
const PRINCIPAL = path.dirname(path.resolve(ROOT, execFileSync('git', ['rev-parse', '--git-common-dir'], { cwd: ROOT, encoding: 'utf8' }).trim()));
const DECKCRAFT = process.env.MANNA_DECKCRAFT_CLI || path.join(PRINCIPAL, 'data', 'herramientas', 'deckcraft-cli');
const TOPE_MS = 180_000;

// Cambia el XML de cada diapositiva de un .pptx hecho con makePptx.
function parchar(buf, cambia) {
  const tmp = path.join(os.tmpdir(), `fidelidad-${process.pid}-${crypto.randomBytes(3).toString('hex')}.pptx`);
  fs.writeFileSync(tmp, buf);
  const partes = readZip(tmp, () => true);
  fs.rmSync(tmp);
  return writeZip([...partes].map(([nombre, datos]) => {
    const n = /^ppt\/slides\/slide(\d+)\.xml$/.exec(nombre)?.[1];
    return [nombre, n ? cambia(Number(n), datos.toString('utf8')) : datos];
  }));
}
// Entrada «Aparecer» al pulsar, sobre el recuadro (id 2): lo que DeckCraft con animaciones mueve.
const ANIMACION = '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>';
// Reflejo, bisel y escena 3D en el recuadro: efectos que DeckCraft no tiene (lo que sale se mide, no se supone).
const EFECTO = '<a:effectLst><a:reflection blurRad="6350" stA="50000" endA="300" endPos="55000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst><a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT w="190500" h="190500"/></a:sp3d>';

// Las presentaciones inventadas: { nombre: { ext, datos } }.
function inventadas() {
  const tres = [{ text: 'Uno' }, { text: 'Dos' }, { text: 'Tres' }];
  return {
    normal: { ext: '.pptx', datos: makePptx(tres) },
    'con-oculta': { ext: '.pptx', datos: makePptx([{ text: 'Uno' }, { text: 'Dos', hidden: true }, { text: 'Tres' }, { text: 'Cuatro', hidden: true }]) },
    'con-animacion': { ext: '.pptx', datos: parchar(makePptx([{ text: 'Uno', transition: true }, { text: 'Dos' }]), (n, xml) => (n === 2 ? xml.replace('</p:sld>', `${ANIMACION}</p:sld>`) : xml)) },
    'con-efecto-ajeno': { ext: '.pptx', datos: parchar(makePptx(tres.slice(0, 2)), (n, xml) => (n === 2 ? xml.replace('<a:ln><a:noFill/></a:ln></p:spPr>', `<a:ln><a:noFill/></a:ln>${EFECTO}</p:spPr>`) : xml)) },
    'letra-que-falta': { ext: '.pptx', datos: makePptx([{ text: 'Con Arial' }, { text: 'Sin su letra', font: 'Letra Que Falta' }, { text: 'Con la presente', font: 'Letra Presente' }]) },
    keynote: {
      ext: '.key',
      datos: makeKey([
        { background: 'FFFFFF', items: [{ type: 'text', x: 80, y: 200, w: 800, h: 100, text: 'Keynote uno', size: 48, color: '203864', align: 1, fill: 'DDEBF7' }] },
        { background: 'F2F2F2', items: [{ type: 'text', x: 80, y: 200, w: 800, h: 100, text: 'Keynote dos', size: 48, color: '833C0B', align: 1 }] },
      ]),
    },
  };
}

// Las reales: todo lo suyo (nombres incluidos) queda en data/fidelidad/reales/, nunca en git.
function reales() {
  const carpeta = process.env.MANNA_PRESENTACIONES_REALES;
  if (!carpeta) return {};
  const lista = {};
  for (const f of fs.readdirSync(carpeta).sort()) {
    if (/\.(pptx|ppsx|ppt|key)$/i.test(f)) lista[f] = { ext: path.extname(f).toLowerCase(), datos: fs.readFileSync(path.join(carpeta, f)) };
  }
  return lista;
}

// Qué diapositivas trae el archivo y cuáles están ocultas, según `deckcraft-cli info` (un Keynote se traduce dentro de Manna: sin lista).
function info(archivo) {
  const r = spawnSync(DECKCRAFT, ['info', archivo], { encoding: 'utf8', timeout: 60_000 });
  try { return JSON.parse(r.stdout).slides.map((s, i) => ({ n: (Number.isInteger(s.index) ? s.index : i) + 1, oculta: Boolean(s.hidden) })); } catch { return null; }
}

const sha = (b) => crypto.createHash('sha256').update(b).digest('hex');
const dimensiones = (b) => (b.subarray(1, 4).toString('latin1') === 'PNG' ? { ancho: b.readUInt32BE(16), alto: b.readUInt32BE(20) } : null);

// Sube cada presentación a un Manna con DeckCraft de verdad y devuelve lo medido; las imágenes van a `destino/<nombre>/NN.<ext>`.
async function correr(casos, destino) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-fidelidad-'));
  const datos = path.join(base, 'data');
  fs.mkdirSync(path.join(datos, 'herramientas'), { recursive: true });
  fs.copyFileSync(DECKCRAFT, path.join(datos, 'herramientas', path.basename(DECKCRAFT)), fs.constants.COPYFILE_FICLONE); // en Windows, con su .exe
  const env = { MANNA_FALTA: 'navegador,ffmpeg,yt-dlp,node,cloudflared,deckcraft-web,powerpoint' };
  // Las inventadas llevan sus letras en una carpeta propia (la de Manna, no la del equipo); las reales, las del equipo.
  const esReal = Object.values(casos).some((c) => c.real);
  if (!esReal) {
    const letras = path.join(base, 'letras');
    fs.mkdirSync(letras);
    fs.writeFileSync(path.join(letras, 'Letra Presente.ttf'), makeFont('Letra Presente'));
    env.MANNA_LETRAS = letras;
  }
  const manna = await arrancar({ datos, env });
  const salida = {};
  try {
    const cookie = await manna.entrar();
    for (const [nombre, { ext, datos: bytes, real }] of Object.entries(casos)) {
      const archivo = path.join(base, `entrada${ext}`);
      fs.writeFileSync(archivo, bytes);
      const t0 = Date.now();
      const subida = await manna.pedir(`/api/slides/powerpoint?ext=${ext}&name=${encodeURIComponent(nombre)}`, { method: 'POST', cookie, body: bytes, headers: { 'content-type': 'application/octet-stream' }, signal: AbortSignal.timeout(60_000) });
      if (!subida.ok) { salida[nombre] = { error: `subir: ${subida.status} ${await subida.text()}` }; continue; }
      const { id } = await subida.json();
      let ficha;
      for (const hasta = Date.now() + TOPE_MS; Date.now() < hasta; await sleep(300)) {
        const estado = await (await manna.pedir('/api/state', { cookie })).json();
        ficha = estado.slides?.decks?.find((d) => d.id === id);
        if (ficha && ficha.status !== 'converting') break;
      }
      const dir = path.join(destino, real ? nombre.replace(/[^\w.-]+/g, '_') : nombre);
      fs.rmSync(dir, { recursive: true, force: true });
      if (ficha?.status !== 'ready') { salida[nombre] = { error: `conversión: ${ficha?.status || 'sin ficha'} ${ficha?.error || ''}`.trim() }; continue; }
      fs.mkdirSync(dir, { recursive: true });
      // Las diapositivas del archivo; las ocultas no tienen imagen. Sin lista (Keynote), las que se ven.
      const lista = ext === '.key' ? null : info(archivo);
      const visibles = lista ? lista.filter((s) => !s.oculta).map((s) => s.n) : Array.from({ length: ficha.pages }, (_, i) => i + 1);
      const diapositivas = [];
      for (const s of lista || visibles.map((n) => ({ n, oculta: false }))) {
        if (s.oculta) { diapositivas.push({ numero: s.n, saltada: true }); continue; }
        const v = visibles.indexOf(s.n) + 1;
        const r = await manna.pedir(`${ficha.base}${v}.${ficha.ext}`, { cookie });
        const b = Buffer.from(await r.arrayBuffer());
        const nombreImagen = `${String(s.n).padStart(2, '0')}.${ficha.ext}`;
        fs.writeFileSync(path.join(dir, nombreImagen), b);
        diapositivas.push({ numero: s.n, saltada: false, imagen: nombreImagen, ...(dimensiones(b) || { ancho: ficha.width, alto: ficha.height }), bytes: b.length, sha256: sha(b) });
      }
      salida[nombre] = {
        paginasQueSeVen: ficha.pages, diapositivas, letrasFaltantes: ficha.missingFonts || [], letrasReemplazadas: ficha.replacedFonts || [],
        ...(ficha.soft?.length && { deMiniatura: ficha.soft }), ms: Date.now() - t0,
      };
    }
  } finally {
    await manna.parar();
    // En Windows, el programa recién cerrado tarda un momento en soltar sus archivos (EPERM).
    fs.rmSync(base, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
  return salida;
}

// Sin los tiempos: lo que tiene que dar igual.
const limpio = (r) => JSON.parse(JSON.stringify(r, (k, v) => (k === 'ms' ? undefined : v)));

const ssim = (a, b) => {
  const r = spawnSync('ffmpeg', ['-hide_banner', '-i', a, '-i', b, '-lavfi', 'ssim', '-f', 'null', '-'], { encoding: 'utf8', timeout: 60_000 });
  return /All:([\d.]+)/.exec(r.stderr || '')?.[1] ?? null;
};
const hayFfmpeg = spawnSync('ffmpeg', ['-version'], { encoding: 'utf8' }).status === 0;

// Qué cambió entre lo guardado y lo nuevo (con ssim de cada diapositiva cuya imagen cambió).
function comparar(antes, ahora, dirAntes, dirAhora) {
  const dif = [];
  for (const nombre of new Set([...Object.keys(antes), ...Object.keys(ahora)])) {
    const a = antes[nombre];
    const b = ahora[nombre];
    if (!a || !b) { dif.push(`${nombre}: ${a ? 'ya no está en la corrida' : 'no estaba en la referencia'}`); continue; }
    if (a.error || b.error) { if (a.error !== b.error) dif.push(`${nombre}: error distinto (antes: ${a.error || 'ninguno'}; ahora: ${b.error || 'ninguno'})`); continue; }
    for (const campo of ['paginasQueSeVen', 'letrasFaltantes', 'letrasReemplazadas', 'deMiniatura']) {
      if (JSON.stringify(a[campo]) !== JSON.stringify(b[campo])) dif.push(`${nombre}: ${campo} era ${JSON.stringify(a[campo])} y ahora es ${JSON.stringify(b[campo])}`);
    }
    for (const n of new Set([...a.diapositivas.map((d) => d.numero), ...b.diapositivas.map((d) => d.numero)])) {
      const x = a.diapositivas.find((d) => d.numero === n);
      const y = b.diapositivas.find((d) => d.numero === n);
      if (!x || !y) dif.push(`${nombre} #${n}: ${x ? 'falta ahora' : 'sobra ahora'}`);
      else if (x.saltada !== y.saltada) dif.push(`${nombre} #${n}: saltada era ${x.saltada} y ahora es ${y.saltada}`);
      else if (!x.saltada && x.sha256 !== y.sha256) {
        const s = hayFfmpeg ? ssim(path.join(dirAntes, nombre, x.imagen), path.join(dirAhora, nombre, y.imagen)) : null;
        dif.push(`${nombre} #${n}: la imagen cambió (${x.ancho}x${x.alto} → ${y.ancho}x${y.alto}, ${x.bytes} → ${y.bytes} bytes${s ? `, ssim ${s}` : ''})`);
      }
    }
  }
  return dif;
}

const comparando = process.argv.includes('--comparar');
const conReales = Boolean(process.env.MANNA_PRESENTACIONES_REALES);
const t0 = Date.now();
if (!comparando && BAJO_PRUEBA !== 'web') { console.error('La referencia la escribe Manna web. Con MANNA_CONTRATO solo se puede --comparar.'); process.exit(2); }
if (!fs.existsSync(DECKCRAFT)) { console.error(`No está deckcraft-cli en ${DECKCRAFT} (MANNA_DECKCRAFT_CLI).`); process.exit(2); }
const VERSION_DC = execFileSync(DECKCRAFT, ['--version'], { encoding: 'utf8' }).trim().split(' ').pop(); // la referencia dice con cuál se dibujó

// Dos tandas con su propia carpeta de referencia: las inventadas (JSON en git) y las reales (todo en data/).
const tandas = [{ casos: inventadas(), json: REFERENCIA, imagenes: IMAGENES }];
if (conReales) tandas.push({ casos: Object.fromEntries(Object.entries(reales()).map(([k, v]) => [k, { ...v, real: true }])), json: path.join(REALES, `referencia-${PLATAFORMA}.json`), imagenes: path.join(REALES, PLATAFORMA) });

let hayDiferencias = false;
for (const { casos, json, imagenes } of tandas) {
  if (!Object.keys(casos).length) continue;
  const etiqueta = path.relative(ROOT, json);
  if (!comparando) {
    const r = await correr(casos, imagenes);
    fs.mkdirSync(path.dirname(json), { recursive: true });
    fs.writeFileSync(json, `${JSON.stringify({ origen: `Manna ${BAJO_PRUEBA}`, plataforma: PLATAFORMA, deckcraft: VERSION_DC, presentaciones: limpio(r) }, null, 2)}\n`);
    console.log(`${etiqueta}: ${Object.keys(r).length} presentaciones guardadas`);
    for (const [n, p] of Object.entries(r)) console.log(`  ${n}: ${p.error || `${p.diapositivas.length} diapositivas, ${p.diapositivas.filter((d) => d.saltada).length} saltadas, faltan [${p.letrasFaltantes}], ${p.ms} ms`}`);
    continue;
  }
  if (!fs.existsSync(json)) { console.error(`No hay referencia: ${etiqueta}. Córrelo primero sin --comparar.`); process.exit(2); }
  const antes = JSON.parse(fs.readFileSync(json, 'utf8')).presentaciones;
  const nuevas = fs.mkdtempSync(path.join(os.tmpdir(), 'manna-fidelidad-img-'));
  try {
    const ahora = limpio(await correr(casos, nuevas));
    const dif = comparar(antes, ahora, imagenes, nuevas);
    console.log(`${etiqueta}: ${dif.length ? `${dif.length} diferencias` : 'igual a la referencia'}`);
    dif.forEach((d) => console.log(`  ${d}`));
    hayDiferencias ||= dif.length > 0;
  } finally {
    fs.rmSync(nuevas, { recursive: true, force: true });
  }
}
console.log(`${((Date.now() - t0) / 1000).toFixed(1)} s`);
process.exit(hayDiferencias ? 1 : 0);
