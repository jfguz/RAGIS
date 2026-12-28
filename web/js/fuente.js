// RAGIS · la fuente de un dato, al lado de lo que se está leyendo: el PDF abierto en su página con la frase señalada.
import { $, api, autoria, avisar, aviso, citaCorta, ESQUELETO, esc, externo, enlaceDoi, ico, marcarFrase, normal, t, entreComillas } from './base.js';
import { acciones, confirmar, pedir } from './dialogos.js';
import { entrarEn, idiomaDe, salirDe } from './teclado.js';
import { visor } from './visor.js';

const fichas = new Map();
/** Documento con sus pasajes; se guarda mientras la página esté abierta. */
export async function ficha(id, fresca = false) {
  if (fresca || !fichas.has(id)) fichas.set(id, api(`/api/documentos/${id}`).catch((e) => { fichas.delete(id); throw e; }));
  return fichas.get(id);
}
export const olvidar = (id) => (id ? fichas.delete(id) : fichas.clear());

/** Dónde dibujar el rectángulo: primero la frase exacta; si no se encuentra, el pasaje entero. */
async function zonas(f) {
  const de = async (p) => {
    const z = await api(`/api/documentos/${f.doc_id}/zona?${new URLSearchParams(p)}`);
    if (z.zonas?.length) return { pagina: z.pagina, rects: z.zonas };
    return z.zonas_siguiente?.length ? { pagina: z.pagina + 1, rects: z.zonas_siguiente } : null;
  };
  try {
    return (f.apoyo && f.pagina && await de({ texto: f.apoyo, pagina: f.pagina })) || (f.pasaje_id && await de({ pasaje: f.pasaje_id })) || null;
  } catch { return null; }
}

let turno = 0;
/**
 * Enseña la fuente `f` = { doc_id, n?, pasaje_id?, pagina?, texto?, apoyo?, seccion? } en `caja`, un panel de lectura.
 * op: { alCerrar, encima (html que va antes del visor) }
 */
export async function mostrarFuente(caja, f, op = {}) {
  const mio = ++turno;
  caja.hidden = false;
  caja.parentElement.classList.add('con-lectura');
  const mismo = caja.dataset.doc === String(f.doc_id) && caja.ragisVisor;
  if (!mismo) caja.innerHTML = `<div class="cuerpo-panel">${ESQUELETO}</div>`;
  caja.ragisCerrar = () => { turno += 1; salirDe(caja); caja.hidden = true; caja.innerHTML = ''; delete caja.dataset.doc; caja.ragisVisor = null; caja.parentElement?.classList.remove('con-lectura'); op.alCerrar?.(); };
  let d;
  try { d = await ficha(f.doc_id); } catch (e) {
    if (mio === turno) caja.innerHTML = `<div class="cuerpo-panel"><div class="fila"><span class="crece"></span><button class="btn mini icono fantasma" data-accion="fuente-cerrar" aria-label="${t('Cerrar el panel')}">${ico('cerrar')}</button></div>${aviso(esc(e.message), 'error')}</div>`;
    return;
  }
  if (mio !== turno) return;
  const doc = d.documento;
  const cabeza = (pagina) => `<div class="fila"><span class="tenue pequeno crece">${f.n ? `<strong>[${f.n}]</strong> ` : ''}${esc(autoria(doc) || t('Sin autor'))}${pagina ? ` · ${t('p.')} ${pagina}` : ''}${f.seccion ? ` · ${esc(f.seccion)}` : ''}</span>
      <button class="btn mini" data-accion="copiar" data-texto="${esc(`${f.apoyo ? `${entreComillas(f.apoyo)} ` : ''}${citaCorta(doc, pagina)}`)}">${ico('copiar')}${f.apoyo ? t('Copiar la frase') : t('Copiar la cita')}</button>${f.apoyo || f.texto ? `<button class="btn mini" data-accion="fuente-guardar" data-doc="${doc.id}" data-p="${pagina || ''}" data-texto="${esc(f.apoyo || f.texto)}">${ico('guardar')}${t('Guardar')}</button>` : ''}
      <button class="btn mini icono fantasma" data-accion="fuente-cerrar" aria-label="${t('Cerrar el panel')}">${ico('cerrar')}</button></div>
    <h2><a href="#documento/${doc.id}">${esc(doc.titulo)}</a></h2>${op.encima || ''}${f.apoyo ? `<blockquote class="frase-fuente">${esc(f.apoyo)}</blockquote>` : ''}`;
  if (mismo) $('.cabeza-panel', caja).innerHTML = cabeza(f.pagina);
  else {
    caja.dataset.doc = f.doc_id;
    caja.ragisVisor = null;
    caja.innerHTML = `<div class="cabeza-panel">${cabeza(f.pagina)}</div><div class="cuerpo-panel"><div id="visor-fuente"></div></div>`;
  }
  entrarEn(caja, caja.ragisCerrar);
  if (!d.paginas_pdf) { sinPdf($('#visor-fuente', caja), d, f); return; }
  if (!mismo) {
    caja.ragisVisor = visor($('#visor-fuente', caja), { paginas: d.paginas_pdf, inicio: f.pagina || 1, pagina: (n, a) => `/api/documentos/${doc.id}/pagina/${n}?ancho=${a}`, pdf: `/api/documentos/${doc.id}/original`, renglones: async (n) => (await api(`/api/documentos/${doc.id}/renglones/${n}`)).renglones });
  }
  const z = await zonas(f);
  if (mio !== turno) return;
  // un pasaje puede empezar en una página y acabar en la siguiente: la cita lleva la de la frase
  if (z && f.apoyo && f.pagina && z.pagina !== f.pagina) $('.cabeza-panel', caja).innerHTML = cabeza(z.pagina);
  if (z) caja.ragisVisor.marcar(z); else if (f.pagina) caja.ragisVisor.ir(f.pagina, false);
}

