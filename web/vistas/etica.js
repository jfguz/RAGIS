// RAGIS · Proyecto › Ética: qué pide cada país para este estudio, el protocolo, la hoja de consentimiento y sus versiones.
import { $, $$, api, aviso, dia, enDocumento, esc, externo, ico, IDIOMA, t, tn, vacio } from '../js/base.js';
import { abrir, acciones } from '../js/dialogos.js';
import { campo, en, pintar, ruta, usar, versiones } from '../js/plan.js';
import { pais } from './proyecto.js';

const PASOS = [['', 'Tu estudio'], ['protocolo', 'Protocolo'], ['consentimiento', 'Consentimiento'], ['requisitos', 'Requisitos'], ['versiones', 'Versiones']];
const nombrePais = (c) => (c === 'INT' ? t('Internacional') : c === 'UE' ? t('Unión Europea') : c === 'XX' ? '' : pais(c));
let d = null;
let quien = null;

const valor = (g, k) => d.plan[g]?.[k] || '';
const marcada = (k) => d.marcadas.includes(k);
const pedidas = () => d.exigencias.filter((e) => !e.nota);
const pendientes = (v) => v.filter((e) => !e.nota && !valor('estados', e.id));
const paisesHoja = () => (d.proyecto.paises.length ? d.proyecto.paises.map((p) => p.codigo) : ['XX']);

export default async function etica(c, sub) {
  usar('etica', (g, k, v) => { (d.plan[g] ||= {})[k] = v; });
  d = await api('/api/planes/etica');
  const paso = PASOS.some(([k]) => k === sub) ? sub : '';
  const p = pendientes(d.exigencias).length;
  c.innerHTML = `<div class="panel-cabeza"><nav class="pasos" aria-label="${t('Pasos')}">${PASOS.map(([k, n]) => `<a href="#proyecto/etica${k ? `/${k}` : ''}" class="${k === paso ? 'activo' : ''}" ${k === paso ? 'aria-current="page"' : ''}>${t(n)}${k === 'requisitos' && p ? `<span class="cuenta">${p}</span>` : ''}</a>`).join('')}</nav>
      <div class="fila"><span id="estado-plan" class="tenue pequeno" role="status"></span><button class="btn" data-accion="etica-bajar">${ico('bajar')}${t('Descargar documentos')}</button></div></div><div id="etica-cuerpo"></div>`;
  ({ '': estudio, protocolo, consentimiento, requisitos, versiones: lasVersiones })[paso]($('#etica-cuerpo'));
}

// ------------------------------------------------------------------ 1. qué hace el estudio
function estudio(c) {
  const v = d.proyecto.paises;
  const n = (x) => pedidas().filter((e) => e.pais === x).length;
  const listas = { propia: (x) => (n(x) ? tn(n(x), 'requisito', 'requisitos') : t('Con lista propia: marca qué hace tu estudio')), ue: () => t('Solo las normas de la Unión Europea'), ninguna: () => t('Sin lista comprobada: solo la base internacional') };
  c.innerHTML = `<div class="etica-dos"><section class="panel"><h2>${t('¿Qué hace tu estudio?')}</h2><p class="tenue pequeno">${t('Marca lo que corresponda. De esto sale lo que te pide cada país.')}</p>
      <div class="situaciones">${d.situaciones.map((s) => `<label class="opcion-datos"><input type="checkbox" data-plan="situaciones/${s.id}" ${marcada(s.id) ? 'checked' : ''}><span>${esc(en(s.nombre))}</span></label>`).join('')}</div></section>
    <aside class="panel"><h2>${t('Países')}</h2>${v.length ? `<ul class="lista">${v.map((x) => `<li><strong>${esc(pais(x.codigo))}</strong><div class="tenue pequeno">${listas[x.lista](x.codigo)}</div></li>`).join('')}</ul>` : `<p>${t('Aún no has dicho en qué países se hace.')}</p>`}
      <a class="btn mini espacio-arriba" href="#proyecto">${ico('editar')}${t('Cambiar países y datos')}</a>
      <p class="tenue pequeno espacio-arriba">${t('Las normas se leyeron en su fuente oficial el {d}. Pueden cambiar: confirma siempre con el comité de ética local.', { d: dia(Date.parse(`${d.consultado}T12:00:00`) / 1000) })}</p>
      ${pedidas().length ? `<a class="btn primario" href="#proyecto/etica/protocolo">${t('Escribir el protocolo')}</a>` : ''}</aside></div>`;
  // al marcar algo cambia lo que se pide: se vuelve a contar sin perder el sitio
  usar('etica', async () => { d = await api('/api/planes/etica'); if ($('.situaciones')) { const foco = document.activeElement?.dataset?.plan; const y = window.scrollY; estudio(c); window.scrollTo(0, y); if (foco) $(`[data-plan="${foco}"]`)?.focus({ preventScroll: true }); } });
}

