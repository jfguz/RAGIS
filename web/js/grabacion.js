// RAGIS · la grabación de una entrevista al lado de su texto: oírla desde cualquier frase, corregir escuchando y sacar la transcripción.
import { $, $$, api, aviso, dia, enDocumento, esc, ico, IDIOMA, menu, minuto, t } from './base.js';
import { puedo } from './compartido.js';
import { pedir } from './dialogos.js';
import { callar } from './lector.js';

const RITMOS = [0.5, 0.75, 1, 1.25, 1.5, 2];
let ritmo = 1;
const mandos = (id, extra = '') => `<audio controls preload="metadata" src="/api/propios/${id}/audio" aria-label="${t('La grabación')}"></audio>
  <label class="en-linea">${t('Velocidad')}<select class="ritmo">${RITMOS.map((x) => `<option value="${x}" ${x === ritmo ? 'selected' : ''}>${x.toLocaleString(IDIOMA)}×</option>`).join('')}</select></label>${extra}`;
function montar(caja) {
  const a = $('audio', caja);
  const poner = () => { a.playbackRate = ritmo; };
  a.addEventListener('loadedmetadata', poner);
  a.addEventListener('play', callar); // la voz que lee el texto, a la vez, no se entiende
  $('.ritmo', caja).addEventListener('change', (e) => { ritmo = Number(e.target.value); poner(); });
  return a;
}
function desde(a, ms) {
  const ir = () => { a.currentTime = ms / 1000; return a.play(); };
  // hasta que no se sabe cuánto dura no se puede saltar
  if (a.readyState >= 1) return ir();
  a.load();
  return new Promise((listo) => { a.addEventListener('loadedmetadata', () => listo(ir()), { once: true }); });
}

/** En qué letra del texto entero empieza cada renglón que tiene minuto: { letra → milésimas }. */
export function renglones(letras, marcas) {
  const v = new Map();
  for (const m of marcas) {
    let a = m.desde;
    while (a > 0 && letras[a - 1] !== '\n') a -= 1;
    if (!v.has(a)) v.set(a, m.inicio);
  }
  return v;
}
/** El minuto delante de un renglón. No es texto: no se copia ni se subraya, y no cambia el sitio de nada. */
export const marcaMinuto = (ms, suena) => (suena ? `<button class="minuto" tabindex="-1" data-accion="doc-oir" data-ms="${ms}" data-m="${minuto(ms)}" aria-label="${t('Oír desde el minuto {m}', { m: minuto(ms) })}"></button>` : `<span class="minuto" data-m="${minuto(ms)}"></span>`);

/** Los mandos de la grabación encima del texto. Mientras suena, señala por qué renglón va. */
export function barraAudio(caja, id, texto) {
  caja.innerHTML = `<div class="barra-audio">${mandos(id)}</div>`;
  const a = montar(caja);
  a.addEventListener('error', () => { caja.innerHTML = aviso(t('Este navegador no sabe hacer sonar esa grabación. Prueba con otro, o añádela otra vez como .m4a o .mp3.')); });
  a.addEventListener('timeupdate', () => {
    const v = $$('.minuto', texto);
    const va = v.findLast((x) => Number(x.dataset.ms) <= a.currentTime * 1000);
    v.forEach((x) => x.classList.toggle('suena', x === va && !a.paused));
  });
  const oir = (ms) => desde(a, ms);
  // con el teclado: «o» desde el primer renglón que se ve
  texto.setAttribute('aria-keyshortcuts', 'o');
  texto.addEventListener('keydown', (e) => {
    if (e.key !== 'o' || e.metaKey || e.ctrlKey || e.altKey) return;
    e.preventDefault();
    if (!a.paused) { a.pause(); return; }
    const arriba = texto.getBoundingClientRect().top;
    oir(Number($$('.minuto', texto).find((x) => x.getBoundingClientRect().bottom > arriba + 10)?.dataset.ms) || 0);
  });
  return { oir, parar: () => a.pause() };
}

/** Lo que hay que saber de la grabación, bajo el título. */
export function estadoGrabacion(v) {
  const g = v?.grabacion;
  if (!g?.modelo) return '';
  if (g.revisada) return `<p class="tenue pequeno">${t('La transcribió {m}. Revisada el {d}{q}.', { m: esc(g.modelo), d: dia(g.revisada), q: g.quien ? ` · ${esc(g.quien)}` : '' })} <button class="btn mini fantasma" data-accion="doc-revisada" data-si="">${t('Volver a dejarla por revisar')}</button></p>`;
  const dudas = g.dudas.slice(0, 12).map(([a]) => (v.suena ? `<button class="btn mini" data-accion="doc-oir" data-ms="${a}">${minuto(a)}</button>` : `<span class="estado">${minuto(a)}</span>`)).join(' ');
  return aviso(`<strong>${t('Por revisar')}</strong> · ${t('La transcribió {m}, un programa: puede haber palabras cambiadas o que falten, y no dice quién habla. Escúchala y corrígela antes de codificarla o citarla.', { m: esc(g.modelo) })}
    ${dudas ? `<p class="sin-margen">${t('Donde menos seguro estaba:')} ${dudas}${g.dudas.length > 12 ? ' …' : ''}</p>` : ''}<div class="fila espacio-arriba"><button class="btn mini primario" data-accion="doc-revisada" data-si="1">${ico('ok')}${t('Dar por revisada')}</button></div>`);
}

