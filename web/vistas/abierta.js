// RAGIS · Preguntar a la literatura abierta: se ve y se acepta lo que se manda; la biblioteca y lo de fuera contestan por separado.
import { $, $$, api, autoria, aviso, avisar, cabecera, decir, dia, enlaceDoi, entreComillas, esc, externo, flujo, ico, IDIOMA, menu, num, puesto, repintar, t, tn, tServidor, vacio, irHasta } from '../js/base.js';
import { abrir, acciones, cerrar, confirmar, pedir } from '../js/dialogos.js';
import { anadir, BASES, paraServidor, retractada } from '../js/obra.js';

const s = { pregunta: '', plan: null, preparando: false, turno: null, control: null, ver: '', sel: new Set(), revisiones: [], bases: [], cuantos: 20, error: '' };
let pedido = 0;

const POSTURA = { apoya: ['ok', 'ok', 'Apoya'], no_apoya: ['error', 'cerrar', 'No apoya'], mixto: ['aviso', 'alerta', 'Resultados mixtos'], responde: ['ok', 'ok', 'Responde'], no_responde: ['', 'info', 'No responde a la pregunta'] };
const LEIDO = { resumen: 'Solo el resumen', texto_abierto: 'Partes de su texto abierto' };
const JUICIO = { contradice: 'La fuente dice otra cosa', no_consta: 'No consta en la fuente citada', cita_invalida: 'Cita un pasaje que no existe', sin_cita: 'Sin cita' };

export default async function abierta(v, arg) {
  v.innerHTML = cabecera(t('Preguntar a la literatura abierta'), t('Contesta tu biblioteca y, aparte, lo que dicen los estudios de las bases públicas.'), `<a class="btn" href="#preguntar">${ico('preguntar')}${t('Solo mi biblioteca')}</a><button class="btn" data-accion="abi-anteriores">${ico('reloj')}${t('Anteriores')}</button>`) + `
    <form id="form-abi" class="campo-grande" novalidate>${ico('preguntar')}<textarea name="q" rows="1" maxlength="2000" required aria-label="${t('Tu pregunta')}" placeholder="${t('Por ejemplo: ¿el ejercicio reduce las caídas en las personas mayores?')}"></textarea><button class="btn primario">${t('Ver qué se buscaría')}</button></form>
    <div id="abi-antes"></div><div id="abi-sale"></div>`;
  const f = $('#form-abi');
  f.q.value = s.pregunta;
  f.q.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); f.requestSubmit(); } });
  f.addEventListener('submit', (e) => { e.preventDefault(); if (!f.q.value.trim()) { f.q.reportValidity(); return; } if (s.control) return; Object.assign(s, { pregunta: f.q.value.trim(), plan: null, turno: null }); preparar(); });
  $('#abi-antes').addEventListener('change', cambio);
  $('#abi-antes').addEventListener('submit', (e) => { e.preventDefault(); preguntar(); });
  $('#abi-sale').addEventListener('change', (e) => { const n = Number(e.target.dataset.sel); if (n) { if (e.target.checked) s.sel.add(n); else s.sel.delete(n); pintarAcciones(); } });
  const [{ fuentes }, { revisiones }] = await Promise.all([api('/api/fuentes'), api('/api/revisiones').catch(() => ({ revisiones: [] }))]);
  Object.assign(s, { bases: fuentes, revisiones: revisiones.map((x) => x.revision) });
  if (/^\d+$/.test(arg || '') && !s.control) {
    if (s.turno?.id !== Number(arg)) {
      const x = await api(`/api/abierta/${arg}`);
      const h = x.pregunta_id ? (await api(`/api/preguntas/${x.pregunta_id}`).catch(() => null))?.preguntas.find((y) => y.id === x.pregunta_id) : null;
      Object.assign(s, { turno: { ...x, fase: '', biblioteca: h || (x.pregunta_id ? { error: 'Esa respuesta de tu biblioteca ya no está guardada.' } : null) }, plan: null, pregunta: x.pregunta, ver: '', sel: new Set() });
    }
    f.q.value = s.pregunta;
  } else if (arg && !s.control) { Object.assign(s, { pregunta: arg, plan: null, turno: null }); f.q.value = arg; preparar(); }
  pintar();
  if (!s.turno) f.q.focus();
}

