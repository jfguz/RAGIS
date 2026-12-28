// RAGIS · códigos y evidencia: lo que comparten el documento, Mi tesis y las demás vistas.
import { $, api, avisar, esc, ico, t } from './base.js';
import { abrir, acciones } from './dialogos.js';

let guardados = null;
export async function codigos(frescos = false) {
  if (frescos || !guardados) guardados = api('/api/codigos').catch((e) => { guardados = null; throw e; });
  return guardados;
}
/** Los códigos en el orden del árbol, cada uno con su nivel. */
export function enArbol(v) {
  const sal = [];
  const bajar = (padre, nivel) => v.filter((c) => (c.padre_id ?? null) === padre).forEach((c) => { sal.push({ ...c, nivel }); if (nivel < 20) bajar(c.id, nivel + 1); });
  bajar(null, 0);
  return sal;
}
export const chips = (v, ids) => ids.map((i) => v.find((c) => c.id === i)).filter(Boolean).map((c) => `<span class="chip codigo-chip c${c.color || 0}">${esc(c.nombre)}</span>`).join('');

/** Diálogo para elegir códigos (y crear los que falten). Devuelve { codigos, nota } o null si se cancela. */
export async function elegirCodigos({ texto = '', marcados = [], nota = null, boton = t('Guardar') } = {}) {
  let { codigos: v } = await codigos(true);
  const si = new Set(marcados);
  const pintar = () => { $('#arbol-codigos').innerHTML = enArbol(v).map((c) => `<label class="en-linea nivel-${Math.min(4, c.nivel)}"><input type="checkbox" value="${c.id}" ${si.has(c.id) ? 'checked' : ''}><span class="punto-color c${c.color || 0}"></span>${esc(c.nombre)}</label>`).join('') || `<p class="tenue pequeno">${t('Aún no hay códigos: escribe el primero abajo.')}</p>`; };
  return new Promise((resolver) => {
    const d = abrir(`<form method="dialog"><div class="cuerpo"><h2>${t('Códigos')}</h2>${texto ? `<blockquote class="frase-fuente">${esc(texto.length > 280 ? `${texto.slice(0, 280)}…` : texto)}</blockquote>` : ''}
      <div class="lista-elegir" id="arbol-codigos"></div>
      <div class="fila espacio-arriba"><input id="codigo-nuevo" class="crece" maxlength="120" placeholder="${t('Código nuevo')}" aria-label="${t('Código nuevo')}"><select id="codigo-padre" aria-label="${t('Dentro de')}"></select><button type="button" class="btn" id="codigo-crear">${ico('mas')}${t('Crear')}</button></div>
      ${nota === null ? '' : `<label class="espacio-arriba">${t('Nota tuya (opcional)')}<textarea id="codigo-nota" rows="2">${esc(nota)}</textarea></label>`}</div>
      <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario" value="ok">${esc(boton)}</button></div></form>`, pintar);
    const padres = () => { $('#codigo-padre').innerHTML = `<option value="">${t('sin padre')}</option>${enArbol(v).map((c) => `<option value="${c.id}">${'— '.repeat(c.nivel)}${esc(c.nombre)}</option>`).join('')}`; };
    padres();
    $('#arbol-codigos').addEventListener('change', (e) => { const n = Number(e.target.value); if (e.target.checked) si.add(n); else si.delete(n); });
    const crear = async () => {
      const nombre = $('#codigo-nuevo').value.trim();
      if (!nombre) return;
      try {
        const { id } = await api('/api/codigos', { datos: { nombre, padre_id: Number($('#codigo-padre').value) || null } });
        ({ codigos: v } = await codigos(true));
        si.add(id);
        $('#codigo-nuevo').value = '';
        pintar();
        padres();
      } catch (e) { avisar(e.message, 'error'); }
    };
    $('#codigo-crear').addEventListener('click', crear);
    $('#codigo-nuevo').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); crear(); } });
    $('#codigo-nuevo').focus();
    d.addEventListener('close', () => {
      const escrito = $('#codigo-nota')?.value.trim();
      resolver(d.returnValue === 'ok' ? { codigos: [...si], nota: escrito ?? '' } : null);
    }, { once: true });
  });
}

