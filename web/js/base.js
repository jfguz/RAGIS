// RAGIS · lo que usan todas las vistas: idioma, textos, formato de números y fechas, peticiones y avisos.
// Sin dependencias. La política de seguridad no permite scripts ni estilos en línea.

// ------------------------------------------------------------------ idioma
// El texto en español es la clave; `idiomas/en.json` da la traducción. Una prueba comprueba que no falte ninguna.
const elegido = localStorage.getItem('ragis.idioma');
// primero lo que eligió esta persona en este navegador; después, lo que se eligió al instalar; si no, el del navegador
export const IDIOMA = elegido || document.documentElement.dataset.idioma || ((navigator.language || 'es').toLowerCase().startsWith('en') ? 'en' : 'es');
document.documentElement.lang = IDIOMA;
const ponerTema = () => {
  const x = localStorage.getItem('ragis.tema');
  if (x) document.documentElement.dataset.tema = x; else delete document.documentElement.dataset.tema;
  document.documentElement.classList.toggle('compacta', localStorage.getItem('ragis.densidad') === 'compacta');
};
ponerTema();
document.addEventListener('ragis:tema', ponerTema);
// si se cambia en otra ventana o en la pantalla de al lado, aquí también
window.addEventListener('storage', (e) => { if (/^ragis\.(tema|densidad)$/.test(e.key)) ponerTema(); });
/** El número del proyecto en un servidor de equipos; 0 en el modo personal. */
export const PROYECTO = Number(document.documentElement.dataset.proyecto) || 0;
/** Con qué nombre se recuerda en este navegador algo que es de un proyecto y no de la persona. */
export const recuerdo = (x) => (PROYECTO ? `ragis.p${PROYECTO}.${x}` : `ragis.${x}`);
let textos = {};
if (IDIOMA === 'en') {
  try { textos = await (await fetch('/idiomas/en.json')).json(); } catch { /* se queda en español */ }
}
// en un servidor de equipos el programa y los datos no están en el aparato de quien lee: «este equipo» es «el servidor»
const donde = !PROYECTO ? (x) => x : IDIOMA === 'en' ? (x) => x.replace(/\b(this|your|my) computer\b/gi, (m) => (/^[TYM]/.test(m) ? `The server` : `the server`))
  : (x) => x.replace(/\bde (este|tu|mi) equipo\b/g, `del servidor`).replace(/\b(este|tu|mi) equipo\b/g, `el servidor`).replace(/^Este equipo$/, `El servidor`);
/** Texto en el idioma elegido; `{nombre}` se sustituye por el valor (sin escapar: usa `esc` si va a HTML). */
export function t(es, valores = {}) {
  return donde(textos[es] || es).replace(/\{(\w+)\}/g, (m, k) => (k in valores ? valores[k] : m));
}
/** Lo que escribe el servidor llega en español y con sus valores ya puestos: se busca su plantilla («Faltan {n} datos»). */
let plantillas = null;
const cifra = (x) => (/^\d+,\d+$/.test(x) ? x.replace(',', '.') : x); // «45,7» llega con la coma del español
export function tServidor(m) {
  if (IDIOMA === 'es' || !m || textos[m]) return textos[m] || m;
  plantillas ??= Object.entries(textos).filter(([k]) => /\{\w+\}/.test(k)).sort((x, y) => y[0].length - x[0].length).map(([k, v]) => {
    // en las muy cortas («{a} de {b}») solo casan números, y texto en `{texto}`: si no, cambiarían los nombres que escribió la persona
    const corta = k.replace(/\{\w+\}|[^\p{L}]/gu, '').length < 12;
    const re = k.replace(/[.*+?^$()|[\]\\]/g, '\\$&').replace(/( ?)\{(\w+)\}/g, (m, hueco, n, donde, todo) => {
      const que = corta && n !== 'texto' ? '[\\d.,]' : '[\\s\\S]';
      return donde + m.length < todo.length ? `${hueco}(${que}+?)` : `(?:${hueco}(${que}*?))?`; // el último puede venir vacío
    });
    return [new RegExp(`^${re}$`), k.match(/\{\w+\}/g), v];
  });
  for (const [re, huecos, v] of plantillas) {
    const x = re.exec(m);
    // dentro de un hueco puede haber otra frase entera del servidor
    if (x) return huecos.reduce((r, h, i) => r.replace(h, () => ((x[i + 1] || '').length > 12 ? tServidor(x[i + 1]) : textos[x[i + 1]] || cifra(x[i + 1] || ''))), v).trimEnd();
  }
  // varios avisos en uno
  return m.includes(' · ') ? m.split(' · ').map(tServidor).join(' · ') : m;
}
export async function cambiarIdioma(i) {
  localStorage.setItem('ragis.idioma', i);
  // en un servidor de equipos cada persona elige el suyo
  if (!PROYECTO) await api('/api/ajustes', { metodo: 'PUT', datos: { idioma: i } }).catch(() => {});
  location.reload();
}

