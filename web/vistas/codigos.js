// RAGIS · pestañas Códigos y Memos de Mi tesis: árbol de códigos, recortes, tabla código × documento y entrevistas.
import { $, api, aviso, avisar, dia, enDocumento, esc, ico, IDIOMA, menu, minuto, puesto, t, tn, vacio, entreComillas } from '../js/base.js';
import { botonTesis, chips, enArbol } from '../js/codigos.js';
import { puedo } from '../js/compartido.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';
import './entrevistas.js';

const s = { v: [], sin: 0, codigo: null, ambito: '', q: '', modo: 'recortes', memos: [], sinRevisar: new Set() };
const AMBITOS = [['', 'Todo'], ['literatura', 'Artículos'], ['propios', 'Datos propios']];
let caja;
let barra;

/** Un documento para el anexo, o la tabla suelta. */
const enTabla = (ruta) => `${enDocumento(ruta)}<a class="opcion" href="${ruta('csv')}" download>${ico('bajar')}<span>CSV</span></a>`;

export async function verCodigos(c, b, resto = []) {
  if (/^(acuerdo|nuevos|historia)$/.test(resto[0])) { await (await import('./codificacion.js')).default(c, b, resto); return; }
  caja = c;
  barra = b;
  if (resto[0]) s.codigo = Number(resto[0]) || null;
  const [{ codigos, sin_codigo: sin }, { documentos: propios }, { ids }] = await Promise.all([api('/api/codigos'), api('/api/documentos?tipo=propio&orden=titulo'), puedo('datos') ? api('/api/propios/por-revisar') : { ids: [] }]);
  Object.assign(s, { v: codigos, sin, sinRevisar: new Set(ids) });
  if (!caja.isConnected) return;
  if (!codigos.some((x) => x.id === s.codigo)) s.codigo = null;
  barra.innerHTML = `<button class="btn primario" data-accion="cod-nuevo">${ico('mas')}${t('Código')}</button><button class="btn" data-accion="cod-propio">${ico('subir')}${t('Añadir entrevista')}</button>
    ${menu(`${ico('escudo')}${t('Método')}`, [...(puedo('datos') ? [['investigacion/codigos/acuerdo', 'Segunda persona', 'Otra persona codifica a ciegas y se mide el acuerdo'], ['investigacion/codigos/nuevos', 'Códigos nuevos por entrevista', 'Cuándo apareció cada código por primera vez']] : []), ['investigacion/codigos/historia', 'Historia de los códigos', 'Cuándo se creó, cambió, unió o dividió cada uno, y por qué'], ['verificar/guia/srqr', 'Guía SRQR', 'Lo que una revista espera leer de un estudio cualitativo'], ['verificar/guia/coreq', 'Guía COREQ', 'Lo mismo, con más detalle, para entrevistas y grupos focales']].map(([a, n, d]) => `<a class="opcion" href="#${a}"><span>${t(n)}<small>${t(d)}</small></span></a>`).join(''))}
    ${menu(`${ico('bajar')}${t('Exportar')}`, [['qdpx', 'REFI-QDA', 'Para seguir en QualCoder, NVivo, ATLAS.ti o MAXQDA'], ['csv', 'CSV', 'Los recortes con sus códigos y notas'], ['tabla', 'CSV', 'Cuántos recortes hay de cada código en cada documento']].map(([f, n, d]) => `<a class="opcion" href="/api/codigos/exportar?formato=${f}&ambito=${s.ambito}" download>${ico('bajar')}<span>${n}<small>${t(d)}</small></span></a>`).join('') + `<hr><h4 class="subtitulo-panel">${t('Libro de códigos')}</h4>${enTabla((f) => `/api/codigos/libro?formato=${f}&ambito=${s.ambito}&idioma=${IDIOMA}`)}`, 'btn', 'derecha')}`;
  const total = new Map();
  const sumar = (id) => { if (!total.has(id)) total.set(id, codigos.find((x) => x.id === id).recortes + codigos.filter((x) => x.padre_id === id).reduce((n, x) => n + sumar(x.id), 0)); return total.get(id); };
  codigos.forEach((x) => sumar(x.id));
  caja.innerHTML = `<div class="codigos-dos"><aside class="panel"><div class="lista-grupos">
      <button ${puesto(!s.codigo && s.modo !== 'sin', 'grupo-red')} data-accion="cod-ver">${ico('capas')}<span class="crece">${t('Todos los recortes')}</span></button>
      ${enArbol(codigos).map((x) => `<div class="fila-codigo"><button ${puesto(x.id === s.codigo, `grupo-red nivel-${Math.min(4, x.nivel)} c${x.color || 0}`)} data-accion="cod-ver" data-id="${x.id}" title="${esc(x.descripcion)}"><span class="punto-color"></span><span class="crece">${esc(x.nombre)}</span><span class="tenue">${total.get(x.id) || ''}</span></button></div>`).join('')}
      ${s.sin ? `<button ${puesto(s.modo === 'sin', 'grupo-red')} data-accion="cod-ver" data-sin="1">${ico('info')}<span class="crece tenue">${t('Sin código')}</span><span class="tenue">${s.sin}</span></button>` : ''}</div>
      ${codigos.length ? '' : `<p class="tenue pequeno">${t('Un código es una etiqueta para lo que subrayas: «sentido», «jubilación», «pérdidas»…')}</p>`}
      ${propios.length ? `<h4 class="subtitulo-panel">${t('Tus datos')}</h4><ul class="lista-docs">${propios.map((d) => `<li><a href="#documento/${d.id}">${esc(d.titulo)}</a>${porRevisar(d.id)}</li>`).join('')}</ul>` : ''}</aside>
    <section><div class="barra filtros-cod"><div class="segmentado" role="group" aria-label="${t('De dónde')}">${AMBITOS.map(([k, n]) => `<button data-accion="cod-ambito" data-a="${k}" ${puesto(k === s.ambito)}>${t(n)}</button>`).join('')}</div>
      <div class="segmentado" role="group" aria-label="${t('Cómo verlo')}">${[['recortes', 'Recortes'], ['tabla', 'Tabla'], ['juntos', 'Coinciden']].map(([k, n]) => `<button data-accion="cod-modo" data-m="${k}" ${puesto(k === s.modo || (k === 'recortes' && s.modo === 'sin'))}>${t(n)}</button>`).join('')}</div>
      <span class="crece"></span><input type="search" id="cod-q" placeholder="${t('Buscar en los recortes')}" value="${esc(s.q)}" aria-label="${t('Buscar en los recortes')}"></div><div id="cod-cuerpo"></div></section></div>`;
  let reloj;
  $('#cod-q').addEventListener('input', (e) => { s.q = e.target.value; clearTimeout(reloj); reloj = setTimeout(pintar, 200); });
  await pintar();
}
const repetir = () => verCodigos(caja, barra);
/** La transcribió un programa y nadie la ha escuchado todavía. */
const porRevisar = (id) => (s.sinRevisar.has(id) ? ` <span class="estado aviso">${t('por revisar')}</span>` : '');

