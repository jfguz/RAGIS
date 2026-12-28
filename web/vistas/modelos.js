// RAGIS · Ajustes, Modelos: quién responde (un programa de este equipo o un servicio), con qué modelo y con qué permiso.
import { $, api, avisar, aviso, dia, esc, externo, ico, irHasta, PROYECTO, t, tServidor } from '../js/base.js';
import { faltaModelo, mirarEquipo } from '../js/compartido.js';
import { acciones, confirmar, pedir } from '../js/dialogos.js';

let d = null;
let falta = null; // qué le falta a Ollama, si es quien responde
let abierto = null;
const de = (id) => d.proveedores.find((p) => p.id === id);
const esActivo = (p) => d.activo.id === p.id;

function tarjeta(p) {
  const no = p.id === 'ollama' ? falta : null;
  const estado = esActivo(p) ? `<span class="estado ${d.activo.veto || no ? 'aviso' : 'ok'}">${d.activo.veto ? t('Elegido, sin permiso') : no ? no.corto : t('En uso')}</span>` : p.clave ? `<span class="estado">${t('Con clave')}</span>` : '';
  return `<button class="proveedor ${p.id === abierto ? 'activo' : ''}" data-accion="ia-abrir" data-id="${p.id}" aria-pressed="${p.id === abierto}"><span class="fila">${ico(p.local ? 'chispa' : 'mundo')}<strong class="crece">${esc(t(p.nombre))}</strong>${estado}</span><small class="tenue">${esc(p.modelo || t('Sin modelo elegido'))}</small></button>`;
}

/** Lo que hay que saber antes de enviar nada: quién lo recibe y qué dice que hace con ello. */
const condiciones = (p) => `<p>${esc(t(p.condiciones))}</p>${p.paginas.length ? `<p class="tenue pequeno">${t('Leído el {d} en', { d: dia(Date.parse(`${d.leidas}T12:00`) / 1000) })} ${p.paginas.map((u, i) => externo(u, p.paginas.length > 1 ? `${t('su página')} ${i + 1}` : t('su página'))).join(', ')}. ${t('Puede haber cambiado: compruébalo.')}</p>` : ''}`;

function detalle() {
  const p = de(abierto);
  const bloqueado = p.externo && d.datos && !d.permite_externos;
  $('#ia-detalle').innerHTML = `<h3>${esc(t(p.nombre))}</h3>
    ${p.externo ? `<div class="aviso-caja">${ico('alerta')}<div><strong>${t('Lo que le preguntes sale de tu equipo.')}</strong>${condiciones(p)}</div></div>` : `<p class="tenue">${t('Funciona en este equipo: nada de lo que lee sale de él.')}</p>`}
    ${p.id === 'ollama' && falta ? aviso(`<strong>${falta.titulo}</strong><p class="sin-margen">${falta.texto}</p><div class="barra">${falta.botones}</div>`, 'error') : ''}
    ${bloqueado ? aviso(`${t('Tu proyecto tiene datos identificables: por eso solo se usan modelos de este equipo, salvo que lo permitas.')} <a href="#proyecto">${t('Ver el proyecto')}</a>`) : ''}
    <form id="form-ia"><div class="formulario una">
      ${p.url_propia ? `<label>${t('Dirección (URL)')}<input name="url" value="${esc(p.url)}" placeholder="${p.local ? 'http://127.0.0.1:8080/v1' : 'https://…/v1'}" ${PROYECTO ? 'readonly' : 'required'}>${PROYECTO ? `<small class="tenue">${t('La pone quien administra el servidor.')}</small>` : ''}</label>` : ''}
      ${p.pide_clave ? `<div class="campo"><label for="ia-clave">${t('Clave de API')}</label><div class="fila"><input id="ia-clave" name="clave" type="password" autocomplete="off" class="crece" placeholder="${p.clave ? t('Puesta') : t('Pégala aquí')}">${p.clave ? `<button type="button" class="btn mini" data-accion="ia-quitar-clave">${t('Quitar')}</button>` : ''}</div><small class="tenue">${t('Se guarda solo en este equipo, en un archivo que únicamente puede leer tu usuario.')}</small></div>` : ''}
      <div class="campo"><label for="ia-modelo">${t('Modelo')}</label><div class="fila"><input id="ia-modelo" name="modelo" class="crece" list="ia-modelos" value="${esc(p.modelo)}" autocomplete="off" required><button type="button" class="btn mini" data-accion="ia-modelos">${t('Ver los que hay')}</button></div><datalist id="ia-modelos"></datalist><small class="tenue" id="ia-modelos-cuenta"></small></div></div>
      <div class="barra espacio-arriba"><button class="btn ${esActivo(p) && !d.activo.veto ? '' : 'primario'}" value="usar">${esActivo(p) && !d.activo.veto ? t('Guardar') : p.externo && !p.aceptado ? t('Usar este…') : t('Usar este')}</button>
        <button type="button" class="btn" data-accion="ia-probar">${t('Probar')}</button>${p.externo && p.aceptado ? `<span class="tenue pequeno">${t('Permitido el {d}.', { d: dia(p.aceptado) })}</span><button type="button" class="btn mini fantasma" data-accion="ia-retirar">${t('Retirar el permiso')}</button>` : ''}</div><div id="ia-prueba"></div></form>`;
  $('#form-ia').addEventListener('submit', async (e) => {
    e.preventDefault();
    try { await usar(); } catch (err) { avisar(err.message, 'error'); }
  });
}

