// RAGIS · Metaanálisis para explorar: las cifras salen de la matriz, la persona las completa y corrige, y el resultado se
// rehace al momento. Lo que se publica sale de R, con el guion que se descarga aquí.
import { $, $$, IDIOMA, api, avisar, aviso, cabecera, decir, esc, ico, menu, num, pct, t, tn, tServidor, vacio, tramo } from '../js/base.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';

export const MEDIDAS = { r: 'Correlación (r)', smd: 'Diferencia de medias (d de Cohen)', md: 'Diferencia de medias, en los puntos de la escala', or: 'Razón de momios (OR)', rr: 'Riesgo relativo (RR)', hr: 'Razón de riesgos instantáneos (HR)', generico: 'Efecto con su error estándar o su intervalo' };
const CORTO = { r: 'r', smd: 'g', md: 'DM', or: 'OR', rr: 'RR', hr: 'HR', generico: 'efecto' };
const CAMPOS = {
  r: [['r', 'r'], ['n', 'n']],
  smd: [['d', 'd'], ['n1', 'n₁'], ['n2', 'n₂'], ['m1', 'M₁'], ['de1', 'DE₁'], ['m2', 'M₂'], ['de2', 'DE₂']],
  md: [['m1', 'M₁'], ['de1', 'DE₁'], ['n1', 'n₁'], ['m2', 'M₂'], ['de2', 'DE₂'], ['n2', 'n₂']],
  or: [['estimacion', 'OR'], ['li', 'IC inf.'], ['ls', 'IC sup.'], ['a', 'a'], ['b', 'b'], ['c', 'c'], ['d2', 'd']],
  rr: [['estimacion', 'RR'], ['li', 'IC inf.'], ['ls', 'IC sup.'], ['a', 'a'], ['b', 'b'], ['c', 'c'], ['d2', 'd']],
  hr: [['estimacion', 'HR'], ['li', 'IC inf.'], ['ls', 'IC sup.']],
  generico: [['estimacion', 'Efecto'], ['ee', 'EE'], ['li', 'IC inf.'], ['ls', 'IC sup.']],
};
const NOTA = { smd: 'Basta con d y los dos tamaños, o con las medias y las desviaciones de cada grupo.', md: 'Solo sirve si todos los estudios midieron con la misma escala. Hacen falta la media, la desviación y el tamaño de cada grupo.', or: 'Basta con la OR y su intervalo, o con la tabla de 2 × 2 (a, b: con y sin el resultado en el primer grupo; c, d: en el segundo).', rr: 'Basta con el RR y su intervalo, o con la tabla de 2 × 2 (a, b: con y sin el resultado en el primer grupo; c, d: en el segundo).', r: 'Hace falta la correlación y el número de participantes.', hr: 'Hace falta la HR y su intervalo.', generico: 'Hace falta el efecto y su error estándar, o su intervalo.' };
const METODOS = { reml: 'REML con intervalo de Knapp-Hartung', dl: 'DerSimonian-Laird con intervalo normal' };
const s = { x: null, espera: 0 };

export default async function meta(v, id) {
  s.x = await api(`/api/metaanalisis/${id}`);
  const { x } = s;
  v.innerHTML = `<a class="migas" href="#matriz">${ico('atras')}${t('Matrices')}</a>${cabecera(x.nombre, `${t(MEDIDAS[x.medida])}. ${t('Para explorar: comprueba cada cifra con su artículo y publica con R.')}`, '<span id="meta-acciones" class="acciones"></span>')}
    <div class="dos-paneles"><section class="panel-lista"><div class="panel"><p class="tenue pequeno sin-margen">${t(NOTA[x.medida])}</p><div class="tabla-caja" id="meta-tabla"></div><div class="fila espacio-arriba"><button class="btn mini" data-accion="meta-mas">${ico('mas')}${t('Añadir un estudio')}</button><button class="btn mini" data-accion="meta-comparar">${ico('balanza')}${t('Buscar por qué difieren')}</button></div></div><div id="meta-resultado"></div></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  filas();
  resultado();
}
export async function nuevoMeta(matriz, documentos = []) {
  const r = await pedir(t('Metaanálisis para explorar'), [{ nombre: 'nombre', etiqueta: t('Nombre'), requerido: true, valor: matriz ? matriz.nombre : '' }, { nombre: 'medida', etiqueta: t('Qué se combina'), tipo: 'lista', opciones: Object.entries(MEDIDAS).map(([k, n]) => [k, t(n)]) }], t('Crear'), { descripcion: matriz ? t('Empieza con las cifras de la matriz que se puedan leer. Lo que falte se completa a mano.') : '' });
  if (!r) return;
  const { id } = await api('/api/metaanalisis', { datos: { ...r, matriz: matriz?.id, documentos, estudios: matriz ? [] : [{ nombre: '' }, { nombre: '' }] } });
  location.hash = `#matriz/meta/${id}`;
}

