// RAGIS · Biblioteca: todos los documentos, cómo entran y qué se hace con los elegidos.
import { $, $$, anioDe, api, autoresCortos, avisar, cabecera, copiar, entero, esc, ico, IDIOMA, leerAnio, LISTAS, marcarPuesto, menu, PROYECTO, puesto, queSale, recuerdo, t, tn, tServidor, vacio } from '../js/base.js';
import { opcionApuntes, sonApuntes, traidos } from '../js/apuntes.js';
import { abrir, acciones, cerrar, confirmar, pedir, seguir } from '../js/dialogos.js';
import { ponerEstilos } from '../js/estilos.js';
import { olvidar } from '../js/fuente.js';
import { puedo } from '../js/compartido.js';
import { pintarFiltros } from '../js/piezas.js';
import { dondeSeUsan, elegir, limpiar, seleccion } from '../js/seleccion.js';
import { camposFicha, LECTURAS } from './documento.js';
import cifras from './cifras.js';
import ideas from './ideas.js';
import { aplicar, cambiarVarias } from './varias.js';

const s = { q: '', tipo: '', etiqueta: '', lectura: '', favoritos: false, aviso: '', orden: 'reciente', docs: [], etiquetas: [] };
const FORMATOS = '.pdf,.docx,.odt,.epub,.txt,.md,.markdown,.html,.htm,.xhtml';
const AVISOS = { retractados: 'Retractados', revisar: 'Con datos por revisar', doi_problema: 'Con problemas en el DOI', doi_sin_verificar: 'Con el DOI sin comprobar', sin_identificador: 'Sin DOI ni otro identificador' };

export default async function biblioteca(v, arg) {
  if (arg === 'cifras') { await cifras(v); return; }
  if (arg === 'ideas') { await ideas(v); return; }
  const m = /^(etiqueta|aviso|tipo|lectura):(.*)$/.exec(arg || '');
  if (m) Object.assign(s, { etiqueta: '', aviso: '', tipo: '', lectura: '', q: '', [m[1]]: m[2] });
  ({ etiquetas: s.etiquetas } = await api('/api/etiquetas'));
  v.classList.add('ancha');
  v.innerHTML = cabecera(t('Biblioteca'), '', `${menuAnadir()}${menuMas()}`) + `
    <div class="barra filtros-bib"><div class="campo-icono crece">${ico('buscar')}<input type="search" id="bib-q" placeholder="${t('Título, autor, revista o DOI')}" value="${esc(s.q)}" aria-label="${t('Filtrar')}"></div>
      <div class="segmentado" role="group" aria-label="${t('Mostrar')}">${[['', 'Todos'], ['texto', 'Con texto'], ['referencia', 'Solo referencia']].map(([k, n]) => `<button data-accion="bib-tipo" data-tipo="${k}" ${puesto(s.tipo === k)}>${t(n)}</button>`).join('')}</div>
      ${s.etiquetas.length ? `<select id="bib-etiqueta" aria-label="${t('Etiqueta')}"><option value="">${t('Todas las etiquetas')}</option>${s.etiquetas.map((e) => `<option value="${esc(e.etiqueta)}" ${e.etiqueta === s.etiqueta ? 'selected' : ''}>${esc(e.etiqueta)} (${e.n})</option>`).join('')}</select>` : ''}
      <select id="bib-lectura" aria-label="${t('Lectura')}"><option value="">${t('Cualquier lectura')}</option>${LECTURAS.map(([k, n]) => `<option value="${k || 'sin_marcar'}" ${(k || 'sin_marcar') === s.lectura ? 'selected' : ''}>${t(n)}</option>`).join('')}</select>
      <select id="bib-orden" aria-label="${t('Orden')}">${[['reciente', 'Últimos añadidos'], ['titulo', 'Título'], ['autor', 'Autor'], ['anio', 'Año']].map(([k, n]) => `<option value="${k}" ${k === s.orden ? 'selected' : ''}>${t(n)}</option>`).join('')}</select>
      <button class="btn icono estrella ${s.favoritos ? 'si' : ''}" data-accion="bib-favoritos" aria-pressed="${s.favoritos}" aria-label="${t('Solo favoritos')}">${ico('estrella')}</button></div>
    <div id="bib-puestos"></div><div id="bib-aviso"></div><div id="bib-lista"></div><div id="barra-seleccion" class="barra-seleccion" hidden></div><div id="soltar" class="soltar" hidden>${ico('subir', 'grande')}<strong>${t('Suelta aquí tus archivos')}</strong><span>${t('PDF, Word, texto, Markdown, HTML o una lista de referencias')}</span></div>`;
  let reloj;
  $('#bib-q').addEventListener('input', (e) => { s.q = e.target.value; clearTimeout(reloj); reloj = setTimeout(cargar, 200); });
  $('#bib-orden').addEventListener('change', (e) => { s.orden = e.target.value; cargar(); });
  $('#bib-lectura').addEventListener('change', (e) => { s.lectura = e.target.value; cargar(); });
  $('#bib-etiqueta')?.addEventListener('change', (e) => { s.etiqueta = e.target.value; cargar(); });
  $('#bib-archivos').addEventListener('change', (e) => subir([...e.target.files]));
  $('#bib-refs').addEventListener('change', (e) => subir([...e.target.files], true));
  // soltar archivos en cualquier parte de la vista
  const zona = $('#soltar');
  v.addEventListener('dragenter', (e) => { if ([...e.dataTransfer.types].includes('Files')) zona.hidden = false; });
  zona.addEventListener('dragover', (e) => e.preventDefault());
  zona.addEventListener('dragleave', () => { zona.hidden = true; });
  zona.addEventListener('drop', (e) => { e.preventDefault(); zona.hidden = true; subir([...e.dataTransfer.files]); });
  await cargar();
}

