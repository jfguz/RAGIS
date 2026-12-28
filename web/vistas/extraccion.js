// RAGIS · Segunda persona que extrae: saca los mismos datos sin ver los de la primera, y aquí se ve en qué coinciden, columna a
// columna, y se resuelve lo que no. Lo que sacó cada una se conserva.
import { $, $$, api, autoria, aviso, cabecera, copiar, entero, esc, ico, IDIOMA, menu, num, pct, PROYECTO, t, tn, tramo, vacio } from '../js/base.js';
import { puedo, yo } from '../js/compartido.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';
import { cerrarFuente, mostrarFuente } from '../js/fuente.js';

const s = { id: 0, m: null, a: null, gente: [], quien: '', sacando: false, celda: null, como: '', arbitro: '', todo: false };
const q = (x = {}) => new URLSearchParams({ revisor: s.quien, idioma: IDIOMA, ...x });
const mia = () => !PROYECTO || s.quien === yo.persona.nombre;

export default async function extraccion(v, id) {
  if (s.id !== Number(id)) Object.assign(s, { id: Number(id), quien: '', sacando: false, como: '', arbitro: '', todo: false });
  s.celda = null;
  s.gente = (await api(`/api/matrices/${id}/segundas`)).personas;
  if (!s.sacando && !s.gente.some((x) => x.nombre === s.quien)) s.quien = (s.gente.find((x) => PROYECTO && x.nombre === yo.persona.nombre) || s.gente[0])?.nombre || '';
  s.m = await api(s.sacando ? `/api/matrices/${id}/segundo?${q()}` : `/api/matrices/${id}`);
  v.innerHTML = `<a class="migas" href="#matriz/${id}">${ico('atras')}${esc(s.m.nombre)}</a>${cabecera(t('Segunda persona'), t('Dos personas sacan los mismos datos por separado, se comparan y se resuelve lo que no coincide.'), '<span id="ext-acciones" class="acciones"></span>')}
    <div class="dos-paneles"><section class="panel-lista" id="ext-lista"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  if (s.sacando) { ficha(); return; }
  if (!s.quien) {
    $('#ext-lista').innerHTML = vacio('tabla', t('Una segunda persona aún no ha sacado los datos'), t('Quien saca los datos se equivoca más de lo que parece. Otra persona rellena aquí las mismas celdas sin ver las tuyas, y después se comparan. Si ya ha visto la matriz, lo que saque no es independiente.'), `<button class="btn primario" data-accion="ext-empezar">${ico('mas')}${t('Empezar')}</button>`);
    return;
  }
  s.a = await api(`/api/matrices/${id}/acuerdo?${q()}`);
  comparacion();
}
const otraVez = () => acciones.recargar();

// ------------------------------------------------------------------ sacar los datos
function ficha() {
  const { m } = s;
  $('#ext-acciones').innerHTML = `<button class="btn ${m.hechas < m.total ? '' : 'primario'}" data-accion="ext-terminar">${t('Ver el acuerdo')}</button>`;
  const y = $('.tabla-caja')?.scrollTop || 0;
  $('#ext-lista').innerHTML = `<p>${t('Saca los datos {n}, sin ver lo que sacó la primera persona.', { n: `<strong>${esc(s.quien)}</strong>` })} <span class="tenue">${t('{a} de {b} celdas', { a: entero(m.hechas), b: entero(m.total) })}</span></p>
    <div class="tabla-caja caja-matriz"><table class="tabla compacta tabla-matriz"><thead><tr><th class="fija">${t('Estudio')}</th>${m.columnas.map((k) => `<th title="${esc(k.pregunta)}">${esc(t(k.nombre))}</th>`).join('')}</tr></thead>
    <tbody>${m.filas.map((f) => `<tr><th scope="row" class="fija"><span title="${esc(f.titulo)}">${esc(autoria(f) || f.titulo.slice(0, 40))}</span><div class="tenue muy-pequeno recorte-2">${esc(f.titulo)}</div></th>${m.columnas.map((k) => casilla(f, k)).join('')}</tr>`).join('')}</tbody></table></div>`;
  $('.tabla-caja').scrollTop = y;
}
function casilla(f, k) {
  const x = f.celdas[k.id];
  if (x?.estado === 'primera') return `<td class="celda"><span class="tenue pequeno">${t('la sacaste tú antes')}</span></td>`;
  return `<td class="celda ${x ? x.estado : 'vacia'}"><button data-accion="ext-celda" data-doc="${f.id}" data-col="${esc(k.id)}" ${x ? '' : `aria-label="${t('Sin rellenar')}: ${esc(t(k.nombre))}, ${esc(autoria(f) || f.titulo)}"`}>${x ? `<span>${x.valor ? esc(x.valor) : `<span class="tenue">${t('no consta')}</span>`}</span>${x.pagina ? `<small>${t('p.')} ${x.pagina}</small>` : ''}` : '·'}</button></td>`;
}
function abrir(doc, col) {
  const k = s.m.columnas.find((x) => x.id === col);
  const x = s.m.filas.find((f) => f.id === doc)?.celdas[col];
  if (!k) return;
  s.celda = { doc, col };
  marcar();
  const igual = x?.vista;
  mostrarFuente($('#lectura'), { doc_id: doc, pagina: x?.pagina, apoyo: x?.cita }, { alCerrar: () => { s.celda = null; marcar(); },
    encima: `<form class="editar-celda" id="ext-form"><p class="tenue pequeno sin-margen">${esc(k.pregunta)}</p><label>${esc(t(k.nombre))} <textarea name="valor" rows="2" ${igual ? 'readonly' : ''}>${esc(x?.valor || '')}</textarea></label><label>${t('Frase del artículo que lo dice')} <textarea name="cita" rows="2" ${igual ? 'readonly' : ''}>${esc(x?.cita || '')}</textarea></label><label>${t('Página')} <input name="pagina" type="number" min="1" value="${x?.pagina ?? ''}" ${igual ? 'readonly' : ''}></label>${igual ? `<p class="pequeno">${t('Ya se comparó con el de la primera persona: el cambio se acuerda en «Ver el acuerdo».')}</p>` : `<div class="fila"><button type="button" class="btn mini primario" data-accion="ext-guardar">${t('Guardar y seguir')}</button><button type="button" class="btn mini" data-accion="ext-no-consta">${t('El artículo no lo dice')}</button>${x ? `<button type="button" class="btn mini fantasma" data-accion="ext-quitar-dato">${t('Quitar')}</button>` : ''}</div>`}</form>` });
}
const marcar = () => $$('#ext-lista .celda').forEach((e) => { const b = $('button', e); e.classList.toggle('abierta', !!s.celda && Number(b?.dataset.doc) === s.celda.doc && b.dataset.col === s.celda.col); });
/** Guardar un dato abre el siguiente que falte: del mismo estudio primero, que es el que se está leyendo. */
async function guardar(datos) {
  const { doc, col } = s.celda;
  s.m = await api(`/api/matrices/${s.id}/segundo`, { metodo: 'PUT', datos: { revisor: s.quien, documento: doc, columna: col, ...datos } });
  ficha();
  const i = s.m.filas.findIndex((f) => f.id === doc);
  const falta = [...s.m.filas.slice(i), ...s.m.filas.slice(0, i)].flatMap((f) => s.m.columnas.filter((k) => !f.celdas[k.id]).map((k) => [f.id, k.id]));
  if (falta.length && 'valor' in datos) { abrir(...falta[0]); setTimeout(() => $('#ext-form [name=valor]')?.focus(), 0); } else { cerrarFuente($('#lectura')); $('[data-accion=ext-terminar]').focus(); }
}

// ------------------------------------------------------------------ comparar
/** Dos decimales, sin «−0,00». */
const dos = (x) => num(Math.round(x * 100) / 100 || 0);
const parte = (a, b) => (b ? pct(num(Math.min(a < b ? 99 : 100, Math.round((a / b) * 100)), 0)) : '—');
const MODOS = { consenso: 'Las dos personas, por consenso', tercera: 'Una tercera persona', una: 'Una de las dos personas' };
const COEF = { cci: 'CCI', kappa: 'κ' };
function comparacion() {
  const { a } = s;
  const suyo = s.gente.find((x) => x.nombre === s.quien) || {};
  const seguir = mia() && a.falta_la_segunda;
  $('#ext-acciones').innerHTML = `${seguir ? `<button class="btn primario" data-accion="ext-seguir">${t('Seguir sacando datos ({n})', { n: entero(a.falta_la_segunda) })}</button>` : ''}${PROYECTO && s.gente.some((x) => x.nombre === yo.persona.nombre) ? '' : `<button class="btn" data-accion="ext-empezar">${ico('mas')}${t(PROYECTO ? 'Sacar los datos con mi cuenta' : 'Otra persona')}</button>`}
    ${mia() || puedo('ajustes') ? menu(t('Más'), `<button class="opcion peligro" data-accion="ext-quitar">${ico('borrar')}<span>${t('Quitar a {n}', { n: esc(s.quien) })}</span></button>`, 'btn', 'derecha') : ''}`;
  const quedan = a.datos.filter((d) => !d.coinciden && (s.todo || !d.acordado));
  const resueltos = a.datos.filter((d) => !d.coinciden && d.acordado).length;
  $('#ext-lista').innerHTML = `${s.gente.length > 1 ? `<div class="barra"><label class="en-linea">${t('Segunda persona')} <select id="ext-quien">${s.gente.map((x) => `<option ${x.nombre === s.quien ? 'selected' : ''}>${esc(x.nombre)}</option>`).join('')}</select></label></div>` : `<p>${t('Segunda persona')}: <strong>${esc(s.quien)}</strong></p>`}
    <div class="cifras-meta"><div class="panel"><span class="tenue pequeno">${t('Coinciden')}</span><strong>${parte(a.iguales, a.comparadas)}</strong><span>${t('{a} de {b} datos', { a: entero(a.iguales), b: entero(a.comparadas) })}</span></div>
      <div class="panel"><span class="tenue pequeno">${t('Desacuerdos')}</span><strong>${entero(a.desacuerdos)}</strong><span>${a.desacuerdos ? (a.sin_resolver ? t('{n} sin resolver', { n: entero(a.sin_resolver) }) : t('todos resueltos')) : ''}</span></div></div>
    ${suyo.habia ? aviso(t('Cuando {n} empezó, la primera persona ya tenía {c}. Si las había visto, dilo en el método: no fue independiente.', { n: esc(s.quien), c: tn(suyo.habia, 'celda', 'celdas') }), 'info') : ''}
    ${a.del_modelo ? aviso(t('En {n} el primer valor lo propuso el modelo y nadie lo ha revisado: ahí no se comparan dos personas.', { n: tn(a.del_modelo, 'dato', 'datos') }), 'info') : ''}
    ${a.falta_la_primera ? aviso(t('La primera persona aún no ha dado por buenos todos sus datos: {n}.', { n: tn(a.falta_la_primera, 'dato', 'datos') }), 'info') : ''}
    ${PROYECTO && !a.comparadas && seguir && mia() ? aviso(t('Cada estudio se compara cuando termines de sacar sus datos: hasta entonces no se enseña lo que sacó la otra persona.'), 'info') : ''}
    ${a.columnas.length ? `<div class="tabla-caja"><table class="tabla compacta"><thead><tr><th>${t('Columna')}</th><th class="cifra">${t('Datos')}</th><th class="cifra">${t('Coinciden')}</th><th>${t('Coeficiente')}</th></tr></thead><tbody>${a.columnas.map((c) => `<tr><th scope="row">${esc(t(c.nombre))}</th><td class="cifra">${entero(c.comparadas)}</td><td class="cifra">${parte(c.iguales, c.comparadas)}</td><td>${c.que ? `${COEF[c.que] === 'κ' ? 'κ' : t('CCI')} = ${dos(c.coeficiente)}${c.li === null ? '' : ` <span class="tenue">${tramo(dos(c.li), dos(c.ls))}</span>`}` : '<span class="tenue">—</span>'}</td></tr>`).join('')}</tbody></table></div>
      <p class="tenue pequeno">${t('El coeficiente sale con 10 datos o más: correlación intraclase (CCI, acuerdo absoluto) si son cifras, y kappa (κ) si son categorías. En texto libre, solo el porcentaje.')}</p>` : ''}
    ${a.comparadas && !a.sin_resolver ? `<div class="panel"><p class="tenue pequeno">${t('Para el método:')}</p><blockquote class="frase-fuente">${esc(a.frase)}</blockquote><button class="btn mini" data-accion="ext-copiar">${ico('copiar')}${t('Copiar')}</button></div>` : ''}
    ${s.como && a.sin_resolver ? `<p class="pequeno espacio-arriba">${t('Los resuelve')}: <strong>${t(MODOS[s.como])}${s.arbitro ? ` (${esc(s.arbitro)})` : ''}</strong> <button class="btn mini fantasma" data-accion="ext-como">${t('Cambiar')}</button></p>` : ''}
    ${resueltos ? `<p><button class="enlace" data-accion="ext-todo">${s.todo ? t('Ocultar los resueltos') : t('Ver los resueltos ({n})', { n: entero(resueltos) })}</button></p>` : ''}
    ${quedan.map(desacuerdo).join('')}`;
  $('#ext-quien')?.addEventListener('change', (e) => { Object.assign(s, { quien: e.target.value, como: '', arbitro: '' }); otraVez(); });
}
const FIN = { consenso: 'Se acordó por consenso:', tercera: 'Lo decidió una tercera persona:', una: 'Lo decidió una de las dos personas:', igual: 'Dicen lo mismo con otras palabras:', '': 'Quedó en:' };
const lado = (quien, x, k, d) => `<div class="lado"><p class="tenue pequeno">${esc(quien)}</p><p><strong>${esc(x.valor || t('no consta'))}</strong></p>${x.cita ? `<blockquote class="frase-fuente">${esc(x.cita)}</blockquote>` : ''}<div class="fila">${x.pagina || x.cita ? `<button class="btn mini fantasma" data-accion="ext-fuente" data-k="${k}">${ico('doc')}${x.pagina ? `${t('p.')} ${x.pagina}` : t('Ver la fuente')}</button>` : ''}${d.acordado ? '' : `<button class="btn mini" data-accion="ext-acordar" data-k="${k}">${ico('ok')}${t('Vale este')}</button>`}</div></div>`;
function desacuerdo(d) {
  const i = s.a.datos.indexOf(d);
  const f = d.acordado;
  return `<article class="panel contradiccion" data-i="${i}"><h3>${esc(d.estudio)} · ${esc(t(d.nombre))}</h3><div class="enfrentados">${lado(d.modelo ? t('Primera extracción (del modelo)') : t('Primera persona'), d.primera, 'primera', d)}${lado(s.quien, d.segunda, 'segunda', d)}</div>
    <div class="fila espacio-arriba">${f ? `<span class="pequeno">${t(FIN[f.como] || FIN[''])} <strong>${esc(f.valor || t('no consta'))}</strong>${f.quien ? ` · ${esc(f.quien)}` : ''}${f.razon ? ` <span class="tenue">${esc(f.razon)}</span>` : ''}</span><button class="btn mini fantasma" data-accion="ext-deshacer">${t('Deshacer')}</button>` : `<button class="btn mini" data-accion="ext-otro">${ico('editar')}${t('Otro valor')}</button>${d.cifras ? '' : `<button class="btn mini fantasma" data-accion="ext-igual">${t('Dicen lo mismo con otras palabras')}</button>`}`}</div></article>`;
}
/** Se pregunta una vez y vale para los siguientes, hasta que se cambie. */
async function quienResuelve() {
  const r = await pedir(t('¿Quién resuelve los desacuerdos?'), [{ nombre: 'como', etiqueta: t('Los resuelve'), tipo: 'lista', ancho: true, valor: s.como, opciones: Object.entries(MODOS).map(([k, x]) => [k, t(x)]) },
    ...(PROYECTO ? [] : [{ nombre: 'arbitro', etiqueta: t('Si es una sola persona, su nombre o sus iniciales'), valor: s.arbitro, extra: 'maxlength="80"' }])], t('Continuar'), { descripcion: t('Queda anotado en cada desacuerdo y sale en la frase para el método.') });
  if (r) Object.assign(s, { como: r.como, arbitro: r.como === 'consenso' ? '' : r.arbitro || '' });
  return r;
}
const suyo = (b) => s.a.datos[Number(b.closest('[data-i]').dataset.i)];
async function acordar(d, datos) {
  await api(`/api/matrices/${s.id}/pactado`, { metodo: 'PUT', datos: { documento: d.documento, columna: d.columna, ...datos } });
  s.a = await api(`/api/matrices/${s.id}/acuerdo?${q()}`);
  comparacion();
  ($('[data-accion=ext-acordar]') || $('[data-accion=ext-copiar]'))?.focus();
}
const resuelto = (x) => ({ valor: x.valor || '', cita: x.cita || '', pagina: x.pagina || null, razon: x.razon || '', como: s.como, quien: s.arbitro });
const quienEs = async () => (await pedir(t('Segunda persona'), [{ nombre: 'nombre', etiqueta: t('Su nombre o sus iniciales'), requerido: true }], t('Continuar'), { descripcion: t('Rellena las celdas en este mismo ordenador. No verá lo que has sacado tú.') }))?.nombre;

Object.assign(acciones, {
  'ext-empezar': async () => {
    const n = PROYECTO ? yo.persona.nombre : await quienEs();
    if (!n) return;
    if (PROYECTO && !(await confirmar(t('¿Sacar los datos de esta matriz a ciegas?'), t('Empezar'), t('Desde ahora no verás lo que sacaron las demás personas, estudio a estudio, hasta que saques tú los mismos datos.'), false))) return;
    await api(`/api/matrices/${s.id}/segundo`, { datos: { revisor: n } });
    Object.assign(s, { quien: n, sacando: true });
    await otraVez();
  },
  'ext-seguir': async () => { s.sacando = true; await otraVez(); },
  'ext-terminar': async () => { s.sacando = false; await otraVez(); },
  'ext-celda': (b) => abrir(Number(b.dataset.doc), b.dataset.col),
  'ext-guardar': async () => {
    const f = $('#ext-form');
    if (!f.valor.value.trim()) { f.valor.focus(); return; }
    await guardar({ valor: f.valor.value, cita: f.cita.value, pagina: Number(f.pagina.value) || null });
  },
  'ext-no-consta': () => guardar({ valor: '' }),
  'ext-quitar-dato': () => guardar({}),
  'ext-acordar': async (b) => { const d = suyo(b); if (!s.como && !(await quienResuelve())) return; await acordar(d, resuelto(d[b.dataset.k])); },
  'ext-otro': async (b) => {
    const d = suyo(b);
    if (!s.como && !(await quienResuelve())) return;
    const r = await pedir(t('Otro valor'), [{ nombre: 'valor', etiqueta: esc(t(d.nombre)), tipo: 'texto', filas: 2, valor: d.primera.valor }, { nombre: 'cita', etiqueta: t('Frase del artículo que lo dice'), tipo: 'texto', filas: 2 }, { nombre: 'pagina', etiqueta: t('Página'), tipo: 'number', extra: 'min="1"' }, { nombre: 'razon', etiqueta: t('Motivo (opcional)') }], t('Acordar'));
    if (r) await acordar(d, resuelto({ ...r, pagina: Number(r.pagina) || null }));
  },
  'ext-igual': async (b) => { const d = suyo(b); await acordar(d, { ...resuelto(d.primera), como: 'igual', quien: '' }); },
  'ext-deshacer': (b) => acordar(suyo(b), {}),
  'ext-como': async () => { if (await quienResuelve()) comparacion(); },
  'ext-todo': () => { s.todo = !s.todo; comparacion(); },
  'ext-copiar': () => copiar(s.a.frase),
  'ext-fuente': (b) => { const d = suyo(b); const x = d[b.dataset.k]; mostrarFuente($('#lectura'), { doc_id: d.documento, pagina: x.pagina, apoyo: x.cita }); },
  'ext-quitar': async () => {
    if (!(await confirmar(t('¿Quitar los datos que sacó {n}?', { n: s.quien }), t('Quitar'), `${t('Lo que ya se acordó se queda.')} ${PROYECTO ? t('Después verá la matriz entera y no podrá volver a empezar a ciegas.') : ''}`))) return;
    await api(`/api/matrices/${s.id}/segundo?${q()}`, { metodo: 'DELETE' });
    s.quien = '';
    await otraVez();
  },
});
