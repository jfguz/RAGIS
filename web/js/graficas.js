// RAGIS · gráficas de los análisis, en SVG y sin bibliotecas. Los colores van por clases (`datos.css`) para que valgan en
// claro y en oscuro; al guardar la figura se escriben los de verdad dentro del archivo.
import { $, $$, avisar, descargarTexto, esc, ico, IDIOMA, menu, t, tn } from './base.js';
import { modelo } from './diagrama.js';
import { unaParada } from './teclado.js';

/** Con coma en español y punto en inglés, como las tablas de resultados, y sin ceros de relleno. */
export const cifra = (x, d = 2) => Number(x).toLocaleString(IDIOMA === 'en' ? 'en-US' : 'es', { useGrouping: false, maximumFractionDigits: Math.abs(x) >= 1000 ? 0 : d }).replace(/^-0$/, '0');
const p = (x) => x.toFixed(1);
/** Cortes redondos entre dos valores. */
export function cortes(a, b, n = 5) {
  if (!(b > a)) return [a];
  const bruto = (b - a) / n;
  const base = 10 ** Math.floor(Math.log10(bruto));
  const paso = [1, 2, 2.5, 5, 10].map((k) => k * base).find((k) => k >= bruto * 0.999);
  const v = [];
  for (let x = Math.ceil(a / paso - 1e-9) * paso; x <= b + paso * 1e-9; x += paso) v.push(Math.abs(x) < paso / 1e6 ? 0 : Number(x.toPrecision(12)));
  return v;
}
/** Texto partido en líneas de `n` letras como mucho. */
function partir(s, n, lineas = 2) {
  const v = [''];
  for (const x of String(s).split(/\s+/)) { if (!v.at(-1)) v[v.length - 1] = x; else if (`${v.at(-1)} ${x}`.length <= n) v[v.length - 1] += ` ${x}`; else v.push(x); }
  const r = v.slice(0, lineas).map((x) => (x.length > n ? `${x.slice(0, n - 1)}…` : x));
  if (v.length > lineas && !r.at(-1).endsWith('…')) r[r.length - 1] = `${r.at(-1).slice(0, n - 1)}…`;
  return r;
}
const rotulo = (s, x, y, n, clase = 'fin', lineas = 2) => { const l = partir(s, n, lineas); return `<text class="${clase}" x="${p(x)}" y="${p(y - (l.length - 1) * 7 + 4)}">${l.map((k, i) => `<tspan x="${p(x)}" dy="${i ? 14 : 0}">${esc(k)}</tspan>`).join('')}</text>`; };
const marca = (dice, dentro) => `<g class="marca-dato" tabindex="0" role="img" aria-label="${esc(dice)}" data-dice="${esc(dice)}">${dentro}</g>`;

