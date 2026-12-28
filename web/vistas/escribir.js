// RAGIS · Verificar → Mientras escribes: el borrador frase a frase, con lo que la biblioteca dice de cada una.
import { $, $$, api, avisar, aviso, enlaceDoi, esc, externo, ico, recuerdo, t, tn, tServidor, irHasta, entreComillas } from '../js/base.js';
import { botonTesis } from '../js/codigos.js';
import { adondeVa } from '../js/compartido.js';
import { acciones, seguir } from '../js/dialogos.js';
import { conFicha } from '../js/flotante.js';
import { mostrarFuente } from '../js/fuente.js';
import { anadir } from '../js/obra.js';
import { entrarEn, salirDe } from '../js/teclado.js';
import { lasQueNo, peor } from './cuentas.js';
import { matiz } from './matiz.js';

const RUTA = recuerdo('escribir.ruta');
const s = { modo: 'texto', texto: '', ruta: localStorage.getItem(RUTA) || '', apartado: null, frases: [], apartados: [], archivo: '', guardado: 0, desde: 0, elegida: '', tarea: null, claves: new Set(), propuestas: new Map(), refs: new Map(), turno: 0, reloj: 0 };

/** Cómo está cada frase: [color, icono, nombre, qué hacer]. */
const ESTADOS = {
  cuenta: ['aviso', 'balanza', 'Una cuenta no sale como está escrita', 'Se volvió a calcular con las cifras de la propia frase.'],
  referencia: ['aviso', 'alerta', 'La cita no encaja con su referencia', ''],
  contraria: ['error', 'alerta', 'Algún artículo dice lo contrario', 'Léelo: puede que haya que matizar la frase o explicar por qué difieren.'],
  dudosa: ['aviso', 'alerta', 'La obra que citas no parece decir eso', 'Compara la frase con la fuente. Si lo dice en otra parte, márcalo.'],
  sin_respaldo: ['aviso', 'alerta', 'Nada en tu biblioteca la respalda', 'Puede que falte la fuente o que sea una idea tuya.'],
  sin_citar: ['info', 'info', 'Tienes un respaldo que no citas', 'Estos artículos de tu biblioteca dicen lo mismo.'],
  sin_texto: ['', 'info', 'Cita una obra que no se puede leer aquí', 'No está en tu biblioteca o solo tienes la referencia.'],
  citada: ['ok', 'ok', 'La obra que citas lo dice', ''],
  mia: ['ok', 'ok', 'Es una idea tuya', 'Dilo así en el texto, para que no parezca un dato sin fuente.'],
  pendiente: ['', 'reloj', 'Sin mirar todavía', ''],
};
// en vez de un documento, lo que la persona ya miró de la propia frase
const CUENTA = -1;
const CITA = -2;
const POR_REVISAR = ['cuenta', 'referencia', 'contraria', 'dudosa', 'sin_respaldo', 'sin_citar'];

