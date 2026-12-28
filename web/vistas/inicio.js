// RAGIS · Inicio: lo que está pendiente y por dónde seguir. Si no hay nada que hacer, lo dice y ya está.
import { $, api, autoria, avisar, aviso, cabecera, cambiarIdioma, dia, esc, ico, IDIOMA, PROYECTO, queSale, t, tn } from '../js/base.js';
import { faltaModelo, mirarEquipo, puedo } from '../js/compartido.js';
import { acciones, pedir, seguir } from '../js/dialogos.js';
import { distintas, montarDecisiones, traerDecisiones } from '../js/decisiones.js';
import { anadirDe } from './biblioteca.js';

export default async function inicio(v) {
  // todo a la vez: lo que tarda es mirar si está Ollama
  const [e, p, inicio1, { documentos }, { preguntas }, { matrices }] = await Promise.all([api('/api/estado'), api('/api/pendientes'), mirarEquipo(), api('/api/documentos?orden=reciente'), api('/api/preguntas'), api('/api/matrices'), traerDecisiones()]);
  if (inicio1.biblioteca_vacia) { primeraVez(v, inicio1, e.ia); return; }
  const l = pendientes(p, e, inicio1);
  v.innerHTML = cabecera(saludo(), t('{d} con texto y {r} solo con la referencia.', { d: tn(e.documentos, 'documento', 'documentos'), r: e.referencias })) + `
    <form id="form-inicio" class="campo-grande buscador">${ico('preguntar')}<textarea name="q" rows="1" required aria-label="${t('Tu pregunta')}" placeholder="${t('Pregunta algo a tus documentos')}"></textarea><button class="btn primario">${t('Preguntar')}</button></form>
    <section class="panel"><h2>${t('Pendiente')}</h2>${l.length ? `<ul class="lista pendientes">${l.join('')}</ul>` : `<p class="tenue">${ico('ok')} ${t('Nada pendiente: tu biblioteca está al día.')}</p>`}</section>
    <section class="panel" id="decisiones" hidden></section>
    <div class="dos-columnas espacio-arriba"><section class="panel"><h2>${t('Últimos documentos')}</h2><ul class="lista">${documentos.slice(0, 6).map((d) => `<li><a href="#documento/${d.id}"><strong>${esc(d.titulo)}</strong></a><div class="tenue pequeno">${esc(autoria(d) || t('Sin autor'))} · ${dia(d.creado)}</div></li>`).join('')}</ul></section>
      <section class="panel"><h2>${t('Seguir donde lo dejaste')}</h2><ul class="lista">${preguntas.slice(0, 4).map((x) => `<li><a class="fila" href="#preguntar/${x.id}">${ico('preguntar')}<span class="crece">${esc(x.pregunta)}</span></a></li>`).join('')}${matrices.slice(0, 3).map((m) => `<li><a class="fila" href="#matriz/${m.id}">${ico('tabla')}<span class="crece">${esc(m.nombre)}</span></a></li>`).join('') || (preguntas.length ? '' : `<li class="tenue">${t('Aquí saldrán tus últimas preguntas y matrices.')}</li>`)}</ul></section></div>`;
  montarDecisiones($('#decisiones'));
  const f = $('#form-inicio');
  f.q.addEventListener('keydown', (ev) => { if (ev.key === 'Enter' && !ev.shiftKey) { ev.preventDefault(); f.requestSubmit(); } });
  f.addEventListener('submit', (ev) => { ev.preventDefault(); location.hash = `#preguntar/${encodeURIComponent(f.q.value.trim())}`; });
}
const saludo = () => { const h = new Date().getHours(); return h < 6 || h >= 20 ? t('Buenas noches') : h < 13 ? t('Buenos días') : t('Buenas tardes'); };

