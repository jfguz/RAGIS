// RAGIS · panel de lectura de una obra de la literatura: resumen, ficha completa, PDF y citas.
import { $, api, autoria, aviso, avisar, copiar, enlaceDoi, entero, ESQUELETO, esc, externo, ico, menu, puesto, resaltar, t, tServidor, tamano, tn, deLaPestana, pestanas } from './base.js';
import { puedo } from './compartido.js';
import { acciones, seguir } from './dialogos.js';
import { tablaFicha } from './ficha.js';
import { otrasVias } from './pedirlo.js';
import { visor } from './visor.js';

export const BASES = { openalex: ['OA', 'OpenAlex'], crossref: ['CR', 'Crossref'], pubmed: ['PM', 'PubMed'], europepmc: ['EP', 'Europe PMC'], doaj: ['DJ', 'DOAJ'], arxiv: ['AX', 'arXiv'], scielo: ['SE', 'SciELO'], redalyc: ['RE', 'Redalyc'], saludregional: ['SL', 'Salud, América Latina'], datacite: ['DC', 'DataCite'], scopus: ['SC', 'Scopus'], wos: ['WS', 'Web of Science'], openlibrary: ['OL', 'Open Library'] };
export const FORMATOS = [['ris', 'RIS', 'Zotero, Mendeley, EndNote, Rayyan'], ['bibtex', 'BibTeX', 'LaTeX, JabRef, Quarto'], ['csl', 'CSL-JSON', 'Pandoc, Zotero'], ['csv', 'CSV', 'Excel, R, SPSS'], ['json', 'JSON', 'Ficha completa con todos los datos'], ['apa', 'APA 7', 'Lista de referencias en texto']];
const DOI = {
  verificado: ['ok', 'ok', 'DOI verificado'], discrepante: ['aviso', 'alerta', 'El DOI es de otra obra'], no_existe: ['error', 'alerta', 'El DOI no existe'],
  sin_metadatos: ['info', 'info', 'DOI existe (sin datos legibles)'], sin_comprobar: ['', 'info', 'DOI sin comprobar'], sin_doi: ['', 'info', 'Sin DOI'],
};
export const insigniaDoi = (o) => { const [c, i, x] = DOI[o.doi ? o.estado_doi || 'sin_comprobar' : 'sin_doi']; return `<span class="estado ${c}">${ico(i)}${t(x)}</span>`; };
export const clave = (o) => (o.doi ? `d:${o.doi}` : `t:${(o.titulo || '').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim()}|${o.anio || ''}`);
export const paraServidor = (o) => ({ titulo: o.titulo, autores: o.autores, anio: o.anio, doi: o.doi, revista: o.revista, resumen: o.resumen, volumen: o.volumen, numero: o.numero, paginas: o.paginas, tipo: o.tipo, ids: o.ids, pdf_url: o.pdf_url || '' });
const consulta = (o, mas = {}) => new URLSearchParams(Object.entries({ doi: o.doi, pmid: o.ids?.pmid, pmcid: o.ids?.pmcid, arxiv: o.ids?.arxiv, isbn: o.ids?.isbn, ...mas }).filter(([, v]) => v)).toString();
const tieneId = (o) => Boolean(consulta(o));

export function retractada(o) {
  if (!o.retractado) return '';
  const a = (o.avisos || []).find((x) => x.doi_aviso);
  return `<div class="aviso-caja error" role="alert">${ico('alerta')}<div><strong>${t('Obra retractada.')}</strong> ${t('No la cites como evidencia.')}${a ? ` ${externo(enlaceDoi(a.doi_aviso), t('Ver el aviso'))}${a.fecha ? ` (${esc(a.fecha)})` : ''}` : ''}</div></div>`;
}

/** Añade obras a la biblioteca. Devuelve cuando la referencia ya está; la ficha y el PDF siguen en segundo plano. */
export async function anadir(obras, conPdf, alTerminar) {
  const r = await api('/api/literatura/anadir', { datos: { obras: obras.map(paraServidor), con_pdf: conPdf } });
  r.resultados.forEach((x, i) => { if (x.id) obras[i].en_biblioteca = x.id; });
  const malas = r.resultados.filter((x) => x.estado === 'error').length;
  const ya = r.resultados.length - r.nuevos - malas;
  avisar([t('{n} en la biblioteca', { n: r.nuevos }), ya && t('{n} ya estaban', { n: ya }), malas && t('{n} con error', { n: malas }), conPdf && t('buscando sus PDF…')].filter(Boolean).join(' · '), malas ? 'error' : 'ok');
  seguir(r.tarea, alTerminar, null, { callada: !conPdf });
}

