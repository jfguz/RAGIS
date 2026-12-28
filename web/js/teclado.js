// RAGIS · teclado y lector de pantalla, igual para todas las vistas: flechas en los menús y en las pestañas, el foco que no se
// pierde al volver a pintar, y lo que se puede decir sin que cada vista lo repita (idioma de cada texto, nombre de las tablas).
import { $, $$, IDIOMA, t } from './base.js';

const DENTRO = 'a[href], button:not([disabled]), input:not([type=hidden]), select, summary';
const TECLAS = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

/** El elemento al que lleva la tecla dentro de una lista que da la vuelta. */
const siguiente = (lista, desde, tecla) => (tecla === 'Home' ? lista[0] : tecla === 'End' ? lista.at(-1) : lista[(lista.indexOf(desde) + TECLAS[tecla] + lista.length) % lista.length]);

/** Las teclas sueltas (/, i, e…) se pueden apagar en Ajustes: estorban a quien dicta o pulsa sin querer. */
export const atajos = () => localStorage.getItem('ragis.atajos') !== 'no';

export function cerrarMenus() {
  for (const d of $$('details.desplegable[open]')) {
    const dentro = d.contains(document.activeElement);
    d.open = false;
    if (dentro) $('summary', d).focus();
  }
}

document.addEventListener('keydown', (e) => {
  if (e.metaKey || e.ctrlKey || e.altKey || !(e.key in TECLAS || e.key === 'Home' || e.key === 'End')) return;
  const aqui = e.target;
  const hecho = (x) => { e.preventDefault(); e.stopImmediatePropagation(); x?.focus(); };
  if (aqui.getAttribute?.('role') === 'tab') {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') return;
    hecho(siguiente($$('[role=tab]', aqui.closest('[role=tablist]')), aqui, e.key));
    return;
  }
  const menu = aqui.closest?.('details.desplegable');
  // en un campo de texto del menú las flechas son suyas
  if (!menu || /^(ArrowLeft|ArrowRight)$/.test(e.key) || (aqui.matches('input, select, textarea') && aqui.type !== 'file' && aqui.type !== 'checkbox')) return;
  const boton = $('summary', menu);
  if (aqui === boton && !menu.open) {
    if (!e.key.startsWith('Arrow')) return;
    menu.open = true;
  }
  const lista = $$(DENTRO, menu).filter((x) => x !== boton);
  if (aqui === boton) hecho(e.key === 'ArrowUp' || e.key === 'End' ? lista.at(-1) : lista[0]);
  else hecho(siguiente(lista, aqui, e.key));
}, true);
// al salir de un menú con el tabulador, se cierra: si no, tapa lo siguiente
document.addEventListener('focusout', (e) => {
  const menu = e.target.closest?.('details.desplegable[open]');
  if (menu && e.relatedTarget && !menu.contains(e.relatedTarget)) menu.open = false;
});

// ------------------------------------------------------------------ el foco no se pierde
// Las vistas se pintan de nuevo enteras y el botón que se pulsó deja de existir: sin esto, el teclado volvería al principio de la página.
// lo que hay dentro de un menú cerrado tiene medidas, pero no se ve: `checkVisibility` lo sabe
const seVe = (e) => e.isConnected && (e.checkVisibility?.() ?? true) && e.getClientRects().length > 0;
const sirve = (e) => seVe(e) && !e.disabled && !(document.querySelector('dialog:modal') && !e.closest('dialog:modal'));
const como = (e) => `${e.tagName.toLowerCase()}${[...e.attributes].filter((x) => /^(data-|name$|href$|type$|role$)/.test(x.name)).map((x) => `[${x.name}="${CSS.escape(x.value)}"]`).join('')}`;

