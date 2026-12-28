// RAGIS · Análisis · entrevistas y códigos junto a la encuesta: qué caso es cada una, la tabla conjunta y los códigos como variables.
import { $, $$, api, avisar, aviso, celdaCsv, descargarTexto, esc, ico, t, tn, vacio } from '../js/base.js';
import { cifra } from '../js/graficas.js';
import { acciones, pedir } from '../js/dialogos.js';
import { s, titulo } from './analisis.js';

const u = (r) => `/api/datos/${s.t.id}${r}`;
let caja = null;
let j = null;

export default async function mixto(c) {
  caja = c;
  j = null;
  if (!s.t.documentos.length) {
    c.innerHTML = vacio('capas', t('Aún no hay entrevistas'), t('Añádelas en Códigos como datos propios, ponles códigos y vuelve aquí para cruzarlas con esta tabla.'), `<a class="btn" href="#investigacion/codigos">${t('Ir a Códigos')}</a>`);
    return;
  }
  const { casos } = s.t;
  const unidas = Object.keys(casos.de).length;
  const ids = s.t.variables.filter((v) => v.distintos + v.faltan === s.t.filas);
  c.innerHTML = `<div class="panel"><h2 class="sin-margen">${t('Qué caso es cada entrevista')}</h2><p class="tenue pequeno">${t('Elige la variable que identifica cada caso. RAGIS lo busca en el título de la entrevista y tú lo corriges.')}</p>
      <label>${t('Variable que identifica el caso')}<select id="caso-variable"><option value="">${t('Elige…')}</option>${ids.map((v) => `<option value="${esc(v.nombre)}" ${v.nombre === casos.variable ? 'selected' : ''}>${esc(titulo(v))}</option>`).join('')}</select></label>
      ${casos.variable ? `<details class="espacio-arriba" ${unidas < s.t.documentos.length ? 'open' : ''}><summary>${t('{a} de {b} entrevistas unidas a su caso', { a: unidas, b: s.t.documentos.length })}</summary><div class="lista-elegir espacio-arriba">${s.t.documentos.map((d) => `<div class="fila-item"><span class="recorte">${esc(d.titulo)}</span><input class="corto" data-doc="${d.id}" value="${esc(casos.de[d.id] || '')}" placeholder="${t('sin caso')}" aria-label="${t('Caso')}: ${esc(d.titulo)}"></div>`).join('')}</div></details>` : ''}</div>
    ${unidas ? `<div class="panel espacio-arriba"><div class="barra"><label class="crece">${t('Cruzar los códigos con')}<select id="por"><option value="">${t('Elige…')}</option>${s.t.variables.filter((v) => v.tipo !== 'texto' && v.nombre !== casos.variable).map((v) => `<option value="${esc(v.nombre)}">${esc(titulo(v))}</option>`).join('')}</select></label><button class="btn" data-accion="mixto-codigos">${ico('etiqueta')}${t('Pasar códigos a variables')}</button></div><div id="conjunta"></div></div>` : ''}`;
  $('#caso-variable').addEventListener('change', (e) => { if (e.target.value) unir({ variable: e.target.value }); });
  $$('[data-doc]', c).forEach((e) => e.addEventListener('change', () => unir({ variable: casos.variable, de: Object.fromEntries($$('[data-doc]', c).map((x) => [x.dataset.doc, x.value.trim()]).filter((x) => x[1])) })));
  $('#por')?.addEventListener('change', (e) => ver(e.target.value).catch((err) => avisar(err.message, 'error')));
}
async function unir(datos) {
  try { s.t = { ...s.t, ...(await api(u('/casos'), { metodo: 'PUT', datos })) }; } catch (err) { avisar(err.message, 'error'); }
  mixto(caja);
}