const quien = (e, i) => e.nombre.trim() || t('Estudio {n}', { n: i + 1 });
const cifra = (n) => (n === null || n === undefined ? '' : String(n));
function filas() {
  const { x } = s;
  const c = [...CAMPOS[x.medida], ...(x.moderador ? [['moderador', x.moderador]] : [])];
  const grupos = [...new Set(x.estudios.map((e) => (e.grupo || '').trim()).filter(Boolean))];
  $('#meta-tabla').innerHTML = `<table class="tabla compacta tabla-meta"><thead><tr><th>${t('Estudio')}</th>${x.grupo ? `<th>${esc(x.grupo)}</th>` : ''}${c.map(([k, n]) => `<th class="cifra">${k === 'moderador' ? esc(n) : t(n)}</th>`).join('')}<th><span class="oculto-visual">${t('Acciones')}</span></th></tr></thead><tbody>${x.estudios.map((e, i) => `<tr data-i="${i}"><td><input name="nombre" maxlength="200" aria-describedby="motivo-${i}" value="${esc(e.nombre)}" aria-label="${t('Estudio')}"><small class="tenue" id="motivo-${i}" data-motivo></small></td>${x.grupo ? `<td><input name="grupo" maxlength="80" list="meta-grupos" value="${esc(e.grupo || '')}" data-n="${esc(x.grupo)}" aria-label="${esc(`${x.grupo}, ${quien(e, i)}`)}"></td>` : ''}${c.map(([k, n]) => `<td><input name="${k}" inputmode="decimal" class="cifra" value="${cifra(e[k])}" data-n="${esc(k === 'moderador' ? n : t(n))}" aria-label="${esc(`${k === 'moderador' ? n : t(n)}, ${quien(e, i)}`)}"></td>`).join('')}<td><div class="fila">${e.doc_id ? `<button class="btn mini fantasma icono" data-accion="meta-fuente" aria-label="${t('Ver la fuente')}" title="${t('Ver la fuente')}">${ico('doc')}</button>` : ''}<button class="btn mini fantasma icono" data-accion="meta-quitar" aria-label="${t('Quitar')}: ${esc(quien(e, i))}" title="${t('Quitar')}">${ico('cerrar')}</button></div></td></tr>`).join('')}</tbody></table>${x.grupo ? `<datalist id="meta-grupos">${grupos.map((g) => `<option value="${esc(g)}"></option>`).join('')}</datalist>` : ''}`;
  $('#meta-tabla').oninput = (ev) => {
    const e = x.estudios[ev.target.closest('tr').dataset.i];
    const { name, value } = ev.target;
    if (name === 'nombre' || name === 'grupo') {
      e[name] = value;
      const tr = ev.target.closest('tr');
      $$('[data-n]', tr).forEach((y) => y.setAttribute('aria-label', `${y.dataset.n}, ${quien(e, Number(tr.dataset.i))}`));
    } else {
      const n = value.trim().replace(',', '.').replace('−', '-');
      const malo = n !== '' && !Number.isFinite(Number(n));
      ev.target.classList.toggle('mal', malo);
      ev.target.setAttribute('aria-invalid', malo);
      if (malo) ev.target.setAttribute('aria-describedby', `motivo-${ev.target.closest('tr').dataset.i}`); else ev.target.removeAttribute('aria-describedby');
      if (name === 'd') e.corregida = false;
      e[name] = n === '' || !Number.isFinite(Number(n)) ? null : Number(n);
    }
    clearTimeout(s.espera);
    s.espera = setTimeout(guardar, 500);
  };
  motivos();
}
const motivos = () => $$('#meta-tabla [data-motivo]').forEach((e, i) => { const malo = $('input.mal', e.closest('tr')); e.textContent = malo ? t('«{x}» no es un número.', { x: malo.value }) : s.x.motivos?.[i] ? t('no entra: {m}', { m: tServidor(s.x.motivos[i]) }) : s.x.estudios[i].corregida ? t('Ya es una g de Hedges: no se corrige otra vez.') : ''; });