async function pintar() {
  if (s.modo === 'tabla' || s.modo === 'juntos') { await pintarTabla(); return; }
  const { recortes } = await api(`/api/codigos/recortes?${new URLSearchParams({ q: s.q, ambito: s.modo === 'sin' ? 'sin' : s.ambito, ...(s.codigo ? { codigo: s.codigo } : {}) })}`);
  const c = $('#cod-cuerpo');
  if (!c) return;
  const x = s.v.find((y) => y.id === s.codigo);
  let doc = null;
  const cabeza = x ? `<div class="panel-cabeza"><div><h2 class="fila"><span class="punto-color c${x.color || 0}"></span>${esc(x.nombre)}</h2>${x.descripcion ? `<p class="tenue">${esc(x.descripcion)}</p>` : ''}</div>${menu(t('Cambiar'), `<button class="opcion" data-accion="cod-editar">${ico('editar')}<span>${t('Editar')}</span></button><button class="opcion" data-accion="cod-nuevo" data-padre="${x.id}">${ico('mas')}<span>${t('Añadir uno dentro')}</span></button><button class="opcion" data-accion="cod-unir">${ico('capas')}<span>${t('Unir con otro')}</span></button><button class="opcion" data-accion="cod-dividir">${ico('cambio')}<span>${t('Dividir en dos')}</span></button><button class="opcion peligro" data-accion="cod-borrar">${ico('borrar')}<span>${t('Borrar')}</span></button>`, 'btn mini', 'derecha')}</div>` : '';
  c.innerHTML = cabeza + (recortes.length ? recortes.slice(0, 400).map((r) => { const nuevo = r.doc_id !== doc; doc = r.doc_id; return `${nuevo ? `<h3 class="doc-recortes"><a href="#documento/${r.doc_id}">${esc(r.titulo)}</a>${r.propio ? ` <span class="estado info">${t('dato propio')}</span>${porRevisar(r.doc_id)}` : ''}</h3>` : ''}<article class="resultado recorte"><div class="texto">${entreComillas(esc(r.texto))}</div>${r.nota ? `<div class="nota-analitica">${ico('editar')}<span>${esc(r.nota)}</span></div>` : ''}
      <div class="pie-resultado">${chips(s.v, r.codigos)}<span class="crece"></span><a class="btn mini fantasma" href="#documento/${r.doc_id}/r${r.id}">${r.pagina ? `${t('p.')} ${r.pagina}` : r.cuando ? `min ${minuto(r.cuando[0])}` : t('Ver')}</a>${botonTesis('recorte', r.id, 'btn mini fantasma')}</div></article>`; }).join('') + (recortes.length > 400 ? aviso(t('Se enseñan los primeros {n}. Filtra o expórtalos para verlos todos.', { n: 400 }), 'info') : '')
    : vacio('etiqueta', s.q || x ? t('Ningún recorte aquí') : t('Aún no has subrayado nada'), `${t('Abre un artículo, elige texto en su PDF con el ratón y ponle un código.')}${puedo('datos') ? '' : ` ${t('Lo que venga de entrevistas no se te enseña: hace falta el permiso «Datos».')}`}`, `<a class="btn" href="#biblioteca/tipo:texto">${t('Ir a la Biblioteca')}</a>`));
}
async function pintarTabla() {
  const d = await api(`/api/codigos/tabla?ambito=${s.ambito}`);
  const c = $('#cod-cuerpo');
  if (!c) return;
  const nombre = (id) => esc(d.codigos.find((x) => x.id === id)?.nombre || '');
  if (!d.casillas.length) { c.innerHTML = vacio('tabla', t('Aún no hay nada codificado'), t('Pon códigos a tus recortes para ver aquí en qué documentos sale cada uno.')); return; }
  if (s.modo === 'juntos') {
    c.innerHTML = d.juntos.length ? `<p class="tenue">${t('Códigos que caen en el mismo recorte, en uno que está dentro de otro o, en una entrevista, en dos que se pisan.')}</p><div class="tabla-caja"><table class="tabla compacta"><thead><tr><th>${t('Código')}</th><th>${t('Con')}</th><th class="num">${t('Recortes')}</th></tr></thead><tbody>${d.juntos.map(([a, b, n]) => `<tr><td>${nombre(a)}</td><td>${nombre(b)}</td><td class="num">${n}</td></tr>`).join('')}</tbody></table></div>` : vacio('capas', t('Ningún código coincide con otro'), t('Saldrán aquí cuando dos códigos caigan en el mismo recorte o en recortes que se pisan.'));
    return;
  }
  const n = new Map(d.casillas.map(([a, b, x]) => [`${a}:${b}`, x]));
  c.innerHTML = `<div class="tabla-caja caja-matriz"><table class="tabla compacta tabla-huecos"><thead><tr><th scope="col" class="fija"><span class="oculto-visual">${t('Código')}</span></th>${d.documentos.map((x) => `<th scope="col"><a href="#documento/${x[0]}" title="${esc(x[1])}">${esc(x[2])}</a></th>`).join('')}</tr></thead><tbody>${enArbol(d.codigos).map((x) => `<tr><th scope="row" class="fija nivel-${Math.min(4, x.nivel)}">${esc(x.nombre)}</th>${d.documentos.map((y) => { const k = n.get(`${x.id}:${y[0]}`); return `<td><span class="casilla ${k ? `hay n${Math.min(5, k)}` : ''}">${k || ''}</span></td>`; }).join('')}</tr>`).join('')}</tbody></table></div>`;
}
/** Por qué se toca el libro de códigos: queda en su historia. */
const PORQUE = () => ({ nombre: 'porque', etiqueta: t('Por qué (opcional; queda en la historia de los códigos)'), ancho: true, extra: 'maxlength="1000"' });
const campos = (x = {}, padre = null) => [
  { nombre: 'nombre', etiqueta: t('Nombre'), valor: x.nombre || '', requerido: true, extra: 'maxlength="120"' }, { nombre: 'descripcion', etiqueta: t('Qué entra y qué no (opcional)'), tipo: 'texto', filas: 4, valor: x.descripcion || '', ayuda: t('Qué es. Cuándo se usa: … Cuándo no: … Ejemplo: …') },
  { nombre: 'padre_id', etiqueta: t('Dentro de'), tipo: 'lista', valor: x.padre_id ?? padre ?? '', opciones: [['', t('sin padre')], ...enArbol(s.v).filter((y) => y.id !== x.id).map((y) => [y.id, `${'— '.repeat(y.nivel)}${y.nombre}`])] },
  { nombre: 'color', etiqueta: t('Color'), tipo: 'lista', valor: x.color || '', opciones: [['', t('automático')], ...['azul', 'naranja', 'verde', 'rojo', 'violeta', 'ocre', 'turquesa', 'gris', 'oliva', 'magenta'].map((n, i) => [i, t(n)])] },
];
/** Parte de los recortes de un código pasa a otro nuevo, a su lado. */
async function dividir() {
  const x = s.v.find((y) => y.id === s.codigo);
  const suyos = (await api(`/api/codigos/recortes?codigo=${x.id}`)).recortes.filter((r) => r.codigos.includes(x.id));
  if (suyos.length < 2) { avisar(t('Hacen falta al menos dos recortes para dividir un código.')); return; }
  const r = await pedir(t('Dividir «{x}»', { x: x.nombre }), [{ nombre: 'nombre', etiqueta: t('Nombre del código nuevo'), requerido: true, extra: 'maxlength="120"' }, { nombre: 'descripcion', etiqueta: t('Qué entra y qué no (opcional)'), tipo: 'texto', filas: 2 },
    ...suyos.map((y) => ({ nombre: `r${y.id}`, tipo: 'casilla', ancho: true, etiqueta: `${y.texto.length > 160 ? `${y.texto.slice(0, 160)}…` : y.texto} (${y.titulo})` })), PORQUE()], t('Dividir'), { descripcion: t('Marca los recortes que pasan al código nuevo. Los demás se quedan donde están.') });
  if (!r) return;
  ({ id: s.codigo } = await api(`/api/codigos/${x.id}/dividir`, { datos: { nombre: r.nombre, descripcion: r.descripcion, porque: r.porque, recortes: suyos.filter((y) => r[`r${y.id}`]).map((y) => y.id) } }));
  await repetir();
}

