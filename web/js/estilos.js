// RAGIS · Elegir el estilo de las citas: los incluidos, los que añada la persona (.csl) y el idioma de los términos.
import { $, api, avisar, esc, ico, IDIOMA, t } from './base.js';
import { confirmar } from './dialogos.js';
import { boton, buscarRevistas } from './revistas.js';

export const estiloGuardado = () => ({ estilo: localStorage.getItem('ragis.estilo') || 'apa', idioma: localStorage.getItem('ragis.estilo-idioma') || IDIOMA });

/** Llena `caja` con el selector y llama a `alCambiar({ estilo, idioma })` cada vez que cambia. */
export async function ponerEstilos(caja, alCambiar = () => {}) {
  const { estilos } = await api('/api/bibliografia/estilos');
  const g = estiloGuardado();
  const elegido = estilos.find((e) => e.id === g.estilo) || estilos[0];
  const opciones = (v) => v.map((e) => `<option value="${esc(e.id)}" ${e.id === elegido.id ? 'selected' : ''}>${esc(e.propio ? e.nombre : t(e.nombre))}</option>`).join('');
  const propios = estilos.filter((e) => e.propio);
  caja.innerHTML = `<div class="fila selector-estilo"><label>${t('Estilo')}<select name="estilo">${propios.length ? `<optgroup label="${t('Tuyos')}">${opciones(propios)}</optgroup><optgroup label="${t('Incluidos')}">${opciones(estilos.filter((e) => !e.propio))}</optgroup>` : opciones(estilos)}</select></label>
    <label>${t('Idioma de la lista')}<select name="idioma"><option value="es" ${g.idioma === 'es' ? 'selected' : ''}>${t('Español')}</option><option value="en" ${g.idioma === 'en' ? 'selected' : ''}>${t('Inglés')}</option></select></label>
    ${boton()}<label class="btn" title="${t('Más de diez mil en zotero.org/styles')}">${ico('mas')}${t('Otro estilo (.csl)')}<input type="file" accept=".csl" hidden></label>
    ${elegido.propio ? `<button type="button" class="btn fantasma icono" data-quitar aria-label="${t('Quitar este estilo')}" title="${t('Quitar este estilo')}">${ico('borrar')}</button>` : ''}</div><div class="revistas" hidden></div>`;
  const leer = () => ({ estilo: $('[name=estilo]', caja).value, idioma: $('[name=idioma]', caja).value });
  const guardar = async (rehacer) => {
    const x = leer();
    localStorage.setItem('ragis.estilo', x.estilo);
    localStorage.setItem('ragis.estilo-idioma', x.idioma);
    if (rehacer) await ponerEstilos(caja, alCambiar); else alCambiar(x);
  };
  // al pasar de uno propio a uno incluido cambia el botón de quitar
  $('[name=estilo]', caja).addEventListener('change', () => guardar(propios.length > 0));
  $('[name=idioma]', caja).addEventListener('change', () => guardar(false));
  $('[data-revistas]', caja).addEventListener('click', async (e) => {
    const sitio = $('.revistas', caja);
    sitio.hidden = !sitio.hidden;
    e.currentTarget.setAttribute('aria-expanded', String(!sitio.hidden));
    if (!sitio.hidden) await buscarRevistas(sitio, async (id) => { localStorage.setItem('ragis.estilo', id); await ponerEstilos(caja, alCambiar); $('[name=estilo]', caja).focus(); });
  });
  $('[type=file]', caja).addEventListener('change', async (e) => {
    const f = new FormData();
    f.append('archivo', e.target.files[0]);
    try {
      const { id, nombre } = await api('/api/bibliografia/estilos', { formulario: f });
      localStorage.setItem('ragis.estilo', id);
      avisar(t('Estilo añadido: {x}', { x: nombre }), 'ok');
      await ponerEstilos(caja, alCambiar);
    } catch (err) { avisar(err.message, 'error'); e.target.value = ''; }
  });
  $('[data-quitar]', caja)?.addEventListener('click', async () => {
    if (!(await confirmar(t('¿Quitar el estilo «{x}»?', { x: elegido.nombre }), t('Quitar')))) return;
    await api(`/api/bibliografia/estilos/${encodeURIComponent(elegido.id)}`, { metodo: 'DELETE' });
    localStorage.removeItem('ragis.estilo');
    await ponerEstilos(caja, alCambiar);
  });
  alCambiar(leer());
}
