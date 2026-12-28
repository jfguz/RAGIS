// RAGIS · un proyecto dentro de un servidor de equipos: quién soy, en cuál estoy, qué puedo hacer y cómo salir.
import { $, api, avisar, esc, externo, ico, menu, PROYECTO, t, tn, vacio } from './base.js';
import { acciones, seguir } from './dialogos.js';

export let yo = null;
/** En el modo personal se puede todo. */
export const puedo = (p) => !PROYECTO || !!yo?.proyectos.find((x) => x.id === PROYECTO)?.permisos.includes(p);

/** Falso si ya no hay sesión o ya no se está en este proyecto: la entrada dirá qué pasa. */
export async function entrarEnProyecto() {
  yo = await api('/api/equipos/yo');
  const este = yo.dentro && yo.proyectos.find((p) => p.id === PROYECTO);
  if (!este) { location.href = '/'; return false; }
  // lo que no se puede hacer, mejor que no estorbe; quien decide es el servidor
  document.documentElement.dataset.sin = yo.permisos.map((p) => p[0]).filter((p) => !este.permisos.includes(p)).join(' ');
  const c = $('#en-equipo');
  c.hidden = false;
  const opcion = (href, icono, n) => `<a class="opcion" href="${href}">${ico(icono)}<span>${n}</span></a>`;
  c.innerHTML = menu(`${ico('capas')}<span><strong>${esc(este.nombre)}</strong><small>${esc(yo.persona.nombre)}</small></span>`, `${yo.proyectos.filter((p) => p.id !== PROYECTO).map((p) => opcion(`/p/${p.id}/`, 'carpeta', esc(p.nombre))).join('')}${opcion('#ajustes/personas', 'info', t('Personas'))}${opcion('/', 'inicio', t('Tus proyectos'))}<button class="opcion" data-accion="salir-equipo">${ico('cerrar')}<span>${t('Salir')}</span></button>`, '');
  return true;
}

/** Si está Ollama y qué modelos faltan. La barra lateral se entera a la vez que la pantalla que lo pregunta. */
export async function mirarEquipo() {
  const i = await api('/api/primeros-pasos');
  document.dispatchEvent(new CustomEvent('ragis:equipo', { detail: i }));
  return i;
}
/** Qué le falta al modelo y cómo se arregla, o nada. Con `otro`, responde otro programa y Ollama solo busca por significado. */
export function faltaModelo(i, otro = false) {
  const mirar = `<button class="btn mini" data-accion="recargar">${t('Volver a mirar')}</button>`;
  const sin = otro ? t('Sin él, RAGIS busca solo por palabras.') : t('Sin él no se puede preguntar ni rellenar matrices.');
  if (!i.ollama.responde) {
    if (PROYECTO) return { corto: t('No responde'), titulo: t('Ollama no responde en el servidor'), texto: `${sin} ${t('Avisa a quien administra el servidor.')}`, botones: mirar };
    return { corto: t('Ollama no responde'), titulo: t('Falta Ollama, o está cerrado'), texto: `${t('Es el programa gratuito que hace funcionar el modelo en tu equipo.')} ${sin} ${t('Si ya lo tienes, ábrelo; si no, descárgalo e instálalo.')}`, botones: `${externo('https://ollama.com/download', t('Descargar Ollama'), `btn mini primario`)}${mirar}` };
  }
  const n = i.modelos.faltan.length;
  if (!n) return null;
  const orden = esc(i.modelos.comandos.join(' && '));
  return { corto: t('Falta descargarlo'), titulo: n === 1 ? t('Falta descargar un modelo') : t('Faltan {n} modelos por descargar', { n }), texto: `${PROYECTO ? t('Avisa a quien administra el servidor.') : t('Abre la aplicación Terminal, pega esta línea y pulsa Intro. Se hace una sola vez.')} <code class="orden">${orden}</code>`, botones: `<button class="btn mini primario" data-accion="copiar" data-texto="${orden}">${ico('copiar')}${t('Copiar la línea')}</button>${mirar}` };
}

/** Adónde va un texto que se da a revisar. Si responde un servicio por internet, el texto sale hacia él: se dice antes de darlo. */
export async function adondeVa() {
  const { ia } = await api('/api/estado');
  if (ia.externo) return `<strong>${t('El texto que se revisa sale hacia {n}, el servicio que responde ahora.', { n: esc(ia.nombre) })}</strong>${puedo('ajustes') ? ` <a href="#ajustes/modelos">${t('Cambiar de modelo')}</a>` : ''}`;
  return t('El archivo no sale de tu equipo.');
}

/** Sin ningún artículo con texto no hay a qué preguntar ni dónde buscar: se dice eso, y qué hacer. Nada si lo hay. */
export async function nadaQueLeer() {
  const e = await api('/api/estado');
  if (e.documentos) return '';
  return vacio('lupa-doc', t('Aún no hay ningún artículo que leer'), `${e.referencias ? t('Tienes {n}, pero solo sus datos: RAGIS lee el texto de los PDF.', { n: tn(e.referencias, 'referencia', 'referencias') }) : t('Añade tus PDF a la Biblioteca y vuelve aquí.')}${e.propios ? ` ${t('Tus entrevistas y diarios solo se leen si los eliges antes en Biblioteca.')}` : ''}`,
    puedo('biblioteca') ? `<a class="btn primario" href="#biblioteca">${ico('subir')}${t('Añadir documentos')}</a>${e.referencias ? `<button class="btn" data-accion="buscar-pdf">${ico('mundo')}${t('Buscar sus PDF')}</button>` : ''}` : '');
}
acciones['buscar-pdf'] = async () => {
  const { tarea } = await api('/api/acceso-abierto', { metodo: 'POST' });
  avisar(t('Buscando los PDF que faltan: puede tardar varios minutos.'));
  seguir(tarea, () => acciones.recargar());
};

/** Lo que recuerda el navegador de cada proyecto (pestañas, selección) no se deja para quien venga después. */
export async function salir() {
  await api('/api/equipos/salir', { datos: {} }).catch(() => {});
  Object.keys(localStorage).filter((k) => /^ragis\.p\d+\./.test(k)).forEach((k) => localStorage.removeItem(k));
  location.href = '/';
}
acciones['salir-equipo'] = salir;
