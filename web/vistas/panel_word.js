// RAGIS · Panel para Word: encenderlo, darle su clave y explicar cómo se pone en Word. Nada se instala desde aquí.
import { $, api, aviso, avisar, esc, ico, PROYECTO, t } from '../js/base.js';
import { acciones, confirmar } from '../js/dialogos.js';

const s = { clave: '' };

const codigo = (x) => `<div class="fila"><code class="crece orden">${esc(x)}</code><button type="button" class="btn mini" data-accion="copiar" data-texto="${esc(x)}">${ico('copiar')}${t('Copiar')}</button></div>`;

/** Los pasos en cada sistema. La ruta de Word y la del certificado son de este equipo. */
function pasos(v) {
  const mac = v.sistema === 'macos';
  const fiarse = mac ? `<li><strong>${t('Decide si este Mac se fía del certificado de RAGIS.')}</strong> ${t('Word solo abre el panel si la conexión es de confianza. El certificado lo creó RAGIS en este equipo, solo vale para «localhost» y no puede firmar otros. Copia esta orden en Terminal; macOS te pedirá tu contraseña:')}
      ${codigo(`security add-trusted-cert -r trustRoot -p ssl -p basic -k ~/Library/Keychains/login.keychain-db "${v.certificado}"`)}
      <p class="tenue">${t('O sin Terminal: baja el certificado, ábrelo con Acceso a Llaveros y, en Confiar → SSL, elige «Confiar siempre».')} <a href="/api/word/certificado" download>${t('Bajar el certificado')}</a></p>
      <details><summary>${t('Comprobar que es este')}</summary><p>SHA-256: <code class="orden">${esc(v.huella)}</code></p></details></li>
    <li><strong>${t('Pon el panel en la carpeta de Word.')}</strong> <a href="/api/word/manifiesto" download>${t('Baja el archivo del panel')}</a> ${t('y guárdalo aquí; si la carpeta no existe, créala:')} ${codigo('~/Library/Containers/com.microsoft.Word/Data/Documents/wef')}</li>
    <li><strong>${t('Cierra Word del todo y ábrelo.')}</strong> ${t('Está en Inicio → Complementos → RAGIS.')}</li>` : `<li><strong>${t('Baja el certificado y decide si este equipo se fía de él.')}</strong> <a href="/api/word/certificado" download>${t('Bajar el certificado')}</a>. ${t('En Windows: ábrelo → Instalar certificado → Usuario actual → Entidades de certificación raíz de confianza. Lo creó RAGIS en este equipo, solo vale para «localhost» y no puede firmar otros.')}
      <details><summary>${t('Comprobar que es este')}</summary><p>SHA-256: <code class="orden">${esc(v.huella)}</code></p></details></li>
    <li><strong>${t('Dile a Word dónde está el panel.')}</strong> <a href="/api/word/manifiesto" download>${t('Baja el archivo del panel')}</a> ${t('y guárdalo en una carpeta compartida de tu equipo. En Word: Archivo → Opciones → Centro de confianza → Catálogos de complementos de confianza, añade esa carpeta y marca «Mostrar en el menú».')}</li>
    <li><strong>${t('Cierra Word del todo y ábrelo.')}</strong> ${t('Está en Inicio → Complementos → RAGIS.')}</li>`;
  return `<ol class="lista-puntos">${fiarse}<li><strong>${t('Pega la clave en el panel.')}</strong> ${s.clave ? t('Es la de arriba.') : t('Si no la guardaste, crea otra: la anterior deja de valer.')}</li></ol>`;
}

export async function panelWord(c) {
  if (PROYECTO) { c.innerHTML = ''; return; }
  const v = await api('/api/word/panel');
  if (!c.isConnected) return;
  c.innerHTML = `<section class="panel espacio-arriba"><h2>${t('Panel para Word')}</h2>
    <p>${t('Busca en tu biblioteca y cita sin salir de Word, cambia de estilo y comprueba si la fuente dice lo que escribes.')}</p>
    ${aviso(t('Está sin probar en Word de verdad: solo se ha probado con un Word de mentira. Úsalo con una copia de tu documento. Lo de arriba, subir el archivo, no necesita Word ni este panel.'))}
    ${v.activo ? `<p>${ico('ok')} ${t('Encendido en https://localhost:{p}, solo para este equipo.', { p: v.puerto })} ${v.dias < 60 ? t('Al certificado le quedan {n} días: apágalo y vuelve a encenderlo para crear otro.', { n: v.dias }) : ''}</p>
      ${s.clave ? `${aviso(`<strong>${t('Esta es la clave del panel. Cópiala ahora: no se vuelve a enseñar.')}</strong>${codigo(s.clave)}`, 'ok')}` : ''}
      <details ${s.clave ? 'open' : ''}><summary>${t('Cómo ponerlo en Word')}</summary>${pasos(v)}</details>
      <div class="barra espacio-arriba"><button type="button" class="btn" data-accion="word-encender">${t('Crear otra clave')}</button><button type="button" class="btn peligro" data-accion="word-apagar">${t('Apagar el panel')}</button></div>`
    : `<ul class="lista-puntos"><li>${t('RAGIS abre una segunda dirección en este equipo, con su propia clave. Con ella se busca en tu biblioteca, se escriben las citas y se pregunta al modelo; nada más.')}</li>
        <li>${t('Cada vez que se abre el panel, Word baja de Microsoft su programa office.js. Microsoft ve la dirección de internet de tu equipo y que usas un complemento. Tu texto y tu biblioteca no salen por ahí.')}</li>
        <li>${t('Hace falta Word 16.70 o posterior (Office 2024 o Microsoft 365), y que este equipo se fíe de un certificado: se explica después y lo decides tú.')}</li></ul>
      <div class="barra espacio-arriba"><button type="button" class="btn" data-accion="word-encender">${t('Encender el panel')}</button></div>`}</section>`;
}

const repintar = () => panelWord($('#panel-word'));

acciones['word-encender'] = async () => {
  const { clave } = await api('/api/word/panel', { metodo: 'POST' });
  s.clave = clave;
  await repintar();
};
acciones['word-apagar'] = async () => {
  if (!(await confirmar(t('¿Apagar el panel de Word?'), t('Apagar'), t('Se borran su clave y su certificado. Si dijiste a este equipo que se fiara de él, quítalo también tú: en Mac, en Acceso a Llaveros, busca «RAGIS en este equipo».')))) return;
  await api('/api/word/panel', { metodo: 'DELETE' });
  s.clave = '';
  avisar(t('Panel apagado.'), 'ok');
  await repintar();
};
