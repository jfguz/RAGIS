// RAGIS · Preguntar como agente: el plan (que se puede corregir), dónde buscó cada parte y lo que encontró fuera de los pasajes.
import { autoria, enlaceDoi, entreComillas, esc, externo, ico, num, t, tn } from './base.js';
import { htmlFases, TODAS } from './piezas.js';

const HERRAMIENTAS = {
  biblioteca: ['buscar', 'Buscó en tu biblioteca'], nombres: ['buscar', 'Buscó lo que faltaba por sus otros nombres'], otras_palabras: ['buscar', 'Buscó con otras palabras'],
  articulo: ['doc', 'Miró dentro de los artículos más cercanos'], uno_a_uno: ['doc', 'Leyó uno a uno los artículos más cercanos'],
};

/** Cómo está cada parte. «No se encontró» solo si se buscó hasta el final: si se paró o algo falló, no se sabe si está. */
function estadoDe(p, va, x) {
  if (p.contestada) return ['ok', 'ok', 'Contestada'];
  if (va && x.fase) return ['info', 'reloj', 'Buscando…'];
  if (p.buscada) return ['aviso', 'alerta', 'No se encontró'];
  return x.fase ? ['', 'reloj', 'Pendiente'] : ['', 'reloj', 'Sin terminar'];
}

/** Mientras trabaja, o si se quedó a medias: qué partes tiene la pregunta y por cuál va. */
export function htmlPlan(x) {
  if (!x.plan?.length || x.plan.length < 2) return '';
  const va = new Set(x.parte || []);
  return `<ol class="plan-agente" aria-label="${t('Plan')}">${x.plan.map((p, i) => {
    const [clase, icono, dice] = estadoDe(p, va.has(i), x);
    return `<li><span>${esc(p.pregunta)}</span> <span class="estado ${clase}">${ico(icono)}${t(dice)}</span></li>`;
  }).join('')}</ol>`;
}

/** Un recuento de palabras se enseña como lo que es: qué se buscó, en qué columnas, y lo que no se puede contar así. */
const deMatriz = (h) => {
  const d = h.datos;
  const revisar = d.obras.filter((o) => o.por_revisar).length;
  const que = d.palabras.map((p) => entreComillas(esc(p))).join(', ');
  const notas = [
    d.dudosos ? `<strong>${tn(d.dudosos, 'artículo más lo nombra en una frase con «no» o «sin»: míralo', 'artículos más lo nombran en una frase con «no» o «sin»: míralos')}</strong>` : '',
    d.sin_dato ? tn(d.sin_dato, 'artículo tiene esa casilla vacía', 'artículos tienen esa casilla vacía') : '',
    revisar ? tn(revisar, 'celda está sin revisar', 'celdas están sin revisar') : '',
    t('Cuenta las palabras tal como están escritas: lo que se dice de otra forma o en otro idioma no entra'),
    d.otras?.length ? t('También sale en: {m}', { m: d.otras.map(esc).join(', ') }) : '',
  ].filter(Boolean);
  const datos = { m: esc(d.matriz), n: `<strong>${d.casan}</strong>`, total: d.total, que };
  return `<p>${ico('tabla')} ${d.palabras.length > 1 ? t('En tu matriz «{m}», {n} de {total} artículos nombran a la vez {que}.', datos) : t('En tu matriz «{m}», {n} de {total} artículos nombran {que}.', datos)}${d.columnas?.length ? ` ${t('Columnas: {c}.', { c: d.columnas.map(esc).join(', ') })}` : ''} <a href="${esc(h.enlace)}">${t('Abrir la matriz')}</a></p>
    <p class="tenue pequeno">${notas.join('. ')}.</p>
    ${d.obras.length ? `<details><summary>${t('Ver cuáles')}</summary><ul class="lista pequeno">${d.obras.map((o) => `<li><strong>${esc(autoria(o))}</strong> ${esc(o.titulo)} · ${esc(o.columna)}: ${esc(o.valor)}${o.pagina ? ` (${t('p.')} ${o.pagina})` : ''}${o.dudosa ? ` <span class="estado aviso">${ico('alerta')}${t('con «no» o «sin»')}</span>` : ''}</li>`).join('')}</ul>${d.mas ? `<p class="tenue pequeno">${tn(d.mas, 'celda más, en la matriz', 'celdas más, en la matriz')}</p>` : ''}</details>` : ''}`;
};
const deAnalisis = (h) => {
  const d = h.datos;
  return `<p>${ico('grafico')} <strong>${esc(t(d.titulo))}</strong>${d.variables?.length ? ` (${d.variables.map(esc).join(', ')})` : ''}${d.apa ? `: ${esc(d.apa)}` : ''} <a href="${esc(h.enlace)}">${t('Abrir el análisis')}</a></p>
    ${d.justo === false ? `<p class="tenue pequeno">${t('Usa lo que preguntas y más variables: ábrelo para ver qué cifra es la tuya.')}</p>` : ''}${d.cambiados ? `<p class="pequeno">${t('La tabla ha cambiado desde que se calculó. Repítelo para usar los datos de ahora.')}</p>` : ''}${d.lectura.length ? `<p class="tenue pequeno">${d.lectura.map(esc).join(' ')}</p>` : ''}`;
};
/** Lo que salió a internet se dice siempre, con las palabras exactas. */
const deFuera = (h) => {
  const d = h.datos;
  const obras = d.obras.length ? `<p>${ico('mundo')} ${t('Fuera de tu biblioteca, esto podría contestarlo. Nadie lo ha leído aún: míralo antes de citarlo.')}</p><ul class="lista pequeno">${d.obras.map((o) => `<li><strong>${esc(autoria(o))}</strong> ${esc(o.titulo)} ${o.doi ? externo(enlaceDoi(o.doi), esc(o.doi)) : ''}</li>`).join('')}</ul>`
    : `<p>${ico('mundo')} ${d.bases?.length ? t('En las bases de literatura tampoco se encontró nada.') : t('No se pudo mirar en las bases de literatura: ninguna respondió.')}</p>`;
  return `${obras}<p class="tenue pequeno">${t('Se buscó «{q}».', { q: esc(d.consulta) })}${d.fallan?.length ? ` ${t('Sin respuesta de: {b}.', { b: d.fallan.map(esc).join(', ') })}` : ''} <a href="#literatura/${encodeURIComponent(d.consulta)}">${t('Seguir en Literatura')}</a></p>`;
};
const HALLAZGO = { matriz: ['De tu matriz', deMatriz], analisis: ['De tus análisis', deAnalisis], literatura: ['Para buscar', deFuera] };

