// La pestaña Explorador de la ventana principal, con el diseño del prototipo y sin datos: las carpetas del equipo y las
// memorias USB llegan con E8 (las pruebas de su API ya están en test/contrato/c1-archivos.test.js). Mientras tanto dice
// qué hará y lleva a Medios, donde hoy se sube lo mismo. No muestra archivos de mentira que confundan.
// Cuando E8 esté: los lugares de GET /api/archivos/lugares en la columna, la carpeta de GET /api/archivos en la rejilla
// (.ex-grid con .fcell) e «Importar a Medios» en el pie.
import { h } from '/core/dom.js';
import { ic } from './piezas.js';

const LUGARES = [['Escritorio', 'x-desktop'], ['Documentos', 'file-text'], ['Descargas', 'download-simple'], ['Imágenes', 'images'], ['Videos', 'video']];

export function createExplorador({ abrir }) {
  const el = h('div', { class: 'exroot' },
    h('nav', { class: 'ex-side', 'aria-label': 'Lugares' },
      h('h2', { class: 'ex-t', id: 'mod-t', tabIndex: -1, dataset: { home: '1' } }, 'Explorador'),
      h('div', { class: 'grp' }, 'Lugares'),
      h('div', { class: 'ex-places' }, ...LUGARES.map(([n, i]) => h('span', { class: 'place', 'aria-disabled': 'true' }, ic(i), n))),
      h('div', { class: 'grp' }, 'Memorias'),
      h('p', { class: 'ps', style: 'padding:4px 12px' }, 'Las memorias USB aparecerán aquí.')),
    h('div', { class: 'ex-main' },
      h('div', { class: 'ex-head' }, h('div', { class: 'row' }, h('div', { class: 'ph-t' }, h('h3', { class: 'pt' }, 'Este equipo'), h('p', { class: 'ps' }, 'Las carpetas y las memorias, para traer fotos y videos a Medios')))),
      h('div', { class: 'ex-grid' }, h('div', { class: 'lempty' }, ic('folder-simple'),
        h('b', {}, 'El Explorador llega con E8'),
        h('span', {}, 'Aquí se verán el Escritorio, Documentos, Descargas, Imágenes y Videos de este equipo, y las memorias USB que se conecten: tocas las fotos y los videos y «Importar a Medios» los copia, sin tocar el original.'),
        h('span', {}, 'Mientras tanto, «Subir» en Medios hace lo mismo desde la ventana del sistema.'),
        h('button', { type: 'button', class: 'btn btn-line', dataset: { act: 'ir-medios' }, onclick: () => abrir('medios') }, ic('images'), 'Abrir Medios'))),
      h('footer', { class: 'ex-foot' }, h('div', { class: 'pf-t' }, h('b', {}, 'Nada elegido'), h('span', {}, 'Con E8: toca las fotos o los videos que quieras llevar a Medios')),
        h('button', { type: 'button', class: 'btn btn-acc', disabled: true, title: 'Llega con E8' }, ic('download-simple'), 'Importar a Medios'))));
  return { el, mostrar: () => {} };
}
