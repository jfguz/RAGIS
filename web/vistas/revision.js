// RAGIS · Revisión sistemática: reunir registros, cribar por título y resumen, decidir a texto completo con los criterios
// respondidos desde cada PDF, y el diagrama PRISMA 2020. La máquina ordena y busca; la decisión siempre es de la persona.
import { $, $$, api, autoria, aviso, avisar, cabecera, dia, enlaceDoi, entero, esc, externo, ico, IDIOMA, LISTAS, menu, PROYECTO, t, tn, vacio, deLaPestana, pestanas } from '../js/base.js';
import { puedo } from '../js/compartido.js';
import { abrir, acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { cerrarFuente, mostrarFuente } from '../js/fuente.js';
import { seleccion } from '../js/seleccion.js';
import { htmlProgreso } from '../js/piezas.js';
import acuerdo, { alSiguiente, segundaMia } from './acuerdo.js';
import verRegistros, { deArchivo, deshacer, elegirRegistro, estadoDe, resumenDe, verLoTraido } from './registros.js';
import certeza from './certeza.js';
import diferencias from './diferencias.js';
import sesgo from './sesgo.js';

// ciego: en un servidor de equipos, qué va a ciegas y cuánto queda tapado para quien mira
const s = { r: null, p: null, ciego: null, pestana: '', lista: [], i: 0, eleg: null, mias: [] };
const PESTANAS = [['registros', 'Registros'], ['cribado', 'Título y resumen'], ['completo', 'Texto completo'], ['acuerdo', 'Segunda persona'], ['sesgo', 'Riesgo de sesgo'], ['certeza', 'Certeza'], ['prisma', 'PRISMA']];

export default async function revision(v, arg) {
  const [id, pestana] = (arg || '').split('/');
  v.classList.add('ancha');
  if (!/^\d+$/.test(id)) { await lista(v); return; }
  const r = await api(`/api/revisiones/${id}`);
  if (s.r?.id !== r.revision.id) Object.assign(s, { i: 0, eleg: null, mias: [] });
  Object.assign(s, { r: r.revision, p: r.prisma, ciego: r.ciego, congelado: r.congelado });
  s.pestana = PESTANAS.some(([k]) => k === pestana) ? pestana : !s.p.identificados ? 'registros' : s.p.sin_decidir_ta ? 'cribado' : s.p.sin_decidir_ft ? 'completo' : 'prisma';
  v.innerHTML = `<a class="migas" href="#revision">${ico('atras')}${t('Revisiones')}</a>${cabecera(s.r.nombre, esc(s.r.pregunta), `${menu(`${ico('mas')}${t('Traer registros')}`, `<a class="opcion" href="#literatura/revision/${s.r.id}">${ico('mundo')}<span>${t('De la literatura')}<small>${t('Con la estrategia de búsqueda guardada para PRISMA-S')}</small></span></a>
      <label class="opcion">${ico('subir')}<span>${t('De un archivo')}<small>${t('RIS, BibTeX, PubMed, EndNote o CSV: lo que dé cada base')}</small></span><input type="file" id="rev-archivo" accept="${LISTAS}" hidden></label>
      <button class="opcion" data-accion="rev-biblioteca">${ico('biblioteca')}<span>${seleccion.size ? t('Los documentos elegidos') : t('Toda mi biblioteca')}</span></button>`, 'btn primario', 'derecha')}
      ${menu(t('Más'), `<button class="opcion" data-accion="rev-editar">${ico('editar')}<span>${t('Pregunta y criterios')}</span></button><a class="opcion" href="/api/revisiones/${s.r.id}/cribado?formato=ris" download>${ico('bajar')}<span>${t('Cribar en ASReview o Rayyan')}<small>RIS</small></span></a><a class="opcion" href="/api/revisiones/${s.r.id}/cribado?formato=csv" download>${ico('bajar')}<span>${t('Cribar en ASReview o Rayyan')}<small>CSV</small></span></a>
        <label class="opcion">${ico('subir')}<span>${t('Traer las decisiones')}<small>${t('El archivo que exporta ASReview o Rayyan')}</small></span><input type="file" id="rev-decisiones" accept=".csv,.ris,.txt" hidden></label>
        <a class="opcion" href="/api/revisiones/${s.r.id}/csv" download data-si-ve>${ico('bajar')}<span>${t('Registro completo de decisiones')}<small>CSV</small></span></a>
        ${PROYECTO && puedo('ajustes') ? `<button class="opcion" data-accion="rev-ciegas" data-que="cribado">${ico('ojo')}<span>${s.ciego?.cribado ? t('Abrir las decisiones') : t('Cribar a ciegas')}<small>${s.ciego?.cribado ? t('Cada persona verá lo que decidieron las demás') : t('Nadie verá lo que decidió otra persona hasta terminar lo suyo')}</small></span></button>` : ''}<hr><button class="opcion peligro" data-accion="rev-borrar">${ico('borrar')}<span>${t('Borrar la revisión')}</span></button>`, 'btn', 'derecha')}`)}
    <div id="rev-ciego"></div>${pestanas(PESTANAS, s.pestana, 'rev-pestana', 'rev-cuerpo', { extra: (k) => `<span class="tenue" data-cuenta="${k}"></span>` })}<div ${deLaPestana('rev-cuerpo', s.pestana)}></div>`;
  $('#rev-archivo').addEventListener('change', async (e) => { const a = e.target.files[0]; e.target.value = ''; try { await deArchivo(s.r, a); } catch (x) { avisar(x.message, 'error'); } });
  $('#rev-decisiones').addEventListener('change', (e) => decisiones(e.target.files[0]));
  contar();
  await pintar();
}
export const salir = () => cerrarFuente($('#lectura'));
const contar = () => { const c = { registros: s.p.identificados - s.p.duplicados, cribado: s.p.sin_decidir_ta, completo: s.p.sin_decidir_ft, prisma: s.p.incluidos }; $$('[data-cuenta]').forEach((e) => { const n = c[e.dataset.cuenta]; e.textContent = n ? ` ${entero(n)}` : ''; }); $('#rev-ciego').innerHTML = tapadas(); $$('[data-si-ve]').forEach((e) => { e.hidden = Boolean(s.ciego) && !s.ciego.ve_ft; }); };
/** Lo que otra persona ya decidió y aún no toca ver. */
function tapadas() {
  const n = (s.ciego?.tapadas_ta || 0) + (s.ciego?.tapadas_ft || 0);
  if (!s.ciego?.cribado || !n) return '';
  return aviso(`${t('El cribado va a ciegas: {n} de otra persona. Verás cuáles son cuando termines las tuyas.', { n: tn(n, 'decisión', 'decisiones') })} <span class="fila en-linea">${s.pestana === 'acuerdo' ? '' : `<button class="btn mini" data-accion="rev-mi-cribado">${t('Cribar con mi cuenta')}</button>`}${puedo('ajustes') ? `<button class="btn mini fantasma" data-accion="rev-ciegas" data-que="cribado">${t('Abrir las decisiones')}</button>` : ''}</span>`, 'info');
}
const refrescar = async () => { const r = await api(`/api/revisiones/${s.r.id}`); Object.assign(s, { p: r.prisma, ciego: r.ciego }); contar(); };
const pintar = () => ({ registros: (c) => verRegistros(c, s.r, refrescar), cribado: verCribado, completo: verCompleto, acuerdo: (c) => acuerdo(c, s.r, refrescar), sesgo: (c) => sesgo(c, s.r, s.ciego?.ve_ft === false), certeza: (c) => certeza(c, s.r), prisma: verPrisma })[s.pestana]($('#rev-cuerpo'));

async function lista(v) {
  const { revisiones } = await api('/api/revisiones');
  const nueva = `<button class="btn primario" data-accion="rev-nueva">${ico('mas')}${t('Nueva revisión')}</button>`;
  v.innerHTML = cabecera(t('Revisión'), t('Lleva una revisión sistemática de principio a fin: registros, cribado, texto completo y diagrama PRISMA 2020.'), nueva)
    + (revisiones.length ? `<div class="rejilla dos">${revisiones.map(({ revision: r, prisma: p }) => `<a class="panel tarjeta-revision" href="#revision/${r.id}"><h3>${esc(r.nombre)}</h3><p class="tenue pequeno">${esc(r.pregunta)}</p><p class="pequeno">${tn(p.identificados - p.duplicados, 'registro', 'registros')} · ${p.sin_decidir_ta ? t('{n} por cribar', { n: p.sin_decidir_ta }) : p.solo_mios ? t('cribado a ciegas') : p.pendientes_ft ? t('{n} a texto completo', { n: p.pendientes_ft }) : tn(p.incluidos, 'estudio incluido', 'estudios incluidos')}</p><p class="tenue muy-pequeno">${dia(r.creada)}</p></a>`).join('')}</div>`
      : vacio('revision', t('Aún no hay revisiones'), t('Empieza por la pregunta y los criterios: se usan para cribar y para leer los textos completos.'), nueva));
}
const campos = (r = {}) => [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: r.nombre, requerido: true }, { nombre: 'pregunta', etiqueta: t('Pregunta de la revisión'), tipo: 'texto', valor: r.pregunta, filas: 2 },
  { nombre: 'incluir', etiqueta: t('Criterios de inclusión, uno por línea'), tipo: 'texto', valor: r.incluir, filas: 4, ayuda: t('Población adulta\nMide el sentido de la vida con una escala') }, { nombre: 'excluir', etiqueta: t('Criterios de exclusión, uno por línea'), tipo: 'texto', valor: r.excluir, filas: 3 }];

