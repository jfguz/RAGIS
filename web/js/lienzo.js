// RAGIS · dibujo de una red de documentos: acercar, mover, resaltar vecinos y grupos. Sin bibliotecas.
import { $, $$, esc, normal, t, tn } from './base.js';
import { unaParada } from './teclado.js';

const LETRA = 12; // píxeles en la pantalla, con cualquier tamaño de ventana o acercamiento
const LETRA_GRUPO = 15;
const POR_LETRA = 0.56; // anchura media de una letra, respecto al cuerpo
const pisa = (r, q) => r[0] < q[2] && q[0] < r[2] && r[1] < q[3] && q[1] < r[3];

/** datos: { nodos, aristas, anios? }; op: { grupos, alPulsar(id) } */
export function lienzo(caja, datos, op = {}) {
  const pos = new Map(datos.nodos.map((n) => [n.id, n]));
  const vecinos = new Map(datos.nodos.map((n) => [n.id, new Set([n.id])]));
  datos.aristas.forEach((a) => { vecinos.get(a.a)?.add(a.b); vecinos.get(a.b)?.add(a.a); });
  const linea = (a) => {
    const p = pos.get(a.a);
    const q = pos.get(a.b);
    return `<line class="${p.grupo === q.grupo ? `c${p.grupo % 10}` : 'cruza'}" data-a="${a.a}" data-b="${a.b}" x1="${p.x}" y1="${p.y}" x2="${q.x}" y2="${q.y}"/>`;
  };
  const punto = (n) => `<circle class="punto c${n.grupo % 10} ${n.con_texto ? '' : 'hueco'}" data-id="${n.id}" cx="${n.x}" cy="${n.y}" r="${n.r.toFixed(1)}" tabindex="0" role="button"><title>${esc([n.titulo, n.cita, op.grupos?.find((g) => g.id === n.grupo)?.nombre, t('unido a {n}', { n: tn(vecinos.get(n.id).size - 1, 'documento', 'documentos') })].filter(Boolean).join('\n'))}</title></circle>`;
  caja.innerHTML = `<svg class="red" viewBox="0 0 1200 ${datos.anios ? 830 : 800}" role="group" aria-label="${t('Mapa de documentos')}: ${tn(datos.nodos.length, 'documento', 'documentos')}. ${t('Con las flechas se pasa de uno a otro y con Intro se elige.')}">
    <g class="anios">${(datos.anios || []).map(([a, x]) => `<line x1="${x}" y1="0" x2="${x}" y2="805"/><text x="${x}" y="824">${a}</text>`).join('')}</g>
    <g class="lineas">${datos.aristas.map(linea).join('')}</g><g class="puntos">${datos.nodos.map(punto).join('')}</g><g class="rotulos" aria-hidden="true"></g><g class="nombres-grupo" aria-hidden="true"></g></svg>`;
  const svg = $('svg', caja);
  const puntos = $$('.punto', svg);
  const [, , W, H] = svg.getAttribute('viewBox').split(' ').map(Number);
  const v = { x: 0, y: 0, w: W };
  const estado = { fijo: null };
  const marcar = (si) => {
    svg.classList.toggle('con-marca', Boolean(si));
    puntos.forEach((c) => c.classList.toggle('si', Boolean(si?.(Number(c.dataset.id)))));
    $$('.rotulos text', svg).forEach((x) => x.classList.toggle('si', Boolean(si?.(Number(x.dataset.id)))));
    $$('.lineas line', svg).forEach((l) => l.classList.toggle('si', Boolean(si?.(Number(l.dataset.a)) && si(Number(l.dataset.b)))));
  };

  // ---------------------------------------------------------------- letras: miden lo mismo en la pantalla y no se pisan
  const nombresDeGrupo = (letra, h, cajas) => (op.grupos || []).filter((g) => g.n > 2).sort((a, b) => b.n - a.n).map((g) => {
    const suyos = datos.nodos.filter((n) => n.grupo === g.id);
    if (!suyos.some((n) => n.x > v.x && n.x < v.x + v.w && n.y > v.y && n.y < v.y + h)) return '';
    const media = (k) => suyos.reduce((s, n) => s + n[k], 0) / suyos.length;
    const ys = suyos.map((n) => n.y).sort((x, y) => x - y);
    const ancho = g.nombre.length * letra * POR_LETRA;
    // va donde menos puntos tape; si no cabe sin pisar a otro, no se pone: está en la lista de al lado
    const sitios = [ys[0] - letra, ys.at(-1) + letra * 1.6, media('y'), media('y') - letra * 3, media('y') + letra * 3].map((alto) => {
      const x = Math.min(v.x + v.w - ancho / 2 - 4, Math.max(v.x + ancho / 2 + 4, media('x')));
      const y = Math.min(v.y + h - letra * 0.4, Math.max(v.y + letra * 1.1, alto));
      const r = [x - ancho / 2, y - letra, x + ancho / 2, y + letra * 0.35];
      return { x, y, r, tapa: datos.nodos.filter((n) => pisa(r, [n.x - n.r, n.y - n.r, n.x + n.r, n.y + n.r])).length };
    }).filter((x) => ancho < v.w && !cajas.some((q) => pisa(q, x.r)));
    if (!sitios.length) return '';
    const mejor = sitios.reduce((a, x) => (x.tapa < a.tapa ? x : a));
    cajas.push(mejor.r);
    return `<text class="c${g.id % 10}" x="${mejor.x.toFixed(0)}" y="${mejor.y.toFixed(0)}">${esc(g.nombre)}</text>`;
  }).join('');
  const rotulo = (n, letra, r, h, cajas) => {
    const ancho = n.cita.length * letra * POR_LETRA;
    const sitio = [['start', n.x + r, letra * 0.34], ['end', n.x - r, letra * 0.34], ['middle', n.x, r + letra * 0.7], ['middle', n.x, -r - letra * 0.2]].map(([ancla, x, dy]) => {
      const x0 = ancla === 'start' ? x : ancla === 'end' ? x - ancho : x - ancho / 2;
      return { ancla, x, y: n.y + dy, r: [x0, n.y + dy - letra * 0.85, x0 + ancho, n.y + dy + letra * 0.25] };
    }).filter((c) => c.r[0] >= v.x && c.r[2] <= v.x + v.w && c.r[1] >= v.y && c.r[3] <= v.y + h && !cajas.some((q) => pisa(q, c.r)))
      .map((c) => ({ ...c, tapa: datos.nodos.filter((m) => m !== n && pisa(c.r, [m.x - m.r, m.y - m.r, m.x + m.r, m.y + m.r])).length }))
      .sort((a, b) => a.tapa - b.tapa)[0];
    if (!sitio) return '';
    cajas.push(sitio.r);
    return `<text data-id="${n.id}" x="${sitio.x.toFixed(1)}" y="${sitio.y.toFixed(1)}" text-anchor="${sitio.ancla}">${esc(n.cita)}</text>`;
  };
  const rotular = () => {
    const px = v.w / (svg.clientWidth || W); // unidades del dibujo por píxel
    const h = (v.w * H) / W;
    const aumento = Math.max(1, px * 0.55); // en una pantalla estrecha los puntos se pueden seguir tocando
    puntos.forEach((c) => c.setAttribute('r', (pos.get(Number(c.dataset.id)).r * aumento).toFixed(1)));
    const cajas = [[v.x + v.w - 140 * px, v.y, v.x + v.w, v.y + 46 * px]]; // donde están los botones
    const grupos = $('.nombres-grupo', svg);
    grupos.setAttribute('font-size', LETRA_GRUPO * px);
    grupos.innerHTML = estado.fijo ? '' : nombresDeGrupo(LETRA_GRUPO * px, h, cajas);
    // primero los señalados y después los más grandes
    const orden = [...datos.nodos].sort((a, b) => (estado.fijo ? Number(estado.fijo(b.id)) - Number(estado.fijo(a.id)) : 0) || b.r - a.r);
    const rotulos = $('.rotulos', svg);
    rotulos.setAttribute('font-size', LETRA * px);
    let puestos = 0;
    rotulos.innerHTML = orden.map((n) => { const x = puestos < 300 ? rotulo(n, LETRA * px, n.r * aumento + 3 * px, h, cajas) : ''; if (x) puestos += 1; return x; }).join('');
    $('.anios', svg).setAttribute('font-size', LETRA * px);
    let hasta = -Infinity;
    $$('.anios text', svg).forEach((x) => {
      const cx = Number(x.getAttribute('x'));
      const cabe = cx - LETRA * px * 1.3 >= hasta;
      x.classList.toggle('sin-sitio', !cabe);
      if (cabe) hasta = cx + LETRA * px * 1.3;
    });
    marcar(estado.fijo);
  };
  let turno = 0;
  const luego = () => { cancelAnimationFrame(turno); turno = requestAnimationFrame(() => { if (svg.isConnected) rotular(); }); };
  const fijar = (f) => { estado.fijo = f; rotular(); };

  const deUno = (id) => (x) => vecinos.get(id).has(x);
  const pulsar = (id) => { fijar(deUno(id)); puntos.forEach((c) => c.classList.toggle('elegido', Number(c.dataset.id) === id)); op.alPulsar?.(id); };
  svg.addEventListener('pointerover', (e) => { const c = e.target.closest('.punto'); if (c && !estado.fijo) marcar(deUno(Number(c.dataset.id))); });
  svg.addEventListener('pointerout', (e) => { if (e.target.closest('.punto') && !estado.fijo) marcar(null); });
  svg.addEventListener('keydown', (e) => { const c = e.target.closest('.punto'); if (c && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); pulsar(Number(c.dataset.id)); } });

  // con las flechas, al más cercano en esa dirección; lo enfocado se ve siempre, con su nombre y sus vecinos
  unaParada(svg, '.punto', (v2, e, k) => {
    const de = pos.get(Number(e.dataset.id));
    const [eje, otro, signo] = { ArrowRight: ['x', 'y', 1], ArrowLeft: ['x', 'y', -1], ArrowDown: ['y', 'x', 1], ArrowUp: ['y', 'x', -1] }[k] || [];
    if (!eje) return k === 'Home' ? v2[0] : v2.at(-1);
    const lejos = (n) => (n[eje] - de[eje]) * signo + 2.5 * Math.abs(n[otro] - de[otro]);
    const n = datos.nodos.filter((x) => x !== de && (x[eje] - de[eje]) * signo > 0.5).sort((a, b) => lejos(a) - lejos(b))[0];
    return n && v2.find((x) => Number(x.dataset.id) === n.id);
  });
  svg.addEventListener('focusin', (e) => {
    if (!e.target.matches('.punto:focus-visible')) return;
    const n = pos.get(Number(e.target.dataset.id));
    const h = (v.w * H) / W;
    if (n.x < v.x || n.x > v.x + v.w || n.y < v.y || n.y > v.y + h) { Object.assign(v, { x: n.x - v.w / 2, y: n.y - h / 2 }); poner(); }
    if (!$('.elegido', svg)) fijar(deUno(n.id));
  });
  svg.addEventListener('focusout', (e) => { if (!svg.contains(e.relatedTarget) && !$('.elegido', svg)) fijar(null); });

  // ---------------------------------------------------------------- acercar y mover: cambia la ventana del dibujo
  const poner = () => {
    v.w = Math.min(W, Math.max(W / 8, v.w));
    const h = (v.w * H) / W;
    v.x = Math.min(W - v.w, Math.max(0, v.x));
    v.y = Math.min(H - h, Math.max(0, v.y));
    svg.setAttribute('viewBox', `${v.x} ${v.y} ${v.w} ${h}`);
    svg.classList.toggle('cerca', v.w < W * 0.98);
    luego();
  };
  const acercar = (f, px = 0.5, py = 0.5) => { const w = Math.min(W, Math.max(W / 8, v.w * f)); v.x += (v.w - w) * px; v.y += ((v.w - w) * H * py) / W; v.w = w; poner(); };
  svg.addEventListener('wheel', (e) => { if (!e.ctrlKey && !e.metaKey) return; e.preventDefault(); const r = svg.getBoundingClientRect(); acercar(e.deltaY > 0 ? 1.15 : 0.87, (e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height); }, { passive: false });
  let arrastre = null;
  svg.addEventListener('pointerdown', (e) => { arrastre = { x: e.clientX, y: e.clientY, vx: v.x, vy: v.y, movido: false }; });
  svg.addEventListener('pointermove', (e) => {
    if (!arrastre || !e.buttons) return;
    const k = v.w / svg.getBoundingClientRect().width;
    if (Math.hypot(e.clientX - arrastre.x, e.clientY - arrastre.y) > 4) arrastre.movido = true;
    if (arrastre.movido) { v.x = arrastre.vx - (e.clientX - arrastre.x) * k; v.y = arrastre.vy - (e.clientY - arrastre.y) * k; poner(); }
  });
  svg.addEventListener('click', (e) => {
    if (arrastre?.movido) return;
    // sin arrastrar también se mueve: pulsar cerca de un borde lleva hacia allí
    const r = svg.getBoundingClientRect();
    const [px, py] = [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height];
    if (v.w < W * 0.98 && e.detail && Math.max(Math.abs(px - 0.5), Math.abs(py - 0.5)) > 0.34) { v.x += (px - 0.5) * v.w; v.y += ((py - 0.5) * v.w * H) / W; poner(); }
    const c = e.target.closest('.punto');
    if (c) pulsar(Number(c.dataset.id)); else { puntos.forEach((x) => x.classList.remove('elegido')); fijar(null); op.alPulsar?.(null); }
  });
  rotular();
  new ResizeObserver(luego).observe(svg);
  return {
    acercar, pulsar,
    ajustar: () => { Object.assign(v, { x: 0, y: 0, w: W }); poner(); },
    grupo: (g) => fijar(g == null ? null : (x) => pos.get(x)?.grupo === g),
    vecinos: (id) => [...vecinos.get(id)].filter((x) => x !== id).map((x) => pos.get(x)),
    buscar: (q) => { const x = normal(q).trim(); fijar(x ? (id) => normal(`${pos.get(id).titulo} ${pos.get(id).cita}`).includes(x) : null); },
  };
}
/** Cada vista mueve su propio dibujo: con `de` se nombran sus acciones. */
export const controles = (de = 'red') => `<div class="controles-red"><button class="btn mini icono" data-accion="${de}-mas" aria-label="${t('Acercar')}">+</button><button class="btn mini icono" data-accion="${de}-menos" aria-label="${t('Alejar')}">−</button><button class="btn mini" data-accion="${de}-todo">${t('Ver todo')}</button></div>`;
