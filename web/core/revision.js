import { action } from './api.js';
import { h, guard, toast } from './dom.js';
import { icon } from './icons.js';
import { jobRow } from './jobs.js';
import { joinNames, missingFor } from './needs.js';
import { MODULES } from '../modules/registry.js';

// La revisión del equipo, para montarla donde haga falta: /requisitos (web/roles/requisitos.js) y Ajustes de la ventana
// principal (web/ventana/ajustes.js). Dibuja qué funcionará en este equipo, módulo por módulo, y cada programa con su
// avance y cómo instalarlo. La lista de programas la publica el servidor (server/core/tools.js); lo que necesita cada
// módulo lo declara el propio módulo (`needs`).

const LEVELS = { feature: 'Necesario para algunas funciones', optional: 'Opcional' };

export const resumen = (pending) => (pending
  ? 'Manna funciona. A este equipo le falta algún programa: abajo dice qué no se podrá hacer hasta instalarlo.'
  : 'Este equipo tiene todo lo necesario.');

// «Volver a comprobar»: vuelve a revisar el equipo (el servidor publica el resultado en `tools`).
export const volverAComprobar = (cls = 'btn') => h('button', { class: cls, onclick: guard(async () => {
  await action('tools.scan');
  toast('Equipo revisado');
}) }, icon('arrow-clockwise', 16), 'Volver a comprobar');

// El portapapeles solo está disponible en el propio equipo; en los demás, el texto se selecciona a mano.
async function copy(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast('Copiado');
  } catch {
    toast('Selecciona el texto y cópialo.', 'error');
  }
}

// modules y list: dónde se dibujan el resumen por módulo y los programas. esLocal: se puede instalar desde aquí;
// puedeActuar: se puede quitar el aviso de un fallo. nivel: el encabezado de los títulos (h2, o h3 dentro de Ajustes).
export function crearRevision({ modules, list, esLocal, puedeActuar, nivel = 'h2' }) {
  const cards = new Map(); // id -> { el, update(tool), job(job) }
  let jobs = [];

  function createCard(id) {
    const mark = h('span', { class: 'req-mark' });
    const title = h(nivel, {});
    const purpose = h('p', {});
    const status = h('span', { class: 'req-state' });
    const fix = h('div', { class: 'req-fix' });
    const progress = h('div', { class: 'req-job', hidden: true });
    const el = h('section', { class: 'req', dataset: { id } },
      h('div', { class: 'req-head' }, mark, h('div', { class: 'item-text' }, title, purpose), status), progress, fix);
    let last = '';

    return {
      el,
      update(tool) {
        const signature = JSON.stringify(tool);
        if (signature === last) return;
        last = signature;
        el.classList.toggle('missing', !tool.found);
        el.classList.toggle('optional', tool.level === 'optional');
        mark.replaceChildren(icon(tool.found ? 'check-circle' : 'warning-circle', 20));
        title.replaceChildren(tool.name, h('small', {}, tool.found
          ? [tool.detail !== tool.name && tool.detail, tool.version && `versión ${tool.version}`].filter(Boolean).join(' · ')
          : LEVELS[tool.level]));
        purpose.textContent = tool.purpose;
        status.textContent = tool.found ? 'Listo' : tool.level === 'optional' ? 'No está' : 'Falta';
        fix.hidden = tool.found;
        if (tool.found) return;
        const manual = tool.manual;
        fix.replaceChildren(...[
          h('div', { class: 'row' },
            tool.installable && esLocal && h('button', { class: 'btn primary', disabled: tool.installing, onclick: guard(() => action('tools.install', { id })) },
              icon('download-simple', 16), tool.installing ? 'Instalando…' : `Instalar por mí${tool.downloadSize ? ` (${tool.downloadSize})` : ''}`),
            h('a', { class: 'btn', href: tool.link, target: '_blank', rel: 'noopener' }, icon('arrow-square-out', 16), 'Página de descarga')),
          tool.installable && !esLocal && h('p', { class: 'muted' }, 'Se instala desde el equipo principal.'),
          manual && h('details', { open: !tool.installable },
            h('summary', {}, tool.installable ? 'Prefiero instalarlo a mano' : 'Cómo instalarlo'),
            h('ol', {}, ...manual.steps.map((step, i) => h('li', {}, step,
              manual.command && i === 1 && h('div', { class: 'command' }, h('code', {}, manual.command),
                h('button', { class: 'icon-btn', 'aria-label': 'Copiar la orden', title: 'Copiar', onclick: () => copy(manual.command) }, icon('copy', 16))))))),
        ].filter(Boolean));
      },
      job(job) {
        progress.replaceChildren(...(job ? [jobRow(job, { canDismiss: puedeActuar })] : []));
        progress.hidden = !job;
      },
    };
  }

  // Qué funcionará en este equipo, módulo por módulo.
  function renderModules(tools) {
    modules.replaceChildren(h(nivel, {}, 'Qué funcionará en este equipo'), ...MODULES.filter((module) => !module.hidden).map((module) => {
      const missing = missingFor(module, tools);
      const name = module.id === 'ajustes' ? 'Proyector de este equipo' : module.name;
      const detail = missing.length
        ? missing.map((m) => `No se podrá ${m.feature}: falta ${joinNames(m.tools.map((t) => t.name))}.`).join(' ')
        : module.needs ? 'Completo.' : 'Completo. No necesita ningún programa.';
      return h('div', { class: `mod${missing.length ? ' limited' : ''}`, dataset: { id: module.id } },
        icon(missing.length ? 'warning-circle' : 'check-circle', 18),
        h('p', {}, h('strong', {}, name), module.soon && h('small', {}, 'Próximamente'), h('span', {}, detail)));
    }));
  }

  function paintJobs() {
    for (const [id, card] of cards) card.job(jobs.filter((j) => j.owner === 'tools' && j.ref === id).at(-1) || null);
  }

  return {
    // tools: la lista del espacio «tools».
    pintar(tools) {
      renderModules(tools);
      for (const tool of tools) {
        if (!cards.has(tool.id)) {
          cards.set(tool.id, createCard(tool.id));
          list.append(cards.get(tool.id).el);
        }
        cards.get(tool.id).update(tool);
      }
      paintJobs();
    },
    // all: la lista del espacio «jobs».
    trabajos(all) {
      jobs = all;
      paintJobs();
    },
  };
}
