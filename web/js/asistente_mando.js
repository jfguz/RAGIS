// RAGIS · lo que el asistente ve y toca de la pantalla: sus controles con su nombre, como los oye un lector de pantalla, y su texto.
// Nunca lee contraseñas ni claves, ni elige archivos: eso es de la persona.
import { $, $$, irHasta, t } from './base.js';

const MUCHOS = 150;
const LARGO = 6000;
const raiz = () => ($('#dialogo').open ? $('#dialogo') : $('#vista'));
const mio = (e) => Boolean(e.closest('#asistente, #asistente-boton'));
const enMenuCerrado = (e) => e.closest('details.desplegable:not([open])');
const seVe = (e) => e.getClientRects().length > 0;
/** También valen las opciones de un menú cerrado, si el menú se ve. */
const alcanzable = (e) => !mio(e) && !e.disabled && (seVe(e) || Boolean(enMenuCerrado(e) && e.closest('.menu-flotante') && seVe($('summary', enMenuCerrado(e)))));
const limpio = (x, n = 90) => { const s = String(x || '').replace(/\s+/g, ' ').trim(); return s.length > n ? `${s.slice(0, n - 1)}…` : s; };

/** El texto de la etiqueta de un campo, sin lo que lleva dentro el propio campo. */
function etiqueta(e) {
  const l = e.labels?.[0];
  if (!l) return '';
  const w = document.createTreeWalker(l, NodeFilter.SHOW_TEXT);
  const v = [];
  for (let n = w.nextNode(); n; n = w.nextNode()) if (!n.parentElement.closest('select,textarea,small')) v.push(n.textContent);
  return v.join(' ');
}
/** Lo que se lee en un botón, con un espacio entre sus partes; aparte, su explicación en pequeño. */
const partes = (e, chico) => {
  const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
  const v = [];
  for (let n = w.nextNode(); n; n = w.nextNode()) if (Boolean(n.parentElement.closest('small')) === chico && n.textContent.trim()) v.push(n.textContent.trim());
  return v.join(' ');
};
function nombre(e) {
  const por = (e.getAttribute('aria-labelledby') || '').split(' ').map((i) => document.getElementById(i)?.textContent || '').join(' ');
  return limpio(e.getAttribute('aria-label') || por.trim() || (e.matches('input, select, textarea') ? etiqueta(e).trim() || e.placeholder : partes(e, false) || partes(e, true)) || e.title);
}
function tipo(e) {
  if (e.getAttribute('role') === 'tab') return 'pestana';
  // bajar un archivo o abrir otra web no es moverse por RAGIS: se pregunta, como un botón
  if (e.tagName === 'A') return e.hasAttribute('download') || e.target === '_blank' ? 'boton' : 'enlace';
  if (e.tagName === 'SELECT') return 'lista';
  if (e.matches('[type=checkbox], [type=radio]')) return 'casilla';
  return e.matches('input:not([type=submit], [type=button]), textarea') ? 'campo' : 'boton';
}
/** «Borrar» sale en cada fila: se dice de cuál. */
function deCual(e) {
  const fila = e.closest('li,tr,article,.tarjeta');
  return fila ? limpio($('h2, h3, strong, a', fila)?.textContent, 50) : '';
}

let vistos = [];
/** Los controles que hay ahora, sin los que guardan un secreto. */
function controles() {
  const v = $$('button, a[href], input, select, textarea, summary', raiz()).filter((e) => alcanzable(e) && !e.matches('[type=password], [type=file], [type=hidden], [autocomplete*=password]'));
  const cuantos = {};
  const nombres = v.map((e) => { const n = nombre(e); cuantos[n] = (cuantos[n] || 0) + 1; return n; });
  vistos = v;
  return v.map((e, n) => {
    const menu = enMenuCerrado(e);
    const extra = cuantos[nombres[n]] > 1 ? deCual(e) : '';
    return {
      n, tipo: tipo(e),
      nombre: nombres[n] && `${nombres[n]}${extra && extra !== nombres[n] ? ` — ${extra}` : ''}${menu && e.tagName !== 'SUMMARY' ? ` (${nombre($('summary', menu))})` : ''}`,
      valor: e.tagName === 'SELECT' ? [...e.options].slice(0, 20).map((o) => limpio(o.text, 40)).join(' / ') : e.matches('button,a,summary') ? limpio(partes(e, true)) : '',
    };
  }).filter((c) => c.nombre).slice(0, MUCHOS);
}

