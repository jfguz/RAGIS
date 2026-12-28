// RAGIS · Ajustes, Zotero: comparar las dos bibliotecas y decidir, campo por campo, qué se trae y qué se lleva.
import { $, $$, api, avisar, aviso, entero, esc, externo, fecha, ico, t, tn, tServidor } from '../js/base.js';
import { abrir, acciones, confirmar, seguir } from '../js/dialogos.js';

const CAMPOS = { titulo: 'Título', autores: 'Autores', anio: 'Año', doi: 'DOI', revista: 'Revista o editorial', volumen: 'Volumen', numero: 'Número', paginas: 'Páginas', resumen: 'Resumen', etiquetas: 'Etiquetas' };
const QUIEN = { zotero: 'Cambió en Zotero', ragis: 'Cambió en RAGIS', los_dos: 'Cambió en los dos', no_se_sabe: 'Ya eran distintos' };
let v = {};

/** Lo que se propone. Si cambió en los dos, no se propone nada: lo decide la persona. */
function propuesta(c) {
  const escribe = v.cuenta.escribe;
  if (c.campo === 'etiquetas' && c.quien !== 'zotero') return escribe ? 'los_dos' : '';
  return c.quien === 'zotero' ? 'zotero' : c.quien === 'ragis' && escribe ? 'ragis' : '';
}
const texto = (x) => (x ? `${esc(x.length > 400 ? `${x.slice(0, 400)}…` : x)}` : `<span class="tenue">${t('Vacío')}</span>`);

function distinta(d) {
  const nombre = (c) => t(CAMPOS[c]);
  const opciones = (c) => [['', t('No tocar')], ['zotero', t('Traer a RAGIS')], ...(v.cuenta.escribe ? [['ragis', t('Llevar a Zotero')], ...(c.campo === 'etiquetas' ? [['los_dos', t('Juntar las de los dos')]] : [])] : [])];
  return `<section class="panel zot-par" data-id="${d.id}"><h3>${esc(d.titulo)}</h3><p class="tenue pequeno">${esc([d.autores, d.anio].filter(Boolean).join(', '))}</p>
    <table class="tabla compacta apila"><thead><tr><th scope="col">${t('Campo')}</th><th scope="col">Zotero</th><th scope="col">RAGIS</th><th scope="col">${t('Qué hacer')}</th></tr></thead><tbody>${d.campos.map((c) => `<tr><td><strong>${nombre(c.campo)}</strong><div class="tenue muy-pequeno">${t(QUIEN[c.quien])}</div></td><td data-n="Zotero">${texto(c.zotero)}</td><td data-n="RAGIS">${texto(c.ragis)}</td>
      <td><select data-campo="${c.campo}" aria-label="${t('{c} de «{o}»', { c: nombre(c.campo), o: esc(d.titulo) })}">${opciones(c).map(([k, n]) => `<option value="${k}" ${k === propuesta(c) ? 'selected' : ''}>${n}</option>`).join('')}</select></td></tr>`).join('')}</tbody></table></section>`;
}

function sueltas(clase, titulo, explica, accion, hacer) {
  const l = v.diferencias.filter((d) => d.clase === clase);
  const total = v.cuantas[clase] || 0;
  if (!total) return '';
  return `<details class="plegable"><summary>${titulo} (${entero(total)})</summary><p class="tenue">${explica}</p>${l.length < total ? `<p class="tenue pequeno">${t('Se enseñan las {n} primeras. Aplica lo que elijas y vuelve a comparar para ver más.', { n: entero(l.length) })}</p>` : ''}
    ${hacer ? `<div class="barra"><button class="btn mini" data-accion="zot-todas" data-clase="${clase}">${t('Elegir todas')}</button><button class="btn mini" data-accion="zot-ninguna" data-clase="${clase}">${t('Ninguna')}</button></div>` : ''}
    <ul class="lista" data-clase="${clase}">${l.map((d) => { const ficha = `<span><strong>${esc(d.titulo)}</strong> <span class="tenue pequeno">${esc([d.autores, d.anio].filter(Boolean).join(', '))}</span></span>`; return `<li>${hacer ? `<label class="en-linea"><input type="checkbox" value="${d.id}" data-hacer="${accion}">${ficha}</label>` : ficha}</li>`; }).join('')}</ul></details>`;
}