/** Lo encontrado, ya con lo que la persona decidió de cada artículo. */
function repartir(f) {
  const d = f.decisiones || {};
  const m = f.guardada?.mirada;
  if (!m) return { respaldos: [], contrarios: [], dudosas: [], cercanas: [] };
  const suyas = [...(m.cercanas || []), ...(m.dudosas || [])].filter((x) => d[x.doc_id] === 'si').map((x) => ({ ...x, citada: f.citas.some((c) => c.doc_id === x.doc_id) }));
  const queda = (v) => (v || []).filter((x) => !d[x.doc_id]);
  return { respaldos: [...(m.respaldos || []).filter((x) => d[x.doc_id] !== 'no'), ...suyas], contrarios: (m.contrarios || []).filter((x) => d[x.doc_id] !== 'no'), dudosas: queda(m.dudosas), cercanas: queda(m.cercanas) };
}
const cuentasDe = (f) => (f.decisiones?.[CUENTA] ? [] : f.cuentas || []);
/** Lo que falla de sus citas: [cuál, por qué, detalle]. */
function citasMal(f) {
  if (f.decisiones?.[CITA]) return [];
  return (f.citas || []).flatMap((c) => {
    if (c.falta === 'sin_lista') return [[c.cita, t('No está en tu lista de referencias.'), '']];
    if (c.falta === 'otro_anio') return [[c.cita, t('En tu lista esa autoría tiene otro año:'), c.otra]];
    if (c.falta === 'anio_distinto') return [[c.cita, t('En tu biblioteca esa obra es de {a}: mira cuál de los dos años está bien.', { a: c.otra }), '']];
    const r = s.refs.get(c.referencia);
    if (r && (r.retractada || /^(no_existe|discrepante)$/.test(r.estado))) return [[c.cita, r.estado === 'no_existe' ? t('Crossref y DataCite no la conocen: comprueba que existe.') : tServidor(r.nota), c.referencia]];
    return [];
  });
}
function estadoDe(f) {
  // que la fuente diga lo contrario pesa más que un año o una cuenta: es lo que se enseña primero
  if (f.decisiones?.[0] !== 'mia' && f.guardada?.completa && repartir(f).contrarios.length) return 'contraria';
  if (cuentasDe(f).length) return 'cuenta';
  if (citasMal(f).length) return 'referencia';
  if (f.clase !== 'afirmacion') return '';
  if (f.decisiones?.[0] === 'mia') return 'mia';
  if (!f.guardada?.completa) return 'pendiente';
  const r = repartir(f);
  if (r.dudosas.length) return 'dudosa';
  if (r.respaldos.some((x) => x.citada)) return 'citada';
  if (f.citas.length) return 'sin_texto';
  return r.respaldos.length ? 'sin_citar' : 'sin_respaldo';
}

export default function escribir(c) {
  const archivo = s.modo === 'archivo';
  c.innerHTML = `<form id="form-escribir" class="panel" ${archivo && s.archivo ? 'hidden' : ''}><h2>${t('Mientras escribes')}</h2>
      <p class="tenue">${t('RAGIS lee tu texto frase a frase y te dice qué artículo de tu biblioteca apoya cada una, cuál dice lo contrario y cuáles no tienen apoyo. No cambia tu texto ni escribe por ti.')}</p>
      <div class="segmentado" role="group" aria-label="${t('De dónde leer')}"><button type="button" data-accion="esc-modo" data-m="texto" aria-pressed="${!archivo}" class="${archivo ? '' : 'activo'}">${t('Pegar un párrafo')}</button><button type="button" data-accion="esc-modo" data-m="archivo" aria-pressed="${archivo}" class="${archivo ? 'activo' : ''}">${t('Seguir un archivo')}</button></div>
      ${archivo ? `<div class="formulario espacio-arriba"><label class="ancho">${t('Dónde está el archivo')}<input name="ruta" required autocomplete="off" spellcheck="false" value="${esc(s.ruta)}" placeholder="/Users/…/Capítulo 2.docx"><small class="tenue">${t('Word, OpenDocument, Markdown, Quarto, LaTeX o texto. En el Finder, elige el archivo y pulsa ⌥⌘C para copiar su ruta. Cada vez que lo guardes, RAGIS vuelve a leer lo que haya cambiado.')}</small></label></div>`
    : `<div class="formulario espacio-arriba"><label class="ancho">${t('Tu texto')}<textarea name="texto" rows="6" required placeholder="${t('El riego por goteo reduce el consumo de agua del viñedo.')}">${esc(s.texto)}</textarea></label></div>`}
      <div class="barra espacio-arriba"><button class="btn primario">${ico('escudo')}${archivo ? t('Seguir este archivo') : t('Mirar')}</button><span class="tenue pequeno">${t('Con un modelo en tu equipo, unos 20 segundos por frase. Las que ya miró no se repiten.')} <span id="esc-va"></span></span></div></form>
    <div id="esc-estado" class="espacio-arriba" aria-live="polite"></div>
    <div class="dos-paneles"><section class="panel-lista" id="esc-texto"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Lo que se sabe de la frase')}" hidden></aside></div>`;
  $('#form-escribir').addEventListener('submit', (e) => { e.preventDefault(); empezar(e.target); });
  adondeVa().then((va) => $('#esc-va')?.insertAdjacentHTML('beforeend', va)).catch(() => {});
  $('#form-escribir textarea')?.addEventListener('input', (e) => {
    s.texto = e.target.value;
    if (!s.frases.length) return;
    clearTimeout(s.reloj);
    s.reloj = setTimeout(() => leer().catch(() => {}), 1800);
  });
  $('#esc-texto').addEventListener('keydown', (e) => { if ((e.key === 'Enter' || e.key === ' ') && e.target.matches('.viva')) { e.preventDefault(); elegir(e.target.dataset.clave); } });
  if (s.frases.length) { pintar(); bucle(); }
}
export const salir = () => { s.turno += 1; clearTimeout(s.reloj); };

