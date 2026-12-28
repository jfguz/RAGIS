// RAGIS · diálogos, acciones por delegación (data-accion) y tareas en segundo plano.
import { $, $$, alChocar, api, avisar, guardados, descargarTexto, esc, ico, decir, ocupado, pct, repintar, t, tn, tServidor, vacio } from './base.js';
import { htmlFases } from './piezas.js';
import { huella, loUltimo, recuperar } from './teclado.js';

// ------------------------------------------------------------------ diálogos
let pulsado = null; // el botón de la acción en curso
let origen = null; // desde dónde se abrió el diálogo: al cerrarlo, el teclado sigue ahí
/** ¿Hay algo escrito que se perdería al cerrar? */
const escrito = (d) => $$('form textarea, form input:not([type=hidden], [type=checkbox], [type=radio], [type=search], [type=file])', d).some((x) => x.value !== x.defaultValue && x.value.trim());
function avisarEscrito(d) {
  if ($('.sin-guardar', d)) return;
  $('.pie-dialogo', d)?.insertAdjacentHTML('beforebegin', `<p class="sin-guardar" role="alert">${t('Hay algo escrito sin guardar. Pulsa «Cancelar», o Esc otra vez, para descartarlo.')}</p>`);
}

export function abrir(html, alAbrir, clase = '') {
  const d = $('#dialogo');
  if (!d.open) origen = huella(pulsado?.isConnected ? pulsado : document.activeElement) || loUltimo();
  d.returnValue = '';
  d.className = clase;
  d.innerHTML = html;
  const titulo = $('h1, h2, h3', d);
  if (titulo) titulo.id ||= 'titulo-dialogo';
  if (titulo) d.setAttribute('aria-labelledby', titulo.id); else d.removeAttribute('aria-labelledby');
  if (!d.open) d.showModal();
  if (alAbrir) alAbrir(d);
  $('input:not([type=hidden]), textarea, select', d)?.focus();
  return d;
}
export const cerrar = () => { if ($('#dialogo').open) $('#dialogo').close(); };
{
  const d = $('#dialogo');
  let fuera = false;
  // seleccionar un texto arrastrando hasta fuera del recuadro también acaba en un «click» sobre el fondo: no es querer cerrarlo
  d.addEventListener('pointerdown', (e) => { fuera = e.target === d; });
  d.addEventListener('click', (e) => { if (e.target === d && fuera) { if (escrito(d)) avisarEscrito(d); else cerrar(); } });
  d.addEventListener('cancel', (e) => { if (e.target === d && escrito(d) && !$('.sin-guardar', d)) { e.preventDefault(); avisarEscrito(d); } });
  d.addEventListener('close', (e) => { if (e.target === d) setTimeout(() => { if (!d.open) recuperar(origen || undefined); }); });
}

function campo(c) {
  const extra = `${c.solo ? `data-solo="${c.solo}" ` : ''}${c.segun ? `data-segun="${esc(JSON.stringify(c.segun))}" ` : ''}${c.extra || ''}`;
  if (c.tipo === 'nota') return `<div class="ancho tenue pequeno">${c.html}</div>`;
  if (c.tipo === 'casilla') return `<label class="en-linea ancho"><input type="checkbox" name="${c.nombre}" ${c.valor ? 'checked' : ''}> ${esc(c.etiqueta)}</label>`;
  if (c.tipo === 'lista') return `<label class="${c.ancho ? 'ancho' : ''}">${esc(c.etiqueta)}<select name="${c.nombre}">${c.opciones.map(([v, x]) => `<option value="${esc(v)}" ${String(v) === String(c.valor ?? '') ? 'selected' : ''}>${esc(x)}</option>`).join('')}</select></label>`;
  if (c.tipo === 'texto') return `<label class="ancho">${esc(c.etiqueta)}<textarea name="${c.nombre}" rows="${c.filas || 3}" placeholder="${esc(c.ayuda || '')}" ${extra}>${esc(c.valor || '')}</textarea></label>`;
  return `<label class="${c.ancho === false ? '' : 'ancho'}">${esc(c.etiqueta)}<input name="${c.nombre}" type="${c.tipo || 'text'}" value="${esc(c.valor ?? '')}" placeholder="${esc(c.ayuda || '')}" ${c.requerido ? 'required' : ''} ${extra}></label>`;
}

