// RAGIS · Literatura: un solo cuadro para buscar por tema, por campos, por identificador o pegando una referencia.
// Los resultados llegan según responden las bases; a la derecha, el panel de lectura con la ficha, el PDF y las citas.
import { $, $$, api, autoria, avisar, aviso, cabecera, descargarTexto, entero, esc, ESQUELETO, flujo, ico, menu, normal, num, recuerdo, resaltar, t, tn, tServidor, vacio, IDIOMA } from '../js/base.js';
import { puedo } from '../js/compartido.js';
import { acciones, pedir, seguir } from '../js/dialogos.js';
import novedades, { vigilar } from './novedades.js';
import descubrir, { partes, tecla as teclaDescubrir } from './descubrir.js';
import { IDIOMAS, TIPOS } from '../js/ficha.js';
import { nombreDePais, REGION } from '../js/paises.js';
import { abierta, anadir, BASES, cerrarPanel, clave, insigniaDoi, mostrar, opcionesFormato, paraServidor, retractada, sinPermiso, verPestana } from '../js/obra.js';
import { pintarFiltros } from '../js/piezas.js';
import { entrarEn, salirDe } from '../js/teclado.js';

const s = {
  q: '', desde: '', hasta: '', abierto: false, preprints: false, orden: 'mejores', tipo: '', idiomas: [], paises: '', en: '',
  fuentes: JSON.parse(localStorage.getItem(recuerdo('lit.fuentes')) || 'null'),
  bases: [], revisiones: [], revision: null, obras: [], estados: [], sel: new Set(), pagina: 1, r: null, error: '', control: null, facetas: {},
};
const ORDENES = [['mejores', 'Mejores'], ['relevancia', 'Relevancia'], ['citas', 'Más citados'], ['recientes', 'Más recientes']];
const palabras = () => `${s.q} ${s.r?.en_ingles || ''}`.replace(/\b\w+:/g, ' ').split(/[^\p{L}\p{N}]+/u).filter((x) => x.length > 3 && !/^(and|not|para|como|with|from|entre|sobre)$/i.test(x));

