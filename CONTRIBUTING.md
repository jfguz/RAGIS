# Cómo contribuir

Gracias por el interés. RAGIS es un proyecto pequeño, mantenido por una sola persona. Lo más útil ahora mismo es **probarlo con
tus artículos y contar qué falla**; también hacen falta personas que revisen las preguntas de la evaluación
([docs/VALIDACION.md](docs/VALIDACION.md)).

*English:* issues and pull requests in English are welcome. The code, comments and documentation are in Spanish.

## Avisar de un error o proponer algo

Abre un *issue* con la plantilla que corresponda. Incluye sistema, versión de Ollama y modelos, y lo que hiciste paso
a paso. **No pegues texto de tus artículos ni datos personales**: basta con la pregunta, lo que esperabas y lo que
salió. Si el error es de seguridad, no abras un *issue* público: escribe al responsable por un mensaje privado de
GitHub.

## Preparar el entorno

```sh
export RUSTUP_HOME=$PWD/.herramientas/rustup CARGO_HOME=$PWD/.herramientas/cargo PATH=$PWD/.herramientas/cargo/bin:$PATH
cargo clippy --release --all-targets -- -D warnings
cargo test --release
```

Las pruebas no necesitan red ni Ollama: usan un Ollama, un OpenAlex y una editorial simulados. La prueba de OCR se
salta el reconocimiento si no hay ningún motor (Vision en macOS, o `tesseract` y `pdftoppm`).

## Antes de enviar un *pull request*

- `cargo clippy --release --all-targets -- -D warnings` sin avisos y `cargo test --release` en verde.
- Una prueba que falle sin tu cambio y pase con él, si corriges un error.
- Si el cambio toca la búsqueda, las instrucciones del modelo o el verificador, mídelo con `rust-ragis eval` en la
  mitad de **ajuste** y di qué cambió (ver [docs/VALIDACION.md](docs/VALIDACION.md)). La mitad **reservada** se usa
  una sola vez por versión, para confirmar.
- Ningún archivo de código de más de 500 líneas (lo comprueba `tests/interfaz.rs`; las traducciones de `web/idiomas/` no cuentan).
- Sin dependencias nuevas salvo que hagan falta de verdad, y siempre con licencia permisiva compatible con AGPL-3.0 (MIT, Apache-2.0, BSD).
- La interfaz no puede usar estilos ni scripts en línea (la política de contenido los bloquea). Los textos nuevos de
  la interfaz llevan su traducción en `web/idiomas/en.json`.
- Nada de rutas locales, datos personales ni texto de artículos en el repositorio. El conjunto de referencia publica
  los fragmentos de evidencia como huellas SHA-256 (`rust-ragis eval --oro privado.json --publicar-oro …`).
- Mensajes de commit en español, en presente y con el porqué.

## Versiones

La 1.0.0 saldrá cuando la hayan probado personas ajenas al desarrollo; hasta entonces hay versiones beta (`0.N.0-beta`). Los cambios
se anotan en [CHANGELOG.md](CHANGELOG.md).

## Licencia

Al contribuir aceptas que tu aporte se publique con la licencia AGPL-3.0-or-later del proyecto (ver docs/LICENCIAS.md).

## Para empezar
Lee [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md) y busca los *issues* con la etiqueta `buen primer aporte`. El código de conducta está en [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) y la política de seguridad en [SECURITY.md](SECURITY.md). Antes de abrir un PR ejecuta `sh scripts/revisar_publicacion.sh`.