/** Los campos que solo son de un tipo de obra (`solo`) o que cambian de nombre con él (`segun`) siguen a la lista «clase». */
function seguirClase(d) {
  const lista = $('select[name=clase]', d);
  if (!lista) return;
  const poner = () => {
    $$('[data-solo]', d).forEach((x) => { x.closest('label').hidden = !x.dataset.solo.split(' ').includes(lista.value); });
    $$('[data-segun]', d).forEach((x) => { const n = JSON.parse(x.dataset.segun)[lista.value]; if (n) x.closest('label').firstChild.nodeValue = t(n); });
  };
  lista.addEventListener('change', poner);
  poner();
}

/** Lo que se había escrito, otra vez en su sitio. No pasa a ser «lo de antes»: al cerrar se sigue avisando de que se pierde. */
function reponer(d, dicho) {
  const { elements } = $('#form-pedir', d);
  for (const [k, v] of Object.entries(dicho)) if (elements[k]?.type === 'checkbox') elements[k].checked = v; else if (elements[k]) elements[k].value = v;
}
// lo contestado en la acción en curso: si el servidor no lo acepta, el diálogo vuelve con ello y con el motivo, y no se pierde
let intento = null;
/** Diálogo con formulario: devuelve los valores, o null si se cancela. `fallo`: por qué no valió lo que se escribió antes. */
export function pedir(titulo, campos, boton = t('Aceptar'), { peligro = false, descripcion = '', fallo = '' } = {}) {
  const suyo = intento;
  const dicho = suyo?.dichos.get(titulo);
  const motivo = fallo || (dicho && suyo.fallo);
  return new Promise((resolver) => {
    const d = abrir(`<form method="dialog" id="form-pedir"><div class="cuerpo"><h2>${esc(titulo)}</h2>${descripcion ? `<p class="tenue">${descripcion}</p>` : ''}
      ${campos.length ? `<div class="formulario">${campos.map(campo).join('')}</div>` : ''}</div>${motivo ? `<p class="no-valio" role="alert">${esc(motivo)}</p>` : ''}
      <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn ${peligro ? 'peligro' : 'primario'}" value="ok">${esc(boton)}</button></div></form>`, (x) => { if (dicho) reponer(x, dicho); seguirClase(x); }, campos.length ? '' : 'estrecho');
    d.addEventListener('close', () => {
      if (d.returnValue !== 'ok') { resolver(null); return; }
      const f = $('#form-pedir', d);
      const datos = Object.fromEntries(campos.filter((c) => c.nombre).map((c) => [c.nombre, c.tipo === 'casilla' ? f.elements[c.nombre].checked : f.elements[c.nombre].value.trim()]));
      if (suyo && campos.length) { suyo.dichos.set(titulo, datos); suyo.ultimo = titulo; }
      resolver(datos);
    }, { once: true });
  });
}
/** `peligro` pinta el botón en rojo: lo que borra, quita o cierra algo. Lo que solo empieza o guarda algo lo lleva en falso. */
export const confirmar = async (texto, boton = t('Sí, continuar'), descripcion = '', peligro = true) => (await pedir(texto, [], boton, { peligro, descripcion })) !== null;

