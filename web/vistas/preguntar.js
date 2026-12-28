// RAGIS · Preguntar: respuesta con citas, cada frase comprobada contra el pasaje que cita y, al lado, el PDF en su página.
import { $, $$, api, autoresCortos, autoria, aviso, avisar, cabecera, copiar, decir, descargarTexto, dia, ESQUELETO, esc, flujo, ico, menu, num, reescribir, repintar, t, tn, tServidor, vacio, irHasta, entreComillas } from '../js/base.js';
import { descargarTabla, htmlArticulos, htmlAvance, preguntarAFondo } from '../js/afondo.js';
import { htmlEnQueVa, htmlHallazgos, htmlPasos, htmlPlan, planDe } from '../js/agente.js';
import { botonTesis } from '../js/codigos.js';
import { faltaModelo, mirarEquipo, nadaQueLeer } from '../js/compartido.js';
import { abrir, acciones, confirmar, pedir } from '../js/dialogos.js';
import { conFicha } from '../js/flotante.js';
import { cerrarFuente, mostrarFuente } from '../js/fuente.js';
import { limpiar, seleccion } from '../js/seleccion.js';

const s = { turnos: [], guardadas: [], control: null, abierta: null, modo: /^(fondo|rapida)$/.exec(localStorage.getItem('ragis.modo'))?.[0] || 'agente', fuera: false };
const VEREDICTO = {
  respalda: ['ok', 'ok', 'La fuente lo dice'], contradice: ['error', 'alerta', 'La fuente dice otra cosa'], no_consta: ['aviso', 'alerta', 'No consta en la fuente citada'],
  cita_invalida: ['aviso', 'alerta', 'Cita un pasaje que no existe'], sin_cita: ['', 'info', 'Sin cita'], sin_comprobar: ['', 'reloj', 'Sin comprobar'], aviso: ['', 'info', ''],
};
const ultimo = () => s.turnos.at(-1);
let antes = ''; // lo que falta para poder preguntar

