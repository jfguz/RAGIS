// RAGIS · Proyecto: de qué investigación es esta biblioteca, qué datos maneja, y el registro de todo lo que se hizo.
import { $, $$, api, aviso, avisar, cabecera, dia, entero, esc, fecha, ico, IDIOMA, num, t, tServidor, tamano, tn, vacio } from '../js/base.js';
import { abrir, acciones, confirmar } from '../js/dialogos.js';

const PAISES = 'AD AE AF AG AL AM AO AR AT AU AZ BA BB BD BE BF BG BH BI BJ BN BO BR BS BT BW BY BZ CA CD CF CG CH CI CL CM CN CO CR CU CV CY CZ DE DJ DK DM DO DZ EC EE EG ER ES ET FI FJ FM FR GA GB GD GE GH GM GN GQ GR GT GW GY HN HR HT HU ID IE IL IN IQ IR IS IT JM JO JP KE KG KH KI KM KN KP KR KW KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MG MH MK ML MM MN MR MT MU MV MW MX MY MZ NA NE NG NI NL NO NP NR NZ OM PA PE PG PH PK PL PR PS PT PW PY QA RO RS RU RW SA SB SC SD SE SG SI SK SL SM SN SO SR SS ST SV SY SZ TD TG TH TJ TL TM TN TO TR TT TV TW TZ UA UG US UY UZ VA VC VE VN VU WS YE ZA ZM ZW'.split(' ');
const nombres = new Intl.DisplayNames([IDIOMA], { type: 'region' });
export const pais = (c) => nombres.of(c) || c;
const PARTES = [['', 'Datos del proyecto'], ['etica', 'Ética'], ['prerregistro', 'Prerregistro'], ['ia', 'Uso de la IA'], ['auditoria', 'Archivo de auditoría'], ['paquete', 'Paquete reproducible']];
let d = null;
let paises = [];
let antes = 0;

const aparte = (n) => async (c, sub) => (await import(`./${n}.js`)).default(c, sub);

export default async function proyecto(v, arg) {
  const [cual, ...resto] = arg.split('/');
  const parte = PARTES.some(([k]) => k === cual) ? cual : '';
  v.innerHTML = `${cabecera(t('Proyecto'), t('Qué investigas, con qué datos, y constancia de lo que se hizo.'))}<nav class="segmentado pestanas-mapa" aria-label="${t('Partes')}">${PARTES.map(([k, n]) => `<a href="#proyecto${k ? `/${k}` : ''}" class="${k === parte ? 'activo' : ''}" ${k === parte ? 'aria-current="page"' : ''}>${t(n)}</a>`).join('')}</nav><div id="proy"></div>`;
  await ({ '': datos, etica: aparte('etica'), prerregistro: aparte('prerregistro'), ia: usoDeIa, auditoria, paquete: aparte('paquete') })[parte]($('#proy'), resto.join('/'));
}

