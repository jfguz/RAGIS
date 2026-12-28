// RAGIS · barrido de accesibilidad: mira la pantalla que está pintada y devuelve sus fallos. Sin dependencias.
// Uso en la consola del navegador: pegarlo y llamar a `barrido()`; con `barrido({ raiz: '#dialogo' })`, solo ese trozo.
// Cada fallo: { regla, wcag, donde (selector corto), dato }. Lo que no mira: si el nombre se entiende, el orden y el teclado.
globalThis.barrido = function barrido({ raiz = 'body' } = {}) {
  const R = document.querySelector(raiz);
  const fallos = [];
  const vis = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true, contentVisibilityAuto: false });
  const donde = (e) => {
    const uno = (x) => x.tagName.toLowerCase() + (x.id && !/\d/.test(x.id) ? `#${x.id}` : '') + (x.classList.length ? `.${[...x.classList].filter((c) => !/^(activo|cargando|\w*\d+\w*)$/.test(c)).slice(0, 2).join('.')}` : '') + (x.dataset?.accion ? `[${x.dataset.accion}]` : '');
    return `${e.parentElement ? `${uno(e.parentElement)} > ` : ''}${uno(e)}`.replace(/\.(?= |$|\[)/g, '');
  };
  const falla = (regla, wcag, e, dato = '') => fallos.push({ regla, wcag, donde: typeof e === 'string' ? e : donde(e), dato: String(dato).replace(/\s+/g, ' ').slice(0, 110) });
  const todos = [...R.querySelectorAll('*')].filter((e) => !e.closest('svg') || e.tagName === 'svg');
  const vistos = todos.filter((e) => vis(e) && !e.closest('[inert]'));

  // ---------------------------------------------------------------- nombres
  const porId = (s) => (s || '').split(/\s+/).filter(Boolean).map((i) => document.getElementById(i));
  const texto = (e) => {
    if (e.nodeType === 3) return e.data;
    if (e.nodeType !== 1 || e.getAttribute('aria-hidden') === 'true' || getComputedStyle(e).display === 'none' || getComputedStyle(e).visibility === 'hidden') return '';
    if (e.hasAttribute('aria-label')) return e.getAttribute('aria-label');
    if (e.tagName === 'IMG') return e.alt;
    if (e.tagName === 'svg') return e.getAttribute('role') === 'img' ? e.querySelector('title')?.textContent || '' : '';
    if (/^(SELECT|TEXTAREA|INPUT)$/.test(e.tagName)) return '';
    return [...e.childNodes].map(texto).join(' ');
  };
  const nombre = (e) => {
    const l = porId(e.getAttribute('aria-labelledby')).filter(Boolean).map((x) => x.textContent).join(' ').trim();
    if (l) return l;
    if (e.getAttribute('aria-label')?.trim()) return e.getAttribute('aria-label').trim();
    if (e.labels?.length) { const x = [...e.labels].map(texto).join(' ').trim(); if (x) return x; }
    if (/^(BUTTON|A|SUMMARY|LI|TD|TH|SPAN|DIV)$/.test(e.tagName) || e.getAttribute('role')) { const x = texto(e).trim(); if (x) return x; }
    if (e.tagName === 'INPUT' && /^(submit|button|reset)$/.test(e.type)) return e.value;
    return (e.getAttribute('title') || e.getAttribute('alt') || '').trim();
  };
  const CONTROL = 'a[href], button, input:not([type=hidden]), select, textarea, summary, iframe, [role=button], [role=tab], [role=option], [role=menuitem], [role=checkbox], [role=radio], [role=switch], [role=slider], [role=separator][tabindex], [role=combobox], [role=treeitem], [contenteditable=true], [tabindex="0"]';
  const controles = vistos.filter((e) => e.matches(CONTROL));
  for (const e of controles) {
    const n = nombre(e);
    if (!n) falla('nombre vacío', '4.1.2', e, e.placeholder ? `solo placeholder: ${e.placeholder}` : e.outerHTML.slice(0, 90));
    else if (/^[×✕+\-−–…•·>‹›<↑↓←→]+$/.test(n)) falla('nombre que es un signo', '2.4.6', e, n);
    // 2.5.3: lo que se lee en el botón tiene que estar en su nombre
    const ve = (e.innerText || '').trim().toLowerCase().replace(/\s+/g, ' ');
    if (e.getAttribute('aria-label') && ve.length > 2 && /[a-záéíóúñ]{3}/.test(ve) && !n.toLowerCase().replace(/\s+/g, ' ').includes(ve) && !e.matches('input, select, textarea, [tabindex="0"]:not(a, button)')) falla('el nombre no lleva lo que se ve', '2.5.3', e, `${ve} ≠ ${n}`);
    if (e.tabIndex > 0) falla('tabindex positivo', '2.4.3', e, e.tabIndex);
    if (!e.getAttribute('role') && e.tabIndex === 0 && e.matches('div, span, section, ul, p, figure, pre') ) falla('se enfoca y no tiene papel', '4.1.2', e, n);
  }
  // el mismo nombre para cosas distintas, fuera de contexto (aviso, no fallo de A/AA)
  for (const e of vistos.filter((x) => x.matches('img, [role=img], dialog, [role=dialog], [role=region], [role=tablist], [role=listbox], [role=toolbar], [role=group], fieldset'))) {
    if (e.tagName === 'IMG' ? e.getAttribute('alt') === null : e.tagName === 'FIELDSET' ? !e.querySelector('legend')?.textContent.trim() && !nombre(e) : !(porId(e.getAttribute('aria-labelledby')).filter(Boolean).length || e.getAttribute('aria-label') || (e.tagName === 'svg' && e.querySelector('title')))) falla(e.tagName === 'IMG' || e.getAttribute('role') === 'img' ? 'imagen sin texto' : 'grupo o región sin nombre', e.tagName === 'IMG' ? '1.1.1' : '1.3.1', e);
  }
  for (const e of vistos.filter((x) => x.tagName === 'svg' && x.getAttribute('role') !== 'img' && !(x.getAttribute('role') === 'group' && x.getAttribute('aria-label')) && x.getAttribute('aria-hidden') !== 'true' && !x.closest('[aria-hidden=true]'))) falla('gráfico sin papel ni texto', '1.1.1', e, texto(e.parentElement));

  // ---------------------------------------------------------------- ids y aria
  const ids = {};
  for (const e of document.querySelectorAll('[id]')) (ids[e.id] ||= []).push(e);
  for (const [i, v] of Object.entries(ids)) if (v.length > 1 && v.some((x) => R.contains(x))) falla('id repetido', '4.1.1', v[1], i);
  const REFS = ['aria-labelledby', 'aria-describedby', 'aria-controls', 'aria-owns', 'aria-activedescendant', 'aria-errormessage', 'aria-details'];
  const PADRE = { tab: 'tablist', option: 'listbox', menuitem: 'menu,menubar', treeitem: 'tree,group', row: 'table,grid,rowgroup,treegrid', cell: 'row', gridcell: 'row', columnheader: 'row', listitem: 'list' };
  const ESTADO = { 'aria-pressed': 'button', 'aria-selected': 'tab,option,row,gridcell,columnheader,treeitem', 'aria-checked': 'checkbox,radio,switch,menuitemcheckbox,menuitemradio,option,treeitem' };
  const PAPEL = { BUTTON: 'button', A: 'link', INPUT: 'textbox', SELECT: 'combobox', TEXTAREA: 'textbox', UL: 'list', OL: 'list', LI: 'listitem', NAV: 'navigation', MAIN: 'main', ASIDE: 'complementary', TABLE: 'table', IMG: 'img', H1: 'heading', H2: 'heading', H3: 'heading', H4: 'heading', FORM: 'form', DIALOG: 'dialog', SUMMARY: 'button', TR: 'row', TD: 'cell', TH: 'columnheader', PROGRESS: 'progressbar', FIGURE: 'figure', ARTICLE: 'article', DETAILS: 'group', FIELDSET: 'group', METER: 'meter', IFRAME: 'iframe', DL: 'list', HEADER: 'banner', FOOTER: 'contentinfo', svg: 'img' };
  const papel = (e) => e.getAttribute('role') || PAPEL[e.tagName] || (e.tagName === 'SECTION' && (e.hasAttribute('aria-label') || e.hasAttribute('aria-labelledby')) ? 'region' : '');
  for (const e of vistos) {
    for (const a of REFS) if (e.hasAttribute(a) && (porId(e.getAttribute(a)).includes(null) || !e.getAttribute(a).trim())) falla('aria que apunta a nada', '4.1.2', e, `${a}=${e.getAttribute(a)}`);
    const p = papel(e);
    if (PADRE[p] && e.hasAttribute('role') && !PADRE[p].split(',').some((x) => e.parentElement.closest(`[role=${x}]`) || (x === 'table' && e.closest('table')) || (x === 'list' && e.closest('ul,ol')))) falla('papel fuera de su grupo', '1.3.1', e, p);
    for (const [a, v] of Object.entries(ESTADO)) if (e.hasAttribute(a) && !v.split(',').includes(p)) falla('estado que ese papel no admite', '4.1.2', e, `${a} en ${p || e.tagName}`);
    if (e.hasAttribute('aria-label') && !p && !e.hasAttribute('tabindex')) falla('aria-label en algo sin papel', '4.1.2', e, e.getAttribute('aria-label'));
    if (e.hasAttribute('aria-expanded') && !/^(button|combobox|link|treeitem|row|menuitem|tab)$/.test(p)) falla('estado que ese papel no admite', '4.1.2', e, `aria-expanded en ${p}`);
    if (e.getAttribute('aria-hidden') === 'true' && (e.matches(CONTROL) || [...e.querySelectorAll(CONTROL)].some((x) => vis(x) && x.tabIndex >= 0))) falla('oculto al lector pero se enfoca', '4.1.2', e);
    if (e.matches('a[href], button, summary, [role=button], label') && [...e.querySelectorAll('a[href], button, input, select, textarea, summary, [tabindex="0"]')].some((x) => vis(x) && !(e.tagName === 'LABEL' && (x === e.control || e.matches('.opcion-datos, .btn'))))) falla('un control dentro de otro', '4.1.2', e, texto(e));
    if (e.matches('ul, ol') && !e.hasAttribute('role') && [...e.children].some((x) => !/^(LI|SCRIPT|TEMPLATE)$/.test(x.tagName))) falla('lista con hijos que no son li', '1.3.1', e, [...e.children].find((x) => x.tagName !== 'LI').tagName);
    if (e.matches('li') && !e.hasAttribute('role') && !e.parentElement.matches('ul, ol, menu')) falla('li fuera de una lista', '1.3.1', e);
    if (e.matches('dt, dd') && !e.closest('dl')) falla('dt o dd fuera de dl', '1.3.1', e);
  }
  for (const e of vistos.filter((x) => x.matches('[role=tablist]'))) if (e.querySelectorAll('[role=tab][aria-selected=true]').length !== 1 || [...e.querySelectorAll('[role=tab]')].filter((x) => x.tabIndex === 0).length !== 1) falla('pestañas sin una elegida o sin foco itinerante', '4.1.2', e);

  // ---------------------------------------------------------------- títulos y regiones
  const hs = vistos.filter((e) => e.matches('h1, h2, h3, h4, h5, h6, [role=heading]') && !e.closest('dialog') === (raiz === 'body') && !e.closest('[aria-hidden=true]'));
  if (raiz === 'body') {
    const h1 = hs.filter((e) => e.matches('h1'));
    if (h1.length !== 1) falla('no hay un solo h1', '1.3.1', 'página', `${h1.length}: ${h1.map((x) => x.textContent).join(' | ')}`);
    const mains = vistos.filter((e) => e.matches('main, [role=main]'));
    if (mains.length !== 1) falla('no hay una sola región principal', '1.3.1', 'página', mains.length);
    if (!document.title.trim()) falla('página sin título', '2.4.2', 'página');
    const regiones = {};
    for (const e of vistos.filter((x) => /^(navigation|complementary|region|search|form)$/.test(papel(x)))) (regiones[`${papel(e)}|${nombre(e)}`] ||= []).push(e);
    for (const [k, v] of Object.entries(regiones)) if (v.length > 1 && !/^form\|$/.test(k)) falla('regiones iguales sin distinguir', '1.3.1', v[1], k);
    for (const e of vistos.filter((x) => x.matches('aside, [role=complementary]'))) if (!(e.getAttribute('aria-label') || e.getAttribute('aria-labelledby'))) falla('región sin nombre', '1.3.1', e);
  }
  let antes = raiz === 'body' ? 0 : 1;
  for (const e of hs.filter((x) => raiz !== 'body' || x.closest('main, [role=main]'))) {
    const n = Number(e.getAttribute('aria-level')) || Number(e.tagName[1]);
    if (antes && n > antes + 1) falla('salto de nivel de título', '1.3.1', e, `h${antes} → h${n}: ${e.textContent}`);
    if (!antes && n !== 1) falla('título antes del h1', '1.3.1', e, e.textContent);
    if (!nombre(e) && !texto(e).trim()) falla('título vacío', '1.3.1', e);
    antes = n;
  }

  // ---------------------------------------------------------------- tablas
  for (const e of vistos.filter((x) => x.tagName === 'TABLE' && x.getAttribute('role') !== 'presentation')) {
    const th = [...e.querySelectorAll('th')];
    if (!th.length) falla('tabla sin encabezados', '1.3.1', e, texto(e));
    for (const x of th) if (vis(x) && !texto(x).trim() && !x.getAttribute('aria-label')) falla('encabezado de tabla vacío', '1.3.1', x, `columna ${x.cellIndex + 1}`);
    if (!e.caption && !e.getAttribute('aria-label') && !e.getAttribute('aria-labelledby')) falla('tabla sin nombre', '1.3.1', e, texto(e.rows[0] || e));
  }

  // ---------------------------------------------------------------- contraste
  const cv = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
  const memo = new Map();
  const rgb = (c) => {
    if (memo.has(c)) return memo.get(c);
    cv.clearRect(0, 0, 1, 1); cv.fillStyle = '#000'; cv.fillStyle = c; cv.fillRect(0, 0, 1, 1);
    const d = cv.getImageData(0, 0, 1, 1).data; const r = [d[0], d[1], d[2], d[3] / 255];
    memo.set(c, r); return r;
  };
  const lum = (c) => { const f = c.slice(0, 3).map((x) => { x /= 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); return 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2]; };
  const sobre = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const razon = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const COLOR = /rgba?\([^)]*\)|color\([^)]*\)|ok(?:lab|lch)\([^)]*\)|#[0-9a-f]+/gi;
  /** Los fondos posibles debajo de un elemento (varios si hay un degradado). */
  const fondos = (e) => {
    const capas = [];
    for (let x = e; x; x = x.parentElement) {
      const s = getComputedStyle(x);
      if (/gradient/.test(s.backgroundImage)) { const m = s.backgroundImage.match(COLOR).map(rgb); capas.push(m); if (m.every((c) => c[3] > 0.99)) break; }
      const c = rgb(s.backgroundColor);
      if (c[3] > 0) { capas.push([c]); if (c[3] > 0.99) break; }
    }
    let r = [rgb('Canvas')];
    for (const cs of capas.reverse()) r = cs.flatMap((c) => r.map((b) => sobre(c, b)));
    return r;
  };
  const opacidad = (e) => { let o = 1; for (let x = e; x; x = x.parentElement) o *= Number(getComputedStyle(x).opacity); return o; };
  const w = document.createTreeWalker(R, NodeFilter.SHOW_TEXT);
  const mirados = new Set();
  const conTexto = [];
  while (w.nextNode()) {
    const e = w.currentNode.parentElement;
    if (!w.currentNode.data.trim() || mirados.has(e)) continue;
    mirados.add(e);
    if (e.closest('option, script, style, [hidden], .oculto-visual, .capa-texto') || !vis(e)) continue;
    conTexto.push(e);
    if (e.closest(':disabled, [aria-disabled=true]')) continue;
    const s = getComputedStyle(e);
    const c = rgb(e.closest('svg') ? s.fill : s.color);
    if (!c[3]) continue;
    const o = opacidad(e);
    const k = Math.min(...fondos(e).map((b) => razon(sobre([c[0], c[1], c[2], c[3] * o], b), b)));
    const px = parseFloat(s.fontSize);
    const grande = px >= 24 || (px >= 18.66 && Number(s.fontWeight) >= 700);
    if (k < (grande ? 3 : 4.5) - 0.005) falla('contraste de texto', '1.4.3', e, `${k.toFixed(2)} «${w.currentNode.data.trim().slice(0, 40)}»`);
  }
  for (const e of vistos.filter((x) => x.matches('input, textarea') && x.placeholder && !x.value)) {
    const c = rgb(getComputedStyle(e, '::placeholder').color);
    const k = Math.min(...fondos(e).map((b) => razon(sobre(c, b), b)));
    if (k < 4.495) falla('contraste de texto', '1.4.3', e, `${k.toFixed(2)} placeholder`);
  }
  // el borde de un campo, si es lo único que lo distingue de lo que tiene detrás
  const campoDe = (e) => { for (let x = e; x && x !== R; x = x.parentElement) { const s = getComputedStyle(x); if ((parseFloat(s.borderTopWidth) > 0 && s.borderTopStyle !== 'none' && rgb(s.borderTopColor)[3] > 0) || (parseFloat(s.borderBottomWidth) > 1 && rgb(s.borderBottomColor)[3] > 0)) return x; if (x !== e && !x.matches('.busqueda-rapida, .campo-grande, .campo-icono, form, .fila, label')) return null; } return null; };
  for (const e of vistos.filter((x) => x.matches('input:not([type=checkbox], [type=radio], [type=range], [type=file], [type=hidden], [type=color]), select, textarea') && !x.disabled)) {
    const caja = campoDe(e);
    const fuera = fondos((caja || e).parentElement)[0];
    const dentro = fondos(caja || e)[0];
    const borde = caja ? sobre(rgb(getComputedStyle(caja)[parseFloat(getComputedStyle(caja).borderTopWidth) > 0 ? 'borderTopColor' : 'borderBottomColor']), dentro) : dentro;
    const k = Math.max(razon(borde, fuera), razon(dentro, fuera));
    if (k < 2.995) falla('contraste del borde de un campo', '1.4.11', e, k.toFixed(2));
  }
  // enlaces dentro de una frase que solo se distinguen por el color
  for (const e of vistos.filter((x) => x.matches('a[href]') && !x.querySelector('img, svg'))) {
    const p = e.parentElement;
    const resto = [...p.childNodes].filter((n) => n !== e && n.nodeType === 3).map((n) => n.data).join('').replace(/[\s·,.;:()«»"]/g, '');
    const s = getComputedStyle(e);
    if (resto.length < 3 || s.display !== 'inline' || s.textDecorationLine.includes('underline')) continue;
    const sp = getComputedStyle(p);
    if (s.fontWeight === sp.fontWeight && razon(rgb(s.color), rgb(sp.color)) < 3) falla('enlace que solo se distingue por el color', '1.4.1', e, e.textContent);
  }

  // ---------------------------------------------------------------- tamaño de los objetivos (2.5.8, con sus excepciones)
  const caja = (e) => {
    const l = e.matches('input[type=checkbox], input[type=radio], input[type=file]') && e.labels?.[0];
    const r = e.getBoundingClientRect();
    if (!l || !vis(l)) return r;
    const q = l.getBoundingClientRect();
    return { left: Math.min(r.left, q.left), top: Math.min(r.top, q.top), right: Math.max(r.right, q.right), bottom: Math.max(r.bottom, q.bottom), width: Math.max(r.right, q.right) - Math.min(r.left, q.left), height: Math.max(r.bottom, q.bottom) - Math.min(r.top, q.top) };
  };
  const objetivos = controles.filter((e) => !e.matches('iframe, [tabindex="0"]:not(a, button, input, select, textarea, summary, [role])')).map((e) => ({ e, r: caja(e) })).filter((x) => x.r.width && x.r.height);
  const chico = (x) => x.r.width < 23.95 || x.r.height < 23.95;
  const centro = (x) => [(x.r.left + x.r.right) / 2, (x.r.top + x.r.bottom) / 2];
  for (const x of objetivos.filter(chico)) {
    const { e } = x;
    if (e.disabled || e.getBoundingClientRect().width <= 1) continue; // el que solo se ve al enfocarlo
    const enFrase = getComputedStyle(e).display === 'inline' && [...e.parentElement.childNodes].some((n) => n !== e && n.nodeType === 3 && n.data.trim().length > 2);
    if (enFrase) continue;
    const [cx, cy] = centro(x);
    const choca = objetivos.find((y) => {
      if (y === x || y.e.contains(e) || e.contains(y.e)) return false;
      if (chico(y)) { const [a, b] = centro(y); return Math.hypot(a - cx, b - cy) < 24; }
      const dx = Math.max(y.r.left - cx, 0, cx - y.r.right); const dy = Math.max(y.r.top - cy, 0, cy - y.r.bottom);
      return Math.hypot(dx, dy) < 12;
    });
    if (choca) falla('objetivo de menos de 24 px', '2.5.8', e, `${Math.round(x.r.width)}×${Math.round(x.r.height)} junto a ${donde(choca.e)}`);
  }

  // ---------------------------------------------------------------- desbordes, recortes y zonas que se desplazan
  const de = document.documentElement;
  if (raiz === 'body' && de.scrollWidth > innerWidth + 1) falla('la página se desplaza de lado', '1.4.10', 'página', `${de.scrollWidth - innerWidth} px de más`);
  const desplaza = (e, eje) => /auto|scroll/.test(getComputedStyle(e)[eje]);
  for (const e of vistos) {
    const s = getComputedStyle(e);
    const lado = desplaza(e, 'overflowX') && e.scrollWidth > e.clientWidth + 2;
    const alto = desplaza(e, 'overflowY') && e.scrollHeight > e.clientHeight + 2;
    if ((lado || alto) && e !== de && e !== document.body && e.tabIndex < 0 && !e.matches('textarea, select') && !document.querySelector(`[aria-activedescendant][aria-controls="${e.id || '-'}"]`) && ![...e.querySelectorAll(CONTROL)].some((x) => vis(x) && x.tabIndex >= 0 && !x.disabled)) falla('zona que se desplaza y no se enfoca', '2.1.1', e, texto(e));
    // texto que se corta sin poder leerlo entero en otro sitio
    if (s.overflowX === 'hidden' || s.overflowX === 'clip') {
      const corta = (s.textOverflow === 'ellipsis' || s.webkitLineClamp !== 'none') && (e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 2) && texto(e).trim();
      // si está dentro de un botón o un enlace, al pulsarlo se lee entero
      if (corta && !e.closest('[title], button, a, summary')) falla('texto recortado sin su versión entera', '1.4.4', e, texto(e));
      const come = !corta && s.textOverflow !== 'ellipsis' && !e.classList.contains('oculto-visual') && e.clientHeight > 2 && (e.scrollHeight > e.clientHeight + 4 || e.scrollWidth > e.clientWidth + 4) && conTexto.some((x) => e.contains(x));
      if (come && !e.matches('svg, progress, input, select, textarea, iframe, .hoja, .capa-texto')) falla('contenido cortado', '1.4.10', e, `${e.scrollWidth}×${e.scrollHeight} en ${e.clientWidth}×${e.clientHeight}`);
    }
  }
  // lo que queda fuera de la ventana sin nada que lo desplace
  for (const e of vistos.filter((x) => x.matches('button, a, input, select, textarea, h1, h2, h3, p, label, summary, td, svg'))) {
    const r = e.getBoundingClientRect();
    if (!r.width || r.width <= 1 || (r.right <= innerWidth + 1 && r.left >= -1) || e.classList.contains('saltar')) continue;
    let q = e.parentElement;
    while (q && q !== document.body && !/auto|scroll|hidden|clip/.test(getComputedStyle(q).overflowX)) q = q.parentElement;
    if (!q || q === document.body) falla('fuera de la ventana', '1.4.10', e, `${Math.round(r.left)}–${Math.round(r.right)} de ${innerWidth}`);
  }

  // ---------------------------------------------------------------- formularios e idioma
  for (const e of vistos.filter((x) => x.matches('input, select, textarea'))) {
    if (e.type === 'password' && !e.autocomplete) falla('sin autocompletar', '1.3.5', e);
    if (e.type === 'email' && !e.autocomplete) falla('sin autocompletar', '1.3.5', e);
    if (e.getAttribute('aria-invalid') === 'true' && !e.getAttribute('aria-describedby') && !e.getAttribute('aria-errormessage')) falla('error sin unir a su campo', '3.3.1', e);
  }
  const EN = /\b(the|of|and|with|from|among|between|for|was|were|is|are|in|on|to|by|that|this)\b/gi;
  const ES = /\b(el|la|los|las|de|del|que|en|con|por|para|una?|su|es|se|y|al|como|más)\b/gi;
  const lengua = de.lang.slice(0, 2);
  for (const e of conTexto) {
    if (e.closest('svg, code, kbd, mark')) continue;
    const x = [...e.childNodes].filter((n) => n.nodeType === 3 || (/^(MARK|EM|I|B|STRONG)$/.test(n.nodeName) && !n.lang)).map((n) => n.textContent).join('');
    const [a, b] = [(x.match(EN) || []).length, (x.match(ES) || []).length];
    const parece = a >= 3 && a > b * 2 ? 'en' : b >= 3 && b > a * 2 ? 'es' : '';
    const dice = (e.closest('[lang]')?.lang || lengua).slice(0, 2);
    if (parece && parece !== dice) falla('fragmento en otro idioma sin decirlo', '3.1.2', e, x.trim());
  }
  return fallos;
};
