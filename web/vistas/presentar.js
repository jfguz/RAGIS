// RAGIS · Mi tesis → Presentar: las láminas de una charla o un póster con lo que ya está en el plan. Se ven antes de bajarlas.
import { $, $$, api, avisar, esc, ico, IDIOMA, t } from '../js/base.js';
import { abrir, acciones } from '../js/dialogos.js';

const s = { que: 'presentacion', minutos: 15 };
const TIEMPOS = [5, 10, 15, 20, 30, 45];

const direccion = (formato) => `/api/tesis/presentacion?${new URLSearchParams({ que: s.que, minutos: s.minutos, formato, idioma: IDIOMA })}`;
const lamina = (l, i) => `<li class="lamina ${l.portada ? 'portada' : ''}"><span class="numero">${i + 1}</span><strong>${esc(l.titulo)}</strong>${l.puntos.length ? `<ul>${l.puntos.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}${l.tabla.length ? `<p class="tenue">${ico('tabla')} ${t('Tabla de {n} filas', { n: l.tabla.length - 1 })}</p>` : ''}${l.notas.length ? `<details><summary>${t('Notas y fuentes')}</summary>${l.notas.map((x) => `<p>${esc(x)}</p>`).join('')}</details>` : ''}</li>`;

async function pintar() {
  const c = $('#presentar-ver');
  if (!c) return;
  $$('[data-accion="presentar-que"]').forEach((b) => { const si = b.dataset.q === s.que; b.classList.toggle('activo', si); b.setAttribute('aria-pressed', si); });
  $('#presentar-minutos').hidden = s.que === 'poster';
  try {
    const v = await api(direccion('ver'));
    if (!$('#presentar-ver')) return;
    c.innerHTML = `${v.faltan.length ? `<div class="aviso-caja"><strong>${t('Te falta poner:')}</strong><ul>${v.faltan.map((x) => `<li>${t(x)}</li>`).join('')}</ul></div>` : ''}${v.solo_generales ? `<p class="tenue pequeno">${t('En tan poco tiempo solo salen las preguntas y los objetivos generales. Con más de 12 minutos salen todos.')}</p>` : ''}<ol class="laminas">${v.laminas.map(lamina).join('')}</ol>`;
    $('#presentar-pptx').href = direccion('pptx');
    $('#presentar-guion').href = direccion('docx');
  } catch (e) { avisar(e.message, 'error'); }
}

Object.assign(acciones, {
  presentar: () => {
    abrir(`<div class="cuerpo"><h2>${t('Presentar tu investigación')}</h2><p class="tenue">${t('Sale de tu plan, de las frases que ya se comprobaron y de tus análisis. RAGIS no escribe nada nuevo: lo que falta te lo dice, y las fuentes van en las notas de cada lámina.')}</p>
      <div class="barra"><div class="segmentado" role="group" aria-label="${t('Qué quieres preparar')}"><button data-accion="presentar-que" data-q="presentacion">${t('Presentación')}</button><button data-accion="presentar-que" data-q="poster">${t('Póster A0')}</button></div>
        <label class="en-linea" id="presentar-minutos">${t('Minutos')} <select name="minutos">${TIEMPOS.map((n) => `<option ${n === s.minutos ? 'selected' : ''}>${n}</option>`).join('')}</select></label></div>
      <div id="presentar-ver" aria-live="polite"></div></div>
      <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button><a class="btn" id="presentar-guion" download>${ico('doc')}${t('Guion en Word')}</a><a class="btn primario" id="presentar-pptx" download>${ico('bajar')}PowerPoint</a></div>`, (d) => {
      $('select', d).addEventListener('change', (e) => { s.minutos = Number(e.target.value); pintar(); });
      pintar();
    }, 'ancho');
  },
  'presentar-que': (b) => { s.que = b.dataset.q; return pintar(); },
});
