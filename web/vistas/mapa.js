// RAGIS · Mapa: de qué tratan los artículos (Temas), quién cita a quién y qué falta (Citas), qué no ha estudiado nadie
// (Huecos) y cómo se ha ido entendiendo un concepto (Historia).
import { $, $$, api, aviso, avisar, cabecera, dia, ESQUELETO, esc, ico, IDIOMA, menu, t, tn, vacio } from '../js/base.js';
import { acciones, pedir, seguir } from '../js/dialogos.js';
import { puedo } from '../js/compartido.js';
import { controles, lienzo } from '../js/lienzo.js';
import { anadir } from '../js/obra.js';

const s = { red: null, datos: null, cual: '', faltas: [], todas: false, cruce: null, ejes: { matriz: '', a: 'poblacion', b: 'diseno' }, q: '' };
const VISTAS = [['temas', 'Temas'], ['citas', 'Citas'], ['huecos', 'Huecos'], ['historia', 'Historia de un concepto']];
const EXPLICA = {
  temas: 'Los artículos que se parecen quedan juntos. Entran también las referencias sin PDF, por su resumen.',
  citas: 'Quién cita a quién dentro de tu biblioteca, de más antiguo a más nuevo, y qué obras citan tus artículos y no tienes.',
  huecos: 'Cruza dos características de los estudios para ver qué combinaciones no aparecen en tu biblioteca.',
  historia: 'Quién ha tratado un concepto y cuándo, con la frase donde lo explica y cuánto lo citan los demás.',
};

export default async function mapa(v, arg) {
  const [cual, ...resto] = (arg || 'temas').split('/');
  s.cual = EXPLICA[cual] ? cual : 'temas';
  v.classList.add('ancha');
  v.innerHTML = cabecera(t('Mapa'), t(EXPLICA[s.cual]), `<span id="mapa-acciones" class="acciones ${s.cual === 'temas' ? 'anchas' : ''}"></span>`)
    + `<nav class="segmentado pestanas-mapa" aria-label="${t('Vistas del mapa')}">${VISTAS.map(([id, n]) => `<button data-accion="mapa-ver" data-v="${id}" class="${id === s.cual ? 'activo' : ''}" ${id === s.cual ? 'aria-current="page"' : ''}>${t(n)}</button>`).join('')}</nav><div id="mapa-cuerpo">${ESQUELETO}</div>`;
  await ({ temas: verTemas, citas: verCitas, huecos: verHuecos, historia: () => verHistoria(resto.join('/')) })[s.cual]();
}
const exportar = (cual, formatos, extra = '') => menu(`${ico('bajar')}${t('Exportar')}`, formatos.map(([f, n, d]) => `<a class="opcion" href="/api/mapa/${cual}/exportar?formato=${f}&idioma=${IDIOMA}${extra}" download>${ico('bajar')}<span>${n}<small>${t(d)}</small></span></a>`).join(''), 'btn', 'derecha');
const DIBUJO = [['svg', 'SVG', 'El dibujo, para un texto o una presentación'], ['graphml', 'GraphML', 'La red, para Gephi, Cytoscape o R']];
const enlaceDoc = (n) => `<a href="#documento/${n.id}">${esc(n.titulo)}</a><div class="tenue pequeno">${esc(n.cita)}</div>`;
const lista = (v) => `<ul class="lista-docs">${v.map((n) => `<li>${enlaceDoc(n)}</li>`).join('')}</ul>`;

