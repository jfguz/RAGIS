// RAGIS · Poner las citas en un Word: qué citas tiene el documento y cómo cambiarlas. Son campos, como las de Zotero.
import { $, api, aviso, esc, ico, t, tn, tServidor } from '../js/base.js';

export const esWord = (archivo) => !!archivo && /\.docx$/i.test(archivo.name);

/** Las casillas que solo valen para un Word. */
export const opciones = () => `<fieldset class="permisos"><legend class="oculto-visual">${t('Opciones para Word')}</legend>
    <label class="opcion-datos"><input type="checkbox" name="vivas" checked><span>${t('Citas que se pueden cambiar después')}<small class="tenue">${t('Se leen como texto normal y llevan dentro qué obra citan, con el mismo formato que usa Zotero. Sin marcar, quedan como texto corriente.')}</small></span></label>
    <label class="opcion-datos"><input type="checkbox" name="lista" checked><span>${t('Añadir la lista de referencias si no la tiene')}</span></label>
    <label class="opcion-datos"><input type="checkbox" name="escritas"><span>${t('Convertir también las que escribiste a mano')}<small class="tenue">${t('Como «(Soto, 2020)» o «Soto y Vega (2020)». Solo si no hay duda de qué obra de tu biblioteca es.')}</small></span></label>
    <label class="opcion-datos" hidden><input type="checkbox" name="a_mano"><span>${t('Volver a escribir las que cambiaste a mano')}</span></label></fieldset>`;

const formulario = (archivo, campos = {}) => {
  const d = new FormData();
  Object.entries(campos).forEach(([k, v]) => d.append(k, v));
  d.append('archivo', archivo);
  return d;
};

/** Mira el documento al elegirlo: cuántas citas tiene, en qué estilo y cuáles no están en la biblioteca. */
export async function mirar(archivo, form, caja) {
  caja.innerHTML = `<p class="tenue">${t('Mirando el documento…')}</p>`;
  let v;
  try {
    v = await api('/api/citar/word/mirar', { formulario: formulario(archivo) });
  } catch (e) {
    if (form.archivo.files[0] === archivo) caja.innerHTML = aviso(esc(e.message), 'error');
    return;
  }
  // puede haber elegido otro mientras tanto
  if (!caja.isConnected || form.archivo.files[0] !== archivo) return;
  const vivas = v.citas.length;
  const fuera = v.obras.filter((o) => !o.en_biblioteca);
  const cambiadas = v.citas.filter((c) => c.estado === 'a_mano').length;
  const quietas = v.citas.filter((c) => c.estado === 'quieta');
  form.a_mano.closest('label').hidden = !cambiadas;
  $('.btn.primario span', form).textContent = vivas ? t('Actualizar las citas') : t('Poner las citas');
  const partes = [vivas ? `<strong>${tn(vivas, 'cita que se puede cambiar', 'citas que se pueden cambiar')}</strong>${v.estilo.nombre ? `, ${t('en {e}', { e: esc(v.estilo.nombre) })}` : ''}` : '', v.con_clave ? tn(v.con_clave, 'cita con clave por poner', 'citas con clave por poner') : ''].filter(Boolean);
  caja.innerHTML = aviso(`${partes.length ? t(partes.length > 1 ? 'Este documento tiene {a} y {b}.' : 'Este documento tiene {a}.', { a: partes[0], b: partes[1] }) : t('Este documento no tiene citas que RAGIS reconozca. Escríbelas con su clave o marca la casilla de las escritas a mano.')}
    ${cambiadas ? `<br>${tn(cambiadas, 'cita la cambiaste a mano: se queda como está', 'citas las cambiaste a mano: se quedan como están')}.` : ''}
    ${fuera.length ? `<details><summary>${tn(fuera.length, 'obra citada no está en tu biblioteca', 'obras citadas no están en tu biblioteca')}</summary><p class="tenue">${t('Se citan igual, con los datos que lleva el documento.')}</p><ul class="lista">${fuera.map((o) => `<li><strong>${esc(o.cita)}</strong> <span class="tenue">${esc(o.titulo)}</span></li>`).join('')}</ul></details>` : ''}
    ${quietas.length ? `<details><summary>${tn(quietas.length, 'cita no se puede tocar', 'citas no se pueden tocar')}</summary><ul class="lista">${quietas.map((c) => `<li>${esc(c.antes)}: ${esc(tServidor(c.motivo))}</li>`).join('')}</ul></details>` : ''}
    ${v.desconocidas.length ? `<br>${t('Claves que no están en tu biblioteca:')} ${v.desconocidas.map((x) => `<code>@${esc(x.clave)}</code>`).join(' ')}` : ''}
    ${v.avisos.map((x) => `<br>${esc(tServidor(x))}`).join('')}`, partes.length ? 'info' : '');
}

export const poner = (archivo, form, estilo) => {
  const si = (n) => (form[n].checked ? 'si' : '');
  return api('/api/citar/word', { formulario: formulario(archivo, { ...estilo, a_mano: si('a_mano'), escritas: si('escritas'), lista: si('lista') }) });
};

/** Por qué una cita se quedó como estaba. */
export const estado = (c) => (!c.estado || c.estado === 'viva' ? '' : `<br><small class="tenue">${esc(tServidor(c.motivo))}</small>`);

/** Qué hacer con el documento que se bajó, en cada programa. */
export const despues = () => `<details><summary>${t('Cómo seguir con este documento')}</summary><ul class="lista-puntos">
    <li><strong>Word:</strong> ${t('ábrelo y sigue escribiendo. Para cambiar de estilo o añadir citas con clave, guárdalo y vuelve a subirlo aquí. Si tienes Zotero, su botón «Refresh» también las entiende.')}</li>
    <li><strong>LibreOffice:</strong> ${t('ábrelo y guárdalo siempre como .docx. Si lo guardas como .odt, las citas dejan de poderse cambiar.')}</li>
    <li><strong>Google Docs:</strong> ${t('al subirlo, las citas pasan a ser texto corriente. Escribe allí con claves, como [@soto2020], baja el documento como .docx y ponlas aquí al final.')}</li></ul>
    <p class="tenue">${ico('info')} ${t('El formato sigue la norma de Word y la documentación de Zotero, pero todavía no se ha probado con Word ni con LibreOffice: comprueba el resultado y guarda una copia del original.')}</p></details>`;
