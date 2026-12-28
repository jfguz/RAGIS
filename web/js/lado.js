// RAGIS · Dos cosas a la vez: la segunda pantalla es otro RAGIS, sin menú ni pestañas, en un marco a la derecha. Así vale para
// cualquier pareja (dos artículos, un artículo y su matriz, la tesis y una pregunta) sin que ninguna vista sepa de la otra.
import { $, esc, ico, recuerdo, t } from './base.js';
import { acciones } from './dialogos.js';

const NOMBRE = 'ragis-al-lado';
/** ¿Es esta la pantalla de la derecha? */
export const EN_LADO = window.name === NOMBRE && window.parent !== window;
document.documentElement.classList.toggle('en-lado', EN_LADO);

const CLAVE = recuerdo('alLado');
const LIMITES = [28, 65];
const caja = $('#al-lado');
const cabe = matchMedia('(min-width: 1000px)');

/** La pantalla de la derecha avisa de qué está enseñando. */
export function contar(titulo) {
  if (!EN_LADO) return;
  parent.document.dispatchEvent(new parent.CustomEvent('ragis:al-lado', { detail: { titulo, hash: location.hash } }));
}
if (!EN_LADO) {
  document.addEventListener('ragis:al-lado', ({ detail }) => {
    sessionStorage.setItem(CLAVE, detail.hash);
    const h = $('h2', caja);
    if (h) { h.textContent = detail.titulo; h.title = detail.titulo; }
  });
}

export const alLado = () => (!EN_LADO && !caja.hidden ? sessionStorage.getItem(CLAVE) : null);
export const cabeAlLado = () => cabe.matches && !EN_LADO;

function ancho(x) {
  const n = Math.min(LIMITES[1], Math.max(LIMITES[0], x));
  document.documentElement.style.setProperty('--segunda', `${n}vw`);
  $('.tirador', caja)?.setAttribute('aria-valuenow', String(Math.round(n)));
  localStorage.setItem('ragis.corte.alLado', String(Math.round(n * 10) / 10));
}

export function abrirAlLado(hash, titulo = '') {
  if (!cabeAlLado()) return;
  sessionStorage.setItem(CLAVE, hash);
  const marco = $('iframe', caja);
  if (marco && !caja.hidden) { marco.contentWindow.location.hash = hash; return; }
  caja.hidden = false;
  document.documentElement.classList.add('con-segunda');
  caja.innerHTML = `<div class="tirador" role="separator" tabindex="0" aria-orientation="vertical" aria-valuemin="${LIMITES[0]}" aria-valuemax="${LIMITES[1]}" aria-label="${t('Ancho de los paneles')}"></div>
    <div class="cabeza-lado"><h2 class="crece recorte">${esc(titulo)}</h2><button class="btn mini fantasma" data-accion="lado-cambiar" title="${t('Cambiar de lado')}">${ico('cambio')}<span class="oculto-visual">${t('Cambiar de lado')}</span></button><button class="btn mini fantasma" data-accion="lado-cerrar" title="${t('Cerrar')}">${ico('cerrar')}<span class="oculto-visual">${t('Cerrar')}</span></button></div>`;
  const f = document.createElement('iframe');
  f.name = NOMBRE;
  f.title = t('Segunda pantalla');
  f.src = `${location.pathname}?lado=1${hash}`;
  caja.append(f);
  ancho(Number(localStorage.getItem('ragis.corte.alLado')) || 42);
  const s = $('.tirador', caja);
  let desde = null;
  s.addEventListener('pointerdown', (e) => { e.preventDefault(); s.setPointerCapture(e.pointerId); caja.classList.add('tirando'); desde = e.clientX; });
  s.addEventListener('pointermove', (e) => { if (desde !== null && Math.abs(e.clientX - desde) < 4) return; desde = null; if (caja.classList.contains('tirando')) ancho(100 - (e.clientX / innerWidth) * 100); });
  // sin arrastrar: un toque pasa a la medida siguiente
  s.addEventListener('pointerup', () => { caja.classList.remove('tirando'); if (desde !== null) { const n = Number(s.getAttribute('aria-valuenow')); ancho([35, 50, 62].find((x) => x > n + 2) || 35); } window.dispatchEvent(new Event('resize')); });
  s.addEventListener('keydown', (e) => { const d = { ArrowLeft: 2, ArrowRight: -2 }[e.key]; if (d) { e.preventDefault(); ancho(Number(s.getAttribute('aria-valuenow')) + d); window.dispatchEvent(new Event('resize')); } });
  document.dispatchEvent(new CustomEvent('ragis:mesa'));
}

export function cerrarAlLado() {
  caja.hidden = true;
  caja.replaceChildren();
  sessionStorage.removeItem(CLAVE);
  document.documentElement.classList.remove('con-segunda');
  window.dispatchEvent(new Event('resize'));
  document.dispatchEvent(new CustomEvent('ragis:mesa'));
}
cabe.addEventListener('change', () => { if (!cabe.matches && !caja.hidden) cerrarAlLado(); });

/** Al recargar la página, lo que estaba al lado sigue ahí. */
export function volverAlLado() {
  const h = !EN_LADO && sessionStorage.getItem(CLAVE);
  if (h) abrirAlLado(h);
}

Object.assign(acciones, {
  'lado-cerrar': cerrarAlLado,
  'lado-cambiar': () => { const h = sessionStorage.getItem(CLAVE); const aqui = location.hash; if (h) { abrirAlLado(aqui); location.hash = h; } },
});
