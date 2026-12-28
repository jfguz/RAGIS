// RAGIS · la ficha de una obra: todos sus datos y de qué base salió cada uno. La usan el panel de Literatura y cada documento.
import { enlaceDoi, entero, esc, externo, ico, normal, t, tn, tServidor } from './base.js';

export const TIPOS = { article: 'Artículo', review: 'Revisión', book: 'Libro', chapter: 'Capítulo', thesis: 'Tesis', conference: 'Congreso', report: 'Informe', other: 'Otro' };
/** Qué guarda «revista» en cada tipo de obra. */
export const DONDE = { article: 'Revista', book: 'Editorial', chapter: 'Libro', thesis: 'Universidad', conference: 'Actas o congreso', report: 'Quién lo publica' };
export const IDIOMAS = { es: 'Español', en: 'Inglés', pt: 'Portugués', fr: 'Francés', de: 'Alemán', it: 'Italiano' };

/** El identificador de un documento, siempre a la vista: [clase de estado, texto]. */
export function identidad(d, otro) {
  const n = d.doi ? 'DOI' : otro?.nombre || '';
  if (!n) return ['aviso', t('Sin DOI ni otro identificador')];
  if (d.otro_id.startsWith('url:') && !d.doi) return ['', t('Sin DOI: con su dirección web')];
  const x = { verificado: ['ok', '{n} comprobado'], discrepante: ['aviso', '{n}: es de otra obra'], no_existe: ['error', '{n}: no existe'], sin_metadatos: ['info', '{n}: sin datos para comprobarlo'] }[d.doi_estado] || ['', '{n} sin comprobar'];
  return [x[0], t(x[1], { n: esc(n) })];
}

const igual = (a, b) => normal(String(a ?? '')).replace(/[^\p{L}\p{N}]+/gu, '') === normal(String(b ?? '')).replace(/[^\p{L}\p{N}]+/gu, '');

/**
 * La tabla. `f` es la ficha de las bases (puede faltar) y `mio`, el documento de la biblioteca. Donde los dos no dicen lo
 * mismo manda lo de la persona, y se ve lo que dice la base.
 */
