// RAGIS · «Por decidir», en Inicio: lo que propuso la IA o dice una base de datos y solo la persona puede dar por bueno. Cada cosa
// enseña en qué se basa y, donde se puede decidir sin abrir nada, lleva sus dos respuestas. Todas se deshacen.
import { $, api, decir, enlaceDoi, esc, externo, ico, irHasta, puesto, t, tn, vacio } from './base.js';
import { puedo } from './compartido.js';
import { acciones } from './dialogos.js';
import { alTitulo } from './teclado.js';

// abierta: null, la primera; '', ninguna. hechas: lo decidido desde que se abrió la página, de lo último a lo primero
const s = { clases: [], filtro: '', abierta: null, hechas: [], pintada: 0 };
/** Cuántas se ven a la vez, y cuántas de cada clase cuando se ven todas: así asoma algo de cada una. */
const A_LA_VISTA = 6;
const DE_CADA = 2;
const CAMPOS = [['titulo', 'Título'], ['autores', 'Autores'], ['anio', 'Año'], ['revista', 'Revista'], ['volumen', 'Volumen'], ['numero', 'Número'], ['paginas', 'Páginas']];
const TIPO = { objetivo: 'Objetivo', concepto: 'Concepto', metodo: 'Método', hallazgo: 'Hallazgo', limite: 'Límite', implicacion: 'Implicación', antecedente: 'De otros estudios' };

const pagina = (n) => (n ? `, ${t('p.')} ${n}` : '');
const cita = (texto, de, doc, p) => `${texto ? `<blockquote class="frase-fuente">${esc(texto)}</blockquote>` : ''}<p class="tenue pequeno"><a href="#documento/${doc}${p ? `/p${p}` : ''}">${esc(de)}${pagina(p)}</a></p>`;
const lado = (x) => `<div class="lado"><p><strong>${esc(x.celda.valor)}</strong></p>${cita(x.celda.cita, x.cita, x.doc_id, x.celda.pagina)}</div>`;

/**
 * Cada clase: su permiso, su nombre, su título de una línea (`que` y `de`), en qué se basa (`base`), adónde lleva «Verlo» y, si se puede
 * decidir aquí, sus dos respuestas: [cómo se llama, cómo se cuenta después, [método, dirección, datos]] y cómo se deshacen.
 */
