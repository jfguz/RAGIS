// RAGIS · Códigos: la segunda persona que codifica y su acuerdo, los códigos nuevos de cada entrevista y la historia del libro.
import { $, $$, api, avisar, aviso, celdaCsv, copiar, descargarTexto, dia, entero, esc, ico, pct, PROYECTO, puesto, t, tn, tramo, vacio } from '../js/base.js';
import { enArbol } from '../js/codigos.js';
import { yo } from '../js/compartido.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';
import { hueco, montar } from '../js/graficas.js';
import { como, dos, FIN, MODOS, quienResuelve } from './acuerdo.js';

const s = { c: null, r: null, x: null, v: [], como: '', arbitro: '', orden: '', filas: [] };
const UNIDADES = { frase: ['frase', 'frases'], parrafo: ['intervención', 'intervenciones'] };
const cuantas = (n, u) => tn(n, ...UNIDADES[u]);
const ruta = (x = '') => `/api/codigos/segundas${x && `/${x}`}`;
const volver = (a, texto) => `<a class="btn" href="#investigacion/codigos${a}">${ico('atras')}${texto}</a>`;
/** Con cuentas, cada cual codifica con la suya; en el modo personal, quien esté delante. */
const suya = (x) => !PROYECTO || x.persona === yo.persona.nombre;

export default async function codificacion(c, barra, [cual, id]) {
  s.c = c;
  barra.innerHTML = volver(cual === 'acuerdo' && id ? '/acuerdo' : '', cual === 'acuerdo' && id ? t('Segunda persona') : t('Códigos'));
  await ({ acuerdo: () => (id ? una(Number(id)) : lista()), nuevos, historia })[cual]();
}