// ------------------------------------------------------------------ temas
async function verTemas() {
  const d = await api('/api/mapa/temas');
  s.datos = d;
  const c = $('#mapa-cuerpo');
  if (!c) return;
  if (d.nodos.length < 3) {
    c.innerHTML = vacio('red', t('Aún no hay mapa por temas'), d.faltan > 2 ? t('Hay que comparar tus documentos una vez. Tarda menos de un minuto y no sale nada de tu equipo.') : t('Hacen falta al menos tres documentos en la Biblioteca.'), d.faltan > 2 ? `<button class="btn primario" data-accion="temas-preparar" data-nombrar="1">${ico('red')}${t('Hacer el mapa')}</button>` : puedo('biblioteca') ? `<a class="btn primario" href="#biblioteca">${ico('subir')}${t('Añadir documentos')}</a>` : '');
    return;
  }
  const sinNombre = d.grupos.some((g) => g.origen === 'terminos');
  $('#mapa-acciones').innerHTML = `${d.faltan ? `<button class="btn primario" data-accion="temas-preparar">${ico('red')}${t('Añadir {n} al mapa', { n: tn(d.faltan, 'documento', 'documentos') })}</button>` : ''}<button class="btn ${sinNombre ? 'primario' : ''}" data-accion="temas-preparar" data-nombrar="1">${ico('chispa')}${t('Proponer nombres')}</button>${exportar('temas', [...DIBUJO, ['csv', 'CSV', 'Cada documento con su tema']])}`;
  c.innerHTML = `<div class="mapa-dos"><div class="panel caja-red"><div id="red"></div>${controles()}</div>
    <aside class="panel" aria-label="${t('Temas')}"><input type="search" id="red-buscar" class="crece" placeholder="${t('Resaltar por título o autor')}" aria-label="${t('Resaltar por título o autor')}"><div id="red-lado" class="espacio-arriba"></div></aside></div>`;
  s.red = lienzo($('#red'), d, { grupos: d.grupos, alPulsar: ladoTemas });
  $('#red-buscar').addEventListener('input', (e) => s.red.buscar(e.target.value));
  ladoTemas(null);
}
function ladoTemas(id) {
  const c = $('#red-lado');
  const d = s.datos;
  if (id) {
    const n = d.nodos.find((x) => x.id === id);
    c.innerHTML = `<h3>${enlaceDoc(n)}</h3><p class="fila pequeno"><span class="punto-color c${n.grupo % 10}"></span>${esc(d.grupos[n.grupo].nombre)}${n.con_texto ? '' : ` · ${t('sin PDF')}`}</p><a class="btn mini" href="#documento/${id}">${t('Abrir')}</a><h4 class="subtitulo-panel">${t('Los más parecidos')}</h4>${lista(s.red.vecinos(id))}`;
    return;
  }
  c.innerHTML = `<div class="lista-grupos">${d.grupos.map((g) => `<button class="grupo-red c${g.id % 10}" aria-label="${esc(g.nombre)} ${tn(g.n, 'documento', 'documentos')}" data-accion="tema-ver" data-g="${g.id}"><span class="punto-color"></span><span class="crece">${esc(g.nombre)}</span><span class="tenue">${g.n}</span></button>`).join('')}</div>
    <p class="tenue pequeno">${t('Punto lleno: tiene PDF. Punto vacío: solo la referencia.')} ${d.grupos.some((g) => g.origen === 'ia') ? t('Los nombres los propone la IA; puedes cambiarlos.') : ''}</p>`;
}
function verTema(g) {
  const x = s.datos.grupos[g];
  s.red.grupo(g);
  $('#red-lado').innerHTML = `<button class="btn mini fantasma" data-accion="tema-todos">${ico('atras')}${t('Todos los temas')}</button><h3 class="fila"><span class="punto-color c${g % 10}"></span><span class="crece">${esc(x.nombre)}</span><button class="btn mini fantasma icono" data-accion="tema-nombre" data-g="${g}" aria-label="${t('Cambiar el nombre')}">${ico('editar')}</button></h3>
    <p class="tenue pequeno">${esc(x.terminos.join(' · '))}</p>${lista(s.datos.nodos.filter((n) => n.grupo === g).sort((a, b) => (b.anio || 0) - (a.anio || 0)))}`;
}