// ------------------------------------------------------------------ antes de salir
const formulario = () => $('#form-sale');
function escrito() {
  const f = formulario();
  return { pregunta: s.pregunta, consulta: f.consulta.value.trim(), en: f.en.value.trim(), afirmacion: f.afirmacion?.value.trim() ?? s.plan.afirmacion, si_no: f.si_no.checked, fuentes: $$('[name=base]:checked', f).map((x) => x.value).join(','), paises: f.paises.value, cuantos: Number(f.cuantos.value) };
}
async function preparar(datos = { pregunta: s.pregunta }) {
  const mio = ++pedido;
  s.preparando = true;
  s.error = '';
  pintarAntes();
  try {
    const r = await api('/api/abierta/preparar', { datos });
    if (mio !== pedido) return;
    s.plan = { ...r, paises: datos.paises || '' };
    if (!datos.consulta) decir(r.cerrada ? tServidor(r.cerrada) : t('Mira lo que se mandaría antes de aceptarlo.'));
  } catch (e) { if (mio !== pedido) return; s.error = e.message; if (s.plan) Object.assign(s.plan, datos, { salen: [], fuentes: (datos.fuentes || '').split(',') }); }
  s.preparando = false;
  pintarAntes();
}
/** Lo que se ve es siempre lo que se manda: al cambiar algo se vuelve a calcular antes de poder aceptarlo. */
function cambio(e) {
  const f = formulario();
  if (!f || !s.plan) return;
  const d = escrito();
  if (['si_no', 'afirmacion', 'cuantos'].includes(e.target.name)) { Object.assign(s.plan, { si_no: d.si_no, afirmacion: d.afirmacion, cuantos: d.cuantos }); if (e.target.name === 'si_no') pintarAntes(); return; }
  if (!d.consulta || !d.fuentes) { s.error = d.consulta ? t('Elige al menos una base de datos.') : t('Escribe qué quieres buscar.'); Object.assign(s.plan, d, { salen: [], fuentes: d.fuentes.split(',') }); pintarAntes(); return; }
  preparar(d);
}
const sitio = (u) => { try { return new URL(u).host; } catch { return u; } };
/** Una base puede recibir varias peticiones (en los dos idiomas, o para las revistas de una región): van juntas y sin repetir. */
function porBase(salen) {
  const m = new Map();
  for (const x of salen) { if (!m.has(x.nombre)) m.set(x.nombre, { sitio: sitio(x.direccion), cadenas: new Set() }); m.get(x.nombre).cadenas.add(x.busca.join(' · ')); }
  return [...m];
}