const decididos = () => s.p.identificados - s.p.duplicados - s.p.sin_decidir_ta;
/** Con registros ya decididos, los criterios se cambian diciendo por qué; si falta, se vuelve a preguntar con lo ya escrito. */
async function editar() {
  const porque = decididos() || s.congelado ? [{ nombre: 'motivo', etiqueta: t('Si cambias los criterios, por qué'), tipo: 'texto', filas: 2 }] : [];
  const nota = porque.length ? { descripcion: decididos() ? t('Ya has decidido con ellos. Si cambian, se guarda lo que decían antes con tu razón, y sale en el anexo de la búsqueda.') : t('El protocolo ya está congelado. Si cambian, se guarda lo que decían antes con tu razón, y sale en «Diferencias con el protocolo».') } : {};
  for (let r = { ...s.r }, fallo = ''; ;) {
    const dicho = await pedir(t('Pregunta y criterios'), [...campos(r), ...porque.map((x) => ({ ...x, valor: r.motivo }))], t('Guardar'), { ...nota, fallo });
    if (!dicho) return;
    r = { ...s.r, ...dicho };
    try {
      const { revision } = await api(`/api/revisiones/${s.r.id}`, { metodo: 'PUT', datos: { ...r, criterios_antes: undefined } });
      if (revision.criterios_antes.length > s.r.criterios_antes.length && decididos()) avisar(t('Guardado. Lo que ya habías decidido sigue como estaba: repasa si algo cambia con los criterios nuevos.'), 'ok');
      acciones.recargar();
      return;
    } catch (e) { fallo = e.message; }
  }
}
/** El último cambio, a la vista de quien criba. */
function cambioDeCriterios() {
  const x = s.r.criterios_antes.at(-1);
  const suyo = x?.motivo; // lo escribió quien los cambió: no se traduce
  return x ? `<p class="tenue">${(x.decididos ? t('Cambiaron el {f}, con {n} registros ya decididos.', { f: dia(x.fecha), n: entero(x.decididos) }) : t('Cambiaron el {f}, antes de empezar a cribar.', { f: dia(x.fecha) }))} ${esc(suyo)}</p>` : '';
}

