// RAGIS · panel de Word: buscar en la biblioteca, citar donde está el cursor, cambiar de estilo y mirar si la fuente lo dice.
// Habla con el documento con el Office.js de Microsoft, y con RAGIS por https en este mismo equipo.
/* global Office, Word */

const $ = (q, d = document) => d.querySelector(q);
const esc = (x) => String(x ?? '').replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const DE_CITA = /ADDIN\s+(ZOTERO_ITEM|CSL_CITATION|Mendeley)/i;
const DE_LISTA = /CSL_BIBLIOGRAPHY/;
const DE_NOMBRE = /^_RAGIS_n_/i;
let textos = {};
let elegidas = [];
let estilos = [];

const t = (x, v = {}) => (textos[x] || x).replace(/\{(\w+)\}/g, (m, k) => v[k] ?? m);

async function api(ruta, datos) {
  const r = await fetch(`/api/${ruta}`, {
    method: datos ? 'POST' : 'GET', body: datos && JSON.stringify(datos),
    headers: { 'X-Clave-Ragis': localStorage.getItem('ragis.clave') || '', ...(datos ? { 'Content-Type': 'application/json' } : {}) },
  }).catch(() => { throw new Error(t('RAGIS no responde. Ábrelo en este equipo y vuelve a intentarlo.')); });
  const v = await r.json().catch(() => ({}));
  if (r.ok) return v;
  if (r.status === 401) { localStorage.removeItem('ragis.clave'); pedirClave(); }
  throw new Error(t(v.error || 'RAGIS no pudo hacerlo.'));
}

function avisar(texto, clase = '') {
  $('#avisos').innerHTML = `<p class="aviso ${clase}">${texto}</p>`;
}

/** Hace algo con el botón apagado y, si falla, lo dice. */
async function hacer(boton, f) {
  boton.disabled = true;
  try { await f(); } catch (e) { avisar(esc(e.message), 'mal'); } finally { boton.disabled = false; }
}

// ---------------------------------------------------------------- el documento

/** Los campos de cita del documento, en orden, con lo que se lee en cada uno, y los nombres de «Soto (2020)». */
async function leer(ctx) {
  const cuerpo = ctx.document.body;
  const notas = [cuerpo.footnotes, cuerpo.endnotes];
  notas.forEach((n) => n.load('items'));
  cuerpo.fields.load('items/code');
  const nombres = cuerpo.getRange('Whole').getBookmarks(true, true);
  await ctx.sync();
  const sitios = [cuerpo.fields, ...notas.flatMap((n) => n.items.map((x) => x.body.fields))];
  sitios.slice(1).forEach((s) => s.load('items/code'));
  await ctx.sync();
  const campos = sitios.flatMap((s, i) => s.items.map((campo) => ({ campo, codigo: campo.code, en_nota: i > 0 }))).filter((c) => DE_CITA.test(c.codigo) || DE_LISTA.test(c.codigo));
  campos.forEach((c) => { c.dentro = c.campo.result; c.dentro.load('text'); });
  const marcas = nombres.value.filter((n) => DE_NOMBRE.test(n)).map((nombre) => ({ nombre, sitio: ctx.document.getBookmarkRangeOrNullObject(nombre) }));
  marcas.forEach((m) => m.sitio.load('text'));
  await ctx.sync();
  return { citas: campos.filter((c) => !DE_LISTA.test(c.codigo)), lista: campos.find((c) => DE_LISTA.test(c.codigo)), marcas: marcas.filter((m) => !m.sitio.isNullObject) };
}

/** Escribe unos trozos en el sitio de lo que haya, con su cursiva, su negrita y su número volado. */
function escribir(sitio, trozos) {
  if (!trozos.length) sitio.insertText('', 'Replace');
  const con = trozos.some((x) => x.cursiva || x.negrita || x.volada);
  trozos.forEach((x, i) => {
    const r = sitio.insertText(x.texto, i ? 'End' : 'Replace');
    if (con) { r.font.italic = x.cursiva; r.font.bold = x.negrita; r.font.superscript = x.volada; }
  });
}