const cita = (c) => `<blockquote>${esc(c.texto)} <cite>(${esc(c.titulo)})</cite></blockquote>`;
async function ver(por) {
  const c = $('#conjunta');
  if (!por) { c.innerHTML = ''; return; }
  j = await api(u(`/conjunta?por=${encodeURIComponent(por)}`));
  if (!j.codigos.length) { c.innerHTML = vacio('etiqueta', t('Ninguna de estas entrevistas tiene códigos'), t('Ponles códigos a sus frases y vuelve aquí para cruzarlos con tus datos.'), `<a class="btn" href="#investigacion/codigos">${t('Ir a Códigos')}</a>`); return; }
  const media = (x) => (x ? `<span class="parte">${cifra(x.media)}</span> <span class="tenue pequeno">${tn(x.n, 'entrevista', 'entrevistas')}</span>` : '—');
  c.innerHTML = `<div class="tabla-caja espacio-arriba"><table class="tabla tabla-conjunta"><thead><tr><th scope="col">${t('Código')}</th>${j.numerica ? `<th scope="col">${esc(j.titulo)}: ${t('media si aparece')}</th><th scope="col">${t('media si no aparece')}</th><th scope="col">${t('Qué se dijo')}</th>` : j.grupos.map((g) => `<th scope="col">${esc(g.nombre)} <span class="tenue">(${g.documentos})</span></th>`).join('')}</tr></thead><tbody>
    ${j.codigos.map((k) => `<tr><th scope="row">${esc(k.nombre)}</th>${j.numerica ? `<td>${media(k.con)}</td><td>${media(k.sin)}</td><td>${k.citas.map(cita).join('')}</td>` : k.grupos.map((g) => `<td><span class="parte">${t('{a} de {b}', { a: g.documentos, b: g.de })}</span> <span class="tenue pequeno">${tn(g.recortes, 'recorte', 'recortes')}</span>${g.citas.map(cita).join('')}</td>`).join('')}</tr>`).join('')}</tbody></table></div>
    ${j.sin_codificar ? aviso(t('Sin ningún código todavía: {n}. Se deja fuera de la cuenta, porque eso no quiere decir que el tema no aparezca.', { n: tn(j.sin_codificar, 'entrevista', 'entrevistas') }), 'info') : ''}
    <div class="barra espacio-arriba"><p class="tenue pequeno crece">${t('Cuenta entrevistas, no personas en general: sirve para ver patrones y volver a los textos, no para generalizar.')}</p><button class="btn mini" data-accion="mixto-bajar">${ico('bajar')}CSV</button></div>`;
}

Object.assign(acciones, {
  'mixto-codigos': async () => {
    const { codigos } = await api('/api/codigos');
    const r = await pedir(t('Pasar códigos a variables'), codigos.map((k) => ({ nombre: `k${k.id}`, etiqueta: k.nombre, tipo: 'casilla' })), t('Crear'), { descripcion: t('Cada código marcado será una variable: 1 si aparece en la entrevista de esa persona y 0 si no. Quien no tiene entrevista, o la tiene sin codificar, queda sin dato.') });
    if (!r) return;
    const x = await api(u('/codigos'), { datos: { codigos: codigos.filter((k) => r[`k${k.id}`]).map((k) => k.id) } });
    avisar(t('Variables creadas: {v}', { v: x.nuevas.join(', ') }), 'ok');
    s.t = { ...s.t, ...x.tabla };
  },
  'mixto-bajar': () => {
    const filas = j.numerica ? [[t('Código'), t('media si aparece'), 'n', t('media si no aparece'), 'n', t('Qué se dijo')], ...j.codigos.map((k) => [k.nombre, k.con?.media, k.con?.n, k.sin?.media, k.sin?.n, k.citas.map((x) => x.texto).join(' | ')])]
      : [[t('Código'), ...j.grupos.flatMap((g) => [`${g.nombre} (${g.documentos})`, `${g.nombre}: ${t('Qué se dijo')}`])], ...j.codigos.map((k) => [k.nombre, ...k.grupos.flatMap((g) => [g.documentos, g.citas.map((x) => x.texto).join(' | ')])])];
    descargarTexto(`${t('tabla_conjunta')}.csv`, `\ufeff${filas.map((f) => f.map(celdaCsv).join(',')).join('\n')}\n`, 'text/csv');
  },
});
