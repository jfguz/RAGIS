// RAGIS · el asistente: un icono a la derecha, en todas las pantallas. Contesta con la biblioteca y sus citas, enseña paso a paso cómo se
// hace algo, repasa lo que hay delante y, con permiso, pulsa o escribe. Lo que borra algo lo pulsa siempre la persona.
import { $, $$, api, autoria, avisar, entreComillas, esc, flujo, ico, IDIOMA, PROYECTO, repintar, t, tn, tServidor } from './base.js';
import { puedo } from './compartido.js';
import { acciones } from './dialogos.js';
import { conFicha } from './flotante.js';
import { EN_LADO } from './lado.js';
import { seleccion } from './seleccion.js';
import { boton, control, enDialogo, hacer, ir, observar, principal, pulsar, quieta, quitarMarca, senalar, titulo } from './asistente_mando.js';

const s = { charla: [], control: null, guias: null, sigue: null, todo: false, ver: 0 };
const estrecha = matchMedia('(max-width: 1100px)');
const caja = document.createElement('aside');
const icono = document.createElement('button');

// ------------------------------------------------------------------ sugerencias de cada pantalla: guías que se abren sin modelo
const DE = {
  inicio: 'anadir-pdf|preguntar', proyecto: 'etica|prerregistro', literatura: 'buscar-literatura|descubrir', abierta: 'abierta|matriz', revision: 'revision|segunda-persona', biblioteca: PROYECTO ? 'anadir-pdf|referencias' : 'anadir-pdf|zotero', documento: 'codificar|preguntar',
  preguntar: 'preguntar|matriz', matriz: 'matriz|contradicciones', mapa: 'mapa|huecos', analisis: 'datos|muestra', investigacion: 'plan|codificar', verificar: 'verificar|escribir', ajustes: 'modelo|navegador',
};
const aqui = () => location.hash.slice(1).split('/')[0] || 'inicio';
/** Solo lo que esta persona puede hacer aquí: en un servidor de equipos no hay carpetas ni Zotero de nadie, y hacen falta permisos. */
const aptas = (v) => v.filter((x) => (!x.hace_falta || puedo(x.hace_falta)) && !(PROYECTO ? x.id === 'zotero' : x.id === 'equipo'));
const guias = async () => { s.guias ||= aptas((await api(`/api/asistente/guias?idioma=${IDIOMA}`)).guias); return s.guias; };

/** El documento abierto, o los elegidos, si la pregunta va de ellos. */
function alcance() {
  const m = /^#documento\/(\d+)/.exec(location.hash);
  if (s.todo) return { ids: [], dice: t('En toda tu biblioteca') };
  if (m) return { ids: [Number(m[1])], dice: t('En el documento abierto') };
  if (seleccion.size) return { ids: [...seleccion], dice: `${t('En')} ${tn(seleccion.size, 'documento elegido', 'documentos elegidos')}` };
  return { ids: [], dice: t('En toda tu biblioteca') };
}

// ------------------------------------------------------------------ pintar
const VEREDICTO = { respalda: ['ok', 'ok', 'La fuente lo dice'], contradice: ['error', 'alerta', 'La fuente dice otra cosa'], no_consta: ['aviso', 'alerta', 'No consta en la fuente citada'], cita_invalida: ['aviso', 'alerta', 'Cita un pasaje que no existe'], sin_cita: ['', 'info', 'Sin cita'] };
const FASES = { plan: 'Buscando cada parte…', buscando: 'Buscando en tus documentos…', leyendo: 'Leyendo los pasajes…', redactando: 'Redactando…', comprobando: 'Comprobando cada frase con su fuente…' };
const CLASES = { contenido: 'Buscarlo en mis artículos', pantalla: 'Explicar lo que veo', revisar: 'Repasar mi trabajo', hazlo: 'Hacerlo en esta pantalla', programa: 'Mirar las guías de RAGIS' };
const NIVEL = { mal: ['error', 'alerta', 'Mal'], mirar: ['aviso', 'ojo', 'Para mirar'], bien: ['ok', 'ok', 'Bien'] };

