// RAGIS · Ajustes · Saber más: quién lo hace, con qué está hecho y a quién hay que agradecer.
import { esc, externo, t, version } from '../js/base.js';

// nombre, de quién, licencia, para qué, dirección
const PIEZAS = [
  ['PDFium', 'The PDFium Authors (Google)', 'BSD-3-Clause, Apache-2.0', 'Leer y dibujar los PDF', 'https://pdfium.googlesource.com/pdfium/'],
  ['SQLite', 'D. Richard Hipp', 'Dominio público', 'Guardar la biblioteca y buscar palabras', 'https://sqlite.org'],
  ['Candle, Tokenizers', 'Hugging Face', 'MIT, Apache-2.0', 'Buscar por el significado y pasar la voz a texto', 'https://github.com/huggingface/candle'],
  ['Symphonia', 'Philip Deljanov', 'MPL-2.0', 'Leer las grabaciones de las entrevistas', 'https://github.com/pdeljanov/Symphonia'],
  ['Hayagriva', 'Typst', 'MIT, Apache-2.0', 'Aplicar los estilos de cita', 'https://github.com/typst/hayagriva'],
  ['Citation Style Language', 'CSL', 'CC BY-SA 3.0', 'Los estilos de cita, también los que eliges por el nombre de la revista', 'https://citationstyles.org'],
  ['Tokio, Axum', 'Tokio Contributors', 'MIT', 'El servidor', 'https://tokio.rs'],
  ['pdf-extract', 'Jeff Muizelaar', 'MIT', 'Sacar el texto de los PDF', 'https://github.com/jrmuizel/pdf-extract'],
];
const APARTE = [
  ['Ollama', 'Ollama', 'MIT', 'Los modelos en tu equipo', 'https://ollama.com'],
  ['BGE-M3', 'BAAI', 'MIT', 'El modelo que compara significados', 'https://huggingface.co/BAAI/bge-m3'],
  ['Whisper', 'OpenAI', 'MIT, Apache-2.0', 'El modelo que pasa la voz a texto, si lo bajas', 'https://github.com/openai/whisper'],
  ['Python, NumPy, SciPy, statsmodels', 'Sus comunidades', 'PSF, BSD-3-Clause', 'Los análisis estadísticos', 'https://scipy.org'],
  ['Tesseract', 'Tesseract OCR', 'Apache-2.0', 'Leer los PDF escaneados', 'https://github.com/tesseract-ocr/tesseract'],
];
const IDEAS = [
  ['claude-scholar', 'Gaorui Zhang', 'MIT', 'El recorrido para responder a los revisores, la ficha de la pregunta, no afirmar más que la fuente y el lienzo de Obsidian', 'https://github.com/Galaxy-Dawn/claude-scholar'],
  ['affectUI', 'Florian Höller', 'MIT', 'Los pasos que se abren, las fases del trabajo, lo que espera tu decisión, la ficha de cada cita y los filtros en etiquetas', 'https://github.com/flohoeller/affectui'],
  ['statcheck', 'Michèle B. Nuijten, Sacha Epskamp', 'GPL-3.0', 'Volver a calcular los valores p que publica un artículo', 'https://github.com/MicheleNuijten/statcheck'],
  ['scrutiny', 'Lukas Jung', 'MIT', 'Comprobar si los porcentajes son posibles con esa muestra', 'https://github.com/lhdjung/scrutiny'],
  ['ODDPub', 'QUEST Center', 'AGPL-3.0', 'Encontrar si un artículo comparte sus datos y su código', 'https://github.com/quest-bih/oddpub'],
  ['rtransparent', 'Stylianos Serghiou', 'GPL-3.0', 'Encontrar la financiación, los conflictos de interés y el registro', 'https://github.com/serghiou/rtransparent'],
  ['robvis', 'Luke McGuinness', 'MIT', 'Las figuras del riesgo de sesgo', 'https://github.com/mcguinlu/robvis'],
  ['ASReview', 'ASReview', 'Apache-2.0', 'Ordenar el cribado según lo que ya decidiste', 'https://github.com/asreview/asreview'],
  ['Zotero', 'Corporation for Digital Scholarship', 'AGPL-3.0', 'El formato de las citas en Word, para que el documento valga en los dos', 'https://github.com/zotero/zotero'],
  ['lavaan', 'Yves Rosseel', 'GPL-2.0', 'Comprobar que las ecuaciones estructurales dan lo mismo; los guiones de R lo usan', 'https://lavaan.ugent.be'],
  ['REFI-QDA', 'REFI', '', 'El formato para llevar los códigos a otros programas', 'https://www.qdasoftware.org'],
];
const INSPIRAN = [['r', 'ResearchRabbit', 'https://www.researchrabbit.ai'], ['c', 'Consensus', 'https://consensus.app'], ['e', 'Elicit', 'https://elicit.com']];
const CODIGO = 'https://github.com/jfguz/RAGIS';
const DATOS = [['OpenAlex', 'https://openalex.org'], ['Crossref', 'https://www.crossref.org'], ['PubMed', 'https://pubmed.ncbi.nlm.nih.gov'], ['Europe PMC', 'https://europepmc.org'], ['DataCite', 'https://datacite.org'], ['DOAJ', 'https://doaj.org'], ['arXiv', 'https://arxiv.org'], ['Unpaywall', 'https://unpaywall.org'], ['Open Library', 'https://openlibrary.org']];
const AUTOR = [['Web', 'https://jfguz.com', 'jfguz.com'], ['ORCID', 'https://orcid.org/0000-0001-6447-2048', '0000-0001-6447-2048'], ['LinkedIn', 'https://www.linkedin.com/in/jfguz', 'linkedin.com/in/jfguz']];