/** Cada punto: qué pasa, por qué importa y el botón que lo resuelve. */
function pendientes(p, e, equipo) {
  const punto = (tipo, icono, titulo, texto, boton = '') => `<li><div class="fila"><span class="estado ${tipo}">${ico(icono)}</span><div class="crece"><strong>${titulo}</strong><div class="tenue pequeno">${texto}</div></div>${boton ? `<div class="hacer">${boton}</div>` : ''}</div></li>`;
  const ir = (href, texto) => `<a class="btn mini" href="${href}">${t(texto)}</a>`;
  const hacer = (accion, texto) => `<button class="btn mini" data-accion="${accion}">${t(texto)}</button>`;
  const l = [];
  const otro = e.ia.id !== 'ollama';
  const falta = faltaModelo(equipo, otro);
  if (falta) l.push(punto(otro ? 'aviso' : 'error', 'alerta', falta.titulo, falta.texto, `${falta.botones}${puedo('ajustes') ? ir('#ajustes/puesta', 'Puesta a punto') : ''}`));
  if (!equipo.declarado && puedo('ajustes')) l.push(punto('aviso', 'escudo', t('Declara qué datos maneja tu investigación'), t('De eso depende qué puede salir de este equipo. Se hace una vez.'), ir('#proyecto', 'Declarar')));
  for (const d of p.retractados) l.push(punto('error', 'alerta', esc(d.titulo), t('Retractada: no la cites como evidencia.'), ir(`#documento/${d.id}`, 'Ver')));
  // lo que arregla la biblioteca, solo a quien puede cambiarla
  if (puedo('biblioteca')) {
    for (const d of p.doi_mal) l.push(punto('error', 'alerta', esc(d.titulo), t('Su DOI no existe o es de otra obra.'), ir(`#documento/${d.id}`, 'Corregir')));
    // se deciden aquí mismo, un poco más abajo
    if (p.distintos.length) l.push(punto('aviso', 'editar', `<span id="ini-distintas">${distintas(p.distintos.length)}</span>`, t('Mira cada una y elige qué datos se quedan.'), `<button class="btn mini" data-accion="dec-ver" data-id="referencia">${t('Decidir')}</button>`));
    if (p.por_revisar.length) l.push(punto('aviso', 'editar', t('{n} con los datos por revisar', { n: tn(p.por_revisar.length, 'documento', 'documentos') }), t('No se pudo confirmar su título, autor o año.'), ir('#biblioteca/aviso:revisar', 'Revisar')));
    if (p.sin_original) l.push(punto('aviso', 'pdf', t('{n} sin su PDF', { n: tn(p.sin_original, 'documento', 'documentos') }), t('Su texto está en RAGIS, pero las citas no llevan página y no se puede ver el original. Si tienes los PDF en una carpeta, se unen solos.'), hacer('bib-vincular', 'Unir los PDF')));
    if (p.sin_texto_con_doi) l.push(punto('info', 'mundo', t('{n} sin texto', { n: tn(p.sin_texto, 'referencia', 'referencias') }), t('Se puede buscar su PDF en los repositorios de acceso abierto.'), hacer('bib-abiertos', 'Buscar sus PDF')));
    if (p.sin_identificador) l.push(punto('aviso', 'enlace', t('{n} sin identificador', { n: tn(p.sin_identificador, 'obra', 'obras') }), t('Sin DOI, ISBN u otro número no se puede comprobar que existan.'), ir('#biblioteca/aviso:sin_identificador', 'Revisar')));
    if (p.doi_sin_comprobar) l.push(punto('info', 'escudo', tn(p.doi_sin_comprobar, 'DOI sin comprobar', 'DOI por comprobar'), t('Para saber si existen, si son la obra correcta y si alguna está retractada.'), hacer('bib-dois', 'Comprobarlos')));
  }
  if (e.pendientes) l.push(punto('info', 'reloj', t('Preparando la búsqueda por significado'), falta ? t('Faltan {n} pasajes; seguirá en cuanto Ollama responda.', { n: e.pendientes }) : t('Faltan {n} pasajes. Se hace solo mientras trabajas.', { n: e.pendientes })));
  for (const r of p.revisiones) l.push(punto('info', 'revision', esc(r.nombre), [r.pendientes_ta && t('{n} por cribar', { n: r.pendientes_ta }), r.pendientes_ft && t('{n} a texto completo', { n: r.pendientes_ft })].filter(Boolean).join(' · '), ir(`#revision/${r.id}`, 'Seguir')));
  for (const m of p.matrices) l.push(punto('info', 'tabla', esc(m.nombre), [m.hechas < m.celdas && t('{n} celdas sin rellenar', { n: m.celdas - m.hechas }), m.por_revisar && t('{n} por revisar', { n: m.por_revisar })].filter(Boolean).join(' · '), ir(`#matriz/${m.id}`, 'Seguir')));
  const b = e.ultimo_respaldo;
  if (puedo('ajustes') && (!b || Date.now() / 1000 - b.fecha > 7 * 86400)) l.push(punto('aviso', 'base', b ? t('La última copia es del {d}', { d: dia(b.fecha) }) : t('Aún no hay copia de seguridad'), t('Guarda la biblioteca, tus notas y los PDF.'), ir('#ajustes/copias', 'Hacer una copia')));
  return l;
}