async function decisiones(archivo) {
  if (!archivo) return;
  const r0 = await pedir(t('Traer las decisiones'), [{ nombre: 'sobrescribir', etiqueta: t('Cambiar también las que ya decidí aquí'), tipo: 'casilla', valor: false }], t('Traer'), { descripcion: esc(archivo.name) });
  if (!r0) return;
  const f = new FormData();
  f.append('archivo', archivo);
  try {
    const r = await api(`/api/revisiones/${s.r.id}/cribado?sobrescribir=${r0.sobrescribir}`, { formulario: f });
    avisar([t('{n} incluidos', { n: r.incluidos }), t('{n} excluidos', { n: r.excluidos }), r.respetados && t('{n} ya los habías decidido', { n: r.respetados }), r.sin_pareja && t('{n} no están en esta revisión', { n: r.sin_pareja })].filter(Boolean).join(' · '), 'ok');
  } catch (e) { avisar(e.message, 'error'); return; }
  acciones.recargar();
}

// ------------------------------------------------------------------ título y resumen
const porParecido = () => localStorage.getItem('ragis-cribar') === 'parecido';
const LOTE = 10; // cada cuántas decisiones se vuelve a ordenar
const PEDIDOS = { parecido: 3 * LOTE, llegada: 300 }; // con todos y sus resúmenes, veinte mil registros son 27 MB
async function verCribado(c) {
  const x = await api(`/api/revisiones/${s.r.id}/registros?vista=pendientes_ta&cuantos=${porParecido() ? `${PEDIDOS.parecido}&orden=parecido` : PEDIDOS.llegada}`);
  s.lista = x.registros;
  s.mas = (x.total ?? s.lista.length) - s.lista.length; // los que quedan sin pedir
  s.i = porParecido() ? 0 : Math.min(s.i, Math.max(0, s.lista.length - 1));
  s.desde = 0;
  uno(c);
}
/** Ordenar no decide nada: solo cambia qué se lee antes. */
const orden = () => `<h3>${t('Orden')}</h3><div class="segmentado" role="group" aria-label="${t('Orden')}">${[['llegada', 'Como llegaron'], ['parecido', 'Los más parecidos antes']].map(([k, n]) => `<button data-accion="rev-orden" data-k="${k}" class="${(k === 'parecido') === porParecido() ? 'activo' : ''}" aria-pressed="${(k === 'parecido') === porParecido()}">${t(n)}</button>`).join('')}</div>
  <p class="tenue">${porParecido() ? `${t('Primero lo que más se parece a tu pregunta y a lo que ya incluiste. Se vuelve a ordenar cada {n} decisiones.', { n: LOTE })}${s.racha >= 20 ? ` <strong>${t('Llevas {n} seguidos sin incluir ninguno.', { n: s.racha })}</strong>` : ''} ${t('No es una razón para parar: al final de la lista también puede haber estudios que valen. Si paras antes de terminar, dilo en el método.')}` : t('Con muchos registros, leer antes los más parecidos a lo que incluyes ahorra tiempo. No excluye nada: eso lo decides tú.')}</p>`;