const PINTA = {
  yo: (x) => `<p class="asis-yo">${esc(x.texto)}</p>`,
  texto: (x) => `<p>${esc(x.texto)}</p>${x.botones || ''}`,
  error: (x) => `<p class="error">${ico('alerta')} ${esc(x.texto)}</p>`,
  frases: (x) => `${x.frases.map((f) => `<p>${esc(f.texto || f)}</p>`).join('')}<p class="tenue muy-pequeno">${x.de?.length ? `${t('Sale de:')} ${esc(x.de.join('; '))}` : t('Explicación de la IA, comprobada con lo que hay en tu pantalla. No es una cita.')}</p>`,
  ficha: (x) => `<p><strong>${esc(x.ficha.titulo)}</strong></p>${(x.ficha.a_la_vista || []).map((y) => `<p class="asis-visto">${t('En tu pantalla:')} <strong>${esc(y)}</strong></p>`).join('')}<p>${esc(x.ficha.texto)}</p>${x.pie ? `<p class="tenue muy-pequeno">${esc(x.pie)}</p>` : ''}`,
  repaso: (x) => (x.puntos.length ? `<ul class="asis-puntos">${x.puntos.map((p) => { const [c, i, n] = NIVEL[p.nivel]; return `<li><span class="estado ${c}">${ico(i)}<span class="oculto-visual">${t(n)}: </span></span><span>${esc(p.texto)}${p.ir ? ` <a href="${esc(p.ir)}">${t('Ir')}</a>` : ''}${p.pulsa ? ` <button class="btn mini" data-accion="asis-senala" data-pulsa="${p.pulsa}">${t('Enséñame dónde')}</button>` : ''}</span></li>`; }).join('')}</ul><p class="tenue muy-pequeno">${t('Repaso con reglas fijas, sin IA. No juzga la calidad de los estudios.')}</p>` : `<p>${t('Aquí no hay nada que repasar todavía.')}</p>`),
  guias: (x) => `${x.aviso ? `<p class="aviso-texto">${ico('alerta')} ${esc(tServidor(x.aviso))}</p>` : ''}<p>${esc(x.texto)}</p><div class="asis-opciones">${x.guias.map((g) => `<button class="btn mini" data-accion="asis-guia" data-guia="${g.id}">${esc(g.titulo)}</button>`).join('')}</div>`,
  guia: htmlGuia,
  otras: (x) => `<p class="tenue pequeno">${t('¿No era esto?')}</p><div class="asis-opciones">${x.otras.map((o) => `<button class="btn mini" data-accion="asis-otra" data-clave="${esc(o.clave)}" data-pide="${esc(x.pide)}">${esc(o.nombre || t(CLASES[o.clave] || CLASES.contenido))}</button>`).join('')}</div>`,
  orden: htmlOrden,
  respuesta: htmlRespuesta,
};

function htmlGuia(x, i) {
  const viva = x === s.charla.filter((y) => y.tipo === 'guia').at(-1);
  return `<p><strong>${esc(x.guia.titulo)}</strong></p><ol class="asis-pasos">${x.guia.pasos.map((p, k) => {
    const este = viva && k === x.paso;
    const falta = p.ir && (p.pulsa ? !boton(p.pulsa) && location.hash !== p.ir : !location.hash.startsWith(p.ir));
    return `<li class="${k < x.paso ? 'hecho' : este ? 'este' : ''}" ${este ? 'aria-current="step"' : ''}>${esc(p.texto)}${este ? `<div class="fila">${falta ? `<button class="btn mini" data-accion="asis-lleva" data-i="${i}">${t('Llévame')}</button>` : ''}${p.pulsa && !falta ? `<button class="btn mini" data-accion="asis-senala" data-pulsa="${p.pulsa}">${t('Enséñame dónde')}</button><button class="btn mini" data-accion="asis-hazlo" data-i="${i}">${t('Hazlo por mí')}</button>` : ''}<button class="btn mini fantasma" data-accion="asis-paso" data-i="${i}">${k + 1 < x.guia.pasos.length ? t('Hecho: siguiente') : t('Terminado')}</button></div>` : ''}</li>`;
  }).join('')}</ol>${x.paso >= x.guia.pasos.length ? `<p class="estado ok">${ico('ok')}${t('Guía terminada.')}</p>` : ''}`;
}

