// RAGIS · Segunda persona en una revisión: criba sin ver lo que decidió la primera, y aquí se ve en qué coinciden (kappa) y
// se resuelve lo que no. Lo que dijo cada una se conserva.
import { $, api, autoria, avisar, aviso, copiar, decir, enlaceDoi, entero, esc, externo, ico, menu, num, pct, PROYECTO, t, tn, vacio, tramo } from '../js/base.js';
import { puedo, yo } from '../js/compartido.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';
import { alTitulo } from '../js/teclado.js';
import { resumenDe } from './registros.js';

const s = { rev: null, quien: '', fase: 'ta', gente: [], a: null, lista: [], i: 0, mias: [], cribando: false, alCambiar: null, como: '', arbitro: '' };
const FASES = { ta: 'Título y resumen', ft: 'Texto completo' };
const q = (x = {}) => new URLSearchParams({ revisor: s.quien, fase: s.fase, ...x });

/** Desde el aviso de la revisión: a cribar con la cuenta propia lo que ya decidió otra persona. */
export const segundaMia = (fase) => Object.assign(s, { rev: null, quien: yo.persona.nombre, fase, mias: [], cribando: true });

export default async function acuerdo(c, revision, alCambiar) {
  if (s.rev && s.rev.id !== revision.id) Object.assign(s, { quien: '', fase: 'ta', i: 0, mias: [], cribando: false, como: '', arbitro: '' });
  Object.assign(s, { rev: revision, alCambiar });
  s.gente = (await api(`/api/revisiones/${s.rev.id}/revisores`)).revisores;
  if (!s.cribando && !s.gente.some((x) => x.nombre === s.quien)) s.quien = (s.gente.find((x) => PROYECTO && x.nombre === yo.persona.nombre) || s.gente[0])?.nombre || '';
  if (s.cribando) { await empezar(); return; }
  if (!s.quien) {
    c.innerHTML = vacio('revision', t('Una segunda persona aún no ha cribado'), t('Dos personas que deciden por separado cometen menos errores, y PRISMA pide decir cuántas cribaron. Puede hacerlo aquí, sin ver tus decisiones, o en su propio programa y traer su archivo.'), otras('btn primario', 'btn'));
    return;
  }
  s.a = await api(`/api/revisiones/${s.rev.id}/acuerdo?${q()}`);
  pintar(c);
}
const otras = (uno, dos) => `<button class="${uno}" data-accion="seg-empezar">${ico('mas')}${t('Cribar aquí')}</button> <label class="${dos}">${ico('subir')}${t('Traer su archivo')}<input type="file" data-seg-archivo accept=".csv,.ris,.txt" hidden></label>`;

const POCOS = 20;
/** La que orienta Cochrane; otros autores ponen los cortes en otro sitio. */
export const ESCALA_KAPPA = '(Según la kappa, con la orientación de Cochrane: pobre por debajo de 0,40, regular hasta 0,59, bueno desde 0,60 y excelente desde 0,75.)';
const LECTURAS = {
  pocos: 'Aún son pocos registros decididos por las dos personas para fiarse de la kappa: con 20 o más empieza a decir algo.',
  sin_variacion: 'Aún no se puede calcular: hacen falta decisiones de los dos tipos.',
  pobre: 'Acuerdo pobre: conviene aclarar los criterios y volver a cribar una muestra antes de seguir.',
  regular: 'Acuerdo regular: conviene hablar de los criterios que más dudas dan.',
  bueno: 'Buen acuerdo.',
  excelente: 'Acuerdo excelente.',
};
/** Cuando casi todo es de un solo tipo, la kappa engaña: se explica y se mira lo escaso. */
const lectura = (a) => (a.lectura !== 'desigual' ? `${t(LECTURAS[a.lectura])}${/^(pobre|regular|bueno|excelente)$/.test(a.lectura) ? ` ${t(ESCALA_KAPPA)}` : ''}` : `${t('Las dos personas coinciden en casi todo, pero casi todo es de un solo tipo, y entonces la kappa baja mucho con muy pocos desacuerdos: no dice que el acuerdo sea pobre.')} ${t(a.escaso.cual === 'incluir' ? 'Mira lo que se incluye: de {n}, coinciden en {b}.' : 'Mira lo que se excluye: de {n}, coinciden en {b}.', { n: tn(a.escaso.alguna, 'registro', 'registros'), b: entero(a.escaso.ambas) })}`);
/** Dos decimales, sin «−0,00». */
export const dos = (x) => num(Math.round(x * 100) / 100 || 0);

