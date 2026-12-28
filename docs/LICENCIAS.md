# Licencias

RAGIS se publica con **GNU Affero General Public License v3.0 o posterior** (`LICENSE`). Usarlo para investigar, escribir o enseñar no
impone ninguna condición. Quien lo modifique y lo distribuya debe ofrecer el código de esa versión con la misma licencia. Y quien ponga una
versión modificada en un servidor para otras personas debe ofrecer ese código a quienes entren (apartado 13). Tener en un servidor la versión
sin cambios no pide nada más.

La lista completa de lo que lleva o usa RAGIS, con su autoría y su licencia, está en [`NOTICE`](../NOTICE) (lo escribe
`scripts/avisos.py`) y, resumida, en Ajustes → Saber más. El paquete que se reparte lleva además el texto de cada licencia en
`licencias-rust/`.

## Paquetes de Rust

424 paquetes (contados el 27-12-2026 para todas las plataformas con `cargo metadata`), todos con licencias que la AGPL-3.0 admite: MIT o Apache-2.0 en
casi todos, y además ISC, BSD, Zlib, Unicode-3.0, Unlicense, 0BSD, CC0 y CDLA-Permissive-2.0 (los certificados raíz de
`webpki-roots`). Ninguno exige GPL ni AGPL.

Symphonia, que lee las grabaciones, tiene licencia MPL-2.0. Se puede juntar con la AGPL-3.0 (apartado 3.3 de la MPL). RAGIS la usa sin
cambios; si alguien modifica sus archivos, tiene que ofrecer esos archivos con la MPL-2.0.

SQLite va dentro del programa y es de dominio público.

## Lo que viaja con el paquete

| Pieza | Licencia | Dónde está el texto |
|---|---|---|
| PDFium (Google), que lee y dibuja los PDF | BSD-3-Clause y Apache-2.0, más las de sus partes (FreeType, ICU, OpenJPEG, libjpeg-turbo…) | `licencias-pdfium/` del paquete |
| Estilos de cita CSL, dentro de `hayagriva` | CC BY-SA 3.0, de los autores del proyecto [Citation Style Language](https://citationstyles.org) | `NOTICE` de `hayagriva` |

Los estilos CSL son datos que el programa lee, van sin cambios y conservan su licencia y su autoría. APA 7 es código propio.

## Lo que no viaja con el paquete

Los modelos los descargas tú con Ollama y cada uno tiene su licencia: `bge-m3` es MIT; lee la del modelo de respuestas que elijas. Los de voz,
si los pides, son Whisper large-v3-turbo (MIT) y Whisper small (Apache-2.0), de OpenAI.
Tesseract (Apache-2.0) y Poppler (GPL) solo se ejecutan como programas aparte, si los tienes instalados.

## Métodos y guías que sigue

PRISMA 2020, PRISMA-P, PRISMA-S, STROBE, COSMIN, SRQR, COREQ, RoB 2, ROBINS-I, QUADAS-2, QUIPS, GRADE y las plantillas de prerregistro de OSF son
trabajo de sus autores, citados en `NOTICE`. RAGIS explica sus apartados con palabras propias y enlaza al original, que es el que vale.

## Datos del repositorio

- `ejemplo/`: solo metadatos de artículos de acceso abierto con licencia CC BY.
- `eval/`: preguntas, DOI, títulos, años y huellas SHA-256. Sin texto de artículos.
- `tests/datos/`: respuestas y documentos inventados, salvo `metafor.json`, que lleva conjuntos de datos de ejemplo de `metafor` (como
  `dat.bcg`, los ensayos de la vacuna BCG) y los resultados que da ese paquete.