function pintar() {
  const grupo = (local, titulo) => `<h3 class="grupo-ia">${titulo}</h3><div class="proveedores">${d.proveedores.filter((p) => p.local === local).map(tarjeta).join('')}</div>`;
  $('#ia-lista').innerHTML = grupo(true, t('En este equipo')) + grupo(false, t('Por internet, con tu cuenta'));
  detalle();
  document.dispatchEvent(new CustomEvent('ragis:ia', { detail: d.activo }));
}

async function guardar(extra = {}) {
  const f = $('#form-ia');
  const datos = { proveedor: abierto, modelo: f.modelo.value.trim(), ...extra };
  if (f.url) datos.url = f.url.value.trim();
  if (f.clave?.value.trim()) datos.clave = f.clave.value.trim();
  d = await api('/api/ia', { metodo: 'PUT', datos });
}

async function usar() {
  await guardar();
  const p = de(abierto);
  if (p.externo && !p.aceptado) {
    if (!d.datos || !d.permite_externos) {
      pintar();
      const [titulo, texto] = d.datos ? [t('Tu proyecto solo permite modelos de este equipo'), t('Tiene datos identificables. Si tu comité de ética y el consentimiento lo contemplan, puedes permitir servicios por internet en «Proyecto».')]
        : [t('Primero, declara tus datos'), t('Antes de enviar nada fuera, RAGIS necesita saber si tu investigación maneja datos de personas. Se declara una vez, en «Proyecto».')];
      if (await pedir(titulo, [{ tipo: 'nota', html: `<p>${texto}</p>` }], t('Ir a Proyecto'))) location.hash = '#proyecto';
      return;
    }
    const si = await pedir(t('¿Permitir que el texto salga hacia {n}?', { n: t(p.nombre) }), [
      { tipo: 'nota', html: `<p>${t('Con este modelo, {n} recibe tus preguntas, los pasajes de los artículos, los borradores que revises y, si se los pides, tus propios datos.', { n: esc(t(p.nombre)) })}</p>${condiciones(p)}<p>${t('Es tu decisión y tu responsabilidad: comprueba que lo permiten tu comité de ética, tu institución y los derechos de cada texto. RAGIS recomienda usar un modelo de este equipo.')}</p>` },
      { nombre: 'si', tipo: 'casilla', etiqueta: t('Lo he leído y acepto que esos textos salgan de mi equipo') }], t('Permitir y usar'), { peligro: true });
    if (!si?.si) { pintar(); if (si) avisar(t('No se cambió nada: falta marcar la casilla.')); return; }
    d = await api('/api/ia/aceptar', { datos: { proveedor: abierto } });
  }
  d = await api('/api/ia', { metodo: 'PUT', datos: { proveedor: abierto, usar: true } });
  pintar();
  avisar(t('Ahora responde {n}.', { n: d.activo.modelo }), 'ok');
}