const opcion = (accion, icono, n, d) => `<button class="opcion" data-accion="${accion}">${ico(icono)}<span>${t(n)}<small>${t(d)}</small></span></button>`;
const menuAnadir = () => menu(`${ico('mas')}${t('Añadir')}`, `<label class="opcion">${ico('subir')}<span>${t('Archivos')}<small>${t('PDF, Word, texto… También puedes arrastrarlos a la ventana')}</small></span><input type="file" id="bib-archivos" multiple accept="${FORMATOS}" hidden></label>
    ${opcion('bib-carpeta', 'carpeta', 'Una carpeta', 'Todo lo que tenga dentro, también en subcarpetas')}${opcion('bib-doi', 'enlace', 'Por DOI o ISBN', 'Trae los datos y busca su PDF abierto')}${opcion('bib-zotero', 'capas', 'Desde Zotero', 'Referencias, PDF, etiquetas y subrayados, sin tocar tu Zotero')}
    <label class="opcion">${ico('doc')}<span>${t('Referencias')}<small>RIS · BibTeX · PubMed · EndNote · CSV</small></span><input type="file" id="bib-refs" accept="${LISTAS},.md" hidden></label>${opcion('bib-manual', 'editar', 'A mano', 'Un libro o una fuente sin DOI')}<p class="nota-menu">${queSale()}</p>`, 'btn primario', 'derecha');
