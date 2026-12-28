# shellcheck shell=sh
# Los pasos de instalar.sh, en orden: elegir, mirar el equipo, preguntar, resumir. Lo que cambia algo está en scripts/cambios.sh.
# The steps of instalar.sh: choose, check the computer, ask, sum up. Whatever changes something is in scripts/cambios.sh.
. "$RAIZ/scripts/cambios.sh"

# código: hay que compilar. paquete: el programa viene dentro (también en una carpeta ya instalada).
if [ -f "$RAIZ/Cargo.toml" ] && [ -d "$RAIZ/src" ]; then TIPO=codigo
elif [ -x "$RAIZ/bin/rust-ragis" ]; then TIPO=paquete
else m "Aquí no está ni el código de RAGIS ni el programa (bin/rust-ragis)." "Neither the RAGIS source code nor the program (bin/rust-ragis) is here." >&2; exit 1; fi

# ------------------------------------------------------------------ 1 y 2: idioma, para quién y dónde

if [ -z "$D_IDIOMA" ]; then
  G="$(de_json "$RAIZ/datos/config.json" idioma)"; [ -n "$G" ] || G="$(de_json "$RAIZ/equipos/servidor.json" idioma)"
  case "$G" in es|en) IDIOMA="$G"; D_IDIOMA="$G" ;; esac
fi
if [ -z "$D_IDIOMA" ] && [ "$PREGUNTAR" = si ]; then
  printf 'Idioma / Language:\n'
  menu "$IDIOMA" "es|Español|Español" "en|English|English"
  IDIOMA="$R"
fi

m "RAGIS · instalación" "RAGIS · installation"
[ "$CUENTA_ID" != 0 ] || {
  m "No lo ejecutes con sudo ni como root: hazlo con una cuenta normal. Lo que necesite permisos te lo dejo escrito para que lo leas antes." \
    "Do not run it with sudo or as root: use a normal account. Whatever needs permission is written down for you to read first." >&2; exit 2; }

if [ -n "$D_MODO" ]; then MODO="$D_MODO"
else
  MODO=individual
  [ -f "$RAIZ/equipos/servidor.json" ] && [ ! -f "$RAIZ/datos/config.json" ] && MODO=servidor
  if [ "$PREGUNTAR" = si ]; then
    titulo "Para quién" "Who is it for"
    menu "$MODO" \
      "individual|Individual: solo tú, en este equipo. Se usa en el navegador y nadie más puede entrar.|Just me, on this computer. You use it in your browser and nobody else can get in." \
      "servidor|Servidor para un equipo: varias personas entran desde sus navegadores, cada una con su cuenta y sus proyectos.|Server for a team: several people come in from their browsers, each with an account and projects."
    MODO="$R"
  fi
fi
if [ "$MODO" = individual ] && [ "${D_ARRANQUE:-cuenta}" = sistema ]; then mal_uso "--arranque sistema es para el modo servidor." "--arranque sistema is for server mode."; fi

if [ "$SISTEMA" = Darwin ]; then PREFIJO=org.ragis.rust; [ "$MODO" = servidor ] && PREFIJO=org.ragis.equipos
else PREFIJO=ragis; [ "$MODO" = servidor ] && PREFIJO=ragis-equipos; fi

es_de_ragis() { # ¿es una carpeta de RAGIS, o está vacía o por crear?
  [ -e "$1" ] || return 0
  [ -d "$1" ] || return 1
  [ -z "$(ls -A "$1" 2>/dev/null)" ] && return 0
  [ -f "$1/bin/rust-ragis" ] || [ -f "$1/datos/config.json" ] || [ -f "$1/equipos/servidor.json" ] || { [ -f "$1/instalar.sh" ] && [ -d "$1/scripts" ]; }
}
usada() { if [ "$MODO" = servidor ]; then [ -f "$1/equipos/servidor.json" ]; else [ -f "$1/datos/config.json" ] || [ -f "$1/datos/ragis.sqlite" ]; fi; }

# lo propuesto: con el código, su carpeta; con el paquete, aparte (una descarga se borra sin pensar), salvo que ya se use ahí
if [ "$TIPO" = codigo ] || usada "$RAIZ" || ls "$RAIZ"/INSTALACION*.txt >/dev/null 2>&1; then CARPETA="$RAIZ"
elif [ "$MODO" = servidor ]; then CARPETA="$HOME/RAGIS-equipo"
else CARPETA="$HOME/RAGIS"; fi

if [ -n "$D_CARPETA" ]; then ruta "$D_CARPETA"; CARPETA="$R"
else
  # ¿hay ya uno instalado con el nombre de siempre, en otra carpeta?
  dueno "${D_SERVICIO:-$PREFIJO}"
  if [ "$DUENO" = ajeno ] && [ "$DUENO_MODO" = "$MODO" ] && [ -x "$DUENO_ES/bin/rust-ragis" ] && [ "$PREGUNTAR" = si ]; then
    OTRO="$DUENO_ES"
    titulo "Ya hay un RAGIS instalado" "RAGIS is already installed"
    m "Está en $OTRO" "It is in $OTRO"
    menu actualizar "actualizar|Actualizarlo: conserva la configuración, el puerto y los datos|Update it: keeps settings, port and data" \
      "aparte|Instalar otro aparte, con otro nombre y otro puerto|Install another one, with its own name and port"
    if [ "$R" = actualizar ]; then CARPETA="$OTRO"; D_CARPETA="$OTRO"; fi
  fi
  if [ -z "$D_CARPETA" ] && [ "$PREGUNTAR" = si ]; then
    while :; do
      leer "Carpeta para el programa y los datos:" "Folder for the program and the data:" "$CARPETA"
      ruta "$R"
      if ! ruta_admitida "$R"; then m "Esa ruta lleva comillas, \\ o \$: elige otra." "That path has quotes, \\ or \$: choose another."
      elif ! es_de_ragis "$R"; then m "Ahí ya hay otras cosas. Elige una carpeta nueva o vacía, por ejemplo $R/RAGIS" "There are other things in there. Choose a new or empty folder, such as $R/RAGIS"
      else CARPETA="$R"; break; fi
    done
  fi
fi
ruta_admitida "$CARPETA" || mal_uso "La carpeta no puede llevar comillas, \\ ni \$: $CARPETA" "The folder cannot have quotes, \\ or \$: $CARPETA"
es_de_ragis "$CARPETA" || conflicto "En $CARPETA ya hay otras cosas: elige una carpeta nueva o vacía (--carpeta). No se ha tocado nada." "There are other things in $CARPETA: choose a new or empty folder (--carpeta). Nothing was touched."
[ ! -d "$CARPETA" ] || CARPETA="$(cd "$CARPETA" 2>/dev/null && pwd -P || printf '%s' "$CARPETA")"
ACTUALIZA=no; usada "$CARPETA" && ACTUALIZA=si

