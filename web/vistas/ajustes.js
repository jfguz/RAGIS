// RAGIS · Ajustes: lo que de verdad se toca, por apartados, y el estado de cada pieza.
import { $, $$, api, avisar, aviso, cabecera, cambiarIdioma, esc, externo, fecha, ico, IDIOMA, PROYECTO, t, tamano, tServidor, vacio } from '../js/base.js';
import { puedo, yo } from '../js/compartido.js';
import { acciones, confirmar } from '../js/dialogos.js';
import creditos from './creditos.js';
import verModelos from './modelos.js';

const TODOS = [['puesta', 'Puesta a punto', 'ok'], ['general', 'General', 'ajustes'], ['modelos', 'Modelos', 'chispa'], ['literatura', 'Bases científicas', 'mundo'], ['navegador', 'Navegador', 'guardar'], ['zotero', 'Zotero', 'capas'], ['copias', 'Copias de seguridad', 'base'], ['acceso', 'Contraseña', 'escudo'], ['salud', 'Estado', 'ok'], ['saber-mas', 'Saber más', 'info']];
// en un servidor de equipos no hay una contraseña de la biblioteca, sino personas con su papel
const APARTADOS = PROYECTO ? TODOS.flatMap((x) => (x[0] === 'acceso' ? [['personas', 'Personas', 'info']] : x[0] === 'zotero' || (x[0] === 'navegador' && !puedo('biblioteca')) || (['puesta', 'modelos', 'literatura', 'copias'].includes(x[0]) && !puedo('ajustes')) ? [] : [x])) : TODOS;
let cfg = {};
let modelos = [];

export default async function ajustes(v, arg) {
  const cual = APARTADOS.some(([k]) => k === arg) ? arg : 'general';
  v.innerHTML = cabecera(t('Ajustes')) + `<div class="lado"><nav class="panel lista-codigos" aria-label="${t('Apartados')}">${APARTADOS.map(([k, n, i]) => `<a class="codigo ${k === cual ? 'activo' : ''}" href="#ajustes/${k}" ${k === cual ? 'aria-current="page"' : ''}><span class="fila">${ico(i)}${t(n)}</span></a>`).join('')}</nav><section id="aj" class="panel"></section></div>`;
  if (['modelos', 'literatura', 'copias', 'acceso', 'zotero'].includes(cual)) { const r = await api('/api/ajustes'); cfg = r.config; modelos = r.modelos || []; cfg.error = r.error_modelos; }
  await ({ puesta: async (c) => (await import('./puesta.js')).default(c), general, modelos: (c) => verModelos(c, { cfg, modelos, alEnviar, guardar }), literatura, copias, acceso, navegador: async (c) => (await import('./navegador.js')).default(c), zotero: async (c) => (await import('./zotero.js')).default(c, cfg), personas: async (c) => (await import('./personas.js')).default(c, PROYECTO, yo), salud, 'saber-mas': async (c) => creditos(c, (await api('/api/estado')).version) })[cual]($('#aj'));
}

async function guardar(datos, mensaje = t('Guardado.')) {
  const r = await api('/api/ajustes', { metodo: 'PUT', datos });
  cfg = r.config;
  avisar(mensaje, 'ok');
}
const alEnviar = (f, cual = '#aj form') => $(cual).addEventListener('submit', async (e) => { e.preventDefault(); try { await f(e.target); } catch (err) { avisar(err.message, 'error'); } });

