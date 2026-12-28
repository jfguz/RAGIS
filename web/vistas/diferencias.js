// RAGIS · Revisión › PRISMA: qué cambió desde que se congeló el protocolo, cuándo y por qué, y lo que no coincide y nadie ha explicado.
import { api, aviso, dia, enDocumento, entero, esc, externo, ico, IDIOMA, menu, t } from '../js/base.js';

const en = (par) => esc(par[IDIOMA] || par.es);
const escrito = (x) => (x.trim() ? esc(x).replaceAll('\n', '<br>') : '—');
const fila = (c) => `<tr><td>${dia(c.fecha)}</td><td>${en(c.que)}${c.decididos ? `<p class="sin-margen tenue pequeno">${t('{n} registros ya decididos', { n: entero(c.decididos) })}</p>` : ''}</td><td>${escrito(c.antes)}</td><td>${escrito(c.ahora)}</td><td>${c.motivo.trim() ? escrito(c.motivo) : `<span class="tenue">${t('No se anotó.')}</span>`}</td></tr>`;

/** Lo que hay que mirar: no se afirma que sea un cambio, solo que el protocolo no lo dice así. */
function repasar(x) {
  const lista = (titulo, v) => (v.length ? `<li>${titulo} ${v.join('; ')}.</li>` : '');
  return aviso(`<strong>${t('Para repasar: el protocolo no lo dice así')}</strong><ul class="lista pequeno">
    ${lista(t('Criterios de la revisión que no están con esas palabras:'), x.criterios.map((c) => `«${esc(c)}»`))}
    ${lista(t('Bases o fuentes que no se nombran:'), x.bases.map((b) => esc(t(b))))}
    ${lista(t('Instrumento de riesgo de sesgo que no se nombra:'), x.instrumento ? [en(x.instrumento)] : [])}
    ${lista(t('Apartados del protocolo cambiados y sin guardar en una versión:'), x.sin_guardar.map(en))}</ul>
    <p class="pequeno">${t('Si es un cambio, corrige el apartado en el prerregistro y guarda una versión con su motivo: entonces sale en la tabla.')} <a href="#proyecto/prerregistro">${t('Ir al prerregistro')}</a></p>`);
}

export default async function diferencias(c, r) {
  const titulo = `<h2>${t('Diferencias con el protocolo')}</h2>`;
  let d;
  try { d = await api(`/api/revisiones/${r.id}/diferencias`); } catch (e) { c.innerHTML = `${titulo}${aviso(esc(e.message), 'error')}`; return; }
  const p = d.protocolo;
  if (!p) {
    c.innerHTML = `${titulo}<p class="tenue pequeno">${t('Cuando guardes una versión del prerregistro con la plantilla de revisión, aquí saldrá qué cambió desde entonces, con su fecha y su motivo (PRISMA 2020, punto 24c).')} <a href="#proyecto/prerregistro">${t('Ir al prerregistro')}</a></p>`;
    return;
  }
  c.innerHTML = `<div class="panel-cabeza">${titulo}${menu(`${ico('bajar')}${t('Descargar')}`, enDocumento((f) => `/api/revisiones/${r.id}/diferencias/exportar?formato=${f}&idioma=${IDIOMA}`), 'btn', 'derecha')}</div>
    <p class="tenue pequeno">${t('El protocolo quedó fijado el {f}, versión {n}.', { f: dia(p.creado), n: p.numero })} ${p.enlace ? externo(p.enlace, esc(p.enlace)) : ''}</p>
    ${d.repasar ? repasar(d.repasar) : ''}
    ${d.cambios.length ? `<div class="tabla-caja"><table class="tabla compacta"><thead><tr>${['Fecha', 'Qué cambió', 'Antes', 'Ahora', 'Motivo'].map((x) => `<th scope="col">${t(x)}</th>`).join('')}</tr></thead><tbody>${d.cambios.map(fila).join('')}</tbody></table></div>` : `<p>${t('Desde entonces no hay ningún cambio anotado.')}</p>`}`;
}
