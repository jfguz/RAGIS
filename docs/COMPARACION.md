# RAGIS y otras herramientas

*(English: [COMPARISON.md](COMPARISON.md).)*

Leído en las páginas oficiales de cada una el **23 de diciembre de 2026** (ResearchRabbit, Consensus y la extensión de Zotero, el 27). Precios y límites cambian: comprueba los enlaces.

**Cómo leer las tablas.** «—» quiere decir que las páginas leídas no lo dicen, no que la herramienta no lo haga. De RAGIS se dice cómo
comprobarlo uno mismo, más abajo. **No se han hecho las mismas preguntas a todas:** NotebookLM y Elicit exigen una cuenta y subir los
artículos. Así que esto compara qué ofrecen, no cuál acierta más.

## Qué ofrece cada una

| | RAGIS | NotebookLM | Elicit | Zotero |
|---|---|---|---|---|
| Dónde trabaja | En tu equipo; un modelo externo solo si lo eliges | Servicio de Google | Servicio en línea | En tu equipo; sincronizar es opcional [6] |
| Precio | Gratis, AGPL-3.0 | Plan gratuito: 50 fuentes por cuaderno [1] | Plan gratuito para buscar y preguntar a artículos; la revisión sistemática, 49 USD al mes pagando el año [3] | Gratis, AGPL-3.0 [7] |
| Responde con tus documentos y su cita | Sí, con la página y un veredicto por frase | Sí, con la cita al pasaje [2] | Sí: pregunta a artículos con texto completo [3] y extrae datos con la frase que los apoya [4] | — |
| Dice si una frase de tu borrador la apoya su cita | Sí | — | — | — |
| Cribado | Sí | — | Sí, hasta 5 000 artículos en Pro [3] | — |
| Diagrama PRISMA | Sí | — | Sí [5] | — |
| Riesgo de sesgo y GRADE | Sí | — | — | — |
| Metaanálisis y análisis de datos | Sí | — | — | — |
| Entrevistas: pasarlas a texto, codificarlas y citarlas con su minuto | Sí, sin que la grabación salga de tu equipo. Falla sobre todo en los nombres propios; medido **solo con voces sintéticas** | Admite audio y vídeo como fuente, en los servidores de Google | — | — |
| Avisa de artículos retractados | Sí | — | — | Sí [8] |
| Citas dentro del procesador de textos | Las escribe en tu archivo de Word, como las de Zotero, y cambia su estilo. Tiene un panel para Word **sin probar en Word de verdad** | — | — | Complementos para Word, LibreOffice y Google Docs [9] |

| | RAGIS | ASReview | Rayyan | Covidence |
|---|---|---|---|---|
| Dónde trabaja | En tu equipo o en tu servidor | Se instala; hay versión para servidor [10] | Servicio en línea | Servicio en línea |
| Precio | Gratis, AGPL-3.0 | Gratis, Apache-2.0 [11] | Gratis hasta 3 revisiones; de pago desde 4,99 USD al mes por persona, pagando el año [12] | 339 USD al año por una revisión [14] |
| Ordena según lo ya decidido | Sí | Sí: es su especialidad [10] | Sí, también en el plan gratuito [12] | Sí, desde 25 decisiones [16] |
| Dice cuándo parar | No | No: lo decide la persona [10] | — | — |
| Dos personas a ciegas | Sí | Varias personas, en la versión para servidor; las páginas leídas no dicen si a ciegas [10] | Sí, en todos los planes [13] | Sí [15] |
| Riesgo de sesgo | Sí | — | De pago, desde Advanced: NOS y MMAT [12] | Sí [15] |
| Diagrama PRISMA | Sí | — | De pago, desde Essential [12] | Sí [15] |
| Certeza (GRADE) y metaanálisis | Sí | — | — | — |

| | RAGIS | ResearchRabbit | Consensus | Zotero |
|---|---|---|---|---|
| Parte de artículos tuyos y busca los relacionados, con un mapa | Sí, por las citas que comparten. En la prueba halló 4 de cada 10 obras de una revisión entre las 100 primeras | Sí: es su especialidad; más de 320 millones de artículos [17] | — | — |
| Cuántos estudios publicados dicen que sí o que no | Sí. Clasifica bien 7 de cada 10; se puede corregir | — | Sí, con los 5 a 20 más pertinentes de más de 400 millones; avisa de que a veces clasifica mal [18] | — |
| Ves la consulta antes de que salga | Sí, la de cada base | — | — | — |
| Guarda desde el navegador | Sí, con extensión propia **sin publicar en las tiendas**: se instala a mano. Probada solo en Edge | — | — | Sí, en Chrome, Firefox, Edge y Safari [19] |

Las cifras de RAGIS son de [VALIDACION.md](VALIDACION.md). Las otras no dan las suyas en las páginas leídas, así que no se pueden comparar.

## Cuándo conviene otra