/** Con qué volver a encontrar un control cuando se pinta otra vez: su dirección, su orden entre los iguales y dónde estaba. */
export function huella(e) {
  if (!e?.matches || e === document.body) return null;
  const orden = (sel) => ({ sel, n: $$(sel).indexOf(e) });
  const zonas = [];
  for (let x = e.parentElement; x; x = x.parentElement) if (x.id) zonas.push(x.id);
  return { e, id: e.id, texto: e.textContent.trim().slice(0, 60), igual: orden(como(e)), otro: e.dataset.accion ? orden(`[data-accion="${CSS.escape(e.dataset.accion)}"]`) : null, zonas };
}
function encontrar(h) {
  if (sirve(h.e)) return h.e;
  const menu = h.e.isConnected && h.e.closest('details:not([open])');
  if (menu) return $('summary', menu);
  const suyo = h.id && document.getElementById(h.id);
  if (suyo && sirve(suyo)) return suyo;
  const iguales = $$(h.igual.sel).filter(sirve);
  const mismo = iguales.find((x) => x.textContent.trim().slice(0, 60) === h.texto);
  if (mismo || !h.igual.sel.includes('[')) return mismo || null; // sin nada que lo distinga, solo vale si dice lo mismo
  if (iguales.length) return iguales[Math.min(Math.max(h.igual.n, 0), iguales.length - 1)];
  // el suyo ya no está (se borró o se decidió): el que ahora ocupa su sitio
  const otros = h.otro ? $$(h.otro.sel).filter(sirve) : [];
  return otros[Math.min(Math.max(h.otro?.n, 0), otros.length - 1)] || null;
}
/** Lleva el teclado (y al lector de pantalla) a un título, que no es un control: solo se llega así. */
export function alTitulo(donde) {
  const x = donde && [donde, ...$$('h1, h2, h3', donde)].find((y) => /^H[1-3]$/.test(y.tagName) && seVe(y));
  const e = x || $('#vista');
  if (!e) return;
  if (x) x.tabIndex = -1;
  e.focus({ preventScroll: true });
}

let ultimo = null; // el último control con el foco
export const loUltimo = () => ultimo;
let hasta = 0;
let conTeclas = false;
let laTecla = '';
let reloj = 0;
/** Nadie tiene el foco, o lo tiene algo que ya no se ve (la opción de un menú que se cerró). */
const sinFoco = (a = document.activeElement) => !a || a === document.body || (a === ultimo?.e && !seVe(a));
const perdido = () => ultimo && sinFoco() && !sirve(ultimo.e);
function intentar() {
  if (!perdido()) return;
  const x = encontrar(ultimo);
  if (x) {
    x.focus({ preventScroll: true });
    const r = x.getBoundingClientRect();
    if (conTeclas && (r.bottom < 0 || r.top > innerHeight)) x.scrollIntoView({ block: 'nearest' });
    return;
  }
  clearTimeout(reloj);
  reloj = setTimeout(() => {
    if (!perdido()) return;
    if (ultimo.e.isConnected && ultimo.e.disabled) return; // está trabajando: vuelve a él cuando acabe
    if (Date.now() < hasta || $('#vista .esqueleto')) { intentar(); return; }
    const h = ultimo;
    ultimo = null;
    alTitulo(h.zonas.map((id) => document.getElementById(id)).find((z) => z && seVe(z) && $$('h1, h2, h3', z).some(seVe)) || $('#vista'));
  }, 120);
}
/** Vuelve al control de esa huella, o al que ocupe su sitio cuando acabe de pintarse. */
export function recuperar(h = ultimo) {
  if (!h || !sinFoco()) return;
  ultimo = h;
  hasta = Date.now() + 700;
  if (sirve(h.e)) h.e.focus({ preventScroll: true }); else intentar();
}
document.addEventListener('focusin', (e) => { ultimo = huella(e.target); });
document.addEventListener('pointerdown', (e) => { conTeclas = false; if (!e.target.closest?.(`a, button, input, select, textarea, summary, label, [tabindex]`)) ultimo = null; }, true);
document.addEventListener('keydown', (e) => { conTeclas = true; laTecla = e.key; }, true);

