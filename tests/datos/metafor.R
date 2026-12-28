options(repos = c(CRAN = "https://cloud.r-project.org"))
if (!requireNamespace("metafor", quietly = TRUE)) install.packages(c("metafor", "jsonlite"), Ncpus = 4, quiet = TRUE)
library(metafor); library(jsonlite)
res <- function(dat, nombre, medida) {
  f <- function(m) { r <- rma(yi, vi, data = dat, method = m)
    p <- predict(r)
    list(estimacion = unname(r$b[1]), ee = r$se, li = r$ci.lb, ls = r$ci.ub, z = r$zval, p = r$pval,
         tau2 = r$tau2, i2 = r$I2, h2 = r$H2, q = r$QE, gl = r$k - 1, p_q = r$QEp, pi_li = p$pi.lb, pi_ls = p$pi.ub) }
  list(nombre = nombre, medida = medida, k = nrow(dat), yi = as.numeric(dat$yi), vi = as.numeric(dat$vi),
       FE = f("FE"), DL = f("DL"), REML = f("REML"),
       egger = { r <- regtest(rma(yi, vi, data = dat, method = "FE"), model = "lm"); list(z = r$zval, p = r$pval) })
}
b <- escalc(measure = "RR", ai = tpos, bi = tneg, ci = cpos, di = cneg, data = dat.bcg)
n <- escalc(measure = "SMD", m1i = m1i, sd1i = sd1i, n1i = n1i, m2i = m2i, sd2i = sd2i, n2i = n2i, data = dat.normand1999)
m <- escalc(measure = "ZCOR", ri = ri, ni = ni, data = dat.molloy2014)
out <- list(metafor = as.character(packageVersion("metafor")), R = R.version.string,
  bcg = c(res(b, "dat.bcg", "rr"), list(datos = dat.bcg[, c("author", "year", "tpos", "tneg", "cpos", "cneg")])),
  normand = c(res(n, "dat.normand1999", "smd"), list(datos = dat.normand1999[, c("source", "n1i", "m1i", "sd1i", "n2i", "m2i", "sd2i")])),
  molloy = c(res(m, "dat.molloy2014", "r"), list(datos = dat.molloy2014[, c("authors", "year", "ni", "ri")])))
writeLines(toJSON(out, digits = NA, auto_unbox = TRUE, pretty = TRUE), "/trabajo/metafor.json")
cat("ok", out$metafor, "\n")