/** Lo que se puede hacer con los tiempos y con el audio. */
export function menuGrabacion(id, v) {
  const ruta = (f) => `/api/propios/${id}/transcripcion?formato=${f}&idioma=${IDIOMA}`;
  const uno = (f, n, d) => `<a class="opcion" href="${ruta(f)}" download>${ico('bajar')}<span>${n}<small>${t(d)}</small></span></a>`;
  const sacar = v?.marcas.length && puedo('exportar') ? menu(`${ico('bajar')}${t('Exportar')}`, uno('vtt', '.vtt', 'Con tiempos y quién habla') + uno('srt', '.srt', 'Subtítulos, para cualquier reproductor') + uno('csv', 'CSV', 'Una fila por frase, con sus tiempos') + `<hr>${enDocumento(ruta)}`, 'btn', '') : '';
  return `${sacar}${menu(t('Más'), `<button class="opcion" data-accion="doc-datos-personales">${ico('escudo')}<span>${t('Quitar datos personales')}<small>${t('Nombres, lugares, teléfonos… en el texto ya guardado')}</small></span></button>
    <label class="opcion">${ico('subir')}<span>${v?.suena ? t('Cambiar la grabación') : t('Añadir la grabación')}<small>${t('Para escucharla al lado del texto')}</small></span><input type="file" id="doc-grabacion" accept="${AUDIOS}" hidden></label>
    ${v?.suena ? `<button class="opcion peligro" data-accion="doc-quitar-audio">${ico('borrar')}<span>${t('Borrar la grabación')}<small>${t('El texto se queda')}</small></span></button>` : ''}`, 'btn', '')}`;
}
export const AUDIOS = '.wav,.mp3,.m4a,.mp4,.mov,.aac,.flac,.ogg,.oga,.opus';

/** El texto para corregirlo, con la grabación en el mismo sitio. `pasajes`: los del documento; `texto`: ellos, unidos por un salto. */
export async function pedirCorreccion(id, texto, pasajes, v) {
  const suena = v?.suena && v.marcas.length;
  const campos = [{ nombre: 'texto', etiqueta: t('Texto'), tipo: 'texto', filas: suena ? 14 : 16, valor: texto }];
  if (suena) campos.unshift({ tipo: 'nota', html: `<div class="barra-audio">${mandos(id, `<button type="button" class="btn mini" id="oir-cursor" aria-keyshortcuts="Alt+P">${ico('oir')}${t('Oír desde el cursor')}</button>`)}</div><p>${t('Pon el cursor en una frase y pulsa Alt + P para oírla; otra vez, para parar. Para decir quién habla, empieza su renglón con el nombre: «Ana: …».')}</p>` });
  const espera = pedir(t('Corregir el texto'), campos, t('Guardar'), { descripcion: t('Para una errata o un nombre que se escapó: los recortes y sus códigos se quedan en su sitio. Lo de antes puede seguir en las copias de seguridad, en tus notas y memos, y en lo que ya preguntaste.') });
  if (suena) escuchar($('#dialogo'), sitiosEnTexto(pasajes, v.marcas));
  return espera;
}
/** Dónde cae cada frase en el cuadro de texto (entre pasajes hay un salto, no dos), en posiciones de JavaScript. */
export function sitiosEnTexto(pasajes, marcas) {
  const [v, orden] = [[], [...marcas].sort((a, b) => a.desde - b.desde)];
  let [letra, puesto, k] = [0, 0, 0];
  for (const p of pasajes) {
    const letras = [...p.texto];
    let [en, i] = [puesto, 0];
    for (; k < orden.length && orden[k].desde < letra + letras.length + 2; k += 1) {
      for (; i < orden[k].desde - letra && i < letras.length; i += 1) en += letras[i].length;
      v.push({ en, ms: orden[k].inicio });
    }
    letra += letras.length + 2;
    puesto += p.texto.length + 1;
  }
  return v;
}
/** Al escribir, el sitio de las frases que vienen detrás se corre lo mismo. */
export function correr(sitios, antes, ahora) {
  let a = 0;
  while (a < antes.length && a < ahora.length && antes[a] === ahora[a]) a += 1;
  const mas = ahora.length - antes.length;
  for (const x of sitios) if (x.en > a) x.en = Math.max(a, x.en + mas);
}
function escuchar(d, sitios) {
  const [a, area] = [montar(d), $('textarea[name=texto]', d)];
  let antes = area.value;
  area.addEventListener('input', () => { correr(sitios, antes, area.value); antes = area.value; });
  const alternar = () => { if (!a.paused) a.pause(); else desde(a, sitios.findLast((x) => x.en <= area.selectionStart)?.ms || 0); };
  $('#oir-cursor', d).addEventListener('click', () => { alternar(); area.focus(); });
  d.addEventListener('keydown', (e) => { if (e.altKey && e.code === 'KeyP' && a.isConnected) { e.preventDefault(); alternar(); } });
  d.addEventListener('close', () => a.pause(), { once: true });
  area.focus();
  area.setSelectionRange(0, 0);
  area.scrollTop = 0;
}