const CLASES = {
  desacuerdo: {
    permiso: 'revision', nombre: 'Desacuerdos', icono: 'balanza', clave: (x) => `${x.de}${x.id}`, que: (x) => esc(x.donde), de: (x) => tn(x.n, 'desacuerdo por resolver entre dos personas', 'desacuerdos por resolver entre dos personas'),
    ver: (x) => ({ revision: `#revision/${x.id}/acuerdo`, matriz: `#matriz/${x.id}/segunda`, codigos: '#investigacion/codigos' })[x.de],
  },
  referencia: {
    permiso: 'biblioteca', nombre: 'Referencias', icono: 'editar', clave: (x) => x.doc_id, que: (x) => esc(x.titulo), de: () => t('No coincide con su registro oficial'), ver: (x) => `#documento/${x.doc_id}`,
    base: (x) => `<table class="tabla compacta dec-tabla"><thead><tr><td></td><th scope="col">${t('Tu referencia')}</th><th scope="col">${t('Registro oficial')}</th></tr></thead><tbody>${CAMPOS.filter(([k]) => x.oficial[k] && String(x.oficial[k]) !== String(x.mia[k] ?? '')).map(([k, n]) => `<tr><th scope="row">${t(n)}</th><td>${esc(x.mia[k] || '—')}</td><td>${esc(x.oficial[k])}</td></tr>`).join('')}</tbody></table>${x.doi ? `<p class="tenue pequeno">${externo(enlaceDoi(x.doi), esc(x.doi))}</p>` : ''}`,
    si: ['Usar los oficiales', 'Con los datos oficiales', (x) => ['POST', `documentos/${x.doc_id}/diferencias`, { usar: true }]],
    no: ['Dejar los míos', 'Con tus datos', (x) => ['POST', `documentos/${x.doc_id}/diferencias`, { usar: false }]],
    vuelta: (x) => ['DELETE', `documentos/${x.doc_id}/diferencias`],
  },
  identificador: { permiso: 'biblioteca', nombre: 'Identificadores', icono: 'enlace', clave: (x) => x.doc_id, que: (x) => esc(x.titulo), de: () => t('Su DOI no existe o es de otra obra.'), ver: (x) => `#documento/${x.doc_id}` },
  celda: {
    permiso: 'analizar', nombre: 'Celdas', icono: 'tabla', clave: (x) => `${x.matriz}.${x.doc_id}.${x.columna}`, que: (x) => `${esc(t(x.que))}: ${esc(x.valor)}`, de: (x) => `${esc(x.fuente)} · ${esc(x.donde)}`, ver: (x) => `#matriz/${x.matriz}/${x.doc_id}:${encodeURIComponent(x.columna)}`,
    base: (x) => `<p class="tenue pequeno">${esc(t(x.pregunta))}</p>${cita(x.cita, x.fuente, x.doc_id, x.pagina)}${x.se_ve ? '' : `<p class="pequeno aviso-texto">${ico('alerta')} ${t('Esa frase no está tal cual en el artículo: míralo antes de decidir.')}</p>`}`,
    // sin la frase en el artículo no hay en qué basarse: se abre
    decide: (x) => x.se_ve,
    si: ['Está bien así', 'Dada por buena', (x) => ['PUT', `matrices/${x.matriz}/celda`, { documento: x.doc_id, columna: x.columna, valor: '', confirmar: true }]],
    no: ['No lo dice', 'No consta en el artículo', (x) => ['PUT', `matrices/${x.matriz}/celda`, { documento: x.doc_id, columna: x.columna, valor: '', cita: '' }]],
    vuelta: (x) => ['PUT', `matrices/${x.matriz}/celda`, { documento: x.doc_id, columna: x.columna, valor: '', deshacer: true }],
  },
  contradiccion: {
    permiso: 'analizar', nombre: 'Contradicciones', icono: 'balanza', clave: (x) => x.id, que: (x) => esc(x.pregunta || t(x.columna)), de: (x) => `${esc(x.a.cita)} · ${esc(x.b.cita)}`, ver: (x) => `#matriz/${x.matriz}/contradicciones`,
    base: (x) => `<div class="enfrentados">${lado(x.a)}${lado(x.b)}</div>`,
    si: ['Sí, se contradicen', 'Aceptada', (x) => ['PUT', `contradicciones/${x.id}`, { estado: 'aceptada' }]],
    no: ['No: descartar', 'Descartada', (x) => ['PUT', `contradicciones/${x.id}`, { estado: 'rechazada' }]],
    vuelta: (x) => ['PUT', `contradicciones/${x.id}`, { estado: 'propuesta' }],
  },
  idea: {
    permiso: 'analizar', nombre: 'Ideas', icono: 'chispa', clave: (x) => x.id, que: (x) => esc(x.idea), de: (x) => `${t(TIPO[x.tipo])} · ${esc(x.fuente)}`, ver: (x) => `#documento/${x.doc_id}${x.pagina ? `/p${x.pagina}` : ''}`,
    base: (x) => `${cita(x.cita, x.fuente, x.doc_id, x.pagina)}${x.estado === 'revisar' ? `<p class="pequeno aviso-texto">${ico('alerta')} ${t('Compárala con su frase')}</p>` : ''}`,
    si: ['Aceptar', 'Aceptada', (x) => ['PUT', `ideas/${x.id}`, { estado: 'aceptada' }]],
    no: ['Descartar', 'Descartada', (x) => ['PUT', `ideas/${x.id}`, { estado: 'descartada' }]],
    vuelta: (x) => ['PUT', `ideas/${x.id}`, { estado: x.estado }],
  },
};