async function empezar(f) {
  const b = $('.btn.primario', f);
  b.disabled = true;
  Object.assign(s, { apartado: null, claves: new Set(), elegida: '' });
  if (s.modo === 'archivo') { s.ruta = f.ruta.value.trim(); localStorage.setItem(RUTA, s.ruta); } else s.texto = f.texto.value;
  try { await leer(); } catch (e) { $('#esc-estado').innerHTML = aviso(esc(tServidor(e.message)), 'error'); } finally { b.disabled = false; }
}

const datos = (extra) => ({ ...(s.modo === 'archivo' ? { ruta: s.ruta } : { texto: s.texto }), ...extra });

/** Lee el borrador. De un archivo con apartados solo se mira uno: el que se eligió o el que acaba de cambiar. */
async function leer(cambio = false) {
  const turno = ++s.turno;
  let r;
  if (s.modo === 'archivo') {
    const todo = await api('/api/escribir', { datos: datos({ sin_mirar: true }) });
    if (turno !== s.turno) return;
    s.apartado = cualApartado(todo, cambio);
    s.claves = new Set(todo.frases.map((x) => x.clave).filter(Boolean));
    r = await api('/api/escribir', { datos: datos({ apartado: s.apartado }) });
  } else r = await api('/api/escribir', { datos: datos({}) });
  if (turno !== s.turno) return;
  Object.assign(s, { frases: r.frases, apartados: r.apartados, archivo: r.archivo, guardado: r.guardado, desde: r.desde, tarea: r.tarea ? { estado: 'en curso', mensaje: '' } : null });
  $('#form-escribir').hidden = Boolean(s.archivo);
  pintar();
  bucle();
}
function cualApartado(todo, cambio) {
  const nuevas = new Map();
  if (cambio) todo.frases.forEach((f) => { if (f.clave && !s.claves.has(f.clave)) nuevas.set(f.apartado, (nuevas.get(f.apartado) || 0) + 1); });
  const [mas] = [...nuevas].sort((a, b) => b[1] - a[1])[0] || [];
  if (mas !== undefined) return mas;
  // el mismo de antes, aunque ahora esté en otro sitio
  const titulo = s.apartados.find((a) => a.n === s.apartado)?.titulo;
  const igual = todo.apartados.filter((a) => a.titulo === titulo).sort((a, b) => Math.abs(a.n - s.apartado) - Math.abs(b.n - s.apartado))[0];
  return (s.apartado !== null && igual ? igual : todo.apartados.find((a) => a.afirmaciones) || todo.apartados[0])?.n ?? 0;
}

/** Pide lo que se haya mirado desde la última vez y, si se sigue un archivo, si se ha guardado. */
async function bucle() {
  const turno = s.turno;
  while (turno === s.turno && $('#esc-texto')) {
    const trabajando = s.tarea?.estado === 'en curso';
    if (!trabajando && s.modo !== 'archivo') return;
    await new Promise((r) => { setTimeout(r, trabajando ? 1500 : 3000); });
    if (turno !== s.turno || !$('#esc-texto')) return;
    let r;
    try { r = await api(`/api/escribir/nuevas?desde=${s.desde}`); } catch { continue; }
    if (turno !== s.turno) return;
    for (const g of r.nuevas) {
      s.desde = Math.max(s.desde, g.id);
      s.frases.filter((f) => f.clave === g.clave).forEach((f) => { f.guardada = g; });
    }
    s.tarea = r.tarea;
    if (r.nuevas.length) pintar(); else barra();
    if (s.modo === 'archivo' && r.guardado && r.guardado !== s.guardado) { try { await leer(true); return; } catch { /* a medio guardar: se intenta otra vez */ } }
  }
}

