// RAGIS · añadir entrevistas: pegadas, de un archivo, de una transcripción con tiempos, de una grabación o de otro programa.
import { $, api, aviso, avisar, esc, externo, ico, IDIOMA, minuto, PROYECTO, t, tamano, tn } from '../js/base.js';
import { puedo } from '../js/compartido.js';
import { abrir, acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { AUDIOS } from '../js/grabacion.js';

const esAudio = (n) => AUDIOS.split(',').some((x) => n.toLowerCase().endsWith(x));
const subir = (ruta, archivo, datos = {}) => { const f = new FormData(); Object.entries(datos).forEach(([k, v]) => f.append(k, v)); f.append('archivo', archivo); return api(ruta, { formulario: f }); };

export async function anadirPropio() {
  let leido = null; // lo que se leyó de un archivo con tiempos: el texto como venía y el minuto de cada frase
  const d = abrir(`<div class="cuerpo"><h2>${t('Añadir una entrevista u otro dato tuyo')}</h2><p class="tenue">${t('Queda aparte de los artículos: Preguntar no lo mezcla con la literatura. RAGIS guarda el texto, no el archivo (salvo una grabación, para escucharla al lado), y no lo envía a ningún sitio salvo que lo elijas para preguntar con un modelo por internet.')}</p>
    <div class="fila"><label class="btn">${ico('subir')}${t('Elegir el archivo')}<input type="file" id="pro-archivo" accept=".docx,.txt,.md,.pdf,.html,.srt,.vtt,.sbv,${AUDIOS}" hidden></label><span class="tenue pequeno crece">${t('Un texto (.docx, .txt, .pdf), una transcripción con tiempos (.srt, .vtt) o la grabación (.m4a, .mp3, .wav).')}</span></div><div id="pro-leido" class="espacio-arriba" aria-live="polite"></div>
    <div class="formulario espacio-arriba"><label class="ancho">${t('Título')}<input id="pro-titulo" maxlength="300"></label><label class="ancho">${t('Texto')}<textarea id="pro-texto" rows="9" placeholder="${t('Pega la transcripción, o elige su archivo')}"></textarea></label></div>
    ${puedo('analizar') ? `<p class="tenue espacio-arriba">${t('¿Ya codificaste en QualCoder, NVivo, ATLAS.ti o MAXQDA?')} <button class="btn mini" data-accion="cod-proyecto">${ico('subir')}${t('Traer un proyecto REFI-QDA')}</button></p><input type="file" id="pro-proyecto" accept=".qdpx" hidden>` : ''}</div>
    <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn" id="pro-directo">${t('Guardar tal cual')}</button><button class="btn primario" id="pro-revisar">${ico('escudo')}${t('Quitar datos personales')}</button></div>`, null, 'ancho');
  $('#pro-proyecto')?.addEventListener('change', (e) => { if (e.target.files[0]) traerProyecto(e.target.files[0]); });
  $('#pro-archivo').addEventListener('change', async (e) => {
    const f = e.target.files[0];
    if (!f) return;
    try {
      if (esAudio(f.name)) { await pasarVoz(f, $('#pro-titulo').value.trim()); return; }
      const r = await subir('/api/propios/leer', f);
      leido = r.marcas?.length ? { texto: r.texto, marcas: r.marcas } : null;
      $('#pro-leido').innerHTML = leido ? loLeido(r) : '';
      $('#pro-titulo').value ||= r.titulo;
      $('#pro-texto').value = r.texto;
    } catch (x) { avisar(x.message, 'error'); }
    e.target.value = '';
  });
  const leer = () => {
    const r = { titulo: $('#pro-titulo').value.trim(), texto: $('#pro-texto').value };
    if (!r.titulo || !r.texto.trim()) { avisar(t('Hacen falta un título y el texto.'), 'error'); return null; }
    return leido && $('#pro-tiempos')?.checked ? { ...r, tiempos: leido } : r;
  };
  $('#pro-directo').addEventListener('click', async () => { const r = leer(); if (!r) return; try { await guardarPropio(r); } catch (e) { avisar(e.message, 'error'); } });
  $('#pro-revisar').addEventListener('click', () => { const r = leer(); if (r) buscarDatos(r, (cambios) => guardarPropio({ ...r, cambios })).catch((e) => avisar(e.message, 'error')); });
}
async function guardarPropio(datos) {
  const { id } = await api('/api/propios', { datos });
  $('#dialogo').close();
  location.hash = `#documento/${id}`;
}
/** Qué trae el archivo con tiempos, y qué venía mal en él. */
function loLeido({ frases, dura, voces, avisos: a }) {
  const mal = [
    a.sin_tiempo && t('Tiempos que no se entienden: {n}. Llevan el de la frase de al lado.', { n: a.sin_tiempo }),
    a.hacia_atras && t('Frases con un tiempo anterior al de la frase de antes: {n}. Se dejan en el orden del archivo.', { n: a.hacia_atras }),
    a.solapadas && t('Frases dichas a la vez que otra: {n}.', { n: a.solapadas }),
    a.repetidas && t('Renglones repetidos de los subtítulos automáticos: {n}. Se han quitado.', { n: a.repetidas }),
  ].filter(Boolean);
  const quien = voces.length ? t('Hablan: {x}.', { x: voces.slice(0, 8).map(esc).join(', ') + (voces.length > 8 ? '…' : '') }) : t('El archivo no dice quién habla. Puedes escribirlo tú al principio de cada renglón: «Ana: …».');
  return aviso(`<strong>${tn(frases, 'frase', 'frases')} · ${minuto(dura || 0)}</strong> ${quien}${mal.length ? `<ul class="sin-margen">${mal.map((x) => `<li>${x}</li>`).join('')}</ul>` : ''}<label class="en-linea"><input type="checkbox" id="pro-tiempos" checked> ${t('Guardar también el minuto de cada frase')}</label>`, 'info');
}

// ------------------------------------------------------------------ datos personales
const TIPOS = { persona: 'persona', lugar: 'lugar', centro: 'centro', correo: 'correo', telefono: 'teléfono', documento: 'documento de identidad', enlace: 'enlace', fecha: 'fecha' };
/** Busca nombres y otros datos en el texto y pregunta qué cambiar. `guardar(cambios)` se encarga del resto. */
export async function buscarDatos({ titulo, texto }, guardar) {
  const { tarea } = await api('/api/propios/revisar', { datos: { titulo, texto } });
  const d = abrir(`<div class="cuerpo"><div class="buscando">${ico('escudo')}<p>${t('Buscando nombres, lugares y otros datos personales…')}</p><progress aria-label="${t('Avance')}" max="100"></progress></div></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button></div>`, null, 'ancho');
  seguir(tarea, (x) => { if (d.open && $('.buscando', d)) { if (x.estado === 'hecha' || x.resultado) revisarCambios(x.resultado, guardar); else d.close(); } }, (x) => { const p = $('.buscando progress', d); if (p) p.value = x.progreso || 0; }, { callada: true });
}
function revisarCambios({ cambios, con_ia: conIa }, guardar) {
  const d = $('#dialogo');
  $('.cuerpo', d).innerHTML = `<h2>${t('Datos personales encontrados')}</h2><p class="tenue">${t('Desmarca lo que no haga falta cambiar y corrige el sustituto si quieres.')} ${conIa ? '' : t('La IA local no estaba disponible: esto es solo lo que se reconoce por su forma.')}</p>
    ${cambios.length ? `<div class="tabla-caja lista-larga"><table class="tabla compacta"><thead><tr><th><span class="oculto-visual">${t('Cambiar')}</span></th><th>${t('En el texto')}</th><th>${t('Pasa a ser')}</th><th>${t('Tipo')}</th><th class="num">${t('Veces')}</th></tr></thead><tbody id="pro-cambios">${cambios.map((x, i) => `<tr data-i="${i}"><td><input type="checkbox" checked aria-label="${esc(x.texto)}"></td><td>${esc(x.texto)}</td><td><input value="${esc(x.por)}" aria-label="${t('Pasa a ser')}"></td><td class="tenue">${t(TIPOS[x.tipo] || x.tipo)}</td><td class="num">${x.veces}</td></tr>`).join('')}</tbody></table></div>` : `<p>${t('No se ha encontrado ninguno.')}</p>`}
    <label class="espacio-arriba">${t('Añade otros, uno por línea: lo que sale en el texto = lo que tiene que poner')}<textarea id="pro-otros" rows="2" placeholder="Don Pepe = [Persona 9]"></textarea></label>${aviso(t('Lee el resultado antes de compartirlo: ningún programa encuentra todo, y a veces una persona se reconoce por lo que cuenta.'), 'info')}`;
  $('.pie-dialogo', d).innerHTML = `<button class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario" id="pro-guardar">${t('Cambiar y guardar')}</button>`;
  $('#pro-guardar').addEventListener('click', async () => {
    const elegidos = [...d.querySelectorAll('#pro-cambios tr')].filter((f) => $('input[type=checkbox]', f).checked).map((f) => ({ texto: cambios[f.dataset.i].texto, por: $('td:nth-child(3) input', f).value.trim() || '[…]' }));
    const otros = $('#pro-otros').value.split('\n').map((l) => l.split('=').map((x) => x.trim())).filter((x) => x.length === 2 && x[0]).map(([texto, por]) => ({ texto, por: por || '[…]' }));
    try { await guardar([...otros, ...elegidos]); } catch (e) { avisar(e.message, 'error'); }
  });
}

// ------------------------------------------------------------------ de la grabación al texto
const IDIOMAS = 'ar,ca,cs,da,de,el,en,es,eu,fi,fr,gl,he,hi,hu,it,ja,ko,nl,no,pl,pt,ro,ru,sv,tr,uk,zh'.split(',');
function losIdiomas() {
  const n = new Intl.DisplayNames([IDIOMA], { type: 'language' });
  return [['', t('Que lo averigüe el modelo')], ...IDIOMAS.map((x) => [x, n.of(x)]).sort((a, b) => a[1].localeCompare(b[1], IDIOMA))];
}
async function pasarVoz(archivo, titulo = '') {
  const v = await api('/api/voz');
  const puestos = v.modelos.filter((m) => m.puesto);
  if (!v.motor || !puestos.length) { modeloDeVoz(v, () => pasarVoz(archivo, titulo)); return; }
  const r = await pedir(t('Pasar la grabación a texto'), [
    { nombre: 'titulo', etiqueta: t('Título'), valor: titulo || archivo.name.replace(/\.[^.]+$/, '').replace(/[_-]/g, ' '), requerido: true, extra: 'maxlength="300"' },
    { nombre: 'idioma', etiqueta: t('En qué idioma hablan'), tipo: 'lista', opciones: losIdiomas(), valor: IDIOMA },
    { nombre: 'modelo', etiqueta: t('Modelo'), tipo: 'lista', opciones: puestos.map((m) => [m.id, m.nombre]) },
  ], t('Pasar a texto'), { descripcion: `${t('Lo hace {m} en este equipo: la grabación no sale de él. Se equivoca con los nombres, las cifras y lo que se dice en voz baja, y no distingue quién habla. Por eso la entrevista entra «por revisar», con la grabación al lado para corregirla.', { m: esc(puestos.length > 1 ? 'Whisper' : puestos[0].nombre) })}</p><p class="tenue">${t('Se guarda una copia de la grabación en la carpeta de datos de RAGIS, que solo puede leer tu usuario. No entra en las copias de seguridad.')}` });
  if (!r) return;
  avisar(t('Guardando la grabación…'));
  const { tarea } = await subir('/api/propios/voz', archivo, r);
  avisar(t('La grabación se está pasando a texto. Puede tardar: mientras, sigue con otra cosa.'), 'info', [t('Ver cómo va'), async () => acciones['ver-tareas']()]);
  seguir(tarea, (x) => {
    if (x.resultado?.id) avisar(t('«{x}» está lista para revisar.', { x: r.titulo }), 'ok', [t('Abrir'), async () => { location.hash = `#documento/${x.resultado.id}`; }]);
    if (location.hash.startsWith('#investigacion/codigos') && !$('#dialogo').open) acciones.recargar();
  }, null, { callada: true });
}
/** Qué modelo hace falta, qué ocupa, de quién es y qué sale del equipo al bajarlo. `alTener`: qué hacer cuando esté. */
export async function modeloDeVoz(estado = null, alTener = null) {
  const v = estado || await api('/api/voz');
  const falta = v.modelos.filter((m) => !m.puesto);
  const deDonde = (m) => externo(`https://huggingface.co/${m.repo}`, `huggingface.co/${esc(m.repo)}`);
  const uno = (m) => `<div class="modelo-voz"><label class="en-linea">${m.puesto || PROYECTO || !v.motor ? '' : `<input type="radio" name="voz" value="${m.id}" ${m.id === falta[0]?.id ? 'checked' : ''}>`}<strong>${esc(m.nombre)}</strong>${m.puesto ? `<span class="estado ok">${t('descargado')}</span>` : ''}</label>
      <p class="tenue pequeno sin-margen">${tamano(m.bytes)} · ${t('licencia {x}', { x: esc(m.licencia) })} · ${t('de OpenAI, en {x}', { x: deDonde(m) })}. ${esc(t(m.para))}${!m.puesto && m.llevaba ? ` ${t('Quedó a medias: {a} de {b}.', { a: tamano(m.llevaba), b: tamano(m.bytes) })}` : ''}</p>${m.puesto && !PROYECTO ? `<button class="btn mini" data-voz-quitar="${m.id}">${ico('borrar')}${t('Borrarlo del equipo')}</button>` : ''}</div>`;
  const d = abrir(`<div class="cuerpo"><h2>${t('Pasar la voz a texto')}</h2>${v.motor ? '' : aviso(t('Pasar la voz a texto dentro de RAGIS solo funciona en un Mac. En otro sistema, hazlo con otro programa y trae aquí su archivo .srt o .vtt.'))}
    ${v.motor && falta.length === v.modelos.length ? aviso(`<strong>${t('Todavía no se puede: falta el modelo de voz.')}</strong> ${t('RAGIS no lo trae y no lo baja sin que tú lo pidas aquí.')}`, 'info') : ''}
    <p class="tenue">${t('Se baja una vez y después funciona sin internet. Al bajarlo, Hugging Face solo recibe la petición de esos archivos: ninguna grabación ni ningún texto sale de este equipo, ni entonces ni al usarlo.')}</p>
    ${v.modelos.map(uno).join('')}${v.sin_red && falta.length ? aviso(t('Está puesto el modo sin red: quítalo en Ajustes para bajar el modelo de voz.')) : ''}
    ${v.motor && falta.length ? `<p class="tenue pequeno">${PROYECTO ? t('Lo baja quien administra el servidor, con esta orden:') : t('También se puede bajar y probar desde la terminal:')} <code>rust-ragis voz descargar ${esc(falta[0].id)}</code></p>` : ''}<div id="voz-avance" aria-live="polite"></div></div>
    <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button>${v.motor && falta.length && !PROYECTO ? `<button class="btn primario" id="voz-bajar" ${v.sin_red ? 'disabled' : ''}>${ico('bajar')}${t('Bajar el modelo')}</button>` : ''}</div>`, null, 'ancho');
  d.querySelectorAll('[data-voz-quitar]').forEach((b) => b.addEventListener('click', async () => {
    if (!(await confirmar(t('¿Borrar el modelo de voz?'), t('Borrar'), t('Las entrevistas que ya pasaste a texto se quedan. Para volver a usarlo habrá que bajarlo otra vez.')))) return;
    try { await api(`/api/voz/modelo/${b.dataset.vozQuitar}`, { metodo: 'DELETE' }); avisar(t('Borrado.'), 'ok'); await modeloDeVoz(); } catch (e) { avisar(e.message, 'error'); }
  }));
  $('#voz-bajar', d)?.addEventListener('click', async (e) => {
    e.target.disabled = true;
    try {
      const { tarea } = await api('/api/voz/modelo', { datos: { id: $('input[name=voz]:checked', d).value } });
      $('#voz-avance', d).innerHTML = `<progress max="100" aria-label="${t('Avance')}"></progress><p class="fila"><span class="crece tenue pequeno"></span><button class="btn mini" data-accion="cancelar-tarea" data-id="${tarea}">${t('Parar')}</button></p><p class="tenue pequeno">${t('Puedes cerrar esta ventana: sigue bajando, y se ve en Tareas.')}</p>`;
      seguir(tarea, (x) => {
        if (x.estado === 'terminada') avisar(t('El modelo de voz está listo.'), 'ok');
        if (!d.open || !$('#voz-avance', d)) return;
        if (x.estado === 'terminada' && alTener) alTener(); else modeloDeVoz(null, alTener);
      }, (x) => { const p = $('#voz-avance progress', d); if (p) { p.value = x.progreso || 0; $('#voz-avance span', d).textContent = x.mensaje; } }, { callada: true });
    } catch (x) { avisar(x.message, 'error'); e.target.disabled = false; }
  });
}

// ------------------------------------------------------------------ proyectos de otros programas
const HACER = { entrevista: 'Añadir como entrevista', articulo: 'Añadir como artículo de la biblioteca', no: 'No traer' };
const PORQUE = { igual: 'es el mismo texto', cambiado: 'el tuyo tiene palabras cambiadas: se queda el tuyo', articulo: 'está en tu biblioteca', parece: 'parece un artículo', ciegas: 'otra persona la está codificando a ciegas; espera a comparar' };
/** Un texto del proyecto y qué hacer con él. */
const destino = (x, i) => ({
  tipo: 'lista', nombre: `t${i}`, ancho: true, valor: x.como,
  etiqueta: `${x.nombre} · ${tn(x.trozos, 'trozo codificado', 'trozos codificados')}${x.porque ? ` · ${t(PORQUE[x.porque])}` : ''}`,
  opciones: x.puede.map((y) => [y, y === 'unir' ? t('Juntar lo codificado con «{x}», que ya tienes', { x: x.con }) : t(HACER[y])]),
});
const contar = (v) => v.filter((x) => x[0]).map((x) => tn(...x)).join(' · ');
/** Primero dice qué traería y qué haría con cada texto; se guarda solo si se acepta. */
async function traerProyecto(archivo) {
  try {
    if (archivo.size > 300 * 1024 * 1024) throw new Error(t('«{x}» pesa {n}, y RAGIS lee proyectos de hasta 300 MB. Casi todo suele ser audio, vídeo o imágenes, que no se traen: en el otro programa, haz una copia del proyecto sin ellos y expórtala.', { x: archivo.name, n: tamano(archivo.size) }));
    const x = await subir('/api/propios/proyecto/mirar', archivo);
    const nuevos = contar([[x.codigos, 'código', 'códigos'], [x.memos, 'memo', 'memos']]);
    const notas = [
      nuevos && `<strong>${t('Se añaden: {x}.', { x: nuevos })}</strong>`,
      x.ya_estaban && t('En los textos que ya tienes solo se suma: sus palabras, tus códigos y tus notas se quedan como están.'),
      x.otras && t('PDF, imágenes, audios o textos vacíos: {n}. No se traen.', { n: x.otras }),
      x.otra_definicion && t('Códigos que ya tienes con otra definición: {n}. Se queda la tuya.', { n: x.otra_definicion }),
      x.sin_codigo && t('Trozos con un código que no está en el proyecto: {n}. Se traen sin él.', { n: x.sin_codigo }),
      x.sin_sitio && t('Trozos codificados que no se pueden situar en su texto: {n}. No se traen.', { n: x.sin_sitio }),
      x.personas > 1 && t('Codificaron {n} personas: cada código queda con el nombre de quien lo puso, pero todos juntos. No sirve para medir el acuerdo entre ellas.', { n: x.personas }),
      t('RAGIS no busca aquí nombres ni otros datos personales. Quítalos antes en el otro programa, o después con «Corregir el texto» en cada entrevista.'),
    ].filter(Boolean);
    const r = await pedir(t('Traer «{x}»', { x: archivo.name }), x.textos.map(destino), t('Traer'), { descripcion: notas.join('</p><p class="tenue">') });
    if (r === null) return;
    const h = await subir('/api/propios/proyecto', archivo, { elige: JSON.stringify(Object.fromEntries(x.textos.map((_, i) => [i, r[`t${i}`]]))) });
    const hecho = contar([[h.entrevistas, 'entrevista', 'entrevistas'], [h.articulos, 'artículo', 'artículos'], [h.codigos, 'código', 'códigos'], [h.recortes, 'recorte', 'recortes'], [h.memos, 'memo', 'memos'], [h.sumados, 'recorte tuyo con algo más', 'recortes tuyos con algo más']]);
    avisar(hecho ? t('Se ha añadido: {x}.', { x: hecho }) : t('Todo lo que elegiste ya estaba aquí: no ha cambiado nada.'), hecho ? 'ok' : '');
    acciones.recargar();
  } catch (e) { avisar(e.message, 'error'); }
}
Object.assign(acciones, { 'cod-propio': anadirPropio, 'cod-proyecto': () => $('#pro-proyecto').click() });