const dibujos = {
  histograma({ cuentas, bordes }, W) {
    const [H, izq, base] = [230, 44, 196];
    const max = Math.max(...cuentas);
    const paso = (W - izq - 12) / cuentas.length;
    const y = (n) => base - (n / (max || 1)) * (base - 16);
    const x = (v) => izq + ((v - bordes[0]) / (bordes.at(-1) - bordes[0])) * (W - izq - 12);
    return [H, `${cortes(0, max, 4).filter(Number.isInteger).map((k) => `<line class="reja" x1="${izq}" x2="${W - 12}" y1="${p(y(k))}" y2="${p(y(k))}"/><text class="fin" x="${izq - 8}" y="${p(y(k) + 4)}">${cifra(k)}</text>`).join('')}
      ${cuentas.map((n, i) => (n ? marca(t('De {a} a {b}: {n} casos', { a: cifra(bordes[i]), b: cifra(bordes[i + 1]), n }), `<rect class="blanco" x="${p(izq + i * paso)}" y="16" width="${p(paso)}" height="${base - 16}"/><path class="serie" d="${columna(izq + i * paso + 1, y(n), paso - 2, base)}"/>`) : '')).join('')}
      <line class="eje" x1="${izq}" x2="${W - 12}" y1="${base}" y2="${base}"/>${cortes(bordes[0], bordes.at(-1), Math.min(8, W / 80)).map((k) => `<text class="medio" x="${p(x(k))}" y="${base + 18}">${cifra(k)}</text>`).join('')}`];
  },
  barras({ nombres, valores }, W) {
    const izq = Math.min(W * 0.4, 210);
    const max = Math.max(...valores, 1);
    const alto = 32;
    return [nombres.length * alto + 12, nombres.map((n, i) => {
      const y = 6 + i * alto;
      const largo = (valores[i] / max) * (W - izq - 60);
      return rotulo(n, izq - 10, y + alto / 2, izq / 7.2) + marca(`${n}: ${cifra(valores[i])}`, `<rect class="blanco" x="${izq}" y="${y}" width="${p(W - izq)}" height="${alto}"/><path class="serie" d="${barra(izq, y + 7, Math.max(largo, 1), alto - 14)}"/><text x="${p(izq + largo + 8)}" y="${y + alto / 2 + 4}">${cifra(valores[i])}</text>`);
    }).join('') + `<line class="eje" x1="${izq}" x2="${izq}" y1="2" y2="${nombres.length * alto + 10}"/>`];
  },
  intervalos({ nombres, valores, bajo, alto, referencia, log }, W) {
    const izq = Math.min(W * 0.42, 240);
    const f = log ? Math.log : (x) => x;
    let [a, b] = [Math.min(...bajo.map(f), ...(referencia != null ? [f(referencia)] : [])), Math.max(...alto.map(f), ...(referencia != null ? [f(referencia)] : []))];
    const aire = (b - a || 1) * 0.06;
    [a, b] = [a - aire, b + aire];
    const x = (v) => izq + ((f(v) - a) / (b - a)) * (W - izq - 16);
    const [fila, lineas] = W < 420 ? [50, 3] : [38, 2];
    const base = nombres.length * fila + 10;
    const marcas = log ? [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100].filter((k) => f(k) >= a && f(k) <= b).filter((k, i, v) => v.length <= W / 90 || [0.01, 0.1, 1, 10, 100].includes(k)) : cortes(a, b, Math.max(2, Math.min(7, (W - izq) / 80)));
    return [base + 26, `${marcas.map((k) => `<line class="reja" x1="${p(x(k))}" x2="${p(x(k))}" y1="4" y2="${base}"/><text class="medio" x="${p(x(k))}" y="${base + 18}">${cifra(k)}</text>`).join('')}
      ${referencia != null ? `<line class="referencia" x1="${p(x(referencia))}" x2="${p(x(referencia))}" y1="4" y2="${base}"/>` : ''}
      ${nombres.map((n, i) => { const y = 6 + i * fila + fila / 2; return rotulo(n, izq - 12, y, izq / 7.2, 'fin', lineas) + marca(t('{n}: {v}, intervalo de {a} a {b}', { n, v: cifra(valores[i]), a: cifra(bajo[i]), b: cifra(alto[i]) }), `<rect class="blanco" x="${izq}" y="${y - fila / 2}" width="${p(W - izq)}" height="${fila}"/><line class="trazo" x1="${p(x(bajo[i]))}" x2="${p(x(alto[i]))}" y1="${y}" y2="${y}"/><circle class="serie anillo" cx="${p(x(valores[i]))}" cy="${y}" r="5.5"/>`); }).join('')}`];
  },
  dispersion({ x: xs, y: ys, pendiente, corte, ejes }, W) {
    const [H, izq, base] = [Math.min(380, W * 0.7), 54, Math.min(380, W * 0.7) - 46];
    const rango = (v) => { const [a, b] = [Math.min(...v), Math.max(...v)]; const s = (b - a || 1) * 0.05; return [a - s, b + s]; };
    const [[xa, xb], [ya, yb]] = [rango(xs), rango(ys)];
    const X = (v) => izq + ((v - xa) / (xb - xa)) * (W - izq - 14);
    const Y = (v) => base - ((v - ya) / (yb - ya)) * (base - 10);
    // la recta, cortada por el marco
    const recta = [[xa, corte + pendiente * xa], [xb, corte + pendiente * xb]].map(([a, b]) => { const y = Math.max(ya, Math.min(yb, b)); return [pendiente && y !== b ? (y - corte) / pendiente : a, y]; });
    return [H, `${cortes(ya, yb, 5).map((k) => `<line class="reja" x1="${izq}" x2="${W - 14}" y1="${p(Y(k))}" y2="${p(Y(k))}"/><text class="fin" x="${izq - 8}" y="${p(Y(k) + 4)}">${cifra(k)}</text>`).join('')}
      <line class="eje" x1="${izq}" x2="${W - 14}" y1="${p(base)}" y2="${p(base)}"/>${cortes(xa, xb, Math.min(8, W / 80)).map((k) => `<text class="medio" x="${p(X(k))}" y="${p(base + 18)}">${cifra(k)}</text>`).join('')}
      ${xs.map((v, i) => `<circle class="punto${xs.length > 150 ? ' muchos' : ''}" cx="${p(X(v))}" cy="${p(Y(ys[i]))}" r="4" data-dice="${esc(`${ejes[0]}: ${cifra(v)} · ${ejes[1]}: ${cifra(ys[i])}`)}"/>`).join('')}
      <line class="recta" x1="${p(X(recta[0][0]))}" y1="${p(Y(recta[0][1]))}" x2="${p(X(recta[1][0]))}" y2="${p(Y(recta[1][1]))}"/>
      ${rotulo(ejes[0], (izq + W) / 2, H - 8, W / 7, 'medio nombre-eje')}<text class="medio nombre-eje" transform="translate(13 ${p(base / 2)}) rotate(-90)">${esc(partir(ejes[1], base / 7, 1)[0])}</text>`];
  },
  calor({ nombres, valores }, W) {
    const izq = Math.min(W * 0.34, 190);
    const lado = Math.min(64, (W - izq - 4) / nombres.length);
    const cabe = lado >= 34;
    return [nombres.length * lado + 30, nombres.map((n, i) => rotulo(`${i + 1}. ${n}`, izq - 8, 26 + (i + 0.5) * lado, izq / 7.2) + `<text class="medio" x="${p(izq + (i + 0.5) * lado)}" y="16">${i + 1}</text>`
      + valores[i].slice(0, i + 1).map((v, j) => { const paso = Math.round(v * 5); return i === j ? `<rect class="diagonal" x="${p(izq + j * lado + 1)}" y="${p(26 + i * lado + 1)}" width="${p(lado - 2)}" height="${p(lado - 2)}" rx="4"/>` : marca(`${nombres[j]} · ${n}: ${cifra(v)}`, `<rect class="polo ${paso < 0 ? 'menos' : 'mas'}${Math.abs(paso)}" x="${p(izq + j * lado + 1)}" y="${p(26 + i * lado + 1)}" width="${p(lado - 2)}" height="${p(lado - 2)}" rx="4"/>${cabe ? `<text class="medio${Math.abs(paso) > 3 ? ' sobre' : ''}" x="${p(izq + (j + 0.5) * lado)}" y="${p(26 + (i + 0.5) * lado + 4)}">${cifra(v).replace(/^(-?)0\./, '$1.')}</text>` : ''}`); }).join('')).join('')];
  },
  lineas({ x: xs, series, referencia }, W) {
    const [H, izq, base] = [260, 48, 222];
    const n = series[0].valores.length;
    const ejeX = xs || series[0].valores.map((_, i) => i + 1);
    const todo = series.flatMap((k) => k.valores);
    const [a, b] = [Math.min(0, ...todo), Math.max(...todo, referencia ?? 0) * 1.03];
    const der = series.length > 1 ? 14 : 14;
    const X = (v) => izq + ((v - ejeX[0]) / (ejeX.at(-1) - ejeX[0] || 1)) * (W - izq - der);
    const Y = (v) => base - ((v - a) / (b - a)) * (base - 12);
    const linea = (k, i) => `<polyline class="linea s${i}" points="${k.valores.map((v, j) => `${p(X(ejeX[j]))},${p(Y(v))}`).join(' ')}"/>${n <= 20 ? k.valores.map((v, j) => `<circle class="punta s${i}" cx="${p(X(ejeX[j]))}" cy="${p(Y(v))}" r="4"/>`).join('') : ''}`;
    const ancho = (W - izq - der) / n;
    return [H, `${cortes(a, b, 5).map((k) => `<line class="reja" x1="${izq}" x2="${W - der}" y1="${p(Y(k))}" y2="${p(Y(k))}"/><text class="fin" x="${izq - 8}" y="${p(Y(k) + 4)}">${cifra(k)}</text>`).join('')}
      <line class="eje" x1="${izq}" x2="${W - der}" y1="${base}" y2="${base}"/>${(n <= 12 ? ejeX : cortes(ejeX[0], ejeX.at(-1), Math.min(8, W / 80))).map((k) => `<text class="medio" x="${p(X(k))}" y="${base + 18}">${cifra(k)}</text>`).join('')}
      ${referencia != null ? `<line class="referencia" x1="${izq}" x2="${W - der}" y1="${p(Y(referencia))}" y2="${p(Y(referencia))}"/><text class="fin" x="${W - der}" y="${p(Y(referencia) - 6)}">${cifra(referencia)}</text>` : ''}
      ${series.map(linea).reverse().join('')}
      ${ejeX.map((v, j) => marca(`${cifra(v)} → ${series.map((k) => `${series.length > 1 ? `${k.nombre}: ` : ''}${cifra(k.valores[j])}`).join(' · ')}`, `<rect class="blanco" x="${p(X(v) - ancho / 2)}" y="10" width="${p(ancho)}" height="${base - 10}"/>`)).join('')}`];
  },
  // cada serie, con su color, su trazo y su forma; la leyenda va dentro para que siga ahí al guardar la figura
  rectas({ x: xs, rotulos, series, banda, referencia, cortes: marcas = [], ejes }, W) {
    const [izq, base, der] = [62, 236, 16];
    const claves = [...series.map((k, i) => [i, k.nombre]), ...(banda ? [['banda', banda.nombre]] : [])];
    const H = base + 56 + claves.length * 20;
    const todo = [...series.flatMap((k) => k.valores), ...(banda ? [...banda.bajo, ...banda.alto] : []), ...(referencia != null ? [referencia] : [])];
    const aire = (Math.max(...todo) - Math.min(...todo) || 1) * 0.06;
    const [a, b] = [Math.min(...todo) - aire, Math.max(...todo) + aire];
    const hueco = rotulos ? 0.5 : 0.04;
    const ancho = (W - izq - der) / (xs.length - 1 + 2 * hueco);
    const largo = xs.at(-1) - xs[0] || 1;
    const X = (v) => izq + ancho * hueco + ((v - xs[0]) / largo) * ancho * (xs.length - 1);
    const Y = (v) => base - ((v - a) / (b - a)) * (base - 12);
    const puntos = (v) => v.map((k, j) => `${p(X(xs[j]))},${p(Y(k))}`);
    const serie = (k, i) => `<polyline class="linea t${i % 6}" points="${puntos(k.valores).join(' ')}"/>${xs.length <= 8 ? k.valores.map((v, j) => forma(i, X(xs[j]), Y(v))).join('') : ''}`;
    const dice = (j) => `${rotulos ? rotulos[j] : `${ejes[0]} ${cifra(xs[j])}`} → ${series.map((k) => `${k.nombre}: ${cifra(k.valores[j], 3)}`).join(' · ')}${banda ? ` · ${banda.nombre}: ${t('de {a} a {b}', { a: cifra(banda.bajo[j], 3), b: cifra(banda.alto[j], 3) })}` : ''}`;
    return [H, `${cortes(a, b, 5).map((k) => `<line class="reja" x1="${izq}" x2="${W - der}" y1="${p(Y(k))}" y2="${p(Y(k))}"/><text class="fin" x="${izq - 8}" y="${p(Y(k) + 4)}">${cifra(k, 3)}</text>`).join('')}
      <line class="eje" x1="${izq}" x2="${W - der}" y1="${base}" y2="${base}"/>${rotulos ? rotulos.map((n, j) => `<text class="medio" x="${p(X(xs[j]))}" y="${base + 18}">${esc(partir(n, ancho / 7, 1)[0])}</text>`).join('') : cortes(xs[0], xs.at(-1), Math.min(8, W / 80)).map((k) => `<text class="medio" x="${p(X(k))}" y="${base + 18}">${cifra(k)}</text>`).join('')}
      ${banda ? `<polygon class="banda" points="${[...puntos(banda.bajo), ...puntos(banda.alto).reverse()].join(' ')}"/><polyline class="linea borde-banda" points="${puntos(banda.bajo).join(' ')}"/><polyline class="linea borde-banda" points="${puntos(banda.alto).join(' ')}"/>` : ''}
      ${referencia != null ? `<line class="referencia" x1="${izq}" x2="${W - der}" y1="${p(Y(referencia))}" y2="${p(Y(referencia))}"/>` : ''}
      ${marcas.map((k) => `<line class="referencia" x1="${p(X(k))}" x2="${p(X(k))}" y1="12" y2="${base}"/><text class="${X(k) > W - 80 ? 'fin' : ''}" x="${p(X(k) + (X(k) > W - 80 ? -5 : 5))}" y="20">${cifra(k)}</text>`).join('')}
      ${series.map(serie).reverse().join('')}
      ${xs.map((v, j) => marca(dice(j), `<rect class="blanco" x="${p(X(v) - ancho / 2)}" y="10" width="${p(ancho)}" height="${base - 10}"/>`)).join('')}
      ${rotulo(ejes[0], (izq + W) / 2, base + 38, W / 7, 'medio nombre-eje', 1)}<text class="medio nombre-eje" transform="translate(13 ${p(base / 2)}) rotate(-90)">${esc(partir(ejes[1], base / 7, 1)[0])}</text>
      ${claves.map(([i, n], j) => { const y = base + 60 + j * 20; return i === 'banda' ? `<rect class="banda" x="${izq}" y="${y - 6}" width="34" height="12"/><line class="linea borde-banda" x1="${izq}" x2="${izq + 34}" y1="${y - 6}" y2="${y - 6}"/><text x="${izq + 44}" y="${y + 4}">${esc(n)}</text>` : `<line class="linea t${i % 6}" x1="${izq}" x2="${izq + 34}" y1="${y}" y2="${y}"/>${xs.length <= 8 ? forma(i, izq + 17, y) : ''}<text x="${izq + 44}" y="${y + 4}">${esc(partir(n, (W - izq - 50) / 6.6, 1)[0])}</text>`; }).join('')}`];
  },
  modelo: (g, W) => modelo(g, W, { rotulo, marca }),
  caminos({ x, m, y, a, b, c, ab }, W) {
    const [aw, H] = [Math.min(170, W * 0.3), 230];
    const caja = (n, cx, cy) => `<rect class="caja-camino" x="${p(cx - aw / 2)}" y="${cy - 24}" width="${p(aw)}" height="48" rx="10"/>${rotulo(n, cx, cy, aw / 7.4, 'medio')}`;
    const [xi, xd, xm] = [aw / 2 + 2, W - aw / 2 - 2, W / 2];
    const flecha = (x1, y1, x2, y2) => { const g = Math.atan2(y2 - y1, x2 - x1); const q = (d) => `${p(x2 - 11 * Math.cos(g + d))},${p(y2 - 11 * Math.sin(g + d))}`; return `<line class="trazo" x1="${p(x1)}" y1="${p(y1)}" x2="${p(x2 - 7 * Math.cos(g))}" y2="${p(y2 - 7 * Math.sin(g))}"/><polygon class="serie" points="${p(x2)},${p(y2)} ${q(0.42)} ${q(-0.42)}"/>`; };
    return [H, `${flecha(xi, 134, xm - aw / 2 + 12, 58)}${flecha(xm + aw / 2 - 12, 58, xd, 134)}${flecha(xi + aw / 2, 160, xd - aw / 2, 160)}
      ${caja(x, xi, 160)}${caja(m, xm, 32)}${caja(y, xd, 160)}
      <text class="fin fuerte" x="${p((xi + xm - aw / 2) / 2 + 2)}" y="88">a = ${a}</text><text class="fuerte" x="${p((xd + xm + aw / 2) / 2 - 2)}" y="88">b = ${b}</text><text class="medio fuerte" x="${p(xm)}" y="150">c′ = ${c}</text><text class="medio fuerte" x="${p(xm)}" y="216">a × b = ${esc(ab)}</text>`];
  },
};
/** Círculo, cuadrado, triángulo, rombo, triángulo hacia abajo y cruz: seis series se distinguen también en blanco y negro. */
const FORMAS = ['M-5,0a5,5 0 1,0 10,0a5,5 0 1,0 -10,0Z', 'M-4.5,-4.5H4.5V4.5H-4.5Z', 'M0,-6L5.5,4.5H-5.5Z', 'M0,-6L6,0L0,6L-6,0Z', 'M0,6L5.5,-4.5H-5.5Z', 'M-2,-6H2V-2H6V2H2V6H-2V2H-6V-2H-2Z'];
const forma = (i, x, y) => `<path class="punta t${i % 6}" transform="translate(${p(x)} ${p(y)})" d="${FORMAS[i % 6]}"/>`;
const columna = (x, y, w, base) => { const r = Math.min(4, w / 2, base - y); return `M${p(x)},${base}V${p(y + r)}Q${p(x)},${p(y)} ${p(x + r)},${p(y)}H${p(x + w - r)}Q${p(x + w)},${p(y)} ${p(x + w)},${p(y + r)}V${base}Z`; };
const barra = (x, y, w, h) => { const r = Math.min(4, w, h / 2); return `M${p(x)},${p(y)}H${p(x + w - r)}Q${p(x + w)},${p(y)} ${p(x + w)},${p(y + r)}V${p(y + h - r)}Q${p(x + w)},${p(y + h)} ${p(x + w - r)},${p(y + h)}H${p(x)}Z`; };