function barra() {
  const c = $('#esc-estado');
  if (!c) return;
  const v = s.frases.map(estadoDe).filter(Boolean);
  const n = (k) => v.filter((x) => x === k).length;
  const quedan = v.filter((x) => POR_REVISAR.includes(x)).length;
  const enCurso = s.tarea?.estado === 'en curso';
  const hechas = v.length - n('pendiente');
  const lista = s.apartados.filter((a) => a.afirmaciones || a.n === s.apartado);
  c.innerHTML = `<div class="barra">${s.modo === 'archivo' ? `<strong>${ico('doc')}${esc(s.archivo)}</strong>${lista.length > 1 ? `<label class="en-linea">${t('Apartado')} <select id="esc-apartado">${lista.map((a) => `<option value="${a.n}" ${a.n === s.apartado ? 'selected' : ''}>${esc(a.titulo || t('Principio'))} (${a.afirmaciones})</option>`).join('')}</select></label>` : ''}<span class="crece"></span><button class="btn mini fantasma" data-accion="esc-dejar">${ico('parar')}${t('Dejar de seguirlo')}</button>` : ''}</div>
    ${v.length ? `<div class="fila espacio-arriba">${Object.keys(ESTADOS).filter(n).map((k) => `<span class="estado ${ESTADOS[k][0]}" title="${t(ESTADOS[k][2])}">${ico(ESTADOS[k][1])}${n(k)} ${t(CORTOS[k])}</span>`).join('')}${quedan ? `<button class="btn mini" data-accion="esc-siguiente">${ico('flecha')}${t('Siguiente por revisar')}</button>` : ''}</div>` : aviso(t('Aquí no hay ninguna frase que afirme algo comprobable en otros estudios.'), 'info')}
    ${fuera().length ? `<p class="fila pequeno"><button class="btn mini" data-accion="esc-existen" ${s.buscandoRefs ? 'disabled' : ''}>${ico('mundo')}${s.buscandoRefs ? t('Comprobando…') : t('Comprobar que existen {n}', { n: tn(fuera().length, 'referencia', 'referencias') })}</button><span class="tenue">${t('No están en tu biblioteca. Se consultan en Crossref y DataCite.')}</span></p>` : ''}
    ${enCurso && v.length ? `<progress max="${v.length}" value="${hechas}" aria-label="${t('Frases miradas')}"></progress>` : ''}${s.tarea?.estado === 'error' ? aviso(esc(tServidor(s.tarea.mensaje)), 'error') : ''}`;
  $('#esc-apartado')?.addEventListener('change', (e) => { s.apartado = Number(e.target.value); s.elegida = ''; leer().catch((x) => avisar(tServidor(x.message), 'error')); });
}
const CORTOS = { cuenta: 'con cuentas que no salen', referencia: 'con una cita que no encaja', contraria: 'con algo en contra', dudosa: 'con una cita dudosa', sin_respaldo: 'sin respaldo', sin_citar: 'con respaldo sin citar', sin_texto: 'con cita que no se puede leer', citada: 'bien citadas', mia: 'ideas tuyas', pendiente: 'sin mirar' };

/** Las referencias del texto que no están en la biblioteca y aún no se han comprobado. */
const fuera = () => [...new Set(s.frases.flatMap((f) => (f.citas || []).map((c) => c.referencia)))].filter((x) => x && !s.refs.has(x));