function htmlAntes() {
  const p = s.plan;
  if (!p) return s.preparando ? `<div class="panel"><p class="tenue latiendo" role="status">${t('Buscando las palabras para preguntar en las bases…')}</p></div>` : s.error ? aviso(esc(s.error), 'error') : s.turno ? '' : `<div class="ejemplos"><h2>${t('Qué puedes esperar')}</h2><ul class="lista">
    <li>${t('Antes de que salga nada verás las palabras exactas que recibiría cada base. Las cambias o lo dejas.')}</li>
    <li>${t('De fuera se leen resúmenes y, si está abierto, partes del artículo. En cada estudio se dice cuál de los dos.')}</li>
    <li>${t('Si la pregunta es de sí o no, verás cuántos estudios apoyan el sí y cuántos no, con la lista detrás de cada número.')}</li>
    <li>${t('Queda guardado qué se buscó, dónde y cuándo, para contarlo en un artículo.')}</li></ul></div>`;
  if (p.cerrada) return `${aviso(esc(tServidor(p.cerrada)), 'info')}<p><button class="btn primario" data-accion="abi-solo">${t('Preguntar a mi biblioteca')}</button></p>`;
  const puestas = new Set(p.fuentes);
  const bases = s.bases.filter((b) => b.lista || puestas.has(b.id));
  return `<form id="form-sale" class="panel abi-antes" novalidate><h2>${t('Antes de salir')}</h2>
    <p class="tenue pequeno">${t('La pregunta no se manda a las bases: solo va lo de estas casillas.')}</p>
    <div class="abi-campos"><label class="campo">${t('Lo que se busca')}<input name="consulta" value="${esc(p.consulta)}" maxlength="500" required></label>
      <label class="campo">${t('En inglés (vacío: no se busca en inglés)')}<input name="en" value="${esc(p.en)}" maxlength="500" lang="en"></label></div>
    <label class="en-linea"><input type="checkbox" name="si_no" ${p.si_no ? 'checked' : ''}> ${t('Es una pregunta de sí o no: contar cuántos estudios apoyan el sí')}</label>
    ${p.si_no ? `<label class="campo">${t('Un «sí» significa que…')}<input name="afirmacion" value="${esc(p.afirmacion)}" maxlength="300"></label>` : ''}
    <fieldset class="abi-bases"><legend>${t('Dónde')}</legend>${bases.map((b) => `<label class="en-linea"><input type="checkbox" name="base" value="${esc(b.id)}" ${puestas.has(b.id) ? 'checked' : ''}> ${esc(tServidor(b.nombre))}</label>`).join('')}</fieldset>
    <div class="fila"><label class="en-linea">${t('País')} <select name="paises"><option value="">${t('Todos')}</option><option value="latam" ${p.paises === 'latam' ? 'selected' : ''}>${t('América Latina y el Caribe')}</option></select></label>
      <label class="en-linea">${t('Leer hasta')} <select name="cuantos">${[10, 20, 40].map((n) => `<option value="${n}" ${n === p.cuantos ? 'selected' : ''}>${tn(n, 'estudio', 'estudios')}</option>`).join('')}</select></label></div>
    ${s.error ? aviso(esc(s.error), 'error') : ''}
    <details class="abi-salen" open><summary>${t('Lo que se manda, base por base')}</summary>${s.preparando ? `<p class="tenue latiendo">${t('Calculando…')}</p>` : `<ul class="lista">${porBase(p.salen).map(([n, x]) => `<li><strong>${esc(tServidor(n))}</strong> <span class="tenue muy-pequeno">${esc(x.sitio)}</span>${[...x.cadenas].map((b) => `<code>${esc(b)}</code>`).join('')}</li>`).join('')}</ul>`}</details>
    ${notas(puestas)}
    <div class="fila"><button class="btn primario" ${s.preparando || s.error || !p.salen.length ? 'disabled' : ''}>${ico('mundo')}${t('Aceptar y buscar')}</button><button type="button" class="btn" data-accion="abi-solo">${t('Solo mi biblioteca')}</button></div></form>`;
}
/** Por qué camino se llega a las bases que no tienen una entrada propia. */
const notas = (puestas) => s.bases.filter((b) => puestas.has(b.id) && b.nota).map((b) => `<p class="tenue muy-pequeno"><strong>${esc(tServidor(b.nombre))}.</strong> ${esc(tServidor(b.nota))}</p>`).join('');
function pintarAntes() {
  const c = $('#abi-antes');
  if (!c) return;
  const donde = document.activeElement?.closest('#form-sale') ? document.activeElement : null;
  const [n, v] = [donde?.name, donde?.value];
  c.innerHTML = s.turno ? '' : htmlAntes();
  if (n) (n === 'base' ? $(`[name=base][value="${CSS.escape(v)}"]`, c) : $(`[name="${n}"]`, c))?.focus({ preventScroll: true });
}