/** El texto que se está viendo. Si la pantalla es larga, el trozo que hay a la vista. */
function texto() {
  const r = raiz();
  const elegido = limpio(String(getSelection() || ''), 1500);
  let todo = r.innerText || '';
  if (todo.length > LARGO) {
    const w = document.createTreeWalker(r, NodeFilter.SHOW_TEXT);
    const v = [];
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const c = n.textContent.trim() && n.parentElement.getBoundingClientRect();
      if (c && c.height && c.bottom > -200 && c.top < innerHeight + 300 && !mio(n.parentElement)) v.push(n.textContent.trim());
    }
    todo = v.join('\n');
  }
  return (elegido ? `${t('La persona tiene elegido este trozo:')} ${elegido}\n\n` : '') + todo.slice(0, LARGO);
}

export const enDialogo = () => $('#dialogo').open;
export const titulo = () => limpio((enDialogo() ? $('h1, h2, h3', $('#dialogo')) : $('h1', $('#vista')))?.textContent || document.title);
export const observar = () => ({ ventana: enDialogo(), titulo: titulo(), visible: texto(), controles: controles() });

// ------------------------------------------------------------------ señalar y pulsar
let marcado = null;
export function quitarMarca() { marcado?.classList.remove('senalado'); marcado = null; }
/** Enseña dónde está un control: lo trae a la vista, lo rodea y deja el teclado en él. */
export function senalar(e) {
  quitarMarca();
  const m = enMenuCerrado(e);
  if (m) m.open = true;
  irHasta(e, 'center');
  e.classList.add('senalado');
  e.focus({ preventScroll: true });
  marcado = e;
  setTimeout(() => { if (marcado === e) quitarMarca(); }, 7000);
}
/** El botón de una acción, si está en esta pantalla y se puede llegar a él. */
export const boton = (accion) => $$(`[data-accion="${accion}"]`, raiz()).find(alcanzable) || $$(`[data-accion="${accion}"]`).find(alcanzable);
/** El botón que termina una ventana («Guardar») o el que lleva al lado el campo recién escrito («Buscar»). */
export function principal(campo) {
  const c = observar().controles.filter((x) => vistos[x.n].matches('.btn.primario'));
  if (enDialogo()) return c.at(-1);
  let sitio = campo;
  for (let i = 0; i < 3 && sitio; i += 1) {
    sitio = sitio.parentElement;
    const suyos = c.filter((x) => sitio?.contains(vistos[x.n]));
    if (suyos.length) return suyos.length === 1 ? suyos[0] : null;
  }
  return null;
}
export const control = (n) => (vistos[n]?.isConnected ? vistos[n] : null);

/** Espera a que la pantalla deje de cambiar. */
export const quieta = () => new Promise((listo) => {
  let r = 0;
  let tope = 0;
  const o = new MutationObserver(() => { clearTimeout(r); r = setTimeout(fin, 300); });
  function fin() { o.disconnect(); clearTimeout(r); clearTimeout(tope); listo(); }
  r = setTimeout(fin, 700);
  tope = setTimeout(fin, 5000);
  for (const x of ['#vista', '#dialogo', '#avisos']) o.observe($(x), { childList: true, subtree: true, attributes: true, attributeFilter: ['hidden', 'open'] });
});

export async function ir(hash) {
  if (location.hash !== hash) location.hash = hash;
  await quieta();
}

export async function pulsar(e) {
  const m = enMenuCerrado(e);
  if (m) m.open = true;
  irHasta(e, 'center');
  e.click();
  await quieta();
}

const avisar = (e, ...cuales) => cuales.forEach((x) => e.dispatchEvent(new Event(x, { bubbles: true })));

/** Hace lo que se eligió: pulsar, marcar o escribir. Devuelve si pudo. */
export async function hacer(o) {
  const e = control(o.control);
  if (!e) return false;
  if (o.tipo === 'campo') {
    e.value = o.texto;
    avisar(e, 'input', 'change');
    senalar(e);
    await quieta();
    return true;
  }
  if (o.tipo === 'lista') {
    const dicho = o.texto.toLowerCase();
    const v = [...e.options];
    const x = v.find((y) => y.text.trim().toLowerCase() === dicho) || v.find((y) => y.text.toLowerCase().includes(dicho));
    if (!x) return false;
    e.value = x.value;
    avisar(e, 'input', 'change');
    await quieta();
    return true;
  }
  await pulsar(e);
  return true;
}
