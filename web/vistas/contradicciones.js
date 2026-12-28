// RAGIS · Contradicciones: parejas de estudios de una matriz que responden a la misma pregunta con respuestas contrarias.
// La IA propone; solo cuenta lo que la persona acepta. Al lado, en qué se diferencian los dos estudios.
import { $, api, autoria, cabecera, esc, ico, t, vacio } from '../js/base.js';
import { acciones, pedir, seguir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';
import { htmlProgreso } from '../js/piezas.js';

const s = { m: null, lista: [], tarea: null, rechazadas: false };

export default async function contradicciones(v, id) {
  s.m = await api(`/api/matrices/${id}`);
  s.tarea = null;
  const texto = s.m.columnas.filter((c) => !['n', 'pais', 'diseno', 'poblacion'].includes(c.id));
  const primera = (texto.find((c) => c.id === 'resultado') || texto[0])?.id;
  v.innerHTML = `<a class="migas" href="#matriz/${id}">${ico('atras')}${esc(s.m.nombre)}</a>${cabecera(t('Contradicciones'), t('Estudios que responden a la misma pregunta con respuestas contrarias. Son propuestas: léelas y decide tú.'), `<label class="en-linea">${t('Comparar')} <select id="con-col" aria-label="${t('Qué dato se compara')}">${texto.map((c) => `<option value="${esc(c.id)}" ${c.id === primera ? 'selected' : ''}>${esc(t(c.nombre))}</option>`).join('')}</select></label><button class="btn primario" data-accion="con-buscar" ${texto.length ? '' : 'disabled'}>${ico('chispa')}${t('Buscar contradicciones')}</button>`)}
    <div id="con-progreso" class="progreso-matriz"></div><div class="dos-paneles"><section class="panel-lista" id="con-lista"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  await traer();
}

async function traer() {
  s.lista = (await api(`/api/matrices/${s.m.id}/contradicciones`)).contradicciones;
  pintar();
}

const ESTADO = { propuesta: ['aviso', 'propuesta'], aceptada: ['ok', 'aceptada por ti'], rechazada: ['', 'descartada'] };
function pintar() {
  const c = $('#con-lista');
  if (!c) return;
  const fuera = s.lista.filter((x) => x.estado === 'rechazada').length;
  const ver = s.lista.filter((x) => s.rechazadas || x.estado !== 'rechazada');
  c.innerHTML = (ver.length ? ver.map(tarjeta).join('') : vacio('balanza', s.lista.length ? t('No queda ninguna por mirar') : t('Aún no hay ninguna'), s.lista.length ? '' : t('Se comparan de dos en dos los estudios que más se parecen en ese dato. Tarda unos segundos por pareja.')))
    + (fuera ? `<p><button class="enlace" data-accion="con-descartadas">${s.rechazadas ? t('Ocultar las descartadas') : t('Ver las descartadas ({n})', { n: fuera })}</button></p>` : '');
}
const lado = (x, k) => `<div class="lado"><p class="tenue pequeno">${esc(autoria(s.m.filas.find((f) => f.id === x.doc_id) || {}) || x.cita)}</p><p><strong>${esc(x.celda.valor)}</strong></p>${x.celda.cita ? `<blockquote class="frase-fuente">${esc(x.celda.cita)}</blockquote>` : ''}<button class="btn mini" data-accion="con-fuente" data-k="${k}">${ico('doc')}${x.celda.pagina ? `${t('p.')} ${x.celda.pagina}` : t('Ver la fuente')}</button></div>`;
function tarjeta(x) {
  const [c, n] = ESTADO[x.estado];
  return `<article class="panel contradiccion ${x.estado}" data-id="${x.id}"><div class="panel-cabeza"><h3>${esc(x.pregunta || t(x.columna))}</h3><span class="estado ${c}">${t(n)}</span></div>
    <div class="enfrentados">${lado(x.a, `${x.id}a`)}${lado(x.b, `${x.id}b`)}</div>
    ${x.diferencias.length ? `<details><summary>${t('En qué se diferencian los estudios')}</summary><table class="tabla compacta"><tbody>${x.diferencias.map((d) => `<tr><th scope="row">${esc(t(d.que))}</th><td>${esc(d.a)}</td><td>${esc(d.b)}</td></tr>`).join('')}</tbody></table></details>` : ''}
    ${x.nota ? `<p class="pequeno">${ico('editar')} ${esc(x.nota)}</p>` : ''}
    <div class="fila espacio-arriba">${x.estado !== 'aceptada' ? `<button class="btn mini primario" data-accion="con-decidir" data-estado="aceptada">${ico('ok')}${t('Sí, se contradicen')}</button>` : ''}${x.estado !== 'rechazada' ? `<button class="btn mini" data-accion="con-decidir" data-estado="rechazada">${ico('cerrar')}${t('No: descartar')}</button>` : `<button class="btn mini" data-accion="con-decidir" data-estado="propuesta">${t('Recuperar')}</button>`}<button class="btn mini fantasma" data-accion="con-nota">${x.nota ? t('Cambiar la nota') : t('Escribir por qué')}</button></div></article>`;
}
const suya = (b) => s.lista.find((x) => x.id === Number(b.closest('[data-id]').dataset.id));

Object.assign(acciones, {
  'con-buscar': async (b) => {
    if (s.tarea) { await api(`/api/tareas/${s.tarea}/cancelar`, { metodo: 'POST' }); return; }
    const { tarea } = await api(`/api/matrices/${s.m.id}/contradicciones`, { datos: { columna: $('#con-col').value } });
    s.tarea = tarea;
    b.innerHTML = `${ico('parar')}${t('Parar')}`;
    const fin = () => { s.tarea = null; const p = $('#con-progreso'); if (!p) return; p.innerHTML = ''; b.innerHTML = `${ico('chispa')}${t('Buscar contradicciones')}`; traer(); };
    seguir(tarea, fin, (x) => { const p = $('#con-progreso'); if (p) p.innerHTML = htmlProgreso(x); });
  },
  'con-decidir': async (b) => { await api(`/api/contradicciones/${suya(b).id}`, { metodo: 'PUT', datos: { estado: b.dataset.estado } }); await traer(); },
  'con-nota': async (b) => {
    const x = suya(b);
    const r = await pedir(t('Por qué crees que no coinciden'), [{ nombre: 'nota', etiqueta: t('Nota'), tipo: 'texto', filas: 3, valor: x.nota }], t('Guardar'));
    if (r) { await api(`/api/contradicciones/${x.id}`, { metodo: 'PUT', datos: { estado: x.estado, nota: r.nota } }); await traer(); }
  },
  'con-descartadas': () => { s.rechazadas = !s.rechazadas; pintar(); },
  'con-fuente': (b) => { const x = suya(b)[b.dataset.k.slice(-1)]; mostrarFuente($('#lectura'), { doc_id: x.doc_id, pagina: x.celda.pagina, apoyo: x.celda.cita }); },
});
