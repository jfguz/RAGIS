#!/bin/sh
# RAGIS · instalador para macOS y Linux, desde el código o desde el paquete. / Installer, from the source code or the package.
#   sh instalar.sh              pregunta lo necesario, lo resume y solo entonces instala / asks, sums up, then installs
#   sh instalar.sh --comprobar  enseña lo que haría sin tocar nada / shows what it would do without touching anything
#   sh instalar.sh --ayuda      todas las opciones / every option
# Volver a ejecutarlo actualiza y conserva los datos. No pide contraseñas ni claves, y nunca usa sudo por su cuenta.
set -u
: "${HOME:?}"
RAIZ="$(cd "$(dirname "$0")" && pwd -P)" || exit 1
IDIOMA=es MODO=individual CARPETA="$RAIZ" FINAL="" SERVICIO=""
for PIEZA in servicio escritos; do
  [ -f "$RAIZ/scripts/$PIEZA.sh" ] || { echo "Falta scripts/$PIEZA.sh: descomprime el paquete entero. / Missing file: unpack the whole package." >&2; exit 1; }
done
. "$RAIZ/scripts/servicio.sh"
. "$RAIZ/scripts/escritos.sh"

ETAPA=preguntas        # preguntas → preparando → cambiando → hecho: dice qué hay que deshacer si se corta
FALLOS=0
PRUEBA_PID=""
AUX=""

# ------------------------------------------------------------------ opciones

