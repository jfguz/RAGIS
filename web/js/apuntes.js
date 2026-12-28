// RAGIS · llevarse lo propio (notas, subrayados, etiquetas y estado de lectura) y reconocerlo cuando vuelve.
import { api, entero, esc, ico, IDIOMA, t, tn, vacio } from './base.js';
import { abrir, acciones } from './dialogos.js';

const FORMATOS = [
  ['apuntes', 'Markdown', 'Para leerlas, corregirlas o seguir en otro programa. Vuelve exacto'],
  ['apuntes-csv', 'CSV', 'Una fila por subrayado, para una hoja de cálculo. Vuelve exacto'],
  ['ris&apuntes=true', 'RIS', 'Las referencias con tus notas dentro (N1), para Zotero, EndNote o Mendeley'],
  ['bibtex&apuntes=true', 'BibTeX', 'Las referencias con tus notas en «annote», que no sale en la bibliografía'],
];
/** `ids`: de qué documentos; vacío, de toda la biblioteca. */
async function sacar(ids) {
  const n = await api(`/api/biblioteca/apuntes?ids=${ids}`);
  const hay = [n.notas && tn(n.notas, 'ficha con notas', 'fichas con notas'), n.subrayados && tn(n.subrayados, 'subrayado', 'subrayados'), n.lectura && tn(n.lectura, 'ficha con su estado de lectura', 'fichas con su estado de lectura'), n.etiquetas && tn(n.etiquetas, 'ficha con etiquetas', 'fichas con etiquetas'), n.favoritos && tn(n.favoritos, 'favorito', 'favoritos')].filter(Boolean);
  abrir(`<div class="cuerpo"><h2>${t('Llevarme mis notas')}</h2>${hay.length ? `<p>${esc(hay.join(' · '))}</p>
      <div class="bajar-en">${FORMATOS.map(([f, nombre, d]) => `<a class="opcion" href="/api/exportar?formato=${f}&idioma=${IDIOMA}&ids=${ids}" download>${ico('bajar')}<span>${nombre}<small>${t(d)}</small></span></a>`).join('')}</div>
      <p class="tenue pequeno">${t('Para volver a traerlas: «Añadir» → «Referencias». Lo que ya esté no se repite, y lo que tengas aquí no se cambia. Los códigos y las entrevistas no van: tienen su propia exportación.')}</p>`
    : vacio('editar', t('Aquí aún no hay nada tuyo'), t('Cuando escribas una nota, subrayes un texto o marques qué has leído, podrás llevártelo desde aquí.'))}</div>
    <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
}
export const opcionApuntes = (ids = '') => `<button class="opcion" data-accion="apuntes-sacar" data-ids="${ids}">${ico('editar')}<span>${t('Llevarme mis notas')}<small>${t('Notas, subrayados y estado de lectura')}</small></span></button>`;
/** ¿Es un .md con notas sacadas de RAGIS? Entra como referencias, no como un documento más. */
export const sonApuntes = async (a) => /\.(md|markdown)$/i.test(a.name) && (await a.slice(0, 200).text()).includes('<!-- ragis:apuntes');
/** Lo que entró, en palabras. */
export const traidos = (n) => [n.subrayados && t('{n} subrayados', { n: entero(n.subrayados) }), n.fichas && t('lo tuyo de {n}', { n: tn(n.fichas, 'ficha', 'fichas') })].filter(Boolean);

acciones['apuntes-sacar'] = (b) => sacar(b.dataset.ids);