const menuMas = () => menu(t('Más'), `<a class="opcion" href="#biblioteca/ideas">${ico('chispa')}<span>${t('Ideas')}<small>${t('Qué dice cada artículo, con su frase y su página')}</small></span></a>${opcion('obsidian', 'capas', 'Notas para Obsidian', 'Una por artículo, tema y código, enlazadas')}<hr><a class="opcion" href="#biblioteca/cifras">${ico('grafico')}<span>${t('Tu biblioteca en cifras')}<small>${t('Años, revistas, autores y lecturas')}</small></span></a>${opcion('bib-vincular', 'enlace', 'Unir los PDF que ya tengo', 'Busca en una carpeta el archivo de cada documento y lo une, sin duplicar')}${opcion('bib-abiertos', 'mundo', 'Buscar los PDF que faltan', 'En repositorios de acceso abierto, para las referencias con DOI')}
    ${opcion('bib-dois', 'escudo', 'Comprobar los identificadores', 'Que existan, que sean la obra correcta y que no estén retractadas')}${opcion('bib-fichas', 'mundo', 'Completar los datos', 'ORCID, palabras clave, licencia, financiación… y de qué base sale cada uno')}${opcion('bib-titulos', 'editar', 'Títulos como pide APA', 'Pasa «Meaning In Life» a «Meaning in life», respetando los nombres propios')}${puedo('biblioteca') ? opcion('varias-ultimos', 'editar', 'Cambios en varias fichas', 'Los últimos que hiciste, para deshacerlos') : ''}<hr>${['bibtex', 'ris'].map((f) => `<a class="opcion" href="/api/exportar?formato=${f}" download>${ico('bajar')}<span>${t('Exportar todo')}: ${{ bibtex: 'BibTeX', ris: 'RIS' }[f]}</span></a>`).join('')}${opcionApuntes()}<button class="opcion" data-accion="bib-lista" data-todo="1">${ico('copiar')}<span>${t('Lista de referencias')}<small>APA, Vancouver, Chicago, MLA, IEEE…</small></span></button>`, 'btn', 'derecha');

