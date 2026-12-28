// RAGIS · piezas pequeñas que usan varias vistas: en qué va un trabajo, los filtros puestos y la espera de lo que tarda.
// La idea de varias viene de affectUI (MIT, © 2026 Florian Höller); aquí están escritas de nuevo, sin librerías.
import { $, $$, decir, esc, ico, t, tServidor } from './base.js';

// ------------------------------------------------------------------ en qué va
export const TODAS = ['buscar', 'leer', 'redactar', 'comprobar'];
const FASES = { buscar: 'Buscar', leer: 'Leer', redactar: 'Redactar', comprobar: 'Comprobar' };
/** Las fases de un trabajo y en cuál está. La dice el servidor cuando de verdad cambia: aquí no hay ningún reloj. */
export function htmlFases(fases, va) {
  const n = fases.indexOf(va);
  return `<ol class="fases" aria-label="${t('Fases del trabajo')}">${fases.map((f, i) => `<li ${i === n ? 'class="va" aria-current="step"' : i < n ? 'class="hecha"' : ''}>${i < n ? `${ico('ok')}<span class="oculto-visual">${t('hecho')}: </span>` : ''}${t(FASES[f])}</li>`).join('')}</ol>`;
}

/** El avance de una tarea: sus fases, si las tiene, la barra y lo que está haciendo. */
export const htmlProgreso = (x, extra = '') => `${x.fases?.length ? htmlFases(x.fases, x.fase) : ''}<progress aria-label="${t('Avance')}" max="100" value="${x.progreso || 0}"></progress><span class="tenue pequeno">${esc(tServidor(x.mensaje || ''))}</span>${extra}`;

// ------------------------------------------------------------------ filtros puestos
/** Lo que está filtrando, en etiquetas que se quitan de una en una. `puestos`: [clave, nombre]; `accion` quita la de `data-f`, y todas si va vacía. */
export function pintarFiltros(c, puestos, accion) {
  if (!c) return;
  const sueltas = () => $$('.quitable', c);
  const antes = sueltas().length;
  const estaba = c.contains(document.activeElement) ? Math.max(0, sueltas().indexOf(document.activeElement)) : -1;
  c.innerHTML = puestos.length ? `<div class="filtros-puestos" role="group" aria-label="${t('Filtros puestos')}">${puestos.map(([k, n]) => `<button class="quitable" data-accion="${accion}" data-f="${esc(k)}"><span class="oculto-visual">${t('Quitar el filtro')}: </span><span>${esc(n)}</span>${ico('cerrar')}</button>`).join('')}${puestos.length > 1 ? `<button class="btn mini fantasma" data-accion="${accion}" data-f="">${t('Quitar todos')}</button>` : ''}</div>` : '';
  if (estaba < 0) return;
  // quien va con el teclado sigue en la etiqueta que ocupa su sitio; si no queda ninguna, en el cuadro de buscar
  (sueltas()[Math.min(estaba, puestos.length - 1)] || $('#vista input[type=search], #vista textarea'))?.focus({ preventScroll: true });
  if (puestos.length < antes) decir(puestos.length ? t('Filtro quitado. Quedan {n}.', { n: puestos.length }) : t('Sin filtros.'));
}