function htmlOrden(x, i) {
  const o = x.orden;
  const que = o.tipo === 'campo' ? t('Escribir {x} en {n}', { x: entreComillas(o.texto), n: entreComillas(o.nombre) }) : o.tipo === 'lista' ? t('Elegir {x} en {n}', { x: entreComillas(o.texto), n: entreComillas(o.nombre) }) : t('Pulsar {n}', { n: entreComillas(o.nombre) });
  if (x.estado === 'hecha') return `<p>${ico('ok')} ${esc(que)}</p>`;
  if (x.estado === 'no') return `<p class="tenue"><s>${esc(que)}</s> · ${t('No lo he hecho.')}</p>`;
  return `<p>${t('Voy a hacer esto. ¿Te parece bien?')}</p><p><strong>${esc(que)}</strong></p><div class="fila"><button class="btn mini primario" data-accion="asis-si" data-i="${i}">${t('Hazlo')}</button><button class="btn mini" data-accion="asis-donde" data-i="${i}">${t('Enséñame dónde')}</button><button class="btn mini fantasma" data-accion="asis-no" data-i="${i}">${t('No')}</button></div>`;
}

function htmlRespuesta(x, i) {
  const d = x.turno;
  const citas = (texto, k) => esc(texto).replace(/\[([\d,\s]+)\]/g, (_, n) => n.split(',').map((y) => `<button class="cita" data-accion="asis-fuente" data-i="${i}" data-k="${k}" data-n="${y.trim()}" aria-label="${t('Ver la fuente {n}', { n: y.trim() })}">${y.trim()}</button>`).join(''));
  const cuerpo = d.frases?.length ? d.frases.map((f, k) => (f.quitada ? '' : `<span class="frase ${{ contradice: 'mal', no_consta: 'duda', cita_invalida: 'duda', sin_cita: 'sin-cita', sin_comprobar: 'pendiente' }[f.estado] || ''}">${citas(f.texto, k)}</span> `)).join('') : citas(d.texto || '', -1);
  const f = d.abierta && d.fuentes.find((y) => y.n === d.abierta.n);
  const frase = f && d.frases?.[d.abierta.k];
  const [c, ic, dice] = VEREDICTO[frase?.estado] || [];
  const apoyo = f && frase?.apoyo?.fuente === f.n ? frase.apoyo.texto : '';
  return `<div class="respuesta">${cuerpo}</div>${d.fase ? `<p class="tenue pequeno latiendo">${t(FASES[d.fase] || FASES.buscando)}</p>` : ''}
    ${f ? `<div class="asis-fuente">${dice ? `<span class="estado ${c}">${ico(ic)}${t(dice)}</span>` : ''}<p class="pequeno"><strong>[${f.n}]</strong> ${esc(autoria(f) || f.titulo)}${f.pagina ? `, ${t('p.')} ${f.pagina}` : ''}</p>${apoyo || f.texto ? `<blockquote>${esc(apoyo || `${f.texto.slice(0, 260)}…`)}</blockquote>` : ''}<a href="#documento/${f.doc_id}/z${f.pasaje_id}">${t('Ver la página')}</a></div>` : ''}
    ${d.id && !d.fase ? `<p class="tenue muy-pequeno">${esc(x.donde)} · <a href="#preguntar/${d.hilo || d.id}">${t('Abrir en Preguntar')}</a></p>` : ''}`;
}

conFicha('.cita[data-accion=asis-fuente]', (b) => {
  const { fuentes, frases, abierta } = s.charla[b.dataset.i]?.turno || {};
  const f = fuentes?.find((y) => y.n === Number(b.dataset.n));
  const frase = frases?.[b.dataset.k];
  return f && abierta?.n !== f.n && { ...f, apoyo: frase?.apoyo?.fuente === f.n ? frase.apoyo.texto : '', nota: VEREDICTO[frase?.estado], abrir: t('Ver la fuente') };
});

