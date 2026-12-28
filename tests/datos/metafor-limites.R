# Casos límite frente a metafor: k = 2 y 3, sin heterogeneidad, efectos idénticos y un estudio con varianza cero.
# Uso: docker run --rm -v "$PWD/tests/datos:/trabajo" r-base Rscript /trabajo/metafor-limites.R
options(repos = c(CRAN = "https://cloud.r-project.org"))
if (!requireNamespace("metafor", quietly = TRUE)) install.packages(c("metafor", "jsonlite"), Ncpus = 4, quiet = TRUE)
library(metafor); library(jsonlite)
ajuste <- function(yi, vi, m) {
  r <- tryCatch(rma(yi, vi, method = m), error = function(e) e)
  if (inherits(r, "error")) return(list(error = conditionMessage(r)))
  p <- predict(r)
  out <- list(estimacion = unname(r$b[1]), ee = r$se, li = r$ci.lb, ls = r$ci.ub, z = r$zval, p = r$pval,
              tau2 = r$tau2, i2 = r$I2, q = r$QE, p_q = r$QEp, pi_li_z = p$pi.lb, pi_ls_z = p$pi.ub)
  if (r$k >= 3) {   # intervalo de predicción con t(k-2) (Higgins, Thompson y Spiegelhalter, 2009)
    s <- sqrt(r$tau2 + r$se^2); t <- qt(0.975, r$k - 2)
    out$pi_li_t <- out$estimacion - t * s; out$pi_ls_t <- out$estimacion + t * s
  }
  out
}
caso <- function(nombre, yi, vi) {
  w <- tryCatch(withCallingHandlers(list(FE = ajuste(yi, vi, "FE"), DL = ajuste(yi, vi, "DL")),
                warning = function(w) { avisos <<- c(avisos, conditionMessage(w)); invokeRestart("muffleWarning") }),
                error = function(e) list(error = conditionMessage(e)))
  c(list(nombre = nombre, yi = yi, vi = vi, avisos = avisos), w)
}
avisos <- character(0)
casos <- list()
casos$k2 <- caso("k = 2", c(0.20, 0.55), c(0.040, 0.090)); avisos <- character(0)
casos$k3 <- caso("k = 3", c(0.10, 0.30, 0.80), c(0.020, 0.030, 0.050)); avisos <- character(0)
casos$homogeneo <- caso("sin heterogeneidad (Q < gl)", c(0.30, 0.31, 0.29, 0.30), c(0.010, 0.020, 0.015, 0.010)); avisos <- character(0)
casos$identicos <- caso("efectos idénticos (Q = 0)", c(0.5, 0.5, 0.5), c(0.01, 0.04, 0.09)); avisos <- character(0)
casos$varianza_cero <- caso("un estudio con varianza cero", c(0.2, 0.4, 0.3), c(0.0, 0.02, 0.03)); avisos <- character(0)
casos$varianza_cero_sin <- caso("los mismos sin el de varianza cero", c(0.4, 0.3), c(0.02, 0.03)); avisos <- character(0)
out <- list(metafor = as.character(packageVersion("metafor")), R = R.version.string, casos = casos)
writeLines(toJSON(out, digits = NA, auto_unbox = TRUE, pretty = TRUE, null = "null"), "/trabajo/metafor-limites.json")
cat("ok", out$metafor, "\n")