function pintar() {
  barra();
  const c = $('#esc-texto');
  const foco = document.activeElement?.dataset?.clave;
  const grupos = [];
  s.frases.forEach((f) => { if (grupos.at(-1)?.[0].parrafo !== f.parrafo) grupos.push([]); grupos.at(-1).push(f); });
  c.innerHTML = s.frases.length ? `<div class="panel borrador-vivo">${grupos.map((g) => (g[0].clase === 'titulo' ? `<h3>${esc(g[0].texto)}</h3>` : `<p>${g.map(una).join(' ')}</p>`)).join('')}</div>` : '';
  if (foco) $$('.viva', c).find((x) => x.dataset.clave === foco)?.focus({ preventScroll: true });
  if (s.elegida && !$('#lectura').hidden && $('#esc-detalle')) detalle();
}
function una(f) {
  const e = estadoDe(f);
  if (!e) return `<span class="tenue">${esc(f.texto)}</span>`;
  const [, icono, nombre] = ESTADOS[e];
  const color = colorDe(f, e);
  const buscando = e === 'pendiente' && s.tarea?.estado === 'en curso';
  return `<span class="viva v-${color || 'neutra'} ${buscando ? 'buscandose' : ''}" role="button" tabindex="0" data-accion="esc-frase" data-clave="${f.clave}" aria-pressed="${f.clave === s.elegida}" title="${t(nombre)}">${esc(f.texto)}<span class="senal">${ico(icono)}<span class="oculto-visual">${t(nombre)}</span></span></span>`;
}

conFicha('.viva', (e) => {
  const f = s.frases.find((x) => x.clave === e.dataset.clave);
  if (!f) return null;
  const { contrarios, dudosas, respaldos } = repartir(f);
  const x = [...contrarios, ...dudosas, ...respaldos.filter((y) => y.citada), ...respaldos].find((y) => y.apoyo);
  const [, icono, nombre] = ESTADOS[estadoDe(f)] || [];
  return x && { quien: x.cita, titulo: x.titulo, doc_id: x.doc_id, pagina: x.pagina, apoyo: x.apoyo, nota: nombre && [colorDe(f, estadoDe(f)), icono, nombre], abrir: t('Ver lo que se sabe de la frase') };
});
const colorDe = (f, e) => (e === 'cuenta' ? peor(cuentasDe(f))[0] : ESTADOS[e][0]);

function elegir(clave) {
  s.elegida = clave;
  $$('.viva').forEach((x) => x.setAttribute('aria-pressed', x.dataset.clave === clave));
  detalle();
  if (clave && $('#lectura')) entrarEn($('#lectura'), $('#lectura').ragisCerrar);
}
const actual = () => s.frases.find((f) => f.clave === s.elegida);

