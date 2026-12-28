// RAGIS · mesa de trabajo: pestañas con lo que está abierto, menú que se recoge y paneles que se ensanchan arrastrando.
import { $, $$, avisar, esc, ico, menu, recuerdo, t } from './base.js';
import { acciones } from './dialogos.js';
import { abrirAlLado, alLado, cabeAlLado, cerrarAlLado, contar, EN_LADO, volverAlLado } from './lado.js';

// ------------------------------------------------------------------ pestañas
const CLAVE = recuerdo('abiertas');
const MAXIMO = 12;
// lo que se abre y se deja abierto: un documento, una matriz, unos datos…; las demás vistas ya están en el menú
const DE = [[/^documento\/(\d+)/, 'documento', 'doc'], [/^matriz\/(\d+)$/, 'matriz', 'tabla'], [/^analisis\/(\d+)/, 'analisis', 'grafico'], [/^preguntar\/(\d+)$/, 'preguntar', 'preguntar'], [/^revision\/(\d+)/, 'revision', 'revision'], [/^verificar\/(\w+\/\d+)$/, 'verificar', 'escudo']];
const LISTA = { documento: 'biblioteca' };

let abiertas = [];
try { abiertas = JSON.parse(localStorage.getItem(CLAVE)) || []; } catch { /* guardado por otra versión */ }
const guardar = () => localStorage.setItem(CLAVE, JSON.stringify(abiertas));

