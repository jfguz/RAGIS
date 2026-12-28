// RAGIS · Preguntar a fondo: qué dice cada artículo de la biblioteca sobre la pregunta, con su frase literal y su página.
import { api, avisar, celdaCsv, descargarTexto, enlaceDoi, esc, externo, ico, t, tn, tServidor } from './base.js';
import { seguir } from './dialogos.js';
import { htmlFases } from './piezas.js';

/** Empieza a leer los artículos uno a uno. `alCambiar` recibe el turno en cada paso. */
export async function preguntarAFondo(turno, documentos, alCambiar) {
  const { tarea } = await api('/api/preguntar/a-fondo', { metodo: 'POST', datos: { pregunta: turno.pregunta, documentos } });
  Object.assign(turno, { fase: 'afondo', tarea });
  alCambiar(turno);
  return new Promise((listo) => {
    seguir(tarea.id, async (x) => {
      turno.fase = '';
      if (x.estado === 'terminada') {
        try {
          const { preguntas } = await api(`/api/preguntas/${x.resultado.pregunta}`);
          Object.assign(turno, preguntas.find((p) => p.id === x.resultado.pregunta));
        } catch (e) { turno.error = e.message; }
        if (!document.querySelector('#turnos')) avisar(t('La respuesta a fondo está lista en Preguntar.'));
      } else turno.error = x.estado === 'error' ? tServidor(x.mensaje) : t('Parada. Puedes volver a preguntar.');
      delete turno.tarea;
      listo(turno);
    }, (x) => { turno.tarea = x; alCambiar(turno); }, { callada: true });
  });
}

export const htmlAvance = (x) => `${x.fases ? htmlFases(x.fases, x.fase) : ''}<p class="tenue pequeno" role="status">${esc(tServidor(x.mensaje || ''))}</p><progress max="100" value="${x.progreso || 0}" aria-label="${t('Artículos leídos')}"></progress>
  <p class="tenue muy-pequeno">${t('Puedes seguir usando RAGIS mientras tanto: la respuesta quedará guardada aquí.')}</p>`;

const nota = (f) => (f.segunda_mano ? `<span class="estado aviso" title="${t('Esa frase cuenta lo que encontraron otros: ve al original antes de citarla.')}">${ico('info')}${t('citando a otros')}</span>` : '');

/** Lo que dijo cada artículo, los que solo hablan de algo cercano y los que se leyeron sin encontrar nada. */
export function htmlArticulos(x, i) {
  const d = x.detalle;
  if (!d?.leidos) return '';
  const contestan = d.articulos.filter((a) => !a.cerca);
  const cerca = d.articulos.filter((a) => a.cerca);
  const lista = (v) => `<ol class="lista-aportes">${v.map((a) => `<li value="${a.n}"><p><strong>${esc(a.cita)}</strong> <span class="tenue pequeno">${esc(a.titulo)}</span></p>
      ${a.dice ? `<p>${ico('chispa')} ${esc(a.dice)}</p>` : `<p class="tenue pequeno">${t('No se pudo confirmar un resumen de este artículo: lee sus palabras.')}</p>`}
      ${a.frases.map((f, k) => `<blockquote class="frase-fuente">${esc(f.texto)}</blockquote><div class="fila"><button class="btn mini" data-accion="preg-literal" data-i="${i}" data-n="${a.n}" data-k="${k}">${ico('doc')}${t('Ver')}${f.pagina ? ` · ${t('p.')} ${f.pagina}` : ''}</button>${nota(f)}${k === a.frases.length - 1 && a.doi ? externo(enlaceDoi(a.doi), 'DOI', 'btn mini fantasma') : ''}</div>`).join('')}</li>`).join('')}</ol>`;
  return `<section class="aportes" aria-label="${t('Qué dice cada artículo')}">
    <div class="fila"><h3>${t('Qué dice cada artículo')}</h3><span class="crece"></span>${d.articulos.length ? `<button class="btn mini fantasma" data-accion="preg-tabla" data-i="${i}">${ico('tabla')}${t('Descargar como tabla')}</button>` : ''}</div>
    <p class="tenue pequeno">${t('{a} de los {n} artículos leídos dicen algo de esto.', { a: contestan.length, n: d.leidos })}${d.de > d.leidos ? ` ${t('Otros {n} no se leyeron: son los que menos se parecen a la pregunta.', { n: d.de - d.leidos })}` : ''}</p>
    ${d.concretas ? `<p class="tenue pequeno">${t('Pides un dato de un estudio concreto: al encontrarlo, RAGIS deja de buscarlo en los demás. Mira que sea ese estudio.')}</p>` : ''}
    ${d.partes?.length ? `<p class="tenue pequeno">${t('Pedías varias cosas: vale el artículo que trata una. {x}', { x: d.partes.map((p) => `«${esc(p)}»`).join(' · ') })}</p>` : ''}
    ${lista(contestan)}
    ${cerca.length ? `<details><summary>${tn(cerca.length, 'artículo habla de algo cercano, pero no contesta', 'artículos hablan de algo cercano, pero no contestan')}</summary>${lista(cerca)}</details>` : ''}
    ${d.sin_nada.length ? `<details><summary>${tn(d.sin_nada.length, 'artículo leído no dice nada de esto', 'artículos leídos no dicen nada de esto')}</summary><ul class="lista">${d.sin_nada.map((a) => `<li><a href="#documento/${a.doc_id}">${esc(a.cita)}</a> <span class="tenue pequeno">${esc(a.titulo)}${a.falta?.length ? ` · ${t('no habla de: {x}', { x: esc(a.falta.join(', ')) })}` : ''}</span></li>`).join('')}</ul></details>` : ''}</section>`;
}

export function descargarTabla(x) {
  const filas = [[t('Artículo'), t('Título'), 'DOI', t('Qué dice'), t('Frase literal'), t('Página'), t('Citando a otros'), t('Contesta')], ...x.detalle.articulos.flatMap((a) => a.frases.map((f, k) => [a.cita, a.titulo, a.doi, k ? '' : a.dice, f.texto, f.pagina, f.segunda_mano ? t('sí') : '', a.cerca ? t('no, habla de algo cercano') : t('sí')])), ...x.detalle.sin_nada.map((a) => [a.cita, a.titulo, '', a.falta?.length ? t('no habla de: {x}', { x: a.falta.join(', ') }) : t('no dice nada de esto'), '', '', '', t('no')])];
  descargarTexto('a-fondo.csv', `\ufeff${filas.map((f) => f.map(celdaCsv).join(',')).join('\r\n')}\r\n`, 'text/csv');
}
