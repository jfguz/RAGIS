// RAGIS · Riesgo de sesgo de los estudios incluidos en una revisión: un juicio por dominio, con lo que dice el artículo al lado,
// unas preguntas de ayuda y la tabla de semáforos con sus barras. RAGIS busca los pasajes y propone; el juicio es de la persona.
// Una segunda persona puede valorar por su cuenta, sin ver lo que puso la primera; después se comparan y se acuerda lo que no
// coincide.
import { $, $$, api, avisar, aviso, copiar, enDocumento, entero, esc, ESQUELETO, externo, ico, IDIOMA, menu, num, pct, PROYECTO, t, tn, vacio, irHasta, entreComillas, tramo } from '../js/base.js';
import { puedo, yo } from '../js/compartido.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';
import { como, dos, FIN, MODOS, quienResuelve } from './acuerdo.js';

// quien: la segunda persona que está valorando ('' es la primera); a: su acuerdo con la primera, si se está mirando
const s = { r: null, d: null, e: -1, i: 0, pasajes: [], cita: null, quien: '', a: null, puesto: false, como: '', arbitro: '' };
const JUICIOS = { bajo: ['+', 'Bajo'], dudas: ['−', 'Algunas dudas'], moderado: ['−', 'Moderado'], alto: ['×', 'Alto'], serio: ['×', 'Serio'], critico: ['!', 'Crítico'], incierto: ['?', 'Poco claro'], sin_info: ['?', 'Sin información'], '?': ['•', 'Valorada por otra persona'] };
const TAPADO = '?';
const TOTAL = -1;
const APLICA = 10;
const deQuien = () => (s.quien ? `?${new URLSearchParams({ revisor: s.quien })}` : '');
/** La casilla `i`: su nombre corto, el largo, qué mirar y con qué buscarlo. */
const casillaDe = (i) => {
  const ins = s.d.instrumento;
  if (i === TOTAL) return { sigla: '', nombre: 'Total', mirar: 'Sale del peor de sus dominios. Cámbialo si tienes una razón, y escríbela.' };
  return i >= APLICA ? { sigla: `A${i - APLICA + 1}`, ...ins.aplica[i - APLICA] } : { sigla: `D${i + 1}`, ...ins.dominios[i] };
};
const juicioDe = (x, i) => (i === TOTAL ? x.global : i >= APLICA ? x.aplica[i - APLICA] : x.juicios[i]);
const casillas = () => [...s.d.instrumento.dominios.map((_, i) => i), ...s.d.instrumento.aplica.map((_, i) => APLICA + i)];

/** `espera`: lo que incluyó otra persona aún no toca verlo. */
export default async function sesgo(c, revision, espera = false) {
  s.espera = espera;
  if (s.r?.id !== revision.id) Object.assign(s, { quien: '', a: null, como: '', arbitro: '' });
  s.r = revision;
  s.e = -1;
  await cargar();
  if (s.a) await comparar(s.a.revisor, c); else pintar(c);
}
const cargar = async () => { s.d = await api(`/api/revisiones/${s.r.id}/sesgo${deQuien()}`); };

