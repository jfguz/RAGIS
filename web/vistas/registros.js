// RAGIS · De dónde salen los registros de una revisión (qué base, qué se buscó, cuánto había) y cuáles son el mismo.
// Se unen solos los que no admiten duda; los demás se preguntan, y todo se puede deshacer.
import { $, api, autoria, aviso, avisar, dia, enlaceDoi, entero, esc, externo, ico, IDIOMA, menu, t, tn, vacio, tServidor } from '../js/base.js';
import { puedo, yo } from '../js/compartido.js';
import { abrir, acciones, confirmar, pedir } from '../js/dialogos.js';

const VISTAS = [['todos', 'Todos'], ['pendientes_ta', 'Por cribar'], ['incluidos_ta', 'Pasan a texto completo'], ['excluidos_ta', 'Excluidos por título'], ['incluidos', 'Incluidos'], ['excluidos_ft', 'Excluidos a texto completo'], ['sin_acceso', 'Sin acceso al texto'], ['duplicados', 'Duplicados']];
const BASES = ['Scopus', 'Web of Science', 'PsycInfo', 'PubMed', 'Embase', 'CINAHL', 'Cochrane CENTRAL', 'ERIC', 'SciELO', 'LILACS', 'Redalyc', 'Dialnet', 'ProQuest', 'IEEE Xplore', 'Google Scholar', 'ClinicalTrials.gov', 'PROSPERO', 'Listas de referencias'];
const VISIBLES = 1000;
const s = { rev: null, vista: 'todos', imp: [], pares: [], alCambiar: null };

/** «?»: en un servidor de equipos, lo decidió otra persona y aún no toca verlo. */
export const TAPADO = '?';
export const estadoDe = (r) => (r.duplicado_de ? ['', 'duplicado'] : [r.decision_ta, r.decision_ft].includes(TAPADO) ? ['', 'decidido por otra persona'] : r.decision_ft === 'incluir' ? ['ok', 'incluido'] : r.decision_ft === 'excluir' ? ['error', 'excluido'] : r.decision_ft === 'sin_acceso' ? ['aviso', 'sin acceso'] : r.decision_ta === 'incluir' ? ['info', 'a texto completo'] : r.decision_ta === 'excluir' ? ['error', 'excluido'] : ['', 'por cribar']);
/** De quién es el resumen que se criba: el que alguien guardó en la biblioteca puede ser una traducción o un arreglo. */
export const resumenDe = (r) => `${r.resumen_de === 'biblioteca' ? aviso(t('Este resumen es el guardado en tu biblioteca y puede no ser el de la revista: antes de excluir, míralo en el artículo.')) : ''}<div class="texto lectura">${r.resumen ? esc(r.resumen) : `<span class="tenue">${t('Este registro no trae resumen.')}</span>`}</div>`;

/** Lo que decidió otra persona no se deshace a solas. */
export const deshacer = (r, fase) => ((!r.quien || r.quien === yo?.persona.nombre || puedo('ajustes')) && estadoDe(r)[1] !== 'decidido por otra persona' ? `<button class="btn mini fantasma" data-accion="rev-deshacer" data-id="${r.id}" data-fase="${fase}" aria-label="${t('Deshacer')}: ${esc(r.titulo)}">${t('Deshacer')}</button>` : '');