// ------------------------------------------------------------------ lista
async function cargar() {
  const p = { q: s.q, tipo: s.tipo, etiqueta: s.etiqueta, orden: s.orden, aviso: s.aviso, favoritos: s.favoritos, lectura: s.lectura };
  ({ documentos: s.docs } = await api(`/api/documentos?${new URLSearchParams(p)}`));
  pintar();
}
// lo escrito en el cuadro no lleva etiqueta: ya se ve ahí, y se borra ahí
const puestos = () => [
  s.tipo && ['tipo', s.tipo === 'texto' ? t('Con texto') : t('Solo referencia')], s.etiqueta && ['etiqueta', `${t('Etiqueta')}: ${s.etiqueta}`],
  s.lectura && ['lectura', `${t('Lectura')}: ${t(LECTURAS.find(([k]) => (k || 'sin_marcar') === s.lectura)?.[1] || s.lectura)}`], s.favoritos && ['favoritos', t('Solo favoritos')], s.aviso && ['aviso', t(AVISOS[s.aviso] || s.aviso)],
].filter(Boolean);
/** Quita un filtro, o todos si no se dice cuál, y deja los mandos como corresponde. */
function quitar(cual) {
  for (const k of cual ? [cual] : ['tipo', 'etiqueta', 'lectura', 'favoritos', 'aviso']) s[k] = k === 'favoritos' ? false : '';
  if ($('#bib-etiqueta')) $('#bib-etiqueta').value = s.etiqueta;
  $('#bib-lectura').value = s.lectura;
  marcarPuesto($$('[data-accion=bib-tipo]'), $(`[data-accion=bib-tipo][data-tipo="${s.tipo}"]`));
  const f = $('[data-accion=bib-favoritos]');
  f.classList.toggle('si', s.favoritos);
  f.setAttribute('aria-pressed', s.favoritos);
  if (location.hash !== '#biblioteca') history.replaceState(null, '', '#biblioteca'); // la dirección traía el filtro puesto
  return cargar();
}
function pintar() {
  const c = $('#bib-lista');
  if (!c) return;
  const filtrado = s.q || s.tipo || s.etiqueta || s.aviso || s.favoritos || s.lectura;
  $('#bib-aviso').innerHTML = '';
  pintarFiltros($('#bib-puestos'), puestos(), 'bib-quitar');
  if (!s.docs.length) {
    c.innerHTML = filtrado ? vacio('filtro', t('Ningún documento cumple esos filtros'), t('Cambia lo que has escrito o quita algún filtro para volver a ver tus documentos.'), `<button class="btn" data-accion="bib-sin-filtros">${t('Quitar los filtros')}</button>`)
      : vacio('biblioteca', t('Tu biblioteca está vacía'), PROYECTO ? t('Arrastra aquí tus PDF o añádelos por su DOI. Se quedan en el servidor.') : t('Arrastra aquí tus PDF, o tráelos de una carpeta o de Zotero. Todo se queda en este equipo.'), `<button class="btn primario" data-accion="bib-carpeta">${ico('carpeta')}${t('Elegir una carpeta')}</button><button class="btn" data-accion="bib-zotero">${ico('capas')}${t('Traer de Zotero')}</button>`);
    return;
  }
  const con = s.docs.filter((d) => d.tipo === 'texto').length;
  c.innerHTML = `<p class="tenue pequeno">${tn(s.docs.length, 'documento', 'documentos')} · ${t('{n} con texto', { n: con })}</p><div class="tabla-caja"><table class="tabla tabla-bib"><thead><tr><th><input type="checkbox" id="bib-todos" aria-label="${t('Elegir todos')}"></th><th>${t('Documento')}</th><th>${t('Año')}</th><th>${t('Estado')}</th><th><span class="oculto-visual">${t('Acciones')}</span></th></tr></thead>
    <tbody>${s.docs.map(fila).join('')}</tbody></table></div>`;
  $('#bib-todos').checked = s.docs.every((d) => seleccion.has(d.id));
  $('#bib-todos').addEventListener('change', (e) => { elegir(s.docs.map((d) => d.id), e.target.checked); pintar(); });
  $$('[data-doc]', c).forEach((x) => x.addEventListener('change', () => { elegir([Number(x.dataset.doc)], x.checked); pintarSeleccion(); }));
  pintarSeleccion();
}
function fila(d) {
  const e = d.retractado ? `<span class="estado error">${ico('alerta')}${t('retractada')}</span>` : ['no_existe', 'discrepante'].includes(d.doi_estado) ? `<span class="estado aviso">${ico('alerta')}${t('DOI dudoso')}</span>` : d.doi || d.otro_id ? '' : `<span class="estado aviso">${t('sin identificador')}</span>`;
  const texto = d.tipo === 'texto' ? (d.con_vector < d.pasajes ? `<span class="estado info" title="${t('Ya se puede leer y buscar por palabras. RAGIS lo prepara solo, con Ollama abierto, para preguntar y buscar por significado.')}">${t('por preparar')}</span>` : `<span class="estado ok">${t('con texto')}</span>`) : `<span class="estado">${t('solo referencia')}</span>`;
  return `<tr><td><input type="checkbox" data-doc="${d.id}" ${seleccion.has(d.id) ? 'checked' : ''} aria-label="${t('Elegir')}: ${esc(d.titulo)}"></td>
    <td><a class="titulo-doc" href="#documento/${d.id}">${esc(d.titulo)}</a><div class="tenue pequeno">${esc(autoresCortos(d) || t('Sin autor'))}${d.revista ? ` · <em>${esc(d.revista)}</em>` : ''}</div>${d.etiquetas ? `<div>${d.etiquetas.split(',').filter((x) => x.trim()).map((x) => `<a class="chip" href="#biblioteca/etiqueta:${encodeURIComponent(x.trim())}">${esc(x.trim())}</a>`).join('')}</div>` : ''}</td>
    <td class="num">${anioDe(d) || '—'}</td><td><div class="fila">${texto}${e}${d.lectura ? `<span class="estado lectura-${d.lectura}">${t(LECTURAS.find((x) => x[0] === d.lectura)[1])}</span>` : ''}</div></td><td><button class="estrella ${d.favorito ? 'si' : ''}" data-accion="bib-estrella" data-id="${d.id}" aria-pressed="${d.favorito}" aria-label="${t('Favorito')}: ${esc(d.titulo)}">${ico('estrella')}</button></td></tr>`;
}
function pintarSeleccion() {
  const b = $('#barra-seleccion');
  if (!b) return;
  const n = seleccion.size;
  b.hidden = !n;
  const ids = [...seleccion].join(',');
  b.innerHTML = !n ? '' : `<strong>${tn(n, 'elegido', 'elegidos')}</strong><a class="btn mini primario" href="#preguntar">${ico('preguntar')}${t('Preguntarles')}</a><a class="btn mini" href="#matriz/nueva">${ico('tabla')}${t('Comparar en una matriz')}</a>${puedo('biblioteca') ? `<button class="btn mini" data-accion="bib-descubrir">${ico('red')}${t('Descubrir a partir de estos')}</button>` : ''}
    ${menu(`${ico('bajar')}${t('Exportar')}`, `${['bibtex', 'ris'].map((f) => `<a class="opcion" href="/api/exportar?formato=${f}&ids=${ids}" download>${ico('bajar')}<span>${{ bibtex: 'BibTeX', ris: 'RIS' }[f]}</span></a>`).join('')}${opcionApuntes(ids)}<button class="opcion" data-accion="bib-lista">${ico('copiar')}<span>${t('Lista de referencias')}<small>APA, Vancouver, Chicago, MLA, IEEE…</small></span></button>`, 'btn mini', 'arriba')}
    <button class="btn mini" data-accion="ideas-elegidas">${ico('chispa')}${t('Sacar sus ideas')}</button>${puedo('biblioteca') ? `<button class="btn mini" data-accion="bib-varias">${ico('editar')}${t('Cambiar sus datos')}</button>` : ''}<button class="btn mini" data-accion="bib-etiquetar">${t('Etiquetar')}</button>${menu(t('Lectura'), LECTURAS.map(([k, n]) => `<button class="opcion" data-accion="bib-lectura" data-l="${k}">${t(n)}</button>`).join(''), 'btn mini', 'arriba')}<button class="btn mini peligro" data-accion="bib-borrar">${t('Quitar de la biblioteca')}</button><span class="crece"></span><button class="btn mini fantasma" data-accion="bib-nada">${t('No elegir ninguno')}</button>`;
}