/** Qué objeto es una dirección: «documento/13/p4» y «documento/13» son el mismo. */
export function objeto(hash) {
  const h = hash.replace(/^#/, '');
  for (const [re, vista, icono] of DE) { const m = re.exec(h); if (m) return { id: `${vista}/${m[1]}`, vista, icono }; }
  return null;
}

/** Al terminar de pintar una vista: si es un objeto, se queda en una pestaña con su título. */
export function anotar(cont) {
  const o = objeto(location.hash);
  if (EN_LADO) { contar(($('h1', cont) || $('.pregunta-hecha', cont))?.textContent.trim() || document.title); return; }
  if (o) {
    const titulo = ($('h1', cont) || $('.pregunta-hecha', cont))?.textContent.trim();
    const suya = o.vista === 'preguntar' ? $('.pregunta-hecha', cont)?.textContent.trim() : titulo;
    const x = abiertas.find((y) => y.id === o.id);
    if (x) Object.assign(x, { titulo: suya || x.titulo, hash: location.hash, uso: Date.now() });
    else if (suya) abiertas.push({ ...o, titulo: suya, hash: location.hash, uso: Date.now() });
    if (abiertas.length > MAXIMO) { const sueltas = abiertas.filter((y) => !y.fija); const vieja = (sueltas.length > 1 ? sueltas : abiertas).reduce((m, y) => (y.uso < m.uso ? y : m)); abiertas = abiertas.filter((y) => y !== vieja); avisar(t('Se ha cerrado «{n}», la pestaña que llevaba más tiempo sin usar: caben {m}.', { n: vieja.titulo.length > 60 ? `${vieja.titulo.slice(0, 58)}…` : vieja.titulo, m: MAXIMO })); }
    guardar();
  }
  pintar();
}

// lo que se borra no puede quedarse abierto en una pestaña
const BORRABLES = { documentos: 'documento', matrices: 'matriz', datos: 'analisis', preguntas: 'preguntar', revisiones: 'revision', manuscritos: 'verificar/manuscrito', borradores: 'verificar/(?!manuscrito)[^/]+', revisores: 'verificar/revisores' };
document.addEventListener('ragis:borrado', (e) => {
  const [, que, id] = /^\/api\/(\w+)\/(\d+)$/.exec(e.detail) || [];
  if (!BORRABLES[que]) return;
  if (EN_LADO) { parent.document.dispatchEvent(new parent.CustomEvent('ragis:borrado', { detail: e.detail })); return; }
  const suya = new RegExp(`^${BORRABLES[que]}/${id}$`);
  if (suya.test(objeto(alLado() || '')?.id)) cerrarAlLado();
  abiertas = abiertas.filter((x) => !suya.test(x.id));
  guardar();
  pintar();
});

function pintar() {
  const c = $('#abiertas');
  const actual = objeto(location.hash)?.id;
  const lado = objeto(alLado() || '')?.id;
  c.hidden = !abiertas.length || EN_LADO;
  abiertas.sort((a, b) => Boolean(b.fija) - Boolean(a.fija));
  c.innerHTML = `<div class="tira">${abiertas.map((x) => `<span class="pestana-abierta ${x.id === actual ? 'activa' : ''} ${x.id === lado ? 'al-otro-lado' : ''}"><a href="${esc(x.hash)}" title="${esc(x.titulo)}" ${x.id === actual ? 'aria-current="page"' : ''}>${ico(x.icono)}<span>${esc(x.titulo)}</span></a>${x.fija ? `<button data-accion="fijar-pestana" data-id="${esc(x.id)}" title="${t('Soltar esta pestaña')}" aria-label="${t('Soltar {n}', { n: esc(x.titulo) })}">${ico('chincheta')}</button>` : `<button data-accion="cerrar-pestana" data-id="${esc(x.id)}" aria-label="${t('Cerrar {n}', { n: esc(x.titulo) })}">×</button>`}</span>`).join('')}</div>
    ${menu(`${ico('puntos')}<span class="oculto-visual">${t('Pestañas')}</span>`, opciones(actual, lado), 'btn mini fantasma', 'derecha')}`;
  $('.activa', c)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

/** Lo que se puede hacer con las pestañas: fijar la que se ve, poner otra al lado y cerrar. */
function opciones(actual, lado) {
  const x = abiertas.find((y) => y.id === actual);
  const corta = (n) => esc(n.length > 60 ? `${n.slice(0, 58)}…` : n);
  const otras = cabeAlLado() ? abiertas.filter((y) => y.id !== actual && y.id !== lado) : [];
  return `${x ? `<button class="opcion" data-accion="fijar-pestana" data-id="${x.id}">${ico('chincheta')}<span>${x.fija ? t('Soltar esta pestaña') : t('Fijar esta pestaña')}<small>${t('Las fijas van primero y no se cierran solas')}</small></span></button>` : ''}
    ${otras.length ? `<p class="rotulo-menu">${ico('columnas')} ${t('Ver al lado')}</p>${otras.map((y) => `<button class="opcion" data-accion="ver-al-lado" data-id="${y.id}">${ico(y.icono)}<span>${corta(y.titulo)}</span></button>`).join('')}` : ''}
    <hr><button class="opcion" data-accion="cerrar-pestanas">${ico('cerrar')}<span>${abiertas.some((y) => y.fija) ? t('Cerrar las que no están fijas') : t('Cerrar todas')}</span></button>`;
}
document.addEventListener('ragis:mesa', pintar);

function cerrarUna(id) {
  const i = abiertas.findIndex((x) => x.id === id);
  if (i < 0) return;
  const actual = objeto(location.hash)?.id === id;
  const [x] = abiertas.splice(i, 1);
  guardar();
  if (actual) location.hash = (abiertas[i] || abiertas[i - 1])?.hash || `#${LISTA[x.vista] || x.vista}`;
  else pintar();
}
document.addEventListener('auxclick', (e) => { const p = e.button === 1 && e.target.closest('.pestana-abierta'); if (p) { e.preventDefault(); cerrarUna($('button', p).dataset.id); } });

// ------------------------------------------------------------------ menú recogido
function recoger(si) {
  document.documentElement.classList.toggle('menu-recogido', si);
  $$('#menu a').forEach((a) => { if (si) a.title = $('span', a).textContent; else a.removeAttribute('title'); });
  const b = $('#recoger');
  b.setAttribute('aria-expanded', String(!si));
  b.setAttribute('aria-label', si ? t('Mostrar el menú') : t('Recoger el menú'));
  b.title = b.getAttribute('aria-label');
}
// con dos pantallas y poco ancho, el menú se recoge solo; al cerrar la segunda vuelve a como estaba
const menuJusto = () => recoger(localStorage.getItem('ragis.menu') === 'recogido' || (Boolean(alLado()) && innerWidth < 1500));
menuJusto();
document.addEventListener('ragis:mesa', menuJusto);

// ------------------------------------------------------------------ paneles que se ensanchan
const LIMITES = [28, 72];
const MEDIDAS = [35, 50, 65];
const ancho = (vista) => Number(localStorage.getItem(`ragis.corte.${vista}`)) || 0;
const vistaActual = () => location.hash.slice(1).split('/')[0] || 'inicio';
function cortar(caja, x, vista = vistaActual()) {
  const n = Math.min(LIMITES[1], Math.max(LIMITES[0], x));
  caja.style.setProperty('--corte', `${n}%`);
  caja.classList.add('cortado');
  const s = $(':scope > .tirador', caja);
  s?.setAttribute('aria-valuenow', String(Math.round(n)));
  localStorage.setItem(`ragis.corte.${vista}`, String(Math.round(n * 10) / 10));
}
function ponerTirador(caja) {
  if ($(':scope > .tirador', caja)) return;
  const s = document.createElement('div');
  s.className = 'tirador';
  Object.entries({ role: 'separator', tabindex: '0', 'aria-orientation': 'vertical', 'aria-valuemin': LIMITES[0], 'aria-valuemax': LIMITES[1], 'aria-valuenow': '42', 'aria-label': t('Ancho de los paneles'), title: t('Arrastra o pulsa para cambiar el ancho; doble clic para volver al de siempre') }).forEach(([k, v]) => s.setAttribute(k, v));
  caja.append(s);
  const deAhora = () => { const r = caja.getBoundingClientRect(); return ((caja.firstElementChild.getBoundingClientRect().right - r.left) / r.width) * 100; };
  let desde = null;
  s.addEventListener('pointerdown', (e) => { e.preventDefault(); s.setPointerCapture(e.pointerId); s.classList.add('tirando'); desde = e.clientX; });
  s.addEventListener('pointermove', (e) => { if (!s.classList.contains('tirando') || (desde !== null && Math.abs(e.clientX - desde) < 4)) return; desde = null; const r = caja.getBoundingClientRect(); cortar(caja, ((e.clientX - r.left) / r.width) * 100); });
  // sin arrastrar: un toque pasa a la medida siguiente
  s.addEventListener('pointerup', () => { s.classList.remove('tirando'); if (desde !== null) cortar(caja, MEDIDAS.find((x) => x > deAhora() + 2) || MEDIDAS[0]); window.dispatchEvent(new Event('resize')); });
  s.addEventListener('dblclick', () => { localStorage.removeItem(`ragis.corte.${vistaActual()}`); caja.classList.remove('cortado'); window.dispatchEvent(new Event('resize')); });
  s.addEventListener('keydown', (e) => { const d = { ArrowLeft: -2, ArrowRight: 2 }[e.key]; if (d) { e.preventDefault(); cortar(caja, deAhora() + d); window.dispatchEvent(new Event('resize')); } });
  if (ancho(vistaActual())) cortar(caja, ancho(vistaActual()));
}
let pendiente = false;
new MutationObserver(() => {
  if (pendiente) return;
  pendiente = true;
  requestAnimationFrame(() => {
    pendiente = false;
    $$('#vista .dos-paneles').forEach((c) => { if (c.classList.contains('con-lectura')) ponerTirador(c); else $(':scope > .tirador', c)?.remove(); });
  });
}).observe($('#vista'), { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });

if (!EN_LADO) volverAlLado();

Object.assign(acciones, {
  'fijar-pestana': (b) => { const x = abiertas.find((y) => y.id === b.dataset.id); x.fija = !x.fija; guardar(); pintar(); },
  'ver-al-lado': (b) => { const x = abiertas.find((y) => y.id === b.dataset.id); abrirAlLado(x.hash, x.titulo); pintar(); },
  'cerrar-pestana': (b) => cerrarUna(b.dataset.id),
  'cerrar-pestanas': () => { const o = objeto(location.hash); abiertas = abiertas.filter((x) => x.fija); guardar(); if (o && !abiertas.some((x) => x.id === o.id)) location.hash = `#${LISTA[o.vista] || o.vista}`; pintar(); },
  'recoger-menu': () => { const si = !document.documentElement.classList.contains('menu-recogido'); localStorage.setItem('ragis.menu', si ? 'recogido' : ''); recoger(si); },
});