// ------------------------------------------------------------------ exigencias
function exigencia(e, conPais = true) {
  const f = d.fuentes.find((x) => x.id === e.fuente);
  const estado = valor('estados', e.id);
  return `<li class="exigencia ${e.nota ? 'nota' : estado || 'pendiente'}" data-ex="${e.id}"><div>${conPais ? `<span class="chip">${esc(nombrePais(e.pais))}</span> ` : ''}${esc(en(e.texto))}
      <div class="tenue pequeno">${externo(f.url, esc(en(f.nombre)))}, ${esc(e.articulo)}</div></div>
    ${e.nota ? '' : `<div class="fila"><select data-plan="estados/${e.id}" aria-label="${t('Estado')}">${[['', t('Pendiente')], ['cumple', t('Cumple')], ['no_aplica', t('No corresponde')]].map(([k, x]) => `<option value="${k}" ${k === estado ? 'selected' : ''}>${x}</option>`).join('')}</select><input data-plan="donde/${e.id}" value="${esc(valor('donde', e.id))}" placeholder="${t('Dónde está')}" aria-label="${t('Dónde está')}"></div>`}</li>`;
}
document.addEventListener('change', (e) => { const li = e.target.closest?.('.exigencia'); if (li && e.target.tagName === 'SELECT') li.className = `exigencia ${e.target.value || 'pendiente'}`; });

// ------------------------------------------------------------------ 2. protocolo
function protocolo(c) {
  const lista = d.apartados.map((a) => ({ ...a, suyas: d.exigencias.filter((e) => e.apartado === a.id) }));
  c.innerHTML = `${d.exigencias.length ? '' : aviso(`${t('Antes, marca qué hace tu estudio: así verás en cada apartado lo que pide cada país.')} <a href="#proyecto/etica">${t('Ir a «Tu estudio»')}</a>`, 'info')}
    <div class="apartados">${lista.map((a, i) => {
    const texto = valor('campos', a.id);
    const n = pendientes(a.suyas).length;
    return `<details class="panel apartado" ${i === 0 || a.id === sessionStorage.getItem('ragis.apartado') ? 'open' : ''} data-id="${a.id}"><summary><span class="punto-estado ${texto ? 'si' : ''}" aria-hidden="true"></span><strong>${esc(en(a.nombre))}</strong><span class="tenue pequeno">${[texto ? '' : d.hacen_falta.includes(a.id) ? t('sin escribir') : t('solo si corresponde'), n ? tn(n, 'requisito pendiente', 'requisitos pendientes') : ''].filter(Boolean).join(' · ')}</span></summary>
      ${campo({ grupo: 'campos', id: a.id, nombre: `<span class="oculto-visual">${esc(en(a.nombre))}</span>`, ayuda: esc(en(a.ayuda)), valor: texto, sugerido: a.id === 'ia' ? en(d.ia) : d.sugeridos[`campos.${a.id}`], extra: a.id === 'ia' ? t('Traer la declaración de uso de IA') : t('Traer lo de mi investigación') })}
      ${a.suyas.length ? `<h3>${t('Lo que se pide')}</h3><ul class="lista exigencias">${a.suyas.map((e) => exigencia(e)).join('')}</ul>` : ''}</details>`;
  }).join('')}</div>`;
  $$('.apartado', c).forEach((x) => x.addEventListener('toggle', () => { if (x.open) sessionStorage.setItem('ragis.apartado', x.dataset.id); }));
}