// ------------------------------------------------------------------ evidencia para la tesis
export const TIPOS_TESIS = { pregunta: 'Pregunta', objetivo: 'Objetivo', hipotesis: 'Hipótesis', variable: 'Variable', metodo: 'Método', capitulo: 'Apartado', apartado: 'Subapartado' };
/** Los elementos de la tesis en orden de árbol: primero el planteamiento y después los capítulos. */
export function arbolTesis(nodos) {
  const sal = [];
  const ids = new Set(nodos.map((n) => n.id));
  const bajar = (v, nivel) => v.forEach((n) => { sal.push({ ...n, nivel }); if (nivel < 20) bajar(nodos.filter((x) => x.padre_id === n.id), nivel + 1); });
  bajar(nodos.filter((n) => !ids.has(n.padre_id)), 0);
  const orden = { metodo: 1, capitulo: 2, apartado: 2 };
  return sal.map((n, i) => [n, i]).sort(([a, i], [b, j]) => (orden[a.tipo] || 0) - (orden[b.tipo] || 0) || i - j).map(([n]) => n);
}
/** Pregunta a qué parte de la tesis va esta pieza y la une. */
export async function aMiTesis(tipo, ref) {
  const { nodos } = await api('/api/tesis');
  if (!nodos.length) { avisar(t('Escribe antes tu pregunta o tus apartados en Mi investigación.'), 'error'); location.hash = '#investigacion'; return; }
  const elegido = await new Promise((resolver) => {
    const d = abrir(`<form method="dialog"><div class="cuerpo"><h2>${t('¿A qué parte de tu investigación va?')}</h2><div class="lista-elegir lista-larga">${arbolTesis(nodos).map((n) => `<label class="en-linea nivel-${Math.min(4, n.nivel)}"><input type="radio" name="nodo" value="${n.id}"><span><span class="tenue pequeno">${t(TIPOS_TESIS[n.tipo])}</span> ${esc(n.titulo)}</span></label>`).join('')}</div>
      <label class="espacio-arriba">${t('Nota tuya (opcional)')}<input name="nota" maxlength="1000"></label></div><div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario" value="ok">${t('Añadir')}</button></div></form>`);
    d.addEventListener('close', () => resolver(d.returnValue === 'ok' ? { nodo: $('input[name=nodo]:checked', d)?.value, nota: $('input[name=nota]', d).value } : null), { once: true });
  });
  if (!elegido?.nodo) return;
  await api(`/api/tesis/${elegido.nodo}/evidencia`, { datos: { tipo, ref: String(ref), nota: elegido.nota } });
  avisar(t('Añadido a tu investigación.'), 'ok');
}
export const botonTesis = (tipo, ref, clase = 'btn mini') => `<button class="${clase}" data-accion="a-mi-tesis" data-tipo="${tipo}" data-ref="${ref}">${ico('tesis')}${t('A mi investigación')}</button>`;
acciones['a-mi-tesis'] = (b) => aMiTesis(b.dataset.tipo, b.dataset.ref);

// ------------------------------------------------------------------ elegir texto con el ratón
/** Une los renglones elegidos: quita el guion de fin de línea y deja un solo espacio. */
export const unirRenglones = (v) => v.reduce((a, x) => (!a ? x : /\p{L}[-‐]$/u.test(a) && /^\p{Ll}/u.test(x) ? a.slice(0, -1) + x : `${a} ${x}`), '').replace(/\s+/g, ' ').trim();

/** Barra que sale junto al texto elegido. `leer(rango)` devuelve { texto, pagina } o null; `botones`: [[nombre, icono, hacer]…]. */
export function barraDeTexto(caja, leer, botones) {
  const b = document.createElement('div');
  b.className = 'barra-texto';
  b.hidden = true;
  b.setAttribute('role', 'toolbar');
  b.setAttribute('aria-label', t('Qué hacer con el texto elegido'));
  b.innerHTML = botones.map(([n, i], k) => `<button class="btn mini" data-k="${k}">${ico(i)}${esc(n)}</button>`).join('');
  caja.append(b);
  let actual = null;
  const cerrar = () => { b.hidden = true; actual = null; };
  const mirar = () => {
    const s = getSelection();
    if (!s.rangeCount || s.isCollapsed || !caja.contains(s.anchorNode) || !caja.contains(s.focusNode)) { cerrar(); return; }
    const r = s.getRangeAt(0);
    actual = leer(r);
    if (!actual || actual.texto.length < 3) { cerrar(); return; }
    const u = [...r.getClientRects()].at(-1);
    const c = caja.getBoundingClientRect();
    b.hidden = false;
    const izq = Math.min(c.width - b.offsetWidth - 8, Math.max(8, u.right - c.left - b.offsetWidth / 2));
    const arriba = u.bottom - c.top + 8;
    b.style.left = `${izq}px`;
    b.style.top = `${arriba + b.offsetHeight > Math.min(c.height, innerHeight - c.top) ? Math.max(8, u.top - c.top - b.offsetHeight - 8) : arriba}px`;
  };
  caja.addEventListener('pointerup', (e) => { if (!b.contains(e.target)) setTimeout(mirar, 0); });
  caja.addEventListener('keyup', (e) => { if (e.shiftKey || e.key === 'Shift') mirar(); if (e.key === 'Escape') cerrar(); });
  caja.addEventListener('scroll', cerrar, { capture: true, passive: true });
  b.addEventListener('pointerdown', (e) => e.preventDefault());
  b.addEventListener('click', async (e) => {
    const k = e.target.closest('[data-k]')?.dataset.k;
    if (k === undefined || !actual) return;
    const x = actual;
    cerrar();
    getSelection().removeAllRanges();
    try { await botones[k][2](x); } catch (err) { avisar(err.message, 'error'); }
  });
}