async function guardar() {
  clearTimeout(s.espera);
  const { id, nombre, medida, metodo, grupo, moderador, estudios } = s.x;
  try {
    const r = await api(`/api/metaanalisis/${id}`, { metodo: 'PUT', datos: { titulo: nombre, medida, metodo, grupo, moderador, estudios } });
    if (s.x.id !== id) return;
    Object.assign(s.x, { motivos: r.motivos, resultado: r.resultado, aviso: r.aviso });
    motivos();
    resultado();
    const dicho = [...$$('#meta-resultado .cifras-meta .panel')].slice(0, 2).map((e) => [...e.children].map((k) => k.textContent).join(' ')).join('. ') || t('Aún no se puede combinar');
    if (dicho !== s.dicho) decir(s.dicho = dicho);
  } catch (e) { avisar(e.message, 'error'); }
}

function resultado() {
  const { x } = s;
  const r = x.resultado;
  const en = IDIOMA;
  const g = (cual) => `/api/metaanalisis/${x.id}/grafico/${cual}?idioma=${en}&v=${Date.now()}`;
  $('#meta-acciones').innerHTML = `${menu(`${ico('bajar')}${t('Exportar')}`, `<a class="opcion" href="/api/metaanalisis/${x.id}/r?idioma=${en}" download>${ico('bajar')}<span>R<small>${t('El mismo análisis con metafor, para publicar')}</small></span></a>${r ? `<a class="opcion" href="${g('bosque')}" download="${t('bosque')}.svg">${ico('bajar')}<span>${t('Gráfico de bosque')}<small>SVG</small></span></a><a class="opcion" href="${g('embudo')}" download="${t('embudo')}.svg">${ico('bajar')}<span>${t('Gráfico de embudo')}<small>SVG</small></span></a>${r.regresion ? `<a class="opcion" href="${g('burbujas')}" download="${t('metarregresión')}.svg">${ico('bajar')}<span>${t('Gráfico de la metarregresión')}<small>SVG</small></span></a>` : ''}` : ''}`, 'btn', 'derecha')}
    ${menu(t('Más'), `<button class="opcion" data-accion="meta-cambiar">${ico('editar')}<span>${t('Cambiar el nombre, la medida o el método')}</span></button><hr><button class="opcion peligro" data-accion="meta-borrar">${ico('borrar')}<span>${t('Borrar')}</span></button>`, 'btn', 'derecha')}`;
  const c = $('#meta-resultado');
  if (!r) { c.innerHTML = vacio('balanza', t('Aún no se puede combinar'), t('Hacen falta al menos dos estudios con sus cifras completas.')); return; }
  const f = (n) => num(n, Math.abs(n) >= 100 ? 0 : 2);
  const rango = (o) => tramo(f(o.li), f(o.ls));
  const suP = (p) => { const e = p < 0.001 ? `< ${num(0.001, 3)}` : `= ${num(p, 3)}`; return en === 'en' ? e.replace(' 0.', ' .') : e; };
  const pe = (p) => esc(suP(p));
  const nulo = ['or', 'rr', 'hr'].includes(x.medida) ? 1 : 0;
  const a = r.aleatorio;
  const dudoso = a.li <= nulo && a.ls >= nulo;
  const [suelo, techo] = (r.i2_ic || []).map((n) => num(n, 0));
  const parecido = r.i2 < 25 && r.i2_ic?.[1] > 50 ? 'No se ven diferencias entre los estudios, pero con tan pocos no se puede descartar que las haya: I² podría llegar al {x}.' : r.i2 < 25 ? 'Los estudios dan resultados parecidos entre sí.' : r.i2 < 60 ? 'Los estudios difieren algo entre sí.' : 'Los estudios difieren mucho entre sí: el promedio dice poco por sí solo; busca qué los distingue.';
  const lectura = [
    dudoso ? t('El intervalo incluye el valor sin efecto ({n}): con estos estudios no se puede afirmar que lo haya.', { n: nulo }) : t('El intervalo no incluye el valor sin efecto ({n}).', { n: nulo }),
    (r.otro.li <= nulo && r.otro.ls >= nulo) !== dudoso ? t('La conclusión depende del método: con {m} el intervalo es {i}. Con pocos estudios es más de fiar el de Knapp-Hartung.', { m: t(METODOS[r.metodo === 'dl' ? 'reml' : 'dl']), i: rango(r.otro) }) : '',
    r.robusto ? deUnMismo(r, dudoso, nulo, rango, suP) : '',
    r.mas_estrecho ? t('Los estudios se parecen más de lo esperable y Knapp-Hartung da un intervalo más estrecho que el normal: informa también de {i}.', { i: rango(r.otro) }) : '',
    t(parecido, { x: pct(techo) }),
    r.prediccion ? t('El efecto verdadero en un estudio nuevo y parecido estaría entre {a} y {b} (intervalo de predicción del 95 %).', { a: f(r.prediccion[0]), b: f(r.prediccion[1]) }) : '',
    r.k < 10 ? t('Con menos de 10 estudios, el embudo y la prueba de Egger dicen poco sobre lo no publicado.') : '',
  ].filter(Boolean);
  const cambia = r.sin_uno.filter((o) => (o.li <= nulo && o.ls >= nulo) !== dudoso);
  c.innerHTML = `<div class="cifras-meta espacio-arriba"><div class="panel"><span class="tenue pequeno">${t('Efecto combinado (aleatorios)')}</span><strong>${t(CORTO[x.medida])} = ${f(a.estimacion)}</strong><span>${t('IC 95 %')} ${rango(a)}, p ${pe(a.p)}</span><span class="tenue pequeno">${t(METODOS[r.metodo])}</span></div>
      <div class="panel"><span class="tenue pequeno">${t('Diferencias entre estudios')}</span><strong>I² = ${pct(num(r.i2, 0))}</strong>${r.i2_ic ? `<span>${t('IC 95 %')} ${tramo(suelo, techo)}</span>` : ''}<span>Q = ${f(r.q)}, τ² = ${num(r.tau2, 3)}</span></div>
      <div class="panel"><span class="tenue pequeno">${t('Estudios')}</span><strong>${r.k}</strong><span>${r.descartados.length ? tn(r.descartados.length, 'sin datos completos', 'sin datos completos') : t('todos con sus datos')}</span></div></div>
    ${r.avisos.length ? aviso(`<strong>${t('Antes de fiarte')}</strong><ul>${r.avisos.map((m) => `<li>${esc(tServidor(m))}</li>`).join('')}</ul>`) : ''}
    <div class="panel espacio-arriba"><h3>${t('Cómo leerlo')}</h3><ul>${lectura.map((l) => `<li>${esc(l)}</li>`).join('')}</ul></div>
    <div class="panel espacio-arriba papel"><img class="grafico-meta" src="${g('bosque')}" alt="${t('Gráfico de bosque')}: ${esc(r.estudios.map((e) => `${e.nombre} ${f(e.estimacion)} ${rango(e)}`).join('; '))}"></div>
    ${porQueDifieren(x, r, f, rango, pe, g)}
    <details class="panel espacio-arriba"><summary>${t('Gráfico de embudo')}${r.egger ? ` · Egger p ${pe(r.egger.p)}${r.k < 10 ? ` (${t('poco de fiar con menos de 10 estudios')})` : ''}` : r.k > 2 ? ` · ${t('sin prueba de Egger: los estudios tienen la misma precisión o el mismo efecto')}` : ''}</summary><div class="papel"><img class="grafico-meta" loading="lazy" src="${g('embudo')}" alt="${t('Gráfico de embudo')}: ${esc(r.estudios.map((e) => `${e.nombre} ${f(e.estimacion)} ${rango(e)}`).join('; '))}"></div></details>
    ${r.sin_uno.length ? `<details class="panel espacio-arriba" ${cambia.length ? 'open' : ''}><summary>${t('Si se quita un estudio')}</summary><p class="pequeno">${cambia.length ? t('La conclusión depende de: {v}.', { v: esc(cambia.map((o) => o.nombre).join(', ')) }) : t('La conclusión no cambia al quitar ninguno.')}</p><table class="tabla compacta"><thead><tr><th>${t('Sin')}</th><th class="cifra">${t(CORTO[x.medida])}</th><th class="cifra">${t('IC 95 %')}</th></tr></thead><tbody>${r.sin_uno.map((o) => `<tr><td>${esc(o.nombre)}</td><td class="cifra">${f(o.estimacion)}</td><td class="cifra">${rango(o)}</td></tr>`).join('')}</tbody></table></details>` : ''}`;
}

