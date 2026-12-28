// RAGIS · Certeza de la evidencia de cada resultado (GRADE) y la tabla de resumen que se publica. RAGIS enseña las cifras que hay
// que mirar en cada factor; cuánto baja o sube cada uno lo decide la persona, y tiene que decir por qué.
import { $, api, avisar, aviso, enDocumento, entero, esc, ico, IDIOMA, menu, t, tServidor, vacio, irHasta } from '../js/base.js';
import { acciones, confirmar } from '../js/dialogos.js';

// c: el resultado que se está valorando (sin id si es nuevo)
const s = { r: null, d: null, c: null, pistas: {}, absoluto: null };
const SIGNOS = [1, 2, 3, 4];

export default async function certeza(c, revision) {
  Object.assign(s, { r: revision, c: null });
  await cargar();
  pintar(c);
}
const cargar = async () => { s.d = await api(`/api/revisiones/${s.r.id}/certeza`); };
const salida = (f) => `/api/revisiones/${s.r.id}/certeza/exportar?formato=${f}&idioma=${IDIOMA}`;
const nivel = (n) => { const x = s.d.niveles[n - 1]; return `<span class="grade n${n}" title="${esc(t(x.quiere))}"><span aria-hidden="true">${SIGNOS.map((i) => (i <= n ? '⊕' : '◯')).join('')}</span> ${t(x.nombre)}</span>`; };

function pintar(c = $('#rev-cuerpo')) {
  const v = s.d.resultados;
  const nuevo = `<button class="btn primario" data-accion="cer-nuevo">${ico('mas')}${t('Valorar un resultado')}</button>`;
  c.innerHTML = v.length || s.c ? `<div class="barra"><p class="tenue pequeno sin-margen">${t('Una fila por cada resultado importante de tu revisión.')}</p><span class="crece"></span>${s.c ? '' : nuevo}
      ${v.length ? menu(`${ico('bajar')}${t('Descargar')}`, `${enDocumento(salida, 'tesis')}<a class="opcion" href="${salida('csv')}" download>${ico('bajar')}<span>${t('Los juicios')}<small>CSV</small></span></a>`, 'btn', 'derecha') : ''}</div>
    ${v.length ? `<div class="tabla-caja"><table class="tabla certezas"><thead><tr><th scope="col">${t('Resultado')}</th><th scope="col">${t('Estudios')}</th><th scope="col">${t('Participantes')}</th><th scope="col">${t('Efecto')}</th><th scope="col">${t('Certeza')}</th><th scope="col">${t('Por qué')}</th></tr></thead><tbody>${v.map(fila).join('')}</tbody></table></div>` : ''}
    <div id="cer-form"></div>`
    : vacio('escudo', t('¿Cuánto te puedes fiar de cada resultado?'), t('GRADE lo resume en cuatro niveles, de alta a muy baja, y PRISMA pide decirlo. Aquí valoras cada resultado con las cifras de tu revisión delante, y sale la tabla que se publica.'), nuevo);
  if (s.c) formulario();
}
const cambia = (n) => (n > 0 ? `+${n}` : `−${Math.abs(n)}`);
// en inglés, los decimales con punto, como en el Word que se guarda
const conPunto = (x) => (IDIOMA === 'en' ? x.replace(/(\d),(\d{1,2})\b/g, '$1.$2') : x);
const sinTocar = (x) => Object.values(x.ajustes).every((a) => !a.nivel);
const nombres = (ids) => s.d.factores.filter((f) => ids.includes(f.id)).map((f) => t(f.nombre).toLowerCase()).join(', ');
/** El nivel, si ya se ha dicho algo de los cinco factores que pueden bajarla. */
const comoVa = (n, faltan, x) => (!faltan.length ? nivel(n) : sinTocar(x) ? `<span class="tenue">${t('Sin valorar')}</span>` : `${nivel(n)} <span class="tenue">${t('sin terminar')}</span>`);
const falta = (faltan) => (faltan.length ? `<span class="tenue pequeno">${t('Falta decidir: {x}.', { x: esc(nombres(faltan)) })}</span>` : '');
const fila = (x) => `<tr><th scope="row"><button class="enlace" data-accion="cer-abrir" data-id="${x.id}">${esc(x.resultado)}</button></th><td class="cifra">${x.estudios === null ? '—' : entero(x.estudios)}</td><td class="cifra">${x.participantes === null ? '—' : entero(x.participantes)}</td><td>${esc(conPunto(x.efecto) || '—')}${x.absoluto[IDIOMA] ? `<p class="sin-margen pequeno">${esc(x.absoluto[IDIOMA])}</p>` : ''}</td><td>${comoVa(x.nivel, x.faltan, x)}</td>
  <td class="pequeno">${s.d.factores.filter((f) => x.ajustes[f.id]?.nivel).map((f) => `<p class="sin-margen"><b>${t(f.nombre)} ${cambia(x.ajustes[f.id].nivel)}</b> ${esc(x.ajustes[f.id].razon)}</p>`).join('') || (x.faltan.length ? '' : `<span class="tenue">${t('Nada la cambia')}</span>`)}${falta(x.faltan)}${x.avisos.map((a) => `<p class="sin-margen">${ico('alerta')} ${t(a)}</p>`).join('')}</td></tr>`;

