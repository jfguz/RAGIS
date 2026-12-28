// RAGIS · Buscar: pasajes de tus documentos por palabras y por significado, agrupados por documento, con el PDF al lado.
import { $, $$, api, autoria, aviso, cabecera, decir, ESQUELETO, esc, ico, t, tn, tServidor, vacio } from '../js/base.js';
import { nadaQueLeer } from '../js/compartido.js';
import { acciones } from '../js/dialogos.js';
import { cerrarFuente, mostrarFuente } from '../js/fuente.js';
import { seleccion } from '../js/seleccion.js';

const s = { q: '', pasajes: [] };

export default async function buscar(v, arg) {
  s.q = arg || s.q;
  v.classList.add('ancha');
  v.innerHTML = cabecera(t('Buscar en mis documentos'), seleccion.size ? t('Solo en {n}.', { n: tn(seleccion.size, 'documento elegido', 'documentos elegidos') }) : '') + `
    <form id="form-buscar" class="campo-grande buscador" role="search">${ico('buscar')}<textarea name="q" rows="1" required aria-label="${t('Qué buscar')}" placeholder="${t('Palabras, una frase entre comillas o una idea')}">${esc(s.q)}</textarea><button class="btn primario">${t('Buscar')}</button></form>
    <div class="dos-paneles"><section class="panel-lista" id="hallados"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  const f = $('#form-buscar');
  f.q.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); f.requestSubmit(); } });
  f.addEventListener('submit', (e) => { e.preventDefault(); s.q = f.q.value.trim(); history.replaceState(null, '', `#buscar/${encodeURIComponent(s.q)}`); hacer(); });
  if (s.q) await hacer(); else f.q.focus();
}
export const salir = () => cerrarFuente($('#lectura'));

/** Empieza cerca de la primera palabra encontrada (el texto ya viene escapado y marcado por el servidor). */
function cerca(html) {
  const i = html.indexOf('<mark>');
  if (i < 160) return html;
  return `… ${html.slice(html.indexOf(' ', i - 110) + 1)}`;
}

async function hacer() {
  const c = $('#hallados');
  cerrarFuente($('#lectura'));
  c.innerHTML = ESQUELETO + ESQUELETO;
  const r = await api(`/api/buscar?${new URLSearchParams({ q: s.q, k: 40, docs: [...seleccion].join(',') })}`).catch((e) => ({ error: e.message }));
  if (r.error) { c.innerHTML = aviso(esc(r.error), 'error'); decir(r.error, true); return; }
  s.pasajes = r.encontrados;
  const nada = s.pasajes.length || seleccion.size ? '' : await nadaQueLeer().catch(() => '');
  if (nada) { c.innerHTML = nada; decir(t('Aún no hay ningún artículo que leer')); return; }
  const docs = new Map();
  s.pasajes.forEach((p, i) => { if (!docs.has(p.doc_id)) docs.set(p.doc_id, []); docs.get(p.doc_id).push(i); });
  // se dice cuántos hay; leer la lista entera en voz alta no ayudaría
  decir(s.pasajes.length ? t('{p} en {d}', { p: tn(s.pasajes.length, 'pasaje', 'pasajes'), d: tn(docs.size, 'documento', 'documentos') }) : t('Nada en tus documentos'));
  c.innerHTML = `${r.aviso ? aviso(esc(tServidor(r.aviso)), 'info') : ''}${s.pasajes.length ? `<p class="tenue pequeno">${t('{p} en {d}', { p: tn(s.pasajes.length, 'pasaje', 'pasajes'), d: tn(docs.size, 'documento', 'documentos') })} · <a href="#preguntar/${encodeURIComponent(s.q)}">${t('Preguntarlo en vez de buscarlo')}</a> · <a href="#literatura/${encodeURIComponent(s.q)}">${t('Buscarlo en la literatura')}</a></p>`
    : vacio('lupa-doc', t('Nada en tus documentos'), t('Prueba con otras palabras, o búscalo en las bases científicas.'), `<a class="btn" href="#literatura/${encodeURIComponent(s.q)}">${ico('mundo')}${t('Buscar en la literatura')}</a>`)}
    ${[...docs].map(([id, l]) => { const d = s.pasajes[l[0]]; return `<article class="resultado"><h3><a href="#documento/${id}">${esc(d.titulo)}</a></h3><div class="meta">${esc(autoria(d) || t('Sin autor'))}</div>
      ${l.map((i) => { const p = s.pasajes[i]; return `<button class="pasaje-hallado" aria-pressed="false" data-accion="buscar-ver" data-i="${i}">${p.pagina ? `<b>${t('p.')} ${p.pagina}</b>` : ''}<span>${cerca(p.fragmento)}</span></button>`; }).join('')}</article>`; }).join('')}`;
}

acciones['buscar-ver'] = (b) => {
  const p = s.pasajes[b.dataset.i];
  $$('.pasaje-hallado').forEach((x) => { x.classList.toggle('abierta', x === b); x.setAttribute('aria-pressed', x === b); });
  mostrarFuente($('#lectura'), { doc_id: p.doc_id, pasaje_id: p.id, pagina: p.pagina, seccion: p.seccion, texto: p.texto }, { alCerrar: () => $$('.pasaje-hallado').forEach((x) => x.setAttribute('aria-pressed', 'false')) });
};

/** Teclado: j/k o flechas recorren los pasajes; Escape cierra la fuente. */
export function tecla(e) {
  const l = $$('.pasaje-hallado');
  const i = l.findIndex((x) => x.classList.contains('abierta'));
  if (e.key === 'Escape') { cerrarFuente($('#lectura')); return true; }
  const d = { j: 1, ArrowDown: 1, k: -1, ArrowUp: -1 }[e.key];
  if (!d || !l.length) return false;
  const x = l[Math.max(0, Math.min(l.length - 1, i + d))];
  x.focus({ preventScroll: true });
  x.click();
  x.scrollIntoView({ block: 'nearest' });
  return true;
}
