// RAGIS · servidor de equipos: entrar, elegir proyecto y, quien administra, dar de alta personas y proyectos.
import { $, api, aviso, avisar, cabecera, copiar, dia, ESQUELETO, esc, fecha, ico, t, tn, tServidor, vacio, version } from './base.js';
import { salir } from './compartido.js';
import { abrir, acciones, cerrar, confirmar, pedir } from './dialogos.js';
import { alTitulo } from './teclado.js';
import personasDe from '../vistas/personas.js';

let yo = { dentro: false };
let primera = true;
const HOJAS = [['proyectos', 'Proyectos', 'carpeta'], ['cuenta', 'Mi cuenta', 'escudo']];
const DE_ADMINISTRAR = [['todos', 'Todos los proyectos', 'capas'], ['personas', 'Personas', 'info'], ['registro', 'Registro del servidor', 'reloj'], ['servidor', 'Servidor', 'base']];
const vista = $('#vista');

async function navegar() {
  const [cual, arg] = location.hash.slice(1).split('/');
  cerrar();
  if (cual === 'invitacion' && arg) { ponerClave(arg); return; }
  yo = await api('/api/equipos/yo');
  if (!yo.dentro) { entrada(); return; }
  const hojas = [...HOJAS, ...(yo.persona.admin ? DE_ADMINISTRAR : [])];
  const h = hojas.some(([k]) => k === cual) ? cual : 'proyectos';
  const c = $('#cabeza-equipos');
  c.hidden = false;
  c.innerHTML = `<a class="marca" href="#proyectos"><img src="/icono.svg" alt=""><span>RAGIS</span></a><nav aria-label="RAGIS">${hojas.map(([k, n, i]) => `<a href="#${k}" ${k === h ? 'class="activo" aria-current="page"' : ''}>${ico(i)}${t(n)}</a>`).join('')}</nav><span class="tenue pequeno">${esc(yo.persona.nombre)}</span><button class="btn mini" data-accion="eq-salir">${t('Salir')}</button>`;
  $('.activo', c).scrollIntoView({ block: 'nearest', inline: 'center' }); // en un teléfono no caben todas
  vista.innerHTML = `<div class="contenido">${ESQUELETO}</div>`;
  document.title = `${t(hojas.find(([k]) => k === h)[1])} · RAGIS`;
  try { await PINTA[h](vista.firstElementChild, arg); } catch (e) { vista.firstElementChild.innerHTML = aviso(esc(e.message), 'error'); }
  if (!primera && !$('#dialogo').open && (!document.activeElement || document.activeElement === document.body || !vista.contains(document.activeElement))) alTitulo(vista); // otra hoja: se empieza por su título
  primera = false;
}
window.addEventListener('hashchange', navegar);

// ------------------------------------------------------------------ entrar
const caja = (contenido) => { $('#cabeza-equipos').hidden = true; vista.innerHTML = `<div class="capa"><form class="caja-login" id="eq-form"><img src="/icono.svg" alt="" class="logo-grande"><h1>RAGIS</h1>${contenido}<p class="error" id="eq-error" role="alert" hidden></p></form></div>`; $('#eq-form input').focus(); };
const enviar = (f) => $('#eq-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  $('#eq-error').hidden = true;
  const campos = [...e.target.querySelectorAll('input')];
  campos.forEach((c) => { c.removeAttribute('aria-invalid'); c.removeAttribute('aria-describedby'); });
  try { await f(e.target); } catch (x) {
    Object.assign($('#eq-error'), { hidden: false, textContent: x.message });
    const malos = campos.filter((c) => !x.campo || c.name === x.campo);
    malos.forEach((c) => { c.setAttribute('aria-invalid', 'true'); c.setAttribute('aria-describedby', 'eq-error'); });
    malos.at(-1)?.focus();
  }
});

function entrada() {
  document.title = `${t('Entrar')} · RAGIS`;
  caja(`<label>${t('Correo')}<input name="correo" type="email" autocomplete="username" required></label><label>${t('Contraseña')}<input name="clave" type="password" autocomplete="current-password" required></label><button class="btn primario grande">${t('Entrar')}</button><p class="tenue pequeno">${t('¿Olvidaste la contraseña? Pide otra invitación a quien administra el servidor.')}</p>`);
  enviar(async (f) => { await api('/api/equipos/entrar', { datos: { correo: f.correo.value, clave: f.clave.value } }); navegar(); });
}

