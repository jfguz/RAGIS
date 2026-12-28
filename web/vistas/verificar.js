// RAGIS · Verificar: un manuscrito entero contra sus fuentes, una frase suelta, o una lista de referencias y DOI.
import { $, api, autoria, aviso, avisar, cabecera, enDocumento, enlaceDoi, esc, externo, fecha, ico, IDIOMA, menu, t, tn, tServidor, vacio, deLaPestana, pestanas } from '../js/base.js';
import { adondeVa } from '../js/compartido.js';
import { acciones, confirmar, seguir } from '../js/dialogos.js';
import { cerrarFuente, mostrarFuente } from '../js/fuente.js';
import { seleccion } from '../js/seleccion.js';
import { htmlProgreso } from '../js/piezas.js';
import { guia, informe as informeDeBorrador, tribunal } from './borradores.js';
import citar from './citar.js';
import escribir, { salir as dejarDeEscribir } from './escribir.js';
import { cuentas } from './cuentas.js';
import { matiz } from './matiz.js';
import { empezar as revisores, ronda, salir as dejarRevisores } from './revisores.js';

const s = { parte: 'citas', pestana: 'manuscrito', v: null, filtro: '', frase: '', pasajes: [], texto: '', dois: null };
const PESTANAS = [['manuscrito', 'Un manuscrito'], ['escribir', 'Mientras escribes'], ['citar', 'Poner las citas'], ['guia', 'Guía de reporte'], ['tribunal', 'Tribunal'], ['revisores', 'Revisores'], ['frase', 'Una frase'], ['referencias', 'Referencias y DOI']];
const ESTADOS = {
  contradice: ['error', 'alerta', 'La fuente dice otra cosa'], no_consta: ['aviso', 'alerta', 'No se encontró en la fuente'], sin_referencia: ['aviso', 'alerta', 'No está en la lista de referencias'],
  sin_texto: ['', 'info', 'No tienes el texto del artículo'], sin_comprobar: ['', 'info', 'Sin comprobar'], respalda: ['ok', 'ok', 'La fuente lo dice'],
};

export default async function verificar(v, arg) {
  const [p, id] = (arg || '').split('/');
  if (PESTANAS.some(([k]) => k === p)) s.pestana = p;
  v.classList.add('ancha');
  if (s.pestana === 'manuscrito' && /^\d+$/.test(id || '')) { s.v = await api(`/api/manuscritos/${id}`); s.filtro = ''; s.parte = s.v.citas.length ? 'citas' : 'biblioteca'; informe(v); return; }
  if (/^(guia|tribunal)$/.test(s.pestana) && /^\d+$/.test(id || '')) { await informeDeBorrador(v, id); return; }
  if (s.pestana === 'revisores' && /^\d+$/.test(id || '')) { await ronda(v, id); return; }
  v.innerHTML = cabecera(t('Verificar'), t('Pon a prueba tu texto antes de que lo hagan otros, y pon las citas en el estilo que te pidan.')) + `
    ${pestanas(PESTANAS, s.pestana, 'ver-pestana', 'ver-cuerpo')}<div ${deLaPestana('ver-cuerpo', s.pestana)}></div>`;
  dejarDeEscribir();
  await ({ manuscrito, escribir, citar, guia, tribunal, revisores, frase, referencias })[s.pestana]($('#ver-cuerpo'), id);
}
export const salir = () => { dejarDeEscribir(); dejarRevisores(); cerrarFuente($('#lectura')); };