export const opcionesFormato = (accion, href) => FORMATOS.map(([id, n, d]) => (href
  ? `<a class="opcion" href="${esc(href(id))}" download>${ico('bajar')}<span>${n}<small>${t(d)}</small></span></a>`
  : `<button class="opcion" data-accion="${accion}" data-formato="${id}">${ico('bajar')}<span>${n}<small>${t(d)}</small></span></button>`)).join('');

// ------------------------------------------------------------------ el panel
const panel = { obra: null, pestana: 'resumen', ficha: null, atras: [], turno: 0, caja: null, palabras: [], op: {} };
export const abierta = () => panel.obra;

/** op: { palabras, alCambiar(obra), alCerrar() } */
export function mostrar(caja, obra, op = {}, pestana = 'resumen', atras = []) {
  Object.assign(panel, { obra, pestana: tieneId(obra) ? pestana : 'resumen', ficha: null, atras, caja, palabras: op.palabras || [], op, turno: panel.turno + 1 });
  pintar();
  if (tieneId(obra)) pedirFicha(panel.turno);
}
/** Las bases de fuera las consulta, en nombre del proyecto, quien lleva la biblioteca. */
export const sinPermiso = () => t('Para consultar las bases externas te falta el permiso «{p}»: pídeselo a quien lleva el proyecto.', { p: t('Biblioteca') });
export function cerrarPanel() { panel.obra = null; panel.turno += 1; if (panel.caja) panel.caja.innerHTML = ''; panel.op.alCerrar?.(); }
export function verPestana(p) { if (panel.obra) { panel.pestana = p; pintar(); } }

async function pedirFicha(turno) {
  if (!puedo('biblioteca')) { panel.ficha = { error: sinPermiso() }; pintar(); return; }
  try {
    const r = await api(`/api/literatura/ficha?${consulta(panel.obra)}`);
    if (turno !== panel.turno) return;
    panel.ficha = r;
    const f = r.ficha;
    // lo que la lista no traía
    for (const k of ['resumen', 'revista', 'volumen', 'numero', 'paginas', 'autores', 'anio']) if (!panel.obra[k] && f[k]) panel.obra[k] = f[k];
    if (r.en_biblioteca) panel.obra.en_biblioteca = r.en_biblioteca;
    if (f.pdfs?.length && !panel.obra.pdf_url) panel.obra.pdf_url = f.pdfs[0].url;
    if (f.retractado) Object.assign(panel.obra, { retractado: true, avisos: f.avisos });
  } catch (e) {
    if (turno !== panel.turno) return;
    panel.ficha = { error: e.message };
  }
  if (panel.pestana !== 'pdf') pintar();
}