const cuerpo = (x, i) => PINTA[x.tipo](x, i);
function pintar(cual) {
  const c = $('#asis-charla');
  if (!c) return;
  const i = s.charla.indexOf(cual);
  const e = i >= 0 && $(`[data-turno="${i}"]`, c);
  if (e) repintar(e, cuerpo(cual, i));
  else c.innerHTML = s.charla.length ? s.charla.map((x, k) => `<div class="asis-turno ${x.tipo === 'yo' ? 'mia' : ''}" data-turno="${k}">${cuerpo(x, k)}</div>`).join('') : bienvenida();
  $('#asis-parar').hidden = !s.control;
  $('#asis-enviar').hidden = Boolean(s.control);
  if (!e || i === s.charla.length - 1) c.scrollTop = c.scrollHeight;
  sugerir();
}
const bienvenida = () => `<p>${puedo('ia') ? t('Pregúntame por tus artículos, pídeme que haga algo en esta pantalla o que te enseñe cómo se hace.') : t('En este proyecto no tienes el permiso de IA: puedo enseñarte cómo se hace algo y repasar lo que hay en la pantalla.')}</p><p class="tenue pequeno">${t('Antes de pulsar o escribir algo te pregunto. Lo que borra algo lo pulsas tú.')}</p>`;

async function sugerir() {
  const c = $('#asis-ideas');
  const v = ++s.ver;
  const suyas = (DE[aqui()] || DE.inicio).split('|');
  const g = await guias().catch(() => []);
  if (v !== s.ver || !c) return;
  const a = alcance();
  c.innerHTML = `<button class="btn mini" data-accion="asis-repasa">${ico('ok')}${t('Repasa esta pantalla')}</button><button class="btn mini" data-accion="asis-explica">${ico('info')}${t('¿Para qué sirve?')}</button>${s.charla.length ? '' : suyas.map((id) => g.find((x) => x.id === id)).filter(Boolean).map((x) => `<button class="btn mini" data-accion="asis-guia" data-guia="${x.id}">${esc(x.titulo)}</button>`).join('')}<button class="btn mini fantasma" data-accion="asis-guias">${t('Todas las guías')}</button>`;
  $('#asis-donde').innerHTML = `${esc(a.dice)}${a.ids.length || s.todo ? ` · <button class="enlace" data-accion="asis-alcance">${s.todo ? t('Solo en lo abierto o elegido') : t('Buscar en toda la biblioteca')}</button>` : ''}`;
}

function decir(x) { s.charla.push(x); pintar(); return x; }

// ------------------------------------------------------------------ atender
const compuesto = (m) => /(,| y | e | luego | después | and | then )/i.test(m);

async function atender(mensaje, clase = '', hechos = []) {
  if (s.control) return;
  const mio = new AbortController();
  s.control = mio;
  const espera = decir({ tipo: 'texto', texto: t('Un momento…') });
  const largo = setTimeout(() => { espera.texto = t('Leo lo que hay en la pantalla y compruebo cada frase antes de decírtela…'); pintar(espera); }, 2500);
  const quitar = () => { clearTimeout(largo); const i = s.charla.indexOf(espera); if (i >= 0) s.charla.splice(i, 1); };
  try {
    const visto = observar();
    const r = await api('/api/asistente', { datos: { mensaje, clase, idioma: IDIOMA, ruta: location.hash.slice(1), hechos, ...visto }, senal: mio.signal });
    quitar();
    // siguiendo un encargo, lo que queda es cerrar la ventana con su botón; y si no hay ventana, está hecho
    if (hechos.length && r.clase !== 'hazlo') {
      s.control = null;
      if (!rematar(principal(), mensaje, hechos)) decir({ tipo: 'texto', texto: t('Listo. Si falta algo, dímelo.') });
      return;
    }
    // si no estaba claro, primero lo que se entendió y debajo lo otro que podía ser
    await repartir(r, mensaje, hechos);
    if (r.otras?.length && !hechos.length) decir({ tipo: 'otras', otras: r.otras, pide: mensaje });
  } catch (e) {
    if (s.control !== mio) return; // se empezó otra charla
    quitar();
    s.charla.push(e.name === 'AbortError' ? { tipo: 'texto', texto: t('Parado.') } : { tipo: 'error', texto: e.message });
  }
  s.control = null;
  pintar();
}