export default async function registros(c, rev, alCambiar) {
  if (s.rev?.id !== rev.id) s.vista = 'todos';
  Object.assign(s, { rev, alCambiar });
  // solo lo que se pinta: sin los resúmenes y sin los que no caben
  const [{ registros: l, total: hay = l.length }, { importaciones }, { total, parejas }] = await Promise.all([api(`/api/revisiones/${rev.id}/registros?vista=${s.vista}&cuantos=${VISIBLES}&resumen=no`), api(`/api/revisiones/${rev.id}/importaciones`), api(`/api/revisiones/${rev.id}/posibles`)]);
  Object.assign(s, { imp: importaciones, pares: parejas });
  if (!importaciones.length) { c.innerHTML = vacio('revision', t('Aún no hay registros'), t('Tráelos con «Traer registros»: de las bases científicas, de un archivo o de tu biblioteca. Los duplicados se detectan solos.')); return; }
  c.innerHTML = `${parejas.length ? `<section class="panel" id="reg-posibles">${posible(total)}</section>` : ''}${deDonde(importaciones)}
    <div class="barra espacio-arriba"><select id="rev-vista" aria-label="${t('Mostrar')}">${VISTAS.map(([k, n]) => `<option value="${k}" ${k === s.vista ? 'selected' : ''}>${t(n)}</option>`).join('')}</select><span class="tenue pequeno">${tn(hay, 'registro', 'registros')}</span></div>
    ${l.length ? `<div class="tabla-caja"><table class="tabla compacta"><thead><tr><th>${t('Registro')}</th><th>${t('Año')}</th><th>${t('Origen')}</th><th>${t('Estado')}</th></tr></thead><tbody>${l.slice(0, VISIBLES).map(fila).join('')}</tbody></table></div>${hay > VISIBLES ? `<p class="tenue pequeno">${t('Se muestran los primeros {n}. Todos están en «Registro completo de decisiones».', { n: entero(VISIBLES) })}</p>` : ''}` : vacio('revision', t('Nada en esta lista'), t('Elige otra lista arriba para ver los demás registros.'))}`;
  $('#rev-vista').addEventListener('change', (e) => { s.vista = e.target.value; registros(c, rev, alCambiar); });
}
const otra = async () => { await s.alCambiar(); await registros($('#rev-cuerpo'), s.rev, s.alCambiar); };

function fila(r) {
  const [k, n] = estadoDe(r);
  const razon = r.razon_ft || r.razon_ta;
  const botones = r.duplicado_de ? `<button class="btn mini fantasma" data-accion="reg-separar" data-id="${r.id}">${t('No es el mismo')}</button>`
    : `${r.decision_ta ? deshacer(r, r.decision_ft ? 'ft' : 'ta') : ''}<button class="btn mini fantasma" data-accion="reg-unir" data-id="${r.id}" aria-label="${t('Marcar como repetido')}: ${esc(r.titulo)}">${t('Marcar como repetido')}</button>`;
  return `<tr><td><strong>${esc(r.titulo)}</strong><div class="tenue pequeno">${esc(autoria(r))}${r.doi ? ` · ${externo(enlaceDoi(r.doi), esc(r.doi))}` : ''}</div>${r.original ? `<div class="tenue muy-pequeno">${t('Repite a: {r}', { r: esc(r.original) })}</div>` : ''}</td><td class="num">${r.anio || '—'}</td><td class="pequeno">${esc(t(r.fuente))}</td><td><span class="estado ${k}">${t(n)}</span>${razon ? `<div class="tenue muy-pequeno">${esc(razon)}</div>` : ''}${r.quien ? `<div class="tenue muy-pequeno">${esc(r.quien)}</div>` : ''}<div class="fila">${botones}</div></td></tr>`;
}

