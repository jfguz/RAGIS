// RAGIS · Verificar: responder a los revisores. Cada comentario con lo que hiciste, dónde está y qué lo apoya; y la carta.
import { $, api, avisar, aviso, cabecera, enDocumento, esc, fecha, ico, menu, t, tn } from '../js/base.js';
import { abrir, acciones, cerrar, confirmar, pedir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';

const s = { x: null, n: 0, filtro: '', reloj: null, pendiente: null };
const FALTA = {
  sin_respuesta: 'Falta la respuesta.', propuesta_sin_aceptar: 'Hay un borrador de la IA sin aceptar.', sin_accion: 'Falta decir qué hiciste.',
  cambio_sin_senalar: 'Dices que cambiaste algo, pero no has señalado dónde.', cita_sin_articulo: 'Dices que añadiste bibliografía, pero no has unido ningún artículo.',
  desacuerdo_sin_razon: 'No estás de acuerdo: explica por qué o une un artículo que lo apoye.', cambio_que_ya_no_esta: 'Este cambio ya no está en la versión nueva: «{x}»', cifra_sin_origen: 'Cifras de la respuesta que no salen de tus notas, tus cambios ni tus artículos: {x}',
};
const persona = (r) => (r === 'E' ? t('La revista') : t('Revisor/a {n}', { n: r.slice(1) }));
const actual = () => s.x.comentarios[s.n];
const corto = (x, n) => (x.length > n ? `${x.slice(0, n).trimEnd()}…` : x);

// ------------------------------------------------------------------ empezar
export async function empezar(c) {
  const { rondas } = await api('/api/revisores');
  c.innerHTML = `<form id="form-rev" class="panel"><h2>${t('Responder a los revisores')}</h2><p class="tenue">${t('Pega la carta de la revista. RAGIS la separa en comentarios, numera cada uno y te ayuda a no dejar ninguno sin responder. Al final tienes la carta en Word.')}</p>
      <div class="formulario"><label>${t('Título del artículo')}<input name="titulo" maxlength="300" required></label><label>${t('Idioma de la carta de respuesta')}<select name="idioma"><option value="en">${t('Inglés')}</option><option value="es">${t('Español')}</option></select></label>
      <label class="ancho">${t('Carta con los comentarios')}<textarea name="carta" rows="9" placeholder="${t('Reviewer 1: …')}"></textarea></label>
      <label class="ancho">${t('O elige el archivo')}<input type="file" name="archivo" accept=".docx,.odt,.md,.txt,.pdf"></label></div>
      <div class="barra espacio-arriba"><button class="btn primario">${ico('ok')}${t('Separar los comentarios')}</button></div></form>
    <h2>${t('Anteriores')}</h2>${rondas.length ? `<ul class="lista panel">${rondas.map((r) => `<li><div class="fila"><a class="crece" href="#verificar/revisores/${r.id}"><strong>${esc(r.titulo)}</strong></a><span class="tenue pequeno">${t('{a} de {b} listos', { a: r.listos, b: r.comentarios })} · ${fecha(r.modificada)}</span><button class="btn mini fantasma icono" data-accion="res-borrar" data-id="${r.id}" aria-label="${t('Borrar')}">${ico('borrar')}</button></div></li>`).join('')}</ul>` : `<p class="tenue">${t('Aún no hay ninguna.')}</p>`}`;
  $('#form-rev').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    const b = $('.btn.primario', f);
    b.disabled = true;
    try { location.hash = `#verificar/revisores/${(await api('/api/revisores', { formulario: new FormData(f) })).id}`; } catch (err) { b.disabled = false; avisar(err.message, 'error'); }
  });
}