ayuda() {
  if [ "$IDIOMA" = en ]; then cat <<'FIN'
RAGIS installer. Usage: sh instalar.sh [options]
Without options it asks in the terminal. Every option also works as a variable (RAGIS_PUERTO=19992 …). Without a terminal it does
not ask: whatever you do not say takes a safe value (one person, only from this computer, no model downloads).

  --comprobar                     check everything and show what it would do; touches nothing
  --sin-preguntas                 do not ask, even in a terminal
  --preguntar                     ask even if the input is not a terminal
  --idioma es|en                  RAGIS_IDIOMA
  --modo individual|servidor      RAGIS_MODO            one person, or a server for a team
  --carpeta <folder>              RAGIS_CARPETA         where the program and the data live
  --servicio <name>               RAGIS_SERVICIO        name of the service, to have more than one
  --puerto <n>                    RAGIS_PUERTO          19991 (one person) or 19990 (server)
  --copia-cada <hours>            RAGIS_COPIA_CADA      24; 0 = never
  --copia-en <folder>|no          RAGIS_COPIA_EN        repeat each backup there, better on another disk
  --respuestas ollama|otro|despues  RAGIS_RESPUESTAS    what answers: Ollama, another local program, or decide later
  --ollama <address>              RAGIS_OLLAMA          http://127.0.0.1:11434
  --direccion <address>           RAGIS_DIRECCION       with «otro»: http://127.0.0.1:1234/v1
  --modelo <name>                 RAGIS_MODELO          with «otro»
  --descargar-modelos si|no       RAGIS_DESCARGAR_MODELOS   no
  --sin-internet si|no            RAGIS_SIN_INTERNET    no
  --pruebas si|no                 RAGIS_PRUEBAS         from the source code, run the tests as well; no
  --quitar-cuarentena si|no       RAGIS_QUITAR_CUARENTENA   macOS, unsigned package downloaded with a browser; no
Server only:
  --entrada local|proxy|certificado   RAGIS_ENTRADA     only from here (to try it), behind a proxy with HTTPS, or your certificate
  --nombre <name>                 RAGIS_NOMBRE          the name people type: ragis.university.edu
  --certificado <PEM> --llave <PEM>   RAGIS_CERTIFICADO RAGIS_LLAVE
  --escucha <IP address>          RAGIS_ESCUCHA         with a certificate: 0.0.0.0 (all)
  --admin-correo <email> --admin-nombre <name>   RAGIS_ADMIN_CORREO RAGIS_ADMIN_NOMBRE
  --arranque cuenta|sistema|manual    RAGIS_ARRANQUE    when you log in, with the computer (needs sudo: it is written, not run), by hand
  --cuenta <account> --carpeta-final <folder>    RAGIS_CUENTA RAGIS_CARPETA_FINAL   with «sistema»
  RAGIS_ESPERA=<seconds>          how long to wait for it to answer (180)

Passwords and API keys are never asked for here: the administrator sets a password in the browser, and keys go in Settings.
Exit codes: 0 done · 1 failed · 2 wrong option · 3 the name or the port belongs to someone else, nothing touched · 130 cancelled
FIN
  else cat <<'FIN'
Instalador de RAGIS. Uso: sh instalar.sh [opciones]
Sin opciones, pregunta en la terminal. Cada opción vale también como variable (RAGIS_PUERTO=19992 …). Sin terminal no pregunta: lo
que no digas toma un valor seguro (una persona, solo desde este equipo, sin descargar modelos).

  --comprobar                     lo mira todo y enseña lo que haría; no toca nada
  --sin-preguntas                 no pregunta, aunque haya terminal
  --preguntar                     pregunta aunque la entrada no sea una terminal
  --idioma es|en                  RAGIS_IDIOMA
  --modo individual|servidor      RAGIS_MODO            una persona, o un servidor para un equipo
  --carpeta <carpeta>             RAGIS_CARPETA         dónde quedan el programa y los datos
  --servicio <nombre>             RAGIS_SERVICIO        nombre del servicio, para tener más de uno
  --puerto <n>                    RAGIS_PUERTO          19991 (individual) o 19990 (servidor)
  --copia-cada <horas>            RAGIS_COPIA_CADA      24; 0 = nunca
  --copia-en <carpeta>|no         RAGIS_COPIA_EN        repetir ahí cada copia, mejor en otro disco
  --respuestas ollama|otro|despues  RAGIS_RESPUESTAS    quién responde: Ollama, otro programa local, o decidirlo después
  --ollama <dirección>            RAGIS_OLLAMA          http://127.0.0.1:11434
  --direccion <dirección>         RAGIS_DIRECCION       con «otro»: http://127.0.0.1:1234/v1
  --modelo <nombre>               RAGIS_MODELO          con «otro»
  --descargar-modelos si|no       RAGIS_DESCARGAR_MODELOS   no
  --sin-internet si|no            RAGIS_SIN_INTERNET    no
  --pruebas si|no                 RAGIS_PRUEBAS         desde el código, pasar también las pruebas; no
  --quitar-cuarentena si|no       RAGIS_QUITAR_CUARENTENA   macOS, paquete sin firmar bajado con un navegador; no
Solo en servidor:
  --entrada local|proxy|certificado   RAGIS_ENTRADA     solo desde aquí (para probar), detrás de un proxy con HTTPS, o con tu certificado
  --nombre <nombre>               RAGIS_NOMBRE          lo que se escribe para entrar: ragis.universidad.edu
  --certificado <PEM> --llave <PEM>   RAGIS_CERTIFICADO RAGIS_LLAVE
  --escucha <dirección IP>        RAGIS_ESCUCHA         con certificado: 0.0.0.0 (todas)
  --admin-correo <correo> --admin-nombre <nombre>   RAGIS_ADMIN_CORREO RAGIS_ADMIN_NOMBRE
  --arranque cuenta|sistema|manual    RAGIS_ARRANQUE    al entrar en tu cuenta, con el equipo (pide sudo: se escribe, no se ejecuta), a mano
  --cuenta <cuenta> --carpeta-final <carpeta>       RAGIS_CUENTA RAGIS_CARPETA_FINAL   con «sistema»
  RAGIS_ESPERA=<segundos>         cuánto se espera a que responda (180)

Aquí nunca se piden contraseñas ni claves de API: la contraseña de quien administra se pone en el navegador, y las claves, en Ajustes.
Códigos de salida: 0 hecho · 1 falló · 2 opción equivocada · 3 el nombre o el puerto son de otro, no se tocó nada · 130 cancelado
FIN
  fi
}

mal_uso() { m "$1" "$2" >&2; m "Todas las opciones: sh instalar.sh --ayuda" "Every option: sh instalar.sh --ayuda" >&2; exit 2; }

