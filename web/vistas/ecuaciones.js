// RAGIS · Análisis: escribir un modelo de ecuaciones con botones o con la sintaxis de lavaan, y elegir qué queda libre en la
// invarianza parcial. El texto es lo que cuenta: los botones escriben en él.
import { $, $$, avisar, esc, ico, normal, t } from '../js/base.js';
import { acciones } from '../js/dialogos.js';

const CLASES = {
  factor: ['Un factor', '=~', 'Se mide con'],
  flecha: ['Una flecha', '~', 'De dónde salen las flechas'],
  junto: ['Una relación sin dirección', '~~', 'Con qué se relaciona'],
};
/** Un nombre con espacios o signos va entre comillas `así`. */
const escrito = (n) => (/^[\p{L}_.][\p{L}\p{N}_.]*$/u.test(n) ? n : `\`${n}\``);
export const factoresDe = (texto) => [...new Set([...texto.matchAll(/(?:^|[\n;])\s*(?:`([^`]+)`|([\p{L}_.][\p{L}\p{N}_.]*))\s*=~/gu)].map((m) => m[1] || m[2]))];

export const opcionEcuaciones = (o, previo, variables, etiquetaDe) => `<div class="rol" id="modelo-ecuaciones"><span>${t(o.nombre)}</span><small>${t(o.ayuda)}</small>
  <div class="armar-modelo" role="group" aria-label="${t('Añadir al modelo')}"><div class="campos"><label>${t('Qué añades')}<select id="ec-clase">${Object.entries(CLASES).map(([k, [n]]) => `<option value="${k}">${t(n)}</option>`).join('')}</select></label>
    <label id="ec-nombre-caja">${t('Nombre del factor')}<input id="ec-nombre" maxlength="60" autocomplete="off"></label><label id="ec-llega-caja" hidden>${t('Adónde llega')}<select id="ec-llega"></select></label></div>
    <div><span id="ec-que"></span>${variables.length > 8 ? `<input type="search" class="filtra-items" placeholder="${t('Filtrar…')}" aria-label="${t('Filtrar…')}">` : ''}<div class="lista-elegir" id="ec-lista" role="group" aria-labelledby="ec-que">${variables.map((x) => `<div class="fila-item"><label class="en-linea"><input type="checkbox" value="${esc(x.nombre)}">${etiquetaDe(x)}</label></div>`).join('')}</div></div>
    <div><button type="button" class="btn mini" data-accion="ec-poner">${ico('mas')}${t('Añadir al modelo')}</button></div></div>
  <label><span>${t('El modelo, escrito')}</span><small>${t('=~ se mide con; ~ depende de; ~~ se relaciona con. Con una etiqueta igual (a*x, a*z) dos valores son el mismo, y «ind := a*b» define uno nuevo.')}</small><textarea class="codigo" name="op-${o.id}" rows="7" spellcheck="false" autocapitalize="off">${esc(previo?.texto ?? previo ?? '')}</textarea></label></div>`;

/** Los factores escritos se pueden elegir como una variable más. */
function ponerFactores(f) {
  const clase = $('#ec-clase', f).value;
  const fs = factoresDe($('[name="op-ecuaciones"]', f).value);
  $('#ec-nombre-caja', f).hidden = clase !== 'factor';
  $('#ec-llega-caja', f).hidden = clase === 'factor';
  $('#ec-que', f).textContent = t(CLASES[clase][2]);
  const lista = $('#ec-lista', f);
  const marcadas = $$('input:checked', lista).map((e) => e.value);
  $$('.de-factor', lista).forEach((e) => e.remove());
  lista.insertAdjacentHTML('afterbegin', fs.map((n) => `<div class="fila-item de-factor"><label class="en-linea"><input type="checkbox" value="${esc(n)}" ${marcadas.includes(n) ? 'checked' : ''}><strong>${esc(n)}</strong></label></div>`).join(''));
  const llega = $('#ec-llega', f);
  const antes = llega.value;
  llega.innerHTML = `<option value="">${t('Elige…')}</option>${$$('input', lista).map((e) => `<option value="${esc(e.value)}">${esc(e.parentElement.textContent.trim())}</option>`).join('')}`;
  llega.value = antes;
  if (llega.selectedIndex < 0) llega.value = '';
}

export function montarEcuaciones(f) {
  if (!$('#modelo-ecuaciones', f)) return;
  ponerFactores(f);
  $('#ec-clase', f).addEventListener('change', () => ponerFactores(f));
  $('[name="op-ecuaciones"]', f).addEventListener('change', () => ponerFactores(f));
}

Object.assign(acciones, {
  'ec-poner': () => {
    const f = $('#form-analisis');
    const clase = $('#ec-clase', f).value;
    const izq = clase === 'factor' ? $('#ec-nombre', f).value.replace(/`/g, '').trim() : $('#ec-llega', f).value;
    const der = $$('#ec-lista input:checked', f).map((e) => e.value).filter((x) => x !== izq);
    if (!izq) { avisar(clase === 'factor' ? t('Ponle un nombre al factor.') : t('Elige adónde llega.'), 'error'); $(clase === 'factor' ? '#ec-nombre' : '#ec-llega', f).focus(); return; }
    if (!der.length) { avisar(t('Marca al menos una variable.'), 'error'); return; }
    const texto = $('[name="op-ecuaciones"]', f);
    texto.value = `${texto.value.trimEnd()}${texto.value.trim() ? '\n' : ''}${escrito(izq)} ${CLASES[clase][1]} ${der.map(escrito).join(' + ')}\n`;
    $$('#ec-lista input:checked', f).forEach((e) => { e.checked = false; });
    $('#ec-nombre', f).value = '';
    ponerFactores(f);
    avisar(t('Añadido al modelo.'), 'ok');
  },
});