// ------------------------------------------------------------------ las segundas codificaciones y su acuerdo
async function lista() {
  s.r = await api(ruta());
  const { segundas, medidas, entrevistas } = s.r;
  if (!s.c.isConnected) return;
  const boton = entrevistas.length ? `<button class="btn primario" data-accion="seg2-empezar">${ico('mas')}${t('Empezar')}</button>` : `<a class="btn" href="#investigacion/codigos">${t('Ir a Códigos')}</a>`;
  const porque = t('Otra persona codifica la misma entrevista sin ver tus códigos, y RAGIS dice en cuánto coinciden en cada uno. Es opcional: hay enfoques, como el análisis temático reflexivo de Braun y Clarke, que no lo recomiendan.');
  if (!segundas.length) { s.c.innerHTML = vacio('etiqueta', t('Nadie más ha codificado todavía'), porque, boton); return; }
  s.c.innerHTML = `<div class="barra"><p class="crece tenue sin-margen">${porque}</p>${boton}</div>
    ${segundas.map(ficha).join('')}
    ${Object.entries(medidas).map(([u, m]) => `<div class="panel espacio-arriba"><h2 class="sin-margen">${t('Acuerdo en cada código')}</h2>${tabla(m, u)}${metodo(u, m)}</div>`).join('')}`;
}
const ESTADO = { abierta: ['', 'codificando'], terminada: ['info', 'terminada, sin comparar'], comparada: ['ok', 'comparada'] };
function ficha(x) {
  const quedan = x.desacuerdos - x.resueltos;
  const quitar = `<button class="btn mini fantasma" data-accion="seg2-quitar">${t('Quitar')}</button>`;
  const botones = {
    abierta: () => (suya(x) ? `<a class="btn mini primario" href="#investigacion/codigos/acuerdo/${x.id}">${t('Codificar')}</a>${quitar}` : ''),
    terminada: () => `<button class="btn mini primario" data-accion="seg2-comparar">${t('Comparar')}</button>${suya(x) ? `<button class="btn mini fantasma" data-accion="seg2-abrir">${t('Seguir codificando')}</button>${quitar}` : ''}`,
    comparada: () => `<a class="btn mini" href="#investigacion/codigos/acuerdo/${x.id}">${t('Ver los desacuerdos')}</a><button class="btn mini fantasma" data-accion="${x.apartada ? 'seg2-contar' : 'seg2-apartar'}">${x.apartada ? t('Volver a contarla') : t('Apartar')}</button>`,
  };
  return `<article class="resultado" data-segunda="${x.id}"><div class="panel-cabeza"><h3><a href="#documento/${x.doc}">${esc(x.titulo)}</a></h3><span class="estado ${ESTADO[x.estado][0]}">${t(ESTADO[x.estado][1])}</span></div>
    <p class="tenue pequeno">${t('Segunda persona')}: ${esc(x.persona)}${x.primera ? ` · ${t('Primera persona')}: ${esc(x.primera)}` : ''} · ${x.estado === 'abierta' ? t('{a} de {b} con código', { a: entero(x.puestas), b: cuantas(x.unidades, x.unidad) }) : cuantas(x.unidades, x.unidad)}${x.fuera ? ` · ${t('sin lo que dice «{x}»', { x: esc(x.fuera) })}` : ''}</p>
    ${x.apartada ? aviso(`${t('No cuenta para el acuerdo:')} ${esc(x.apartada)}`, 'info') : ''}
    <div class="pie-resultado">${x.estado === 'comparada' ? `<span class="pequeno">${tn(x.desacuerdos, 'desacuerdo', 'desacuerdos')}${x.desacuerdos ? ` · ${quedan ? t('{n} sin resolver', { n: quedan }) : t('todos resueltos')}` : ''}</span>` : ''}<span class="crece"></span>${botones[x.estado]()}</div></article>`;
}
const LECTURA = { pocos: 'pocas unidades para fiarse', sin_variacion: 'no se puede calcular', desigual: 'coinciden en casi todo, pero sale tan pocas veces que la kappa baja con muy poco', pobre: 'pobre', regular: 'regular', bueno: 'bueno', excelente: 'excelente' };
const acuerdoDe = ([a, b, c, d]) => ((a + d) / (a + b + c + d)) * 100;
/** Las cuentas de cada código. Lo de los que cuelgan de él cuenta también para él. */
function tabla(m, u) {
  if (!m.codigos.length) return `<p>${t('Ninguna de las dos personas ha puesto códigos.')}</p>`;
  return `<p class="tenue pequeno">${t('En {n}: cuántas llevan el código para las dos personas o solo para una. Lo de los códigos que cuelgan de otro cuenta también para él.', { n: cuantas(m.unidades, u) })}</p><div class="tabla-caja"><table class="tabla compacta tabla-codigos"><thead><tr><th scope="col">${t('Código')}</th><th scope="col" class="num">${t('Las dos')}</th><th scope="col" class="num">${t('Solo la primera')}</th><th scope="col" class="num">${t('Solo la segunda')}</th><th scope="col" class="num">${t('Coinciden')}</th><th scope="col" class="num">${t('Kappa de Cohen')}</th><th scope="col">${t('Acuerdo')}</th></tr></thead>
    <tbody>${m.codigos.map((k) => `<tr><th scope="row">${esc(k.nombre)}</th><td class="num">${entero(k.tabla[0])}</td><td class="num">${entero(k.tabla[1])}</td><td class="num">${entero(k.tabla[2])}</td><td class="num">${pct(Math.round(acuerdoDe(k.tabla)))}</td><td class="num">${k.kappa === null ? '—' : `${dos(k.kappa)}${k.li === null ? '' : ` <span class="tenue">${tramo(dos(k.li), dos(k.ls))}</span>`}`}</td><td>${t(LECTURA[k.lectura])}</td></tr>`).join('')}</tbody></table></div>`;
}
/** Lo que se escribe en el método: qué se comparó, cómo y con qué resultado, también lo que se apartó. */
function frase(u, m) {
  const { segundas, entrevistas, resueltos } = s.r;
  const suyas = segundas.filter((x) => x.estado === 'comparada' && x.unidad === u);
  const cuentan = suyas.filter((x) => !x.apartada);
  const personas = new Set(cuentan.map((x) => x.persona)).size;
  const v = { p: entero(personas), a: entero(cuentan.length), b: entero(entrevistas.length), n: cuantas(m.unidades, u) };
  const quien = personas === 1 ? t('Una segunda persona codificó de forma independiente {a} de {b} entrevistas ({n}), con el mismo libro de códigos.', v) : t('Otras {p} personas codificaron de forma independiente {a} de {b} entrevistas ({n}), con el mismo libro de códigos.', v);
  const k = m.unidades < 20 ? 0 : m.codigos.filter((x) => x.kappa !== null).length; // con menos, la kappa no dice nada
  const cifras = { u: t(UNIDADES[u][0]), k: tn(k, 'código', 'códigos'), a: dos(m.menor), b: dos(m.mayor), m: dos(m.mediana), p: entero(Math.min(...m.codigos.map((x) => Math.round(acuerdoDe(x.tabla))))), q: entero(Math.max(...m.codigos.map((x) => Math.round(acuerdoDe(x.tabla))))) };
  const cuanto = k && m.codigos.length === 1 ? t('El acuerdo se midió antes de hablar de los desacuerdos, con la {u} como unidad: coincidieron en el {p} % de las veces, con una kappa de Cohen de {m} ({k}).', cifras) : !k ? t('El acuerdo se comprobó código a código; la unidad fue la {u}.', cifras) : t('El acuerdo se midió antes de hablar de los desacuerdos, código a código, con la {u} como unidad: coincidieron entre el {p} % y el {q} % de las veces, con una kappa de Cohen de {a} a {b} (mediana, {m}; {k}).', cifras);
  const fuera = suyas.filter((x) => x.apartada);
  const aparte = fuera.length ? t('No se cuenta {n}: {x}.', { n: tn(fuera.length, 'segunda codificación', 'segundas codificaciones'), x: fuera.map((x) => x.apartada.replace(/\.$/, '')).join('; ') }) : '';
  return [quien, cuanto, como({ resueltos }), aparte].filter(Boolean).join(' ');
}
function metodo(u, m) {
  const quedan = s.r.segundas.filter((x) => x.estado === 'comparada' && !x.apartada).reduce((n, x) => n + x.desacuerdos - x.resueltos, 0);
  if (quedan) return `<p class="tenue pequeno espacio-arriba">${t('Cuando estén resueltos los desacuerdos ({n} todavía), aquí sale la frase para el método.', { n: entero(quedan) })}</p>`;
  return `<div class="espacio-arriba"><p class="tenue pequeno">${t('Para el método:')}</p><blockquote class="frase-fuente">${esc(frase(u, m))}</blockquote><button class="btn mini" data-accion="seg2-copiar" data-u="${u}">${ico('copiar')}${t('Copiar')}</button></div>`;
}