export default async function literatura(v, arg) {
  const nov = /^novedades\/(\d*)$/.exec(arg || '');
  if (nov) { await novedades(v, nov[1]); return; }
  if (/^descubrir(\/|$)/.test(arg || '')) { await descubrir(v, arg); return; }
  const m = /^revision\/(\d+)$/.exec(arg || '');
  const [f, { revisiones }, { vigilancias }, a] = await Promise.all([api('/api/fuentes'), api('/api/revisiones'), api('/api/novedades'), s.listo ? null : api('/api/ajustes')]);
  s.bases = f.fuentes;
  s.revisiones = revisiones.map((x) => x.revision);
  if (a) { s.idiomas = a.config.idiomas_literatura || []; s.listo = true; }
  s.fuentes = (s.fuentes || f.fuentes.filter((x) => x.activa).map((x) => x.id)).filter((id) => f.fuentes.some((x) => x.id === id && x.lista));
  if (m) s.revision = Number(m[1]);
  const rev = s.revisiones.find((x) => x.id === s.revision);
  v.classList.add('ancha');
  if (!puedo('biblioteca')) { v.innerHTML = cabecera(t('Literatura'), '') + partes('') + aviso(sinPermiso(), 'info'); return; }
  v.innerHTML = cabecera(t('Literatura'), t('Busca a la vez en varias bases científicas. Solo salen de tu equipo la consulta y los identificadores, nunca tus documentos.'), `<a class="btn" href="#literatura/novedades/">${ico('reloj')}${t('Novedades')}${pendientes(vigilancias)}</a>`) + partes('') + `
    ${rev ? aviso(`${t('Buscando para la revisión «{r}»: lo que elijas se añade ahí, con su estrategia de búsqueda.', { r: esc(rev.nombre) })} <button class="btn mini" data-accion="lit-sin-revision">${t('Dejar de hacerlo')}</button>`, 'info') : ''}
    <form class="buscador" id="form-lit" role="search">
      <div class="campo-grande">${ico('buscar')}<textarea name="q" rows="1" required maxlength="4000" aria-label="${t('Qué buscar')}" placeholder="${t('Un tema, un DOI, un PMID o una referencia completa pegada tal cual')}">${esc(s.q)}</textarea><button class="btn primario">${t('Buscar')}</button></div>
      <div class="fila ayudas-busqueda"><span class="tenue pequeno">${t('Acotar:')}</span>${[[t('autor:'), 'autor'], [t('titulo:'), 'título'], [t('revista:'), 'revista'], [t('año:'), 'año'], ['"', 'frase exacta'], ['-', 'sin esta palabra']].map(([x, n]) => `<button type="button" class="btn mini fantasma" data-accion="lit-campo" data-x="${esc(x)}">${t(n)}</button>`).join('')}
        <span class="crece"></span><button type="button" class="btn mini fantasma" data-accion="lit-filtros" aria-expanded="false" aria-controls="filtros-lit">${ico('filtro')}${t('Bases y filtros')}<span id="n-filtros"></span></button></div>
      <div id="filtros-lit" class="filtros" hidden>
        <fieldset><legend>${t('Bases')}</legend>${f.fuentes.filter((b) => b.lista).map((b) => `<label class="pastilla"><input type="checkbox" name="fuente" value="${b.id}" ${s.fuentes.includes(b.id) ? 'checked' : ''}>${esc(tServidor(b.nombre))}</label>`).join('')}${f.fuentes.some((b) => !b.lista) ? `<a class="pequeno" href="#ajustes/literatura">${t('Con tu clave: {b}', { b: f.fuentes.filter((b) => !b.lista).map((b) => tServidor(b.nombre)).join(', ') })}</a>` : ''}<span id="notas-bases" class="tenue pequeno"></span></fieldset>
        <fieldset><legend>${t('Idioma de la obra')}</legend>${['es', 'pt', 'en'].map((k) => `<label class="pastilla"><input type="checkbox" name="idioma" value="${k}" ${s.idiomas.includes(k) ? 'checked' : ''}>${t(IDIOMAS[k])}</label>`).join('')}<span class="tenue pequeno">${t('ninguno = todos')}</span></fieldset>
        <fieldset><legend>${t('País')}</legend><label class="en-linea">${t('Hecho o publicado en')} <select name="paises"><option value="">${t('cualquier país')}</option><option value="latam">${t('América Latina y el Caribe')}</option>${REGION.map((k) => `<option value="${k}">${esc(nombreDePais(k))}</option>`).join('')}</select></label></fieldset>
        <fieldset><legend>${t('Otros')}</legend><label class="en-linea">${t('Desde')} <input name="desde" type="number" min="1800" max="2100" class="corto" value="${esc(s.desde)}"></label><label class="en-linea">${t('hasta')} <input name="hasta" type="number" min="1800" max="2100" class="corto" value="${esc(s.hasta)}"></label>
          <label class="en-linea">${t('Tipo')} <select name="tipo"><option value="">${t('todos')}</option><option value="article">${t('Artículo')}</option><option value="review">${t('Revisión')}</option></select></label>
          <label class="pastilla"><input type="checkbox" name="abierto" ${s.abierto ? 'checked' : ''}>${t('Solo acceso abierto')}</label><label class="pastilla"><input type="checkbox" name="preprints" ${s.preprints ? 'checked' : ''}>${t('Incluir preprints')}</label></fieldset>
      </div></form>
    <div id="lit-puestos"></div>
    <div class="dos-paneles" id="paneles-lit"><section class="panel-lista" aria-label="${t('Resultados')}"><div id="estado-lit" aria-live="polite"></div><div id="obras"></div></section><aside class="panel-lectura" id="lectura" aria-label="${t('Lectura')}" hidden></aside></div>
    <div id="barra-seleccion" class="barra-seleccion" hidden></div>`;
  const form = $('#form-lit');
  const q = form.q;
  q.addEventListener('focus', () => api('/api/preparar', { metodo: 'POST' }).catch(() => {}), { once: true }); // el modelo que traduce se carga mientras se escribe
  form.tipo.value = s.tipo;
  form.paises.value = s.paises;
  const crecer = () => { q.style.height = 'auto'; q.style.height = `${Math.min(180, q.scrollHeight)}px`; };
  q.addEventListener('input', crecer);
  q.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); form.requestSubmit(); } });
  form.addEventListener('submit', (e) => { e.preventDefault(); leerFormulario(); s.en = ''; buscar(); });
  $('#filtros-lit').addEventListener('change', () => { leerFormulario(); contarFiltros(); });
  contarFiltros();
  crecer();
  const nueva = arg && !m && arg !== s.q ? arg : '';
  if (nueva) { s.q = nueva; q.value = nueva; s.en = ''; buscar(); } else if (s.r || s.obras.length) { pintar(); pintarEstado(); } else { inicio(); q.focus(); }
}