async function repartir(r, mensaje, hechos) {
  if (r.clase === 'contenido') await responder(mensaje);
  else if (r.clase === 'revisar') await repasar();
  else if (r.clase === 'hazlo') await mandar(r.orden, mensaje, hechos);
  else if (r.ficha) decir({ tipo: 'ficha', ficha: r.ficha, pie: t('Texto fijo de RAGIS: no lo redacta la IA.') });
  else if (r.guia) decir({ tipo: 'guia', guia: r.guia, paso: 0 });
  else if (r.clase === 'sin_modelo') decir({ tipo: 'guias', aviso: r.aviso, texto: t('Sin el modelo no puedo contestar, pero estas guías pueden servirte:'), guias: aptas(r.guias) });
  else if (!r.frases?.length) decir({ tipo: 'texto', texto: r.clase === 'programa' ? t('Las guías de RAGIS no lo dicen, y no me lo invento. Prueba a decirlo de otra forma o mira «Todas las guías».') : t('No lo puedo explicar solo con lo que hay en la pantalla.') });
  else decir({ tipo: 'frases', frases: r.frases, de: [...new Set(r.frases.flatMap((f) => f.de || []))] });
}

/** Lo mismo que Preguntar en modo Agente: busca cada parte, cita y comprueba cada frase. */
async function responder(pregunta) {
  const a = alcance();
  const d = { texto: '', frases: null, fuentes: [], fase: 'buscando' };
  const x = decir({ tipo: 'respuesta', turno: d, donde: a.dice });
  try {
    await flujo('/api/preguntar/flujo', { pregunta, documentos: a.ids, sigue: s.sigue, modo: 'agente' }, (ev, y) => {
      if (ev === 'plan' || ev === 'parte') d.fase = 'plan';
      else if (ev === 'paso') Object.assign(d, { texto: '', frases: null });
      else if (ev === 'fuentes') Object.assign(d, y, { fase: 'leyendo' });
      else if (ev === 'texto') Object.assign(d, { texto: d.texto + y.t, fase: 'redactando' });
      else if (ev === 'reintento') d.texto = '';
      else if (ev === 'frases') Object.assign(d, { frases: y.frases, fase: 'comprobando' });
      else if (ev === 'frase') d.frases[y.i] = y.frase;
      else if (ev === 'fin') { Object.assign(d, y, { fase: '' }); s.sigue = y.id; } else if (ev === 'error') throw new Error(tServidor(y.error));
      pintar(x);
    }, s.control.signal);
  } finally { d.fase = ''; }
}

async function repasar() {
  const m = /^#analisis\/r\/(\d+)/.exec(location.hash);
  const r = await api(m ? `/api/datos/analisis/${m[1]}/repaso?idioma=${IDIOMA}` : `/api/asistente/repaso?ruta=${encodeURIComponent(location.hash.slice(1))}&idioma=${IDIOMA}`);
  if (r.que === 'todo' && aqui() !== 'inicio') decir({ tipo: 'texto', texto: t('Esta pantalla no tiene un repaso propio. Esto es lo pendiente en toda tu investigación:') });
  decir({ tipo: 'repaso', puntos: r.puntos });
}