// ------------------------------------------------------------------ otra persona cambió lo mismo
/** Los textos largos de lo que se iba a guardar: si al final no se guardan, que se puedan copiar. */
const largos = (x) => (typeof x === 'string' ? (x.trim().length > 40 ? [x.trim()] : []) : x && typeof x === 'object' ? Object.values(x).flatMap(largos) : []);
let pregunta = null;
/** Va en su propio recuadro: el formulario que se estaba rellenando sigue debajo, como estaba. Varios a la vez, una pregunta. */
alChocar.preguntar = (mensaje, datos) => (pregunta ??= new Promise((resolver) => {
  const d = document.createElement('dialog');
  const mio = largos(datos).join('\n\n');
  d.className = 'estrecho';
  d.setAttribute('aria-labelledby', 'titulo-choque');
  d.innerHTML = `<form method="dialog"><div class="cuerpo"><h2 id="titulo-choque">${t('Otra persona lo cambió')}</h2><p>${esc(mensaje)}</p><p class="tenue">${t('Si guardas lo tuyo, se pierde lo suyo. Si no, vuelve a abrir la página para verlo.')}</p>
    ${mio ? `<label>${t('Lo que ibas a guardar, por si quieres copiarlo')}<textarea rows="5" readonly>${esc(mio)}</textarea></label>` : ''}</div>
    <div class="pie-dialogo"><button class="btn" value="no" autofocus>${t('No guardar')}</button><button class="btn primario" value="ok">${t('Guardar lo mío')}</button></div></form>`;
  d.addEventListener('keydown', (e) => e.stopPropagation()); // los atajos de la página de debajo no cuentan aquí
  d.addEventListener('close', () => { pregunta = null; d.remove(); resolver(d.returnValue === 'ok'); }, { once: true });
  document.body.append(d);
  d.showModal();
}));

// ------------------------------------------------------------------ acciones
export const acciones = { 'cerrar-dialogo': cerrar };
let pestana = '';
/** La pestaña que se acaba de pulsar, cuando la vista ya se ha vuelto a pintar: el teclado sigue en ella. */
export function laPestana() {
  const b = pestana && document.getElementById(pestana);
  pestana = '';
  return b;
}
const enMarcha = new WeakSet(); // sin `disabled`: un botón apagado suelta el foco y el teclado se queda sin sitio
document.addEventListener('click', async (e) => {
  for (const d of $$('details.desplegable[open]')) if (!d.contains(e.target)) d.open = false;
  const opcion = e.target.closest('.menu-flotante .opcion');
  if (opcion && opcion.tagName !== 'LABEL') opcion.closest('details').open = false;
  const b = e.target.closest('[data-accion]');
  const accion = b && acciones[b.dataset.accion];
  if (!accion || b.disabled) return;
  e.preventDefault();
  if (enMarcha.has(b)) return;
  const boton = b.tagName === 'BUTTON';
  if (!b.closest('dialog')) pulsado = b;
  pestana = b.getAttribute('role') === 'tab' ? b.id : '';
  let espera;
  if (boton) {
    enMarcha.add(b);
    espera = setTimeout(() => { if (!$('#dialogo').open || b.closest('dialog')) ocupado(b, true); }, 280);
  }
  const fuera = intento;
  const mio = { dichos: new Map(), ultimo: '', fallo: '' };
  const habia = guardados.n;
  try {
    for (;;) {
      intento = mio;
      mio.ultimo = '';
      try { await accion(b, e); break; } catch (err) {
        if (err.name === 'AbortError') break;
        // sin permiso, sin sesión o cambiado por otra persona: escribirlo de otra manera no lo arregla
        if (!mio.ultimo || guardados.n !== habia || !err.estado || [401, 403].includes(err.estado) || err.datos?.choque) { avisar(err.message, 'error'); break; }
        mio.fallo = err.message;
      }
    }
  } finally {
    intento = fuera;
    clearTimeout(espera);
    if (pulsado === b) pulsado = null;
    if (boton) { enMarcha.delete(b); ocupado(b, false); }
    const suya = !b.isConnected && laPestana(); // tras pintar de nuevo, la pestaña es otro elemento
    if (suya) suya.focus({ preventScroll: true });
  }
});