export function tablaFicha(f, { mio = null, otro = null, extra = '' } = {}) {
  const base = (k) => f?.procedencia?.[k] || '';
  const linea = (n, v, de = '') => (v ? `<tr><th scope="row">${t(n)}</th><td>${v}</td><td class="tenue muy-pequeno">${de}</td></tr>` : '');
  const fila = (n, v, k = '') => linea(n, v, esc(base(k)));
  const campo = (n, k, ver = (x) => x) => {
    if (!mio) return fila(n, esc(ver(f[k])), k);
    const [m, b] = [mio[k] ?? '', f?.[k] ?? ''];
    if (m === '' && b === '') return '';
    if (!f || !b || !base(k)) return linea(n, esc(ver(m)), m !== '' && f ? t('tuyo') : '');
    if (igual(m, b)) return linea(n, esc(ver(m)), esc(base(k)));
    return linea(n, `${esc(ver(m)) || '—'}<div class="tenue pequeno">${t('En {b}: {x}', { b: esc(base(k)), x: esc(ver(b)) })} <button class="btn mini fantasma" data-accion="ficha-usar" data-campo="${k}">${t('Usar este')}</button></div>`, m === '' ? t('sin poner') : t('tuyo'));
  };
  const o = mio || f;
  const clase = o.clase || o.tipo;
  const enLibro = clase in DONDE && clase !== 'article';
  const ids = f?.ids || {};
  const doi = mio ? mio.doi : ids.doi;
  const isbn = f?.isbn || [];
  return `<table class="tabla compacta ficha"><tbody>
    ${campo('Título', 'titulo')}${campo('Autores', 'autores')}${campo(DONDE[clase] || 'Revista', 'revista')}${enLibro ? campo('Editores', 'editores') + campo('Traductores', 'traductores') : ''}${['chapter', 'conference', 'thesis'].includes(clase) ? campo(clase === 'thesis' ? 'Repositorio' : 'Editorial', 'editorial') : f?.editorial && !igual(f.editorial, o.revista) ? fila('Editorial', esc(f.editorial), 'editorial') : ''}${enLibro ? campo('Edición', 'edicion') + campo('Ciudad', 'lugar') + campo('Tipo de tesis o de informe', 'genero') : ''}
    ${campo('Año', 'anio')}${enLibro ? campo('Año de la obra original', 'anio_original') : ''}${f?.fecha && f.fecha.length > 4 ? fila('Publicado', esc(f.fecha), 'anio') : ''}${campo('Volumen', 'volumen')}${campo('Número', 'numero')}${campo('Páginas', 'paginas')}
    ${linea('Tipo', esc([t(TIPOS[mio?.clase || f?.tipo] || mio?.clase || f?.tipo || ''), f?.clase_publicacion !== f?.tipo && f?.clase_publicacion].filter(Boolean).join(' · ')), esc(base('clase_publicacion')))}${fila('Idioma', f?.idioma && esc(t(IDIOMAS[f.idioma] || f.idioma)), 'idioma')}
    ${fila('DOI', doi && externo(enlaceDoi(doi), esc(doi)), 'doi')}${otro ? linea('Otro identificador', externo(otro.enlace, esc(otro.nombre))) : ''}
    ${fila('PMID', ids.pmid && externo(`https://pubmed.ncbi.nlm.nih.gov/${ids.pmid}/`, esc(ids.pmid)))}${fila('PMCID', ids.pmcid && externo(`https://pmc.ncbi.nlm.nih.gov/articles/${ids.pmcid}/`, esc(ids.pmcid)))}${fila('arXiv', ids.arxiv && externo(`https://arxiv.org/abs/${ids.arxiv}`, esc(ids.arxiv)))}
    ${fila('ISSN', esc((f?.issn || []).join(', ')), 'issn')}${fila('ISBN', esc(isbn.join(', ')), 'isbn')}${fila('Licencia', esc(f?.licencia || ''), 'licencia')}
    ${f ? fila('Acceso', f.abierto ? `${t('abierto')}${f.via_abierta ? ` (${esc(f.via_abierta)})` : ''}` : t('cerrado o desconocido'), 'via_abierta') : ''}
    ${fila('Citas recibidas', f?.citas && entero(f.citas))}${fila('Referencias que cita', f?.n_referencias && entero(f.n_referencias))}
    ${fila('Palabras clave', esc((f?.palabras_clave || []).join(' · ')), 'palabras_clave')}${fila('Términos MeSH', esc((f?.mesh || []).join(' · ')), 'mesh')}${fila('Temas', esc((f?.temas || []).join(' · ')), 'temas')}
    ${fila('Financiación', (f?.financiadores || []).map((x) => esc(x.nombre + (x.ayudas.length ? ` (${x.ayudas.join(', ')})` : ''))).join('<br>'))}
    ${fila('Copias del PDF', (f?.pdfs || []).map((x) => externo(x.url, esc(tServidor(x.origen)))).join(' · '))}${extra}
    </tbody></table>
    ${f?.autores_detalle?.length ? `<h3 class="subtitulo-panel">${tn(f.autores_detalle.length, 'autor', 'autores')}</h3><ul class="lista pequeno">${f.autores_detalle.slice(0, 60).map((a) => `<li><strong>${esc(a.nombre)}</strong>${a.orcid ? ` · ${externo(`https://orcid.org/${a.orcid}`, 'ORCID')}` : ''}${a.afiliaciones.length ? `<div class="tenue">${esc(a.afiliaciones.join(' · '))}</div>` : ''}</li>`).join('')}</ul>` : ''}
    ${f ? `<p class="tenue muy-pequeno">${t('Datos de: {f}.', { f: esc(f.fuentes.map(tServidor).join(', ')) })}${f.sin_respuesta.length ? ` ${t('No respondieron: {f}.', { f: esc(f.sin_respuesta.map(tServidor).join(', ')) })}` : ''}</p>`
    : `<div class="barra espacio-arriba"><button class="btn" data-accion="doc-ficha">${ico('mundo')}${t('Traer la ficha completa')}</button><span class="tenue pequeno">${t('Con ORCID, palabras clave, licencia y de qué base sale cada dato.')}</span></div>`}`;
}
