// RAGIS · documentos elegidos en la Biblioteca: sirven para preguntar, comparar o exportar solo sobre ellos.
import { api, recuerdo, t, tn } from './base.js';

export const seleccion = new Set(JSON.parse(localStorage.getItem(recuerdo('seleccion')) || '[]'));
const oyentes = [];
export const alCambiar = (f) => { oyentes.push(f); f(); };
const guardar = () => { localStorage.setItem(recuerdo('seleccion'), JSON.stringify([...seleccion])); oyentes.forEach((f) => f()); };
export function elegir(ids, si = true) { ids.forEach((i) => (si ? seleccion.add(i) : seleccion.delete(i))); guardar(); }
export function limpiar() { seleccion.clear(); guardar(); }

/** Dónde se usan esos documentos, para decirlo antes de borrarlos. Vacío si en ningún sitio. */
export async function dondeSeUsan(ids) {
  const u = await api(`/api/documentos/usos?ids=${ids.join(',')}`).catch(() => ({}));
  const v = [
    u.tesis && t('Se usa {n} en tu investigación: allí quedará su título, con el aviso de que ya no está.', { n: tn(u.tesis, 'vez', 'veces') }),
    u.matrices && t('Sale de {n}, con lo que hayas corregido en su fila.', { n: tn(u.matrices, 'matriz', 'matrices') }),
    u.codificados && (u.codificados === 1 ? t('Se pierde un recorte con código.') : t('Se pierden {n} recortes con código.', { n: u.codificados })),
  ].filter(Boolean);
  return v.length ? `${v.join(' ')} ` : '';
}