async function empezar() {
  s.r = await api(ruta()); // otra persona pudo añadir una entrevista con esta página abierta
  const libres = s.r.entrevistas.filter((e) => !s.r.segundas.some((x) => x.doc === e.id && !x.apartada));
  if (!libres.length) { avisar(t('Todas las entrevistas tienen ya una segunda codificación.')); return; }
  const r = await pedir(t('Segunda persona'), [
    { nombre: 'doc', etiqueta: t('Entrevista'), tipo: 'lista', ancho: true, opciones: libres.map((e) => [e.id, `${e.titulo}${e.codificada ? '' : ` (${t('aún sin códigos')})`}`]) },
    ...(PROYECTO ? [] : [{ nombre: 'persona', etiqueta: t('Quién codifica: su nombre o sus iniciales'), requerido: true, extra: 'maxlength="80"' }]),
    { nombre: 'unidad', etiqueta: t('Se compara'), tipo: 'lista', valor: 'parrafo', opciones: [['parrafo', t('cada intervención')], ['frase', t('cada frase')]] },
  ], t('Continuar'), { descripcion: PROYECTO ? t('Codificas con tu cuenta. Hasta que se compare, no ves cómo la codificó la otra persona, ni ella lo tuyo.') : t('Codifica en este mismo ordenador, sin abrir la entrevista en otra pestaña: ahí se ven los códigos de la primera persona.') });
  if (!r) return;
  const { voces } = await api(ruta(`voces/${r.doc}`));
  let fuera = '';
  if (voces.length) {
    const q = await pedir(t('¿Quién hace las preguntas?'), [{ nombre: 'fuera', etiqueta: t('Sus intervenciones no se codifican'), tipo: 'lista', ancho: true, opciones: [['', t('codificarlo todo')], ...voces.map(([v, n]) => [v, `${v} (${n})`])] }], t('Empezar'));
    if (!q) return;
    ({ fuera } = q);
  }
  const { id } = await api(ruta(), { datos: { doc: Number(r.doc), persona: r.persona || '', unidad: r.unidad, fuera } });
  location.hash = `#investigacion/codigos/acuerdo/${id}`;
}

