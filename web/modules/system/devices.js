import { state } from '../../core/api.js';
import { h, dialog } from '../../core/dom.js';
import qrcode from '../../vendor/qrcode.mjs';

function qr(text) {
  const code = qrcode(0, 'M');
  code.addData(text);
  code.make();
  const box = h('div', { class: 'qr' });
  box.innerHTML = code.createSvgTag({ cellSize: 5, margin: 2, scalable: true });
  return box;
}

// Lo que se escribe a mano en el navegador: sin "http://", que el navegador pone solo.
const typed = (url) => url.replace(/^http:\/\//, '');

const deviceAlert = (title, step) => h('div', { class: 'device-alert', role: 'alert' },
  h('strong', {}, title),
  h('p', {}, step));

// "Conectar dispositivos": cómo conectar celulares y otros equipos. Lo que dice (devicesBody) va en la
// tarjeta del QR de la barra de arriba (conexion.js) y, desde Ajustes, en una ventana.
// - Con una sola red real (o sin `networks`, en Manna web), un solo QR con la dirección recomendada.
// - Con dos o más redes reales (cable y wifi), un QR por cada una con el nombre de su tarjeta.
// - Para escribir a mano se ofrece la dirección con nombre ("manna.local"), más corta y estable.
export async function devicesBody(isLocal) {
  const { addresses, networks, nameUrl, altPort, secure, firewall } = state.system;
  const list = Array.isArray(networks) ? networks : [];
  const real = list.filter((n) => !n.virtual);
  const virtual = list.filter((n) => n.virtual);
  const multi = real.length >= 2;
  const body = [];

  if (firewall && firewall.checked !== false) {
    if (firewall.enabled && !firewall.rule) {
      body.push(deviceAlert(
        'Windows no deja entrar a los celulares: falta el permiso del cortafuegos para Manna.',
        'Abre Firewall de Windows → «Permitir una aplicación a través del Firewall» → busca Manna y marca la casilla «Privada». Si no está, pulsa «Permitir otra aplicación» y elige Manna.',
      ));
    }
    if (Array.isArray(firewall.public)) {
      for (const name of firewall.public) {
        if (!name) continue;
        body.push(deviceAlert(
          `La red «${name}» está como Pública: Windows no deja que los celulares entren.`,
          `Cámbiala a Privada: Configuración → Red e Internet → Wi-Fi (o Ethernet) → «${name}» → Tipo de perfil de red → Privada.`,
        ));
      }
    }
  }

  if (!addresses.length) {
    body.push(h('p', { class: 'empty' }, 'Este equipo no está conectado a ninguna red. Conéctalo a la wifi o al cable para que otros dispositivos puedan entrar.'));
  } else {
    let show;
    if (multi) {
      const cards = real.map((net, i) => h('div', { class: 'device-item' },
        h('span', { class: 'device-name' }, net.name, i === 0 && h('span', { class: 'device-rec' }, '(recomendada)')),
        qr(net.url),
        h('code', {}, typed(net.url))));
      body.push(
        h('ol', { class: 'steps' },
          h('li', {}, 'Conecta el celular o equipo a la ', h('strong', {}, 'misma red wifi'), ' que este equipo.'),
          h('li', {}, 'Escanea el código de la red a la que está conectado el celular, o escribe su dirección en el navegador:')),
        h('div', { class: 'device' },
          h('div', { class: 'devices' }, ...cards),
          nameUrl && h('p', { class: 'muted device-named' }, 'También puedes escribir ', h('code', {}, typed(nameUrl)))),
      );
    } else {
      const code = h('div', {});
      const address = h('code', {});
      const fallback = h('p', { class: 'muted', style: 'margin: 0; text-align: center;' });
      show = (url) => {
        code.replaceChildren(qr(url));
        address.textContent = typed(nameUrl || url);
        fallback.replaceChildren(...(nameUrl ? ['Si no abre, escribe ', h('strong', {}, typed(url))] : []));
      };
      show(addresses[0]);

      body.push(
        h('ol', { class: 'steps' },
          h('li', {}, 'Conecta el celular o equipo a la ', h('strong', {}, 'misma red wifi'), ' que este equipo.'),
          h('li', {}, 'Escanea el código con la cámara, o escribe esta dirección en el navegador:')),
        h('div', { class: 'device' }, code, address, fallback),
      );
    }

    // Muchos televisores no abren una dirección sin puerto (la buscan en internet) o la convierten
    // en una página segura. Manna atiende de las dos formas; aquí se dice qué escribir y qué esperar.
    body.push(h('details', { class: 'alt-addresses' },
      h('summary', {}, '¿Es un televisor?'),
      h('p', { class: 'muted' }, 'En el navegador del televisor escribe la dirección completa, con todo:'),
      h('p', {}, h('code', { style: 'user-select: all;' }, altPort ? `${addresses[0]}:${altPort}/proyeccion` : `${addresses[0]}/proyeccion`)),
      secure && h('p', { class: 'muted' }, 'Si el televisor muestra un aviso de seguridad, elige «Avanzado» y luego «Continuar»: la página es este equipo, no un sitio de internet.')));

    if (multi && virtual.length) {
      const extra = h('div', { class: 'device device-extra' });
      const row = h('div', { class: 'row', style: 'flex-wrap: wrap;' }, ...virtual.map((net) => {
        const btn = h('button', {
          class: 'btn',
          title: net.name,
          onclick: () => {
            for (const b of row.children) b.classList.toggle('on', b === btn);
            extra.replaceChildren(
              h('span', { class: 'device-name' }, net.name),
              qr(net.url),
              h('code', {}, typed(net.url)),
            );
          },
        }, typed(net.url));
        return btn;
      }));
      body.push(h('details', { class: 'alt-addresses' },
        h('summary', {}, '¿No conecta? Probar con otra dirección'),
        h('p', { class: 'muted' }, 'Otras direcciones de este equipo (VPN o redes virtuales). Si el dispositivo no logra entrar por las de arriba, elige una para ver su código:'),
        row,
        extra));
    } else if (!multi && addresses.length > 1) {
      body.push(h('details', { class: 'alt-addresses' },
        h('summary', {}, '¿No conecta? Probar con otra dirección'),
        h('p', { class: 'muted' }, 'Este equipo está conectado a más de una red (por ejemplo, wifi y cable). Manna eligió la más probable. Si el dispositivo no logra entrar, elige otra y vuelve a escanear:'),
        h('div', { class: 'row', style: 'flex-wrap: wrap;' }, ...addresses.map((url, i) =>
          h('button', { class: 'btn', onclick: () => show(url) }, typed(url), i === 0 ? ' (recomendada)' : '')))));
    }
  }

  // Si no entra nadie (auditoría integral, N2-2-1, N2-2-2 y N2-2-4): lo que suele ser, dicho para quien está delante.
  if (addresses.length) {
    body.push(h('details', { class: 'alt-addresses', open: Boolean(state.system.portBusy) },
      h('summary', {}, '¿No entra ningún celular?'),
      state.system.portBusy && h('p', {}, `El puerto 80 lo usa otro programa, así que Manna abrió en el ${state.system.port}: las direcciones guardadas sin puerto no abren. Cierra ese programa y reinicia Manna.`),
      h('p', { class: 'muted' }, 'Que el celular esté en la misma wifi que este equipo, no en la de invitados.'),
      h('p', { class: 'muted' }, 'En Windows: la wifi tiene que estar como red Privada (Configuración → Red e Internet → Wi-Fi → la red → Tipo de perfil de red), y en el Firewall de Windows → «Permitir una aplicación», Manna con la casilla «Privada» marcada.')));
  }

  // Desde la fase 35 cada persona entra con su nombre y su PIN (Ajustes → Usuarios).
  body.push(h('p', { class: 'muted', style: 'margin-top: 16px;' }, 'Al entrar, cada persona elige su nombre y escribe su PIN. Los da el administrador, en Ajustes → Usuarios. La pantalla de proyección no pide PIN.'));
  return body;
}

export async function openDevicesDialog(isLocal) {
  dialog('Conectar dispositivos', ...await devicesBody(isLocal));
}