D_IDIOMA="${RAGIS_IDIOMA:-}" D_MODO="${RAGIS_MODO:-}" D_CARPETA="${RAGIS_CARPETA:-}" D_SERVICIO="${RAGIS_SERVICIO:-}" D_PUERTO="${RAGIS_PUERTO:-}"
D_COPIA_CADA="${RAGIS_COPIA_CADA:-}" D_COPIA_EN="${RAGIS_COPIA_EN:-}" D_RESPUESTAS="${RAGIS_RESPUESTAS:-}" D_OLLAMA="${RAGIS_OLLAMA:-}"
D_DIRECCION="${RAGIS_DIRECCION:-}" D_MODELO="${RAGIS_MODELO:-}" D_DESCARGAR="${RAGIS_DESCARGAR_MODELOS:-}" D_SIN_INTERNET="${RAGIS_SIN_INTERNET:-}"
D_PRUEBAS="${RAGIS_PRUEBAS:-}" D_CUARENTENA="${RAGIS_QUITAR_CUARENTENA:-}" D_ENTRADA="${RAGIS_ENTRADA:-}" D_NOMBRE="${RAGIS_NOMBRE:-}"
D_CERTIFICADO="${RAGIS_CERTIFICADO:-}" D_LLAVE="${RAGIS_LLAVE:-}" D_ESCUCHA="${RAGIS_ESCUCHA:-}" D_ADMIN_CORREO="${RAGIS_ADMIN_CORREO:-}"
D_ADMIN_NOMBRE="${RAGIS_ADMIN_NOMBRE:-}" D_ARRANQUE="${RAGIS_ARRANQUE:-}" D_CUENTA="${RAGIS_CUENTA:-}" D_FINAL="${RAGIS_CARPETA_FINAL:-}"
ESPERA="${RAGIS_ESPERA:-180}" PREGUNTAR="" COMPROBAR="" AYUDA=""
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in en*) IDIOMA=en ;; esac
case "$D_IDIOMA" in es|en) IDIOMA="$D_IDIOMA" ;; esac

while [ $# -gt 0 ]; do
  O="$1"; shift
  case "$O" in
    --ayuda|--help|-h) AYUDA=si; continue ;;
    --comprobar|--check) COMPROBAR=si; continue ;;
    --sin-preguntas) PREGUNTAR=no; continue ;;
    --preguntar) PREGUNTAR=si; continue ;;
  esac
  case "${O%%=*}" in
    --idioma|--modo|--carpeta|--servicio|--puerto|--copia-cada|--copia-en|--respuestas|--ollama|--direccion|--modelo|--descargar-modelos|--sin-internet|--pruebas) ;;
    --quitar-cuarentena|--entrada|--nombre|--certificado|--llave|--escucha|--admin-correo|--admin-nombre|--arranque|--cuenta|--carpeta-final) ;;
    *) mal_uso "No entiendo «${O}»" "I do not understand “${O}”" ;;
  esac
  case "$O" in
    --*=*) V="${O#*=}"; O="${O%%=*}" ;;
    --*) [ $# -gt 0 ] || mal_uso "Falta el valor de $O" "$O needs a value"; V="$1"; shift ;;
  esac
  case "$O" in
    --idioma) D_IDIOMA="$V"; case "$V" in es|en) IDIOMA="$V" ;; esac ;;
    --modo) D_MODO="$V" ;;                 --carpeta) D_CARPETA="$V" ;;
    --servicio) D_SERVICIO="$V" ;;         --puerto) D_PUERTO="$V" ;;
    --copia-cada) D_COPIA_CADA="$V" ;;     --copia-en) D_COPIA_EN="$V" ;;
    --respuestas) D_RESPUESTAS="$V" ;;     --ollama) D_OLLAMA="$V" ;;
    --direccion) D_DIRECCION="$V" ;;       --modelo) D_MODELO="$V" ;;
    --descargar-modelos) D_DESCARGAR="$V" ;; --sin-internet) D_SIN_INTERNET="$V" ;;
    --pruebas) D_PRUEBAS="$V" ;;           --quitar-cuarentena) D_CUARENTENA="$V" ;;
    --entrada) D_ENTRADA="$V" ;;           --nombre) D_NOMBRE="$V" ;;
    --certificado) D_CERTIFICADO="$V" ;;   --llave) D_LLAVE="$V" ;;
    --escucha) D_ESCUCHA="$V" ;;           --admin-correo) D_ADMIN_CORREO="$V" ;;
    --admin-nombre) D_ADMIN_NOMBRE="$V" ;; --arranque) D_ARRANQUE="$V" ;;
    --cuenta) D_CUENTA="$V" ;;             --carpeta-final) D_FINAL="$V" ;;
  esac
done
[ -z "$AYUDA" ] || { ayuda; exit 0; }
# lo que se manda al programa va siempre como opción: ninguna variable suelta debe cambiar lo que hace
for V in IDIOMA MODO CARPETA SERVICIO PUERTO COPIA_CADA COPIA_EN RESPUESTAS OLLAMA DIRECCION MODELO SIN_INTERNET RAIZ WEB; do unset "RAGIS_$V"; done
PDFIUM_PROPIO="${RAGIS_PDFIUM:-}"; unset RAGIS_PDFIUM

