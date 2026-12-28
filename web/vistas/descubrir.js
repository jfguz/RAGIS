// RAGIS · Descubrir: a partir de unos artículos semilla, otros relacionados con ellos por sus citas. Cada uno dice por qué sale,
// con números que se pueden comprobar. Lo consultado se guarda: volver a abrir una colección no vuelve a preguntarlo.
import { $, $$, api, autoria, avisar, aviso, cabecera, dia, entero, esc, ESQUELETO, ico, menu, normal, repintar, t, tn, tServidor, vacio } from '../js/base.js';
import { acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { puedo } from '../js/compartido.js';
import { IDIOMAS, TIPOS } from '../js/ficha.js';
import { controles, lienzo } from '../js/lienzo.js';
import { abierta, anadir, cerrarPanel, mostrar, retractada } from '../js/obra.js';
import { entrarEn, salirDe } from '../js/teclado.js';

const VISTAS = [['', 'Lista'], ['mapa', 'Mapa'], ['autores', 'Por autor'], ['tiempo', 'Línea de tiempo'], ['descartadas', 'Descartados']];
const DE_UNA_VEZ = 50;
const EN_EL_MAPA = 60;
const s = { id: 0, vista: '', colecciones: [], d: null, fuera: [], sel: new Set(), facetas: {}, cuantas: DE_UNA_VEZ, tareas: {}, red: null, mapa: null, porAnio: false, abrir: '' };

/** Las dos partes de Literatura. */
export const partes = (cual) => `<nav class="segmentado pestanas-mapa" aria-label="${t('Partes')}">${[['', 'Buscar'], ['descubrir', 'Descubrir']].map(([k, n]) => `<a href="#literatura${k && `/${k}`}" class="${k === cual ? 'activo' : ''}"${k === cual ? ' aria-current="page"' : ''}>${t(n)}</a>`).join('')}</nav>`;

export default async function descubrir(v, arg) {
  const [, id, vista = ''] = arg.split('/');
  const r = await api('/api/descubrir');
  s.colecciones = r.colecciones;
  const cual = r.colecciones.find((x) => x.id === Number(id || s.id)) || r.colecciones[0];
  if (cual?.id !== s.id) { Object.assign(s, { id: cual?.id || 0, facetas: {}, cuantas: DE_UNA_VEZ, d: null }); s.sel.clear(); }
  s.vista = VISTAS.some(([k]) => k === vista) ? vista : '';
  v.classList.add('ancha');
  v.innerHTML = `${cabecera(t('Literatura'), t('Elige unos artículos y salen otros relacionados por sus citas. Solo salen de tu equipo los identificadores.'), s.id && puedo('biblioteca') ? `<button class="btn primario" data-accion="des-nueva">${ico('mas')}${t('Colección nueva')}</button>` : '')}${partes('descubrir')}
    ${r.sin_red ? aviso(`${t('El modo sin red está puesto: se ve lo que ya estaba guardado.')} <a href="#ajustes/literatura">${t('Ajustes')}</a>`, 'info') : ''}
    ${s.id ? `<div class="codigos-dos" id="des-dos"><aside class="panel" id="des-lado" aria-label="${t('Colecciones')}"></aside><div class="dos-paneles" id="paneles-des"><section class="panel-lista" id="des-cuerpo" aria-label="${t('Resultados')}">${ESQUELETO}</section><aside class="panel-lectura" id="lectura" aria-label="${t('Lectura')}" hidden></aside></div></div><div id="barra-seleccion" class="barra-seleccion" hidden></div>`
    : vacio('red', t('Empieza por los artículos que ya conoces'), t('Con uno basta; con cinco o seis del mismo tema sale mejor. Se guardan juntos como una colección.'), `${puedo('biblioteca') ? `<button class="btn primario" data-accion="des-nueva">${ico('mas')}${t('Escribir sus DOI')}</button>` : ''}<a class="btn" href="#biblioteca">${t('Elegirlos en la Biblioteca')}</a>`)}`;
  if (!s.id) return;
  const { tareas } = await api('/api/tareas');
  const mia = tareas.find((x) => x.estado === 'en curso' && x.nombre === `Relacionados con «${cual.nombre}»`);
  if (mia && !s.tareas[s.id]) vigilarTarea(s.id, mia.id);
  await cargar();
}

async function cargar() {
  const id = s.id;
  const [d, f] = await Promise.all([api(`/api/descubrir/${id}`), s.vista === 'descartadas' ? api(`/api/descubrir/${id}/descartes`) : { obras: [] }]);
  if (id !== s.id || !$('#des-cuerpo')) return;
  const ahora = new Set(d.obras.map((o) => o.obra));
  for (const x of s.sel) if (!ahora.has(x)) s.sel.delete(x);
  s.d = d;
  s.fuera = f.obras;
  lado();
  pintar();
  if (s.abrir) { const o = s.abrir; s.abrir = ''; abrirObra(o); }
}
const recargar = async () => { s.colecciones = (await api('/api/descubrir')).colecciones; await cargar(); };

// ------------------------------------------------------------------ por qué sale cada una
/** Una frase por cada relación con las semillas. */
function porque(o) {
  const { la_citan: a, cita_a: b, junto_a: j, comparte_con: c, compartidas } = o.motivos;
  const total = s.d.semillas.length;
  const una = total === 1;
  const refs = tn(compartidas, 'referencia', 'referencias');
  const veces = j.length ? tn(Math.max(...j.map((x) => x[1])), 'vez', 'veces') : '';
  return [
    a.length && (una ? t('Lo cita tu artículo') : t(a.length === 1 ? 'Lo cita {a} de tus {b} artículos' : 'Lo citan {a} de tus {b} artículos', { a: a.length, b: total })),
    b.length && (una ? t('Cita a tu artículo') : t('Cita a {a} de tus {b} artículos', { a: b.length, b: total })),
    c.length && (una ? t('Comparte {k} con tu artículo', { k: refs }) : t('Comparte {k} con {a} de ellos', { k: refs, a: c.length })),
    j.length && (una ? t('Se cita junto a tu artículo: {k}', { k: veces }) : t(j.length === 1 ? 'Se cita junto a {a} de ellos: {k}' : 'Se cita junto a {a} de ellos: hasta {k} con uno', { k: veces, a: j.length })),
  ].filter(Boolean);
}
/** Con cuál de las semillas y cuánto, para comprobarlo. */
function detalle(o) {
  const { la_citan: a, cita_a: b, junto_a: j, comparte_con: c } = o.motivos;
  const de = (l, i) => l.find((x) => x[0] === i)?.[1];
  return s.d.semillas.filter((x) => x.puesto != null).map((x) => {
    const i = x.puesto;
    const v = [a.includes(i) && t('lo cita'), b.includes(i) && t('lo cita este'), de(c, i) && t('comparten {k}', { k: tn(de(c, i), 'referencia', 'referencias') }), de(j, i) && t('{k} los citan juntos', { k: tn(de(j, i), 'obra', 'obras') })].filter(Boolean);
    return v.length ? `<li><strong>${esc(x.titulo)}</strong>: ${v.join(' · ')}</li>` : '';
  }).join('');
}
const motivos = (o) => `<p class="motivos-obra">${ico('red')}<span>${porque(o).map(esc).join(' · ')}</span></p>`;

// ------------------------------------------------------------------ las colecciones y sus semillas
const ESTADOS = { '': 'sin consultar', crossref: 'solo se conocen sus referencias, por Crossref', sin_id: 'sin DOI ni otro identificador', no_esta: 'no está en OpenAlex', error: 'no se pudo consultar', sin_citas: 'OpenAlex no tiene ni citas ni referencias suyas' };
const SIN_DATOS = ['sin_id', 'no_esta', 'sin_citas', 'error'];
function lado() {
  const { semillas } = s.d;
  const c = $('#des-lado');
  const abiertas = $('.semillas', c)?.open ?? matchMedia('(min-width: 901px)').matches;
  repintar(c, `<h2>${t('Colecciones')}</h2><ul class="lista">${s.colecciones.map((x) => `<li class="${x.id === s.id ? 'activo' : ''}"><a href="#literatura/descubrir/${x.id}"${x.id === s.id ? ' aria-current="true"' : ''}><strong>${esc(x.nombre)}</strong></a>${x.nuevas ? ` <a class="estado ok" href="#literatura/novedades/${x.vigilancia}">${tn(x.nuevas, 'nueva', 'nuevas')}</a>` : ''}<div class="tenue pequeno">${tn(x.semillas, 'semilla', 'semillas')}${x.consultada ? ` · ${dia(x.consultada)}` : ''}</div></li>`).join('')}</ul>
    <details class="semillas" ${abiertas ? 'open' : ''}><summary><h2>${t('Semillas')} (${semillas.length})</h2></summary><ul class="lista">${semillas.map((x) => `<li><div class="fila"><span class="crece">${x.documento ? `<a href="#documento/${x.documento}">${esc(x.titulo)}</a>` : esc(x.titulo)}</span>${puedo('biblioteca') ? `<button class="btn mini fantasma icono" data-accion="des-quitar" data-id="${x.id}" aria-label="${t('Quitar de las semillas')}: ${esc(x.titulo)}">${ico('cerrar')}</button>` : ''}</div>
      <div class="tenue pequeno">${esc(autoria(x))}</div>${x.retractado ? `<span class="estado error">${ico('alerta')}${t('retractada')}</span>` : ''}${ESTADOS[x.estado] ? `<span class="estado ${x.estado ? 'aviso' : ''}">${t(ESTADOS[x.estado])}</span>` : ''}</li>`).join('')}</ul>
      ${puedo('biblioteca') ? `<button class="btn mini" data-accion="des-sembrar">${ico('mas')}${t('Añadir por DOI')}</button> <a class="btn mini fantasma" href="#biblioteca">${t('Elegir en la Biblioteca')}</a>` : ''}</details>`);
}

// ------------------------------------------------------------------ filtros
const quinquenio = (a) => (a ? `${Math.floor(a / 5) * 5}–${Math.floor(a / 5) * 5 + 4}` : t('sin año'));
const FACETAS = { anio: ['Año', (o) => quinquenio(o.anio)], idioma: ['Idioma', (o) => (o.idioma ? t(IDIOMAS[o.idioma] || o.idioma) : t('sin dato'))], tipo: ['Tipo', (o) => t(TIPOS[o.tipo] || 'Otro')] };
const SI_NO = { abierto: ['Acceso abierto', (o) => o.abierto], nuevas: ['Ocultar los que ya tengo', (o) => !o.en_biblioteca] };
const pasa = (o, salvo) => Object.entries(s.facetas).every(([k, x]) => k === salvo || (SI_NO[k] ? !x || SI_NO[k][1](o) : !x.size || x.has(FACETAS[k][1](o))));
const visibles = () => s.d.obras.filter((o) => pasa(o));
const conFiltros = () => Object.values(s.facetas).some((x) => x === true || x.size);
function filtros() {
  const menus = Object.entries(FACETAS).map(([k, [n, de]]) => {
    const cuenta = new Map();
    for (const o of s.d.obras.filter((x) => pasa(x, k))) cuenta.set(de(o), (cuenta.get(de(o)) || 0) + 1);
    const puestas = s.facetas[k] || new Set();
    if (cuenta.size < 2 && !puestas.size) return '';
    return menu(`${t(n)}${puestas.size ? ` · ${puestas.size}` : ''}`, [...cuenta].sort((a, b) => (k === 'anio' ? b[0].localeCompare(a[0]) : b[1] - a[1])).slice(0, 16).map(([x, q]) => `<label class="opcion"><input type="checkbox" data-faceta="${k}" value="${esc(x)}" ${puestas.has(x) ? 'checked' : ''}><span class="crece">${esc(x)}</span><small>${q}</small></label>`).join(''), `btn mini ${puestas.size ? 'suave' : ''}`);
  }).join('');
  return `<div class="fila facetas">${menus}${Object.entries(SI_NO).map(([k, [n]]) => `<label class="pastilla"><input type="checkbox" data-faceta="${k}" ${s.facetas[k] ? 'checked' : ''}>${t(n)}</label>`).join('')}</div>`;
}

// ------------------------------------------------------------------ la colección abierta
function pintar() {
  const c = $('#des-cuerpo');
  if (!c || !s.d) return;
  const { d } = s;
  const mia = puedo('biblioteca');
  const sin = d.semillas.filter((x) => SIN_DATOS.includes(x.estado));
  const boton = !mia || s.tareas[s.id] ? '' : d.pendiente || !d.consultada ? `<button class="btn primario" data-accion="des-buscar">${ico('buscar')}${t(d.consultada ? 'Buscar con los cambios' : 'Buscar relacionados')}</button>` : '';
  const mas = mia ? menu(t('Más'), `${d.consultada ? `<button class="opcion" data-accion="des-buscar" data-todo="1">${ico('reloj')}<span>${t('Volver a consultarlo todo')}<small>${t('Consultado el {d}', { d: dia(d.consultada) })}</small></span></button>` : ''}<button class="opcion" data-accion="des-nombre">${ico('editar')}${t('Cambiar el nombre')}</button><button class="opcion" data-accion="des-borrar">${ico('borrar')}${t('Borrar la colección')}</button>`, 'btn mini', 'derecha') : '';
  const avisos = !mia || !d.consultada ? '' : d.vigilancia ? `<a class="btn mini" href="#literatura/novedades/${d.vigilancia}">${ico('reloj')}${t('Ver sus novedades')}</a><button class="btn mini fantasma" data-accion="des-callar">${t('Dejar de avisar')}</button>` : `<button class="btn mini" data-accion="des-avisar">${ico('reloj')}${t('Avisarme de lo nuevo')}</button>`;
  repintar(c, `<div class="barra"><h2 class="crece">${esc(d.nombre)}</h2>${boton}${avisos}${mas}</div><div id="des-avance"></div>
    ${d.aviso ? aviso(esc(tServidor(d.aviso)), 'info') : ''}${sin.length ? aviso(`${t('Sin datos para buscar a partir de:')} ${sin.map((x) => `<strong>${esc(x.titulo)}</strong> (${t(ESTADOS[x.estado])})`).join(', ')}. ${sin.length < d.semillas.length ? t('Se siguió con las demás.') : ''}`) : ''}
    ${d.consultada || d.obras.length || d.descartadas ? `<nav class="segmentado pestanas-mapa" aria-label="${t('Cómo verlo')}">${VISTAS.map(([k, n]) => `<a href="#literatura/descubrir/${s.id}${k && `/${k}`}" class="${k === s.vista ? 'activo' : ''}"${k === s.vista ? ' aria-current="page"' : ''}>${t(n)}${k === 'descartadas' && d.descartadas ? ` (${d.descartadas})` : ''}</a>`).join('')}</nav>${s.vista === 'descartadas' || !d.obras.length ? '' : filtros()}<div id="des-vista"></div>`
    : s.tareas[s.id] ? '' : vacio('buscar', t('Aún no se ha buscado'), t('Se pregunta a OpenAlex qué citan tus artículos, quién los cita y con quién se citan. Suele tardar menos de un minuto.'))}`);
  avance();
  if ($('#des-vista')) ({ '': lista, mapa, autores, tiempo, descartadas })[s.vista]($('#des-vista'));
  $$('[data-faceta]', c).forEach((x) => { x.onchange = () => {
    const k = x.dataset.faceta;
    if (SI_NO[k]) s.facetas[k] = x.checked; else { s.facetas[k] ||= new Set(); if (x.checked) s.facetas[k].add(x.value); else s.facetas[k].delete(x.value); }
    s.cuantas = DE_UNA_VEZ;
    pintar();
    // el menú sigue abierto, y el teclado en la misma casilla
    const y = $$('[data-faceta]', c).find((z) => z.dataset.faceta === k && z.value === x.value);
    if (y?.closest('details')) y.closest('details').open = true;
    y?.focus({ preventScroll: true });
  }; });
  seleccion();
}
const nada = () => (s.d.obras.length ? vacio('filtro', t('Ningún artículo cumple esos filtros'), '', `<button class="btn" data-accion="des-sin-filtros">${t('Quitar los filtros')}</button>`) : vacio('red', t('No salió ningún artículo relacionado'), t('Las semillas no tienen citas ni referencias conocidas. Prueba con otras, mejor en revistas con DOI.')));
const botones = (o) => (!puedo('biblioteca') ? '' : `<div class="fila acciones-obra">${o.en_biblioteca ? '' : `<button class="btn mini" data-accion="des-anadir" data-obra="${esc(o.obra)}">${ico('mas')}${t('Añadir a la biblioteca')}</button>`}<button class="btn mini fantasma" data-accion="des-explorar" data-obra="${esc(o.obra)}">${ico('red')}${t('Explorar desde aquí')}</button><button class="btn mini fantasma" data-accion="des-descartar" data-obra="${esc(o.obra)}">${ico('cerrar')}${t('Descartar')}</button></div>`);
const datos = (o) => [
  o.citas ? `<span>${tn(o.citas, 'cita', 'citas')}</span>` : '', o.abierto ? `<span class="estado ok">${t('acceso abierto')}</span>` : '', o.preprint ? '<span class="estado">preprint</span>' : '',
  o.tipo !== 'article' ? `<span class="estado info">${t(TIPOS[o.tipo] || 'Otro')}</span>` : '', o.en_biblioteca ? `<a class="estado ok" href="#documento/${o.en_biblioteca}">${ico('ok')}${t('en tu biblioteca')}</a>` : '',
].join('');
const quien = (o) => `${esc(autoria(o) || t('Sin autor'))}${o.revista ? ` · <em>${esc(o.revista)}</em>` : ''}`;
const tarjeta = (o) => `<article class="obra ${o.retractado ? 'retractada' : ''} ${abierta()?.obra === o.obra ? 'abierta' : ''}" data-obra="${esc(o.obra)}">
    <input type="checkbox" class="sel-obra" ${s.sel.has(o.obra) ? 'checked' : ''} aria-label="${t('Elegir')}: ${esc(o.titulo)}">
    <div class="datos-obra"><h3><button class="enlace" data-accion="des-abrir" data-obra="${esc(o.obra)}">${esc(o.titulo)}</button></h3><div class="meta">${quien(o)}</div>${retractada(o)}${motivos(o)}
      <details class="comprobar" data-obra="${esc(o.obra)}"><summary>${t('Con cuáles')}</summary><ul></ul></details><div class="fila meta">${datos(o)}</div>${botones(o)}</div></article>`;

function lista(c) {
  const v = visibles();
  c.innerHTML = !v.length ? nada() : `<div class="fila cuenta-lit"><label class="en-linea pequeno"><input type="checkbox" id="des-todas" ${v.every((o) => s.sel.has(o.obra)) ? 'checked' : ''}> ${v.length === s.d.obras.length ? tn(v.length, 'artículo', 'artículos') : t('{a} de {b} artículos', { a: entero(v.length), b: entero(s.d.obras.length) })}</label><span class="tenue pequeno">${t('Primero, los más cercanos a tus semillas')}</span></div>
    ${v.slice(0, s.cuantas).map(tarjeta).join('')}${v.length > s.cuantas ? `<div class="barra centrada"><button class="btn" data-accion="des-mas">${t('Mostrar más')}</button></div>` : ''}`;
  $('#des-todas', c)?.addEventListener('change', (e) => { v.forEach((o) => (e.target.checked ? s.sel.add(o.obra) : s.sel.delete(o.obra))); pintar(); });
  $$('.sel-obra', c).forEach((x) => x.addEventListener('change', () => { const k = x.closest('.obra').dataset.obra; if (x.checked) s.sel.add(k); else s.sel.delete(k); seleccion(); }));
  $$('.comprobar', c).forEach((x) => x.addEventListener('toggle', () => { if (x.open) $('ul', x).innerHTML = detalle(suya(x)); }));
}
const mini = (o, semilla = false) => `<button class="obra-mini ${o.retractado ? 'retractada' : ''}" ${semilla ? `data-accion="des-semilla" data-id="${o.id}"` : `data-accion="des-abrir" data-obra="${esc(o.obra)}"`}><strong>${esc(o.titulo)}</strong><span class="tenue">${esc(autoria(o) || t('Sin autor'))}${o.retractado ? ` · ${t('retractada')}` : ''}</span>${semilla ? `<span class="estado info">${t('semilla')}</span>` : `<span class="tenue muy-pequeno">${porque(o).map(esc).join(' · ')}</span>`}</button>`;

/** Se juntan por apellido e inicial: «Steger, Michael F.» y «Steger, M.» son la misma persona. */
function autores(c) {
  const m = new Map();
  const meter = (o, semilla) => new Set((o.autores || '').split(';').map((x) => x.trim()).filter(Boolean)).forEach((a) => {
    const [ape, nom = ''] = normal(a).split(',').map((x) => x.trim());
    const k = `${ape}, ${nom.slice(0, 1)}`;
    const x = m.get(k) || { nombre: a, obras: [], semillas: [] };
    if (a.length > x.nombre.length) x.nombre = a;
    x[semilla ? 'semillas' : 'obras'].push(o);
    m.set(k, x);
  });
  visibles().forEach((o) => meter(o, false));
  s.d.semillas.forEach((o) => meter(o, true));
  const v = [...m.values()].filter((x) => x.obras.length && x.obras.length + x.semillas.length > 1).sort((a, b) => b.obras.length + b.semillas.length - a.obras.length - a.semillas.length).slice(0, 60);
  c.innerHTML = v.length ? `<p class="tenue pequeno">${t('Quienes firman dos o más de estos artículos. Se juntan por apellido e inicial: dos personas con el mismo nombre salen como una.')}</p>${v.map((x) => `<details class="panel apartado"><summary><strong class="crece">${esc(x.nombre)}</strong>${x.semillas.length ? `<span class="estado info">${tn(x.semillas.length, 'semilla', 'semillas')}</span>` : ''}<span class="tenue">${tn(x.obras.length, 'artículo', 'artículos')}</span></summary>${x.semillas.map((o) => mini(o, true)).join('')}${x.obras.map((o) => mini(o)).join('')}</details>`).join('')}` : s.d.obras.length ? vacio('red', t('Nadie firma más de uno de estos artículos')) : nada();
}

const POR_ANIO = 5;
function tiempo(c) {
  const v = visibles();
  const de = new Map();
  s.d.semillas.forEach((o) => de.set(o.anio || 0, [...(de.get(o.anio || 0) || []), [o, true]]));
  v.forEach((o) => de.set(o.anio || 0, [...(de.get(o.anio || 0) || []), [o, false]]));
  const todas = (l) => l.map(([o, x]) => mini(o, x)).join('');
  c.innerHTML = !v.length ? nada() : `<ol class="linea-tiempo" id="des-tiempo">${[...de].sort((a, b) => b[0] - a[0]).map(([a, l]) => `<li class="${l.some((x) => x[1]) ? '' : 'no-la-tienes'}"><span class="anio">${a || t('sin año')}</span><div>${todas(l.slice(0, POR_ANIO))}${l.length > POR_ANIO ? `<details><summary>${t('{n} más', { n: l.length - POR_ANIO })}</summary>${todas(l.slice(POR_ANIO))}</details>` : ''}</div></li>`).join('')}</ol>`;
}

function descartadas(c) {
  c.innerHTML = s.fuera.length ? `<p class="tenue pequeno">${t('No vuelven a salir en esta colección, ni sirven para relacionar otros.')}</p>${s.fuera.map((o) => `<article class="obra sin-marca"><div class="datos-obra"><h3>${esc(o.titulo)}</h3><div class="meta">${quien(o)}</div>${puedo('biblioteca') ? `<div class="fila"><button class="btn mini" data-accion="des-recuperar" data-obra="${esc(o.obra)}">${t('Recuperar')}</button></div>` : ''}</div></article>`).join('')}` : vacio('ok', t('No has descartado ninguno'));
}

// ------------------------------------------------------------------ mapa
async function mapa(c) {
  const v = visibles();
  if (!v.length) { c.innerHTML = nada(); return; }
  c.innerHTML = `<div class="mapa-dos"><div class="panel caja-red"><div id="red">${ESQUELETO}</div>${controles('des-red')}</div><aside class="panel"><label class="en-linea"><input type="checkbox" id="des-anio" ${s.porAnio ? 'checked' : ''}> ${t('Ordenar por año')}</label><input type="search" id="des-resaltar" class="espacio-arriba" placeholder="${t('Resaltar por título o autor')}" aria-label="${t('Resaltar por título o autor')}"><div id="red-lado" class="espacio-arriba"></div></aside></div>`;
  $('#des-anio').addEventListener('change', (e) => { s.porAnio = e.target.checked; mapa(c); });
  const q = new URLSearchParams({ ...(s.porAnio && { orden: 'anio' }), ...(conFiltros() && { obras: v.slice(0, EN_EL_MAPA).map((o) => o.obra).join(',') }) });
  const d = await api(`/api/descubrir/${s.id}/mapa?${q}`);
  if (!c.isConnected || !$('#red', c)) return;
  s.mapa = d;
  s.red = lienzo($('#red'), d, { alPulsar: alLado });
  $('#des-resaltar').addEventListener('input', (e) => s.red.buscar(e.target.value));
  alLado(null);
}
function alLado(i) {
  const c = $('#red-lado');
  if (i == null) { c.innerHTML = `<p class="tenue pequeno">${t('Los puntos llenos son tus semillas. Los demás, las {n} sugerencias más cercanas: cuanto más grande, más cerca. Las líneas unen a quien cita con lo citado. Pulsa uno para ver por qué sale.', { n: s.mapa.obras.length - s.mapa.semillas })}</p>`; return; }
  const id = s.mapa.obras[i];
  if (i < s.mapa.semillas) {
    const x = s.d.semillas.find((y) => y.obra === id);
    c.innerHTML = `<span class="estado info">${t('semilla')}</span><h3>${x.documento ? `<a href="#documento/${x.documento}">${esc(x.titulo)}</a>` : esc(x.titulo)}</h3><p class="tenue pequeno">${esc(autoria(x))}</p><p class="pequeno">${tn(x.referencias, 'referencia', 'referencias')} · ${tn(x.citada, 'cita', 'citas')}</p>`;
    return;
  }
  const o = s.d.obras.find((x) => x.obra === id);
  c.innerHTML = `<h3>${esc(o.titulo)}</h3><p class="tenue pequeno">${quien(o)}</p>${retractada(o)}${motivos(o)}<ul class="lista pequeno">${detalle(o)}</ul><div class="fila meta">${datos(o)}</div><button class="btn mini" data-accion="des-abrir" data-obra="${esc(id)}">${t('Ver la ficha')}</button>${botones(o)}`;
}

// ------------------------------------------------------------------ elegir, leer y decidir
const suya = (b) => s.d.obras.find((o) => o.obra === (b.dataset ? b.dataset.obra : b));
const elegidas = () => s.d.obras.filter((o) => s.sel.has(o.obra));
function seleccion() {
  const b = $('#barra-seleccion');
  if (!b) return;
  const n = s.vista === '' ? s.sel.size : 0;
  b.hidden = !n;
  b.innerHTML = !n ? '' : `<strong>${tn(n, 'elegido', 'elegidos')}</strong>${puedo('biblioteca') ? `<button class="btn mini primario" data-accion="des-sel-anadir" data-pdf="1">${ico('mas')}${t('Añadir con sus PDF')}</button><button class="btn mini" data-accion="des-sel-anadir">${t('Solo las referencias')}</button><button class="btn mini" data-accion="des-sel-explorar">${ico('red')}${t('Explorar desde estos')}</button><button class="btn mini" data-accion="des-sel-descartar">${t('Descartar')}</button>` : ''}<span class="crece"></span><button class="btn mini fantasma" data-accion="des-sel-nada">${t('No elegir ninguno')}</button>`;
}
function abrirObra(obra) {
  const o = suya(obra);
  const l = $('#lectura');
  if (!o || !l) return;
  l.hidden = false;
  $('#paneles-des').classList.add('con-lectura');
  const marcar = (k) => $$('#des-cuerpo .obra').forEach((x) => x.classList.toggle('abierta', x.dataset.obra === k));
  mostrar(l, Object.assign(o, { razon: porque(o).join(' · ') }), { alCambiar: pintar, alCerrar: () => { salirDe(l); l.hidden = true; $('#paneles-des')?.classList.remove('con-lectura'); marcar(''); } });
  entrarEn(l, cerrarPanel);
  marcar(o.obra);
  l.scrollTop = 0;
}
/** Tras quitar algo de la lista, el teclado sigue en lo que ocupa su sitio. */
async function quitando(obras, hacer) {
  const v = $$('#des-cuerpo .obra');
  const i = v.findIndex((x) => x.dataset.obra === obras[0]);
  await hacer();
  if (obras.includes(abierta()?.obra)) cerrarPanel();
  obras.forEach((x) => s.sel.delete(x));
  await recargar();
  if (i >= 0) $$('#des-cuerpo .obra')[Math.min(i, $$('#des-cuerpo .obra').length - 1)]?.querySelector('h3 .enlace, .btn')?.focus({ preventScroll: true });
}
const ruta = (x = '') => `/api/descubrir/${s.id}${x}`;
const descartar = (obras) => quitando(obras, async () => { for (const obra of obras) await api(ruta('/descartes'), { datos: { obra } }); avisar(obras.length === 1 ? t('Descartado. Está en «Descartados», por si cambias de idea.') : t('{n} descartados. Están en «Descartados», por si cambias de idea.', { n: obras.length }), 'ok'); });
/** Pasan a ser semillas y se vuelve a buscar: solo se pregunta por lo que aún no se sabía. */
async function explorar(obras) {
  await quitando(obras, () => api(ruta('/semillas'), { datos: { obras } }));
  await buscar(s.id);
}

export function tecla(e) {
  const l = $$('#des-cuerpo .obra[data-obra]');
  if (!l.length) return false;
  const i = l.findIndex((x) => x.classList.contains('abierta'));
  const ir = (d) => { const x = l[Math.max(0, Math.min(l.length - 1, i + d))]; abrirObra(x.dataset.obra); $('h3 .enlace', x)?.focus({ preventScroll: true }); x.scrollIntoView({ block: 'nearest' }); };
  const h = { j: () => ir(1), ArrowDown: () => ir(1), k: () => ir(-1), ArrowUp: () => ir(-1), x: () => i >= 0 && $('.sel-obra', l[i]).click(), Escape: () => abierta() && cerrarPanel() }[e.key];
  if (!h) return false;
  h();
  return true;
}

// ------------------------------------------------------------------ buscar: tarda, se ve el avance y se puede parar
function avance() {
  const c = $('#des-avance');
  const x = s.tareas[s.id];
  if (!c) return;
  // sin volver a pintar el botón, que perdería el foco
  if (x && $('progress', c)) { $('p', c).textContent = tServidor(x.mensaje) || t('Empezando…'); $('progress', c).value = x.progreso || 0; return; }
  c.innerHTML = x ? `<div class="panel avance-des"><div class="crece"><p>${esc(tServidor(x.mensaje) || t('Empezando…'))}</p><progress max="100" value="${x.progreso || 0}" aria-label="${t('Avance')}"></progress></div><button class="btn mini" data-accion="cancelar-tarea" data-id="${x.id}">${ico('parar')}${t('Parar')}</button></div>` : '';
}
function vigilarTarea(id, tarea) {
  s.tareas[id] = { id: tarea, mensaje: '', progreso: 0 };
  if (id === s.id) pintar();
  seguir(tarea, async (x) => {
    delete s.tareas[id];
    if (id === s.id && $('#des-cuerpo')) await recargar();
  }, (x) => { s.tareas[id] = x; if (id === s.id) avance(); });
}
async function buscar(id, todo = false) {
  const { tarea } = await api(`/api/descubrir/${id}/buscar`, { datos: { todo } });
  vigilarTarea(id, tarea);
}

const DOIS = () => ({ nombre: 'dois', etiqueta: t('DOI de los artículos, uno por línea'), tipo: 'texto', filas: 6, ayuda: '10.1037/0022-0167.53.1.80', extra: 'required' });
/** Pregunta en qué colección van, las guarda y empieza a buscar. Sin documentos, se escriben sus DOI. */
export async function desde(documentos = [], nombre = '') {
  const { colecciones } = await api('/api/descubrir');
  const r = await pedir(documentos.length ? t('Descubrir a partir de {n}', { n: tn(documentos.length, 'documento', 'documentos') }) : t('Colección nueva'), [
    ...(documentos.length && colecciones.length ? [{ nombre: 'en', etiqueta: t('Añadirlos a'), tipo: 'lista', ancho: true, opciones: [['', t('Una colección nueva')], ...colecciones.map((x) => [x.id, x.nombre])] }] : []),
    { nombre: 'nombre', etiqueta: t('Nombre de la colección nueva'), valor: nombre.slice(0, 80), ayuda: t('El tema, con tus palabras') }, ...(documentos.length ? [] : [DOIS()]),
  ], t('Buscar relacionados'), { descripcion: t('Se pregunta a OpenAlex y, si hace falta, a Crossref. Solo salen sus identificadores.') });
  if (!r) return;
  const datosNuevos = { documentos, dois: r.dois || '' };
  if (r.en) await api(`/api/descubrir/${r.en}/semillas`, { datos: datosNuevos });
  const id = r.en ? Number(r.en) : (await api('/api/descubrir', { datos: { nombre: r.nombre || t('Colección del {d}', { d: dia(Date.now() / 1000) }), ...datosNuevos } })).id;
  try { await buscar(id); } finally { if (location.hash === `#literatura/descubrir/${id}`) await recargar(); else location.hash = `#literatura/descubrir/${id}`; }
}

Object.assign(acciones, {
  'des-nueva': () => desde(),
  'des-buscar': (b) => buscar(s.id, b.dataset.todo === '1'),
  'des-sembrar': async () => {
    const r = await pedir(t('Añadir semillas'), [DOIS()], t('Añadir'));
    if (!r) return;
    const { nuevas } = await api(ruta('/semillas'), { datos: { dois: r.dois } });
    avisar(nuevas ? tn(nuevas, 'semilla nueva', 'semillas nuevas') : t('Ya estaban en la colección.'), 'ok');
    await recargar();
    if (nuevas) await buscar(s.id);
  },
  'des-quitar': async (b) => { await api(ruta(`/semillas/${b.dataset.id}`), { metodo: 'DELETE' }); await recargar(); },
  'des-nombre': async () => { const r = await pedir(t('Cambiar el nombre'), [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: s.d.nombre, requerido: true }], t('Guardar')); if (r) { await api(ruta(), { metodo: 'PUT', datos: r }); await recargar(); } },
  'des-borrar': async () => { if (!(await confirmar(t('¿Borrar la colección «{n}»?', { n: s.d.nombre }), t('Borrar'), t('Se pierden sus semillas, lo descartado y sus avisos. Tu biblioteca no cambia.')))) return; await api(ruta(), { metodo: 'DELETE' }); s.id = 0; if (location.hash === '#literatura/descubrir') acciones.recargar(); else location.hash = '#literatura/descubrir'; },
  'des-avisar': async () => { const { tarea } = await api(ruta('/avisos'), { metodo: 'POST' }); seguir(tarea, () => {}, null, { callada: true }); avisar(t('Se toma nota de lo que ya hay. En «Novedades» saldrá lo que se publique cerca de esta colección.'), 'ok'); await recargar(); },
  'des-callar': async () => { if (await confirmar(t('¿Dejar de avisar de lo nuevo en esta colección?'), t('Dejar de avisar'))) { await api(ruta('/avisos'), { metodo: 'DELETE' }); await recargar(); } },
  'des-abrir': (b) => { if (s.vista === 'mapa') { s.abrir = b.dataset.obra; location.hash = `#literatura/descubrir/${s.id}`; } else abrirObra(b.dataset.obra); },
  'des-semilla': (b) => { const x = s.d.semillas.find((y) => y.id === Number(b.dataset.id)); if (x.documento) location.hash = `#documento/${x.documento}`; else avisar(t('Es una de tus semillas y no está en tu biblioteca.')); },
  'des-anadir': async (b) => { await anadir([suya(b)], true, () => {}); pintar(); },
  'des-explorar': (b) => explorar([b.dataset.obra]),
  'des-descartar': (b) => descartar([b.dataset.obra]),
  'des-recuperar': (b) => quitando([b.dataset.obra], () => api(ruta(`/descartes?${new URLSearchParams({ obra: b.dataset.obra })}`), { metodo: 'DELETE' })),
  'des-mas': () => { const n = s.cuantas; s.cuantas += DE_UNA_VEZ; pintar(); $$('#des-cuerpo .obra')[n]?.querySelector('h3 .enlace')?.focus(); },
  'des-sin-filtros': () => { s.facetas = {}; pintar(); },
  'des-sel-nada': () => { s.sel.clear(); pintar(); },
  'des-sel-anadir': async (b) => { await anadir(elegidas(), b.dataset.pdf === '1', () => {}); s.sel.clear(); pintar(); },
  'des-sel-explorar': () => explorar([...s.sel]),
  'des-sel-descartar': () => descartar([...s.sel]),
  'des-red-mas': () => s.red.acercar(0.7), 'des-red-menos': () => s.red.acercar(1.4), 'des-red-todo': () => s.red.ajustar(),
});
