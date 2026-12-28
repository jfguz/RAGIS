// RAGIS · la fuente de una cita, sin salir de lo que se está leyendo: al pasar el ratón, con el teclado o al tocar.
// Se puede entrar en ella, Escape la cierra y no se va mientras se lee (WCAG 1.4.13). La idea viene de affectUI (MIT, © 2026 Florian Höller).
import { autoria, decir, esc, ico, marcarFrase, t } from './base.js';
import { acciones } from './dialogos.js';

const [ESPERA, MARGEN, MAXIMO] = [350, 280, 420];
const DE = new Map();
let [tarjeta, de, pendiente, callada] = [null, null, null, null];
let [reloj, quieta, tactil] = [0, 0, false];
let tapados = [];

/**
 * Las citas que casan con `sel` enseñan su fuente. `dato(cita)` da { quien?, autores, anio, titulo, doc_id, pagina, texto, apoyo, nota: [color, icono, texto],
 * abrir: qué pone en el botón que hace lo mismo que pulsar la cita }, o nada si no hay qué enseñar. Con `enlinea`, tocar la cita la enseña y el
 * tabulador entra en ella; sin él, tocar o pulsar sigue abriendo lo de siempre, que ya enseña la fuente.
 */
export const conFicha = (sel, dato, enlinea = false) => { DE.set(sel, { dato, enlinea }); };
const cita = (x) => { for (const [sel, y] of DE) { const el = x?.closest?.(sel); if (el) return { el, ...y }; } return null; };

/** Del pasaje, la frase que cuenta con algo de lo que la rodea. */
function trozo(texto, apoyo) {
  const todo = texto.replace(/\s+/g, ' ').trim();
  if (todo.length <= MAXIMO) return todo;
  const frase = (apoyo || '').replace(/\s+/g, ' ').trim();
  const i = frase ? todo.indexOf(frase) : -1;
  if (frase && i < 0) return frase;
  const hueco = frase ? Math.max(60, (MAXIMO - frase.length) / 2) : MAXIMO;
  const desde = i <= hueco ? 0 : todo.indexOf(' ', i - hueco) + 1;
  const hasta = Math.max(i, 0) + frase.length + hueco;
  return `${desde ? '… ' : ''}${todo.slice(desde, hasta >= todo.length ? undefined : todo.lastIndexOf(' ', hasta))}${hasta >= todo.length ? '' : ' …'}`;
}
function html(d) {
  const texto = trozo(d.texto || d.apoyo || '', d.apoyo);
  return `<div id="ficha-cita-texto"><p class="fila"><strong>${esc(d.quien || autoria(d) || t('Sin autor'))}${d.pagina ? ` · ${t('p.')} ${d.pagina}` : ''}</strong>${d.nota ? `<span class="estado ${d.nota[0]}">${ico(d.nota[1])}${t(d.nota[2])}</span>` : ''}</p>
    ${d.titulo ? `<p class="tenue">${esc(d.titulo)}</p>` : ''}${texto ? `<blockquote>${d.texto ? marcarFrase(texto, (d.apoyo || '').replace(/\s+/g, ' ')) : esc(texto)}</blockquote>` : ''}</div>
    <div class="fila">${d.abrir ? `<button class="btn mini" data-accion="ficha-ir">${ico('lupa-doc')}${esc(d.abrir)}</button>` : ''}<a class="btn mini fantasma" href="#documento/${d.doc_id}${d.pasaje_id ? `/z${d.pasaje_id}` : d.pagina ? `/p${d.pagina}` : ''}">${t('Abrir el documento')}</a></div>`;
}

