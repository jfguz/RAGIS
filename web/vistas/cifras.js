// RAGIS · Biblioteca en cifras: de qué años, revistas y autores es lo que se lee, y una frase para describirlo en un trabajo.
import { $, api, cabecera, entero, esc, ico, pct, t, tn, vacio } from '../js/base.js';
import { LECTURAS } from './documento.js';

const s = { etiqueta: '', tipo: '', c: null };
const CLASES = { article: 'Artículos', book: 'Libros', chapter: 'Capítulos', thesis: 'Tesis', conference: 'Congresos', report: 'Informes', preprint: 'Preprints', other: 'Otros' };

export default async function cifras(v) {
  const { etiquetas } = await api('/api/etiquetas');
  v.innerHTML = `<a class="migas" href="#biblioteca">${ico('atras')}${t('Biblioteca')}</a>${cabecera(t('Tu biblioteca en cifras'), t('Para describir tus fuentes en un trabajo y para ver qué falta: años, revistas, autores y lecturas.'))}
    <div class="barra"><select id="cif-tipo" aria-label="${t('Mostrar')}"><option value="">${t('Todos')}</option><option value="texto" ${s.tipo === 'texto' ? 'selected' : ''}>${t('Con texto')}</option><option value="referencia" ${s.tipo === 'referencia' ? 'selected' : ''}>${t('Solo referencia')}</option></select>
      ${etiquetas.length ? `<select id="cif-etiqueta" aria-label="${t('Etiqueta')}"><option value="">${t('Todas las etiquetas')}</option>${etiquetas.map((e) => `<option value="${esc(e.etiqueta)}" ${e.etiqueta === s.etiqueta ? 'selected' : ''}>${esc(e.etiqueta)} (${e.n})</option>`).join('')}</select>` : ''}</div><div id="cif-cuerpo"></div>`;
  $('#cif-tipo').addEventListener('change', (e) => { s.tipo = e.target.value; traer(); });
  $('#cif-etiqueta')?.addEventListener('change', (e) => { s.etiqueta = e.target.value; traer(); });
  await traer();
}
const pc = (n, de) => (de ? Math.round((100 * n) / de) : 0);
async function traer() {
  s.c = await api(`/api/cifras?${new URLSearchParams({ etiqueta: s.etiqueta, tipo: s.tipo })}`);
  const { c } = s;
  const caja = $('#cif-cuerpo');
  if (!caja) return;
  if (!c.total) { caja.innerHTML = vacio('grafico', t('Nada que contar todavía'), t('Añade documentos a la Biblioteca o cambia el filtro.')); return; }
  const dato = (n, texto, nota = '') => `<div class="panel"><span class="tenue pequeno">${texto}</span><strong>${n}</strong><span class="pequeno">${nota}</span></div>`;
  caja.innerHTML = `<div class="cifras-meta">${dato(entero(c.total), t('Obras'), t('{n} con texto', { n: entero(c.con_texto) }))}
      ${dato(pct(pc(c.cinco, c.con_anio)), t('De los últimos 5 años'), t('{p} % de los últimos 10', { p: pc(c.diez, c.con_anio) }))}
      ${dato(pct(pc(c.leidos, c.total)), t('Leídas o citadas'), `${entero(c.leidos)} ${t('de')} ${entero(c.total)}`)}</div>
    <section class="panel espacio-arriba"><div class="panel-cabeza"><h2>${t('Para describirla en tu trabajo')}</h2><button class="btn mini" data-accion="copiar" data-texto="${esc(frase(c))}">${ico('copiar')}${t('Copiar')}</button></div><p class="sin-margen">${esc(frase(c))}</p></section>
    ${c.por_anio.length ? `<section class="panel espacio-arriba"><h2>${t('Por año de publicación')}</h2>${barras(c.por_anio)}</section>` : ''}
    <div class="dos-columnas espacio-arriba">${lista(t('Revistas más presentes'), c.revistas)}${lista(t('Autores más presentes'), c.autores)}</div>
    <div class="dos-columnas espacio-arriba">${lista(t('Lectura'), c.lectura.map((x) => ({ ...x, nombre: t((LECTURAS.find((l) => l[0] === x.nombre) || LECTURAS[0])[1]) })))}${lista(t('Tipo de obra'), c.clases.map((x) => ({ ...x, nombre: t(CLASES[x.nombre] || 'Otros') })))}</div>`;
}
/** La descripción del corpus, lista para el apartado de método. */
const frase = (c) => [
  c.con_anio ? t('El corpus reúne {n} publicadas entre {a} y {b} (mediana: {m}).', { n: tn(c.total, 'obra', 'obras'), a: c.primero, b: c.ultimo, m: c.mediana }) : t('El corpus reúne {n}.', { n: tn(c.total, 'obra', 'obras') }),
  c.con_anio ? t('El {p} % es de los últimos cinco años ({a}–{b}) y el {q} %, de los últimos diez.', { p: pc(c.cinco, c.con_anio), q: pc(c.diez, c.con_anio), a: c.este - 4, b: c.este }) : '',
  c.con_anio && c.con_anio < c.total ? t('{n} sin año no entran en esos porcentajes.', { n: tn(c.total - c.con_anio, 'obra', 'obras') }) : '',
  c.revistas.length > 1 ? t('Las revistas con más obras son {v}.', { v: c.revistas.slice(0, 3).map((r) => `${r.nombre} (${r.n})`).join(', ') }) : '',
].filter(Boolean).join(' ');
function lista(titulo, v) {
  const max = Math.max(1, ...v.map((x) => x.n));
  return `<section class="panel"><h2>${titulo}</h2>${v.length ? `<table class="tabla compacta tabla-barras"><tbody>${v.map((x) => `<tr><th scope="row">${esc(x.nombre)}</th><td><meter min="0" max="${max}" value="${x.n}" aria-hidden="true"></meter></td><td class="cifra">${entero(x.n)}</td></tr>`).join('')}</tbody></table>` : `<p class="tenue">${t('Sin datos')}</p>`}</section>`;
}
function barras(v) {
  const [W, H, base] = [900, 190, 160];
  const max = Math.max(...v.map((x) => x.n));
  const paso = W / v.length;
  const ancho = Math.max(2, Math.min(34, paso * 0.78));
  const cada = Math.max(1, Math.ceil(v.length / 12));
  const y = (n) => base - (n / max) * (base - 22);
  return `<svg class="barras-anio" viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(v.filter((x) => x.n).map((x) => `${x.anio}: ${x.n}`).join('; '))}"><line x1="0" x2="${W}" y1="${base}" y2="${base}"/>
    ${v.map((x, i) => { const cx = i * paso + paso / 2; return `${x.n ? `<g><title>${x.anio}: ${tn(x.n, 'obra', 'obras')}</title><rect x="${(cx - ancho / 2).toFixed(1)}" y="${y(x.n).toFixed(1)}" width="${ancho.toFixed(1)}" height="${(base - y(x.n)).toFixed(1)}" rx="2"/>${x.n === max || ancho > 16 ? `<text x="${cx.toFixed(1)}" y="${(y(x.n) - 5).toFixed(1)}">${x.n}</text>` : ''}</g>` : ''}${(v.length - 1 - i) % cada === 0 ? `<text class="eje${i === v.length - 1 ? ' fin' : ''}" x="${(i === v.length - 1 ? W : cx).toFixed(1)}" y="${base + 20}">${x.anio}</text>` : ''}`; }).join('')}</svg>`;
}