// ------------------------------------------------------------------ una carta
export async function ronda(v, id, n) {
  const mismo = s.x?.id === Number(id);
  s.x = await api(`/api/revisores/${id}`);
  s.n = Math.min(n ? s.x.comentarios.findIndex((c) => c.id === n) : mismo ? s.n : 0, s.x.comentarios.length - 1);
  if (s.n < 0) s.n = 0;
  const baja = (que) => enDocumento((f) => `/api/revisores/${id}/carta?que=${que}&formato=${f}`, 'doc');
  v.innerHTML = `<a class="migas" href="#verificar/revisores">${ico('atras')}${t('Responder a los revisores')}</a>${cabecera(s.x.titulo, '', `${menu(`${ico('bajar')}${t('Seguimiento')}`, baja('tabla'), 'btn', 'derecha')}${menu(`${ico('bajar')}${t('Carta de respuesta')}`, baja('carta'), 'btn primario', 'derecha')}`)}
    <div class="panel" id="rev-resumen"></div><div class="dos-paneles"><div class="panel-lista"><div class="rev-dos"><nav id="rev-lista" class="panel" aria-label="${t('Comentarios')}"></nav><div id="rev-uno"></div></div></div><aside id="lectura" class="panel-lectura" hidden></aside></div>`;
  resumen();
  uno();
}

function resumen() {
  const v = s.x.comentarios;
  const listos = v.filter((c) => c.lista && !c.faltas.length).length;
  const version = (cual, nombre, que) => `<button class="btn mini" data-accion="rev-version" data-cual="${cual}">${ico('subir')}${nombre ? esc(nombre) : que}</button>`;
  $('#rev-resumen').innerHTML = `<p><strong>${t('{a} de {b} listos', { a: listos, b: v.length })}</strong></p><progress max="${v.length}" value="${listos}" aria-label="${t('Comentarios listos')}"></progress>
    <div class="fila espacio-arriba"><span class="tenue pequeno">${t('Versión que enviaste:')}</span>${version('antes', s.x.antes, t('Elegir archivo'))}<span class="tenue pequeno">${t('Versión nueva:')}</span>${version('despues', s.x.despues, t('Elegir archivo'))}</div>
    ${s.x.antes && s.x.despues ? `<p class="pequeno">${s.x.cambios.length ? (s.x.sin_senalar ? `${tn(s.x.cambios.length, 'cambio', 'cambios')} ${t('entre las dos versiones; {n} sin unir a ningún comentario.', { n: s.x.sin_senalar })}` : `${ico('ok')} ${t('Todos los cambios están unidos a algún comentario.')}`) : t('Las dos versiones dicen lo mismo.')}</p>` : `<p class="tenue pequeno">${t('Con las dos versiones, RAGIS te enseña qué cambió para que lo unas a cada comentario.')}</p>`}`;
  let quien = '';
  $('#rev-lista').innerHTML = v.map((c, i) => {
    const titulo = c.revisor === quien ? '' : `<h3>${persona(quien = c.revisor)}</h3>`;
    const estado = c.lista && !c.faltas.length ? ['ok', 'ok', t('Listo')] : c.lista ? ['aviso', 'alerta', t('Marcado como listo, pero le falta algo')] : c.respuesta || c.accion ? ['', 'editar', t('Empezado')] : null;
    return `${titulo}<button class="rev-item ${i === s.n ? 'activo' : ''}" data-accion="rev-ir" data-n="${i}" ${i === s.n ? 'aria-current="true"' : ''}><span class="rev-clave">${c.clave}</span><span class="crece">${esc(corto(c.texto, 90))}</span>${estado ? `<span class="estado ${estado[0]}" title="${estado[2]}">${ico(estado[1])}<span class="oculto-visual">${estado[2]}</span></span>` : ''}</button>`;
  }).join('');
}