/** La figura, vacía: `montar` la dibuja al ancho que haya y la rehace si cambia. */
export const hueco = (g, i) => `<figure class="grafica" data-grafica="${i}"><figcaption><span>${esc(g.titulo || '')}</span>${menu(`${ico('bajar')}<span class="oculto-visual">${t('Guardar la gráfica')}: ${esc(g.titulo || '')}</span>`, `<button class="opcion" data-guardar="svg"><span>SVG<small>${t('Para imprimir a cualquier tamaño')}</small></span></button><button class="opcion" data-guardar="png"><span>PNG<small>${t('Para pegar en un documento')}</small></span></button>`, 'btn icono sin-borde', 'derecha')}</figcaption><div class="lienzo-grafica"></div>
  ${g.series?.length > 1 && g.tipo !== 'rectas' ? `<p class="leyenda-grafica">${g.series.map((k, j) => `<span class="clave s${j}">${esc(k.nombre)}</span>`).join('')}</p>` : ''}</figure>`;

/** Lo que se ve de un vistazo y no está en ninguna marca que se pueda recorrer: la nube de puntos. */
function enPalabras(g) {
  if (g.tipo !== 'dispersion') return '';
  const de = (v, n) => t('{n}: de {a} a {b}', { n, a: cifra(Math.min(...v)), b: cifra(Math.max(...v)) });
  return `${tn(g.x.length, 'punto', 'puntos')}. ${de(g.x, g.ejes[0])}. ${de(g.y, g.ejes[1])}. ${t('La recta sube {p} por cada unidad.', { p: cifra(g.pendiente, 3) })}`;
}
export function montar(raiz, graficos) {
  const mira = new ResizeObserver((v) => v.forEach(({ target }) => pintar(target)));
  const pintar = (caja) => {
    const g = graficos[caja.closest('figure').dataset.grafica];
    const W = Math.round(Math.min(760, caja.clientWidth));
    if (!W || caja.dataset.ancho === String(W) || !dibujos[g.tipo]) return;
    caja.dataset.ancho = W;
    // un modelo con muchas columnas no cabe en un móvil: se dibuja a su ancho y se desplaza
    const [H, dentro, A = W] = dibujos[g.tipo](g, W);
    caja.innerHTML = `<svg class="dibujo${A > W ? ' ancho' : ''}" viewBox="0 0 ${Math.round(A)} ${Math.round(H)}" width="${Math.round(A)}" height="${Math.round(H)}" role="group" aria-label="${esc([g.titulo, enPalabras(g)].filter(Boolean).join('. ') || t('Gráfica'))}">${dentro}</svg>`;
    if ($('.marca-dato', caja)) unaParada(caja, '.marca-dato');
  };
  $$('.lienzo-grafica', raiz).forEach((c) => { pintar(c); mira.observe(c); });
  const f = (ev) => {
    const m = ev.target.closest?.('[data-dice]');
    let d = $('#dice-grafica');
    if (!m) { d?.remove(); return; }
    if (!d) { d = Object.assign(document.createElement('div'), { id: 'dice-grafica', role: 'status' }); document.body.append(d); }
    d.textContent = m.dataset.dice;
    const r = m.getBoundingClientRect();
    const [x, y] = ev.type === 'focusin' ? [r.left + r.width / 2, r.top] : [ev.clientX, ev.clientY];
    d.style.left = `${Math.max(8, Math.min(innerWidth - d.offsetWidth - 8, x - d.offsetWidth / 2))}px`;
    d.style.top = `${Math.max(8, y - d.offsetHeight - 14)}px`;
  };
  ['pointermove', 'pointerdown', 'focusin'].forEach((e) => raiz.addEventListener(e, f));
  const quitar = () => $('#dice-grafica')?.remove();
  raiz.addEventListener('pointerleave', quitar);
  raiz.addEventListener('focusout', quitar);
  raiz.addEventListener('click', (ev) => { const b = ev.target.closest('[data-guardar]'); if (b) guardar(b.closest('figure'), b.dataset.guardar).catch((e) => avisar(e.message, 'error')); });
}