function comparacion() {
  if (!v.cuenta) return '';
  const { escribe, hecha, elementos, iguales, nombre } = v.cuenta;
  const l = v.diferencias.filter((d) => d.clase === 'distinto');
  const total = v.cuantas.distinto || 0;
  const nada = !Object.keys(v.cuantas).length;
  return `<h3 class="espacio-arriba">${t('Lo que no coincide')}</h3><p class="tenue">${t('Comparado el {d} con la biblioteca de {n}: {e} en Zotero, {i} iguales en los dos.', { d: fecha(hecha), n: esc(nombre) || 'Zotero', e: tn(elementos, 'elemento', 'elementos'), i: entero(iguales) })}</p>
    ${escribe ? '' : aviso(t('Tu clave de Zotero solo deja leer: puedes traer cambios, pero no llevarlos. Para eso, crea una con «Allow write access».'), 'info')}
    ${nada ? aviso(t('Las dos bibliotecas dicen lo mismo.'), 'ok') : ''}
    ${total ? `<details class="plegable" open><summary>${t('Distintas en cada lado')} (${entero(total)})</summary><p class="tenue">${t('RAGIS propone según quién cambió desde la última vez. Si cambió en los dos, no propone nada: decides tú.')}</p>${l.length < total ? `<p class="tenue pequeno">${t('Se enseñan las {n} primeras. Aplica lo que elijas y vuelve a comparar para ver más.', { n: entero(l.length) })}</p>` : ''}${l.map(distinta).join('')}</details>` : ''}
    ${sueltas('solo_zotero', t('Solo en Zotero'), t('Trae su ficha y sus etiquetas. Para el PDF, las notas y los subrayados, usa «Desde Zotero» en Biblioteca.'), 'traer', true)}
    ${sueltas('solo_ragis', t('Solo en RAGIS'), t('Crea su ficha en Zotero, con las etiquetas. El PDF y tus notas no se mandan.'), 'llevar', escribe)}
    ${sueltas('quitado', t('Ya no están en Zotero'), t('Estaban y se quitaron allí. Aquí no se borra nada por eso: decide si las conservas solo aquí o las llevas otra vez.'), 'llevar', escribe)}
    ${nada ? '' : `<div class="hueco-barra"></div><div class="barra-seleccion" id="zot-pie" role="group" aria-label="${t('Aplicar lo elegido')}"><span id="zot-cuenta" class="crece" aria-live="polite"></span><button class="btn primario" data-accion="zot-aplicar">${t('Aplicar')}</button></div>`}`;
}

/** Lo que está elegido ahora mismo en la pantalla. */
function elegidas() {
  const pares = $$('.zot-par').map((s) => ({ id: Number(s.dataset.id), campos: Object.fromEntries($$('select', s).filter((x) => x.value).map((x) => [x.dataset.campo, x.value])) })).filter((d) => Object.keys(d.campos).length);
  return [...pares, ...$$('#aj [data-hacer]:checked').map((x) => ({ id: Number(x.value), accion: x.dataset.hacer }))];
}
function contar() {
  if (!$('#zot-pie')) return;
  const l = elegidas();
  const van = l.filter((d) => d.accion === 'llevar' || Object.values(d.campos || {}).some((x) => x !== 'zotero')).length;
  const vienen = l.filter((d) => d.accion === 'traer' || Object.values(d.campos || {}).some((x) => x !== 'ragis')).length;
  $('#zot-cuenta').textContent = l.length ? t('{a} se escribirán en Zotero y {b} en RAGIS', { a: entero(van), b: entero(vienen) }) : t('Nada elegido');
  $('[data-accion=zot-aplicar]').disabled = !l.length;
}