/** Ir a un sitio, abrir una pestaña o un menú no cambia nada: se hace. Lo demás se pregunta, y lo que borra lo pulsa la persona. */
async function mandar(o, mensaje, hechos) {
  if (o.listo) { decir({ tipo: 'texto', texto: t('Listo.') }); return; }
  if (o.ir) {
    const n = o.nombre[IDIOMA === 'en' ? 1 : 0].split(':')[0];
    if (enDialogo()) { decir({ tipo: 'texto', texto: t('Hay una ventana abierta: ciérrala o termina antes, para no perder lo escrito.') }); return; }
    await ir(o.ir);
    decir({ tipo: 'texto', texto: t('Estás en {n}.', { n: entreComillas(n) }) });
    await seguir(mensaje, hechos, `${o.sigue ? '[camino] ' : ''}abrir la pantalla «${n}»`, Boolean(o.sigue));
    return;
  }
  if (o.falta_texto) { decir({ tipo: 'texto', texto: t('Dime qué escribo en {n}.', { n: entreComillas(o.nombre) }), espera: { o, mensaje, hechos } }); return; }
  if (o.cuidado) {
    decir({ tipo: 'texto', texto: t('Eso quita o borra algo, así que lo pulsas tú: es {n}. Te lo señalo.', { n: entreComillas(o.nombre) }) });
    ensenar(control(donde(o)?.n));
    return;
  }
  const x = { tipo: 'orden', orden: o, mensaje, hechos, estado: 'pide' };
  if (o.tipo === 'pestana' || o.tipo === 'enlace') { decir(x); await cumplir(x); } else decir(x);
}

/** Propone el botón que falta por pulsar. */
function rematar(b, mensaje, hechos) {
  if (!b || hechos.some((h) => h.endsWith(`«${b.nombre}»`))) return false;
  return Boolean(decir({ tipo: 'orden', orden: { control: b.n, tipo: 'boton', nombre: b.nombre, texto: '' }, mensaje, hechos, estado: 'pide' }));
}

const donde = (o) => observar().controles.find((c) => c.nombre === o.nombre && c.tipo === o.tipo);
/** Entre proponerlo y hacerlo la pantalla pudo cambiar: se busca otra vez por su nombre. */
async function cumplir(x) {
  const c = donde(x.orden);
  const antes = titulo();
  const dentro = enDialogo();
  // abrir un menú, o la ficha de lo que se quiere borrar, es solo el camino
  const camino = dentro || x.orden.sigue || control(c?.n)?.tagName === 'SUMMARY' || (x.orden.tipo === 'enlace' && /^(borra|elimina|quita|delete|remove)/i.test(x.mensaje));
  const si = c && await hacer({ ...x.orden, control: c.n });
  x.estado = si ? 'hecha' : 'no';
  pintar(x);
  if (!si) { decir({ tipo: 'texto', texto: t('Ya no está en la pantalla.') }); return; }
  if (titulo() !== antes) decir({ tipo: 'texto', texto: t('Ahora ves {n}.', { n: entreComillas(titulo()) }) });
  const hecho = `${camino ? '[camino] ' : ''}${x.orden.tipo === 'campo' || x.orden.tipo === 'lista' ? `poner «${x.orden.texto}» en` : 'pulsar'} «${x.orden.nombre}»`;
  if (x.orden.tipo === 'campo' && !enDialogo() && !compuesto(x.mensaje)) { rematar(principal(control(donde(x.orden)?.n)), x.mensaje, [...x.hechos, hecho]); return; }
  await seguir(x.mensaje, x.hechos, hecho, enDialogo() ? !dentro || x.hechos.length > 0 : camino && !dentro);
}
/** Un encargo de varios pasos, o que abrió una ventana por rellenar, sigue con lo que haya quedado: cada paso se vuelve a preguntar. */
async function seguir(mensaje, hechos, hecho, abrio = false) {
  if (!(compuesto(mensaje) || abrio) || hechos.length >= 5) return;
  s.control = null;
  await atender(mensaje, 'hazlo', [...hechos, hecho]);
}

function ensenar(e) {
  if (!e) { decir({ tipo: 'texto', texto: t('Ese botón no está ahora en la pantalla. Suele hacer falta abrir antes la matriz, la revisión o la tabla.') }); return; }
  if (estrecha.matches) abrir(false);
  senalar(e);
}

// ------------------------------------------------------------------ el panel
function abrir(si = caja.hidden) {
  caja.hidden = !si;
  icono.setAttribute('aria-expanded', String(si));
  document.documentElement.classList.toggle('con-asistente', si);
  if (si) { pintar(); $('#asis-q').focus({ preventScroll: true }); } else { quitarMarca(); if (caja.contains(document.activeElement) || document.activeElement === document.body) icono.focus(); }
}

