// RAGIS · leer un texto a gusto: letra, interlineado, ancho y fondo, que se recuerdan; y escucharlo frase a frase.
// La voz es la del equipo (`localService`). Las que mandan el texto a internet no se usan nunca, y si no hay otra se dice.
import { $, $$, avisar, esc, ico, IDIOMA, menu, t } from './base.js';
import { idiomaDe } from './teclado.js';

// ------------------------------------------------------------------ ajustes
const SITIO = 'ragis.lector';
const FABRICA = { letra: 18, alto: 1.7, ancho: 70, fondo: '', prisa: 1, voces: {} };
const ALTOS = [[1.4, 'Junto'], [1.7, 'Normal'], [2, 'Suelto'], [2.4, 'Muy suelto']];
const ANCHOS = [[50, 'Estrecho'], [70, 'Normal'], [90, 'Ancho'], [0, 'Todo el hueco']];
const FONDOS = [['', 'Como RAGIS'], ['claro', 'Claro'], ['sepia', 'Sepia'], ['oscuro', 'Oscuro']];
const PRISAS = [0.7, 0.85, 1, 1.25, 1.5, 1.75, 2];
const [MENOR, MAYOR] = [14, 32];
const uno = (l, v, si) => (l.some((x) => (Array.isArray(x) ? x[0] : x) === v) ? v : si);
/** Lo guardado puede estar roto o ser de otra versión: solo pasa lo que se entiende. */
export function limpios(x) {
  const g = x && typeof x === 'object' ? x : {};
  const letra = Math.round(Number(g.letra));
  return { letra: letra >= MENOR && letra <= MAYOR ? letra : FABRICA.letra, alto: uno(ALTOS, g.alto, FABRICA.alto), ancho: uno(ANCHOS, g.ancho, FABRICA.ancho), fondo: uno(FONDOS, g.fondo, FABRICA.fondo), prisa: uno(PRISAS, g.prisa, FABRICA.prisa),
    voces: g.voces && typeof g.voces === 'object' ? Object.fromEntries(Object.entries(g.voces).filter(([, v]) => typeof v === 'string')) : {} };
}
let a = limpios((() => { try { return JSON.parse(localStorage.getItem(SITIO)); } catch { return null; } })());
function ajustar(cambio) {
  a = limpios({ ...a, ...cambio });
  localStorage.setItem(SITIO, JSON.stringify(a));
  $$('.lector').forEach(vestir);
}
function vestir(caja) {
  caja.dataset.fondo = a.fondo;
  caja.style.setProperty('--letra', `${a.letra}px`);
  caja.style.setProperty('--alto', a.alto);
  caja.style.setProperty('--ancho', a.ancho ? `${a.ancho}ch` : 'none');
  const m = $('.ajustes-lector', caja);
  $('output', m).textContent = `${a.letra} px`;
  $('[data-l=menos]', m).disabled = a.letra <= MENOR;
  $('[data-l=mas]', m).disabled = a.letra >= MAYOR;
  m.querySelectorAll('select[data-l]').forEach((x) => { if (x.dataset.l !== 'voz') x.value = a[x.dataset.l]; });
  $$('input[name=fondo]', m).forEach((x) => { x.checked = x.value === a.fondo; });
}