const pedir = ([metodo, ruta, datos]) => api(`/api/${ruta}`, { metodo, datos });
export async function traerDecisiones() {
  s.clases = (await api('/api/decisiones')).clases.filter((c) => CLASES[c.clase] && puedo(CLASES[c.clase].permiso));
}
/** Lo que dice «Pendiente» de las referencias: baja según se deciden. */
export const distintas = (n) => tn(n, 'referencia no coincide con su registro oficial', 'referencias no coinciden con su registro oficial');
const total = () => s.clases.reduce((n, c) => n + c.total, 0);
const claveDe = (clase, x) => `${clase}-${CLASES[clase].clave(x)}`;
/** Las que se ven, en el orden del servidor. */
function visibles() {
  const de = (c) => c.lista.map((x) => ({ clase: c.clase, clave: claveDe(c.clase, x), x }));
  const cual = s.clases.find((c) => c.clase === s.filtro);
  if (cual) return de(cual).slice(0, A_LA_VISTA);
  const cuantas = s.clases.length === 1 ? A_LA_VISTA : DE_CADA;
  return s.clases.flatMap((c) => de(c).slice(0, cuantas));
}
const seDecide = (d) => CLASES[d.clase].si && (CLASES[d.clase].decide?.(d.x) ?? true);

function htmlDecision(d) {
  const k = CLASES[d.clase];
  const cabeza = `<span class="dec-icono">${ico(k.icono)}</span><span class="dec-que"><strong>${k.que(d.x)}</strong><span class="tenue pequeno">${k.de(d.x)}</span></span>`;
  const ver = `<a class="btn mini ${k.base ? 'fantasma' : ''}" href="${esc(k.ver(d.x))}" ${k.base ? '' : `aria-label="${t('Verlo')}: ${k.que(d.x)}"`}>${t('Verlo')}</a>`;
  if (!k.base) return `<li class="decision dec-suelta">${cabeza}${ver}</li>`;
  const boton = (si, b) => `<button class="btn mini ${si ? 'primario' : ''}" data-accion="dec-responder" data-id="${esc(d.clave)}" data-si="${si ? 1 : ''}">${t(b[0])}</button>`;
  return `<li class="decision"><details name="decision" data-clave="${esc(d.clave)}" ${d.clave === s.abierta ? 'open' : ''}><summary>${cabeza}</summary>
    <div class="dec-dentro">${k.base(d.x)}<div class="barra">${seDecide(d) ? boton(true, k.si) + boton(false, k.no) : ''}${ver}</div></div></details></li>`;
}
const htmlHecha = (h, i) => `<p class="dec-hecha">${ico('ok')}<span class="crece"><strong>${t(h.dice)}</strong> <span class="tenue">${h.que}</span></span><button class="btn mini" data-accion="dec-deshacer" data-i="${i}" aria-label="${t('Deshacer')}: ${h.que}">${t('Deshacer')}</button></p>`;