// ------------------------------------------------------------------ el panel de lectura, al lado de una lista
/** Al abrir el panel con el teclado se pasa a él, y al cerrarlo se vuelve a donde se estaba. Recorriendo la lista con j, k o flechas, no. */
export function entrarEn(caja, cerrar) {
  caja.ragisSalir = cerrar;
  if (!conTeclas || /^(?:[jk]|Arrow.*)$/.test(laTecla)) return;
  if (!caja.contains(document.activeElement)) caja.ragisVuelta = huella(document.activeElement) || ultimo;
  const h = $('h2, h3', caja);
  caja.dataset.nombre ||= caja.getAttribute('aria-label') || '';
  if (h) caja.setAttribute('aria-label', [caja.dataset.nombre, h.textContent.trim()].filter(Boolean).join(': '));
  caja.tabIndex = -1; // al panel y no a su título: los botones van antes
  caja.focus({ preventScroll: true });
}
export function salirDe(caja) {
  const a = document.activeElement;
  if (caja.contains(a)) a.blur();
  if (!a || a === document.body || caja.contains(a) || !a.isConnected) recuperar(caja.ragisVuelta || undefined);
  caja.ragisVuelta = null;
}
document.addEventListener('keydown', (e) => {
  if (e.key !== 'Escape' || $('details.desplegable[open]') || $('dialog:modal') || e.target.matches?.('input,textarea,select')) return;
  const caja = e.target.closest?.('.panel-lectura');
  if (!caja?.ragisSalir || caja.hidden) return;
  e.stopImmediatePropagation();
  caja.ragisSalir();
}, true);

// en una pantalla estrecha el panel va encima: si el foco está fuera de él, se cierra, para que no tape lo que se enfoca
document.addEventListener('focusin', (e) => {
  if (!conTeclas || e.target.closest('dialog')) return;
  $$('.panel-lectura').filter((x) => x.ragisSalir && !x.hidden && !x.contains(e.target) && getComputedStyle(x).position === 'fixed').forEach((x) => x.ragisSalir());
});

/** Muchos puntos y una sola parada del tabulador: dentro se pasa de uno a otro con las flechas. `cual(lista, desde, tecla)` elige el siguiente. */
export function unaParada(raiz, sel, cual = (v, e, k) => (k === 'Home' ? v[0] : k === 'End' ? v.at(-1) : v[Math.min(v.length - 1, Math.max(0, v.indexOf(e) + TECLAS[k]))])) {
  const parar = (x) => $$(sel, raiz).forEach((y) => y.setAttribute('tabindex', y === x ? 0 : -1));
  parar($(sel, raiz));
  if (raiz.ragisParada) return;
  raiz.ragisParada = true;
  raiz.addEventListener('focusin', (e) => { const x = e.target.closest(sel); if (x) parar(x); });
  raiz.addEventListener('keydown', (e) => {
    const x = e.target.closest(sel);
    if (!x || e.metaKey || e.ctrlKey || e.altKey || !(e.key in TECLAS || e.key === 'Home' || e.key === 'End')) return;
    e.preventDefault();
    e.stopPropagation();
    cual($$(sel, raiz), x, e.key)?.focus();
  });
}
window.addEventListener('hashchange', () => { ultimo = null; }); // otra pantalla: allí se empieza por su título

