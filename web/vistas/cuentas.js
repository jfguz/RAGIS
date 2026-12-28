// RAGIS · Las cuentas de un texto, vueltas a hacer: valores p, porcentajes y medias que no cuadran, y lo que declara un artículo.
// La usan la ficha de un documento y los informes de «Verificar».
import { esc, ico, t, tn } from '../js/base.js';

const ESTADOS = {
  cambia: ['error', 'Cambia la conclusión', 'El texto lo da por significativo y al calcularlo no lo es, o al revés.'],
  no_cuadra: ['aviso', 'No cuadra', ''],
  una_cola: ['aviso', 'Solo cuadra con una cola', 'Si la prueba era de una sola cola, el texto debería decirlo.'],
  cero: ['info', 'Mejor «p < .001»', 'Un valor p nunca es exactamente cero: es lo que escribe SPSS al redondear.'],
};
const RAZON = {
  p: 'Con ese estadístico y esos grados de libertad sale {x}.',
  z: 'Con ese estadístico sale {x}.',
  porcentaje: 'Con esas cantidades sale {x}.',
  intervalo: 'La estimación tiene que caer dentro de su intervalo, y {x} queda fuera.',
  p_intervalo: 'Con ese intervalo del 95 % sale {x}.',
  coeficiente: 'Con ese error típico sale {x}, o algo más si hay pocos casos.',
  r2: 'Con esa F y esos grados de libertad, R² es {x}. Si la F es la del cambio o es robusta, no hagas caso.',
  media: 'Si las respuestas eran números enteros, esa media no es posible con esa cantidad de personas: la más cercana es {x}. Si la escala promedia varios ítems, no hagas caso de este aviso.',
};
const orden = Object.keys(ESTADOS);
const razon = (c) => t(RAZON[c.clase] || RAZON.p, { x: c.sale });

/** `boton(c)`: lo que se pone detrás de cada cuenta, como «ver en la página». */
export function cuentas(lista, boton = () => '') {
  if (!lista?.length) return '';
  const mal = lista.filter((c) => c.estado !== 'ok').sort((a, b) => orden.indexOf(a.estado) - orden.indexOf(b.estado));
  return `<section class="panel cuentas"><h3>${ico('balanza')} ${t('Las cuentas')}</h3>
    <p class="pequeno">${mal.length ? t('Volví a calcular {n}: {m} no salen como están escritos.', { n: tn(lista.length, 'resultado', 'resultados'), m: mal.length }) : t('Volví a calcular {n} y todos salen como están escritos.', { n: tn(lista.length, 'resultado', 'resultados') })}</p>
    ${mal.length ? lasQueNo(mal, boton) : ''}</section>`;
}
export const peor = (lista) => ESTADOS[orden.find((k) => lista.some((c) => c.estado === k))];
export const lasQueNo = (mal, boton = () => '') => `<ul class="lista">${mal.map((c) => { const [tipo, nombre, porque] = ESTADOS[c.estado]; return `<li><div class="fila"><strong>${esc(c.texto)}</strong><span class="estado ${tipo}">${t(nombre)}</span>${boton(c)}</div><div class="tenue pequeno">${c.estado === 'cero' ? '' : `${esc(razon(c))} `}${porque ? t(porque) : ''}</div></li>`; }).join('')}</ul>
      <p class="tenue muy-pequeno">${t('Puede ser una errata, un redondeo, una corrección por comparaciones múltiples o una prueba exacta. Míralo antes de darlo por un error.')}</p>`;

const CLASES = {
  datos: ['Dónde están los datos', 'a petición', 'dice que no'],
  codigo: ['Dónde está el código del análisis', 'a petición', 'dice que no'],
  registro: ['Registrado antes de empezar', '', 'dice que no'],
  financiacion: ['Quién lo pagó', '', 'sin financiación'],
  intereses: ['Conflictos de intereses', '', 'dice que no hay'],
  etica: ['Comité de ética', '', 'dice que no hacía falta'],
  muestra: ['Por qué esa cantidad de personas', '', 'dice que no se calculó'],
};
export function declara(senales, boton = () => '') {
  if (!senales?.length) return '';
  const si = senales.filter((x) => x.estado);
  const no = senales.filter((x) => !x.estado);
  return `<section class="panel declara"><h3>${ico('escudo')} ${t('Qué declara el artículo')}</h3>
    ${si.length ? `<dl class="declaraciones">${si.map((x) => { const [n, pide, nada] = CLASES[x.clase]; const e = x.estado === 'peticion' ? pide : x.estado === 'no' ? nada : ''; return `<dt>${t(n)}${e ? ` <span class="estado ${x.estado === 'peticion' ? 'aviso' : ''}">${t(e)}</span>` : ''}</dt><dd>${esc(x.frase)} ${boton(x)}</dd>`; }).join('')}</dl>` : ''}
    ${no.length ? `<p class="tenue pequeno">${t('No encontré nada sobre:')} ${no.map((x) => t(CLASES[x.clase][0]).toLowerCase()).join(' · ')}. ${t('Puede estar dicho de otra forma, o en la web de la revista.')}</p>` : ''}</section>`;
}
