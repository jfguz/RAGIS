// RAGIS · Verificar: guía de reporte y preguntas de tribunal sobre un borrador propio.
import { $, $$, api, avisar, cabecera, enDocumento, enlaceDoi, esc, fecha, ico, IDIOMA, menu, t, vacio } from '../js/base.js';
import { adondeVa } from '../js/compartido.js';
import { acciones, confirmar, seguir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';
import { htmlProgreso } from '../js/piezas.js';

const s = { guias: [], elegida: '', x: null, filtro: '' };
const APARTADOS = ['Título y resumen', 'Introducción', 'Método', 'Resultados', 'Discusión', 'Otra información'];
const DECISIONES = [['si', 'Está'], ['parte', 'En parte'], ['no', 'Falta'], ['na', 'No procede']];
const TIPOS = { evidencia: 'Evidencia', metodo: 'Método', concepto: 'Concepto', alternativa: 'Otra explicación', alcance: 'Alcance', aporte: 'Aporte' };
const dicho = (x) => (IDIOMA === 'en' ? x.en : x.es);
const mayuscula = (x) => x.charAt(0).toUpperCase() + x.slice(1);
const lugar = (x) => [x.seccion, x.pagina ? `${t('p.')} ${x.pagina}` : ''].filter(Boolean).map(esc).join(' · ');

async function formulario(c, tipo) {
  const [{ guias }, { informes }, va] = await Promise.all([api('/api/guias'), api('/api/borradores'), adondeVa()]);
  s.guias = guias;
  const suyos = informes.filter((x) => x.tipo === tipo);
  const guia = tipo === 'guia';
  c.innerHTML = `<form id="form-borrador" class="panel"><h2>${guia ? t('Repasar con una guía de reporte') : t('Preguntas de tribunal')}</h2>
      <p class="tenue">${guia ? t('Busca en tu texto cada punto que piden las revistas y te enseña la frase. Si basta o falta algo, lo decides tú. Al final tienes la tabla para enviar con el artículo.') : t('Lee tu texto y te hace las preguntas difíciles que haría un tribunal o quien lo revise, cada una con la frase que la provoca y lo que tienes en tu biblioteca para responder.')} ${va} ${t('El archivo no se guarda.')}</p>
      ${guia ? `<div class="tarjetas-guia" role="radiogroup" aria-label="${t('Guía')}">${guias.map((g, i) => `<label class="tarjeta-guia"><input type="radio" name="que" value="${g.id}" ${i ? '' : 'required'} ${s.elegida === g.id ? 'checked' : ''}><strong>${esc(g.nombre)}</strong><span>${esc(IDIOMA === 'en' ? g.para_en : g.para)}</span><small class="tenue">${esc(g.fuente)}</small></label>`).join('')}</div>` : ''}
      <div class="formulario"><label>${guia ? t('Manuscrito') : t('Capítulo o tesis')}<input type="file" name="archivo" required accept=".docx,.odt,.md,.qmd,.tex,.txt,.pdf"><small class="tenue">${t('Word, OpenDocument, Markdown, Quarto, LaTeX, texto o PDF')}</small></label>
      ${guia ? '' : `<label>${t('Cuántas preguntas')}<select name="cuantas"><option>8</option><option selected>12</option><option>20</option></select></label>`}</div>
      <div class="barra espacio-arriba"><button class="btn primario">${ico(guia ? 'escudo' : 'chispa')}${guia ? t('Repasar') : t('Preguntar')}</button></div><div id="bor-progreso" class="espacio-arriba" aria-live="polite"></div></form>
    <h2>${t('Anteriores')}</h2>${suyos.length ? `<ul class="lista panel">${suyos.map((x) => `<li><div class="fila"><a class="crece" href="#verificar/${tipo}/${x.id}"><strong>${esc(x.nombre)}</strong></a><span class="tenue pequeno">${fecha(x.creado)}</span><button class="btn mini fantasma icono" data-accion="bor-borrar" data-id="${x.id}" aria-label="${t('Borrar')}: ${esc(x.nombre)}">${ico('borrar')}</button></div><div class="tenue pequeno">${guia ? `${esc(guias.find((g) => g.id === x.guia)?.nombre || '')} · ${t('{a} de {b} puntos decididos', { a: x.hechas, b: x.total })}` : t('{a} de {b} respondidas', { a: x.hechas, b: x.total })}</div></li>`).join('')}</ul>` : `<p class="tenue">${t('Todavía no hay ninguno.')}</p>`}`;
  $('#form-borrador').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    const d = new FormData();
    s.elegida = guia ? f.que.value : s.elegida;
    d.append('que', guia ? f.que.value : 'tribunal');
    if (!guia) d.append('cuantas', f.cuantas.value);
    d.append('idioma', IDIOMA);
    d.append('archivo', f.archivo.files[0]);
    const b = $('.btn.primario', f);
    b.disabled = true;
    try {
      const { tarea } = await api('/api/borradores', { formulario: d });
      seguir(tarea, (x) => { b.disabled = false; if (x.resultado?.informe && location.hash.startsWith('#verificar')) location.hash = `#verificar/${tipo}/${x.resultado.informe}`; },
        (x) => { const p = $('#bor-progreso'); if (p) p.innerHTML = htmlProgreso(x); });
    } catch (err) { b.disabled = false; avisar(err.message, 'error'); }
  });
}
export const guia = (c, cual) => { s.elegida = cual || s.elegida; return formulario(c, 'guia'); };
export const tribunal = (c) => formulario(c, 'tribunal');