const criterios = (x) => x.split('\n').map((y) => y.trim()).filter(Boolean);
function uno(c = $('#rev-cuerpo')) {
  const r = s.lista[s.i];
  const hechos = s.p.cribados;
  const queda = s.ciego?.tapadas_ta;
  if (!r) { c.innerHTML = vacio('ok', t('Cribado terminado'), queda ? t('Todos los registros tienen ya una decisión. Decide también por tu cuenta los de la otra persona y después se comparan.') : tn(s.p.a_texto_completo, 'registro pasa a texto completo.', 'registros pasan a texto completo.'), `${queda ? `<button class="btn primario" data-accion="rev-mi-cribado">${t('Cribar con mi cuenta')}</button>` : `<button class="btn primario" data-accion="rev-pestana" data-p="completo">${t('Seguir con el texto completo')}</button>`}${s.mias.length ? `<button class="btn" data-accion="rev-atras">${t('Deshacer la última')}</button>` : ''}`); return; }
  const total = s.p.identificados - s.p.duplicados;
  c.innerHTML = `<progress aria-label="${t('Avance')}" max="${total}" value="${total - s.lista.length - s.mas}"></progress><div class="lado lado-derecho espacio-arriba"><article class="panel registro"><p class="tenue pequeno">${t('Quedan {n}', { n: entero(s.lista.length + s.mas) })} · ${esc(t(r.fuente))}</p><h2>${esc(r.titulo)}</h2><p class="tenue">${esc(autoria(r))}${r.revista ? ` · <em>${esc(r.revista)}</em>` : ''}${r.doi ? ` · ${externo(enlaceDoi(r.doi), 'DOI')}` : ''}</p>
      ${resumenDe(r)}
      <div class="barra decidir"><button class="btn primario grande" data-accion="rev-si" aria-keyshortcuts="i">${ico('ok')}${t('Incluir')} <kbd aria-hidden="true">i</kbd></button><button class="btn grande" data-accion="rev-no" aria-keyshortcuts="e">${ico('cerrar')}${t('Excluir')} <kbd aria-hidden="true">e</kbd></button><button class="btn fantasma" data-accion="rev-luego" aria-keyshortcuts="l">${t('Más tarde')} <kbd aria-hidden="true">l</kbd></button><span class="crece"></span>${s.mias.length ? `<button class="btn fantasma" data-accion="rev-atras" aria-keyshortcuts="z">${ico('atras')}${t('Deshacer')} <kbd aria-hidden="true">z</kbd></button>` : ''}</div></article>
    <aside class="panel plano pequeno" aria-label="${t('Criterios')}">${orden()}<h3>${t('Criterios')}</h3>${criterios(s.r.incluir).length ? `<strong>${t('Incluir')}</strong><ul class="interpretacion">${criterios(s.r.incluir).map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}${criterios(s.r.excluir).length ? `<strong>${t('Excluir')}</strong><ul class="interpretacion">${criterios(s.r.excluir).map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}${!s.r.incluir && !s.r.excluir ? `<p class="tenue">${t('Escríbelos para tenerlos a la vista y para leer con ellos los textos completos.')}</p>` : ''}${cambioDeCriterios()}<button class="btn mini" data-accion="rev-editar">${t('Cambiarlos')}</button></aside></div>`;
}
async function decidirTa(decision) {
  const r = s.lista[s.i];
  // con teclas muy seguidas, la segunda llegaba antes de enseñar el registro siguiente y caía en este o en ninguno
  if (!r || s.guardando) return;
  s.guardando = true;
  try {
    await api(`/api/registros/${r.id}`, { metodo: 'PUT', datos: { fase: 'ta', decision } });
    s.mias.push(r);
    s.lista.splice(s.i, 1);
    if (s.i >= s.lista.length) s.i = 0;
    s.racha = decision === 'incluir' ? 0 : (s.racha || 0) + 1;
    s.desde += 1;
    await refrescar();
    if ((porParecido() && s.desde >= LOTE) || (!s.lista.length && s.mas)) await verCribado($('#rev-cuerpo')); else uno();
    alSiguiente();
  } finally { s.guardando = false; }
}

// ------------------------------------------------------------------ texto completo
async function verCompleto(c) {
  s.eleg = await api(`/api/revisiones/${s.r.id}/elegibilidad`);
  const e = s.eleg;
  const n = e.registros.length;
  if (!n) { c.innerHTML = vacio('doc', t('Nada a texto completo todavía'), s.ciego?.tapadas_ta ? t('Cuando termines tu cribado por título y resumen verás aquí los registros que pasan.') : t('Los registros que incluyas por título y resumen llegan aquí.')); return; }
  const sinTexto = n - e.con_texto;
  const faltan = (e.total || 0) - (e.hechas || 0);
  c.innerHTML = `${sinTexto ? aviso(`${t('A {n} les falta el texto.', { n: tn(sinTexto, 'registro', 'registros') })} <button class="btn mini" data-accion="rev-a-biblioteca">${t('Pasarlos a la biblioteca y buscar su PDF')}</button>`, 'info') : ''}
    ${e.con_texto && (!e.matriz || faltan > 0) && (s.r.incluir || s.r.excluir) ? `<div class="barra"><button class="btn primario" data-accion="rev-leer">${ico('chispa')}${t('Leer los textos con tus criterios')}</button><span class="tenue pequeno">${t('Para cada criterio se busca qué dice el artículo, con su cita y su página. Decides tú.')}</span></div>` : ''}<div id="rev-progreso" class="progreso-matriz"></div>
    <div class="dos-paneles"><section class="panel-lista">${[...e.registros].sort((a, b) => Boolean(a.decision_ft) - Boolean(b.decision_ft)).map(completo).join('')}</section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
}
function completo(r) {
  const [k, n] = estadoDe(r);
  return `<article class="resultado ${r.decision_ft ? 'decidido' : ''}" data-reg="${r.id}"><div class="fila"><h3 class="crece">${r.doc_id ? `<a href="#documento/${r.doc_id}">${esc(r.titulo)}</a>` : esc(r.titulo)}</h3><span class="estado ${r.decision_ft ? k : r.con_texto ? 'ok' : ''}">${t(r.decision_ft ? n : r.con_texto ? 'con texto' : 'sin texto')}</span></div><div class="meta">${esc(autoria(r))}${r.revista ? ` · <em>${esc(r.revista)}</em>` : ''}</div>
    ${r.con_texto && s.eleg.criterios.length ? `<table class="tabla compacta criterios"><tbody>${s.eleg.criterios.map((x) => { const y = r.celdas[x.id]; return `<tr><th scope="row">${esc(x.nombre)}</th><td>${y ? (y.valor ? `<button class="enlace" data-accion="rev-criterio" data-reg="${r.id}" data-col="${esc(x.id)}">${esc(y.valor)}${y.pagina ? ` <small class="tenue">${t('p.')} ${y.pagina}</small>` : ''}</button>` : `<span class="tenue">${t('no consta en el texto')}</span>`) : `<span class="tenue">—</span>`}</td></tr>`; }).join('')}</tbody></table>` : ''}
    ${r.decision_ft ? `<div class="pie-resultado">${r.razon_ft ? `<span class="pequeno">${esc(r.razon_ft)}</span>` : ''}${deshacer(r, 'ft')}${r.decision_ft === 'incluir' ? `<button class="btn mini fantasma" data-accion="rev-estudio" data-id="${r.id}" data-tiene="${r.estudio_de || ''}">${r.estudio_de ? t('Es otro estudio') : t('Es del mismo estudio que otra')}</button>` : ''}</div>${r.estudio_de ? `<p class="tenue muy-pequeno">${t('Mismo estudio que: {r}', { r: esc(s.eleg.registros.find((x) => x.id === r.estudio_de)?.titulo || '') })}</p>` : ''}`
    : `<div class="pie-resultado"><button class="btn mini primario" data-accion="rev-ft" data-id="${r.id}" data-d="incluir" aria-label="${t('Incluir')}: ${esc(r.titulo)}">${ico('ok')}${t('Incluir')}</button><button class="btn mini" data-accion="rev-ft" data-id="${r.id}" data-d="excluir" aria-label="${t('Excluir')}: ${esc(r.titulo)}">${ico('cerrar')}${t('Excluir')}</button>${r.con_texto ? '' : `<button class="btn mini fantasma" data-accion="rev-ft" data-id="${r.id}" data-d="sin_acceso" aria-label="${t('No consigo el texto')}: ${esc(r.titulo)}">${t('No consigo el texto')}</button>`}</div>`}</article>`;
}

// ------------------------------------------------------------------ PRISMA
async function verPrisma(c) {
  c.innerHTML = `${s.p.solo_mios ? aviso(t('Mientras cribas a ciegas, estos números salen solo de tus decisiones. Los de todas las personas se ven cuando terminas.'), 'info') : ''}${s.p.sin_acordar ? aviso(`${t('Hay {n} sin resolver entre las dos personas. Mientras tanto se cuenta lo que decidió la primera.', { n: tn(s.p.sin_acordar, 'desacuerdo', 'desacuerdos') })} <button class="btn mini" data-accion="rev-pestana" data-p="acuerdo">${t('Resolverlos')}</button>`) : ''}<div class="barra"><a class="btn" href="/api/revisiones/${s.r.id}/prisma.svg?idioma=${IDIOMA}" download="prisma.svg">${ico('bajar')}${t('Diagrama (SVG)')}</a>${s.p.incluidos && s.ciego?.ve_ft !== false ? `${menu(`${ico('bajar')}${t('Estudios incluidos')}`, ['bibtex', 'ris'].map((f) => `<a class="opcion" href="/api/revisiones/${s.r.id}/incluidos?formato=${f}" download>${ico('bajar')}<span>${f === 'ris' ? 'RIS' : 'BibTeX'}</span></a>`).join(''))}<button class="btn" data-accion="rev-extraer">${ico('tabla')}${t('Extraer sus datos en una matriz')}</button>` : ''}<button class="btn" data-accion="rev-pestana" data-p="registros">${ico('doc')}${t('De dónde salen los registros')}</button><button class="btn" data-accion="rev-fuera">${ico('editar')}${t('Quitados antes de importarlos')}</button></div>${s.p.fuera.nota ? `<p class="pequeno">${t('Quitados antes de importarlos')}: ${esc(s.p.fuera.nota)}</p>` : ''}<div class="lienzo-svg"><img src="/api/revisiones/${s.r.id}/prisma.svg?idioma=${IDIOMA}&v=${Date.now()}" alt="${t('Diagrama PRISMA 2020')}" width="650" height="553"></div><section class="panel espacio-arriba" id="rev-diferencias"></section>`;
  await diferencias($('#rev-diferencias'), s.r);
}

/** Lleva los incluidos a la biblioteca. Allí los ve todo el proyecto: si alguien sigue cribando a ciegas, se pregunta antes. */
async function aBiblioteca(fase) {
  const pide = (mas) => api(`/api/revisiones/${s.r.id}/a-biblioteca?fase=${fase}${mas}`, { metodo: 'POST' });
  const r = await pide('');
  if (!r.faltan) return r;
  const si = await confirmar(t('Hay quien sigue cribando a ciegas'), t('Pasarlos de todos modos'), `<p>${t('Aún no ha terminado: {quienes}. En la biblioteca verá qué registros incluiste, y lo que decida desde entonces ya no será independiente.', { quienes: esc(r.faltan.join(', ')) })}</p>`);
  return si ? pide('&aun_asi=1') : null;
}

/** Cribado con el teclado: i incluir, e excluir, l más tarde, z deshacer. */
export function tecla(e) {
  if (!$('.decidir')) return false;
  const a = { i: 'si', e: 'no', l: 'luego', z: 'atras' }[e.key];
  if (!a) return false;
  $(`.decidir [data-accion=${s.pestana === 'acuerdo' ? 'seg' : 'rev'}-${a}]`)?.click();
  return true;
}

Object.assign(acciones, {
  'rev-orden': async (b) => { localStorage.setItem('ragis-cribar', b.dataset.k); s.i = 0; await verCribado($('#rev-cuerpo')); },
  'rev-nueva': async () => { const r = await pedir(t('Nueva revisión'), campos(), t('Crear')); if (r) { const x = await api('/api/revisiones', { datos: { ...r, id: 0, creada: 0 } }); location.hash = `#revision/${x.revision.id}`; } },
  'rev-editar': editar,
  'rev-borrar': async () => { if (!(await confirmar(t('¿Borrar la revisión con todas sus decisiones?'), t('Borrar')))) return; await api(`/api/revisiones/${s.r.id}`, { metodo: 'DELETE' }); location.hash = '#revision'; },
  'rev-pestana': async (b) => { s.pestana = b.dataset.p; history.replaceState(null, '', `#revision/${s.r.id}/${s.pestana}`); cerrarFuente($('#lectura')); $$('.pestanas button').forEach((x) => { const si = x.dataset.p === s.pestana; x.classList.toggle('activo', si); x.setAttribute('aria-selected', si); x.tabIndex = si ? 0 : -1; }); $('#rev-cuerpo').setAttribute('aria-labelledby', `rev-cuerpo-${s.pestana}`); await pintar(); },
  'rev-mi-cribado': async () => { segundaMia(s.ciego.tapadas_ta ? 'ta' : 'ft'); await acciones['rev-pestana']({ dataset: { p: 'acuerdo' } }); contar(); },
  'rev-ciegas': async (b) => {
    const { que } = b.dataset;
    const seAbre = que === 'sesgo' ? !b.dataset.cerrar : s.ciego.cribado;
    if (seAbre && !(await confirmar(t('¿Abrir las decisiones?'), t('Abrir las decisiones'), t('Quien aún no haya terminado verá lo que decidieron las demás personas, y lo que decida desde entonces ya no será independiente. Queda anotado en el archivo de auditoría.')))) return;
    await api(`/api/revisiones/${s.r.id}/ciegas`, { metodo: 'PUT', datos: { que, a_ciegas: !seAbre } });
    acciones.recargar();
  },
  'rev-fuera': async () => {
    const f = s.p.fuera;
    const n = (nombre, etiqueta) => ({ nombre, etiqueta, tipo: 'number', valor: f[nombre] || '', extra: 'min="0" step="1"' });
    const r = await pedir(t('Registros quitados antes de importarlos'), [n('automaticas', t('No elegibles según una herramienta automática')), n('otras', t('Eliminados por otras razones')), { nombre: 'nota', etiqueta: t('Con qué herramienta y por qué razones'), tipo: 'texto', filas: 2, valor: f.nota }], t('Guardar'),
      { descripcion: t('Los que salieron de las bases y quitaste antes de traerlos a RAGIS. Se suman a los identificados y salen en el diagrama. Los duplicados que RAGIS detectó ya están contados.') });
    if (!r) return;
    await api(`/api/revisiones/${s.r.id}/fuera`, { metodo: 'PUT', datos: { automaticas: Number(r.automaticas) || 0, otras: Number(r.otras) || 0, nota: r.nota } });
    await refrescar();
    await pintar();
  },
  'rev-biblioteca': async () => { const r = await api(`/api/revisiones/${s.r.id}/biblioteca`, { datos: { ids: [...seleccion] } }); avisar(t('{n} añadidos a la revisión, {d} repetidos.', { n: r.nuevos, d: r.duplicados }), 'ok'); verLoTraido(s.r.id); },
  'rev-si': () => decidirTa('incluir'), 'rev-no': () => decidirTa('excluir'),
  'rev-luego': () => { s.i = (s.i + 1) % Math.max(1, s.lista.length); uno(); alSiguiente(); },
  'rev-atras': async () => { const r = s.guardando ? null : s.mias.pop(); if (!r) return; await api(`/api/registros/${r.id}`, { metodo: 'PUT', datos: { fase: 'ta', decision: '' } }); s.lista.splice(s.i, 0, r); await refrescar(); uno(); alSiguiente(); },
  'rev-deshacer': async (b) => { await api(`/api/registros/${b.dataset.id}`, { metodo: 'PUT', datos: { fase: b.dataset.fase, decision: '' } }); await refrescar(); await pintar(); },
  'rev-ft': async (b) => {
    const datos = { fase: 'ft', decision: b.dataset.d };
    if (datos.decision === 'excluir') {
      const previas = [...new Set([...s.p.razones_ft.map(([x]) => x), ...criterios(s.r.excluir), t('Otra población'), t('Otro diseño'), t('No mide lo que se busca')])];
      const r = await pedir(t('¿Por qué se excluye?'), [{ nombre: 'razon', etiqueta: t('Razón (PRISMA la pide)'), requerido: true, extra: 'list="razones"' }, { tipo: 'nota', html: `<datalist id="razones">${previas.map((x) => `<option value="${esc(x)}">`).join('')}</datalist>` }], t('Excluir'));
      if (!r?.razon) return;
      datos.razon = r.razon;
    }
    await api(`/api/registros/${b.dataset.id}`, { metodo: 'PUT', datos });
    await refrescar();
    await pintar();
  },
  'rev-estudio': async (b) => {
    const de = b.dataset.tiene ? null : await elegirRegistro(s.r.id, Number(b.dataset.id), t('¿Con qué publicación comparte estudio?'), t('Unirlas'), 'incluidos');
    if (!de && !b.dataset.tiene) return;
    await api(`/api/registros/${b.dataset.id}/estudio`, { metodo: 'PUT', datos: { de } });
    await refrescar();
    await pintar();
  },
  'rev-criterio': (b) => { const r = s.eleg.registros.find((x) => x.id === Number(b.dataset.reg)); const y = r.celdas[b.dataset.col]; mostrarFuente($('#lectura'), { doc_id: r.doc_id, pagina: y.pagina, apoyo: y.cita }); },
  'rev-leer': async () => {
    const e = await api(`/api/revisiones/${s.r.id}/elegibilidad`, { metodo: 'POST' });
    const { tarea } = await api(`/api/matrices/${e.matriz}/rellenar`, { datos: {} });
    const c = $('#rev-cuerpo');
    const aqui = () => c.isConnected && s.pestana === 'completo';
    seguir(tarea, () => { if (aqui()) verCompleto(c); }, (x) => { const p = $('#rev-progreso'); if (p) p.innerHTML = htmlProgreso(x); });
  },
  'rev-a-biblioteca': async () => {
    const r = await aBiblioteca('ta');
    if (!r) return;
    avisar(t('{n} referencias nuevas en la biblioteca. Buscando sus PDF abiertos…', { n: r.resumen.nuevos }));
    const { tarea } = await api('/api/acceso-abierto', { datos: { ids: r.ids } });
    seguir(tarea, () => { if (s.pestana === 'completo' && $('#rev-cuerpo')) verCompleto($('#rev-cuerpo')); });
  },
  'rev-extraer': async () => {
    if (!(await aBiblioteca(''))) return;
    const e = await api(`/api/revisiones/${s.r.id}/elegibilidad`);
    const incluidos = e.registros.filter((x) => x.decision_ft === 'incluir');
    const docs = incluidos.filter((x) => x.con_texto).map((x) => x.doc_id);
    if (!docs.length) { avisar(t('Ninguno de los incluidos tiene texto todavía.'), 'error'); return; }
    const { columnas } = await api('/api/matrices/columnas');
    const m = await api('/api/matrices', { datos: { nombre: s.r.nombre, columnas, documentos: docs } });
    if (docs.length < incluidos.length) avisar(t('Incluidos que se quedan fuera de la matriz porque falta su texto: {n}. Añade sus PDF a la biblioteca y ponlos después.', { n: incluidos.length - docs.length }), 'error');
    location.hash = `#matriz/${m.id}`;
  },
});
