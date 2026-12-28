// RAGIS · Ideas: qué dice cada artículo, con la frase y la página que lo sostienen. Las propone la IA; cuentan cuando las aceptas.
import { $, api, avisar, cabecera, entero, esc, ico, IDIOMA, menu, t, tn, vacio, entreComillas } from '../js/base.js';
import { botonTesis } from '../js/codigos.js';
import { acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { mostrarFuente } from '../js/fuente.js';
import { seleccion } from '../js/seleccion.js';
import { htmlProgreso } from '../js/piezas.js';

export const TIPOS = [['objetivo', 'Objetivo'], ['concepto', 'Concepto'], ['metodo', 'Método'], ['hallazgo', 'Hallazgo'], ['limite', 'Límite'], ['implicacion', 'Implicación'], ['antecedente', 'De otros estudios']];
const NOMBRE = Object.fromEntries(TIPOS);
const s = { q: '', tipo: '', estado: '', ideas: [], resumen: {}, tarea: null, turno: 0 };

/** Una idea. `suelta`: con el nombre de su artículo. */
function ficha(x, suelta) {
  const cita = `${entreComillas(x.cita)} (${x.fuente}${x.pagina ? `, ${t('p.')} ${x.pagina}` : ''})`;
  return `<article class="resultado idea ${x.estado}" id="idea-${x.id}"><div class="meta"><span class="chip tipo-${x.tipo}">${t(NOMBRE[x.tipo])}</span>${suelta ? `<a href="#documento/${x.doc_id}">${esc(x.fuente)}</a>` : ''}${x.estado === 'revisar' ? `<span class="estado aviso">${t('Compárala con su frase')}</span>` : x.estado === 'aceptada' ? `<span class="estado ok">${t('Aceptada')}</span>` : ''}</div>
    <p class="texto-idea">${esc(x.idea)}</p><blockquote class="frase-idea">${esc(x.cita)}</blockquote>
    ${x.tipo === 'antecedente' ? `<p class="tenue pequeno sin-margen">${t('Lo encontró otro estudio: búscalo y cita el original.')}</p>` : ''}
    <div class="pie-resultado"><button class="btn mini" data-accion="idea-fuente" data-id="${x.id}">${ico('pdf')}${x.pagina ? `${t('p.')} ${x.pagina}` : t('Ver en el texto')}</button>
      ${x.estado === 'aceptada' ? '' : `<button class="btn mini" data-accion="idea-estado" data-id="${x.id}" data-e="aceptada">${ico('ok')}${t('Aceptar')}</button>`}
      ${x.estado === 'descartada' ? '' : `<button class="btn mini fantasma" data-accion="idea-estado" data-id="${x.id}" data-e="descartada">${t('Descartar')}</button>`}
      <span class="crece"></span>${menu(`${ico('puntos')}<span class="oculto-visual">${t('Más')}</span>`, `<button class="opcion" data-accion="idea-corregir" data-id="${x.id}">${ico('editar')}<span>${t('Corregir')}</span></button>${botonTesis('idea', x.id, 'opcion')}<button class="opcion" data-accion="copiar" data-texto="${esc(cita)}">${ico('copiar')}<span>${t('Copiar con su cita')}</span></button>`, 'btn mini fantasma icono', 'derecha')}</div></article>`;
}

export default async function ideas(v) {
  v.classList.add('ancha');
  v.innerHTML = `<a class="migas" href="#biblioteca">${ico('atras')}${t('Biblioteca')}</a>${cabecera(t('Ideas'), t('Lo que dice cada artículo, con la frase y la página que lo sostienen. Las propone la IA: cuentan cuando las aceptas.'), `<span id="ideas-boton"></span>`)}
    <div class="barra filtros-bib"><div class="campo-icono crece">${ico('buscar')}<input type="search" id="ideas-q" placeholder="${t('¿Qué artículo dice que…?')}" value="${esc(s.q)}" aria-label="${t('Buscar entre las ideas')}"></div>
      <select id="ideas-tipo" aria-label="${t('Tipo de idea')}"><option value="">${t('Todos los tipos')}</option>${TIPOS.map(([k, n]) => `<option value="${k}" ${k === s.tipo ? 'selected' : ''}>${t(n)}</option>`).join('')}</select>
      <select id="ideas-estado" aria-label="${t('Estado')}">${[['', 'Todas menos las descartadas'], ['sin_revisar', 'Sin revisar'], ['revisar', 'Por comparar con su frase'], ['aceptada', 'Aceptadas'], ['descartada', 'Descartadas']].map(([k, n]) => `<option value="${k}" ${k === s.estado ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></div>
    <div id="ideas-progreso" class="progreso-matriz"></div><div class="dos-paneles"><section class="panel-lista" id="ideas-lista"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  let reloj;
  $('#ideas-q').addEventListener('input', (e) => { s.q = e.target.value; clearTimeout(reloj); reloj = setTimeout(cargar, 350); });
  $('#ideas-tipo').addEventListener('change', (e) => { s.tipo = e.target.value; cargar(); });
  $('#ideas-estado').addEventListener('change', (e) => { s.estado = e.target.value; cargar(); });
  await cargar();
}

async function cargar() {
  s.turno += 1;
  const mio = s.turno;
  const c = $('#ideas-lista');
  if (c && s.q) c.classList.add('latiendo');
  const r = await api(`/api/ideas?${new URLSearchParams({ q: s.q, tipo: s.tipo, estado: s.estado })}`);
  if (mio !== s.turno || !$('#ideas-lista')) return;
  Object.assign(s, { ideas: r.ideas, resumen: r.resumen });
  $('#ideas-boton').innerHTML = `${r.resumen.sin_leer ? `<button class="btn ${r.resumen.ideas ? '' : 'primario'}" data-accion="ideas-sacar">${ico('chispa')}${t('Leer los {n} que faltan', { n: r.resumen.sin_leer })}</button>` : ''}${r.resumen.ideas ? `<a class="btn" href="/api/ideas/exportar?${new URLSearchParams({ q: s.q, tipo: s.tipo, estado: s.estado })}" download>${ico('bajar')}CSV</a>` : ''}`;
  const l = $('#ideas-lista');
  l.classList.remove('latiendo');
  if (!r.ideas.length) {
    l.innerHTML = r.resumen.ideas ? vacio('buscar', t('Ninguna idea coincide'), t('Prueba con otras palabras o quita algún filtro.')) : vacio('chispa', t('Aún no hay ideas'), t('RAGIS lee cada artículo entero y saca sus objetivos, conceptos, métodos, hallazgos y límites. Tarda unos dos minutos por artículo y puedes seguir trabajando.'));
    return;
  }
  const cuenta = `<p class="tenue pequeno">${tn(r.total, 'idea', 'ideas')}${r.total > r.ideas.length ? ` · ${t('se ven {n}', { n: entero(r.ideas.length) })}` : ''}${s.q ? ` · ${t('primero, las que más se acercan')}` : ''}</p>`;
  let doc = null;
  l.innerHTML = cuenta + r.ideas.map((x) => {
    const nuevo = !s.q && x.doc_id !== doc;
    doc = x.doc_id;
    return `${nuevo ? `<h3 class="articulo-idea"><a href="#documento/${x.doc_id}">${esc(x.titulo)}</a> <span class="tenue">${esc(x.fuente)}</span></h3>` : ''}${ficha(x, !!s.q)}`;
  }).join('');
}

/** Las ideas de un artículo, dentro de su ficha. */
export async function deUnDocumento(c, d) {
  const r = await api(`/api/ideas?doc=${d.id}`);
  if (!c.isConnected) return;
  s.ideas = r.ideas;
  c.innerHTML = r.ideas.length ? `<div class="panel-cabeza"><p class="tenue pequeno sin-margen">${tn(r.ideas.length, 'idea', 'ideas')}</p><button class="btn mini" data-accion="ideas-de" data-id="${d.id}" data-otra="1">${t('Volver a leer')}</button></div>${r.ideas.map((x) => ficha(x)).join('')}`
    : vacio('chispa', t('Aún no hay ideas de este artículo'), t('RAGIS lo lee entero y propone sus objetivos, conceptos, métodos, hallazgos y límites, cada uno con su frase y su página. Tarda unos dos minutos.'), `<button class="btn primario" data-accion="ideas-de" data-id="${d.id}">${ico('chispa')}${t('Sacar sus ideas')}</button>`);
}

async function sacar(docs, alTerminar) {
  const { tarea } = await api('/api/ideas/sacar', { datos: { docs, idioma: IDIOMA } });
  s.tarea = tarea;
  avisar(t('Leyendo. Puedes seguir con otra cosa.'));
  let antes = '';
  seguir(tarea, () => { s.tarea = null; const p = $('#ideas-progreso'); if (p) p.innerHTML = ''; alTerminar(); }, (x) => {
    const p = $('#ideas-progreso');
    if (!p || !s.tarea) return;
    p.innerHTML = htmlProgreso(x, `<button class="btn mini" data-accion="ideas-parar">${ico('parar')}${t('Parar')}</button>`);
    if (antes && x.mensaje !== antes && $('#ideas-lista')) cargar();
    antes = x.mensaje;
  });
}
const una = (b) => s.ideas.find((x) => x.id === Number(b.dataset.id));
const cambiar = (x) => { const e = $(`#idea-${x.id}`); if (!e) return; s.ideas = s.ideas.map((y) => (y.id === x.id ? { ...y, ...x } : y)); e.outerHTML = ficha(s.ideas.find((y) => y.id === x.id), !!$('#ideas-lista') && !!s.q); };

Object.assign(acciones, {
  'ideas-sacar': async () => { if (await confirmar(t('¿Leer {n} artículos?', { n: s.resumen.sin_leer }), t('Leer'), t('Unos dos minutos por artículo, en segundo plano. Se puede parar, y lo ya leído queda guardado.'), false)) await sacar([], cargar); },
  'ideas-parar': async () => { if (s.tarea) await api(`/api/tareas/${s.tarea}/cancelar`, { metodo: 'POST' }); },
  'ideas-de': async (b) => {
    if (b.dataset.otra && !(await confirmar(t('¿Volver a leer este artículo?'), t('Volver a leer'), t('Se cambian las propuestas que no has revisado. Las aceptadas y las descartadas se quedan.'), false))) return;
    await sacar([Number(b.dataset.id)], () => acciones.recargar());
  },
  'ideas-elegidas': () => sacar([...seleccion], () => { location.hash = '#biblioteca/ideas'; }),
  'idea-estado': async (b) => { const r = await api(`/api/ideas/${b.dataset.id}`, { metodo: 'PUT', datos: { estado: b.dataset.e } }); if (b.dataset.e === 'descartada' && s.estado !== 'descartada') $(`#idea-${r.idea.id}`)?.remove(); else cambiar(r.idea); },
  'idea-corregir': async (b) => {
    const x = una(b);
    const r = await pedir(t('Corregir la idea'), [{ nombre: 'idea', etiqueta: t('Idea'), tipo: 'texto', filas: 4, valor: x.idea }, { nombre: 'tipo', etiqueta: t('Tipo de idea'), tipo: 'lista', opciones: TIPOS.map(([k, n]) => [k, t(n)]), valor: x.tipo }], t('Guardar'), { descripcion: `«${esc(x.cita)}»` });
    if (r) cambiar((await api(`/api/ideas/${x.id}`, { metodo: 'PUT', datos: r })).idea);
  },
  'idea-fuente': async (b) => {
    const x = una(b);
    const f = { doc_id: x.doc_id, pagina: x.pagina, apoyo: x.cita, seccion: x.seccion };
    // dentro de su ficha el PDF ya está al lado
    if ($('#ideas-lista')) await mostrarFuente($('#lectura'), f); else await acciones['doc-ver-frase'](x);
  },
});

// ------------------------------------------------------------------ Obsidian
acciones.obsidian = async () => {
  const { config } = await api('/api/ajustes');
  const r = await pedir(t('Notas para Obsidian'), [{ nombre: 'carpeta', etiqueta: t('Carpeta de tu Obsidian'), valor: config.obsidian_carpeta || '', ayuda: '/Users/…/MiBóveda', requerido: true }], t('Escribir las notas'), {
    descripcion: `${t('Una nota por artículo, por tema y por código, con sus propiedades y enlazadas entre sí, y un lienzo con el mapa de temas y citas. Al repetirlo se renueva la parte de RAGIS; lo que escribas o muevas tú se queda. Tus datos propios no se copian.')} <a href="/api/obsidian?idioma=${IDIOMA}" download>${t('Prefiero un zip')}</a>`,
  });
  if (!r) return;
  const { informe: i, es_de_obsidian: es } = await api('/api/obsidian', { datos: { carpeta: r.carpeta, idioma: IDIOMA } });
  const lista = (v) => `<ul class="interpretacion">${v.slice(0, 12).map((x) => `<li>${esc(Array.isArray(x) ? `${x[0]}: ${t(x[1])}` : x)}</li>`).join('')}${v.length > 12 ? `<li>${t('y {n} más', { n: v.length - 12 })}</li>` : ''}</ul>`;
  await pedir(t('Notas escritas'), [{ tipo: 'nota', html: `<p>${t('{a} nuevas, {b} renovadas y {c} sin cambios, en la carpeta «RAGIS».', { a: entero(i.nuevas), b: entero(i.renovadas), c: entero(i.iguales) })}</p>
    ${es ? '' : `<p>${t('Esa carpeta todavía no es una bóveda: ábrela desde Obsidian con «Abrir carpeta como bóveda».')}</p>`}${i.saltadas.length ? `<p>${t('No se tocaron:')}</p>${lista(i.saltadas)}` : ''}${i.sobran.length ? `<p>${t('Ya no salen de tu biblioteca; bórralas tú si no las quieres:')}</p>${lista(i.sobran)}` : ''}` }], t('Entendido'));
};
