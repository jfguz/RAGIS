# shellcheck shell=sh
# Lo que comparten instalar.sh y desinstalar.sh: de quién es un servicio, pararlo, arrancarlo y quién usa un puerto.
# Shared by instalar.sh and desinstalar.sh: who owns a service, stopping it, starting it and who uses a port.
#
# Regla: solo parar_servicio detiene algo, y antes comprueba que TODO lo que hay con ese nombre sea de esta carpeta y de este modo.
# Quien lo usa define: IDIOMA (es|en), MODO (individual|servidor), CARPETA y FINAL (la del servicio del sistema, o vacía).

SISTEMA="$(uname -s)"
CUENTA_ID="$(id -u)"
AGENTES="$HOME/Library/LaunchAgents"
UNIDADES="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
TAB="$(printf '\t')"
SALTO='
'

m() { if [ "${IDIOMA:-es}" = en ]; then printf '%s\n' "$2"; else printf '%s\n' "$1"; fi; }

misma_carpeta() {
  [ "$1" = "$2" ] && return 0
  [ -e "$1" ] && [ -e "$2" ] && [ "$1" -ef "$2" ]
}

# ------------------------------------------------------------------ de quién es un servicio

# <archivo plist> → modo, carpeta
de_plist() {
  C="$(/usr/libexec/PlistBuddy -c 'Print :EnvironmentVariables:RAGIS_RAIZ' "$1" 2>/dev/null)" || C=""
  [ -n "$C" ] || C="$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$1" 2>/dev/null)" || C=""
  M=individual
  [ "$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:1' "$1" 2>/dev/null)" = equipos ] && M=servidor
  printf '%s\t%s\n' "$M" "${C:-?}"
}