function cerrar() {
  clearTimeout(reloj);
  pendiente = null;
  if (!de) return;
  tarjeta.remove();
  de.removeAttribute('aria-describedby');
  tapados.forEach(([x, titulo]) => { x.title = titulo; });
  [tarjeta, de, tapados] = [null, null, []];
}
function abrir({ el, dato, enlinea }, punto) {
  cerrar();
  const d = el.isConnected && dato(el);
  if (!d) return false;
  de = el;
  // el rótulo del navegador taparía la ficha: vuelve al cerrarla
  for (let x = el; x; x = x.parentElement) if (x.title) { tapados.push([x, x.title]); x.removeAttribute('title'); }
  tarjeta = Object.assign(document.createElement('div'), { id: 'ficha-cita', className: 'ficha-cita', innerHTML: html(d) });
  tarjeta.setAttribute('role', 'group');
  tarjeta.setAttribute('aria-label', t('Fuente de la cita'));
  tarjeta.popover = 'manual';
  if (enlinea) el.after(tarjeta); else (el.closest('dialog') || document.body).append(tarjeta);
  el.setAttribute('aria-describedby', 'ficha-cita-texto');
  tarjeta.showPopover?.();
  colocar(punto);
  return true;
}
/** Debajo de la cita y, si no cabe, encima; siempre dentro de la ventana. Una cita partida en dos renglones cuenta por el que se señala. */
function colocar(punto) {
  if (!de) return;
  if (!de.isConnected || !tarjeta.isConnected) { cerrar(); return; }
  const trozos = [...de.getClientRects()];
  const r = (punto && trozos.find((x) => punto.y >= x.top - 2 && punto.y <= x.bottom + 2)) || trozos[0];
  if (!r || r.bottom < 0 || r.top > innerHeight) { cerrar(); return; }
  const { width: an, height: al } = tarjeta.getBoundingClientRect();
  const abajo = r.bottom + 6 + al <= innerHeight - 8 || r.top < al + 14;
  tarjeta.style.left = `${Math.max(10, Math.min(innerWidth - an - 10, (punto && r.width > an ? punto.x - 40 : r.left) - 12))}px`;
  tarjeta.style.top = `${Math.max(8, abajo ? Math.min(r.bottom + 6, innerHeight - al - 8) : r.top - al - 6)}px`;
}
const luego = (que, ms) => { clearTimeout(reloj); reloj = setTimeout(que, ms); };
const dentro = (x) => Boolean(tarjeta?.contains(x));

// ------------------------------------------------------------------ ratón
document.addEventListener('pointerover', (e) => {
  if (e.pointerType === 'touch') return;
  if (de && !de.isConnected) cerrar();
  if (dentro(e.target)) { clearTimeout(reloj); return; }
  const c = cita(e.target);
  if (callada && c?.el !== callada) callada = null;
  if (c && c.el === de) { clearTimeout(reloj); return; }
  if (c && c.el !== callada) {
    if (pendiente === c.el) return;
    pendiente = c.el;
    luego(() => abrir(c, { x: e.clientX, y: e.clientY }), ESPERA);
  } else {
    pendiente = null;
    clearTimeout(reloj);
    // con el teclado puesto en la cita o en la ficha, el ratón no la cierra
    if (de && !dentro(document.activeElement) && !(document.activeElement === de && de.matches(':focus-visible'))) luego(cerrar, MARGEN);
  }
}, { passive: true });
document.documentElement.addEventListener('pointerleave', () => { if (de && !dentro(document.activeElement)) luego(cerrar, MARGEN); else clearTimeout(reloj); });

// ------------------------------------------------------------------ teclado
document.addEventListener('focusin', (e) => {
  if (dentro(e.target) || e.target === de) return;
  const c = cita(e.target);
  if (c && c.el === e.target && c.el.matches(':focus-visible') && performance.now() > quieta) { pendiente = c.el; luego(() => abrir(c), ESPERA); } else if (de) cerrar();
});
// antes que nadie: la primera vez Escape solo cierra la ficha, no el panel ni la ventana de debajo
window.addEventListener('keydown', (e) => {
  if (e.key !== 'Escape' || !de) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  const [el, volver] = [de, dentro(document.activeElement)];
  cerrar();
  callada = el;
  quieta = performance.now() + 500;
  if (volver) el.focus();
}, true);

// ------------------------------------------------------------------ tocar y pulsar
window.addEventListener('pointerdown', (e) => { tactil = e.pointerType === 'touch'; if (de && !dentro(e.target) && cita(e.target)?.el !== de) cerrar(); }, true);
window.addEventListener('click', (e) => {
  if (dentro(e.target)) { if (e.target.closest('a')) cerrar(); return; }
  const c = cita(e.target);
  if (!c) return;
  if (tactil && e.isTrusted && c.enlinea && de !== c.el && abrir(c)) {
    e.preventDefault();
    e.stopImmediatePropagation();
    decir(tarjeta.firstElementChild.innerText);
    return;
  }
  cerrar();
  callada = c.el;
  quieta = performance.now() + 700; // al pulsarla se repinta: el foco vuelve a ella y no se abre otra vez
}, true);
acciones['ficha-ir'] = () => { const el = de; cerrar(); el?.click(); };

window.addEventListener('scroll', (e) => { if (de && !dentro(e.target)) requestAnimationFrame(() => colocar()); }, { capture: true, passive: true });
window.addEventListener('resize', () => colocar());
window.addEventListener('hashchange', cerrar);