// ------------------------------------------------------------------ manuscrito
async function manuscrito(c) {
  const [{ informes }, va] = await Promise.all([api('/api/manuscritos'), adondeVa()]);
  c.innerHTML = `<form id="form-man" class="panel"><h2>${t('Comprobar un manuscrito')}</h2><p class="tenue">${t('Busca cada cita del texto en tu biblioteca, lee el artículo citado y dice si respalda la frase. También revisa los DOI, las retractaciones y las referencias que sobran o faltan.')} ${va}</p>
      <div class="formulario"><label>${t('Manuscrito')}<input type="file" name="archivo" required accept=".docx,.odt,.md,.qmd,.tex,.txt,.pdf"><small class="tenue">${t('Word (con citas de Zotero también), OpenDocument, Markdown, Quarto, LaTeX, texto o PDF')}</small></label><label>${t('Archivo .bib, si lo usas')}<input type="file" name="bib" accept=".bib"></label>
      <label class="en-linea ancho"><input type="checkbox" name="internet" checked>${t('Comprobar también los DOI en Crossref (solo se envían los DOI y los títulos de la lista de referencias)')}</label>
      <label class="en-linea ancho"><input type="checkbox" name="biblioteca"><span>${t('Buscar además, en toda mi biblioteca, qué respalda y qué contradice cada afirmación')} <small class="tenue">${t('Unos 20 segundos por frase. Sirve también para un borrador sin citas.')}</small></span></label></div><div class="barra espacio-arriba"><button class="btn primario">${ico('escudo')}${t('Comprobar')}</button></div><div id="ver-progreso" class="progreso-matriz"></div></form>
    <h2>${t('Informes anteriores')}</h2>${informes.length ? `<ul class="lista panel">${informes.map((x) => `<li><div class="fila"><a class="crece" href="#verificar/manuscrito/${x.id}"><strong>${esc(x.archivo)}</strong></a><span class="tenue pequeno">${fecha(x.fecha)}</span><button class="btn mini fantasma icono" data-accion="ver-borrar" data-id="${x.id}" aria-label="${t('Borrar')}">${ico('borrar')}</button></div><div class="tenue pequeno">${deAfirmaciones(x.resumen)}${x.resumen.afirmaciones && !x.resumen.citas ? '' : `${tn(x.resumen.citas, 'cita', 'citas')} · ${t('{n} respaldadas', { n: x.resumen.respalda })}${x.resumen.no_consta + x.resumen.contradice ? ` · <strong>${t('{n} por revisar', { n: x.resumen.no_consta + x.resumen.contradice })}</strong>` : ''}`}</div></li>`).join('')}</ul>` : `<p class="tenue">${t('Aquí quedarán los informes de cada manuscrito.')}</p>`}`;
  $('#form-man').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    const d = new FormData();
    d.append('archivo', f.archivo.files[0]);
    if (f.bib.files[0]) d.append('bib', f.bib.files[0]);
    d.append('internet', f.internet.checked ? '1' : '0');
    d.append('biblioteca', f.biblioteca.checked ? '1' : '0');
    const b = $('.btn.primario', f);
    b.disabled = true;
    try {
      const { tarea } = await api('/api/manuscritos', { formulario: d });
      seguir(tarea, (x) => { b.disabled = false; if (x.resultado?.informe && location.hash.startsWith('#verificar')) location.hash = `#verificar/manuscrito/${x.resultado.informe}`; },
        (x) => { const p = $('#ver-progreso'); if (p) p.innerHTML = htmlProgreso(x); });
    } catch (err) { b.disabled = false; avisar(err.message, 'error'); }
  });
}

