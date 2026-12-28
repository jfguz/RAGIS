// RAGIS · ir a cualquier sitio o hacer cualquier cosa escribiendo su nombre: ⌘K o Ctrl+K.
import { $, $$, api, autoria, cambiarIdioma, esc, ico, IDIOMA, normal, PROYECTO, t } from './base.js';
import { abrir, acciones, cerrar } from './dialogos.js';

// nombre, a dónde, icono y otras palabras con las que se busca
const SITIOS = [
  ['Inicio', '#inicio', 'inicio', ''], ['Proyecto', '#proyecto', 'carpeta', 'datos países tipo exportar paquete zip osf zenodo reproducible'], ['Protocolo de ética', '#proyecto/etica', 'escudo', 'consentimiento comité prerregistro'], ['Uso de la IA', '#proyecto/ia', 'chispa', 'registro anexo modelo'], ['Registro de cambios', '#proyecto/auditoria', 'reloj', 'auditoría historial'],
  ['Biblioteca', '#biblioteca', 'biblioteca', 'documentos artículos pdf añadir subir importar carpeta zotero exportar bibtex ris'], ['Ideas de los artículos', '#biblioteca/ideas', 'chispa', 'hallazgos'], ['Preguntar', '#preguntar', 'preguntar', 'respuesta'],
  ['Matrices', '#matriz', 'tabla', 'evidencia comparar exportar excel csv metaanálisis bosque'], ['Matriz nueva', '#matriz/nueva', 'mas', ''], ['Escalas e instrumentos', '#matriz/escalas', 'balanza', 'cuestionario fiabilidad'],
  ['Mapa de temas', '#mapa', 'red', 'conocimiento exportar obsidian'], ['Mapa de citas', '#mapa/citas', 'red', 'referencias'], ['Huecos de la literatura', '#mapa/huecos', 'filtro', 'vacíos'], ['Historia de un concepto', '#mapa/historia', 'reloj', ''],
  ['Buscar en las bases científicas', '#literatura', 'mundo', 'literatura openalex pubmed scopus artículos nuevos'], ['Descubrir artículos relacionados', '#literatura/descubrir', 'red', 'semilla citas recomendar parecidos researchrabbit'], ['Revisión sistemática', '#revision', 'revision', 'prisma cribado riesgo de sesgo robins quadas grade certeza evidencia resumen de resultados segunda persona acuerdo kappa duplicados'],
  ['Análisis de datos', '#analisis', 'grafico', 'estadística excel spss encuesta correlación regresión fiabilidad factorial mediación'], ['Cuántas personas hacen falta', '#analisis/muestra', 'grafico', 'tamaño muestra potencia'],
  ['Mi investigación', '#investigacion', 'tesis', 'plan preguntas objetivos apartados capítulos tesis exportar word diapositivas póster presentación'], ['Códigos', '#investigacion/codigos', 'etiqueta', 'cualitativo entrevistas'], ['Memos', '#investigacion/memos', 'editar', 'notas'],
  ['Verificar un texto', '#verificar', 'escudo', 'manuscrito citas referencias'], ['Mientras escribes', '#verificar/escribir', 'editar', 'borrador respaldo'], ['Responder a los revisores', '#verificar/revisores', 'enviar', 'carta comentarios revista editorial'], ['Preguntas de un tribunal', '#verificar/tribunal', 'preguntar', 'defensa jurado'],
  ['Ajustes', '#ajustes', 'ajustes', ''], ['Puesta a punto', '#ajustes/puesta', 'ok', 'configuración inicial instalar empezar falta'], ['Modelos', '#ajustes/modelos', 'chispa', 'ollama claude openai gemini'], ['Guardar desde el navegador', '#ajustes/navegador', 'guardar', 'extensión chrome edge firefox plugin'], ...(PROYECTO ? [] : [['Comparar con Zotero', '#ajustes/zotero', 'capas', 'sincronizar']]), ['Copias de seguridad', '#ajustes/copias', 'base', 'respaldo'], ['Saber más', '#ajustes/saber-mas', 'info', 'créditos licencia'],
];
const ORDENES = [
  ['Cambiar entre claro y oscuro', 'ojo', 'tema aspecto', () => { const oscuro = document.documentElement.dataset.tema === 'oscuro' || (!document.documentElement.dataset.tema && matchMedia('(prefers-color-scheme: dark)').matches); localStorage.setItem('ragis.tema', oscuro ? 'claro' : 'oscuro'); document.dispatchEvent(new Event('ragis:tema')); }],
  [IDIOMA === 'es' ? 'Usar RAGIS en inglés' : 'Usar RAGIS en español', 'mundo', 'idioma language english español', () => cambiarIdioma(IDIOMA === 'es' ? 'en' : 'es')],
  ['Cambiar entre cómoda y compacta', 'menu', 'densidad tamaño letra', () => { localStorage.setItem('ragis.densidad', localStorage.getItem('ragis.densidad') ? '' : 'compacta'); document.dispatchEvent(new Event('ragis:tema')); }],
  ['Recoger o mostrar el menú', 'menu', 'panel lateral', () => acciones['recoger-menu']()],
  ['Ver las tareas', 'tareas', '', () => acciones['ver-tareas']()],
];