function uno() {
  const c = actual();
  const caja = $('#rev-uno');
  if (!c) { caja.innerHTML = `<p class="tenue">${t('No queda ningún comentario.')}</p>`; return; }
  const revisores = [...new Set(['E', 'R1', 'R2', 'R3', 'R4', ...s.x.comentarios.map((y) => y.revisor)])];
  caja.innerHTML = `<section class="panel"><div class="fila"><h2 class="crece">${c.clave} <span class="tenue pequeno">${persona(c.revisor)}</span></h2>
      ${menu(`${ico('puntos')}<span class="oculto-visual">${t('Corregir la separación')}</span>`, `<button class="opcion" data-accion="rev-arreglar" data-que="juntar">${ico('subir')}<span>${t('Juntar con el anterior')}</span></button><button class="opcion" data-accion="rev-arreglar" data-que="partir">${ico('bajar')}<span>${t('Partir por lo seleccionado')}<small>${t('Selecciona antes las palabras con las que empieza el otro comentario')}</small></span></button>
        <button class="opcion" data-accion="rev-de-quien" data-quienes="${revisores.join(',')}">${ico('revision')}<span>${t('Es de otra persona')}</span></button><hr><button class="opcion peligro" data-accion="rev-arreglar" data-que="quitar">${ico('borrar')}<span>${t('Quitar: no pide nada')}</span></button>`, 'btn mini fantasma icono', 'derecha')}</div>
    <blockquote id="rev-texto" class="rev-comentario">${esc(c.texto)}</blockquote>
    <div class="segmentado" role="group" aria-label="${t('Importancia')}">${s.x.tipos.map(([k, n]) => `<button data-accion="rev-tipo" data-k="${k}" aria-pressed="${c.tipo === k}" class="${c.tipo === k ? 'activo' : ''}">${t(n)}</button>`).join('')}</div></section>
    <section class="panel"><h3>${t('¿Qué hiciste?')}</h3><div class="rev-opciones" role="group" aria-label="${t('¿Qué hiciste?')}">${s.x.acciones.map(([k, n]) => `<button class="btn mini ${c.accion === k ? 'suave' : ''}" data-accion="rev-accion" data-k="${k}" aria-pressed="${c.accion === k}">${t(n)}</button>`).join('')}</div>
      <label class="espacio-arriba">${t('Cuéntalo con tus palabras')}<textarea data-rev="hecho" rows="2" class="crece-solo">${esc(c.hecho)}</textarea></label>
      <h3>${t('Dónde está el cambio')}</h3>${c.cambios.map((x, i) => `<div class="evidencia"><div class="fila"><strong class="crece pequeno">${esc(x.apartado) || t('Sin apartado')}</strong><button class="btn mini fantasma icono" data-accion="rev-soltar" data-que="cambios" data-i="${i}" aria-label="${t('Quitar')}">${ico('cerrar')}</button></div>${diferencia(x)}</div>`).join('')}
      <button class="btn mini" data-accion="rev-cambios">${ico('mas')}${t('Señalar un cambio')}</button>
      <h3>${t('Artículos que lo apoyan')}</h3>${c.apoyos.map((a, i) => `<div class="evidencia">${a.frase ? `<blockquote class="frase-fuente">${esc(a.frase)}</blockquote>` : ''}<div class="fila"><span class="tenue pequeno crece">${a.titulo ? `(${esc(a.cita)}${a.pagina ? `, ${t('p.')} ${a.pagina}` : ''}) ${esc(a.titulo)}` : t('Ya no está en RAGIS.')}</span>${a.titulo ? `<button class="btn mini fantasma" data-accion="rev-ver" data-i="${i}">${t('Ver')}</button>` : ''}<button class="btn mini fantasma icono" data-accion="rev-soltar" data-que="apoyos" data-i="${i}" aria-label="${t('Quitar')}">${ico('cerrar')}</button></div></div>`).join('')}
      <button class="btn mini" data-accion="rev-buscar">${ico('buscar')}${t('Buscar en mi biblioteca')}</button></section>
    <section class="panel"><div class="fila"><h3 class="crece">${t('Tu respuesta')}</h3><button class="btn mini" data-accion="rev-redactar">${ico('chispa')}${t('Hacer un borrador con lo anterior')}</button></div>
      ${c.propuesta ? `<div class="propuesta-ia"><p class="tenue pequeno">${ico('chispa')} ${t('Borrador de la IA, hecho solo con lo que anotaste. Léelo antes de usarlo.')}</p><p>${esc(c.propuesta)}</p><div class="barra"><button class="btn mini primario" data-accion="rev-aceptar">${t('Usar este texto')}</button><button class="btn mini" data-accion="rev-descartar">${t('Descartar')}</button></div></div>` : ''}
      <textarea data-rev="respuesta" rows="5" class="crece-solo" aria-label="${t('Tu respuesta')}">${esc(c.respuesta)}</textarea><div id="rev-faltas"></div>
      <div class="fila espacio-arriba"><label class="en-linea crece"><input type="checkbox" data-rev="lista" ${c.lista ? 'checked' : ''}>${t('Dar por lista')}</label><span id="rev-guardado" class="tenue pequeno" aria-live="polite"></span>
        <button class="btn" data-accion="rev-ir" data-n="${s.n - 1}" ${s.n ? '' : 'disabled'}>${t('Anterior')}</button><button class="btn primario" data-accion="rev-ir" data-n="${s.n + 1}" ${s.n < s.x.comentarios.length - 1 ? '' : 'disabled'}>${t('Siguiente')}</button></div></section>`;
  pintarFaltas();
}
const diferencia = (x) => `${x.antes ? `<p class="rev-antes pequeno"><span class="oculto-visual">${t('Antes:')} </span>${esc(corto(x.antes, 600))}</p>` : ''}${x.despues ? `<p class="rev-despues pequeno"><span class="oculto-visual">${t('Ahora:')} </span>${esc(corto(x.despues, 600))}</p>` : ''}`;
function pintarFaltas() {
  const c = actual();
  const e = $('#rev-faltas');
  if (e) e.innerHTML = c.lista || c.respuesta || c.accion ? c.faltas.map((f) => aviso(t(FALTA[f.que], { x: esc(corto(f.detalle, 160)) }), 'aviso')).join('') : '';
}