// ------------------------------------------------------------------ preguntar
async function preguntar() {
  const p = s.plan;
  if (!p || s.preparando || s.error || s.control) return;
  const datos = p.cerrada ? { pregunta: s.pregunta } : { ...escrito(), acepta: true };
  const x = { pregunta: s.pregunta, fase: 'buscando', bases: [], estudios: [], frases: [], si_no: datos.si_no, consulta: datos.consulta, en: datos.en, biblioteca: null };
  Object.assign(s, { turno: x, ver: '', sel: new Set(), control: new AbortController() });
  pintar();
  irHasta($('#abi-sale'), 'start');
  try {
    await flujo('/api/abierta/flujo', datos, (ev, d) => {
      if (ev === 'biblioteca') x.biblioteca = d;
      else if (ev === 'cerrada') Object.assign(x, d);
      else if (ev === 'fuente') x.bases.push(d);
      else if (ev === 'encontrados') Object.assign(x, { estudios: d.estudios, si_no: d.si_no, cuantos: d, fase: 'leyendo', leidos: 0 });
      else if (ev === 'estudio') { x.estudios[d.n - 1] = d; x.leidos += 1; }
      else if (ev === 'redactando') x.fase = 'redactando';
      else if (ev === 'frase') x.fase = 'comprobando';
      else if (ev === 'fallo') Object.assign(x, { fallo: d.error, fase: '' });
      else if (ev === 'fin') Object.assign(x, d, { fase: '', biblioteca: x.biblioteca });
      else if (ev === 'error') throw new Error(tServidor(d.error));
      pintarSale();
    }, s.control.signal);
    decir(t('Lista'));
  } catch (e) { x.error = e.name === 'AbortError' ? t('Parada. Puedes volver a preguntar.') : e.message; }
  x.fase = '';
  s.control = null;
  if (x.id && location.hash.startsWith('#preguntar/abierta')) history.replaceState(null, '', `#preguntar/abierta/${x.id}`);
  pintar();
}

// ------------------------------------------------------------------ lo que contesta
const FASES = { buscando: 'Buscando en las bases…', leyendo: 'Leyendo cada estudio…', redactando: 'Redactando…', comprobando: 'Comprobando cada frase con su fuente…' };
function pintar() { pintarAntes(); pintarSale(); }
function pintarSale() {
  const c = $('#abi-sale');
  if (!c) return;
  const x = s.turno;
  repintar(c, !x ? '' : `<h2 class="pregunta-hecha">${esc(x.pregunta)}</h2>
    ${x.error ? aviso(esc(x.error), 'error') : ''}${s.control ? `<p><button class="btn mini" data-accion="abi-parar">${ico('parar')}${t('Parar')}</button></p>` : ''}
    <section class="panel" aria-labelledby="abi-t1"><h3 id="abi-t1">${ico('biblioteca')} ${t('En tu biblioteca')}</h3>${htmlBiblioteca(x)}</section>
    <section class="panel" aria-labelledby="abi-t2"><h3 id="abi-t2">${ico('mundo')} ${t('En la literatura abierta')}</h3>${htmlFuera(x)}</section>${x.estudios?.length ? htmlEstudios(x) : ''}`);
  pintarAcciones();
}
const conCitas = (texto, alPulsar) => esc(texto).replace(/\[([\d,\s]+)\]/g, (_, n) => n.split(',').map((y) => alPulsar(Number(y))).join(''));
const marca = (f) => (JUICIO[f.estado] ? ` <span class="estado aviso" title="${esc(tServidor(f.motivo || ''))}">${ico('alerta')}${t(JUICIO[f.estado])}</span>` : '');
const respuesta = (frases, alPulsar) => `<div class="respuesta">${frases.filter((f) => !f.quitada).map((f) => `<span class="frase">${conCitas(f.texto, alPulsar)}${marca(f)}</span>`).join(' ')}</div>`;

function htmlBiblioteca(x) {
  const b = x.biblioteca;
  if (!b) return x.fase ? `<p class="tenue latiendo" role="status">${t('Buscando en tus documentos…')}</p>` : `<p class="tenue">${t('No se llegó a preguntar.')}</p>`;
  if (b.error) return aviso(esc(tServidor(b.error)), 'info');
  const cita = (n) => { const f = (b.fuentes || []).find((y) => y.n === n); return f ? `<a class="cita" href="#documento/${f.doc_id}${f.pagina ? `/p${f.pagina}` : ''}" title="${esc(`${autoria(f)}${f.pagina ? `, p. ${f.pagina}` : ''}`)}">${n}</a>` : `[${n}]`; };
  return `${b.frases?.length ? respuesta(b.frases, cita) : `<div class="respuesta">${esc(b.respuesta || '')}</div>`}${b.id ? `<p class="pequeno"><a href="#preguntar/${b.id}">${t('Abrirla con sus pasajes')}</a></p>` : ''}`;
}