/** Los factores que valen para ese diseño: los que suben son para estudios observacionales. */
const factores = (diseno) => s.d.factores.filter((f) => f.niveles[0] < 0 || diseno !== 'ensayos');

function formulario() {
  const { c } = s;
  $('#cer-form').innerHTML = `<form class="panel espacio-arriba" id="cer-datos"><h3>${c.id ? esc(c.resultado) : t('Un resultado nuevo')}</h3>
    <label class="ancho">${t('Qué resultado es')}<input name="resultado" required maxlength="300" value="${esc(c.resultado)}" placeholder="${t('Síntomas de depresión a los seis meses')}"></label>
    <div class="cer-campos"><label>${t('De qué clase de estudios sale')}<select name="diseno">${s.d.disenos.map((d) => `<option value="${d.id}" ${d.id === c.diseno ? 'selected' : ''}>${t(d.nombre)}</option>`).join('')}</select></label>
      <label>${t('Su metaanálisis, si lo tienes aquí')}<select name="meta"><option value="">${t('Ninguno')}</option>${s.d.metaanalisis.map((m) => `<option value="${m.id}" ${m.id === c.meta ? 'selected' : ''}>${esc(m.nombre)}</option>`).join('')}</select></label>
      <label>${t('Estudios')}<input name="estudios" type="number" min="0" value="${c.estudios ?? ''}"></label><label>${t('Participantes')}<input name="participantes" type="number" min="0" value="${c.participantes ?? ''}"></label></div>
    <label class="ancho">${t('Efecto, con su intervalo')}<input name="efecto" value="${esc(c.efecto)}" placeholder="g = 0,42 [0,18; 0,66]"></label>
    <div class="cer-campos"><label>${t('Riesgo de partida, de cada 1000 (opcional)')}<input name="basal" type="number" min="0" max="1000" step="any" value="${c.basal ?? ''}" aria-describedby="cer-absoluto"></label><label>${t('De dónde sale ese riesgo')}<input name="basal_de" maxlength="300" value="${esc(c.basal_de || '')}" placeholder="${t('Los grupos de control de los ensayos')}"></label></div>
    <p class="pequeno" id="cer-absoluto" role="status"></p>
    <div id="cer-factores"></div>
    <div id="cer-cuidado" role="status"></div><div class="barra cer-pie"><span>${t('Certeza')}: <output id="cer-nivel"></output></span><span class="crece"></span>${c.id ? `<button type="button" class="btn fantasma peligro" data-accion="cer-borrar">${ico('borrar')}${t('Quitar')}</button>` : ''}<button type="button" class="btn" data-accion="cer-cerrar">${t('Cancelar')}</button><button class="btn primario" value="ok">${ico('ok')}${t('Guardar')}</button></div></form>`;
  const f = $('#cer-datos');
  f.addEventListener('submit', guardar);
  f.addEventListener('change', async (e) => {
    leer(f);
    if (['meta', 'participantes', 'efecto', 'basal', 'basal_de'].includes(e.target.name)) await mirar(e.target.name === 'meta'); else if (e.target.name === 'diseno' || e.target.name?.startsWith('nivel-')) pintaFactores();
  });
  mirar(false);
  irHasta(f);
}