// ------------------------------------------------------------------ tareas
const seguidas = new Map();
let reloj = null;
let ultimas = [];

/** Sigue una tarea; al acabar avisa y llama a `alTerminar(tarea)`. Con `alAvanzar` se enseña su progreso. */
export function seguir(id, alTerminar, alAvanzar, { callada = false } = {}) {
  seguidas.set(id, { alTerminar, alAvanzar, callada });
  sondear();
}

export async function sondear() {
  clearTimeout(reloj);
  let activas = 0;
  try {
    ({ tareas: ultimas } = await api('/api/tareas'));
    activas = ultimas.filter((x) => x.estado === 'en curso').length;
    for (const x of ultimas) {
      const s = seguidas.get(x.id);
      if (!s) continue;
      if (x.estado === 'en curso') {
        s.alAvanzar?.(x);
        // el avance se dice a cuartos, no a cada paso
        const cuarto = Math.floor((x.progreso || 0) / 25);
        if (cuarto > (s.cuarto || 0) && !s.callada) decir(t('{n}: {p} hecho', { n: tServidor(x.nombre), p: pct(cuarto * 25) }));
        s.cuarto = cuarto;
        continue;
      }
      seguidas.delete(x.id);
      if (!s.callada || x.estado === 'error') avisar(`${tServidor(x.nombre)}: ${tServidor(x.mensaje)}`, x.estado === 'error' ? 'error' : 'ok');
      s.alTerminar?.(x);
    }
    pintarIndicador(activas);
  } catch { /* se reintenta */ }
  reloj = setTimeout(sondear, activas || seguidas.size ? 1200 : 15000);
}

function pintarIndicador(activas) {
  const b = $('#indicador-tareas');
  b.hidden = !ultimas.length;
  b.classList.toggle('en-curso', activas > 0);
  $('span', b).textContent = activas ? tn(activas, 'tarea en curso', 'tareas en curso') : t('Tareas');
  const p = $('#lista-tareas');
  if (p) repintar(p, listaTareas());
}

const listaTareas = () => ultimas.map((x) => `<li><div class="fila"><strong class="crece">${esc(tServidor(x.nombre))}</strong><span class="estado ${x.estado === 'error' ? 'error' : x.estado === 'en curso' ? 'info' : x.estado === 'cancelada' ? '' : 'ok'}">${esc(t(x.estado))}</span>
    ${x.estado === 'en curso' ? x.parar === false ? '' : `<button class="btn mini" data-accion="cancelar-tarea" data-id="${x.id}">${t('Parar')}</button>` : x.resultado?.contenido ? `<button class="btn mini" data-accion="bajar-tarea" data-id="${x.id}">${ico('bajar')}${t('Descargar')}</button>` : ''}</div>
    ${x.estado === 'en curso' && x.fases?.length ? htmlFases(x.fases, x.fase) : ''}${x.estado === 'en curso' && x.progreso ? `<progress aria-label="${t('Avance')}" max="100" value="${x.progreso}"></progress>` : ''}<div class="tenue pequeno">${esc(tServidor(x.mensaje))}</div></li>`).join('') || `<li>${vacio('reloj', t('No hay tareas'), t('Cuando algo tarde, como leer un PDF o rellenar una matriz, verás aquí por dónde va.'))}</li>`;

acciones['ver-tareas'] = () => abrir(`<div class="cuerpo"><h2>${t('Tareas')}</h2><ul class="lista" id="lista-tareas">${listaTareas()}</ul></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
acciones['cancelar-tarea'] = async (b) => { await api(`/api/tareas/${b.dataset.id}/cancelar`, { metodo: 'POST' }); sondear(); };
acciones['bajar-tarea'] = (b) => { const r = ultimas.find((x) => String(x.id) === b.dataset.id).resultado; descargarTexto(r.nombre, r.contenido, r.tipo); };
