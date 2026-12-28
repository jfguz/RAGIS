// RAGIS · Una frase que dice más que su fuente: en qué se pasa y cómo decirla sin pasarse. La usan «Mientras escribes» y los informes.
import { $$, api, esc, ico, t } from '../js/base.js';
import { acciones } from '../js/dialogos.js';

const CLASES = {
  causa: 'Dice que una cosa produce la otra, y la fuente solo encontró que van juntas.',
  certeza: 'Lo dice con más seguridad, o de más gente, que la fuente.',
  grupo: 'La fuente lo encontró en otras personas o en otro lugar.',
  cifra: 'La cifra no es la de la fuente.',
  contrario: 'La fuente dice lo contrario.',
  alcance: 'Afirma algo que la fuente no da.',
  no_trata: 'La fuente habla de otra cosa.',
};
const vistos = new Map();
const claveDe = (d) => `${d.frase}|${d.doc}`;

function dibujo(m, d) {
  if (!m) return `<button class="btn mini suave" data-accion="matizar" data-frase="${esc(d.frase)}" data-doc="${d.doc}" data-apoyo="${esc(d.apoyo || '')}" data-cita="${esc(d.cita || '')}">${ico('balanza')}${t('Cómo decirlo sin pasarse')}</button>`;
  if (m.buscando) return `<p class="tenue pequeno">${t('Comparando la frase con su fuente…')}</p><progress aria-label="${t('Avance')}"></progress>`;
  if (m.error) return `<p class="pequeno error">${esc(m.error)}</p>`;
  const cita = d.cita ? ` (${d.cita.replace(/^\(|\)$/g, '')})` : '';
  const lista = m.nueva && `${m.nueva.replace(/[.\s]+$/, '')}${cita}.`;
  return `<p class="pequeno">${ico('balanza')} <strong>${t(CLASES[m.clase] || CLASES.alcance)}</strong></p>${m.nueva
    ? `<p class="pequeno tenue">${t('La fuente sí permite decir:')}</p><p class="texto">${esc(lista)}</p><div class="fila"><button class="btn mini" data-accion="copiar" data-texto="${esc(lista)}">${ico('copiar')}${t('Copiar la frase')}</button><span class="tenue muy-pequeno">${t('Propuesta de la IA, comprobada con el mismo pasaje: léelo antes de usarla.')}</span></div>`
    : `<p class="pequeno">${m.fuente ? `${t('Lo que dice:')} ${esc(m.fuente)} ` : ''}${t('No encontré una forma de decirlo que esta fuente respalde. Busca otra fuente, o quita la frase.')}</p>`}`;
}

/** El botón, o lo que ya se propuso para esa frase y ese artículo. */
export const matiz = (d) => `<div class="matiz" data-clave="${esc(claveDe(d))}" aria-live="polite">${dibujo(vistos.get(claveDe(d)), d)}</div>`;

Object.assign(acciones, {
  matizar: async (b) => {
    const d = { ...b.dataset };
    // el panel puede volver a dibujarse mientras tanto: se busca cada vez la caja de esa frase
    const poner = (m) => {
      vistos.set(claveDe(d), m);
      $$('.matiz').filter((x) => x.dataset.clave === claveDe(d)).forEach((x) => { x.innerHTML = dibujo(m, d); });
    };
    poner({ buscando: true });
    let m;
    try { m = await api('/api/escribir/matizar', { datos: { frase: d.frase, doc_id: Number(d.doc), apoyo: d.apoyo } }); } catch (e) { m = { error: e.message }; }
    poner(m);
  },
});