export default async function preguntar(v, arg) {
  v.classList.add('ancha');
  v.innerHTML = cabecera(t('Preguntar'), t('Responde solo con tus documentos y enseña de dónde sale cada frase.'), `<a class="btn" href="#preguntar/abierta">${ico('mundo')}${t('Literatura abierta')}</a><button class="btn" data-accion="preg-nueva">${ico('mas')}${t('Nueva conversación')}</button><button class="btn" data-accion="preg-historial">${ico('reloj')}${t('Anteriores')}</button>`) + `
    <div class="dos-paneles" id="paneles-preg"><section class="panel-lista"><div id="turnos" aria-live="polite"></div>
      <form id="form-preg" class="campo-grande pie-pregunta" novalidate>${ico('preguntar')}<textarea name="q" rows="1" maxlength="2000" required aria-label="${t('Tu pregunta')}"></textarea><button class="btn primario">${t('Preguntar')}</button></form>
      <div id="alcance" class="fila alcance"></div></section>
      <aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  const f = $('#form-preg');
  f.q.addEventListener('focus', () => api('/api/preparar', { metodo: 'POST' }).catch(() => {}), { once: true });
  f.q.addEventListener('input', crecer);
  f.q.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); if (!s.control) f.requestSubmit(); } }); // mientras contesta, Intro no la para: para eso está el botón
  f.addEventListener('submit', (e) => { e.preventDefault(); if (s.control) { s.control.abort(); return; } if (leyendo()) return; const q = f.q.value.trim(); if (!q) { f.q.reportValidity(); return; } f.q.value = ''; crecer(); enviar(q); });
  // con «change» y no con una acción: las acciones anulan el clic, y la casilla se quedaría como estaba
  $('#alcance').addEventListener('change', (e) => { if (e.target.id === 'preg-fuera') s.fuera = e.target.checked; });
  alcance();
  antes = '';
  Promise.all([seleccion.size ? '' : nadaQueLeer(), Promise.all([mirarEquipo(), api('/api/ia')])]).then(([nada, [i, { activo }]]) => {
    const x = activo.id === 'ollama' && faltaModelo(i);
    antes = nada || (x ? aviso(`<strong>${x.titulo}</strong><p class="sin-margen">${x.texto}</p><div class="barra">${x.botones}</div>`, 'error') : '');
    if (antes && !s.turnos.length) pintar();
  }).catch(() => {});
  if (/^\d+$/.test(arg || '')) await abrirHilo(Number(arg));
  else if (arg && arg !== ultimo()?.pregunta) { s.turnos = []; pintar(); enviar(arg); return; }
  pintar();
  f.q.focus();
}
export const salir = () => { cerrarFuente($('#lectura')); s.abierta = null; };

function crecer() { const q = $('#form-preg').q; q.style.height = 'auto'; q.style.height = `${Math.min(200, q.scrollHeight)}px`; }
const leyendo = () => s.turnos.find((x) => x.fase === 'afondo');
const MODOS = [['agente', 'Agente', 'Si pides varias cosas, busca cada una; si no basta, busca otra vez y dice qué falta.'], ['rapida', 'Rápida', 'Busca una sola vez y contesta: unos segundos.'], ['fondo', 'A fondo', 'Lee los artículos uno a uno y dice qué aporta cada uno: suele tardar de 3 a 7 minutos.']];
function alcance() {
  const n = seleccion.size;
  $('#alcance').innerHTML = `<div class="segmentado" role="group" aria-label="${t('Cómo buscar')}">${MODOS.map(([k, x, q]) => `<button type="button" data-accion="preg-modo" data-m="${k}" class="${k === s.modo ? 'activo' : ''}" aria-pressed="${k === s.modo}" title="${t(q)}">${t(x)}</button>`).join('')}</div>${s.modo === 'rapida' ? '' : `<span class="tenue muy-pequeno">${t(MODOS.find((x) => x[0] === s.modo)[2])}</span>`}${s.modo === 'agente' && !n ? `<label class="en-linea muy-pequeno"><input type="checkbox" id="preg-fuera" ${s.fuera ? 'checked' : ''}> ${t('Si no está, buscarlo también en las bases de literatura (la pregunta sale a internet)')}</label>` : ''}` + (n ? `<span class="chip">${t('Solo en {n}', { n: tn(n, 'documento elegido', 'documentos elegidos') })}<button data-accion="preg-todo" aria-label="${t('Preguntar a toda la biblioteca')}">×</button></span>` : `<span class="tenue muy-pequeno">${t('Busca en toda la biblioteca. Para preguntar solo a algunos documentos, elígelos antes en Biblioteca.')}</span>`);
}

// ------------------------------------------------------------------ preguntar
async function enviar(pregunta, modo = s.modo, plan = []) {
  if (modo === 'fondo') { await aFondo(pregunta); return; }
  if (await sinTexto(pregunta)) return;
  const previa = s.turnos.filter((x) => x.id).at(-1)?.id; // si la última se paró, se sigue la anterior
  const turno = { pregunta, texto: '', frases: null, fuentes: [], fase: 'buscando', pasos: [] };
  s.turnos.push(turno);
  s.control = new AbortController();
  pintar();
  irHasta($(`#turno-${s.turnos.length - 1}`), 'start');
  try {
    await flujo('/api/preguntar/flujo', { pregunta, documentos: [...seleccion], sigue: previa, modo, plan, fuera: s.fuera && !seleccion.size }, (ev, d) => {
      if (ev === 'entendida') Object.assign(turno, d);
      else if (ev === 'fase') { turno.va = d; if (d.fase === 'buscar') turno.corre = { parte: d.parte, vuelta: d.vuelta }; }
      else if (ev === 'hecho') { turno.pasos.push(d); turno.corre = null; }
      else if (ev === 'plan') Object.assign(turno, { plan: d.plan, fase: 'plan' });
      else if (ev === 'parte') Object.assign(turno, { parte: d.partes, fase: 'plan' });
      else if (ev === 'avance') Object.assign(turno, d);
      else if (ev === 'paso') Object.assign(turno, { corre: d }, turno.plan ? {} : { texto: '', frases: null });
      else if (ev === 'fuentes') Object.assign(turno, d);
      else if (ev === 'texto') { turno.texto += d.t; turno.fase = 'redactando'; }
      else if (ev === 'reintento') turno.texto = '';
      else if (ev === 'frases') Object.assign(turno, { frases: d.frases, fase: 'comprobando' });
      else if (ev === 'frase') turno.frases[d.i] = d.frase;
      else if (ev === 'fin') Object.assign(turno, d, { comprobada: true, fase: '', plan: null });
      else if (ev === 'error') throw new Error(tServidor(d.error));
      pintarTurno(turno);
    }, s.control.signal);
  } catch (e) {
    turno.fase = '';
    turno.error = e.name === 'AbortError' ? t('Parada. Puedes volver a preguntar.') : e.message;
  }
  s.control = null;
  if (turno.id) history.replaceState(null, '', `#preguntar/${turno.hilo || turno.id}`);
  pintar();
}

