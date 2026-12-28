// Al bajar referencias o la tesis: si alguna obra sale con un año, un DOI o unos autores que no son los de su registro, se dice.
import { api, esc, firmas, t, tn } from './base.js';
import { abrir } from './dialogos.js';

/** Qué obras hay que mirar para lo que se baja, o null si no lleva referencias. */
function deQue(href) {
  const u = new URL(href, location.href);
  if (u.origin !== location.origin) return null;
  if (u.pathname === '/api/exportar') return { ids: u.searchParams.get('ids') || '' };
  if (/^\/api\/tesis\/(exportar|presentacion)$/.test(u.pathname)) return { de: 'tesis' };
  return null;
}

const FALTA = { autor: 'quién la firma', anio: 'el año', libro: 'el título del libro', editores: 'quién editó el libro', editorial: 'la editorial', paginas: 'las páginas', congreso: 'el congreso o sus actas', universidad: 'la universidad', revista: 'la revista' };

export async function avisarAlExportar(que) {
  const { avisos } = await api(`/api/exportar/avisos?${new URLSearchParams(que)}`);
  if (!avisos.length) return;
  const dice = (x) => [x.anio && t('{b} dice {a}', { b: esc(x.base), a: `<strong>${x.anio}</strong>` }), x.doi && t('le falta su DOI, {d}', { d: esc(x.doi) }), x.autores && t('{b} la firma como {a}', { b: esc(x.base), a: `<strong>${esc(firmas(x.autores))}</strong>` }), x.falta && t('Le falta: {x}', { x: x.falta.map((k) => t(FALTA[k])).join(', ') })].filter(Boolean).join(' · ');
  abrir(`<div class="cuerpo"><h2>${tn(avisos.length, 'obra por mirar', 'obras por mirar')}</h2>
    <p class="tenue">${t('El archivo ya se ha bajado, con lo que hay en tu biblioteca. A estas obras les falta algo o no coinciden con su registro: míralas antes de entregarlo.')}</p>
    <ul class="lista">${avisos.slice(0, 30).map((x) => `<li><a href="#documento/${x.id}">${esc(x.cita)}</a><div class="tenue pequeno">${dice(x)}</div></li>`).join('')}</ul>
    ${avisos.length > 30 ? `<p class="tenue pequeno">${t('Y {n} más.', { n: avisos.length - 30 })}</p>` : ''}</div>
    <div class="pie-dialogo"><button class="btn primario" data-accion="cerrar-dialogo">${t('Entendido')}</button></div>`,
  (d) => d.querySelectorAll('a').forEach((a) => a.addEventListener('click', () => d.close())));
}

document.addEventListener('click', (e) => {
  const a = e.target.closest('a[download]');
  const que = a && deQue(a.href);
  if (que) avisarAlExportar(que).catch(() => {});
});