const pendientes = (v) => { const n = v.reduce((a, x) => a + x.nuevas, 0); return n ? ` <span class="estado ok">${entero(n)}</span>` : ''; };
const inicio = () => {
  $('#obras').innerHTML = `<div class="ejemplos"><h2>${t('Puedes escribir')}</h2><ul class="lista">${[
    IDIOMA === 'en' ? ['meaning in life in older adults', 'un tema, con tus palabras'] : ['sentido de vida en adultos mayores', 'un tema: también se busca su traducción al inglés'],
    [`${t('autor:')}Steger "meaning in life" ${t('año:')}2006-2012`, 'campos, frases exactas y años'],
    ['10.1037/0022-0167.53.1.80', 'un DOI, PMID, PMCID o número de arXiv (o varios)'],
    ['Frankl, V. E. (1985). Man\'s search for meaning. Pocket Books.', 'una referencia copiada de otro artículo'],
  ].map(([x, d]) => `<li><button class="enlace" data-accion="lit-ejemplo" data-q="${esc(x)}"><code>${esc(x)}</code></button><div class="tenue pequeno">${t(d)}</div></li>`).join('')}</ul></div>`;
};

function leerFormulario() {
  const f = $('#form-lit');
  const marcadas = (n) => $$(`input[name=${n}]:checked`, f).map((x) => x.value);
  Object.assign(s, { q: f.q.value.trim(), desde: f.desde.value, hasta: f.hasta.value, tipo: f.tipo.value, paises: f.paises.value, abierto: f.abierto.checked, preprints: f.preprints.checked, idiomas: marcadas('idioma'), fuentes: marcadas('fuente') });
  localStorage.setItem(recuerdo('lit.fuentes'), JSON.stringify(s.fuentes));
}
function contarFiltros() {
  $('#notas-bases').innerHTML = s.bases.filter((b) => b.nota && s.fuentes.includes(b.id)).map((b) => `<span class="nota-base">${esc(t(b.nota))}</span>`).join(' ');
  const n = [s.desde, s.hasta, s.tipo, s.paises, s.abierto, s.preprints, s.idiomas.length].filter(Boolean).length;
  $('#n-filtros').textContent = `: ${tn(s.fuentes.length, 'base', 'bases')}${n ? ` · ${tn(n, 'filtro', 'filtros')}` : ''}`;
  pintarFiltros($('#lit-puestos'), puestos(), 'lit-quitar');
}
/** Los filtros de la búsqueda, que van a las bases, y los que se ponen después sobre lo que ya llegó. */
const puestos = () => [
  s.desde && ['desde', `${t('Desde')} ${s.desde}`], s.hasta && ['hasta', `${t('Hasta')} ${s.hasta}`], s.tipo && ['tipo', `${t('Tipo')}: ${s.tipo === 'review' ? t('Revisión') : t('Artículo')}`],
  s.abierto && ['abierto', t('Solo acceso abierto')], s.preprints && ['preprints', t('Incluir preprints')], ...s.idiomas.map((k) => [`idioma:${k}`, `${t('Idioma')}: ${t(IDIOMAS[k] || k)}`]),
  ...Object.entries(s.facetas).flatMap(([k, v]) => (SI_NO[k] ? (v ? [[`faceta:${k}`, t(SI_NO[k][0])]] : []) : [...v].map((x) => [`faceta:${k}:${x}`, `${t(FACETAS[k][0])}: ${x}`]))),
].filter(Boolean);
/** Quita uno, o todos si va vacío. Los que cambian lo que se pidió a las bases vuelven a buscar; los demás solo repintan. */
function quitar(cual) {
  const [que, k, ...resto] = cual.split(':');
  if (que === 'faceta') { if (SI_NO[k]) s.facetas[k] = false; else s.facetas[k].delete(resto.join(':')); pintar(); return; }
  const deBases = puestos().some(([x]) => !x.startsWith('faceta:'));
  if (!cual) Object.assign(s, { desde: '', hasta: '', tipo: '', abierto: false, preprints: false, idiomas: [], facetas: {} });
  else if (que === 'idioma') s.idiomas = s.idiomas.filter((x) => x !== k);
  else s[que] = que === 'abierto' || que === 'preprints' ? false : '';
  const f = $('#form-lit');
  for (const x of ['desde', 'hasta', 'tipo']) f[x].value = s[x];
  f.abierto.checked = s.abierto;
  f.preprints.checked = s.preprints;
  $$('input[name=idioma]', f).forEach((x) => { x.checked = s.idiomas.includes(x.value); });
  contarFiltros();
  if (deBases && (s.r || s.buscando)) buscar(); else if (s.obras.length) pintar();
}