// ------------------------------------------------------------------ citas
async function verCitas() {
  const d = await api('/api/mapa/citas');
  s.datos = d;
  s.faltas = d.faltan;
  const k = d.cobertura;
  const c = $('#mapa-cuerpo');
  if (!c) return;
  const pedidas = k.con_lista + k.sin_lista;
  if (!pedidas) {
    c.innerHTML = vacio('red', t('Aún no hay red de citas'), t('RAGIS pide a Crossref la lista de referencias de tus artículos con DOI ({n}). Solo salen los DOI; tarda uno o dos minutos y se guarda.', { n: k.con_doi }), k.con_doi ? `<button class="btn primario" data-accion="citas-pedir">${ico('mundo')}${t('Pedir las referencias')}</button>` : '');
    return;
  }
  const nuevos = k.con_doi - pedidas;
  $('#mapa-acciones').innerHTML = `<button class="btn ${nuevos > 0 ? 'primario' : ''}" data-accion="citas-pedir">${ico('mundo')}${nuevos > 0 ? t('Pedir las de {n}', { n: tn(nuevos, 'artículo nuevo', 'artículos nuevos') }) : t('Actualizar')}</button>${exportar('citas', [...DIBUJO, ['csv', 'CSV', 'La lista de lo que te falta']])}`;
  c.innerHTML = `${d.nodos.length ? `<div class="mapa-dos"><div class="panel caja-red"><div id="red"></div>${controles()}</div><aside class="panel"><input type="search" id="red-buscar" class="crece" placeholder="${t('Resaltar por título o autor')}" aria-label="${t('Resaltar por título o autor')}"><div id="red-lado" class="espacio-arriba"></div></aside></div>` : ''}
    <section class="panel espacio-arriba"><div class="panel-cabeza"><div><h2>${t('Te falta')}</h2><p class="tenue pequeno">${t('Obras que citan al menos dos de tus artículos y no están en tu biblioteca.')}</p></div><input type="search" id="falta-buscar" placeholder="${t('Filtrar')}" aria-label="${t('Filtrar')}"></div><div id="falta"></div></section>
    <p class="tenue pequeno">${t('Datos de Crossref del {f}: {a} de tus {b} artículos con DOI tienen su lista de referencias publicada, con {c} referencias. De los demás no se sabe qué citan.', { f: dia(k.fecha), a: k.con_lista, b: k.con_doi, c: k.referencias })}</p>`;
  if (d.nodos.length) {
    s.red = lienzo($('#red'), d, { alPulsar: ladoCitas });
    $('#red-buscar').addEventListener('input', (e) => s.red.buscar(e.target.value));
    ladoCitas(null);
  }
  $('#falta-buscar').addEventListener('input', pintarFaltas);
  pintarFaltas();
}
function ladoCitas(id) {
  const d = s.datos;
  const c = $('#red-lado');
  const por = (f) => d.nodos.filter((n) => d.aristas.some((a) => f(a, n)));
  if (id) {
    const n = d.nodos.find((x) => x.id === id);
    const citan = por((a, x) => a.b === id && a.a === x.id);
    const cita = por((a, x) => a.a === id && a.b === x.id);
    c.innerHTML = `<h3>${enlaceDoc(n)}</h3><a class="btn mini" href="#documento/${id}">${t('Abrir')}</a>${citan.length ? `<h4 class="subtitulo-panel">${t('Lo citan')} (${citan.length})</h4>${lista(citan)}` : ''}${cita.length ? `<h4 class="subtitulo-panel">${t('Cita a')} (${cita.length})</h4>${lista(cita)}` : ''}`;
    return;
  }
  const veces = new Map();
  d.aristas.forEach((a) => veces.set(a.b, (veces.get(a.b) || 0) + 1));
  const top = d.nodos.filter((n) => veces.has(n.id)).sort((a, b) => veces.get(b.id) - veces.get(a.id)).slice(0, 8);
  c.innerHTML = `<h4 class="subtitulo-panel">${t('Las más citadas de tu biblioteca')}</h4><ul class="lista-docs">${top.map((n) => `<li><strong>${veces.get(n.id)}</strong> · <button class="enlace" data-accion="citas-punto" data-id="${n.id}">${esc(n.cita)}</button><div class="tenue pequeno">${esc(n.titulo)}</div></li>`).join('')}</ul><p class="tenue pequeno">${t('Cuanto más grande el punto, más artículos tuyos lo citan. Pulsa uno para ver sus citas.')}</p>`;
}
function pintarFaltas() {
  const q = ($('#falta-buscar')?.value || '').toLowerCase();
  const v = s.faltas.filter((f) => `${f.titulo} ${f.autor} ${f.anio}`.toLowerCase().includes(q));
  const ver = s.todas || q ? v : v.slice(0, 20);
  $('#falta').innerHTML = v.length ? `<div class="te-falta">${ver.map((f) => { const i = s.faltas.indexOf(f); return `<div class="falta"><div class="veces">${f.veces}<small>${t('la citan')}</small></div><div><strong>${esc(f.titulo || f.doi)}</strong><div class="tenue pequeno">${esc([f.autor, f.anio].filter(Boolean).join(', '))}${f.revista ? ` · <em>${esc(f.revista)}</em>` : ''}</div></div>
    <div class="fila">${f.hecha ? `<a class="btn mini" href="#documento/${f.hecha}">${ico('ok')}${t('En tu biblioteca: abrir')}</a>` : f.doi ? `<button class="btn mini primario" data-accion="falta-anadir" data-i="${i}" data-pdf="1" aria-label="${t('Añadir con su PDF')}: ${esc(f.titulo)}">${ico('mas')}${t('Añadir con su PDF')}</button><button class="btn mini" data-accion="falta-anadir" data-i="${i}" aria-label="${t('Solo la referencia')}: ${esc(f.titulo)}">${t('Solo la referencia')}</button>` : `<a class="btn mini" href="#literatura/${encodeURIComponent([f.titulo, f.autor.split(/[,\s]/).filter((x) => x.length > 2).pop()].filter(Boolean).join(' '))}">${ico('buscar')}${t('Buscarla')}</a>`}</div></div>`; }).join('')}</div>${ver.length < v.length ? `<p><button class="btn" data-accion="falta-todas">${t('Ver las {n}', { n: v.length })}</button></p>` : ''}`
    : `<p class="tenue">${q ? t('Ninguna coincide.') : t('No hay ninguna obra que citen dos o más de tus artículos y que te falte.')}</p>`;
}