/** Si no hay ningún texto que leer, no se pregunta: la respuesta diría que el tema no está, y lo que falta son los documentos. */
async function sinTexto(pregunta) {
  const nada = seleccion.size ? '' : await nadaQueLeer().catch(() => '');
  if (!nada) return false;
  antes = nada;
  s.turnos = [];
  pintar();
  if ($('#form-preg')) $('#form-preg').q.value = pregunta;
  decir(t('Aún no hay ningún artículo que leer'), true);
  return true;
}

/** Cada pregunta a fondo se entiende sola: no sigue el hilo de la anterior. */
async function aFondo(pregunta) {
  if (await sinTexto(pregunta)) return;
  const turno = { pregunta, texto: '', frases: null, fuentes: [], fase: 'afondo', tarea: {} };
  s.turnos = [turno];
  pintar();
  try { await preguntarAFondo(turno, [...seleccion], (x) => pintarTurno(x)); } catch (e) { Object.assign(turno, { fase: '', error: e.message }); }
  if (!s.turnos.includes(turno) || !$('#turnos')) return;
  if (turno.id) history.replaceState(null, '', `#preguntar/${turno.id}`);
  pintar();
}

async function abrirHilo(id) {
  if (s.turnos.some((x) => x.id === id || x.hilo === id)) return;
  try { s.turnos = (await api(`/api/preguntas/${id}`)).preguntas.reverse(); } catch (e) {
    s.turnos = [];
    avisar(e.estado === 404 ? t('Esa pregunta ya no está guardada.') : e.message, 'error');
  }
}

// ------------------------------------------------------------------ pintar
function pintar() {
  const c = $('#turnos');
  if (!c) return;
  const b = $('#form-preg .btn');
  b.textContent = s.control ? t('Parar') : t('Preguntar');
  $('#form-preg').q.placeholder = s.turnos.length ? t('Sigue preguntando…') : t('¿Qué quieres saber de tus documentos?');
  reescribir(c, s.turnos.length ? s.turnos.map((x, i) => `<article class="turno" id="turno-${i}">${htmlTurno(x, i)}</article>`).join('') : `${antes}<div class="ejemplos"><h2>${t('Qué puedes esperar')}</h2><ul class="lista">
    <li>${t('Cada frase lleva su cita: púlsala y verás la página del PDF con el texto señalado.')}</li>
    <li>${t('Si tus documentos no lo dicen, lo dirá en vez de inventarlo.')}</li>
    <li>${t('Lo que la fuente no respalda queda marcado: revísalo antes de usarlo.')}</li>
    <li>${t('Para comparar muchos estudios («¿cuántos usan el PIL?») usa Matriz: los recorre todos.')} <a href="#matriz">${t('Ir a Matriz')}</a></li></ul></div>`);
}
function pintarTurno(x) {
  const i = s.turnos.indexOf(x);
  const c = $(`#turno-${i}`);
  if (c) repintar(c, htmlTurno(x, i));
}

const citasDe = (texto) => esc(texto).replace(/\[([\d,\s]+)\]/g, (_, n) => n.split(',').map((y) => `<button class="cita" data-accion="preg-fuente" data-n="${y.trim()}" aria-label="${t('Ver la fuente {n}', { n: y.trim() })}">${y.trim()}</button>`).join(''));
const clase = (f) => ({ respalda: '', contradice: 'mal', no_consta: 'duda', cita_invalida: 'duda', sin_cita: 'sin-cita', sin_comprobar: 'pendiente' }[f.estado] ?? '');