const tabla = (filas) => `<div class="tabla-ancha"><table class="tabla compacta apila"><thead><tr><th>${t('Nombre')}</th><th>${t('De quién')}</th><th>${t('Para qué')}</th><th>${t('Licencia')}</th></tr></thead><tbody>${filas.map(([n, d, l, p, u]) => `<tr><td>${externo(u, esc(n))}</td><td data-n="${t('De quién')}">${esc(t(d))}</td><td>${t(p)}</td><td data-n="${t('Licencia')}">${esc(t(l)) || '—'}</td></tr>`).join('')}</tbody></table></div>`;

export default function creditos(c, v) {
  c.innerHTML = `<h2>${t('Saber más')}</h2>
    <p>${t('RAGIS {v}. Programa libre: puedes usarlo, estudiarlo, cambiarlo y compartirlo con la licencia AGPL-3.0 o posterior.', { v: esc(version(v)) })}</p>
    <p class="fila">${externo(CODIGO, t('Código fuente'), 'btn mini')}</p>
    <h3 class="espacio-arriba">${t('Quién lo hace')}</h3>
    <p><strong>${t('Desarrollo')}:</strong> Claude (Anthropic)</p>
    <p><strong>${t('Creación, investigación y seguimiento')}:</strong> José Fernando Guzmán Madrid</p>
    <p class="fila pequeno">${AUTOR.map(([n, u, x]) => `<span><span class="tenue">${n}:</span> ${externo(u, x)}</span>`).join('')}</p>
    <h3 class="espacio-arriba">${t('Con qué está hecho')}</h3>${tabla(PIEZAS)}
    <p class="tenue pequeno">${t('Y más de 300 bibliotecas de Rust. Todas, con su licencia, en el archivo NOTICE.')}</p>
    <h3 class="espacio-arriba">${t('Programas aparte que RAGIS usa si los tienes')}</h3>${tabla(APARTE)}
    <h3 class="espacio-arriba">${t('Ideas y formatos de otros')}</h3>${tabla(IDEAS)}
    <p class="tenue pequeno">${t('Descubrir, Literatura abierta y las tablas de estudios siguen ideas de {r}, {c} y {e}. No usan nada de su código ni de sus datos.', Object.fromEntries(INSPIRAN.map(([k, n, u]) => [k, externo(u, n)])))}</p>
    <h3 class="espacio-arriba">${t('De dónde salen los datos de los artículos')}</h3><p class="fila">${DATOS.map(([n, u]) => externo(u, n, 'chip')).join('')}</p>
    <p class="tenue pequeno">${t('Gracias a arXiv por su acceso abierto e interoperable. Scopus y Web of Science, solo con la clave de cada persona.')}</p>`;
}