// ------------------------------------------------------------------ guardar
function guardarPronto() {
  s.pendiente = actual();
  $('#rev-guardado').textContent = t('Escribiendo…');
  clearTimeout(s.reloj);
  s.reloj = setTimeout(guardar, 900);
}
async function guardar() {
  clearTimeout(s.reloj);
  const c = s.pendiente;
  s.pendiente = null;
  if (!c) return;
  try {
    Object.assign(c, await api(`/api/revisores/comentarios/${c.id}`, { metodo: 'PUT', datos: c }));
    if (!$('#rev-uno')) return;
    s.x.sin_senalar = s.x.cambios.filter((x) => !s.x.comentarios.some((y) => y.cambios.some((z) => mismoCambio(x, z)))).length;
    resumen();
    if (c === actual()) { pintarFaltas(); $('#rev-guardado').textContent = t('Guardado'); }
  } catch (err) {
    s.pendiente = c;
    const e = $('#rev-guardado');
    if (e) e.textContent = '';
    avisar(t('No se guardó: {m}', { m: err.message }), 'error');
  }
}
const mismoCambio = (a, b) => a.apartado === b.apartado && a.antes === b.antes && a.despues === b.despues;
const cambiar = async (f) => { f(actual()); s.pendiente = actual(); await guardar(); uno(); };
/** Al irse de la pantalla no se pierde lo último que se escribió. */
export const salir = () => { if (s.pendiente) guardar(); };
document.addEventListener('input', (e) => {
  const k = e.target.dataset?.rev;
  if (!k || !s.x) return;
  actual()[k] = e.target.type === 'checkbox' ? e.target.checked : e.target.value;
  guardarPronto();
});

