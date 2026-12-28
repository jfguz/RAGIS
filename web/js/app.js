// RAGIS · arranque: menú, navegación por dirección (#vista/argumento), contraseña y teclado.
import { $, $$, api, aviso, cabecera, esc, ico, PROYECTO, quitarAvisos, t, tn, version } from './base.js';
import { entrarEnProyecto, faltaModelo, mirarEquipo } from './compartido.js';
import './alexportar.js';
import { alTitulo, atajos, cerrarMenus, recuperar } from './teclado.js';
import { acciones, cerrar, sondear, laPestana } from './dialogos.js';
import { EN_LADO } from './lado.js';
import { abrirPaleta } from './paleta.js';
import { alCambiar, limpiar, seleccion } from './seleccion.js';
import { anotar } from './taller.js';
import './asistente.js';

const VISTAS = {
  inicio: () => import('../vistas/inicio.js'), biblioteca: () => import('../vistas/biblioteca.js'), documento: () => import('../vistas/documento.js'),
  buscar: () => import('../vistas/buscar.js'), preguntar: () => import('../vistas/preguntar.js'), matriz: () => import('../vistas/matriz.js'), mapa: () => import('../vistas/mapa.js'), investigacion: () => import('../vistas/tesis.js'),
  literatura: () => import('../vistas/literatura.js'), revision: () => import('../vistas/revision.js'), verificar: () => import('../vistas/verificar.js'), ajustes: () => import('../vistas/ajustes.js'), proyecto: () => import('../vistas/proyecto.js'),
  analisis: () => import('../vistas/analisis.js'), abierta: () => import('../vistas/abierta.js'),
};
const ANTES = { tesis: 'investigacion' }; // así se llamaba: los enlaces y las pestañas guardadas siguen llevando allí
const MENU_DE = { documento: 'biblioteca', buscar: 'biblioteca', abierta: 'preguntar' };
let turno = 0;
let modulo = null;
let anterior = null; // la dirección de la pantalla que se está viendo

$$('[data-t]').forEach((e) => { e.textContent = t(e.textContent.trim()); });
$$('[data-t-atributos]').forEach((e) => ['placeholder', 'aria-label'].filter((a) => e.hasAttribute(a)).forEach((a) => e.setAttribute(a, t(e.getAttribute(a)))));

/** El sitio del título y de los dos primeros paneles; no asoma hasta que la pantalla tarda (piezas.css). */
const ESPERA = '<div class="esqueleto de-pantalla"><div></div><div></div><div></div><div></div></div>';
export async function navegar() {
  const [nombre, ...resto] = location.hash.slice(1).split('/');
  if (ANTES[nombre]) { location.replace(`#${[ANTES[nombre], ...resto].join('/')}`); return; }
  const cual = VISTAS[nombre] ? nombre : 'inicio';
  let arg = resto.join('/');
  try { arg = decodeURIComponent(arg); } catch { /* dirección escrita a mano */ }
  const abierta = cual === 'preguntar' && /^abierta(\/|$)/.test(arg); // la misma sección, con las bases públicas
  if (abierta) arg = arg.slice(8);
  const activo = MENU_DE[cual] || cual;
  $$('#menu a').forEach((a) => { const si = a.getAttribute('href') === `#${activo}`; a.classList.toggle('activo', si); if (si) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current'); });
  menuMovil(false);
  cerrar();
  const primera = anterior === null;
  const misma = anterior === location.hash;
  anterior = location.hash;
  modulo?.salir?.();
  const mio = ++turno;
  const cont = document.createElement('div');
  cont.className = 'contenido entrada';
  cont.innerHTML = ESPERA;
  $('#vista').replaceChildren(cont);
  window.scrollTo(0, 0);
  const seccion = cual === 'inicio' ? '' : $(`#menu a[href="#${activo}"] span`)?.textContent || '';
  document.title = [seccion, 'RAGIS'].filter(Boolean).join(' · ');
  try {
    modulo = await VISTAS[abierta ? 'abierta' : cual]();
    if (mio === turno) await modulo.default(cont, arg);
    if (mio === turno) { document.title = tituloDe(cont, seccion); anotar(cont); }
  } catch (e) {
    // una pantalla nueva con piezas viejas: RAGIS se actualizó con esta pestaña abierta. No se recarga sin avisar, por si al lado hay algo a medias
    const vieja = e instanceof SyntaxError;
    if (mio !== turno) return;
    // no es un fallo: a esta persona no le toca verla
    cont.innerHTML = cabecera(e.estado === 403 ? t('No tienes acceso a esta pantalla') : t('No se pudo abrir')) + (vieja
      ? `${aviso(t('RAGIS se actualizó con esta pestaña abierta. Recárgala para usar la versión nueva.'), 'info')}<p><button class="btn primario" data-accion="recargar-todo">${t('Recargar')}</button></p>`
      : aviso(esc(e.message), e.estado === 403 ? 'info' : 'error'));
    document.title = tituloDe(cont, seccion);
  }
  // la pantalla de al lado no le quita el teclado a la principal; y al abrir RAGIS se empieza por el principio, con «Saltar al contenido»
  if (mio !== turno || primera || cont.contains(document.activeElement) || (EN_LADO && !document.hasFocus())) return;
  const suya = laPestana();
  if (suya) suya.focus({ preventScroll: true }); else if (misma) recuperar(); else alTitulo(cont);
}
/** «Copias · Ajustes · RAGIS»: la parte abierta, la pantalla y el programa, de lo particular a lo general. */
function tituloDe(cont, seccion) {
  const texto = (e) => [...(e?.childNodes || [])].filter((n) => n.nodeType === 3 || !n.matches?.('.tenue, .cuenta, .estado, .oculto-visual')).map((n) => n.textContent).join('').trim();
  const parte = $('[role=tab][aria-selected=true], .pestanas-mapa [aria-current], .pestanas [aria-current], .pasos [aria-current]', cont);
  return [...new Set([texto(parte), texto($('h1', cont)), seccion, 'RAGIS'])].filter(Boolean).join(' · ');
}
const menuMovil = (si) => { $('#lateral').classList.toggle('abierto', si); $('[data-accion=menu]').setAttribute('aria-expanded', $('#lateral').classList.contains('abierto')); };
window.addEventListener('hashchange', navegar);

// ------------------------------------------------------------------ contraseña
/** Mientras se pide, lo de detrás no se enfoca ni se lee: queda tapado. */
function pedirClave(si) {
  $('#entrada').hidden = !si;
  $$('.saltar, .armazon').forEach((x) => { x.inert = si; });
  if (si) $('#form-entrar input').focus();
}
async function comprobarSesion() {
  if (PROYECTO) return entrarEnProyecto();
  const s = await api('/api/sesion');
  if (!s.dentro) pedirClave(true);
  return s.dentro;
}
document.addEventListener('ragis:entrar', () => { if (PROYECTO) { location.href = '/'; return; } pedirClave(true); });
$('#form-entrar').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = e.target;
  try {
    await api('/api/entrar', { datos: { clave: f.clave.value } });
    f.reset();
    pedirClave(false);
    $('#error-entrar').hidden = true;
    arrancar();
    f.clave.removeAttribute('aria-invalid');
  } catch (err) {
    Object.assign($('#error-entrar'), { hidden: false, textContent: err.message });
    f.clave.setAttribute('aria-invalid', 'true');
    f.clave.focus();
  }
});