function htmlFuera(x) {
  if (x.cerrada) return aviso(esc(tServidor(x.cerrada)), 'info');
  if (x.fallo) return aviso(esc(tServidor(x.fallo)), 'error');
  const bases = x.bases.length ? `<ul class="abi-estados">${x.bases.map((b) => `<li class="muy-pequeno"><span class="estado ${b.estado === 'ok' ? 'ok' : 'aviso'}">${ico(b.estado === 'ok' ? 'ok' : 'alerta')}${esc(BASES[b.fuente]?.[1] || b.nombre)}</span> ${b.estado === 'ok' ? `<span class="tenue">${tn(b.total, 'resultado', 'resultados')}</span>` : esc(tServidor(b.mensaje || ''))}</li>`).join('')}</ul>` : '';
  if (x.fase) return `<p class="tenue latiendo" role="status">${t(FASES[x.fase])}${x.fase === 'leyendo' ? ` ${t('{n} de {m}', { n: x.leidos, m: x.estudios.length })}` : ''}</p>${bases}`;
  if (!x.estudios.length) return `${vacio('mundo', t('No apareció ningún estudio con resumen'), t('Prueba con menos palabras o con otras bases.'))}${bases}`;
  const cita = (n) => `<a class="cita" href="#abi-e${n}" data-accion="abi-ir" data-n="${n}" aria-label="${t('Ver el estudio {n}', { n })}">${n}</a>`;
  return `${x.frases?.some((f) => !f.quitada) ? respuesta(x.frases, cita) : `<p>${t('Ninguno de los estudios leídos responde a la pregunta.')}</p>`}
    <p class="tenue pequeno">${t('Sale de {r} y de {c} de textos abiertos. No es una revisión de la literatura: son los más parecidos a la pregunta.', { r: tn(x.cuantos?.resumen || 0, 'resumen', 'resúmenes'), c: tn(x.cuantos?.texto_abierto || 0, 'parte', 'partes') })}</p>
    ${htmlBalance(x)}${htmlComprobadas(x)}
    <details class="abi-metodo"><summary>${t('Cómo se buscó')}</summary><p class="pequeno">${t('Consulta:')} <code>${esc(x.consulta)}</code>${x.en ? ` <code lang="en">${esc(x.en)}</code>` : ''}</p>${bases}
      <p class="pequeno">${t('Quedaron {a} al unir los repetidos; {b} con resumen; se leyeron {c}.', { a: x.cuantos?.encontrados ?? 0, b: x.cuantos?.con_resumen ?? 0, c: x.cuantos?.leidos ?? 0 })}${x.creada ? ` ${dia(x.creada)}.` : ''} ${x.segundos ? `${num(x.segundos, 0)} s · ` : ''}${esc(x.modelo || '')}</p></details>`;
}

