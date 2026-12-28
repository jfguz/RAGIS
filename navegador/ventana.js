// La ventana de la extensión. Lee la página abierta al pulsar el icono, enseña lo que encontró y lo manda a RAGIS, en este
// equipo, cuando la persona pulsa «Guardar». Todo lo que viene de la página se pone como texto, nunca como HTML.
const nav = globalThis.browser ?? chrome;
const $ = (id) => document.getElementById(id);
let conexion = null, pestana = null;

function h(etiqueta, atributos = {}, ...hijos) {
  const e = document.createElement(etiqueta);
  for (const [k, v] of Object.entries(atributos)) {
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, '');
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  e.append(...hijos.flat().filter((x) => x != null && x !== false));
  return e;
}
const boton = (texto, al, clase = '') => h('button', { type: 'button', class: clase, onclick: al }, texto);
const caja = (clase, ...hijos) => h('div', { class: `caja ${clase}` }, hijos.map((x) => (typeof x === 'string' ? h('p', {}, x) : x)));

function pintar(titulo, ...hijos) {
  $('titulo').textContent = titulo;
  $('cuerpo').replaceChildren(...hijos.flat().filter(Boolean));
  estado('');
  $('titulo').focus();
}
function estado(texto, mal = false) {
  $('estado').textContent = texto;
  $('estado').className = mal ? 'error' : '';
}

// ------------------------------------------------------------------ hablar con RAGIS

class SinRagis extends Error {}
class ClaveMala extends Error {}

async function pedir(ruta, cuerpo, de = conexion) {
  const json = !(cuerpo instanceof FormData);
  let r;
  try {
    r = await fetch(`${de.base}/api/navegador/${ruta}`, {
      method: 'POST', credentials: 'omit', redirect: 'error', cache: 'no-store',
      headers: { 'X-RAGIS-Clave': de.clave, ...(json ? { 'Content-Type': 'application/json' } : {}) }, body: json ? JSON.stringify(cuerpo) : cuerpo,
    });
  } catch { throw new SinRagis(); }
  const v = await r.json().catch(() => ({}));
  if (r.status === 401) throw new ClaveMala(v.error);
  if (!r.ok) throw new Error(v.error || `HTTP ${r.status}`);
  return v;
}

function fallo(e, otraVez) {
  if (e instanceof ClaveMala) return conectar(t(e.message));
  if (e instanceof SinRagis) {
    return pintar(t('RAGIS no responde'), h('p', {}, t('No hay respuesta en {0}. Ábrelo y vuelve a intentarlo.', conexion.base)), h('div', { class: 'botones' }, boton(t('Volver a intentarlo'), otraVez, 'principal'), boton(t('Cambiar la conexión'), () => conectar())));
  }
  estado(t('Algo falló: {0}', t(e.message)), true);
}

// ------------------------------------------------------------------ la conexión

