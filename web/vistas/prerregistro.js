// RAGIS · Proyecto › Prerregistro: el plan escrito antes de mirar los datos, con versiones que ya no cambian.
import { $, api, aviso, dia, enDocumento, esc, externo, ico, menu, t, tn } from '../js/base.js';
import { acciones } from '../js/dialogos.js';
import { campo, en, guardar, ruta, usar, versiones } from '../js/plan.js';

let d = null;

export default async function prerregistro(c) {
  usar('prerregistro', (g, k, v) => { if (g !== 'plantilla') { d.campos[k] = v; contar(); } });
  d = await api('/api/planes/prerregistro');
  const p = d.plantilla;
  const v = d.versiones;
  const nombre = (k) => p.grupos.flatMap((g) => g.campos).find((x) => `${p.id}.${x.id}` === k)?.nombre;
  const cambios = d.cambios.filter((x) => nombre(x.campo));
  c.innerHTML = `<div class="panel-cabeza"><label class="en-linea">${t('Plantilla')}<select id="plantilla">${d.plantillas.map((x) => `<option value="${x.id}" ${x.id === p.id ? 'selected' : ''}>${esc(en(x.nombre))}</option>`).join('')}</select></label>
      <div class="fila"><span id="estado-plan" class="tenue pequeno" role="status"></span>${menu(`${ico('bajar')}${t('Descargar')}`, enDocumento((f) => ruta({ formato: f })), 'btn', 'derecha')}</div></div>
    ${v.length ? '' : aviso(t('Escríbelo antes de recoger los datos, o antes de mirarlos. Cuando esté, guarda una versión: queda con su fecha y su huella, y así se distingue lo que planeaste de lo que decidiste después.'), 'info')}
    <div class="etica-dos"><div>${p.grupos.map((g) => `<section class="panel espacio-abajo"><h2>${esc(en(g.nombre))}</h2>${g.campos.map((f) => campo({ grupo: p.id, id: f.id, ayuda: esc(en(f.ayuda)), valor: d.campos[f.id] || '', sugerido: d.sugeridos[`${p.id}.${f.id}`],
    nombre: `${esc(en(f.nombre))}${f.pide ? '' : ` <span class="tenue">(${t('opcional')})</span>`}${p.id !== 'revision' && en(f.nombre) !== f.nombre.en ? ` <span class="tenue original" lang="en">${esc(f.nombre.en)}</span>` : ''}` })).join('')}</section>`).join('')}</div>
      <aside class="panel pegado"><h2>${t('Versiones')}</h2><p id="pr-faltan" class="pequeno"></p><button class="btn primario ancho-entero" id="pr-guardar" data-accion="plan-congelar" data-otra="${v.length ? 1 : 0}">${ico('guardar')}${t('Guardar esta versión')}</button>
        <div class="espacio-arriba">${versiones(v, '')}</div>
        ${cambios.length ? `<h3>${t('Cambios sin guardar en una versión')}</h3><ul class="lista pequeno">${cambios.map((x) => `<li><strong>${esc(en(nombre(x.campo)))}</strong></li>`).join('')}</ul>` : ''}
        <h3>${t('Dónde registrarlo')}</h3><p class="pequeno">${t('RAGIS no envía nada. Descarga el documento, copia cada campo en el formulario del registro y anota aquí la dirección que te den.')}</p>
        <p class="pequeno">${externo('https://osf.io/registries', 'OSF Registries')}${p.id === 'revision' ? ` · ${externo('https://www.crd.york.ac.uk/prospero/', 'PROSPERO')}` : ''}</p><p class="tenue pequeno">${t('Plantilla:')} ${externo(p.url, esc(p.fuente))}</p></aside></div>`;
  contar();
  $('#plantilla').addEventListener('change', async (e) => { await guardar('plantilla', 'id', e.target.value); acciones.recargar(); });
}

function contar() {
  const v = d.plantilla.grupos.flatMap((g) => g.campos).filter((f) => f.pide && !d.campos[f.id]?.trim());
  $('#pr-faltan').innerHTML = v.length ? `<span class="tenue">${tn(v.length, 'campo obligatorio sin escribir', 'campos obligatorios sin escribir')}</span>` : `<span class="ok-texto">${t('Todos los campos obligatorios están escritos.')}</span>`;
  $('#pr-guardar').dataset.aviso = v.length ? t('Faltan campos obligatorios: {l}.', { l: v.map((f) => en(f.nombre)).join(', ') }) : '';
}