// ------------------------------------------------------------------ huecos
const EJES = [['poblacion', 'Población'], ['diseno', 'Diseño'], ['pais', 'País']];
async function verHuecos() {
  const { matrices } = await api('/api/matrices');
  if (s.ejes.matriz && !matrices.some((m) => String(m.id) === String(s.ejes.matriz))) Object.assign(s.ejes, { matriz: '', a: 'poblacion', b: 'diseno' });
  s.columnas = s.ejes.matriz ? (await api(`/api/matrices/${s.ejes.matriz}`)).columnas.map((c) => [c.id, c.nombre]) : EJES;
  if (!s.columnas.some(([id]) => id === s.ejes.a)) s.ejes.a = s.columnas[0][0];
  if (!s.columnas.some(([id]) => id === s.ejes.b) || s.ejes.a === s.ejes.b) s.ejes.b = (s.columnas.find(([id]) => id !== s.ejes.a) || s.columnas[0])[0];
  const c = $('#mapa-cuerpo');
  if (!c) return;
  const sel = (n, op, v) => `<select name="${n}">${op.map(([id, x]) => `<option value="${esc(id)}" ${String(id) === String(v) ? 'selected' : ''}>${esc(t(x))}</option>`).join('')}</select>`;
  c.innerHTML = `<form class="panel barra" id="form-huecos"><label>${t('Con los datos de')}${sel('matriz', [['', t('toda la biblioteca (título y resumen)')], ...matrices.filter((m) => m.columnas > 1).map((m) => [m.id, `${t('Matriz')}: ${m.nombre}`])], s.ejes.matriz)}</label>
    <label>${t('Filas')}${sel('a', s.columnas, s.ejes.a)}</label><label>${t('Columnas')}${sel('b', s.columnas, s.ejes.b)}</label></form><div id="cruce">${ESQUELETO}</div>`;
  $('#form-huecos').addEventListener('change', (e) => { const f = e.currentTarget; Object.assign(s.ejes, { matriz: f.matriz.value, a: f.a.value, b: f.b.value }); verHuecos().catch((x) => avisar(x.message, 'error')); });
  await cruzar();
}
const parametros = () => new URLSearchParams({ ...(s.ejes.matriz ? { matriz: s.ejes.matriz } : {}), a: s.ejes.a, b: s.ejes.b }).toString();
async function cruzar() {
  const d = await api(`/api/mapa/huecos?${parametros()}`);
  s.cruce = d;
  const c = $('#cruce');
  if (!c) return;
  $('#mapa-acciones').innerHTML = exportar('huecos', [['csv', 'CSV', 'La tabla con las citas de cada casilla']], `&${parametros()}`);
  const editar = `<button class="btn mini" data-accion="huecos-categorias" data-eje="a">${ico('editar')}${t('Categorías de «{x}»', { x: esc(t(d.eje_a)) })}</button><button class="btn mini" data-accion="huecos-categorias" data-eje="b">${ico('editar')}${t('Categorías de «{x}»', { x: esc(t(d.eje_b)) })}</button>`;
  if (!d.filas.length || !d.columnas.length) {
    c.innerHTML = `<div class="panel">${vacio('tabla', t('No hay valores que se repitan'), t('Escribe tú las categorías de cada eje, una por línea.'), editar)}</div>`;
    return;
  }
  const casilla = (x, i, j) => { const n = x.documentos.length; const [k, y, d2] = n ? [`hay n${Math.min(5, n)}`, n, tn(n, 'estudio', 'estudios')] : x.por_mirar.length ? ['mirar', '?', t('por mirar')] : ['nada', '', t('ninguno en tu biblioteca')]; return `<td><button class="casilla ${k}" data-accion="hueco" data-i="${i}" data-j="${j}" aria-label="${esc(`${d.filas[i].nombre} × ${d.columnas[j].nombre}: ${d2}`)}">${y}</button></td>`; };
  c.innerHTML = `<div class="mapa-dos"><div><div class="tabla-caja caja-matriz"><table class="tabla compacta tabla-huecos"><thead><tr><th scope="col" class="fija"><span class="oculto-visual">${esc(t(d.eje_a))} × ${esc(t(d.eje_b))}</span></th>${d.columnas.map((x) => `<th scope="col">${esc(t(x.nombre))}</th>`).join('')}</tr></thead><tbody>${d.casillas.map((l, i) => `<tr><th scope="row" class="fija">${esc(t(d.filas[i].nombre))}</th>${l.map((x, j) => casilla(x, i, j)).join('')}</tr>`).join('')}</tbody></table></div>
      <p class="leyenda espacio-arriba"><span><span class="casilla hay n2"></span>${t('estudios que lo tratan')}</span><span><span class="casilla mirar"></span>${t('solo se menciona: míralo')}</span><span><span class="casilla nada"></span>${t('ninguno en tu biblioteca')}</span></p><div class="barra">${editar}</div></div>
    <aside class="panel" id="hueco-lado" aria-label="${t('Estudios de la casilla')}"></aside></div>`;
  ladoHueco();
}
function ladoHueco(i, j) {
  const d = s.cruce;
  const de = (v) => lista(v.map((id) => ({ id, ...d.documentos[id] })));
  const sin = d.sin_clasificar.length ? `<details class="espacio-arriba"><summary>${t('{n} no dicen alguna de las dos cosas', { n: tn(d.sin_clasificar.length, 'documento', 'documentos') })}</summary>${de(d.sin_clasificar)}</details>` : '';
  const c = $('#hueco-lado');
  if (i === undefined) {
    c.innerHTML = `<p>${t('{v} combinaciones sin ningún estudio en tu biblioteca. Pulsa una casilla para ver sus estudios, o para buscar si alguien lo ha hecho.', { v: `<strong>${d.vacias}</strong>` })}</p>${aviso(t('Que no haya ninguno aquí no quiere decir que no exista: búscalo antes de escribir que es un vacío.'), 'info')}${sin}`;
    return;
  }
  const x = d.casillas[i][j];
  const [a, b] = [d.filas[i], d.columnas[j]];
  const corta = (k) => (k.palabras.find((p) => /[a-z]/.test(p) && p.length > 4 && !p.startsWith('=')) || k.nombre).replace('=', '');
  c.innerHTML = `<h3>${esc(t(a.nombre))} × ${esc(t(b.nombre))}</h3>${x.documentos.length ? `<p class="tenue pequeno">${tn(x.documentos.length, 'estudio', 'estudios')}</p>${de(x.documentos)}` : x.por_mirar.length ? `<p>${t('Ninguno seguro. Estos mencionan las dos cosas en su resumen o su método:')}</p>${de(x.por_mirar)}` : `<p><strong>${t('No hay ninguno en tu biblioteca.')}</strong></p>`}
    <a class="btn mini espacio-arriba" href="#literatura/${encodeURIComponent(`${a.nombre} ${b.nombre}`)}" title="${esc(`${corta(a)} ${corta(b)}`)}" data-accion="hueco-buscar" data-q="${esc(`${a.nombre} ${b.nombre}`)}">${ico('mundo')}${t('Buscarlo en Literatura')}</a>${sin}`;
}

