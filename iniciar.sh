#!/bin/sh
# Abre RAGIS sin instalarlo como servicio, con los datos en esta carpeta (Ctrl+C para parar). Para instalarlo: sh instalar.sh
# Runs RAGIS without installing it as a service, with its data in this folder (Ctrl+C to stop). To install it: sh instalar.sh
#   sh iniciar.sh            para ti / just for you: http://127.0.0.1:19991 (RAGIS_PUERTO=… lo cambia / changes it)
#   sh iniciar.sh servidor   el servidor de equipos ya configurado / the team server, once set up
cd "$(dirname "$0")" || exit 1
RAGIS_RAIZ="$(pwd -P)"; export RAGIS_RAIZ
[ -x bin/rust-ragis ] || { echo "Falta bin/rust-ragis: ejecuta antes sh instalar.sh / bin/rust-ragis is missing: run sh instalar.sh first" >&2; exit 1; }
if [ "${1:-}" = servidor ]; then exec "$RAGIS_RAIZ/bin/rust-ragis" equipos servir; fi
if [ ! -f datos/config.json ]; then
  I="${RAGIS_IDIOMA:-}"
  if [ -z "$I" ] && [ -t 0 ]; then
    printf 'Idioma / Language:  1) Español  2) English  [1] '; read -r R || R=""
    case "$R" in 2|en|EN|English|english) I=en ;; *) I=es ;; esac
  fi
  [ -n "$I" ] && ./bin/rust-ragis idioma "$I"
  # el modelo de siempre es la variante de Apple Silicon: en otro equipo, la normal
  case "$(uname -s)-$(uname -m)" in Darwin-arm64) ;; *) ./bin/rust-ragis configurar --modelo-chat qwen3.5:4b >/dev/null ;; esac
fi
exec "$RAGIS_RAIZ/bin/rust-ragis" # con la ruta entera, instalar.sh reconoce que es el suyo