// ------------------------------------------------------------------ frases
// lo que acaba en punto sin acabar la frase: «Steger et al. (2006)», «p. 12», «vol. 3», «V. Frankl»
const CORTAS = /(?:^|[\s([«"“])(?:et al|pp?|págs?|caps?|vols?|núms?|n\.?º|figs?|eds?|cf|vs|ej|dra?|sra?|mr?s?|prof|aprox|i\.\s?e|e\.\s?g|[a-zñ])\.\s*$/iu;
/** Dónde empieza y acaba cada frase de `texto`: [[desde, hasta], …]. */
export function frases(texto, idioma = IDIOMA) {
  const trozos = window.Intl?.Segmenter ? [...new Intl.Segmenter(idioma, { granularity: 'sentence' }).segment(texto)].map((x) => [x.index, x.index + x.segment.length])
    : [...texto.matchAll(/[^.!?…\n]+(?:[.!?…]+["”»)\]]*|\n|$)\s*/g)].map((m) => [m.index, m.index + m[0].length]);
  const v = [];
  for (const [desde, hasta] of trozos) {
    const u = v.at(-1);
    if (u && !/\n\s*$/.test(texto.slice(...u)) && CORTAS.test(texto.slice(...u))) u[1] = hasta; else v.push([desde, hasta]);
  }
  return v.map(([d, h]) => { const x = texto.slice(d, h); return [d + x.length - x.trimStart().length, d + x.trimEnd().length]; }).filter(([d, h]) => /[\p{L}\p{N}]/u.test(texto.slice(d, h)));
}

// ------------------------------------------------------------------ voces
const habla = window.speechSynthesis;
/** Solo las que hablan sin salir del equipo. */
export const vocesDeAqui = (todas = habla?.getVoices() || []) => todas.filter((v) => v.localService === true);
const de = (v) => v.lang.toLowerCase().split(/[-_]/)[0];
const BUENAS = /premium|enhanced|mejorada|natural|siri|mónica|paulina|jorge|samantha|daniel|thomas|anna|luciana|joana|alice/i;
/** La elegida para ese idioma; si no, la del sistema; si no, una de las que se entienden bien. */
export function vozPara(idioma, elegidas = a.voces, voces = vocesDeAqui()) {
  const suyas = voces.filter((v) => de(v) === idioma);
  return voces.find((v) => v.voiceURI === elegidas[idioma]) || suyas.find((v) => v.default) || suyas.find((v) => BUENAS.test(v.name)) || suyas[0] || null;
}
const nombreDe = (idioma) => { try { return new Intl.DisplayNames([IDIOMA], { type: 'language' }).of(idioma); } catch { return idioma; } };
/** Por qué no se puede leer en voz alta, o nada si se puede. */
function porQueNo(idioma) {
  if (!habla) return t('Este navegador no sabe leer en voz alta. Prueba con Safari, Chrome, Edge o Firefox.');
  if (!vocesDeAqui().length) return habla.getVoices().length ? t('Este navegador solo ofrece voces que mandan el texto a internet, y RAGIS no las usa. Instala una voz en los ajustes de tu sistema o prueba con otro navegador.') : t('Este equipo no tiene ninguna voz instalada. Añade una en los ajustes de tu sistema, en la parte de accesibilidad.');
  if (!vozPara(idioma)) return t('Este equipo no tiene ninguna voz en {idioma}. Instálala en los ajustes de tu sistema o elige otra en «Letra y voz».', { idioma: nombreDe(idioma) });
  return '';
}

// ------------------------------------------------------------------ el lector
const PINTA = window.CSS?.highlights && window.Highlight;
let activo = null; // el que está leyendo: solo uno a la vez
export const callar = () => activo?.parar();

/**
 * Monta el lector en `caja`. `html`: el texto, en párrafos `.parrafo` (es lo que se lee en voz alta). `extra`: más botones.
 * Devuelve { texto, textoNuevo(html), subrayar(rangos), parar(), tecla(e) }.
 */
export function lector(caja, { html, extra = '', rotulo = t('Texto'), id = '' }) {
  caja.classList.add('lector');
  const lista = (que, titulo, l) => `<label>${t(titulo)}<select data-l="${que}">${l.map(([v, n]) => `<option value="${v}">${t(n)}</option>`).join('')}</select></label>`;
  caja.innerHTML = `<div class="barra-visor" role="toolbar" aria-label="${t('Lectura')}">
      <button class="btn mini" data-l="oir" aria-keyshortcuts="p"></button><button class="btn mini icono" data-l="antes" aria-label="${t('Frase anterior')}" aria-keyshortcuts="ArrowLeft" hidden>${ico('atras')}</button><button class="btn mini icono" data-l="sigue" aria-label="${t('Frase siguiente')}" aria-keyshortcuts="ArrowRight" hidden>${ico('flecha')}</button><button class="btn mini icono" data-l="parar" aria-label="${t('Dejar de leer')}" hidden>${ico('parar')}</button>
      <span class="grupo-visor">${menu(t('Letra y voz'), `<div class="ajustes-lector"><div class="fila"><span class="crece">${t('Tamaño de letra')}</span><button class="btn mini icono" data-l="menos" aria-label="${t('Letra más pequeña')}">−</button><output aria-live="polite"></output><button class="btn mini icono" data-l="mas" aria-label="${t('Letra más grande')}">+</button></div>
        ${lista('alto', 'Espacio entre líneas', ALTOS)}${lista('ancho', 'Ancho de línea', ANCHOS)}<fieldset><legend>${t('Fondo')}</legend>${FONDOS.map(([v, n]) => `<label class="pastilla"><input type="radio" name="fondo" value="${v}">${t(n)}</label>`).join('')}</fieldset>
        <hr><label>${t('Velocidad de la voz')}<select data-l="prisa">${PRISAS.map((p) => `<option value="${p}">${p.toLocaleString(IDIOMA)}×</option>`).join('')}</select></label><label>${t('Voz')}<select data-l="voz"></select></label><p class="tenue pequeno" data-l="nota"></p>
        <button class="btn mini" data-l="fabrica">${t('Dejarlo como venía')}</button></div>`, 'btn mini', 'derecha')}${extra}</span></div>
    <div class="texto-lector" ${id ? `id="${id}"` : ''} tabindex="0" role="region" aria-label="${esc(rotulo)}">${html}</div>`;
  const texto = $('.texto-lector', caja);
  const mando = (que) => $(`.barra-visor [data-l=${que}]`, caja);
  const parrafos = () => $$('.parrafo', texto);
  const idioma = () => idiomaDe(texto.textContent.slice(0, 6000)) || IDIOMA;
  // dónde va: párrafo, frase y letra de la frase. `turno`: lo que diga una frase ya cortada no cuenta
  const s = { p: 0, f: 0, letra: 0, turno: 0, va: '', mudas: 0 };

  const partes = new WeakMap();
  const frasesDe = (p) => { const x = p.textContent; if (partes.get(p)?.[0] !== x) partes.set(p, [x, frases(x, idioma())]); return partes.get(p)[1]; };
  function rango(p, [desde, hasta]) {
    const [r, anda] = [document.createRange(), document.createTreeWalker(p, NodeFilter.SHOW_TEXT)];
    for (let n = 0, x = anda.nextNode(); x; x = anda.nextNode()) {
      if (desde >= n && desde <= n + x.length) r.setStart(x, desde - n);
      if (hasta <= n + x.length) { r.setEnd(x, hasta - n); break; }
      n += x.length;
    }
    return r;
  }
  function senalar(p, frase) {
    $$('.leyendose', texto).forEach((x) => x.classList.remove('leyendose'));
    if (PINTA) CSS.highlights.delete('leyendose');
    if (!p) return;
    const r = rango(p, frase);
    if (PINTA) CSS.highlights.set('leyendose', new Highlight(r)); else p.classList.add('leyendose');
    const [caben, suya] = [texto.getBoundingClientRect(), r.getBoundingClientRect()];
    if (suya.top < caben.top + 20 || suya.bottom > caben.bottom - 40) texto.scrollBy({ top: suya.top - caben.top - caben.height / 3, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  function pintarMandos() {
    const [icono, nombre] = { '': ['oir', 'Escuchar'], lee: ['pausa', 'Pausa'], pausa: ['oir', 'Seguir'] }[s.va];
    mando('oir').innerHTML = `${ico(icono)}${t(nombre)}`;
    for (const x of 'antes,sigue,parar'.split(',')) mando(x).hidden = !s.va;
  }
  /** Da la frase en la que está, saltando los párrafos que no tienen ninguna; nada si se acabó el texto. */
  function actual() {
    const todos = parrafos();
    while (s.p < todos.length && s.f >= frasesDe(todos[s.p]).length) { s.p += 1; s.f = 0; s.letra = 0; }
    return s.p < todos.length ? { p: todos[s.p], frase: frasesDe(todos[s.p])[s.f] } : null;
  }
  function decirla() {
    s.turno += 1;
    const turno = s.turno;
    habla.cancel();
    const x = texto.isConnected && actual();
    const voz = vozPara(idioma());
    if (!x || !voz?.localService) { parar(); return; }
    senalar(x.p, x.frase);
    const desde = s.letra;
    const u = new SpeechSynthesisUtterance(x.p.textContent.slice(x.frase[0] + desde, x.frase[1]).replace(/\s+/g, ' '));
    Object.assign(u, { voice: voz, lang: voz.lang, rate: a.prisa });
    u.onboundary = (e) => { if (turno === s.turno) s.letra = desde + e.charIndex; };
    // hay navegadores que dan cada frase por dicha sin decir nada: pasarían el texto entero en silencio
    u.onstart = () => { s.mudas = -1; };
    u.onend = () => {
      if (turno !== s.turno) return;
      s.mudas += 1;
      if (s.mudas >= 2) { s.f = Math.max(0, s.f - 1); parar(); avisar(t('Este navegador dice que habla, pero no suena. Prueba con Safari, Chrome, Edge o Firefox.'), 'error'); return; }
      s.f += 1;
      s.letra = 0;
      decirla();
    };
    u.onerror = (e) => { if (turno !== s.turno) return; parar(); avisar(t('La voz se cortó ({e}). Pulsa «Escuchar» para seguir.', { e: e.error || '?' }), 'error'); };
    habla.resume();
    habla.speak(u);
  }
  function pausar() { s.va = 'pausa'; s.turno += 1; habla.cancel(); pintarMandos(); }
  function parar() {
    s.turno += 1;
    habla?.cancel();
    Object.assign(s, { va: '', letra: 0 });
    if (activo === yo) activo = null;
    senalar();
    pintarMandos();
  }
  /** Desde lo elegido con el ratón; si no hay nada, desde lo primero que se ve. */
  function donde() {
    const todos = parrafos();
    const sel = getSelection();
    if (!sel.isCollapsed && texto.contains(sel.anchorNode)) { const r = sel.getRangeAt(0); if (en(r.startContainer, r.startOffset)) return; }
    const arriba = texto.getBoundingClientRect().top;
    s.p = Math.max(0, todos.findIndex((p) => p.getBoundingClientRect().bottom > arriba + 10));
    const suyas = todos.length ? frasesDe(todos[s.p]) : [];
    s.f = Math.max(0, suyas.findIndex((x) => rango(todos[s.p], x).getBoundingClientRect().bottom > arriba + 10));
    s.letra = 0;
  }
  /** Se pone en la frase que tiene ese punto del texto. */
  function en(nodo, punto) {
    const p = (nodo.nodeType === 1 ? nodo : nodo.parentElement)?.closest('.parrafo');
    if (!p || !texto.contains(p)) return false;
    const r = document.createRange();
    r.selectNodeContents(p);
    r.setEnd(nodo, punto);
    const n = r.toString().length;
    const f = frasesDe(p).findIndex(([, hasta]) => n < hasta);
    Object.assign(s, { p: parrafos().indexOf(p), f: f < 0 ? Math.max(0, frasesDe(p).length - 1) : f, letra: 0 });
    return true;
  }
  function oir() {
    if (s.va === 'lee') { pausar(); return; }
    const no = porQueNo(idioma());
    if (no) { avisar(no, 'error'); return; }
    if (activo !== yo) callar();
    if (!s.va) donde();
    if (!actual()) { s.p = 0; s.f = 0; }
    activo = yo;
    Object.assign(s, { va: 'lee', mudas: 0 });
    pintarMandos();
    decirla();
  }
  function saltar(n) {
    const todos = parrafos();
    s.letra = 0;
    s.f += n;
    while (s.f < 0 && s.p > 0) { s.p -= 1; s.f = frasesDe(todos[s.p]).length - 1; }
    s.f = Math.max(0, s.f);
    const x = actual();
    if (!x) { parar(); return; }
    if (s.va === 'lee') decirla(); else senalar(x.p, x.frase);
  }
  function pintarVoces() {
    const [voces, k] = [vocesDeAqui(), idioma()];
    const orden = [...voces.filter((v) => de(v) === k), ...voces.filter((v) => de(v) !== k)];
    const c = $('select[data-l=voz]', caja);
    c.innerHTML = orden.map((v) => `<option value="${esc(v.voiceURI)}">${esc(v.name)} · ${esc(nombreDe(v.lang.replace('_', '-')))}</option>`).join('');
    c.value = vozPara(k)?.voiceURI || '';
    c.closest('label').hidden = !orden.length;
    $('[data-l=nota]', caja).textContent = porQueNo(k) || t('La voz es la de tu equipo: el texto no sale de él.');
  }

  const HACE = { oir, parar, antes: () => saltar(-1), sigue: () => saltar(1), menos: () => ajustar({ letra: a.letra - 1 }), mas: () => ajustar({ letra: a.letra + 1 }), fabrica: () => { ajustar(FABRICA); pintarVoces(); } };
  caja.addEventListener('click', (e) => {
    const b = e.target.closest('button[data-l]');
    if (b) { HACE[b.dataset.l](); if (b.hidden) mando('oir').focus(); return; }
    // con la lectura en marcha, pulsar una frase sigue desde ella
    if (!s.va || !texto.contains(e.target) || e.target.closest('a,button') || !getSelection().isCollapsed) return;
    const q = document.caretPositionFromPoint?.(e.clientX, e.clientY);
    const r = q ? null : document.caretRangeFromPoint?.(e.clientX, e.clientY);
    if ((q || r) && en(q ? q.offsetNode : r.startContainer, q ? q.offset : r.startOffset)) saltar(0);
  });
  caja.addEventListener('change', (e) => {
    const k = e.target.dataset.l || e.target.name;
    if (k === 'voz') ajustar({ voces: { ...a.voces, [idioma()]: e.target.value } }); else ajustar({ [k]: k === 'fondo' ? e.target.value : Number(e.target.value) });
    if (s.va === 'lee' && (k === 'voz' || k === 'prisa')) decirla();
  });
  texto.addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
    const que = { p: 'oir', ArrowLeft: s.va && 'antes', ArrowRight: s.va && 'sigue', Escape: s.va && 'parar' }[e.key];
    if (que) { e.preventDefault(); e.stopPropagation(); HACE[que](); }
  });
  const yo = {
    texto, parar,
    textoNuevo(nuevo) { texto.innerHTML = nuevo; if (s.va) { const x = actual(); if (x) senalar(x.p, x.frase); } },
    subrayar(rangos) { if (PINTA) CSS.highlights.set('mis-recortes', new Highlight(...rangos)); },
  };
  pintarMandos();
  pintarVoces();
  vestir(caja);
  habla?.addEventListener?.('voiceschanged', () => { if (caja.isConnected) pintarVoces(); });
  return yo;
}

// lo que se estaba oyendo no sigue sonando en otra pantalla ni con la pestaña cerrada
window.addEventListener('hashchange', callar);
window.addEventListener('pagehide', callar);

// ------------------------------------------------------------------ el texto de un documento
/** Los pasajes de un documento con sus secciones y sus páginas, listos para el lector. */
export function htmlPasajes(pasajes) {
  let [seccion, pagina] = ['', null];
  return pasajes.map((p) => {
    const nueva = p.pagina && p.pagina !== pagina ? `<p class="marca-pagina" data-pagina="${p.pagina}">${t('Página {n}', { n: p.pagina })}</p>` : '';
    const titulo = p.seccion && p.seccion !== seccion ? `<h3>${esc(p.seccion)}</h3>` : '';
    [seccion, pagina] = [p.seccion, p.pagina];
    return nueva + titulo + p.texto.split(/\n{2,}/).filter((x) => x.trim()).map((x) => `<p class="parrafo" ${p.pagina ? `data-pagina="${p.pagina}"` : ''}>${esc(x)}</p>`).join('');
  }).join('');
}
/** Dónde está cada recorte en el texto. El que se partió entre dos párrafos o se leyó de otra manera no se encuentra. */
export function rangosDe(texto, recortes) {
  const parrafos = $$('.parrafo', texto);
  return recortes.flatMap((r) => {
    const palabras = r.texto.trim().split(/\s+/).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
    const busca = new RegExp(palabras.join('\\s+'), 'u');
    for (const p of parrafos.filter((x) => !r.pagina || !x.dataset.pagina || Number(x.dataset.pagina) === r.pagina)) {
      const m = busca.exec(p.textContent);
      if (!m || !m[0]) continue;
      const [x, anda] = [document.createRange(), document.createTreeWalker(p, NodeFilter.SHOW_TEXT)];
      const nodo = anda.nextNode();
      if (nodo && m.index + m[0].length <= nodo.length) { x.setStart(nodo, m.index); x.setEnd(nodo, m.index + m[0].length); return [x]; }
    }
    return [];
  });
}