const GRUPOS = [['estudios', 'Estudios'], ['revisiones', 'Revisiones de estudios']];
function htmlBalance(x) {
  const b = x.balance;
  if (!b) return '';
  const boton = (g, p) => { const n = b[g][p].length; const k = `${g}.${p}`; return `<button type="button" ${puesto(s.ver === k, `abi-numero ${p}`)} data-accion="abi-ver" data-id="${k}" ${n ? '' : 'disabled'}><b>${n}</b> ${t({ apoya: 'apoyan', no_apoya: 'no apoyan', mixto: 'con resultados mixtos' }[p])}</button>`; };
  const filas = GRUPOS.filter(([g]) => b[g].total).map(([g, n]) => `<div class="abi-grupo"><strong>${t(n)}</strong> ${b[g].bastan ? ['apoya', 'no_apoya', 'mixto'].map((p) => boton(g, p)).join('') : `<span class="tenue pequeno">${t('Responden {n}: con menos de {m} no se cuentan.', { n: b[g].total, m: b.minimo })}</span>`}${b[g].bastan && b[g].preprints.length ? `<span class="tenue muy-pequeno">${tn(b[g].preprints.length, 'es un preprint', 'son preprints')}</span>` : ''}</div>`).join('');
  const fuera = [b.no_responden.length && tn(b.no_responden.length, 'no responde a la pregunta', 'no responden a la pregunta'), b.repetidos.length && tn(b.repetidos.length, 'repite otro estudio de la lista', 'repiten otro estudio de la lista'), b.retractados.length && tn(b.retractados.length, 'está retractado', 'están retractados')].filter(Boolean);
  return `<div class="abi-balance"><h4>${t('Cuántos apoyan que {x}', { x: entreComillas(esc(x.afirmacion)) })}</h4>${filas || `<p class="tenue pequeno">${t('Ninguno responde.')}</p>`}
    ${fuera.length ? `<p class="tenue pequeno">${t('No cuentan:')} ${fuera.join('; ')}.</p>` : ''}
    <p class="pequeno">${ico('info')} ${t('Contar estudios no es pesar la evidencia: no dice cuáles son mejores ni cuánto mide el efecto. La clasificación la hizo un modelo, que en nuestra prueba acertó unas 7 de cada 10: compruébala en la frase de cada uno.')}</p></div>`;
}