en_lista() { X="$1"; shift; for Y in "$@"; do [ "$X" = "$Y" ] && return 0; done; return 1; }
opcion_de() { # <--opción> <valor> <admitidos…>
  O="$1"; V="$2"; shift 2
  [ -z "$V" ] || en_lista "$V" "$@" || mal_uso "$O admite: $*" "$O takes: $*"
}
opcion_de --idioma "$D_IDIOMA" es en
opcion_de --modo "$D_MODO" individual servidor
opcion_de --respuestas "$D_RESPUESTAS" ollama otro despues
opcion_de --entrada "$D_ENTRADA" local proxy certificado
opcion_de --arranque "$D_ARRANQUE" cuenta sistema manual
opcion_de --descargar-modelos "$D_DESCARGAR" si no
opcion_de --sin-internet "$D_SIN_INTERNET" si no
opcion_de --pruebas "$D_PRUEBAS" si no
opcion_de --quitar-cuarentena "$D_CUARENTENA" si no
[ -z "$D_PUERTO" ] || puerto_valido "$D_PUERTO" || mal_uso "El puerto es un número de 1 a 65535." "The port is a number from 1 to 65535."
[ -z "$D_COPIA_CADA" ] || { numero "$D_COPIA_CADA" && [ "$D_COPIA_CADA" -le 720 ]; } || mal_uso "Las horas entre copias van de 0 a 720." "Hours between backups go from 0 to 720."
case "$D_ESCUCHA" in *[!0-9A-Fa-f.:]*) mal_uso "--escucha es una dirección IP, como 0.0.0.0" "--escucha is an IP address, such as 0.0.0.0" ;; esac
numero "$ESPERA" || mal_uso "RAGIS_ESPERA son segundos." "RAGIS_ESPERA is in seconds."
if [ -n "$COMPROBAR" ]; then PREGUNTAR=no; elif [ -z "$PREGUNTAR" ]; then if [ -t 0 ] && [ -t 1 ]; then PREGUNTAR=si; else PREGUNTAR=no; fi; fi

# ------------------------------------------------------------------ preguntar y decir

titulo() { printf '\n'; m "── $1" "── $2"; }
bien() { printf '  ✓ '; m "$1" "$2"; }
aviso() { printf '  ! '; m "$1" "$2"; }
fallo() { printf '  ✗ '; m "$1" "$2"; FALLOS=$((FALLOS + 1)); }
haz() { printf '      → '; m "$1" "$2"; }

recortar() {
  R="$1"
  while :; do case "$R" in ' '*|"$TAB"*) R="${R#?}" ;; *' '|*"$TAB") R="${R%?}" ;; *) break ;; esac; done
}

leer() { # <es> <en> <propuesto> → R
  if [ "$IDIOMA" = en ]; then T="$2"; else T="$1"; fi
  if [ -n "$3" ]; then printf '%s [%s] ' "$T" "$3"; else printf '%s ' "$T"; fi
  R=""
  IFS= read -r R || [ -n "$R" ] || { printf '\n'; m "Se acabó la entrada." "The input ended."; cancelar; }
  [ -t 0 ] || printf '%s\n' "$R"
  recortar "$R"
  [ -n "$R" ] || R="$3"
}

leer_si_no() { # <es> <en> <si|no> → R = si|no
  while :; do
    if [ "$3" = si ]; then leer "$1 (s/n)" "$2 (y/n)" "$(m s y)"; else leer "$1 (s/n)" "$2 (y/n)" n; fi
    case "$R" in s|S|si|SI|Si|sí|Sí|y|Y|yes|Yes) R=si; return ;; n|N|no|No|NO) R=no; return ;; esac
    m "Escribe s o n." "Type y or n."
  done
}

menu() { # <propuesto> <clave|es|en>… → R = clave
  P="$1"; shift; N=0; D=1
  for O in "$@"; do
    N=$((N + 1)); K="${O%%|*}"; Z="${O#*|}"
    [ "$K" = "$P" ] && D=$N
    printf '  %s) ' "$N"; m "${Z%%|*}" "${Z#*|}"
  done
  while :; do
    leer "Elige un número" "Choose a number" "$D"
    numero "$R" && [ "$R" -ge 1 ] && [ "$R" -le "$N" ] && break
    m "Es un número del 1 al $N." "It is a number from 1 to $N."
  done
  K=0
  for O in "$@"; do K=$((K + 1)); [ "$K" = "$R" ] && { R="${O%%|*}"; return; }; done
}