// ------------------------------------------------------------------ codificar a ciegas
async function una(id) {
  const [x, { codigos }] = await Promise.all([api(ruta(id)), api('/api/codigos')]);
  Object.assign(s, { x, v: codigos });
  if (!s.c.isConnected) return;
  if (x.medida) { comparada(); return; }
  s.c.innerHTML = `<div class="barra"><p class="crece sin-margen">${t('Codifica {n}, sin ver los códigos de la primera persona.', { n: `<strong>${esc(x.persona)}</strong>` })} <span class="tenue">${esc(x.titulo)}</span></p>
      <button class="btn ${x.terminada ? '' : 'primario'}" data-accion="${x.terminada ? 'seg2-abrir' : 'seg2-terminar'}">${x.terminada ? t('Seguir codificando') : t('He terminado')}</button></div>
    ${x.terminada ? aviso(t('Terminada. Falta compararla con la de la primera persona.'), 'info') : `<p class="tenue pequeno">${t('Abre cada parte y marca sus códigos. Las que no lleven ninguno, déjalas como están. Se guarda solo.')}</p>`}
    <div class="unidades">${x.unidades.map((u, i) => { const h = `<span class="texto">${esc(u.texto)}</span> <span class="puestos">${puestos(u.codigos)}</span>`; return x.terminada ? `<div class="unidad">${h}</div>` : `<details class="unidad" data-i="${i}"><summary>${h}</summary></details>`; }).join('')}</div>`;
  $$('details.unidad', s.c).forEach((d) => d.addEventListener('toggle', () => abrirUnidad(d)));
}
const nombre = (id) => s.v.find((k) => k.id === id)?.nombre || '';
const puestos = (ids) => ids.map((id) => `<span class="chip codigo-chip c${s.v.find((k) => k.id === id)?.color || 0}">${esc(nombre(id))}</span>`).join('');
/** Los códigos se pintan al abrir: con cien partes y cincuenta códigos serían cinco mil casillas. */
function abrirUnidad(d) {
  if (!d.open) return;
  $$('details.unidad[open]', s.c).forEach((o) => { if (o !== d) o.open = false; });
  if ($('.lista-elegir', d)) return;
  const u = s.x.unidades[d.dataset.i];
  d.insertAdjacentHTML('beforeend', `<div class="lista-elegir" role="group" aria-label="${t('Códigos')}">${enArbol(s.v).map((k) => `<label class="en-linea nivel-${Math.min(4, k.nivel)}"><input type="checkbox" value="${k.id}" ${u.codigos.includes(k.id) ? 'checked' : ''}><span class="punto-color c${k.color || 0}"></span><span>${esc(k.nombre)}${k.descripcion ? ` <small class="tenue">${esc(k.descripcion)}</small>` : ''}</span></label>`).join('')}</div>
    ${Number(d.dataset.i) + 1 < s.x.unidades.length ? `<button class="btn mini" data-accion="seg2-siguiente">${t('Siguiente')}</button>` : ''}`);
  $('.lista-elegir', d).addEventListener('change', async (e) => {
    const codigos = $$('input:checked', d).map((k) => Number(k.value));
    try {
      await api(ruta(`${s.x.id}/unidad`), { metodo: 'PUT', datos: { unidad: Number(d.dataset.i), codigos } });
      u.codigos = codigos;
      $('.puestos', d).innerHTML = puestos(codigos);
    } catch (err) { e.target.checked = !e.target.checked; avisar(err.message, 'error'); }
  });
}