const deAfirmaciones = (r) => (r.afirmaciones ? `${tn(r.afirmaciones, 'afirmación', 'afirmaciones')}${r.con_contrario ? ` · ${t('{n} con algún artículo en contra', { n: r.con_contrario })}` : ''}${r.citas ? ' · ' : ''}` : '');
function informe(v) {
  const { v: x } = s;
  const r = x.resumen;
  const cifra = (k, n, tipo) => (r[k] ? `<button class="btn mini ${s.filtro === k ? 'suave' : ''}" data-accion="ver-filtro" data-k="${k}"><span class="estado ${tipo}">${r[k]}</span>${t(n)}</button>` : '');
  const comprobables = r.respalda + r.contradice + r.no_consta;
  v.innerHTML = `<a class="migas" href="#verificar/manuscrito">${ico('atras')}${t('Verificar')}</a>${cabecera(x.archivo, `${fecha(x.fecha)} · ${deAfirmaciones(r)}${r.citas || !r.afirmaciones ? `${tn(r.citas, 'cita', 'citas')} · ${tn(r.referencias, 'referencia', 'referencias')}` : ''}`, menu(`${ico('bajar')}${t('Guardar el informe')}`, `<p class="rotulo-menu"><strong>${t('Cuaderno de evidencia')}</strong><small>${t('Un anexo: cada frase con su artículo, su página y las palabras exactas')}</small></p>` + enDocumento((f) => `/api/manuscritos/${x.id}/informe?formato=cuaderno-${f}&idioma=${IDIOMA}`, 'tesis') + `<hr><p class="rotulo-menu"><strong>${t('El informe')}</strong></p>` + ['html', 'csv'].map((f) => `<a class="opcion" href="/api/manuscritos/${x.id}/informe?formato=${f}&idioma=${IDIOMA}" download>${ico('bajar')}<span>${f === 'html' ? t('Página para leer o imprimir') : t('Tabla (CSV)')}</span></a>`).join(''), 'btn', 'derecha'))}
    <div class="panel">${r.afirmaciones ? `<p>${t('De {n} afirmaciones, {a} tienen respaldo en tu biblioteca, {b} no lo tienen y en {c} algún artículo dice lo contrario.', { n: r.miradas, a: r.miradas - r.sin_respaldo, b: r.sin_respaldo, c: r.con_contrario })}</p>` : ''}${r.afirmaciones && !r.citas ? '' : comprobables ? `<p>${t('De las {n} citas que se pudieron comprobar, {a} dicen lo que tu texto afirma.', { n: comprobables, a: r.respalda })}</p>` : `<p>${t('No se pudo comprobar ninguna cita: no tienes el texto de los artículos citados.')}</p>`}
      <div class="fila">${cifra('contradice', 'la fuente dice otra cosa', 'error')}${cifra('no_consta', 'no se encontró en la fuente', 'aviso')}${cifra('sin_referencia', 'sin entrada en la lista', 'aviso')}${cifra('sin_texto', 'sin el texto del artículo', '')}${cifra('respalda', 'respaldadas', 'ok')}${s.filtro ? `<button class="btn mini fantasma" data-accion="ver-filtro" data-k="">${t('Ver todas')}</button>` : ''}</div></div>
    ${cuentas(x.cuentas)}
    ${r.afirmaciones ? `${pestanas([...(r.citas ? [['citas', 'Lo que citas']] : []), ['biblioteca', 'Lo que dice tu biblioteca']], s.parte, 'ver-parte', 'ver-citas', { clase: 'espacio-arriba' })}` : ''}
    <div class="dos-paneles espacio-arriba"><section class="panel-lista" ${r.afirmaciones ? deLaPestana('ver-citas', s.parte) : 'id="ver-citas"'}></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  if (s.parte === 'biblioteca' && r.afirmaciones) segunBiblioteca(); else citas();
}
function segunBiblioteca() {
  const { afirmaciones: l, resumen: r } = s.v;
  const fuente = (f, i, k, j) => `<div class="evidencia"><blockquote class="frase-fuente">${esc(f.apoyo)}</blockquote><div class="fila"><button class="btn mini" data-accion="ver-evidencia" data-i="${i}" data-k="${k}" data-j="${j}">${ico('doc')}${esc(f.cita)}${f.pagina ? ` · ${t('p.')} ${f.pagina}` : ''}</button>${f.citada ? `<span class="estado">${t('ya la citas')}</span>` : ''}${k === 'respaldos' && !f.citada ? `<button class="btn mini fantasma" data-accion="copiar" data-texto="(${esc(f.cita)})">${ico('copiar')}${t('Copiar la cita')}</button>` : ''}</div></div>`;
  const una = (a, i) => `<article class="resultado"><div class="texto">${esc(a.frase)}</div>${a.contrarios.length ? `<p class="pequeno error"><strong>${t('Dice lo contrario:')}</strong></p>${a.contrarios.map((f, j) => fuente(f, i, 'contrarios', j)).join('')}` : ''}${a.respaldos.length ? `${a.contrarios.length ? `<p class="pequeno"><strong>${t('La respalda:')}</strong></p>` : ''}${a.respaldos.map((f, j) => fuente(f, i, 'respaldos', j)).join('')}` : `<div class="pie-resultado"><a class="btn mini" href="#literatura/${encodeURIComponent(a.frase.replace(/\s*[([][^()[\]]*[)\]]/g, '').slice(0, 300))}">${ico('mundo')}${t('Buscar artículos sobre esto')}</a></div>`}</article>`;
  const de = (f) => l.map((a, i) => [a, i]).filter(([a]) => f(a));
  const bloque = (tipo, icono, titulo, nota, v, cerrado) => (v.length ? `<h2><span class="estado ${tipo}">${ico(icono)}${v.length}</span> ${titulo}</h2><p class="tenue pequeno">${nota}</p>${cerrado ? `<details><summary>${t('Ver las {n}', { n: v.length })}</summary>` : ''}${v.map(([a, i]) => una(a, i)).join('')}${cerrado ? '</details>' : ''}` : '');
  $('#ver-citas').innerHTML = `${r.miradas < r.afirmaciones ? aviso(t('Se miraron {a} de {b} afirmaciones.', { a: r.miradas, b: r.afirmaciones }), 'info') : ''}
    ${bloque('error', 'alerta', t('Algún artículo tuyo dice lo contrario'), t('Léelos antes de que lo haga el tribunal: puede que haya que matizar la frase o explicar por qué difieren.'), de((a) => a.contrarios.length))}
    ${bloque('aviso', 'alerta', t('Nada en tu biblioteca las respalda'), t('Puede que falte la fuente, o que sea una idea tuya: dilo así en el texto.'), de((a) => !a.contrarios.length && !a.respaldos.length))}
    ${bloque('info', 'info', t('Tienes un respaldo que no citas'), t('Artículos de tu biblioteca que dicen lo mismo que la frase.'), de((a) => !a.contrarios.length && a.respaldos.some((f) => !f.citada)))}
    ${bloque('ok', 'ok', t('Con el respaldo que ya citas'), '', de((a) => !a.contrarios.length && a.respaldos.length && a.respaldos.every((f) => f.citada)), true)}`;
}
function citas() {
  const { v: x } = s;
  const grupos = Object.keys(ESTADOS).filter((k) => !s.filtro || k === s.filtro);
  const refs = x.referencias || [];
  const bloque = (titulo, l, f) => (l.length && !s.filtro ? `<h2>${titulo} <span class="tenue">${l.length}</span></h2><ul class="lista panel pequeno">${l.map((r) => `<li>${f(r)}</li>`).join('')}</ul>` : '');
  const ref = (r) => `${esc(r.texto)}${r.nota ? `<div class="tenue">${esc(tServidor(r.nota))}</div>` : ''}${r.doi ? ` ${externo(enlaceDoi(r.doi), esc(r.doi))}` : ''}`;
  $('#ver-citas').innerHTML = grupos.map((k) => {
    const l = (x.citas || []).map((c, i) => [c, i]).filter(([c]) => c.estado === k);
    if (!l.length) return '';
    const [tipo, icono, n] = ESTADOS[k];
    const cuerpo = l.map(([c, i]) => `<article class="resultado ${c.doc_id ? 'pulsable' : ''}"><div class="texto">${esc(c.frase)}</div><div class="meta"><strong>${esc(c.cita)}</strong>${c.motivo ? ` · ${esc(t(c.motivo))}` : ''}</div>${c.apoyo ? `<blockquote class="frase-fuente">${esc(c.apoyo)}</blockquote>` : ''}
      <div class="pie-resultado">${c.doc_id ? `<button class="btn mini" data-accion="ver-fuente" data-i="${i}">${ico('lupa-doc')}${t('Ver en el artículo')}${c.pagina ? ` · ${t('p.')} ${c.pagina}` : ''}</button>` : ''}${k === 'no_consta' || k === 'contradice' ? `<button class="btn mini fantasma" data-accion="ver-apoyo" data-i="${i}">${t('Buscar otro apoyo en mi biblioteca')}</button>` : ''}</div>${c.doc_id && (k === 'no_consta' || k === 'contradice') ? matiz({ frase: c.frase, doc: c.doc_id, apoyo: c.apoyo, cita: c.cita }) : ''}</article>`).join('');
    return `<h2><span class="estado ${tipo}">${ico(icono)}${l.length}</span> ${t(n)}</h2>${k === 'respalda' && !s.filtro ? `<details><summary>${t('Ver las {n}', { n: l.length })}</summary>${cuerpo}</details>` : cuerpo}`;
  }).join('') + bloque(t('Retractadas'), refs.filter((r) => r.retractada), ref) + bloque(t('DOI que no existen o son de otra obra'), refs.filter((r) => ['no_existe', 'discrepante'].includes(r.doi_estado)), ref)
    + bloque(t('Crossref no las encuentra: comprueba que existen'), refs.filter((r) => r.doi_estado === 'no_encontrada'), ref)
    + bloque(t('Con datos distintos de los de Crossref'), refs.filter((r) => r.doi_estado === 'parecida' || (r.doi_estado === 'verificado' && r.nota && !r.retractada)), ref)
    + bloque(t('En la lista, pero sin citar'), refs.filter((r) => r.citada === false), ref) + bloque(t('Sin DOI'), refs.filter((r) => !r.doi && !['no_encontrada', 'parecida'].includes(r.doi_estado)), ref) + bloque(t('Hablan de estudios y no citan ninguno'), x.frases_sin_cita || [], esc);
}

// ------------------------------------------------------------------ una frase
function frase(c) {
  c.innerHTML = `<form id="form-frase" class="panel"><label>${t('Una frase de tu texto')}<textarea name="frase" rows="3" required placeholder="${t('El riego por goteo reduce el consumo de agua del viñedo.')}">${esc(s.frase)}</textarea></label><div class="barra espacio-arriba"><button class="btn primario">${ico('buscar')}${t('Qué dice mi biblioteca')}</button><span class="tenue pequeno">${seleccion.size ? t('Solo en {n}.', { n: tn(seleccion.size, 'documento elegido', 'documentos elegidos') }) : t('Busca los pasajes más cercanos y dice de cada uno si la respalda o la contradice.')}</span></div></form>
    <div class="dos-paneles espacio-arriba"><section class="panel-lista" id="ver-pasajes"></section><aside class="panel-lectura" id="lectura" aria-label="${t('Fuente')}" hidden></aside></div>`;
  $('#form-frase').addEventListener('submit', async (e) => {
    e.preventDefault();
    s.frase = e.target.frase.value.trim();
    const p = $('#ver-pasajes');
    const b = $('.btn.primario', e.target);
    b.disabled = true;
    p.innerHTML = `<div class="buscando">${ico('lupa-doc', 'grande')}<p>${t('Leyendo los pasajes más cercanos…')}</p><progress aria-label="${t('Avance')}"></progress></div>`;
    try { const r = await api('/api/apoyo', { datos: { frase: s.frase, documentos: [...seleccion] } }); s.pasajes = r.pasajes; s.resumenFrase = r; } catch (err) { p.innerHTML = aviso(esc(err.message), 'error'); return; } finally { b.disabled = false; }
    pasajes();
  });
  if (s.pasajes.length) pasajes();
  if (s.auto) { s.auto = false; $('#form-frase').requestSubmit(); }
}
function pasajes() {
  const r = s.resumenFrase;
  $('#ver-pasajes').innerHTML = `${r.aviso ? aviso(esc(tServidor(r.aviso)), 'info') : ''}<p><strong>${r.respalda ? t('{n} la respaldan', { n: r.respalda }) : t('Ningún pasaje la respalda')}</strong>${r.contradice ? ` · <strong class="error">${t('{n} la contradicen', { n: r.contradice })}</strong>` : ''}</p>${s.pasajes.map((p, i) => { const [tipo, icono, n] = ESTADOS[p.veredicto] || ESTADOS.sin_comprobar; return `<article class="resultado"><div class="fila"><h3 class="crece"><a href="#documento/${p.doc_id}">${esc(p.titulo)}</a></h3><span class="estado ${tipo}">${ico(icono)}${t(p.veredicto === 'no_consta' ? 'No lo dice' : n)}</span></div><div class="meta">${esc(autoria(p))}${p.pagina ? ` · ${t('p.')} ${p.pagina}` : ''}${p.motivo ? ` · ${esc(t(p.motivo))}` : ''}</div>${p.apoyo ? `<blockquote class="frase-fuente">${esc(p.apoyo)}</blockquote>` : ''}<div class="pie-resultado"><button class="btn mini" data-accion="ver-pasaje" data-i="${i}">${ico('lupa-doc')}${t('Ver en el artículo')}</button><button class="btn mini fantasma" data-accion="copiar" data-texto="(${esc(autoria(p))}${p.pagina ? `, p. ${p.pagina}` : ''})">${ico('copiar')}${t('Cita')}</button></div></article>`; }).join('') || vacio('lupa-doc', t('Nada cercano en tu biblioteca'), t('Ningún pasaje habla de esto. Búscalo en las bases científicas o escribe la frase de otra forma.'), `<a class="btn" href="#literatura/${encodeURIComponent(s.frase)}">${ico('mundo')}${t('Buscar en la literatura')}</a>`)}`;
}

// ------------------------------------------------------------------ referencias y DOI
const DOI = { verificado: ['ok', 'Correcto'], discrepante: ['error', 'No coincide'], no_existe: ['error', 'No existe'], sin_metadatos: ['info', 'Existe, sin datos legibles'], sin_comprobar: ['', 'Sin comprobar'] };
function referencias(c) {
  c.innerHTML = `<form id="form-dois" class="panel"><label>${t('Pega tu lista de referencias o unos DOI')}<textarea name="texto" rows="8" required placeholder="Steger, M. F., Frazier, P., Oishi, S., & Kaler, M. (2006). The Meaning in Life Questionnaire…">${esc(s.texto)}</textarea></label><div class="barra espacio-arriba"><button class="btn primario">${ico('escudo')}${t('Comprobar')}</button><span class="tenue pequeno">${t('Mira en Crossref y DataCite si cada DOI existe y si está retractado, y propone el DOI de las que no lo llevan.')}</span></div><div id="ver-progreso" class="progreso-matriz"></div></form><div id="ver-dois" class="espacio-arriba"></div>`;
  $('#form-dois').addEventListener('submit', async (e) => {
    e.preventDefault();
    s.texto = e.target.texto.value;
    const b = $('.btn.primario', e.target);
    b.disabled = true;
    try {
      const { tarea } = await api('/api/doi/verificar-texto', { datos: { texto: s.texto } });
      seguir(tarea, (x) => { b.disabled = false; s.dois = x.resultado; if ($('#ver-progreso')) $('#ver-progreso').innerHTML = ''; tablaDois(); }, (x) => { const p = $('#ver-progreso'); if (p) p.innerHTML = htmlProgreso(x); }, { callada: true });
    } catch (err) { b.disabled = false; avisar(err.message, 'error'); }
  });
  if (s.dois) tablaDois();
}
function tablaDois() {
  const c = $('#ver-dois');
  if (!c || !s.dois) return;
  const { resultados: r = [], sin_doi: q = [] } = s.dois;
  c.innerHTML = `${r.length ? `<div class="tabla-caja"><table class="tabla compacta"><thead><tr><th>DOI</th><th>${t('Resultado')}</th><th>${t('Según el registro')}</th></tr></thead><tbody>${r.map((x) => { const [k, n] = DOI[x.estado] || DOI.sin_comprobar; return `<tr><td>${externo(enlaceDoi(x.doi), esc(x.doi))}</td><td><span class="estado ${k}">${t(n)}</span>${x.retractado ? ` <span class="estado error">${ico('alerta')}${t('retractada')}</span>` : ''}${x.nota || x.diferencias?.length ? `<div class="tenue muy-pequeno">${esc([x.nota, ...(x.estado === 'verificado' ? x.diferencias : [])].filter(Boolean).map(tServidor).join(' · '))}</div>` : ''}</td><td class="pequeno">${x.oficial ? `${esc(x.oficial.titulo)}<div class="tenue">${esc(autoria(x.oficial))}</div>` : ''}${['discrepante', 'no_existe'].includes(x.estado) && x.linea ? `<div class="tenue espacio-arriba"><strong>${t('Tu texto:')}</strong> ${esc(x.linea)}</div>` : ''}</td></tr>`; }).join('')}</tbody></table></div>` : ''}
    ${q.length ? `<h2>${t('Sin DOI')}</h2><ul class="lista panel">${q.map((x) => `<li>${esc(x.linea)}${x.doi_propuesto ? `<div class="fila pequeno">${x.aviso ? `<span>${esc(tServidor(x.aviso))}</span>` : `<span class="estado info">${t('Su DOI')}</span>`}${externo(enlaceDoi(x.doi_propuesto), esc(x.doi_propuesto))}<button class="btn mini" data-accion="copiar" data-texto="https://doi.org/${esc(x.doi_propuesto)}">${ico('copiar')}${t('Copiar')}</button></div>` : `<div class="tenue pequeno">${x.mirada === false ? t('No se pudo preguntar a Crossref.') : t('Crossref no la encuentra. Muchos libros, tesis e informes no están ahí: comprueba tú que existe.')}</div>`}</li>`).join('')}</ul>` : ''}`;
}

Object.assign(acciones, {
  'ver-pestana': (b) => { s.pestana = b.dataset.p; location.hash = `#verificar/${s.pestana}`; },
  'ver-filtro': (b) => { s.filtro = b.dataset.k; informe($('#vista .contenido')); },
  'ver-parte': (b) => { s.parte = b.dataset.p; informe($('#vista .contenido')); },
  'ver-evidencia': (b) => { const a = s.v.afirmaciones[b.dataset.i]; const f = a[b.dataset.k][b.dataset.j]; mostrarFuente($('#lectura'), { doc_id: f.doc_id, pagina: f.pagina, apoyo: f.apoyo }, { encima: `<p class="pequeno">${t('Tu texto:')} ${esc(a.frase)}</p>` }); },
  'ver-fuente': (b) => { const c = s.v.citas[b.dataset.i]; const [tipo, icono, n] = ESTADOS[c.estado]; mostrarFuente($('#lectura'), { doc_id: c.doc_id, pagina: c.pagina, apoyo: c.apoyo }, { encima: `<div class="fila"><span class="estado ${tipo}">${ico(icono)}${t(n)}</span><span class="pequeno">${esc(tServidor(c.motivo || ''))}</span></div><p class="pequeno">${t('Tu texto:')} ${esc(c.frase)}</p>` }); },
  'ver-apoyo': (b) => { s.frase = s.v.citas[b.dataset.i].frase; s.pasajes = []; s.auto = true; location.hash = '#verificar/frase'; },
  'ver-pasaje': (b) => { const p = s.pasajes[b.dataset.i]; mostrarFuente($('#lectura'), { doc_id: p.doc_id, pasaje_id: p.id, pagina: p.pagina, texto: p.texto, apoyo: p.apoyo }); },
  'ver-borrar': async (b) => { if (await confirmar(t('¿Borrar este informe?'), t('Borrar'))) { await api(`/api/manuscritos/${b.dataset.id}`, { metodo: 'DELETE' }); acciones.recargar(); } },
});
