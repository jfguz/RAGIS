// RAGIS · Análisis: los datos del estudio, los análisis que se pueden hacer con ellos y lo que salió de cada uno.
import { $, $$, api, aviso, avisar, bajarCon, cabecera, copiar, dia, enDocumento, entero, esc, ico, IDIOMA, menu, ocupado, t, tn, tServidor, vacio } from '../js/base.js';
import { botonTesis } from '../js/codigos.js';
import { acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { hueco, montar } from '../js/graficas.js';
import { factoresDe, filtrar, leerParcial, montarEcuaciones, opcionEcuaciones, opcionParcial, pintarParcial } from './ecuaciones.js';

export const s = { t: null, catalogo: null, motor: null, h: null, previo: null, tarea: null };
const PARTES = [['', 'Variables'], ['analizar', 'Analizar'], ['resultados', 'Resultados'], ['entrevistas', 'Entrevistas y códigos'], ['filas', 'Datos']];
const u = (r = '') => `/api/datos/${s.t.id}${r}`;
export const titulo = (v) => v.etiqueta || v.nombre;
const catalogo = async () => { s.catalogo ??= (await api('/api/datos/catalogo')).analisis; return s.catalogo; };
const motor = async (otra) => { if (!s.motor || otra) s.motor = await api(`/api/datos/motor${otra ? '?otra_vez=true' : ''}`); return s.motor; };

export default async function analisis(v, arg) {
  const [a, b = '', c = ''] = arg.split('/');
  if (!a) return inicio(v);
  if (a === 'r') return resultado(v, b);
  if (a === 'muestra') { s.t = { id: 0, variables: [] }; await catalogo(); return formulario(v, b || 'potencia', '#analisis'); }
  s.t = await api(`/api/datos/${a}`);
  const parte = PARTES.some(([k]) => k === b) ? b : '';
  const quien = s.t.variables.filter((x) => x.identifica);
  const dudosas = s.t.variables.filter((x) => x.miles);
  v.innerHTML = `<a class="migas" href="#analisis">${ico('atras')}${t('Análisis')}</a>${cabecera(s.t.nombre, `${tn(s.t.filas, 'caso', 'casos')} · ${tn(s.t.variables.length, 'variable', 'variables')}`, menu(`${ico('ajustes')}<span class="oculto-visual">${t('Opciones de la tabla')}</span>`, `<button class="opcion" data-accion="datos-nombre">${ico('editar')}<span>${t('Cambiar el nombre')}</span></button><a class="opcion" href="${u('/con-diccionario')}" download>${ico('bajar')}<span>${t('Descargar con su diccionario')}<small>${t('CSV con etiquetas, códigos y datos perdidos. Se puede volver a traer')}</small></span></a><a class="opcion" href="${u('/csv')}" download>${ico('bajar')}<span>${t('Descargar solo los valores')}<small>CSV</small></span></a><hr><button class="opcion" data-accion="datos-borrar">${ico('borrar')}<span>${t('Borrar la tabla y sus análisis')}</span></button>`, 'btn', 'derecha'))}
    ${quien.length ? aviso(t('Parece que hay datos que identifican a las personas: {v}. Si no los necesitas para analizar, quítalos.', { v: quien.map((x) => `<strong>${esc(x.nombre)}</strong>`).join(', ') })) : ''}
    ${dudosas.length ? aviso(t('En {v} todos los números tienen tres decimales. Si ese signo separaba los miles, quítalo en el archivo y vuelve a subirlo: ahora «1.200» cuenta como uno con dos.', { v: dudosas.map((x) => `<strong>${esc(x.nombre)}</strong>`).join(', ') })) : ''}
    <nav class="segmentado pestanas-mapa" aria-label="${t('Partes')}">${PARTES.map(([k, n]) => `<a href="#analisis/${a}${k ? `/${k}` : ''}" class="${k === parte ? 'activo' : ''}" ${k === parte ? 'aria-current="page"' : ''}>${t(n)}</a>`).join('')}</nav><div id="datos-parte"></div>`;
  const caja = $('#datos-parte', v);
  if (parte === '') return (await import('./variables.js')).default(caja);
  if (parte === 'entrevistas') return (await import('./mixto.js')).default(caja);
  if (parte === 'filas') return filas(caja, Number(c) || 0);
  if (parte === 'resultados') return resultados(caja);
  await catalogo();
  return c ? formulario(caja, c, `#analisis/${a}/analizar`) : elegir(caja);
}

// ------------------------------------------------------------------ entrada
async function inicio(v) {
  const [{ tablas }, m] = await Promise.all([api('/api/datos'), motor()]);
  const cargar = `<label class="btn primario">${ico('subir')}${t('Cargar datos')}<input type="file" id="archivo-datos" accept=".csv,.tsv,.txt,.xlsx,.xlsm,.ods,.sav,.zsav,.zip" hidden></label>`;
  v.innerHTML = `${cabecera(t('Análisis'), t('Los datos de tu estudio: descríbelos, compara grupos, valida escalas y cruza encuestas con entrevistas. Todo se calcula en este equipo.'), tablas.length ? cargar : '')}<div id="motor-caja">${cajaMotor(m)}</div>
    ${tablas.length ? `<div class="rejilla dos">${tablas.map((x) => `<a class="panel tarjeta-revision" href="#analisis/${x.id}"><h3>${esc(x.nombre)}</h3><p class="tenue pequeno">${tn(x.filas, 'caso', 'casos')} · ${tn(x.columnas, 'variable', 'variables')}${x.analisis ? ` · ${tn(x.analisis, 'análisis hecho', 'análisis hechos')}` : ''}</p></a>`).join('')}</div>`
      : vacio('tabla', t('Aún no hay datos'), t('Sirven archivos de Excel, SPSS (.sav, con sus etiquetas), OpenDocument y CSV, como los que dan los formularios en línea.'), cargar)}
    <div class="rejilla par espacio-arriba"><a class="panel resumen-caja" href="#analisis/muestra"><h3>${ico('puntos')}${t('Cuántas personas hacen falta')}</h3><p class="tenue pequeno">${t('Antes de recoger datos: el tamaño de la muestra según el efecto que quieres detectar.')}</p></a>
      <a class="panel resumen-caja" href="#analisis/muestra/precision"><h3>${ico('ajustes')}${t('Precisión de una encuesta')}</h3><p class="tenue pequeno">${t('Cuántas respuestas necesitas para un margen de error, o qué margen tiene un porcentaje que ya tienes.')}</p></a>
      <a class="panel resumen-caja" href="#matriz"><h3>${ico('balanza')}${t('Metaanálisis')}</h3><p class="tenue pequeno">${t('Junta los resultados de varios estudios en uno. Parte de las cifras de una matriz.')}</p></a></div>`;
  $('#archivo-datos')?.addEventListener('change', (e) => subir(e.target.files[0]).catch((err) => avisar(err.message, 'error')));
}

const cajaMotor = (m) => (m.ruta ? '' : s.tarea ? `<div class="panel"><p id="motor-dice">${t('Preparando…')}</p><progress aria-label="${t('Avance')}" max="100" id="motor-barra"></progress></div>`
  : aviso(m.se_puede_preparar ? `${t('Para calcular hace falta preparar Python una vez: se descargan cuatro paquetes de pypi.org a la carpeta de RAGIS (unos 300 MB en disco), sin tocar nada más. Tus datos no salen de este equipo.')} <button class="btn mini" data-accion="motor-preparar">${ico('bajar')}${t('Preparar')}</button> <span class="pequeno">${t('Mientras tanto puedes descargar cada guion y correrlo tú, en Python o en R.')}</span>`
    : `${t('Para calcular aquí hace falta Python 3.9 o posterior.')} <a href="https://www.python.org/downloads/" target="_blank" rel="noopener noreferrer">python.org</a> <button class="btn mini" data-accion="motor-mirar">${t('Ya lo instalé')}</button> <span class="pequeno">${t('Mientras tanto puedes descargar cada guion y correrlo tú, en Python o en R.')}</span>`, 'info'));

async function subir(archivo, hoja = '') {
  if (!archivo) return;
  const f = new FormData();
  if (hoja) f.append('hoja', hoja);
  f.append('archivo', archivo);
  const r = await api('/api/datos', { formulario: f });
  if (r.otras_hojas.length && !hoja) {
    const x = await pedir(t('El libro tiene varias hojas'), [{ nombre: 'hoja', etiqueta: t('Con cuál trabajas'), tipo: 'lista', opciones: [r.hoja, ...r.otras_hojas].map((h) => [h, h]) }], t('Usar esta hoja'));
    if (x && x.hoja !== r.hoja) { await api(`/api/datos/${r.id}`, { metodo: 'DELETE' }); return subir(archivo, x.hoja); }
  }
  if (r.sin_nombre.length) avisar(t('{v} no tenía nombre en la primera fila. Mira si alguna fila trae una coma de más.', { v: r.sin_nombre.join(', ') }));
  if (r.miles.length) avisar(t('En {v} los miles venían separados: «1.200» se leyó como 1200.', { v: r.miles.join(', ') }));
  location.hash = `#analisis/${r.id}`;
}

// ------------------------------------------------------------------ datos y resultados
async function filas(c, desde) {
  const r = await api(u(`/filas?desde=${desde}`));
  const ir = (d, n, si) => (si ? `<a class="btn mini" href="#analisis/${s.t.id}/filas/${d}">${n}</a>` : '');
  c.innerHTML = `<div class="tabla-caja"><table class="tabla compacta"><thead><tr><th class="cifra">${t('Caso')}</th>${r.nombres.map((n) => `<th>${esc(n)}</th>`).join('')}</tr></thead><tbody>${r.filas.map((f, i) => `<tr><td class="cifra tenue">${entero(desde + i + 1)}</td>${f.map((x) => `<td>${esc(x.length > 80 ? `${x.slice(0, 80)}…` : x)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>
    <div class="barra espacio-arriba">${ir(Math.max(0, desde - 100), t('Anteriores'), desde > 0)}<span class="tenue pequeno">${t('Casos {a} a {b} de {n}', { a: entero(desde + 1), b: entero(desde + r.filas.length), n: entero(r.total) })}</span>${ir(desde + 100, t('Siguientes'), desde + 100 < r.total)}</div>`;
}

const nombreDe = (id) => t(s.catalogo.find((a) => a.id === id)?.nombre || id);
async function resultados(c) {
  await catalogo();
  const { analisis: v } = await api(u('/analisis'));
  c.innerHTML = v.length ? `<ul class="lista">${v.map((x) => `<li><a class="crece" href="#analisis/r/${x.id}"><strong>${esc(x.titulo)}</strong><div class="tenue pequeno">${esc(x.apa || '')}</div></a><span class="tenue pequeno">${dia(x.creado)}</span></li>`).join('')}</ul>`
    : vacio('grafico', t('Aún no hay ningún análisis'), t('Elige la técnica y las variables: cada resultado se guarda aquí.'), `<a class="btn primario" href="#analisis/${s.t.id}/analizar">${t('Analizar')}</a>`);
}

// ------------------------------------------------------------------ elegir y pedir un análisis
function elegir(c) {
  const grupos = [...new Set(s.catalogo.map((a) => a.grupo))].filter((g) => g !== 'Planear el estudio');
  c.innerHTML = `<div class="elegir-analisis">${grupos.map((g) => `<h3>${t(g)}</h3><div class="rejilla">${s.catalogo.filter((a) => a.grupo === g).map((a) => `<a class="tarjeta-analisis" href="#analisis/${s.t.id}/analizar/${a.id}"><strong>${t(a.nombre)}</strong><span>${t(a.para)}</span></a>`).join('')}</div>`).join('')}</div>`;
}

const TIPO = { numerica: 'numérica', ordinal: 'ordinal', nominal: 'categorías', texto: 'texto' };
const deTipo = (tipos) => s.t.variables.filter((v) => tipos.includes(v.tipo));
const elegida = (lista, n) => (lista || []).includes(n);
const etiquetaDe = (v) => `<span class="recorte">${esc(titulo(v))}</span>${v.etiqueta ? ` <span class="tenue pequeno">${esc(v.nombre)}</span>` : ''}`;

function rol(r, previo) {
  const v = deTipo(r.tipos);
  const ayuda = r.ayuda ? `<small>${t(r.ayuda)}</small>` : '';
  if (r.max === 1) return `<div class="rol"><label><span>${t(r.nombre)}</span>${ayuda}<select name="${r.id}"><option value="">${t('Elige…')}</option>${v.map((x) => `<option value="${esc(x.nombre)}" ${elegida([previo].flat(), x.nombre) ? 'selected' : ''}>${esc(titulo(x))} (${t(TIPO[x.tipo])})</option>`).join('')}</select></label></div>`;
  if (r.min === 2 && r.max === 2) return `<div class="rol"><span>${t(r.nombre)}</span>${ayuda}<div class="fila">${[0, 1].map((i) => `<select name="${r.id}" aria-label="${t(r.nombre)} ${i + 1}"><option value="">${t('Elige…')}</option>${v.map((x) => `<option value="${esc(x.nombre)}" ${previo?.[i] === x.nombre ? 'selected' : ''}>${esc(titulo(x))}</option>`).join('')}</select>`).join('')}</div></div>`;
  return `<div class="rol"><span>${t(r.nombre)}</span>${ayuda}${v.length > 8 ? `<input type="search" class="filtra-items" placeholder="${t('Filtrar…')}" aria-label="${t('Filtrar…')}">` : ''}<div class="lista-elegir" data-rol="${r.id}">${v.map((x) => `<div class="fila-item"><label class="en-linea"><input type="checkbox" name="${r.id}" value="${esc(x.nombre)}" ${elegida(previo, x.nombre) ? 'checked' : ''}>${etiquetaDe(x)}</label></div>`).join('') || `<p class="tenue pequeno">${t('Ninguna variable de esta tabla sirve aquí. Mira su tipo en «Variables».')}</p>`}</div><button type="button" class="enlace pequeno" data-accion="rol-todas">${t('Marcar las que se ven')}</button></div>`;
}

function opcion(o, previo) {
  const ayuda = o.ayuda ? `<small>${t(o.ayuda)}</small>` : '';
  const si = o.si ? `data-si="${o.si[0]}" data-vale="${o.si[1].join(' ')}"` : '';
  if (o.clase === 'eleccion') return `<div class="rol" ${si}><label><span>${t(o.nombre)}</span>${ayuda}<select name="op-${o.id}">${o.valores.map(([k, n]) => `<option value="${k}" ${(previo ?? o.omision) === k ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label></div>`;
  if (o.clase === 'numero') return `<div class="rol" ${si}><label><span>${t(o.nombre)}</span>${ayuda}<input name="op-${o.id}" inputmode="decimal" value="${esc(previo ?? o.omision)}"></label></div>`;
  if (o.clase === 'items') return '';
  const todas = deTipo(['numerica', 'ordinal', 'nominal']);
  if (o.clase === 'variable') return `<div class="rol" ${si}><label><span>${t(o.nombre)}</span>${ayuda}<select name="op-${o.id}"><option value="">${t('Elige…')}</option>${todas.map((x) => `<option value="${esc(x.nombre)}" ${previo === x.nombre ? 'selected' : ''}>${esc(titulo(x))}</option>`).join('')}</select></label></div>`;
  if (o.clase === 'variables') return `<div class="rol" ${si}><span id="n-${o.id}">${t(o.nombre)}</span>${ayuda}${todas.length > 8 ? `<input type="search" class="filtra-items" placeholder="${t('Filtrar…')}" aria-label="${t('Filtrar…')}">` : ''}<div class="lista-elegir" role="group" aria-labelledby="n-${o.id}">${todas.map((x) => `<div class="fila-item"><label class="en-linea"><input type="checkbox" name="op-${o.id}" value="${esc(x.nombre)}" ${previo?.includes(x.nombre) ? 'checked' : ''}>${etiquetaDe(x)}</label></div>`).join('')}</div></div>`;
  if (o.clase === 'ecuaciones') return opcionEcuaciones(o, previo, deTipo(['numerica', 'ordinal']), etiquetaDe);
  if (o.clase === 'parcial') return opcionParcial(o, previo);
  const fs = previo?.length ? previo.map((f) => f.nombre) : ['F1', 'F2'];
  return `<div class="rol"><span>${t(o.nombre)}</span>${ayuda}<div class="factores" id="factores">${fs.map((n) => `<input value="${esc(n)}" aria-label="${t('Nombre del factor')}" maxlength="60">`).join('')}<button type="button" class="btn mini" data-accion="factor-mas">${ico('mas')}${t('Otro factor')}</button></div>
    <input type="search" class="filtra-items" placeholder="${t('Filtrar…')}" aria-label="${t('Filtrar…')}"><div class="lista-elegir lista-factores">${deTipo(['numerica', 'ordinal']).map((x) => `<div class="fila-item"><span>${etiquetaDe(x)}</span><select data-item="${esc(x.nombre)}" aria-label="${esc(titulo(x))}" data-valor="${previo?.findIndex((f) => f.items.includes(x.nombre)) ?? -1}"></select></div>`).join('')}</div></div>`;
}
const listasDeFactores = () => {
  const fs = $$('#factores input').map((e) => e.value.trim());
  $$('.lista-factores select').forEach((e) => { const v = e.dataset.valor; e.innerHTML = `<option value="-1">—</option>${fs.map((n, i) => `<option value="${i}">${esc(n || `F${i + 1}`)}</option>`).join('')}`; e.value = fs[v] !== undefined ? v : '-1'; });
};

function formulario(c, id, vuelta) {
  const a = s.catalogo.find((x) => x.id === id);
  if (!a) { c.innerHTML = aviso(t('Ese análisis no existe.'), 'error'); return; }
  const p = s.previo?.tipo === id ? s.previo : {};
  s.previo = null;
  const inv = a.opciones.find((o) => o.clase === 'items');
  c.innerHTML = `<a class="migas" href="${vuelta}">${ico('atras')}${s.t.id ? t('Elegir otro análisis') : t('Análisis')}</a><form class="panel" id="form-analisis" data-tipo="${id}"><${s.t.id ? 'h2' : 'h1'} class="sin-margen">${t(a.nombre)}</${s.t.id ? 'h2' : 'h1'}><p class="tenue">${t(a.para)}</p>
    ${a.roles.map((r) => rol(r, p.roles?.[r.id])).join('')}${a.opciones.map((o) => opcion(o, p.opciones?.[o.id])).join('')}
    <div class="barra espacio-arriba"><button class="btn primario">${ico('grafico')}${t('Calcular')}</button>${menu(`${ico('bajar')}${t('Descargar el guion')}`, `<button type="button" class="opcion" data-accion="guion-bajar" data-lengua="r"><span>R<small>${t('Para RStudio, con sus datos')}</small></span></button><button type="button" class="opcion" data-accion="guion-bajar" data-lengua="py"><span>Python<small>${t('El mismo que corre RAGIS')}</small></span></button>`)}</div></form>`;
  const f = $('#form-analisis', c);
  if (inv) {
    // al lado de cada ítem, si está redactado al revés
    $$('[data-rol=vars] .fila-item', f).forEach((e) => { const n = $('input', e).value; e.insertAdjacentHTML('beforeend', `<label class="en-linea al-reves"><input type="checkbox" name="al-reves" value="${esc(n)}" ${elegida(p.opciones?.[inv.id], n) ? 'checked' : ''}>${t('al revés')}</label>`); });
  }
  listasDeFactores();
  const condicion = () => $$('[data-si]', f).forEach((e) => { e.hidden = !e.dataset.vale.split(' ').includes(f.elements[`op-${e.dataset.si}`].value); });
  condicion();
  montarEcuaciones(f);
  pintarParcial(f);
  f.addEventListener('change', (e) => { if (e.target.dataset.item) { e.target.dataset.valor = e.target.value; pintarParcial(f); } condicion(); });
  f.addEventListener('input', (e) => {
    if (e.target.closest('#factores')) listasDeFactores();
    if (e.target.classList.contains('filtra-items')) filtrar(e.target);
  });
  f.addEventListener('submit', (e) => { e.preventDefault(); calcular(f).catch((err) => avisar(err.message, 'error')); });
}

function leer(f) {
  const a = s.catalogo.find((x) => x.id === f.dataset.tipo);
  const marcados = (n) => $$(`[name="${CSS.escape(n)}"]`, f).filter((e) => (e.type === 'checkbox' ? e.checked : e.value)).map((e) => e.value);
  const op = {};
  a.opciones.forEach((o) => {
    if (o.clase === 'items') op[o.id] = marcados('al-reves');
    else if (o.clase === 'variables') op[o.id] = marcados(`op-${o.id}`);
    else if (o.clase === 'parcial') op[o.id] = leerParcial(f);
    else if (o.clase === 'modelo') op[o.id] = $$('#factores input', f).map((e, i) => ({ nombre: e.value.trim() || `F${i + 1}`, items: $$('.lista-factores select', f).filter((x) => x.value === String(i)).map((x) => x.dataset.item) }));
    else op[o.id] = f.elements[`op-${o.id}`].value;
  });
  return { tipo: a.id, roles: Object.fromEntries(a.roles.map((r) => [r.id, marcados(r.id)])), opciones: op };
}
/** «Comparar dos grupos: bienestar por sexo» */
function nombrar(p) {
  const de = (n) => titulo(s.t.variables.find((v) => v.nombre === n) || { nombre: n });
  const r = p.roles;
  const por = r.grupo?.[0] ? de(r.grupo[0]) : r.moderador?.[0] ? [r.independiente[0], r.moderador[0]].map(de).join(' × ') : '';
  const cola = r.dependiente?.[0] ? [de(r.dependiente[0]), por].filter(Boolean).join(` ${t('por')} `) : r.vars?.length && r.vars.length < 4 ? r.vars.map(de).join(', ') : r.vars?.length ? tn(r.vars.length, 'variable', 'variables') : p.tipo === 'invarianza' ? de(r.grupo[0]) : p.opciones.ecuaciones ? factoresDe(p.opciones.ecuaciones).join(', ') : '';
  return `${nombreDe(p.tipo)}${cola ? `: ${cola}` : ''}`.slice(0, 200);
}

async function calcular(f) {
  const pedido = leer(f);
  const b = $('button.primario', f);
  b.disabled = true;
  ocupado(b, true);
  try {
    const { id } = await api(u('/analisis'), { datos: { pedido, titulo: nombrar(pedido), idioma: IDIOMA } });
    location.hash = `#analisis/r/${id}`;
  } finally { b.disabled = false; ocupado(b, false); }
}

// ------------------------------------------------------------------ lo que salió
const celda = (x) => esc(x).replace(/^\*\*(.+)\*\*$/, '<strong>$1</strong>');
/** La lectura la escribe el propio cálculo, en el idioma que tenía RAGIS ese día. */
const enOtroIdioma = (h) => (/"idioma": "(en|es)"/.exec(h.guion)?.[1] || IDIOMA) !== IDIOMA;
async function resultado(v, id) {
  s.h = await api(`/api/datos/analisis/${id}`);
  const { h } = s;
  const o = h.salida;
  const exp = (f) => `/api/datos/analisis/${h.id}/exportar?formato=${f}&idioma=${IDIOMA}`;
  v.innerHTML = `<a class="migas" href="${h.tabla ? `#analisis/${h.tabla}/resultados` : '#analisis'}">${ico('atras')}${h.tabla ? t('Resultados') : t('Análisis')}</a>${cabecera(h.titulo, dia(h.creado), `<button class="btn" data-accion="hecho-repetir">${ico('editar')}${t('Cambiar algo')}</button>${botonTesis('analisis', h.id, 'btn')}${menu(`${ico('bajar')}${t('Exportar')}`, `${enDocumento(exp)}<a class="opcion" href="${exp('guion')}" download>${ico('carpeta')}<span>${t('Guiones y datos')}<small>${t('Python, R, el CSV y el resultado')}</small></span></a><hr><button class="opcion" data-accion="hecho-nombre">${ico('editar')}<span>${t('Cambiar el título')}</span></button><button class="opcion" data-accion="hecho-borrar">${ico('borrar')}<span>${t('Borrar este análisis')}</span></button>`, 'btn', 'derecha')}`)}
    ${enOtroIdioma(h) ? aviso(IDIOMA === 'en' ? t('Se calculó en español. Para leerlo en inglés, pulsa «Cambiar algo» y calcúlalo otra vez. Si lo exportas, ya sale en inglés.') : t('Se calculó en inglés. Para leerlo en español, pulsa «Cambiar algo» y calcúlalo otra vez. Si lo exportas, ya sale en español.'), 'info') : ''}${h.datos_cambiados ? aviso(t('La tabla ha cambiado desde que se calculó. Repítelo para usar los datos de ahora.')) : ''}
    <div class="panel resultado"><div class="lectura-analisis">${o.lectura.map((x) => `<p>${esc(x)}</p>`).join('')}</div>${o.apa ? `<div class="frase-apa"><span>${esc(o.apa)}</span><button class="btn mini" data-accion="copiar" data-texto="${esc(o.apa)}">${ico('copiar')}${t('Copiar')}</button></div>` : ''}
      ${o.graficos.length ? `<div class="graficas">${o.graficos.map(hueco).join('')}</div>` : ''}
      ${o.tablas.map((x, i) => `<div class="cabecera-tabla fila"><h3 class="crece">${esc(x.titulo)}</h3><button class="btn mini" data-accion="tabla-copiar" data-i="${i}" aria-label="${t('Copiar')}: ${esc(x.titulo)}">${ico('copiar')}${t('Copiar')}</button></div><div class="tabla-caja"><table class="tabla compacta"><thead><tr>${x.columnas.map((c, j) => `<th scope="col" class="${j ? 'cifra' : ''}">${esc(c)}</th>`).join('')}</tr></thead><tbody>${x.filas.map((f) => `<tr>${f.map((c, j) => (j ? `<td class="cifra">${celda(c)}</td>` : `<th scope="row">${celda(c)}</th>`)).join('')}</tr>`).join('')}</tbody></table></div>${x.nota ? `<p class="tenue pequeno">${esc(x.nota)}</p>` : ''}`).join('')}
      ${o.supuestos.length ? `<h3>${t('Comprobaciones')}</h3><ul class="supuestos">${o.supuestos.map((x) => `<li class="${x.bien ? '' : 'mirar'}">${ico(x.bien ? 'ok' : 'alerta')}<span><strong>${esc(x.que)}:</strong> ${esc(x.dice)}${x.bien ? '' : ` <span class="oculto-visual">(${t('revisar')})</span>`}</span></li>`).join('')}</ul>` : ''}</div>
    <div class="panel espacio-arriba"><label><strong>${t('Tu nota')}</strong><textarea id="nota-analisis" rows="2" placeholder="${t('Qué significa para tu pregunta, qué decidiste y por qué.')}">${esc(h.nota)}</textarea></label></div>
    <details class="panel espacio-arriba"><summary><strong>${t('Cómo se calculó')}</strong></summary><p class="pequeno">${esc(h.metodo[IDIOMA] || h.metodo.es)}</p><pre class="guion-caja" tabindex="0">${esc(h.guion)}</pre></details>`;
  montar(v, o.graficos);
  $('#nota-analisis').addEventListener('change', async (e) => { try { await api(`/api/datos/analisis/${h.id}`, { metodo: 'PUT', datos: { nota: e.target.value } }); avisar(t('Guardado.'), 'ok'); } catch (err) { avisar(err.message, 'error'); } });
}

Object.assign(acciones, {
  'motor-preparar': async () => {
    const { tarea } = await api('/api/datos/motor', { metodo: 'POST' });
    s.tarea = tarea;
    $('#motor-caja').innerHTML = cajaMotor(s.motor);
    const fin = async () => { s.tarea = null; await motor(true); if ($('#motor-caja')) $('#motor-caja').innerHTML = cajaMotor(s.motor); };
    seguir(tarea, fin, (x) => { if ($('#motor-dice')) { $('#motor-dice').textContent = tServidor(x.mensaje); $('#motor-barra').value = x.progreso; } if (x.estado === 'error') fin(); });
  },
  'motor-mirar': async () => { await motor(true); $('#motor-caja').innerHTML = cajaMotor(s.motor); if (!s.motor.ruta && !s.motor.se_puede_preparar) avisar(t('Sigue sin encontrarse Python 3.9 o posterior.'), 'error'); },
  'datos-nombre': async () => { const r = await pedir(t('Cambiar el nombre'), [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: s.t.nombre, requerido: true }], t('Guardar')); if (r) { await api(u(), { metodo: 'PUT', datos: r }); acciones.recargar(); } },
  'datos-borrar': async () => { if (!(await confirmar(t('¿Borrar esta tabla y todos sus análisis?'), t('Borrar'), `${t('No se puede deshacer. Tu archivo original no se toca.')} ${t('Sigue en las copias de seguridad ya hechas, y vuelve si recuperas una.')}`))) return; await api(u(), { metodo: 'DELETE' }); location.hash = '#analisis'; },
  'rol-todas': (b) => { const v = $$('.fila-item:not([hidden]) > label:first-child input', b.parentElement); const si = v.some((e) => !e.checked); v.forEach((e) => { e.checked = si; }); },
  'factor-mas': (b) => { const n = $$('#factores input').length + 1; b.insertAdjacentHTML('beforebegin', `<input value="F${n}" aria-label="${t('Nombre del factor')}" maxlength="60">`); listasDeFactores(); },
  'guion-bajar': async (b) => bajarCon(u(`/guion?lengua=${b.dataset.lengua}`), { pedido: leer($('#form-analisis')), idioma: IDIOMA }),
  'hecho-repetir': () => { s.previo = s.h.pedido; location.hash = s.h.tabla ? `#analisis/${s.h.tabla}/analizar/${s.h.pedido.tipo}` : `#analisis/muestra/${s.h.pedido.tipo}`; },
  'hecho-nombre': async () => { const r = await pedir(t('Cambiar el título'), [{ nombre: 'titulo', etiqueta: t('Título'), valor: s.h.titulo, requerido: true }], t('Guardar')); if (r) { await api(`/api/datos/analisis/${s.h.id}`, { metodo: 'PUT', datos: r }); acciones.recargar(); } },
  'hecho-borrar': async () => { if (!(await confirmar(t('¿Borrar este análisis?'), t('Borrar'), t('Los datos se quedan; se va el resultado, su guion y tu nota.')))) return; await api(`/api/datos/analisis/${s.h.id}`, { metodo: 'DELETE' }); location.hash = s.h.tabla ? `#analisis/${s.h.tabla}/resultados` : '#analisis'; },
  // con tabuladores para la hoja de cálculo y con formato para el procesador de textos
  'tabla-copiar': async (b) => { const x = s.h.salida.tablas[b.dataset.i]; const f = [x.columnas, ...x.filas].map((r) => r.map((c) => c.replace(/\*\*/g, ''))); await copiar(f.map((r) => r.join('\t')).join('\n'), t('Tabla copiada.'), `<table>${f.map((r, i) => `<tr>${r.map((c) => (i ? `<td>${esc(c)}</td>` : `<th>${esc(c)}</th>`)).join('')}</tr>`).join('')}</table>`); },
});