// ------------------------------------------------------------------ los estudios
const vistos = (x) => { const [g, p] = s.ver.split('.'); const n = p && new Set(x.balance?.[g]?.[p]); return n ? x.estudios.filter((e) => n.has(e.n)) : x.estudios; };
function htmlEstudios(x) {
  const v = vistos(x);
  return `<section aria-labelledby="abi-t3"><div class="fila abi-titulo"><h3 id="abi-t3" tabindex="-1">${s.ver ? t('{n} de {m} estudios', { n: v.length, m: x.estudios.length }) : tn(x.estudios.length, 'estudio', 'estudios')}</h3>${s.ver ? `<button class="btn mini" data-accion="abi-ver" data-id="">${t('Ver todos')}</button>` : ''}<span class="crece"></span><div id="abi-acciones" class="fila"></div></div>
    <ol class="lista panel abi-lista">${v.map((e) => htmlEstudio(e, x)).join('')}</ol></section>`;
}
function htmlEstudio(e, x) {
  const [c, i, n] = POSTURA[e.postura] || ['', 'reloj', x.fase ? 'Por leer' : 'Sin leer'];
  const no = `<span class="tenue">${t('no lo dice')}</span>`;
  return `<li id="abi-e${e.n}" tabindex="-1"><div class="fila"><input type="checkbox" data-sel="${e.n}" ${s.sel.has(e.n) ? 'checked' : ''} aria-label="${t('Elegir el estudio {n}', { n: e.n })}"><b>[${e.n}]</b> <strong class="crece ${e.retractado ? 'abi-tachado' : ''}">${e.doi ? externo(enlaceDoi(e.doi), esc(e.titulo)) : e.url ? externo(e.url, esc(e.titulo)) : esc(e.titulo)}</strong></div>
    <p class="tenue pequeno">${esc([autoria(e), e.revista].filter(Boolean).join(' · '))}</p>${retractada(e)}
    <div class="fila">${e.retractado ? '' : `<span class="estado ${c}">${ico(i)}${t(n)}</span>`}${e.postura && LEIDO[e.leido] ? `<span class="estado">${ico('doc')}${t(LEIDO[e.leido])}</span>` : ''}${e.revision ? `<span class="estado info">${t('Revisión de estudios')}</span>` : ''}${e.preprint ? `<span class="estado aviso">${t('Preprint: sin revisión por pares')}</span>` : ''}${e.igual_que ? `<span class="estado">${t('Mismo estudio que [{n}]: no se cuenta otra vez', { n: e.igual_que })}</span>` : ''}${e.en_biblioteca ? `<a class="estado ok" href="#documento/${e.en_biblioteca}">${t('En tu biblioteca')}</a>` : ''}</div>
    ${e.frase ? `<blockquote class="abi-frase">${esc(e.frase)}</blockquote>` : ''}
    ${htmlRevisar(e, x)}
    ${e.postura ? `<p class="pequeno">${t('Diseño:')} ${e.diseno ? t(e.diseno) : no} · ${t('Muestra:')} ${e.muestra ? esc(e.muestra) : no}</p>` : ''}
    ${e.resumen ? `<details><summary class="pequeno">${t('Leer el resumen')}</summary><p class="pequeno">${esc(e.resumen)}</p></details>` : ''}</li>`;
}
/** El modelo propone; la persona confirma o cambia, y se vuelve a contar. */
function htmlRevisar(e, x) {
  if (!x.id || x.fase || !e.postura || e.retractado) return '';
  const otras = (x.si_no ? ['apoya', 'no_apoya', 'mixto', 'no_responde'] : ['responde', 'no_responde']).filter((p) => p !== e.postura);
  const boton = (p, clase, texto) => `<button type="button" class="${clase}" data-accion="abi-revisar" data-id="${e.n}.${p}">${texto}</button>`;
  const cambiar = menu(t('Cambiar'), otras.map((p) => boton(p, 'opcion', `${ico(POSTURA[p][1])}${t(POSTURA[p][2])}`)).join(''), 'btn mini');
  if (!e.revisado) return `<div class="fila pequeno abi-revisar"><span class="tenue">${t('¿Es lo que dice el estudio?')}</span>${boton(e.postura, 'btn mini', `${ico('ok')}${t('Sí')}`)}${cambiar}</div>`;
  const dijo = e.postura_modelo !== e.postura ? ` ${t('El modelo dijo: {x}.', { x: t(POSTURA[e.postura_modelo]?.[2] || '') })}` : '';
  return `<div class="fila pequeno abi-revisar"><span class="estado ok">${ico('ok')}${t('Comprobado por ti')}</span><span class="tenue">${dijo}</span>${cambiar}${boton('', 'btn mini fantasma', t('Deshacer'))}</div>`;
}
/** Cuántas lleva comprobadas, y si la respuesta de arriba es de antes de sus cambios. */
function htmlComprobadas(x) {
  const v = x.estudios.filter((e) => e.postura && !e.retractado);
  const hechas = v.filter((e) => e.revisado);
  if (!x.id || !hechas.length) return '';
  return `<p class="pequeno" role="status">${t('Has comprobado {a} de {b}.', { a: hechas.length, b: v.length })}${hechas.some((e) => e.postura_modelo !== e.postura) ? ` ${t('El texto de la respuesta se escribió antes de tus cambios.')}` : ''}</p>`;
}
function pintarAcciones() {
  const c = $('#abi-acciones');
  const x = s.turno;
  if (!c || !x || x.fase) return;
  const n = s.sel.size;
  repintar(c, `<span class="tenue pequeno" role="status">${n ? tn(n, 'elegido', 'elegidos') : t('Elige estudios para guardarlos')}</span>
    <button class="btn mini" data-accion="abi-guardar" ${n ? '' : 'disabled'}>${ico('biblioteca')}${t('Guardar en la biblioteca')}</button>
    ${x.id ? `<button class="btn mini" data-accion="abi-matriz">${ico('tabla')}${t('A una matriz')}</button>` : ''}
    ${s.revisiones.length ? menu(`${ico('revision')}${t('A una revisión')}`, s.revisiones.map((r) => `<button class="opcion" data-accion="abi-revision" data-id="${r.id}">${esc(r.nombre)}</button>`).join(''), 'btn mini') : ''}
    ${x.id ? menu(`${ico('bajar')}${t('Exportar')}`, [['md', 'Markdown', 'La respuesta, el método y la lista'], ['csv', 'CSV', 'La lista de estudios']].map(([k, m, d]) => `<a class="opcion" href="/api/abierta/${x.id}/exportar?formato=${k}&idioma=${IDIOMA}" download>${ico('bajar')}<span>${m}<small>${t(d)}</small></span></a>`).join(''), 'btn mini') : ''}
    ${x.id ? `<button class="btn mini fantasma icono" data-accion="abi-borrar" aria-label="${t('Borrar')}">${ico('borrar')}</button>` : ''}`);
}
const elegidos = () => s.turno.estudios.filter((e) => s.sel.has(e.n));

