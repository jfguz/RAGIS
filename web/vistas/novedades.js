// RAGIS · Novedades: búsquedas que se vigilan. Al mirarlas se repiten y solo sale lo publicado que no había salido antes.
import { $, $$, api, autoria, avisar, aviso, cabecera, dia, esc, ico, t, tn, tServidor, vacio } from '../js/base.js';
import { acciones, confirmar, pedir, seguir } from '../js/dialogos.js';
import { anadir, cerrarPanel, mostrar } from '../js/obra.js';
import { entrarEn, salirDe } from '../js/teclado.js';

const DE_DESCUBRIR = 'Relacionados con una colección de Descubrir'; // lo que no viene de una búsqueda escrita
const s = { v: [], id: 0, obras: [], mirando: new Set(), calladas: [] };

export default async function novedades(v, id) {
  v.classList.add('ancha');
  s.v = (await api('/api/novedades')).vigilancias;
  s.id = Number(id) || s.v[0]?.id || 0;
  v.innerHTML = `<a class="migas" href="#literatura">${ico('atras')}${t('Literatura')}</a>${cabecera(t('Novedades'), t('Tus búsquedas vigiladas. Al mirarlas se repiten y solo sale lo que no había salido antes.'), s.v.length ? `<button class="btn primario" data-accion="nov-todas">${ico('reloj')}${t('Mirar todas')}</button>` : '')}
    ${s.v.length ? `<div class="codigos-dos"><aside class="panel" id="nov-lista" aria-label="${t('Tus búsquedas vigiladas')}"></aside><div class="dos-paneles" id="paneles-lit"><section class="panel-lista" id="nov-obras"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Lectura')}" hidden></aside></div></div>` : vacio('reloj', t('No vigilas ninguna búsqueda'), t('Busca un tema en Literatura y pulsa «Vigilar» sobre los resultados.'), `<a class="btn primario" href="#literatura">${t('Buscar')}</a>`)}`;
  if (!s.v.length) return;
  lista();
  await obras();
}
function lista() {
  const c = $('#nov-lista');
  if (c) c.innerHTML = `<ul class="lista">${s.v.map((x) => `<li class="${x.id === s.id ? 'activo' : ''}"><a href="#literatura/novedades/${x.id}"${x.id === s.id ? ' aria-current="true"' : ''}><strong>${esc(x.nombre)}</strong></a>${x.nuevas ? ` <span class="estado ok">${tn(x.nuevas, 'nueva', 'nuevas')}</span>` : ''}<div class="tenue pequeno">${s.mirando.has(x.id) ? `<span class="latiendo">${t('Preguntando a las bases…')}</span>` : x.ultima ? t('Mirada el {d}', { d: dia(x.ultima) }) : ''}</div></li>`).join('')}</ul>`;
}
async function obras() {
  const x = s.v.find((y) => y.id === s.id);
  const c = $('#nov-obras');
  if (!x || !c) return;
  s.obras = (await api(`/api/novedades/${s.id}`)).obras;
  c.innerHTML = `<div class="barra">${x.consulta === DE_DESCUBRIR ? `<span class="crece tenue">${t(DE_DESCUBRIR)}</span>` : `<code class="crece">${esc(x.consulta)}</code>`}<button class="btn mini" data-accion="nov-mirar" ${s.mirando.has(x.id) ? 'disabled' : ''}>${ico('reloj')}${t('Mirar ahora')}</button>${s.obras.length ? `<button class="btn mini" data-accion="nov-vistas">${ico('ok')}${t('Ya las vi todas')}</button>` : ''}<button class="btn mini fantasma" data-accion="nov-dejar">${t('Dejar de vigilar')}</button></div>
    ${s.calladas.length ? aviso(t('No respondieron: {v}. Lo suyo saldrá la próxima vez.', { v: esc(s.calladas.join(', ')) }), 'info') : ''}
    ${s.obras.map((o, i) => `<article class="obra sin-marca" data-i="${i}"><div class="datos-obra"><h3><button class="enlace" data-accion="nov-abrir">${esc(o.titulo)}</button></h3><div class="meta">${esc(autoria(o) || t('Sin autor'))}${o.revista ? ` · <em>${esc(o.revista)}</em>` : ''}</div>${o.resumen ? `<p class="extracto recorte-3" title="${esc(o.resumen)}">${esc(o.resumen)}</p>` : ''}${o.razon ? `<p class="motivos-obra">${ico('red')}<span>${esc(tServidor(o.razon))}</span></p>` : ''}
      <div class="fila"><button class="btn mini" data-accion="nov-anadir">${ico('mas')}${t('Añadir a la biblioteca')}</button><button class="btn mini fantasma" data-accion="nov-vista">${ico('ok')}${t('Ya la vi')}</button></div></div></article>`).join('') || vacio('ok', t('Nada nuevo'), t('Lo publicado desde el año pasado que no esté en tu biblioteca aparecerá aquí.'))}`;
}
export const vigilar = async (busqueda) => {
  const r = await pedir(t('Vigilar esta búsqueda'), [{ nombre: 'nombre', etiqueta: t('Nombre'), requerido: true, valor: busqueda.q.slice(0, 80) }], t('Vigilar'), { descripcion: t('Se toma nota de lo que ya hay. Cuando vuelvas a mirarla, solo verás lo nuevo.') });
  if (!r) return;
  const { tarea } = await api('/api/novedades', { datos: { nombre: r.nombre, busqueda } });
  seguir(tarea, () => avisar(t('Búsqueda vigilada. Está en Literatura, en «Novedades».'), 'ok'), null, { callada: true });
};
async function mirar(id) {
  const { tarea } = await api(`/api/novedades/${id}/mirar`, { metodo: 'POST' });
  s.mirando.add(id);
  lista();
  return new Promise((listo) => seguir(tarea, async (x) => {
    s.mirando.delete(id);
    s.calladas = [...new Set([...s.calladas, ...(x?.resultado?.sin_respuesta || [])])];
    s.v = (await api('/api/novedades')).vigilancias;
    lista();
    if (id === s.id) await obras();
    listo(x?.resultado?.nuevas || 0);
  }, null, { callada: true }));
}
const suya = (b) => s.obras[Number(b.closest('[data-i]').dataset.i)];
const visto = async (claves) => { await api(`/api/novedades/${s.id}/vistas`, { datos: { claves } }); s.v = (await api('/api/novedades')).vigilancias; cerrarPanel(); lista(); await obras(); };