// ------------------------------------------------------------------ en qué idioma está cada texto
// La interfaz está en un idioma y los artículos, a menudo, en otro: sin `lang`, el lector de pantalla los lee con la voz equivocada.
const SUELTAS = {
  es: 'el,la,los,las,del,y,en,que,un,una,por,con,para,se,su,sus,es,al,como,más,entre,son,lo,este,esta,estos,estas,sobre,desde,fue,ni',
  en: 'the,of,and,in,to,is,for,with,on,that,as,are,by,from,was,were,this,these,an,be,or,at,not,we,it,its,between,among,their,which,than,how,what,has,have,who,when',
  pt: 'o,os,da,do,das,dos,em,na,nos,um,uma,para,com,não,são,ao,pela,pelo,entre,mais,foi,à,sua,seu',
  fr: 'le,les,des,du,et,une,dans,pour,sur,est,qui,par,au,aux,ce,cette,entre,plus,avec,sont,ses',
};
const IDIOMAS = Object.entries(SUELTAS).map(([k, v]) => [k, new Set(v.split(','))]);
const FINALES = { es: /(?:ción|ciones|dad|dades|mente|miento|mientos|ando|iendo|ismo|ncia|ncias|ón)$/, en: /(?:ing|tion|tions|ness|ship|ity|ments?|ly|ed|gh|ck|th|ee|sis)$/, pt: /(?:ção|ções|dade|dades|mento|ões)$/, fr: /(?:eur|eux|ité|ement)$/ };
/** El idioma de un texto por sus palabras más corrientes; '' si no está claro. */
export function idiomaDe(texto) {
  const v = texto.slice(0, 700).toLowerCase().match(/\p{L}+/gu) || [];
  if (v.length < 3) return '';
  const cuenta = IDIOMAS.map(([k, sueltas]) => [k, v.reduce((n, p) => n + (sueltas.has(p) || (p.length > 4 && FINALES[k].test(p)) ? 1 : 0), 0)]).sort((a, b) => b[1] - a[1]);
  const [[k, n], [, segundo]] = cuenta;
  const casa = cuenta.find(([x]) => x === IDIOMA)[1];
  return n >= 2 && n > segundo && n >= 2 * (k === IDIOMA ? 0 : casa) ? k : '';
}
const SIN_IDIOMA = 'script, style, textarea, code, kbd, svg, canvas, select, .capa-texto, [contenteditable], #avisos';
const puestos = new WeakSet();
function ponerIdioma(raiz) {
  const textos = new Map();
  const anda = document.createTreeWalker(raiz, NodeFilter.SHOW_TEXT);
  for (let n = anda.nextNode(); n; n = anda.nextNode()) {
    if (n.data.length < 2 || !/\p{L}/u.test(n.data)) continue;
    let e = n.parentElement;
    // una palabra marcada dentro de una frase es parte de la frase
    while (e && /^(MARK|B|STRONG|EM|I|SUB|SUP|ABBR|SPAN)$/.test(e.tagName) && e.textContent.split(' ').length < 4 && e.parentElement) e = e.parentElement;
    if (e && !e.closest(SIN_IDIOMA)) textos.set(e, `${textos.get(e) || ''} ${n.data}`);
  }
  const resto = [];
  for (const [e, x] of textos) {
    if (e.lang && !puestos.has(e)) continue;
    const k = idiomaDe(x);
    if (k && (k !== IDIOMA || (e.parentElement?.closest('[lang]')?.lang || IDIOMA) !== IDIOMA)) { if (e.lang !== k) e.lang = k; puestos.add(e); } else resto.push(e);
  }
  for (const e of resto) {
    if (puestos.has(e)) { e.removeAttribute('lang'); puestos.delete(e); }
    const alrededor = e.closest('[lang]');
    if (alrededor !== document.documentElement && puestos.has(alrededor)) { e.lang = IDIOMA; puestos.add(e); } // un botón nuestro dentro de un texto ajeno
  }
}

