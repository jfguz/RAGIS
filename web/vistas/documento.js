// RAGIS · un documento: a la izquierda su ficha, notas y lo que se sacó de él; a la derecha, el PDF.
import { puedo } from '../js/compartido.js';
import { $, $$, anioDe, apellidos, api, avisar, aviso, cabecera, citaCorta, dia, enlaceDoi, entero, esc, externo, firmas, ico, leerAnio, menu, minuto, normal, PATRON_ANIO, t, tn, tServidor, vacio, deLaPestana, pestanas, entreComillas } from '../js/base.js';
import { barraDeTexto, botonTesis, chips, codigos, elegirCodigos, unirRenglones } from '../js/codigos.js';
import { acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { cuentas, declara } from './cuentas.js';
import { opcionApuntes } from '../js/apuntes.js';
import { DONDE, identidad, tablaFicha } from '../js/ficha.js';
import { ficha, guardarCita, olvidar } from '../js/fuente.js';
import { seContradice } from '../js/interna.js';
import { barraAudio, estadoGrabacion, marcaMinuto, menuGrabacion, pedirCorreccion, renglones } from '../js/grabacion.js';
import { dondeSeUsan, elegir, seleccion } from '../js/seleccion.js';
import { callar, htmlPasajes, lector, rangosDe } from '../js/lector.js';
import { otrasVias } from '../js/pedirlo.js';
import { visor } from '../js/visor.js';
import { buscarDatos } from './entrevistas.js';
import { deUnDocumento } from './ideas.js';

export const CLASES = [['article', 'Artículo'], ['book', 'Libro'], ['chapter', 'Capítulo'], ['thesis', 'Tesis'], ['conference', 'Congreso'], ['report', 'Informe']];
const s = { d: null, visor: null, pdf: null, lector: null, pestana: 'ficha', q: '', voz: null, audio: null };
const PESTANAS = [['ficha', 'Ficha'], ['ideas', 'Ideas'], ['recortes', 'Notas y recortes'], ['texto', 'Texto'], ['cifras', 'Cifras'], ['relacionados', 'Relacionados']];
const doc = () => s.d.documento;
export const LECTURAS = [['', 'Sin marcar'], ['por_leer', 'Por leer'], ['leyendo', 'Leyendo'], ['leido', 'Leído'], ['citado', 'Citado']];

export default async function documento(v, arg) {
  const m = /^(\d+)(?:\/(p|z|r)(\d+))?/.exec(arg || '');
  if (!m) { location.hash = '#biblioteca'; return; }
  const antes = s.d?.documento.id;
  s.d = await ficha(Number(m[1]), true);
  await leerVoz();
  callar();
  [s.visor, s.pdf, s.lector, s.audio] = [null, null, null, null];
  if (antes !== s.d.documento.id && s.pestana !== 'cifras') s.pestana = s.d.documento.propio || m[2] === 'r' ? 'recortes' : 'ficha';
  const d = doc();
  v.classList.add('ancha');
  v.innerHTML = `<a class="migas" href="#biblioteca">${ico('atras')}${t('Biblioteca')}</a>
    <div class="dos-paneles con-lectura documento"><section id="doc-datos"></section><aside class="panel-lectura" id="lectura" aria-label="PDF"><div class="cuerpo-panel"><div id="visor-doc"></div><div id="lector-doc" hidden></div></div></aside></div>`;
  pintar();
  if (d.propio) { leerPropio(); return; }
  if (!s.d.paginas_pdf) { sinPdf(); return; }
  let inicio = m[2] === 'p' ? Number(m[3]) : 1;
  let zonas = null;
  if (m[2] === 'z') {
    const z = await api(`/api/documentos/${d.id}/zona?pasaje=${m[3]}`).catch(() => null);
    if (z?.pagina) { inicio = z.pagina; if (z.zonas.length) zonas = { pagina: z.pagina, rects: z.zonas }; }
  }
  s.pdf = visor($('#visor-doc'), { paginas: s.d.paginas_pdf, inicio, zonas, pagina: (n, a) => `/api/documentos/${d.id}/pagina/${n}?ancho=${a}`, pdf: `/api/documentos/${d.id}/original`, extra: s.d.pasajes.length ? `<button class="btn mini" data-accion="doc-como-texto">${ico('oir')}${t('Leer su texto')}</button>` : '',
    renglones: async (n) => (await api(`/api/documentos/${d.id}/renglones/${n}`)).renglones, alMarca: verRecorte });
  // ir a una página o señalar un trozo es siempre en el PDF: si se estaba leyendo el texto, vuelve a él
  s.visor = { ...s.pdf, ir: (n) => { comoTexto(false); s.pdf.ir(n); }, marcar: (z) => { comoTexto(false); s.pdf.marcar(z); } };
  barraDeTexto($('#visor-doc'), s.pdf.leer, DE_TEXTO());
  await subrayar();
  if (m[2] === 'r') verRecorte(Number(m[3]), true);
}

// ------------------------------------------------------------------ elegir texto: recorte, código, nota o copia
async function guardarRecorte(x, datos = {}) {
  await api(`/api/documentos/${doc().id}/recortes`, { datos: { texto: x.texto, pagina: x.pagina || null, desde: x.desde, hasta: x.hasta, ...datos } });
  s.pestana = 'recortes';
  pintar();
  await subrayar();
}
const DE_TEXTO = () => [
  [t('Guardar'), 'guardar', async (x) => { await guardarRecorte(x); avisar(doc().propio ? t('Recorte guardado.') : t('Recorte guardado con su página.'), 'ok'); }],
  [t('Con código'), 'etiqueta', async (x) => { const r = await elegirCodigos({ texto: x.texto, nota: '' }); if (r) await guardarRecorte(x, r); }],
  [t('Copiar con su cita'), 'copiar', async (x) => { await navigator.clipboard.writeText(`${entreComillas(x.texto)} ${citaCorta(doc(), x.pagina, minutosDe(x))}`); avisar(t('Copiado.'), 'ok'); }],
];
async function subrayar() {
  const id = doc().id;
  if (s.visor) { const { marcas } = await api(`/api/documentos/${id}/marcas`); if (doc().id === id) s.visor?.subrayar(marcas); } else if (doc().propio) pintarPropio();
  await marcarTexto();
}
/** Lleva a un recorte: su ficha a la izquierda y, si hace falta, su sitio en el PDF. */
function verRecorte(id, ir = false) {
  if (s.pestana !== 'recortes') { s.pestana = 'recortes'; pintar(); }
  setTimeout(() => {
    const f = $(`#recorte-${id}`);
    if (!f) return;
    f.scrollIntoView({ block: 'center' });
    f.classList.add('elegido');
    setTimeout(() => f.classList.remove('elegido'), 2500);
    if (ir) $('[data-accion=doc-ver-recorte]', f)?.click();
  }, 350);
}

// ------------------------------------------------------------------ datos propios: el texto entero, para codificarlo
/** El minuto de cada frase de una entrevista, y lo que se sabe de su grabación. */
async function leerVoz() { s.voz = doc().propio ? await api(`/api/propios/${doc().id}/tiempos`) : null; }
/** Cuándo se dice lo elegido: del principio de la primera frase que toca al final de la última. */
function minutosDe({ desde, hasta }) {
  const v = (s.voz?.marcas || []).filter((m) => m.desde < hasta && m.hasta > desde);
  return v.length ? [Math.min(...v.map((m) => m.inicio)), Math.max(...v.map((m) => m.fin))] : null;
}
function leerPropio() {
  const c = $('#lectura .cuerpo-panel');
  c.innerHTML = '<div id="audio-doc"></div><div id="lector-doc"></div>';
  s.lector = lector($('#lector-doc'), { html: '', id: 'texto-propio' });
  if (s.voz.suena) s.audio = barraAudio($('#audio-doc'), doc().id, s.lector.texto);
  pintarPropio();
  barraDeTexto(c, (r) => {
    // el sitio en el texto entero, en caracteres: la misma frase puede estar dicha dos veces
    const comienzos = comienzosDe(s.d.pasajes);
    let [desde, hasta] = [null, 0];
    $$('.parrafo', c).forEach((x, i) => {
      if (!r.intersectsNode(x)) return;
      const hastaAqui = (nodo, punto, siNo) => { if (!x.contains(nodo)) return siNo; const z = document.createRange(); z.selectNodeContents(x); z.setEnd(nodo, punto); return [...z.toString()].length; };
      desde ??= comienzos[i] + hastaAqui(r.startContainer, r.startOffset, 0);
      hasta = comienzos[i] + hastaAqui(r.endContainer, r.endOffset, [...s.d.pasajes[i].texto].length);
    });
    const letras = [...s.d.pasajes.map((p) => p.texto).join('\n\n')];
    while (desde < hasta && /\s/.test(letras[desde])) desde += 1;
    while (desde < hasta && /\s/.test(letras[hasta - 1])) hasta -= 1;
    return { texto: letras.slice(desde ?? 0, hasta).join(''), pagina: null, desde, hasta };
  }, DE_TEXTO());
}
/** Dónde empieza cada pasaje en el texto entero, en caracteres: entre cada dos hay una línea en blanco. */
const comienzosDe = (pasajes) => { let n = 0; return pasajes.map((p) => { const a = n; n += [...p.texto].length + 2; return a; }); };
async function pintarPropio() {
  const d = doc();
  const [{ recortes }, { codigos: cs }] = await Promise.all([api(`/api/documentos/${d.id}/recortes`), codigos()]);
  const c = $('#texto-propio');
  if (!c || doc().id !== d.id) return;
  const color = (r) => cs.find((x) => x.id === r.codigos[0])?.color ?? '';
  const comienzos = comienzosDe(s.d.pasajes);
  const minutos = renglones([...s.d.pasajes.map((p) => p.texto).join('\n\n')], s.voz.marcas);
  c.classList.toggle('con-minutos', minutos.size > 0);
  const con = recortes.filter((r) => r.sitio).map((r) => ({ id: r.id, sitio: r.sitio, color: color(r) }));
  s.lector.textoNuevo(s.d.pasajes.map((p, i) => `<p class="parrafo texto">${pintado(p.texto, con, comienzos[i], minutos)}</p>`).join(''));
}
/** El texto con sus recortes subrayados y el minuto delante de cada renglón; donde se pisan dos recortes, manda el primero. */
function pintado(texto, recortes, comienzo, minutos) {
  const letras = [...texto];
  const de = new Array(letras.length).fill(null);
  for (const r of recortes) for (let k = Math.max(0, r.sitio[0] - comienzo); k < Math.min(letras.length, r.sitio[1] - comienzo); k += 1) de[k] ??= r;
  let h = '';
  for (let i = 0; i < letras.length;) {
    if (minutos.has(comienzo + i)) h += marcaMinuto(minutos.get(comienzo + i), s.voz.suena);
    let j = i + 1;
    while (j < letras.length && de[j] === de[i] && !minutos.has(comienzo + j)) j += 1;
    const x = esc(letras.slice(i, j).join(''));
    h += de[i] ? `<mark class="recorte-propio ${de[i].color === '' ? '' : `c${de[i].color}`}" data-accion="doc-marca" data-id="${de[i].id}">${x}</mark>` : x;
    i = j;
  }
  return h;
}

// ------------------------------------------------------------------ el texto, para leerlo a gusto y escucharlo
function ponerLector(c, extra = '') {
  s.lector = lector(c, { html: htmlPasajes(s.d.pasajes), extra, rotulo: t('Texto del documento') });
  barraDeTexto(c, (r) => {
    const suyos = $$('.parrafo', s.lector.texto).filter((p) => r.intersectsNode(p));
    const trozo = (p) => { const x = document.createRange(); x.selectNodeContents(p); if (p.contains(r.startContainer)) x.setStart(r.startContainer, r.startOffset); if (p.contains(r.endContainer)) x.setEnd(r.endContainer, r.endOffset); return x.toString().trim(); };
    return { texto: suyos.map(trozo).filter(Boolean).join('\n\n'), pagina: Number(suyos[0]?.dataset.pagina) || null };
  }, DE_TEXTO());
  return marcarTexto();
}
async function marcarTexto() {
  const [l, id] = [s.lector, doc().id];
  if (!l || doc().propio) return;
  const { recortes } = await api(`/api/documentos/${id}/recortes`);
  if (s.lector === l && doc().id === id) l.subrayar(rangosDe(l.texto, recortes));
}
/** Cambia entre las páginas del PDF y su texto, y se queda en la misma página. */
async function comoTexto(si) {
  const [pdf, c] = [$('#visor-doc'), $('#lector-doc')];
  if (!c || c.hidden === !si) return;
  const pagina = si ? s.visor.enPagina() : enPaginaDelTexto();
  if (!si) callar();
  [pdf.hidden, c.hidden] = [si, !si];
  if (si && !s.lector) await ponerLector(c, `<button class="btn mini" data-accion="doc-como-pdf">${ico('pdf')}${t('Ver el PDF')}</button>`);
  if (!si) { if (pagina) s.pdf.ir(pagina, false); return; }
  const [caja, marca] = [s.lector.texto, $$('.marca-pagina', c).findLast((x) => Number(x.dataset.pagina) <= pagina)];
  if (marca) caja.scrollTop += marca.getBoundingClientRect().top - caja.getBoundingClientRect().top - 8;
}
function enPaginaDelTexto() {
  const arriba = s.lector.texto.getBoundingClientRect().top + 40;
  return Number($$('[data-pagina]', s.lector.texto).findLast((x) => x.getBoundingClientRect().top <= arriba)?.dataset.pagina) || 0;
}

function sinPdf() {
  const d = doc();
  const lectura = $('#lectura .cuerpo-panel');
  const referencia = d.tipo === 'referencia';
  const falta = vacio('pdf', referencia ? t('Solo tienes la referencia') : t('Falta el archivo original'), referencia ? t('Con el PDF podrás preguntarle, buscar dentro y sacar sus datos a una matriz.') : t('El texto está en RAGIS y se puede preguntar, pero no hay PDF que mostrar.'),
    `${d.doi ? `<button class="btn primario" data-accion="doc-abierto">${ico('mundo')}${t('Buscar su PDF abierto')}</button>` : ''}<label class="btn">${ico('subir')}${t('Elegir el archivo')}<input type="file" id="doc-archivo" accept=".pdf,.docx,.txt,.md,.html" hidden></label>${d.doi ? externo(enlaceDoi(d.doi), `${ico('enlace')}${t('Ver en la revista')}`, 'btn') : ''}${referencia ? otrasVias(d, s.d.por_biblioteca) : ''}`);
  const resumen = (d.resumen ? `<h3 class="subtitulo-panel">${t('Resumen')}</h3><div class="texto lectura">${esc(d.resumen)}</div>` : '');
  lectura.innerHTML = referencia ? falta + resumen : `<div id="lector-doc"></div><details class="sin-original"><summary>${t('Falta el archivo original')}</summary>${falta}</details>`;
  if (!referencia) ponerLector($('#lector-doc'));
  $('#doc-archivo').addEventListener('change', async (e) => {
    const f = new FormData();
    f.append('archivo', e.target.files[0]);
    lectura.innerHTML = `<div class="buscando">${ico('pdf', 'grande')}<p>${t('Leyendo el archivo…')}</p><progress aria-label="${t('Avance')}"></progress></div>`;
    try { await api(`/api/documentos/${d.id}/archivo`, { formulario: f }); avisar(t('Archivo añadido.'), 'ok'); } catch (err) { avisar(err.message, 'error'); }
    acciones.recargar();
  });
}

// ------------------------------------------------------------------ ficha
function pintar() {
  const d = doc();
  const { ficha: f } = s.d;
  const [cd, nd] = identidad(d, s.d.otro);
  const dif = s.d.diferencias;
  $('#doc-datos').innerHTML = `<header class="cabeza-doc"><h1>${esc(d.titulo)}</h1>
      <p class="tenue">${esc(nombres(d.autores) || (d.editores && t('Editado por {n}', { n: nombres(d.editores) })) || t('Sin autor'))}</p>
      <p class="tenue pequeno">${[d.revista && `<em>${esc(d.revista)}</em>`, d.volumen && esc(d.volumen + (d.numero ? `(${d.numero})` : '')), d.paginas && `pp. ${esc(d.paginas)}`, anioDe(d)].filter(Boolean).join(' · ')}</p>
      ${d.retractado ? aviso(`<strong>${t('Obra retractada.')}</strong> ${t('No la cites como evidencia.')}`, 'error') : ''}
      ${d.meta_estado === 'revisar' && d.tipo === 'texto' && !d.propio ? porMirar(d) : ''}
      ${dif?.diferencias ? aviso(`<strong>${t('No coincide con el registro de su identificador')}</strong><ul class="interpretacion">${dif.diferencias.map((x) => `<li>${esc(tServidor(x))}</li>`).join('')}</ul><div class="fila"><button class="btn mini primario" data-accion="doc-diferencias" data-usar="1">${t('Usar los datos oficiales')}</button><button class="btn mini" data-accion="doc-diferencias">${t('Dejar los míos')}</button></div>`) : ''}
      ${!dif?.diferencias && s.d.otra_cita ? otraCita(s.d.otra_cita, d) : ''}
      <div class="fila insignias"><span class="estado ${cd}">${nd}</span>${d.tipo === 'texto' ? `<span class="estado ok">${t('con texto')}</span>` : `<span class="estado">${t('solo referencia')}</span>`}${d.etiquetas.split(',').filter((x) => x.trim()).map((x) => `<a class="chip" href="#biblioteca/etiqueta:${encodeURIComponent(x.trim())}">${esc(x.trim())}</a>`).join('')}</div>
      <div class="barra"><button class="btn primario" data-accion="doc-preguntar">${ico('preguntar')}${t('Preguntarle')}</button>
        <button class="btn" data-accion="copiar" data-texto="${esc(s.d.apa)}">${ico('copiar')}APA</button><button class="btn" data-accion="copiar" data-texto="${esc(s.d.cita)}">${ico('cita')}${t('Cita')}</button>${d.clave ? `<button class="btn" data-accion="copiar" data-texto="[@${esc(d.clave)}]" title="${t('La clave para citarla al escribir: Verificar → Poner las citas')}">${ico('copiar')}@${esc(d.clave)}</button>` : ''}
        ${d.propio ? '' : `<select id="doc-lectura" class="lectura-${d.lectura}" aria-label="${t('Lectura')}" title="${t('Lectura')}">${LECTURAS.map(([k, n]) => `<option value="${k}" ${k === d.lectura ? 'selected' : ''}>${t(n)}</option>`).join('')}</select>${botonTesis('documento', d.id, 'btn')}`}
        <button class="btn icono estrella ${d.favorito ? 'si' : ''}" data-accion="doc-favorito" aria-pressed="${d.favorito}" aria-label="${t('Favorito')}">${ico('estrella')}</button>
        ${menu(t('Más'), `<button class="opcion" data-accion="doc-editar">${ico('editar')}<span>${t('Corregir los datos')}</span></button>${puedo('biblioteca') && d.doi ? `<button class="opcion" data-accion="doc-descubrir">${ico('red')}<span>${t('Descubrir a partir de este')}</span></button>` : ''}
          <button class="opcion" data-accion="doc-ficha">${ico('mundo')}<span>${t('Traer la ficha completa')}<small>${t('Resumen, palabras clave, afiliaciones, licencia…')}</small></span></button>
          ${d.doi || d.otro_id ? `<button class="opcion" data-accion="doc-doi">${ico('escudo')}<span>${t('Comprobar su identificador')}<small>${t('Que exista, que sea esta obra y que no esté retractada')}</small></span></button>` : ''}
          <button class="opcion" data-accion="doc-elegir">${ico('ok')}<span>${seleccion.has(d.id) ? t('Quitar de los elegidos') : t('Añadir a los elegidos')}</span></button>
          ${['bibtex', 'ris'].map((x) => `<a class="opcion" href="/api/exportar?formato=${x}&ids=${d.id}" download>${ico('bajar')}<span>${x === 'ris' ? 'RIS' : 'BibTeX'}</span></a>`).join('')}${d.propio ? '' : opcionApuntes(d.id)}
          ${d.archivo ? `<a class="opcion" href="/api/documentos/${d.id}/markdown" download>${ico('bajar')}<span>${t('Texto en Markdown')}<small>${t('Con títulos, tablas y notas, y sus datos en la cabecera')}</small></span></a>` : ''}
          ${d.archivo && s.d.paginas_pdf === 0 ? `<a class="opcion" href="/api/documentos/${d.id}/original" download>${ico('bajar')}<span>${t('Archivo original')}</span></a>` : ''}
          <hr><button class="opcion peligro" data-accion="doc-borrar">${ico('borrar')}<span>${t('Quitar de la biblioteca')}</span></button>`, 'btn', '')}</div></header>
    ${pestanas(PESTANAS.filter(([p]) => (d.propio ? p === 'recortes' : d.tipo === 'texto' || p === 'ficha' || p === 'recortes')), s.pestana, 'doc-pestana', 'doc-cuerpo')}<div ${deLaPestana('doc-cuerpo', s.pestana)}></div>`;
  if (d.propio) {
    $('.migas').href = '#investigacion/codigos';
    $('.migas').lastChild.textContent = t('Códigos');
    $('.cabeza-doc').innerHTML = `<h1>${esc(d.titulo)}</h1><p class="tenue pequeno">${t('Dato propio')} · ${dia(d.creado)}${d.etiquetas ? ` · ${esc(d.etiquetas)}` : ''}${s.voz.grabacion?.duracion ? ` · ${minuto(s.voz.grabacion.duracion)}` : ''}</p>${estadoGrabacion(s.voz)}
      <div class="barra"><button class="btn primario" data-accion="doc-preguntar">${ico('preguntar')}${t('Preguntarle')}</button><button class="btn" data-accion="doc-editar">${ico('editar')}${t('Cambiar el título')}</button><button class="btn" data-accion="doc-corregir">${ico('editar')}${t('Corregir el texto')}</button>${menuGrabacion(d.id, s.voz)}<button class="btn peligro" data-accion="doc-borrar">${ico('borrar')}${t('Quitar')}</button></div>`;
    $('#doc-grabacion').addEventListener('change', (e) => { if (e.target.files[0]) ponerGrabacion(e.target.files[0]); });
  }
  $('#doc-lectura')?.addEventListener('change', async (e) => { d.lectura = e.target.value; await api(`/api/documentos/${d.id}`, { metodo: 'PUT', datos: { lectura: d.lectura } }).catch((x) => avisar(x.message, 'error')); });
  if (d.tipo !== 'texto' && !['ficha', 'recortes'].includes(s.pestana)) s.pestana = 'ficha';
  ({ ficha: verFicha, ideas: deUnDocumento, recortes: verRecortes, texto: verTexto, cifras: verCifras, relacionados: verRelacionados })[s.pestana]($('#doc-cuerpo'), d, f);
}
const otraCita = (o, d) => aviso(`${o.anio ? t('{b} dice que esta obra es de {a}, y aquí pone {c}.', { b: esc(o.base), a: `<strong>${o.anio}</strong>`, c: d.anio || t('nada') }) : ''} ${o.doi ? t('Su DOI es {d}, y aquí falta.', { d: `<strong>${esc(o.doi)}</strong>` }) : ''} ${o.autores ? t('{b} la firma como {a}, y aquí pone {c}.', { b: esc(o.base), a: `<strong>${esc(firmas(o.autores))}</strong>`, c: esc(firmas(d.autores)) || t('nada') }) : ''} ${t('Así saldrá en tus citas mientras no lo cambies.')}<div class="fila espacio-arriba"><button class="btn mini primario" data-accion="doc-diferencias" data-usar="1">${t('Usar esos datos')}</button><button class="btn mini" data-accion="doc-diferencias">${t('Dejar los míos')}</button></div>`);
const nombres = (a) => { const l = a.split(';').map((x) => (/,,|,\s*$/.test(x) ? x.replace(',,', ',').replace(/,\s*$/, '') : x.split(',').reverse().map((y) => y.trim()).join(' ')).trim()).filter(Boolean); return l.length > 8 ? `${l.slice(0, 8).join(', ')} …` : l.join(', '); };

function verFicha(c, d, f) {
  const extra = [['Añadido', `${dia(d.creado)}${d.origen ? ` · ${esc(d.origen)}` : ''}`], ['Archivo', d.archivo && `<code>${esc(d.archivo.split('/').pop())}</code>`],
    ['Contenido', d.tipo === 'texto' && `${tn(d.pasajes, 'pasaje', 'pasajes')}${s.d.paginas_pdf ? ` · ${tn(s.d.paginas_pdf, 'página', 'páginas')}` : ''}${d.con_vector < d.pasajes ? ` · ${t('{n} sin preparar para buscar por significado', { n: d.pasajes - d.con_vector })}` : ''}`]];
  // el resumen guardado puede no ser el de la revista: se dice, y se puede leer el original
  const original = f?.resumen || '';
  const mismo = original && normal(d.resumen).slice(0, 80) === normal(original).slice(0, 80);
  const deDonde = !original ? '' : mismo ? t('Resumen de la revista, según {b}', { b: f.procedencia.resumen || f.fuentes[0] }) : t('Resumen guardado en tu biblioteca: no es el de la revista');
  c.innerHTML = `${seContradice(s.d.no_coincide)}${d.resumen && s.d.paginas_pdf ? `${deDonde ? `<p class="tenue muy-pequeno">${esc(deDonde)}</p>` : ''}<div class="texto lectura">${esc(d.resumen)}</div>` : ''}${original && !mismo ? `<details><summary>${t('Resumen de la revista, según {b}', { b: esc(f.procedencia.resumen || f.fuentes[0]) })}</summary><div class="texto lectura">${esc(original)}</div></details>` : ''}<div class="cita-apa"><div class="texto">${s.d.apa_html}</div></div>
    ${d.doi || d.otro_id ? '' : aviso(`${t('Sin DOI ni otro identificador no se puede comprobar que esta obra exista ni que sus datos sean correctos.')} <button class="btn mini" data-accion="doc-ficha">${t('Buscarla en las bases')}</button> <button class="btn mini fantasma" data-accion="doc-editar">${t('Escribir su ISBN u otro')}</button>`)}
    ${tablaFicha(f, { mio: d, otro: s.d.otro, extra: extra.map(([n, x]) => (x ? `<tr><th scope="row">${t(n)}</th><td colspan="2">${x}</td></tr>` : '')).join('') })}`;
}

async function verRecortes(c, d) {
  const [{ recortes }, { codigos: cs }] = await Promise.all([api(`/api/documentos/${d.id}/recortes`), codigos()]);
  if (s.pestana !== 'recortes' || !c.isConnected) return;
  c.innerHTML = `<label>${t('Notas sobre este documento')}<textarea id="doc-notas" rows="3" placeholder="${t('Se guardan solas')}">${esc(d.notas)}</textarea></label>
    <div class="panel-cabeza espacio-arriba"><h3>${t('Recortes')} ${recortes.length ? `<span class="tenue">${recortes.length}</span>` : ''}</h3><button class="btn mini" data-accion="doc-recorte">${ico('mas')}${t('Escribir uno')}</button></div>
    ${recortes.map((r) => `<article class="resultado recorte" id="recorte-${r.id}"><div class="texto">${entreComillas(esc(r.texto))}</div>${r.codigos.length ? `<div class="espacio-arriba">${chips(cs, r.codigos)}</div>` : ''}${r.nota ? `<div class="nota-analitica">${ico('editar')}<span>${esc(r.nota)}</span></div>` : ''}
      <div class="pie-resultado">${r.pagina ? `<button class="btn mini" data-accion="doc-ver-recorte" data-p="${r.pagina}" data-t="${esc(r.texto)}">${t('p.')} ${r.pagina}</button>` : r.cuando ? `<button class="btn mini" data-accion="doc-oir" data-ms="${r.cuando[0]}" ${s.voz?.suena ? '' : 'disabled'}>min ${minuto(r.cuando[0])}</button>` : ''}<button class="btn mini" data-accion="doc-codigos" data-id="${r.id}" data-t="${esc(r.texto)}" data-c="${r.codigos.join(',')}" data-nota="${esc(r.nota)}">${ico('etiqueta')}${r.codigos.length || r.nota ? t('Códigos y nota') : t('Poner código o nota')}</button>
      <span class="crece"></span>${menu(`${ico('puntos')}<span class="oculto-visual">${t('Más')}</span>`, `${botonTesis('recorte', r.id, 'opcion')}<button class="opcion" data-accion="copiar" data-texto="${esc(`${entreComillas(r.texto)} ${citaCorta(d, r.pagina, r.cuando)}`)}">${ico('copiar')}<span>${t('Copiar con su cita')}</span></button><button class="opcion peligro" data-accion="doc-quitar-recorte" data-id="${r.id}">${ico('borrar')}<span>${t('Borrar')}</span></button>`, 'btn mini fantasma icono', 'derecha')}</div></article>`).join('') || `<p class="tenue">${d.propio ? `${t('Elige texto con el ratón para ponerle un código o una nota.')} ${t('Con el teclado, usa «Escribir uno».')}` : `${t('Elige texto con el ratón en el PDF para guardarlo aquí con su página, ponerle un código o copiarlo con su cita.')} ${t('Con el teclado, usa «Escribir uno».')}`}</p>`}`;
  let reloj;
  $('#doc-notas').addEventListener('input', (e) => { clearTimeout(reloj); reloj = setTimeout(async () => { d.notas = e.target.value; await api(`/api/documentos/${d.id}`, { metodo: 'PUT', datos: { notas: d.notas } }).catch((x) => avisar(x.message, 'error')); }, 700); });
}

function verTexto(c) {
  c.innerHTML = `<div class="campo-icono">${ico('buscar')}<input type="search" id="doc-buscar" placeholder="${t('Buscar en este texto')}" aria-label="${t('Buscar en este texto')}" value="${esc(s.q)}"></div><div id="doc-pasajes"></div>`;
  const pinta = () => {
    const q = s.q.trim().toLowerCase();
    const l = s.d.pasajes.filter((p) => !q || p.texto.toLowerCase().includes(q));
    let seccion = null;
    $('#doc-pasajes').innerHTML = l.slice(0, 400).map((p) => { const nueva = p.seccion && p.seccion !== seccion; seccion = p.seccion; return `${nueva ? `<h3 class="subtitulo-panel">${esc(p.seccion)}</h3>` : ''}<div class="pasaje-texto"><div class="texto">${esc(p.texto)}</div><div class="fila">${p.pagina ? `<button class="btn mini fantasma" data-accion="doc-zona" data-id="${p.id}">${t('p.')} ${p.pagina}</button>` : ''}<button class="btn mini fantasma" data-accion="doc-guardar-pasaje" data-id="${p.id}">${ico('guardar')}${t('Guardar recorte')}</button></div></div>`; }).join('') || `<p class="tenue">${t('Esas palabras no están en el texto.')}</p>`;
  };
  $('#doc-buscar').addEventListener('input', (e) => { s.q = e.target.value; pinta(); });
  pinta();
}

async function verCifras(c, d) {
  const r = await api(`/api/documentos/${d.id}/estadisticos`);
  if (s.pestana !== 'cifras' || !c.isConnected) return;
  const pagina = (texto) => (x) => (x.pagina ? `<button class="btn mini fantasma" data-accion="doc-cifra" data-p="${x.pagina}" data-t="${esc(x[texto].replace(/^… |…$/g, ''))}">${t('p.')} ${x.pagina}</button>` : '');
  c.innerHTML = cuentas(r.cuentas, pagina('texto')) + declara(r.senales, pagina('frase')) + (r.estadisticos.length ? `<h3 class="espacio-arriba">${t('Cifras del texto')}</h3><p class="tenue pequeno">${t('Los resultados estadísticos que aparecen en el texto, con su contexto. Pulsa uno para verlo en el PDF.')}</p><ul class="lista">${r.estadisticos.map((x) => `<li><button class="enlace" data-accion="${x.pagina ? 'doc-cifra' : ''}" data-p="${x.pagina || ''}" data-t="${esc(x.texto)}"><strong>${esc(x.texto)}</strong></button> <span class="estado">${esc(x.tipo)}</span>${x.pagina ? ` <span class="tenue pequeno">${t('p.')} ${x.pagina}</span>` : ''}<div class="tenue pequeno">${esc(x.contexto || '')}</div></li>`).join('')}</ul>` : vacio('grafico', t('No hay resultados estadísticos en el texto'), t('Se buscan en el texto del artículo: lo que solo esté en una figura no sale aquí.')));
}

async function verRelacionados(c, d) {
  const r = await api(`/api/documentos/${d.id}/relacionados`);
  if (s.pestana !== 'relacionados' || !c.isConnected) return;
  c.innerHTML = `${r.aviso ? aviso(esc(tServidor(r.aviso)), 'info') : ''}${r.relacionados.map((x) => `<a class="obra-mini" href="#documento/${x.id}"><strong>${esc(x.titulo)}</strong><span class="tenue">${esc([apellidos(x).slice(0, 2).join(t(' y ')), x.anio].filter(Boolean).join(', '))}</span></a>`).join('') || `<p class="tenue">${t('No hay otros documentos parecidos en tu biblioteca.')}</p>`}
    ${d.doi && puedo('biblioteca') ? `<div class="barra espacio-arriba"><a class="btn" href="#literatura/${encodeURIComponent(d.doi)}">${ico('mundo')}${t('Qué cita y quién lo cita')}</a>${puedo('biblioteca') ? `<button class="btn" data-accion="doc-descubrir">${ico('red')}${t('Descubrir a partir de este')}</button>` : ''}</div>` : ''}`;
}

const refrescar = async () => { s.d = await ficha(doc().id, true); await leerVoz(); pintar(); };
async function ponerGrabacion(archivo) {
  const f = new FormData();
  f.append('archivo', archivo);
  avisar(t('Guardando la grabación…'));
  try { await api(`/api/propios/${doc().id}/audio`, { formulario: f }); avisar(t('Grabación añadida.'), 'ok'); acciones.recargar(); } catch (e) { avisar(e.message, 'error'); }
}
/** Guarda el texto corregido y dice qué pasó con los recortes. `cambios`: nombres que cambiar en todo el texto. */
async function guardarCorreccion(id, datos) {
  const x = await api(`/api/propios/${id}/texto`, { metodo: 'PUT', datos });
  avisar([t('Texto corregido.'), x.cambian ? t('Recortes que dicen ahora lo nuevo: {n}.', { n: x.cambian }) : '', x.sin_sitio ? t('Recortes que no se encontraron en el texto y siguen como estaban: {n}.', { n: x.sin_sitio }) : '', datos.cambios && s.voz.suena ? t('En la grabación se siguen oyendo: bórrala cuando no te haga falta.') : ''].filter(Boolean).join(' '), 'ok');
  await refrescar();
  pintarPropio(); // `refrescar` no toca el texto de la izquierda: seguiría a la vista el nombre que se acaba de quitar
}
/** Ninguna base la conoce: de dónde salen sus datos y qué hacer con ellos antes de citarla. */
const porMirar = (d) => aviso(`<strong>${t('Ninguna base de datos conoce esta obra')}</strong> ${d.autores ? t('Sus autores y su año están leídos de la primera página del archivo: compáralos con ella antes de citarla.') : t('Tampoco se pudo leer quién la firma: escríbelo antes de citarla.')}<div class="fila"><button class="btn mini primario" data-accion="doc-editar">${t('Corregir los datos')}</button>${d.autores && anioDe(d) ? `<button class="btn mini" data-accion="doc-datos-bien">${t('Están bien')}</button>` : ''}</div>`);
export const camposFicha = (d) => [
  { nombre: 'titulo', etiqueta: t('Título'), valor: d.titulo, requerido: true }, { nombre: 'autores', etiqueta: t('Autores («Apellido, N.; Apellido, N.»; una institución, con una coma detrás)'), valor: d.autores },
  { nombre: 'anio', etiqueta: t('Año, o «en prensa»'), valor: anioDe(d), extra: `pattern="${PATRON_ANIO}" title="${esc(t('Escribe el año con cifras, o «en prensa» si aún no se ha publicado.'))}"`, ancho: false }, { nombre: 'clase', etiqueta: t('Tipo'), tipo: 'lista', valor: d.clase || 'article', opciones: CLASES.map(([k, n]) => [k, t(n)]) },
  { nombre: 'revista', etiqueta: t(DONDE[d.clase] || 'Revista'), segun: DONDE, valor: d.revista },
  { nombre: 'editores', etiqueta: t('Editores («Apellido, N.; Apellido, N.»)'), valor: d.editores, solo: 'book chapter conference report' }, { nombre: 'traductores', etiqueta: t('Traductores («Apellido, N.; Apellido, N.»)'), valor: d.traductores, solo: 'book chapter conference report' }, { nombre: 'editorial', etiqueta: t('Editorial'), segun: { thesis: 'Repositorio' }, valor: d.editorial, solo: 'chapter conference thesis' }, { nombre: 'genero', etiqueta: t('Tipo de tesis o de informe'), valor: d.genero, ayuda: t('Tesis de doctorado'), solo: 'thesis report' }, { nombre: 'anio_original', etiqueta: t('Año de la obra original, si es una traducción o una reedición'), valor: d.anio_original, ayuda: '1946', ancho: false, solo: 'book chapter report' },
  { nombre: 'edicion', etiqueta: t('Edición'), valor: d.edicion, ayuda: '2', ancho: false, solo: 'book chapter' }, { nombre: 'lugar', etiqueta: t('Ciudad'), valor: d.lugar, ancho: false, solo: 'book chapter thesis conference report' },
  { nombre: 'volumen', etiqueta: t('Volumen'), valor: d.volumen, ancho: false }, { nombre: 'numero', etiqueta: t('Número'), valor: d.numero, ancho: false },
  { nombre: 'paginas', etiqueta: t('Páginas'), valor: d.paginas, ancho: false }, { nombre: 'doi', etiqueta: 'DOI', valor: d.doi }, { nombre: 'otro_id', etiqueta: t('Si no tiene DOI: ISBN, PMID, arXiv o su dirección web'), valor: (d.otro_id || '').replace(/^url:/, '') }, { nombre: 'resumen', etiqueta: t('Resumen'), tipo: 'texto', valor: d.resumen, filas: 5 },
];

Object.assign(acciones, {
  'doc-pestana': (b) => { s.pestana = b.dataset.p; pintar(); },
  'doc-como-texto': () => comoTexto(true),
  'doc-como-pdf': () => comoTexto(false),
  'doc-ir': (b) => s.visor?.ir(Number(b.dataset.p)),
  'doc-zona': async (b) => { if (!s.visor) return; const z = await api(`/api/documentos/${doc().id}/zona?pasaje=${b.dataset.id}`); if (z.zonas.length) s.visor.marcar({ pagina: z.pagina, rects: z.zonas }); else s.visor.ir(z.pagina); },
  'doc-descubrir': async () => (await import('./descubrir.js')).desde([doc().id], doc().titulo),
  'doc-cifra': async (b) => { if (!s.visor) return; const z = await api(`/api/documentos/${doc().id}/zona?${new URLSearchParams({ texto: b.dataset.t, pagina: b.dataset.p })}`); if (z.zonas.length) s.visor.marcar({ pagina: z.pagina, rects: z.zonas }); else s.visor.ir(Number(b.dataset.p)); },
  'doc-preguntar': () => { seleccion.clear(); elegir([doc().id]); location.hash = '#preguntar'; },
  'doc-elegir': () => { elegir([doc().id], !seleccion.has(doc().id)); pintar(); },
  'doc-favorito': async () => { await api(`/api/documentos/${doc().id}`, { metodo: 'PUT', datos: { favorito: !doc().favorito } }); await refrescar(); },
  'doc-diferencias': async (b) => { await api(`/api/documentos/${doc().id}/diferencias`, { datos: { usar: b.dataset.usar === '1' } }); await refrescar(); },
  'doc-doi': async () => { const { resultado: r } = await api(`/api/documentos/${doc().id}/verificar-doi`, { metodo: 'POST' }); avisar(r.retractado ? t('¡Cuidado! La obra está retractada.') : r.estado === 'verificado' ? t('Existe y es de esta obra.') : r.nota || t('No se pudo comprobar.'), r.estado === 'verificado' && !r.retractado ? 'ok' : 'error'); await refrescar(); },
  'doc-ficha': async () => {
    const { id } = doc();
    const { propuesto: p } = await api(`/api/documentos/${id}/ficha`, { metodo: 'POST' });
    const n = p && (p.doi || p.otro_id);
    if (n && await confirmar(t('¿Es esta la obra?'), t('Sí, ponerle ese identificador'), esc(`${p.titulo} · ${p.autores} · ${p.anio || ''} — ${n}`), false)) await api(`/api/documentos/${id}`, { metodo: 'PUT', datos: p.doi ? { doi: p.doi } : { otro_id: p.otro_id } });
    avisar(t('Ficha completa guardada.'), 'ok');
    s.pestana = 'ficha';
    await refrescar();
  },
  'ficha-usar': async (b) => { const k = b.dataset.campo; await api(`/api/documentos/${doc().id}`, { metodo: 'PUT', datos: { [k]: s.d.ficha[k] } }); avisar(t('Cambiado.'), 'ok'); await refrescar(); },
  'doc-abierto': async () => { const { tarea } = await api(`/api/documentos/${doc().id}/acceso-abierto`, { metodo: 'POST' }); const id = doc().id; avisar(t('Buscando su PDF en los repositorios abiertos…')); seguir(tarea, (x) => { olvidar(id); if (x.estado !== 'error' && s.d?.documento.id === id && location.hash.startsWith(`#documento/${id}`)) acciones.recargar(); }); },
  'doc-corregir': async () => {
    const { id } = doc();
    const { texto, huella } = await api(`/api/propios/${id}/texto`);
    s.audio?.parar();
    const r = await pedirCorreccion(id, texto, s.d.pasajes, s.voz);
    if (r && r.texto !== texto.trim()) await guardarCorreccion(id, { texto: r.texto, huella });
  },
  'doc-oir': (b) => s.audio?.oir(Number(b.dataset.ms)),
  'doc-revisada': async (b) => { await api(`/api/propios/${doc().id}/revisada`, { metodo: 'PUT', datos: { si: b.dataset.si === '1' } }); await refrescar(); },
  'doc-quitar-audio': async () => {
    if (!(await confirmar(t('¿Borrar la grabación?'), t('Borrar'), t('El texto, sus minutos y sus códigos se quedan. RAGIS borra su copia; el archivo que elegiste al añadirla no se toca.')))) return;
    await api(`/api/propios/${doc().id}/audio`, { metodo: 'DELETE' });
    acciones.recargar();
  },
  'doc-datos-personales': async () => {
    const { id } = doc();
    const { texto, huella } = await api(`/api/propios/${id}/texto`);
    await buscarDatos({ titulo: doc().titulo, texto }, async (cambios) => { await guardarCorreccion(id, { texto, huella, cambios }); $('#dialogo').close(); });
  },
  'doc-editar': async () => {
    const r = await pedir(t('Corregir los datos'), [...(doc().propio ? camposFicha(doc()).slice(0, 1) : [...camposFicha(doc()), { nombre: 'clave', etiqueta: t('Clave para citarla al escribir: si ya la usaste en un texto, cámbiala también allí'), valor: doc().clave }]), { nombre: 'etiquetas', etiqueta: t('Etiquetas, separadas por comas'), valor: doc().etiquetas }], t('Guardar'));
    if (!r) return;
    await api(`/api/documentos/${doc().id}`, { metodo: 'PUT', datos: doc().propio ? r : { ...r, ...leerAnio(r.anio) } });
    await refrescar();
  },
  'doc-datos-bien': async () => { await api(`/api/documentos/${doc().id}`, { metodo: 'PUT', datos: { autores: doc().autores } }); await refrescar(); },
  'doc-borrar': async () => {
    if (!(await confirmar(t('¿Quitar este documento de la biblioteca?'), t('Quitar'), `${await dondeSeUsan([doc().id])}${doc().propio ? t('Se borran su texto, su grabación, sus notas y sus recortes con sus códigos. Los memos que escribiste sobre ella se quedan en Memos: si la persona retira su participación, bórralos allí.') + ` ${t('Sigue en las copias de seguridad ya hechas, y vuelve si recuperas una.')}` : t('Se borran su texto, sus notas y sus recortes, y la copia del PDF que guarda RAGIS. El archivo de tu carpeta no se toca.')}`))) return;
    elegir([doc().id], false);
    await api(`/api/documentos/${doc().id}`, { metodo: 'DELETE' });
    location.hash = doc().propio ? '#investigacion/codigos' : '#biblioteca';
  },
  'doc-recorte': async () => {
    // sin ratón no se puede elegir texto sobre el PDF: aquí está el de la página que se ve, para dejar solo lo que se quiera
    const pagina = s.visor?.enPagina() || '';
    const v = pagina ? (await api(`/api/documentos/${doc().id}/renglones/${pagina}`).catch(() => ({ renglones: [] }))).renglones.map((x) => x.t) : [];
    const texto = pagina ? unirRenglones(v) : doc().propio ? s.d.pasajes.map((p) => p.texto).join('\n') : '';
    const descripcion = texto ? `${pagina ? t('Este es el texto de la página {n}.', { n: pagina }) : ''} ${t('Deja solo la parte que quieras guardar.')}` : '';
    if (await guardarCita(doc().id, { texto, pagina, descripcion })) { pintar(); await subrayar(); }
  },
  'doc-guardar-pasaje': async (b) => { const p = s.d.pasajes.find((x) => x.id === Number(b.dataset.id)); await api(`/api/documentos/${doc().id}/recortes`, { datos: { texto: p.texto, pagina: p.pagina } }); avisar(t('Recorte guardado con su página.'), 'ok'); await subrayar(); },
  'doc-codigos': async (b) => {
    const r = await elegirCodigos({ texto: b.dataset.t, marcados: b.dataset.c.split(',').filter(Boolean).map(Number), nota: b.dataset.nota });
    if (!r) return;
    await api(`/api/recortes/${b.dataset.id}/codigos`, { metodo: 'PUT', datos: { codigos: r.codigos } });
    if (r.nota !== b.dataset.nota) await api(`/api/recortes/${b.dataset.id}`, { metodo: 'PUT', datos: { nota: r.nota } });
    pintar();
    await subrayar();
  },
  'doc-ver-frase': (x) => acciones['doc-cifra']({ dataset: { t: x.cita, p: x.pagina || 1 } }),
  'doc-ver-recorte': (b) => acciones['doc-cifra'](b),
  'doc-marca': (b) => { if (getSelection().isCollapsed) verRecorte(Number(b.dataset.id)); },
  'doc-quitar-recorte': async (b) => { await api(`/api/recortes/${b.dataset.id}`, { metodo: 'DELETE' }); pintar(); await subrayar(); },
});