Object.assign(acciones, {
  'nov-mirar': async () => { s.calladas = []; const n = await mirar(s.id); avisar(n ? tn(n, 'novedad', 'novedades') : t('Nada nuevo'), 'ok'); },
  // de una en una: las bases agradecen que no se les pregunte todo a la vez
  'nov-todas': async () => { s.calladas = []; let n = 0; for (const x of [...s.v]) n += await mirar(x.id); avisar(n ? tn(n, 'novedad', 'novedades') : t('Nada nuevo'), 'ok'); },
  'nov-abrir': (b) => {
    const l = $('#lectura');
    l.hidden = false;
    $('#paneles-lit').classList.add('con-lectura');
    $$('.obra').forEach((x) => x.classList.toggle('abierta', x === b.closest('.obra')));
    mostrar(l, suya(b), { palabras: [], alCambiar: () => {}, alCerrar: () => { salirDe(l); l.hidden = true; $('#paneles-lit')?.classList.remove('con-lectura'); $$('.obra.abierta').forEach((x) => x.classList.remove('abierta')); } });
    entrarEn(l, cerrarPanel);
  },
  'nov-anadir': async (b) => { const o = suya(b); await anadir([o], true, () => {}); await visto([o.clave_vigilada]); },
  'nov-vista': (b) => visto([suya(b).clave_vigilada]),
  'nov-vistas': () => visto([]),
  'nov-dejar': async () => { if (!(await confirmar(t('¿Dejar de vigilar esta búsqueda?'), t('Dejar de vigilar')))) return; await api(`/api/novedades/${s.id}`, { metodo: 'DELETE' }); location.hash = '#literatura/novedades/'; acciones.recargar(); },
});
