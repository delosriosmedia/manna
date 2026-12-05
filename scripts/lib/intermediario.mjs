// Intermediario TCP entre las pantallas y Manna, para probar la red cortándola a propósito (banco de red, fase E2 de
// docs/plan-escritorio-rust.md, sección 8). No sabe nada de HTTP: solo pasa bytes y puede
//   cortar      cerrar de golpe todas las conexiones (un enrutador que se reinicia);
//   congelar    dejar de pasar datos sin cerrar nada (un wifi dormido): lo que llega se retiene y sale, en orden, al
//               descongelar; puede ser solo hacia el servidor ('ida') o solo hacia la pantalla ('vuelta');
//   demorar     sumar ms a cada trozo, en los dos sentidos;
//   perder      en un porcentaje de trozos suma una demora larga, como una retransmisión de TCP. No se tira ningún byte:
//               TCP los entrega todos y en orden, y un trozo demorado retrasa los que van detrás;
//   escuchar    pasar a escuchar en otro puerto o dirección (el servidor «cambió de dirección»);
//   apuntar     cambiar a qué Manna se pasa lo nuevo (el servidor se reabrió en otro puerto).
// Sin dependencias. Lo que abre vive dentro del proceso del guion, así que se cierra con él.
import net from 'node:net';

export async function intermediario({ destino, host = '127.0.0.1', puerto = 0 }) {
  let hacia = destino; // { host, puerto }
  let escucha = null;
  const conexiones = new Set(); // { cliente, servidor, colas }
  const congelado = { ida: false, vuelta: false };
  let demora = 0;
  let perdida = { pct: 0, ms: 1000 };

  // Una cola por conexión y sentido, para que nada se adelante a lo anterior: lo retenido por el congelado y lo demorado
  // salen en el orden en que llegaron.
  const drenar = (cola) => {
    clearTimeout(cola.reloj);
    while (cola.items.length && !congelado[cola.sentido] && cola.items[0].listo <= Date.now()) {
      const { trozo } = cola.items.shift();
      if (cola.destino.destroyed) cola.items.length = 0;
      else if (trozo) cola.destino.write(trozo);
      else cola.destino.end(); // el cierre ordenado del otro lado llega después de todo lo que había mandado
    }
    if (cola.items.length && !congelado[cola.sentido]) cola.reloj = setTimeout(() => drenar(cola), Math.max(0, cola.items[0].listo - Date.now()));
  };
  const encolar = (cola, trozo) => {
    const extra = Math.random() * 100 < perdida.pct ? perdida.ms : 0;
    const ultimo = cola.items.at(-1)?.listo ?? 0;
    cola.items.push({ trozo, listo: Math.max(ultimo, Date.now() + demora + extra) });
    drenar(cola);
  };

  const atender = (cliente) => {
    const servidor = net.connect({ port: hacia.puerto, host: hacia.host, allowHalfOpen: true });
    const conexion = { cliente, servidor };
    conexion.ida = { sentido: 'ida', items: [], destino: servidor };
    conexion.vuelta = { sentido: 'vuelta', items: [], destino: cliente };
    conexiones.add(conexion);
    const cerrar = () => {
      clearTimeout(conexion.ida.reloj); clearTimeout(conexion.vuelta.reloj);
      conexiones.delete(conexion);
      cliente.destroy(); servidor.destroy();
    };
    for (const s of [cliente, servidor]) { s.on('error', cerrar); s.setNoDelay(true); }
    cliente.on('data', (t) => encolar(conexion.ida, t));
    servidor.on('data', (t) => encolar(conexion.vuelta, t));
    // Un cierre ordenado (FIN) no corta lo retenido: como en una red real, sale detrás de los datos. Todo se suelta
    // cuando los dos lados terminaron de cerrar.
    cliente.on('end', () => encolar(conexion.ida, null));
    servidor.on('end', () => encolar(conexion.vuelta, null));
    let cerrados = 0;
    for (const s of [cliente, servidor]) s.on('close', () => { cerrados += 1; if (cerrados === 2) cerrar(); });
  };

  const abrir = (h, p) => new Promise((ok, mal) => {
    const s = net.createServer({ allowHalfOpen: true }, atender);
    s.once('error', mal);
    s.listen(p, h, () => { s.off('error', mal); ok(s); });
  });
  const cortar = () => { for (const c of [...conexiones]) { c.cliente.destroy(); c.servidor.destroy(); } };
  // Primero deja de aceptar y luego corta lo abierto: close() no termina mientras quede una conexión.
  const cerrarEscucha = () => new Promise((ok) => { if (!escucha) { ok(); return; } escucha.close(() => ok()); cortar(); });

  escucha = await abrir(host, puerto);

  const yo = {
    get host() { return escucha.address().address; },
    get puerto() { return escucha.address().port; },
    get url() { return `http://${yo.host}:${yo.puerto}`; },
    get conexiones() { return conexiones.size; },
    cortar,
    congelar(sentidos = ['ida', 'vuelta']) { for (const s of sentidos) congelado[s] = true; },
    descongelar() {
      congelado.ida = false; congelado.vuelta = false;
      for (const c of conexiones) { drenar(c.ida); drenar(c.vuelta); }
    },
    demorar(ms) { demora = ms; },
    perder(pct, ms = 1000) { perdida = { pct, ms }; },
    apuntar(nuevo) { hacia = nuevo; },
    // Deja de escuchar donde estaba (y corta lo abierto) y escucha en otro sitio. Sin nada, otro puerto de la misma dirección.
    async escuchar({ host: h = yo.host, puerto: p = 0 } = {}) {
      await cerrarEscucha();
      escucha = await abrir(h, p);
      return yo.url;
    },
    async cerrar() { await cerrarEscucha(); escucha = null; },
  };
  return yo;
}