const exportar = (x) => menu(`${ico('bajar')}${t('Descargar')}`, enDocumento((f) => `/api/borradores/${x.id}/informe?formato=${f}&idioma=${IDIOMA}`, 'doc'));

export async function informe(v, id) {
  const x = await api(`/api/borradores/${id}`);
  if (!s.guias.length) s.guias = (await api('/api/guias')).guias;
  s.x = x;
  if (x.tipo === 'guia') deGuia(v); else deTribunal(v);
}

function deGuia(v) {
  const { id, datos: d } = s.x;
  const g = s.guias.find((y) => y.id === d.guia);
  v.innerHTML = `<a class="migas" href="#verificar/guia">${ico('atras')}${t('Guía de reporte')}</a>${cabecera(d.archivo, `${g.nombre} · ${fecha(d.fecha)}`, exportar({ id }))}
    <div class="panel"><div id="bor-cuenta"></div><p class="tenue pequeno">${t('Los puntos están dichos con otras palabras. El texto oficial:')} ${enlaceDoi(g.doi)} ${esc(IDIOMA === 'en' ? g.nota_en : g.nota)}</p></div><div id="bor-puntos"></div>`;
  puntos();
}

function puntos() {
  const { datos: d } = s.x;
  const g = s.guias.find((y) => y.id === d.guia);
  const de = (p) => g.puntos.find((q) => q.n === p.n);
  const n = (f) => d.puntos.filter(f).length;
  const total = d.puntos.length;
  const filtros = [['', 'Todos', total], ['sin', 'Sin decidir', n((p) => !p.decision)], ['no_encontrado', 'No encontrados', n((p) => !p.cita)], ['no', 'Falta', n((p) => p.decision === 'no' || p.decision === 'parte')]];
  $('#bor-cuenta').innerHTML = `<p><strong>${t('{a} de {b} puntos tienen una frase en tu texto.', { a: n((p) => p.cita), b: total })}</strong> ${t('Has decidido {n}.', { n: n((p) => p.decision) })}</p><progress aria-label="${t('Avance')}" max="${total}" value="${n((p) => p.decision)}" aria-label="${t('Puntos decididos')}"></progress>
    <div class="fila espacio-arriba">${filtros.map(([k, nombre, c]) => `<button class="btn mini ${s.filtro === k ? 'suave' : 'fantasma'}" data-accion="bor-filtro" data-k="${k}" aria-pressed="${s.filtro === k}">${t(nombre)} <span class="tenue">${c}</span></button>`).join('')}</div>`;
  const pasa = (p) => !s.filtro || (s.filtro === 'sin' ? !p.decision : s.filtro === 'no' ? /^(no|parte)$/.test(p.decision) : !p.cita);
  const uno = (p, i) => {
    const q = de(p);
    return `<article class="resultado punto-guia ${p.decision ? 'decidido' : ''}"><div class="fila"><span class="numero-guia">${esc(p.n)}</span><strong class="crece">${esc(mayuscula(dicho(q)))}</strong>${{ encontrado: '', quiza: `<span class="estado info">${t('Puede que aquí')}</span>`, sin_mirar: `<span class="estado">${t('Sin mirar')}</span>` }[p.estado] ?? `<span class="estado aviso">${t('No lo encontré')}</span>`}</div>
      ${p.cita ? `<blockquote class="frase-fuente">${esc(p.cita)}</blockquote><div class="tenue pequeno">${lugar(p)}</div>` : ''}
      <div class="fila espacio-arriba" role="group" aria-label="${t('Decisión')}">${DECISIONES.map(([k, nombre]) => `<button class="btn mini ${p.decision === k ? 'primario' : 'fantasma'}" data-accion="bor-decidir" data-i="${i}" data-k="${k}" aria-pressed="${p.decision === k}">${t(nombre)}</button>`).join('')}<input class="crece" data-nota="${i}" value="${esc(p.nota)}" placeholder="${t('Nota: qué falta o dónde está')}" aria-label="${t('Nota')}"></div></article>`;
  };
  const partes = APARTADOS.map((a) => [a, d.puntos.map((p, i) => [p, i]).filter(([p]) => de(p)?.apartado === a && pasa(p))]).filter(([, l]) => l.length);
  $('#bor-puntos').innerHTML = partes.map(([a, l]) => `<h2>${t(a)}</h2>${l.map(([p, i]) => uno(p, i)).join('')}`).join('') || vacio('ok', t('Nada aquí'), t('Ningún punto cumple ese filtro.'));
  $$('[data-nota]').forEach((e) => e.addEventListener('change', () => guardar(e.dataset.nota, { nota: e.value })));
}