const enRenglones = (lista) => lista.flatMap((e, i) => (i ? [{ texto: '\n' }, ...e] : e));

/** Vuelve a escribir todas las citas y la lista en el estilo elegido. */
async function actualizar(ctx, { a_mano = false } = {}) {
  const { estilo, idioma } = elegido();
  const d = await leer(ctx);
  if (!d.citas.length) return { nada: true };
  const r = await api('componer', { estilo, idioma, a_mano, campos: d.citas.map((c) => ({ codigo: c.codigo, texto: c.dentro.text })), marcas: d.marcas.map((m) => ({ nombre: m.nombre, texto: m.sitio.text })) });
  for (const c of r.citas.filter((x) => x.codigo)) {
    const suya = d.citas[c.i];
    if (suya.codigo.trim() === c.codigo.trim() && suya.dentro.text === c.despues) continue;
    suya.campo.code = c.codigo;
    escribir(suya.dentro, c.trozos);
    const m = c.nombre && d.marcas.find((x) => x.nombre === c.nombre.de);
    if (m) m.sitio.insertText(c.nombre.texto, 'Replace').insertBookmark(c.nombre.a);
  }
  if (d.lista && !r.por_archivo) escribir(d.lista.dentro, enRenglones(r.lista));
  if (!r.por_archivo) ctx.document.properties.customProperties.add(r.propiedad.nombre, r.propiedad.valor);
  await ctx.sync();
  return { ...r, con_lista: !!d.lista, en_notas: d.citas.some((c) => c.en_nota) };
}

function contar(r) {
  if (r.nada) { avisar(t('Este documento no tiene citas que RAGIS conozca.')); return; }
  const fuera = r.obras.filter((o) => !o.en_biblioteca);
  const n = (e) => r.citas.filter((c) => c.estado === e).length;
  const lineas = [r.por_archivo ? t('Este estilo lleva las citas en notas al pie o en números volados: el panel no puede ponerlas. Guarda el documento y súbelo en RAGIS, en Verificar → Poner las citas.') : t('Citas al día: {n}.', { n: n('viva') })];
  if (n('a_mano')) lineas.push(`${t('Cambiadas a mano, se quedaron como estaban: {n}.', { n: n('a_mano') })} <button type="button" id="a-mano">${t('Volver a escribirlas')}</button>`);
  if (n('quieta')) lineas.push(t('Sin los datos de su obra dentro, se quedaron como estaban: {n}.', { n: n('quieta') }));
  if (fuera.length) lineas.push(`${t('No están en tu biblioteca:')} ${fuera.map((o) => esc(o.cita)).join('; ')}`);
  if (r.en_notas) lineas.push(t('Hay citas en notas al pie: si el estilo numera las obras, súbelo a RAGIS al final para que el orden sea el bueno.'));
  if (!r.con_lista && !r.por_archivo) lineas.push(t('Falta la lista de referencias: pon el cursor donde vaya y pulsa «Poner la lista aquí».'));
  r.avisos.forEach((x) => lineas.push(esc(x)));
  avisar(lineas.join('<br>'), r.por_archivo ? 'mal' : 'bien');
  $('#a-mano')?.addEventListener('click', (e) => hacer(e.target, () => Word.run(async (ctx) => contar(await actualizar(ctx, { a_mano: true })))));
}

