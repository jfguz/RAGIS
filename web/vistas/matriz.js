// RAGIS · Matriz: los estudios en filas, lo que se quiere saber en columnas y, en cada celda, el dato con su cita literal y
// su página. Los datos sin respaldo claro quedan «por revisar»; lo que la persona corrige no se vuelve a tocar.
import { $, $$, api, autoria, aviso, avisar, cabecera, copiar, dia, esc, ico, IDIOMA, irHasta, menu, t, tn, tServidor, vacio } from '../js/base.js';
import { abrir, acciones, cerrar, confirmar, pedir, seguir } from '../js/dialogos.js';
import { nadaQueLeer } from '../js/compartido.js';
import { conFicha } from '../js/flotante.js';
import { cerrarFuente, mostrarFuente } from '../js/fuente.js';
import { botonTesis } from '../js/codigos.js';
import { seleccion } from '../js/seleccion.js';
import { htmlProgreso } from '../js/piezas.js';
import contradicciones from './contradicciones.js';
import escalas from './escalas.js';
import extraccion from './extraccion.js';
import meta, { MEDIDAS, nuevoMeta } from './meta.js';

const s = { m: null, serie: null, tarea: null, celda: null, filas: new Set() };
const ESTADO = { comprobada: ['ok', 'comprobada: la cita está en el texto'], revisar: ['aviso', 'por revisar'], no_consta: ['', 'no consta en el texto'], corregida: ['info', 'corregida por ti'], tapada: ['', 'de otra persona: se verá cuando saques tú este estudio'] };

export default async function matriz(v, arg) {
  v.classList.add('ancha');
  if (/^meta\/\d+$/.test(arg || '')) { await meta(v, arg.split('/')[1]); return; }
  if (/^escalas(\/\d+)?$/.test(arg || '')) { await escalas(v, arg.split('/')[1]); return; }
  if (/^\d+\/contradicciones$/.test(arg || '')) { await contradicciones(v, arg.split('/')[0]); return; }
  if (/^\d+\/segunda$/.test(arg || '')) { await extraccion(v, arg.split('/')[0]); return; }
  if (!s.serie) { const r = await api('/api/matrices/columnas'); s.serie = r.columnas; s.plantillas = r.plantillas; }
  if (/^\d+$/.test(arg || '')) { s.filas.clear(); s.m = await api(`/api/matrices/${arg}`); pintar(v); return; }
  // «#matriz/4/10:instrumentos» abre esa celda
  const [, id, doc, col] = /^(\d+)\/(\d+):(.+)$/.exec(arg || '') || [];
  if (id) { s.filas.clear(); s.m = await api(`/api/matrices/${id}`); pintar(v); abrirCelda(Number(doc), col); irHasta($('.celda.abierta'), 'center'); return; }
  s.m = null;
  const [{ matrices }, { metaanalisis }] = await Promise.all([api('/api/matrices'), api('/api/metaanalisis')]);
  const sinTextos = matrices.length ? '' : await nadaQueLeer();
  v.innerHTML = cabecera(t('Matriz'), t('Saca el mismo dato de muchos estudios a la vez: muestra, diseño, instrumentos, efectos… o tu propia pregunta. Cada celda lleva su cita y su página.'), `<a class="btn" href="#matriz/escalas">${ico('capas')}${t('Escalas')}</a><button class="btn primario" data-accion="mat-nueva">${ico('mas')}${t('Nueva matriz')}</button>`)
    + (matrices.length ? `<div class="rejilla dos">${matrices.map((m) => `<a class="panel tarjeta-revision" href="#matriz/${m.id}"><h3>${esc(m.nombre)}</h3><p class="tenue pequeno">${tn(m.documentos, 'estudio', 'estudios')} · ${tn(m.columnas, 'columna', 'columnas')} · ${dia(m.creada)}</p>
      <progress aria-label="${t('Avance')}" max="${Math.max(1, m.celdas)}" value="${m.hechas}"></progress><p class="tenue pequeno">${m.hechas < m.celdas ? t('{a} de {b} celdas', { a: m.hechas, b: m.celdas }) : t('Completa')}${m.por_revisar ? ` · <strong>${t('{n} por revisar', { n: m.por_revisar })}</strong>` : ''}</p></a>`).join('')}</div>`
      : sinTextos || vacio('tabla', t('Aún no hay matrices'), t('Elige estudios en la Biblioteca, o empieza con todos los que tienen texto.'), `<button class="btn primario" data-accion="mat-nueva">${t('Crear la primera')}</button>`))
    + `<div class="panel-cabeza espacio-arriba"><h2>${t('Metaanálisis para explorar')}</h2><button class="btn mini" data-accion="meta-nuevo">${ico('mas')}${t('Empezar uno vacío')}</button></div>`
    + (metaanalisis.length ? `<div class="rejilla dos">${metaanalisis.map((m) => `<a class="panel tarjeta-revision" href="#matriz/meta/${m.id}"><h3>${esc(m.nombre)}</h3><p class="tenue pequeno sin-margen">${esc(t(MEDIDAS[m.medida]))} · ${tn(m.estudios, 'estudio', 'estudios')} · ${dia(m.modificado)}</p></a>`).join('')}</div>` : `<p class="tenue">${t('Combina el efecto de varios estudios. Desde una matriz empieza con sus cifras.')}</p>`);
  if (arg === 'nueva') { history.replaceState(null, '', '#matriz'); nueva(); }
}
export const salir = () => { cerrarFuente($('#lectura')); s.celda = null; };