// ------------------------------------------------------------------ historia de un concepto
async function verHistoria(q) {
  const c = $('#mapa-cuerpo');
  s.q = q || s.q;
  c.innerHTML = `<form class="buscador" id="form-historia"><div class="campo-grande">${ico('reloj')}<textarea name="q" rows="1" required maxlength="400" aria-label="${t('Concepto')}" placeholder="${t('Un concepto, con sus nombres en cada idioma separados por comas')}">${esc(s.q)}</textarea><button class="btn primario">${t('Ver')}</button></div></form><div id="historia"></div>`;
  const f = $('#form-historia');
  f.q.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); f.requestSubmit(); } });
  f.addEventListener('submit', (e) => { e.preventDefault(); location.hash = `#mapa/historia/${encodeURIComponent(f.q.value.trim())}`; });
  if (!s.q) { $('#historia').innerHTML = vacio('reloj', t('¿Cómo se ha entendido un concepto?'), t('Por ejemplo:'), ['sentido de la vida, meaning in life, purpose in life', 'vacío existencial, existential vacuum', 'envejecimiento exitoso, successful aging'].map((x) => `<a class="btn" href="#mapa/historia/${encodeURIComponent(x)}">${esc(x)}</a>`).join('')); f.q.focus(); return; }
  $('#historia').innerHTML = ESQUELETO;
  const d = await api(`/api/mapa/historia?q=${encodeURIComponent(s.q)}`);
  if (!$('#historia')) return;
  if (!d.hitos.length) { $('#historia').innerHTML = vacio('reloj', t('Nada en tus documentos'), t('Prueba con otras palabras, o búscalo en las bases científicas.'), `<a class="btn" href="#literatura/${encodeURIComponent(s.q)}">${t('Buscarlo en Literatura')}</a>`); return; }
  $('#mapa-acciones').innerHTML = exportar('historia', [['csv', 'CSV', 'Cada obra con su frase y su página']], `&q=${encodeURIComponent(s.q)}`);
  const fuera = d.hitos.filter((h) => h.falta);
  s.faltas = fuera;
  $('#historia').innerHTML = `${d.con_red ? '' : aviso(`${t('Falta saber quién cita a quién.')} <a href="#mapa/citas">${t('Pedir las referencias')}</a>`, 'info')}<p class="tenue">${t('{a} de tu biblioteca y {b} que citan y no tienes.', { a: d.documentos, b: fuera.length })}</p>
    <ol class="linea-tiempo">${d.hitos.map((h, i) => `<li class="${h.falta ? 'no-la-tienes' : ''}"><div class="anio">${i && d.hitos[i - 1].anio === h.anio ? '' : h.anio || t('s. f.')}</div><div>${h.falta ? `<strong>${esc(h.titulo)}</strong>` : `<a href="#documento/${h.id}"><strong>${esc(h.titulo)}</strong></a>`}
      <div class="tenue pequeno">${esc(h.cita)}${h.citada ? ` · ${t('la citan {n} de los tuyos', { n: h.citada })}` : ''}${h.falta ? ` · <span class="estado">${t('no la tienes')}</span>` : ''}</div>
      ${h.frase ? `<blockquote class="${h.define ? 'define' : ''}">${esc(h.frase)}${h.pagina ? ` <span class="tenue">(${t('p.')} ${h.pagina})</span>` : ''}</blockquote>` : ''}${h.falta && h.doi ? `<button class="btn mini espacio-arriba" data-accion="falta-anadir" data-i="${fuera.indexOf(h)}">${ico('mas')}${t('Añadir')}</button>` : ''}</div></li>`).join('')}</ol>`;
}

