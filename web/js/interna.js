// RAGIS · lo que un artículo dice de dos maneras: las dos frases, con sus páginas, para que decida quien lo lee.
import { entero, esc, ico, num, pct, t } from './base.js';

const DOS = { edad: 'La edad media', desviacion: 'La desviación de la edad', rango: 'Las edades', mujeres: 'El porcentaje de mujeres', hombres: 'El porcentaje de hombres' };
const que = (x) => {
  const [a, b] = x.valores.map(esc);
  const n = entero(x.n);
  if (x.clase === 'suma') return t('{a} y {b} suman {c}, y son {n} personas.', { a, b, c: entero(x.sale), n });
  if (x.clase === 'reparto' || x.clase === 'base') return t('{a} de {n} es el {c}, y aquí pone {b}.', { a: entero(a), n, c: pct(num(parseFloat(x.sale), 1)), b });
  return `${t(DOS[x.clase])}: ${x.n ? t('{a} y {b}, y las dos de {n} personas.', { a, b, n }) : t('{a} y {b}. La primera no vuelve a salir en el texto.', { a, b })}`;
};
/** La media y su desviación suelen chocar en las mismas dos frases: las frases, una vez. */
const juntas = (v) => v.reduce((r, x) => {
  const ya = r.find((y) => y[0].lados.length === x.lados.length && y[0].lados.every((l, i) => l.frase === x.lados[i].frase));
  if (ya) ya.push(x); else r.push([x]);
  return r;
}, []);
const lado = (l) => `<li>«${esc(l.frase)}» ${l.pagina ? `<button class="btn mini" data-accion="doc-cifra" data-p="${l.pagina}" data-t="${esc(l.texto)}">${t('p.')} ${l.pagina}</button>` : ''}</li>`;

/** El aviso entero, o nada si no hay. */
export const seContradice = (v) => (v?.length ? `<section class="aviso-caja contradice" aria-labelledby="contradice-titulo">${ico('alerta')}<div class="crece"><h3 id="contradice-titulo" class="sin-margen">${t('Este artículo no coincide consigo mismo')}</h3>
  ${juntas(v).map((xs) => `${xs.map((x) => `<p><strong>${que(x)}</strong></p>`).join('')}<ul>${xs[0].lados.map(lado).join('')}</ul>`).join('')}
  <p class="pequeno">${t('Míralo antes de citar esa cifra. RAGIS solo compara números, sin ningún modelo, y calla si no está claro que hablen de las mismas personas.')}</p></div></section>` : '');