async function guardar(i, cambio) {
  const lista = s.x.tipo === 'guia' ? 'puntos' : 'preguntas';
  try { s.x.datos[lista][i] = await api(`/api/borradores/${s.x.id}/puntos/${i}`, { metodo: 'PUT', datos: cambio }); return true; } catch (e) { avisar(e.message, 'error'); return false; }
}

function deTribunal(v) {
  const { id, datos: d } = s.x;
  v.classList.add('ancha');
  v.innerHTML = `<a class="migas" href="#verificar/tribunal">${ico('atras')}${t('Tribunal')}</a>${cabecera(d.archivo, `${fecha(d.fecha)} · ${t('{n} preguntas', { n: d.preguntas.length })}`, exportar({ id }))}
    <div class="panel"><p>${t('Responde primero sin mirar la ayuda. Las preguntas las propone un modelo: si alguna no viene al caso, pásala por alto.')}</p>${d.leidas < d.lecturas ? `<p class="aviso-caja">${t('La lectura se paró a mitad: se leyeron {a} de {n} partes. Puede haber más preguntas.', { a: d.leidas, n: d.lecturas })}</p>` : ''}</div>
    <div class="dos-paneles espacio-arriba"><section class="panel-lista">${d.preguntas.map((p, i) => `<article class="resultado"><div class="fila"><span class="estado info">${t(TIPOS[p.tipo] || 'Evidencia')}</span><span class="tenue pequeno">${lugar(p)}</span></div><h3>${i + 1}. ${esc(p.pregunta)}</h3><blockquote class="frase-fuente">${esc(p.cita)}</blockquote>
      <label class="espacio-arriba bloque">${t('Tu respuesta')}<textarea rows="3" data-respuesta="${i}">${esc(p.respuesta)}</textarea></label>
      <details><summary>${t('Con qué responder')}</summary><p>${esc(p.prepara)}</p>${p.lecturas.length ? `<div class="fila">${p.lecturas.map((f, j) => `<button class="btn mini" data-accion="bor-fuente" data-i="${i}" data-j="${j}">${ico('doc')}${esc(f.cita)}${f.pagina ? ` · ${t('p.')} ${f.pagina}` : ''}</button>`).join('')}</div>` : `<p class="tenue pequeno">${t('En tu biblioteca no hay nada cercano a esta frase.')}</p>`}</details></article>`).join('')}</section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  $$('[data-respuesta]').forEach((e) => e.addEventListener('change', async () => { if (await guardar(e.dataset.respuesta, { respuesta: e.value })) avisar(t('Respuesta guardada.')); }));
}

Object.assign(acciones, {
  'bor-filtro': (b) => { s.filtro = b.dataset.k; puntos(); },
  'bor-decidir': async (b) => { const { i, k } = b.dataset; const p = s.x.datos.puntos[i]; if (await guardar(i, { decision: p.decision === k ? '' : k })) { puntos(); $(`[data-accion="bor-decidir"][data-i="${i}"][data-k="${k}"]`)?.focus(); } },
  'bor-fuente': (b) => { const p = s.x.datos.preguntas[b.dataset.i]; const f = p.lecturas[b.dataset.j]; mostrarFuente($('#lectura'), { doc_id: f.doc_id, pagina: f.pagina, apoyo: f.apoyo }, { encima: `<p class="pequeno">${esc(p.pregunta)}</p>` }); },
  'bor-borrar': async (b) => { if (!await confirmar(t('¿Borrar este informe? Se pierden también tus notas y respuestas.'), { boton: t('Borrar'), peligro: true })) return; try { await api(`/api/borradores/${b.dataset.id}`, { metodo: 'DELETE' }); b.closest('li').remove(); } catch (e) { avisar(e.message, 'error'); } },
});
