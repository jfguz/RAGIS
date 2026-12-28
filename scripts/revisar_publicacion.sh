#!/bin/sh
# Revisión automática antes de publicar: ninguna ruta local, correo, clave ni texto con derechos de autor en lo que
# git versiona. Sale con código 1 si encuentra algo. Uso: sh scripts/revisar_publicacion.sh
cd "$(dirname "$0")/.." || exit 1
mal=0
# 1) rutas locales, correos personales y claves (las pruebas de url_segura usan claves falsas a propósito)
hallazgos=$(git grep -n -I -E '/Volume[s]/[A-Za-z0-9]|/Users/[A-Za-z]|@gmail\.|@hotmail\.|@outlook\.|api_key=[A-Za-z0-9]{12,}' -- . \
  ':!src/literatura/http.rs' ':!scripts/revisar_publicacion.sh' ':!docs/PRIVACIDAD.md' || true)
if [ -n "$hallazgos" ]; then echo "Datos personales o rutas locales:"; echo "$hallazgos"; mal=1; fi
# 2) archivos que podrían tener derechos de autor: PDF, Word, EPUB o bases de datos (solo se admiten los de prueba, hechos aquí con textos inventados)
extra=$(git ls-files | grep -i -E '\.(pdf|docx|epub|sqlite|sqlite3|db)$' | grep -v -E '^tests/datos/(escaneado\.pdf|word/cocoa-(html|rtf)\.docx)$' || true)
if [ -n "$extra" ]; then echo "Archivos que no deberían versionarse:"; echo "$extra"; mal=1; fi
# 3) el conjunto de referencia no puede llevar fragmentos de artículos (solo huellas)
python3 -I - <<'PY' || mal=1
import json,sys
d=json.load(open('eval/oro-borrador.json'))
malos=[q.get('id') for q in d['preguntas'] for e in (q.get('evidencia') or []) if 'fragmento' in e or len(e.get('fragmento_sha256',''))!=64]
if malos: print('Fragmentos de texto en eval/oro-borrador.json:', malos); sys.exit(1)
PY
[ "$mal" = 0 ] && echo "Revisión de publicación: sin hallazgos." || exit 1