# la ruta como se escribe o se arrastra a la terminal: con comillas, con «\ » o con «~» → R
ruta() {
  recortar "$1"
  case "$R" in \'*\') R="${R#?}"; R="${R%?}" ;; \"*\") R="${R#?}"; R="${R%?}" ;; *) R="$(printf '%s' "$R" | sed 's/\\\(.\)/\1/g')" ;; esac
  case "$R" in '~') R="$HOME" ;; '~/'*) R="$HOME/${R#??}" ;; /*) ;; *) R="$(pwd)/$R" ;; esac
  while :; do case "$R" in ?*/) R="${R%/}" ;; *) break ;; esac; done
}
# comillas, «\» y «$» se leen distinto en cada archivo de servicio: no se admiten
ruta_admitida() { case "$1" in *'"'*|*'\'*|*'$'*|*'`'*|*"$SALTO"*) return 1 ;; esac; }
existente() { E="$1"; while [ ! -e "$E" ]; do E="$(dirname "$E")"; done; }   # la carpeta que ya existe más cercana → E

# el primer valor de una clave en un JSON, sin más programas que los de siempre
de_json() {
  [ -r "$1" ] || return 0
  LC_ALL=C tr -d '\n\r' < "$1" | LC_ALL=C awk -v k="\"$2\"" '{
    s = $0
    while ((i = index(s, k)) > 0) {
      s = substr(s, i + length(k))
      if (match(s, /^[ \t]*:[ \t]*\[*[ \t]*/)) {
        s = substr(s, RLENGTH + 1)
        if (substr(s, 1, 1) == "\"") { s = substr(s, 2); print substr(s, 1, index(s, "\"") - 1) }
        else { match(s, /^[^],} \t]*/); print substr(s, 1, RLENGTH) }
        exit
      }
    }
  }'
}

# ------------------------------------------------------------------ si se corta

programa() { env RAGIS_RAIZ="$CARPETA" "$CARPETA/bin/rust-ragis" "$@"; }

cancelar() {
  trap '' INT TERM HUP; trap sin_salida PIPE
  printf '\n'
  case "$ETAPA" in
    preguntas) m "Cancelado. No se ha tocado nada." "Cancelled. Nothing was touched." ;;
    preparando) limpiar_preparado; m "Cancelado antes de cambiar nada. Lo descargado y compilado sirve para la próxima vez." "Cancelled before changing anything. What was downloaded and built will be reused." ;;
    cambiando) m "Cancelado a mitad:" "Cancelled halfway:"; deshacer ;;
    hecho) m "RAGIS ya está instalado; se canceló lo que quedaba." "RAGIS is already installed; the rest was cancelled." ;;
  esac
  exit 130
}
# se cerró la terminal, o el programa que leía esto: ya no hay dónde escribir. Hay que cambiar la salida, porque el sh de macOS
# guarda lo que no pudo escribir y lo cuela en el siguiente $(…), y la vuelta atrás copiaría a nombres equivocados
sin_salida() { if [ -d "$CARPETA/registro" ]; then exec >> "$CARPETA/registro/instalacion.log" 2>&1; else exec > /dev/null 2>&1; fi; printf '%s\n' "$(date)"; }
al_salir() {
  [ -z "$PRUEBA_PID" ] || kill "$PRUEBA_PID" 2>/dev/null
  [ -z "$AUX" ] || rm -rf "$AUX"
}
trap cancelar INT TERM
trap 'sin_salida; cancelar' HUP PIPE
trap al_salir EXIT

abortar() { # algo falló: se deshace lo que haga falta y se sale
  trap '' INT TERM HUP; trap sin_salida PIPE
  printf '✗ ' >&2; m "$1" "$2" >&2
  case "$ETAPA" in preparando) limpiar_preparado; m "No se ha cambiado nada de lo que había." "Nothing that was there has changed." >&2 ;; cambiando) deshacer ;; esac
  exit 1
}
conflicto() { printf '✗ ' >&2; m "$1" "$2" >&2; exit 3; }

. "$RAIZ/scripts/instalador.sh"

mirar_equipo
if [ "$FALLOS" -gt 0 ]; then
  printf '\n'; m "Arregla antes lo marcado con ✗. No se ha tocado nada." "Fix what is marked with ✗ first. Nothing was touched." >&2
  exit 1
fi
while :; do
  preguntar_detalles
  resumen
  if [ -n "$COMPROBAR" ]; then
    printf '\n'; m "Solo era una comprobación: no se ha tocado nada." "This was only a check: nothing was touched."
    exit 0
  fi
  [ "$PREGUNTAR" = si ] || break
  printf '\n'
  m "¿Sigo?" "Go ahead?"
  menu si "si|Sí, instalar|Yes, install" "cambiar|Cambiar algo|Change something" "no|No, dejarlo|No, leave it"
  case "$R" in si) break ;; no) cancelar ;; esac
done
instalar