function enviar() {
  const q = $('#asis-q');
  const m = q.value.trim();
  if (!m || s.control) return;
  q.value = '';
  const { espera } = s.charla.at(-1) || {};
  decir({ tipo: 'yo', texto: m });
  // se le había preguntado qué escribir: esto es la respuesta, y al decirlo ya da su permiso
  if (espera) { cumplir(decir({ tipo: 'orden', orden: { ...espera.o, texto: m, falta_texto: false }, mensaje: espera.mensaje, hechos: espera.hechos, estado: 'pide' })); return; }
  if (puedo('ia')) atender(m); else sinIa(m);
}
/** Sin el permiso de IA no se puede contestar, pero sí enseñar lo que más se parece a lo que pide. */
async function sinIa(m) {
  const todas = (await api(`/api/asistente/guias?${new URLSearchParams({ idioma: IDIOMA, pide: m })}`)).guias;
  const [v, x] = [aptas(todas).slice(0, 4), todas[0]];
  // lo que más se parece es algo que se hace con otro permiso: se dice cuál
  const porque = x?.hace_falta && x.hace_falta !== 'ia' && !puedo(x.hace_falta) ? t('Para «{g}» te falta el permiso «{p}»: pídeselo a quien lleva el proyecto.', { g: x.titulo, p: t(x.permiso) })
    : t('Para contestar con los artículos hace falta el permiso de IA: pídeselo a quien lleva el proyecto.');
  decir(v.length ? { tipo: 'guias', texto: `${porque} ${t('Estas guías se parecen a lo que pides:')}`, guias: v } : { tipo: 'texto', texto: `${porque} ${t('Lo que sí puedes hacer está en «Todas las guías».')}` });
}
async function todas() { decir({ tipo: 'guias', texto: t('Esto te lo enseño paso a paso:'), guias: await guias() }); }

Object.assign(acciones, {
  asistente: () => abrir(),
  'asis-cerrar': () => abrir(false),
  'asis-enviar': enviar,
  'asis-parar': () => s.control?.abort(),
  'asis-nueva': () => { s.control?.abort(); s.control = null; s.charla = []; s.sigue = null; pintar(); $('#asis-q').focus({ preventScroll: true }); },
  'asis-alcance': () => { s.todo = !s.todo; s.sigue = null; sugerir(); },
  'asis-guias': todas,
  'asis-guia': async (b) => { decir({ tipo: 'guia', guia: (await guias()).find((g) => g.id === b.dataset.guia), paso: 0 }); },
  'asis-repasa': async () => { decir({ tipo: 'yo', texto: t('Repasa esta pantalla') }); await repasar(); },
  'asis-explica': async () => { decir({ tipo: 'yo', texto: t('¿Para qué sirve esta pantalla?') }); decir({ tipo: 'ficha', ficha: await api(`/api/asistente/pantalla?ruta=${encodeURIComponent(location.hash.slice(1))}&idioma=${IDIOMA}`) }); },
  'asis-lleva': async (b) => { const x = s.charla[b.dataset.i]; await ir(x.guia.pasos[x.paso].ir); if (!x.guia.pasos[x.paso].pulsa) x.paso += 1; pintar(x); },
  'asis-senala': (b) => ensenar(boton(b.dataset.pulsa)),
  'asis-hazlo': async (b) => { const e = boton(s.charla[b.dataset.i].guia.pasos[s.charla[b.dataset.i].paso].pulsa); if (e) await pulsar(e); else ensenar(); },
  'asis-paso': (b) => { const x = s.charla[b.dataset.i]; x.paso += 1; pintar(x); },
  'asis-si': async (b) => { const x = s.charla[b.dataset.i]; if (x.estado !== 'pide') return; if (estrecha.matches) abrir(false); await cumplir(x); const u = s.charla.at(-1); if (estrecha.matches && (u.estado === 'pide' || u.espera)) abrir(true); },
  'asis-donde': (b) => ensenar(control(donde(s.charla[b.dataset.i].orden)?.n)),
  'asis-no': (b) => { const x = s.charla[b.dataset.i]; x.estado = 'no'; pintar(x); $('#asis-q').focus({ preventScroll: true }); },
  'asis-otra': (b) => { const x = s.charla.at(-1); if (s.control) return; if (x.tipo === 'otras') s.charla.pop(); atender(b.dataset.pide, b.dataset.clave); },
  'asis-fuente': (b) => { const x = s.charla[b.dataset.i]; const n = Number(b.dataset.n); x.turno.abierta = x.turno.abierta?.n === n ? null : { n, k: Number(b.dataset.k) }; pintar(x); },
});