# texto de una unidad de systemd por la entrada → modo, carpeta
de_unidad() {
  X="$(cat)"
  C="$(printf '%s\n' "$X" | sed -n 's/.*"RAGIS_RAIZ=\([^"]*\)".*/\1/p' | head -n 1 | sed 's/%%/%/g')"
  [ -n "$C" ] || C="$(printf '%s\n' "$X" | sed -n 's/^ExecStart=//p' | head -n 1)"
  M=individual
  printf '%s\n' "$X" | grep -q '^ExecStart=.* equipos servir' && M=servidor
  printf '%s\t%s\n' "$M" "${C:-?}"
}

# <nombre> → una línea «modo<TAB>carpeta» por cada sitio donde ese nombre ya está puesto
definiciones() {
  if [ "$SISTEMA" = Darwin ]; then
    for F in "$AGENTES/$1.plist" "/Library/LaunchAgents/$1.plist" "/Library/LaunchDaemons/$1.plist"; do
      [ -e "$F" ] && de_plist "$F"
    done
    for D in "gui/$CUENTA_ID" "user/$CUENTA_ID" system; do
      X="$(launchctl print "$D/$1" 2>/dev/null)" || continue
      [ -n "$X" ] || continue
      C="$(printf '%s\n' "$X" | sed -n 's/^[[:space:]]*RAGIS_RAIZ => //p' | head -n 1)"
      [ -n "$C" ] || C="$(printf '%s\n' "$X" | sed -n 's/^[[:space:]]*program = //p' | head -n 1)"
      M=individual
      printf '%s\n' "$X" | grep -q '^[[:space:]]*equipos$' && M=servidor
      printf '%s\t%s\n' "$M" "${C:-?}"
    done
  else
    for F in "$UNIDADES/$1.service" "/etc/systemd/user/$1.service" "/etc/systemd/system/$1.service"; do
      [ -e "$F" ] && de_unidad < "$F"
    done
    if command -v systemctl >/dev/null 2>&1; then
      X="$(systemctl --user cat "$1.service" 2>/dev/null)" && [ -n "$X" ] && printf '%s\n' "$X" | de_unidad
    fi
  fi
  return 0
}

# <nombre> → DUENO: nadie | nuestro | ajeno. En DUENO_ES y DUENO_MODO, de quién es lo ajeno.
dueno() {
  DUENO=nadie; DUENO_ES=""; DUENO_MODO=""
  LISTA="$(definiciones "$1")"
  [ -n "$LISTA" ] || return 0
  DUENO=nuestro
  while IFS="$TAB" read -r DM DC; do
    [ -n "$DM" ] || continue
    if [ "$DM" = "$MODO" ]; then
      misma_carpeta "$DC" "$CARPETA" && continue
      [ -n "${FINAL:-}" ] && misma_carpeta "$DC" "$FINAL" && continue
    fi
    DUENO=ajeno; DUENO_ES="$DC"; DUENO_MODO="$DM"
  done <<FIN
$LISTA
FIN
}

# <carpeta> <modo> → nombres de los servicios de esta cuenta que son de esa carpeta y ese modo
servicios_de() {
  if [ "$SISTEMA" = Darwin ]; then
    for F in "$AGENTES"/*.plist; do
      [ -e "$F" ] || continue
      L="$(de_plist "$F")"
      [ "${L%%"$TAB"*}" = "$2" ] && misma_carpeta "${L#*"$TAB"}" "$1" && basename "$F" .plist
    done
  else
    for F in "$UNIDADES"/*.service; do
      [ -e "$F" ] || continue
      L="$(de_unidad < "$F")"
      [ "${L%%"$TAB"*}" = "$2" ] && misma_carpeta "${L#*"$TAB"}" "$1" && basename "$F" .service
    done
  fi
  return 0
}

# ¿Esta sesión puede tener servicios de la cuenta?
hay_servicios() {
  if [ "$SISTEMA" = Darwin ]; then launchctl print "gui/$CUENTA_ID" >/dev/null 2>&1
  else command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; fi
}

# ------------------------------------------------------------------ pararlo, quitarlo, arrancarlo

cargado() {
  if [ "$SISTEMA" = Darwin ]; then launchctl print "gui/$CUENTA_ID/$1" >/dev/null 2>&1
  else systemctl --user is-active --quiet "$1.service" 2>/dev/null; fi
}

# <nombre>: 0 si queda parado, 3 si es de otra carpeta (y entonces no se toca), 1 si no se pudo.
parar_servicio() {
  dueno "$1"
  case "$DUENO" in nuestro) ;; nadie) return 0 ;; *) return 3 ;; esac
  cargado "$1" || return 0
  if [ "$SISTEMA" = Darwin ]; then
    launchctl bootout "gui/$CUENTA_ID/$1" 2>/dev/null
    N=0
    while cargado "$1"; do N=$((N + 1)); [ "$N" -le 40 ] || return 1; sleep 1; done
  else
    systemctl --user stop "$1.service" || return 1
  fi
}

# <nombre>: lo para y borra su definición, con la misma comprobación.
quitar_servicio() {
  parar_servicio "$1" || return $?
  [ "$DUENO" = nuestro ] || return 0
  if [ "$SISTEMA" = Darwin ]; then rm -f "$AGENTES/$1.plist"
  else
    systemctl --user disable "$1.service" >/dev/null 2>&1
    rm -f "$UNIDADES/$1.service"
    systemctl --user daemon-reload 2>/dev/null
  fi
  return 0
}

# <nombre>: lo pone en marcha con la definición que ya está escrita.
arrancar_servicio() {
  if [ "$SISTEMA" = Darwin ]; then
    N=0
    until launchctl bootstrap "gui/$CUENTA_ID" "$AGENTES/$1.plist" 2>/dev/null; do
      cargado "$1" && return 0
      N=$((N + 1)); [ "$N" -le 5 ] || return 1; sleep 1
    done
  else
    systemctl --user daemon-reload && systemctl --user enable "$1.service" >/dev/null 2>&1 && systemctl --user start "$1.service"
  fi
}

# <nombre> → «vivo <pid>», «caido <código>» si arrancó y se cerró dos veces, o «parado»
como_va() {
  if [ "$SISTEMA" = Darwin ]; then
    X="$(launchctl print "gui/$CUENTA_ID/$1" 2>/dev/null)" || { echo parado; return 0; }
    P="$(printf '%s\n' "$X" | sed -n 's/^[[:space:]]*pid = //p' | head -n 1)"
    V="$(printf '%s\n' "$X" | sed -n 's/^[[:space:]]*runs = //p' | head -n 1)"
    S="$(printf '%s\n' "$X" | sed -n 's/^[[:space:]]*last exit code = \([0-9]*\).*/\1/p' | head -n 1)"
  else
    X="$(systemctl --user show -p MainPID -p NRestarts -p ExecMainStatus "$1.service" 2>/dev/null)" || { echo parado; return 0; }
    P="$(printf '%s\n' "$X" | sed -n 's/^MainPID=//p')"; [ "$P" = 0 ] && P=""
    V="$(printf '%s\n' "$X" | sed -n 's/^NRestarts=//p')"; V=$((${V:-0} + 1))
    S="$(printf '%s\n' "$X" | sed -n 's/^ExecMainStatus=//p')"
  fi
  if [ -n "$P" ]; then echo "vivo $P"
  elif [ "${V:-0}" -ge 2 ] 2>/dev/null; then echo "caido ${S:-?}"
  else echo parado; fi
}

# ------------------------------------------------------------------ puertos

numero() { case "$1" in ''|*[!0-9]*) return 1 ;; esac; [ "${#1}" -le 6 ]; }
puerto_valido() { numero "$1" && [ "$1" -ge 1 ] && [ "$1" -le 65535 ]; }

# curl acaba con 7 si nadie escucha ahí, pero también si el equipo se queda sin conexiones: entonces decide quién tiene el puerto
puerto_ocupado() {
  curl -s -o /dev/null --noproxy '*' --max-time 3 "http://127.0.0.1:$1/" 2>/dev/null
  [ $? -eq 7 ] || return 0
  quien_escucha "$1"
  [ -n "$ESCUCHA_PID" ]
}

# <puerto> → ESCUCHA_PID y ESCUCHA_ES (vacíos si el sistema no lo dice)
quien_escucha() {
  ESCUCHA_PID=""; ESCUCHA_ES=""
  if command -v lsof >/dev/null 2>&1; then
    ESCUCHA_PID="$(lsof -nP -a -iTCP:"$1" -sTCP:LISTEN -t 2>/dev/null | head -n 1)"
  elif command -v ss >/dev/null 2>&1; then
    ESCUCHA_PID="$(ss -ltnpH "sport = :$1" 2>/dev/null | sed -n 's/.*pid=\([0-9]*\).*/\1/p' | head -n 1)"
  fi
  [ -n "$ESCUCHA_PID" ] && ESCUCHA_ES="$(ps -o comm= -p "$ESCUCHA_PID" 2>/dev/null)"
  return 0
}

# <puerto> <nombre del servicio> → PUERTO_ES: libre | nuestro | ocupado
mirar_puerto() {
  PUERTO_ES=libre
  puerto_ocupado "$1" || return 0
  PUERTO_ES=ocupado
  quien_escucha "$1"
  dueno "$2"
  if [ "$DUENO" = nuestro ] && [ -n "$ESCUCHA_PID" ] && [ "$(como_va "$2")" = "vivo $ESCUCHA_PID" ]; then PUERTO_ES=nuestro
  # el del sistema es de otra cuenta, y sin permiso no se ve quién escucha
  elif [ "$DUENO" = nuestro ] && [ -z "$ESCUCHA_PID" ] && [ -n "${FINAL:-}" ]; then PUERTO_ES=nuestro; fi
}

# <puerto> → el primero libre a partir de ahí
siguiente_libre() {
  P="$1"; N=0
  while [ "$N" -lt 50 ]; do
    P=$((P + 1)); N=$((N + 1))
    [ "$P" -le 65535 ] || return 1
    puerto_ocupado "$P" || { echo "$P"; return 0; }
  done
  return 1
}