// ------------------------------------------------------------------ invarianza parcial
const LIBRES = [['cargas', 'Carga'], ['interceptos', 'Intercepto'], ['residuos', 'Varianza de error']];
export const opcionParcial = (o, previo) => { const hay = LIBRES.some(([k]) => previo?.[k]?.length); return `<details class="rol libres" ${hay ? 'open' : ''} data-previo="${esc(JSON.stringify(previo || {}))}"><summary>${t(o.nombre)}</summary><small>${t(o.ayuda)}</small><div id="libres-items"></div></details>`; };

/** Una fila por ítem que esté en algún factor, con lo que se deja distinto entre grupos. */
export function pintarParcial(f) {
  const caja = $('#libres-items', f);
  if (!caja) return;
  const d = caja.closest('details');
  const marcado = $('table', caja) ? leerParcial(f) : JSON.parse(d.dataset.previo);
  const items = $$('.lista-factores select', f).filter((e) => e.value !== '-1').map((e) => [e.dataset.item, e.getAttribute('aria-label')]);
  caja.innerHTML = items.length ? `<div class="tabla-caja"><table class="tabla compacta"><thead><tr><th scope="col">${t('Ítem')}</th>${LIBRES.map(([, n]) => `<th scope="col">${t(n)}</th>`).join('')}</tr></thead><tbody>${items.map(([k, n]) => `<tr><th scope="row">${esc(n)}</th>${LIBRES.map(([c, q]) => `<td><input type="checkbox" data-libre="${c}" value="${esc(k)}" aria-label="${esc(`${n}: ${t(q)}`)}" ${marcado[c]?.includes(k) ? 'checked' : ''}></td>`).join('')}</tr>`).join('')}</tbody></table></div>` : `<p class="tenue pequeno">${t('Marca antes los ítems de cada factor.')}</p>`;
}
export const leerParcial = (f) => Object.fromEntries(LIBRES.map(([k]) => [k, $$(`[data-libre=${k}]:checked`, f).map((e) => e.value)]));
export const filtrar = (campo) => { const q = normal(campo.value); $$('.fila-item', campo.parentElement).forEach((x) => { x.hidden = !normal(x.textContent).includes(q); }); };