// ------------------------------------------------------------------ diálogos
function elegirCambio() {
  const c = actual();
  const usados = (x) => s.x.comentarios.filter((y) => y.cambios.some((z) => mismoCambio(x, z))).map((y) => y.clave);
  if (!s.x.cambios.length) { escribirCambio(); return; }
  abrir(`<div class="cuerpo"><h2>${t('Señalar un cambio')}</h2><p class="tenue">${t('Lo que cambió entre las dos versiones. Pulsa lo que responde a {c}.', { c: c.clave })}</p>
    <div class="lista-larga">${s.x.cambios.map((x, i) => [x, i, usados(x)]).sort((a, b) => a[2].length - b[2].length).map(([x, i, u]) => `<div class="candidato"><div class="crece"><strong class="pequeno">${esc(x.apartado) || t('Sin apartado')}</strong>${u.length ? ` <span class="chip">${u.join(', ')}</span>` : ''}${diferencia(x)}</div><button class="btn mini" data-accion="rev-senalar" data-i="${i}" ${u.includes(c.clave) ? 'disabled' : ''}>${u.includes(c.clave) ? t('Ya está') : t('Añadir')}</button></div>`).join('')}</div></div>
    <div class="pie-dialogo"><button class="btn" data-accion="rev-escribir-cambio">${t('Escribirlo a mano')}</button><button class="btn primario" data-accion="cerrar-dialogo">${t('Hecho')}</button></div>`, null, 'ancho');
}
async function escribirCambio() {
  const r = await pedir(t('Señalar un cambio'), [{ nombre: 'apartado', etiqueta: t('En qué apartado') }, { nombre: 'antes', etiqueta: t('Qué decía (si había algo)'), tipo: 'texto' }, { nombre: 'despues', etiqueta: t('Qué dice ahora'), tipo: 'texto' }], t('Añadir'), { descripcion: s.x.despues ? '' : t('Si subes la versión que enviaste y la nueva, RAGIS encuentra los cambios por ti.') });
  if (r && (r.antes || r.despues)) await cambiar((c) => c.cambios.push(r));
}