// ------------------------------------------------------------------ 3. consentimiento
function consentimiento(c) {
  if (!marcada('personas')) { c.innerHTML = vacio('doc', t('Aún no hay hoja de consentimiento'), t('No has marcado que participen personas. Si participan, márcalo en «Tu estudio».'), `<a class="btn" href="#proyecto/etica">${t('Ir a «Tu estudio»')}</a>`); return; }
  const opciones = [...paisesHoja().flatMap((p) => [['hoja', p, t('Participantes')], ...(marcada('menores') || marcada('capacidad') ? [['representante', p, t('Quien representa')]] : [])]), ...(marcada('menores') ? [['asentimiento', '', t('Menores')]] : [])];
  if (!quien || !opciones.some(([q, p]) => `${q}/${p}` === quien)) quien = `${opciones[0][0]}/${opciones[0][1]}`;
  const uno = (f, id = f.id, mas = '') => campo({ grupo: 'hoja', id, nombre: `${esc(en(f.nombre))}${mas}`, ayuda: esc(en(f.ayuda)), valor: valor('hoja', id), corto: f.tipo !== 'texto' });
  c.innerHTML = `<div class="etica-dos mitad"><section class="panel"><h2>${t('Datos para la hoja')}</h2><p class="tenue pequeno">${t('Escribe con palabras de todos los días. La hoja se arma sola.')}</p>${d.hoja.map((f) => uno(f)).join('')}
      ${paisesHoja().map((p) => `<fieldset><legend>${esc(nombrePais(p) || t('Comité y ayuda'))}</legend>${d.hoja_pais.map((f) => uno(f, `${f.id}.${p}`)).join('')}</fieldset>`).join('')}</section>
    <aside class="panel hoja-previa" aria-label="${t('Documento')}"><div class="panel-cabeza"><label class="en-linea">${t('Documento')}<select id="quien">${opciones.map(([q, p, n]) => `<option value="${q}/${p}" ${`${q}/${p}` === quien ? 'selected' : ''}>${n}${p && p !== 'XX' ? ` · ${esc(pais(p))}` : ''}</option>`).join('')}</select></label><span id="faltan" class="tenue pequeno"></span></div>
      ${d.proyecto.paises.some((p) => p.codigo === 'BR') ? `<p class="tenue pequeno">${t('Para Brasil hay que traducirla al portugués.')}</p>` : ''}<div id="previa" class="documento-previa" tabindex="0" role="region" aria-label="${t('Vista del documento')}"></div></aside></div>`;
  $('#quien').addEventListener('change', (e) => { quien = e.target.value; previa(); });
  usar('etica', (g, k, v) => { (d.plan[g] ||= {})[k] = v; previa(); });
  previa();
}
async function previa() {
  const [que, p] = quien.split('/');
  const { bloques } = await api(`/api/planes/etica/vista?${new URLSearchParams({ que, pais: p, idioma: IDIOMA })}`);
  const caja = $('#previa');
  if (!caja) return;
  const y = caja.scrollTop;
  caja.innerHTML = pintar(bloques);
  caja.scrollTop = y;
  const n = new Set($$('.hueco', caja).map((x) => x.textContent)).size;
  $('#faltan').textContent = n ? tn(n, 'dato por completar', 'datos por completar') : t('Completa');
}