function primeraVez(v, i, ia) {
  const x = faltaModelo(i, ia.id !== 'ollama');
  const falta = x ? aviso(`<strong>${x.titulo}</strong><p class="sin-margen">${x.texto}</p><div class="barra">${x.botones}</div>`) : '';
  const opcion = (accion, icono, n, d) => `<button class="accion-rapida" data-accion="${accion}"><span class="icono-tarjeta">${ico(icono)}</span><span><strong>${t(n)}</strong><small>${t(d)}</small></span></button>`;
  const otro = IDIOMA === 'es' ? 'en' : 'es';
  v.innerHTML = `<div class="bienvenida"><p class="cambio-idioma"><button class="btn mini fantasma" data-accion="ini-idioma" data-i="${otro}" lang="${otro}">${ico('mundo')}${otro === 'en' ? 'Read this in English' : 'Leer esto en español'}</button></p><h1>${t('Empieza por tus documentos')}</h1><p class="tenue">${PROYECTO ? t('RAGIS los lee en el servidor, no en internet. Después, todo el equipo podrá preguntarles, comparar estudios y comprobar las citas de lo que escriba.') : t('RAGIS los lee en este equipo, sin subirlos a ningún sitio. Después podrás preguntarles, comparar estudios y comprobar las citas de lo que escribas.')}</p><p class="tenue pequeno">${queSale()}</p>${falta}
    <div class="rejilla dos">${opcion('ini-carpeta', 'carpeta', 'Una carpeta con PDF', 'Los lee todos, también en subcarpetas')}${opcion('ini-zotero', 'capas', 'Mi Zotero', 'Referencias, PDF, etiquetas y subrayados')}<a class="accion-rapida" href="#biblioteca"><span class="icono-tarjeta">${ico('subir')}</span><span><strong>${t('Unos cuantos archivos')}</strong><small>${t('Arrástralos a la Biblioteca')}</small></span></a><a class="accion-rapida" href="#literatura"><span class="icono-tarjeta">${ico('mundo')}</span><span><strong>${t('Aún no tengo nada')}</strong><small>${t('Busca artículos y añade los que te sirvan, con su PDF')}</small></span></a></div>
    ${i.ejemplo_disponible ? `<p class="tenue pequeno">${t('¿Solo quieres probar?')} <button class="btn mini" data-accion="ini-ejemplo">${t('Cargar una biblioteca de ejemplo')}</button></p>` : ''}${puedo('ajustes') ? `<p class="tenue pequeno">${t('¿Está todo listo para trabajar?')} <a class="btn mini" href="#ajustes/puesta">${t('Revisar la puesta a punto')}</a></p>` : ''}${i.declarado ? '' : `<p class="tenue pequeno">${t('¿Trabajas con datos de personas?')} <a href="#proyecto">${t('Declara tu proyecto')}</a></p>`}</div>`;
}

const aBiblioteca = async (f) => { await f(); location.hash = '#biblioteca'; };
Object.assign(acciones, {
  'ini-idioma': (b) => cambiarIdioma(b.dataset.i),
  'ini-carpeta': () => aBiblioteca(anadirDe.carpeta),
  'ini-zotero': () => aBiblioteca(anadirDe.zotero),
  'ini-ejemplo': async () => {
    const r = await api('/api/primeros-pasos/ejemplo', { metodo: 'POST' });
    // al cambiar de pantalla se cierran los diálogos: primero se llega y después se pregunta
    const llegar = new Promise((r) => window.addEventListener('hashchange', r, { once: true }));
    location.hash = '#biblioteca';
    await llegar;
    // solo vienen sus datos: sin el texto no hay a qué preguntar
    if ((await pedir(t('¿Descargar también sus PDF?'), [], t('Descargar los PDF'), { descripcion: t('Ya tienes {n} artículos, pero solo sus datos. Con sus PDF, que son de acceso abierto, podrás preguntarles. RAGIS envía sus DOI a las bases que saben dónde están.', { n: r.leidas }) })) === null) return;
    const { tarea } = await api('/api/acceso-abierto', { metodo: 'POST' });
    avisar(t('Buscando los PDF que faltan: puede tardar varios minutos.'));
    seguir(tarea, () => { if (location.hash === '#biblioteca') acciones.recargar(); });
  },
});
