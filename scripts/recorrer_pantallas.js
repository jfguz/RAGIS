// RAGIS · Abre todas las pantallas a las que se llega con un enlace y dice cuáles fallan. Ninguna prueba de Rust ejecuta la
// interfaz: esto sí. Se pega en la consola del navegador con una biblioteca de prueba que tenga de todo, y al terminar
// escribe la lista. Solo abre pantallas; no pulsa nada que cambie datos.
(async () => {
  const tope = 200; // pantallas
  const espera = 1200; // lo que tarda la más lenta, en milisegundos
  const malo = /(No se pudo abrir|Could not be opened)[^\n]*\n[^\n]*|is not defined|\bundefined\b|\bNaN\b|\[object \w+\]/;
  const forma = (h) => h.replace(/\d+/g, 'N').replace(/\?.*/, '');
  const cola = [...document.querySelectorAll('#menu a[href^="#"], #lateral a[href^="#"]')].map((a) => a.getAttribute('href').slice(1));
  const vistas = {}, hechas = new Set(), fallos = [];
  addEventListener('error', (e) => fallos.push([location.hash, e.message]));
  addEventListener('unhandledrejection', (e) => fallos.push([location.hash, String(e.reason?.message || e.reason)]));
  while (cola.length && hechas.size < tope) {
    const h = cola.shift();
    if (hechas.has(h) || (vistas[forma(h)] || 0) >= 2) continue;
    hechas.add(h);
    vistas[forma(h)] = (vistas[forma(h)] || 0) + 1;
    location.hash = `#${h}`;
    await new Promise((si) => setTimeout(si, espera));
    const m = document.querySelector('main');
    const e = malo.exec(m.innerText || '');
    if (e) fallos.push([h, e[0].replace(/\s+/g, ' ')]);
    const sobra = document.documentElement.scrollWidth - innerWidth;
    if (sobra > 2) fallos.push([h, `se sale ${sobra} px por la derecha`]);
    cola.push(...[...m.querySelectorAll('a[href^="#"]')].map((a) => a.getAttribute('href').slice(1)).filter(Boolean));
  }
  window.recorrido = { pantallas: hechas.size, tipos: Object.keys(vistas).length, fallos };
  console.table(fallos);
  console.log(`${hechas.size} pantallas de ${Object.keys(vistas).length} tipos · ${fallos.length} fallos`);
})();