- **Zotero**, para guardar desde cualquier navegador y citar mientras escribes: lleva años haciéndolo y reconoce muchas más páginas. RAGIS lee tu
  Zotero y sus citas valen en él: úsalos juntos.
- **ResearchRabbit**, para explorar un campo a partir de unos pocos artículos: su base es mucho mayor.
- **Consensus**, para saber rápido qué dice la literatura sobre una pregunta de sí o no, sin instalar nada.
- **NotebookLM**, si tus fuentes no son confidenciales y quieres algo inmediato, sin instalar nada, que admite también audio y vídeo. Responde
  un modelo que corre en los servidores de Google.
- **Elicit**, para cribar miles de artículos con IA. Publica sus cifras: 97 % de sensibilidad en títulos y resúmenes [5]. Las da la propia
  empresa.
- **ASReview**, si lo que buscas es ordenar un cribado grande con un método ya estudiado. RAGIS lee y escribe su formato.
- **Rayyan o Covidence**, para un equipo que no quiere mantener un servidor. Llevan
  años en uso; RAGIS no se ha usado todavía en ninguna revisión publicada.
- **R, SPSS, NVivo o ATLAS.ti**, para análisis que RAGIS no hace. RAGIS exporta guiones de R y proyectos REFI-QDA;
  estos últimos no se han abierto todavía en NVivo ni en ATLAS.ti.

## Qué tiene RAGIS que no se vio en las demás

Reunir en un solo sitio, y en tu equipo, el camino entero: buscar, cribar, comparar, analizar, ordenar la investigación y comprobar el borrador,
con cada dato unido a su frase y su página. A cambio, **lo ha usado una sola persona**, su modelo es pequeño y sus cifras las midió quien
lo programó ([VALIDACION.md](VALIDACION.md)).

## Compruébalo

Las cinco últimas necesitan el [código](../CONTRIBUTING.md), no el paquete ya compilado.

| Lo que se afirma | Cómo verlo |
|---|---|
| Trabaja sin conexión | Ajustes → Bases científicas → Modo sin red; apaga la wifi y pregunta |
| Cada frase con su página y su veredicto | Carga la biblioteca de ejemplo desde Inicio, acepta bajar sus PDF y haz una pregunta |
| El verificador no da por buenas frases falsas | `rust-ragis eval --juez eval/juez-casos.json --particion todas` |
| Los análisis coinciden con valores publicados | `cargo test --test estadistica -- --nocapture`, con los paquetes de cálculo ya instalados: si dice «OMITIDA», no comprobó nada |
| El metaanálisis coincide con `metafor` | `cargo test --test metafor` |
| Dos personas no ven lo que decidió la otra | `cargo test --lib segundo` |
| Un proyecto no ve los datos de otro | `cargo test --test equipos` |

Si alguien pasa las preguntas de `eval/` por otra herramienta con los mismos artículos, el resultado se puede añadir aquí.

## Fuentes

1. [Planes de Gemini Notebook (antes NotebookLM)](https://support.google.com/notebooklm/answer/16213268?hl=en)
2. [Preguntas frecuentes de Gemini Notebook](https://support.google.com/notebooklm/answer/16269187?hl=en)
3. [Precios de Elicit](https://elicit.com/pricing)
4. [Revisiones sistemáticas en Elicit](https://support.elicit.com/en/articles/14759154-systematic-reviews-in-elicit)
5. [Elicit y PRISMA 2020, con sus cifras](https://elicit.com/blog/evaluating-elicit-slr)
6. [Datos de Zotero](https://www.zotero.org/support/zotero_data)
7. [Licencia de Zotero](https://www.zotero.org/support/licensing)
8. [Zotero y Retraction Watch](https://www.zotero.org/blog/retracted-item-notifications/)
9. [Zotero y los procesadores de texto](https://www.zotero.org/support/word_processor_integration)
10. [Documentación de ASReview LAB](https://asreview.readthedocs.io/en/stable/lab/about.html)
11. [Código de ASReview](https://github.com/asreview/asreview)
12. [Precios de Rayyan](https://www.rayyan.ai/pricing/)
13. [Modo ciego de Rayyan](https://help.rayyan.ai/hc/en-us/articles/35305653554705-Understanding-Blinding-Labels-Reasons-and-Ratings-in-Collaborative-Reviews)
14. [Precios de Covidence](https://www.covidence.org/pricing/)
15. [Covidence para quien revisa](https://www.covidence.org/reviewers/)
16. [Covidence: ordenar por lo más pertinente](https://support.covidence.org/help/ai-feature-most-relevant-sorting)
17. [ResearchRabbit](https://www.researchrabbit.ai/)
18. [El medidor de Consensus](https://help.consensus.app/en/articles/10069920-the-consensus-meter)
19. [Añadir obras a Zotero](https://www.zotero.org/support/adding_items_to_zotero)