const ESTILOS = ['fill', 'stroke', 'stroke-width', 'stroke-dasharray', 'stroke-linecap', 'stroke-linejoin', 'opacity', 'fill-opacity', 'font-size', 'font-weight', 'text-anchor'];
/** `oklab(…)` → `#rrggbb`: los programas de dibujo no entienden los colores nuevos de CSS. */
const punto = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
function aHex(x) {
  if (x === 'none') return x;
  punto.clearRect(0, 0, 1, 1);
  punto.fillStyle = x;
  punto.fillRect(0, 0, 1, 1);
  return `#${[...punto.getImageData(0, 0, 1, 1).data].slice(0, 3).map((k) => k.toString(16).padStart(2, '0')).join('')}`;
}
/** El SVG con sus colores escritos dentro, sobre fondo blanco y en claro, que es como se imprime. */
async function guardar(figura, formato) {
  const raiz = document.documentElement;
  const antes = raiz.dataset.tema;
  raiz.dataset.tema = 'claro';
  const de = $('svg.dibujo', figura);
  const a = de.cloneNode(true);
  const [v, w] = [[de, ...$$('*', de)], [a, ...$$('*', a)]];
  v.forEach((e, i) => { const c = getComputedStyle(e); ESTILOS.forEach((k) => { const x = c.getPropertyValue(k); if (x) w[i].setAttribute(k, /^(fill|stroke)$/.test(k) ? aHex(x) : x); }); });
  // lo que dice cada marca pasa a la descripción: en el archivo no hay por dónde recorrerlas
  const nombre = $('figcaption > span', figura).textContent.trim() || t('Figura');
  const marcas = $$('.marca-dato', de).map((e) => e.dataset.dice);
  const dice = [de.getAttribute('aria-label').replace(nombre, '').replace(/^[.\s]+/, ''), ...(marcas.length ? marcas : $$('text', de).filter(() => !$('.punto', de)).map((e) => e.textContent))].filter(Boolean).join('; ');
  $$('.blanco', a).forEach((e) => e.remove()); // solo sirven para señalar con el ratón
  [a, ...$$('*', a)].forEach((e) => ['class', 'tabindex', 'data-dice', 'role', 'aria-label'].forEach((k) => e.removeAttribute(k)));
  if (antes) raiz.dataset.tema = antes; else delete raiz.dataset.tema;
  a.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
  a.setAttribute('font-family', 'Helvetica, Arial, sans-serif');
  a.setAttribute('role', 'img');
  a.insertAdjacentHTML('afterbegin', `<title>${esc(nombre)}</title><desc>${esc(dice)}</desc><rect width="100%" height="100%" fill="#ffffff"/>`);
  const texto = new XMLSerializer().serializeToString(a);
  const archivo = nombre.replace(/[^\p{L}\p{N}]+/gu, '_').slice(0, 60);
  if (formato === 'svg') { descargarTexto(`${archivo}.svg`, texto, 'image/svg+xml'); return; }
  const img = new Image();
  await new Promise((si, no) => { img.onload = si; img.onerror = () => no(new Error(t('No se pudo crear la imagen.'))); img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(texto)}`; });
  const lienzo = Object.assign(document.createElement('canvas'), { width: a.getAttribute('width') * 3, height: a.getAttribute('height') * 3 });
  lienzo.getContext('2d').drawImage(img, 0, 0, lienzo.width, lienzo.height);
  descargarTexto(`${archivo}.png`, await new Promise((si) => { lienzo.toBlob(si, 'image/png'); }), 'image/png');
}