function htmlRespuesta(x) {
  if (!x.frases?.length) return `<div class="respuesta ${x.fase === 'redactando' ? 'cursor' : ''}">${citasDe(x.texto || x.respuesta || '')}</div>`;
  const i = s.turnos.indexOf(x);
  // los saltos de párrafo se conservan con la respuesta montada por el servidor
  return `<div class="respuesta">${x.frases.map((f, k) => (f.quitada ? '' : `<span class="frase ${clase(f)} ${s.abierta === `${i}.${k}` ? 'abierta' : ''}" data-turno="${i}" data-frase="${k}">${citasDe(f.texto)}${marca(f)}</span> `)).join('')}</div>`;
}
const marca = (f) => (['contradice', 'no_consta', 'cita_invalida'].includes(f.estado) ? `<button class="marca-frase" data-accion="preg-porque" aria-label="${t(VEREDICTO[f.estado][2])}">${ico('alerta')}</button>` : '');

function resumen(x) {
  const r = x.recuento;
  if (!r || !x.comprobada) return x.comprobada === false && x.id ? `<span class="tenue pequeno">${t('Respuesta de una versión anterior: sin comprobar frase a frase.')}</span>` : '';
  const p = [];
  if (r.respalda) p.push(`<span class="estado ok">${ico('ok')}${tn(r.respalda, 'frase respaldada', 'frases respaldadas')}</span>`);
  if (r.no_consta) p.push(`<span class="estado aviso">${ico('alerta')}${t('{n} sin respaldo', { n: r.no_consta })}</span>`);
  if (r.contradice) p.push(`<span class="estado error">${ico('alerta')}${t('{n} contradichas', { n: r.contradice })}</span>`);
  if (r.sin_cita) p.push(`<span class="estado">${t('{n} sin cita', { n: r.sin_cita })}</span>`);
  if (r.corregidas) p.push(`<span class="estado info">${tn(r.corregidas, 'frase corregida al comprobarla', 'frases corregidas al comprobarlas')}</span>`);
  if (r.quitadas) p.push(`<span class="estado">${x.detalle?.articulos ? t('{n} quitadas: no se confirmaron', { n: r.quitadas }) : t('{n} quitadas: su fuente decía lo contrario', { n: r.quitadas })}</span>`);
  return p.join('');
}