let objetos = null;
let lista = [];
let elegido = 0;

async function cargar() {
  const pide = (r, k) => api(r).then((x) => x[k] || []).catch(() => []);
  const [docs, matrices, datos, revisiones, preguntas] = await Promise.all([pide('/api/documentos', 'documentos'), pide('/api/matrices', 'matrices'), pide('/api/datos', 'tablas'), pide('/api/revisiones', 'revisiones'), pide('/api/preguntas', 'preguntas')]);
  objetos = [
    ...docs.map((d) => ({ n: d.titulo, d: autoria(d), i: 'doc', h: `#documento/${d.id}`, b: `${d.titulo} ${d.autores} ${d.clave || ''} ${d.anio || ''}` })),
    ...matrices.map((m) => ({ n: m.nombre, d: t('Matriz'), i: 'tabla', h: `#matriz/${m.id}`, b: m.nombre })),
    ...datos.map((m) => ({ n: m.nombre, d: t('Datos'), i: 'grafico', h: `#analisis/${m.id}`, b: m.nombre })),
    ...revisiones.map(({ revision: r }) => ({ n: r.nombre || r.pregunta || '', d: t('Revisión'), i: 'revision', h: `#revision/${r.id}`, b: `${r.nombre || ''} ${r.pregunta || ''}` })),
    ...preguntas.map((p) => ({ n: p.pregunta, d: t('Pregunta guardada'), i: 'preguntar', h: `#preguntar/${p.id}`, b: p.pregunta })),
  ].map((x) => ({ ...x, b: normal(x.b) }));
}

/** Letras de diferencia entre dos palabras cortas (también dos letras cambiadas de sitio); deja de contar al pasar de `tope`. */
function distancia(a, b, tope) {
  let [antes, fila] = [[], Array.from({ length: b.length + 1 }, (_, i) => i)];
  for (let i = 1; i <= a.length; i += 1) {
    const nueva = [i];
    for (let j = 1; j <= b.length; j += 1) {
      const igual = a[i - 1] === b[j - 1] ? 0 : 1;
      nueva[j] = Math.min(fila[j] + 1, nueva[j - 1] + 1, fila[j - 1] + igual);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) nueva[j] = Math.min(nueva[j], antes[j - 2] + 1);
    }
    if (Math.min(...nueva) > tope) return tope + 1;
    [antes, fila] = [fila, nueva];
  }
  return fila[b.length];
}
/** ¿Es el principio de alguna palabra, con una errata (dos si es larga)? */
function conErrata(busca, w) {
  if (w.length < 4) return false;
  const tope = w.length > 7 ? 2 : 1;
  return busca.split(/[^\p{L}\p{N}]+/u).some((x) => x.length >= w.length - tope && x[0] === w[0] && [w.length - 1, w.length, w.length + 1].some((n) => distancia(w, x.slice(0, n), tope) <= tope));
}