// ------------------------------------------------------------------ acciones
Object.assign(acciones, {
  'mapa-ver': (b) => { location.hash = `#mapa/${b.dataset.v}`; },
  'red-mas': () => s.red.acercar(0.7), 'red-menos': () => s.red.acercar(1.4), 'red-todo': () => s.red.ajustar(),
  'tema-ver': (b) => verTema(Number(b.dataset.g)),
  'tema-todos': () => { s.red.grupo(null); ladoTemas(null); },
  'tema-nombre': async (b) => {
    const g = s.datos.grupos[b.dataset.g];
    const r = await pedir(t('Nombre del tema'), [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: g.nombre }], t('Guardar'), { descripcion: t('Vacío: vuelve al nombre propuesto.') });
    if (!r) return;
    await api('/api/mapa/temas/nombre', { metodo: 'PUT', datos: { documentos: g.documentos, nombre: r.nombre } });
    await verTemas();
    verTema(Number(b.dataset.g));
  },
  'temas-preparar': async (b) => { const { tarea } = await api('/api/mapa/temas/preparar', { datos: { nombrar: Boolean(b.dataset.nombrar) } }); esperar(tarea, 'temas'); },
  'citas-pedir': async () => { const { tarea } = await api('/api/mapa/citas/actualizar', { metodo: 'POST' }); esperar(tarea, 'citas'); },
  'citas-punto': (b) => s.red.pulsar(Number(b.dataset.id)),
  'falta-todas': () => { s.todas = true; pintarFaltas(); },
  'falta-anadir': async (b) => {
    const f = s.faltas[b.dataset.i];
    const o = { titulo: f.titulo || f.doi, autores: '', anio: f.anio, doi: f.doi, revista: f.revista, tipo: 'article' };
    await anadir([o], Boolean(b.dataset.pdf));
    f.hecha = o.en_biblioteca;
    if (s.cual === 'citas') pintarFaltas(); else b.outerHTML = `<a class="btn mini" href="#documento/${f.hecha}">${t('Abrir')}</a>`;
  },
  hueco: (b) => { $$('.casilla.elegida').forEach((x) => x.classList.remove('elegida')); b.classList.add('elegida'); ladoHueco(Number(b.dataset.i), Number(b.dataset.j)); },
  'hueco-buscar': async (b) => {
    const r = await pedir(t('Buscarlo en Literatura'), [{ nombre: 'q', etiqueta: t('Añade tu tema para afinar la búsqueda'), valor: `${s.tema || ''} ${b.dataset.q}`.trim(), requerido: true }], t('Buscar'));
    if (r) location.hash = `#literatura/${encodeURIComponent(r.q)}`;
  },
  'huecos-categorias': async (b) => {
    const cual = b.dataset.eje;
    const cats = cual === 'a' ? s.cruce.filas : s.cruce.columnas;
    const r = await pedir(t('Categorías'), [{ tipo: 'nota', html: t('Una por línea: el nombre, dos puntos y las palabras que la señalan, en los idiomas de tus artículos. Con «=» delante, la palabra tiene que estar entera.') }, { nombre: 'texto', etiqueta: t(cual === 'a' ? s.cruce.eje_a : s.cruce.eje_b), tipo: 'texto', filas: 12, valor: cats.map((c) => `${c.nombre}: ${c.palabras.join(', ')}`).join('\n') }], t('Guardar'), { descripcion: t('Vacío: vuelve a las de serie.') });
    if (!r) return;
    await api('/api/mapa/categorias', { metodo: 'PUT', datos: { matriz: s.ejes.matriz ? Number(s.ejes.matriz) : null, eje: s.ejes[cual], texto: r.texto } });
    await cruzar();
  },
});
function esperar(tarea, cual) {
  const c = $('#mapa-cuerpo');
  c.innerHTML = `<div class="buscando">${ico('red')}<p id="mapa-paso">${t('Empezando…')}</p><progress aria-label="${t('Avance')}" max="100" value="0"></progress></div>`;
  seguir(tarea, () => { if (location.hash.startsWith('#mapa') && s.cual === cual) acciones.recargar(); }, (x) => { if ($('#mapa-paso')) { $('#mapa-paso').textContent = x.mensaje; $('.buscando progress').value = x.progreso || 0; } });
}