/** Varias filas de un mismo estudio: el intervalo que no las supone independientes, y si cambia la conclusión. */
function deUnMismo(r, dudoso, nulo, rango, suP) {
  const [m, o] = r.robusto;
  return [t('Hay {n} filas de {m} estudios. Si las de un mismo estudio comparten personas, da este intervalo, que no las supone independientes (varianza robusta por estudio): {i}, p {p}.', { n: r.k, m, i: rango(o), p: suP(o.p) }),
    (o.li <= nulo && o.ls >= nulo) !== dudoso ? t('Con él la conclusión cambia.') : '',
    m < 20 ? t('Con menos de unos 20 estudios distintos también puede quedarse corto: lo más seguro es dejar un efecto por estudio.') : ''].filter(Boolean).join(' ');
}

// Con b = −0,0004 no vale enseñar «0,00»: tantos decimales como hagan falta para ver dos cifras.
const fina = (n) => num(n, Math.min(6, Math.max(2, 1 - Math.floor(Math.log10(Math.abs(n) || 1)))));
function porQueDifieren(x, r, f, rango, pe, g) {
  if (!x.grupo && !x.moderador) return '';
  const aviso = `<p class="tenue pequeno">${t('Compara estudios, no personas: sugiere una explicación, no la demuestra.')}${r.k < 10 ? ` ${t('Con menos de 10 estudios es poco de fiar.')}` : ''}</p>`;
  const sg = r.subgrupos;
  const rg = r.regresion;
  const partes = [];
  if (x.grupo) {
    partes.push(`<div class="panel espacio-arriba"><h3>${t('Por grupos')}: ${esc(x.grupo)}</h3>${sg ? `<div class="tabla-caja"><table class="tabla compacta"><thead><tr><th>${esc(x.grupo)}</th><th class="cifra">${t('Estudios')}</th><th class="cifra">${t(CORTO[x.medida])}</th><th class="cifra">${t('IC 95 %')}</th><th class="cifra">τ²</th></tr></thead><tbody>${sg.grupos.map((o) => `<tr><td>${esc(o.nombre)}</td><td class="cifra">${o.k}</td><td class="cifra">${f(o.efecto.estimacion)}</td><td class="cifra">${rango(o.efecto)}</td><td class="cifra">${o.k > 1 ? num(o.tau2, 3) : '—'}</td></tr>`).join('')}</tbody></table></div>
      <p>${sg.p < 0.05 ? t('Los grupos difieren más de lo esperable por azar') : t('No se ve una diferencia clara entre los grupos')}: Q(${sg.gl}) = ${f(sg.q)}, p ${pe(sg.p)}. ${sg.p < 0.05 ? '' : t('Eso no prueba que sean iguales.')}</p>${sg.sin_grupo.length ? `<p class="pequeno">${tn(sg.sin_grupo.length, 'estudio sin grupo: cuenta en el total, no aquí.', 'estudios sin grupo: cuentan en el total, no aquí.')}</p>` : ''}${aviso}` : `<p class="tenue">${t('Escribe en la tabla el grupo de cada estudio. Hacen falta al menos dos grupos.')}</p>`}</div>`);
  }
  if (x.moderador) {
    const razon = ['or', 'rr', 'hr'].includes(x.medida);
    const n = esc(x.moderador);
    const cambio = rg && (razon ? t('Por cada unidad más de «{n}», {m} se multiplica por {b} [{i}; {s}]', { n, m: CORTO[x.medida], b: num(Math.exp(rg.b), 3), i: num(Math.exp(rg.li), 3), s: num(Math.exp(rg.ls), 3) })
      : t(x.medida === 'r' ? 'Por cada unidad más de «{n}», la correlación (en z de Fisher) cambia {b} [{i}; {s}]' : 'Por cada unidad más de «{n}», el efecto cambia {b} [{i}; {s}]', { n, b: fina(rg.b), i: fina(rg.li), s: fina(rg.ls) }));
    partes.push(`<div class="panel espacio-arriba"><h3>${t('Metarregresión')}: ${n}</h3>${rg ? `<p>${cambio}, p ${pe(rg.p)}. ${rg.r2 === null ? '' : t('Explica un {r} de lo que varían los estudios entre sí.', { r: pct(num(rg.r2, 0)) })}</p>${rg.k < r.k ? `<p class="pequeno">${t('Entran {a} de {b} estudios: a los demás les falta la cifra.', { a: rg.k, b: r.k })}</p>` : ''}<div class="papel"><img class="grafico-meta" src="${g('burbujas')}" alt="${t('Gráfico de la metarregresión')}: ${n}"></div>${aviso}` : `<p class="tenue">${t('Escribe en la tabla la cifra de cada estudio. Hacen falta al menos cuatro, y que no sea la misma en todos.')}</p>`}</div>`);
  }
  return partes.join('');
}

