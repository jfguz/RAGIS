// RAGIS · Ajustes, Navegador: la extensión que guarda la página que estás leyendo, y las claves con las que entra.
import { $, api, avisar, aviso, copiar, dia, esc, ico, PROYECTO, t, tServidor } from '../js/base.js';
import { abrir, acciones, confirmar } from '../js/dialogos.js';

/** La extensión solo habla con un RAGIS de su mismo equipo. */
export const AQUI = location.protocol === 'http:' && ['127.0.0.1', 'localhost'].includes(location.hostname);

const pasos = (l) => `<ol class="pasos-cortos">${l.map((x) => `<li>${x}</li>`).join('')}</ol>`;
const cromo = (direccion) => pasos([
  t('Descomprime el archivo y deja la carpeta «ragis-navegador» en un sitio fijo: el navegador la lee de ahí cada vez.'),
  t('Abre {d} en una pestaña nueva.', { d: `<code>${direccion}</code>` }),
  t('Enciende «Modo de desarrollador» (en inglés, «Developer mode»).'),
  t('Pulsa «Cargar descomprimida» («Load unpacked») y elige la carpeta.'),
  t('En el icono de la pieza de puzle, fija RAGIS para tenerlo a la vista.'),
]);
const NAVEGADORES = () => [
  ['Google Chrome', cromo('chrome://extensions')],
  ['Microsoft Edge', cromo('edge://extensions')],
  ['Firefox', pasos([
    t('Abre {d} en una pestaña nueva.', { d: '<code>about:debugging#/runtime/this-firefox</code>' }),
    t('Pulsa «Cargar complemento temporal…» y elige el archivo «manifest.json» de la carpeta ya descomprimida.'),
  ]) + aviso(t('Firefox la quita al cerrarse: solo guarda para siempre las que firma Mozilla, y esta aún no lo está. La versión para desarrolladores y la ESR dejan instalarla sin firmar si cambias un ajuste.'), 'info')],
  ['Safari', `<p>${t('Todavía no. Apple pide convertirla en una aplicación con Xcode y firmarla con una cuenta de desarrollador.')}</p>`],
];

const tabla = (claves) => `<div class="tabla-caja"><table class="tabla compacta apila"><thead><tr><th scope="col">${t('Nombre')}</th><th scope="col">${t('Navegador')}</th><th scope="col">${t('Último uso')}</th><th scope="col">${t('Guardadas')}</th><th scope="col">${t('Acciones')}</th></tr></thead><tbody>${claves.map((k) => `<tr>
    <td><strong>${esc(k.nombre)}</strong><div class="tenue muy-pequeno">${t('Acaba en {f} · creada el {d}', { f: esc(k.final), d: dia(k.creada) })}</div></td>
    <td data-n="${t('Navegador')}">${esc(tServidor(k.navegador)) || t('Sin estrenar')}</td><td data-n="${t('Último uso')}">${k.usada ? dia(k.usada) : '—'}</td><td class="num" data-n="${t('Guardadas')}">${k.guardadas}</td>
    <td class="acciones-fila"><button class="btn mini" data-accion="nav-anular" data-id="${k.id}" data-n="${esc(k.nombre)}">${t('Anular')}</button></td></tr>`).join('')}</tbody></table></div>`;

export default async function navegador(c) {
  if (!AQUI) {
    c.innerHTML = `<h2>${t('Guardar desde el navegador')}</h2>${aviso(t('La extensión solo entra en un RAGIS que esté en el mismo equipo que el navegador. Ábrelo allí, en http://127.0.0.1, para instalarla y conectarla.'), 'info')}`;
    return;
  }
  const { claves } = await api('/api/navegador/claves');
  c.innerHTML = `<h2>${t('Guardar desde el navegador')}</h2>
    <p class="tenue">${t('Estás leyendo un artículo en su página, pulsas el botón de RAGIS y pasa a tu biblioteca con sus datos y su DOI comprobado. Si la página es una lista de resultados, eliges cuáles.')}</p>
    <p class="tenue pequeno">${t('La extensión solo mira la página cuando pulsas el botón y solo habla con este RAGIS. El PDF se guarda si es de acceso abierto, o si ya lo tienes abierto y lo pides.')}</p>
    <h3 class="espacio-arriba">${t('1. Bájala e instálala')}</h3>
    <div class="barra"><a class="btn ${claves.length ? '' : 'primario'}" href="/api/navegador/extension" download>${ico('bajar')}${t('Bajar la extensión')}</a></div>
    ${NAVEGADORES().map(([n, x]) => `<details class="plegable"><summary>${n}</summary>${x}</details>`).join('')}
    <h3 class="espacio-arriba">${t('2. Conéctala')}</h3><p class="tenue">${t('Crea una clave, cópiala entera y pégala en la extensión la primera vez que la abras. Una por navegador.')}</p>
    <form id="nav-nueva"><div class="barra"><label class="crece">${t('Nombre para reconocerla')}<input name="nombre" maxlength="60" required placeholder="${t('Edge del portátil')}"></label><button class="btn primario">${ico('mas')}${t('Crear clave')}</button></div></form>
    ${claves.length ? `<h3 class="espacio-arriba">${t('Navegadores conectados')}</h3>${tabla(claves)}<p class="tenue pequeno">${t('Con esta clave solo se puede guardar: no deja ver tu biblioteca. Si pierdes el equipo o dudas, anúlala.')}</p>` : ''}`;
  $('#nav-nueva').addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      const { clave } = await api('/api/navegador/claves', { datos: { nombre: e.target.nombre.value } });
      const codigo = `${location.origin}${PROYECTO ? `/p/${PROYECTO}` : ''}#${clave}`;
      const d = abrir(`<div class="cuerpo"><h2>${t('Tu clave de conexión')}</h2><p>${t('Cópiala ahora: no se vuelve a enseñar. Si la pierdes, crea otra.')}</p>
        <label>${t('Clave de conexión')}<textarea id="nav-codigo" rows="3" readonly spellcheck="false">${esc(codigo)}</textarea></label>
        <p class="tenue pequeno">${t('No la mandes por correo ni la pegues en una página: es solo para la extensión de este equipo.')}</p></div>
        <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Ya la tengo')}</button><button class="btn primario" data-accion="nav-copiar">${ico('copiar')}${t('Copiar')}</button></div>`);
      $('#nav-codigo', d).select();
      d.addEventListener('close', () => { d.innerHTML = ''; acciones.recargar(); }, { once: true });
    } catch (err) { avisar(err.message, 'error'); }
  });
}

Object.assign(acciones, {
  'nav-copiar': () => copiar($('#nav-codigo').value),
  'nav-anular': async (b) => {
    if (!(await confirmar(t('¿Anular la clave «{n}»?', { n: b.dataset.n }), t('Anular'), t('Ese navegador dejará de guardar aquí hasta que lo conectes con otra clave. Lo que ya guardó se queda.')))) return;
    await api(`/api/navegador/claves/${b.dataset.id}`, { metodo: 'DELETE' });
    avisar(t('Clave anulada.'), 'ok');
    acciones.recargar();
  },
});