// ------------------------------------------------------------------ los desacuerdos, lado a lado
function comparada() {
  const { x } = s;
  const de = (ids) => (ids || []).map((id) => `<span class="chip">${esc(x.nombres[id] || '')}</span>`).join('') || `<span class="tenue">${t('ningún código')}</span>`;
  s.c.innerHTML = `<h2>${esc(x.titulo)}</h2><div class="panel">${tabla(x.medida, x.unidad)}<p class="tenue pequeno espacio-arriba">${t('Estas cifras se guardaron al comparar. Resolver los desacuerdos, o cambiar los códigos después, no las mueve.')}</p></div>
    ${x.tarde.length ? aviso(`${t('No se comparan, porque se crearon cuando la segunda persona ya había terminado:')} ${x.tarde.map(esc).join(', ')}.`, 'info') : ''}
    ${s.como ? `<p class="pequeno espacio-arriba">${t('Los resuelve')}: <strong>${t(MODOS[s.como])}${s.arbitro ? ` (${esc(s.arbitro)})` : ''}</strong> <button class="btn mini fantasma" data-accion="seg2-como">${t('Cambiar')}</button></p>` : ''}
    <h2>${x.desacuerdos.length ? t('Desacuerdos') : t('No hay desacuerdos')}</h2>
    ${x.desacuerdos.map((d) => `<article class="resultado" data-unidad="${d.unidad}"><div class="texto">${esc(d.texto)}</div>
      <dl class="lado-a-lado"><div><dt>${x.primera ? esc(x.primera) : t('Primera persona')}</dt><dd>${de(d.primera)}</dd></div><div><dt>${esc(x.persona)}</dt><dd>${de(d.segunda)}</dd></div></dl>
      ${d.casos.map((k) => caso(k, x)).join('')}</article>`).join('')}`;
}
function caso(k, x) {
  const n = `<strong>${esc(x.nombres[k.codigo] || '')}</strong>`;
  if (k.decision) {
    return `<div class="pie-resultado" data-codigo="${k.codigo}"><span class="pequeno">${n}: ${k.decision === 'si' ? t('lo lleva') : t('no lo lleva')}. ${t(FIN[k.como]).replace(/:$/, '')}${k.quien ? ` (${esc(k.quien)})` : ''}. ${esc(k.razon)}${k.a_mano ? ` ${t('Su recorte coge también otras partes: quítale el código en la entrevista.')}` : ''}</span><span class="crece"></span><button class="btn mini fantasma" data-accion="seg2-resolver" data-d="">${t('Deshacer')}</button></div>`;
  }
  return `<div class="pie-resultado" data-codigo="${k.codigo}"><span class="pequeno">${n}, ${k.de === 1 ? t('solo la primera persona') : t('solo la segunda persona')}</span><input class="crece" maxlength="1000" placeholder="${t('Por qué (opcional)')}" aria-label="${t('Por qué (opcional)')}: ${esc(x.nombres[k.codigo] || '')}">
    <button class="btn mini" data-accion="seg2-resolver" data-d="si">${t('Lo lleva')}</button><button class="btn mini" data-accion="seg2-resolver" data-d="no">${t('No lo lleva')}</button></div>`;
}
async function resolver(b) {
  const decision = b.dataset.d;
  const pie = b.closest('[data-codigo]');
  const razon = $('input', pie)?.value.trim() || '';
  if (decision && !s.como && !(await quienResuelve(s))) return;
  const [unidad, codigo] = [Number(b.closest('[data-unidad]').dataset.unidad), Number(pie.dataset.codigo)];
  await api(ruta(`${s.x.id}/acuerdo`), { metodo: 'PUT', datos: { unidad, codigo, decision, razon, como: decision && s.como, quien: decision && s.arbitro } });
  s.x = await api(ruta(s.x.id));
  comparada();
  $(`[data-unidad="${unidad}"] [data-codigo="${codigo}"] button`)?.focus();
}
const estado = (id, nuevo, razon = '') => api(ruta(`${id}/estado`), { metodo: 'PUT', datos: { estado: nuevo, razon } });
const cual = (b) => Number(b.closest('[data-segunda]')?.dataset.segunda) || s.x.id;