function htmlTurno(x, i) {
  const usadas = new Set((x.frases || []).flatMap((f) => (f.quitada ? [] : f.citas || [])));
  const fuentes = x.fuentes || [];
  const listo = !x.fase && !x.error;
  const orden = [...fuentes.filter((f) => usadas.has(f.n)), ...fuentes.filter((f) => !usadas.has(f.n))];
  return `<h2 class="pregunta-hecha">${esc(x.pregunta)}</h2>
    ${x.entendida ? `<p class="tenue pequeno">${t('La entendí como:')} <em>${esc(x.entendida)}</em></p>` : ''}
    <div class="panel">${x.aviso ? aviso(esc(tServidor(x.aviso)), 'info') : ''}${x.recorre_todo ? aviso(`${t('Esta pregunta pide recorrer todos los documentos, y aquí solo se leen los pasajes más cercanos: la respuesta puede quedar corta.')} <button class="btn mini" data-accion="preg-matriz" data-i="${i}">${ico('tabla')}${t('Responderla en una matriz')}</button> ${s.control || leyendo() ? '' : otroModo(x, i)}`) : ''}
      ${htmlPlan(x)}${x.error ? aviso(esc(x.error), 'error') : ''}${!x.error || x.texto || x.frases?.length ? htmlRespuesta(x) : ''}
      ${x.fase === 'afondo' ? `${htmlAvance(x.tarea)}${x.tarea.id ? `<button class="btn mini" data-accion="cancelar-tarea" data-id="${x.tarea.id}">${ico('parar')}${t('Parar')}</button>` : ''}` : x.fase ? htmlEnQueVa(x) : ''}<div class="porque" hidden></div>${listo ? htmlHallazgos(x.detalle?.agente) : ''}
      ${listo ? `<div class="fila pie-respuesta">${resumen(x)}<span class="crece"></span>${menu(`${ico('copiar')}${t('Copiar')}`, `<button class="opcion" data-accion="preg-copiar" data-i="${i}" data-forma="apa"><span>${t('Con citas (autor, año)')}<small>${t('Lista para pegar en Word')}</small></span></button><button class="opcion" data-accion="preg-copiar" data-i="${i}" data-forma="num"><span>${t('Con citas numeradas')}</span></button><button class="opcion" data-accion="preg-guardar" data-i="${i}"><span>${t('Guardar como Markdown')}</span></button>`, 'btn mini', 'derecha')}
        ${x.id ? botonTesis('pregunta', x.id, 'btn mini fantasma') : ''}<button class="btn mini fantasma icono" data-accion="preg-borrar" data-i="${i}" aria-label="${t('Borrar')}">${ico('borrar')}</button></div>` : ''}
      ${x.segundos && listo ? `<p class="tenue muy-pequeno">${num(x.segundos, 1)} s · ${esc(x.modelo || '')}${x.fecha ? ` · ${dia(x.fecha)}` : ''}</p>` : ''}
      ${listo && !x.detalle?.articulos && !x.recorre_todo && fuentes.length ? `<p class="tenue pequeno">${corta(x) ? t('Solo se leyeron los pasajes más cercanos; puede que algún artículo sí lo diga.') : t('¿Quieres ver qué dice cada artículo?')} ${otroModo(x, i)}</p>` : ''}</div>
    ${listo || x.fase ? htmlPasos(x, i, Boolean(s.control || leyendo())) : ''}${htmlArticulos(x, i)}
    ${fuentes.length && !x.detalle?.articulos ? `<details class="fuentes-turno" ${x.fase || i === s.turnos.length - 1 ? 'open' : ''}><summary>${x.detalle?.agente?.pasos?.[0]?.herramienta === 'uno_a_uno' ? tn(fuentes.length, 'pasaje citado', 'pasajes citados') : tn(fuentes.length, 'pasaje leído', 'pasajes leídos')}</summary>${orden.map((f) => `<button class="obra-mini ${usadas.size && !usadas.has(f.n) ? 'sin-usar' : ''}" data-accion="preg-fuente" data-turno="${i}" data-n="${f.n}"><span class="fila"><b>[${f.n}]</b><strong class="crece recorte">${esc(f.titulo)}</strong></span><span class="tenue">${esc(autoria(f))}${f.pagina ? ` · ${t('p.')} ${f.pagina}` : ''}${usadas.size && !usadas.has(f.n) ? ` · ${t('no usado en la respuesta')}` : ''}</span></button>`).join('')}</details>` : ''}`;
}

const corta = (x) => !(x.recuento?.respalda);
const otroModo = (x, i) => `<button class="btn mini" data-accion="preg-fondo" data-i="${i}">${ico('capas')}${t('Buscar a fondo')}</button>`;

// ------------------------------------------------------------------ fuentes
/** De quién es una cita pulsada: el turno, el número de la fuente y la frase que la lleva. */
const citada = (b) => { const f = b.closest('.frase'); return [Number(b.dataset.turno ?? f?.dataset.turno ?? b.closest('.turno').id.slice(6)), Number(b.dataset.n), f ? Number(f.dataset.frase) : null]; };
conFicha('.cita[data-accion=preg-fuente]', (b) => {
  const [i, n, k] = citada(b);
  const x = s.turnos[i];
  const f = x?.fuentes?.find((y) => y.n === n);
  const frase = x?.frases?.[k];
  return f && { ...enSuSitio(f, frase), apoyo: frase?.apoyo?.fuente === n ? frase.apoyo.texto : '', nota: VEREDICTO[frase?.estado], abrir: t('Ver en el artículo') };
}, true);
/** En A fondo cada número es un artículo: la frase dice en qué pasaje suyo está, si no es el primero. */
function enSuSitio(f, frase) {
  const l = frase?.lugar;
  return l?.fuente === f.n ? { ...f, pasaje_id: l.pasaje_id, pagina: l.pagina, seccion: l.seccion || '', texto: l.texto } : f;
}
function abrirFuenteDe(i, n, k) {
  const x = s.turnos[i];
  const f = x?.fuentes.find((y) => y.n === n);
  if (!f) return;
  const frase = k != null ? x.frases?.[k] : null;
  const apoyo = frase?.apoyo?.fuente === n ? frase.apoyo.texto : '';
  s.abierta = k != null ? `${i}.${k}` : null;
  $$('.frase.abierta').forEach((e) => e.classList.remove('abierta'));
  if (k != null) $(`.frase[data-turno="${i}"][data-frase="${k}"]`)?.classList.add('abierta');
  mostrarFuente($('#lectura'), { ...enSuSitio(f, frase), apoyo }, { encima: frase ? veredicto(frase) : '', alCerrar: () => { s.abierta = null; $$('.frase.abierta').forEach((e) => e.classList.remove('abierta')); } });
}
function veredicto(f) {
  const [c, i, n] = VEREDICTO[f.estado] || VEREDICTO.aviso;
  return n ? `<div class="fila"><span class="estado ${c}">${ico(i)}${t(n)}</span>${f.motivo ? `<span class="pequeno">${esc(t(f.motivo))}</span>` : ''}</div>${f.antes ? `<p class="tenue pequeno">${t('Se corrigió al comprobarla. Antes decía:')} <s>${esc(f.antes)}</s></p>` : ''}${f.de_otros ? `<p class="pequeno aviso-texto">${ico('info')} ${t('Lo cuenta citando a otros: busca el estudio original y cítalo.')}</p>` : ''}` : '';
}