// ------------------------------------------------------------------ tablas con nombre y zonas que se desplazan
const TITULOS = 'h1, h2, h3, h4, legend, figcaption, summary';
/** El título que le toca a una tabla: el más cercano que va delante o la envuelve. */
function rotuloDe(e) {
  const v = $$(TITULOS, e.closest('dialog, #vista') || document).filter((x) => (x.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_FOLLOWING) && (/^H/.test(x.tagName) || x.parentElement.contains(e)));
  return (v.at(-1)?.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 120);
}
const ZONAS = '.tabla-caja, .tabla-ancha, .lienzo-svg, .documento-previa, .guion-caja, .detalle-auditoria, .lista-larga, .lista-docs, .texto, .historia, dialog .cuerpo';
const nombrados = new WeakSet();
const poner = (x, n) => { if (!n || (x.hasAttribute('aria-label') && !nombrados.has(x))) return; if (x.getAttribute('aria-label') !== n) x.setAttribute('aria-label', n); nombrados.add(x); };
/** Los títulos, sin saltos: el tamaño con que se ven no siempre es el de su sitio en el índice de la página. */
function ordenarTitulos(raiz, pila) {
  for (const h of $$('h1, h2, h3, h4, h5', raiz)) {
    if (h.closest('dialog') && raiz.tagName !== 'DIALOG') continue;
    const suyo = Number(h.tagName[1]);
    while (pila.length && pila.at(-1)[0] >= suyo) pila.pop();
    const nivel = (pila.at(-1)?.[1] || 0) + 1;
    pila.push([suyo, nivel]);
    if (nivel === suyo) h.removeAttribute('aria-level'); else if (h.getAttribute('aria-level') !== String(nivel)) h.setAttribute('aria-level', nivel);
  }
}
function nombrar() {
  if ($('#vista h1')) ordenarTitulos($('#vista'), []);
  $$('dialog[open]').forEach((d) => ordenarTitulos(d, [[1, 1]]));
  for (const x of $$('table:not([aria-labelledby], :has(> caption)), [role=tablist]')) poner(x, rotuloDe(x));
  for (const x of $$('aside:not([aria-labelledby])')) poner(x, ($('h2, h3, h4', x)?.textContent || '').trim().slice(0, 120) || rotuloDe(x));
  // lo que se corta con puntos suspensivos, entero al pasar por encima
  for (const x of $$('.recorte, .recorte-2, .recorte-3')) if (!x.closest('[title]') && (x.scrollWidth > x.clientWidth + 1 || x.scrollHeight > x.clientHeight + 2)) x.title = x.textContent.trim();
  for (const x of $$(ZONAS)) {
    const pasa = x.scrollWidth > x.clientWidth + 1 || x.scrollHeight > x.clientHeight + 1;
    const pide = pasa && /auto|scroll/.test(getComputedStyle(x).overflow) && !$$('a[href], button, input, select, textarea, summary, [tabindex="0"]', x).some(seVe);
    if (pide && !x.dataset.zona) {
      x.dataset.zona = '1';
      x.tabIndex = 0;
      if (!x.hasAttribute('role')) x.setAttribute('role', 'region');
      if (!x.hasAttribute('aria-label')) x.setAttribute('aria-label', $('table[aria-label]', x)?.getAttribute('aria-label') || rotuloDe(x) || t('Texto'));
    } else if (!pasa && x.dataset.zona && x !== document.activeElement) ['data-zona', 'tabindex', 'role', 'aria-label'].forEach((a) => x.removeAttribute(a));
  }
}

let cambiados = new Set();
let luego = 0;
const repasar = () => {
  luego = 0;
  const v = [...cambiados].filter((x) => x.isConnected);
  cambiados = new Set();
  v.filter((x) => !v.some((y) => y !== x && y.contains(x))).forEach(ponerIdioma);
  nombrar();
};
new MutationObserver((v) => {
  for (const m of v) if (m.type !== 'attributes') cambiados.add(m.type === 'characterData' ? m.target.parentElement || document.body : m.target);
  luego ||= setTimeout(repasar, 90);
  if (perdido()) intentar();
}).observe(document.body, { childList: true, characterData: true, subtree: true, attributes: true, attributeFilter: ['hidden', 'open', 'disabled'] });
window.addEventListener('resize', () => { luego ||= setTimeout(repasar, 200); });