async function general(c) {
  const e = await api('/api/estado');
  const tema = localStorage.getItem('ragis.tema') || '';
  c.innerHTML = `<h2>${t('General')}</h2><div class="formulario una"><label>${t('Idioma')}<select id="aj-idioma"><option value="es" ${IDIOMA === 'es' ? 'selected' : ''}>Español</option><option value="en" ${IDIOMA === 'en' ? 'selected' : ''}>English</option></select></label>
      <label>${t('Aspecto')}<select id="aj-tema">${[['', 'Como el sistema'], ['claro', 'Claro'], ['oscuro', 'Oscuro']].map(([k, n]) => `<option value="${k}" ${k === tema ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label>
      <label>${t('Densidad')}<select id="aj-densidad">${[['', 'Cómoda'], ['compacta', 'Compacta: cabe más en la pantalla']].map(([k, n]) => `<option value="${k}" ${k === (localStorage.getItem('ragis.densidad') || '') ? 'selected' : ''}>${t(n)}</option>`).join('')}</select></label>
      <label>${t('Teclas de una letra')}<select id="aj-atajos"><option value="">${t('Encendidas: / para buscar, i y e al cribar')}</option><option value="no" ${localStorage.getItem('ragis.atajos') === 'no' ? 'selected' : ''}>${t('Apagadas')}</option></select></label>
      ${PROYECTO && !puedo('ajustes') ? '' : `<label>${t('Hoja de los documentos que descargas')}<select id="aj-papel"><option value="">A4</option><option value="carta" ${e.papel === 'carta' ? 'selected' : ''}>${t('Carta')}</option></select></label>`}</div>
    <h2>${t('Dónde está todo')}</h2><table class="tabla compacta ficha"><tbody>${e.datos ? `<tr><th scope="row">${t('Carpeta de datos')}</th><td><code>${esc(e.datos)}</code></td></tr>` : ''}<tr><th scope="row">${t('Tamaño de la base')}</th><td>${tamano(e.base_bytes)}</td></tr><tr><th scope="row">${t('Versión')}</th><td>${esc(e.version)}</td></tr></tbody></table>
    <p class="tenue pequeno">${e.ia.externo ? t('Lo que pides sale hacia {n}: tus preguntas, los pasajes de los artículos y los textos que le das a revisar. Lo demás se queda en este equipo.', { n: esc(e.ia.nombre) }) : t('Tus documentos, preguntas y notas no salen de este equipo.')} ${t('A las bases científicas solo se envían las búsquedas, los DOI y los títulos que compruebas.')}</p>`;
  $('#aj-papel')?.addEventListener('change', (x) => guardar({ papel: x.target.value }).catch((err) => avisar(err.message, 'error')));
  $('#aj-atajos').addEventListener('change', (x) => { if (x.target.value) localStorage.setItem('ragis.atajos', x.target.value); else localStorage.removeItem('ragis.atajos'); });
  $('#aj-idioma').addEventListener('change', (x) => cambiarIdioma(x.target.value));
  $('#aj-densidad').addEventListener('change', (x) => { localStorage.setItem('ragis.densidad', x.target.value); document.dispatchEvent(new Event('ragis:tema')); });
  $('#aj-tema').addEventListener('change', (x) => { if (x.target.value) localStorage.setItem('ragis.tema', x.target.value); else localStorage.removeItem('ragis.tema'); document.dispatchEvent(new Event('ragis:tema')); });
}

async function literatura(c) {
  const { fuentes } = await api('/api/fuentes');
  const clave = (k, n, url, donde = t('Pedirla gratis')) => { const x = cfg[k]; return `<div class="campo"><label for="aj-${k}">${n}</label><div class="fila"><input id="aj-${k}" name="${k}" type="password" autocomplete="off" class="crece" placeholder="${x.configurada ? t('Puesta ({f})', { f: x.final }) : t('Sin clave')}">${x.configurada ? `<button type="button" class="btn mini" data-accion="aj-quitar-clave" data-k="${k}">${t('Quitar')}</button>` : ''}</div><small class="tenue">${externo(url, donde)}</small></div>`; };
  c.innerHTML = `<form><h2>${t('Bases científicas')}</h2><label class="en-linea"><input type="checkbox" name="modo_sin_red" ${cfg.modo_sin_red ? 'checked' : ''}>${t('Modo sin red: no consultar nada fuera de este equipo')}</label>
      <fieldset class="opciones-matriz espacio-arriba"><legend>${t('Dónde buscar')}</legend>${fuentes.map((f) => `<label class="pastilla"><input type="checkbox" name="fuente" value="${f.id}" ${cfg.fuentes_activas.includes(f.id) ? 'checked' : ''} ${f.lista ? '' : 'disabled'}>${esc(tServidor(f.nombre))}${f.lista ? '' : ` <span class="tenue">${t('(con clave)')}</span>`}</label>`).join('')}</fieldset>
      <div class="formulario una espacio-arriba">${clave('openalex_clave', t('Clave de OpenAlex'), 'https://openalex.org/settings/api')}<p class="tenue pequeno">${t('Sin clave, OpenAlex comparte un cupo diario que se agota. Con ella, las búsquedas no fallan.')}</p>${clave('ncbi_clave', t('Clave de PubMed (NCBI)'), 'https://www.ncbi.nlm.nih.gov/account/settings/')}
        <label>${t('Correo de contacto (opcional)')}<input name="correo_contacto" type="email" autocomplete="email" value="${esc(cfg.correo_contacto)}"><small class="tenue">${t('Crossref y Unpaywall lo piden a quien hace muchas consultas. Si lo escribes, se les envía con cada una.')}</small></label></div>
      <h3 class="espacio-arriba">${t('Con la suscripción de tu universidad')}</h3><p class="tenue pequeno">${t('Cada clave es tuya y se rige por las condiciones de quien la da: uso académico y no comercial, y nombrar la base en tu trabajo. De aquí solo sale la búsqueda, y va directa a esa base.')} ${externo('https://dev.elsevier.com/policy.html', t('Condiciones de Scopus'))} · ${externo('https://developer.clarivate.com/apis/wos-starter', t('Condiciones de Web of Science'))}</p>
      <div class="formulario una">${clave('scopus_clave', t('Clave de Scopus'), 'https://dev.elsevier.com/apikey/manage', t('Pedirla en Elsevier'))}${clave('scopus_institucion_clave', t('Token de tu institución para Scopus (si te lo dan)'), 'https://dev.elsevier.com/tecdoc_api_authentication.html', t('Para usar la clave fuera de la red de la universidad'))}${clave('wos_clave', t('Clave de Web of Science (Starter API)'), 'https://developer.clarivate.com/apis/wos-starter', t('Pedirla en Clarivate'))}
        <label>${t('Dirección de acceso de tu biblioteca')}<input name="biblioteca_acceso" type="url" value="${esc(cfg.biblioteca_acceso)}" placeholder="https://proxy.universidad.edu/login?url="><small class="tenue">${t('La del acceso remoto (proxy) o la del buscador de texto completo. Con ella, cada artículo sin copia abierta tendrá un botón para abrirlo por tu universidad.')}</small></label></div>
      <div class="barra espacio-arriba"><button class="btn primario">${t('Guardar')}</button><button type="button" class="btn" data-accion="aj-probar">${t('Probar las bases')}</button><button type="button" class="btn fantasma" data-accion="aj-cache">${t('Olvidar las búsquedas guardadas')}</button></div><div id="aj-prueba"></div></form>`;
  alEnviar(async (f) => {
    const datos = { modo_sin_red: f.modo_sin_red.checked, correo_contacto: f.correo_contacto.value.trim(), biblioteca_acceso: f.biblioteca_acceso.value.trim(), fuentes_activas: $$('[name=fuente]:checked', f).map((x) => x.value) };
    for (const k of ['openalex_clave', 'ncbi_clave', 'scopus_clave', 'scopus_institucion_clave', 'wos_clave']) if (f[k].value.trim()) datos[k] = f[k].value.trim();
    await guardar(datos);
    acciones.recargar();
  });
}

async function copias(c) {
  const { respaldos, carpeta } = await api('/api/respaldos');
  c.innerHTML = `<div class="panel-cabeza"><h2>${t('Copias de seguridad')}</h2><button class="btn primario" data-accion="aj-copia">${ico('guardar')}${t('Hacer una copia ahora')}</button></div><p class="tenue pequeno">${carpeta ? `${t('Cada copia lleva la biblioteca completa y los PDF. Están en')} <code>${esc(carpeta)}</code>` : t('Cada copia lleva la biblioteca completa y los PDF.')}</p>
    ${respaldos.length ? `<table class="tabla compacta apila"><thead class="oculto-visual"><tr><th scope="col">${t('Fecha')}</th><th scope="col">${t('Tamaño')}</th><th scope="col">${t('Acciones')}</th></tr></thead><tbody>${respaldos.map((r) => `<tr><td>${fecha(r.fecha)}<div class="tenue muy-pequeno">${esc(r.nombre)}</div></td><td class="num">${tamano(r.bytes ?? r.tamano)}</td><td class="acciones-fila"><a class="btn mini" href="/api/respaldos/${encodeURIComponent(r.nombre)}" download>${ico('bajar')}${t('Descargar')}</a><button class="btn mini" data-accion="aj-restaurar" data-f="${r.fecha}" data-n="${esc(r.nombre)}">${t('Recuperar esta copia')}</button></td></tr>`).join('')}</tbody></table>` : vacio('base', t('Aún no hay copias'), t('Haz la primera con el botón de arriba: guarda la biblioteca completa y los PDF.'))}
    <form class="espacio-arriba"><div class="formulario"><label>${t('Cada cuántas horas')}<input name="horas" type="number" min="0" max="720" value="${cfg.respaldo_cada_horas}"><small class="tenue">${t('0 = solo a mano')}</small></label><label>${t('Cuántas conservar')}<input name="retener" type="number" min="1" max="100" value="${cfg.respaldo_retener}"></label>
      ${PROYECTO ? '' : `<label class="ancho">${t('Segunda copia en otra carpeta (otro disco, iCloud…)')}<input name="carpeta" value="${esc(cfg.respaldo_carpeta)}" placeholder="/Volumes/…"></label>`}</div><div class="barra espacio-arriba"><button class="btn">${t('Guardar')}</button></div></form>`;
  alEnviar((f) => guardar({ respaldo_cada_horas: Number(f.horas.value), respaldo_retener: Number(f.retener.value), ...(PROYECTO ? {} : { respaldo_carpeta: f.carpeta.value.trim() }) }));
}

async function acceso(c) {
  const { protegido } = await api('/api/sesion');
  c.innerHTML = `<h2>${t('Contraseña')}</h2><p class="tenue">${protegido ? t('Esta biblioteca pide contraseña.') : t('Ponle una si más gente usa este equipo o si vas a entrar desde otro.')}</p>
    <form><div class="formulario una">${protegido ? `<label>${t('Contraseña actual')}<input name="actual" type="password" autocomplete="current-password" required></label>` : ''}<label>${protegido ? t('Contraseña nueva (vacía para quitarla)') : t('Contraseña')}<input name="nueva" type="password" autocomplete="new-password" minlength="10" ${protegido ? '' : 'required'}><small class="tenue">${t('Al menos 10 caracteres. Varias palabras seguidas valen y se recuerdan mejor.')}</small></label></div>
      <div class="barra espacio-arriba"><button class="btn primario">${protegido ? t('Cambiar') : t('Poner contraseña')}</button>${protegido ? `<button type="button" class="btn" data-accion="aj-salir">${t('Cerrar la sesión')}</button>` : ''}</div></form>
    <h2>${t('Entrar desde otro equipo')}</h2><p class="tenue">${t('RAGIS solo escucha en este equipo. Para entrar desde otro hacen falta tres cosas: una contraseña, un programa que lleve la conexión hasta aquí con cifrado (Tailscale Serve, Caddy…) y el nombre con el que entrarás. A quien llega con otro nombre, RAGIS no le abre.')}</p>
    <form id="form-nombres"><div class="formulario una"><label>${t('Nombre con el que entrarás')}<input name="hosts" value="${esc((cfg.hosts_extra || []).join(', '))}" placeholder="${t('mi-mac.mi-red.ts.net')}"><small class="tenue">${t('Sin https:// ni barras. Si son varios, sepáralos con comas.')}</small></label></div><div class="barra espacio-arriba"><button class="btn">${t('Guardar')}</button></div></form>`;
  alEnviar((f) => guardar({ hosts_extra: f.hosts.value.split(/[\s,]+/).map((x) => x.replace(/^https?:\/\//, '').replace(/\/.*$/, '')).filter(Boolean) }), '#form-nombres');
  alEnviar(async (f) => { await api('/api/clave', { datos: { actual: f.actual?.value || '', nueva: f.nueva.value } }); avisar(f.nueva.value ? t('Contraseña guardada.') : t('Contraseña quitada.'), 'ok'); acciones.recargar(); });
}

async function salud(c) {
  c.innerHTML = `<h2>${t('Estado')}</h2><p class="tenue latiendo">${t('Comprobando cada pieza…')}</p>`;
  const { comprobaciones } = await api('/api/salud');
  if (!c.isConnected) return;
  c.innerHTML = `<div class="panel-cabeza"><h2>${t('Estado')}</h2><button class="btn mini" data-accion="recargar">${t('Volver a mirar')}</button></div><ul class="lista">${comprobaciones.map((x) => `<li><div class="fila"><span class="estado ${x.estado}">${ico(x.estado === 'ok' ? 'ok' : 'alerta')}</span><div class="crece"><strong>${esc(t(x.nombre))}</strong><div class="tenue pequeno">${esc(x.detalle.split(' · ').map(tServidor).join(' · '))}</div></div></div></li>`).join('')}</ul>`;
}

Object.assign(acciones, {
  'aj-quitar-clave': async (b) => { await guardar({ [b.dataset.k]: '' }, t('Clave quitada.')); acciones.recargar(); },
  'aj-probar': async () => { const c = $('#aj-prueba'); c.innerHTML = `<p class="tenue latiendo">${t('Preguntando a cada base…')}</p>`; const r = await api('/api/fuentes/probar', { metodo: 'POST' }); c.innerHTML = `<ul class="lista">${(r.sondeo).map((x) => `<li class="fila"><span class="estado ${x.estado === 'ok' ? 'ok' : 'aviso'}">${ico(x.estado === 'ok' ? 'ok' : 'alerta')}</span><strong>${esc(t(x.nombre))}</strong><span class="tenue pequeno">${x.estado === 'ok' ? `${(x.ms / 1000).toLocaleString(IDIOMA, { maximumFractionDigits: 1 })} s` : esc(tServidor(x.detalle))}</span></li>`).join('')}</ul>`; },
  'aj-cache': async () => { await api('/api/fuentes/cache', { metodo: 'DELETE' }); avisar(t('Vaciado: las próximas búsquedas irán directas a las bases.'), 'ok'); },
  'aj-copia': async () => { const r = await api('/api/respaldos', { metodo: 'POST' }); avisar(r.aviso ? tServidor(r.aviso) : t('Copia hecha.'), r.aviso ? 'error' : 'ok'); acciones.recargar(); },
  'aj-restaurar': async (b) => { if (!(await confirmar(t('¿Recuperar la copia del {d}?', { d: fecha(Number(b.dataset.f)) }), t('Recuperar esta copia'), t('La biblioteca volverá a estar como ese día. La de ahora se guarda antes como otra copia, así que se puede deshacer.')))) return; await api(`/api/respaldos/${encodeURIComponent(b.dataset.n)}/restaurar`, { metodo: 'POST' }); avisar(t('Hecho: estás en la copia elegida.'), 'ok'); acciones.recargar(); },
  'aj-salir': async () => { await api('/api/salir', { metodo: 'POST' }); location.reload(); },
});