export default async function verModelos(c, { cfg, modelos, alEnviar, guardar: guardarAjustes }) {
  const [ia, equipo] = await Promise.all([api('/api/ia'), mirarEquipo()]);
  d = ia;
  falta = faltaModelo(equipo, d.activo.id !== 'ollama');
  if (!c.isConnected) return;
  abierto = de(abierto) ? abierto : d.activo.id;
  const lista = (nombre, valor) => (modelos.length ? `<select name="${nombre}">${[...new Set([valor, ...modelos])].map((m) => `<option ${m === valor ? 'selected' : ''}>${esc(m)}</option>`).join('')}</select>` : `<input name="${nombre}" value="${esc(valor)}">`);
  c.innerHTML = `<h2>${t('Modelos')}</h2><p class="tenue">${t('El modelo que redacta, resume y comprueba. RAGIS recomienda uno de este equipo; los servicios por internet ofrecen modelos más grandes, pero reciben tus textos.')}</p>
    <div class="dos-ia"><div id="ia-lista"></div><section class="panel" id="ia-detalle"></section></div>
    <form id="form-busqueda" class="espacio-arriba"><h2>${t('Búsqueda y respuestas')}</h2>${cfg.error && !falta ? aviso(esc(tServidor(cfg.error)), 'error') : ''}<div class="formulario una"><label>${t('Pasajes que lee para cada respuesta')}<input name="pasajes_contexto" type="number" min="2" max="20" value="${cfg.pasajes_contexto}"><small class="tenue">${t('Más pasajes abarcan más, pero tarda más. Con 6 acierta lo mismo que con 8 en las pruebas.')}</small></label></div>
      <details class="espacio-arriba"><summary>${t('Avanzado')}</summary><div class="formulario una"><label>${t('Modelo de búsqueda por significado')}${lista('modelo_vectores', cfg.modelo_vectores)}<small class="tenue">${t('Siempre en Ollama. Si lo cambias hay que volver a preparar todos los pasajes.')}</small></label>
      <label>${t('Parecido mínimo para responder')}<input name="parecido_ajeno" type="number" step="0.01" min="0" max="0.9" value="${cfg.parecido_ajeno}"><small class="tenue">${t('De 0 a 0,9. Si ningún pasaje se parece tanto a la pregunta, RAGIS dice que tu biblioteca no trata de eso.')}</small></label></div></details>
      <div class="barra espacio-arriba"><button class="btn primario">${t('Guardar')}</button></div></form>
    <h2 class="espacio-arriba">${t('Pasar la voz a texto')}</h2><p class="tenue">${t('Para transcribir en este equipo la grabación de una entrevista. Usa un modelo aparte, que solo se baja si lo pides.')}</p><button class="btn" data-accion="voz-modelos">${ico('ajustes')}${t('Ver el modelo de voz')}</button>`;
  pintar();
  alEnviar((f) => guardarAjustes({ modelo_vectores: f.modelo_vectores.value, pasajes_contexto: Number(f.pasajes_contexto.value), parecido_ajeno: Number(f.parecido_ajeno.value) }), '#form-busqueda');
}

Object.assign(acciones, {
  'ia-abrir': (b) => { abierto = b.dataset.id; pintar(); $(`[data-accion=ia-abrir][data-id="${abierto}"]`).focus({ preventScroll: true }); irHasta($('#ia-detalle'), 'nearest'); },
  'ia-modelos': async () => {
    await guardar();
    const c = $('#ia-modelos-cuenta');
    c.textContent = t('Preguntando…');
    try {
      const { modelos } = await api(`/api/ia/modelos?proveedor=${abierto}`);
      $('#ia-modelos').innerHTML = modelos.map((m) => `<option value="${esc(m)}"></option>`).join('');
      c.textContent = t('{n} modelos: escribe parte del nombre para elegir.', { n: modelos.length });
      const f = $('#form-ia').modelo;
      if (modelos.length < 40) { f.value = ''; f.placeholder = de(abierto).modelo; }
      f.focus();
      f.showPicker?.();
    } catch (e) { c.textContent = e.name === 'NotAllowedError' ? c.textContent : e.message; }
  },
  'ia-probar': async () => {
    await guardar();
    const c = $('#ia-prueba');
    c.innerHTML = `<p class="tenue latiendo">${t('Enviando una frase de prueba, sin nada tuyo…')}</p>`;
    try { const r = await api('/api/ia/probar', { datos: { proveedor: abierto } }); c.innerHTML = aviso(t('Funciona: {m} respondió en {s} s.', { m: esc(r.modelo), s: r.segundos }), 'ok'); } catch (e) { c.innerHTML = aviso(esc(e.message), 'error'); }
  },
  'voz-modelos': async () => (await import('./entrevistas.js')).modeloDeVoz(),
  'ia-quitar-clave': async () => { await guardar({ clave: '' }); pintar(); avisar(t('Clave quitada.'), 'ok'); },
  'ia-retirar': async () => {
    if (!(await confirmar(t('¿Retirar el permiso?'), t('Retirar'), t('Desde ahora no se le enviará nada. Lo ya enviado no se puede recuperar.')))) return;
    d = await api('/api/ia/aceptar', { metodo: 'DELETE', datos: { proveedor: abierto } });
    pintar();
  },
});
