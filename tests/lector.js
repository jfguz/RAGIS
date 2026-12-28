// RAGIS · prueba del lector de textos en un navegador de verdad, sin que suene nada: la voz se cambia por una de mentira.
// Uso: abrir un documento con texto, pegarlo en la consola y llamar a `await probarLector()`. Devuelve lo que falla; [] si nada.
globalThis.probarLector = async function probarLector() {
  const m = await import('/js/lector.js');
  const fallos = [];
  const es = (que, hay, quiero) => { if (JSON.stringify(hay) !== JSON.stringify(quiero)) fallos.push({ que, hay, quiero }); };

  // ---------------------------------------------------------------- frases
  const corta = (t, i = 'es') => m.frases(t, i).map(([a, b]) => t.slice(a, b));
  es('una detrás de otra', corta('Primera frase. ¿Y la segunda? ¡Tercera!'), ['Primera frase.', '¿Y la segunda?', '¡Tercera!']);
  es('abreviaturas', corta('Lo dicen Steger et al. (2006, p. 12). Y V. Frankl también. Véase la fig. 3 y el cap. Dos.'), ['Lo dicen Steger et al. (2006, p. 12).', 'Y V. Frankl también.', 'Véase la fig. 3 y el cap. Dos.']);
  es('decimales y espacios', corta('  r = .45, p < .001. \n\n Fin  '), ['r = .45, p < .001.', 'Fin']);
  es('lo que no tiene letras no se lee', corta('— * * * —'), []);
  es('en inglés', corta('It works, e.g. here. Dr. Smith agrees.', 'en'), ['It works, e.g. here.', 'Dr. Smith agrees.']);

  // ---------------------------------------------------------------- ajustes guardados
  const fabrica = m.limpios(null);
  es('lo roto no entra', m.limpios({ letra: 900, alto: 'x', ancho: 3, fondo: '"><b>', prisa: 40, voces: { es: 7 } }), fabrica);
  es('lo bueno sí', m.limpios({ letra: 24, alto: 2, ancho: 0, fondo: 'sepia', prisa: 1.5, voces: { es: 'x' } }), { letra: 24, alto: 2, ancho: 0, fondo: 'sepia', prisa: 1.5, voces: { es: 'x' } });

  // ---------------------------------------------------------------- voces
  const voz = (name, lang, localService, de = false) => ({ name, lang, localService, default: de, voiceURI: name });
  es('nunca una de internet', m.vozPara('es', {}, m.vocesDeAqui([voz('Google español', 'es-ES', false, true), voz('Rara', 'es-MX', true), voz('Paulina', 'es-MX', true)])).name, 'Paulina');
  es('ni aunque estuviera elegida', m.vozPara('es', { es: 'Google español' }, m.vocesDeAqui([voz('Google español', 'es-ES', false)])), null);
  es('la elegida manda', m.vozPara('es', { es: 'Rara' }, [voz('Paulina', 'es-MX', true), voz('Rara', 'es-MX', true)]).name, 'Rara');

  // ---------------------------------------------------------------- leer: la voz solo apunta lo que diría
  const h = speechSynthesis;
  const dicho = [];
  let ultima = null;
  const caja = document.createElement('div');
  document.querySelector('#vista').append(caja);
  const antes = localStorage.getItem('ragis.lector');
  // hay navegadores que tardan en dar la lista de voces
  for (let i = 0; i < 20 && !h.getVoices().length; i += 1) await new Promise((r) => { setTimeout(r, 100); });
  const todas = h.getVoices();
  try {
    h.speak = (u) => { dicho.push(u); ultima = u; };
    h.cancel = () => {};
    const l = m.lector(caja, { html: '<h3>No se lee</h3><p class="parrafo">La primera frase del texto que vamos a escuchar. La segunda <b>es</b> otra.</p><p class="parrafo">***</p><p class="parrafo">Y la última de todas.</p>' });
    const b = (que) => caja.querySelector(`.barra-visor [data-l=${que}]`);
    const senalado = () => { const x = CSS.highlights?.get('leyendose'); return x ? [...x].map(String).join() : caja.querySelector('.leyendose')?.textContent; };
    const acaba = () => { ultima.onstart(); ultima.onend(); };

    h.getVoices = () => [voz('Google español', 'es-ES', false, true)];
    b('oir').click();
    es('con voces de internet no habla', dicho.length, 0);
    es('y lo dice', /internet/.test(document.querySelector('#avisos').textContent), true);
    h.getVoices = () => todas;
    b('oir').click();
    ultima.onend();
    ultima.onend();
    es('si no suena, lo dice y no pasa el texto en silencio', [dicho.length, b('parar').hidden, /no suena/.test(document.querySelector('#avisos').textContent)], [2, true, true]);
    dicho.length = 0;
    if (!m.vozPara('es')) return [...fallos, { que: 'este equipo no tiene voz en español: lo demás no se ha probado' }];

    b('oir').click();
    es('empieza por la primera', [ultima.text, senalado(), ultima.voice.localService], ['La primera frase del texto que vamos a escuchar.', 'La primera frase del texto que vamos a escuchar.', true]);
    es('el botón es ahora la pausa', b('oir').textContent, document.documentElement.lang === 'en' ? 'Pause' : 'Pausa');
    ultima.onboundary({ charIndex: 17 });
    b('oir').click();
    acaba(); // el final de una frase cortada llega tarde: no cuenta
    es('en pausa no sigue', dicho.length, 1);
    b('oir').click();
    es('sigue por la palabra donde iba', ultima.text, 'del texto que vamos a escuchar.');
    acaba();
    es('la segunda, aunque tenga negritas', [ultima.text, senalado()], ['La segunda es otra.', 'La segunda es otra.']);
    acaba();
    es('salta el párrafo sin letras', ultima.text, 'Y la última de todas.');
    b('antes').click();
    es('atrás, al párrafo de antes', ultima.text, 'La segunda es otra.');
    b('sigue').click();
    acaba();
    es('al final se para', [b('parar').hidden, senalado() ?? null], [true, null]);
    const n = dicho.length;
    l.texto.focus();
    l.texto.dispatchEvent(new KeyboardEvent('keydown', { key: 'p', bubbles: true }));
    es('la tecla P', dicho.length, n + 1);
    l.texto.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    es('Escape lo para', b('parar').hidden, true);
    caja.querySelector('select[data-l=prisa]').value = '1.5';
    caja.querySelector('select[data-l=prisa]').dispatchEvent(new Event('change', { bubbles: true }));
    b('oir').click();
    es('la velocidad', ultima.rate, 1.5);
    dispatchEvent(new Event('pagehide'));
    es('al cerrar la pestaña se calla', b('parar').hidden, true);
    es('se recuerda', JSON.parse(localStorage.getItem('ragis.lector')).prisa, 1.5);
  } finally {
    m.callar();
    delete h.speak; delete h.cancel; delete h.getVoices;
    if (antes === null) localStorage.removeItem('ragis.lector'); else localStorage.setItem('ragis.lector', antes);
    caja.remove();
    document.querySelectorAll('#avisos .aviso').forEach((x) => x.remove());
  }
  return fallos;
};