// ------------------------------------------------------------------ buscar
const peticion = () => ({ q: s.q, en: s.en, fuentes: s.fuentes.join(','), abierto: s.abierto, preprints: s.preprints, tipo: s.tipo, idiomas: s.idiomas.join(',') || 'todos', paises: s.paises, ...(s.desde && { desde: Number(s.desde) }), ...(s.hasta && { hasta: Number(s.hasta) }) });
async function buscar(mas = false) {
  if (!s.q) return;
  if (!s.fuentes.length) { avisar(t('Elige al menos una base.'), 'error'); return; }
  s.control?.abort();
  const control = new AbortController();
  s.control = control;
  if (mas) s.pagina += 1; else { Object.assign(s, { pagina: 1, obras: [], r: null, facetas: {}, error: '' }); s.sel.clear(); cerrarPanel(); history.replaceState(null, '', `#literatura/${encodeURIComponent(s.q)}`); }
  s.buscando = true;
  s.estados = s.fuentes.map((id) => ({ fuente: id, nombre: BASES[id]?.[1] || id, estado: 'cargando' }));
  pintarEstado();
  if (!mas) $('#obras').innerHTML = ESQUELETO + ESQUELETO;
  const datos = { ...peticion(), orden: s.orden, pagina: s.pagina };
  const previas = s.obras;
  const unir = (l) => { const ya = new Set(previas.map(clave)); return mas ? [...previas, ...l.filter((o) => !ya.has(clave(o)))] : l; };
  try {
    await flujo('/api/literatura/flujo', datos, (ev, d) => {
      if (ev === 'fuente') { s.estados = s.estados.map((e) => (e.fuente === d.fuente ? d : e)); pintarEstado(); }
      else if (ev === 'parcial') { if (!mas) { s.obras = d.obras; pintar(); } }
      else if (ev === 'resultado') { s.r = d; s.obras = unir(d.obras); s.estados = d.estado_fuentes; }
      else if (ev === 'error') throw new Error(tServidor(d.error));
    }, control.signal);
  } catch (e) {
    if (e.name === 'AbortError') return;
    s.error = e.message;
  }
  if (s.control !== control) return;
  s.buscando = false;
  pintarEstado();
  pintar();
  // un identificador o una cita reconocida: se abre directamente
  if (!mas && s.obras.length === 1 && !abierta()) abrirObra(0);
}

function pintarEstado() {
  const c = $('#estado-lit');
  if (!c) return;
  const r = s.r;
  const bases = s.estados.map((e) => {
    const [k, i] = e.estado === 'ok' ? ['ok', 'ok'] : e.estado === 'cargando' ? ['info', 'reloj'] : e.estado === 'desactivada' ? ['', 'info'] : ['aviso', 'alerta'];
    return `<span class="estado ${k}" title="${esc(tServidor(e.mensaje) || e.consulta_enviada || '')}">${ico(i)}${esc(tServidor(e.nombre))}${e.estado === 'ok' ? ` <b>${entero(e.total)}</b>` : e.estado === 'cargando' ? '' : `: ${esc(tServidor(e.mensaje || e.estado))}`}</span>`;
  }).join('');
  const ingles = r?.en_ingles ? `<div class="en-ingles">${ico('mundo')}<span>${t('También busqué en inglés:')}</span> <input id="en-ingles" value="${esc(r.en_ingles)}" aria-label="${t('Búsqueda en inglés')}"><button class="btn mini" data-accion="lit-en">${t('Repetir')}</button><button class="btn mini fantasma" data-accion="lit-en" data-no="1">${t('Sin traducir')}</button></div>`
    : s.en === 'no' && ['es', 'pt'].includes(r?.idioma) ? `<div class="en-ingles"><button class="btn mini fantasma" data-accion="lit-en">${ico('mundo')}${t('Buscar también en inglés')}</button></div>` : '';
  c.innerHTML = `<div class="progreso-bases">${bases}</div>${ingles}
    ${r?.aviso ? aviso(esc(tServidor(r.aviso)), 'info') : ''}${r?.no_encontradas?.length ? aviso(`${t('Sin encontrar:')} ${r.no_encontradas.map(esc).join(' · ')}`) : ''}`;
  const en = $('#en-ingles');
  en?.addEventListener('keydown', (e) => { if (e.key === 'Enter') $('[data-accion=lit-en]').click(); });
}