// ------------------------------------------------------------------ 4. requisitos
function requisitos(c) {
  if (!d.exigencias.length) { c.innerHTML = vacio('escudo', t('Todavía no hay requisitos'), t('Marca qué hace tu estudio y di en qué países se hace.'), `<a class="btn" href="#proyecto/etica">${t('Ir a «Tu estudio»')}</a>`); return; }
  const paises = [...new Set(d.exigencias.map((e) => e.pais))];
  const sinLista = d.proyecto.paises.filter((p) => p.lista !== 'propia');
  c.innerHTML = `${aviso(t('Esta lista ayuda a preparar la presentación, no sustituye al comité ni a un asesoramiento legal. Confirma cada punto con el comité local y en la fuente oficial: las normas cambian.'), 'info')}
    ${sinLista.map((p) => aviso(p.lista === 'ue' ? t('{p}: no hay lista de sus normas propias, solo la de la Unión Europea.', { p: esc(pais(p.codigo)) }) : t('{p}: no hay una lista comprobada, solo la base internacional. Pregunta al comité local.', { p: esc(pais(p.codigo)) }))).join('')}
    <label class="en-linea"><input type="checkbox" id="solo-pendientes">${t('Solo lo pendiente')}</label>
    ${paises.map((p) => { const v = d.exigencias.filter((e) => e.pais === p); const n = v.filter((e) => !e.nota).length; return `<section class="panel espacio-arriba"><div class="panel-cabeza"><h2>${esc(nombrePais(p))}</h2><span class="tenue pequeno">${t('{a} de {n} resueltos', { a: n - pendientes(v).length, n })}</span></div><ul class="lista exigencias">${v.map((e) => exigencia(e, false)).join('')}</ul></section>`; }).join('')}
    <section class="panel espacio-arriba"><h2>${t('Normas consultadas')}</h2><ul class="lista">${d.fuentes.map((f) => `<li>${externo(f.url, esc(en(f.nombre)))}${en(f.estado) ? `<div class="tenue pequeno">${esc(en(f.estado))}</div>` : ''}</li>`).join('')}</ul><p class="tenue pequeno">${t('Leídas en su fuente el {d}.', { d: dia(Date.parse(`${d.consultado}T12:00:00`) / 1000) })}</p></section>`;
  $('#solo-pendientes').addEventListener('change', (e) => c.classList.toggle('ver-pendientes', e.target.checked));
}

// ------------------------------------------------------------------ 5. versiones
function lasVersiones(c) {
  const v = d.versiones;
  c.innerHTML = `<section class="panel"><div class="panel-cabeza"><h2>${t('Versiones enviadas al comité')}</h2><button class="btn primario" data-accion="plan-congelar" data-otra="${v.length ? 1 : 0}" ${v.length && !d.cambia ? 'disabled' : ''}>${ico('guardar')}${t('Guardar esta versión')}</button></div>
    <p class="tenue pequeno">${v.length && !d.cambia ? t('No hay cambios desde la última versión.') : t('Guarda una cada vez que la presentes. Así se sabe qué aprobó el comité y qué cambió después.')}</p>${versiones(v)}</section>`;
}

acciones['etica-bajar'] = () => {
  const docs = [['todo', '', t('Protocolo con todos sus anexos')], ['protocolo', '', t('Solo el protocolo')], ['requisitos', '', t('Requisitos por país')],
    ...(marcada('personas') ? paisesHoja().flatMap((p) => [['hoja', p, `${t('Información y consentimiento')}${p === 'XX' ? '' : ` · ${pais(p)}`}`], ...(marcada('menores') || marcada('capacidad') ? [['representante', p, `${t('Consentimiento de quien representa')}${p === 'XX' ? '' : ` · ${pais(p)}`}`]] : [])]) : []), ...(marcada('menores') ? [['asentimiento', '', t('Asentimiento del menor')]] : [])];
  abrir(`<div class="cuerpo"><h2>${t('Descargar documentos')}</h2><p class="tenue">${t('Lo que falte saldrá marcado entre corchetes.')}</p><div class="formulario"><label>${t('Documento')}<select id="baja-que">${docs.map(([q, p, n]) => `<option value="${q}/${p}">${esc(n)}</option>`).join('')}</select></label>
      <label>${t('Idioma del documento')}<select id="baja-idioma"><option value="es" ${IDIOMA === 'es' ? 'selected' : ''}>Español</option><option value="en" ${IDIOMA === 'en' ? 'selected' : ''}>English</option></select></label></div><div id="baja-en" class="bajar-en"></div></div>
    <div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`, (x) => {
    const poner = () => { const [que, p] = $('#baja-que', x).value.split('/'); $('#baja-en', x).innerHTML = enDocumento((f) => ruta({ que, pais: p, formato: f, idioma: $('#baja-idioma', x).value })); };
    $$('select', x).forEach((s) => s.addEventListener('change', poner));
    poner();
  });
};