const PESTANAS = [['resumen', 'Resumen'], ['metadatos', 'Metadatos'], ['pdf', 'PDF'], ['citas', 'Citas']];
function pintar() {
  const { obra: o, caja } = panel;
  if (!o || !caja?.isConnected) return;
  const id = tieneId(o);
  caja.innerHTML = `<div class="cabeza-panel">
      <div class="fila">${panel.atras.length ? `<button class="btn mini fantasma" data-accion="obra-atras">${ico('atras')}${t('Volver')}</button>` : ''}<span class="crece"></span>
        ${id ? menu(`${ico('bajar')}${t('Metadatos')}`, opcionesFormato('', (f) => `/api/literatura/metadatos?${consulta(o, { formato: f })}`), 'btn mini', 'derecha') : ''}
        <button class="btn mini" data-accion="obra-apa">${ico('copiar')}APA</button>
        <button class="btn mini icono fantasma" data-accion="obra-cerrar" aria-label="${t('Cerrar el panel')}">${ico('cerrar')}</button></div>
      <h2>${esc(o.titulo)}</h2>
      <p class="tenue pequeno">${esc(o.autores ? o.autores.split(';').slice(0, 8).map((x) => x.trim().split(',').reverse().map((y) => y.trim()).join(' ')).join(', ') + (o.autores.split(';').length > 8 ? ' …' : '') : t('Sin autor'))}</p>
      <p class="tenue pequeno">${[o.revista && `<em>${esc(o.revista)}</em>`, o.volumen && esc(o.volumen + (o.numero ? `(${o.numero})` : '')), o.paginas && `pp. ${esc(o.paginas)}`, o.anio].filter(Boolean).join(' · ')}</p>
      ${retractada(o)}
      <div class="fila acciones-obra">${o.en_biblioteca ? `<a class="btn mini" href="#documento/${o.en_biblioteca}">${ico('ok')}${t('En tu biblioteca: abrir')}</a>`
    : `<button class="btn mini primario" data-accion="obra-anadir" data-pdf="1">${ico('mas')}${t('Añadir con su PDF')}</button><button class="btn mini" data-accion="obra-anadir">${t('Solo la referencia')}</button>`}
        ${o.doi ? externo(enlaceDoi(o.doi), `${ico('enlace')}${t('Ver en la revista')}`, 'btn mini') : o.url ? externo(o.url, `${ico('enlace')}${t('Ver en la web')}`, 'btn mini') : ''}</div>
    </div>
    ${pestanas(PESTANAS.filter(([p]) => p === 'resumen' || id || (p === 'pdf' && o.pdf_url)), panel.pestana, 'obra-pestana', 'cuerpo-obra')}
    <div class="cuerpo-panel" ${deLaPestana('cuerpo-obra', panel.pestana)}></div>`;
  ({ resumen: verResumen, metadatos: verFicha, pdf: verPdf, citas: verCitas })[panel.pestana]($('#cuerpo-obra'));
}

function verResumen(c) {
  const { obra: o, ficha } = panel;
  const f = ficha?.ficha;
  c.innerHTML = `<div class="insignias">${insigniaDoi(o)}${o.abierto || f?.abierto ? `<span class="estado ok">${t('acceso abierto')}</span>` : ''}${o.preprint ? `<span class="estado">preprint</span>` : ''}<span class="estado info">${tn(f?.citas ?? o.citas ?? 0, 'cita', 'citas')}</span></div>
    ${o.resumen ? `<div class="texto lectura">${resaltar(o.resumen, panel.palabras)}</div>` : ficha || !tieneId(o) ? `<p class="tenue">${t('Ninguna de las bases consultadas tiene su resumen.')}</p>` : ESQUELETO}
    ${f?.palabras_clave?.length ? `<h3 class="subtitulo-panel">${t('Palabras clave')}</h3><div>${f.palabras_clave.map((x) => `<span class="chip">${esc(x)}</span>`).join('')}</div>` : ''}
    ${o.razon ? `<p class="tenue muy-pequeno">${t('Por qué sale aquí:')} ${esc(o.razon)}</p>` : ''}`;
}

function verFicha(c) {
  const { ficha } = panel;
  if (!ficha) { c.innerHTML = ESQUELETO; return; }
  if (ficha.error) { c.innerHTML = aviso(esc(ficha.error), 'error'); return; }
  c.innerHTML = `<div class="cita-apa"><div class="texto">${ficha.apa_html}</div></div>${tablaFicha(ficha.ficha)}`;
}

async function verPdf(c) {
  const { obra: o, turno } = panel;
  if (!o.previa) {
    c.innerHTML = `<div class="buscando">${ico('pdf', 'grande')}<p>${t('Buscando una copia de acceso abierto…')}</p><p class="tenue pequeno">${t('Se prueban los repositorios y la página de la revista; puede tardar unos segundos.')}</p><progress aria-label="${t('Avance')}"></progress></div>`;
    try { o.previa = (await api('/api/literatura/pdf', { datos: paraServidor(o) })).previa; } catch (e) {
      if (turno !== panel.turno || panel.pestana !== 'pdf') return;
      const enlaces = [o.pdf_url && externo(o.pdf_url, `${ico('pdf')}${t('Abrir el enlace al PDF')}`, 'btn mini'), o.doi && externo(enlaceDoi(o.doi), `${ico('enlace')}${t('Ver en la revista')}`, 'btn mini')].filter(Boolean).join('');
      $('#cuerpo-obra').innerHTML = `${aviso(esc(e.message), 'info')}<div class="barra">${enlaces}<button class="btn mini" data-accion="obra-pestana" data-p="pdf">${t('Intentar otra vez')}</button></div><div class="barra espacio-arriba">${otrasVias(o, panel.ficha?.por_biblioteca)}</div><p class="tenue pequeno">${t('Si lo tienes por tu universidad, descárgalo allí y arrástralo a la Biblioteca: se unirá a esta referencia.')}</p>`;
      return;
    }
  }
  if (turno !== panel.turno || panel.pestana !== 'pdf') return;
  const p = o.previa;
  const cuerpo = $('#cuerpo-obra');
  cuerpo.innerHTML = `${p.coincide ? '' : aviso(t('No encontré el título en las primeras páginas: comprueba que sea este artículo antes de usarlo.'))}<div id="visor-obra"></div><p class="tenue muy-pequeno">${t('Copia de {o} · {b}', { o: esc(p.origen), b: tamano(p.bytes) })} · ${externo(p.url, t('origen'))}</p>`;
  visor($('#visor-obra'), { paginas: p.paginas, pagina: (n, a) => `/api/previas/${p.clave}/pagina/${n}?ancho=${a}`, pdf: `/api/previas/${p.clave}/pdf` });
}

