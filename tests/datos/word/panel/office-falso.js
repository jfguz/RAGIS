// Un Word de mentira para probar el panel sin Word. Hace lo justo de Office.js y es igual de estricto en lo que importa:
// una propiedad no se puede leer sin haberla pedido con `load` y esperado a `sync`.
(() => {
  const doc = { parrafos: [], notas: [], marcas: {}, propiedades: {}, cursor: { p: 0, i: 0 } };
  const texto = (nodos) => nodos.map((n) => (n.dentro ? texto(n.dentro) : n.texto)).join('');
  const letra = () => ({ italic: false, bold: false, superscript: false });
  const nuevo = (x) => ({ texto: x, font: letra() });
  let pendientes = [];

  /** Un objeto cuyas propiedades solo existen después de `load` y `sync`. */
  const cosa = (leer, resto) => {
    const v = {};
    const o = { ...resto, load(que) { const l = String(que).split(',').map((x) => x.trim()); pendientes.push(() => l.forEach((k) => { v[k.split('/')[0]] = leer[k.split('/')[0]](l); })); return o; } };
    Object.keys(leer).forEach((k) => Object.defineProperty(o, k, { get() { if (!(k in v)) throw new Error(`PropertyNotLoaded: ${k}`); return v[k]; }, set(x) { if (!leer[`${k}=`]) throw new Error(`${k} es de solo lectura`); leer[`${k}=`](x); }, enumerable: true }));
    return o;
  };

  /** Unos nodos seguidos dentro de `caja` (un párrafo o un campo). */
  function tramo(caja, nodos) {
    const fuente = {};
    ['italic', 'bold', 'superscript'].forEach((k) => Object.defineProperty(fuente, k, { set(x) { nodos.forEach((n) => { n.font[k] = !!x; }); } }));
    const r = cosa({ text: () => texto(nodos) }, {
      font: fuente,
      insertText(x, donde) {
        if (!['Replace', 'Start', 'End'].includes(donde)) throw new Error('InvalidArgument: insertText');
        const n = nuevo(x);
        if (donde === 'Replace') {
          const i = nodos.length ? caja.indexOf(nodos[0]) : caja.length;
          caja.splice(i, nodos.length, n);
          // al sustituir todo lo que abarca un marcador, Word lo quita
          Object.entries(doc.marcas).forEach(([k, m]) => { if (m.caja === caja && m.nodos.every((y) => nodos.includes(y))) delete doc.marcas[k]; });
          nodos.splice(0, nodos.length, n);
        } else {
          caja.splice(donde === 'End' ? caja.indexOf(nodos.at(-1)) + 1 : caja.indexOf(nodos[0]), 0, n);
          nodos[donde === 'End' ? 'push' : 'unshift'](n);
        }
        return tramo(caja, [n]);
      },
      insertBookmark(nombre) {
        if (!/^_?[A-Za-z]\w*$/.test(nombre) || nombre.length > 40) throw new Error(`InvalidArgument: marcador ${nombre}`);
        doc.marcas[nombre] = { caja, nodos: [...nodos] };
      },
      getRange(donde) {
        if (donde === 'After' || donde === 'End') return punto(caja, () => caja.indexOf(nodos.at(-1)) + 1);
        throw new Error(`InvalidArgument: getRange ${donde}`);
      },
    });
    return r;
  }

  /** Un punto entre dos nodos. */
  function punto(caja, donde) {
    const meter = (n) => { const i = donde(); caja.splice(i, 0, n); if (caja === doc.parrafos[doc.cursor.p] && doc.cursor.i >= i) doc.cursor.i += 1; };
    return cosa({ text: () => '' }, {
      donde,
      insertText(x) { const n = nuevo(x); meter(n); return tramo(caja, [n]); },
      insertField(_donde, tipo, x) {
        if (tipo !== 'Addin') throw new Error('Solo Addin');
        const n = { code: ` ADDIN ${x || ''} `, dentro: [], font: letra() };
        meter(n);
        return campo(caja, n);
      },
      getRange: () => punto(caja, donde),
      paragraphs: { getFirst: () => parrafo(caja), getLast: () => parrafo(caja) },
    });
  }

  const campo = (caja, n) => cosa({ code: () => n.code, 'code=': (x) => { n.code = x; } }, {
    get result() { return tramo(n.dentro, [...n.dentro]); },
    select() { doc.cursor = { p: Math.max(0, doc.parrafos.indexOf(caja)), i: caja.indexOf(n) + 1 }; },
  });

  const campos = (cajas) => {
    const col = cosa({ items: (l) => cajas().flatMap((c) => c.filter((n) => n.dentro).map((n) => { const f = campo(c, n); if (l.some((x) => x === 'items/code')) f.load('code'); return f; })) }, {});
    const cargar = col.load;
    col.load = (q) => { cargar(q); const antes = pendientes.pop(); pendientes.push(() => { const p = pendientes; pendientes = []; antes(); pendientes.forEach((x) => x()); pendientes = p; }); return col; };
    return col;
  };
  const parrafo = (p) => cosa({ text: () => texto(p) }, {
    fields: campos(() => [p]),
    getRange(donde) {
      if (donde !== 'Start') throw new Error(`InvalidArgument: getRange ${donde}`);
      return { expandTo: (fin) => cosa({ text: () => texto(p.slice(0, fin.donde())) }, {}) };
    },
  });
  const notas = (clase) => cosa({ items: () => doc.notas.filter((n) => n.clase === clase).map((n) => ({ body: { fields: campos(() => [n.nodos]) } })) }, {});

  const contexto = () => ({
    async sync() { await null; const p = pendientes; pendientes = []; p.forEach((x) => x()); doc.pintar?.(); },
    document: {
      body: { fields: campos(() => doc.parrafos), footnotes: notas('pie'), endnotes: notas('final'), getRange: () => ({ getBookmarks: (ocultos) => { const r = {}; pendientes.push(() => { r.value = Object.keys(doc.marcas).filter((n) => ocultos || !n.startsWith('_')); }); return r; } }) },
      getSelection: () => punto(doc.parrafos[doc.cursor.p], () => doc.cursor.i),
      getBookmarkRangeOrNullObject(nombre) {
        const m = doc.marcas[nombre];
        if (!m) return { isNullObject: true, load() {} };
        return Object.assign(tramo(m.caja, m.nodos), { isNullObject: false });
      },
      properties: { customProperties: {
        add(k, v) { doc.propiedades[k] = v; },
        getItemOrNullObject(k) { const hay = k in doc.propiedades; return hay ? Object.assign(cosa({ value: () => doc.propiedades[k] }, {}), { isNullObject: false }) : { isNullObject: true, load() {} }; },
      } },
    },
  });

  // ------------------------------------------------ para las pruebas
  const x = (s) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
  const enXml = (nodos) => {
    const rpr = (f) => `<w:rPr>${f.bold ? '<w:b/>' : ''}${f.italic ? '<w:i/>' : ''}${f.superscript ? '<w:vertAlign w:val="superscript"/>' : ''}</w:rPr>`;
    const r = (d, f) => `<w:r>${rpr(f)}${d}</w:r>`;
    return nodos.map((n) => {
      const [k] = Object.entries(doc.marcas).find(([, m]) => m.nodos[0] === n) || [];
      const id = Object.keys(doc.marcas).indexOf(k);
      const d = n.dentro ? r('<w:fldChar w:fldCharType="begin"/>', n.font) + r(`<w:instrText xml:space="preserve">${x(n.code)}</w:instrText>`, n.font) + r('<w:fldChar w:fldCharType="separate"/>', n.font) + enXml(n.dentro) + r('<w:fldChar w:fldCharType="end"/>', n.font) : r(n.texto.split('\n').map((y) => `<w:t xml:space="preserve">${x(y)}</w:t>`).join('<w:br/>'), n.font);
      return k ? `<w:bookmarkStart w:id="${id}" w:name="${k}"/>${d}<w:bookmarkEnd w:id="${id}"/>` : d;
    }).join('');
  };
  window.falso = {
    doc, leer: () => doc.parrafos.map(texto), xml: () => doc.parrafos.map((p) => `<w:p>${enXml(p)}</w:p>`).join(''),
    empezar(parrafos) { doc.parrafos = parrafos.map((p) => [nuevo(p)]); doc.marcas = {}; doc.propiedades = {}; doc.notas = []; },
    /** Pone el cursor detrás de unas palabras del párrafo `p`. */
    cursor(p, detras) {
      const nodos = doc.parrafos[p];
      const i = nodos.findIndex((n) => !n.dentro && n.texto.includes(detras));
      const c = nodos[i].texto.indexOf(detras) + detras.length;
      const resto = nodos[i].texto.slice(c);
      nodos[i].texto = nodos[i].texto.slice(0, c);
      if (resto) nodos.splice(i + 1, 0, nuevo(resto));
      doc.cursor = { p, i: i + 1 };
    },
  };
  falso.empezar(['Primer párrafo con una frase.', 'Segundo párrafo.', '']);
  window.Word = { run: async (f) => { const c = contexto(); const r = await f(c); await c.sync(); return r; }, FieldType: { addin: 'Addin' } };
  window.Office = { onReady: async () => ({ host: 'Word', platform: 'Mac' }), context: { displayLanguage: new URLSearchParams(location.search).get('l') || 'es-ES', requirements: { isSetSupported: () => true } } };
})();