// ------------------------------------------------------------------ códigos nuevos en cada entrevista
async function nuevos() {
  const r = await api(`/api/codigos/saturacion?orden=${s.orden}`);
  if (!s.c.isConnected) return;
  const v = r.entrevistas;
  if (!v.length) { s.c.innerHTML = vacio('etiqueta', t('Ninguna entrevista tiene códigos todavía'), t('Cuando codifiques las primeras, aquí verás cuántos códigos nuevos aporta cada una.'), `<a class="btn" href="#investigacion/codigos">${t('Ir a Códigos')}</a>`); return; }
  const g = { tipo: 'barras', titulo: t('Códigos que aparecen por primera vez en cada entrevista'), nombres: v.map((x) => x.titulo), valores: v.map((x) => x.nuevos.length) };
  s.filas = [[t('Entrevista'), t('Códigos'), t('Nuevos'), t('Acumulados'), t('Cuáles son nuevos')], ...v.map((x) => [x.titulo, x.codigos, x.nuevos.length, x.acumulados, x.nuevos.join('; ')])];
  s.c.innerHTML = `<div class="barra"><div class="segmentado" role="group" aria-label="${t('Orden de las entrevistas')}">${[['', 'Como se añadieron'], ['titulo', 'Por su título']].map(([k, n]) => `<button data-accion="seg2-orden" data-o="${k}" ${puesto(k === s.orden)}>${t(n)}</button>`).join('')}</div><span class="crece"></span>${csv('codigos_por_entrevista')}</div>
    <p>${t('Son cuentas para decidir si hacen falta más entrevistas; no lo deciden. Cambian con el orden y con los códigos que tengas hoy, y no dicen si cada código está ya bien comprendido.')}</p>
    ${hueco(g, 0)}
    <div class="tabla-caja espacio-arriba"><table class="tabla compacta tabla-codigos"><thead><tr>${s.filas[0].map((n, i) => `<th scope="col" ${i > 0 && i < 4 ? 'class="num"' : ''}>${n}</th>`).join('')}</tr></thead><tbody>${v.map((x) => `<tr><th scope="row"><a href="#documento/${x.id}">${esc(x.titulo)}</a></th><td class="num">${entero(x.codigos)}</td><td class="num">${entero(x.nuevos.length)}</td><td class="num">${entero(x.acumulados)}</td><td>${x.nuevos.map(esc).join(' · ') || '—'}</td></tr>`).join('')}</tbody></table></div>
    ${r.sin_codificar.length ? aviso(`${t('Sin ningún código todavía, y por eso fuera de la cuenta:')} ${r.sin_codificar.map((x) => esc(x.titulo)).join(', ')}.`, 'info') : ''}
    ${r.sin_usar ? `<p class="tenue pequeno espacio-arriba">${t('Códigos que no están en ninguna entrevista: {n}.', { n: entero(r.sin_usar) })}</p>` : ''}`;
  montar(s.c, [g]);
}
const csv = (n) => `<button class="btn mini" data-accion="seg2-csv" data-n="${n}">${ico('bajar')}CSV</button>`;