async function verCitas(c, tipo = 'referencias') {
  if (!puedo('biblioteca')) { c.innerHTML = aviso(sinPermiso(), 'info'); return; }
  const { obra: o, turno } = panel;
  const doi = o.doi || panel.ficha?.ficha?.doi;
  c.innerHTML = `<div class="segmentado">${[['referencias', 'Lo que cita'], ['citas', 'Quién la cita']].map(([k, n]) => `<button ${puesto(k === tipo)} data-accion="obra-citas" data-tipo="${k}">${t(n)}</button>`).join('')}</div><div id="lista-citas">${ESQUELETO}</div>`;
  if (!doi) { $('#lista-citas').innerHTML = aviso(t('Sin DOI no se pueden consultar sus citas.'), 'info'); return; }
  let r;
  try { r = await api(`/api/literatura/relacionadas?${new URLSearchParams({ doi, tipo })}`); } catch (e) { r = { error: e.message }; }
  const l = $('#lista-citas');
  if (turno !== panel.turno || !l) return;
  if (r.error) { l.innerHTML = aviso(esc(r.error)); return; }
  panel.citas = r.obras;
  l.innerHTML = `<p class="tenue pequeno">${tn(r.total, 'obra', 'obras')}${r.obras.length < r.total ? ` · ${t('se ven {n}', { n: r.obras.length })}` : ''} · ${t('según {base}', { base: esc(r.base) })}</p>${r.obras.map((x, i) => `<button class="obra-mini ${x.retractado ? 'retractada' : ''}" data-accion="obra-ir" data-i="${i}"><strong>${esc(x.titulo)}</strong><span class="tenue pequeno">${esc(autoria(x))}${x.revista ? ` · ${esc(x.revista)}` : ''} · ${tn(x.citas || 0, 'cita', 'citas')}${x.retractado ? ` · ${t('retractada')}` : ''}${x.en_biblioteca ? ` · ${t('en tu biblioteca')}` : ''}</span></button>`).join('') || `<p class="tenue">${t('{base} no tiene ninguna.', { base: esc(r.base) })}</p>`}`;
}

Object.assign(acciones, {
  'obra-pestana': (b) => { panel.pestana = b.dataset.p; pintar(); },
  'obra-cerrar': cerrarPanel,
  'obra-citas': (b) => { verCitas($('#cuerpo-obra'), b.dataset.tipo); },
  'obra-ir': (b) => mostrar(panel.caja, panel.citas[Number(b.dataset.i)], panel.op, 'resumen', [...panel.atras, panel.obra]),
  'obra-atras': () => { const a = [...panel.atras]; mostrar(panel.caja, a.pop(), panel.op, 'citas', a); },
  'obra-apa': async () => {
    const o = panel.obra;
    if (panel.ficha?.apa) { await copiar(panel.ficha.apa, t('Referencia APA copiada.')); return; }
    const r = await fetch(`/api/literatura/metadatos?${consulta(o, { formato: 'apa' })}`);
    if (!r.ok) throw new Error(tServidor((await r.json()).error));
    await copiar(await r.text(), t('Referencia APA copiada.'));
  },
  'obra-anadir': async (b) => {
    const o = panel.obra;
    await anadir([o], b.dataset.pdf === '1', () => panel.op.alCambiar?.(o));
    panel.op.alCambiar?.(o);
    pintar();
  },
});