// ------------------------------------------------------------------ DOM y formato
export const $ = (s, r = document) => r.querySelector(s);
export const $$ = (s, r = document) => [...r.querySelectorAll(s)];
export const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
/** Cómo se escribe la versión: «0.1.0-beta» se lee «V 0.1.0 Beta». */
export const version = (v) => `V ${String(v || '').replace(/-([a-z])/, (_, x) => ` ${x.toUpperCase()}`)}`;
export const ico = (n, c = '') => `<svg class="ico ${c}" aria-hidden="true"><use href="#i-${n}"/></svg>`;
const REGION = IDIOMA === 'en' ? 'en-GB' : IDIOMA; // el inglés de RAGIS es británico: 24 Dec 2026, 22:34
export const fecha = (s) => (s ? new Date(s * 1000).toLocaleString(REGION, { dateStyle: 'medium', timeStyle: 'short' }) : '');
export const dia = (s) => (s ? new Date(s * 1000).toLocaleDateString(REGION, { dateStyle: 'medium' }) : '');
export const tamano = (b) => (b > 1e9 ? `${(b / 1e9).toLocaleString(IDIOMA, { maximumFractionDigits: 1 })} GB` : b > 1e6 ? `${(b / 1e6).toLocaleString(IDIOMA, { maximumFractionDigits: 1 })} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);
export const entero = (n) => Number(n || 0).toLocaleString(IDIOMA);
export const num = (x, d = 2) => (x == null || Number.isNaN(Number(x)) ? '—' : Number(x).toLocaleString(IDIOMA, { minimumFractionDigits: d, maximumFractionDigits: d }));
/** Un intervalo: donde el decimal es una coma, los extremos se separan con punto y coma. */
export const tramo = (a, b) => `[${a}${IDIOMA === 'en' ? `,` : `;`} ${b}]`;
/** El tanto por ciento: con espacio en español, sin él en inglés. */
export const pct = (x) => (IDIOMA === 'en' ? `${x}%` : `${x} %`);
/** Lo que se cita, con las comillas de cada idioma. */
export const entreComillas = (x) => (IDIOMA === 'en' ? `“${x}”` : `«${x}»`);
/** «1 documento», «3 documentos» */
export const tn = (n, uno, varios) => `${entero(n)} ${n === 1 ? t(uno) : t(varios)}`;
/** Lleva la página hasta ahí: despacio, o de golpe si se pidió menos movimiento. */
export const irHasta = (e, block = 'nearest') => e?.scrollIntoView({ block, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
/** Un filtro que está puesto o no: se ve y también se anuncia. */
export const puesto = (si, clases = '') => `class="${clases}${si ? ' activo' : ''}" aria-pressed="${Boolean(si)}"`;
export const marcarPuesto = (botones, elegido) => botones.forEach((x) => { x.classList.toggle('activo', x === elegido); x.setAttribute('aria-pressed', x === elegido); });
export const normal = (s) => (s || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
/** Los autores o, en un libro que solo los tiene, los editores. */
export const apellidos = (d) => (d.autores || (['chapter', 'conference'].includes(d.clase) ? '' : d.editores) || '').split(';').map((x) => x.split(',')[0].trim()).filter(Boolean);
export function autoresCortos(d) {
  const a = apellidos(d);
  return a.length > 2 ? `${a[0]} et al.` : a.join(t(' y '));
}
/** «2020», «en prensa» o nada. */
export const anioDe = (d) => d.anio || (d.en_prensa ? t('en prensa') : '');
/** Lo que se escribe en la casilla del año. */
export const leerAnio = (x) => ({ anio: /^\d+$/.test(x) ? Number(x) : null, en_prensa: /^(en prensa|in press)$/i.test(x) });
export const PATRON_ANIO = '\\d{1,4}|[Ee]n prensa|[Ii]n press';
/** «Abad Zamora, F. J.; Hermoso de Mendoza, I. …»: las cuatro primeras firmas, tal como están guardadas. */
export const firmas = (a) => { const l = (a || '').split(';').map((x) => x.trim()).filter(Boolean); return l.slice(0, 4).join('; ') + (l.length > 4 ? ' …' : ''); };
export const autoria = (d) => [autoresCortos(d), anioDe(d)].filter(Boolean).join(', ');
/** De una entrevista, su título: ahí está el identificador del participante. */
export const citaCorta = (d, pagina, cuando) => `(${(d.propio ? d.titulo : autoria(d)) || t('Sin autor')}${pagina ? `, p. ${pagina}` : cuando ? `, min ${minuto(cuando[0])}` : ''})`;
/** El minuto de una grabación: «12:34», o «1:02:03» si pasa de una hora. */
export const minuto = (ms) => { const x = Math.floor(Math.max(0, ms) / 1000); const dos = (n) => String(n).padStart(2, '0'); return x >= 3600 ? `${Math.floor(x / 3600)}:${dos(Math.floor(x / 60) % 60)}:${dos(x % 60)}` : `${Math.floor(x / 60)}:${dos(x % 60)}`; };
export const enlaceDoi = (d) => `https://doi.org/${encodeURI(d).replace('#', '%23').replace('?', '%3F')}`;
/** Solo a internet: la dirección puede venir de un archivo importado y empezar por «javascript:». */
export const externo = (url, texto, clase = '') => !/^https?:\/\//i.test(url) ? texto : `<a ${clase ? `class="${clase}"` : ''} href="${esc(url)}" target="_blank" rel="noopener noreferrer">${texto}</a>`;

/** Marca dentro del texto el trozo `parte`, aunque cambien espacios o acentos. */
export function marcarFrase(texto, parte) {
  const p = (parte || '').trim();
  if (p.length < 8) return esc(texto);
  let i = texto.indexOf(p);
  let n = p.length;
  if (i < 0) {
    const palabras = p.split(/\s+/).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
    const m = new RegExp(palabras.join('\\s+'), 'i').exec(texto);
    if (!m) return esc(texto);
    i = m.index;
    n = m[0].length;
  }
  return `${esc(texto.slice(0, i))}<mark>${esc(texto.slice(i, i + n))}</mark>${esc(texto.slice(i + n))}`;
}
/** Marca en el texto (ya escapado) las palabras buscadas, sin distinguir acentos. */
export function resaltar(texto, palabras) {
  const base = String(texto || '');
  const p = [...new Set(palabras.map(normal).filter((x) => x.length > 2))];
  if (!p.length) return esc(base);
  let r = '';
  for (const trozo of base.split(/([\p{L}\p{N}]+)/u)) {
    const n = normal(trozo);
    r += n.length > 2 && p.some((x) => n === x || (x.length > 4 && n.startsWith(x.slice(0, -1)))) ? `<mark>${esc(trozo)}</mark>` : esc(trozo);
  }
  return r;
}

/** Una celda de CSV. Lo que una hoja de cálculo ejecutaría lleva delante un apóstrofo; un número con su signo, no. */
export const celdaCsv = (v) => { const s = String(v ?? ''); return `"${(/^[=@\t\r]|^[+-](?!$|[\d.,]+(?:e[+-]?\d+)?%?$)/i.test(s) ? `'${s}` : s).replace(/"/g, '""')}"`; };

// ------------------------------------------------------------------ piezas
/** Los archivos que pueden traer una lista de referencias. */
export const LISTAS = '.ris,.bib,.bibtex,.nbib,.enw,.xml,.json,.csv,.tsv,.txt';
export const cabecera = (titulo, subtitulo = '', acciones = '') => `<header class="cabecera"><div><h1>${esc(titulo)}</h1>${subtitulo ? `<p class="subtitulo">${subtitulo}</p>` : ''}</div>${acciones ? `<div class="acciones">${acciones}</div>` : ''}</header>`;
export const vacio = (icono, titulo, texto = '', extra = '') => `<div class="vacio">${ico(icono)}<p class="titulo-vacio">${esc(titulo)}</p>${texto ? `<p>${texto}</p>` : ''}${extra ? `<div class="barra centrada">${extra}</div>` : ''}</div>`;
export const ESQUELETO = '<div class="panel esqueleto"><div></div><div></div><div></div></div>';
export const aviso = (texto, tipo = '') => `<div class="aviso-caja ${tipo}">${ico(tipo === 'ok' ? 'ok' : tipo === 'info' ? 'info' : 'alerta')}<div>${texto}</div></div>`;
/** Pestañas de una vista: `lista` es [[clave, nombre], …]; el contenido va en `panel`, que se escribe con `deLaPestana`. */
export const pestanas = (lista, activa, accion, panel, { clase = '', extra = () => '' } = {}) => `<div class="pestanas ${clase}" role="tablist">${lista.map(([k, n]) => `<button role="tab" id="${panel}-${k}" aria-controls="${panel}" data-accion="${accion}" data-p="${k}" aria-selected="${k === activa}" ${k === activa ? '' : 'tabindex="-1"'} class="${k === activa ? 'activo' : ''}">${t(n)}${extra(k)}</button>`).join('')}</div>`;
export const deLaPestana = (panel, activa) => `id="${panel}" role="tabpanel" aria-labelledby="${panel}-${activa}"`;
export const menu = (boton, opciones, clase = 'btn', lado = '') => `<details class="desplegable"><summary class="${clase}">${boton}</summary><div class="menu-flotante ${lado}">${opciones}</div></details>`;

/** Lo que sale del equipo al añadir un documento: se dice donde se añade. */
export const queSale = () => t('Al añadirlos, tus archivos se quedan aquí. Solo se pregunta a Crossref y otras bases por su DOI o su título, para completar los datos; con el modo sin red, ni eso.');

/** Opciones para bajar un documento: `ruta(formato)` da la dirección. */
export const enDocumento = (ruta, icono = 'bajar') => [['docx', 'Word', ''], ['odt', 'OpenDocument', 'LibreOffice, Google Docs'], ['md', 'Markdown', ''], ['tex', 'LaTeX', t('Un ZIP con el .tex y su .bib')]]
  .map(([f, n, d]) => `<a class="opcion" href="${ruta(f)}" download>${ico(icono)}<span>${n}${d ? `<small>${d}</small>` : ''}</span></a>`).join('');

/** Pide un archivo con datos y lo descarga con el nombre que le puso el servidor. */
export async function bajarCon(ruta, datos) {
  const r = await fetch(ruta, { method: 'POST', headers: { 'X-RAGIS-Peticion': '1', 'Content-Type': 'application/json' }, body: JSON.stringify(datos) });
  if (!r.ok) throw fallo(r, await r.json().catch(() => null));
  descargarTexto(decodeURIComponent((r.headers.get('content-disposition') || '').split("''")[1] || 'ragis.zip'), await r.blob(), r.headers.get('content-type'));
}

export function descargarTexto(nombre, contenido, tipo) {
  const u = URL.createObjectURL(new Blob([contenido], { type: tipo }));
  const a = Object.assign(document.createElement('a'), { href: u, download: nombre });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(u), 2000);
}

/** Con `html`, el procesador de textos pega también las cursivas. */
export async function copiar(texto, mensaje = t('Copiado.'), html = '') {
  try {
    if (html && window.ClipboardItem) {
      const parte = (tipo, x) => new Blob([x], { type: tipo });
      await navigator.clipboard.write([new ClipboardItem({ 'text/plain': parte('text/plain', texto), 'text/html': parte('text/html', html) })]);
    } else await navigator.clipboard.writeText(texto);
  } catch { throw new Error(t('El navegador no dejó copiar. Elige el texto y cópialo tú, o permite el portapapeles a esta página.')); }
  avisar(mensaje, 'ok');
}

// ------------------------------------------------------------------ servidor
// En un servidor de equipos cada lectura trae su hora y cada cambio la devuelve: así se sabe si otra persona cambió lo mismo
// después de que esta página lo leyera. En el modo personal no llega ninguna hora y no se manda nada.
let leidas = new Map(); // lo leído en esta vista: dirección → hora, y «grupo/» → la última de su primer tramo
let antes = new Map(); // lo de las vistas anteriores, por si esta no lo volvió a pedir
let primera = 0; // la primera lectura de esta vista
let otraVista = true;
window.addEventListener('hashchange', () => { antes = new Map([...antes, ...leidas]); leidas = new Map(); otraVista = true; });
const tramos = (ruta) => (ruta.split('?')[0].split(/\/api\//)[1] || '').split('/');
function leida(ruta, hora) {
  const v = tramos(ruta);
  if (!hora || /^(tareas|estado)$/.test(v[0])) return; // se piden solas cada poco
  if (otraVista) { primera = hora; otraVista = false; }
  leidas.set(v.join('/'), hora).set(`${v[0]}/`, hora);
}
/** De cuándo es lo que se está cambiando: de su misma dirección o de la que la contiene; si no, de su grupo. */
function vista(ruta) {
  const v = tramos(ruta);
  const suyas = v.map((_, i) => v.slice(0, v.length - i).join('/'));
  for (const m of [leidas, antes]) for (const x of suyas) if (m.has(x)) return m.get(x);
  return leidas.get(`${v[0]}/`) || antes.get(`${v[0]}/`) || primera;
}
/** Cuántos cambios se han guardado: si una acción falla sin haber guardado ninguno, se puede repetir entera. */
export const guardados = { n: 0 };
/** Si otra persona lo cambió antes, `preguntar(mensaje, datos)` dice si se guarda lo propio. Lo pone dialogos.js. */
export const alChocar = { preguntar: null };

export async function api(ruta, { metodo, datos, formulario, senal, visto } = {}) {
  const op = { method: metodo || (datos !== undefined || formulario ? 'POST' : 'GET'), headers: {}, signal: senal };
  if (op.method !== 'GET') op.headers['X-RAGIS-Peticion'] = '1';
  if (datos !== undefined) { op.headers['Content-Type'] = 'application/json'; op.body = JSON.stringify(datos); }
  if (formulario) op.body = formulario;
  const hora = op.method === 'PUT' && (visto || vista(ruta));
  if (hora) op.headers['X-RAGIS-Visto'] = hora;
  let r;
  try { r = await fetch(ruta, op); } catch (e) {
    if (e.name === 'AbortError') throw e;
    throw new Error(t('No hay conexión con RAGIS: ¿está en marcha el programa?'));
  }
  const j = await r.json().catch(() => null);
  if (j?.choque && !visto && await alChocar.preguntar?.(tServidor(j.error), datos)) return api(ruta, { metodo, datos, senal, visto: 'siempre' });
  if (!r.ok) throw fallo(r, j);
  if (op.method === 'GET') leida(ruta, r.headers.get('X-RAGIS-Hora')); else guardados.n += 1;
  if (op.method === 'DELETE') document.dispatchEvent(new CustomEvent('ragis:borrado', { detail: ruta }));
  return j;
}

function fallo(r, j) {
  if (r.status === 401 && j?.login) document.dispatchEvent(new Event('ragis:entrar'));
  return Object.assign(new Error((j?.error && tServidor(j.error)) || t('El servidor respondió con el error {n}.', { n: r.status })), { estado: r.status, datos: j });
}

/** Petición con respuesta por partes («Server-Sent Events» por POST): llama a `alEvento(nombre, datos)`. */
export async function flujo(ruta, datos, alEvento, senal) {
  const r = await fetch(ruta, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-RAGIS-Peticion': '1' }, body: JSON.stringify(datos), signal: senal });
  if (!r.ok) throw fallo(r, await r.json().catch(() => null));
  const lector = r.body.getReader();
  const dec = new TextDecoder();
  let buf = '';
  for (;;) {
    const { value, done } = await lector.read();
    if (done) break;
    buf += dec.decode(value, { stream: true });
    for (let i = buf.indexOf('\n\n'); i >= 0; i = buf.indexOf('\n\n')) {
      const lineas = buf.slice(0, i).split('\n');
      buf = buf.slice(i + 2);
      const de = (p) => lineas.filter((l) => l.startsWith(p)).map((l) => l.slice(p.length).trim()).join('');
      const d = de('data:');
      if (d) alEvento(de('event:') || 'message', JSON.parse(d));
    }
  }
}

// ------------------------------------------------------------------ avisos flotantes
/** Escribe otra vez un trozo dejando lo desplegable (`data-plegado`) como lo tenía la persona. */
export function reescribir(c, html) {
  const estaban = new Map($$('details[data-plegado]', c).map((d) => [d.dataset.plegado, d.open]));
  c.innerHTML = html;
  for (const d of $$('details[data-plegado]', c)) d.open = estaban.get(d.dataset.plegado) ?? d.open;
}
/** Vuelve a pintar un trozo sin que quien usa el teclado pierda el botón en el que estaba. */
export function repintar(c, html) {
  const foco = c.contains(document.activeElement) && document.activeElement;
  const { accion, id } = foco?.dataset || {};
  const plegado = foco?.matches?.('summary') && foco.parentElement.dataset.plegado;
  reescribir(c, html);
  if (plegado) $(`details[data-plegado="${plegado}"] > summary`, c)?.focus({ preventScroll: true });
  if (accion) $$(`[data-accion="${accion}"]`, c).find((b) => b.dataset.id === id)?.focus({ preventScroll: true });
}

let porDecir = [];
let corre = false;
/** Lo que oye quien no ve la pantalla. Con un cuadro abierto, lo de fuera no se lee: se dice dentro del cuadro. */
export function decir(texto, urgente = false) {
  if (!texto) return;
  porDecir.push(texto);
  corre ||= urgente;
  if (porDecir.length > 1) return;
  setTimeout(() => {
    const donde = $$('dialog[open]').at(-1) || document.body;
    const clase = corre ? 'alert' : 'status';
    let r = $$(`.voz[role=${clase}]`, donde).find((x) => x.parentElement === donde);
    if (!r) { r = Object.assign(document.createElement('div'), { className: 'voz oculto-visual' }); r.setAttribute('role', clase); donde.append(r); }
    r.textContent = '';
    const todo = porDecir.join(' ');
    porDecir = [];
    corre = false;
    setTimeout(() => { r.textContent = todo; }, 60);
  }, 40);
}
/** El botón que trabaja gira, y a quien no lo ve se le dice. */
export function ocupado(boton, si) {
  boton.classList.toggle('cargando', si);
  if (si) boton.setAttribute('aria-busy', 'true'); else boton.removeAttribute('aria-busy');
  if (si) decir(t('Trabajando…'));
}
/** Un error de antes ya no viene a cuento al volver a intentarlo o al pasar a otra pantalla. */
const quitarViejos = () => $$('#avisos .aviso.error').filter((d) => performance.now() - d.dataset.desde > 2000).forEach((d) => $('.cerrar-aviso', d).click());
window.addEventListener('hashchange', quitarViejos);
window.addEventListener('submit', quitarViejos);
/** Un aviso flotante. Se queda mientras se mira o se llega a él; el de error no se va solo. */
/** `boton`: [nombre, qué hace], para lo que se puede deshacer o abrir desde el propio aviso. */
export function avisar(texto, tipo = '', boton = null) {
  decir(texto, tipo === 'error');
  // con un cuadro abierto van por encima de él, y arriba: detrás de su velo no se leen, y abajo tapan sus botones
  const caja = $('#avisos');
  caja.popover = null;
  if (caja.showPopover && $('dialog[open]')) { caja.popover = 'manual'; caja.showPopover(); }
  const d = document.createElement('div');
  d.className = `aviso ${tipo}`;
  d.innerHTML = `${ico(tipo === 'error' ? 'alerta' : tipo === 'ok' ? 'ok' : 'info')}<div class="texto-aviso"></div><button class="cerrar-aviso" aria-label="${t('Cerrar')}">${ico('cerrar')}</button>`;
  $('.texto-aviso', d).textContent = texto;
  if (boton) {
    const b = Object.assign(document.createElement('button'), { className: 'btn mini', textContent: boton[0] });
    b.addEventListener('click', () => { quitar(); boton[1]().catch((e) => avisar(e.message, 'error')); });
    $('.texto-aviso', d).after(b);
  }
  const quitar = () => { d.classList.add('saliendo'); setTimeout(() => d.remove(), 200); };
  $('.cerrar-aviso', d).addEventListener('click', quitar);
  $('#avisos').append(d);
  d.dataset.desde = performance.now();
  if (tipo === 'error') { while ($$('#avisos .aviso.error').length > 3) $('#avisos .aviso.error').remove(); return; }
  let reloj = 0;
  const contar = () => { clearTimeout(reloj); reloj = setTimeout(quitar, Math.max(boton ? 15000 : 5000, texto.length * 70)); };
  d.onpointerenter = () => clearTimeout(reloj);
  d.onpointerleave = contar;
  d.addEventListener('focusin', d.onpointerenter);
  d.addEventListener('focusout', contar);
  contar();
}
export const quitarAvisos = () => { const v = $$('#avisos .aviso'); v.forEach((x) => x.remove()); return v.length > 0; };
