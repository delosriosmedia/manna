// El veredicto de «Probar la conexión»: una función pura, sin tocar document, para poder probarla en Node.
const FRASES = {
  sirve: { frase: 'Esta wifi sirve para el culto.', consejo: '' },
  lenta: { frase: 'Esta wifi sirve, pero va lenta.', consejo: 'Acerca el enrutador o el celular, y usa la red de la iglesia, no la de invitados.' },
  'no-sirve': { frase: 'Esta wifi no sirve para el culto.', consejo: 'Los celulares perderían la conexión. Prueba más cerca del enrutador, en otra red, o pide que revisen la wifi.' },
};

// Rango más cercano: el valor bajo el que queda el 95 % de las idas y vueltas.
const percentil95 = (orden) => orden[Math.ceil(orden.length * 0.95) - 1];

const mediana = (orden) => {
  const mitad = Math.floor(orden.length / 2);
  return orden.length % 2 ? orden[mitad] : (orden[mitad - 1] + orden[mitad]) / 2;
};

// tiempos: los ms de las idas y vueltas que llegaron; fallos: las que no llegaron o pasaron de 2 s; cortes: errores del flujo.
export function veredicto({ tiempos = [], fallos = 0, cortes = 0 } = {}) {
  const orden = [...tiempos].sort((a, b) => a - b);
  if (!orden.length) return { nivel: 'no-sirve', ...FRASES['no-sirve'], tipica: 0, lenta: 0, p95: 0 };
  const p95 = percentil95(orden);
  const cifras = { tipica: mediana(orden), lenta: orden[orden.length - 1], p95 };
  let nivel = 'lenta';
  if (fallos > 2 || cortes > 0 || p95 > 500) nivel = 'no-sirve';
  else if (fallos === 0 && p95 <= 150) nivel = 'sirve';
  return { nivel, ...FRASES[nivel], ...cifras };
}
