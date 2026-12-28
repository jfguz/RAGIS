// RAGIS · cambiar varias fichas a la vez: qué cambia en cada una, antes de hacerlo, y la vuelta atrás, también otro día.
import { $, $$, api, avisar, dia, entero, esc, ico, PATRON_ANIO, t, tn, tServidor, vacio } from '../js/base.js';
import { abrir, acciones, cerrar } from '../js/dialogos.js';
import { DONDE } from '../js/ficha.js';
import { olvidar } from '../js/fuente.js';
import { CLASES, LECTURAS } from './documento.js';

const PASO = 100;
const s = { ids: [], vista: null, ven: PASO, turno: 0 };
const IGUAL = '-'; // «Sin cambiar» en las listas: la cadena vacía es «Sin marcar»
const NOMBRES = { etiquetas: 'Etiquetas', anio: 'Año', clase: 'Tipo', lectura: 'Lectura' };
const nombreDe = (campo, clase) => t(campo === 'revista' ? DONDE[clase] || 'Revista' : NOMBRES[campo]);
const deLista = (l, v) => t(l.find(([k]) => k === v)?.[1] || v);
const valor = (campo, v) => (campo === 'clase' ? deLista(CLASES, v) : campo === 'lectura' ? deLista(LECTURAS, v) : campo === 'anio' && v.endsWith('en prensa') ? v.replace('en prensa', t('en prensa')) : v);
const sueltas = (x) => x.split(',').map((y) => y.trim()).filter(Boolean);

const marca = (que, v) => (v ? `<${que}>${esc(v)}</${que}>` : `<${que} class="vacia">${t('vacío')}</${que}>`);
/** Un campo que cambia: lo que decía, tachado, y lo que dirá. De las etiquetas, solo las que entran y las que salen. */
function linea(campo, antes, despues, clase) {
  if (campo !== 'etiquetas') return `<p class="cambio"><span class="tenue">${nombreDe(campo, clase)}:</span> ${marca('del', valor(campo, antes))} <span aria-hidden="true">→</span> <span class="oculto-visual">${t('pasa a')} </span>${marca('ins', valor(campo, despues))}</p>`;
  const [a, b] = [sueltas(antes), sueltas(despues)];
  const [salen, entran] = [a.filter((x) => !b.includes(x)), b.filter((x) => !a.includes(x))];
  return `<p class="cambio"><span class="tenue">${nombreDe(campo)}:</span> ${salen.map((x) => `<span class="oculto-visual">${t('se quita')} </span><del>${esc(x)}</del>`).join(' ')} ${entran.map((x) => `<span class="oculto-visual">${t('se añade')} </span><ins>+ ${esc(x)}</ins>`).join(' ')}</p>`;
}
const fila = (x) => `<li><strong>${esc(x.titulo)}</strong>${x.autores ? `<span class="tenue pequeno"> · ${esc(x.autores)}</span>` : ''}${Object.keys(x.antes).map((k) => linea(k, x.antes[k], x.despues[k], x.clase)).join('')}</li>`;