if (!EN_LADO) {
  icono.id = 'asistente-boton';
  icono.type = 'button';
  icono.className = 'asistente-boton';
  icono.dataset.accion = 'asistente';
  icono.title = t('Asistente');
  icono.setAttribute('aria-label', t('Asistente'));
  icono.setAttribute('aria-expanded', 'false');
  icono.setAttribute('aria-controls', 'asistente');
  icono.innerHTML = ico('chispa');
  caja.id = 'asistente';
  caja.className = 'asistente';
  caja.setAttribute('aria-label', t('Asistente'));
  caja.hidden = true;
  caja.innerHTML = `<div class="asis-cabeza"><h2>${ico('chispa')}${t('Asistente')}</h2><button class="btn mini icono fantasma" data-accion="asis-nueva" aria-label="${t('Empezar otra charla')}" title="${t('Empezar otra charla')}">${ico('mas')}</button><button class="btn mini icono fantasma" data-accion="asis-cerrar" aria-label="${t('Cerrar el asistente')}">${ico('cerrar')}</button></div>
    <div id="asis-charla" class="asis-charla" role="log" tabindex="0" aria-label="${t('Charla con el asistente')}"></div>
    <div id="asis-ideas" class="asis-ideas"></div>
    <div class="asis-pie"><textarea id="asis-q" rows="2" maxlength="2000" aria-label="${t('Qué necesitas')}" placeholder="${t('Pregunta, pide o di qué quieres hacer…')}"></textarea><button class="btn primario icono" id="asis-enviar" data-accion="asis-enviar" aria-label="${t('Enviar')}">${ico('enviar')}</button><button class="btn icono" id="asis-parar" data-accion="asis-parar" aria-label="${t('Parar')}" hidden>${ico('parar')}</button></div>
    <p id="asis-donde" class="asis-donde tenue muy-pequeno"></p>`;
  $('.armazon').append(caja);
  document.body.append(icono);
  $('#asis-q').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); enviar(); } });
  caja.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); abrir(false); } });
  // una ventana abierta deja fuera de alcance todo lo demás: el asistente entra en ella y vuelve a salir al cerrarla
  const d = $('#dialogo');
  const mudar = () => {
    const sitio = d.open ? d : $('.armazon');
    if (caja.parentElement === sitio) return;
    const foco = caja.contains(document.activeElement);
    sitio.append(caja);
    (d.open ? d : document.body).append(icono);
    if (foco) $('#asis-q').focus({ preventScroll: true });
  };
  new MutationObserver(mudar).observe(d, { attributes: true, attributeFilter: ['open'], childList: true });
  // si la persona hace por su cuenta el paso que toca, la guía avanza
  document.addEventListener('click', (e) => {
    const b = e.target.closest('[data-accion]');
    const x = s.charla.filter((y) => y.tipo === 'guia').at(-1);
    if (!b || !x || caja.contains(b) || x.guia.pasos[x.paso]?.pulsa !== b.dataset.accion) return;
    x.paso += 1;
    quieta().then(() => pintar(x));
  }, true);
  addEventListener('hashchange', () => { if (!caja.hidden) quieta().then(() => { s.charla.filter((x) => x.tipo === 'guia').slice(-1).forEach(pintar); sugerir(); }); });
  addEventListener('error', (e) => { if (/asistente/.test(e.filename || '')) avisar(e.message, 'error'); });
}