/** Con cuentas, cada cual criba con la suya: se sigue con lo propio o se empieza. En el modo personal, quien esté delante. */
function cribarAqui(quedan) {
  const mia = !PROYECTO || s.quien === yo.persona.nombre;
  if (mia) return quedan ? `<button class="btn primario" data-accion="seg-seguir">${t('Seguir cribando ({n})', { n: entero(quedan) })}</button>` : '';
  return s.gente.some((x) => x.nombre === yo.persona.nombre) ? '' : `<button class="btn primario" data-accion="seg-empezar">${ico('mas')}${t('Cribar con mi cuenta')}</button>`;
}

function pintar(c = $('#rev-cuerpo')) {
  const { a } = s;
  const [ambos, sola1, sola2, ninguna] = a.tabla;
  const por = a.ambas ? num((a.iguales / a.ambas) * 100, 0) : '—';
  c.innerHTML = `<div class="barra"><label class="en-linea">${t('Segunda persona')} <select id="seg-quien">${s.gente.map((x) => `<option ${x.nombre === s.quien ? 'selected' : ''}>${esc(x.nombre)}</option>`).join('')}</select></label>
      <label class="en-linea">${t('Fase')} <select id="seg-fase">${Object.entries(FASES).map(([k, n]) => `<option value="${k}" ${k === s.fase ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label><span class="crece"></span>
      ${cribarAqui(a.por_cribar)}
      ${menu(`${ico('mas')}${t('Otra persona')}`, `${PROYECTO ? '' : `<button class="opcion" data-accion="seg-empezar">${ico('mas')}<span>${t('Cribar aquí')}</span></button>`}<label class="opcion">${ico('subir')}<span>${t('Traer su archivo')}<small>${t('El que exporta ASReview o Rayyan')}</small></span><input type="file" data-seg-archivo accept=".csv,.ris,.txt" hidden></label><hr>${!PROYECTO || s.quien === yo.persona.nombre || puedo('ajustes') ? `<button class="opcion peligro" data-accion="seg-quitar">${ico('borrar')}<span>${t('Quitar a {n}', { n: esc(s.quien) })}</span></button>` : ''}`, 'btn', 'derecha')}</div>
    <div class="cifras-meta"><div class="panel"><span class="tenue pequeno">${t('Kappa de Cohen')}</span><strong>κ = ${a.kappa === null ? '—' : dos(a.kappa)}</strong><span>${a.li === null || a.ambas < POCOS ? '' : `${t('IC 95 %')} ${tramo(dos(a.li), dos(a.ls))}`}</span>${a.lectura === 'desigual' ? `<span class="tenue pequeno">${t('Ajustada por la prevalencia (PABAK): {x}', { x: dos(a.pabak) })}</span>` : ''}</div>
      <div class="panel"><span class="tenue pequeno">${t('Coinciden')}</span><strong>${pct(por)}</strong><span>${t('{a} de {b} registros', { a: entero(a.iguales), b: entero(a.ambas) })}</span></div>
      <div class="panel"><span class="tenue pequeno">${t('Desacuerdos')}</span><strong>${entero(a.desacuerdos.length)}</strong><span>${a.desacuerdos.length ? (a.sin_resolver ? t('{n} sin resolver', { n: a.sin_resolver }) : t('todos resueltos')) : ''}</span></div></div>
    <div class="panel espacio-arriba"><p class="sin-margen">${esc(lectura(a))}</p><details class="espacio-arriba"><summary>${t('Tabla de decisiones')}</summary><table class="tabla compacta tabla-dos"><thead><tr><th><span class="oculto-visual">${t('Decisión')}</span></th><th class="cifra">${t('{n} incluye', { n: esc(s.quien) })}</th><th class="cifra">${t('{n} excluye', { n: esc(s.quien) })}</th></tr></thead><tbody><tr><th scope="row">${t('La primera persona incluye')}</th><td class="cifra">${entero(ambos)}</td><td class="cifra">${entero(sola1)}</td></tr><tr><th scope="row">${t('La primera persona excluye')}</th><td class="cifra">${entero(sola2)}</td><td class="cifra">${entero(ninguna)}</td></tr></tbody></table></details>
      ${a.ambas && !a.sin_resolver && a.kappa !== null ? `<div class="espacio-arriba"><p class="tenue pequeno">${t('Para el método:')}</p><blockquote class="frase-fuente" id="seg-frase">${esc(frase())}</blockquote><button class="btn mini" data-accion="seg-copiar">${ico('copiar')}${t('Copiar')}</button></div>` : ''}</div>
    ${PROYECTO && !a.ambas && a.por_cribar && s.quien === yo.persona.nombre ? aviso(t('El acuerdo aparece cuando termines: hasta entonces no se enseña lo que decidió la otra persona.'), 'info') : ''}
    ${a.falta_la_primera ? aviso(t('{n} aún no los ha decidido la primera persona.', { n: tn(a.falta_la_primera, 'registro', 'registros') }), 'info') : ''}
    ${a.resueltos.no_consta ? aviso(t('No consta quién resolvió {n}. Para decirlo en el método, pulsa «Deshacer» y acuérdalo otra vez.', { n: tn(a.resueltos.no_consta, 'desacuerdo', 'desacuerdos') }), 'info') : ''}
    ${s.como && a.sin_resolver ? `<p class="pequeno espacio-arriba">${t('Los resuelve')}: <strong>${t(MODOS[s.como])}${s.arbitro ? ` (${esc(s.arbitro)})` : ''}</strong> <button class="btn mini fantasma" data-accion="seg-como">${t('Cambiar')}</button></p>` : ''}
    ${a.desacuerdos.map(desacuerdo).join('')}`;
  $('#seg-quien').addEventListener('change', (e) => { Object.assign(s, { quien: e.target.value, como: '', arbitro: '' }); acuerdo(c, s.rev, s.alCambiar); });
  $('#seg-fase').addEventListener('change', (e) => { s.fase = e.target.value; acuerdo(c, s.rev, s.alCambiar); });
}
/** Quién resolvió los desacuerdos, tal como se anotó en cada uno: solo se dice «por consenso» si lo fue. */
export const MODOS = { consenso: 'Las dos personas, por consenso', tercera: 'Una tercera persona', una: 'Una de las dos personas' };
export function como(a) {
  const n = Object.entries(a.resueltos).filter(([, x]) => x);
  if (!n.length) return t('No hubo desacuerdos.');
  if (n.length === 1) return t({ consenso: 'Los desacuerdos se resolvieron por consenso.', tercera: 'Los desacuerdos los resolvió una tercera persona.', una: 'Los desacuerdos los resolvió una de las dos personas.', no_consta: 'Los desacuerdos se resolvieron después de compararlos.' }[n[0][0]]);
  const de = { consenso: 'por consenso, {n}', tercera: 'por una tercera persona, {n}', una: 'por una de las dos, {n}', no_consta: 'sin anotar por quién, {n}' };
  return t('Los desacuerdos se resolvieron así: {x}.', { x: n.map(([k, x]) => t(de[k], { n: entero(x) })).join('; ') });
}
const frase = () => {
  const { a } = s;
  const v = { n: entero(a.ambas), fase: t(FASES[s.fase]).toLowerCase(), p: num((a.iguales / a.ambas) * 100, 0), k: dos(a.kappa), a: dos(a.li), b: dos(a.ls), x: dos(a.pabak) };
  const acuerdo = a.li === null ? t('Dos personas cribaron de forma independiente {n} registros por {fase} y coincidieron en el {p} % (κ = {k}).', v)
    : a.lectura === 'desigual' ? t('Dos personas cribaron de forma independiente {n} registros por {fase} y coincidieron en el {p} % (κ = {k}, IC 95 % [{a}; {b}]; ajustada por la prevalencia, {x}).', v)
      : t('Dos personas cribaron de forma independiente {n} registros por {fase} y coincidieron en el {p} % (κ = {k}, IC 95 % [{a}; {b}]).', v);
  return `${acuerdo} ${como(a)}`;
};
/** Se pregunta una vez y vale para los siguientes, hasta que se cambie. */
export async function quienResuelve(e = s) {
  const r = await pedir(t('¿Quién resuelve los desacuerdos?'), [{ nombre: 'como', etiqueta: t('Los resuelve'), tipo: 'lista', ancho: true, valor: e.como, opciones: Object.entries(MODOS).map(([k, x]) => [k, t(x)]) },
    ...(PROYECTO ? [] : [{ nombre: 'arbitro', etiqueta: t('Si es una sola persona, su nombre o sus iniciales'), valor: e.arbitro, extra: 'maxlength="80"' }])], t('Continuar'), { descripcion: t('Queda anotado en cada desacuerdo y sale en la frase para el método.') });
  if (r) Object.assign(e, { como: r.como, arbitro: r.como === 'consenso' ? '' : r.arbitro || '' });
  return r;
}
export const FIN = { consenso: 'Se acordó por consenso:', tercera: 'Lo decidió una tercera persona:', una: 'Lo decidió una de las dos personas:', '': 'Quedó en:' };
const DICE = { incluir: ['ok', 'incluye'], excluir: ['error', 'excluye'] };
const dijo = (quien, d, razon) => `<span class="pequeno">${esc(quien)}: <span class="estado ${DICE[d][0]}">${t(DICE[d][1])}</span>${razon ? ` <span class="tenue">${esc(razon)}</span>` : ''}</span>`;
function desacuerdo(d) {
  return `<article class="resultado ${d.pactado ? 'decidido' : ''}" data-reg="${d.id}"><h3>${esc(d.titulo)}</h3><div class="meta">${esc(autoria(d))}${d.doi ? ` · ${externo(enlaceDoi(d.doi), 'DOI')}` : ''}</div>
    ${d.resumen && !d.pactado ? `<details><summary>${t('Resumen')}</summary><p class="texto">${esc(d.resumen)}</p></details>` : ''}<div class="fila">${dijo(t('Primera persona'), d.primera, d.razon_primera)}${dijo(s.quien, d.segunda, d.razon_segunda)}</div>
    <div class="pie-resultado">${d.pactado ? `<span class="pequeno">${t(FIN[d.como])} <strong>${t(d.pactado === 'incluir' ? 'Incluir' : 'Excluir')}</strong>${d.quien ? ` · ${esc(d.quien)}` : ''}${d.razon_pactado ? ` <span class="tenue">${esc(d.razon_pactado)}</span>` : ''}</span><button class="btn mini fantasma" data-accion="seg-pactar" data-d="">${t('Deshacer')}</button>` : `<button class="btn mini" data-accion="seg-pactar" data-d="incluir">${ico('ok')}${t('Acordar: incluir')}</button><button class="btn mini" data-accion="seg-pactar" data-d="excluir">${ico('cerrar')}${t('Acordar: excluir')}</button>`}</div></article>`;
}

// ------------------------------------------------------------------ cribar como segunda persona
async function empezar() {
  s.cribando = true;
  s.lista = (await api(`/api/revisiones/${s.rev.id}/segundo?${q()}`)).registros;
  s.i = 0;
  uno();
}
const criterios = (x, titulo) => { const v = x.split('\n').map((y) => y.trim()).filter(Boolean); return v.length ? `<strong>${titulo}</strong><ul class="interpretacion">${v.map((y) => `<li>${esc(y)}</li>`).join('')}</ul>` : ''; };
function uno() {
  const c = $('#rev-cuerpo');
  const r = s.lista[s.i];
  const salir = `<button class="btn" data-accion="seg-terminar">${t('Ver el acuerdo')}</button>`;
  if (!r) { c.innerHTML = vacio('ok', t('Cribado terminado'), t('{n} ya decidió todos los registros de esta fase.', { n: esc(s.quien) }), salir.replace('class="btn"', 'class="btn primario"')); return; }
  c.innerHTML = `<div class="barra"><span>${t('Criba {n}, sin ver lo que decidió la primera persona.', { n: `<strong>${esc(s.quien)}</strong>` })}</span><span class="crece"></span>${salir}</div><div class="lado lado-derecho"><article class="panel registro"><p class="tenue pequeno">${t('Quedan {n}', { n: entero(s.lista.length) })} · ${t(FASES[s.fase])}</p><h2>${esc(r.titulo)}</h2><p class="tenue">${esc(autoria(r))}${r.revista ? ` · <em>${esc(r.revista)}</em>` : ''}${r.doi ? ` · ${externo(enlaceDoi(r.doi), 'DOI')}` : ''}</p>
      ${resumenDe(r)}
      <div class="barra decidir"><button class="btn primario grande" data-accion="seg-si" aria-keyshortcuts="i">${ico('ok')}${t('Incluir')} <kbd aria-hidden="true">i</kbd></button><button class="btn grande" data-accion="seg-no" aria-keyshortcuts="e">${ico('cerrar')}${t('Excluir')} <kbd aria-hidden="true">e</kbd></button><button class="btn fantasma" data-accion="seg-luego" aria-keyshortcuts="l">${t('Más tarde')} <kbd aria-hidden="true">l</kbd></button><span class="crece"></span>${s.mias.length ? `<button class="btn fantasma" data-accion="seg-atras" aria-keyshortcuts="z">${ico('atras')}${t('Deshacer')} <kbd aria-hidden="true">z</kbd></button>` : ''}</div></article>
    <aside class="panel plano pequeno"><h3>${t('Criterios')}</h3>${criterios(s.rev.incluir, t('Incluir'))}${criterios(s.rev.excluir, t('Excluir'))}</aside></div>`;
}
async function razonDe() {
  const r = await pedir(t('¿Por qué se excluye?'), [{ nombre: 'razon', etiqueta: t('Razón (PRISMA la pide)'), requerido: true }], t('Excluir'));
  return r?.razon;
}
async function decidir(decision) {
  const r = s.lista[s.i];
  if (!r) return;
  let razon = '';
  if (s.fase === 'ft' && decision === 'excluir') { razon = await razonDe(); if (!razon) return; }
  await api(`/api/registros/${r.id}/segundo`, { metodo: 'PUT', datos: { revisor: s.quien, fase: s.fase, decision, razon } });
  s.mias.push(r);
  s.lista.splice(s.i, 1);
  if (s.i >= s.lista.length) s.i = 0;
  uno();
  alSiguiente();
}
/** Después de decidir se empieza por el título del registro nuevo, que es lo que hay que leer; al acabar, por lo que toca hacer. */
export function alSiguiente() {
  const c = $('#rev-cuerpo');
  if (!c) return;
  if ($('.registro', c)) { alTitulo($('.registro', c)); return; }
  decir(t('Cribado terminado'));
  $('button', c)?.focus();
}
const volver = () => { s.cribando = false; s.mias = []; return acuerdo($('#rev-cuerpo'), s.rev, s.alCambiar); };
const quienEs = async (descripcion) => (await pedir(t('Segunda persona'), [{ nombre: 'nombre', etiqueta: t('Su nombre o sus iniciales'), valor: PROYECTO ? yo.persona.nombre : '', requerido: true }], t('Continuar'), { descripcion }))?.nombre;

document.addEventListener('change', async (e) => {
  const archivo = e.target.matches('[data-seg-archivo]') && e.target.files[0];
  if (!archivo) return;
  const quien = await quienEs(esc(archivo.name));
  e.target.value = '';
  if (!quien) return;
  const f = new FormData();
  f.append('archivo', archivo);
  try {
    const r = await api(`/api/revisiones/${s.rev.id}/segundo?${new URLSearchParams({ revisor: quien })}`, { formulario: f });
    avisar([t('{n} incluidos', { n: r.incluidos }), t('{n} excluidos', { n: r.excluidos }), r.ya_comparados && t('{n} ya se habían comparado y no cambian', { n: r.ya_comparados }), r.sin_pareja.length && t('{n} no están en esta revisión', { n: r.sin_pareja.length })].filter(Boolean).join(' · '), 'ok');
    Object.assign(s, { quien, fase: 'ta' });
    await volver();
  } catch (err) { avisar(err.message, 'error'); }
});

Object.assign(acciones, {
  'seg-empezar': async () => { const n = PROYECTO ? yo.persona.nombre : await quienEs(t('Criba en este mismo ordenador. No verá lo que has decidido tú.')); if (n) { Object.assign(s, { quien: n, mias: [] }); await empezar(); } },
  'seg-seguir': empezar,
  'seg-terminar': volver,
  'seg-si': () => decidir('incluir'), 'seg-no': () => decidir('excluir'),
  'seg-luego': () => { s.i = (s.i + 1) % Math.max(1, s.lista.length); uno(); alSiguiente(); },
  'seg-atras': async () => { const r = s.mias.pop(); if (!r) return; await api(`/api/registros/${r.id}/segundo`, { metodo: 'PUT', datos: { revisor: s.quien, fase: s.fase, decision: '' } }); s.lista.splice(s.i, 0, r); uno(); alSiguiente(); },
  'seg-pactar': async (b) => {
    const decision = b.dataset.d;
    if (decision && !s.como && !(await quienResuelve())) return;
    let razon = '';
    if (s.fase === 'ft' && decision === 'excluir') { razon = await razonDe(); if (!razon) return; }
    await api(`/api/registros/${b.closest('[data-reg]').dataset.reg}/pactado`, { metodo: 'PUT', datos: { fase: s.fase, decision, razon, como: decision && s.como, quien: decision && s.arbitro } });
    await s.alCambiar();
    s.a = await api(`/api/revisiones/${s.rev.id}/acuerdo?${q()}`);
    pintar();
  },
  'seg-como': async () => { if (await quienResuelve()) pintar(); },
  'seg-copiar': () => copiar(frase()),
  'seg-quitar': async () => { if (!(await confirmar(t('¿Quitar las decisiones de {n}?', { n: s.quien }), t('Quitar'), t('Lo que ya se acordó se queda.')))) return; await api(`/api/revisiones/${s.rev.id}/revisores?${q()}`, { metodo: 'DELETE' }); s.quien = ''; await volver(); },
});