Object.assign(acciones, {
  'abi-solo': () => { location.hash = `#preguntar/${encodeURIComponent(s.pregunta)}`; },
  'abi-parar': () => s.control?.abort(),
  'abi-ver': (b) => { s.ver = s.ver === b.dataset.id ? '' : b.dataset.id; pintarSale(); const h = $('#abi-t3'); if (s.ver) irHasta(h, 'start'); else h.focus({ preventScroll: true }); },
  'abi-ir': (b) => { const n = Number(b.dataset.n); if (!vistos(s.turno).some((e) => e.n === n)) { s.ver = ''; pintarSale(); } const e = $(`#abi-e${n}`); irHasta(e, 'center'); e?.focus({ preventScroll: true }); },
  'abi-revisar': async (b) => {
    const [n, postura] = b.dataset.id.split('.');
    const r = await api(`/api/abierta/${s.turno.id}/estudios/${n}`, { metodo: 'PUT', datos: { postura } });
    Object.assign(s.turno, { estudios: r.estudios, balance: r.balance });
    const [g, p] = s.ver.split('.');
    if (p && !r.balance?.[g]?.[p]?.length) s.ver = '';
    pintarSale();
    decir(t('Guardado. El recuento se ha rehecho.'));
    $(`#abi-e${n} .abi-revisar button`)?.focus({ preventScroll: true });
  },
  'abi-guardar': async () => { await anadir(elegidos(), false, pintarSale); pintarSale(); },
  'abi-revision': async (b) => {
    const v = s.sel.size ? elegidos() : s.turno.estudios;
    const r = await api(`/api/revisiones/${b.dataset.id}/importar-obras`, { datos: { obras: v.map((o) => ({ ...paraServidor(o), fuentes: o.fuentes })), estrategia_id: s.turno.estrategia_id } });
    avisar(t('{n} añadidas a la revisión, {d} repetidas.', { n: r.nuevos, d: r.duplicados }), 'ok');
  },
  'abi-matriz': async () => {
    const r = await pedir(t('Llevar a una matriz'), [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: s.turno.pregunta.slice(0, 120), requerido: true, ancho: true }], t('Crear la matriz'), { descripcion: s.sel.size ? t('Irán los estudios elegidos, y se guardarán en tu biblioteca.') : t('Irán los estudios que responden, y se guardarán en tu biblioteca.') });
    if (!r) return;
    const m = await api(`/api/abierta/${s.turno.id}/matriz`, { datos: { nombre: r.nombre, estudios: [...s.sel] } });
    location.hash = `#matriz/${m.matriz}`;
  },
  'abi-borrar': async () => {
    if (!(await confirmar(t('¿Borrar esta pregunta y su respuesta?'), t('Borrar')))) return;
    await api(`/api/abierta/${s.turno.id}`, { metodo: 'DELETE' });
    Object.assign(s, { turno: null, plan: null, pregunta: '' });
    history.replaceState(null, '', '#preguntar/abierta');
    $('#form-abi').q.value = '';
    pintar();
  },
  'abi-anteriores': async () => {
    const { abiertas } = await api('/api/abierta');
    abrir(`<div class="cuerpo"><h2>${t('Preguntas anteriores')}</h2><ul class="lista lista-larga">${abiertas.map((x) => `<li><a href="#preguntar/abierta/${x.id}" data-accion="abi-abrir"><strong>${esc(x.pregunta)}</strong></a><div class="tenue pequeno">${dia(x.creada)} · ${tn(x.estudios || 0, 'estudio', 'estudios')}</div></li>`).join('') || `<li>${vacio('preguntar', t('Aún no has preguntado a la literatura abierta.'))}</li>`}</ul></div>`);
  },
  'abi-abrir': (b) => { cerrar(); location.hash = b.getAttribute('href'); },
});