// ------------------------------------------------------------------ filtros sobre lo encontrado
const quinquenio = (a) => (a ? `${Math.floor(a / 5) * 5}–${Math.floor(a / 5) * 5 + 4}` : t('sin año'));
const FACETAS = {
  anio: ['Año', (o) => [quinquenio(o.anio)]], tipo: ['Tipo', (o) => [t(TIPOS[o.tipo] || 'Otro')]], revista: ['Revista', (o) => (o.revista ? [o.revista] : [])],
  idioma: ['Idioma', (o) => (o.idioma ? [t(IDIOMAS[o.idioma] || o.idioma)] : [])], base: ['Base', (o) => (o.fuentes || []).map((f) => BASES[f]?.[1] || f)],
};
const SI_NO = { pdf: ['Con PDF abierto', (o) => Boolean(o.pdf_url)], resumen: ['Con resumen', (o) => Boolean(o.resumen)], nuevas: ['Ocultar las que ya tengo', (o) => !o.en_biblioteca] };
const pasa = (o, salvo) => Object.entries(s.facetas).every(([k, v]) => k === salvo || (SI_NO[k] ? !v || SI_NO[k][1](o) : !v.size || FACETAS[k][1](o).some((x) => v.has(x))));
const visibles = () => s.obras.filter((o) => pasa(o));