function detalle() {
  const f = actual();
  const caja = $('#lectura');
  if (!f || !caja) return;
  const e = estadoDe(f);
  const r = repartir(f);
  const [, icono, nombre, que] = ESTADOS[e];
  const color = colorDe(f, e);
  const visto = (n) => `<button class="btn mini fantasma" data-accion="esc-decidir" data-doc="${n}" data-d="si">${ico('ok')}${t('Ya lo miré: está bien')}</button>`;
  const alto = $('#esc-detalle') ? caja.scrollTop : 0;
  Object.assign(caja, { hidden: false, ragisVisor: null, ragisCerrar: () => { salirDe(caja); caja.hidden = true; caja.innerHTML = ''; delete caja.dataset.doc; caja.parentElement.classList.remove('con-lectura'); s.elegida = ''; $$('.viva').forEach((x) => x.setAttribute('aria-pressed', 'false')); } });
  delete caja.dataset.doc;
  caja.parentElement.classList.add('con-lectura');
  const grupo = (titulo, v, clase, k) => (v.length ? `<h3>${t(titulo)}</h3>${v.map((x) => fuente(x, clase, k, f)).join('')}` : '');
  caja.innerHTML = `<div class="cuerpo-panel" id="esc-detalle"><div class="fila"><span class="estado ${color}">${ico(icono)}${t(nombre)}</span><span class="crece"></span><button class="btn mini icono fantasma" data-accion="fuente-cerrar" aria-label="${t('Cerrar el panel')}">${ico('cerrar')}</button></div>
    <p class="texto">${esc(f.texto)}</p>${que ? `<p class="tenue pequeno">${t(que)}</p>` : ''}
    ${grupo('Dice lo contrario', r.contrarios, 'contrarios')}${cuentasDe(f).length ? `${lasQueNo(cuentasDe(f))}${visto(CUENTA)}` : ''}${citasMal(f).length ? `${e === 'referencia' ? '' : `<h3>${t(ESTADOS.referencia[2])}</h3>`}<ul class="lista">${citasMal(f).map(([c, por, mas]) => `<li><strong>${esc(c)}</strong><div class="pequeno">${esc(por)}</div>${mas ? `<div class="tenue pequeno">${esc(mas)}</div>` : ''}</li>`).join('')}</ul>${visto(CITA)}` : ''}${f.citas.filter((x) => x.falta === 'ficha_mal').map((x) => `<p class="pequeno">${t('Tu cita está bien. La que tiene mal el año es la ficha de tu biblioteca, que dice {a}.', { a: esc(x.otra) })} <a href="#documento/${x.doc_id}">${t('Corregir la ficha')}</a></p>`).join('')}
    ${r.dudosas.length ? `<h3>${t('Lo que citas y no parece decirlo')}</h3>${r.dudosas.map((x) => fuente(x, 'dudosas')).join('')}` : ''}${grupo('La respaldan', r.respaldos, 'respaldos')}
    ${/^(sin_respaldo|contraria|dudosa|sin_texto|sin_citar|mia)$/.test(e) ? `<div class="barra espacio-arriba">${e === 'mia' ? '' : `<button class="btn mini ${e === 'sin_respaldo' ? 'primario' : ''}" data-accion="esc-proponer">${ico('mundo')}${t('Buscar artículos que lo digan')}</button>`}<button class="btn mini" data-accion="esc-decidir" data-doc="0" data-d="${e === 'mia' ? '' : 'mia'}">${e === 'mia' ? t('No, necesita una fuente') : t('Es una idea mía')}</button></div><p class="tenue muy-pequeno">${t('A las bases solo se envían las palabras de búsqueda, no tu frase.')}</p>` : ''}
    <div id="esc-propuestas" aria-live="polite">${propuestas(s.propuestas.get(f.clave))}</div>
    ${r.cercanas.length ? `<details ${r.respaldos.length ? '' : 'open'}><summary>${e === 'pendiente' ? t('Lo más cercano, sin leer todavía') : t('Tratan de lo mismo, pero no dicen eso')} (${r.cercanas.length})</summary>${r.cercanas.map((x) => fuente(x, 'cercanas')).join('')}</details>` : ''}</div>`;
  caja.scrollTop = alto;
}