function pintar(c = $('#rev-cuerpo')) {
  const { instrumento: ins, instrumentos, estudios } = s.d;
  if (!estudios.length) { c.innerHTML = vacio('escudo', t('Aún no hay estudios incluidos'), s.espera ? t('Cuando termines tu cribado verás aquí los estudios incluidos.') : t('Cuando incluyas estudios a texto completo, aquí valoras el riesgo de sesgo de cada uno.')); return; }
  if (!ins) {
    c.innerHTML = `<p>${t('¿Qué clase de estudios incluye tu revisión? El instrumento se puede cambiar después sin perder lo valorado.')}</p>
      <div class="rejilla dos">${instrumentos.map((i) => `<button class="panel opcion-grande" data-accion="ses-instrumento" data-id="${i.id}"><strong>${esc(t(i.nombre))}</strong><span class="tenue pequeno">${esc(t(i.para))}</span></button>`).join('')}</div>`;
    return;
  }
  const hechos = estudios.filter((x) => x.propuesto || x.global).length;
  const cols = casillas();
  c.innerHTML = `<div class="barra"><label class="fila pequeno">${t('Instrumento')} <select id="ses-ins">${instrumentos.map((i) => `<option value="${i.id}" ${i.id === ins.id ? 'selected' : ''}>${esc(t(i.nombre))}</option>`).join('')}</select></label>
      ${ins.enlace ? externo(ins.enlace, t('Su guía oficial'), 'pequeno') : `<span class="tenue pequeno">${esc(t(ins.para))}</span>`}<span class="crece"></span>
      ${s.quien ? '' : segundaPersona()}
      ${menu(`${ico('bajar')}${t('Descargar')}`, `<a class="opcion" href="${fig('svg')}" download>${ico('bajar')}<span>${t('La figura')}<small>SVG</small></span></a>${enDocumento(fig, 'tesis')}<a class="opcion" href="${fig('csv')}" download>${ico('bajar')}<span>${t('La tabla')}<small>${t('CSV, con las columnas de robvis')}</small></span></a>`, 'btn', 'derecha')}</div>
    ${ciego(estudios)}${s.quien ? `<div class="barra"><span>${t('Valora {n}, sin ver lo que puso la primera persona.', { n: `<strong>${esc(s.quien)}</strong>` })}</span><span class="crece"></span><button class="btn" data-accion="ses-comparar" data-quien="${esc(s.quien)}">${t('Terminar y comparar')}</button></div>` : ''}
    ${ins.por_resultado && !s.quien ? `<div class="espacio-abajo"><label class="ancho">${t('Resultado que se valora')}<input id="ses-resultado" value="${esc(s.d.resultado)}" maxlength="300" aria-describedby="ses-resultado-nota" placeholder="${t('Por ejemplo: dolor al terminar el tratamiento')}"></label><p class="tenue muy-pequeno" id="ses-resultado-nota">${t('El riesgo de sesgo es de un resultado, no del estudio entero: el mismo ensayo puede medir bien uno y mal otro.')}</p></div>` : ''}
    <div class="dos-paneles"><section class="panel-lista"><p class="tenue pequeno">${[t('{a} de {n} valorados del todo. Pulsa una casilla para juzgarla.', { a: hechos, n: tn(estudios.length, 'estudio', 'estudios') }), ...porMirar(estudios)].join(' ')}</p>
      <div class="tabla-caja"><table class="tabla semaforos"><thead><tr><th scope="col">${t('Estudio')}</th>${cols.map((i) => `<th scope="col"><abbr title="${esc(nombreDe(i))}">${casillaDe(i).sigla}</abbr></th>`).join('')}<th scope="col">${t('Total')}</th></tr></thead>
        <tbody>${estudios.map((x, e) => `<tr><th scope="row">${x.doc_id ? `<a href="#documento/${x.doc_id}" title="${esc(x.titulo)}">${esc(x.cita)}</a>` : `<span title="${esc(x.titulo)}">${esc(x.cita)}</span>`}</th>${cols.map((i) => casilla(e, i, juicioDe(x, i)?.juicio, nombreDe(i))).join('')}${casilla(e, TOTAL, x.global?.juicio || x.propuesto, t('Total'), !x.global && x.propuesto)}</tr>`).join('')}</tbody></table></div>
      <ul class="dominios pequeno">${cols.map((i) => `<li><b>${casillaDe(i).sigla}</b> ${esc(nombreDe(i))}</li>`).join('')}</ul>
      <p class="fila pequeno">${ins.juicios.map((j) => `<span class="fila"><i class="luz ${j}">${JUICIOS[j][0]}</i>${t(JUICIOS[j][1])}</span>`).join('')}</p>
      <div id="ses-juicio"></div></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  $('#ses-ins').addEventListener('change', (e) => elegir(e.target.value));
  $('#ses-resultado')?.addEventListener('change', async (e) => { s.d.resultado = e.target.value.trim(); await api(`/api/revisiones/${s.r.id}/sesgo`, { metodo: 'PUT', datos: { resultado: s.d.resultado } }); avisar(t('Guardado.'), 'ok'); });
  if (s.e >= 0) juicio();
}
/** Lo que conviene saber antes de dar la tabla por buena. */
function porMirar(estudios) {
  const callados = estudios.flatMap((x) => x.juicios).filter((j) => j && j.juicio !== TAPADO && !j.razon).length;
  const dudas = estudios.filter((x) => x.varias_dudas).length;
  return [
    s.d.otras && t('Otras publicaciones de estos mismos estudios, sin fila propia: {n}.', { n: entero(s.d.otras) }),
    callados && t('Juicios sin escribir por qué: {n}.', { n: entero(callados) }),
    dudas && t('Con algunas dudas en varios dominios, a la espera de que decidas el total: {n}.', { n: entero(dudas) }),
  ].filter(Boolean);
}
/** En un servidor de equipos: si va a ciegas, y quien lleva los ajustes puede abrirlo o volver a cerrarlo. */
function ciego(estudios) {
  if (!PROYECTO || s.quien) return '';
  const n = estudios.flatMap((x) => [...x.juicios, ...x.aplica, x.global]).filter((j) => j?.juicio === TAPADO).length;
  const boton = (nombre, cerrar) => (puedo('ajustes') ? ` <button class="btn mini fantasma" data-accion="rev-ciegas" data-que="sesgo" ${cerrar ? 'data-cerrar="1"' : ''}>${nombre}</button>` : '');
  if (s.d.a_ciegas) return n ? aviso(`${t('Se valora a ciegas: hay {n} de otra persona. Verás los de cada estudio cuando lo valores tú.', { n: tn(n, 'juicio', 'juicios') })}${boton(t('Abrir los juicios'))}`, 'info') : '';
  return puedo('ajustes') ? `<p class="tenue pequeno">${t('Cada persona ve lo que valoran las demás.')}${boton(t('Valorar a ciegas'), true)}</p>` : '';
}
const nombreDe = (i) => (i >= APLICA ? t('Aplicabilidad: {x}', { x: t(casillaDe(i).nombre).toLowerCase() }) : t(casillaDe(i).nombre));
const segundaPersona = () => menu(`${ico('capas')}${t('Segunda persona')}`, `${s.d.revisores.map((n) => `<button class="opcion" data-accion="ses-comparar" data-quien="${esc(n)}">${ico('tabla')}<span>${t('Comparar con {n}', { n: esc(n) })}</span></button>`).join('')}<button class="opcion" data-accion="ses-segunda">${ico('mas')}<span>${t('Valorar aquí')}<small>${t('Sin ver tus juicios')}</small></span></button>`, 'btn', 'derecha');
const fig = (f) => `/api/revisiones/${s.r.id}/sesgo/figura?formato=${f}&idioma=${IDIOMA}`;
const casilla = (e, i, j, nombre, propuesto) => `<td><button class="luz ${j === TAPADO ? 'tapada' : j || 'nada'} ${propuesto ? 'propuesta' : ''} ${s.e === e && s.i === i ? 'abierta' : ''}" data-accion="ses-abrir" data-e="${e}" data-i="${i}" aria-label="${esc(`${s.d.estudios[e].cita}, ${nombre}: ${j ? t(JUICIOS[j][1]) : t('sin valorar')}${propuesto ? ` (${t('propuesto')})` : ''}`)}">${j ? JUICIOS[j][0] : ''}</button></td>`;

async function elegir(id) {
  await api(`/api/revisiones/${s.r.id}/sesgo`, { metodo: 'PUT', datos: { instrumento: id } });
  await cargar();
  s.e = -1;
  pintar();
}

function preguntas(d, j) {
  if (!d.preguntas) return '';
  return `<fieldset class="ayudas"><legend>${t('Preguntas de ayuda')}</legend>${d.preguntas.map((p, k) => `<label class="ayuda"><span>${esc(t(p))}</span><select name="r${k}"><option value="">—</option>${s.d.respuestas.map((r) => `<option value="${r.id}" ${j.respuestas?.[k] === r.id ? 'selected' : ''}>${esc(t(r.nombre))}</option>`).join('')}</select></label>`).join('')}
    <p class="tenue muy-pequeno" id="ses-propuesta">${comoContestar()}</p></fieldset>`;
}
const esRob2 = () => s.d.instrumento.id === 'rob2';
const comoContestar = () => `${t('Son de RAGIS y no sustituyen a las de la guía oficial. «Sí» es siempre lo bueno.')}${esRob2() ? ` ${t('Contéstalas en orden: la propuesta sale en cuanto hay bastante, y las demás pueden quedar en blanco.')}` : ''}`;
const contestadas = (f) => [...f.querySelectorAll('.ayuda select')].map((x) => x.value);

async function proponer(f) {
  const v = contestadas(f);
  if (!v.some(Boolean)) return;
  const { juicio: j } = await api(`/api/sesgo/propuesta?${new URLSearchParams({ instrumento: s.d.instrumento.id, dominio: s.i, respuestas: v })}`);
  if (!f.isConnected || String(v) !== String(contestadas(f))) return;
  if (!j) {
    // al cambiar una respuesta puede faltar otra: lo que se había propuesto ya no vale
    $('#ses-propuesta').innerHTML = comoContestar();
    if (!s.puesto) f.querySelectorAll('[name="juicio"]').forEach((x) => { x.checked = false; });
    return;
  }
  $('#ses-propuesta').innerHTML = `${t('Con tus respuestas, RAGIS propone:')} <span class="fila en-linea"><i class="luz ${j}">${JUICIOS[j][0]}</i><strong>${t(JUICIOS[j][1])}</strong></span> ${esRob2() ? t('Es lo que sale del algoritmo de RoB 2: decide tú.') : t('Es una regla sencilla: decide tú.')}`;
  // lo que la persona ya eligió no se toca
  if (!s.puesto) f.juicio.value = j;
}

async function juicio() {
  const x = s.d.estudios[s.e];
  const total = s.i === TOTAL;
  const d = casillaDe(s.i);
  const j = juicioDe(x, s.i) || {};
  s.cita = j.cita ? { cita: j.cita, pagina: j.pagina } : null;
  s.puesto = Boolean(j.juicio);
  const c = $('#ses-juicio');
  if (j.juicio === TAPADO) {
    c.innerHTML = `<div class="panel"><p class="tenue pequeno">${esc(x.cita)}</p><h3>${esc(nombreDe(s.i))}</h3><p>${t('Ya la valoró otra persona. Valora el estudio por tu cuenta: después verás las dos y podrás compararlas.')}</p><button class="btn primario" data-accion="ses-segunda">${t('Valorar con mi cuenta')}</button></div>`;
    irHasta(c);
    return;
  }
  c.innerHTML = `<form class="panel" id="ses-form"><p class="tenue pequeno">${esc(x.cita)}</p><h3>${total ? '' : `${d.sigla}. `}${esc(nombreDe(s.i))}</h3><p>${esc(t(d.mirar))}</p>${total && x.varias_dudas ? aviso(t('Tiene algunas dudas en varios dominios. Si juntas quitan mucha confianza en el resultado, RoB 2 pide «alto»: decídelo tú y escribe por qué.'), 'info') : ''}${preguntas(d, j)}
    <div class="fila juicios" role="radiogroup" aria-label="${t('Riesgo de sesgo')}">${s.d.instrumento.juicios.map((k) => `<label class="btn"><input type="radio" name="juicio" value="${k}" ${k === (j.juicio || (total && x.propuesto)) ? 'checked' : ''}><i class="luz ${k}">${JUICIOS[k][0]}</i>${t(JUICIOS[k][1])}</label>`).join('')}</div>
    <label class="ancho">${t('Por qué')}<textarea name="razon" rows="2">${esc(j.razon || '')}</textarea></label><div id="ses-cita"></div>
    <div class="fila"><button class="btn primario" value="ok">${ico('ok')}${t('Guardar y seguir')}</button>${j.juicio ? `<button type="button" class="btn fantasma" data-accion="ses-quitar">${t('Quitar el juicio')}</button>` : ''}</div>
    ${total ? '' : `<h4 class="espacio-arriba">${t('Lo que dice el artículo')}</h4><div id="ses-pasajes">${x.doc_id ? ESQUELETO : `<p class="tenue">${t('Este estudio no está en tu biblioteca: añádelo con su PDF para buscar aquí los pasajes.')}</p>`}</div>`}</form>`;
  pintaCita();
  const f = $('#ses-form');
  f.addEventListener('submit', guardar);
  f.addEventListener('change', (ev) => { if (ev.target.name === 'juicio') s.puesto = true; else if (ev.target.closest('.ayuda')) proponer(f); });
  if (d.preguntas) proponer(f);
  irHasta(c);
  if (total || !x.doc_id) return;
  const aqui = `${s.e}/${s.i}`;
  const r = await pasajes(d.buscar, x.doc_id);
  if (aqui !== `${s.e}/${s.i}` || !$('#ses-pasajes')) return;
  s.pasajes = r.encontrados || [];
  $('#ses-pasajes').innerHTML = s.pasajes.length ? s.pasajes.map((p, i) => `<div class="pasaje-sesgo"><p class="pequeno">${p.pagina ? `<b>${t('p.')} ${p.pagina}</b> ` : ''}${esc(p.texto.length > 420 ? `${p.texto.slice(0, 420)}…` : p.texto)}</p><div class="fila"><button type="button" class="btn mini" data-accion="ses-ver" data-i="${i}">${ico('lupa-doc')}${t('Ver en el artículo')}</button><button type="button" class="btn mini fantasma" data-accion="ses-citar" data-i="${i}">${ico('cita')}${t('Usarlo de cita')}</button></div></div>`).join('')
    + `<p class="tenue muy-pequeno">${t('Son los pasajes que más se parecen a este asunto: puede haber otros. Si no aparece, míralo en el PDF antes de decir que falta.')}</p>` : `<p class="tenue">${t('No encontré pasajes sobre esto.')}</p>`;
}
/** Sin modelo se busca solo por palabras, y un pasaje tiene que llevarlas todas: si no hay ninguno, de una en una. */
async function pasajes(q, doc) {
  const buscar = (que, k) => api(`/api/buscar?${new URLSearchParams({ q: que, k, docs: doc })}`).catch(() => ({ encontrados: [] }));
  const r = await buscar(q, 5);
  if (r.encontrados?.length || r.modo !== 'palabras') return r;
  const veces = new Map();
  for (const x of await Promise.all(q.split(/\s+/).filter((p) => p.length > 3).map((p) => buscar(p, 4)))) for (const p of x.encontrados || []) veces.set(p.id, { p, n: (veces.get(p.id)?.n || 0) + 1 });
  return { encontrados: [...veces.values()].sort((a, b) => b.n - a.n).slice(0, 5).map((x) => x.p) };
}
const pintaCita = () => { const c = $('#ses-cita'); if (c) c.innerHTML = s.cita ? `<blockquote class="pequeno">${entreComillas(esc(s.cita.cita))}${s.cita.pagina ? ` (${t('p.')} ${s.cita.pagina})` : ''} <button type="button" class="btn mini fantasma" data-accion="ses-sin-cita">${t('Quitar la cita')}</button></blockquote>` : ''; };

async function poner(datos) {
  const x = s.d.estudios[s.e];
  await api(`/api/registros/${x.registro}/sesgo/${s.i}${deQuien()}`, { metodo: 'PUT', datos });
  await cargar();
}
async function guardar(ev) {
  ev.preventDefault();
  const f = ev.target;
  const juicioElegido = f.juicio.value;
  if (!juicioElegido) { avisar(t('Elige un juicio.'), 'error'); return; }
  try { await poner({ juicio: juicioElegido, razon: f.razon.value, cita: s.cita?.cita || '', pagina: s.cita?.pagina || null, respuestas: contestadas(f).some(Boolean) ? contestadas(f) : [] }); } catch (e) { avisar(e.message, 'error'); return; }
  // la siguiente casilla vacía: primero las de este estudio
  const cols = casillas();
  const orden = s.d.estudios.map((_, k) => (s.e + k) % s.d.estudios.length);
  const libre = orden.flatMap((e) => cols.map((i) => [e, i])).find(([e, i]) => !juicioDe(s.d.estudios[e], i));
  [s.e, s.i] = libre || [-1, 0];
  if (!libre) avisar(t('Todos los estudios están valorados.'), 'ok');
  pintar();
}

// ------------------------------------------------------------------ la segunda persona
async function comparar(quien, c = $('#rev-cuerpo')) {
  s.a = await api(`/api/revisiones/${s.r.id}/sesgo/acuerdo?${new URLSearchParams({ revisor: quien })}`);
  const { a } = s;
  const luz = (j) => `<span class="fila en-linea"><i class="luz ${j}">${JUICIOS[j][0]}</i>${t(JUICIOS[j][1])}</span>`;
  const uno = (d, k) => `<article class="resultado ${d.pactado ? 'decidido' : ''}"><h3>${esc(d.cita)}</h3><p class="tenue">${esc(nombreDe(d.dominio))}</p>
    <div class="rejilla dos">${[[t('Primera persona'), d.primera], [a.revisor, d.segunda]].map(([n, j]) => `<div><p class="pequeno"><b>${esc(n)}</b> ${luz(j.juicio)}</p>${j.razon ? `<p class="pequeno">${esc(j.razon)}</p>` : ''}${j.cita ? `<blockquote class="pequeno">${entreComillas(esc(j.cita))}${j.pagina ? ` (${t('p.')} ${j.pagina})` : ''}</blockquote>` : ''}</div>`).join('')}</div>
    <div class="pie-resultado">${d.pactado ? `<span class="pequeno fila">${t(FIN[d.como])} ${luz(d.pactado)}${d.quien ? ` · ${esc(d.quien)}` : ''}</span><button class="btn mini fantasma" data-accion="ses-pactar" data-k="${k}" data-j="">${t('Deshacer')}</button>` : s.d.instrumento.juicios.map((j) => `<button class="btn mini" data-accion="ses-pactar" data-k="${k}" data-j="${j}" aria-label="${esc(`${t('Acordar')}: ${t(JUICIOS[j][1])}`)}"><i class="luz ${j}">${JUICIOS[j][0]}</i>${t(JUICIOS[j][1])}</button>`).join('')}</div></article>`;
  c.innerHTML = `<div class="barra"><button class="btn" data-accion="ses-volver">${ico('atras')}${t('A la tabla')}</button><span class="crece"></span>${a.por_valorar ? `<button class="btn primario" data-accion="ses-seguir">${t('Seguir valorando ({n})', { n: entero(a.por_valorar) })}</button>` : ''}<button class="btn fantasma peligro" data-accion="ses-quitar-segunda">${ico('borrar')}${t('Quitar a {n}', { n: esc(a.revisor) })}</button></div>
    <div class="cifras-meta"><div class="panel"><span class="tenue pequeno">${t('Kappa de Cohen')}</span><strong>κ = ${a.kappa === null ? '—' : dos(a.kappa)}</strong><span>${a.li === null ? '' : `${t('IC 95 %')} ${tramo(dos(a.li), dos(a.ls))}`}</span></div>
      <div class="panel"><span class="tenue pequeno">${t('Coinciden')}</span><strong>${pct(a.ambas ? num((a.iguales / a.ambas) * 100, 0) : '—')}</strong><span>${t('{a} de {b} juicios', { a: entero(a.iguales), b: entero(a.ambas) })}</span></div>
      <div class="panel"><span class="tenue pequeno">${t('Desacuerdos')}</span><strong>${entero(a.desacuerdos.length)}</strong><span>${a.desacuerdos.length ? (a.sin_resolver ? t('{n} sin resolver', { n: a.sin_resolver }) : t('todos resueltos')) : ''}</span></div></div>
    ${a.ambas && !a.sin_resolver ? `<div class="panel espacio-arriba"><p class="tenue pequeno">${t('Para el método:')}</p><blockquote class="frase-fuente">${esc(frase())}</blockquote><button class="btn mini" data-accion="ses-copiar">${ico('copiar')}${t('Copiar')}</button></div>` : ''}
    ${a.resueltos.no_consta ? aviso(t('No consta quién resolvió {n}. Para decirlo en el método, pulsa «Deshacer» y acuérdalo otra vez.', { n: tn(a.resueltos.no_consta, 'desacuerdo', 'desacuerdos') }), 'info') : ''}
    ${s.como && a.sin_resolver ? `<p class="pequeno espacio-arriba">${t('Los resuelve')}: <strong>${t(MODOS[s.como])}${s.arbitro ? ` (${esc(s.arbitro)})` : ''}</strong> <button class="btn mini fantasma" data-accion="ses-como">${t('Cambiar')}</button></p>` : ''}
    ${a.desacuerdos.map(uno).join('') || (a.ambas ? '' : vacio('escudo', t('Aún no hay nada que comparar'), t('Hacen falta casillas que hayan valorado las dos personas.')))}`;
}
const frase = () => {
  const { a } = s;
  const v = { n: entero(a.ambas), p: num((a.iguales / a.ambas) * 100, 0), k: dos(a.kappa), a: dos(a.li), b: dos(a.ls) };
  const cuanto = a.kappa === null ? t('Dos personas valoraron el riesgo de sesgo por separado; de {n} juicios que hicieron las dos, coincidieron en el {p} %.', v)
    : a.li === null ? t('Dos personas valoraron el riesgo de sesgo por separado; de {n} juicios que hicieron las dos, coincidieron en el {p} % (κ = {k}).', v)
      : t('Dos personas valoraron el riesgo de sesgo por separado; de {n} juicios que hicieron las dos, coincidieron en el {p} % (κ = {k}, IC 95 % [{a}; {b}]).', v);
  return `${cuanto} ${como(a)}`;
};
async function valorarComo(quien) {
  Object.assign(s, { quien, a: null, e: -1 });
  await cargar();
  pintar();
}

Object.assign(acciones, {
  'ses-segunda': async () => { const n = PROYECTO ? yo.persona.nombre : (await pedir(t('Segunda persona'), [{ nombre: 'nombre', etiqueta: t('Su nombre o sus iniciales'), requerido: true }], t('Continuar'), { descripcion: t('Valora en este mismo ordenador. No verá lo que has puesto tú.') }))?.nombre; if (n) await valorarComo(n); },
  'ses-seguir': () => valorarComo(s.a.revisor),
  'ses-comparar': async (b) => { const { quien } = b.dataset; Object.assign(s, { quien: '', como: '', arbitro: '' }); await cargar(); await comparar(quien); },
  'ses-volver': () => valorarComo(''),
  'ses-copiar': () => copiar(frase()),
  'ses-quitar-segunda': async () => { if (!(await confirmar(t('¿Quitar los juicios de {n}?', { n: s.a.revisor }), t('Quitar'), t('Lo que ya se acordó se queda.')))) return; await api(`/api/revisiones/${s.r.id}/sesgo/segundo?${new URLSearchParams({ revisor: s.a.revisor })}`, { metodo: 'DELETE' }); await valorarComo(''); },
  'ses-pactar': async (b) => {
    const d = s.a.desacuerdos[b.dataset.k];
    const { j } = b.dataset;
    if (j && !s.como && !(await quienResuelve(s))) return;
    // con el juicio acordado van la razón y la cita de quien lo puso
    const suyo = [d.primera, d.segunda].find((x) => x.juicio === j) || { razon: [d.primera.razon, d.segunda.razon].filter(Boolean).join(' / ') };
    await api(`/api/registros/${d.registro}/sesgo/${d.dominio}/pactado`, { metodo: 'PUT', datos: j ? { ...suyo, juicio: j, como: s.como, quien: s.arbitro } : { juicio: '' } });
    await comparar(s.a.revisor);
  },
  'ses-como': async () => { if (await quienResuelve(s)) await comparar(s.a.revisor); },
  'ses-instrumento': (b) => elegir(b.dataset.id),
  'ses-abrir': (b) => { s.e = Number(b.dataset.e); s.i = Number(b.dataset.i); $$('.luz.abierta').forEach((x) => x.classList.remove('abierta')); b.classList.add('abierta'); juicio(); },
  'ses-ver': (b) => { const p = s.pasajes[b.dataset.i]; mostrarFuente($('#lectura'), { doc_id: p.doc_id, pasaje_id: p.id, pagina: p.pagina, seccion: p.seccion, texto: p.texto }); },
  'ses-citar': (b) => {
    const p = s.pasajes[b.dataset.i];
    // si se seleccionó un trozo, ese; si no, el principio del pasaje
    const elegido = String(getSelection()).trim();
    s.cita = { cita: elegido && p.texto.replace(/\s+/g, ' ').includes(elegido.replace(/\s+/g, ' ')) ? elegido : p.texto.split(/(?<=[.!?])\s/).slice(0, 2).join(' '), pagina: p.pagina };
    pintaCita();
  },
  'ses-sin-cita': () => { s.cita = null; pintaCita(); },
  'ses-quitar': async () => { await poner({ juicio: '' }); pintar(); },
});
