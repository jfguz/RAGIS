// RAGIS · el dibujo de un modelo de ecuaciones: cada factor o variable en su columna según de dónde le llegan las flechas, y
// debajo de cada factor, con qué se mide.
import { esc, t } from './base.js';

const p = (x) => x.toFixed(1);
const ALTO = 46; // de la caja de un factor o una variable
const PASO = 28; // entre los ítems de un factor
const BAJO = 14; // de la caja al primer ítem

/** Columna de cada nodo: una más que la del más lejano que le manda una flecha. */
function columnas(ids, caminos) {
  const c = Object.fromEntries(ids.map((k) => [k, 0]));
  for (let v = 0; v < ids.length; v += 1) caminos.forEach((f) => { if (c[f.a] <= c[f.de] && c[f.de] < ids.length - 1) c[f.a] = c[f.de] + 1; });
  const usadas = [...new Set(Object.values(c))].sort((a, b) => a - b);
  ids.forEach((k) => { c[k] = usadas.indexOf(c[k]); });
  return [c, usadas.length];
}

export function modelo({ factores, nodos, flechas }, W, { rotulo, marca }) {
  const nombre = Object.fromEntries(nodos.map((n) => [n.id, n.nombre]));
  const cargas = flechas.filter((f) => f.clase === 'carga');
  const caminos = flechas.filter((f) => f.clase === 'camino');
  const juntos = flechas.filter((f) => f.clase === 'junto');
  // los ítems van con su primer factor; lo demás (factores, variables sueltas, factores de factores) son nodos
  const items = {};
  const dueno = {};
  cargas.forEach((f) => { if (!factores.includes(f.a) && !(f.a in dueno) && !caminos.some((c) => c.de === f.a || c.a === f.a)) { dueno[f.a] = f.de; (items[f.de] ??= []).push(f); } });
  const sueltas = cargas.filter((f) => !items[f.de]?.includes(f));
  const nodo = nodos.filter((n) => !(n.id in dueno));
  const [col, n] = columnas(nodo.map((k) => k.id), [...caminos, ...sueltas]);
  const lado = juntos.some((f) => !(f.de in dueno) && !(f.a in dueno) && col[f.de] === col[f.a]) ? 46 : 4;
  const ancho = Math.max(W, n * 148 + (n - 1) * 84 + 2 * lado);
  const aw = Math.min(180, (ancho - 2 * lado - (n - 1) * 84) / n);
  const salto = n > 1 ? (ancho - 2 * lado - n * aw) / (n - 1) : 0;
  const alto = (id) => ALTO + (items[id] ? BAJO + items[id].length * PASO : 0);
  const porColumna = Array.from({ length: n }, (_, c) => nodo.filter((k) => col[k.id] === c));
  const AIRE = 34;
  const altos = porColumna.map((v) => v.reduce((s, k) => s + alto(k.id) + AIRE, -AIRE));
  const largos = caminos.filter((f) => Math.abs(col[f.a] - col[f.de]) > 1).length;
  const arriba = 8 + (largos ? 26 + 12 * largos : 0);
  const H = Math.max(...altos) + arriba + 12;
  const sitio = {}; // de cada caja: izquierda, arriba, ancho y alto
  porColumna.forEach((v, c) => {
    let y = arriba + (H - arriba - 12 - altos[c]) / 2;
    v.forEach((k) => {
      const x = n > 1 ? lado + c * (aw + salto) : (ancho - aw) / 2;
      sitio[k.id] = [x, y, aw, ALTO];
      (items[k.id] || []).forEach((f, i) => { sitio[f.a] = [x + 78, y + ALTO + BAJO + i * PASO, aw - 78, 22]; });
      y += alto(k.id) + AIRE;
    });
  });
  const punta = (x, y, g, clase) => { const q = (d) => `${p(x - 10 * Math.cos(g + d))},${p(y - 10 * Math.sin(g + d))}`; return `<polygon class="${clase}" points="${p(x)},${p(y)} ${q(0.42)} ${q(-0.42)}"/>`; };
  const cifra = (x, y, v) => `<rect class="fondo-rotulo" x="${p(x - v.length * 3.6 - 3)}" y="${p(y - 9)}" width="${p(v.length * 7.2 + 6)}" height="18" rx="4"/><text class="medio fuerte" x="${p(x)}" y="${p(y + 4)}">${esc(v)}</text>`;
  const floja = (f) => (f.firme ? '' : ' floja');
  let volada = 0;
  const camino = (f) => {
    const [a, b] = [sitio[f.de], sitio[f.a]];
    const dice = f.clase === 'carga' ? t('{a} se mide con {b}: {v}', { a: nombre[f.de], b: nombre[f.a], v: f.vale }) : t('{a} → {b}: {v}', { a: nombre[f.de], b: nombre[f.a], v: f.vale });
    const sig = f.firme ? '' : `. ${t('No se distingue de cero')}`;
    const atras = col[f.a] <= col[f.de];
    const [x1, y1] = [atras ? a[0] : a[0] + a[2], a[1] + a[3] / 2];
    const [x2, y2] = [atras ? b[0] + b[2] : b[0], b[1] + b[3] / 2];
    if (Math.abs(col[f.a] - col[f.de]) > 1) { // por encima de las columnas de en medio
      const y = arriba - 18 - 12 * volada;
      volada += 1;
      const [xa, xb] = [a[0] + a[2] / 2, b[0] + b[2] / 2];
      return marca(dice + sig, `<path class="linea${floja(f)}" d="M${p(xa)},${p(a[1])}C${p(xa)},${p(y - 14)} ${p(xa + 40)},${p(y)} ${p(xa + 70)},${p(y)}H${p(xb - 70)}C${p(xb - 40)},${p(y)} ${p(xb)},${p(y - 14)} ${p(xb)},${p(b[1] - 8)}"/>${punta(xb, b[1], Math.PI / 2, 'serie')}${cifra((xa + xb) / 2, y, f.vale)}`);
    }
    const g = Math.atan2(y2 - y1, x2 - x1);
    // el rótulo, más cerca de la llegada cuando varias flechas salen del mismo sitio
    return marca(dice + sig, `<line class="trazo${floja(f)}" x1="${p(x1)}" y1="${p(y1)}" x2="${p(x2 - 7 * Math.cos(g))}" y2="${p(y2 - 7 * Math.sin(g))}"/>${punta(x2, y2, g, 'serie')}${cifra(x1 + (x2 - x1) * 0.45, y1 + (y2 - y1) * 0.45, f.vale)}`);
  };
  const junto = (f) => {
    const [a, b] = [sitio[f.de], sitio[f.a]];
    const dice = `${t('{a} y {b} van juntas: {v}', { a: nombre[f.de], b: nombre[f.a], v: f.vale })}${f.firme ? '' : `. ${t('No se distingue de cero')}`}`;
    const [ya, yb] = [a[1] + a[3] / 2, b[1] + b[3] / 2];
    if (Math.abs(a[0] - b[0]) < 1) { // en la misma columna: una curva por fuera
      const der = f.de in dueno || col[f.de] === n - 1;
      const x = der ? a[0] + a[2] : a[0];
      const s = (der ? 1 : -1) * Math.min(38, 14 + Math.abs(yb - ya) / 8);
      return marca(dice, `<path class="linea curva${floja(f)}" d="M${p(x)},${p(ya)}C${p(x + s)},${p(ya)} ${p(x + s)},${p(yb)} ${p(x)},${p(yb)}"/>${cifra(x + s * 0.75, (ya + yb) / 2, f.vale)}`);
    }
    const [i, d] = a[0] < b[0] ? [a, b] : [b, a];
    const [x1, y1, x2, y2] = [i[0] + i[2], i[1] + i[3] / 2, d[0], d[1] + d[3] / 2];
    return marca(dice, `<line class="trazo curva${floja(f)}" x1="${p(x1)}" y1="${p(y1)}" x2="${p(x2)}" y2="${p(y2)}"/>${cifra((x1 + x2) / 2, (y1 + y2) / 2, f.vale)}`);
  };
  const cajas = nodo.map((k) => {
    const [x, y, w, h] = sitio[k.id];
    const f = factores.includes(k.id);
    const texto = rotulo(k.nombre, x + w / 2, y + h / 2 - (k.r2 ? 6 : 0), (w - 14) / 7, 'medio', k.r2 ? 1 : 2);
    return `<rect class="caja-camino${f ? ' factor' : ''}" x="${p(x)}" y="${p(y)}" width="${p(w)}" height="${h}" rx="${f ? h / 2 : 4}"/>${texto}${k.r2 ? `<text class="medio" x="${p(x + w / 2)}" y="${p(y + h - 9)}">R² = ${esc(k.r2)}</text>` : ''}
      ${(items[k.id] || []).map((c) => { const [ix, iy, iw, ih] = sitio[c.a]; const m = iy + ih / 2; return marca(t('{a} se mide con {b}: {v}', { a: k.nombre, b: nombre[c.a], v: c.vale }), `<path class="linea fina" d="M${p(x + 22)},${p(y + h)}V${p(m)}H${p(ix - 7)}"/>${punta(ix, m, 0, 'serie')}<rect class="caja-camino" x="${p(ix)}" y="${p(iy)}" width="${p(iw)}" height="${ih}" rx="3"/>${rotulo(nombre[c.a], ix + iw / 2, m, (iw - 8) / 6.6, 'medio', 1)}${cifra(x + 46, m, c.vale)}`); }).join('')}`;
  }).join('');
  return [H, `${juntos.map(junto).join('')}${cajas}${[...sueltas, ...caminos].map(camino).join('')}`, ancho];
}