// ------------------------------------------------------------------ parejas que podrían ser la misma obra
const lado = (r) => `<div class="panel plano"><strong>${esc(r.titulo)}</strong><div class="pequeno">${esc(autoria(r))}</div><div class="tenue pequeno">${r.revista ? `<em>${esc(r.revista)}</em> · ` : ''}${r.doi ? externo(enlaceDoi(r.doi), esc(r.doi)) : t('sin DOI')} · ${esc(t(r.fuente))}</div></div>`;
function posible(total) {
  const p = s.pares[0];
  if (!p) return `<p class="sin-margen">${t('No quedan parejas por mirar.')}</p>`;
  return `<div class="panel-cabeza"><h2>${t('¿Es la misma obra?')}</h2><span class="tenue pequeno">${tn(total, 'pareja por mirar', 'parejas por mirar')}</span></div><p class="tenue pequeno">${tServidor(p.motivo)}</p><div class="rejilla dos">${lado(p.a)}${lado(p.b)}</div>
    <div class="barra espacio-arriba"><button class="btn primario" data-accion="reg-misma">${t('Es la misma')}</button><button class="btn" data-accion="reg-mismo-estudio">${t('Dos publicaciones del mismo estudio')}</button><button class="btn" data-accion="reg-distintas">${t('Son distintas')}</button></div>
    <p class="tenue muy-pequeno">${t('Un artículo y su versión previa, su acta de congreso o su protocolo no son la misma obra, pero sí el mismo estudio: se criban las dos y PRISMA las cuenta como uno.')}</p>`;
}

// ------------------------------------------------------------------ de dónde salen
const incompleta = (i) => i.via === 'bases' && i.resultados !== null && i.traidos < i.resultados;
function deDonde(v) {
  const faltan = v.filter(incompleta);
  const sinCadena = v.filter((i) => i.via === 'bases' && (!i.consulta || !i.fecha));
  return `<section class="panel"><div class="panel-cabeza"><h2>${t('De dónde salen')}</h2>${menu(`${ico('bajar')}${t('Para el método')}`, ['docx', 'md'].map((f) => `<a class="opcion" href="/api/revisiones/${s.rev.id}/busqueda/informe?formato=${f}&idioma=${IDIOMA}" download>${ico('bajar')}<span>${f === 'md' ? 'Markdown' : 'Word'}<small>${t('Cada base con su fecha, su cadena y sus números (PRISMA-S)')}</small></span></a>`).join(''), 'btn mini', 'derecha')}</div>
    ${faltan.length ? aviso(`${t('No está todo lo que se encontró: {l}.', { l: faltan.map((i) => t('{b}, {a} de {n}', { b: esc(i.base), a: entero(i.traidos), n: entero(i.resultados) })).join('; ') })} ${t('Una revisión sistemática criba todos los resultados: acota la búsqueda y tráela entera, o di en el método por qué no.')}`) : ''}
    ${sinCadena.length ? aviso(t('Falta la búsqueda o su fecha en: {l}. PRISMA pide las dos.', { l: [...new Set(sinCadena.map((i) => esc(i.base)))].join(', ') }), 'info') : ''}
    <div class="tabla-caja"><table class="tabla compacta"><thead><tr><th>${t('Fuente')}</th><th>${t('Fecha')}</th><th class="num">${t('Resultados')}</th><th class="num">${t('Traídos')}</th><th class="num">${t('Repetidos')}</th><th><span class="oculto-visual">${t('Acciones')}</span></th></tr></thead><tbody>
    ${v.map((i) => `<tr><td><strong>${esc(t(i.base))}</strong>${i.via === 'otros' ? ` <span class="estado">${t('otros métodos')}</span>` : ''}${i.archivo ? `<div class="tenue muy-pequeno">${esc(i.archivo)}</div>` : ''}${i.consulta ? `<details class="pequeno"><summary>${t('Lo que se buscó')}</summary><code>${esc(i.consulta)}</code>${i.filtros ? `<div class="tenue">${esc(i.filtros)}</div>` : ''}</details>` : ''}</td><td class="pequeno">${(i.fecha && dia(Date.parse(`${i.fecha}T12:00`) / 1000)) || `<span class="tenue">${dia(i.creada)}</span>`}</td><td class="num">${i.resultados === null ? '—' : entero(i.resultados)}</td><td class="num">${entero(i.traidos)}</td><td class="num">${entero(i.duplicados)}</td>
      <td class="fila"><button class="btn mini fantasma" data-accion="reg-editar" data-id="${i.id}">${ico('editar')}<span class="oculto-visual">${t('Corregir')}</span></button><button class="btn mini fantasma" data-accion="reg-quitar" data-id="${i.id}">${ico('borrar')}<span class="oculto-visual">${t('Quitar')}</span></button></td></tr>`).join('')}</tbody></table></div></section>`;
}
const campos = (i) => [{ nombre: 'base', etiqueta: t('De qué base o de dónde salen'), valor: i.base, requerido: true, extra: 'list="bases-conocidas"' }, { tipo: 'nota', html: `<datalist id="bases-conocidas">${BASES.map((b) => `<option value="${esc(t(b))}">`).join('')}</datalist>` },
  { nombre: 'via', etiqueta: t('Cómo se encontraron'), tipo: 'lista', ancho: true, valor: i.via || 'bases', opciones: [['bases', t('Buscando en una base de datos o un registro de estudios')], ['otros', t('De otra forma: listas de referencias, webs, contactos, tu colección')]] },
  { nombre: 'fecha', etiqueta: t('Día de la búsqueda'), tipo: 'date', valor: i.fecha }, { nombre: 'resultados', etiqueta: t('Cuántos resultados daba'), tipo: 'number', valor: i.resultados ?? '' },
  { nombre: 'consulta', etiqueta: t('La búsqueda, tal como la escribiste'), tipo: 'texto', filas: 3, valor: i.consulta }];