/** `refs`: la lista de referencias, que pone la letra a dos obras de las mismas personas y del mismo año. */
const enApa = (x, refs) => (x.frases?.length ? x.frases.filter((f) => !f.quitada).map((f) => conAutores(x, refs, f.texto, f)).join(' ') : conAutores(x, refs, x.respuesta))
  .replace(/(\S) (\([^()]*\))([.,;])/g, '$1 $2$3').replace(/([.]) (\([^()]+\))(?=\s|$)/g, ' $2$1');
const conAutores = (x, refs, texto, frase) => texto.replace(/\s*((?:\[[\d,\s]+\])+)/g, (_, g) => {
  const vistas = new Map();
  for (const n of g.match(/\d+/g)) { const de = x.fuentes.find((y) => y.n === Number(n)); const f = de && enSuSitio(de, frase); if (f) vistas.set(`${f.doc_id}.${f.pagina}`, `${[autoresCortos(f), refs.find((r) => r.id === f.doc_id)?.anio || f.anio].filter(Boolean).join(', ')}${f.pagina ? `, p. ${f.pagina}` : ''}`); }
  return vistas.size ? ` (${[...vistas.values()].join('; ')})` : '';
});
async function referenciasDe(x) {
  const ids = [...new Set((x.frases?.length ? x.frases.filter((f) => !f.quitada).flatMap((f) => f.citas || []) : x.fuentes.map((f) => f.n)).map((n) => x.fuentes.find((f) => f.n === n)?.doc_id).filter(Boolean))];
  return ids.length ? (await api(`/api/bibliografia?ids=${ids.join(',')}`)).referencias : [];
}