const AYUDA_CLAVE = 'Al menos 12 caracteres. Cuatro palabras que no tengan que ver entre sí son fáciles de recordar y difíciles de adivinar.';
function ponerClave(codigo) {
  document.title = `${t('Contraseña nueva')} · RAGIS`;
  caja(`<p class="tenue">${t('Elige tu contraseña para este servidor.')}</p><label>${t('Contraseña nueva')}<input name="clave" type="password" autocomplete="new-password" minlength="12" required></label><label>${t('Otra vez')}<input name="otra" type="password" autocomplete="new-password" required></label><p class="tenue pequeno">${t(AYUDA_CLAVE)}</p><button class="btn primario grande">${t('Guardar y entrar')}</button>`);
  enviar(async (f) => {
    if (f.clave.value !== f.otra.value) throw Object.assign(new Error(t('Las dos contraseñas no son iguales.')), { campo: 'otra' });
    await api('/api/equipos/invitacion', { datos: { codigo, clave: f.clave.value } });
    // el código ya no vale: que no quede en el historial
    history.replaceState(null, '', '/#proyectos');
    navegar();
  });
}

acciones['eq-salir'] = salir;

// ------------------------------------------------------------------ hojas
const papel = (k) => t(yo.papeles.find((x) => x[0] === k)?.[1] || k);

function proyectos(c) {
  c.innerHTML = cabecera(t('Tus proyectos')) + (yo.proyectos.length ? `<div class="rejilla dos">${yo.proyectos.map((p) => `<a class="panel opcion-grande" href="/p/${p.id}/"><strong>${esc(p.nombre)}</strong><span class="tenue pequeno">${esc(papel(p.rol))}</span></a>`).join('')}</div>`
    : vacio('carpeta', t('Todavía no estás en ningún proyecto'), yo.persona.admin ? t('Crea uno en «Todos los proyectos». Administrar el servidor no da acceso a lo que hay dentro: para verlo, añádete.') : t('Pide a quien dirige el proyecto que te añada con tu correo: {c}', { c: esc(yo.persona.correo) })));
}

function cuenta(c) {
  c.innerHTML = cabecera(t('Mi cuenta'), esc(`${yo.persona.nombre} · ${yo.persona.correo}`)) + `<form class="panel formulario" id="eq-clave"><label class="ancho">${t('Contraseña actual')}<input name="actual" type="password" autocomplete="current-password" required></label><label class="ancho">${t('Contraseña nueva')}<input name="nueva" type="password" autocomplete="new-password" minlength="12" required></label><p class="tenue pequeno ancho">${t(AYUDA_CLAVE)} ${t('Se cerrarán tus otras sesiones.')}</p><button class="btn primario">${t('Cambiar')}</button></form>`;
  $('#eq-clave').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    try { await api('/api/equipos/clave', { datos: { actual: f.actual.value, nueva: f.nueva.value } }); f.reset(); avisar(t('Contraseña cambiada. Si usas la extensión del navegador, crea otra clave: las de antes ya no valen.'), 'ok'); } catch (x) { avisar(x.message, 'error'); }
  });
}

let gente = [];
async function personas(c) {
  gente = (await api('/api/equipos/personas')).personas;
  c.innerHTML = cabecera(t('Personas'), t('Quien está de alta puede entrar en el servidor, pero solo ve los proyectos en los que está.'), `<button class="btn primario" data-accion="eq-alta">${ico('mas')}${t('Dar de alta')}</button>`)
    + `<div class="tabla-ancha"><table class="tabla compacta apila"><thead><tr><th>${t('Nombre')}</th><th>${t('Estado')}</th><th>${t('Última vez')}</th><th><span class="oculto-visual">${t('Acciones')}</span></th></tr></thead><tbody>${gente.map((p) => `<tr><td><strong>${esc(p.nombre)}</strong>${p.admin ? ` <span class="estado info">${t('administra')}</span>` : ''}<br><span class="tenue pequeno">${esc(p.correo)}</span></td><td>${!p.activa ? t('De baja') : p.con_clave ? t('Activa') : p.invitada ? t('Invitada') : t('Invitación caducada')}</td><td class="pequeno" data-n="${t('Última vez')}">${p.vista ? fecha(p.vista) : '—'}</td>
      <td class="acciones-fila">${p.activa ? `<button class="btn mini" data-accion="eq-invitar" data-id="${p.id}">${ico('enlace')}${p.con_clave ? t('Restablecer contraseña') : t('Otra invitación')}</button><button class="btn mini fantasma" data-accion="eq-admin" data-id="${p.id}">${p.admin ? t('Que no administre') : t('Que administre')}</button>` : ''}<button class="btn mini fantasma" data-accion="eq-activa" data-id="${p.id}">${p.activa ? t('Dar de baja') : t('Volver a dar de alta')}</button></td></tr>`).join('')}</tbody></table></div>`;
}
const persona = (b) => gente.find((x) => x.id === Number(b.dataset.id));
const refrescar = () => navegar();

