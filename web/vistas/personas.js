// RAGIS · Las personas de un proyecto en un servidor de equipos: su papel y lo que puede hacer cada una.
import { $, api, avisar, esc, ico, t, vacio } from '../js/base.js';
import { acciones, abrir, confirmar, cerrar } from '../js/dialogos.js';

const s = { id: 0, yo: null, miembros: [], cambia: false, caja: null };
const papel = (k) => s.yo.papeles.find((x) => x[0] === k) || [k, k, []];
const ruta = (x = '') => `/api/equipos/proyectos/${s.id}/miembros${x}`;

/** `yo`: lo que devuelve /api/equipos/yo. */
export default async function personas(caja, id, yo) {
  Object.assign(s, { caja, id, yo, miembros: (await api(`/api/equipos/proyectos/${id}/miembros`)).miembros });
  s.cambia = yo.persona.admin || (yo.proyectos.find((p) => p.id === id)?.permisos || []).includes('equipo');
  pintar();
}

const selector = (nombre, valor) => `<select name="${nombre}">${s.yo.papeles.map(([k, n]) => `<option value="${k}" ${k === valor ? 'selected' : ''}>${esc(t(n))}</option>`).join('')}</select>`;

// a quien no lleva las personas solo le llegan nombres y papeles, y lo suyo
const puede = (m) => s.yo.permisos.filter((p) => m.permisos.includes(p[0])).map((p) => esc(t(p[1]))).join(', ') || `<span class="tenue">${t('Solo leer')}</span>`;
const bajoElNombre = (m) => [m.correo && esc(m.correo), !m.activa && t('dada de baja')].filter(Boolean).join(' · ');

function pintar() {
  const c = s.caja;
  const yo = s.miembros.find((m) => m.id === s.yo.persona.id);
  c.innerHTML = `<h2>${t('Personas')}</h2><p class="tenue">${t('Todas ven la biblioteca y lo que se ha hecho en el proyecto. Las tablas y las entrevistas de participantes, solo quien tiene «Datos del estudio».')}</p>
    ${s.miembros.length ? `<div class="tabla-ancha"><table class="tabla compacta apila"><thead><tr><th>${t('Nombre')}</th><th>${t('Papel')}</th>${s.cambia ? `<th>${t('Puede')}</th><th><span class="oculto-visual">${t('Acciones')}</span></th>` : ''}</tr></thead><tbody>${s.miembros.map((m) => `<tr><td><strong>${esc(m.nombre)}</strong><br><span class="tenue pequeno">${bajoElNombre(m)}</span></td><td data-n="${t('Papel')}">${esc(t(papel(m.rol)[1]))}</td>${s.cambia ? `<td class="pequeno" data-n="${t('Puede')}">${puede(m)}</td>
      <td class="acciones-fila">${(s.yo.persona.admin || m.id !== s.yo.persona.id) ? `<button class="btn mini" data-accion="per-cambiar" data-id="${m.id}">${ico('editar')}${t('Permisos')}</button><button class="btn mini fantasma" data-accion="per-quitar" data-id="${m.id}">${t('Quitar')}</button>` : ''}</td>` : ''}</tr>`).join('')}</tbody></table></div>` : vacio('info', t('Aún no hay nadie'), s.cambia ? t('Añade a la primera persona con su correo, aquí abajo.') : '')}
    ${!s.cambia && yo ? `<p><strong>${t('Lo que puedes hacer')}:</strong> ${puede(yo)}</p><p class="tenue pequeno">${t('Los correos y los permisos de las demás personas solo los ve quien tiene el permiso «Personas».')}</p>` : ''}
    ${s.cambia ? `<form id="per-nueva" class="formulario espacio-arriba"><label>${t('Correo')}<input name="correo" type="email" required autocomplete="off" list="per-altas"></label><label>${t('Papel')}${selector('rol', 'investigacion')}</label><button class="btn primario" value="ok">${ico('mas')}${t('Añadir al proyecto')}</button></form><p class="tenue pequeno">${t('Tiene que estar dada de alta en el servidor. El papel solo pone los permisos de partida: después se cambian uno a uno.')}</p>` : ''}`;
  $('#per-nueva')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    try { s.miembros = (await api(ruta(), { datos: { correo: f.correo.value, rol: f.rol.value } })).miembros; pintar(); avisar(t('Añadida al proyecto.'), 'ok'); } catch (x) { avisar(x.message, 'error'); }
  });
}

acciones['per-cambiar'] = (b) => {
  const m = s.miembros.find((x) => x.id === Number(b.dataset.id));
  const mios = s.yo.persona.admin ? null : s.yo.proyectos.find((p) => p.id === s.id)?.permisos || [];
  const d = abrir(`<form id="per-permisos"><div class="cuerpo"><h2>${esc(m.nombre)}</h2><label>${t('Papel')}${selector('rol', m.rol)}</label>
    <fieldset class="permisos"><legend>${t('Qué puede hacer')}</legend>${s.yo.permisos.map(([k, n, x]) => `<label class="opcion-datos"><input type="checkbox" name="p" value="${k}" ${m.permisos.includes(k) ? 'checked' : ''} ${mios && !mios.includes(k) ? 'disabled' : ''}><span><strong>${esc(t(n))}</strong><small>${esc(t(x))}</small></span></label>`).join('')}</fieldset></div>
    <div class="pie-dialogo"><button type="button" class="btn" data-accion="cerrar-dialogo">${t('Cancelar')}</button><button class="btn primario" value="ok">${t('Guardar')}</button></div></form>`);
  const f = d.querySelector('#per-permisos');
  f.rol.addEventListener('change', () => { const base = papel(f.rol.value)[2]; f.querySelectorAll('[name=p]:not(:disabled)').forEach((x) => { x.checked = base.includes(x.value); }); });
  f.addEventListener('submit', async (e) => {
    e.preventDefault();
    const permisos = [...f.querySelectorAll('[name=p]:checked')].map((x) => x.value);
    try { s.miembros = (await api(ruta(`/${m.id}`), { metodo: 'PUT', datos: { rol: f.rol.value, permisos } })).miembros; cerrar(); pintar(); avisar(t('Guardado.'), 'ok'); } catch (x) { avisar(x.message, 'error'); }
  });
};
acciones['per-quitar'] = async (b) => {
  const m = s.miembros.find((x) => x.id === Number(b.dataset.id));
  if (!(await confirmar(t('¿Quitar a {n} del proyecto?', { n: m.nombre }), t('Quitar'), t('Deja de verlo ahora mismo. Lo que hizo se queda, con su nombre.')))) return;
  await api(ruta(`/${m.id}`), { metodo: 'DELETE' });
  s.miembros = s.miembros.filter((x) => x.id !== m.id);
  pintar();
};
