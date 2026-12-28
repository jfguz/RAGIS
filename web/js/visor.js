// RAGIS · visor de PDF: las páginas llegan dibujadas por el servidor (sin programas de terceros en el navegador).
import { $, $$, esc, ico, pct, t } from './base.js';
import { unirRenglones } from './codigos.js';
import { idiomaDe } from './teclado.js';

const ZOOMS = [75, 100, 125, 150, 200, 260];

/**
 * Monta el visor dentro de `caja`.
 * op: { paginas, pagina(n, ancho) → url, pdf (url), nombre, inicio, zonas: {pagina, rects:[{x,y,ancho,alto}…] en 0–1}, extra (html), alCambiar(n),
 *       renglones(n) → promesa con el texto de la página, para poder elegirlo con el ratón, alMarca(id) }
 * Devuelve { ir(n), marcar(zonas), subrayar(marcas), leer(rango), enPagina() → la que se ve }.
 */
export function visor(caja, op) {
  let zoom = Number(localStorage.getItem('ragis.zoom')) || 100;
  if (!ZOOMS.includes(zoom)) zoom = 100;
  let actual = op.inicio || 1;
  caja.classList.add('visor');
  caja.innerHTML = `<div class="barra-visor" role="toolbar" aria-label="${t('Visor de PDF')}">
      <button class="btn mini icono" data-v="antes" aria-label="${t('Página anterior')}">${ico('atras')}</button>
      <label class="pagina-visor"><input type="number" min="1" max="${op.paginas}" value="${actual}" aria-label="${t('Página')}"> / ${op.paginas}</label>
      <button class="btn mini icono" data-v="sigue" aria-label="${t('Página siguiente')}">${ico('flecha')}</button>
      <span class="grupo-visor"><button class="btn mini icono" data-v="menos" aria-label="${t('Reducir')}">−</button><span class="zoom-visor muy-pequeno">${pct(zoom)}</span><button class="btn mini icono" data-v="mas" aria-label="${t('Ampliar')}">+</button>
      ${op.pdf ? `<a class="btn mini" href="${esc(op.pdf)}" download>${ico('bajar')}PDF</a>` : ''}${op.extra || ''}</span></div>
    <div class="hojas" tabindex="0" role="region" aria-label="${t('Páginas')}">${Array.from({ length: op.paginas }, (_, i) => `<figure class="hoja" data-n="${i + 1}"><img alt="${t('Página {n}', { n: i + 1 })}" decoding="async"></figure>`).join('')}</div>`;
  const hojas = $('.hojas', caja);
  const entrada = $('.pagina-visor input', caja);
  const anchoBase = () => Math.max(280, hojas.clientWidth - 24);

  const cargar = (h) => {
    const ancho = Math.min(2400, Math.round((anchoBase() * zoom) / 100 * Math.min(2, window.devicePixelRatio || 1) / 100) * 100);
    const img = $('img', h);
    if (img.dataset.ancho === String(ancho)) return;
    img.dataset.ancho = ancho;
    img.src = op.pagina(Number(h.dataset.n), ancho);
    img.onload = () => { h.classList.add('lista'); ponerTexto(h, img); };
    img.onerror = () => { h.classList.add('fallo'); img.removeAttribute('data-ancho'); };
  };
  // el texto de la página, transparente, encima de su dibujo: se elige y se copia como en cualquier lector
  const regla = document.createElement('canvas').getContext('2d');
  const ponerTexto = async (h, img) => {
    if (!op.renglones || h.dataset.texto) return;
    h.dataset.texto = '1';
    const v = await op.renglones(Number(h.dataset.n)).catch(() => []);
    const capa = document.createElement('div');
    capa.className = 'capa-texto';
    capa.lang = idiomaDe(v.map((r) => r.t).join(' ')) || document.documentElement.lang;
    const forma = img.naturalHeight / img.naturalWidth;
    for (const r of v) {
      const x = document.createElement('span');
      const letra = r.alto * forma * 80; // en centésimas del ancho de la página
      regla.font = `${letra * 10}px sans-serif`;
      const estira = (r.ancho * 1000) / Math.max(1, regla.measureText(r.t).width);
      x.textContent = r.t;
      Object.assign(x.style, { left: `${r.x * 100}%`, top: `${r.y * 100}%`, height: `${r.alto * 100}%`, lineHeight: `${letra * 1.25}cqw`, fontSize: `${letra}cqw`, transform: `scaleX(${estira})` });
      capa.append(x);
    }
    h.append(capa);
  };
  const leer = (rango) => {
    const v = $$('.capa-texto span', caja).filter((x) => rango.intersectsNode(x));
    if (!v.length) return null;
    // las llamadas de nota («mortality.¹») son cifras más pequeñas que el texto: no forman parte de la frase
    const alto = Math.max(...v.map((x) => parseFloat(x.style.height)));
    const trozos = v.map((x) => {
      if (v.length > 1 && /^[\d\s,;–-]+$/.test(x.textContent) && parseFloat(x.style.height) < alto * 0.8) return '';
      const n = x.firstChild;
      const a = rango.startContainer === n ? rango.startOffset : 0;
      const b = rango.endContainer === n ? rango.endOffset : n.length;
      return n.data.slice(a, b).trim();
    });
    const i = trozos.findIndex(Boolean);
    return i < 0 ? null : { texto: unirRenglones(trozos.filter(Boolean)), pagina: Number(v[i].closest('.hoja').dataset.n) };
  };
  // al copiar con el teclado, los renglones salen unidos como una sola frase
  hojas.addEventListener('copy', (e) => {
    const r = getSelection().rangeCount && leer(getSelection().getRangeAt(0));
    if (r) { e.clipboardData.setData('text/plain', r.texto); e.preventDefault(); }
  });
  const subrayar = (marcas) => {
    $$('.marca-recorte', caja).forEach((x) => x.remove());
    for (const m of marcas) {
      const h = $(`.hoja[data-n="${m.pagina}"]`, caja);
      for (const z of m.zonas) {
        const x = document.createElement('span');
        x.className = `marca-recorte ${m.color === '' ? '' : `c${m.color}`}`;
        x.dataset.id = m.id;
        Object.assign(x.style, { left: `${z.x * 100}%`, top: `${z.y * 100}%`, width: `${z.ancho * 100}%`, height: `${z.alto * 100}%` });
        h?.prepend(x);
      }
    }
  };
  const cerca = new IntersectionObserver((v) => v.filter((e) => e.isIntersecting).forEach((e) => cargar(e.target)), { root: hojas, rootMargin: '900px 0px' });
  const medir = () => {
    const w = `${Math.round((anchoBase() * zoom) / 100)}px`;
    $$('.hoja', caja).forEach((h) => { h.style.width = w; });
  };
  const ajustar = () => {
    const h = $(`.hoja[data-n="${actual}"]`, caja);
    const dentro = h ? (hojas.scrollTop - h.offsetTop) / h.offsetHeight : 0;
    medir();
    if (h) hojas.scrollTop = h.offsetTop + dentro * h.offsetHeight;
    $('.zoom-visor', caja).textContent = pct(zoom);
    cerca.disconnect();
    $$('.hoja', caja).forEach((x) => cerca.observe(x));
  };
  const ir = (n, suave = true) => {
    const h = $(`.hoja[data-n="${Math.max(1, Math.min(op.paginas, n))}"]`, caja);
    if (h) hojas.scrollTo({ top: h.offsetTop - 8, behavior: suave && !matchMedia('(prefers-reduced-motion: reduce)').matches ? 'smooth' : 'auto' });
  };
  const marcar = (z) => {
    $$('.zona', caja).forEach((x) => x.remove());
    const h = z && $(`.hoja[data-n="${z.pagina}"]`, caja);
    if (!h) return;
    for (const { x, y, ancho, alto } of z.rects || []) {
      const m = document.createElement('span');
      m.className = 'zona';
      Object.assign(m.style, { left: `${x * 100}%`, top: `${y * 100}%`, width: `${ancho * 100}%`, height: `${alto * 100}%` });
      h.append(m);
    }
    const primera = (z.rects || [])[0];
    cargar(h);
    hojas.scrollTo({ top: h.offsetTop + (primera ? primera.y * h.offsetHeight - hojas.clientHeight / 3 : -8), behavior: 'auto' });
  };
  hojas.addEventListener('scroll', () => {
    const medio = hojas.scrollTop + hojas.clientHeight / 3;
    const h = $$('.hoja', caja).findLast((x) => x.offsetTop <= medio);
    if (h && Number(h.dataset.n) !== actual) {
      actual = Number(h.dataset.n);
      if (document.activeElement !== entrada) entrada.value = actual;
      op.alCambiar?.(actual);
    }
  }, { passive: true });
  entrada.addEventListener('change', () => ir(Number(entrada.value)));
  const cambiarZoom = (d) => {
    zoom = ZOOMS[Math.max(0, Math.min(ZOOMS.length - 1, ZOOMS.indexOf(zoom) + d))];
    localStorage.setItem('ragis.zoom', zoom);
    ajustar();
  };
  const hacer = { antes: () => ir(actual - 1), sigue: () => ir(actual + 1), menos: () => cambiarZoom(-1), mas: () => cambiarZoom(1) };
  caja.addEventListener('click', (e) => hacer[e.target.closest('[data-v]')?.dataset.v]?.());
  hojas.addEventListener('click', (e) => {
    if (!op.alMarca || !getSelection().isCollapsed) return;
    const m = document.elementsFromPoint(e.clientX, e.clientY).find((x) => x.classList.contains('marca-recorte'));
    if (m) op.alMarca(Number(m.dataset.id));
  });
  hojas.addEventListener('keydown', (e) => {
    if (e.key === '+' || e.key === '=') cambiarZoom(1); else if (e.key === '-') cambiarZoom(-1); else return;
    e.preventDefault();
    e.stopPropagation();
  });
  let ancho = 0;
  new ResizeObserver(() => { if (hojas.clientWidth && Math.abs(hojas.clientWidth - ancho) > 12) { ancho = hojas.clientWidth; ajustar(); } }).observe(hojas);
  if (op.zonas) requestAnimationFrame(() => marcar(op.zonas)); else if (actual > 1) requestAnimationFrame(() => ir(actual, false));
  return { ir, marcar, subrayar, leer, enPagina: () => actual };
}