/// «http://127.0.0.1:19991#clave», o con «/p/3» si es un proyecto de un servidor de equipos.
function leerConexion(texto) {
  const m = String(texto).trim().match(/^(https?:\/\/[^\s#]+?)\/?#([0-9a-f]{64})$/i);
  if (!m) throw new Error('Eso no es una clave de RAGIS. Cópiala entera: empieza por http:// y lleva una almohadilla (#).');
  const u = new URL(m[1]);
  if (u.protocol !== 'http:' || !['127.0.0.1', 'localhost'].includes(u.hostname) || u.username || !/^\/(p\/\d+)?$/.test(u.pathname)) throw new Error('La extensión solo se conecta con un RAGIS que esté en este equipo.');
  return { base: u.origin + u.pathname.replace(/\/$/, ''), clave: m[2].toLowerCase() };
}

function conectar(aviso = '') {
  const campo = h('input', { type: 'password', id: 'clave', autocomplete: 'off', spellcheck: 'false', 'aria-describedby': 'para-que' });
  const probar = async (ev) => {
    ev.preventDefault();
    try {
      const c = leerConexion(campo.value);
      // Firefox lo pregunta la primera vez; en Chrome y Edge ya se aceptó al instalar
      const si = await nav.permissions.request({ origins: ['http://127.0.0.1/*', 'http://localhost/*'] });
      if (!si) throw new Error('Sin ese permiso, el navegador no deja hablar con RAGIS.');
      conexion = c;
      await pedir('mirar', { obras: [] }, c);
      await nav.storage.local.set({ conexion: c });
      pintar(t('Conectado'), caja('ok', t('Ya puedes cerrar esto y pulsar el icono en la página de un artículo.')), h('div', { class: 'botones' }, boton(t('Volver'), empezar, 'principal')));
    } catch (e) {
      if (e instanceof SinRagis) return estado(t('No hay respuesta en {0}. Ábrelo y vuelve a intentarlo.', conexion.base), true);
      estado(t(e.message), true);
    }
  };
  pintar(t('Conectar con RAGIS'), aviso && caja('error', aviso),
    h('ol', {}, h('li', {}, t('Abre RAGIS y ve a Ajustes, Navegador.')), h('li', {}, t('Crea una clave y cópiala: se enseña una sola vez.')), h('li', {}, t('Pégala aquí.'))),
    h('form', { onsubmit: probar }, h('label', {}, h('span', {}, t('Clave de conexión')), campo, h('span', { class: 'ayuda', id: 'para-que' }, t('Esta clave solo sirve para guardar referencias: no deja leer tu biblioteca.'))),
      h('div', { class: 'botones' }, h('button', { class: 'principal' }, t('Conectar')), conexion && boton(t('Olvidar esta conexión'), olvidar))));
  campo.focus();
}

async function olvidar() {
  await nav.storage.local.remove('conexion');
  conexion = null;
  conectar();
}

// ------------------------------------------------------------------ leer la página

const esPdf = (u) => /\.pdf($|[?#])/i.test(u) || /arxiv\.org\/pdf\//.test(u);

async function leer() {
  try {
    const [r] = await nav.scripting.executeScript({ target: { tabId: pestana.id }, files: ['leer.js'] });
    if (r?.result) return r.result;
  } catch { /* una página del navegador, o su visor de PDF */ }
  return esPdf(pestana.url || '') ? { clase: 'pdf', obras: [{ titulo: '', autores: [], url: pestana.url }] } : { clase: 'cerrada', obras: [] };
}

async function empezar() {
  pintar(t('Guardar en RAGIS'));
  estado(t('Leyendo la página…'));
  [pestana] = await nav.tabs.query({ active: true, currentWindow: true });
  const p = await leer();
  if (p.clase === 'obra') return comprobar(p.obras[0], false);
  if (p.clase === 'pdf') return p.obras[0].doi || p.obras[0].arxiv || p.obras[0].pmcid ? comprobar(p.obras[0], true) : soloPdf();
  if (p.clase === 'lista') return elegir(p.obras);
  pintar(t('No hay nada que guardar'), h('p', {}, t(p.clase === 'nada' ? 'En esta página no encontré ninguna obra. Prueba en la página del artículo, no en la portada de la revista.' : 'El navegador no deja leer esta página.')), pie());
}
const pie = () => h('div', { class: 'botones' }, boton(t('Cambiar la conexión'), () => conectar(), 'enlace'));

// ------------------------------------------------------------------ una obra

const TIPOS = [['article', 'Artículo'], ['book', 'Libro'], ['chapter', 'Capítulo'], ['thesis', 'Tesis'], ['conference', 'Congreso'], ['report', 'Informe']];
const campo = (id, nombre, control, ayuda) => { control.id = id; control.name = id; return h('label', {}, h('span', {}, t(nombre)), control, ayuda && h('span', { class: 'ayuda' }, t(ayuda))); };
const linea = (valor) => h('input', { type: 'text', value: valor ?? '', autocomplete: 'off' });
const parrafo = (valor) => { const e = h('textarea', { rows: 2 }); e.value = valor ?? ''; return e; };

async function comprobar(vista, dePdf, puesto = {}) {
  pintar(t('Guardar en RAGIS'), vista.titulo && h('p', {}, h('b', {}, vista.titulo)));
  estado(t('Comprobando en las bases…'));
  try {
    const v = await pedir('mirar', { obras: [vista] });
    ficha({ ...v.obras[0], sin_red: v.sin_red }, vista, dePdf, puesto);
  } catch (e) { fallo(e, () => comprobar(vista, dePdf, puesto)); }
}

function avisos(o, repetir) {
  const r = o.referencia, x = [];
  const con = (doi, mas = {}) => boton(t('Usar ese DOI'), () => repetir({ doi, ...mas }), 'enlace');
  if (o.retractado) x.push(caja('error', t('Este artículo está retractado.')));
  if (o.ya_esta) x.push(caja('aviso', t('Ya está en tu biblioteca: solo se añadirá lo que le falte, tus etiquetas y tu nota.')));
  if (o.aviso === 'otra_obra') x.push(caja('error', t('Ese DOI es de otra obra: «{0}».', o.registro.titulo)));
  else if (o.doi_estado === 'no_existe') x.push(caja('error', t('Ese DOI no existe. Corrígelo o bórralo.')));
  else if (o.sin_red) x.push(caja('aviso', t('RAGIS está sin conexión: se guardará sin comprobar.')));
  else if (o.doi_estado === 'verificado') x.push(caja('ok', [t('DOI comprobado.'), o.abierta ? t('Hay una copia abierta.') : ''].join(' ').trim()));
  else if (o.doi_estado === 'sin_metadatos') x.push(caja('aviso', t('El DOI existe, pero ninguna base tiene sus datos.')));
  else if (o.sin_respuesta) x.push(caja('aviso', t('No se pudo comprobar: las bases no respondieron. Puedes guardarlo así.')));
  else if (o.propuesta?.seguro) x.push(caja('aviso', t('Sin DOI en la página. Crossref tiene uno para esta obra: {0}', o.propuesta.doi), con(o.propuesta.doi)));
  else if (o.propuesta) x.push(caja('aviso', t('Sin DOI en la página. Crossref tiene uno para una obra parecida, «{0}» ({1}).', o.propuesta.obra.titulo, o.propuesta.obra.anio), con(o.propuesta.doi)));
  else if (!r.doi) x.push(caja('aviso', t('Sin DOI: revisa los datos antes de guardar.')));
  if (o.registro && o.aviso !== 'otra_obra') {
    const g = o.registro;
    x.push(caja('aviso', t('El registro del DOI dice otra cosa: «{0}», {1} ({2}).', g.titulo, g.autores.split(';')[0], g.anio ?? ''), boton(t('Usar los datos del registro'), () => repetir({ titulo: g.titulo, autores: g.autores.split(';'), fecha: String(g.anio ?? '') }), 'enlace')));
  }
  return x;
}

function ficha(o, vista, dePdf, puesto) {
  const r = o.referencia;
  const tipo = h('select', {}, TIPOS.map(([v, n]) => h('option', { value: v, selected: v === r.tipo }, t(n))));
  const etiquetas = linea(puesto.etiquetas), nota = parrafo(puesto.nota);
  const pdf = h('input', { type: 'checkbox', id: 'pdf', checked: puesto.pdf ?? !dePdf });
  const f = h('form', {},
    avisos(o, (cambio) => comprobar({ ...deFormulario(), ...cambio }, dePdf, loPuesto())),
    campo('titulo-obra', 'Título', parrafo(r.titulo)), campo('autores', 'Autores', parrafo(r.autores), 'Apellido, Nombre; Apellido, Nombre'),
    h('div', { class: 'dos' }, campo('anio', 'Año', h('input', { type: 'number', min: 1000, max: 2100, value: r.anio ?? '' })), campo('revista', 'Revista o sitio', linea(r.revista))),
    campo('doi', 'DOI', linea(r.doi)),
    h('details', {}, h('summary', {}, t('Más datos')), h('div', { class: 'tres' }, campo('volumen', 'Volumen', linea(r.volumen)), campo('numero', 'Número', linea(r.numero)), campo('paginas', 'Páginas', linea(r.paginas))),
      campo('tipo', 'Tipo', tipo), campo('editorial', 'Editorial o institución', linea(r.editorial))),
    campo('etiquetas', 'Etiquetas', etiquetas, 'Separadas por comas'), campo('nota', 'Nota', nota),
    h('label', { class: 'casilla' }, pdf, h('span', {}, t(dePdf ? 'Guardar también este PDF' : 'Traer también su PDF si hay una copia abierta'), dePdf && h('span', { class: 'ayuda' }, t('Es el que tienes abierto. Guárdalo solo si puedes usarlo.')))),
    h('div', { class: 'botones' }, h('button', { class: 'principal', id: 'guardar' }, t('Guardar')), boton(t('Comprobar otra vez'), () => comprobar(deFormulario(), dePdf, loPuesto()))));
  const v = (id) => f.querySelector(`#${id}`).value.trim();
  const loPuesto = () => ({ etiquetas: etiquetas.value, nota: nota.value, pdf: pdf.checked });
  const deFormulario = () => ({ ...vista, titulo: v('titulo-obra'), autores: v('autores').split(';').map((x) => x.trim()).filter(Boolean), fecha: v('anio'), doi: v('doi'), doi_de: 'persona', revista: v('revista'), volumen: v('volumen'), numero: v('numero'), paginas: v('paginas'), tipo: ['web', 'preprint'].includes(vista.tipo) && tipo.value === 'article' ? vista.tipo : tipo.value, editorial: v('editorial') });
  f.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    if (!v('titulo-obra')) { estado(t('Escribe el título.'), true); return f.querySelector('#titulo-obra').focus(); }
    const referencia = { ...r, titulo: v('titulo-obra'), autores: v('autores'), anio: Number(v('anio')) || null, revista: v('revista'), doi: v('doi'), volumen: v('volumen'), numero: v('numero'), paginas: v('paginas'), tipo: tipo.value, editorial: v('editorial') };
    const b = f.querySelector('#guardar');
    b.disabled = true;
    estado(t('Guardando…'));
    try {
      const x = await pedir('guardar', { obras: [{ referencia, ids: o.ids, pdf_url: vista.pdf_url || '' }], etiquetas: etiquetas.value, nota: nota.value, con_pdf: !dePdf && pdf.checked });
      const [g] = x.resultados;
      if (g.error) throw new Error(g.error);
      let dicho = o.sin_red ? '' : t(!dePdf && pdf.checked ? 'RAGIS sigue buscando los datos que faltan y su PDF abierto.' : 'RAGIS sigue buscando los datos que faltan.');
      if (dePdf && pdf.checked) dicho = await subirPdf(g.id).then((p) => t(p.ya_tenia ? 'Ya tenía su texto: el PDF no se ha cambiado.' : 'Con su PDF.'), (e) => t('La referencia está guardada, pero el PDF no: {0}', t(e.message)));
      hecho(g, dicho);
    } catch (e) { b.disabled = false; fallo(e, () => ficha(o, vista, dePdf, loPuesto())); }
  });
  pintar(t('Guardar en RAGIS'), f, pie());
}

const abrir = (id) => boton(t('Abrir en RAGIS'), () => { nav.tabs.create({ url: `${conexion.base}/#documento/${Number(id)}` }); window.close(); }, 'principal');
function hecho(g, dicho) {
  pintar(t(g.nuevo ? 'Guardado en RAGIS' : 'Ya estaba en tu biblioteca'), dicho && h('p', {}, dicho), h('div', { class: 'botones' }, abrir(g.id)));
}

// ------------------------------------------------------------------ el PDF que está abierto

/// Se vuelve a pedir la misma dirección con la sesión de la persona, como al recargar la pestaña.
async function subirPdf(doc) {
  estado(t('Copiando el PDF. No cierres esta ventana…'));
  let b;
  try {
    const r = await fetch(pestana.url, { credentials: 'include' });
    b = r.ok ? await r.blob() : null;
  } catch { b = null; }
  if (!b || (await b.slice(0, 5).text()) !== '%PDF-') throw new Error('No pude leer el PDF de esta pestaña. Descárgalo y arrástralo a la biblioteca de RAGIS.');
  const f = new FormData();
  f.append('archivo', b, decodeURIComponent(new URL(pestana.url).pathname.split('/').pop() || 'articulo').slice(-100));
  return pedir(doc ? `pdf?doc=${Number(doc)}` : 'pdf', f);
}

function soloPdf() {
  const b = boton(t('Guardar este PDF'), async () => {
    b.disabled = true;
    try { hecho(await subirPdf(null), ''); } catch (e) { b.disabled = false; fallo(e, soloPdf); }
  }, 'principal');
  pintar(t('Guardar en RAGIS'), h('p', {}, t('Esta pestaña es un PDF. RAGIS leerá en él los datos del artículo.')), h('p', { class: 'tenue' }, t('Es el que tienes abierto. Guárdalo solo si puedes usarlo.')), h('div', { class: 'botones' }, b), pie());
}

// ------------------------------------------------------------------ varias

const DICE = { verificado: 'comprobada', no_existe: 'el DOI no existe', discrepante: 'el DOI es de otra obra' };
function elegir(obras) {
  const filas = obras.map((vista) => {
    const c = h('input', { type: 'checkbox' }), dice = h('small', {}, [vista.autores?.[0], vista.doi || vista.arxiv || vista.pmcid || (vista.pmid && `PMID ${vista.pmid}`)].filter(Boolean).join(' · '));
    return { vista, c, dice, titulo: h('span', {}, vista.titulo || t('sin título en la página')) };
  });
  const elegidas = () => filas.filter((x) => x.c.checked);
  const etiquetas = linea(''), nota = parrafo(''), pdf = h('input', { type: 'checkbox', checked: true });
  const todas = h('input', { type: 'checkbox', onchange: () => filas.forEach((x) => { x.c.checked = todas.checked; }) });
  const seguir = boton(t('Comprobar las elegidas'), async () => {
    const v = elegidas();
    if (!v.length || v.length > 50) return estado(t(v.length ? 'Elige 50 como mucho.' : 'Elige alguna.'), true);
    seguir.disabled = true;
    try {
      const faltan = v.filter((x) => !x.o);
      if (faltan.length) {
        let n = 0, quitadas = 0;
        // de tres en tres, y cada una se dice en cuanto llega
        const cola = [...faltan];
        await Promise.all([0, 1, 2].map(async () => {
          for (let x; (x = cola.shift());) {
            estado(t('Comprobando {0} de {1}…', ++n, faltan.length));
            x.o = (await pedir('mirar', { obras: [x.vista] })).obras[0];
            x.titulo.textContent = x.o.referencia.titulo || x.titulo.textContent;
            const mal = x.o.retractado ? 'retractada' : ['no_existe', 'discrepante'].includes(x.o.doi_estado) ? DICE[x.o.doi_estado] : '';
            x.dice.textContent = [t(mal || DICE[x.o.doi_estado] || 'sin comprobar'), x.o.ya_esta && t('ya está en tu biblioteca')].filter(Boolean).join(' · ');
            x.dice.className = mal ? 'mal' : '';
            if (mal) { x.c.checked = false; quitadas++; } // que la persona lo decida
          }
        }));
        estado(quitadas ? t('Desmarqué las que tienen un problema. Puedes volver a elegirlas.') : '');
        seguir.disabled = false;
        return alCambiar();
      }
      estado(t('Guardando…'));
      const x = await pedir('guardar', { obras: v.map((y) => ({ referencia: y.o.referencia, ids: y.o.ids })), etiquetas: etiquetas.value, nota: nota.value, con_pdf: pdf.checked });
      const cuenta = (f) => x.resultados.filter(f).length;
      pintar(t('Guardado en RAGIS'), h('p', {}, t('{0} guardadas, {1} ya estaban', cuenta((y) => y.nuevo), cuenta((y) => y.id && !y.nuevo))), x.resultados.filter((y) => y.error).map((y) => caja('error', t('no se guardó: {0}', t(y.error)))));
    } catch (e) { seguir.disabled = false; fallo(e, () => elegir(obras)); }
  }, 'principal');
  const alCambiar = () => { const v = elegidas(); todas.checked = v.length === filas.length; seguir.textContent = v.length && v.every((x) => x.o) ? t('Guardar {0}', v.length) : t('Comprobar las elegidas'); };
  pintar(t('Hay {0} obras en esta página', obras.length), h('p', { class: 'tenue' }, t('Elige las que quieras guardar.')),
    h('div', { onchange: alCambiar }, h('label', { class: 'casilla' }, todas, h('span', {}, t('Elegir todas'))), h('ul', { class: 'obras' }, filas.map((x) => h('li', {}, h('label', { class: 'casilla' }, x.c, h('span', {}, x.titulo, x.dice)))))),
    campo('etiquetas', 'Etiquetas', etiquetas, 'Separadas por comas'), campo('nota', 'Nota', nota),
    h('label', { class: 'casilla' }, pdf, h('span', {}, t('Traer también su PDF si hay una copia abierta'))),
    h('div', { class: 'botones' }, seguir), pie());
}

document.documentElement.lang = EN_INGLES ? 'en' : 'es';
nav.storage.local.setAccessLevel?.({ accessLevel: 'TRUSTED_CONTEXTS' })?.catch?.(() => {});
nav.storage.local.get('conexion').then((x) => { conexion = x.conexion || null; return conexion ? empezar() : conectar(); });