// ------------------------------------------------------------------ elegir y ver
export function cambiarVarias(ids, etiquetas = []) {
  Object.assign(s, { ids, vista: null, ven: PASO });
  const lista = (nombre, titulo, l) => `<label>${t(titulo)}<select name="${nombre}"><option value="${IGUAL}">${t('Sin cambiar')}</option>${l.map(([k, n]) => `<option value="${k}">${t(n)}</option>`).join('')}</select></label>`;
  const d = abrir(`<form id="form-varias"><div class="cuerpo"><h2>${t('Cambiar {n}', { n: tn(ids.length, 'ficha', 'fichas') })}</h2><p class="tenue">${t('Lo que dejes en blanco se queda como está.')}</p>
      <div class="formulario"><label>${t('Etiquetas que añadir, separadas por comas')}<input name="poner" list="varias-etiquetas" autocomplete="off"></label><label>${t('Etiquetas que quitar, separadas por comas')}<input name="quitar" list="varias-etiquetas" autocomplete="off"></label>
        <div><label>${t('Año, o «en prensa»')}<input name="anio" pattern="${PATRON_ANIO}" title="${esc(t('Escribe el año con cifras, o «en prensa» si aún no se ha publicado.'))}" autocomplete="off"></label><label class="en-linea pequeno"><input type="checkbox" name="sin-anio"> ${t('Quitar el año')}</label></div>
        <div><label>${t('Revista (en un libro, la editorial)')}<input name="revista" autocomplete="off"></label><label class="en-linea pequeno"><input type="checkbox" name="sin-revista"> ${t('Dejarla vacía')}</label></div>
        ${lista('clase', 'Tipo', CLASES)}${lista('lectura', 'Lectura', LECTURAS)}</div>
      <datalist id="varias-etiquetas">${etiquetas.map((e) => `<option value="${esc(e)}"></option>`).join('')}</datalist>
      <h3 class="espacio-arriba">${t('Qué cambiará')}</h3><p id="varias-dice" class="tenue" role="status">${t('Elige arriba qué quieres cambiar y aquí verás cada ficha antes y después.')}</p><ul id="varias-lista" class="lista varias-lista"></ul></div>
    <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button type="submit" class="btn primario" disabled>${t('Cambiar')}</button></div></form>`, null, 'ancho');
  const f = $('#form-varias', d);
  for (const k of ['anio', 'revista']) f.elements[`sin-${k}`].addEventListener('change', (e) => { f.elements[k].disabled = e.target.checked; });
  let reloj;
  f.addEventListener('input', () => { clearTimeout(reloj); boton(0); reloj = setTimeout(ver, 250); });
  f.addEventListener('submit', (e) => { e.preventDefault(); if (s.vista) aplicar(s.ids, s.vista.cambio, s.vista.huella); });
}
function pedido() {
  const e = $('#form-varias').elements;
  const c = { poner: e.poner.value, quitar: e.quitar.value };
  for (const k of ['anio', 'revista']) if (e[`sin-${k}`].checked) c[k] = ''; else if (e[k].value.trim()) c[k] = e[k].value.trim();
  for (const k of 'clase,lectura'.split(',')) if (e[k].value !== IGUAL) c[k] = e[k].value;
  return c;
}
function boton(n) {
  const b = $('#form-varias [type=submit]');
  b.disabled = !n;
  b.textContent = n ? t('Cambiar {n}', { n: tn(n, 'ficha', 'fichas') }) : t('Cambiar');
}
async function ver() {
  const turno = ++s.turno;
  const c = pedido();
  s.vista = null;
  s.ven = PASO;
  const nada = !sueltas(c.poner).length && !sueltas(c.quitar).length && Object.keys(c).length === 2;
  let dice = t('Elige arriba qué quieres cambiar y aquí verás cada ficha antes y después.');
  if (!nada) {
    try {
      const v = await api('/api/documentos/varios/vista', { datos: { ids: s.ids, cambio: c } });
      if (turno !== s.turno || !$('#form-varias')) return;
      s.vista = { ...v, cambio: c };
      const faltan = s.ids.length - v.cambian.length - v.iguales;
      dice = [v.cambian.length ? tn(v.cambian.length, 'ficha cambia.', 'fichas cambian.') : t('No cambia ninguna.'), v.iguales && tn(v.iguales, 'ya estaba así.', 'ya estaban así.'), faltan && tn(faltan, 'ya no está en la biblioteca.', 'ya no están en la biblioteca.')].filter(Boolean).join(' ');
    } catch (e) { if (turno !== s.turno || !$('#form-varias')) return; dice = tServidor(e.message); }
  }
  $('#varias-dice').textContent = dice;
  boton(s.vista?.cambian.length || 0);
  pintarLista();
}
function pintarLista() {
  const l = s.vista?.cambian || [];
  $('#varias-lista').innerHTML = l.slice(0, s.ven).map(fila).join('') + (l.length > s.ven ? `<li><button type="button" class="btn mini" data-accion="varias-mas">${t('Ver más')} (${entero(l.length - s.ven)})</button></li>` : '');
}

