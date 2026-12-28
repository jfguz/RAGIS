#!/bin/sh
# Crea dist/rust-ragis-<versión>-<sistema>-<arquitectura>.tar.gz con el programa listo para usar y su SHA-256.
# No publica nada: el archivo queda en dist/ para revisarlo y subirlo a mano. Con --sin-pruebas, solo compila y empaqueta.
set -eu
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
if [ -x "$RAIZ/.herramientas/cargo/bin/cargo" ]; then
  export RUSTUP_HOME="$RAIZ/.herramientas/rustup" CARGO_HOME="$RAIZ/.herramientas/cargo" PATH="$RAIZ/.herramientas/cargo/bin:$PATH"
fi
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
SO=$(uname -s | tr 'A-Z' 'a-z'); ARQ=$(uname -m)
NOMBRE="rust-ragis-$VERSION-$SO-$ARQ"
sh scripts/pdfium.sh
echo "→ Pruebas y compilación ($NOMBRE)…"
if [ "${1:-}" != --sin-pruebas ]; then
  cargo clippy --release --all-targets --quiet -- -D warnings
  CARGO_PROFILE_RELEASE_LTO=off cargo test --release --quiet # el paquete sí la lleva; aquí solo alarga la espera
fi
OBJETIVO="${CARGO_TARGET_DIR:-$RAIZ/target}/paquete"
# el programa que se reparte no lleva dentro las rutas de este equipo
RUSTFLAGS="--remap-path-prefix=$RAIZ/.herramientas/cargo=/cargo --remap-path-prefix=$RAIZ=/ragis --remap-path-prefix=$HOME=/hogar" \
  cargo build --release --quiet --target-dir "$OBJETIVO"
if strings -a "$OBJETIVO/release/rust-ragis" | grep -qF -e "$RAIZ" -e "$HOME/"; then echo "El programa lleva rutas de este equipo: no se empaqueta." >&2; exit 1; fi
TMP=$(mktemp -d); DEST="$TMP/$NOMBRE"
mkdir -p "$DEST/bin"
cp "$OBJETIVO/release/rust-ragis" "$DEST/bin/"
cp .herramientas/pdfium/libpdfium.* "$DEST/bin/"
mkdir -p "$DEST/licencias-pdfium" && cp .herramientas/pdfium/LICENSE .herramientas/pdfium/licencias/* "$DEST/licencias-pdfium/"
if [ "$SO" = darwin ] && command -v swiftc >/dev/null 2>&1; then swiftc -O ocr/ragis-ocr.swift -o "$DEST/bin/ragis-ocr"; fi # Vision solo existe en macOS
python3 scripts/avisos.py "$DEST/licencias-rust"
cp README.md README.es.md LICENSE NOTICE CHANGELOG.md CONTRIBUTING.md CITATION.cff SECURITY.md CODE_OF_CONDUCT.md "$DEST/"
cp -R ejemplo "$DEST/"
cp -R navegador "$DEST/" # la extensión del navegador: la misma que se baja en Ajustes
mkdir -p "$DEST/docs" && cp docs/*.md "$DEST/docs/" && cp -R docs/imagenes "$DEST/docs/" # los README enlazan con ellas
mkdir -p "$DEST/eval" "$DEST/scripts"
cp eval/literatura-oro.json eval/doi-oro.json eval/navegador.json "$DEST/eval/"
cp scripts/eval_literatura.py scripts/eval_doi.py scripts/eval_pdfs.py scripts/construir_oro_doi.py scripts/uso_continuo_literatura.py scripts/probar_navegador.py "$DEST/scripts/"
cp instalar.sh desinstalar.sh iniciar.sh "$DEST/"
cp scripts/servicio.sh scripts/escritos.sh scripts/instalador.sh scripts/cambios.sh "$DEST/scripts/"
chmod +x "$DEST/instalar.sh" "$DEST/desinstalar.sh" "$DEST/iniciar.sh"
mkdir -p dist
COPYFILE_DISABLE=1 tar -C "$TMP" -czf "dist/$NOMBRE.tar.gz" "$NOMBRE"
( cd dist && { shasum -a 256 "$NOMBRE.tar.gz" 2>/dev/null || sha256sum "$NOMBRE.tar.gz"; } > "$NOMBRE.tar.gz.sha256" )
rm -rf "$TMP"
echo "→ Listo: dist/$NOMBRE.tar.gz"
cat "dist/$NOMBRE.tar.gz.sha256"