const suyo = (b) => Number(b.closest('[data-i]').dataset.i);
Object.assign(acciones, {
  'meta-nuevo': () => nuevoMeta(null),
  'meta-mas': async () => { s.x.estudios.push({ nombre: '' }); await guardar(); filas(); $('#meta-tabla tbody tr:last-child input').focus(); },
  'meta-quitar': async (b) => { s.x.estudios.splice(suyo(b), 1); await guardar(); filas(); },
  'meta-fuente': (b) => { const e = s.x.estudios[suyo(b)]; mostrarFuente($('#lectura'), { doc_id: e.doc_id, pagina: e.pagina, apoyo: e.cita || '' }); },
  'meta-comparar': async () => {
    const r = await pedir(t('Buscar por qué difieren'), [{ nombre: 'grupo', etiqueta: t('Por grupos: qué los distingue'), valor: s.x.grupo, extra: 'maxlength="80"', ayuda: t('Población, diseño, país…') }, { nombre: 'moderador', etiqueta: t('Según una cifra de cada estudio (metarregresión)'), valor: s.x.moderador, extra: 'maxlength="80"', ayuda: t('Edad media, año…') }, { tipo: 'nota', html: t('Se añade una columna a la tabla para escribir el dato de cada estudio. Deja vacío lo que no quieras comparar. Decide qué comparar antes de ver los resultados: si pruebas muchas cosas, alguna saldrá por azar.') }], t('Guardar'));
    if (r) { Object.assign(s.x, r); await guardar(); filas(); }
  },
  'meta-cambiar': async () => {
    const r = await pedir(t('Cambiar el nombre, la medida o el método'), [{ nombre: 'nombre', etiqueta: t('Nombre'), requerido: true, valor: s.x.nombre }, { nombre: 'medida', etiqueta: t('Qué se combina'), tipo: 'lista', valor: s.x.medida, opciones: Object.entries(MEDIDAS).map(([k, n]) => [k, t(n)]) }, { nombre: 'metodo', etiqueta: t('Cómo se combinan'), tipo: 'lista', valor: s.x.metodo, opciones: Object.entries(METODOS).map(([k, n]) => [k, t(n)]) }, { tipo: 'nota', html: t('El primero es el que se recomienda hoy. El segundo sirve para repetir una revisión que lo usó: con pocos estudios da intervalos demasiado estrechos.') }], t('Guardar'));
    if (r) { Object.assign(s.x, r); await guardar(); acciones.recargar(); }
  },
  'meta-borrar': async () => { if (!(await confirmar(t('¿Borrar este metaanálisis?'), t('Borrar')))) return; await api(`/api/metaanalisis/${s.x.id}`, { metodo: 'DELETE' }); location.hash = '#matriz'; },
});