// ------------------------------------------------------------------ hacer y deshacer
const repintar = () => { olvidar(); acciones.recargar(); };
/** Cambia las fichas y ofrece deshacerlo. Lo usan también «Etiquetar» y «Lectura», que no necesitan vista previa. */
export async function aplicar(ids, cambio, huella) {
  const { id, cambiadas } = await api('/api/documentos/varios', { datos: { ids, cambio, huella } });
  cerrar();
  if (!id) { avisar(t('Ya estaban así: no hay nada que cambiar.')); return; }
  avisar(tn(cambiadas, 'ficha cambiada.', 'fichas cambiadas.'), 'ok', [t('Deshacer'), () => deshacer(id)]);
  repintar();
}
async function deshacer(id, todas = false) {
  const r = await api(`/api/documentos/varios/${id}/deshacer`, { datos: { todas } });
  const hechas = [r.devueltas && tn(r.devueltas, 'ficha, como estaba.', 'fichas, como estaban.'), r.borradas && tn(r.borradas, 'ya no está en la biblioteca.', 'ya no están en la biblioteca.')].filter(Boolean).join(' ');
  if (!r.quedan.length) { cerrar(); avisar(hechas, 'ok'); repintar(); return; }
  repintar();
  abrir(`<div class="cuerpo"><h2>${t('Alguna ficha cambió después')}</h2><p>${esc(hechas)} ${t('Estas las cambió alguien después, y se han dejado con lo que dicen ahora:')}</p>
      <ul class="lista varias-lista">${r.quedan.map((x) => fila({ ...x, antes: x.dice, despues: x.antes })).join('')}</ul></div>
    <div class="pie-dialogo"><button class="btn primario" data-accion="cerrar-dialogo">${t('Dejarlas como están')}</button><button class="btn" data-accion="varias-deshacer" data-id="${id}" data-todas="1">${t('Devolver también estas')}</button></div>`);
}
/** Qué se pidió, en palabras. */
const enPalabras = (c) => [
  c.poner && `${t('se añade')} «${esc(c.poner)}»`, c.quitar && `${t('se quita')} «${esc(c.quitar)}»`,
  ...'anio,revista,clase,lectura'.split(',').filter((k) => k in c).map((k) => `${nombreDe(k)}: ${esc(valor(k, c[k])) || t('vacío')}`),
].filter(Boolean).join(' · ');
async function ultimos() {
  const { cambios } = await api('/api/documentos/varios');
  abrir(`<div class="cuerpo"><h2>${t('Cambios en varias fichas')}</h2>${cambios.length ? `<p class="tenue">${t('Deshacer devuelve cada ficha a como estaba. Lo que alguien haya cambiado después no se pisa sin preguntar.')}</p><ul class="lista">${cambios.map((c) => `<li class="fila"><div class="crece"><strong>${tn(c.fichas, 'ficha', 'fichas')}</strong> · ${enPalabras(c.que)}<p class="tenue pequeno">${dia(c.fecha)}${c.persona ? ` · ${esc(c.persona)}` : ''}${c.deshecho && c.quedan ? ` · ${t('Quedan {n} sin devolver', { n: entero(c.quedan) })}` : ''}</p></div>${c.quedan ? `<button class="btn mini" data-accion="varias-deshacer" data-id="${c.id}" aria-label="${t('Deshacer')}: ${tn(c.fichas, 'ficha', 'fichas')}, ${enPalabras(c.que)}">${t('Deshacer')}</button>` : `<span class="estado">${t('Deshecho')}</span>`}</li>`).join('')}</ul>`
    : vacio('editar', t('Aún no has cambiado varias fichas a la vez'), t('Elige documentos en la Biblioteca y pulsa «Cambiar sus datos».'))}</div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
}

Object.assign(acciones, {
  'varias-mas': () => { const n = s.ven; s.ven += PASO; pintarLista(); $$('#varias-lista li')[n].setAttribute('tabindex', '-1'); $$('#varias-lista li')[n].focus(); },
  'varias-ultimos': ultimos,
  'varias-deshacer': (b) => deshacer(b.dataset.id, Boolean(b.dataset.todas)),
});
