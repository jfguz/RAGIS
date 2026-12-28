// RAGIS · Proyecto · Paquete reproducible: qué entra, quién lo firma, qué archivos salen y el zip para depositarlo.
import { $, $$, api, aviso, avisar, bajarCon, esc, ico, IDIOMA, t, tamano, tn, tServidor } from '../js/base.js';
import { acciones } from '../js/dialogos.js';

let d = null;
let caja = null;
let espera = 0;
const pedido = () => ({ partes: $$('[name=parte]:checked', caja).map((e) => e.value), identifican: $('[name=identifican]', caja).checked, idioma: IDIOMA });
/** «Apellido, Nombre; ORCID; institución», una persona por línea. */
const autores = (x) => x.split('\n').map((l) => l.split(';').map((p) => p.trim())).filter((p) => p[0]).map(([nombre, ...resto]) => {
  const orcid = resto.find((r) => /\d{4}-\d{4}-/.test(r)) || '';
  return { nombre, orcid, filiacion: resto.filter((r) => r !== orcid).join('; ') };
});
const carpeta = (a) => (a.ruta.includes('/') ? a.ruta.split('/')[0] : '');

export default async function paquete(c) {
  caja = c;
  d = await api('/api/paquete');
  const f = d.firma;
  c.innerHTML = `<p class="tenue">${t('Todo lo que otra persona necesita para entender tu investigación, repetir los cálculos y comprobar que nada cambió. Lo descargas aquí y lo subes tú a OSF, Zenodo o el repositorio de tu universidad.')}</p>
    ${d.datos ? '' : aviso(t('Declara primero qué datos maneja la investigación, en «Datos del proyecto». Sin eso no se pueden incluir los datos.'))}
    <div class="rejilla par"><section class="panel partes-paquete"><h2 class="sin-margen">${t('Qué entra')}</h2>${d.partes.map(([k, n, que]) => `<label class="opcion-datos"><input type="checkbox" name="parte" value="${k}" ${d.marcadas.includes(k) ? 'checked' : ''}><span><strong>${t(n)}</strong><small>${t(que)}</small></span></label>`).join('')}
      <label class="en-linea espacio-arriba"><input type="checkbox" name="identifican">${t('Incluir también las variables que parecen identificar a alguien')}</label></section>
    <section class="panel"><h2 class="sin-margen">${t('Quién lo firma')}</h2><form id="form-firma" class="formulario"><label class="ancho">${t('Título')}<input name="titulo" value="${esc(f.titulo)}" placeholder="${esc(d.nombre)}"></label>
      <label class="ancho">${t('Autores, uno por línea')}<textarea name="autores" rows="3" placeholder="${t('Apellido, Nombre; ORCID; institución')}">${esc(f.autores.map((a) => [a.nombre, a.orcid, a.filiacion].filter(Boolean).join('; ')).join('\n'))}</textarea></label>
      <label class="ancho">${t('Descripción')}<textarea name="descripcion" rows="3">${esc(f.descripcion)}</textarea></label>
      <label class="ancho">${t('Palabras clave, separadas por comas')}<input name="palabras" value="${esc(f.palabras.join(', '))}"></label>
      <label>${t('Licencia')}<select name="licencia">${d.licencias.map(([k, n]) => `<option value="${k}" ${k === f.licencia ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label>
      <label>${t('Versión')}<input name="version" value="${esc(f.version)}" placeholder="1.0"></label></form></section></div>
    <section class="panel espacio-arriba" id="vista-paquete" aria-live="polite"></section>`;
  $$('[type=checkbox]', c).forEach((e) => e.addEventListener('change', mirar));
  $('#form-firma').addEventListener('change', firmar);
  $('#form-firma').addEventListener('submit', (e) => e.preventDefault());
  await vista();
}

async function firmar() {
  const f = $('#form-firma').elements;
  try {
    await api('/api/paquete', { metodo: 'PUT', datos: { titulo: f.titulo.value, autores: autores(f.autores.value), descripcion: f.descripcion.value, palabras: f.palabras.value.split(','), licencia: f.licencia.value, version: f.version.value } });
    mirar();
  } catch (e) { avisar(e.message, 'error'); }
}

async function vista() {
  const v = $('#vista-paquete');
  if (!v) return;
  let r;
  try { r = await api('/api/paquete/vista', { datos: pedido() }); } catch (e) { v.innerHTML = aviso(esc(e.message), 'error'); return; }
  v.innerHTML = `<div class="barra"><h2 class="sin-margen crece">${tn(r.archivos.length, 'archivo', 'archivos')} · ${tamano(r.bytes)}</h2><button class="btn primario" data-accion="paquete-bajar">${ico('bajar')}${t('Descargar el paquete')}</button></div>
    ${r.avisos.map((a) => aviso(esc(tServidor(a)))).join('')}
    ${[...new Set(r.archivos.map(carpeta))].map((k) => lista(k, r.archivos.filter((x) => carpeta(x) === k))).join('')}
    <h3 class="espacio-arriba">${t('Se queda fuera')}</h3><ul class="pequeno tenue">${r.fuera.map((x) => `<li>${esc(tServidor(x))}</li>`).join('')}<li>${t('Los artículos leídos: tienen sus propios derechos.')}</li></ul>`;
}
const lista = (k, v) => `<details class="espacio-arriba" ${k ? '' : 'open'}><summary><strong>${esc(k || t('En la raíz'))}</strong> <span class="tenue pequeno">${tn(v.length, 'archivo', 'archivos')}</span></summary>
  <ul class="archivos-paquete">${v.map((x) => `<li><code>${esc(k ? x.ruta.slice(k.length + 1) : x.ruta)}</code><span class="tenue pequeno">${esc(x.que)}</span><span class="tenue pequeno">${tamano(x.bytes)}</span></li>`).join('')}</ul></details>`;

function mirar() {
  clearTimeout(espera);
  espera = setTimeout(vista, 250);
}

Object.assign(acciones, {
  'paquete-bajar': async (b) => { b.disabled = true; try { await bajarCon('/api/paquete', pedido()); } finally { b.disabled = false; } },
});
