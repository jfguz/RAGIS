// RAGIS · Análisis · las variables de la tabla: qué es cada una, qué significan sus códigos y las que se crean.
import { $, $$, api, avisar, esc, ico, menu, t, tn } from '../js/base.js';
import { cifra } from '../js/graficas.js';
import { abrir, acciones, cerrar, confirmar, pedir } from '../js/dialogos.js';
import { s, titulo } from './analisis.js';

const TIPOS = [['numerica', 'Numérica'], ['ordinal', 'Ordinal'], ['nominal', 'Categorías'], ['texto', 'Texto']];
const HECHAS = { media: 'media de', suma: 'suma de', grupos: 'grupos de', recodificar: 'recodificada de', codigo: 'del código' };
const ruta = (n = '') => `/api/datos/${s.t.id}/variables${n ? `/${encodeURIComponent(n)}` : ''}`;
const una = (e) => s.t.variables[e.closest('[data-i]').dataset.i];
const cambiar = async (v, datos) => { const r = await api(ruta(v.nombre), { metodo: 'PUT', datos }); s.t = { ...s.t, ...r }; pintar(); };

let caja = null;
export default function variables(c) { caja = c; pintar(); }

function pintar() {
  caja.innerHTML = `<div class="barra"><p class="tenue pequeno crece">${t('Comprueba el tipo de cada variable: de eso depende en qué análisis se puede usar.')}</p>${menu(`${ico('mas')}${t('Crear variable')}`, `<button class="opcion" data-accion="var-puntuacion">${ico('capas')}<span>${t('Puntuación de una escala')}<small>${t('La media o la suma de sus ítems')}</small></span></button><button class="opcion" data-accion="var-grupos">${ico('filtro')}<span>${t('Grupos')}<small>${t('Partir una variable numérica por donde digas')}</small></span></button><button class="opcion" data-accion="var-recodificar">${ico('editar')}<span>${t('Recodificar')}<small>${t('Unir o cambiar valores')}</small></span></button>`, 'btn', 'derecha')}</div>
    <div class="tabla-caja"><table class="tabla compacta tabla-variables"><thead><tr><th scope="col">${t('Variable')}</th><th scope="col">${t('Tipo')}</th><th scope="col">${t('Qué tiene')}</th><th scope="col">${t('Faltan')}</th><th><span class="oculto-visual">${t('Acciones')}</span></th></tr></thead><tbody>${s.t.variables.map(fila).join('')}</tbody></table></div>`;
  $$('select[data-tipo]', caja).forEach((e) => e.addEventListener('change', () => cambiar(una(e), { tipo: e.value }).catch((err) => { avisar(err.message, 'error'); pintar(); })));
}

function fila(v, i) {
  const dice = v.tipo === 'texto' ? `<span class="tenue pequeno">${v.ejemplos.map(esc).join(' · ')}</span>`
    : v.frecuencias.length && v.frecuencias.length <= 12 ? `<div class="frecuencias">${v.frecuencias.map(([k, n]) => `<span>${esc(v.valores[k] || k)} <strong>${n}</strong></span>`).join('')}</div>`
      : v.media != null ? t('de {a} a {b}, media {m}', { a: cifra(v.minimo), b: cifra(v.maximo), m: cifra(v.media) }) : tn(v.distintos, 'valor distinto', 'valores distintos');
  return `<tr data-i="${i}" class="${v.identifica ? 'identifica' : ''}"><td><div class="nombre-variable">${esc(titulo(v))}</div>${v.etiqueta ? `<div class="tenue pequeno">${esc(v.nombre)}</div>` : ''}${v.receta ? `<div class="tenue pequeno">${t(HECHAS[v.receta.como])} ${esc(v.receta.de.length > 3 ? tn(v.receta.de.length, 'variable', 'variables') : v.receta.de.join(', '))}</div>` : ''}${v.identifica ? `<div class="pequeno">${ico('alerta')} ${t('Puede decir quién es la persona')}</div>` : ''}</td>
    <td><select data-tipo aria-label="${t('Tipo')}: ${esc(v.nombre)}">${TIPOS.map(([k, n]) => `<option value="${k}" ${k === v.tipo ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></td><td>${dice}</td><td class="cifra ${v.faltan ? '' : 'nada'}"><span class="solo-movil">${t('Faltan')}: </span>${v.faltan || '—'}</td>
    <td class="acciones-fila"><button class="btn icono sin-borde" data-accion="var-editar" aria-label="${t('Editar')}: ${esc(v.nombre)}">${ico('editar')}</button><button class="btn icono sin-borde" data-accion="var-quitar" aria-label="${t('Quitar')}: ${esc(v.nombre)}">${ico('borrar')}</button></td></tr>`;
}

/** «1 = Mujer», una por línea. */
const pares = (x) => Object.fromEntries(x.split('\n').map((l) => l.split('=')).filter((p) => p.length > 1).map(([a, ...b]) => [a.trim(), b.join('=').trim()]));
const numeros = (x) => x.replace(/(\d),(\d)/g, '$1.$2').split(/[\s;]+/).filter(Boolean).map(Number);
const deTipo = (...k) => s.t.variables.filter((v) => k.includes(v.tipo)).map((v) => [v.nombre, titulo(v)]);
async function crear(datos) {
  const r = await api(ruta(), { datos });
  s.t = { ...s.t, ...r.tabla };
  pintar();
  avisar(t('Variable «{n}» creada.', { n: r.nombre }), 'ok');
}

function puntuacion() {
  const v = s.t.variables.filter((x) => ['numerica', 'ordinal'].includes(x.tipo) && !x.receta);
  abrir(`<form id="form-puntos"><div class="cuerpo"><h2>${t('Puntuación de una escala')}</h2><div class="formulario"><label>${t('Nombre')}<input name="nombre" required maxlength="80" placeholder="${t('horas_de_sueno')}"></label><label>${t('Etiqueta')}<input name="etiqueta" placeholder="${t('Horas de sueño (media)')}"></label>
      <label>${t('Se calcula como')}<select name="como"><option value="media">${t('Media de los ítems')}</option><option value="suma">${t('Suma de los ítems')}</option></select></label><label>${t('Ítems que pueden faltar')}<input name="faltan" type="number" min="0" value="0"></label>
      <label>${t('Respuesta mínima')}<input name="minimo" inputmode="decimal"></label><label>${t('Respuesta máxima')}<input name="maximo" inputmode="decimal"></label>
      <div class="ancho rol"><span>${t('Ítems')}</span><div class="lista-elegir">${v.map((x) => `<div class="fila-item"><label class="en-linea"><input type="checkbox" name="de" value="${esc(x.nombre)}"><span class="recorte">${esc(titulo(x))}</span></label><label class="en-linea al-reves"><input type="checkbox" name="invertidos" value="${esc(x.nombre)}">${t('al revés')}</label></div>`).join('')}</div></div></div></div>
      <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario">${t('Crear')}</button></div></form>`);
  $('#form-puntos').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    const marcados = (n) => $$(`[name=${n}]:checked`, f).map((x) => x.value);
    const n = (x) => (f[x].value.trim() ? Number(f[x].value.replace(',', '.')) : null);
    const de = marcados('de');
    try {
      await crear({ nombre: f.nombre.value, etiqueta: f.etiqueta.value, receta: { como: f.como.value, de, invertidos: marcados('invertidos').filter((x) => de.includes(x)), minimo: n('minimo'), maximo: n('maximo'), faltan: Number(f.faltan.value) || 0 } });
      cerrar();
    } catch (err) { avisar(err.message, 'error'); }
  });
}