// ------------------------------------------------------------------ memos
export async function verMemos(c, b) {
  caja = c;
  barra = b;
  const [{ memos }, { codigos }] = await Promise.all([api('/api/memos'), api('/api/codigos')]);
  Object.assign(s, { memos, v: codigos });
  if (!c.isConnected) return;
  b.innerHTML = memos.length ? `<button class="btn primario" data-accion="memo-nuevo">${ico('mas')}${t('Memo')}</button>${menu(`${ico('bajar')}${t('Exportar')}`, enTabla((f) => `/api/memos/exportar?formato=${f}&idioma=${IDIOMA}`), 'btn', 'derecha')}` : '';
  c.innerHTML = memos.length ? memos.map((m) => `<article class="resultado"><div class="panel-cabeza"><h3>${esc(m.titulo)}</h3><span class="tenue pequeno">${dia(m.modificado)}</span></div><div class="texto">${esc(m.texto)}</div>
      <div class="pie-resultado">${chips(codigos, m.codigo_id ? [m.codigo_id] : [])}${m.doc_id ? `<a class="chip" href="#documento/${m.doc_id}">${esc(m.documento.slice(0, 60))}</a>` : ''}<span class="crece"></span>${botonTesis('memo', m.id, 'btn mini fantasma')}<button class="btn mini fantasma" data-accion="memo-editar" data-id="${m.id}">${t('Editar')}</button><button class="btn mini fantasma icono" data-accion="memo-borrar" data-id="${m.id}" aria-label="${t('Borrar')}">${ico('borrar')}</button></div></article>`).join('')
    : vacio('editar', t('Aún no hay memos'), t('Un memo es una idea tuya: por qué has creado un código, qué se repite, qué no te cuadra. Puedes unirlo a un código o a un documento.'), `<button class="btn primario" data-accion="memo-nuevo">${ico('mas')}${t('Escribir el primero')}</button>`);
}
async function editarMemo(m) {
  const { documentos } = await api('/api/documentos?orden=titulo');
  const { documentos: propios } = await api('/api/documentos?tipo=propio&orden=titulo');
  const r = await pedir(m ? t('Editar') : t('Memo'), [{ nombre: 'titulo', etiqueta: t('Título'), valor: m?.titulo || '', requerido: true }, { nombre: 'texto', etiqueta: t('Texto'), tipo: 'texto', filas: 9, valor: m?.texto || '' },
    { nombre: 'codigo_id', etiqueta: t('Sobre el código'), tipo: 'lista', valor: m?.codigo_id ?? '', opciones: [['', t('ninguno')], ...enArbol(s.v).map((y) => [y.id, `${'— '.repeat(y.nivel)}${y.nombre}`])] },
    { nombre: 'doc_id', etiqueta: t('Sobre el documento'), tipo: 'lista', valor: m?.doc_id ?? '', opciones: [['', t('ninguno')], ...[...propios, ...documentos].map((d) => [d.id, d.titulo.slice(0, 90)])] }], t('Guardar'));
  if (!r) return;
  await api(m ? `/api/memos/${m.id}` : '/api/memos', { metodo: m ? 'PUT' : 'POST', datos: { titulo: r.titulo, texto: r.texto, codigo_id: Number(r.codigo_id) || null, doc_id: Number(r.doc_id) || null } });
  await verMemos(caja, barra);
}

