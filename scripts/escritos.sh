# shellcheck shell=sh
# Los archivos que escribe instalar.sh: el servicio, los pasos con sudo, los ejemplos de proxy y el resumen.
# The files instalar.sh writes: the service, the steps with sudo, the proxy examples and the summary.
# Usa lo que ya sabe instalar.sh: CARPETA, MODO, SERVICIO, PUERTO, NOMBRE, FINAL, CUENTA…

xml() { printf '%s' "$1" | sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'; }
# en systemd, «%» empieza una abreviatura (las comillas, «\» y «$» no se admiten en la carpeta)
unidad() { printf '%s' "$1" | sed 's/%/%%/g'; }
# entre comillas simples, para una orden que se copia y se pega
citar() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }

registro_de_cuenta() {
  if [ "$SERVICIO" = org.ragis.rust ]; then echo "$HOME/Library/Logs/rust-ragis.log"; else echo "$HOME/Library/Logs/$SERVICIO.log"; fi
}

# <carpeta del programa> <registro> <carpeta de trabajo> <cuenta, o vacío si es la de quien instala>
texto_plist() {
  cat <<FIN
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$(xml "$SERVICIO")</string>
FIN
  [ -n "$4" ] && printf '  <key>UserName</key><string>%s</string>\n' "$(xml "$4")"
  printf '  <key>ProgramArguments</key><array><string>%s/bin/rust-ragis</string>' "$(xml "$1")"
  [ "$MODO" = servidor ] && printf '<string>equipos</string><string>servir</string>'
  cat <<FIN
</array>
  <key>EnvironmentVariables</key><dict><key>RAGIS_RAIZ</key><string>$(xml "$1")</string></dict>
  <key>WorkingDirectory</key><string>$(xml "$3")</string>
  <key>Umask</key><integer>63</integer>
  <key>ThrottleInterval</key><integer>15</integer>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>$(xml "$2")</string>
  <key>StandardErrorPath</key><string>$(xml "$2")</string>
</dict></plist>
FIN
}

# <carpeta del programa> <cuenta, o vacío si es un servicio de usuario>
texto_unidad() {
  U="$(unidad "$1")"
  if [ "$MODO" = servidor ]; then QUE="RAGIS para un equipo"; ARGS=" equipos servir"; else QUE="RAGIS"; ARGS=""; fi
  cat <<FIN
[Unit]
Description=$QUE
After=network.target

[Service]
FIN
  [ -n "$2" ] && printf 'User=%s\n' "$2"
  cat <<FIN
ExecStart="$U/bin/rust-ragis"$ARGS
Environment="RAGIS_RAIZ=$U"
UMask=0077
NoNewPrivileges=yes
Restart=always
RestartSec=5
FIN
  if [ -n "$2" ]; then
    # un puerto menor que 1024 pide este permiso, y solo este
    [ "$PUERTO" -lt 1024 ] && printf 'AmbientCapabilities=CAP_NET_BIND_SERVICE\n'
    printf '\n[Install]\nWantedBy=multi-user.target\n'
  else
    printf '\n[Install]\nWantedBy=default.target\n'
  fi
}

# el servicio de la cuenta de quien instala
escribir_servicio() {
  if [ "$SISTEMA" = Darwin ]; then
    mkdir -p "$AGENTES" "$HOME/Library/Logs" || return 1
    # launchd añade sin límite: lo largo se aparta, ahora que está parado
    G="$(registro_de_cuenta)"; [ -z "$(find "$G" -size +10000k 2>/dev/null)" ] || mv -f "$G" "$G.1"
    texto_plist "$CARPETA" "$(registro_de_cuenta)" "$HOME" "" > "$AGENTES/$SERVICIO.plist.nuevo" && mv -f "$AGENTES/$SERVICIO.plist.nuevo" "$AGENTES/$SERVICIO.plist"
  else
    mkdir -p "$UNIDADES" || return 1
    texto_unidad "$CARPETA" "" > "$UNIDADES/$SERVICIO.service.nuevo" && mv -f "$UNIDADES/$SERVICIO.service.nuevo" "$UNIDADES/$SERVICIO.service"
  fi
}

# ------------------------------------------------------------------ delante, un proxy con HTTPS

ejemplos_de_proxy() {
  cat > "$CARPETA/servicio/Caddyfile.ejemplo" <<FIN
# Caddy: pide y renueva el certificado él solo. Copia este bloque en tu Caddyfile y recárgalo.
# Caddy: it gets and renews the certificate by itself. Copy this block to your Caddyfile and reload it.
$NOMBRE {
    reverse_proxy 127.0.0.1:$PUERTO
}
FIN
  cat > "$CARPETA/servicio/nginx.ejemplo.conf" <<FIN
# nginx: cambia las dos rutas del certificado por las tuyas, comprueba con «nginx -t» y recarga.
# nginx: change both certificate paths to yours, check with "nginx -t" and reload.
server {
    listen 443 ssl;
    server_name $NOMBRE;
    ssl_certificate     /etc/letsencrypt/live/$NOMBRE/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/$NOMBRE/privkey.pem;

    # los PDF pueden ser grandes, y una respuesta tarda y llega poco a poco
    client_max_body_size 512m;
    location / {
        proxy_pass http://127.0.0.1:$PUERTO;
        proxy_http_version 1.1;
        proxy_set_header Host \$http_host;
        proxy_set_header X-Forwarded-For \$remote_addr;
        proxy_buffering off;
        proxy_read_timeout 3600s;
    }
}
server {
    listen 80;
    server_name $NOMBRE;
    return 301 https://\$host\$request_uri;
}
FIN
}

