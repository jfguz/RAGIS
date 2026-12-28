#!/bin/sh
# Para y quita los servicios de RAGIS que son de esta carpeta, y solo esos. No borra datos ni el programa.
# Stops and removes the RAGIS services that belong to this folder, and only those. Keeps the data and the program.
#   --modo individual|servidor   solo ese / only that one        --comprobar   dice qué quitaría / says what it would remove
set -u
: "${HOME:?}"
CARPETA="$(cd "$(dirname "$0")" && pwd -P)" || exit 1
FINAL="" MODO=individual IDIOMA="${RAGIS_IDIOMA:-}" MODOS="individual servidor" SOLO_VER=no
[ -f "$CARPETA/scripts/servicio.sh" ] || { echo "Falta scripts/servicio.sh / Missing file" >&2; exit 1; }
. "$CARPETA/scripts/servicio.sh"
case "$IDIOMA" in es|en) ;; *)
  IDIOMA="$(cat "$CARPETA/datos/config.json" "$CARPETA/equipos/servidor.json" 2>/dev/null | sed -n 's/.*"idioma": *"\([a-z][a-z]\)".*/\1/p' | head -n 1)" ;; esac
case "$IDIOMA" in es|en) ;; *) IDIOMA=es; case "${LC_ALL:-${LANG:-}}" in en*) IDIOMA=en ;; esac ;; esac
while [ $# -gt 0 ]; do
  case "$1" in
    --modo) case "${2:-}" in individual|servidor) MODOS="$2"; shift 2 ;; *) m "--modo admite: individual servidor" "--modo takes: individual servidor" >&2; exit 2 ;; esac ;;
    --comprobar|--check) SOLO_VER=si; shift ;;
    --ayuda|--help|-h) sed -n '2,4s/^# *//p' "$0"; exit 0 ;;
    *) m "Opción desconocida: $1" "Unknown option: $1" >&2; exit 2 ;;
  esac
done

QUITADOS=0; MAL=0
for MODO in $MODOS; do
  for S in $(servicios_de "$CARPETA" "$MODO"); do
    if [ "$SOLO_VER" = si ]; then m "Quitaría el servicio $S" "Would remove service $S"; QUITADOS=$((QUITADOS + 1)); continue; fi
    if quitar_servicio "$S"; then m "✓ Servicio $S parado y quitado" "✓ Service $S stopped and removed"; QUITADOS=$((QUITADOS + 1))
    elif [ "$DUENO" = ajeno ]; then m "! $S también lo usa $DUENO_ES: no lo toco" "! $S is also used by $DUENO_ES: I will not touch it" >&2; MAL=1
    else m "✗ $S no se pudo parar" "✗ $S could not be stopped" >&2; MAL=1; fi
  done
done
[ "$QUITADOS" -gt 0 ] || [ "$MAL" = 1 ] || m "Esta cuenta no tiene ningún servicio de RAGIS de esta carpeta: $CARPETA" "This account has no RAGIS service from this folder: $CARPETA"
if [ -f "$CARPETA/servicio/quitar-con-sudo.sh" ]; then
  m "Si lo instalaste como servicio del sistema, se quita con:" "If you installed it as a system service, remove it with:"
  printf "  sudo sh '%s'\n" "$CARPETA/servicio/quitar-con-sudo.sh"
fi
for D in datos equipos; do [ ! -d "$CARPETA/$D" ] || m "Tus datos siguen en $CARPETA/$D" "Your data are still in $CARPETA/$D"; done
[ "$SOLO_VER" = si ] || m "Para volver a ponerlo: sh instalar.sh. Si ya no quieres nada, borra la carpeta tú mismo: dentro van también los datos y sus copias." \
  "To put it back: sh instalar.sh. If you no longer want anything, delete the folder yourself: the data and their backups are in there too."
exit "$MAL"