// ------------------------------------------------------------------ crear
async function nueva() {
  const propia = sessionStorage.getItem('ragis.pregunta') || '';
  sessionStorage.removeItem('ragis.pregunta');
  const { documentos } = await api('/api/documentos?tipo=texto');
  if (!documentos.length) { avisar(t('Para crear una matriz hacen falta documentos con texto.'), 'error'); return; }
  const puestas = new Set(propia ? [] : ['diseno', 'n', 'poblacion', 'instrumentos', 'resultado']);
  const elegidos = new Set(documentos.filter((d) => seleccion.has(d.id)).map((d) => d.id));
  abrir(`<form id="form-matriz"><div class="cuerpo"><h2>${t('Nueva matriz')}</h2><div class="formulario una">
      <label>${t('Nombre')}<input name="nombre" required maxlength="120" value="${esc(propia ? propia.slice(0, 80) : '')}" placeholder="${t('Por ejemplo: riego y rendimiento')}"></label>
      <fieldset class="opciones-matriz"><legend>${t('Plantillas')}</legend>${s.plantillas.map((p) => `<label class="pastilla" title="${esc(t(p.nota))}"><input type="checkbox" name="plantilla" value="${p.id}">${esc(t(p.nombre))}</label>`).join('')}<p class="tenue pequeno sin-margen" id="mat-plantilla-nota" aria-live="polite"></p></fieldset>
      <label id="mat-concepto" hidden>${t('Concepto que se estudia')}<input name="concepto" maxlength="120" placeholder="${t('Por ejemplo: método de enseñanza')}"></label>
      <fieldset class="opciones-matriz"><legend>${t('Qué sacar de cada estudio')}</legend>${s.serie.map((c) => `<label class="pastilla"><input type="checkbox" name="col" value="${c.id}" ${puestas.has(c.id) ? 'checked' : ''}>${esc(t(c.nombre))}</label>`).join('')}</fieldset>
      <label>${t('Preguntas tuyas, una por línea (opcional)')}<textarea name="propias" rows="${propia ? 3 : 2}" placeholder="${t('¿Controlaron la edad como variable de confusión?')}">${esc(propia)}</textarea></label>
      <fieldset class="opciones-matriz"><legend>${t('Estudios')}</legend><div class="fila"><label class="en-linea"><input type="checkbox" id="mat-todos" ${elegidos.size ? '' : 'checked'}>${t('Todos los que tienen texto ({n})', { n: documentos.length })}</label><input type="search" id="mat-filtro" class="crece" placeholder="${t('Filtrar')}" aria-label="${t('Filtrar')}"></div>
        <div class="lista-elegir">${documentos.map((d) => `<label class="en-linea" data-x="${esc(`${d.titulo} ${d.autores} ${d.etiquetas}`.toLowerCase())}"><input type="checkbox" name="doc" value="${d.id}" ${!elegidos.size || elegidos.has(d.id) ? 'checked' : ''}><span class="recorte">${esc(d.titulo)}</span><span class="tenue pequeno">${esc(autoria(d))}</span></label>`).join('')}</div></fieldset></div></div>
    <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario">${t('Crear y rellenar')}</button></div></form>`, (d) => {
    const f = $('#form-matriz', d);
    $('#mat-todos', d).addEventListener('change', (e) => $$('[name=doc]', f).forEach((x) => { if (!x.closest('label').hidden) x.checked = e.target.checked; }));
    $('#mat-filtro', d).addEventListener('input', (e) => { const q = e.target.value.toLowerCase(); $$('.lista-elegir label', f).forEach((x) => { x.hidden = !x.dataset.x.includes(q); }); });
    // una plantilla marca las columnas de serie que conviene llevar y quita las que venían puestas
    const plantillas = () => s.plantillas.filter((p) => $(`[name=plantilla][value=${p.id}]`, f).checked);
    $$('[name=plantilla]', f).forEach((x) => x.addEventListener('change', () => {
      const v = plantillas();
      const serie = v.length ? new Set(v.flatMap((p) => p.serie)) : puestas;
      $$('[name=col]', f).forEach((c) => { c.checked = serie.has(c.value); });
      $('#mat-concepto', d).hidden = !v.some((p) => p.concepto);
      f.concepto.required = v.some((p) => p.concepto);
      $('#mat-plantilla-nota', d).textContent = v.map((p) => `${t(p.nombre)}: ${p.columnas.map((c) => t(c.nombre).toLowerCase()).join(', ')}.`).join(' ');
    }));
    f.addEventListener('submit', async (e) => {
      e.preventDefault();
      const concepto = `«${f.concepto.value.trim()}»`;
      const marcadas = (n) => $$(`[name=${n}]:checked`, f).map((x) => x.value);
      const columnas = [...s.serie.filter((c) => marcadas('col').includes(c.id)), ...plantillas().flatMap((p) => p.columnas).map((c) => ({ ...c, pregunta: c.pregunta.replaceAll('{concepto}', concepto) })), ...f.propias.value.split('\n').map((x) => x.trim()).filter(Boolean).map((p) => ({ id: '', nombre: p.length > 48 ? `${p.slice(0, 46)}…` : p, pregunta: p, tipo: 'propia' }))];
      const docs = marcadas('doc').map(Number);
      if (!columnas.length || !docs.length) { avisar(!columnas.length ? t('Elige al menos una columna.') : t('Elige al menos un estudio.'), 'error'); return; }
      try {
        const r = await api('/api/matrices', { datos: { nombre: f.nombre.value.trim(), columnas, documentos: docs } });
        cerrar();
        const id = r.id ?? r.matriz?.id ?? r.matriz;
        location.hash = `#matriz/${id}`;
        rellenar(id);
      } catch (err) { avisar(err.message, 'error'); }
    });
  }, 'amplio');
}

