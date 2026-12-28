#!/bin/sh
# Deja PDFium (la biblioteca que lee y dibuja los PDF) en .herramientas/pdfium.
# Si ya está, no hace nada. Si falta, descarga la versión fijada de github.com/bblanchon/pdfium-binaries (unos 4 MB)
# y comprueba su SHA-256: si no coincide, no se usa. Sin PDFium, RAGIS lee el texto, pero no enseña páginas.
set -eu
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="chromium/8206"
DEST="$RAIZ/.herramientas/pdfium"
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)  QUE=mac-arm64; LIB=libpdfium.dylib; SUMA=ff8b91a67548f723170700a4b6ca68d4facf40c12996b503f33b7a8b440fbc45 ;;
  Darwin-x86_64) QUE=mac-x64;   LIB=libpdfium.dylib; SUMA=db2e919b147fb3135ee7a8c4ee6266facf0639c29c15f4b057b13d57a0101122 ;;
  Linux-x86_64)  QUE=linux-x64; LIB=libpdfium.so;    SUMA=d9a0530e58ba813240eb699ad47c1c699e4dd6f967941b4a76ca1e9e61f38d89 ;;
  *) [ "${1:-}" = --hay ] && exit 1
     echo "No hay una copia fijada de PDFium para $(uname -s) $(uname -m)." >&2
     echo "Pon libpdfium en $DEST o indica dónde está con RAGIS_PDFIUM." >&2; exit 1 ;;
esac
[ "${1:-}" = --hay ] && exit 0 # solo se pregunta si hay una copia para este sistema
[ -f "$DEST/$LIB" ] && [ -f "$DEST/licencias/pdfium.txt" ] && exit 0
echo "→ Descargando PDFium $VERSION ($QUE)…"
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
curl --proto '=https' --tlsv1.2 -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/$VERSION/pdfium-$QUE.tgz" -o "$TMP/pdfium.tgz"
HAY=$( (shasum -a 256 "$TMP/pdfium.tgz" 2>/dev/null || sha256sum "$TMP/pdfium.tgz") | cut -d' ' -f1)
if [ "$HAY" != "$SUMA" ]; then echo "La suma SHA-256 de PDFium no coincide: no se instala ($HAY)." >&2; exit 1; fi
mkdir -p "$TMP/x" "$DEST/licencias"
tar -xzf "$TMP/pdfium.tgz" -C "$TMP/x" "lib/$LIB" LICENSE licenses
cp "$TMP/x/LICENSE" "$DEST/LICENSE"; cp "$TMP/x/licenses/"* "$DEST/licencias/"
cp "$TMP/x/lib/$LIB" "$DEST/$LIB.nuevo" && mv -f "$DEST/$LIB.nuevo" "$DEST/$LIB"
echo "  PDFium listo en .herramientas/pdfium"