const donde = (x) => (x.pagina ? `, ${t('p.')} ${x.pagina}` : '');
function fuente(x, clase) {
  const decidir = clase === 'respaldos' || clase === 'contrarios' ? [['no', 'No dice eso']] : [['si', 'Sí lo dice'], ['no', 'No sirve']];
  const d = actual()?.decisiones?.[x.doc_id];
  return `<div class="evidencia"><strong class="pequeno">${esc(x.cita)}</strong>${x.titulo ? ` <span class="tenue pequeno">${esc(x.titulo)}</span>` : ''}${x.citada ? ` <span class="estado">${t('ya la citas')}</span>` : ''}${x.idea ? `<p class="pequeno">${ico('chispa')} ${esc(x.idea[1])}</p>` : ''}${x.apoyo ? `<blockquote class="frase-fuente">${esc(x.apoyo)}</blockquote>` : ''}
    ${x.motivo ? `<p class="tenue pequeno">${esc(tServidor(x.motivo))}</p>` : ''}${x.segunda_mano ? `<p class="pequeno aviso-texto">${ico('info')} ${t('Lo cuenta citando a otros: busca el estudio original y cítalo.')}</p>` : ''}${d === 'si' ? `<p class="pequeno">${ico('ok')} ${t('Lo comprobaste tú.')}</p>` : ''}
    <div class="fila"><button class="btn mini" data-accion="esc-ver" data-doc="${x.doc_id}" data-clase="${clase}">${ico('doc')}${t('Ver')}${x.pagina ? ` · ${t('p.')} ${x.pagina}` : ''}</button><button class="btn mini" data-accion="copiar" data-texto="(${esc(x.cita)}${donde(x)})">${ico('copiar')}${t('Cita')}</button>${x.doi ? externo(enlaceDoi(x.doi), 'DOI', 'btn mini fantasma') : ''}${clase === 'respaldos' ? (x.idea ? botonTesis('idea', x.idea[0], 'btn mini fantasma') : botonTesis('documento', x.doc_id, 'btn mini fantasma')) : ''}
      ${d === 'si' ? `<button class="btn mini fantasma" data-accion="esc-decidir" data-doc="${x.doc_id}" data-d="">${t('Deshacer')}</button>` : decidir.map(([k, n]) => `<button class="btn mini fantasma" data-accion="esc-decidir" data-doc="${x.doc_id}" data-d="${k}">${t(n)}</button>`).join('')}</div>${clase === 'dudosas' || clase === 'contrarios' ? matiz({ frase: actual()?.texto || '', doc: x.doc_id, apoyo: x.apoyo, cita: x.cita }) : ''}</div>`;
}

function propuestas(p) {
  if (!p) return '';
  if (p.error) return aviso(esc(tServidor(p.error)), 'error');
  if (!p.obras) return `<div class="buscando">${ico('mundo', 'grande')}<p>${esc(tServidor(p.mensaje || t('Buscando…')))}</p><progress aria-label="${t('Avance')}" max="100" value="${p.progreso || 0}"></progress></div>`;
  const de = (k) => p.obras.map((o, i) => [o, i]).filter(([o]) => (k ? o.veredicto === k : !/^(respalda|contradice)$/.test(o.veredicto)));
  const obra = ([o, i]) => `<div class="evidencia"><strong class="pequeno">${esc(o.titulo)}</strong><div class="tenue pequeno">${esc([o.autores.split(';').slice(0, 3).join(';'), o.anio, o.revista].filter(Boolean).join(' · '))}</div>${o.apoyo ? `<blockquote class="frase-fuente">${esc(o.apoyo)}</blockquote>` : ''}${o.motivo && o.veredicto !== 'respalda' ? `<p class="tenue pequeno">${esc(tServidor(o.motivo))}</p>` : ''}
    <div class="fila">${o.en_biblioteca ? `<a class="btn mini" href="#documento/${o.en_biblioteca}">${ico('ok')}${t('En tu biblioteca')}</a>` : `<button class="btn mini" data-accion="esc-anadir" data-i="${i}">${ico('mas')}${t('Añadir a mi biblioteca')}</button>`}${o.doi ? externo(enlaceDoi(o.doi), 'DOI', 'btn mini fantasma') : o.url ? externo(o.url, t('Abrir'), 'btn mini fantasma') : ''}</div></div>`;
  const bloque = (titulo, v, cerrado) => (!v.length ? '' : cerrado ? `<details ${de('respalda').length ? '' : 'open'}><summary>${titulo} (${v.length})</summary>${v.map(obra).join('')}</details>` : `<h3>${titulo}</h3>${v.map(obra).join('')}`);
  return `<div class="propuestas-bases"><p class="tenue muy-pequeno">${t('Buscado: {q}. {n} artículos nuevos con resumen; se leyeron los {m} más cercanos.', { q: esc(p.busquedas.map(entreComillas).join(', ')), n: p.vistas, m: p.obras.length })}</p>
    ${de('respalda').length ? '' : `<p>${t('Ningún resumen dice exactamente eso.')}</p>`}${bloque(t('Su resumen lo dice'), de('respalda'))}${de('respalda').length ? `<p class="tenue pequeno">${t('Solo se ha leído el resumen: léelo entero antes de citarlo.')}</p>` : ''}${bloque(t('Su resumen dice lo contrario'), de('contradice'))}${bloque(t('Del mismo tema, sin decirlo exactamente'), de(''), true)}</div>`;
}