function barraFacetas() {
  const menus = Object.entries(FACETAS).map(([k, [n, de]]) => {
    const cuenta = new Map();
    for (const o of s.obras.filter((x) => pasa(x, k))) for (const x of new Set(de(o))) cuenta.set(x, (cuenta.get(x) || 0) + 1);
    const puestas = s.facetas[k] || new Set();
    const lista = [...cuenta].sort((a, b) => (k === 'anio' ? b[0].localeCompare(a[0]) : b[1] - a[1])).slice(0, 14);
    if (lista.length < 2 && !puestas.size) return '';
    return menu(`${t(n)}${puestas.size ? ` · ${puestas.size}` : ''}`, lista.map(([x, c]) => `<label class="opcion"><input type="checkbox" data-faceta="${k}" value="${esc(x)}" ${puestas.has(x) ? 'checked' : ''}><span class="crece">${esc(x)}</span><small>${c}</small></label>`).join(''), `btn mini ${puestas.size ? 'suave' : ''}`);
  }).join('');
  const puestos = Object.entries(SI_NO).filter(([k]) => s.obras.some((o) => SI_NO[k][1](o)) || s.facetas[k]).map(([k, [n]]) => `<label class="pastilla"><input type="checkbox" data-faceta="${k}" ${s.facetas[k] ? 'checked' : ''}>${t(n)}</label>`).join('');
  return `<div class="fila facetas">${menus}${puestos}<span class="crece"></span><label class="en-linea pequeno">${t('Orden')} <select id="orden-lit" class="mini">${ORDENES.map(([k, n]) => `<option value="${k}" ${k === s.orden ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label></div>`;
}

// ------------------------------------------------------------------ lista
function tarjeta(o) {
  const i = s.obras.indexOf(o);
  const p = palabras();
  const bases = (o.fuentes || []).map((f) => `<abbr title="${esc(BASES[f]?.[1] || f)}">${esc(BASES[f]?.[0] || f)}</abbr>`).join(' ');
  const datos = [
    o.citas ? `<span>${tn(o.citas, 'cita', 'citas')}${o.citas_por_anio >= 1 ? ` · ${num(o.citas_por_anio, o.citas_por_anio < 10 ? 1 : 0)}/${t('año')}` : ''}</span>` : '',
    o.pdf_url ? `<button class="estado ok" data-accion="lit-pdf" data-i="${i}">${ico('pdf')}${t('Ver PDF')}</button>` : o.abierto ? `<span class="estado ok">${t('acceso abierto')}</span>` : '',
    o.preprint ? '<span class="estado">preprint</span>' : '', o.tipo === 'review' ? `<span class="estado info">${t('Revisión')}</span>` : '',
    o.doi && ['discrepante', 'no_existe'].includes(o.estado_doi) ? insigniaDoi(o) : '',
    (o.avisos || []).some((a) => a.tipo === 'expression_of_concern') ? `<span class="estado aviso">${t('Expresión de preocupación')}</span>` : '',
    o.en_biblioteca ? `<a class="estado ok" href="#documento/${o.en_biblioteca}">${ico('ok')}${t('en tu biblioteca')}</a>` : '',
  ].filter(Boolean).join('');
  return `<article class="obra ${o.retractado ? 'retractada' : ''} ${abierta() && clave(abierta()) === clave(o) ? 'abierta' : ''}" data-i="${i}" tabindex="-1">
    <input type="checkbox" class="sel-obra" ${s.sel.has(clave(o)) ? 'checked' : ''} aria-label="${t('Seleccionar')}: ${esc(o.titulo)}">
    <div class="datos-obra"><h3><button class="enlace" data-accion="lit-abrir" data-i="${i}">${resaltar(o.titulo, p)}</button></h3>
      <div class="meta">${esc(autoria(o) || t('Sin autor'))}${o.revista ? ` · <em>${esc(o.revista)}</em>` : ''}</div>${retractada(o)}
      ${o.resumen ? `<p class="extracto">${resaltar(extracto(o.resumen, p), p)}</p>` : ''}
      <div class="fila meta">${datos}<span class="crece"></span><span class="bases-obra">${bases}</span></div></div></article>`;
}

/** El trozo del resumen con más palabras de la búsqueda. */
function extracto(texto, p) {
  const frases = texto.split(/(?<=[.!?])\s+/);
  const claves = p.map((x) => normal(x).slice(0, 7));
  let mejor = 0;
  let max = -1;
  frases.forEach((f, i) => { const n = normal(f); const c = claves.filter((x) => n.includes(x)).length; if (c > max) { max = c; mejor = i; } });
  const r = frases.slice(mejor).join(' ');
  return (mejor ? '… ' : '') + (r.length > 320 ? `${r.slice(0, 320)}…` : r);
}

function pintar() {
  const c = $('#obras');
  if (!c) return;
  pintarFiltros($('#lit-puestos'), puestos(), 'lit-quitar');
  if (s.error && !s.obras.length) { c.innerHTML = aviso(esc(s.error), 'error'); return; }
  const v = visibles();
  const mas = s.r && s.r.tipo === 'temas' && s.r.obras.length > 0;
  c.innerHTML = !s.obras.length ? (s.buscando ? ESQUELETO : vacio('mundo', t('Sin resultados'), t('Prueba con menos palabras, sin filtros o con más bases.'))) : `${s.obras.length > 1 ? barraFacetas() : ''}
    <div class="fila cuenta-lit"><label class="en-linea pequeno"><input type="checkbox" id="todas-lit"> ${v.length === s.obras.length ? tn(v.length, 'obra', 'obras') : t('{a} de {b} obras', { a: v.length, b: s.obras.length })}</label><span class="crece"></span>
      ${s.r?.tipo === 'temas' && s.revisiones.length ? `<button class="btn mini ${s.revision ? 'primario' : 'fantasma'}" data-accion="lit-traer-todo">${ico('revision')}${t('Traerla entera a una revisión')}</button>` : ''}${s.r?.tipo === 'temas' ? `<button class="btn mini fantasma" data-accion="lit-vigilar">${ico('reloj')}${t('Vigilar')}</button>` : ''}${s.r?.estrategia_id ? menu(`${ico('doc')}${t('Estrategia')}`, `<a class="opcion" href="/api/literatura/estrategias.md" download>${ico('bajar')}<span>Markdown<small>${t('Texto para la sección de métodos (PRISMA-S)')}</small></span></a><a class="opcion" href="/api/literatura/estrategias.csv" download>${ico('bajar')}<span>CSV</span></a>`, 'btn mini fantasma', 'derecha') : ''}</div>
    ${v.map(tarjeta).join('') || vacio('filtro', t('Ninguna obra cumple esos filtros'), t('Las bases sí encontraron obras: quita algún filtro para verlas.'), `<button class="btn" data-accion="lit-sin-facetas">${t('Quitar los filtros')}</button>`)}
    ${mas ? `<div class="barra centrada"><button class="btn" data-accion="lit-mas">${t('Cargar más')}</button></div>` : ''}`;
  $$('[data-faceta]', c).forEach((x) => x.addEventListener('change', () => {
    const k = x.dataset.faceta;
    if (SI_NO[k]) s.facetas[k] = x.checked; else { s.facetas[k] ||= new Set(); if (x.checked) s.facetas[k].add(x.value); else s.facetas[k].delete(x.value); }
    pintar();
  }));
  $('#orden-lit', c)?.addEventListener('change', (e) => { s.orden = e.target.value; buscar(); });
  $('#todas-lit', c).addEventListener('change', (e) => { v.forEach((o) => (e.target.checked ? s.sel.add(clave(o)) : s.sel.delete(clave(o)))); pintar(); });
  $$('.sel-obra', c).forEach((x) => x.addEventListener('change', () => { const k = clave(s.obras[Number(x.closest('.obra').dataset.i)]); if (x.checked) s.sel.add(k); else s.sel.delete(k); pintarSeleccion(); }));
  pintarSeleccion();
}

const elegidas = () => s.obras.filter((o) => s.sel.has(clave(o)));
function pintarSeleccion() {
  const b = $('#barra-seleccion');
  if (!b) return;
  const n = elegidas().length;
  b.hidden = !n;
  b.innerHTML = !n ? '' : `<strong>${tn(n, 'elegida', 'elegidas')}</strong>
    <button class="btn mini primario" data-accion="lit-sel-biblioteca" data-pdf="1">${ico('mas')}${t('Añadir con sus PDF')}</button><button class="btn mini" data-accion="lit-sel-biblioteca">${t('Solo las referencias')}</button>
    ${s.revisiones.length ? menu(`${ico('revision')}${t('A una revisión')}`, s.revisiones.map((x) => `<button class="opcion" data-accion="lit-sel-revision" data-id="${x.id}">${esc(x.nombre)}</button>`).join(''), 'btn mini', 'arriba') : ''}
    ${menu(`${ico('bajar')}${t('Descargar metadatos')}`, opcionesFormato('lit-sel-metadatos'), 'btn mini', 'arriba')}
    <span class="crece"></span><button class="btn mini fantasma" data-accion="lit-sel-nada">${t('No elegir ninguno')}</button>`;
}

function abrirObra(i, pestana = 'resumen') {
  const o = s.obras[i];
  if (!o) return;
  const l = $('#lectura');
  l.hidden = false;
  $('#paneles-lit').classList.add('con-lectura');
  mostrar(l, o, { palabras: palabras(), alCambiar: pintar, alCerrar: () => { salirDe(l); l.hidden = true; $('#paneles-lit')?.classList.remove('con-lectura'); $$('.obra.abierta').forEach((x) => x.classList.remove('abierta')); } }, pestana);
  entrarEn(l, cerrarPanel);
  $$('.obra').forEach((x) => x.classList.toggle('abierta', Number(x.dataset.i) === i));
  l.scrollTop = 0;
}

/** Teclado: j/k o flechas para moverse, p para el PDF, x para elegir, a para añadir, Escape para cerrar. */
export function tecla(e) {
  if ($('#paneles-des')) return teclaDescubrir(e);
  if (!$('#paneles-lit')) return false;
  const l = $$('.obra');
  const i = l.findIndex((x) => x.classList.contains('abierta'));
  const ir = (d) => { const x = l[Math.max(0, Math.min(l.length - 1, i + d))]; if (x) { abrirObra(Number(x.dataset.i)); $('[data-accion=lit-abrir]', x)?.focus({ preventScroll: true }); x.scrollIntoView({ block: 'nearest' }); } };
  const h = { j: () => ir(1), ArrowDown: () => ir(1), k: () => ir(-1), ArrowUp: () => ir(-1), p: () => i >= 0 && verPestana('pdf'), m: () => i >= 0 && verPestana('metadatos'), x: () => i >= 0 && $('.sel-obra', l[i]).click(), a: () => i >= 0 && $('[data-accion=obra-anadir]')?.click(), Escape: () => abierta() && cerrarPanel() }[e.key];
  if (!h || !l.length) return false;
  h();
  return true;
}

Object.assign(acciones, {
  'lit-abrir': (b) => abrirObra(Number(b.dataset.i)),
  'lit-pdf': (b) => abrirObra(Number(b.dataset.i), 'pdf'),
  'lit-ejemplo': (b) => { $('#form-lit').q.value = b.dataset.q; $('#form-lit').requestSubmit(); },
  'lit-mas': () => buscar(true),
  'lit-vigilar': () => vigilar({ ...peticion(), en: s.en || s.r?.en_ingles || '' }),
  'lit-traer-todo': async () => {
    const bases = s.estados.filter((e) => e.estado === 'ok');
    const r = await pedir(t('Traer la búsqueda entera a una revisión'), [{ nombre: 'revision', etiqueta: t('Revisión'), tipo: 'lista', ancho: true, valor: s.revision, opciones: s.revisiones.map((x) => [x.id, x.nombre]) }, { nombre: 'max', etiqueta: t('Como mucho, de cada base'), tipo: 'number', valor: 1000, requerido: true, extra: 'min="1" max="5000"' },
      { tipo: 'nota', html: `<p>${bases.map((e) => `${esc(tServidor(e.nombre))}: <strong>${entero(e.total)}</strong>`).join(' · ')}</p>${bases.some((e) => e.total > 5000) ? `<p>${t('Con tantos resultados no se puede cribar todo: acota la búsqueda antes. Crossref no entiende Y/O ni comillas y siempre da muchos; para una revisión sistemática suele quedarse fuera.')}</p>` : ''}` }], t('Traer'));
    if (!r) return;
    const { tarea } = await api(`/api/revisiones/${r.revision}/importar-busqueda`, { datos: { ...peticion(), en: s.en || s.r?.en_ingles || '', max: Number(r.max) } });
    avisar(t('Trayendo los registros. Puedes seguir con otra cosa.'));
    seguir(tarea, (x) => { if (x.estado === 'terminada' && location.hash.startsWith('#literatura')) location.hash = `#revision/${r.revision}/registros`; });
  },
  'lit-quitar': (b) => quitar(b.dataset.f),
  'lit-sin-facetas': () => { s.facetas = {}; pintar(); },
  'lit-sin-revision': () => { s.revision = null; location.hash = '#literatura'; },
  'lit-filtros': (b) => { const f = $('#filtros-lit'); f.hidden = !f.hidden; b.setAttribute('aria-expanded', !f.hidden); },
  'lit-campo': (b) => {
    const q = $('#form-lit').q;
    const x = b.dataset.x;
    const antes = q.value.slice(0, q.selectionStart);
    const elegido = q.value.slice(q.selectionStart, q.selectionEnd);
    q.setRangeText(`${antes && !/\s$/.test(antes) ? ' ' : ''}${x}${elegido}${x === '"' ? '"' : ''}`, q.selectionStart, q.selectionEnd, 'end');
    if (x === '"' && !elegido) q.selectionStart = q.selectionEnd = q.selectionEnd - 1;
    q.focus();
  },
  'lit-en': (b) => { s.en = b.dataset.no ? 'no' : $('#en-ingles')?.value.trim() || ''; buscar(); },
  'lit-sel-nada': () => { s.sel.clear(); pintar(); },
  'lit-sel-biblioteca': async (b) => { const l = elegidas(); await anadir(l, b.dataset.pdf === '1', pintar); pintar(); },
  'lit-sel-revision': async (b) => {
    const r = await api(`/api/revisiones/${b.dataset.id}/importar-obras`, { datos: { obras: elegidas().map((o) => ({ ...paraServidor(o), fuentes: o.fuentes })), estrategia_id: s.r?.estrategia_id } });
    avisar(t('{n} añadidas a la revisión, {d} repetidas.', { n: r.nuevos, d: r.duplicados }), 'ok');
  },
  'lit-sel-metadatos': async (b) => {
    const { tarea } = await api('/api/literatura/metadatos', { datos: { formato: b.dataset.formato, obras: elegidas().map(paraServidor) } });
    avisar(t('Pidiendo las fichas completas…'));
    seguir(tarea, (x) => { if (x.resultado?.contenido) descargarTexto(x.resultado.nombre, x.resultado.contenido, x.resultado.tipo); });
  },
});
