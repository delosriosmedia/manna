import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

// Huella del código del servidor: cambia en cuanto cambia cualquier archivo de server/ o la versión.
//
// Manna queda abierto durante horas, y la interfaz (los archivos de web/) se lee del disco en cada
// visita. Si el programa se actualiza con Manna abierto, la interfaz nueva habla con un servidor
// viejo que no conoce sus órdenes: todo parece estar, pero falla al usarlo. Con esta huella el
// servidor se da cuenta de que el código cambió bajo sus pies y lo avisa.
//
// `cache` (opcional, un objeto que quien llama conserva entre vueltas): si el tamaño y la fecha de todos
// los archivos son los de la vuelta anterior, devuelve la misma huella sin releerlos (S3-9).
export function codeSignature(rootDir, cache = {}) {
  const files = [];
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.endsWith('.js')) files.push(full);
    }
  };
  try {
    walk(path.join(rootDir, 'server'));
    const pkg = path.join(rootDir, 'package.json');
    const stamp = [...files, pkg].map((f) => { const st = fs.statSync(f); return `${f}:${st.size}:${st.mtimeMs}`; }).join('\n');
    if (cache.stamp === stamp) return cache.sig;
    const hash = crypto.createHash('sha1');
    for (const full of files) hash.update(`${path.relative(rootDir, full)}\n`).update(fs.readFileSync(full));
    hash.update(fs.readFileSync(pkg));
    cache.sig = hash.digest('hex').slice(0, 12);
    cache.stamp = stamp;
    return cache.sig;
  } catch {
    return null; // a mitad de una copia de archivos: se volverá a mirar
  }
}
