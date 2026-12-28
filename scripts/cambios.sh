# shellcheck shell=sh
# Lo que instalar.sh cambia: compilar, poner el programa, configurar, arrancar, comprobar que responde y volver atrás si no.
# What instalar.sh changes: build, place the program, configure, start, check that it answers and go back if it does not.

nuevo_o_actual() { if [ -x "$CARPETA/bin/rust-ragis.nuevo" ]; then echo "$CARPETA/bin/rust-ragis.nuevo"; else echo "$CARPETA/bin/rust-ragis"; fi; }
limpiar_preparado() { rm -f "$CARPETA"/bin/*.nuevo 2>/dev/null; }
sello() { date -u +%Y%m%d-%H%M%S; }   # como las copias, en hora universal

# ------------------------------------------------------------------ el programa

compilar() {
  export RUSTUP_HOME="$RAIZ/.herramientas/rustup" CARGO_HOME="$RAIZ/.herramientas/cargo"
  PATH="$CARGO_HOME/bin:$PATH"; export PATH
  OBJETIVO="${CARGO_TARGET_DIR:-$RAIZ/target}"
  if [ ! -x "$CARGO_HOME/bin/cargo" ]; then
    m "→ Descargando Rust en $RAIZ/.herramientas (rustup.rs, el oficial)…" "→ Downloading Rust into $RAIZ/.herramientas (rustup.rs, the official one)…"
    mkdir -p "$RAIZ/.herramientas" &&
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$RAIZ/.herramientas/rustup-init.sh" &&
      sh "$RAIZ/.herramientas/rustup-init.sh" -y --no-modify-path --profile minimal --default-toolchain stable ||
      abortar "No se pudo instalar Rust. Comprueba la conexión y vuelve a ejecutarlo: sigue donde se quedó." "Rust could not be installed. Check the connection and run this again: it continues where it left off."
  fi
  sh "$RAIZ/scripts/pdfium.sh" || aviso "Sin PDFium no se verán las páginas de los PDF; vuelve a ejecutar esto más tarde." "Without PDFium, PDF pages cannot be shown; run this again later."
  m "→ Compilando…" "→ Building…"
  (cd "$RAIZ" && cargo build --release) || abortar "No se pudo compilar. El motivo está justo encima." "The build failed. The reason is just above."
  if [ "$PRUEBAS" = si ]; then
    m "→ Pruebas…" "→ Tests…"
    (cd "$RAIZ" && cargo test --release --quiet) || abortar "Alguna prueba falla: no se instala. El motivo está encima." "A test fails: not installing. The reason is above."
  fi
  if [ "$SISTEMA" = Darwin ]; then
    m "→ OCR (Vision)…" "→ OCR (Vision)…"
    swiftc -O "$RAIZ/ocr/ragis-ocr.swift" -o "$OBJETIVO/release/ragis-ocr" || aviso "No se pudo compilar el OCR: los PDF escaneados no se podrán leer." "The OCR could not be built: scanned PDFs cannot be read."
  fi
  PIEZAS="$OBJETIVO/release/rust-ragis$SALTO$OBJETIVO/release/ragis-ocr"
  for F in "$RAIZ"/.herramientas/pdfium/libpdfium.*; do PIEZAS="$PIEZAS$SALTO$F"; done
}

# copia al lado, con otro nombre: lo que está en marcha no se toca, y macOS no mata un programa sobrescrito en su sitio
poner_al_lado() {
  [ "$TIPO" = codigo ] || PIEZAS="$RAIZ/bin/rust-ragis$SALTO$RAIZ/bin/ragis-ocr$SALTO$(ls "$RAIZ"/bin/libpdfium.* 2>/dev/null)"
  MISMO=no; [ "$RAIZ/bin/rust-ragis" -ef "$CARPETA/bin/rust-ragis" ] && [ "$TIPO" = paquete ] && MISMO=si
  if [ "$MISMO" = no ]; then
    while IFS= read -r F; do
      [ -n "$F" ] && [ -f "$F" ] || continue
      cp "$F" "$CARPETA/bin/$(basename "$F").nuevo" || abortar "No se pudo copiar el programa a $CARPETA/bin." "The program could not be copied to $CARPETA/bin."
    done <<FIN
$PIEZAS
FIN
  fi
  if [ -n "$PDFIUM_PROPIO" ]; then
    if [ "$SISTEMA" = Darwin ]; then F=libpdfium.dylib; else F=libpdfium.so; fi
    cp "$PDFIUM_PROPIO" "$CARPETA/bin/$F.nuevo" || abortar "No se pudo copiar $PDFIUM_PROPIO." "$PDFIUM_PROPIO could not be copied."
  fi
  if [ "${QUITAR_MARCA:-no}" = si ]; then
    for F in "$CARPETA"/bin/*; do xattr -d com.apple.quarantine "$F" 2>/dev/null; done
  fi
  VERSION_NUEVA="$(env RAGIS_RAIZ="$CARPETA" "$(nuevo_o_actual)" --version 2>/dev/null)"
  case "$VERSION_NUEVA" in "rust-ragis "*) VERSION_NUEVA="${VERSION_NUEVA#rust-ragis }" ;;
    *) abortar "El programa no funciona en este equipo: puede ser de otro sistema o de otro procesador ($(uname -sm))." "The program does not run on this computer: it may be for another system or processor ($(uname -sm))." ;; esac
}

# la documentación, los avisos legales y estos guiones, para que la carpeta instalada se valga sola
copiar_lo_demas() {
  [ "$RAIZ" -ef "$CARPETA" ] || [ -f "$CARPETA/Cargo.toml" ] && return 0
  mkdir -p "$CARPETA/docs" "$CARPETA/scripts" &&
    cp "$RAIZ"/docs/*.md "$CARPETA/docs/" && cp "$RAIZ"/scripts/*.sh "$CARPETA/scripts/" || return 1
  for F in instalar.sh desinstalar.sh iniciar.sh ejemplo eval licencias-pdfium licencias-rust LICENSE NOTICE README.md README.es.md CHANGELOG.md CONTRIBUTING.md CITATION.cff SECURITY.md CODE_OF_CONDUCT.md; do
    [ -e "$RAIZ/$F" ] || continue
    [ "$TIPO-$F" != codigo-eval ] || continue
    cp -R "$RAIZ/$F" "$CARPETA/" || return 1
  done
  rm -f "$CARPETA/scripts/empaquetar.sh" "$CARPETA/scripts/revisar_publicacion.sh"
}

# ------------------------------------------------------------------ guardar lo que hay y volver a ello

guardar_atras() {
  rm -rf "$ATRAS"
  mkdir -p "$ATRAS/bin" "$ATRAS/definicion" && chmod 700 "$ATRAS" || abortar "No se pudo preparar la vuelta atrás en $CARPETA." "The way back could not be prepared in $CARPETA."
  : > "$ATRAS/copias"
  if [ "$MODO" = individual ] || [ -f "$DATOS/equipos.sqlite" ]; then
    m "→ Copia de la base antes de actualizar…" "→ Backing up the database before updating…"
    if [ "$MODO" = servidor ]; then set -- equipos copiar; else set -- copiar; fi
    env RAGIS_RAIZ="$CARPETA" "$(nuevo_o_actual)" "$@" > "$ATRAS/copias" || abortar "No se pudo copiar la base: no se cambia nada." "The database could not be backed up: nothing changes."
    while IFS="$TAB" read -r BASE COPIA; do [ -z "$COPIA" ] || printf '  %s\n' "$COPIA"; done < "$ATRAS/copias"
  fi
  [ ! -f "$AJUSTES" ] || cp -p "$AJUSTES" "$ATRAS/" || abortar "No se pudo guardar la configuración." "The settings could not be saved."
  for F in "$CARPETA"/bin/*; do
    case "$F" in *.nuevo|*/\*) continue ;; esac
    cp -p "$F" "$ATRAS/bin/" || abortar "No hay sitio para guardar el programa anterior." "There is no room to keep the previous program."
  done
  if [ -n "$ANTES" ]; then
    if [ "$SISTEMA" = Darwin ]; then cp -p "$AGENTES/$ANTES.plist" "$ATRAS/definicion/"; else cp -p "$UNIDADES/$ANTES.service" "$ATRAS/definicion/"; fi
  fi
  printf '%s\n' "$URL_ANTES" > "$ATRAS/url"
  : > "$ATRAS/completa"
}

