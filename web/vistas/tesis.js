// RAGIS · Mi tesis: el plan con su evidencia, la matriz de consistencia, los códigos, los memos y el uso de la IA.
import { $, api, aviso, avisar, cabecera, copiar, enDocumento, ESQUELETO, esc, ico, IDIOMA, marcarPuesto, menu, puesto, t, vacio, irHasta, entreComillas } from '../js/base.js';
import { abrir, acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { arbolTesis, TIPOS_TESIS } from '../js/codigos.js';
import { verCodigos, verMemos } from './codigos.js';
import './presentar.js';

const s = { d: null, elegido: null, tipo: 'recorte' };
const PESTANAS = [['plan', 'Plan'], ['consistencia', 'Matriz de consistencia'], ['codigos', 'Códigos'], ['memos', 'Memos'], ['ia', 'Uso de la IA']];
const EXPLICA = {
  plan: 'Tus preguntas, objetivos y apartados, cada uno con lo que lo sostiene en tu biblioteca.', consistencia: 'Se hace sola con tu plan: qué objetivo responde a qué pregunta, con qué hipótesis y qué variables.',
  codigos: 'Lo que has subrayado, ordenado por códigos: en los artículos y en tus entrevistas.', memos: 'Tus ideas mientras lees y analizas.', ia: 'Qué se le ha pedido a la IA en esta biblioteca y un texto para declararlo.',
};
const ICONO = { pregunta: 'preguntar', objetivo: 'ok', hipotesis: 'chispa', variable: 'grafico', metodo: 'ajustes', capitulo: 'doc', apartado: 'doc' };
const HIJOS = { pregunta: ['pregunta', 'objetivo', 'hipotesis'], objetivo: ['objetivo', 'hipotesis', 'variable'], hipotesis: ['variable'], capitulo: ['apartado'], apartado: ['apartado'] };
const FALTA = {
  sin_pregunta: 'Empieza por tu pregunta de investigación.', pregunta_sin_refutar: 'Quieres poner a prueba una hipótesis: di qué resultado la refutaría.', pregunta_sin_objetivo: 'Esta pregunta no tiene objetivo.', objetivo_sin_pregunta: 'Este objetivo no responde a ninguna pregunta.',
  objetivo_sin_evidencia: 'Este objetivo no tiene evidencia.', objetivo_sin_capitulo: 'Ningún apartado trata este objetivo.', hipotesis_suelta: 'Esta hipótesis no cuelga de ningún objetivo.',
  variable_sin_instrumento: 'Falta con qué se mide esta variable.', variable_sin_definicion: 'Falta la definición de esta variable.', capitulo_sin_evidencia: 'Este apartado no tiene evidencia.', evidencia_perdida: 'Parte de su evidencia ya no está en RAGIS.',
};
const TIPO_EVIDENCIA = { recorte: ['Recortes', 'editar'], idea: ['Ideas', 'chispa'], documento: ['Documentos', 'biblioteca'], fila: ['Filas de matriz', 'tabla'], pregunta: ['Respuestas guardadas', 'preguntar'], analisis: ['Análisis de datos', 'grafico'], revision: ['Revisiones', 'revision'], certeza: ['Certeza (GRADE)', 'escudo'], metaanalisis: ['Metaanálisis', 'balanza'], memo: ['Memos', 'etiqueta'] };

export default async function tesis(v, arg) {
  const [cual, ...resto] = (arg || 'plan').split('/');
  const p = EXPLICA[cual] ? cual : 'plan';
  v.classList.add('ancha');
  v.innerHTML = cabecera(t('Mi investigación'), t(EXPLICA[p]), `<span id="tesis-acciones" class="acciones ${p === 'codigos' ? 'anchas' : ''}"></span>`)
    + `<nav class="segmentado pestanas-mapa" aria-label="${t('Mi investigación')}">${PESTANAS.map(([id, n]) => `<a class="${id === p ? 'activo' : ''}" ${id === p ? 'aria-current="page"' : ''} href="#investigacion/${id}">${t(n)}</a>`).join('')}</nav><div id="tesis-cuerpo">${ESQUELETO}</div>`;
  await ({ plan: verPlan, consistencia: verConsistencia, codigos: () => verCodigos($('#tesis-cuerpo'), $('#tesis-acciones'), resto), memos: () => verMemos($('#tesis-cuerpo'), $('#tesis-acciones')), ia: verIa })[p]();
}
const exportar = (que) => menu(`${ico('bajar')}${t('Exportar')}`, enDocumento((f) => `/api/tesis/exportar?que=${que}&formato=${f}&idioma=${IDIOMA}`), 'btn', 'derecha');
const cargar = async () => { s.d = await api(`/api/tesis?idioma=${IDIOMA}`); };
const nodo = (id) => s.d.nodos.find((n) => n.id === id);

// ------------------------------------------------------------------ plan
async function verPlan() {
  await cargar();
  const c = $('#tesis-cuerpo');
  if (!c) return;
  const v = s.d.nodos;
  if (!v.length) {
    c.innerHTML = vacio('tesis', t('¿Qué quieres averiguar?'), t('Escribe tu pregunta de investigación. Luego añade los objetivos, las hipótesis y los apartados de tu texto, y ve uniendo a cada uno lo que encuentres.'), `<button class="btn primario" data-accion="tesis-nuevo" data-tipo="pregunta">${ico('mas')}${t('Escribir mi pregunta')}</button><button class="btn" data-accion="tesis-nuevo" data-tipo="capitulo">${t('Empezar por los apartados')}</button>`);
    return;
  }
  $('#tesis-acciones').innerHTML = `${menu(`${ico('mas')}${t('Añadir')}`, ['pregunta', 'objetivo', 'hipotesis', 'variable', 'metodo', 'capitulo'].filter((x) => x !== 'metodo' || !v.some((n) => n.tipo === 'metodo')).map((x) => `<button class="opcion" data-accion="tesis-nuevo" data-tipo="${x}">${ico(ICONO[x])}<span>${t(TIPOS_TESIS[x])}</span></button>`).join(''), 'btn primario', 'derecha')}<button class="btn" data-accion="presentar">${ico('subir')}${t('Presentar')}</button>${exportar('plan')}`;
  if (!nodo(s.elegido)) s.elegido = null;
  c.innerHTML = '<div class="mapa-dos plan-tesis"><section id="plan"></section><aside class="panel" id="plan-lado"></aside></div>';
  pintarPlan();
  pintarLado();
}
function pintarPlan() {
  const v = arbolTesis(s.d.nodos);
  const falta = new Set(s.d.faltas.map((f) => f.nodo));
  const bloque = (titulo, tipos, extra = '') => {
    const suyos = v.filter((n) => tipos.includes(n.tipo));
    return suyos.length ? `<div class="panel"><div class="fila"><h2 class="crece">${t(titulo)}</h2>${extra}</div><ul class="arbol-tesis">${suyos.map((n) => fila(n, falta.has(n.id))).join('')}</ul></div>` : '';
  };
  $('#plan').innerHTML = bloque('Planteamiento', ['pregunta', 'objetivo', 'hipotesis', 'variable']) + bloque('Método', ['metodo']) + bloque('Apartados', ['capitulo', 'apartado'], `<a class="btn mini fantasma" href="#verificar/escribir">${ico('escudo')}${t('Comprobar lo que escribes')}</a>`);
}
function fila(n, falta) {
  const datos = Object.entries(n.tipo === 'pregunta' ? {} : n.datos).map(([k, x]) => `<span><strong>${t(rotulo(k))}:</strong> ${esc(x)}</span>`).join('');
  return `<li class="nivel-${Math.min(4, n.nivel)} ${n.id === s.elegido ? 'elegido' : ''}"><button class="nodo" data-accion="tesis-ver" data-id="${n.id}">${ico(ICONO[n.tipo])}<span class="crece"><span class="tipo-nodo">${t(TIPOS_TESIS[n.tipo])}</span>${n.tipo === 'metodo' ? '' : esc(n.titulo)}${datos ? `<span class="datos-nodo">${datos}</span>` : ''}</span>
    ${falta ? `<span class="estado aviso" title="${t('Tiene algo pendiente')}">${ico('alerta')}</span>` : ''}${n.evidencia.length ? `<span class="chip" title="${t('Evidencia')}">${n.evidencia.length}</span>` : ''}</button>
    ${menu(`${ico('puntos')}<span class="oculto-visual">${t('Más')}</span>`, `${(HIJOS[n.tipo] || []).map((x) => `<button class="opcion" data-accion="tesis-nuevo" data-tipo="${x}" data-padre="${n.id}">${ico('mas')}<span>${t(n.tipo === x && x !== 'apartado' ? { pregunta: 'Pregunta específica', objetivo: 'Objetivo específico' }[x] : TIPOS_TESIS[x])}</span></button>`).join('')}<hr>
      <button class="opcion" data-accion="tesis-editar" data-id="${n.id}">${ico('editar')}<span>${t('Editar')}</span></button><button class="opcion" data-accion="tesis-mover" data-id="${n.id}">${ico('subir')}<span>${t('Subir')}</span></button><button class="opcion" data-accion="tesis-mover" data-id="${n.id}" data-abajo="1">${ico('bajar')}<span>${t('Bajar')}</span></button>
      <button class="opcion peligro" data-accion="tesis-quitar" data-id="${n.id}">${ico('borrar')}<span>${t('Quitar')}</span></button>`, 'btn mini fantasma icono', 'derecha')}</li>`;
}
const rotulo = (k) => [...s.d.de_variable, ...s.d.de_metodo, ...s.d.de_pregunta].find((x) => x[0] === k)[1];

function pintarLado() {
  const c = $('#plan-lado');
  const n = nodo(s.elegido);
  if (!n) {
    c.innerHTML = `<h2>${t('Lo que queda por atar')}</h2>${s.d.faltas.length ? `<ul class="lista-docs lista-larga">${s.d.faltas.map((f) => `<li>${f.nodo ? `<button class="enlace" data-accion="tesis-ver" data-id="${f.nodo}">${esc(nodo(f.nodo).titulo)}</button>` : ''}<div class="tenue pequeno">${t(FALTA[f.que])}</div></li>`).join('')}</ul>` : `<p>${ico('ok')} ${t('Todo está unido: cada pregunta tiene su objetivo, y cada objetivo su evidencia y su apartado.')}</p>`}`;
    return;
  }
  const faltas = s.d.faltas.filter((f) => f.nodo === n.id);
  const valor = (k) => (k === 'clase' ? t(s.d.clases.find((x) => x[0] === n.datos.clase)[1]) : esc(n.datos[k]));
  const ficha = n.tipo !== 'pregunta' ? '' : `<div class="ficha-pregunta">${s.d.de_pregunta.filter(([k]) => n.datos[k]).map(([k, x]) => `<p class="pequeno"><strong>${t(x)}</strong><br>${valor(k)}</p>`).join('')}<div class="barra"><button class="btn mini" data-accion="tesis-ficha" data-id="${n.id}">${ico('editar')}${Object.keys(n.datos).length ? t('Cambiar la ficha') : t('Rellenar la ficha de la pregunta')}</button><button class="btn mini" data-accion="tesis-fondo" data-id="${n.id}">${ico('lupa-doc')}${t('Contestarla con mi biblioteca')}</button></div></div>`;
  c.innerHTML = `<button class="btn mini fantasma" data-accion="tesis-ver">${ico('atras')}${t('Lo que queda por atar')}</button><h2>${esc(n.titulo)}</h2>${n.texto ? `<div class="texto pequeno">${esc(n.texto)}</div>` : ''}
    ${n.enlaces.length ? `<p class="pequeno"><strong>${t('Trata:')}</strong> ${n.enlaces.map((o) => esc(nodo(o)?.titulo || '')).join(' · ')}</p>` : ''}${faltas.map((f) => aviso(t(FALTA[f.que]), 'aviso')).join('')}${ficha}
    <div class="barra"><button class="btn mini primario" data-accion="tesis-buscar" data-id="${n.id}">${ico('mas')}${t('Añadir evidencia')}</button>${n.tipo === 'metodo' ? '' : `<button class="btn mini" data-accion="tesis-sugerir" data-id="${n.id}">${ico('buscar')}${t('Buscar en mi biblioteca')}</button>`}</div>
    ${n.evidencia.map((e) => `<article class="evidencia">${e.existe ? '' : aviso(e.titulo ? t('Ya no está en RAGIS. Al unirla decía:') : t('Ya no está en RAGIS.'), 'aviso')}${e.titulo ? `<div class="pequeno">${e.tipo === 'recorte' ? entreComillas(esc(e.texto)) : `<strong>${esc(e.titulo)}</strong>${e.texto && e.tipo !== 'documento' ? `<div>${esc(e.texto)}</div>` : ''}`}</div>` : ''}${e.nota ? `<div class="nota-analitica">${ico('editar')}<span>${esc(e.nota)}</span></div>` : ''}
      <div class="fila"><span class="tenue pequeno crece">${e.cita ? `(${esc(e.cita)}${e.pagina ? `, ${t('p.')} ${e.pagina}` : ''})` : t(TIPO_EVIDENCIA[e.tipo][0])}</span>${e.existe ? `<a class="btn mini fantasma" href="${enlace(e)}">${t('Ver')}</a>` : ''}<button class="btn mini fantasma icono" data-accion="tesis-soltar" data-id="${e.id}" aria-label="${t('Quitar')}">${ico('cerrar')}</button></div></article>`).join('')}`;
}
const enlace = (e) => ({ recorte: `#documento/${e.doc_id}/r${e.ref}`, idea: `#documento/${e.doc_id}${e.pagina ? `/p${e.pagina}` : ''}`, documento: `#documento/${e.ref}`, fila: `#matriz/${e.ref.split(':')[0]}`, pregunta: `#preguntar/${e.ref}`, analisis: `#analisis/r/${e.ref}`, revision: `#revision/${e.ref}/prisma`, certeza: `#revision/${e.revision}/certeza`, metaanalisis: `#matriz/meta/${e.ref}`, memo: '#investigacion/memos' })[e.tipo];

async function editar(tipo, n, padre) {
  const posibles = { pregunta: ['pregunta'], objetivo: ['objetivo'], hipotesis: ['objetivo', 'pregunta'], variable: ['hipotesis', 'objetivo'], apartado: ['capitulo', 'apartado'] }[tipo] || [];
  const padres = arbolTesis(s.d.nodos).filter((x) => posibles.includes(x.tipo) && x.id !== n?.id);
  const campos = tipo === 'variable' ? s.d.de_variable : tipo === 'metodo' ? s.d.de_metodo : [];
  // un objetivo puede ser parte de otro y responder además a su propia pregunta
  const preguntas = tipo === 'objetivo' ? arbolTesis(s.d.nodos).filter((x) => x.tipo === 'pregunta') : [];
  const suPregunta = n?.enlaces[0] ?? n?.padre_id ?? padre;
  const objetivos = ['capitulo', 'apartado'].includes(tipo) ? s.d.nodos.filter((x) => x.tipo === 'objetivo') : [];
  const previas = tipo === 'pregunta' && !n ? await yaEscritas() : [];
  const pide = pedir(n ? t('Editar') : t(TIPOS_TESIS[tipo]), [
    ...(previas.length ? [{ nombre: 'previa', etiqueta: t('Partir de una que ya escribiste'), tipo: 'lista', ancho: true, valor: '', opciones: [['', t('ninguna')], ...previas.map((x, i) => [i, `${x.de}: ${x.pregunta.slice(0, 110)}`])] }] : []),
    ...(tipo === 'metodo' ? [] : [{ nombre: 'titulo', etiqueta: t({ variable: 'Nombre de la variable', capitulo: 'Título', apartado: 'Título' }[tipo] || 'Escríbelo con tus palabras'), tipo: ['pregunta', 'objetivo', 'hipotesis'].includes(tipo) ? 'texto' : '', filas: 2, valor: n?.titulo || '', requerido: true }]),
    ...(padres.length ? [{ nombre: 'padre', etiqueta: t({ pregunta: 'Es parte de', objetivo: 'Es parte de', hipotesis: 'De qué objetivo', variable: 'De qué hipótesis u objetivo', apartado: 'Dentro de' }[tipo]), tipo: 'lista', ancho: true, valor: n ? n.padre_id : padre, opciones: [['', t('ninguno')], ...padres.map((x) => [x.id, `${'— '.repeat(x.nivel)}${x.titulo.slice(0, 90)}`])] }] : []),
    ...(preguntas.length ? [{ nombre: 'pregunta', etiqueta: t('Responde a'), tipo: 'lista', ancho: true, valor: suPregunta, opciones: [['', t('ninguno')], ...preguntas.map((x) => [x.id, `${'— '.repeat(x.nivel)}${x.titulo.slice(0, 90)}`])] }] : []),
    ...campos.map(([k, x]) => ({ nombre: `d_${k}`, etiqueta: t(x), tipo: 'texto', filas: 2, valor: n?.datos[k] || '' })),
    ...(objetivos.length ? [{ tipo: 'nota', html: t('Objetivos que trata:') }, ...objetivos.map((o) => ({ nombre: `o_${o.id}`, etiqueta: o.titulo.slice(0, 140), tipo: 'casilla', valor: n?.enlaces.includes(o.id) }))] : []),
    { nombre: 'texto', etiqueta: t('Notas (opcional)'), tipo: 'texto', filas: 3, valor: n?.texto || '' },
  ], t('Guardar'));
  if (previas.length) { const f = $('#form-pedir'); f.elements.previa.addEventListener('change', (e) => { f.elements.titulo.value = previas[e.target.value]?.pregunta || ''; }); }
  const r = await pide;
  if (!r) return;
  const datos = {
    tipo, titulo: tipo === 'metodo' ? t('Método') : r.titulo, texto: r.texto, padre_id: Number(r.padre || r.pregunta) || null,
    datos: Object.fromEntries(campos.map(([k]) => [k, r[`d_${k}`]])), enlaces: r.pregunta ? (r.padre ? [Number(r.pregunta)] : []) : objetivos.filter((o) => r[`o_${o.id}`]).map((o) => o.id),
  };
  const { id } = await api(n ? `/api/tesis/${n.id}` : '/api/tesis', { metodo: n ? 'PUT' : 'POST', datos });
  const de = previas[r.previa]?.revision;
  if (de) await api(`/api/tesis/${id}/evidencia`, { datos: { tipo: 'revision', ref: String(de) } });
  s.elegido = id;
  await verPlan();
}
/** Las preguntas escritas en los datos del proyecto o en una revisión que todavía no están en el plan. */
async function yaEscritas() {
  const [p, r] = await Promise.all([api('/api/proyecto').catch(() => null), api('/api/revisiones').catch(() => null)]);
  const ya = new Set(s.d.nodos.map((x) => x.titulo.trim()));
  return [{ de: t('Datos del proyecto'), pregunta: p?.proyecto?.pregunta || '' }, ...(r?.revisiones || []).map((x) => ({ de: x.revision.nombre, pregunta: x.revision.pregunta, revision: x.revision.id }))]
    .filter((x) => x.pregunta.trim() && !ya.has(x.pregunta.trim()));
}

/** La ficha se rellena antes de tener los resultados: qué se sabe, qué falta y qué cambiaría de idea a quien pregunta. */
async function fichaDe(id) {
  const n = nodo(id);
  const ayuda = { sabe: 'Lo que ya dicen los estudios que has leído', falta: 'Lo que ninguno contesta', apoyaria: 'Escríbelo antes de ver los datos', refutaria: 'Qué tendría que salir para que cambiaras de idea' };
  const r = await pedir(t('Ficha de la pregunta'), s.d.de_pregunta.map(([k, x]) => (k === 'clase' ? { nombre: k, etiqueta: t(x), tipo: 'lista', ancho: true, valor: n.datos[k] || '', opciones: [['', t('Sin decidir')], ...s.d.clases.map(([c, y]) => [c, t(y)])] }
    : { nombre: k, etiqueta: t(x), tipo: 'texto', filas: 2, valor: n.datos[k] || '', ayuda: ayuda[k] ? t(ayuda[k]) : '' })), t('Guardar'), { descripcion: esc(n.titulo) });
  if (!r) return;
  await api(`/api/tesis/${id}`, { metodo: 'PUT', datos: { ...n, datos: { ...n.datos, ...r } } });
  await verPlan();
}
/** Recorre los artículos uno a uno y deja la respuesta unida a la pregunta. */
async function contestar(id) {
  const { tarea } = await api('/api/preguntar/a-fondo', { datos: { pregunta: nodo(id).titulo } });
  avisar(t('Leyendo tus artículos uno a uno. Puedes seguir trabajando: la respuesta se unirá a esta pregunta.'));
  seguir(tarea.id, async (x) => {
    if (!x.resultado?.pregunta) return;
    await api(`/api/tesis/${id}/evidencia`, { datos: { tipo: 'pregunta', ref: String(x.resultado.pregunta) } });
    if ($('#plan-lado')) { await cargar(); pintarPlan(); pintarLado(); }
    avisar(t('La respuesta ya está unida a tu pregunta.'), 'ok');
  });
}

// ------------------------------------------------------------------ evidencia
function buscarEvidencia(id) {
  const d = abrir(`<div class="cuerpo"><h2>${t('Añadir evidencia')}</h2><p class="tenue">${esc(nodo(id).titulo)}</p><div class="segmentado" role="group" aria-label="${t('Tipo')}">${Object.entries(TIPO_EVIDENCIA).map(([k, [n]]) => `<button data-t="${k}" ${puesto(k === s.tipo)}>${t(n)}</button>`).join('')}</div>
    <input type="search" id="ev-q" class="espacio-arriba ancho-entero" placeholder="${t('Buscar')}" aria-label="${t('Buscar')}"><div id="ev-lista" class="lista-larga"></div></div><div class="pie-dialogo"><button class="btn primario" data-accion="cerrar-dialogo">${t('Hecho')}</button></div>`, null, 'ancho');
  const ver = async () => {
    const { candidatos } = await api(`/api/tesis/candidatos?${new URLSearchParams({ tipo: s.tipo, q: $('#ev-q', d).value, idioma: IDIOMA })}`);
    const ya = new Set(nodo(id).evidencia.map((e) => `${e.tipo}:${e.ref}`));
    $('#ev-lista', d).innerHTML = candidatos.map((e) => `<div class="candidato"><div class="crece"><strong>${esc(e.tipo === 'recorte' ? e.cita : e.titulo)}</strong>${e.texto ? `<div class="pequeno">${esc(e.texto)}</div>` : ''}</div><button class="btn mini" data-ref="${esc(e.ref)}" ${ya.has(`${e.tipo}:${e.ref}`) ? 'disabled' : ''}>${ya.has(`${e.tipo}:${e.ref}`) ? t('Ya está') : t('Añadir')}</button></div>`).join('') || `<p class="tenue">${t('Nada por aquí.')}</p>`;
  };
  let reloj;
  $('#ev-q', d).addEventListener('input', () => { clearTimeout(reloj); reloj = setTimeout(ver, 200); });
  $('.cuerpo', d).addEventListener('click', async (e) => {
    const b = e.target.closest('button');
    if (b?.dataset.t) { s.tipo = b.dataset.t; marcarPuesto(b.parentElement.querySelectorAll('button'), b); await ver(); return; }
    if (!b?.dataset.ref) return;
    b.disabled = true;
    try { await api(`/api/tesis/${id}/evidencia`, { datos: { tipo: s.tipo, ref: b.dataset.ref } }); b.textContent = t('Ya está'); await cargar(); } catch (x) { avisar(x.message, 'error'); b.disabled = false; }
  });
  d.addEventListener('close', () => { if ($('#plan')) { pintarPlan(); pintarLado(); } }, { once: true });
  ver();
}
async function sugerir(id) {
  const r = await api(`/api/tesis/${id}/sugerir`);
  const d = abrir(`<div class="cuerpo"><h2>${t('Lo más cercano en tu biblioteca')}</h2><p class="tenue">${esc(nodo(id).titulo)}</p><div class="lista-larga">${r.encontrados.map((e, i) => `<div class="candidato"><div class="crece"><strong>${esc(e.titulo)}</strong> <span class="tenue pequeno">${e.pagina ? `${t('p.')} ${e.pagina}` : ''}</span><div class="pequeno">${esc(e.texto)}</div></div><button class="btn mini" data-i="${i}">${t('Añadir')}</button></div>`).join('') || `<p class="tenue">${t('Nada por aquí.')}</p>`}</div></div><div class="pie-dialogo"><button class="btn primario" data-accion="cerrar-dialogo">${t('Hecho')}</button></div>`, null, 'ancho');
  $('.cuerpo', d).addEventListener('click', async (e) => {
    const b = e.target.closest('[data-i]');
    if (!b) return;
    b.disabled = true;
    const x = r.encontrados[b.dataset.i];
    const { recorte } = await api(`/api/documentos/${x.doc_id}/recortes`, { datos: { texto: x.texto, pagina: x.pagina } });
    await api(`/api/tesis/${id}/evidencia`, { datos: { tipo: 'recorte', ref: String(recorte.id) } });
    b.textContent = t('Ya está');
    await cargar();
  });
  d.addEventListener('close', () => { if ($('#plan')) { pintarPlan(); pintarLado(); } }, { once: true });
}

// ------------------------------------------------------------------ matriz de consistencia
async function verConsistencia() {
  await cargar();
  const c = $('#tesis-cuerpo');
  if (!c) return;
  if (!s.d.consistencia.length) { c.innerHTML = vacio('tabla', t('Aún no hay nada que cruzar'), t('Escribe en el plan tus preguntas, objetivos e hipótesis.'), `<a class="btn primario" href="#investigacion/plan">${t('Ir al plan')}</a>`); return; }
  $('#tesis-acciones').innerHTML = exportar('consistencia');
  const celda = (v) => `<td>${v.map((i) => `<p><button class="enlace" data-accion="tesis-editar" data-id="${i}">${esc(nodo(i).titulo)}</button>${Object.entries(nodo(i).tipo === 'variable' ? nodo(i).datos : {}).filter(([k]) => !['definicion', 'operacional'].includes(k)).map(([k, x]) => `<br><span class="tenue pequeno">${t(rotulo(k))}: ${esc(x)}</span>`).join('')}</p>`).join('') || `<span class="estado aviso">${t('falta')}</span>`}</td>`;
  const m = s.d.nodos.find((n) => n.tipo === 'metodo');
  const n = s.d.consistencia.length;
  c.innerHTML = `<div class="tabla-caja"><table class="tabla consistencia"><thead><tr>${['Problema', 'Objetivos', 'Hipótesis', 'Variables', 'Metodología'].map((x) => `<th scope="col">${t(x)}</th>`).join('')}</tr></thead><tbody>${s.d.consistencia.map((f, i) => `<tr class="${f.general ? 'general' : ''}">${celda(f.preguntas)}${celda(f.objetivos)}${celda(f.hipotesis)}${celda(f.variables)}${i ? '' : `<td rowspan="${n}">${m ? Object.entries(m.datos).map(([k, x]) => `<p><strong>${t(rotulo(k))}</strong><br>${esc(x)}</p>`).join('') + `<button class="btn mini" data-accion="tesis-editar" data-id="${m.id}">${t('Editar')}</button>` : `<button class="btn mini" data-accion="tesis-nuevo" data-tipo="metodo">${ico('mas')}${t('Método')}</button>`}</td>`}</tr>`).join('')}</tbody></table></div>`;
}

// ------------------------------------------------------------------ uso de la IA
async function verIa() {
  const r = await api('/api/usos-ia');
  const c = $('#tesis-cuerpo');
  if (!c) return;
  s.declaracion = r.declaracion[IDIOMA];
  c.innerHTML = `<div class="panel"><div class="panel-cabeza"><h2>${t('Declaración para tu publicación')}</h2><div class="fila"><button class="btn mini" data-accion="ia-idioma">${IDIOMA === 'es' ? 'English' : 'Español'}</button><button class="btn mini primario" data-accion="ia-copiar">${ico('copiar')}${t('Copiar')}</button></div></div><div class="texto" id="declaracion">${esc(s.declaracion)}</div>
    <p class="tenue pequeno">${t('Sale del registro de esta biblioteca. Revísala: solo tú sabes qué hiciste fuera de RAGIS y qué pide tu universidad.')}</p></div>
    ${r.usos.length ? `<div class="tabla-caja espacio-arriba"><table class="tabla compacta"><thead><tr>${['Para qué', 'Modelo', 'Veces', 'Desde', 'Hasta'].map((x) => `<th>${t(x)}</th>`).join('')}</tr></thead><tbody>${r.usos.map((u) => `<tr><td>${esc(t(u.tarea))}</td><td><code>${esc(u.modelo)}</code></td><td class="num">${u.veces}</td><td>${u.desde}</td><td>${u.hasta}</td></tr>`).join('')}</tbody></table></div>` : ''}`;
  s.textos = r.declaracion;
}

Object.assign(acciones, {
  'tesis-nuevo': (b) => editar(b.dataset.tipo, null, b.dataset.padre || ''),
  'tesis-editar': async (b) => { const n = nodo(Number(b.dataset.id)); await editar(n.tipo, n); if (location.hash.includes('consistencia')) await verConsistencia(); },
  'tesis-ver': (b) => { s.elegido = Number(b.dataset.id) || null; pintarPlan(); pintarLado(); if (matchMedia('(max-width: 1100px)').matches) irHasta($('#plan-lado'), 'start'); },
  'tesis-mover': async (b) => { await api(`/api/tesis/${b.dataset.id}/mover`, { datos: { abajo: Boolean(b.dataset.abajo) } }); await cargar(); pintarPlan(); },
  'tesis-quitar': async (b) => { if (!(await confirmar(t('¿Quitar esto de tu investigación?'), t('Quitar'), t('Se quita también la unión con su evidencia. Tus recortes, matrices y documentos no se tocan.')))) return; await api(`/api/tesis/${b.dataset.id}`, { metodo: 'DELETE' }); await verPlan(); },
  'tesis-buscar': (b) => buscarEvidencia(Number(b.dataset.id)),
  'tesis-ficha': (b) => fichaDe(Number(b.dataset.id)),
  'tesis-fondo': (b) => contestar(Number(b.dataset.id)),
  'tesis-sugerir': (b) => sugerir(Number(b.dataset.id)),
  'tesis-soltar': async (b) => { await api(`/api/tesis/evidencia/${b.dataset.id}`, { metodo: 'DELETE' }); await cargar(); pintarPlan(); pintarLado(); },
  'ia-idioma': (b) => { const otro = s.declaracion === s.textos.es ? 'en' : 'es'; s.declaracion = s.textos[otro]; $('#declaracion').textContent = s.declaracion; b.textContent = otro === 'es' ? 'English' : 'Español'; },
  'ia-copiar': () => copiar(s.declaracion),
});