/** Lo que no sale de los pasajes va aparte de la respuesta: lo pone el programa, no el modelo. */
export const htmlHallazgos = (a) => (a?.hallazgos || []).map((h) => {
  const [titulo, pinta] = HALLAZGO[h.herramienta];
  return `<section class="hallazgo" aria-label="${t(titulo)}">${pinta(h)}</section>`;
}).join('');

/** De qué partes es un paso, si la pregunta se repartió. */
const susPartes = (p, varias) => (varias ? `<span class="tenue">${p.juntas?.length ? t('Partes {n}', { n: [p.parte, ...p.juntas].map((n) => n + 1).join(', ') }) : t('Parte {n}', { n: p.parte + 1 })} ·</span> ` : '');

/** Un paso en una línea, que se abre para ver qué buscó y qué encontró. Lo que se guardó antes de la 1.0 no trae ni el tiempo ni los artículos. */
function htmlPaso(p, de, varias) {
  const [icono, dice] = HERRAMIENTAS[p.herramienta];
  const leidos = p.leidos || [];
  return `<li><details class="paso" data-plegado="${de}"><summary>${ico(icono)}<span class="paso-que">${susPartes(p, varias)}${t(dice)}</span>
      <span class="paso-datos">${p.sirvio ? `<span class="estado ok">${ico('ok')}${t('sirvió')}</span>` : `<span class="estado">${t('no bastó')}</span>`} <span class="paso-tiempo">${p.segundos == null ? '' : p.segundos < .1 ? `< ${num(.1, 1)} s` : `${num(p.segundos, 1)} s`}</span></span></summary>
    <dl class="paso-dentro">${p.busca.length ? `<dt>${t('Qué buscó')}</dt><dd>${p.busca.map((b) => entreComillas(esc(b))).join(', ')}</dd>` : ''}
      <dt>${t('Qué encontró')}</dt><dd>${p.encontrados ? tn(p.encontrados, 'pasaje nuevo', 'pasajes nuevos') : t('Ningún pasaje nuevo')}${leidos.length ? ` ${t('de')} ${tn(leidos.length, 'artículo', 'artículos')}<ul>${leidos.map((d) => `<li><a href="#documento/${d.doc_id}">${esc(d.cita)}</a> <span class="tenue">${esc(d.titulo)}${d.paginas.length ? ` · ${t('p.')} ${d.paginas.join(', ')}` : ''}</span></li>`).join('')}</ul>` : ''}</dd></dl></details></li>`;
}
const EN_MARCHA = { buscar: 'Buscando…', leer: 'Leyendo…', redactar: 'Redactando…', comprobar: 'Comprobando…', fuera: 'Buscando…' };
/** El que está haciendo ahora: aún no se sabe qué dará. */
function htmlEnMarcha(x, varias) {
  const { corre: c, va } = x;
  const [icono, dice] = c.herramienta ? HERRAMIENTAS[c.herramienta] : ['buscar', c.vuelta > 1 ? 'Busca otra vez' : 'Busca en tu biblioteca'];
  return `<li class="paso paso-vivo">${ico(icono)}<span class="paso-que">${susPartes({ parte: c.parte, juntas: (x.parte || []).slice(1) }, varias)}${t(dice)}</span> <span class="paso-datos"><span class="estado info latiendo">${t(EN_MARCHA[va.fase])}</span></span></li>`;
}

