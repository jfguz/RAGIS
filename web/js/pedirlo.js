// RAGIS · cuando no hay copia abierta: entrar por la biblioteca de la universidad o pedir el artículo a quien lo escribió.
import { $, api, copiar, enlaceDoi, esc, externo, ico, IDIOMA, t } from './base.js';
import { puedo } from './compartido.js';
import { abrir, acciones, cerrar } from './dialogos.js';

let obra = null;
const natural = (n) => n.split(',').map((x) => x.trim()).reverse().join(' ').trim();

/** Los dos caminos legales, como botones. `acceso` es la dirección de su biblioteca, si la puso en Ajustes. */
export function otrasVias(o, acceso) {
  if (!o.titulo) return '';
  obra = { ...o, titulo: o.titulo.replace(/\.$/, '') };
  return `${acceso ? externo(acceso, `${ico('base')}${t('Abrir por mi biblioteca')}`, 'btn') : ''}<button class="btn" data-accion="pedir-articulo">${ico('enviar')}${t('Pedirlo a quien lo escribió')}</button>`;
}

const CARTA = {
  es: { asunto: (o) => `Solicitud de copia: ${o.titulo}`, texto: (o, n) => `Hola${n ? `, ${n}` : ''}:\n\nEstoy trabajando en una investigación y me interesa su artículo «${o.titulo}»${o.revista ? `, publicado en ${o.revista}` : ''}${o.anio ? ` (${o.anio})` : ''}${o.doi ? `, ${enlaceDoi(o.doi)}` : ''}. No tengo acceso a él.\n\n¿Podría enviarme una copia para leerla? La versión aceptada por la revista también me sirve.\n\nMuchas gracias.\n\n` },
  en: { asunto: (o) => `Request for a copy: ${o.titulo}`, texto: (o, n) => `Hello${n ? ` ${n}` : ''},\n\nI am working on a research project and I am interested in your article “${o.titulo}”${o.revista ? `, published in ${o.revista}` : ''}${o.anio ? ` (${o.anio})` : ''}${o.doi ? `, ${enlaceDoi(o.doi)}` : ''}. I do not have access to it.\n\nCould you send me a copy to read? The version accepted by the journal would also be fine.\n\nThank you very much.\n\n` },
};

Object.assign(acciones, {
  'pedir-articulo': async () => {
    const o = obra;
    let contactos = [];
    if (o.doi && puedo('biblioteca')) { try { contactos = (await api(`/api/literatura/ficha?${new URLSearchParams({ doi: o.doi })}`)).ficha.contactos; } catch { /* sin red: la carta se escribe igual */ } }
    const primero = (o.autores || '').split(';')[0].trim();
    const pinta = () => {
      const f = $('#carta').elements;
      const c = contactos.find((x) => x.correo === f.para.value.trim());
      const l = CARTA[f.idioma.value];
      f.asunto.value = l.asunto(o);
      f.texto.value = l.texto(o, natural(c?.nombre || primero));
    };
    abrir(`<div class="cuerpo"><h2>${t('Pedir el artículo a quien lo escribió')}</h2>
      <p class="tenue pequeno">${contactos.length ? t('El correo es el que figura en el propio artículo, según {b}. RAGIS no envía nada: se abre en tu programa de correo.', { b: esc(contactos[0].origen) })
    : `${t('Ninguna base dice a qué correo escribir. Suele estar en la página de la revista o en su perfil.')} ${o.doi ? externo(enlaceDoi(o.doi), t('Página del artículo')) : ''} · ${externo(`https://orcid.org/orcid-search/search?${new URLSearchParams({ searchQuery: natural(primero) })}`, t('Buscar su perfil en ORCID'))}`}</p>
      <form id="carta" class="formulario"><label>${t('Para')}<input name="para" type="email" list="contactos" value="${esc(contactos[0]?.correo || '')}"><datalist id="contactos">${contactos.map((c) => `<option value="${esc(c.correo)}">${esc(natural(c.nombre))}</option>`).join('')}</datalist></label>
        <label>${t('Idioma')}<select name="idioma"><option value="en">English</option><option value="es" ${IDIOMA === 'es' ? 'selected' : ''}>Español</option></select></label>
        <label class="ancho">${t('Asunto')}<input name="asunto"></label><label class="ancho">${t('Mensaje')}<textarea name="texto" rows="11"></textarea></label></form></div>
      <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn" data-accion="carta-copiar">${ico('copiar')}${t('Copiar')}</button><button class="btn primario" data-accion="carta-abrir">${ico('enviar')}${t('Abrir en mi correo')}</button></div>`, () => {
      pinta();
      $('#carta [name=idioma]').addEventListener('change', pinta);
      $('#carta [name=para]').addEventListener('change', pinta);
      $('#carta').addEventListener('submit', (e) => e.preventDefault());
    });
  },
  'carta-copiar': async () => { const f = $('#carta').elements; await copiar(`${f.asunto.value}\n\n${f.texto.value}`, t('Copiado.')); },
  'carta-abrir': () => {
    const f = $('#carta').elements;
    location.href = `mailto:${encodeURIComponent(f.para.value.trim()).replace('%40', '@')}?subject=${encodeURIComponent(f.asunto.value)}&body=${encodeURIComponent(f.texto.value)}`;
    cerrar();
  },
});
