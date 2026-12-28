// RAGIS · Escalas: qué cuestionarios aparecen en la biblioteca y con qué versión, muestra, fiabilidad y factores en cada estudio.
// Encontrarlas no usa IA; los datos los propone el modelo con su cita, y lo que la persona corrige no se vuelve a tocar.
import { $, $$, api, autoria, aviso, cabecera, esc, ico, menu, t, tn, vacio } from '../js/base.js';
import { acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';
import { htmlProgreso } from '../js/piezas.js';

const s = { lista: [], halladas: [], e: null, tarea: null, todas: false };
const ESTADO = { comprobada: 'comprobada: la cita está en el texto', revisar: 'por revisar', no_consta: 'no consta en el texto', corregida: 'corregida por ti' };

export default async function escalas(v, id) {
  s.tarea = null;
  if (id) { s.e = await api(`/api/escalas/${id}`); pintar(v); return; }
  s.e = null;
  [s.lista, s.halladas] = (await Promise.all([api('/api/escalas'), api('/api/escalas/detectadas')])).map((r) => r.escalas);
  const ver = s.todas ? s.halladas : s.halladas.slice(0, 12);
  v.innerHTML = `<a class="migas" href="#matriz">${ico('atras')}${t('Matriz')}</a>${cabecera(t('Escalas'), t('Los cuestionarios que usan tus estudios: versión, país, muestra, fiabilidad y factores de cada uno, con su página.'), `<button class="btn" data-accion="esc-nueva">${ico('mas')}${t('Añadir a mano')}</button>`)}
    ${s.lista.length ? `<div class="rejilla dos">${s.lista.map((e) => `<a class="panel tarjeta-revision" href="#matriz/escalas/${e.id}"><h3>${esc(e.nombre)}${e.siglas ? ` <span class="tenue">${esc(e.siglas)}</span>` : ''}</h3><p class="tenue pequeno sin-margen">${e.estudios ? t('Datos de {n}', { n: tn(e.estudios, 'estudio', 'estudios') }) : t('Aún sin datos')}</p></a>`).join('')}</div>` : ''}
    ${s.halladas.length ? `<div class="panel espacio-arriba"><h2>${t('Encontradas en tu biblioteca')}</h2><p class="tenue pequeno">${t('Por su nombre y sus siglas en el texto, sin IA. Añade las que te interesen.')}</p>
      <ul class="lista lista-escalas">${ver.map((e, i) => `<li data-i="${i}"><div class="crece"><strong>${esc(e.nombre)}</strong> <span class="tenue">${esc(e.siglas)}</span><div class="tenue pequeno">${tn(e.documentos, 'documento', 'documentos')}</div></div><button class="btn mini" data-accion="escala-anadir">${ico('mas')}${t('Añadir')}</button></li>`).join('')}</ul>
      ${s.halladas.length > 12 ? `<button class="enlace" data-accion="esc-todas">${s.todas ? t('Ver menos') : t('Ver las {n}', { n: s.halladas.length })}</button>` : ''}</div>`
      : s.lista.length ? '' : vacio('capas', t('No se encontró ninguna escala'), t('Hacen falta documentos con texto que las presenten con su nombre y sus siglas.'))}`;
}

function pintar(v = $('#vista')) {
  const { e } = s;
  const con = e.estudios.filter((x) => x.campos);
  const sin = e.estudios.filter((x) => !x.campos);
  v.innerHTML = `<a class="migas" href="#matriz/escalas">${ico('atras')}${t('Escalas')}</a>${cabecera(e.siglas ? `${e.nombre} (${e.siglas})` : e.nombre, e.nota ? esc(e.nota) : t('Los datos son propuestas con su cita. Pulsa un dato para leer de dónde sale y corregirlo.'), `${con.length ? `<a class="btn" href="/api/escalas/${e.id}/csv" download>${ico('bajar')}CSV</a>` : ''}${menu(t('Más'), `<button class="opcion" data-accion="esc-cambiar">${ico('editar')}<span>${t('Cambiar el nombre o la nota')}</span></button><hr><button class="opcion peligro" data-accion="esc-borrar">${ico('borrar')}<span>${t('Quitar del catálogo')}</span></button>`, 'btn', 'derecha')}`)}
    <div id="esc-progreso" class="progreso-matriz"></div>
    <div class="dos-paneles"><section class="panel-lista">
      ${con.length ? `<div class="tabla-caja caja-matriz"><table class="tabla compacta tabla-matriz"><thead><tr><th scope="col" class="fija">${t('Estudio')}</th>${e.campos.map((c) => `<th scope="col" class="corta">${t(c.nombre)}</th>`).join('')}</tr></thead><tbody>${con.map((x) => `<tr><th scope="row" class="fija"><a href="#documento/${x.id}">${esc(autoria(x) || x.titulo)}</a><div class="fila"><button class="btn mini fantasma" data-accion="esc-otra" data-doc="${x.id}" title="${t('Volver a sacar los datos')}">${ico('reloj')}</button><button class="btn mini fantasma" data-accion="esc-fuera" data-doc="${x.id}" title="${t('Quitar este estudio')}">${ico('cerrar')}</button></div></th>${e.campos.map((c) => celda(x, c)).join('')}</tr>`).join('')}</tbody></table></div>` : ''}
      ${sin.length ? `<form class="panel ${con.length ? 'espacio-arriba' : ''}" id="esc-elegir"><h2>${con.length ? t('Otros estudios que la nombran') : t('Estudios que la nombran')}</h2><p class="tenue pequeno">${t('Vienen marcados los que la nombran en su método: suelen haberla aplicado. Los demás suelen solo citarla. Si un estudio la nombra solo por las siglas, comprueba que sea la misma escala.')}</p>
        <div class="lista-elegir">${sin.map((x) => `<label class="en-linea"><input type="checkbox" name="doc" value="${x.id}" ${x.aplicada ? 'checked' : ''}><span class="recorte">${esc(x.titulo)}</span><span class="tenue pequeno">${esc(autoria(x))} · ${tn(x.menciones, 'mención', 'menciones')}${x.solo_siglas ? ` · ${t('solo por las siglas')}` : ''}</span></label>`).join('')}</div>
        <button class="btn primario espacio-arriba" data-accion="esc-sacar" type="button">${ico('chispa')}${t('Sacar los datos')}</button></form>` : con.length ? '' : aviso(t('Ningún documento con texto nombra esta escala. Revisa el nombre y las siglas.'), 'info')}
    </section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
}
function celda(x, c) {
  const d = x.campos[c.id];
  if (!d || !d.valor) return `<td class="celda corta vacia"><button data-accion="esc-dato" data-doc="${x.id}" data-campo="${c.id}" aria-label="${t(c.nombre)}: ${t(ESTADO.no_consta)}"><span>—</span></button></td>`;
  return `<td class="celda corta ${d.estado}"><button data-accion="esc-dato" data-doc="${x.id}" data-campo="${c.id}" title="${t(ESTADO[d.estado] || '')}">${d.estado === 'revisar' ? ico('alerta') : ''}<span>${esc(d.valor)}</span>${d.pagina ? `<small>${t('p.')} ${d.pagina}</small>` : ''}</button></td>`;
}
const traer = async () => { const id = s.e?.id; if (!id) return; const e = await api(`/api/escalas/${id}`); if (s.e?.id === id && $('#esc-progreso')) { s.e = e; pintar(); } };

async function sacar(documentos) {
  if (!documentos.length || s.tarea) return;
  const { id } = s.e;
  const { tarea } = await api(`/api/escalas/${id}/estudios`, { datos: { documentos } });
  s.tarea = tarea;
  let hechos = '';
  seguir(tarea, async () => { s.tarea = null; await traer(); }, async (x) => {
    if (x.mensaje !== hechos) { hechos = x.mensaje; await traer(); } // cada estudio aparece en cuanto está
    const p = $('#esc-progreso');
    if (p && s.tarea) p.innerHTML = htmlProgreso(x, `<button class="btn mini" data-accion="esc-parar">${ico('parar')}${t('Parar')}</button>`);
  });
}
const campos = (e = {}) => [{ nombre: 'nombre', etiqueta: t('Nombre completo'), requerido: true, valor: e.nombre || '' }, { nombre: 'siglas', etiqueta: t('Siglas'), valor: e.siglas || '' }, { nombre: 'nota', etiqueta: t('Nota'), tipo: 'texto', filas: 3, valor: e.nota || '' }];
const crear = async (datos) => { const { id } = await api('/api/escalas', { datos }); location.hash = `#matriz/escalas/${id}`; };

Object.assign(acciones, {
  'esc-todas': () => { s.todas = !s.todas; acciones.recargar(); },
  'escala-anadir': (b) => { const e = s.halladas[Number(b.closest('[data-i]').dataset.i)]; return crear({ nombre: e.nombre, siglas: e.siglas }); },
  'esc-nueva': async () => { const r = await pedir(t('Añadir una escala'), campos(), t('Añadir'), { descripcion: t('Con el nombre y las siglas se buscan los estudios que la nombran.') }); if (r) await crear(r); },
  'esc-cambiar': async () => { const r = await pedir(t('Cambiar el nombre o la nota'), campos(s.e), t('Guardar')); if (r) { await api(`/api/escalas/${s.e.id}`, { metodo: 'PUT', datos: r }); await traer(); } },
  'esc-borrar': async () => { if (!(await confirmar(t('¿Quitar esta escala y sus datos del catálogo?'), t('Quitar')))) return; await api(`/api/escalas/${s.e.id}`, { metodo: 'DELETE' }); location.hash = '#matriz/escalas'; },
  'esc-sacar': () => sacar($$('#esc-elegir [name=doc]:checked').map((x) => Number(x.value))),
  'esc-otra': (b) => sacar([Number(b.dataset.doc)]),
  'esc-parar': async () => { if (s.tarea) await api(`/api/tareas/${s.tarea}/cancelar`, { metodo: 'POST' }); },
  'esc-fuera': async (b) => { if (!(await confirmar(t('¿Quitar los datos de este estudio?'), t('Quitar')))) return; await api(`/api/escalas/${s.e.id}/estudios/${b.dataset.doc}`, { metodo: 'DELETE' }); await traer(); },
  'esc-dato': async (b) => {
    const { doc, campo } = b.dataset;
    const x = s.e.estudios.find((y) => y.id === Number(doc));
    const d = x.campos[campo] || {};
    $$('.celda.abierta').forEach((y) => y.classList.remove('abierta'));
    b.closest('td').classList.add('abierta');
    const nombre = t(s.e.campos.find((c) => c.id === campo).nombre);
    const formulario = `<form class="formulario una corregir-dato" data-doc="${doc}" data-campo="${campo}"><label>${esc(nombre)} · ${esc(autoria(x) || x.titulo)}<textarea name="valor" rows="2">${esc(d.valor || '')}</textarea></label><div class="fila"><button type="button" class="btn mini primario" data-accion="esc-guardar">${ico('ok')}${t(d.valor ? 'Está bien o ya lo corregí' : 'Guardar')}</button><span class="tenue pequeno">${t(ESTADO[d.estado] || ESTADO.no_consta)}</span></div></form>`;
    await mostrarFuente($('#lectura'), { doc_id: x.id, pagina: d.pagina || 1, apoyo: d.cita || '' }, { encima: formulario, alCerrar: () => $$('.celda.abierta').forEach((y) => y.classList.remove('abierta')) });
  },
  'esc-guardar': async (b) => { const f = b.closest('form'); await api(`/api/escalas/${s.e.id}/estudios/${f.dataset.doc}`, { metodo: 'PUT', datos: { campo: f.dataset.campo, valor: f.valor.value } }); await traer(); },
});