/** Dónde buscó, qué encontró y cuánto tardó en cada paso, mientras trabaja y después; y el plan, para corregirlo y volver a preguntar. */
export function htmlPasos(x, i, ocupado) {
  const vivo = Boolean(x.fase) && x.fase !== 'afondo';
  const a = vivo ? { plan: x.plan || [], pasos: x.pasos || [] } : x.detalle?.agente;
  // una sola búsqueda que bastó no tiene nada que contar: sus pasajes están debajo
  if (!a || !(a.plan.length > 1 || a.pasos.length > 1 || a.pasos.some((p) => p.herramienta === 'uno_a_uno') || (vivo && a.pasos.length && x.corre))) return '';
  const varias = a.plan.length > 1;
  const total = a.pasos.every((p) => p.segundos != null) ? a.pasos.reduce((n, p) => n + p.segundos, 0) : 0;
  return `<details class="pasos-agente" data-plegado="t${i}" ${vivo ? 'open' : ''}><summary>${vivo ? t('Cómo lo busca') : t('Cómo lo buscó')}${a.pasos.length ? ` · ${tn(a.pasos.length, 'paso', 'pasos')}` : ''}${total ? ` · ${num(total, 1)} s` : ''}</summary>
    <ol class="lista-pasos">${a.pasos.map((p, k) => htmlPaso(p, `t${i}.${k}`, varias)).join('')}${vivo && x.corre ? htmlEnMarcha(x, varias) : ''}</ol>
    ${ocupado || vivo ? '' : `<button class="btn mini" data-accion="preg-plan" data-i="${i}">${ico('editar')}${varias ? t('Corregir el plan') : t('Repartirla en partes')}</button>`}</details>`;
}

const DICE = { buscar: 'Buscando en tus documentos…', leer: 'Leyendo los pasajes…', redactar: 'Redactando…', comprobar: 'Comprobando cada frase con su fuente…', fuera: 'Buscando en las bases de literatura…' };
const OTRA = { nombres: 'No bastó: busca lo que falta por sus otros nombres…', otras_palabras: 'No bastó: busca con otras palabras…', articulo: 'No bastó: mira dentro de los artículos más cercanos…' };
/** En qué va la respuesta, según lo dice el servidor. */
export function htmlEnQueVa(x) {
  const { va, corre, parte } = x;
  const partes = x.plan?.length > 1 && va ? `${parte?.length > 1 ? t('Partes {n}', { n: parte.map((n) => n + 1).join(', ') }) : t('Parte {n}', { n: va.parte + 1 })} · ` : '';
  return `${htmlFases(TODAS, va?.fase === 'fuera' ? 'buscar' : va?.fase)}<p class="tenue pequeno latiendo" role="status">${partes}${corre?.herramienta ? `${t(OTRA[corre.herramienta] || '')} ` : ''}${t(DICE[va?.fase] || 'Entendiendo la pregunta…')}</p>`;
}

/** El plan, para corregirlo: una pregunta por línea. */
export const planDe = (x) => (x.detalle?.agente?.plan || [{ pregunta: x.entendida || x.pregunta }]).map((p) => p.pregunta).join('\n');
