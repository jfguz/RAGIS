// RAGIS · Puesta a punto: todo lo que se decide al empezar, cómo está ahora, qué falta y dónde se cambia.
import { $, api, esc, ico, IDIOMA, num, PROYECTO, t, tServidor } from '../js/base.js';
import { faltaModelo, mirarEquipo } from '../js/compartido.js';

const SIGNO = { ok: 'ok', error: 'alerta', aviso: 'alerta', info: 'info', dato: 'info', mirando: 'reloj' };
const dicho = () => ({ ok: t('Listo'), error: t('Falta'), aviso: t('Conviene'), info: t('Opcional'), dato: t('Para saber'), mirando: t('Mirando') });
const punto = ([estado, nombre, como, href, boton, id = '']) => `<li ${id ? `id="${id}"` : ''}><div class="fila"><span class="estado ${estado}">${ico(SIGNO[estado])}${dicho()[estado]}</span><div class="crece"><strong>${nombre}</strong><div class="tenue pequeno">${como}</div></div>${href ? `<div class="hacer"><a class="btn mini" href="${href}" aria-label="${boton}: ${nombre}">${boton}</a></div>` : ''}</div></li>`;

/** Lo que hay que saber para empezar, en el orden en que importa. */
function apartados({ p, a, e, s, ia }) {
  const c = a.config;
  const cambiar = t('Cambiar');
  const elegido = ia.activo;
  const falta = (m) => !p.ollama.responde || p.modelos.faltan.includes(m);
  const x = faltaModelo(p, elegido.id !== 'ollama');
  const arreglo = x ? `${x.texto}<div class="barra">${x.botones}</div>` : '';
  const primero = elegido.id === 'ollama' && !elegido.veto && falta(c.modelo_chat); // el arreglo se explica una vez, donde sale primero
  const responde = elegido.veto ? ['error', esc(tServidor(elegido.veto))]
    : elegido.id !== 'ollama' ? ['ok', `${esc(elegido.nombre)} · ${esc(elegido.modelo)}. ${elegido.externo ? t('Lo que preguntas sale de este equipo.') : t('Responde en este equipo.')}`]
      : primero ? ['error', `<strong>${x.titulo}.</strong> ${arreglo}`] : ['ok', `${esc(c.modelo_chat)} · ${t('Responde en este equipo.')}`];
  const declarado = p.declarado ? ['ok', { ninguno: t('Sin datos de personas.'), anonimos: t('Datos anónimos.'), identificables: t('Datos identificables: no salen de este equipo salvo que lo permitas.') }[ia.datos] || t('Declarado.')] : ['aviso', t('¿Trabajas con datos de personas? De eso depende qué puede salir de este equipo.')];
  const copia = c.respaldo_cada_horas ? t('Cada {h} horas; se guardan {n}.', { h: c.respaldo_cada_horas, n: c.respaldo_retener }) : t('Solo a mano.');
  const clave = (k) => c[k]?.configurada;
  const l = [
    [t('Para que funcione'), [
      [responde[0], t('Quién responde'), responde[1], '#ajustes/modelos', cambiar],
      [falta(c.modelo_vectores) ? 'error' : 'ok', t('Buscar por significado'), falta(c.modelo_vectores) ? (primero ? t('También necesita Ollama y su modelo, «{m}».', { m: esc(c.modelo_vectores) }) : `<strong>${x.titulo}.</strong> ${arreglo}`) : `${esc(c.modelo_vectores)}. ${e.pendientes ? t('Faltan {n} pasajes. Se hace solo mientras trabajas.', { n: e.pendientes }) : t('Todo preparado.')}`, '#ajustes/modelos', cambiar],
      ['mirando', t('Leer PDF escaneados'), t('Comprobando…'), '#ajustes/salud', t('Ver'), 'pu-ocr'],
      ['dato', t('Este equipo'), `${p.ram_gb ? t('{n} GB de memoria.', { n: num(p.ram_gb, 0) }) : ''} ${esc(tServidor(p.memoria.texto))}`, '', ''],
    ]],
    [t('Tus datos'), [
      [p.disco_libre_gb !== null && p.disco_libre_gb < 5 ? 'aviso' : 'ok', t('Dónde se guarda todo'), [e.datos && `<code>${esc(e.datos)}</code>`, p.disco_libre_gb !== null && t('{n} GB libres', { n: num(p.disco_libre_gb, 0) })].filter(Boolean).join(' · '), '#ajustes/general', t('Ver')],
      ['mirando', t('Cifrado del disco'), t('Comprobando…'), '#ajustes/salud', t('Ver'), 'pu-disco'],
      [c.respaldo_cada_horas ? 'ok' : 'aviso', t('Copias de seguridad'), copia, '#ajustes/copias', cambiar],
      PROYECTO ? null : [c.respaldo_carpeta ? 'ok' : 'aviso', t('Otra copia en otro disco'), c.respaldo_carpeta ? `<code>${esc(c.respaldo_carpeta)}</code>` : t('Si se estropea este disco, se pierden también las copias.'), '#ajustes/copias', c.respaldo_carpeta ? cambiar : t('Elegir')],
      PROYECTO ? ['ok', t('Quién puede entrar'), t('Cada persona, con su cuenta y sus permisos.'), '#ajustes/personas', t('Ver')]
        : ['ok', t('Quién puede entrar'), `${s.protegido ? t('Quien tenga la contraseña.') : t('Solo quien use este equipo.')}${c.hosts_extra?.length ? ` ${t('También desde fuera, con el nombre {n}.', { n: esc(c.hosts_extra.join(', ')) })}` : ''}`, '#ajustes/acceso', s.protegido ? cambiar : t('Poner contraseña')],
      [declarado[0], t('Qué datos maneja tu investigación'), declarado[1], '#proyecto', p.declarado ? cambiar : t('Declarar')],
    ]],
    [t('Buscar artículos'), [
      ['ok', t('Conexión a internet'), c.modo_sin_red ? t('Modo sin red: no se consulta nada fuera de este equipo.') : elegido.externo ? t('Salen las búsquedas, los DOI y los títulos que compruebas, y lo que pides al modelo.') : t('Solo salen las búsquedas, los DOI y los títulos que compruebas.'), '#ajustes/literatura', cambiar],
      c.modo_sin_red ? null : [clave('openalex_clave') ? 'ok' : 'aviso', t('Clave de OpenAlex'), clave('openalex_clave') ? t('Puesta.') : t('Es gratis. Sin ella, el cupo diario se comparte y se agota.'), '#ajustes/literatura', clave('openalex_clave') ? cambiar : t('Ponerla')],
      c.modo_sin_red ? null : [c.biblioteca_acceso || clave('scopus_clave') || clave('wos_clave') ? 'ok' : 'info', t('El acceso de tu universidad'), t('Para Scopus, Web of Science y los artículos de pago, con tus propias claves.'), '#ajustes/literatura', c.biblioteca_acceso ? cambiar : t('Ponerlo')],
    ]],
    [t('A tu gusto'), [
      ['ok', t('Idioma, aspecto y hoja'), `${IDIOMA === 'en' ? 'English' : 'Español'} · ${c.papel === 'carta' ? t('Carta') : 'A4'}`, '#ajustes/general', cambiar],
      [e.documentos + e.referencias ? 'ok' : 'info', t('Tus artículos'), e.documentos + e.referencias ? t('{d} con texto y {r} solo con la referencia.', { d: e.documentos, r: e.referencias }) : t('Una carpeta con PDF, Zotero, o la lista que te da PubMed, EndNote u otra base.'), e.documentos + e.referencias ? '#biblioteca' : '#inicio', e.documentos + e.referencias ? t('Ver') : t('Añadir')],
    ]],
  ];
  return l.map(([n, x]) => [n, x.filter(Boolean)]);
}

