// RAGIS · Verificar → Poner las citas: el documento de la persona, con sus claves, vuelve con las citas y la lista escritas.
import { $, api, aviso, avisar, esc, ico, t, tn, tServidor } from '../js/base.js';
import { acciones } from '../js/dialogos.js';
import { estiloGuardado, ponerEstilos } from '../js/estilos.js';
import { panelWord } from './panel_word.js';
import { despues, estado, esWord, mirar, opciones, poner } from './citar_word.js';

const s = { claves: [], r: null };
const TIPOS = { docx: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', odt: 'application/vnd.oasis.opendocument.text' };

export default async function citar(c) {
  s.r = null;
  c.innerHTML = `<form id="form-citar" class="panel"><h2>${t('Poner las citas en tu documento')}</h2>
      <p class="tenue">${t('Escribe en tu Word con la clave de cada obra. RAGIS te devuelve el mismo documento, con tu formato, con las citas y la lista de referencias escritas en el estilo que te pidan.')} ${t('El archivo no sale de tu equipo y no se guarda.')}</p>
      <p class="tenue">${t('Si ya tiene citas de RAGIS o de Zotero, súbelo igual: aquí se cambian a otro estilo cuando quieras.')}</p>
      <table class="tabla compacta ejemplos-cita"><thead><tr><th>${t('Tú escribes')}</th><th>${t('Queda, en APA')}</th></tr></thead><tbody>
        <tr><td><code>[@steger2006, p. 82]</code></td><td>(Steger et al., 2006, p. 82)</td></tr>
        <tr><td><code>@steger2006</code></td><td>Steger et al. (2006)</td></tr>
        <tr><td><code>[${t('véase')} @frankl1946; @steger2006]</code></td><td>(${t('véase')} Frankl, 1946; Steger et al., 2006)</td></tr>
        <tr><td><code>[-@steger2006]</code></td><td>(2006)</td></tr>
        <tr><td><code>[@bibliografia]</code></td><td>${t('Aquí va la lista de referencias')}</td></tr></tbody></table>
      <div class="formulario espacio-arriba"><label>${t('Tu documento')}<input type="file" name="archivo" required accept=".docx,.odt,.md,.qmd,.txt"><small class="tenue">${t('Word, OpenDocument, Markdown o Quarto')}</small></label></div>
      <div id="citar-word" class="espacio-arriba" aria-live="polite" hidden></div>
      <div id="citar-estilo" class="espacio-arriba"></div>
      <div id="citar-opciones" class="espacio-arriba" hidden>${opciones()}</div>
      <div class="barra espacio-arriba"><button class="btn primario">${ico('cita')}<span>${t('Poner las citas')}</span></button></div></form>
    <div id="citar-resultado" aria-live="polite"></div>
    <section class="panel espacio-arriba"><h2>${t('Buscar una clave')}</h2><label class="oculto-visual" for="buscar-clave">${t('Autor, título o año')}</label>
      <input type="search" id="buscar-clave" placeholder="${t('Autor, título o año')}" autocomplete="off"><ul class="lista espacio-arriba" id="lista-claves"></ul></section><div id="panel-word"></div>`;
  $('#form-citar').archivo.addEventListener('change', elegido);
  ponerEstilos($('#citar-estilo')).catch((e) => avisar(e.message, 'error'));
  panelWord($('#panel-word')).catch((e) => avisar(e.message, 'error'));
  ({ claves: s.claves } = await api('/api/bibliografia/claves'));
  if (!$('#buscar-clave')) return;
  $('#buscar-clave').addEventListener('input', (e) => pintarClaves(e.target.value));
  pintarClaves('');
  $('#form-citar').addEventListener('submit', enviar);
}

function elegido(e) {
  const [a] = e.target.files;
  const f = e.target.form;
  s.r = null;
  $('#citar-resultado').innerHTML = '';
  $('#citar-word').hidden = $('#citar-opciones').hidden = !esWord(a);
  $('.btn.primario span', f).textContent = t('Poner las citas');
  if (esWord(a)) mirar(a, f, $('#citar-word'));
}

const llano = (x) => x.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
function pintarClaves(q) {
  const partes = llano(q).split(/\s+/).filter(Boolean);
  const v = s.claves.filter((x) => { const y = llano(`${x.clave} ${x.cita} ${x.titulo}`); return partes.every((p) => y.includes(p)); });
  $('#lista-claves').innerHTML = v.slice(0, 12).map((x) => `<li class="fila"><button class="btn mini" data-accion="copiar" data-texto="[@${esc(x.clave)}]" title="${t('Copiar')}">${ico('copiar')}<code>${esc(x.clave)}</code></button><span class="crece"><strong>${esc(x.cita)}</strong> <span class="tenue">${esc(x.titulo)}</span></span></li>`).join('')
    + (v.length > 12 ? `<li class="tenue pequeno">${t('y {n} más: escribe algo para encontrarla.', { n: v.length - 12 })}</li>` : '') || `<li class="tenue">${t('Ninguna obra de tu biblioteca coincide.')}</li>`;
}

async function enviar(e) {
  e.preventDefault();
  const f = e.target;
  const b = $('.btn.primario', f);
  const g = estiloGuardado();
  const como = { estilo: $('[name=estilo]', f)?.value || g.estilo, idioma: $('[name=idioma]', f)?.value || g.idioma };
  const [archivo] = f.archivo.files;
  const vivas = esWord(archivo) && f.vivas.checked;
  b.disabled = true;
  try {
    if (vivas) {
      s.r = await poner(archivo, f, como);
    } else {
      const d = new FormData();
      Object.entries(como).forEach(([k, v]) => d.append(k, v));
      d.append('archivo', archivo);
      s.r = await api('/api/citar', { formulario: d });
    }
    s.r.vivas = vivas;
    pintar();
  } catch (x) {
    $('#citar-resultado').innerHTML = aviso(esc(x.message), 'error');
  }
  b.disabled = false;
}

function pintar() {
  const r = s.r;
  const caja = $('#citar-resultado');
  if (!caja) return;
  caja.innerHTML = `<section class="panel espacio-arriba"><div class="fila"><h2 class="crece">${t('{a} y {b} en la lista · {e}', { a: tn(r.citas.filter((x) => !x.estado || x.estado === 'viva').length, 'cita puesta', 'citas puestas'), b: tn(r.lista.length, 'obra', 'obras'), e: esc(r.estilo) })}</h2><button class="btn primario" data-accion="citar-bajar">${ico('bajar')}${t('Descargar el documento')}</button></div>
    ${r.desconocidas.length ? aviso(`<strong>${t('Estas claves no están en tu biblioteca y se quedaron como estaban:')}</strong><ul class="lista">${r.desconocidas.map((x) => `<li><code>@${esc(x.clave)}</code>${x.veces > 1 ? ` (${x.veces})` : ''}${x.parecidas.length ? ` · ${t('¿Querías decir…?')} ${x.parecidas.map((p) => `<code>${esc(p)}</code>`).join(' ')}` : ''}</li>`).join('')}</ul>`) : ''}
    ${r.avisos.map((x) => aviso(esc(tServidor(x)))).join('')}
    ${r.vivas ? despues() : ''}
    <details ${r.citas.length > 12 ? '' : 'open'}><summary>${t('Lo que cambió')}</summary><table class="tabla compacta"><thead><tr><th>${t('Decía')}</th><th>${t('Dice')}</th></tr></thead><tbody>${r.citas.map((x) => `<tr><td><code>${esc(x.antes)}</code></td><td>${esc(x.despues)}${estado(x)}</td></tr>`).join('')}</tbody></table></details>
    <details><summary>${t('La lista de referencias')}</summary><ol class="lista-referencias">${r.lista.map((x) => `<li>${x}</li>`).join('')}</ol></details></section>`;
}

function bajar() {
  const { archivo, nombre } = s.r;
  const b = Uint8Array.from(atob(archivo), (c) => c.charCodeAt(0));
  const u = URL.createObjectURL(new Blob([b], { type: TIPOS[nombre.split('.').pop()] || 'text/plain;charset=utf-8' }));
  const a = Object.assign(document.createElement('a'), { href: u, download: nombre });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(u), 5000);
}
Object.assign(acciones, { 'citar-bajar': bajar });