Object.assign(acciones, {
  'var-puntuacion': puntuacion,
  'var-grupos': async () => {
    const r = await pedir(t('Grupos'), [{ nombre: 'de', etiqueta: t('Variable'), tipo: 'lista', opciones: deTipo('numerica', 'ordinal') }, { nombre: 'cortes', etiqueta: t('Dónde empieza cada grupo nuevo'), ayuda: '30 60', requerido: true }, { nombre: 'nombre', etiqueta: t('Nombre de la variable nueva'), requerido: true }], t('Crear'), { descripcion: t('Con 30 y 60 salen tres grupos: menos de 30, de 30 a 59.99, y 60 o más. Partir una variable numérica pierde información: hazlo solo si los cortes tienen sentido por sí mismos.') });
    if (r) await crear({ nombre: r.nombre, receta: { como: 'grupos', de: [r.de], cortes: numeros(r.cortes) } });
  },
  'var-recodificar': async () => {
    const a = await pedir(t('Recodificar'), [{ nombre: 'de', etiqueta: t('Variable'), tipo: 'lista', opciones: deTipo('nominal', 'ordinal', 'numerica', 'texto') }], t('Continuar'));
    if (!a) return;
    const v = s.t.variables.find((x) => x.nombre === a.de);
    const r = await pedir(`${t('Recodificar')}: ${titulo(v)}`, [{ nombre: 'mapa', etiqueta: t('Valor de ahora = valor nuevo'), tipo: 'texto', filas: Math.min(14, Math.max(4, v.frecuencias.length)), valor: v.frecuencias.map(([k]) => `${k} = ${k}`).join('\n') }, { nombre: 'nombre', etiqueta: t('Nombre de la variable nueva'), requerido: true, valor: `${v.nombre}_r` }], t('Crear'), { descripcion: t('Una línea por valor. Si dejas vacía la derecha, ese valor queda como dato que falta. La variable original no cambia.') });
    if (r) await crear({ nombre: r.nombre, etiqueta: v.etiqueta, receta: { como: 'recodificar', de: [v.nombre], mapa: pares(r.mapa) } });
  },
  'var-editar': async (b) => {
    const v = una(b);
    const r = await pedir(v.nombre, [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: v.nombre, requerido: true }, { nombre: 'etiqueta', etiqueta: t('Etiqueta: lo que se lee en las tablas'), valor: v.etiqueta },
      { nombre: 'valores', etiqueta: t('Qué significa cada código'), tipo: 'texto', filas: 5, ayuda: `1 = ${t('Mujer')}\n2 = ${t('Hombre')}`, valor: Object.entries(v.valores).map(([k, n]) => `${k} = ${n}`).join('\n') }, { nombre: 'perdidos', etiqueta: t('Códigos que quieren decir «sin dato»'), ayuda: '99 98', valor: v.perdidos.join(' ; ') }], t('Guardar'));
    if (r) await cambiar(v, { nombre: r.nombre, etiqueta: r.etiqueta, valores: pares(r.valores), perdidos: r.perdidos.split(/\s*;\s*|\s+/).filter(Boolean) });
  },
  'var-quitar': async (b) => {
    const v = una(b);
    if (!(await confirmar(t('¿Quitar «{n}» de la tabla?', { n: v.nombre }), t('Quitar'), `${t('Se borran sus datos de RAGIS. Tu archivo original no se toca.')} ${t('Sigue en las copias de seguridad ya hechas, y vuelve si recuperas una.')}`))) return;
    s.t = { ...s.t, ...(await api(ruta(v.nombre), { metodo: 'DELETE' })) };
    acciones.recargar();
  },
});