/** La bibliografía de lo elegido (o de todo) en el estilo que pida la revista. */
async function listaDeReferencias(ids) {
  const pedido = (x) => new URLSearchParams({ ...x, ids: ids.join(',') }).toString();
  const d = abrir(`<div class="cuerpo"><h2>${t('Lista de referencias')}</h2><div id="estilo-ref"></div><ol class="lista-referencias lista-larga espacio-arriba" id="lista-ref"></ol></div>
    <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button><span id="bajar-ref" class="fila"></span><button class="btn primario" data-accion="bib-lista-copiar">${ico('copiar')}${t('Copiar')}</button></div>`, null, 'ancho');
  await ponerEstilos($('#estilo-ref', d), async (x) => {
    $('#bajar-ref', d).innerHTML = [['docx', 'Word'], ['odt', 'ODT'], ['txt', 'TXT']].map(([f, n]) => `<a class="btn" href="/api/exportar?formato=lista&como=${f}&${pedido(x)}" download>${ico('bajar')}${n}</a>`).join('');
    try {
      const { referencias } = await api(`/api/bibliografia/lista?${pedido(x)}`);
      $('#lista-ref', d).innerHTML = referencias.map((r) => `<li>${r.html}</li>`).join('');
    } catch (e) { avisar(e.message, 'error'); }
  });
}

/** Títulos Con Mayúsculas En Cada Palabra: se propone cómo quedan en APA, y la persona elige y corrige. */
async function titulosApa() {
  const { titulos: l } = await api('/api/titulos');
  if (!l.length) { avisar(t('Tus títulos ya están escritos como pide APA.'), 'ok'); return; }
  const d = abrir(`<div class="cuerpo"><h2>${t('Títulos como pide APA')}</h2><p class="tenue">${t('APA escribe el título de un artículo como una frase: solo con mayúscula inicial, la de después de los dos puntos y la de los nombres propios. Repásalos: algún nombre propio puede haberse quedado en minúscula.')}</p>
    <label class="en-linea"><input type="checkbox" id="titulos-todos" checked> ${t('Todos')}</label>
    <ul class="lista titulos-apa">${l.map((x) => `<li><input type="checkbox" checked data-id="${x.id}" aria-label="${t('Cambiar')}: ${esc(x.titulo)}"><div class="crece"><p class="tenue pequeno">${esc(x.titulo)}</p><textarea rows="1" aria-label="${t('Título nuevo')}">${esc(x.propuesta)}</textarea></div></li>`).join('')}</ul></div>
    <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario" data-accion="bib-titulos-poner">${t('Cambiar los marcados')}</button></div>`, null, 'ancho');
  $('#titulos-todos', d).addEventListener('change', (e) => $$('.titulos-apa [data-id]', d).forEach((x) => { x.checked = e.target.checked; }));
}