/** Con ROBINS-I, que el riesgo de sesgo no la baje también hay que explicarlo. */
const pideMotivo = (id) => id === 'sesgo' && s.c.diseno.endsWith('robins');
const sinDecidir = (v) => v.filter((f) => f.niveles[0] < 0 && !s.c.ajustes[f.id]).map((f) => f.id);

/** Las cifras que hay que mirar; si se acaba de elegir metaanálisis, su efecto y sus estudios pasan a la fila. */
async function mirar(rellenar) {
  const q = new URLSearchParams();
  if (s.c.meta) q.set('meta', s.c.meta);
  if (s.c.participantes) q.set('participantes', s.c.participantes);
  if (s.c.basal) { q.set('basal', s.c.basal); q.set('basal_de', s.c.basal_de); q.set('efecto', s.c.efecto); }
  const { pistas, propuesto, absoluto } = await api(`/api/revisiones/${s.r.id}/certeza/pistas?${q}`);
  Object.assign(s, { pistas, absoluto: absoluto[IDIOMA] });
  const f = $('#cer-datos');
  if (!f) return;
  if (rellenar && propuesto) { f.efecto.value = propuesto.efecto; f.estudios.value = propuesto.estudios; f.participantes.value = propuesto.participantes ?? f.participantes.value; leer(f); if (s.c.basal) { await mirar(false); return; } }
  $('#cer-absoluto').textContent = s.absoluto ? `${t('Efecto absoluto')}: ${s.absoluto}.` : t(s.c.basal ? 'Para calcularlo hace falta un OR, un RR o un HR con su intervalo, escrito así: RR = 0,71 [0,58; 0,87].' : 'Con el riesgo de quien no recibe la intervención sale cuántas personas de cada 1000 cambian. Vale para OR, RR y HR.');
  pintaFactores();
}