# ------------------------------------------------------------------ el servicio del sistema: se escribe, no se ejecuta

dir_del_sistema() { if [ "$SISTEMA" = Darwin ]; then echo "/Library/LaunchDaemons/$SERVICIO.plist"; else echo "/etc/systemd/system/$SERVICIO.service"; fi; }

# instalar o actualizar el servidor en FINAL, con la cuenta CUENTA. Lo ejecuta quien administra el equipo, después de leerlo.
pasos_con_sudo() {
  if [ "$SISTEMA" = Darwin ]; then
    texto_plist "$FINAL" "$FINAL/registro/servicio.log" "$FINAL" "$CUENTA" > "$CARPETA/servicio/$SERVICIO.plist"
    DEFINICION="$SERVICIO.plist"
    VER="launchctl print \"system/\$SERVICIO\""
    PARA="launchctl bootout \"system/\$SERVICIO\" 2>/dev/null; N=0; while launchctl print \"system/\$SERVICIO\" >/dev/null 2>&1 && [ \$N -lt 40 ]; do sleep 1; N=\$((N + 1)); done"
    ARRANCA="chown root:wheel \"\$DEFINICION\" && launchctl bootstrap system \"\$DEFINICION\""
    CREA="{ echo \"No existe la cuenta \$CUENTA: créala antes en Ajustes del Sistema → Usuarios y grupos. / The account does not exist: create it first.\" >&2; exit 1; }"
  else
    texto_unidad "$FINAL" "$CUENTA" > "$CARPETA/servicio/$SERVICIO.service"
    DEFINICION="$SERVICIO.service"
    VER="systemctl cat \"\$SERVICIO.service\""
    PARA="systemctl stop \"\$SERVICIO\" 2>/dev/null"
    ARRANCA="systemctl daemon-reload && systemctl enable \"\$SERVICIO\" && systemctl start \"\$SERVICIO\""
    CREA="useradd --system --user-group --home-dir \"\$A\" --shell /usr/sbin/nologin \"\$CUENTA\" || exit 1"
  fi
  cat > "$CARPETA/servicio/con-sudo.sh" <<FIN
#!/bin/sh
# Lo escribió instalar.sh. Léelo antes de ejecutarlo:  sudo sh $(citar "$CARPETA/servicio/con-sudo.sh")
# Written by instalar.sh. Read it before running it with sudo.
#   1. Mira que esté la cuenta «${CUENTA}»; en Linux, si falta, la crea.   1. Checks the account; on Linux it creates it if missing.
#   2. Copia RAGIS a $FINAL, solo para ella.       2. Copies RAGIS there, readable only by that account.
#   3. Lo deja como servicio del sistema.          3. Leaves it as a system service.
# Si ya estaba, copia antes las bases, cambia el programa y vuelve al anterior si el nuevo no responde.
# Los datos que ya hay en $FINAL no se pisan nunca.
[ "\$(id -u)" = 0 ] || { echo "Hace falta sudo · sudo is needed" >&2; exit 1; }
DE=$(citar "$CARPETA"); A=$(citar "$FINAL"); CUENTA=$(citar "$CUENTA"); SERVICIO=$(citar "$SERVICIO")
DEFINICION=$(citar "$(dir_del_sistema)")
URL=$(citar "$URL_LOCAL")

# un servicio con este nombre que no sea de esta carpeta no se toca
HAY="\$({ cat "\$DEFINICION"; $VER; } 2>/dev/null)"
if [ -n "\$HAY" ] && ! printf '%s\n' "\$HAY" | grep -qF "\$A/bin/rust-ragis"; then
  echo "Ya hay otro servicio con ese nombre: \$DEFINICION. No se toca nada. / Another service has that name: nothing is touched." >&2; exit 3
fi
id "\$CUENTA" >/dev/null 2>&1 || $CREA
como() { sudo -u "\$CUENTA" env RAGIS_RAIZ="\$A" "\$@"; }
for F in $([ -z "$CERTIFICADO" ] || printf '%s %s' "$(citar "$CERTIFICADO")" "$(citar "$LLAVE")"); do
  como test -r "\$F" || { echo "La cuenta \$CUENTA no puede leer \$F: dale permiso o ponlo donde pueda. No se ha tocado nada. / That account cannot read it: nothing was touched." >&2; exit 1; }
done
mkdir -p "\$A/bin" "\$A/registro" || exit 1

responde() {
  N=0
  while [ \$N -lt 90 ]; do curl -kfs --noproxy '*' --max-time 5 -H "Host: 127.0.0.1" "\$URL" >/dev/null 2>&1 && return 0; sleep 1; N=\$((N + 1)); done
  return 1
}
parar() { $PARA; return 0; }
arrancar() { $ARRANCA; }

ESTABA=no; [ -e "\$A/equipos/servidor.json" ] && ESTABA=si
for F in "\$DE"/bin/*; do cp "\$F" "\$A/bin/\$(basename "\$F").nuevo" || exit 1; done
for F in docs ejemplo LICENSE NOTICE README.md README.es.md instalar.sh desinstalar.sh iniciar.sh scripts; do [ -e "\$DE/\$F" ] && cp -R "\$DE/\$F" "\$A/"; done
[ \$ESTABA = si ] || cp -R "\$DE/equipos" "\$A/" || exit 1
chown -R "\$CUENTA" "\$A" && chmod 700 "\$A" "\$A/equipos" "\$A/registro" || exit 1

parar
if [ \$ESTABA = si ]; then
  COPIAS="\$(como "\$A/bin/rust-ragis.nuevo" equipos copiar)" || { echo "No se pudo copiar la base: no se cambia nada. / The database could not be backed up: nothing changes." >&2; arrancar; exit 1; }
  rm -rf "\$A/.anterior"; mkdir "\$A/.anterior"
  cp -p "\$A/equipos/servidor.json" "\$A/.anterior/"
  cmp -s "\$DE/equipos/servidor.json" "\$A/equipos/servidor.json" || { cat "\$DE/equipos/servidor.json" > "\$A/equipos/servidor.json"; echo "servidor.json cambió; el de antes queda en \$A/equipos/servidor.json.antes"; cp -p "\$A/.anterior/servidor.json" "\$A/equipos/servidor.json.antes"; }
fi
for F in "\$A"/bin/*.nuevo; do
  B="\${F%.nuevo}"
  [ \$ESTABA = si ] && [ -e "\$B" ] && mv -f "\$B" "\$A/.anterior/"
  mv -f "\$F" "\$B" || exit 1
done
cp "\$DE/servicio/$DEFINICION" "\$DEFINICION" && chmod 644 "\$DEFINICION" || exit 1
if arrancar && responde; then
  rm -rf "\$A/.anterior"
  echo "✓ RAGIS responde como servicio del sistema. Está en \$A. / RAGIS is running as a system service."
  exit 0
fi
echo "✗ No respondió. Mira por qué: $(if [ "$SISTEMA" = Darwin ]; then echo "tail -n 40 '$FINAL/registro/servicio.log'"; else echo "journalctl -u $SERVICIO -n 40"; fi)" >&2
if [ \$ESTABA = si ]; then
  parar
  for F in "\$A"/.anterior/*; do B="\$(basename "\$F")"; [ "\$B" = servidor.json ] || mv -f "\$F" "\$A/bin/\$B"; done
  cp -p "\$A/.anterior/servidor.json" "\$A/equipos/servidor.json"
  printf '%s\n' "\$COPIAS" | while IFS='	' read -r BASE COPIA; do
    [ -n "\$COPIA" ] || continue
    rm -f "\$BASE-wal" "\$BASE-shm"
    cp -p "\$COPIA" "\$BASE.vuelta" && mv -f "\$BASE.vuelta" "\$BASE"
  done
  chown -R "\$CUENTA" "\$A"
  arrancar && responde && echo "He vuelto a la versión anterior, que ya responde. / Back to the previous version, which is running." >&2
else
  parar; echo "Lo he parado. Los archivos están en \$A. / Stopped. The files are there." >&2
fi
exit 1
FIN
  cat > "$CARPETA/servicio/quitar-con-sudo.sh" <<FIN
#!/bin/sh
# Para y quita el servicio del sistema. Los datos se quedan en $FINAL.
# Stops and removes the system service. The data stay there.
[ "\$(id -u)" = 0 ] || { echo "Hace falta sudo · sudo is needed" >&2; exit 1; }
SERVICIO=$(citar "$SERVICIO"); DEFINICION=$(citar "$(dir_del_sistema)")
grep -qF $(citar "$FINAL/bin/rust-ragis") "\$DEFINICION" 2>/dev/null || { echo "Ese servicio no está o es de otra carpeta: no se toca. / Not there, or it belongs to another folder." >&2; exit 3; }
$(if [ "$SISTEMA" = Darwin ]; then echo 'launchctl bootout "system/$SERVICIO" 2>/dev/null; rm -f "$DEFINICION"'; else echo 'systemctl disable --now "$SERVICIO"; rm -f "$DEFINICION"; systemctl daemon-reload'; fi)
echo "Quitado. Los datos siguen en $FINAL / Removed. The data are still there."
FIN
}