export default async function zotero(c, cfg) {
  v = await api('/api/zotero');
  const clave = cfg.zotero_clave;
  c.innerHTML = `<h2>Zotero</h2><p class="tenue">${t('Compara tu biblioteca de Zotero con la de RAGIS y decide, dato a dato, qué se trae y qué se lleva. No se escribe nada hasta que lo apruebas, y nunca se borra nada en ningún lado.')}</p>
    <details class="plegable" ${clave.configurada ? '' : 'open'}><summary>${t('Tu clave de Zotero')}${clave.configurada ? ` · ${t('Puesta ({f})', { f: esc(clave.final) })}` : ''}</summary>
      <ol class="pasos-cortos"><li>${t('Entra en tu cuenta de Zotero y crea una clave:')} ${externo('https://www.zotero.org/settings/keys/new', 'zotero.org/settings/keys/new')}</li><li>${t('Marca «Allow library access». Si también quieres llevar cambios a Zotero, marca «Allow write access».')}</li><li>${t('Copia la clave y pégala aquí.')}</li></ol>
      <form id="zot-clave"><div class="barra"><label class="crece">${t('Clave')}<input name="clave" type="password" autocomplete="off" required placeholder="${clave.configurada ? t('Puesta ({f})', { f: esc(clave.final) }) : t('Sin clave')}"></label><button class="btn ${clave.configurada ? '' : 'primario'}">${t('Guardar')}</button>${clave.configurada ? `<button type="button" class="btn" data-accion="zot-quitar">${t('Quitar')}</button>` : ''}</div></form>
      <p class="tenue pequeno">${t('Al comparar, RAGIS pide tu biblioteca a zotero.org. Al aplicar, envía solo lo que apruebas. Los datos de tus participantes ni se comparan ni salen.')}</p></details>
    ${clave.configurada ? `<div class="barra espacio-arriba"><button class="btn ${v.cuenta ? '' : 'primario'}" data-accion="zot-comparar">${ico('capas')}${v.cuenta ? t('Volver a comparar') : t('Comparar ahora')}</button></div><p id="zot-avance" class="tenue" role="status"></p>${comparacion()}` : ''}`;
  $('#zot-clave').addEventListener('submit', async (e) => { e.preventDefault(); try { await api('/api/ajustes', { metodo: 'PUT', datos: { zotero_clave: e.target.clave.value.trim() } }); avisar(t('Clave guardada.'), 'ok'); acciones.recargar(); } catch (err) { avisar(err.message, 'error'); } });
  c.addEventListener('change', contar);
  contar();
}

/** Espera a una tarea sin salir de la pantalla. */
function esperar(id, alAcabar) {
  const dice = (x) => { const p = $('#zot-avance'); if (p) p.textContent = tServidor(x.mensaje || ''); };
  seguir(id, (x) => { dice(x); alAcabar(x); }, dice);
}
const marcar = (b, si) => { $$(`ul[data-clase=${b.dataset.clase}] input`).forEach((x) => { x.checked = si; }); contar(); };

Object.assign(acciones, {
  'zot-quitar': async () => { if (!(await confirmar(t('¿Quitar tu clave de Zotero?'), t('Quitar'), t('RAGIS dejará de hablar con Zotero. Tus dos bibliotecas se quedan como están.')))) return; await api('/api/ajustes', { metodo: 'PUT', datos: { zotero_clave: '' } }); avisar(t('Clave quitada.'), 'ok'); acciones.recargar(); },
  'zot-comparar': async (b) => { b.disabled = true; try { const { tarea } = await api('/api/zotero/comparar', { metodo: 'POST' }); esperar(tarea, () => { if (location.hash === '#ajustes/zotero') acciones.recargar(); }); } catch (e) { b.disabled = false; throw e; } },
  'zot-todas': (b) => marcar(b, true),
  'zot-ninguna': (b) => marcar(b, false),
  'zot-aplicar': async () => {
    const decisiones = elegidas();
    if (!(await confirmar(t('¿Aplicar lo elegido?'), t('Aplicar'), `${esc($('#zot-cuenta').textContent)}. ${t('Lo que haya cambiado después de comparar se salta y se dice.')}`, false))) return;
    const { tarea } = await api('/api/zotero/aplicar', { datos: { decisiones } });
    $('[data-accion=zot-aplicar]').disabled = true;
    esperar(tarea, (x) => {
      const mal = x.resultado?.saltadas || [];
      if (location.hash === '#ajustes/zotero') acciones.recargar();
      if (mal.length) abrir(`<div class="cuerpo"><h2>${t('Lo que no se hizo')}</h2><ul class="lista pequeno">${mal.slice(0, 200).map((y) => `<li><strong>${esc(y.titulo)}</strong><div class="tenue">${esc(tServidor(y.causa))}</div></li>`).join('')}</ul></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button></div>`);
    });
  },
});