function sinPdf(c, d, f) {
  const doc = d.documento;
  const p = d.pasajes.find((x) => x.id === f.pasaje_id) || d.pasajes.find((x) => f.apoyo && normal(x.texto).includes(normal(f.apoyo).slice(0, 60)));
  const texto = p?.texto || f.texto || doc.resumen;
  c.innerHTML = `${texto ? `<div class="texto lectura">${marcarFrase(texto, f.apoyo)}</div>` : ''}
    <p class="tenue pequeno">${doc.tipo === 'referencia' ? t('De esta obra solo tienes la referencia, sin el texto.') : t('El archivo original no está en RAGIS, así que no se puede mostrar la página.')} <a href="#documento/${doc.id}">${t('Abrir la ficha')}</a>${doc.doi ? ` · ${externo(enlaceDoi(doc.doi), t('Ver en la revista'))}` : ''}</p>`;
}

export const cerrarFuente = (caja) => caja?.ragisCerrar?.();
acciones['fuente-cerrar'] = (b) => cerrarFuente(b.closest('.panel-lectura'));

/** Guardar una cita con su página y una nota, escribiendo o recortando el texto: lo mismo que elegirlo con el ratón, pero sin él. */
export async function guardarCita(id, { texto = '', pagina = '', descripcion = '' } = {}) {
  const pide = pedir(t('Nuevo recorte'), [{ nombre: 'texto', etiqueta: t('Texto literal'), tipo: 'texto', filas: 8, valor: texto }, { nombre: 'pagina', etiqueta: t('Página'), tipo: 'number', ancho: false, valor: pagina }, { nombre: 'nota', etiqueta: t('Nota tuya (opcional)'), tipo: 'texto', filas: 2 }], t('Guardar'), { descripcion });
  const campo = $('#form-pedir').elements.texto;
  campo.lang = idiomaDe(texto);
  campo.select();
  const r = await pide;
  if (!r?.texto) return false;
  const datos = { ...r, pagina: r.pagina ? Number(r.pagina) : null };
  const guardar = (mas) => api(`/api/documentos/${id}/recortes`, { datos: { ...datos, ...mas } });
  let x = await guardar({ comprobar: true });
  if (x.no_esta) {
    // sale entre comillas en los códigos y en la tesis: si no es literal, que conste
    const nota = t('No está tal cual en el texto de la obra.');
    if (!(await confirmar(t('Esa frase no está en el texto de esta obra'), t('Guardarla igual'), `<p>${t('La busqué palabra por palabra y no aparece. Un recorte se usa después entre comillas, como cita literal: cópiala de la página, o guárdala sabiendo que no lo es.')}</p><p class="tenue pequeno">${t('Si la guardas, su nota dirá: {n}', { n: `«${esc(nota)}»` })}</p>`))) return false;
    x = await guardar({ nota: [datos.nota, nota].filter(Boolean).join(' ') });
  }
  const p = x.recorte.pagina;
  avisar(p && datos.pagina && p !== datos.pagina ? t('Recorte guardado. Esa frase está en la página {n}, no en la {m}: lleva la suya.', { n: p, m: datos.pagina }) : p ? t('Recorte guardado con su página.') : t('Recorte guardado.'), 'ok');
  return true;
}
acciones['fuente-guardar'] = (b) => guardarCita(b.dataset.doc, { texto: b.dataset.texto, pagina: b.dataset.p, descripcion: t('Deja solo la parte que quieras guardar.') });