const conNumero = (r) => ({ ...r, resultados: r.resultados === '' ? null : Number(r.resultados) });

const dePubMed = (x) => /^PMID- /m.test(x);
/** El día, en este equipo: en UTC, desde las nueve de la noche en Montevideo ya es mañana. */
const diaDe = (ms) => new Date(ms).toLocaleDateString('sv-SE');
/** Lo que se acaba de traer se mira antes de cribar: ahí están las parejas dudosas y lo que falta por traer. */
export const verLoTraido = (id) => { history.replaceState(null, '', `#revision/${id}/registros`); acciones.recargar(); };
/** Una lista que se bajó de otra base: se pregunta de cuál, porque el archivo casi nunca lo dice bien. */
/** Lo que venía mal en la lista: si no se mira, PRISMA contaría de menos. */
const dudosas = (l) => abrir(`<div class="cuerpo"><h2>${t('Compruébalas: el archivo no las trae bien')}</h2><p>${t('Las que no entraron no están en la cuenta de PRISMA.')}</p><ul class="lista pequeno">${l.map((x) => `<li>${esc(tServidor(x.cual))}: ${tServidor(x.que)}</li>`).join('')}</ul></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);

export async function deArchivo(rev, archivo) {
  if (!archivo) return;
  const texto = await archivo.slice(0, 20_000_000).text();
  // en lo que baja PubMed, DP es la fecha de publicación; en un RIS, quién da la base
  const base = dePubMed(texto) ? 'PubMed' : /^FN .*Web of Science/m.test(texto) ? 'Web of Science' : /^(?:DB|DP) {2}- (.+)$/m.exec(texto)?.[1].trim() || '';
  const n = (texto.match(/^(TY {1,2}-|PMID- |PT [A-Z]$|%0 |@(?!string|comment|preamble)\w+\s*[{(])/gim) || texto.match(/<record>/g) || []).length;
  const r = await pedir(t('¿De dónde salen estos registros?'), campos({ base: BASES.find((b) => base.toLowerCase().includes(b.toLowerCase())) || base, resultados: n || '', fecha: diaDe(archivo.lastModified || Date.now()) }), t('Traer'), { descripcion: `${esc(archivo.name)} · ${t('Los números del diagrama PRISMA salen de aquí.')}` });
  if (!r) return;
  const f = new FormData();
  f.append('archivo', archivo);
  const q = Object.fromEntries(Object.entries(r).filter(([, v]) => v !== ''));
  const x = await api(`/api/revisiones/${rev.id}/archivo?${new URLSearchParams(q)}`, { formulario: f });
  avisar(t('{n} añadidos a la revisión, {d} repetidos.', { n: x.nuevos, d: x.duplicados }), 'ok');
  if (x.avisos?.length) dudosas(x.avisos);
  verLoTraido(rev.id);
}

const de = (b) => s.imp.find((i) => i.id === Number(b.dataset.id));
Object.assign(acciones, {
  'reg-misma': async () => { const p = s.pares[0]; await api(`/api/registros/${p.b.id}/duplicado`, { metodo: 'PUT', datos: { de: p.a.id } }); await otra(); },
  'reg-distintas': async () => { const p = s.pares[0]; await api(`/api/revisiones/${s.rev.id}/posibles`, { datos: { a: p.a.id, b: p.b.id } }); await otra(); },
  'reg-mismo-estudio': async () => {
    const p = s.pares[0];
    await api(`/api/registros/${p.b.id}/estudio`, { metodo: 'PUT', datos: { de: p.a.id } });
    await api(`/api/revisiones/${s.rev.id}/posibles`, { datos: { a: p.a.id, b: p.b.id } });
    await otra();
  },
  'reg-separar': async (b) => { await api(`/api/registros/${b.dataset.id}/duplicado`, { metodo: 'PUT', datos: { de: null } }); avisar(t('Vuelve a la lista como un registro más.'), 'ok'); await otra(); },
  'reg-unir': async (b) => {
    const otro = await elegirRegistro(s.rev.id, Number(b.dataset.id), t('¿De cuál es repetido?'), t('Unirlos'));
    if (!otro) return;
    await api(`/api/registros/${b.dataset.id}/duplicado`, { metodo: 'PUT', datos: { de: otro } });
    await otra();
  },
  'reg-editar': async (b) => { const i = de(b); const r = await pedir(t('De dónde salen'), campos(i), t('Guardar')); if (!r) return; await api(`/api/importaciones/${i.id}`, { metodo: 'PUT', datos: { ...conNumero(r), filtros: i.filtros } }); await otra(); },
  'reg-quitar': async (b) => { const i = de(b); if (!(await confirmar(t('¿Quitar los {n} registros de {b}?', { n: entero(i.traidos), b: i.base }), t('Quitar'), t('Se van también las decisiones sobre los que solo estaban ahí. Los que estaban en otra base se quedan, con lo que ya se decidió.')))) return; await api(`/api/importaciones/${i.id}`, { metodo: 'DELETE' }); await otra(); },
});

/** Pide otro registro de la misma revisión por su título. Devuelve su número. */
export async function elegirRegistro(rev, yo, titulo, boton, vista = 'todos') {
  const { registros: l } = await api(`/api/revisiones/${rev}/registros?vista=${vista}&resumen=no`);
  const nombre = (r) => `${r.titulo} · ${autoria(r)} [${r.id}]`;
  const elegir = (escrito) => pedir(titulo, [{ nombre: 'otro', etiqueta: t('Escribe parte de su título y elígelo'), requerido: true, valor: escrito, extra: 'list="otros-registros"' }, { tipo: 'nota', html: `<datalist id="otros-registros">${l.filter((x) => x.id !== yo).slice(0, 3000).map((x) => `<option value="${esc(nombre(x))}">`).join('')}</datalist>` }], boton);
  for (let escrito = ''; ;) {
    const r = await elegir(escrito);
    if (!r) return null;
    escrito = r.otro;
    const id = Number(/\[(\d+)\]$/.exec(escrito)?.[1]);
    // sin elegirlo de la lista, vale si lo escrito solo está en un título
    const casan = id ? [] : l.filter((x) => x.id !== yo && nombre(x).toLowerCase().includes(escrito.trim().toLowerCase()));
    if (id || casan.length === 1) return id || casan[0].id;
    avisar(casan.length ? t('Hay {n} que llevan eso: escribe algo más o elige uno de la lista.', { n: entero(casan.length) }) : t('Elige uno de la lista.'), 'error');
  }
}