// ------------------------------------------------------------------ declaración
async function datos(c) {
  d = await api('/api/proyecto');
  const p = d.proyecto;
  paises = [...p.paises];
  c.innerHTML = `${p.datos ? '' : aviso(t('Declara qué datos maneja tu investigación. De eso depende qué puede salir de este equipo, y lo pedirá cualquier comité de ética.'), 'info')}
    <form id="form-proyecto" class="panel"><div class="formulario"><label class="ancho">${t('Título de la investigación')}<input name="nombre" value="${esc(p.nombre)}" maxlength="300"></label>
      <label class="ancho">${t('Pregunta u objetivo general')}<textarea name="pregunta" rows="2">${esc(p.pregunta)}</textarea></label>
      <label>${t('Tipo de investigación')}<select name="tipo"><option value="">${t('Sin decidir')}</option>${d.tipos.map(([k, n]) => `<option value="${k}" ${k === p.tipo ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label>
      <label>${t('Diseño')}<input name="enfoque" value="${esc(p.enfoque)}" placeholder="${t('Transversal, estudio de caso, ensayo…')}"></label>
      <div class="ancho"><label>${t('Países donde se hace')}<select id="pais"><option value="">${t('Añadir un país…')}</option>${PAISES.map((k) => [k, pais(k)]).sort((a, b) => a[1].localeCompare(b[1], IDIOMA)).map(([k, n]) => `<option value="${k}">${esc(n)}</option>`).join('')}</select></label><div id="paises" class="fila espacio-arriba"></div></div></div>
      <fieldset class="datos-proyecto"><legend>${t('Datos de personas')}</legend>${d.datos.map(([k, n, x]) => `<label class="opcion-datos"><input type="radio" name="datos" value="${k}" ${k === p.datos ? 'checked' : ''} required><span><strong>${t(n)}</strong><small>${t(x)}</small></span></label>`).join('')}</fieldset>
      <div id="extra-datos" class="espacio-arriba" ${p.datos === 'identificables' ? '' : 'hidden'}><label class="en-linea"><input type="checkbox" name="externos" ${p.externos ? 'checked' : ''}>${t('Permitir modelos de IA por internet aunque haya datos identificables')}</label><p class="tenue pequeno">${t('Déjalo sin marcar salvo que tu comité de ética y el consentimiento de los participantes lo contemplen. Los nombres y las voces son datos personales, y algunos (salud, religión, ideología) tienen protección especial.')}</p></div>
      <label class="en-linea espacio-arriba"><input type="checkbox" name="guardar_textos" ${d.guarda_textos ? 'checked' : ''}>${t('Guardar en el registro lo que la IA recibió y respondió, palabra por palabra')}</label>
      <div class="barra espacio-arriba"><button class="btn primario">${t('Guardar')}</button>${p.declarado ? `<span class="tenue pequeno">${t('Datos declarados el {d}.', { d: dia(p.declarado) })}</span>` : ''}</div></form>
    <div class="rejilla tres espacio-arriba">${resumenIa(d)}</div>`;
  pintarPaises();
  $('#pais').addEventListener('change', (e) => { if (e.target.value && !paises.includes(e.target.value)) paises.push(e.target.value); e.target.value = ''; pintarPaises(); });
  $$('[name=datos]').forEach((r) => r.addEventListener('change', () => { const si = r.value === 'identificables'; $('#extra-datos').hidden = !si; $('#form-proyecto').guardar_textos.checked = !si; }));
  $('#form-proyecto').addEventListener('submit', async (e) => { e.preventDefault(); try { await guardar(e.target); } catch (err) { avisar(err.message, 'error'); } });
}
const pintarPaises = () => { $('#paises').innerHTML = paises.map((k) => `<span class="chip">${esc(pais(k))}<button type="button" data-accion="pais-quitar" data-k="${k}" aria-label="${t('Quitar')} ${esc(pais(k))}">×</button></span>`).join('') || `<span class="tenue pequeno">${t('Puede ser más de uno.')}</span>`; };

function resumenIa({ ia, llamadas: l, auditoria: a }) {
  const caja = (icono, titulo, cuerpo, href, boton) => `<section class="panel resumen-caja"><h3>${ico(icono)}${titulo}</h3><p class="tenue pequeno">${cuerpo}</p><a class="btn mini" href="${href}">${boton}</a></section>`;
  return caja(ia.externo ? 'mundo' : 'chispa', esc(ia.modelo || t('Sin modelo elegido')), ia.externo ? t('Responde {n}: el texto sale de tu equipo.', { n: esc(ia.nombre) }) : t('Responde en este equipo: el texto no sale de él.'), '#ajustes/modelos', t('Cambiar de modelo'))
    + caja('reloj', tn(l.total, 'consulta a la IA', 'consultas a la IA'), l.externas ? t('{n} salieron de este equipo.', { n: entero(l.externas) }) : t('Ninguna salió de este equipo.'), '#proyecto/ia', t('Ver el registro'))
    + caja(a.rota_en ? 'alerta' : 'escudo', tn(a.total, 'acción anotada', 'acciones anotadas'), !a.total ? t('Aún no hay nada anotado') : a.rota_en ? t('La cadena no cuadra desde la anotación {n}.', { n: a.rota_en }) : t('La cadena está entera: nadie ha cambiado el archivo.'), '#proyecto/auditoria', t('Ver el archivo'));
}

async function guardar(f) {
  const r = await api('/api/proyecto', { metodo: 'PUT', datos: { nombre: f.nombre.value, pregunta: f.pregunta.value, tipo: f.tipo.value, enfoque: f.enfoque.value, paises, datos: f.datos.value, externos: f.externos.checked, guardar_textos: f.guardar_textos.checked } });
  document.dispatchEvent(new CustomEvent('ragis:ia', { detail: r.ia }));
  avisar(t('Guardado.'), 'ok');
  acciones.recargar();
}

// ------------------------------------------------------------------ uso de la IA
const parametros = (p) => [p.temperatura != null && `${t('temperatura')} ${num(p.temperatura, 1)}`, p.maximo && t('hasta {n} tokens', { n: entero(p.maximo) }), p.contexto && t('contexto {n}', { n: entero(p.contexto) })].filter(Boolean).join(' · ');
const fila = (x) => `<tr><td class="sin-partir">${fecha(x.fecha)}</td><td><button class="enlace" data-accion="ia-llamada" data-id="${x.id}">${esc(t(x.tarea) || t('Sin nombre'))}</button>${x.error ? `<div class="pequeno error-texto">${esc(tServidor(x.error))}</div>` : ''}</td><td>${esc(x.modelo)}${x.externo ? ` <span class="estado aviso">${t('Fuera')}</span>` : ''}</td><td class="num">${entero(x.tokens_entrada)} → ${entero(x.tokens_salida)}</td><td class="num">${num(x.segundos, 1)} s</td></tr>`;

async function usoDeIa(c) {
  const [r, { declaracion }] = await Promise.all([api('/api/ia/llamadas'), api('/api/usos-ia')]);
  const l = r.resumen;
  const texto = declaracion[IDIOMA];
  if (!l.total) { c.innerHTML = vacio('chispa', t('Aún no hay consultas anotadas'), t('Cada vez que RAGIS le pida algo a un modelo quedará aquí: qué, cuándo, a cuál, con qué parámetros, qué recibió y qué respondió.')); return; }
  c.innerHTML = `<section class="panel"><div class="panel-cabeza"><h2>${t('Declaración de uso de IA')}</h2><button class="btn mini" data-accion="copiar" data-texto="${esc(texto)}">${ico('copiar')}${t('Copiar')}</button></div><div class="texto pequeno declaracion">${esc(texto)}</div></section>
    <section class="panel espacio-arriba"><div class="panel-cabeza"><h2>${tn(l.total, 'consulta', 'consultas')}</h2><div class="fila"><a class="btn mini" href="/api/ia/llamadas/exportar?formato=csv" download>${ico('bajar')}CSV</a><a class="btn mini" href="/api/ia/llamadas/exportar?formato=json" download>${ico('bajar')}JSON</a></div></div>
      <p class="tenue pequeno">${[l.externas ? t('{n} salieron de este equipo.', { n: entero(l.externas) }) : t('Ninguna salió de este equipo.'), l.fallidas && t('{n} fallaron.', { n: entero(l.fallidas) }), t('Los textos guardados ocupan {t}.', { t: tamano(l.bytes) })].filter(Boolean).join(' ')} ${l.textos ? `<button class="enlace" data-accion="ia-borrar-textos">${t('Borrar los textos')}</button>` : ''}</p>
      <input type="search" id="ia-q" placeholder="${t('Filtrar por tarea, modelo o error')}" aria-label="${t('Filtrar')}"><div class="tabla-ancha"><table class="tabla compacta"><thead><tr><th>${t('Cuándo')}</th><th>${t('Para qué')}</th><th>${t('Modelo')}</th><th class="num">${t('Tokens')}</th><th class="num">${t('Tardó')}</th></tr></thead><tbody id="ia-filas"></tbody></table></div><div id="ia-mas"></div></section>`;
  const poner = (v, seguir) => { antes = v.length ? v[v.length - 1].id : 0; const f = $('#ia-filas'); f.innerHTML = (seguir ? f.innerHTML : '') + v.map(fila).join(''); $('#ia-mas').innerHTML = v.length === 60 ? `<button class="btn mini" data-accion="ia-mas">${t('Ver más')}</button>` : ''; };
  poner(r.llamadas);
  let reloj;
  const pide = async (seguir) => poner((await api(`/api/ia/llamadas?${new URLSearchParams({ q: $('#ia-q').value, antes: seguir ? antes : 0 })}`)).llamadas, seguir);
  acciones['ia-mas'] = () => pide(true);
  $('#ia-q').addEventListener('input', () => { clearTimeout(reloj); reloj = setTimeout(() => pide(false), 300); });
}

// ------------------------------------------------------------------ auditoría
async function auditoria(c) {
  const r = await api('/api/auditoria');
  const e = r.estado;
  if (!e.total) { c.innerHTML = vacio('escudo', t('Aún no hay nada anotado'), t('Desde ahora, cada cambio en la biblioteca, las matrices, las revisiones o tu investigación queda aquí con su fecha.')); return; }
  c.innerHTML = `<section class="panel"><div class="panel-cabeza"><h2>${tn(e.total, 'acción anotada', 'acciones anotadas')}</h2><a class="btn mini" href="/api/auditoria/exportar" download>${ico('bajar')}CSV</a></div>
    ${e.rota_en ? aviso(t('La cadena no cuadra desde la anotación {n}: el archivo se cambió fuera de RAGIS.', { n: e.rota_en }), 'error') : `<p class="tenue pequeno">${t('Cada anotación lleva la huella de la anterior, así que un cambio se nota. Sello de hoy:')} <code title="${esc(e.sello)}">${esc(e.sello.slice(0, 16))}…</code> <button class="btn mini" data-accion="copiar" data-texto="${esc(e.sello)}">${ico('copiar')}${t('Copiar el sello')}</button></p>`}
    <input type="search" id="aud-q" placeholder="${t('Filtrar por acción o contenido')}" aria-label="${t('Filtrar')}"><ul class="lista" id="aud-filas"></ul><div id="aud-mas"></div></section>`;
  const poner = (v, seguir) => { antes = v.length ? v[v.length - 1].id : 0; const f = $('#aud-filas'); f.innerHTML = (seguir ? f.innerHTML : '') + v.map((x) => `<li><details><summary><span class="tenue pequeno">${x.id} · ${fecha(x.fecha)}${x.persona ? ` · ${esc(x.persona)}` : ''}</span> ${esc(t(x.accion))}</summary><div class="pequeno"><code>${esc(x.ruta)}</code>${x.detalle ? `<pre class="detalle-auditoria">${esc(x.detalle)}</pre>` : ''}<div class="tenue muy-pequeno">sha256 ${esc(x.huella)}</div></div></details></li>`).join(''); $('#aud-mas').innerHTML = v.length === 80 ? `<button class="btn mini" data-accion="aud-mas">${t('Ver más')}</button>` : ''; };
  poner(r.anotaciones);
  let reloj;
  const pide = async (seguir) => poner((await api(`/api/auditoria?${new URLSearchParams({ q: $('#aud-q').value, antes: seguir ? antes : 0 })}`)).anotaciones, seguir);
  acciones['aud-mas'] = () => pide(true);
  $('#aud-q').addEventListener('input', () => { clearTimeout(reloj); reloj = setTimeout(() => pide(false), 300); });
}

Object.assign(acciones, {
  'pais-quitar': (b) => { paises = paises.filter((k) => k !== b.dataset.k); pintarPaises(); },
  'ia-llamada': async (b) => {
    const x = await api(`/api/ia/llamadas/${b.dataset.id}`);
    const bloque = (titulo, k) => `<h3>${titulo}</h3>${x[k] != null ? `<pre class="detalle-auditoria">${esc(x[k])}</pre>` : `<p class="tenue pequeno">${x[`huella_${k}`] ? t('El texto no se guardó; su huella es {h}.', { h: `<code>${esc(x[`huella_${k}`])}</code>` }) : t('Vacío.')}</p>`}`;
    abrir(`<div class="cuerpo"><h2>${esc(t(x.tarea) || t('Sin nombre'))}</h2><table class="tabla compacta ficha"><tbody>${[[t('Cuándo'), fecha(x.fecha)], [t('Modelo'), `${esc(x.modelo)} <span class="tenue">${esc(x.version)}</span>`], [t('Dónde'), x.externo ? `${esc(t(x.proveedor))} · ${t('fuera de este equipo')}` : `${esc(t(x.proveedor))} · ${t('en este equipo')}`], [t('Parámetros'), esc(parametros(x.parametros))], [t('Tokens'), `${entero(x.tokens_entrada)} → ${entero(x.tokens_salida)} · ${num(x.segundos, 1)} s`]].map(([a, z]) => `<tr><th scope="row">${a}</th><td>${z}</td></tr>`).join('')}</tbody></table>
      ${x.error ? aviso(esc(tServidor(x.error)), 'error') : ''}${bloque(t('Instrucciones'), 'sistema')}${bloque(t('Lo que recibió'), 'entrada')}${bloque(t('Lo que respondió'), 'salida')}</div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`, null, 'amplio');
  },
  'ia-borrar-textos': async () => {
    if (!(await confirmar(t('¿Borrar los textos del registro?'), t('Borrar los textos'), t('Se borra lo que los modelos recibieron y respondieron. Queda constancia de qué se pidió, cuándo y a quién, y la huella de cada texto. No se puede deshacer.') + ` ${t('Sigue en las copias de seguridad ya hechas, y vuelve si recuperas una.')}`))) return;
    await api('/api/ia/textos', { metodo: 'DELETE' });
    acciones.recargar();
  },
});
