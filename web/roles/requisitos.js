import { connect, session, subscribe } from '../core/api.js';
import { $, h } from '../core/dom.js';
import { crearRevision, resumen, volverAComprobar } from '../core/revision.js';

// Revisión del equipo: los programas que el equipo principal necesita, cuáles faltan, qué
// módulos se ven afectados y cómo instalarlos. Manna se abre aquí en vez de en el control
// mientras falte algo, pero nada bloquea: desde aquí se continúa a la app.
// Lo que se dibuja está en core/revision.js, que también monta Ajustes de la ventana principal.
const me = await session.get();
// En el equipo principal no hace falta PIN: se toma el control para poder instalar y comprobar.
if (me.isLocal && me.role !== 'control') await session.open('control').catch(() => {});
const canAct = me.isLocal || me.role === 'control';

const lead = $('#lead');
const footer = $('#footer');
const revision = crearRevision({ modules: $('#modules'), list: $('#list'), esLocal: me.isLocal, puedeActuar: canAct });

subscribe('tools', ({ list: tools, pending, checked }) => {
  if (!checked) return;
  revision.pintar(tools);
  lead.textContent = resumen(pending);
  footer.replaceChildren(...[
    h('div', { class: 'row' }, ...[h('a', { class: 'btn big primary', href: '/control' }, 'Abrir Manna'), canAct && volverAComprobar('btn big')].filter(Boolean)),
    pending > 0 && h('p', {}, 'Esta revisión aparecerá cada vez que se abra Manna hasta que el equipo esté completo. También está en Ajustes, y cada módulo avisa de lo que le falta.'),
    !canAct && h('p', {}, 'Los programas se instalan en el equipo principal, el que tiene conectado el proyector.'),
  ].filter(Boolean));
});

subscribe('jobs', ({ list: all }) => revision.trabajos(all));

connect('requisitos');