// ------------------------------------------------------------------ añadir
const alAcabar = () => { olvidar(); if (location.hash.startsWith('#biblioteca') && $('#bib-lista')) cargar(); };
async function subir(archivos, listas = false) {
  if (!archivos.length) return;
  const suyos = await Promise.all(archivos.map(sonApuntes));
  const refs = archivos.filter((a, i) => listas || suyos[i] || /\.(ris|bib|bibtex|nbib|enw|xml|json|csv|tsv)$/i.test(a.name));
  const docs = archivos.filter((a) => !refs.includes(a));
  const c = $('#bib-aviso');
  const cuenta = { nuevos: 0, completados: 0, repetidos: 0, errores: 0 };
  const mios = { fichas: 0, subrayados: 0 };
  const [fallos, dudas] = [[], []];
  const sumar = (r) => { dudas.push(...(r.avisos || []).map((x) => `${tServidor(x.cual)}: ${tServidor(x.que)}`)); for (const k of Object.keys(cuenta)) cuenta[k] += r.resumen[k] || 0; for (const k of Object.keys(mios)) mios[k] += r.apuntes?.[k] || 0; fallos.push(...r.resultados.filter((x) => x.estado === 'error').map((x) => `${x.archivo || x.titulo}: ${x.error}`)); };
  const todos = [...refs, ...docs];
  for (const [i, a] of todos.entries()) {
    if (c) c.innerHTML = `<div class="panel plano"><progress aria-label="${t('Avance')}" max="${todos.length}" value="${i}"></progress><p class="tenue pequeno">${t('{i} de {n}', { i: i + 1, n: todos.length })}: ${esc(a.name)}</p><p class="tenue muy-pequeno">${queSale()}</p></div>`;
    const f = new FormData();
    f.append('archivo', a);
    try { sumar(await api(refs.includes(a) ? '/api/importar/bibliografia' : '/api/subir', { formulario: f })); } catch (e) { cuenta.errores += 1; fallos.push(`${a.name}: ${e.message}`); }
  }
  avisar([cuenta.nuevos && t('{n} nuevos', { n: cuenta.nuevos }), cuenta.completados && t('{n} completados', { n: cuenta.completados }), cuenta.repetidos && t('{n} ya estaban', { n: cuenta.repetidos }), ...traidos(mios), cuenta.errores && t('{n} con error', { n: cuenta.errores })].filter(Boolean).join(' · '), cuenta.errores ? 'error' : 'ok');
  const parte = (titulo, l) => (l.length ? `<h2>${titulo}</h2><ul class="lista pequeno">${l.slice(0, 200).map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : '');
  if (fallos.length || dudas.length) abrir(`<div class="cuerpo">${parte(t('No se pudieron añadir'), fallos)}${parte(t('Compruébalas: el archivo no las trae bien'), dudas)}</div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
  alAcabar();
}
const carpeta = (titulo, boton, descripcion) => pedir(titulo, [{ nombre: 'ruta', etiqueta: t('Ruta de la carpeta'), valor: localStorage.getItem(recuerdo('carpeta')) || '', ayuda: '/Users/…/Artículos', requerido: true }, { nombre: 'subcarpetas', etiqueta: t('También las subcarpetas'), tipo: 'casilla', valor: true }], boton, { descripcion: `${descripcion} ${t('En un Mac: elige la carpeta en el Finder, pulsa ⌥⌘C y pega aquí su ruta.')}` });

async function zotero() {
  const { bases } = await api('/api/importar/zotero');
  const r = await pedir(t('Traer de Zotero'), bases.length > 1 ? [{ nombre: 'ruta', etiqueta: t('Biblioteca de Zotero'), tipo: 'lista', ancho: true, opciones: bases.map((b) => [b, b]) }] : [{ nombre: 'ruta', etiqueta: t('Archivo zotero.sqlite'), valor: bases[0] || '', ayuda: '/Users/…/Zotero/zotero.sqlite', requerido: true }], t('Traer'), { descripcion: t('Copia las referencias, los PDF, las etiquetas, las notas y lo que subrayaste. No se escribe nada en Zotero, que puede estar abierto. Si ya lo trajiste, solo añade lo nuevo.') });
  if (!r) return;
  const { tarea } = await api('/api/importar/zotero', { datos: r });
  avisar(t('Trayendo tu Zotero: puedes seguir trabajando.'));
  seguir(tarea, (x) => {
    const f = x.resultado?.adjuntos_que_faltan || [];
    if (f.length) abrir(`<div class="cuerpo"><h2>${t('Adjuntos que no están en este equipo')}</h2><p class="tenue">${t('Zotero los tiene solo en la nube. Ábrelos una vez en Zotero y vuelve a traerlos.')}</p><ul class="lista pequeno">${f.slice(0, 200).map((y) => `<li>${esc(y.titulo)}</li>`).join('')}</ul></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
    alAcabar();
  });
}

export const anadirDe = { carpeta: () => acciones['bib-carpeta'](), zotero, vincular: () => acciones['bib-vincular']() };

Object.assign(acciones, {
  'bib-tipo': (b) => { s.tipo = b.dataset.tipo; marcarPuesto($$('[data-accion=bib-tipo]'), b); cargar(); },
  'bib-favoritos': (b) => { s.favoritos = !s.favoritos; b.classList.toggle('si', s.favoritos); b.setAttribute('aria-pressed', s.favoritos); cargar(); },
  'bib-quitar': (b) => quitar(b.dataset.f),
  'bib-sin-filtros': () => { Object.assign(s, { q: '', tipo: '', etiqueta: '', lectura: '', favoritos: false, aviso: '' }); if (location.hash === '#biblioteca') acciones.recargar(); else location.hash = '#biblioteca'; },
  'bib-estrella': async (b) => { const d = s.docs.find((x) => x.id === Number(b.dataset.id)); d.favorito = !d.favorito; await api(`/api/documentos/${d.id}`, { metodo: 'PUT', datos: { favorito: d.favorito } }); b.classList.toggle('si', d.favorito); },
  'bib-varias': () => cambiarVarias([...seleccion], s.etiquetas.map((e) => e.etiqueta)),
  'bib-lectura': (b) => aplicar([...seleccion], { lectura: b.dataset.l }),
  'bib-titulos': titulosApa,
  'bib-titulos-poner': async () => {
    const cambios = $$('.titulos-apa li').filter((li) => $('[data-id]', li).checked).map((li) => ({ id: Number($('[data-id]', li).dataset.id), titulo: $('textarea', li).value.trim() })).filter((x) => x.titulo);
    if (cambios.length) await api('/api/titulos', { datos: { cambios } });
    cerrar();
    avisar(tn(cambios.length, 'título cambiado', 'títulos cambiados'), 'ok');
    alAcabar();
  },
  'bib-nada': () => { limpiar(); pintar(); },
  'bib-descubrir': async () => (await import('./descubrir.js')).desde([...seleccion]),
  'bib-lista': (b) => listaDeReferencias(b.dataset.todo ? [] : [...seleccion]),
  'bib-lista-copiar': () => copiar($$('#lista-ref li').map((l) => l.textContent).join('\n'), undefined, $$('#lista-ref li').map((l) => `<p>${l.innerHTML}</p>`).join('')),
  'bib-etiquetar': async () => {
    const r = await pedir(t('Etiquetar los elegidos'), [{ nombre: 'etiquetas', etiqueta: t('Etiquetas que añadir, separadas por comas'), requerido: true }], t('Añadir'));
    if (r) await aplicar([...seleccion], { poner: r.etiquetas });
  },
  'bib-borrar': async () => {
    const n = seleccion.size;
    if (!(await confirmar(t('¿Quitar {n} de la biblioteca?', { n: tn(n, 'documento', 'documentos') }), t('Quitar'), `${await dondeSeUsan([...seleccion])}${t('Se borran su texto, sus notas y sus recortes, y la copia del PDF que guarda RAGIS. Los archivos de tus carpetas no se tocan.')}`))) return;
    for (const id of seleccion) await api(`/api/documentos/${id}`, { metodo: 'DELETE' }).catch(() => {});
    limpiar();
    avisar(t('{n} quitados.', { n: entero(n) }), 'ok');
    cargar();
  },
  'bib-carpeta': async () => { const r = await carpeta(t('Añadir una carpeta'), t('Añadir'), t('Los PDF repetidos se saltan y los que ya tienen su referencia se unen a ella.')); if (!r) return; localStorage.setItem(recuerdo('carpeta'), r.ruta); const { tarea, archivos } = await api('/api/importar/carpeta', { datos: r }); avisar(t('Leyendo {n}: puedes seguir trabajando.', { n: tn(archivos, 'archivo', 'archivos') })); seguir(tarea, alAcabar); },
  'bib-vincular': async () => {
    const r = await carpeta(t('Unir los PDF que ya tengo'), t('Buscar y unir'), t('Compara cada archivo con tus documentos (DOI, título y texto). Con su PDF, las citas tienen página y puedes verlas señaladas.'));
    if (!r) return;
    localStorage.setItem(recuerdo('carpeta'), r.ruta);
    const { tarea } = await api('/api/importar/vincular', { datos: r });
    avisar(t('Comparando archivos…'));
    seguir(tarea, (x) => {
      const l = x.resultado?.sin_pareja || [];
      if (l.length) abrir(`<div class="cuerpo"><h2>${t('Sin pareja en tu biblioteca')}</h2><p class="tenue">${t('Estos archivos no corresponden a ningún documento. Para añadirlos como nuevos usa Añadir → Una carpeta.')}</p><ul class="lista pequeno">${l.slice(0, 200).map((y) => `<li>${esc(y.archivo || y)}</li>`).join('')}</ul></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
      alAcabar();
    });
  },
  'bib-zotero': zotero,
  'bib-doi': async () => {
    const r = await pedir(t('Añadir por DOI o ISBN'), [{ nombre: 'doi', etiqueta: t('DOI, ISBN, PMID o número de arXiv'), ayuda: '10.1037/0022-0167.53.1.80', requerido: true }], t('Añadir'));
    if (!r) return;
    const x = await api('/api/referencias', { datos: { doi: r.doi } });
    const { id, estado } = x.resultado;
    if (estado === 'repetido') avisar(t('Ya la tenías.')); else if (!x.referencia.doi) avisar(t('Añadida.'), 'ok'); else {
      avisar(t('Añadida. Buscando su PDF abierto…'), 'ok');
      const { tarea } = await api(`/api/documentos/${id}/acceso-abierto`, { metodo: 'POST' });
      seguir(tarea, alAcabar);
    }
    location.hash = `#documento/${id}`;
  },
  'bib-manual': async () => {
    const r = await pedir(t('Añadir a mano'), camposFicha({ titulo: '', autores: '', revista: '', volumen: '', numero: '', paginas: '', doi: '', otro_id: '', resumen: '', clase: 'book' }), t('Añadir'));
    if (!r) return;
    const { clase, ...d } = r;
    const x = await api('/api/referencias', { datos: { referencia: { ...d, tipo: clase, ...leerAnio(r.anio) } } });
    location.hash = `#documento/${x.resultado.id}`;
  },
  'bib-abiertos': async () => { const { tarea } = await api('/api/acceso-abierto', { metodo: 'POST' }); avisar(t('Buscando los PDF que faltan: puede tardar varios minutos.')); seguir(tarea, alAcabar); },
  'bib-dois': async () => { const { tarea } = await api('/api/biblioteca/verificar', { metodo: 'POST' }); avisar(t('Comprobando los identificadores…')); seguir(tarea, alAcabar); },
  'bib-fichas': async () => { const { tarea } = await api('/api/biblioteca/fichas', { metodo: 'POST' }); avisar(t('Pidiendo los datos a las bases: puede tardar varios minutos.')); seguir(tarea, alAcabar); },
});