function invitacion(nombre, r) {
  const url = `${location.origin}/#invitacion/${r.invitacion}`;
  abrir(`<div class="cuerpo"><h2>${t('Invitación para {n}', { n: esc(nombre) })}</h2><p>${t('Mándale esta dirección por un medio de confianza: con ella pone su contraseña. Vale una vez y caduca en {d} días. RAGIS no la envía ni la vuelve a enseñar.', { d: r.dias })}</p><p><code class="direccion">${esc(url)}</code></p></div><div class="pie-dialogo"><button class="btn" data-accion="cerrar-dialogo">${t('Cerrar')}</button><button class="btn primario" data-accion="eq-copiar" data-texto="${esc(url)}">${ico('copiar')}${t('Copiar')}</button></div>`, null);
  $('#dialogo').addEventListener('close', refrescar, { once: true });
}
Object.assign(acciones, {
  'eq-copiar': (b) => copiar(b.dataset.texto),
  'eq-alta': async () => {
    const d = await pedir(t('Dar de alta a una persona'), [{ nombre: 'nombre', etiqueta: t('Nombre'), requerido: true, ancho: true }, { nombre: 'correo', etiqueta: t('Correo'), tipo: 'email', requerido: true, ancho: true, extra: 'autocomplete="off"' }], t('Crear invitación'));
    if (d) invitacion(d.nombre, await api('/api/equipos/personas', { datos: { nombre: d.nombre, correo: d.correo } }));
  },
  'eq-invitar': async (b) => {
    const p = persona(b);
    if (p.con_clave && !(await confirmar(t('¿Restablecer la contraseña de {n}?', { n: p.nombre }), t('Crear invitación'), t('La actual sigue valiendo hasta que use la invitación; entonces se cierran sus sesiones.'), false))) return;
    invitacion(p.nombre, await api(`/api/equipos/personas/${p.id}/invitacion`, { datos: {} }));
  },
  'eq-admin': async (b) => { const p = persona(b); await api(`/api/equipos/personas/${p.id}`, { metodo: 'PUT', datos: { admin: !p.admin } }); refrescar(); },
  'eq-activa': async (b) => {
    const p = persona(b);
    if (p.activa && !(await confirmar(t('¿Dar de baja a {n}?', { n: p.nombre }), t('Dar de baja'), t('Se cierran sus sesiones ahora mismo. Lo que hizo se queda, con su nombre.')))) return;
    await api(`/api/equipos/personas/${p.id}`, { metodo: 'PUT', datos: { activa: !p.activa } });
    refrescar();
  },
});

let lista = [];
async function todos(c, id) {
  if (id) {
    const d = await api(`/api/equipos/proyectos/${id}/miembros`);
    gente = (await api('/api/equipos/personas')).personas;
    c.innerHTML = `<a class="migas" href="#todos">${ico('atras')}${t('Todos los proyectos')}</a>${cabecera(d.proyecto)}<div id="eq-miembros"></div><datalist id="per-altas">${gente.filter((p) => p.activa).map((p) => `<option value="${esc(p.correo)}">${esc(p.nombre)}</option>`).join('')}</datalist>`;
    await personasDe($('#eq-miembros'), Number(id), yo);
    return;
  }
  lista = (await api('/api/equipos/proyectos')).proyectos;
  c.innerHTML = cabecera(t('Todos los proyectos'), t('Aquí se ve quién está en cada uno, no lo que llevan dentro.'), `<button class="btn primario" data-accion="eq-proyecto">${ico('mas')}${t('Proyecto nuevo')}</button>`)
    + (lista.length ? `<div class="tabla-ancha"><table class="tabla compacta apila"><thead><tr><th>${t('Proyecto')}</th><th>${t('Personas')}</th><th>${t('Desde')}</th><th><span class="oculto-visual">${t('Acciones')}</span></th></tr></thead><tbody>${lista.map((p) => `<tr><td>${p.archivado ? `<span class="tenue">${esc(p.nombre)} · ${t('archivado')}</span>` : `<a href="#todos/${p.id}"><strong>${esc(p.nombre)}</strong></a>`}</td><td data-n="${t('Personas')}">${p.personas}</td><td class="pequeno" data-n="${t('Desde')}">${dia(p.creado)}</td><td class="acciones-fila"><button class="btn mini fantasma" data-accion="eq-nombre" data-id="${p.id}">${t('Cambiar nombre')}</button><button class="btn mini fantasma" data-accion="eq-archivar" data-id="${p.id}">${p.archivado ? t('Volver a abrir') : t('Archivar')}</button></td></tr>`).join('')}</tbody></table></div>` : vacio('carpeta', t('Aún no hay proyectos'), t('Crea el primero con «Proyecto nuevo» y añade a las personas que van a trabajar en él.')));
}
const uno = (b) => lista.find((x) => x.id === Number(b.dataset.id));
Object.assign(acciones, {
  'eq-proyecto': async () => {
    const p = (await api('/api/equipos/personas')).personas.filter((x) => x.activa);
    const d = await pedir(t('Proyecto nuevo'), [{ nombre: 'nombre', etiqueta: t('Nombre'), requerido: true, ancho: true }, { nombre: 'direccion', etiqueta: t('Quién lo dirige'), tipo: 'lista', ancho: true, opciones: p.map((x) => [x.id, x.nombre]) }], t('Crear'), { descripcion: t('Empieza vacío, con su propia base de datos. Quien lo dirige añade a las demás personas.') });
    if (d) { await api('/api/equipos/proyectos', { datos: { nombre: d.nombre, direccion: Number(d.direccion) } }); refrescar(); }
  },
  'eq-nombre': async (b) => { const p = uno(b); const d = await pedir(t('Cambiar nombre'), [{ nombre: 'nombre', etiqueta: t('Nombre'), valor: p.nombre, requerido: true, ancho: true }]); if (d) { await api(`/api/equipos/proyectos/${p.id}`, { metodo: 'PUT', datos: { nombre: d.nombre, archivado: p.archivado } }); refrescar(); } },
  'eq-archivar': async (b) => {
    const p = uno(b);
    if (!p.archivado && !(await confirmar(t('¿Archivar «{n}»?', { n: p.nombre }), t('Archivar'), t('Nadie podrá abrirlo hasta que lo vuelvas a abrir. No se borra nada.')))) return;
    await api(`/api/equipos/proyectos/${p.id}`, { metodo: 'PUT', datos: { nombre: p.nombre, archivado: !p.archivado } });
    refrescar();
  },
});