/** Todas las palabras tienen que estar al principio de alguna, con alguna errata; vale más lo que empieza igual y lo más corto. */
export function puntos(busca, palabras) {
  let p = 0;
  for (const w of palabras) {
    let i = busca.indexOf(w);
    while (i > 0 && /[\p{L}\p{N}]/u.test(busca[i - 1])) i = busca.indexOf(w, i + 1);
    if (i < 0 && !conErrata(busca, w)) return 0;
    p += i === 0 ? 6 : i > 0 ? 4 : 1;
  }
  return p + 3 / (1 + busca.length / 20);
}

function buscar(q) {
  const w = normal(q).split(/\s+/).filter(Boolean);
  const sitios = SITIOS.map(([n, h, i, mas]) => ({ n: t(n), d: '', i, h, b: normal(`${t(n)} ${n} ${mas} ${mas && t(mas)}`) }));
  const ordenes = ORDENES.map(([n, i, mas, f]) => ({ n: t(n), d: t('Orden'), i, f, b: normal(`${t(n)} ${n} ${mas} ${mas && t(mas)}`) }));
  if (!w.length) return [...sitios.slice(0, 12), ...ordenes];
  const v = [...sitios, ...ordenes, ...(objetos || [])].map((x) => ({ ...x, p: puntos(x.b, w) + (x.b && (x.h || x.f) && !x.d ? 0.5 : 0) })).filter((x) => x.p >= 1).sort((a, b) => b.p - a.p).slice(0, 12);
  const texto = q.trim();
  return [...v, { n: t('Buscar «{q}» en mis documentos', { q: texto }), d: '', i: 'buscar', h: `#buscar/${encodeURIComponent(texto)}` }, { n: t('Preguntar «{q}»', { q: texto }), d: '', i: 'preguntar', h: `#preguntar/${encodeURIComponent(texto)}` }, { n: t('Buscar «{q}» en las bases científicas', { q: texto }), d: '', i: 'mundo', h: `#literatura/${encodeURIComponent(texto)}` }];
}

function pintar() {
  const c = $('#paleta-lista');
  if (!c) return;
  c.innerHTML = lista.map((x, i) => `<li id="paleta-${i}" role="option" aria-selected="${i === elegido}" data-i="${i}">${ico(x.i)}<span class="recorte">${esc(x.n)}</span>${x.d ? `<small class="tenue">${esc(x.d)}</small>` : ''}</li>`).join('');
  $('#paleta-q').setAttribute('aria-activedescendant', `paleta-${elegido}`);
  $(`#paleta-${elegido}`)?.scrollIntoView({ block: 'nearest' });
}
function ir(i) {
  const x = lista[i];
  if (!x) return;
  cerrar();
  if (x.f) x.f(); else if (location.hash === x.h) acciones.recargar(); else location.hash = x.h;
}

export function abrirPaleta() {
  abrir(`<div class="paleta"><div class="fila">${ico('buscar')}<input id="paleta-q" type="text" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="paleta-lista" aria-label="${t('Ir a… o hacer…')}" placeholder="${t('Escribe una pantalla, un artículo, un autor o una orden')}"></div>
    <ul id="paleta-lista" role="listbox" aria-label="${t('Resultados')}"></ul></div>`, null, 'dialogo-paleta');
  const q = $('#paleta-q');
  const rehacer = () => { lista = buscar(q.value); elegido = 0; pintar(); };
  q.addEventListener('input', rehacer);
  q.addEventListener('keydown', (e) => {
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (d) { e.preventDefault(); elegido = (elegido + d + lista.length) % lista.length; pintar(); }
    if (e.key === 'Enter') { e.preventDefault(); ir(elegido); }
  });
  $('#paleta-lista').addEventListener('click', (e) => { const li = e.target.closest('li'); if (li) ir(Number(li.dataset.i)); });
  $('#paleta-lista').addEventListener('pointermove', (e) => { const li = e.target.closest('li'); if (li && Number(li.dataset.i) !== elegido) { elegido = Number(li.dataset.i); $$('#paleta-lista li').forEach((x, i) => x.setAttribute('aria-selected', String(i === elegido))); } });
  rehacer();
  cargar().then(() => { if ($('#paleta-q') === q && q.value) rehacer(); });
}
acciones.paleta = abrirPaleta;