function pintar(c = $('#decisiones')) {
  if (!c) return;
  if (!s.clases.some((x) => x.clase === s.filtro)) s.filtro = '';
  const v = visibles();
  if (s.abierta === null || (s.abierta && !v.some((d) => d.clave === s.abierta))) s.abierta = v.find((d) => CLASES[d.clase].base)?.clave ?? null;
  const n = total();
  c.hidden = !n && !s.hechas.length;
  const filtro = (clase, nombre, cuantas) => `<button data-accion="dec-filtro" data-id="${clase}" ${puesto(clase === s.filtro, 'btn mini')}>${t(nombre)} <span class="tenue">${cuantas}</span></button>`;
  const [ultima, ...otras] = s.hechas;
  c.innerHTML = `<div class="panel-cabeza"><h2>${t('Por decidir')}</h2>${s.clases.length > 1 ? `<div class="dec-filtros" role="group" aria-label="${t('Qué se ve')}">${filtro('', 'Todas', n)}${s.clases.map((x) => filtro(x.clase, CLASES[x.clase].nombre, x.total)).join('')}</div>` : ''}</div>
    <div class="dec-ultima">${ultima ? htmlHecha(ultima, 0) : `<p class="tenue pequeno">${t('Lo que propone la IA o dice una base de datos no cuenta hasta que lo decides tú. Aquí ves en qué se basa.')}</p>`}</div>
    ${v.length ? `<ul class="lista-decisiones">${v.map(htmlDecision).join('')}</ul>` : vacio('ok', t('Nada por decidir'), t('Cuando la IA proponga algo o una referencia no coincida con su registro, saldrá aquí.'))}
    ${n > v.length ? `<p class="tenue pequeno">${t('Se ven {a} de {b}: al decidir una, entra la siguiente.', { a: v.length, b: s.filtro ? s.clases.find((x) => x.clase === s.filtro).total : n })}</p>` : ''}
    ${otras.length ? `<details class="dec-antes" data-clave=""><summary>${t('Antes has decidido {n}', { n: otras.length })}</summary>${otras.map((h, i) => htmlHecha(h, i + 1)).join('')}</details>` : ''}`;
  s.pintada = performance.now();
  const quedan = s.clases.find((x) => x.clase === 'referencia')?.total || 0;
  const e = $('#ini-distintas');
  if (e) { e.textContent = distintas(quedan); e.closest('li').hidden = !quedan; }
}
/** El hueco del panel, ya pintado con lo que trajo `traerDecisiones`. */
export function montarDecisiones(c) {
  // se recuerda cuál está abierta: al pintar otra vez, sigue
  c.addEventListener('toggle', (e) => { const k = e.target.dataset.clave; if (!k) return; if (e.target.open) s.abierta = k; else if (s.abierta === k) s.abierta = ''; }, true);
  pintar(c);
}

/** El teclado sigue donde estaba la que se decidió. */
function enfocar(clave) {
  const e = $(`#decisiones details[data-clave="${CSS.escape(clave || '')}"] > summary`) || $('#decisiones .decision a');
  if (e) e.focus({ preventScroll: true }); else alTitulo($('#decisiones'));
}

const filtrar = (clase) => { s.filtro = clase; s.abierta = null; pintar(); };
Object.assign(acciones, {
  'dec-ver': (b) => { filtrar(b.dataset.id); irHasta($('#decisiones')); enfocar(s.abierta); },
  'dec-filtro': (b) => { filtrar(b.dataset.id); $(`#decisiones [data-accion="dec-filtro"][data-id="${s.filtro}"]`)?.focus({ preventScroll: true }); },
  'dec-responder': async (b) => {
    // el segundo toque de un doble clic caería ya en la siguiente
    if (performance.now() - s.pintada < 450) return;
    const v = visibles();
    const i = v.findIndex((d) => d.clave === b.dataset.id);
    if (i < 0) return;
    const { clase, x } = v[i];
    const k = CLASES[clase];
    const [, dice, orden] = b.dataset.si ? k.si : k.no;
    await pedir(orden(x));
    s.hechas.unshift({ clave: v[i].clave, que: k.que(x), dice, vuelta: k.vuelta(x) });
    await traerDecisiones();
    const quedan = visibles();
    s.abierta = (quedan.slice(i).find((d) => CLASES[d.clase].base) || quedan.findLast((d) => CLASES[d.clase].base))?.clave ?? null;
    pintar();
    enfocar(s.abierta);
    decir(`${t(dice)}. ${total() ? t('Quedan {n} por decidir.', { n: total() }) : t('Nada por decidir')}`);
  },
  'dec-deshacer': async (b) => {
    const h = s.hechas[b.dataset.i];
    await pedir(h.vuelta);
    s.hechas = s.hechas.filter((x) => x !== h);
    await traerDecisiones();
    s.abierta = h.clave;
    pintar();
    enfocar(s.abierta);
    decir(t('Deshecho: vuelve a estar por decidir.'));
  },
});