// ------------------------------------------------------------------ la tabla
async function rellenar(id, documento) {
  const { tarea } = await api(`/api/matrices/${id}/rellenar`, { datos: documento ? { documento } : {} });
  s.tarea = tarea;
  const traer = async () => { if (s.m?.id === id || location.hash === `#matriz/${id}`) { s.m = await api(`/api/matrices/${id}`); tabla(); } };
  seguir(tarea, () => { s.tarea = null; traer(); }, (x) => { const p = $('#mat-progreso'); if (p) p.innerHTML = htmlProgreso(x); traer(); });
  acciones_mat();
}

function pintar(v) {
  const { m } = s;
  v.innerHTML = `<a class="migas" href="#matriz">${ico('atras')}${t('Matrices')}</a>${cabecera(m.nombre, m.revision ? t('Criterios de elegibilidad de una revisión.') : '', '<span id="mat-acciones" class="acciones"></span>')}
    <div id="mat-progreso" class="progreso-matriz"></div><div class="dos-paneles"><section class="panel-lista"><div id="mat-tabla"></div><div id="mat-sintesis"></div></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  acciones_mat();
  tabla();
}
const faltan = () => s.m.total - s.m.hechas;

function acciones_mat() {
  const c = $('#mat-acciones');
  if (!c || !s.m) return;
  const { m } = s;
  const n = s.filas.size;
  c.innerHTML = `${s.tarea ? `<button class="btn" data-accion="mat-pausa">${ico('parar')}${t('Pausar')}</button>` : faltan() ? `<button class="btn primario" data-accion="mat-rellenar">${ico('chispa')}${m.hechas ? t('Seguir rellenando ({n})', { n: faltan() }) : t('Rellenar')}</button>` : ''}
    <button class="btn ${!s.tarea && !faltan() ? 'primario' : ''}" data-accion="mat-sintesis" ${m.hechas ? '' : 'disabled'}>${ico('chispa')}${n ? t('Síntesis de {n}', { n: tn(n, 'estudio', 'estudios') }) : t('Redactar síntesis')}</button>
    ${menu(`${ico('balanza')}${t('Comparar')}`, `<a class="opcion" href="#matriz/${m.id}/contradicciones">${ico('balanza')}<span>${t('Contradicciones')}<small>${t('Estudios que responden lo contrario a lo mismo')}</small></span></a><a class="opcion" href="#matriz/${m.id}/segunda">${ico('ok')}<span>${t('Segunda persona')}<small>${t('Otra persona saca los mismos datos y se comparan')}</small></span></a><button class="opcion" data-accion="mat-meta">${ico('grafico')}<span>${t('Metaanálisis para explorar')}<small>${n ? t('Con {n}', { n: tn(n, 'estudio', 'estudios') }) : t('Combina los efectos de la tabla')}</small></span></button>`, 'btn', 'derecha')}
    ${menu(`${ico('mas')}${t('Añadir')}`, `<button class="opcion" data-accion="mat-columna">${ico('tabla')}<span>${t('Una columna')}<small>${t('Tu propia pregunta para cada estudio')}</small></span></button><button class="opcion" data-accion="mat-docs">${ico('doc')}<span>${t('Los documentos elegidos')}<small>${tn(seleccion.size, 'documento elegido', 'documentos elegidos')}</small></span></button>`, 'btn', 'derecha')}
    ${menu(`${ico('bajar')}${t('Exportar')}`, [['xlsx', 'Excel', 'La matriz y, en otra hoja, la frase y la página de cada celda'], ['docx', 'Word', 'Tabla para el manuscrito'], ['odt', 'LibreOffice', 'La misma tabla, en OpenDocument'], ['csv', 'CSV', 'Jamovi, SPSS, R'], ['r', 'R', 'Guion listo para abrir en RStudio'], ['metafor', 'metafor', 'CSV con tamaños del efecto para metaanálisis'], ['md', 'Markdown', 'La misma tabla, en texto']].map(([f, x, d]) => `<a class="opcion" href="/api/matrices/${m.id}/exportar?formato=${f}&idioma=${IDIOMA}" download>${ico('bajar')}<span>${x}<small>${t(d)}</small></span></a>`).join(''), 'btn', 'derecha')}
    ${menu(t('Más'), `<button class="opcion" data-accion="mat-nombre">${ico('editar')}<span>${t('Cambiar el nombre')}</span></button>${n ? `<button class="opcion" data-accion="mat-quitar">${ico('cerrar')}<span>${t('Quitar las filas marcadas')}</span></button>` : ''}<hr><button class="opcion peligro" data-accion="mat-borrar">${ico('borrar')}<span>${t('Borrar la matriz')}</span></button>`, 'btn', 'derecha')}`;
}

/** Columnas de una palabra o un número: no necesitan tanto ancho. */
const CORTAS = new Set(['n', 'pais']);

function tabla() {
  const c = $('#mat-tabla');
  if (!c || !s.m) return;
  const { m } = s;
  const y = $('.tabla-caja', c)?.scrollTop || 0;
  const x = $('.tabla-caja', c)?.scrollLeft || 0;
  const revisar = m.filas.reduce((a, f) => a + Object.values(f.celdas).filter((k) => k.estado === 'revisar').length, 0);
  const sinPagina = m.filas.reduce((a, f) => a + Object.values(f.celdas).filter((k) => k.estado === 'corregida' && k.valor && !k.pagina).length, 0);
  c.innerHTML = `${sinPagina ? `<p class="pequeno tenue">${t('Escritas a mano sin decir de qué página salen: {n}. Ábrelas y anótala: hace falta para comprobarlas después.', { n: sinPagina })}</p>` : ''}${revisar ? `<p class="pequeno">${ico('alerta')} ${t('{n} por revisar: la cita no se encontró tal cual o el dato no coincide con ella. Púlsalas para verlas en el PDF.', { n: tn(revisar, 'celda', 'celdas') })}</p>` : ''}
    <div class="tabla-caja caja-matriz"><table class="tabla compacta tabla-matriz"><thead><tr><th class="fija"><label class="en-linea"><input type="checkbox" id="mat-marcar" aria-label="${t('Marcar todas')}">${t('Estudio')}</label></th>${m.columnas.map((k) => `<th ${CORTAS.has(k.id) ? 'class="corta"' : ''} title="${esc(k.pregunta)}">${esc(t(k.nombre))}${k.tipo !== 'serie' ? ` <button class="btn mini fantasma icono" data-accion="mat-quitar-col" data-col="${esc(k.id)}" aria-label="${t('Quitar la columna')}: ${esc(t(k.nombre))}">×</button>` : ''}</th>`).join('')}</tr></thead>
    <tbody>${m.filas.map((f) => `<tr><th scope="row" class="fija"><div class="casilla-estudio"><input type="checkbox" data-fila="${f.id}" ${s.filas.has(f.id) ? 'checked' : ''} aria-label="${t('Elegir')}: ${esc(autoria(f) || f.titulo)}"><a href="#documento/${f.id}" title="${esc(f.titulo)}">${esc(autoria(f) || f.titulo.slice(0, 40))}</a></div><div class="tenue muy-pequeno recorte-2" title="${esc(f.titulo)}">${esc(f.titulo)}</div></th>${m.columnas.map((k) => celda(f, k)).join('')}</tr>`).join('')}</tbody></table></div>`;
  Object.assign($('.tabla-caja', c), { scrollTop: y, scrollLeft: x });
  $$('[data-fila]', c).forEach((e) => e.addEventListener('change', () => { const id = Number(e.dataset.fila); if (e.checked) s.filas.add(id); else s.filas.delete(id); acciones_mat(); }));
  $('#mat-marcar', c).addEventListener('change', (e) => { m.filas.forEach((f) => (e.target.checked ? s.filas.add(f.id) : s.filas.delete(f.id))); tabla(); acciones_mat(); });
}
function celda(f, k) {
  const x = f.celdas[k.id];
  const abierta = s.celda && s.celda.doc === f.id && s.celda.col === k.id;
  if (!x) return `<td class="celda vacia"><button data-accion="mat-celda" data-doc="${f.id}" data-col="${esc(k.id)}" aria-label="${t('Sin rellenar')}">·</button></td>`;
  return `<td class="celda ${CORTAS.has(k.id) ? 'corta' : ''} ${x.estado} ${abierta ? 'abierta' : ''}"><button data-accion="mat-celda" data-doc="${f.id}" data-col="${esc(k.id)}">${x.estado === 'revisar' ? ico('alerta') : ''}<span>${x.valor ? esc(x.valor) : `<span class="tenue">${x.estado === 'tapada' ? '?' : t('no consta')}</span>`}</span>${x.pagina ? `<small>${t('p.')} ${x.pagina}</small>` : ''}</button></td>`;
}

// ------------------------------------------------------------------ una celda
conFicha('[data-accion=mat-celda]', (b) => {
  const f = s.m?.filas.find((x) => x.id === Number(b.dataset.doc));
  const x = f?.celdas[b.dataset.col];
  const [c, n] = ESTADO[x?.estado] || [];
  return x?.cita && { autores: f.autores, anio: f.anio, titulo: f.titulo, doc_id: f.id, pagina: x.pagina, apoyo: x.cita, nota: n && [c, { ok: 'ok', aviso: 'alerta' }[c] || 'info', n], abrir: t('Abrir la celda') };
});
// la síntesis sale de la tabla: su fuente es lo que la tabla tiene de ese estudio
conFicha('#mat-sintesis .cita-texto', (a) => {
  const x = s.sintesis?.fuentes.find((y) => a.getAttribute('href') === `#documento/${y.doc_id}`);
  return x && { ...x, texto: x.texto.split('\n- ').slice(1).join(' · ') };
}, true);
function abrirCelda(doc, col) {
  const f = s.m.filas.find((x) => x.id === doc);
  const k = s.m.columnas.find((x) => x.id === col);
  if (!f || !k) return;
  const x = f.celdas[col] || { valor: '', cita: '', estado: '' };
  s.celda = { doc, col };
  $$('.celda.abierta').forEach((e) => e.classList.remove('abierta'));
  $(`[data-accion=mat-celda][data-doc="${doc}"][data-col="${CSS.escape(col)}"]`)?.closest('td').classList.add('abierta');
  const [c, n] = ESTADO[x.estado] || ['', 'sin rellenar'];
  mostrarFuente($('#lectura'), { doc_id: doc, pagina: x.pagina, apoyo: x.cita }, { alCerrar: () => { s.celda = null; $$('.celda.abierta').forEach((e) => e.classList.remove('abierta')); },
    encima: `<form class="editar-celda" data-doc="${doc}" data-col="${esc(col)}"><label>${esc(t(k.nombre))} <textarea name="valor" rows="2">${esc(x.valor)}</textarea></label><label>${t('Frase del artículo que lo dice')} <textarea name="cita" rows="2">${esc(x.cita || '')}</textarea></label><label>${t('Página')} <input name="pagina" type="number" min="1" value="${x.pagina ?? ''}"></label>${anteriores(x)}<div class="fila"><span class="estado ${c}">${t(n)}</span><span class="crece"></span>${x.estado === 'revisar' ? `<button type="button" class="btn mini" data-accion="mat-confirmar">${ico('ok')}${t('Está bien así')}</button>` : ''}<button type="button" class="btn mini primario" data-accion="mat-guardar">${t('Guardar')}</button>${x.estado ? `<button type="button" class="btn mini fantasma" data-accion="mat-vaciar">${t('Volver a sacarlo')}</button>` : ''}${botonTesis('fila', `${s.m.id}:${doc}`, 'btn mini fantasma')}</div></form>` });
}
/** Lo que decía la celda antes de corregirla. */
const anteriores = (x) => (x.antes ? `<details class="pequeno"><summary>${t('Lo que decía antes')}</summary><ul>${[...x.antes].reverse().map((a) => `<li>${esc(a.valor || t('no consta'))}${a.pagina ? ` (${t('p.')} ${a.pagina})` : ''} · ${t('hasta el {f}', { f: dia(a.hasta) })}${a.quien ? ` · ${esc(a.quien)}` : ''}</li>`).join('')}</ul></details>` : '');
async function cambiar(b, datos) {
  const f = b.closest('form');
  const doc = Number(f.dataset.doc);
  const col = f.dataset.col;
  await api(`/api/matrices/${s.m.id}/celda`, { metodo: 'PUT', datos: { documento: doc, columna: col, valor: f.valor.value.trim(), cita: f.cita.value.trim(), pagina: Number(f.pagina.value) || null, ...datos } });
  s.m = await api(`/api/matrices/${s.m.id}`);
  tabla();
  acciones_mat();
  siguiente(doc, col);
}
/** Tras decidir una celda dudosa se abre la siguiente por revisar. */
function siguiente(doc, col) {
  const l = s.m.filas.flatMap((f) => s.m.columnas.filter((k) => f.celdas[k.id]?.estado === 'revisar').map((k) => [f.id, k.id]));
  if (l.length) abrirCelda(...l[0]); else abrirCelda(doc, col);
}