direccion_propia() { case "$ESCUCHA" in 0.0.0.0|::) X=127.0.0.1 ;; *:*) X="[$ESCUCHA]" ;; *) X="$ESCUCHA" ;; esac; }   # desde aquí → X
direcciones() { # URL: la que se escribe. URL_LOCAL: la que se usa para comprobar que responde
  if [ "$MODO" = individual ]; then URL="http://127.0.0.1:$PUERTO"; URL_LOCAL="$URL/api/estado"
  elif [ "$ENTRADA" = certificado ]; then
    P=":$PUERTO"; [ "$PUERTO" != 443 ] || P=""
    URL="https://$NOMBRE$P"; direccion_propia
    URL_LOCAL="https://$X:$PUERTO/api/equipos/yo"
  else URL="http://127.0.0.1:$PUERTO"; [ "$ENTRADA" = local ] || URL="https://$NOMBRE"; URL_LOCAL="http://127.0.0.1:$PUERTO/api/equipos/yo"; fi
}

# ------------------------------------------------------------------ lo que ya estaba elegido

DATOS="$CARPETA/datos"; AJUSTES="$DATOS/config.json"; NOTA="$CARPETA/INSTALACION.txt"; PUERTO=19991
if [ "$MODO" = servidor ]; then DATOS="$CARPETA/equipos"; AJUSTES="$DATOS/servidor.json"; NOTA="$CARPETA/INSTALACION-servidor.txt"; PUERTO=19990; fi
COPIA_CADA=24 COPIA_EN="" OLLAMA=http://127.0.0.1:11434 MODELO_VECTORES=bge-m3:latest RESPUESTAS=ollama DIRECCION="" MODELO="" SIN_INTERNET=no
ENTRADA=local NOMBRE="" CERTIFICADO="" LLAVE="" ESCUCHA=127.0.0.1 PROXY="" ADMIN_CORREO="" ADMIN_NOMBRE="" ARRANQUE=cuenta CUENTA="" FINAL=""
MODELO_CHAT=qwen3.5:4b
A_PUERTO="" A_NOMBRE="" A_COPIA_EN="" A_MODELO=""      # lo que había, para saber qué cambia
si_hay() { G="$(de_json "$AJUSTES" "$1")"; [ -n "$G" ]; }
if [ -f "$AJUSTES" ]; then
  si_hay puerto && puerto_valido "$G" && { PUERTO="$G"; A_PUERTO="$G"; }
  si_hay respaldo_cada_horas && COPIA_CADA="$G"
  si_hay respaldo_carpeta && { COPIA_EN="$G"; A_COPIA_EN="$G"; }
  si_hay ollama && OLLAMA="$G"
  si_hay modelo_chat && { MODELO_CHAT="$G"; A_MODELO="$G"; }
  si_hay modelo_vectores && MODELO_VECTORES="$G"
  si_hay modo_sin_red && [ "$G" = true ] && SIN_INTERNET=si
  if [ "$MODO" = servidor ]; then
    si_hay nombres && { NOMBRE="$G"; A_NOMBRE="$G"; ENTRADA=proxy; }
    si_hay certificado && { CERTIFICADO="$G"; ENTRADA=certificado; }
    si_hay llave && LLAVE="$G"
    si_hay escucha && ESCUCHA="$G"
    si_hay proxy && PROXY="$G"
  else
    si_hay ia_proveedor && [ "$G" != ollama ] && RESPUESTAS=igual
  fi
fi

direcciones; URL_ANTES="$URL_LOCAL"
IDIOMA_ELEGIDO=no; [ -n "$D_IDIOMA" ] || [ "$PREGUNTAR" = si ] && IDIOMA_ELEGIDO=si

# el nombre del servicio: el que ya tenga esta carpeta, el que se pida o el de siempre
ANTES="$(servicios_de "$CARPETA" "$MODO" | head -n 1)"
# si se quitó el servicio y se vuelve a poner, lleva el nombre que tenía
TENIA=""; [ -n "$ANTES" ] || TENIA="$(sed -n -e 's/^  Servicio: //p' -e 's/^  Service: //p' "$NOTA" 2>/dev/null | head -n 1)"
SERVICIO="${D_SERVICIO:-${ANTES:-${TENIA:-$PREFIJO}}}"
nombre_de_servicio() { case "$1" in ''|-*|.*|*[!A-Za-z0-9._-]*) return 1 ;; esac; [ "${#1}" -le 100 ]; }
nombre_de_servicio "$SERVICIO" || mal_uso "El nombre del servicio lleva letras, números, puntos y guiones: $SERVICIO" "A service name has letters, digits, dots and hyphens: $SERVICIO"
# una versión anterior podía llevar el puerto en el servicio, y ese es el que valía
if [ "$MODO" = individual ] && [ -n "$ANTES" ] && [ "$SISTEMA" = Darwin ]; then
  G="$(/usr/libexec/PlistBuddy -c 'Print :EnvironmentVariables:RAGIS_PUERTO' "$AGENTES/$ANTES.plist" 2>/dev/null)" && puerto_valido "$G" && { PUERTO="$G"; A_PUERTO=""; }
elif [ "$MODO" = individual ] && [ -n "$ANTES" ]; then
  G="$(sed -n 's/.*"RAGIS_PUERTO=\([0-9]*\)".*/\1/p' "$UNIDADES/$ANTES.service" 2>/dev/null | head -n 1)" && puerto_valido "$G" && { PUERTO="$G"; A_PUERTO=""; }
fi