Object.assign(acciones, {
  'cod-ver': async (b) => { s.codigo = Number(b.dataset.id) || null; s.modo = b.dataset.sin ? 'sin' : 'recortes'; await repetir(); },
  'cod-ambito': async (b) => { s.ambito = b.dataset.a; await repetir(); },
  'cod-modo': async (b) => { s.modo = b.dataset.m; await repetir(); },
  'cod-nuevo': async (b) => { const r = await pedir(t('Código nuevo'), campos({}, Number(b.dataset.padre) || null), t('Crear')); if (r) { ({ id: s.codigo } = await api('/api/codigos', { datos: { ...r, padre_id: Number(r.padre_id) || null } })); await repetir(); } },
  'cod-editar': async () => { const r = await pedir(t('Editar'), [...campos(s.v.find((x) => x.id === s.codigo)), PORQUE()], t('Guardar')); if (r) { await api(`/api/codigos/${s.codigo}`, { metodo: 'PUT', datos: { ...r, padre_id: Number(r.padre_id) || null } }); await repetir(); } },
  'cod-unir': async () => {
    const x = s.v.find((y) => y.id === s.codigo);
    const r = await pedir(t('Unir «{x}» con otro código', { x: x.nombre }), [{ nombre: 'a', etiqueta: t('Sus recortes pasan a'), tipo: 'lista', ancho: true, opciones: enArbol(s.v).filter((y) => y.id !== x.id).map((y) => [y.id, `${'— '.repeat(y.nivel)}${y.nombre}`]) }, PORQUE()], t('Unir'));
    if (r?.a) { await api(`/api/codigos/${x.id}/unir`, { datos: { a: Number(r.a), porque: r.porque } }); s.codigo = Number(r.a); await repetir(); }
  },
  'cod-borrar': async () => { const x = s.v.find((y) => y.id === s.codigo); const r = await pedir(t('¿Borrar el código «{x}»?', { x: x.nombre }), [PORQUE()], t('Borrar'), { peligro: true, descripcion: t('Sus recortes se quedan, sin ese código.') }); if (!r) return; await api(`/api/codigos/${x.id}`, { metodo: 'DELETE', datos: { porque: r.porque } }); s.codigo = null; await repetir(); },
  'cod-dividir': dividir,
  'memo-nuevo': () => editarMemo(null),
  'memo-editar': (b) => editarMemo(s.memos.find((m) => m.id === Number(b.dataset.id))),
  'memo-borrar': async (b) => { if (!(await confirmar(t('¿Borrar este memo?'), t('Borrar')))) return; await api(`/api/memos/${b.dataset.id}`, { metodo: 'DELETE' }); await verMemos(caja, barra); },
});
