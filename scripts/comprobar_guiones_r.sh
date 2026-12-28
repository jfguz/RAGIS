#!/bin/sh
# Ejecuta con R los guiones que exporta RAGIS y compara sus números con los de RAGIS.
# Uso: scripts/comprobar_guiones_r.sh [--anotar]
#   --anotar  guarda los guiones y los valores de R en tests/datos/guiones-r, de donde los toma la prueba que no necesita R.
#             Hace falta después de cambiar un generador, y solo si aquí todo coincide.
# Necesita Rscript (en el PATH o en RAGIS_RSCRIPT) y estos paquetes. No instala nada.
set -eu
cd "$(dirname "$0")/.."
RAGIS_RSCRIPT="${RAGIS_RSCRIPT:-$(command -v Rscript || true)}"
[ -n "$RAGIS_RSCRIPT" ] || { echo "No encuentro Rscript: instala R o pon su ruta en RAGIS_RSCRIPT." >&2; exit 1; }
export RAGIS_RSCRIPT
"$RAGIS_RSCRIPT" -e 'p <- c("metafor", "psych", "GPArotation", "effectsize", "sandwich", "lmtest", "lavaan", "pwr")
falta <- Filter(function(x) !requireNamespace(x, quietly = TRUE), p)
if (length(falta)) stop("Faltan paquetes: install.packages(c(", paste0("\"", falta, "\"", collapse = ", "), "))", call. = FALSE)
cat(R.version.string, "\n"); for (x in p) cat(x, as.character(packageVersion(x)), "\n")'
if [ "${1:-}" = "--anotar" ]; then RAGIS_ANOTAR=1; export RAGIS_ANOTAR; fi
exec cargo test --test guiones_r con_r_de_verdad -- --ignored --nocapture