# si ya hay un servicio del sistema de un servidor, se actualiza por el mismo camino
if [ "$MODO" = servidor ]; then
  if [ "$SISTEMA" = Darwin ]; then DEL_SISTEMA="/Library/LaunchDaemons/$SERVICIO.plist"; FINAL_USUAL=/usr/local/ragis; CUENTA_USUAL="$(id -un)"; else DEL_SISTEMA="/etc/systemd/system/$SERVICIO.service"; FINAL_USUAL=/opt/ragis; CUENTA_USUAL=ragis; fi
  if [ -f "$CARPETA/servicio/con-sudo.sh" ]; then
    G="$(sed -n "s/^DE=.*; A='\([^']*\)'; CUENTA='\([^']*\)'.*/\1$TAB\2/p" "$CARPETA/servicio/con-sudo.sh")"
    [ -z "$G" ] || { FINAL_USUAL="${G%%"$TAB"*}"; CUENTA_USUAL="${G#*"$TAB"}"; ARRANQUE=sistema; }
  fi
fi
[ -z "$D_ARRANQUE" ] || ARRANQUE="$D_ARRANQUE"
[ "$ARRANQUE" != sistema ] || { FINAL="${D_FINAL:-$FINAL_USUAL}"; CUENTA="${D_CUENTA:-$CUENTA_USUAL}"; }

# lo que se dio como opción cuenta ya al mirar el equipo
[ -z "$D_PUERTO" ] || PUERTO="$D_PUERTO"
[ -z "$D_OLLAMA" ] || OLLAMA="${D_OLLAMA%/}"
[ -z "$D_RESPUESTAS" ] || RESPUESTAS="$D_RESPUESTAS"

while :; do
  dueno "$SERVICIO"
  [ "$DUENO" = ajeno ] || break
  N=2; while [ -n "$(definiciones "$PREFIJO-$N")" ]; do N=$((N + 1)); done
  [ "$PREGUNTAR" = si ] || conflicto "Ya hay un servicio «${SERVICIO}» de otra carpeta: $DUENO_ES. No lo paro ni lo cambio. Para actualizar ese: --carpeta \"$DUENO_ES\". Para instalar otro aparte: --servicio $PREFIJO-$N --puerto <otro>." \
    "There is already a “${SERVICIO}” service from another folder: $DUENO_ES. I will not stop or change it. To update that one: --carpeta \"$DUENO_ES\". To install another: --servicio $PREFIJO-$N --puerto <another>."
  titulo "El nombre del servicio está ocupado" "The service name is taken"
  m "«${SERVICIO}» es de $DUENO_ES. No lo paro ni lo cambio: este llevará otro nombre." "“${SERVICIO}” belongs to $DUENO_ES. I will not stop or change it: this one will have another name."
  while :; do leer "Nombre para este servicio:" "Name for this service:" "$PREFIJO-$N"; nombre_de_servicio "$R" && break; m "Letras, números, puntos y guiones." "Letters, digits, dots and hyphens."; done
  SERVICIO="$R"
done

# ------------------------------------------------------------------ 3: el equipo

tiene_modelo() { printf '%s\n' "$OLLAMA_HAY" | grep -qxF -e "$1" -e "${1%:latest}" -e "$1:latest"; }
tamano_de() { case "$1" in bge-m3|bge-m3:latest) echo 12 ;; qwen3.5:4b-mlx|qwen3.5:4b) echo 40 ;; *) echo 0 ;; esac; }   # en décimas de GB
decimas() { if [ "$IDIOMA" = en ]; then echo "$(($1 / 10)).$(($1 % 10)) GB"; else echo "$(($1 / 10)),$(($1 % 10)) GB"; fi; }

# las variantes -mlx solo van en un Mac con Apple Silicon; en lo demás, la normal. Lo que alguien eligió se respeta si puede funcionar
elegir_modelo() {
  CHIP="$SISTEMA-$(uname -m)"
  [ "$SISTEMA" != Darwin ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" != 1 ] || CHIP=Darwin-arm64
  case "$OLLAMA" in http://127.*|http://localhost*|http://\[::1\]*) VALE_MLX=no; [ "$CHIP" != Darwin-arm64 ] || VALE_MLX=si ;; *) VALE_MLX="?" ;; esac
  if [ -z "$A_MODELO" ]; then
    MODELO_CHAT=qwen3.5:4b
    if [ "$VALE_MLX" = si ] || tiene_modelo qwen3.5:4b-mlx; then MODELO_CHAT=qwen3.5:4b-mlx; fi
  elif [ "$A_MODELO-$VALE_MLX" = qwen3.5:4b-mlx-no ]; then MODELO_CHAT=qwen3.5:4b; fi
}

mirar_ollama() { # → OLLAMA_VA, OLLAMA_HAY, FALTAN (uno por línea) y FALTA_GB (en décimas)
  OLLAMA_VA=no; OLLAMA_HAY=""; FALTAN=""; FALTA_GB=0; elegir_modelo
  J="$(curl -fsS --noproxy '*' --max-time 5 "$OLLAMA/api/tags" 2>/dev/null)" || return 0
  case "$J" in *'"models"'*) ;; *) return 0 ;; esac
  OLLAMA_VA=si
  OLLAMA_HAY="$(printf '%s' "$J" | tr ',{' '\n\n' | sed -n 's/^[[:space:]]*"name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')"
  elegir_modelo
  G="$MODELO_VECTORES"; [ "$RESPUESTAS" != ollama ] || G="$MODELO_CHAT$SALTO$MODELO_VECTORES"
  for X in $G; do
    tiene_modelo "$X" && continue
    FALTAN="$FALTAN${FALTAN:+$SALTO}$X"; FALTA_GB=$((FALTA_GB + $(tamano_de "$X")))
  done
}

decir_ollama() {
  mirar_ollama
  if [ "$OLLAMA_VA" = no ]; then
    aviso "Ollama no contesta en $OLLAMA. Sin él se puede instalar y usar la biblioteca, pero no preguntar ni buscar por significado." \
      "Ollama does not answer at $OLLAMA. You can install and use the library without it, but not ask questions or search by meaning."
    if command -v ollama >/dev/null 2>&1 || [ -d /Applications/Ollama.app ]; then haz "Está instalado: ábrelo (en una terminal, «ollama serve»)." "It is installed: open it (or, in a terminal, “ollama serve”)."
    else haz "Es gratis: https://ollama.com/download. Se puede poner después." "It is free: https://ollama.com/download. It can wait."; fi
    if [ "$RESPUESTAS" = ollama ]; then haz "Y sus modelos, unos 5,2 GB: ollama pull $MODELO_CHAT ; ollama pull $MODELO_VECTORES" "And its models, about 5.2 GB: ollama pull $MODELO_CHAT ; ollama pull $MODELO_VECTORES"
    else haz "Y el modelo para buscar por significado, 1,2 GB: ollama pull $MODELO_VECTORES" "And the model to search by meaning, 1.2 GB: ollama pull $MODELO_VECTORES"; fi
    return
  fi
  bien "Ollama contesta en $OLLAMA" "Ollama answers at $OLLAMA"
  for X in $FALTAN; do
    G="$(tamano_de "$X")"
    if [ "$G" = 0 ]; then aviso "Falta el modelo $X" "Model $X is missing"; else aviso "Falta el modelo $X (unos $(decimas "$G"))" "Model $X is missing (about $(decimas "$G"))"; fi
    haz "ollama pull $X" "ollama pull $X"
  done
  if [ -z "$FALTAN" ]; then
    if [ "$RESPUESTAS" = ollama ]; then bien "Están los modelos: $MODELO_CHAT y $MODELO_VECTORES" "The models are there: $MODELO_CHAT and $MODELO_VECTORES"
    else bien "Está el modelo para buscar por significado: $MODELO_VECTORES" "The model to search by meaning is there: $MODELO_VECTORES"; fi
  fi
}

decir_puerto() { # <puerto> <¿es el elegido a propósito?>
  mirar_puerto "$1" "$SERVICIO"
  case "$PUERTO_ES" in
    libre) bien "El puerto $1 está libre" "Port $1 is free" ;;
    nuestro) bien "El puerto $1 lo usa este mismo RAGIS, que se va a actualizar" "Port $1 is used by this same RAGIS, which is about to be updated" ;;
    *)
      LIBRE="$(siguiente_libre "$1")" || LIBRE=""
      aviso "El puerto $1 lo usa otro programa${ESCUCHA_ES:+: $ESCUCHA_ES (proceso $ESCUCHA_PID)}. No lo toco." "Port $1 is used by another program${ESCUCHA_ES:+: $ESCUCHA_ES (process $ESCUCHA_PID)}. I will not touch it."
      if [ -n "$LIBRE" ]; then haz "Puedes usar el $LIBRE." "You can use $LIBRE."; fi ;;
  esac
}