Object.assign(acciones, {
  'preg-nueva': () => { s.control?.abort(); s.turnos = []; cerrarFuente($('#lectura')); history.replaceState(null, '', '#preguntar'); pintar(); $('#form-preg').q.focus(); },
  'preg-todo': () => { limpiar(); alcance(); },
  'preg-fuente': (b) => abrirFuenteDe(...citada(b)),
  'preg-porque': (b) => { const e = b.closest('.frase'); const f = s.turnos[e.dataset.turno].frases[e.dataset.frase]; const c = $('.porque', b.closest('.panel')); c.innerHTML = `${veredicto(f)}${f.apoyo?.texto ? `<p class="pequeno">${t('Lo más cercano en la fuente:')} ${entreComillas(esc(f.apoyo.texto))}</p>` : ''}`; c.hidden = false; },
  'preg-copiar': async (b) => { const x = s.turnos[b.dataset.i]; if (b.dataset.forma === 'num') { await copiar(`${x.respuesta}\n\n${x.fuentes.map((f) => `[${f.n}] ${autoria(f)}. ${f.titulo}${f.pagina ? `, p. ${f.pagina}` : ''}`).join('\n')}`); return; } const refs = await referenciasDe(x); await copiar(`${enApa(x, refs)}\n\n${refs.map((r) => r.apa).join('\n')}`); },
  'preg-guardar': async (b) => { const x = s.turnos[b.dataset.i]; const refs = await referenciasDe(x); descargarTexto('respuesta.md', `# ${x.pregunta}\n\n${enApa(x, refs)}\n\n## ${t('Referencias')}\n\n${refs.map((r) => `- ${r.apa}`).join('\n')}\n`, 'text/markdown'); },
  'preg-borrar': async (b) => {
    const x = s.turnos[b.dataset.i];
    if (!(await confirmar(t('¿Borrar esta pregunta y su respuesta?'), t('Borrar')))) return;
    if (x.id) await api(`/api/preguntas/${x.id}`, { metodo: 'DELETE' });
    s.turnos.splice(Number(b.dataset.i), 1);
      pintar();
  },
  'preg-matriz': (b) => { sessionStorage.setItem('ragis.pregunta', s.turnos[b.dataset.i].entendida || s.turnos[b.dataset.i].pregunta); location.hash = '#matriz/nueva'; },
  'preg-modo': (b) => { s.modo = b.dataset.m; localStorage.setItem('ragis.modo', s.modo); alcance(); },
  'preg-plan': async (b) => {
    const x = s.turnos[b.dataset.i];
    let valor = planDe(x);
    for (;;) {
      const r = await pedir(t('El plan de búsqueda'), [{ nombre: 'plan', tipo: 'texto', filas: 6, etiqueta: t('Una pregunta por línea, cuatro como mucho. Cada una se busca por separado.'), valor, extra: 'required maxlength="4000"' }], t('Preguntar con este plan'));
      const plan = r?.plan.split('\n').map((p) => p.trim()).filter(Boolean);
      if (!plan?.length) return;
      if (plan.length <= 4) { enviar(x.pregunta, 'agente', plan); return; }
      valor = r.plan; // lo escrito no se pierde
      avisar(t('El plan puede tener cuatro partes como mucho.'), 'error');
    }
  },
  'preg-fondo': (b) => { const x = s.turnos[b.dataset.i]; aFondo(x.entendida || x.pregunta); },
  'preg-tabla': (b) => descargarTabla(s.turnos[b.dataset.i]),
  'preg-literal': (b) => { const x = s.turnos[b.dataset.i]; const a = x.detalle.articulos.find((y) => y.n === Number(b.dataset.n)); const f = a.frases[b.dataset.k]; mostrarFuente($('#lectura'), { ...x.fuentes.find((y) => y.n === a.n), doc_id: a.doc_id, titulo: a.titulo, pagina: f.pagina, pasaje_id: f.pasaje_id, apoyo: f.texto }); },
  'preg-historial': async (b) => {
    const antes = b.dataset.antes;
    if (!antes) { s.guardadas = []; abrir(`<div class="cuerpo">${ESQUELETO}</div>`); }
    const r = await api(`/api/preguntas${antes ? `?antes=${antes}` : ''}`);
    const h = s.guardadas = [...s.guardadas, ...r.preguntas];
    const hilos = h.filter((x) => x.id === x.hilo || !h.some((y) => y.id === x.hilo));
    const donde = antes ? $('dialog .lista-larga')?.scrollTop : 0;
    abrir(`<div class="cuerpo"><h2>${t('Preguntas anteriores')}</h2><ul class="lista lista-larga">${hilos.map((x) => { const n = h.filter((y) => y.hilo === x.hilo).length; return `<li><a href="#preguntar/${x.id}"><strong>${esc(x.pregunta)}</strong></a><div class="tenue pequeno">${dia(x.fecha)}${n > 1 ? ` · ${tn(n, 'pregunta', 'preguntas')}` : ''}</div></li>`; }).join('') || `<li>${vacio('preguntar', t('Aún no has preguntado nada'), t('Aquí quedarán tus preguntas con sus respuestas y sus citas, para volver a ellas.'))}</li>`}</ul>${r.hay_mas ? `<p><button class="btn" data-accion="preg-historial" data-antes="${h.at(-1).id}">${t('Ver más antiguas')}</button></p>` : ''}</div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
    if (donde) $('dialog .lista-larga').scrollTop = donde;
  },
});