Object.assign(acciones, {
  'mat-nueva': nueva,
  'mat-meta': () => nuevoMeta(s.m, [...s.filas]),
  'mat-rellenar': () => rellenar(s.m.id),
  'mat-pausa': async () => { await api(`/api/tareas/${s.tarea}/cancelar`, { metodo: 'POST' }); avisar(t('Se para al acabar el estudio en curso; lo hecho queda guardado.')); },
  'mat-celda': (b) => abrirCelda(Number(b.dataset.doc), b.dataset.col),
  'mat-guardar': (b) => cambiar(b, {}),
  'mat-confirmar': (b) => cambiar(b, { confirmar: true }),
  'mat-vaciar': async (b) => { const f = b.closest('form'); const doc = Number(f.dataset.doc); await api(`/api/matrices/${s.m.id}/celda`, { metodo: 'DELETE', datos: { documento: doc, columna: f.dataset.col } }); s.m = await api(`/api/matrices/${s.m.id}`); tabla(); await rellenar(s.m.id, doc); },
  'mat-columna': async () => {
    const r = await pedir(t('Nueva columna'), [{ nombre: 'pregunta', etiqueta: t('Qué quieres saber de cada estudio'), tipo: 'texto', filas: 2, ayuda: t('¿Cuánto duró el seguimiento?') }, { nombre: 'nombre', etiqueta: t('Título corto de la columna'), ayuda: t('Seguimiento') }], t('Añadir'));
    if (!r?.pregunta) return;
    await api(`/api/matrices/${s.m.id}`, { metodo: 'PUT', datos: { columnas: [...s.m.columnas, { id: '', nombre: r.nombre || r.pregunta.slice(0, 48), pregunta: r.pregunta, tipo: 'propia' }] } });
    s.m = await api(`/api/matrices/${s.m.id}`);
    tabla();
    await rellenar(s.m.id);
  },
  'mat-quitar-col': async (b) => { if (!(await confirmar(t('¿Quitar esta columna y lo que se sacó en ella?'), t('Quitar')))) return; await api(`/api/matrices/${s.m.id}`, { metodo: 'PUT', datos: { columnas: s.m.columnas.filter((k) => k.id !== b.dataset.col) } }); s.m = await api(`/api/matrices/${s.m.id}`); tabla(); acciones_mat(); },
  'mat-docs': async () => { if (!seleccion.size) { avisar(t('Elige antes los documentos en la Biblioteca.'), 'error'); return; } const r = await api(`/api/matrices/${s.m.id}/documentos`, { datos: { documentos: [...seleccion] } }); s.m = r.matriz; avisar(t('{n} añadidos.', { n: r.anadidos }), 'ok'); tabla(); acciones_mat(); },
  'mat-quitar': async () => { await api(`/api/matrices/${s.m.id}/documentos`, { metodo: 'DELETE', datos: { documentos: [...s.filas] } }); s.filas.clear(); s.m = await api(`/api/matrices/${s.m.id}`); tabla(); acciones_mat(); },
  'mat-nombre': async () => { const r = await pedir(t('Cambiar el nombre'), [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: s.m.nombre, requerido: true }], t('Guardar')); if (r) { await api(`/api/matrices/${s.m.id}`, { metodo: 'PUT', datos: r }); acciones.recargar(); } },
  'mat-borrar': async () => { if (!(await confirmar(t('¿Borrar esta matriz y todos sus datos?'), t('Borrar')))) return; await api(`/api/matrices/${s.m.id}`, { metodo: 'DELETE' }); location.hash = '#matriz'; },
  'mat-sintesis': async () => {
    const c = $('#mat-sintesis');
    c.innerHTML = `<div class="panel espacio-arriba"><p class="tenue latiendo">${t('Redactando con los datos de la tabla y comprobando cada frase…')}</p></div>`;
    c.scrollIntoView({ block: 'nearest' });
    let r;
    try { r = await api(`/api/matrices/${s.m.id}/sintesis`, { datos: { documentos: [...s.filas], idioma: IDIOMA } }); } catch (e) { c.innerHTML = ''; throw e; }
    // la letra de «2020a» y «2020b» la pone la lista de referencias
    const ids = [...new Set(r.fuentes.map((f) => f.doc_id))];
    const { referencias } = ids.length ? await api(`/api/bibliografia?ids=${ids.join(',')}`) : { referencias: [] };
    r.fuentes.forEach((f) => { f.anio = referencias.find((x) => x.id === f.doc_id)?.anio || f.anio; });
    s.sintesis = r;
    const marca = { contradice: 'mal', no_consta: 'duda', cita_invalida: 'duda', sin_cita: 'sin-cita' };
    c.innerHTML = `<div class="panel espacio-arriba"><div class="panel-cabeza"><h3>${t('Síntesis')}</h3><button class="btn mini" data-accion="mat-copiar-sintesis">${ico('copiar')}${t('Copiar')}</button></div>${r.aviso ? aviso(esc(tServidor(r.aviso)), 'info') : ''}
      <div class="respuesta">${r.frases.filter((f) => !f.quitada).map((f) => `<span class="frase ${marca[f.estado] || ''}" title="${esc(tServidor(f.motivo || ''))}">${esc(f.texto).replace(/\[(\d+)\]/g, (_, n) => { const x = r.fuentes[n - 1]; return x ? `<a class="cita-texto" href="#documento/${x.doc_id}">(${esc(autoria(x))})</a>` : ''; })}</span> `).join('')}</div>
      <p class="tenue muy-pequeno">${t('Lo señalado en ámbar no consta en la tabla: revísalo antes de usarlo.')}</p></div>`;
  },
  'mat-copiar-sintesis': () => { const r = s.sintesis; return copiar(r.texto.replace(/\[(\d+)\]/g, (_, n) => { const x = r.fuentes[n - 1]; return x ? `(${autoria(x)})` : ''; })); },
});