async function registro(c) {
  const d = await api('/api/equipos/registro');
  c.innerHTML = cabecera(t('Registro del servidor'), t('Quién entró y qué cambió en personas y proyectos. Lo hecho dentro de cada proyecto está en su propio archivo de auditoría.'))
    + (d.estado.rota_en ? aviso(t('Alguien cambió el registro: deja de cuadrar en la anotación {n}.', { n: d.estado.rota_en }), 'error') : `<p class="tenue pequeno">${t('{n}, encadenadas y sin cambios.', { n: tn(d.estado.total, 'anotación', 'anotaciones') })}</p>`)
    + `<div class="tabla-ancha"><table class="tabla compacta apila"><thead><tr><th scope="col">${t('Fecha')}</th><th scope="col">${t('Persona')}</th><th scope="col">${t('Qué cambió')}</th></tr></thead><tbody>${d.anotaciones.map((a) => `<tr><td class="pequeno">${fecha(a.fecha)}</td><td>${esc(a.persona || '—')}</td><td>${esc(t(a.accion))}<br><span class="tenue pequeno">${esc([tServidor(a.ruta), detalle(a.detalle)].filter(Boolean).join(' · '))}</span></td></tr>`).join('')}</tbody></table></div>`;
}
const NOMBRES = { administra: ['administra', 'no administra'], activa: ['de alta', 'de baja'], archivado: ['archivado', 'abierto'] };
/** Lo anotado, en palabras: los papeles y permisos por su nombre y los síes y noes, por lo que significan. */
function detalle(x) {
  let v;
  try { v = JSON.parse(x); } catch { return x; }
  const nombre = (k) => { const p = [...yo.papeles, ...yo.permisos].find((y) => y[0] === k); return p ? t(p[1]) : String(k); };
  return Object.entries(v).filter(([k, y]) => y !== null && y !== '' && !(k === 'administra' && y === false)).map(([k, y]) => (typeof y === 'boolean' && NOMBRES[k] ? t(NOMBRES[k][y ? 0 : 1]) : /^(papel|permisos)$/.test(k) ? [y].flat().map(nombre).join(', ') : k === 'direccion' ? '' : String(y))).filter(Boolean).join(' · ');
}

async function servidor(c) {
  const d = await api('/api/equipos/servidor');
  c.innerHTML = cabecera(t('Servidor'), `RAGIS ${esc(version(yo.version))}`) + `<ul class="lista panel">${d.comprobaciones.map((x) => `<li class="fila"><span class="estado ${x.estado}">${x.estado === 'ok' ? t('Bien') : t('Mira esto')}</span><span class="crece"><strong>${esc(t(x.nombre))}</strong><br><span class="tenue pequeno">${esc(tServidor(x.detalle))}</span></span></li>`).join('')}</ul>`;
}

const PINTA = { proyectos, cuenta, personas, todos, registro, servidor };
document.addEventListener('ragis:entrar', () => { if (yo.dentro) location.reload(); });
navegar();
