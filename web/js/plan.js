// RAGIS · lo común de «Ética» y «Prerregistro»: guardar campo a campo, ver el documento y las versiones que ya no cambian.
import { $, api, aviso, avisar, copiar, dia, enDocumento, esc, externo, ico, IDIOMA, menu, t } from './base.js';
import { acciones, pedir } from './dialogos.js';

export const en = (par) => par?.[IDIOMA] || par?.es || '';
/** Texto seguro con **negritas**. */
const rico = (s) => esc(s).replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>').replace(/\[(completar|to complete): ([^\]]+)\]/g, '<mark class="hueco">$2</mark>');

let clase = 'etica';
let alGuardar = null;
export const usar = (c, f) => { clase = c; alGuardar = f; };

/** Guarda un campo y lo dice en la cabecera. */
export async function guardar(grupo, clave, valor) {
  const e = $('#estado-plan');
  try {
    await api(`/api/planes/${clase}`, { metodo: 'PUT', datos: { grupo, clave, valor } });
    if (e) { e.textContent = t('Guardado'); e.classList.add('ok-texto'); }
    alGuardar?.(grupo, clave, valor);
  } catch (err) {
    if (e) e.textContent = '';
    avisar(t('No se guardó: {m}', { m: err.message }), 'error');
  }
}

const relojes = new Map();
document.addEventListener('input', (ev) => {
  const c = ev.target.closest('[data-plan]');
  if (!c || c.type === 'checkbox' || c.tagName === 'SELECT') return;
  const e = $('#estado-plan');
  if (e) { e.textContent = t('Escribiendo…'); e.classList.remove('ok-texto'); }
  clearTimeout(relojes.get(c));
  relojes.set(c, setTimeout(() => enviar(c), 1200));
});
document.addEventListener('change', (ev) => { const c = ev.target.closest('[data-plan]'); if (c) enviar(c); });
function enviar(c) {
  clearTimeout(relojes.get(c));
  const v = c.type === 'checkbox' ? (c.checked ? 'si' : '') : c.value;
  if (c.dataset.guardado === v) return;
  c.dataset.guardado = v;
  const [grupo, ...clave] = c.dataset.plan.split('/');
  guardar(grupo, clave.join('/'), v);
}

/** Un campo de texto largo o corto con su ayuda y, si está vacío, lo que ya hay escrito en otra parte. */
export function campo({ grupo, id, nombre, ayuda = '', valor = '', corto = false, sugerido = '', extra = '' }) {
  const n = `${grupo}/${id}`;
  const caja = corto ? `<input data-plan="${esc(n)}" value="${esc(valor)}">` : `<textarea data-plan="${esc(n)}" rows="3" class="crece-solo">${esc(valor)}</textarea>`;
  return `<div class="campo-plan"><label><span>${nombre}</span>${ayuda ? `<small class="tenue">${ayuda}</small>` : ''}${caja}</label>${sugerido && !valor ? `<button type="button" class="btn mini" data-accion="plan-sugerido" data-campo="${esc(n)}" data-texto="${esc(sugerido)}" title="${esc(sugerido.slice(0, 300))}">${ico('tesis')}${extra || t('Traer lo que ya escribí')}</button>` : ''}</div>`;
}

/** El documento, tal como va a salir. */
export const pintar = (bloques) => bloques.map((b) => (b.t != null ? `<h${b.n + 2}>${rico(b.t)}</h${b.n + 2}>` : b.p != null ? `<p>${rico(b.p)}</p>` : b.li != null ? `<p class="punto">${b.li.startsWith('☐') ? '' : '• '}${rico(b.li)}</p>`
  : b.tabla ? `<div class="tabla-ancha"><table class="tabla compacta"><thead><tr>${b.tabla[0].map((x) => `<th>${rico(x)}</th>`).join('')}</tr></thead><tbody>${b.tabla.slice(1).map((f) => `<tr>${f.map((x) => `<td>${rico(x)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>` : '<hr>')).join('');

export const ruta = (q) => `/api/planes/${clase}/exportar?${new URLSearchParams({ idioma: IDIOMA, ...q })}`;

/** Las versiones congeladas, de la más nueva a la más vieja. */
export function versiones(v, que = 'todo') {
  if (!v.length) return `<p class="tenue pequeno">${t('Aún no hay ninguna.')}</p>`;
  return `<ul class="lista versiones">${v.map((x) => `<li><div class="panel-cabeza"><strong>${t('Versión {n}', { n: x.numero })} <span class="tenue">· ${dia(x.creado)}</span></strong>
      ${menu(`${ico('bajar')}${t('Descargar')}`, `${enDocumento((f) => ruta({ que, formato: f, version: x.id }))}<a class="opcion" href="${ruta({ formato: 'json', version: x.id })}" download>${ico('base')}<span>JSON<small>${t('El texto exacto del que sale la huella')}</small></span></a>`, 'btn mini', 'derecha')}</div>
      ${x.nota ? `<p class="pequeno">${esc(x.nota)}</p>` : ''}<button class="enlace pequeno huella" data-accion="plan-huella" data-h="${x.huella}" title="${x.huella}">SHA-256 ${x.huella.slice(0, 16)}…</button>
      <div class="pequeno">${x.enlace ? externo(x.enlace, esc(x.enlace.replace('https://', ''))) : ''} <button class="enlace" data-accion="plan-enlace" data-id="${x.id}" data-enlace="${esc(x.enlace)}">${x.enlace ? t('Cambiar') : t('Anotar dónde quedó registrada')}</button></div></li>`).join('')}</ul>`;
}

Object.assign(acciones, {
  'plan-sugerido': (b) => {
    const c = $(`[data-plan="${CSS.escape(b.dataset.campo)}"]`);
    c.value = b.dataset.texto;
    c.dispatchEvent(new Event('change', { bubbles: true }));
    b.remove();
    c.focus();
  },
  'plan-huella': (b) => copiar(b.dataset.h, t('Huella copiada.')),
  'plan-enlace': async (b) => {
    const r = await pedir(t('¿Dónde quedó registrada?'), [{ nombre: 'enlace', etiqueta: t('Dirección o DOI'), valor: b.dataset.enlace }], t('Guardar'), { descripcion: t('Por ejemplo, https://osf.io/abcde.') });
    if (!r) return;
    await api(`/api/planes/versiones/${b.dataset.id}`, { metodo: 'PUT', datos: { enlace: r.enlace } });
    acciones.recargar();
  },
  'plan-congelar': async (b) => {
    const otra = b.dataset.otra === '1';
    const r = await pedir(otra ? t('Guardar otra versión') : t('Guardar una versión'), [{ nombre: 'nota', etiqueta: otra ? t('Por qué cambia el plan') : t('Nota, si quieres'), tipo: 'texto' }], t('Guardar la versión'),
      { descripcion: `${b.dataset.aviso ? aviso(esc(b.dataset.aviso)) : ''}${t('Queda con su fecha y su huella, y ya no se puede cambiar ni borrar. Puedes seguir escribiendo: lo nuevo irá en otra versión.')}` });
    if (!r) return;
    const { version } = await api(`/api/planes/${clase}/versiones`, { datos: { nota: r.nota || '' } });
    avisar(t('Versión {n} guardada.', { n: version.numero }), 'ok');
    acciones.recargar();
  },
});