volver_atras() {
  for S in $(servicios_de "$CARPETA" "$MODO"); do quitar_servicio "$S"; done
  for F in "$ATRAS"/bin/*; do
    [ -f "$F" ] || continue
    B="$CARPETA/bin/$(basename "$F")"
    cp -p "$F" "$B.vuelta" && mv -f "$B.vuelta" "$B"
  done
  B="$(basename "$AJUSTES")"
  [ ! -f "$ATRAS/$B" ] || cp -p "$ATRAS/$B" "$AJUSTES"
  APARTE="$(sello)"
  while IFS="$TAB" read -r BASE COPIA; do
    [ -n "$COPIA" ] && [ -f "$COPIA" ] || continue
    # la que tocó la versión nueva no se borra: queda con las copias
    for F in '' -wal -shm; do [ ! -e "$BASE$F" ] || mv -f "$BASE$F" "$(dirname "$COPIA")/antes-de-volver-$APARTE.sqlite$F"; done
    cp -p "$COPIA" "$BASE" && chmod 600 "$BASE"
  done < "$ATRAS/copias"
  read -r U < "$ATRAS/url" || U=""
  VUELTO=no
  for F in "$ATRAS"/definicion/*; do
    [ -f "$F" ] || continue
    if [ "$SISTEMA" = Darwin ]; then S="$(basename "$F" .plist)"; mkdir -p "$AGENTES"; cp -p "$F" "$AGENTES/"; else S="$(basename "$F" .service)"; mkdir -p "$UNIDADES"; cp -p "$F" "$UNIDADES/"; fi
    SERVICIO="$S"
    arrancar_servicio "$S" && esperar_a "$U" && VUELTO=si
  done
  limpiar_preparado
  if [ -z "$(ls "$ATRAS/definicion" 2>/dev/null)" ]; then
    rm -rf "$ATRAS"; m "Todo ha quedado como estaba: programa, configuración y datos." "Everything is back as it was: program, settings and data." >&2
  elif [ "$VUELTO" = si ]; then
    rm -rf "$ATRAS"; m "He vuelto a la versión anterior, que ya responde, con su configuración y sus datos." "I went back to the previous version, which is answering, with its settings and data." >&2
  else m "He repuesto la versión anterior, pero no responde. Su copia sigue en $ATRAS y la base en $DATOS." "I put the previous version back, but it does not answer. Its copy is still in $ATRAS and the database in $DATOS." >&2; return 1; fi
}

deshacer() {
  if [ -f "$ATRAS/completa" ]; then volver_atras; return; fi
  limpiar_preparado
  if [ -n "$ANTES" ]; then
    arrancar_servicio "$ANTES" && m "La versión que había sigue en marcha, sin cambios." "The version that was there is still running, unchanged." >&2
  else
    quitar_servicio "$SERVICIO"
    m "No ha quedado ningún servicio en marcha. Los archivos están en $CARPETA: al volver a ejecutarlo se aprovechan." "No service was left running. The files are in $CARPETA: running this again reuses them." >&2
  fi
}

# ------------------------------------------------------------------ responder

responde() { curl -kfs --noproxy '*' --max-time 5 -H "Host: 127.0.0.1" "$1" >/dev/null 2>&1; }

esperar_a() { # <dirección>: 0 responde · 1 sigue arrancando · 2 arranca y se cierra
  N=0
  while [ "$N" -lt "$ESPERA" ]; do
    responde "$1" && return 0
    case "$(como_va "$SERVICIO")" in caido*) return 2 ;; esac
    sleep 1; N=$((N + 1))
    [ "$N" != 45 ] || m "  (sigue arrancando: la primera vez tras actualizar puede tardar un par de minutos)" "  (still starting: the first time after an update it can take a couple of minutes)"
  done
  return 1
}

ultimas_lineas() {
  if [ "$SISTEMA" = Darwin ]; then G="$(registro_de_cuenta)"; [ ! -f "$G" ] || tail -n 6 "$G" | sed 's/^/    /'
  else journalctl --user -u "$SERVICIO" -n 6 --no-pager 2>/dev/null | sed 's/^/    /'; fi
}

# para lo que no arranca aquí (a mano, o con sudo): se prueba un momento con esta cuenta y se para
probar_un_momento() {
  AUX="${AUX:-$(mktemp -d)}"
  if [ "$MODO" = servidor ]; then set -- equipos servir; else set --; fi
  env RAGIS_RAIZ="$CARPETA" "$CARPETA/bin/rust-ragis" "$@" > "$AUX/prueba.txt" 2>&1 &
  PRUEBA_PID=$!
  N=0; BIEN=no
  while [ "$N" -lt "$ESPERA" ]; do
    if responde "$URL_LOCAL"; then BIEN=si; break; fi
    kill -0 "$PRUEBA_PID" 2>/dev/null || break
    sleep 1; N=$((N + 1))
  done
  kill "$PRUEBA_PID" 2>/dev/null; wait "$PRUEBA_PID" 2>/dev/null; PRUEBA_PID=""
  [ "$BIEN" = si ] && return 0
  tail -n 6 "$AUX/prueba.txt" | sed 's/^/    /' >&2
  return 1
}

# ------------------------------------------------------------------ configurar

configurar() {
  [ -z "$COPIA_EN" ] || [ -d "$COPIA_EN" ] || [ "$COPIA_EN" = "$A_COPIA_EN" ] || mkdir -p "$COPIA_EN" || abortar "No se pudo crear $COPIA_EN." "$COPIA_EN could not be created."
  set -- --puerto "$PUERTO" --copia-cada "$COPIA_CADA" --sin-internet "$SIN_INTERNET" --modelo-chat "$MODELO_CHAT"
  [ "$COPIA_EN" = "$A_COPIA_EN" ] || set -- "$@" --copia-en "$COPIA_EN"
  [ "$IDIOMA_ELEGIDO" = no ] || set -- "$@" --idioma "$IDIOMA"
  [ "$RESPUESTAS" != ollama ] || set -- "$@" --ollama "$OLLAMA"
  if [ "$MODO" = individual ]; then
    case "$RESPUESTAS" in
      ollama) set -- "$@" --responde ollama ;;
      otro) if [ "$DIRECCION" = http://127.0.0.1:1234/v1 ]; then G=lmstudio; else G=local; fi
        set -- "$@" --responde "$G" --direccion "$DIRECCION" --modelo "$MODELO" ;;
    esac
    DICHO="$(programa configurar "$@" 2>&1)" || abortar "La configuración no vale: $DICHO" "The settings are not valid: $DICHO"
    return
  fi
  set -- "$@" --escucha "$ESCUCHA" --proxy "${PROXY:-no}" --certificado "${CERTIFICADO:-no}" --llave "${LLAVE:-no}"
  [ "$NOMBRE" = "$A_NOMBRE" ] && [ -n "$NOMBRE" ] || set -- "$@" --nombre "${NOMBRE:-no}"
  DICHO="$(programa equipos configurar "$@" 2>&1)" || abortar "La configuración no vale: $DICHO" "The settings are not valid: $DICHO"
  if [ -n "$ADMIN_CORREO" ] && [ ! -f "$DATOS/equipos.sqlite" ]; then
    DICHO="$(programa equipos activar "$ADMIN_CORREO" "$ADMIN_NOMBRE" 2>&1)" || abortar "No se pudo dar de alta a quien administra: $DICHO" "The administrator could not be added: $DICHO"
    ENLACE="$(printf '%s\n' "$DICHO" | sed -n 's/^ *\(http[s]*:.*#invitacion.*\)$/\1/p')"
  fi
}

# ------------------------------------------------------------------ todo junto

instalar() {
  ETAPA=preparando; ENLACE=""; YA_EN_EL_SISTEMA=no; ATRAS="$CARPETA/.anterior-$MODO"
  titulo "Instalando" "Installing"
  [ "$TIPO" = paquete ] || compilar
  [ -d "$CARPETA" ] || { mkdir -p "$CARPETA" && chmod 700 "$CARPETA"; } || abortar "No se pudo crear $CARPETA." "$CARPETA could not be created."
  CARPETA="$(cd "$CARPETA" && pwd -P)"
  mkdir -p "$CARPETA/bin" "$DATOS" "$CARPETA/registro" && chmod 700 "$DATOS" "$CARPETA/registro" || abortar "No se puede escribir en $CARPETA." "$CARPETA cannot be written to."
  if [ -f "$ATRAS/completa" ]; then
    m "→ La última actualización se cortó a mitad: antes repongo lo que había." "→ The last update was cut off halfway: first I put back what was there."
    ETAPA=cambiando; volver_atras || exit 1
    ETAPA=preparando; ANTES="$(servicios_de "$CARPETA" "$MODO" | head -n 1)"; SERVICIO="${D_SERVICIO:-${ANTES:-$SERVICIO}}"
  fi
  m "→ Programa en $CARPETA/bin…" "→ Program in $CARPETA/bin…"
  poner_al_lado
  copiar_lo_demas || abortar "No se pudo copiar la documentación a $CARPETA." "The documents could not be copied to $CARPETA."

  ETAPA=cambiando
  if [ -n "$ANTES" ]; then
    parar_servicio "$ANTES" || abortar "El servicio $ANTES no se pudo parar." "Service $ANTES could not be stopped."
  fi
  [ "$ACTUALIZA" = no ] || guardar_atras
  for F in "$CARPETA"/bin/*.nuevo; do
    [ ! -f "$F" ] || mv -f "$F" "${F%.nuevo}" || abortar "No se pudo cambiar el programa." "The program could not be replaced."
  done
  configurar

  if [ "$ARRANQUE" = cuenta ] && ! hay_servicios; then
    ARRANQUE=manual
    aviso "Esta sesión no puede tener servicios de tu cuenta: se arranca a mano." "This session cannot have services of your account: start it by hand."
  fi
  if [ -n "$ANTES" ]; then [ "$ARRANQUE-$ANTES" = "cuenta-$SERVICIO" ] || quitar_servicio "$ANTES"; fi

  if [ "$ARRANQUE" = cuenta ]; then
    dueno "$SERVICIO"; [ "$DUENO" != ajeno ] || abortar "El nombre $SERVICIO es ahora de $DUENO_ES." "The name $SERVICIO now belongs to $DUENO_ES."
    m "→ Servicio ${SERVICIO}…" "→ Service ${SERVICIO}…"
    escribir_servicio || abortar "No se pudo escribir el servicio." "The service could not be written."
    arrancar_servicio "$SERVICIO" || abortar "El sistema no aceptó el servicio $SERVICIO." "The system did not accept service $SERVICIO."
    [ "$SISTEMA" != Darwin ] || m "→ Esperando a que responda (si macOS pregunta por el acceso a la carpeta, acéptalo)…" "→ Waiting for it to answer (if macOS asks for access to the folder, allow it)…"
    esperar_a "$URL_LOCAL"
    case $? in
      0)
        quien_escucha "$PUERTO"; G="$(como_va "$SERVICIO")"
        [ -z "$ESCUCHA_PID" ] || [ "$G" = "vivo $ESCUCHA_PID" ] || abortar "En el puerto $PUERTO contesta otro programa ($ESCUCHA_ES), no este RAGIS." "Another program ($ESCUCHA_ES) answers on port $PUERTO, not this RAGIS." ;;
      1)
        if [ "$ACTUALIZA" = si ]; then abortar "La versión nueva no respondió en $ESPERA segundos. Si macOS preguntó por el acceso a la carpeta, acéptalo y repite." "The new version did not answer in $ESPERA seconds. If macOS asked for access to the folder, allow it and try again."; fi
        ETAPA=hecho
        m "✗ No respondió en $ESPERA segundos, pero sigue arrancando. En macOS, si aparece un aviso para entrar en la carpeta, acéptalo: seguirá solo. Registro:" "✗ It did not answer in $ESPERA seconds, but it is still starting. On macOS, if a notice asks for access to the folder, allow it: it will go on by itself. Log:" >&2
        ultimas_lineas >&2; exit 1 ;;
      *) m "Lo último que dijo:" "The last thing it said:" >&2; ultimas_lineas >&2
        abortar "RAGIS arranca y se cierra." "RAGIS starts and closes." ;;
    esac
  else
    [ "$ARRANQUE" != sistema ] || escribir_lo_del_sistema
    if [ "$YA_EN_EL_SISTEMA" = no ]; then
      m "→ Lo pruebo un momento…" "→ Trying it for a moment…"
      # en Linux, un puerto menor que 1024 solo se abre como servicio del sistema: se prueba en otro
      G="$PUERTO"
      if [ "$PUERTO" -lt 1024 ] && [ "$SISTEMA" != Darwin ]; then PUERTO="$(siguiente_libre 19990)"; direcciones; programa equipos configurar --puerto "$PUERTO" >/dev/null; fi
      probar_un_momento; SALIO=$?
      if [ "$PUERTO" != "$G" ]; then PUERTO="$G"; direcciones; programa equipos configurar --puerto "$PUERTO" >/dev/null; fi
      [ "$SALIO" = 0 ] || abortar "RAGIS no respondió. Lo último que dijo está encima." "RAGIS did not answer. The last thing it said is above."
    fi
  fi
  ETAPA=hecho
  rm -rf "$ATRAS"
  [ "$MODO-$ENTRADA" != servidor-proxy ] || { mkdir -p "$CARPETA/servicio" && ejemplos_de_proxy; }
  terminar
}

escribir_lo_del_sistema() {
  mkdir -p "$CARPETA/servicio" && pasos_con_sudo || abortar "No se pudo escribir en $CARPETA/servicio." "$CARPETA/servicio could not be written."
  if [ -f "$DEL_SISTEMA" ]; then dueno "$SERVICIO"; [ "$DUENO" != nuestro ] || YA_EN_EL_SISTEMA=si; fi
}

bajar_modelos() {
  [ "$DESCARGAR" = si ] && [ -n "$FALTAN" ] || return 0
  command -v ollama >/dev/null 2>&1 || { aviso "No encuentro la orden «ollama» para descargarlos." "I cannot find the “ollama” command to download them."; return 0; }
  for X in $FALTAN; do
    m "→ Descargando ${X}…" "→ Downloading ${X}…"
    OLLAMA_HOST="$OLLAMA" ollama pull "$X" </dev/null || aviso "No se pudo descargar $X. Más tarde: ollama pull $X" "$X could not be downloaded. Later: ollama pull $X"
  done
}

terminar() {
  if [ "$MODO" = servidor ]; then
    HAY="$(programa equipos configurar 2>/dev/null)"
    G="$(printf '%s\n' "$HAY" | sed -n 's/^sin_contrasena=//p')"
    # ya había alguien, pero nunca puso su contraseña: sin otra dirección no podría entrar
    if [ -z "$ENLACE" ] && [ -n "$G" ] && [ "$YA_EN_EL_SISTEMA" = no ]; then ENLACE="$(programa equipos invitar "$G" 2>/dev/null | sed -n 's/^ *\(http[s]*:.*#invitacion.*\)$/\1/p')"; fi
  fi
  mirar_ollama   # con lo elegido, que puede no ser lo de antes de preguntar
  (umask 077; texto_final > "$NOTA.nuevo") && mv -f "$NOTA.nuevo" "$NOTA"
  bajar_modelos

  titulo "Comprobado" "Checked"
  case "$ARRANQUE-$YA_EN_EL_SISTEMA" in
    cuenta-*) bien "RAGIS $VERSION_NUEVA responde en ${URL_LOCAL%/api/*}" "RAGIS $VERSION_NUEVA answers at ${URL_LOCAL%/api/*}" ;;
    *-no) bien "RAGIS $VERSION_NUEVA respondió en la prueba, y ahora está parado" "RAGIS $VERSION_NUEVA answered in the trial, and is now stopped" ;;
    *) bien "RAGIS $VERSION_NUEVA está preparado; el que hay en $FINAL sigue como estaba" "RAGIS $VERSION_NUEVA is ready; the one in $FINAL is still as it was" ;;
  esac
  G="$(programa componentes 2>/dev/null)"
  case "$G" in *pdfium=si*) bien "PDFium carga: se verán las páginas de los PDF" "PDFium loads: PDF pages will be shown" ;; *) aviso "PDFium no carga: no se verán las páginas de los PDF" "PDFium does not load: PDF pages will not be shown" ;; esac
  case "$G" in *ocr=no*) aviso "Sin OCR para PDF escaneados" "No OCR for scanned PDFs" ;; *) bien "OCR: $(printf '%s\n' "$G" | sed -n 's/^ocr=//p')" "OCR: $(printf '%s\n' "$G" | sed -n 's/^ocr=//p')" ;; esac
  if [ "$MODO" = servidor ]; then
    [ "$ENTRADA-$ARRANQUE" != certificado-cuenta ] || mirar_certificado
    m "  Lo que conviene mirar antes de invitar a nadie (rust-ragis equipos comprobar):" "  What to look at before inviting anyone (rust-ragis equipos comprobar):"
    programa equipos comprobar 2>/dev/null | sed 's/^/    /'
  fi

  printf '\n'
  cat "$NOTA"
  m "(Queda escrito en $NOTA)" "(Written down in $NOTA)"
  if [ "$MODO" = servidor ]; then G=individual; else G=servidor; fi
  for S in $(servicios_de "$CARPETA" "$G"); do aviso "$S usa este mismo programa y sigue con el de antes. Actualízalo también: sh instalar.sh --modo $G --carpeta $(citar "$CARPETA")" "$S uses this same program and is still on the old one. Update it too: sh instalar.sh --modo $G --carpeta $(citar "$CARPETA")"; done
  que_falta
  if [ -n "$ENLACE" ]; then
    titulo "Para poner la contraseña de quien administra" "To set the administrator's password"
    if [ "$ARRANQUE" = cuenta ]; then m "Abre esta dirección en el navegador. Vale una vez y 7 días. No la guardo en ningún archivo:" "Open this address in the browser. It works once, for 7 days. I do not save it in any file:"
    else m "Cuando RAGIS esté en marcha, abre esta dirección en el navegador. Vale una vez y 7 días. No la guardo en ningún archivo:" "Once RAGIS is running, open this address in the browser. It works once, for 7 days. I do not save it in any file:"; fi
    printf '\n'
    printf '%s\n' "$ENLACE" | while IFS= read -r F; do printf '  %s\n' "$F"; done
    [ "$ENTRADA" != proxy ] || m "La segunda sirve ya, desde este equipo; la primera, cuando el proxy esté en marcha. Es la misma invitación." "The second one works now, from this computer; the first, once the proxy is running. It is the same invitation."
  fi
}

# lo último que se lee: sin esto RAGIS se abre, pero no puede preguntar ni buscar por significado
que_falta() {
  titulo "Para preguntar y buscar por significado" "To ask questions and search by meaning"
  decir_ollama
  case "$RESPUESTAS" in
    otro) bien "Responde $DIRECCION${MODELO:+, $MODELO}" "Answers come from $DIRECCION${MODELO:+, $MODELO}" ;;
    igual) bien "Responde lo que ya estaba en Ajustes" "Answers come from what was already in Settings" ;;
    despues) aviso "Falta elegir quién responde: Ajustes → Modelos" "You still have to choose what answers: Settings → Models" ;;
  esac
  [ "$MODO" = servidor ] || m "  Todo junto, y lo que falte: $URL/#ajustes/puesta" "  Everything together, and what is missing: $URL/#ajustes/puesta"
}

# el certificado lo tiene que aceptar el navegador: se mira con las autoridades de este equipo
mirar_certificado() {
  P="$PUERTO"; direccion_propia
  curl -fs -o /dev/null --noproxy '*' --max-time 5 --resolve "$NOMBRE:$P:$X" "https://$NOMBRE:$P/api/equipos/yo" 2>/dev/null
  case $? in
    0) bien "El certificado vale para $NOMBRE" "The certificate is valid for $NOMBRE" ;;
    51|60) aviso "Este equipo no reconoce el certificado para $NOMBRE: el navegador avisará. Pasa si es autofirmado, si caducó, si es de otro nombre o si falta la cadena." "This computer does not recognise the certificate for $NOMBRE: the browser will warn. It happens if it is self-signed, expired, for another name or missing its chain." ;;
    *) aviso "No pude comprobar el certificado con el nombre $NOMBRE." "I could not check the certificate with the name $NOMBRE." ;;
  esac
}

# ------------------------------------------------------------------ lo que queda escrito (sin la invitación ni ninguna clave)

ordenes_del_servicio() { # → PARAR, ARRANCAR, REGISTRO
  if [ "$ARRANQUE" = manual ]; then
    ARRANCAR="sh $(citar "$CARPETA/iniciar.sh")$([ "$MODO" = individual ] || echo ' servidor')"; PARAR="Ctrl+C"; REGISTRO="$DATOS/registro/equipos.log"
    [ "$MODO" = servidor ] || REGISTRO="$CARPETA/registro/rust-ragis.log"
    [ -f "$CARPETA/iniciar.sh" ] || ARRANCAR="$(citar "$CARPETA/bin/rust-ragis")$([ "$MODO" = individual ] || echo ' equipos servir')"
  elif [ "$SISTEMA-$ARRANQUE" = Darwin-cuenta ]; then
    PARAR="launchctl bootout gui/$CUENTA_ID/$SERVICIO"; ARRANCAR="launchctl bootstrap gui/$CUENTA_ID $(citar "$AGENTES/$SERVICIO.plist")"; REGISTRO="$(registro_de_cuenta)"
  elif [ "$SISTEMA" = Darwin ]; then
    PARAR="sudo launchctl bootout system/$SERVICIO"; ARRANCAR="sudo launchctl bootstrap system $DEL_SISTEMA"; REGISTRO="$FINAL/registro/servicio.log"
  elif [ "$ARRANQUE" = cuenta ]; then
    PARAR="systemctl --user stop $SERVICIO"; ARRANCAR="systemctl --user start $SERVICIO"; REGISTRO="journalctl --user -u $SERVICIO"
  else PARAR="sudo systemctl stop $SERVICIO"; ARRANCAR="sudo systemctl start $SERVICIO"; REGISTRO="journalctl -u $SERVICIO"; fi
}

texto_final() {
  ordenes_del_servicio
  DONDE="$CARPETA"; COMO="env RAGIS_RAIZ=$(citar "$CARPETA") $(citar "$CARPETA/bin/rust-ragis")"
  [ "$ARRANQUE" != sistema ] || { DONDE="$FINAL"; COMO="sudo -u $CUENTA env RAGIS_RAIZ=$FINAL $FINAL/bin/rust-ragis"; }
  PASO=0; paso() { PASO=$((PASO + 1)); printf '  %s. ' "$PASO"; m "$1" "$2"; }
  m "RAGIS $VERSION_NUEVA · $(date +%Y-%m-%d)" "RAGIS $VERSION_NUEVA · $(date +%Y-%m-%d)"
  printf '\n  %s\n\n' "$URL"
  if [ "$MODO" = servidor ]; then fila "Datos" "Data" "$DONDE/equipos"; else fila "Datos" "Data" "$DONDE/datos"; fi
  fila "Programa" "Program" "$DONDE/bin/rust-ragis"
  [ "$ARRANQUE" = manual ] || fila "Servicio" "Service" "$SERVICIO"
  fila "Registro" "Log" "$REGISTRO"
  printf '\n'
  fila "Arrancar" "Start" "$ARRANCAR"
  fila "Parar" "Stop" "$PARAR"
  if [ "$TIPO" = codigo ] && [ "$RAIZ" -ef "$CARPETA" ]; then G="cd $(citar "$CARPETA") && git pull && sh instalar.sh"; else G="sh instalar.sh --carpeta $(citar "$CARPETA")"; fi
  if [ "$MODO" = servidor ]; then G="$G --modo servidor"; fi
  if [ "$TIPO" = codigo ]; then fila "Actualizar" "Update" "$G"; else fila "Actualizar (con el paquete nuevo descomprimido)" "Update (with the new package unpacked)" "$G"; fi
  [ "$ARRANQUE" != sistema ] || fila "  y después" "  and then" "sudo sh $(citar "$CARPETA/servicio/con-sudo.sh")"
  if [ "$MODO" = individual ]; then
    fila "Copiar ahora" "Back up now" "$COMO copiar"
    fila "Volver a una copia" "Restore a backup" "$COMO restaurar"
  else
    fila "Copiar ahora" "Back up now" "$COMO equipos copiar"
    fila "Volver a una copia" "Restore a backup" "$(m "en cada proyecto, Ajustes → Copias de seguridad" "in each project, Settings → Backups")"
    fila "Otra dirección para poner la contraseña" "Another address to set a password" "$COMO equipos invitar <$(m correo email)>"
  fi
  if [ "$ARRANQUE" = sistema ]; then G="sudo sh $(citar "$CARPETA/servicio/quitar-con-sudo.sh")"; else G="sh $(citar "$CARPETA/desinstalar.sh")"; fi
  fila "Quitar (conserva los datos)" "Remove (keeps the data)" "$G"
  printf '\n'; m "Siguientes pasos" "Next steps"
  if [ "$ARRANQUE" = sistema ]; then
    paso "Lee $CARPETA/servicio/con-sudo.sh y ejecútalo: sudo sh $(citar "$CARPETA/servicio/con-sudo.sh"). Copia RAGIS a $FINAL, para la cuenta $CUENTA, y lo deja en marcha." \
      "Read $CARPETA/servicio/con-sudo.sh and run it: sudo sh $(citar "$CARPETA/servicio/con-sudo.sh"). It copies RAGIS to $FINAL, for the account $CUENTA, and leaves it running."
  elif [ "$ARRANQUE" = manual ]; then paso "Arráncalo con la orden de arriba." "Start it with the command above."; fi
  if [ "$MODO" = individual ]; then
    paso "Abre $URL/#ajustes/puesta en el navegador: dice qué falta y te lleva a cada cosa." "Open $URL/#ajustes/puesta in your browser: it says what is missing and takes you to each thing."
    if [ "$RESPUESTAS" = despues ] || [ "$RESPUESTAS-$MODELO" = otro- ]; then paso "Elige quién responde en Ajustes → Modelos. Ahí van también las claves, si usas un servicio por internet." "Choose what answers in Settings → Models. Keys go there too, if you use an online service."; fi
  else
    case "$ENTRADA" in
      proxy) paso "Pon en tu proxy el ejemplo con tus datos: $CARPETA/servicio/Caddyfile.ejemplo o nginx.ejemplo.conf. Comprueba que solo acepta HTTPS." "Put the example with your details in your proxy: $CARPETA/servicio/Caddyfile.ejemplo or nginx.ejemplo.conf. Check that it only accepts HTTPS." ;;
      certificado) paso "Abre el puerto $PUERTO en el cortafuegos de este equipo, y que $NOMBRE lleve a él." "Open port $PUERTO in this computer's firewall, and make $NOMBRE lead to it." ;;
    esac
    paso "Quien administra pone su contraseña en el navegador, da de alta a las personas y crea los proyectos. En cada uno, Ajustes → Puesta a punto dice qué falta." "The administrator sets a password in the browser, adds people and creates projects. In each one, Settings → Setup checklist says what is missing."
    [ "$ENTRADA" != local ] || paso "Para que entren desde otros equipos hace falta HTTPS: vuelve a ejecutar esto y elige proxy o certificado." "For people to come in from other computers you need HTTPS: run this again and choose proxy or certificate."
    if [ "$SISTEMA-$ARRANQUE" = Linux-cuenta ]; then paso "Se para al salir de tu cuenta. Para que siga: sudo loginctl enable-linger $(id -un)" "It stops when you log out. To keep it running: sudo loginctl enable-linger $(id -un)"; fi
  fi
  if [ -n "${FALTAN:-}" ] && [ "$DESCARGAR" = no ]; then paso "Trae los modelos: $(printf '%s\n' "$FALTAN" | sed 's/^/ollama pull /' | tr '\n' ';' | sed 's/;$//;s/;/ ; /g')" "Get the models: $(printf '%s\n' "$FALTAN" | sed 's/^/ollama pull /' | tr '\n' ';' | sed 's/;$//;s/;/ ; /g')"; fi
  m "Guía: docs/GUIA.md. Más sobre la instalación: docs/INSTALAR.md." "Guide: docs/GUIDE.md. More on installing: docs/INSTALL.md."
}