# el mismo RAGIS, abierto a mano, sobre los mismos datos: no se actualiza ni se arranca otro encima (los que sirven a Claude, «mcp», no estorban)
abierto_a_mano() {
  G="$CARPETA/bin/rust-ragis"; [ "$MODO" = individual ] || G="$G equipos servir"
  X="$(como_va "$ANTES")"
  ps ax -o pid=,command= 2>/dev/null | while read -r P Y; do if [ "$Y" = "$G" ] && [ "$X" != "vivo $P" ]; then echo "$P"; fi; done | head -n 1
}

mirar_equipo() {
  titulo "Este equipo" "This computer"
  case "$SISTEMA-$(uname -m)" in
    Darwin-arm64|Darwin-x86_64) bien "macOS $(sw_vers -productVersion 2>/dev/null), $(uname -m)" "macOS $(sw_vers -productVersion 2>/dev/null), $(uname -m)" ;;
    Linux-*) bien "Linux, $(uname -m)" "Linux, $(uname -m)" ;;
    *) fallo "$SISTEMA no sirve: RAGIS se instala en macOS y Linux." "$SISTEMA is not supported: RAGIS installs on macOS and Linux." ;;
  esac
  command -v curl >/dev/null 2>&1 || { fallo "Falta curl" "curl is missing"; haz "Debian o Ubuntu: sudo apt install curl" "Debian or Ubuntu: sudo apt install curl"; }

  if [ "$SISTEMA" = Darwin ]; then MEMORIA="$(sysctl -n hw.memsize 2>/dev/null)"; MEMORIA=$((${MEMORIA:-0} / 1073741824))
  else MEMORIA="$(awk '/^MemTotal:/ {print int($2 / 1048576 + 0.5)}' /proc/meminfo 2>/dev/null)"; fi
  if [ "${MEMORIA:-0}" -eq 0 ]; then aviso "No se pudo medir la memoria: hacen falta 8 GB." "Memory could not be measured: 8 GB are needed."
  elif [ "$MEMORIA" -ge 16 ]; then bien "Memoria: $MEMORIA GB" "Memory: $MEMORIA GB"
  elif [ "$MEMORIA" -ge 7 ]; then bien "Memoria: $MEMORIA GB. Alcanza; con 16 responde antes." "Memory: $MEMORIA GB. Enough; with 16 it answers sooner."
  else aviso "Memoria: $MEMORIA GB, y para los modelos locales hacen falta 8." "Memory: $MEMORIA GB, and local models need 8."; haz "Usa un modelo pequeño o uno de otro equipo." "Use a small model or one on another computer."; fi

  # con el código, Rust y lo compilado ocupan varios gigas; el paquete, menos de uno
  NECESITA=1; [ "$TIPO" = codigo ] && NECESITA=5
  existente "$CARPETA"
  ESPACIO="$(df -Pk "$E" 2>/dev/null | awk 'NR == 2 { for (i = 2; i <= NF; i++) if ($i ~ /^[0-9]+%$/) { print int($(i - 1) / 1048576); exit } }')"
  if [ -z "$ESPACIO" ]; then aviso "No se pudo medir el espacio libre: hacen falta $NECESITA GB, y 6 más para los modelos." "Free space could not be measured: $NECESITA GB are needed, and 6 more for the models."
  elif [ "$ESPACIO" -lt "$NECESITA" ]; then fallo "Solo quedan $ESPACIO GB libres para $CARPETA y hacen falta $NECESITA." "Only $ESPACIO GB free for $CARPETA, and $NECESITA are needed."; haz "Libera espacio o elige otra carpeta (--carpeta)." "Free some space or choose another folder (--carpeta)."
  else bien "Espacio libre: $ESPACIO GB (hacen falta $NECESITA, y unos 6 más para los modelos)" "Free space: $ESPACIO GB ($NECESITA needed, and about 6 more for the models)"; fi

  if [ ! -w "$E" ] || [ ! -x "$E" ]; then fallo "No se puede escribir en $E" "$E cannot be written to"; haz "Elige otra carpeta (--carpeta) o pide permiso a quien administra el equipo." "Choose another folder (--carpeta) or ask whoever administers the computer."
  else
    for X in "$CARPETA/bin" "$DATOS" "$CARPETA/registro"; do [ ! -e "$X" ] || [ -w "$X" ] || { fallo "No se puede escribir en $X" "$X cannot be written to"; haz "Es de otra cuenta: ejecútalo con ella." "It belongs to another account: run this with that account."; }; done
    bien "Carpeta: $CARPETA" "Folder: $CARPETA"
    if [ "$SISTEMA" = Darwin ]; then case "$CARPETA/" in
      "$HOME/Documents/"*|"$HOME/Desktop/"*|"$HOME/Downloads/"*|/Volumes/*|"$HOME/Library/Mobile Documents/"*)
        aviso "macOS preguntará si «rust-ragis» puede entrar en esa carpeta: hay que aceptarlo, y otra vez tras cada actualización." "macOS will ask whether “rust-ragis” may access that folder: you must allow it, and again after each update."
        haz "En $HOME/RAGIS no pregunta." "In $HOME/RAGIS it does not ask." ;;
    esac; fi
  fi

  if [ "$TIPO" = codigo ]; then
    [ -w "$RAIZ" ] || fallo "No se puede escribir en $RAIZ, y ahí se compila." "$RAIZ cannot be written to, and that is where it is built."
    if [ "$SISTEMA" = Darwin ]; then
      # sin las herramientas, «cc» existe pero solo abre un aviso para instalarlas
      if xcode-select -p >/dev/null 2>&1; then bien "Herramientas para compilar" "Build tools"; else fallo "Faltan las herramientas de línea de órdenes de Apple" "Apple's command line tools are missing"; haz "xcode-select --install, y vuelve a empezar" "xcode-select --install, then start again"; fi
    elif command -v cc >/dev/null 2>&1; then bien "Compilador de C" "C compiler"
    else fallo "Falta un compilador de C" "A C compiler is missing"; haz "Debian o Ubuntu: sudo apt install build-essential · Fedora: sudo dnf install gcc" "Debian or Ubuntu: sudo apt install build-essential · Fedora: sudo dnf install gcc"; fi
    if [ -x "$RAIZ/.herramientas/cargo/bin/cargo" ]; then bien "Rust: en la carpeta, .herramientas" "Rust: in the folder, .herramientas"
    else aviso "Rust no está: se descargará de rustup.rs a esta carpeta, sin tocar tu cuenta (0,8 GB en disco)" "Rust is not here: it will be downloaded from rustup.rs into this folder, without touching your account (0.8 GB on disk)"; fi
  fi

  [ "$SISTEMA-$TIPO" != Darwin-paquete ] || mirar_marca
  P="$(abierto_a_mano)"
  if [ -n "$P" ]; then
    fallo "Este mismo RAGIS está abierto a mano (proceso $P)" "This same RAGIS is running, started by hand (process $P)"
    haz "Ciérralo, con Ctrl+C en su terminal, y vuelve a empezar." "Close it, with Ctrl+C in its terminal, and start again."
  else decir_puerto "$PUERTO"; fi
  decir_ollama

  if [ "$SISTEMA" = Darwin ]; then
    if [ "$TIPO" = codigo ] || [ -x "$RAIZ/bin/ragis-ocr" ]; then bien "OCR para PDF escaneados: Vision, de macOS" "OCR for scanned PDFs: Vision, from macOS"
    else aviso "Sin OCR: los PDF escaneados no se podrán leer." "No OCR: scanned PDFs cannot be read."; fi
  elif command -v tesseract >/dev/null 2>&1 && command -v pdftoppm >/dev/null 2>&1; then
    if tesseract --list-langs 2>&1 | grep -qx spa; then bien "OCR para PDF escaneados: Tesseract, con español" "OCR for scanned PDFs: Tesseract, with Spanish"
    else aviso "Tesseract está, pero sin español." "Tesseract is here, but without Spanish."; haz "Debian o Ubuntu: sudo apt install tesseract-ocr-spa" "Debian or Ubuntu: sudo apt install tesseract-ocr-spa"; fi
  else aviso "Sin OCR: los PDF escaneados no se podrán leer. Se puede poner después." "No OCR: scanned PDFs cannot be read. It can be added later."
    haz "Debian o Ubuntu: sudo apt install tesseract-ocr tesseract-ocr-spa poppler-utils" "Debian or Ubuntu: sudo apt install tesseract-ocr tesseract-ocr-spa poppler-utils"; fi

  hay_pdfium
}

# macOS marca lo que baja un navegador, y no deja arrancar un programa sin firmar que lleve la marca
mirar_marca() {
  QUITAR_MARCA=no; MARCADO=no
  for F in "$RAIZ"/bin/*; do xattr -p com.apple.quarantine "$F" >/dev/null 2>&1 && MARCADO=si; done
  [ "$MARCADO" = si ] || return 0
  aviso "macOS marcó este paquete como descargado de internet. RAGIS no está firmado, así que con esa marca no arrancaría." "macOS marked this package as downloaded from the internet. RAGIS is not signed, so with that mark it would not start."
  haz "Comprueba antes que el paquete es el bueno: compara su suma con la publicada (shasum -a 256 archivo.tar.gz)." "First check that the package is the right one: compare its checksum with the published one (shasum -a 256 file.tar.gz)."
  if [ -n "$D_CUARENTENA" ]; then QUITAR_MARCA="$D_CUARENTENA"
  elif [ "$PREGUNTAR" = si ]; then leer_si_no "¿Quitar la marca solo a los programas de RAGIS que se instalan?" "Remove the mark only from the RAGIS programs being installed?" no; QUITAR_MARCA="$R"; fi
  [ "$QUITAR_MARCA" = si ] || [ -n "$COMPROBAR" ] || fallo "Sin quitarla no se puede instalar (--quitar-cuarentena si)." "It cannot be installed without removing it (--quitar-cuarentena si)."
}

hay_pdfium() {
  if [ -n "$PDFIUM_PROPIO" ] && [ ! -f "$PDFIUM_PROPIO" ]; then fallo "RAGIS_PDFIUM dice $PDFIUM_PROPIO, y ese archivo no está." "RAGIS_PDFIUM says $PDFIUM_PROPIO, and that file is not there."
  elif [ -n "$PDFIUM_PROPIO" ] || ls "$RAIZ"/bin/libpdfium.* >/dev/null 2>&1 || ls "$RAIZ"/.herramientas/pdfium/libpdfium.* >/dev/null 2>&1; then bien "PDFium, que lee y dibuja los PDF" "PDFium, which reads and draws PDFs"
  elif [ "$TIPO" = codigo ] && sh "$RAIZ/scripts/pdfium.sh" --hay; then bien "PDFium, que lee y dibuja los PDF: se descargará (4 MB)" "PDFium, which reads and draws PDFs: it will be downloaded (4 MB)"
  else aviso "Sin PDFium no se verán las páginas de los PDF." "Without PDFium, PDF pages cannot be shown."; haz "Si lo tienes, indica dónde: RAGIS_PDFIUM=/ruta/a/libpdfium" "If you have it, say where: RAGIS_PDFIUM=/path/to/libpdfium"; fi
}

# ------------------------------------------------------------------ 4: los detalles. Lo que ya vino como opción no se pregunta

# cada una recibe un valor y dice si vale; el motivo queda en NO_ES / NO_EN
vale_puerto() {
  G=""
  NO_ES="El puerto es un número de 1 a 65535." NO_EN="The port is a number from 1 to 65535."
  puerto_valido "$1" || return 1
  if [ "$1" -lt 1024 ] && [ "$SISTEMA" != Darwin ] && [ "$ARRANQUE" != sistema ]; then NO_ES="En Linux, un puerto menor que 1024 pide que RAGIS arranque con el equipo (--arranque sistema). Elige otro."; NO_EN="On Linux, a port below 1024 needs RAGIS to start with the computer (--arranque sistema). Choose another."; return 1; fi
  mirar_puerto "$1" "$SERVICIO"
  [ "$PUERTO_ES" != ocupado ] || { G="$(siguiente_libre "$1")"; NO_ES="El puerto $1 lo usa otro programa${ESCUCHA_ES:+ ($ESCUCHA_ES)} y no lo voy a parar. Está libre el $G."; NO_EN="Port $1 is used by another program${ESCUCHA_ES:+ ($ESCUCHA_ES)} and I will not stop it. $G is free."; return 1; }
}
vale_copia_en() { # deja la carpeta en R; vacía = ninguna
  case "$1" in no|n|N|No|NO|ninguna|none|'') R=""; return 0 ;; esac
  ruta "$1"; [ "$R" != "$A_COPIA_EN" ] || return 0
  NO_ES="Esa ruta lleva comillas, \\ o \$: elige otra." NO_EN="That path has quotes, \\ or \$: choose another."
  ruta_admitida "$R" || return 1
  existente "$R"
  NO_ES="No se puede escribir en $R" NO_EN="$R cannot be written to"
  [ -d "$E" ] && [ -w "$E" ]
}
vale_direccion() {
  NO_ES="La dirección empieza por http:// o https:// y no lleva contraseña." NO_EN="The address starts with http:// or https:// and has no password."
  case "$1" in *[!A-Za-z0-9.:/_%\[\]~-]*) return 1 ;; http://?*|https://?*) ;; *) return 1 ;; esac
}
vale_nombre() { # quita https:// y la barra final, que se cuelan al copiar → R
  R="${1#https://}"; R="${R#http://}"; R="${R%/}"
  NO_ES="Es un nombre como ragis.universidad.edu o una dirección IP, sin puerto." NO_EN="It is a name such as ragis.university.edu or an IP address, without a port."
  R="$(printf '%s' "$R" | tr '[:upper:]' '[:lower:]')"
  case "$R" in ''|.*|-*|*..*|*[!A-Za-z0-9.-]*) return 1 ;; esac
}
vale_archivo() { ruta "$1"; NO_ES="No encuentro o no puedo leer $R" NO_EN="I cannot find or read $R"; [ -f "$R" ] && [ -r "$R" ]; }
vale_correo() { NO_ES="Escribe un correo válido." NO_EN="Type a valid email."; case "$1" in *[!-A-Za-z0-9._%+@]*|*@*@*|@*|*@|*@.*|*.) return 1 ;; *@*.*) ;; *) return 1 ;; esac; }
vale_persona() { NO_ES="Escribe el nombre de la persona." NO_EN="Type the person's name."; [ -n "$1" ] && [ "${#1}" -le 80 ]; }
vale_cuenta() {
  NO_ES="El nombre de una cuenta del sistema lleva minúsculas, números y guiones." NO_EN="A system account name has lowercase letters, digits and hyphens."
  case "$1" in ''|[!a-z_]*|*[!a-z0-9_-]*|root) return 1 ;; esac
  NO_ES="La cuenta $1 no existe. En macOS créala antes en Ajustes del Sistema → Usuarios y grupos." NO_EN="Account $1 does not exist. On macOS create it first in System Settings → Users & Groups."
  [ "$SISTEMA" != Darwin ] || id -u "$1" >/dev/null 2>&1
}
vale_final() {
  NO_ES="Una carpeta aparte, con letras, números, puntos y guiones: /opt/ragis" NO_EN="A separate folder, with letters, digits, dots and hyphens: /opt/ragis"
  case "$1" in *[!A-Za-z0-9/._-]*|*/../*|*/..|/|/etc*|/usr|/usr/|/var|/home) return 1 ;; /*) ;; *) return 1 ;; esac
  ! misma_carpeta "$1" "$CARPETA"
}
vale_cualquiera() { return 0; }

# <variable> <lo dado> <quién valida> <es> <en>: pregunta hasta que valga. La función puede arreglar el valor en R.
dato() {
  eval "PROPUESTO=\$$1"
  if [ -n "$2" ]; then
    R="$2"; "$3" "$2" || mal_dato "$4" "$5"
    [ "$3" = vale_copia_en ] || [ "$3" = vale_nombre ] || [ "$3" = vale_archivo ] || R="$2"
  elif [ "$PREGUNTAR" = si ]; then
    while :; do
      leer "$4" "$5" "$PROPUESTO"; ESCRITO="$R"
      if "$3" "$R"; then [ "$3" = vale_copia_en ] || [ "$3" = vale_nombre ] || [ "$3" = vale_archivo ] || R="$ESCRITO"; break; fi
      m "  $NO_ES" "  $NO_EN"
      [ "$3" = vale_puerto ] && [ -n "$G" ] && puerto_valido "$G" && PROPUESTO="$G"
    done
  else
    R="$PROPUESTO"; "$3" "$PROPUESTO" || mal_dato "$4" "$5"
    [ "$3" = vale_copia_en ] || [ "$3" = vale_nombre ] || [ "$3" = vale_archivo ] || R="$PROPUESTO"
  fi
  eval "$1=\$R"
}
mal_dato() {
  if [ "${PUERTO_ES:-}" = ocupado ]; then conflicto "$NO_ES Repite con --puerto. No se ha tocado nada." "$NO_EN Try again with --puerto. Nothing was touched."; fi
  mal_uso "${1%:} → $NO_ES" "${2%:} → $NO_EN"
}

preguntar_detalles() {
  [ "$PREGUNTAR" = no ] || { titulo "Los detalles (Intro acepta lo que va entre corchetes)" "The details (Enter accepts what is in brackets)"; }
  [ "$MODO" = individual ] || preguntar_servidor
  dato PUERTO "$D_PUERTO" vale_puerto "Puerto:" "Port:"
  PUERTO_ES=""

  if [ -n "$D_COPIA_CADA" ]; then COPIA_CADA="$D_COPIA_CADA"
  elif [ "$PREGUNTAR" = si ]; then
    while :; do leer "Copia de seguridad cada cuántas horas (0 = nunca):" "Hours between backups (0 = never):" "$COPIA_CADA"; numero "$R" && [ "$R" -le 720 ] && break; m "  Un número de 0 a 720." "  A number from 0 to 720."; done
    COPIA_CADA="$R"
  fi
  if [ -z "$D_COPIA_EN" ] && [ "$PREGUNTAR" = si ]; then m "Las copias van a $DATOS/respaldos. En otro disco sobreviven si este falla." "Backups go to $DATOS/respaldos. On another disk they survive if this one fails."; fi
  [ -n "$COPIA_EN" ] || COPIA_EN=no
  dato COPIA_EN "$D_COPIA_EN" vale_copia_en "Otra carpeta donde repetirlas (no = ninguna):" "Another folder to repeat them in (no = none):"

  preguntar_respuestas

  if [ -n "$D_SIN_INTERNET" ]; then SIN_INTERNET="$D_SIN_INTERNET"
  elif [ "$PREGUNTAR" = si ]; then
    m "Sin internet, RAGIS no consulta bases científicas (OpenAlex, Crossref…): solo tu biblioteca. Se cambia en Ajustes." "Offline, RAGIS does not consult scientific databases (OpenAlex, Crossref…): only your library. You can change it in Settings."
    leer_si_no "¿Trabajar sin internet?" "Work offline?" "$SIN_INTERNET"; SIN_INTERNET="$R"
  fi
  if [ "$TIPO" = codigo ]; then
    if [ -n "$D_PRUEBAS" ]; then PRUEBAS="$D_PRUEBAS"
    elif [ "$PREGUNTAR" = si ]; then leer_si_no "¿Pasar también las pruebas del código? No hacen falta para usarlo y tardan varios minutos más." "Run the code's tests as well? They are not needed to use it and take several more minutes." "${PRUEBAS:-no}"; PRUEBAS="$R"
    else PRUEBAS=no; fi
  fi
}

preguntar_respuestas() {
  DESCARGAR=no
  if [ -n "$D_RESPUESTAS" ]; then RESPUESTAS="$D_RESPUESTAS"
  elif [ "$PREGUNTAR" = si ]; then
    m "¿De dónde salen las respuestas?" "Where do the answers come from?"
    if [ "$MODO" = servidor ]; then
      menu "$RESPUESTAS" "ollama|Ollama, en este equipo o en otro de tu red|Ollama, on this computer or another in your network" "despues|Decidirlo después|Decide later"
    elif [ "$RESPUESTAS" = igual ]; then
      menu igual "igual|Lo que ya está en Ajustes|What is already in Settings" "ollama|Ollama, en este equipo|Ollama, on this computer" "otro|Otro programa local (LM Studio, llama.cpp…)|Another local program (LM Studio, llama.cpp…)"
    else
      menu "$RESPUESTAS" "ollama|Ollama, en este equipo|Ollama, on this computer" "otro|Otro programa local (LM Studio, llama.cpp…)|Another local program (LM Studio, llama.cpp…)" "despues|Decidirlo después, en Ajustes → Modelos|Decide later, in Settings → Models"
    fi
    RESPUESTAS="$R"
  fi
  [ "$MODO-$RESPUESTAS" != servidor-otro ] || mal_uso "En un servidor responde Ollama (--ollama con su dirección); cada proyecto elige otro en Ajustes." "On a server Ollama answers (--ollama with its address); each project chooses another in Settings."
  case "$RESPUESTAS" in
    ollama)
      dato OLLAMA "$D_OLLAMA" vale_direccion "Dirección de Ollama:" "Ollama's address:"
      OLLAMA="${OLLAMA%/}"
      case "$OLLAMA" in http://127.*|http://localhost*|http://\[::1\]*|https://*) ;; *) aviso "Está en otro equipo y va sin cifrar: lo que se le envía se puede leer en tu red." "It is on another computer and not encrypted: what is sent to it can be read on your network." ;; esac
      mirar_ollama
      if [ -n "$FALTAN" ]; then
        if [ -n "$D_DESCARGAR" ]; then DESCARGAR="$D_DESCARGAR"
        elif [ "$PREGUNTAR" = si ] && command -v ollama >/dev/null 2>&1; then
          T="$(printf '%s' "$FALTAN" | tr '\n' ' ')"; G="$(decimas "$FALTA_GB")"
          leer_si_no "Faltan modelos en Ollama: $T (unos $G). ¿Descargarlos al terminar?" "Models missing in Ollama: $T (about $G). Download them at the end?" no; DESCARGAR="$R"
        fi
      fi ;;
    otro)
      [ -n "$DIRECCION" ] || DIRECCION=http://127.0.0.1:1234/v1
      dato DIRECCION "$D_DIRECCION" vale_direccion "Dirección (la que termina en /v1):" "Address (the one ending in /v1):"
      DIRECCION="${DIRECCION%/}"
      G="$(curl -fsS --noproxy '*' --max-time 5 "$DIRECCION/models" 2>/dev/null | tr ',{' '\n\n' | sed -n 's/^[[:space:]]*"id"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')"
      if [ -n "$G" ]; then m "Contesta, con estos modelos:" "It answers, with these models:"; printf '%s\n' "$G" | sed 's/^/    /'; [ -n "$MODELO" ] || MODELO="$(printf '%s\n' "$G" | grep -vi embed | head -n 1)"
      else aviso "Ahí no contesta nada ahora. Se guarda igual; el modelo se elige en Ajustes → Modelos." "Nothing answers there now. It is saved anyway; choose the model in Settings → Models."; fi
      dato MODELO "$D_MODELO" vale_cualquiera "Modelo (vacío = elegirlo después):" "Model (empty = choose it later):"
      m "Para buscar por significado hace falta además Ollama con $MODELO_VECTORES (1,2 GB). Sin él se busca por palabras." "To search by meaning you also need Ollama with $MODELO_VECTORES (1.2 GB). Without it, search is by words." ;;
  esac
}

preguntar_servidor() {
  if [ -n "$D_ENTRADA" ]; then ENTRADA="$D_ENTRADA"
  elif [ "$PREGUNTAR" = si ]; then
    m "¿Cómo se entra?" "How do people get in?"
    menu "$ENTRADA" \
      "local|Solo desde este equipo, para probarlo. Después se cambia volviendo a ejecutar esto.|Only from this computer, to try it. Change it later by running this again." \
      "proxy|Detrás de un programa con HTTPS en este mismo equipo (Caddy, nginx…). Te dejo un ejemplo con tus datos.|Behind a program with HTTPS on this same computer (Caddy, nginx…). I leave you an example with your details." \
      "certificado|Con el certificado de tu institución: RAGIS da el HTTPS él mismo.|With your institution's certificate: RAGIS provides HTTPS itself."
    ENTRADA="$R"
  fi
  case "$ENTRADA" in
    local)
      [ -z "$D_NOMBRE$D_CERTIFICADO$D_ESCUCHA" ] || mal_uso "--nombre, --certificado y --escucha van con --entrada proxy o certificado." "--nombre, --certificado and --escucha go with --entrada proxy or certificado."
      NOMBRE=""; CERTIFICADO=""; LLAVE=""; ESCUCHA=127.0.0.1; PROXY="" ;;
    proxy)
      dato NOMBRE "$D_NOMBRE" vale_nombre "Nombre con el que se entrará (ragis.universidad.edu):" "Name people will use (ragis.university.edu):"
      CERTIFICADO=""; LLAVE=""; ESCUCHA=127.0.0.1; [ -n "$PROXY" ] || PROXY=127.0.0.1 ;;
    certificado)
      dato NOMBRE "$D_NOMBRE" vale_nombre "Nombre o dirección con que se entrará, el del certificado:" "Name or address people will use, the one in the certificate:"
      while :; do
        dato CERTIFICADO "$D_CERTIFICADO" vale_archivo "Certificado (archivo PEM, con la cadena):" "Certificate (PEM file, with the chain):"
        dato LLAVE "$D_LLAVE" vale_archivo "Llave privada (archivo PEM):" "Private key (PEM file):"
        certificado_vale && break
        m "  Ese certificado y esa llave no se pueden usar: $NO_ES" "  That certificate and key cannot be used: $NO_ES"
        if [ "$PREGUNTAR" = no ] || [ -n "$D_CERTIFICADO$D_LLAVE" ]; then exit 2; fi
      done
      # recién elegido, para todos; si ya se eligió antes, lo que había
      [ "$ESCUCHA" != 127.0.0.1 ] || [ "$A_NOMBRE" = "$NOMBRE" ] || ESCUCHA=0.0.0.0
      [ -z "$D_ESCUCHA" ] || ESCUCHA="$D_ESCUCHA"
      PROXY="" ;;
  esac

  HAY_ADMIN=no; [ -f "$DATOS/equipos.sqlite" ] && HAY_ADMIN=si
  if [ "$HAY_ADMIN" = no ]; then
    if [ "$PREGUNTAR" = no ] && { [ -z "$D_ADMIN_CORREO" ] || [ -z "$D_ADMIN_NOMBRE" ]; }; then
      [ -n "$COMPROBAR" ] || mal_uso "Falta quién administra: --admin-correo y --admin-nombre." "Say who administers it: --admin-correo and --admin-nombre."
    else
      [ "$PREGUNTAR" = no ] || m "Quien administra da de alta a las personas y crea los proyectos. La contraseña se pone luego en el navegador, no aquí." "The administrator adds people and creates projects. The password is set later in the browser, not here."
      dato ADMIN_NOMBRE "$D_ADMIN_NOMBRE" vale_persona "Nombre de quien administra:" "Administrator's name:"
      dato ADMIN_CORREO "$D_ADMIN_CORREO" vale_correo "Su correo (solo para entrar; RAGIS no envía nada):" "Their email (only to sign in; RAGIS sends nothing):"
    fi
  fi

  if [ -z "$D_ARRANQUE" ] && [ "$PREGUNTAR" = si ]; then
    m "¿Cuándo arranca?" "When does it start?"
    menu "$ARRANQUE" \
      "cuenta|Con tu cuenta ($(id -un)), al entrar en ella. No hace falta sudo.|With your account ($(id -un)), when you log in. No sudo needed." \
      "sistema|Con el equipo, como servicio del sistema y con una cuenta aparte. Lo dejo escrito y te digo la orden con sudo.|With the computer, as a system service with its own account. I write it down and tell you the sudo command." \
      "manual|A mano, cuando quieras|By hand, whenever you want"
    ARRANQUE="$R"
  fi
  if [ "$ARRANQUE" = sistema ]; then
    [ -n "$CUENTA" ] || CUENTA="$CUENTA_USUAL"; [ -n "$FINAL" ] || FINAL="$FINAL_USUAL"
    dato CUENTA "$D_CUENTA" vale_cuenta "Cuenta del sistema con la que funcionará:" "System account it will run with:"
    dato FINAL "$D_FINAL" vale_final "Carpeta definitiva, solo para esa cuenta:" "Final folder, only for that account:"
    dueno "$SERVICIO"; [ "$DUENO" != ajeno ] || conflicto "Ya hay un servicio «${SERVICIO}» de otra carpeta: $DUENO_ES. No se ha tocado nada." "There is already a “${SERVICIO}” service from another folder: $DUENO_ES. Nothing was touched."
  else CUENTA=""; FINAL=""; fi
}

# el programa sabe si valen; con el código sin compilar todavía, se verá al configurar
certificado_vale() {
  [ "${MARCADO:-no}" = no ] || return 0
  PROG="$RAIZ/bin/rust-ragis"; [ -x "$PROG" ] || PROG="$CARPETA/bin/rust-ragis"
  AUX="${AUX:-$(mktemp -d)}"; mkdir -p "$AUX/prueba"
  [ -x "$PROG" ] && env RAGIS_RAIZ="$AUX/prueba" "$PROG" componentes >/dev/null 2>&1 || return 0
  NO_ES="$(env RAGIS_RAIZ="$AUX/prueba" "$PROG" equipos configurar --certificado "$CERTIFICADO" --llave "$LLAVE" 2>&1 >/dev/null)"
}

# ------------------------------------------------------------------ 5: el resumen

fila() { if [ "$IDIOMA" = en ]; then printf '  %s: %s\n' "$2" "$3"; else printf '  %s: %s\n' "$1" "$3"; fi; }
resumen() {
  direcciones
  if [ "$ACTUALIZA" = si ]; then titulo "Se va a actualizar lo que ya está instalado" "What is already installed will be updated"; else titulo "Esto es lo que se va a instalar" "This is what will be installed"; fi
  if [ "$MODO" = individual ]; then fila "Para" "For" "$(m "una persona, solo en este equipo" "one person, only on this computer")"; else fila "Para" "For" "$(m "un equipo de personas" "a team")"; fi
  fila "Dirección" "Address" "$URL"
  case "$MODO-$ENTRADA" in
    servidor-local) fila "Se entra" "Reached" "$(m "solo desde este equipo" "only from this computer")" ;;
    servidor-proxy) fila "Se entra" "Reached" "$(m "por tu proxy con HTTPS, que llama a 127.0.0.1:$PUERTO" "through your HTTPS proxy, which calls 127.0.0.1:$PUERTO")" ;;
    servidor-certificado) fila "Se entra" "Reached" "$(m "con tu certificado; escucha en $ESCUCHA:$PUERTO" "with your certificate; listens on $ESCUCHA:$PUERTO")" ;;
  esac
  [ -z "$ADMIN_CORREO" ] || fila "Administra" "Administrator" "$ADMIN_NOMBRE <$ADMIN_CORREO>"
  fila "Programa" "Program" "$CARPETA/bin/rust-ragis"
  fila "Datos" "Data" "$DATOS $(m "(solo los lee tu cuenta)" "(only your account can read them)")"
  if [ "$COPIA_CADA" = 0 ]; then G="$(m "ninguna automática" "no automatic ones")"; else G="$(m "cada $COPIA_CADA h, en $DATOS/respaldos" "every $COPIA_CADA h, in $DATOS/respaldos")"; fi
  [ "$MODO" = individual ] || [ "$COPIA_CADA" = 0 ] || G="$(m "cada $COPIA_CADA h, en la carpeta de cada proyecto" "every $COPIA_CADA h, in each project's folder")"
  fila "Copias" "Backups" "$G${COPIA_EN:+ $(m "y también en $COPIA_EN" "and also in $COPIA_EN")}"
  case "$RESPUESTAS" in
    ollama) G="Ollama ($OLLAMA), $MODELO_CHAT" ;; otro) G="$DIRECCION${MODELO:+, $MODELO}" ;;
    igual) G="$(m "lo que ya está en Ajustes" "what is already in Settings")" ;; *) G="$(m "por decidir, en Ajustes" "to be decided, in Settings")" ;; esac
  fila "Respuestas" "Answers" "$G"
  [ "$DESCARGAR" = no ] || fila "Se descargan" "To download" "$(printf '%s' "$FALTAN" | tr '\n' ' ') ($(decimas "$FALTA_GB"))"
  fila "Sin internet" "Offline" "$(if [ "$SIN_INTERNET" = si ]; then m sí yes; else echo no; fi)"
  case "$ARRANQUE" in
    cuenta) fila "Arranca" "Starts" "$(m "al entrar en tu cuenta" "when you log in")"
      if [ "$SISTEMA" = Darwin ]; then G="$AGENTES/$SERVICIO.plist"; else G="$UNIDADES/$SERVICIO.service"; fi
      fila "Servicio" "Service" "$SERVICIO ($G)" ;;
    sistema) fila "Arranca" "Starts" "$(m "con el equipo, servicio $SERVICIO, cuenta $CUENTA, en $FINAL" "with the computer, service $SERVICIO, account $CUENTA, in $FINAL")" ;;
    manual) fila "Arranca" "Starts" "$(m "a mano" "by hand")" ;;
  esac
  [ "$TIPO" = paquete ] || m "  Se compila desde el código: entre 5 y 20 minutos la primera vez." "  It is built from the source code: 5 to 20 minutes the first time."
  [ "$ACTUALIZA" = no ] || m "  Antes se copia la base. Si la versión nueva no arranca, vuelvo a la de ahora." "  The database is backed up first. If the new version does not start, I go back to the current one."
}