const enFrases = (x) => x.split(/(?<=[.!?])\s+(?=[A-ZÁÉÍÓÚÑ¿¡“"«(])/).filter((f) => f.trim().length > 20);
function buscar() {
  let hallados = [];
  const d = abrir(`<div class="cuerpo"><h2>${t('Buscar en mi biblioteca')}</h2><form id="rev-q" class="fila"><input type="search" name="q" class="crece" aria-label="${t('Buscar')}" placeholder="${t('Qué tendría que decir el artículo')}"><button class="btn primario">${t('Buscar')}</button></form><p class="tenue pequeno">${t('Pulsa la frase que lo apoya.')}</p><div id="rev-hallados" class="lista-larga"></div></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`, null, 'ancho');
  $('#rev-q', d).addEventListener('submit', async (e) => {
    e.preventDefault();
    const caja = $('#rev-hallados', d);
    caja.innerHTML = `<p class="tenue">${t('Buscando…')}</p>`;
    try { hallados = (await api(`/api/buscar?${new URLSearchParams({ q: e.target.q.value, k: 12 })}`)).encontrados; } catch (err) { caja.innerHTML = aviso(esc(err.message), 'error'); return; }
    caja.innerHTML = hallados.map((p, i) => `<article class="evidencia"><strong class="pequeno">${esc(p.titulo)}</strong> <span class="tenue pequeno">${esc(p.autores.split(';')[0].split(',')[0])}${p.anio ? `, ${p.anio}` : ''}${p.pagina ? `, ${t('p.')} ${p.pagina}` : ''}</span><div class="rev-frases">${enFrases(p.texto).map((f) => `<button type="button" data-i="${i}">${esc(f)}</button>`).join('')}</div></article>`).join('') || `<p class="tenue">${t('Nada por aquí.')}</p>`;
  });
  $('#rev-hallados', d).addEventListener('click', async (e) => {
    const b = e.target.closest('button[data-i]');
    if (!b) return;
    const p = hallados[b.dataset.i];
    cerrar();
    await cambiar((c) => c.apoyos.push({ doc_id: p.doc_id, pasaje_id: p.id, pagina: p.pagina, frase: b.textContent.trim() }));
  });
}

const refrescar = async (n) => { await guardar(); await ronda($('#vista'), s.x.id, n); };
Object.assign(acciones, {
  'rev-ir': async (b) => { await guardar(); s.n = Number(b.dataset.n); resumen(); uno(); $('#rev-uno').scrollIntoView({ block: 'nearest' }); },
  'rev-tipo': (b) => cambiar((c) => { c.tipo = c.tipo === b.dataset.k ? '' : b.dataset.k; }),
  'rev-accion': (b) => cambiar((c) => { c.accion = c.accion === b.dataset.k ? '' : b.dataset.k; }),
  'rev-soltar': (b) => cambiar((c) => c[b.dataset.que].splice(Number(b.dataset.i), 1)),
  'rev-cambios': elegirCambio,
  'rev-escribir-cambio': () => { cerrar(); escribirCambio(); },
  'rev-senalar': async (b) => { b.disabled = true; b.textContent = t('Ya está'); await cambiar((c) => c.cambios.push(s.x.cambios[b.dataset.i])); },
  'rev-buscar': buscar,
  'rev-ver': (b) => { const a = actual().apoyos[b.dataset.i]; mostrarFuente($('#lectura'), { doc_id: a.doc_id, pasaje_id: a.pasaje_id, pagina: a.pagina, apoyo: a.frase }); },
  'rev-aceptar': () => cambiar((c) => { c.respuesta = c.respuesta.trim() ? `${c.respuesta.trim()}\n\n${c.propuesta}` : c.propuesta; c.propuesta = ''; }),
  'rev-descartar': () => cambiar((c) => { c.propuesta = ''; }),
  'rev-redactar': async (b) => {
    const c = actual();
    s.pendiente = c;
    await guardar();
    b.disabled = true;
    b.innerHTML = `${ico('reloj')}${t('Redactando…')}`;
    try {
      const r = await api(`/api/revisores/comentarios/${c.id}/redactar`, { metodo: 'POST', datos: {} });
      c.propuesta = r.propuesta;
      if (r.escueto) avisar(t('Con lo que anotaste solo se puede decir esto. Cuenta qué cambiaste o por qué, y saldrá una respuesta más completa.'));
      else if (r.quitadas) avisar(tn(r.quitadas, 'Se quitó una frase que decía algo que no habías anotado.', 'Se quitaron {n} frases que decían algo que no habías anotado.'));
    } catch (err) { avisar(err.message, 'error'); }
    if (c === actual() && $('#rev-uno')) uno();
  },
  'rev-arreglar': async (b) => {
    const { que } = b.dataset;
    const c = actual();
    let valor = '';
    if (que === 'partir') {
      const sel = getSelection();
      valor = sel && $('#rev-texto').contains(sel.anchorNode) ? sel.toString() : '';
    }
    if (que === 'quitar' && !await confirmar(t('¿Quitar {c}?', { c: c.clave }), t('Quitar'), t('No saldrá en la carta. Se quita también lo que hayas escrito en él.'))) return;
    await guardar();
    try { await api(`/api/revisores/comentarios/${c.id}/arreglar`, { datos: { que, valor } }); } catch (err) { avisar(err.message, 'error'); return; }
    if (que === 'juntar' || que === 'quitar') s.n = Math.max(0, s.n - 1);
    await refrescar();
  },
  'rev-de-quien': async (b) => {
    const c = actual();
    const r = await pedir(t('¿De quién es {c}?', { c: c.clave }), [{ nombre: 'quien', etiqueta: t('De'), tipo: 'lista', valor: c.revisor, opciones: b.dataset.quienes.split(',').map((x) => [x, persona(x)]) }], t('Cambiar'));
    if (!r) return;
    await guardar();
    await api(`/api/revisores/comentarios/${c.id}/arreglar`, { datos: { que: 'revisor', valor: r.quien } });
    await refrescar(c.id);
  },
  'rev-version': (b) => {
    const e = Object.assign(document.createElement('input'), { type: 'file', accept: '.docx,.odt,.md,.qmd,.tex,.txt,.pdf' });
    e.addEventListener('change', async () => {
      if (!e.files[0]) return;
      const d = new FormData();
      d.append('cual', b.dataset.cual);
      d.append('archivo', e.files[0]);
      b.disabled = true;
      await guardar();
      try { s.x = await api(`/api/revisores/${s.x.id}/version`, { formulario: d }); } catch (err) { avisar(err.message, 'error'); }
      resumen();
      uno();
    });
    e.click();
  },
  'res-borrar': async (b) => {
    if (!await confirmar(t('¿Borrar esta respuesta a los revisores?'), t('Borrar'), t('Se borran la carta, los comentarios y lo que has escrito.'))) return;
    await api(`/api/revisores/${b.dataset.id}`, { metodo: 'DELETE' });
    acciones.recargar();
  },
});