function pintaFactores() {
  const c = $('#cer-factores');
  if (!c) return;
  // los que bajan empiezan sin marcar: «no cambia» también lo decide la persona. Subirla es la excepción, y no hace falta decir que no
  const uno = (f) => { const a = s.c.ajustes[f.id] || { nivel: f.niveles[0] < 0 ? null : 0, razon: '' }; return `<fieldset class="factor"><legend>${t(f.nombre)}</legend><p class="pequeno sin-margen">${t(f.mirar)}</p>${(s.pistas[f.id] || []).map((x) => `<p class="pista pequeno">${ico('lupa-doc')}${esc(tServidor(x))}</p>`).join('')}
    <div class="fila juicios" role="radiogroup" aria-label="${t(f.nombre)}">${[0, ...f.niveles].map((n) => `<label class="btn mini"><input type="radio" name="nivel-${f.id}" value="${n}" ${n === a.nivel ? 'checked' : ''}>${n ? cambia(n) : t('No cambia')}</label>`).join('')}</div>
    ${a.nivel || (a.nivel === 0 && pideMotivo(f.id)) ? `<label class="ancho pequeno">${t('Por qué')}<input name="razon-${f.id}" ${a.nivel ? 'required' : ''} value="${esc(a.razon)}"></label>` : ''}</fieldset>`; };
  const v = factores(s.c.diseno);
  const suben = v.filter((f) => f.niveles[0] > 0);
  const con = document.activeElement?.name;
  const cual = document.activeElement?.value;
  c.innerHTML = `<h4 class="espacio-arriba">${t('Lo que puede bajarla')}</h4><div class="rejilla dos">${v.filter((f) => f.niveles[0] < 0).map(uno).join('')}</div>${suben.length ? `<h4 class="espacio-arriba">${t('Lo que puede subirla')}</h4><div class="rejilla dos">${suben.map(uno).join('')}</div>` : ''}`;
  // al repintar, el teclado sigue donde estaba
  if (con?.startsWith('nivel-')) c.querySelector(`[name="${con}"][value="${cual}"]`)?.focus();
  const base = s.d.disenos.find((d) => d.id === s.c.diseno).base;
  const total = v.reduce((n, f) => n + (s.c.ajustes[f.id]?.nivel || 0), base);
  const faltan = sinDecidir(v);
  $('#cer-nivel').innerHTML = `${comoVa(Math.min(4, Math.max(1, total)), faltan, s.c)} ${falta(faltan)}`;
  const de = (f) => s.c.ajustes[f.id]?.nivel || 0;
  const cuidado = [v.some((f) => de(f) > 0) && v.some((f) => de(f) < 0) && t('La has bajado por una razón y subido por otra. Subirla es la excepción: solo cuando ningún sesgo claro explica el efecto.'),
    s.c.diseno.endsWith('robins') && (s.c.ajustes.sesgo?.nivel || 0) > -2 && t('Con ROBINS-I se empieza en alta, pero lo habitual es bajar dos niveles por riesgo de sesgo, porque sin asignación al azar quedan la confusión y la selección. Si no los bajas, escribe por qué: sale en la nota de la tabla.')].filter(Boolean);
  $('#cer-cuidado').innerHTML = cuidado.map((x) => aviso(x)).join('');
}

function leer(f) {
  const numero = (x) => (x.value === '' ? null : Number(x.value));
  Object.assign(s.c, { resultado: f.resultado.value, diseno: f.diseno.value, efecto: f.efecto.value, basal: numero(f.basal), basal_de: f.basal_de.value, meta: numero(f.meta), estudios: numero(f.estudios), participantes: numero(f.participantes) });
  for (const x of s.d.factores) {
    const n = f[`nivel-${x.id}`]?.value;
    if (n) s.c.ajustes[x.id] = { nivel: Number(n), razon: f[`razon-${x.id}`]?.value ?? s.c.ajustes[x.id]?.razon ?? '' };
  }
}

async function guardar(ev) {
  ev.preventDefault();
  leer(ev.target);
  const valen = factores(s.c.diseno).map((f) => f.id);
  const datos = { ...s.c, ajustes: Object.fromEntries(Object.entries(s.c.ajustes).filter(([k]) => valen.includes(k)).map(([k, a]) => [k, a.nivel || pideMotivo(k) ? a : { ...a, razon: '' }])) };
  try { await api(s.c.id ? `/api/certezas/${s.c.id}` : `/api/revisiones/${s.r.id}/certeza`, { metodo: s.c.id ? 'PUT' : 'POST', datos }); } catch (e) { avisar(e.message, 'error'); return; }
  avisar(t('Guardado.'), 'ok');
  s.c = null;
  await cargar();
  pintar();
}

const abrir = (c) => { s.c = structuredClone(c); pintar(); $('#cer-datos').resultado.focus({ preventScroll: true }); };
Object.assign(acciones, {
  'cer-nuevo': () => abrir({ resultado: '', diseno: 'ensayos', estudios: null, participantes: null, efecto: '', basal: null, basal_de: '', meta: null, ajustes: {} }),
  'cer-abrir': (b) => abrir(s.d.resultados.find((x) => x.id === Number(b.dataset.id))),
  'cer-cerrar': () => { s.c = null; pintar(); },
  'cer-borrar': async () => { if (!(await confirmar(t('¿Quitar este resultado de la tabla?'), t('Quitar')))) return; await api(`/api/certezas/${s.c.id}`, { metodo: 'DELETE' }); s.c = null; await cargar(); pintar(); },
});