// ------------------------------------------------------------------ selección y teclado
alCambiar(() => {
  const n = seleccion.size;
  const c = $('#seleccion-lateral');
  c.hidden = !n;
  c.innerHTML = n ? `<strong>${tn(n, 'documento elegido', 'documentos elegidos')}</strong><div class="fila"><a class="btn mini" href="#preguntar">${t('Preguntar')}</a><a class="btn mini" href="#matriz">${t('Matriz')}</a><button class="btn mini fantasma" data-accion="limpiar-seleccion">${ico('cerrar')}${t('Ninguno')}</button></div>` : '';
});
document.addEventListener('click', (e) => {
  if (!e.target.closest('[data-saltar]')) return;
  e.preventDefault();
  alTitulo($('#vista'));
});
if (!/Mac|iPhone|iPad/.test(navigator.platform)) $('#tecla-paleta').textContent = 'Ctrl+K';
document.addEventListener('keydown', (e) => {
  if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k' && $('#entrada').hidden) { e.preventDefault(); if ($('#paleta-q')?.isConnected && $('#dialogo').open) cerrar(); else abrirPaleta(); return; }
  if (e.key === 'Escape') { cerrarMenus(); if (!$('#dialogo').open) quitarAvisos(); if ($('#lateral').classList.contains('abierto')) { menuMovil(false); $('[data-accion=menu]').focus(); } }
  if ($('#dialogo').open || !$('#entrada').hidden || e.metaKey || e.ctrlKey || e.altKey || /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName) || !atajos()) return;
  if (/^(Arrow|Home|End|Page)/.test(e.key) && document.activeElement.closest('.hojas, .tirador, [data-zona]')) return; // ahí las flechas ya hacen algo
  if (e.key === '/') { e.preventDefault(); $('#busqueda-rapida input').focus(); } else if (modulo?.tecla?.(e)) e.preventDefault();
});
$('#busqueda-rapida').addEventListener('submit', (e) => {
  e.preventDefault();
  const q = e.target.q.value.trim();
  if (!q) return;
  e.target.reset();
  const destino = `#buscar/${encodeURIComponent(q)}`;
  if (location.hash === destino) navegar(); else location.hash = destino;
});
Object.assign(acciones, {
  menu: () => menuMovil(),
  recargar: navegar,
  'recargar-todo': () => location.reload(),
  'limpiar-seleccion': () => { limpiar(); navegar(); },
  copiar: async (b) => { const { copiar } = await import('./base.js'); await copiar(b.dataset.texto); },
});

let ia = null;
let equipo = null;
/** Siempre a la vista: qué modelo responde, si puede responder y si lo que se le envía sale del equipo. */
function pintarIa() {
  const a = $('#ia-activa');
  a.hidden = !ia;
  if (!ia) return;
  const falta = ia.id === 'ollama' && equipo ? faltaModelo(equipo) : null;
  a.className = `ia-activa ${ia.externo || falta ? 'fuera' : ''}`;
  a.innerHTML = `${ico(falta ? 'alerta' : ia.externo ? 'mundo' : 'chispa')}<span><strong>${esc(ia.externo ? ia.nombre : ia.modelo)}</strong><small>${falta ? falta.corto : ia.veto ? t('En pausa: falta tu permiso') : ia.externo ? t('El texto sale de tu equipo') : t('En este equipo')}</small></span>`;
}
document.addEventListener('ragis:ia', (e) => { ia = e.detail; pintarIa(); });
document.addEventListener('ragis:equipo', (e) => { equipo = e.detail; pintarIa(); });

async function arrancar() {
  try {
    if (!(await comprobarSesion())) return;
    api('/api/estado').then((s) => { $('#version').textContent = s.version ? version(s.version) : ''; ia = s.ia; pintarIa(); }).catch(() => {});
    mirarEquipo().catch(() => {});
    sondear();
  } catch { /* la vista dirá qué pasa */ }
  navegar();
}
arrancar();