const cuenta = (l) => { const x = l.flatMap(([, v]) => v).map((v) => v[0]); return { falta: x.filter((e) => e === 'error').length, conviene: x.filter((e) => e === 'aviso').length }; };

export default async function puesta(c) {
  const [p, a, e, s, ia] = await Promise.all([mirarEquipo(), ...['/api/ajustes', '/api/estado', PROYECTO ? '' : '/api/sesion', '/api/ia'].map((r) => r && api(r))]); // en un proyecto no hay contraseña propia
  if (!c.isConnected) return;
  const l = apartados({ p, a, e, s, ia });
  const { falta, conviene } = cuenta(l);
  c.innerHTML = `<div class="panel-cabeza"><h2>${t('Puesta a punto')}</h2><button class="btn mini" data-accion="recargar">${t('Volver a mirar')}</button></div>
    <p id="pu-resumen">${falta ? t('Para empezar falta lo marcado como «Falta».') : conviene ? t('Ya se puede trabajar. Lo marcado como «Conviene» puedes dejarlo para luego.') : t('Todo listo.')}</p>
    ${l.map(([n, x]) => `<h3 class="espacio-arriba">${n}</h3><ul class="lista puntos">${x.map(punto).join('')}</ul>`).join('')}`;
  // esto tarda unos segundos: se rellena cuando llega
  const { comprobaciones } = await api('/api/salud?local=1').catch(() => ({ comprobaciones: [] }));
  if (!falta && !conviene && comprobaciones.some((y) => y.estado === 'aviso' && ['OCR', 'Cifrado del disco'].includes(y.nombre))) $('#pu-resumen')?.replaceChildren(t('Ya se puede trabajar. Lo marcado como «Conviene» puedes dejarlo para luego.'));
  for (const [id, nombre, titulo] of [['pu-ocr', 'OCR', t('Leer PDF escaneados')], ['pu-disco', 'Cifrado del disco', t('Cifrado del disco')]]) {
    const x = comprobaciones.find((y) => y.nombre === nombre);
    const li = $(`#${id}`);
    if (li) li.outerHTML = punto([x ? x.estado : 'info', titulo, x ? esc(tServidor(x.detalle)) : t('No se pudo comprobar.'), '#ajustes/salud', t('Ver'), id]);
  }
}