/** La cita elegida, donde está el cursor. */
async function citar() {
  const forma = $('[name=forma]:checked').value;
  const c = await api('cita', { obras: elegidas.map(({ clave, pagina, antes, despues }) => ({ clave, pagina, antes, despues })), en_la_frase: forma === 'frase', solo_anio: forma === 'anio' });
  await Word.run(async (ctx) => {
    const cursor = ctx.document.getSelection();
    let sitio = cursor.getRange('End');
    const antes = cursor.paragraphs.getLast().getRange('Start').expandTo(sitio);
    antes.load('text');
    await ctx.sync();
    if (/[^\s([¿¡«“/—-]$/.test(antes.text)) sitio = sitio.insertText(' ', 'End').getRange('After');
    if (c.nombre) {
      const nombre = sitio.insertText(c.nombre, 'End');
      nombre.insertBookmark(c.marca);
      sitio = nombre.getRange('After');
    }
    const campo = sitio.insertField('End', Word.FieldType.addin, '', false);
    campo.code = c.codigo;
    await ctx.sync();
    const r = await actualizar(ctx);
    campo.select('End');
    await ctx.sync();
    contar(r);
  });
  elegidas = [];
  pintarElegidas();
}

async function ponerLista() {
  await Word.run(async (ctx) => {
    const d = await leer(ctx);
    if (!d.lista) {
      const campo = ctx.document.getSelection().getRange('End').insertField('End', Word.FieldType.addin, '', false);
      campo.code = ' ADDIN ZOTERO_BIBL {"uncited":[],"omitted":[],"custom":[]} CSL_BIBLIOGRAPHY ';
      await ctx.sync();
    }
    contar(await actualizar(ctx));
  });
}

/** Las citas del párrafo donde está el cursor, para elegir cuál se comprueba. */
async function deEsteParrafo() {
  await Word.run(async (ctx) => {
    const p = ctx.document.getSelection().paragraphs.getFirst();
    p.load('text');
    p.fields.load('items/code');
    await ctx.sync();
    const suyas = p.fields.items.filter((f) => DE_CITA.test(f.code)).map((f) => ({ codigo: f.code, dentro: f.result }));
    suyas.forEach((c) => c.dentro.load('text'));
    await ctx.sync();
    const caja = $('#comprobar');
    if (!suyas.length) { caja.innerHTML = `<p class="tenue">${t('En este párrafo no hay citas. Pon el cursor en la frase que quieras comprobar.')}</p>`; return; }
    const v = suyas.map((c, i) => ({ codigo: c.codigo, texto: c.dentro.text, parrafo: p.text, vez: suyas.slice(0, i).filter((x) => x.dentro.text === c.dentro.text).length }));
    caja.innerHTML = `<ul>${v.map((c, i) => `<li><button type="button" data-cual="${i}">${esc(c.texto)}</button></li>`).join('')}</ul>`;
    caja.onclick = (e) => {
      const b = e.target.closest('[data-cual]');
      if (b) hacer(b, () => comprobar(v[b.dataset.cual]));
    };
  });
}

const DICE = { respalda: ['bien', 'La fuente lo dice'], contradice: ['mal', 'La fuente dice otra cosa'], no_consta: ['mal', 'No lo encontré en la fuente'], sin_texto: ['', 'Sin comprobar'], sin_comprobar: ['', 'Sin comprobar'] };

async function comprobar(c) {
  avisar(t('Leyendo la fuente… Puede tardar un minuto.'));
  const r = await api('respalda', c);
  avisar(`<strong>${esc(r.afirmacion)}</strong>`);
  $('#avisos').innerHTML += r.obras.map((o) => {
    const [clase, titulo] = DICE[o.estado] || DICE.sin_comprobar;
    return `<div class="aviso ${clase}"><strong>${esc(o.cita)}: ${t(titulo)}</strong><br>${esc(t(o.motivo))}${o.apoyo && /^(respalda|contradice)$/.test(o.estado) ? `<br><q>${esc(o.apoyo)}</q>${o.pagina ? ` (${t('p. {n}', { n: o.pagina })})` : ''}` : ''}</div>`;
  }).join('') + `<p class="tenue">${t('Lo mira el modelo de IA que tengas en RAGIS y puede equivocarse: decide tú.')}</p>`;
}

// ---------------------------------------------------------------- la página

const elegido = () => ({ estilo: $('#estilo').value, idioma: $('#idioma').value });

function pintarElegidas() {
  $('#elegidas').innerHTML = elegidas.map((o, i) => `<div class="elegida"><header><strong>${esc(o.cita)}</strong><button type="button" data-quitar="${i}" aria-label="${t('Quitar')}: ${esc(o.cita)}">×</button></header>
    <div class="fila"><label>${t('Página')}<input data-campo="${i}/pagina" value="${esc(o.pagina)}" placeholder="15-18"></label><label>${t('Antes')}<input data-campo="${i}/antes" value="${esc(o.antes)}" placeholder="${t('véase')}"></label><label>${t('Después')}<input data-campo="${i}/despues" value="${esc(o.despues)}"></label></div></div>`).join('');
  $('#citar').disabled = !elegidas.length;
  const varias = elegidas.length > 1;
  $('[value=frase]').disabled = varias;
  if (varias && $('[value=frase]').checked) $('[value=normal]').checked = true;
}

let reloj;
let ultima = 0;
function vaciarBusqueda() {
  ultima += 1;
  $('#buscar').value = '';
  $('#halladas').innerHTML = '';
}

async function buscar() {
  const q = $('#buscar').value.trim();
  const esta = ++ultima;
  if (!q) { $('#halladas').innerHTML = ''; return; }
  const r = await api(`obras?q=${encodeURIComponent(q)}`);
  if (esta !== ultima) return;
  $('#halladas').innerHTML = r.obras.length ? `<ul>${r.obras.map((o) => `<li><button type="button" data-obra="${esc(o.clave)}" data-cita="${esc(o.cita)}"><strong>${esc(o.cita)}</strong>${esc(o.titulo)}</button></li>`).join('')}</ul>${r.hay > r.obras.length ? `<p class="tenue">${t('Se ven {n} de {m}: escribe algo más.', { n: r.obras.length, m: r.hay })}</p>` : ''}` : `<p class="tenue">${t('No hay ninguna obra así en tu biblioteca.')}</p>`;
}

function pedirClave() {
  $('#panel').innerHTML = `<form id="form-clave"><h1>${t('Conectar con RAGIS')}</h1><p>${t('En RAGIS, abre Verificar → Poner las citas → Panel para Word, y copia aquí la clave que te da.')}</p>
    <label for="clave">${t('Clave')}</label><input id="clave" type="password" autocomplete="off" required><div class="barra"><button class="primario">${t('Conectar')}</button></div></form>`;
  $('#form-clave').addEventListener('submit', (e) => {
    e.preventDefault();
    localStorage.setItem('ragis.clave', $('#clave').value.trim());
    hacer($('button', e.target), abrir);
  });
  $('#clave').focus();
}

async function delDocumento() {
  return Word.run(async (ctx) => {
    const p = ctx.document.properties.customProperties.getItemOrNullObject('RAGIS');
    p.load('value');
    await ctx.sync();
    const v = p.isNullObject ? '' : String(p.value);
    return Object.fromEntries(v.split(';').map((x) => x.split('=')));
  });
}

async function abrir() {
  ({ estilos } = await api('estilos'));
  const suyo = await delDocumento();
  const estilo = suyo.estilo || localStorage.getItem('ragis.estilo') || 'apa';
  const idioma = suyo.idioma || localStorage.getItem('ragis.idioma') || (document.documentElement.lang === 'en' ? 'en' : 'es');
  const op = (v, x, si) => `<option value="${esc(v)}" ${si ? 'selected' : ''}>${esc(x)}</option>`;
  const forma = (v, x, ejemplo) => `<label class="uno"><input type="radio" name="forma" value="${v}" ${v === 'normal' ? 'checked' : ''}><span>${t(x)} <span class="tenue">${t(ejemplo)}</span></span></label>`;
  $('#panel').innerHTML = `<section><h1>${t('Citar')}</h1><label for="buscar">${t('Buscar en tu biblioteca')}</label><input id="buscar" type="search" autocomplete="off" placeholder="${t('Autor, título o año')}"><div id="halladas" aria-live="polite"></div><div id="elegidas"></div>
      <fieldset><legend>${t('Cómo')}</legend>${forma('normal', 'Entre paréntesis', '(Soto, 2020)')}${forma('frase', 'En la frase', 'Soto (2020)')}${forma('anio', 'Solo el año', '(2020)')}</fieldset>
      <div class="barra"><button type="button" class="primario" id="citar" disabled>${t('Poner la cita donde está el cursor')}</button></div></section>
    <section><h2>${t('Estilo')}</h2><label for="estilo">${t('Estilo de las citas')}</label><select id="estilo">${estilos.map((e) => op(e.id, t(e.nombre), e.id === estilo)).join('')}</select>
      <label for="idioma">${t('Idioma de la lista')}</label><select id="idioma">${op('es', t('Español'), idioma === 'es')}${op('en', t('Inglés'), idioma === 'en')}</select>
      <div class="barra"><button type="button" id="todas">${t('Actualizar las citas')}</button><button type="button" id="lista">${t('Poner la lista aquí')}</button></div></section>
    <section><h2>${t('¿Lo dice la fuente?')}</h2><p class="tenue">${t('Pon el cursor en una frase con cita y RAGIS busca en el texto de la obra si la respalda.')}</p><button type="button" id="ver-parrafo">${t('Ver las citas de este párrafo')}</button><div id="comprobar"></div></section>
    <section><button type="button" id="olvidar">${t('Desconectar este panel')}</button></section>`;
  $('#avisos').innerHTML = '';
  pintarElegidas();
  $('#buscar').addEventListener('input', () => { clearTimeout(reloj); reloj = setTimeout(() => buscar().catch((e) => avisar(esc(e.message), 'mal')), 200); });
  $('#halladas').addEventListener('click', (e) => {
    const b = e.target.closest('[data-obra]');
    if (!b) return;
    if (!elegidas.some((o) => o.clave === b.dataset.obra)) elegidas.push({ clave: b.dataset.obra, cita: b.dataset.cita, pagina: '', antes: '', despues: '' });
    pintarElegidas();
    vaciarBusqueda();
    $(`[data-campo="${elegidas.findIndex((o) => o.clave === b.dataset.obra)}/pagina"]`).focus();
  });
  $('#elegidas').addEventListener('input', (e) => { const [i, k] = e.target.dataset.campo.split('/'); elegidas[i][k] = e.target.value; });
  $('#elegidas').addEventListener('click', (e) => {
    const b = e.target.closest('[data-quitar]');
    if (b) { elegidas.splice(b.dataset.quitar, 1); pintarElegidas(); $('#buscar').focus(); }
  });
  $('#citar').addEventListener('click', async (e) => { await hacer(e.target, citar); pintarElegidas(); });
  $('#todas').addEventListener('click', (e) => hacer(e.target, () => Word.run(async (ctx) => contar(await actualizar(ctx)))));
  $('#lista').addEventListener('click', (e) => hacer(e.target, ponerLista));
  $('#ver-parrafo').addEventListener('click', (e) => hacer(e.target, deEsteParrafo));
  $('#olvidar').addEventListener('click', () => { localStorage.removeItem('ragis.clave'); pedirClave(); });
  ['estilo', 'idioma'].forEach((k) => $(`#${k}`).addEventListener('change', (e) => {
    localStorage.setItem(`ragis.${k}`, e.target.value);
    hacer(e.target, () => Word.run(async (ctx) => contar(await actualizar(ctx))));
  }));
}

async function empezar() {
  const idioma = (window.Office?.context?.displayLanguage || navigator.language || 'es').toLowerCase();
  if (!idioma.startsWith('es')) {
    textos = await fetch('/en.json').then((r) => r.json()).catch(() => ({}));
    document.documentElement.lang = 'en';
  }
  if (!window.Office) { $('#panel').innerHTML = `<p>${t('No se pudo cargar el programa de Microsoft que deja hablar con Word (office.js). Hace falta conexión a internet.')}</p>`; return; }
  const { host } = await Office.onReady();
  if (host !== 'Word' || !Office.context.requirements.isSetSupported('WordApi', '1.5')) { $('#panel').innerHTML = `<p>${t('Este panel necesita Word 16.70 o posterior (Office 2024 o Microsoft 365). Con otro programa, sube el documento en RAGIS, en Verificar → Poner las citas.')}</p>`; return; }
  if (!localStorage.getItem('ragis.clave')) { pedirClave(); return; }
  await abrir().catch((e) => avisar(esc(e.message), 'mal'));
}
empezar();
