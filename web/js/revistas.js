// RAGIS · Buscar el estilo de una revista entre los más de diez mil del repositorio de CSL. Se busca en el equipo; de
// internet solo se baja la lista de nombres y el estilo que se elija.
import { $, api, aviso, avisar, esc, ico, IDIOMA, t, tn } from './base.js';

const DE = 'https://citationstyles.org';

/** Llena `caja` y llama a `alElegir(id)` cuando el estilo ya está en el equipo. */
export async function buscarRevistas(caja, alElegir) {
  const pedir = (q) => api(`/api/bibliografia/estilos/revistas?q=${encodeURIComponent(q)}`);
  const bajarLista = async (b) => {
    b.disabled = true;
    b.textContent = t('Bajando…');
    try { await api('/api/bibliografia/estilos/revistas/lista', { metodo: 'POST' }); await buscarRevistas(caja, alElegir); } catch (e) { b.disabled = false; b.textContent = t('Volver a intentar'); $('.salida', caja).innerHTML = aviso(esc(e.message), 'error'); }
  };
  const hay = await pedir('');
  if (hay.falta) {
    caja.innerHTML = `<div class="caja-revistas"><p>${t('Primero hay que bajar la lista de revistas, unos 3 MB, de zotero.org. Después se busca en tu equipo: lo que escribas no sale de él.')}</p>
      <button type="button" class="btn primario" data-lista>${t('Bajar la lista')}</button><div class="salida" role="status"></div></div>`;
    $('[data-lista]', caja).addEventListener('click', (e) => bajarLista(e.target));
    $('[data-lista]', caja).focus();
    return;
  }
  caja.innerHTML = `<div class="caja-revistas"><label>${t('Nombre de la revista')}<input type="search" autocomplete="off" placeholder="${t('Por ejemplo: Revista Española de Salud Pública')}"></label>
    <div class="salida espacio-arriba" role="status"></div>
    <p class="tenue pequeno espacio-arriba">${t('{n} estilos del proyecto <a href="{d}" target="_blank" rel="noopener">Citation Style Language</a>, con licencia CC BY-SA 3.0. Al elegir uno, se baja solo ese.', { n: hay.total.toLocaleString(IDIOMA), d: DE })} ${t('RAGIS escribe entero el nombre de cada revista citada: si las normas lo piden abreviado, cámbialo al final.')}
      ${hay.dias > 90 ? `<button type="button" class="enlace" data-lista>${t('Actualizar la lista')}</button>` : ''}</p></div>`;
  $('[data-lista]', caja)?.addEventListener('click', (e) => bajarLista(e.target));
  const salida = $('.salida', caja);
  const campo = $('input', caja);
  let reloj;
  const buscar = async () => {
    const q = campo.value.trim();
    if (!q) { salida.innerHTML = ''; return; }
    const r = await pedir(q);
    if (campo.value.trim() !== q) return;
    salida.innerHTML = r.estilos.length ? `<p class="tenue pequeno">${tn(r.hallados, 'estilo', 'estilos')}${r.hallados > r.estilos.length ? ` · ${t('Se ven los primeros {n}: escribe algo más.', { n: r.estilos.length })}` : ''}</p>
      <ul class="lista">${r.estilos.map((e) => `<li><button type="button" class="enlace" data-revista="${esc(e.nombre)}">${esc(e.titulo)}</button></li>`).join('')}</ul>` : `<p>${t('Ninguna revista se llama así. Prueba con menos palabras, o mira en sus normas qué estilo pide: muchas usan APA, Vancouver o Chicago.')}</p>`;
  };
  campo.addEventListener('input', () => { clearTimeout(reloj); reloj = setTimeout(buscar, 200); });
  // con «Intro» no se envía el formulario que haya alrededor
  campo.addEventListener('keydown', (e) => { if (e.key === 'Enter') e.preventDefault(); });
  salida.addEventListener('click', async (e) => {
    const b = e.target.closest('[data-revista]');
    if (!b || salida.getAttribute('aria-busy')) return;
    salida.setAttribute('aria-busy', 'true');
    try {
      const { id, nombre } = await api('/api/bibliografia/estilos/revistas', { datos: { q: b.dataset.revista } });
      avisar(t('Estilo añadido: {x}', { x: nombre }), 'ok');
      await alElegir(id);
    } catch (err) { avisar(err.message, 'error'); }
    salida.removeAttribute('aria-busy');
  });
  campo.focus();
}

export const boton = () => `<button type="button" class="btn" data-revistas aria-expanded="false">${ico('buscar')}${t('Buscar por revista')}</button>`;
