// Lee de la página abierta los datos de la obra, o de las obras si es una lista de resultados. Se ejecuta solo al pulsar el
// icono, en un mundo aparte del de la página, y no cambia nada en ella. Devuelve {clase, obras}: «obra», «lista» o «nada».
(() => {
  // «1996&amp;ndash;2016»: escapado dos veces. Solo se leen los signos; una etiqueta sigue siendo texto
  const sinEscapar = (t) => (/&(?:#x?[\da-f]+|[a-z]\w{1,9});/i.test(t) ? new DOMParser().parseFromString(t.replace(/</g, '&lt;'), 'text/html').documentElement.textContent : t);
  const limpio = (t) => sinEscapar(String(t ?? '')).replace(/\s+/g, ' ').trim();
  const unicos = (v) => [...new Set(v)];

  // ---------------------------------------------------------------- identificadores
  function doiEn(t) {
    let s = String(t ?? '');
    try { s = decodeURIComponent(s); } catch { /* un % suelto */ }
    const m = s.match(/\b10\.\d{4,9}(?:\.\d+)*\/[^\s"<>|]+/);
    if (!m) return '';
    let d = m[0].replace(/[?#].*$/, '').replace(/&(?!amp;)\w+=.*$/, '');
    d = d.replace(/\/(?:full|abstract|pdf|epdf|pdfdirect|meta|fulltext|html|summary|references|citation)(?:\/.*)?$/i, '').replace(/(?:\.v\d+)?\.(?:full|abstract|pdf|html?|xml)(?:\+html)?$/i, '');
    const sobra = () => /[.,;:'’”»*]$/.test(d) || (/\)$/.test(d) && d.split('(').length < d.split(')').length) || (/\]$/.test(d) && !d.includes('['));
    while (d && sobra()) d = d.slice(0, -1);
    return d;
  }
  const dir = new URL(location.href);
  const enUrl = (u) => {
    let x;
    try { x = new URL(u, dir); } catch { return {}; }
    const s = x.hostname + x.pathname, r = {};
    const hay = (re) => (s.match(re) || [])[1] || '';
    r.pmid = hay(/^(?:www\.)?pubmed\.ncbi\.nlm\.nih\.gov\/(\d{4,9})\/?$/) || hay(/^(?:www\.)?ncbi\.nlm\.nih\.gov\/pubmed\/(\d{4,9})\/?$/) || hay(/europepmc\.org\/(?:article|abstract)\/med\/(\d{4,9})/i);
    r.pmcid = hay(/(?:ncbi\.nlm\.nih\.gov\/(?:pmc\/)?articles|europepmc\.org\/(?:article|articles)(?:\/pmc)?)\/(PMC\d+)/i);
    r.arxiv = hay(/^(?:www\.|export\.)?arxiv\.org\/(?:abs|pdf|html)\/([\w.-]+(?:\/\d{7})?)/i).replace(/\.pdf$/, '');
    r.doi = /(^|\.)(?:arxiv|semanticscholar)\.org$/.test(x.hostname) ? '' : doiEn(x.pathname + (/doi/i.test(x.search) ? x.search : ''));
    return r;
  };

  // ---------------------------------------------------------------- <meta>
  const metas = new Map();
  for (const m of document.querySelectorAll('meta[content]')) {
    const k = (m.getAttribute('name') || m.getAttribute('property') || m.getAttribute('itemprop') || '').toLowerCase().replace(/^bepress_|^wkhealth_/, '').replace(/^(?:dc|dcterms|dct)[.:_]/, 'dc.');
    const v = limpio(m.getAttribute('content'));
    if (k && v) metas.set(k, [...(metas.get(k) || []), v]);
  }
  const todos = (...ks) => { for (const k of ks) if (metas.has(k)) return unicos(metas.get(k)); return []; };
  const uno = (...ks) => todos(...ks)[0] || '';
  const junto = (...ks) => ks.flatMap((k) => metas.get(k) || []);

  // ---------------------------------------------------------------- JSON-LD
  const lista = (x) => (Array.isArray(x) ? x : x == null ? [] : [x]);
  const DE_OBRA = /^(?:https?:\/\/schema\.org\/)?(?:ScholarlyArticle|MedicalScholarlyArticle|Article|NewsArticle|BlogPosting|Report|TechArticle|Thesis|Book|Chapter|Dataset)$/;
  const nodos = [];
  (function buscar() {
    const mete = (x, n) => {
      if (!x || typeof x !== 'object' || n > 6) return;
      if (Array.isArray(x)) return x.slice(0, 300).forEach((y) => mete(y, n + 1));
      if (lista(x['@type']).some((t) => DE_OBRA.test(t))) nodos.push(x);
      for (const k of ['@graph', 'mainEntity', 'mainEntityOfPage', 'itemListElement', 'item', 'hasPart']) mete(x[k], n + 1);
    };
    for (const s of document.querySelectorAll('script[type="application/ld+json"]')) {
      try { mete(JSON.parse(s.textContent.trim().replace(/^<!--|-->$/g, '')), 0); } catch { /* mal escrito: como si no estuviera */ }
    }
  })();
  const texto = (x) => limpio(typeof x === 'object' && x ? x['@value'] ?? x.name ?? x.headline : x);
  function deJson(o) {
    if (!o) return {};
    const tipo = lista(o['@type']).map((t) => String(t).replace(/^.*\//, '')).find((t) => DE_OBRA.test(t)) || '';
    const partes = [];
    for (let p = lista(o.isPartOf)[0], i = 0; p && typeof p === 'object' && i < 4; p = lista(p.isPartOf)[0], i++) partes.push(p);
    const de = (k) => partes.map((p) => texto(p[k])).find(Boolean) || '';
    const periodica = partes.find((p) => lista(p['@type']).some((t) => /Periodical|Journal|Book|Series/i.test(t)) && p.name);
    const persona = (a) => (a && a.familyName ? `${texto(a.familyName)}, ${texto(a.givenName)}` : texto(a));
    return {
      titulo: texto(o.headline) || texto(o.name), autores: lista(o.author || o.creator).map(persona).filter(Boolean), editores: lista(o.editor).map(persona).filter(Boolean),
      fecha: texto(o.datePublished) || texto(o.dateCreated), doi: [o.sameAs, o.identifier, o['@id'], o.url].flatMap(lista).map((x) => doiEn(typeof x === 'object' && x ? x.value ?? x['@id'] : x)).find(Boolean) || '',
      revista: periodica ? texto(periodica) : '', volumen: texto(o.volumeNumber) || de('volumeNumber'), numero: texto(o.issueNumber) || de('issueNumber'),
      paginas: texto(o.pagination) || [texto(o.pageStart), texto(o.pageEnd)].filter(Boolean).join('-'), resumen: texto(o.abstract) || (/Scholarly|Report|Thesis|Book|Chapter/.test(tipo) ? texto(o.description) : ''),
      isbn: texto(lista(o.isbn)[0]), editorial: texto(lista(o.publisher)[0]), idioma: texto(o.inLanguage), url: texto(o.url), que: tipo,
    };
  }

  // ---------------------------------------------------------------- una sola obra
  const CLASES = [[/thes[ie]s|dissertation|disserta[cç]|tesis|\btese\b|tfm|trabajo (?:de )?(?:fin|final)/i, 'thesis'], [/book ?part|bookpart|chapter|cap[ií]tulo/i, 'chapter'], [/conference|proceeding|congreso|ponencia/i, 'conference'], [/report|informe|relat[oó]rio|working ?paper/i, 'report'], [/preprint/i, 'preprint'], [/^book$|\blibro\b|\blivro\b|monograph/i, 'book']];
  function clase(j, url) {
    if (uno('citation_dissertation_institution', 'citation_dissertation_name')) return 'thesis';
    if (uno('citation_inbook_title', 'citation_book_title')) return 'chapter';
    if (uno('citation_conference_title', 'citation_conference')) return 'conference';
    if (uno('citation_technical_report_institution')) return 'report';
    if (url.arxiv || /(^|\.)(?:arxiv|biorxiv|medrxiv|psyarxiv|ssrn|preprints|researchsquare|chemrxiv)\.(?:org|com)$/.test(dir.hostname) || /^preprints\./.test(dir.hostname) || dir.hostname === 'osf.io') return 'preprint';
    if (uno('citation_journal_title', 'prism.publicationname')) return 'article';
    for (const t of [...junto('dc.type', 'citation_article_type', 'eprints.type'), ...(j.que ? [j.que] : [])]) for (const [re, c] of CLASES) if (re.test(t)) return c;
    if (uno('og:type') === 'book' || uno('citation_isbn', 'books:isbn', 'book:isbn')) return 'book';
    return uno('citation_title', 'eprints.title', 'dc.title') || /Scholarly/.test(j.que || '') ? 'article' : 'web';
  }
  // «Revista de Prueba; Vol. 3 Núm. 2 (2020); 1-9»
  const fuente = (t) => limpio(String(t).split(/;|, (?:vol|v\.|núm|n\.)/i)[0]);
  const VISTO = 'main, article, #content, #main, body';
  const REFERENCIAS = '[id*="ref" i], [class*="reference" i], [class*="bibliograph" i], [id*="bibliograph" i], [class*="citation-list" i], [class*="related" i], [class*="recommend" i], aside, nav, footer';
  function doiVisible() {
    const enlaces = [...document.querySelectorAll('a[href*="doi.org/10."]')].filter((a) => !a.closest(REFERENCIAS));
    const d = unicos(enlaces.map((a) => doiEn(a.href)).filter(Boolean));
    if (d.length) return d[0];
    // sin enlace: escrito, antes de la lista de referencias
    const t = (document.querySelector(VISTO)?.innerText || '').slice(0, 6000);
    const m = t.match(/doi(?:\.org\/|:|\s)\s*(10\.\d{4,9}\/\S+)/i);
    return m ? doiEn(m[1]) : '';
  }
  function resumen() {
    for (const e of document.querySelectorAll('section[class*="abstract" i], div[class*="abstract" i], section[id*="abstract" i], div[id*="abstract" i], div[id*="resum" i], section[class*="resum" i], blockquote.abstract')) {
      const t = limpio(e.innerText).replace(/^(?:abstract|resumen|resumo|summary)\s*[:.]?\s*/i, '');
      if (t.length > 150 && t.length < 8000) return t;
    }
    return '';
  }
  // Una sola <meta> con todos: «Pérez A, Ruiz BC», «Pérez, A., Ruiz, B.» o «Ana Pérez, Blas Ruiz»
  function repartir(v) {
    if (v.length !== 1 || !v[0].includes(',')) return v;
    const p = v[0].split(/\s*,\s*(?:and |y |e |& )?|\s+(?:and|&)\s+/).filter(Boolean);
    const siglas = /^\p{Lu}[\p{Lu}. -]{0,6}$/u, corto = /^(.*\p{Ll}.*)\s+(\p{Lu}{1,4})$/u;
    if (p.length % 2 === 0 && p.every((x, i) => siglas.test(x) === (i % 2 === 1))) return p.flatMap((x, i) => (i % 2 ? [] : [`${x}, ${p[i + 1]}`]));
    if (p.length > 1 && p.every((x) => corto.test(x))) return p.map((x) => x.replace(corto, '$1, $2'));
    // con dos trozos puede ser «Pérez Ruiz, Ana María»: es una persona si la página la escribe también al derecho
    return p.every((x) => x.includes(' ')) && (p.length > 2 || (p.length === 2 && !visto().includes(`${p[1]} ${p[0]}`))) ? p : v;
  }
  let cuerpo;
  const visto = () => (cuerpo ??= limpio(document.body?.innerText).slice(0, 400000));
  // Dónde empieza el apellido lo dice la cita que enseña la propia página: «Arrarte Mera, R. A.» o «Arrarte Mera R»
  function apellidos(nombre) {
    const p = nombre.split(' ');
    if (nombre.includes(',') || p.length < 3) return nombre;
    for (let i = 1; i < p.length; i++) {
      const ap = p.slice(i).join(' ');
      if (new RegExp(`(?:^|[\\s;&(])${ap.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')},? ${p[0][0]}(?:\\.|\\p{Lu}{0,3}\\b)`, 'u').test(visto())) return `${ap}, ${p.slice(0, i).join(' ')}`;
    }
    return nombre;
  }
  // «Editorial | Revista | Título»: el trozo que la página pone de título, que es el último encabezado que lo lleva
  function cabecera(t) {
    const trozos = t.split(/\s[|·•»]\s/).map(limpio).filter((x) => x.length > 5);
    if (trozos.length < 2) return t;
    const puestos = [...document.querySelectorAll('h1, h2, h3')].filter((e) => !e.closest('nav, footer, aside')).map((e) => trozos.find((x) => limpio(e.innerText).includes(x))).filter(Boolean);
    return puestos.pop() || t;
  }
  // Una revista que se lee en dos lenguas puede dar el título en la otra: vale el que está puesto en la página
  const llano = (t) => t.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  function enPantalla(v) {
    const h = v.length > 1 ? [...document.querySelectorAll('h1, h2')].filter((e) => !e.closest('nav, footer, aside')).map((e) => llano(e.innerText || '')).filter((x) => x.length > 9) : [];
    return v.find((x) => h.some((y) => llano(x).startsWith(y) || y.includes(llano(x)))) || v[0] || '';
  }
  const conAnio = (...ks) => ks.flatMap((k) => todos(k)).find((x) => /(?:1[5-9]|20)\d\d/.test(x)) || '';
  function obra() {
    const url = enUrl(dir.href), canonica = enUrl(document.querySelector('link[rel="canonical"]')?.href || dir.href);
    const j = deJson(nodos.find((n) => /Scholarly|Thesis|Report|Book|Chapter/.test(String(n['@type']))) || nodos[0]);
    const tipo = clase(j, url);
    const sinSitio = (t) => { const s = uno('og:site_name'); return s && t.length > s.length + 3 ? limpio(t.replace(s, '')).replace(/[\s|·–—-]+$/, '').replace(/^[\s|·–—-]+/, '') : t; };
    const ident = junto('dc.identifier', 'dc.identifier.doi', 'dc.identifier.uri', 'dc.relation').map(doiEn).find(Boolean) || '';
    let doi = doiEn(uno('citation_doi', 'prism.doi', 'doi', 'eprints.id_number', 'dc.identifier.doi', 'evt-doipage', 'publication_doi', 'rft_id')), doi_de = 'pagina';
    if (!doi) doi = ident || j.doi || '';
    if (!doi) { doi = url.doi || canonica.doi || ''; }
    if (!doi && tipo !== 'web') { doi = doiVisible(); doi_de = 'texto'; }
    const [p, u] = [uno('citation_firstpage', 'prism.startingpage'), uno('citation_lastpage', 'prism.endingpage')];
    const juntos = todos('citation_authors').flatMap((x) => x.split(';')).map(limpio).filter(Boolean);
    const autores = [todos('citation_author'), juntos, todos('eprints.creators_name'), junto('dc.creator', 'dc.creator.personalname', 'dc.contributor.author'), j.autores || [], tipo === 'web' ? todos('author', 'article:author').filter((x) => !/^https?:/.test(x)) : []].find((v) => v.length) || [];
    const revista = uno('citation_journal_title', 'citation_conference_title', 'citation_conference', 'citation_inbook_title', 'citation_book_title', 'prism.publicationname', 'eprints.publication') || j.revista || (tipo === 'article' ? fuente(uno('dc.source')) : '') || (url.arxiv ? 'arXiv' : tipo === 'web' ? uno('og:site_name') || dir.hostname.replace(/^www\./, '') : '');
    return {
      titulo: enPantalla(unicos(['citation_title', 'eprints.title'].flatMap((k) => todos(k)).concat(uno('citation_title') ? junto('dc.title', 'dc.title.alternative') : []))) || cabecera(uno('dc.title') || j.titulo || '') || sinSitio(uno('og:title', 'twitter:title')) || limpio(document.querySelector('h1')?.innerText) || limpio(document.title),
      autores: unicos(repartir(autores).map(apellidos)), editores: unicos([...todos('citation_editor', 'citation_editors').flatMap((x) => x.split(';')).map(limpio), ...(j.editores || [])]).filter(Boolean),
      fecha: conAnio('citation_publication_date', 'citation_cover_date', 'citation_date', 'prism.publicationdate', 'eprints.date', 'citation_year', 'dc.date.issued', 'dc.issued', 'citation_online_date', 'dc.date', 'dc.date.created', 'dc.date.available') || j.fecha || uno('article:published_time', 'datepublished', 'date'),
      doi, doi_de, revista, volumen: uno('citation_volume', 'prism.volume', 'eprints.volume', 'dc.source.volume') || j.volumen || '', numero: uno('citation_issue', 'prism.number', 'eprints.number', 'dc.source.issue') || j.numero || '',
      paginas: p ? (u && u !== p ? `${p}-${u}` : p) : uno('citation_pages', 'eprints.pagerange', 'dc.identifier.pagenumber') || j.paginas || '',
      resumen: uno('citation_abstract', 'eprints.abstract', 'dc.description.abstract') || resumen() || j.resumen || (tipo === 'web' ? '' : uno('dc.description')),
      tipo, editorial: uno('citation_dissertation_institution', 'citation_technical_report_institution') || (['book', 'chapter', 'thesis', 'report'].includes(tipo) ? uno('citation_publisher', 'dc.publisher', 'eprints.publisher', 'eprints.institution') || j.editorial || '' : ''),
      idioma: uno('citation_language', 'dc.language', 'dc.language.iso') || j.idioma || document.documentElement.lang || '',
      pmid: uno('citation_pmid', 'ncbi_uid') || url.pmid, pmcid: url.pmcid || uno('citation_pmcid'), arxiv: uno('citation_arxiv_id') || url.arxiv, isbn: uno('citation_isbn', 'books:isbn', 'book:isbn') || j.isbn || '',
      url: uno('citation_abstract_html_url') || dir.href.split('#')[0], pdf_url: uno('citation_pdf_url'),
    };
  }

  // ---------------------------------------------------------------- varias obras: una página de resultados o un índice
  const TITULO = 'h1, h2, h3, h4, h5, [class*="title" i], [class*="titulo" i], cite, strong, b, em';
  function varias() {
    const v = new Map();
    const pon = (o) => {
      const k = (o.doi || '').toLowerCase() || (o.pmid && `pmid${o.pmid}`) || o.pmcid || o.arxiv;
      if (!k) return;
      const antes = v.get(k);
      if (!antes) v.set(k, { autores: [], ...o, titulo: limpio(o.titulo).slice(0, 500) });
      else if (antes.titulo.length < 15 && limpio(o.titulo).length > antes.titulo.length) antes.titulo = limpio(o.titulo).slice(0, 500);
    };
    // COinS: cada obra lleva sus datos en un <span class="Z3988">
    for (const s of document.querySelectorAll('span.Z3988[title]')) {
      const p = new URLSearchParams(s.title);
      const d = (k) => limpio(p.get(`rft.${k}`));
      pon({ titulo: d('atitle') || d('btitle') || d('title'), autores: p.getAll('rft.au').map(limpio), fecha: d('date'), revista: d('jtitle'), volumen: d('volume'), numero: d('issue'), paginas: d('pages'), doi: p.getAll('rft_id').map(doiEn).find(Boolean) || '' });
    }
    nodos.map(deJson).forEach(pon);
    for (const a of document.querySelectorAll('a[href]')) {
      if (a.closest('nav, footer, header, aside')) continue;
      const id = enUrl(a.href);
      if (!(id.doi || id.pmid || id.pmcid || id.arxiv)) continue;
      const bien = (t) => t.length > 15 && !/^https?:|^doi\b|^10\.\d/i.test(t);
      let t = limpio(a.innerText);
      // el enlace es el DOI: el título está en la misma ficha
      for (let e = a.parentElement, i = 0; e && !bien(t) && i < 6 && e !== document.body; e = e.parentElement, i++) t = [...e.querySelectorAll(TITULO)].map((x) => limpio(x.innerText)).find(bien) || t;
      pon({ titulo: bien(t) ? t : '', ...id });
    }
    return [...v.values()].slice(0, 200);
  }

  if (document.contentType === 'application/pdf') return { clase: 'pdf', obras: [{ ...enUrl(dir.href), titulo: '', autores: [], url: dir.href }] };
  const url = enUrl(dir.href);
  const suya = uno('citation_title', 'eprints.title', 'citation_doi') || url.doi || url.pmid || url.pmcid || url.arxiv || (uno('dc.title') && junto('dc.creator', 'dc.creator.personalname', 'dc.identifier').length) || nodos.length === 1;
  if (!suya) {
    const obras = varias();
    if (obras.length > 1) return { clase: 'lista', obras };
  }
  const o = obra();
  return { clase: o.titulo ? 'obra' : 'nada', obras: o.titulo ? [o] : [] };
})();