Object.assign(acciones, {
  'esc-modo': (b) => { s.modo = b.dataset.m; Object.assign(s, { archivo: '', frases: [], apartados: [], apartado: null, elegida: '', turno: s.turno + 1 }); escribir($('#ver-cuerpo')); },
  'esc-frase': (b) => elegir(b.dataset.clave),
  'esc-siguiente': () => {
    const i = s.frases.findIndex((f) => f.clave === s.elegida);
    const f = [...s.frases.slice(i + 1), ...s.frases.slice(0, i + 1)].find((x) => POR_REVISAR.includes(estadoDe(x)));
    if (!f) return;
    elegir(f.clave);
    irHasta($$('.viva').find((x) => x.dataset.clave === f.clave), 'center');
  },
  'esc-ver': (b) => {
    const f = actual();
    const x = repartir(f)[b.dataset.clase].find((y) => y.doc_id === Number(b.dataset.doc));
    mostrarFuente($('#lectura'), { doc_id: x.doc_id, pagina: x.pagina, apoyo: x.apoyo }, { encima: `<p class="pequeno"><button class="btn mini fantasma" data-accion="esc-frase" data-clave="${f.clave}">${ico('atras')}${t('Volver a la frase')}</button> ${esc(f.texto)}</p>` });
  },
  'esc-decidir': async (b) => {
    const f = actual();
    const { doc, d } = b.dataset;
    try { await api('/api/escribir/decision', { metodo: 'PUT', datos: { huella: f.clave, frase: f.texto, doc_id: Number(doc), decision: d } }); } catch (e) { avisar(e.message, 'error'); return; }
    s.frases.filter((x) => x.clave === f.clave).forEach((x) => { x.decisiones = { ...x.decisiones, [doc]: d }; if (!d) delete x.decisiones[doc]; });
    pintar();
  },
  'esc-existen': async () => {
    const v = fuera().slice(0, 80);
    s.buscandoRefs = true;
    barra();
    try { const { referencias } = await api('/api/escribir/referencias', { datos: { textos: v } }); v.forEach((x, i) => s.refs.set(x, referencias[i])); } catch (e) { avisar(tServidor(e.message), 'error'); }
    s.buscandoRefs = false;
    pintar();
    const mal = v.filter((x) => { const r = s.refs.get(x); return r && (r.retractada || /^(no_existe|discrepante)$/.test(r.estado)); }).length;
    if (s.refs.has(v[0])) avisar(mal ? t('{n} con algo que mirar.', { n: tn(mal, 'referencia', 'referencias') }) : t('Comprobadas: no se vio ningún problema en las que tienen DOI.'), mal ? 'aviso' : 'ok');
  },
  'esc-proponer': async () => {
    const f = actual();
    const poner = (p) => { s.propuestas.set(f.clave, p); if (s.elegida === f.clave && $('#esc-propuestas')) $('#esc-propuestas').innerHTML = propuestas(p); };
    poner({});
    try {
      const { tarea } = await api('/api/escribir/proponer', { datos: { frase: f.texto } });
      seguir(tarea, (x) => poner(x.resultado || { error: x.mensaje }), (x) => poner({ mensaje: x.mensaje, progreso: x.progreso }), { callada: true });
    } catch (e) { poner({ error: e.message }); }
  },
  'esc-anadir': async (b) => {
    const f = actual();
    b.disabled = true;
    try { await anadir([s.propuestas.get(f.clave).obras[b.dataset.i]], true); detalle(); } catch (e) { avisar(e.message, 'error'); b.disabled = false; }
  },
  'esc-dejar': async () => { Object.assign(s, { frases: [], apartados: [], archivo: '', turno: s.turno + 1 }); try { await api('/api/escribir', { metodo: 'DELETE' }); } catch { /* ya no se seguía */ } escribir($('#ver-cuerpo')); },
});