// ------------------------------------------------------------------ la historia del libro de códigos
const comillas = (x) => (x ? `«${x}»` : t('(vacío)'));
/** Qué le pasó, sin formato: vale para la pantalla y para el CSV. */
const quePaso = (h) => ({
  creado: () => `${t('Creado')}${h.despues ? `: ${h.despues}` : ''}`,
  nombre: () => t('Cambió de nombre: de {a} a {b}', { a: comillas(h.antes), b: comillas(h.despues) }),
  definicion: () => t('Cambió de definición: de {a} a {b}', { a: comillas(h.antes), b: comillas(h.despues) }),
  sitio: () => t('Cambió de sitio: de {a} a {b}', { a: comillas(h.antes), b: comillas(h.despues) }),
  unido: () => t('Unido a {b}, con {n}', { b: comillas(h.despues), n: tn(h.recortes, 'recorte', 'recortes') }),
  dividido: () => t('Dividido: {b} se lleva {n}', { b: comillas(h.despues), n: tn(h.recortes, 'recorte', 'recortes') }),
  borrado: () => t('Borrado: lo llevaban {n}', { n: tn(h.recortes, 'recorte', 'recortes') }),
}[h.que] || (() => h.que))();
async function historia() {
  const { historia: v } = await api('/api/codigos/historia');
  if (!s.c.isConnected) return;
  if (!v.length) { s.c.innerHTML = vacio('reloj', t('Aún no hay códigos'), t('Aquí quedará cuándo se creó, cambió, unió, dividió o borró cada código, y por qué si lo dices.')); return; }
  const con = v.some((h) => h.persona);
  s.filas = [[t('Fecha'), t('Código'), t('Qué cambió'), t('Por qué'), ...(con ? [t('Quién')] : [])], ...v.map((h) => [dia(h.fecha), h.codigo, quePaso(h), h.porque, ...(con ? [h.persona] : [])])];
  s.c.innerHTML = `<div class="barra"><p class="crece tenue sin-margen">${t('Cómo ha ido cambiando el libro de códigos, de lo último a lo primero. De lo anterior a esta versión de RAGIS solo consta cuándo se creó cada código.')}</p>${csv('historia_de_los_codigos')}</div>
    <div class="tabla-caja"><table class="tabla compacta tabla-codigos"><thead><tr>${s.filas[0].map((n) => `<th scope="col">${n}</th>`).join('')}</tr></thead><tbody>${s.filas.slice(1).map((f) => `<tr>${f.map((x, i) => (i === 1 ? `<th scope="row">${esc(x)}</th>` : `<td>${esc(x)}</td>`)).join('')}</tr>`).join('')}</tbody></table></div>`;
}

Object.assign(acciones, {
  'seg2-empezar': empezar,
  'seg2-siguiente': (b) => { const d = b.closest('details').nextElementSibling; d.open = true; $('summary', d).focus(); },
  'seg2-terminar': async () => { await estado(s.x.id, 'terminada'); avisar(t('Terminada.'), 'ok'); location.hash = '#investigacion/codigos/acuerdo'; },
  'seg2-abrir': async (b) => { const id = cual(b); await estado(id, 'abierta'); if (location.hash.endsWith(`/${id}`)) await una(id); else location.hash = `#investigacion/codigos/acuerdo/${id}`; },
  'seg2-comparar': async (b) => {
    if (!(await confirmar(t('¿Comparar las dos codificaciones?'), t('Comparar'), t('Se guarda lo que puso cada persona y se mide el acuerdo. Lo que se cambie después ya no lo mueve.'), false))) return;
    const id = cual(b);
    await estado(id, 'comparada');
    location.hash = `#investigacion/codigos/acuerdo/${id}`;
  },
  'seg2-apartar': async (b) => { const r = await pedir(t('Apartar esta codificación'), [{ nombre: 'razon', etiqueta: t('Por qué'), requerido: true, ancho: true, extra: 'maxlength="500"' }], t('Apartar'), { descripcion: t('Deja de contar para el acuerdo, y el método dirá que se apartó y por qué. No se borra.') }); if (r) { await estado(cual(b), 'apartada', r.razon); await lista(); } },
  'seg2-contar': async (b) => { await estado(cual(b), 'contada'); await lista(); },
  'seg2-quitar': async (b) => { if (!(await confirmar(t('¿Quitar esta codificación?'), t('Quitar'), PROYECTO ? t('Se pierden los códigos que ha puesto la segunda persona, que verá lo de la primera y ya no podrá volver a codificarla.') : t('Se pierden los códigos que ha puesto la segunda persona. Los de la primera no se tocan.')))) return; await api(ruta(cual(b)), { metodo: 'DELETE' }); await lista(); },
  'seg2-resolver': resolver,
  'seg2-como': async () => { if (await quienResuelve(s)) comparada(); },
  'seg2-copiar': (b) => copiar(frase(b.dataset.u, s.r.medidas[b.dataset.u])),
  'seg2-orden': async (b) => { s.orden = b.dataset.o; await nuevos(); $(`[data-accion="seg2-orden"][data-o="${s.orden}"]`)?.focus(); },
  'seg2-csv': (b) => descargarTexto(`${b.dataset.n}.csv`, `\ufeff${s.filas.map((f) => f.map(celdaCsv).join(',')).join('\n')}\n`, 'text/csv'),
});
