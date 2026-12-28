//! El guion de R que lee el CSV de tamaños del efecto de una matriz y los combina con metafor.
use crate::estadistica::r::{cabecera, cadena, comentario};

pub fn guion_r(nombre: &str) -> String {
    guion(nombre, false)
}

/// En inglés cambian los comentarios y los avisos, no lo que se calcula.
pub fn guion(nombre: &str, en: bool) -> String {
    let di = |es: &'static str, ingles: &'static str| if en { ingles } else { es };
    let (titulo, archivo) = (comentario(nombre), cadena(&format!("{nombre}-metafor.csv")));
    let intro = if en {
        format!("# Meta-analysis of “{titulo}” with metafor. Before running it, check every effect in the CSV against its article:\n# a meta-analysis only makes sense if all rows measure the same thing.")
    } else {
        format!("# Metaanálisis de «{titulo}» con metafor. Antes de ejecutarlo, revisa en el CSV cada efecto contra su artículo:\n# un metaanálisis solo tiene sentido si todas las filas miden lo mismo.")
    };
    format!(
        r#"{intro}
{}archivo <- {archivo}
{}
if (!file.exists(archivo)) archivo <- list.files(pattern = "-metafor.*[.]csv$")
if (length(archivo) != 1) stop("{}", call. = FALSE)
d <- read.csv(archivo, fileEncoding = "UTF-8-BOM", na.strings = "")
if (!nrow(d)) stop("{}", call. = FALSE)

analizar <- function(que, x, vuelta) {{
  cat("\n===", que, "·", nrow(x), {})
  if (nrow(x) < 2) return(cat("{}"))
  m <- rma(yi, vi, data = x, slab = estudio, method = "REML", test = "knha")
  if (sqrt(m$s2w) < 1e-7) m <- rma(yi, vi, data = x, slab = estudio, method = "REML")   {}
  print(m)                              # I2, tau2, Q
  print(predict(m, transf = vuelta))    {}
  forest(m, atransf = vuelta, header = TRUE)
  if (nrow(x) >= 10) {{ funnel(m); print(regtest(m, model = "lm")) }}
  invisible(m)
}}

{}
es_r <- d$medida %in% "r" & !is.na(d$ri) & !is.na(d$ni) & abs(d$ri) < 1 & d$ni > 3
if (any(es_r)) m_r <- analizar("r", escalc(measure = "ZCOR", ri = ri, ni = ni, data = d[es_r, ]), transf.ztor)

{}
es_razon <- d$medida %in% c("OR", "RR", "HR") & !is.na(d$li) & !is.na(d$ls) & d$li < d$ls
d$vi <- NA_real_
d$yi[es_razon] <- log(d$valor[es_razon])
d$vi[es_razon] <- ((log(d$ls[es_razon]) - log(d$li[es_razon])) / (2 * qnorm(.975)))^2
m_razon <- list()
for (que in unique(d$medida[es_razon])) m_razon[[que]] <- analizar(que, d[es_razon & d$medida %in% que, ], exp)

{}
if (any(!es_r & !es_razon)) {{ cat("\n{}"); print(d[!es_r & !es_razon, c("estudio", "medida", "efecto_original")], row.names = FALSE) }}
"#,
        cabecera(&["metafor"], None, en),
        di(r#"# el navegador cambia algunos signos al guardar (/ : " …): si no está con ese nombre, vale el que haya en la carpeta"#, r#"# browsers change some characters when saving (/ : " …): if it is not there under that name, the one in the folder will do"#),
        di("En esta carpeta tiene que estar el CSV para metafor de esta matriz, y solo ese. En RStudio, elige Session > Set Working Directory > To Source File Location.", "This folder must contain the metafor CSV of this matrix, and only that one. In RStudio, choose Session > Set Working Directory > To Source File Location."),
        di("El CSV no tiene ningún tamaño del efecto.", "The CSV has no effect sizes."),
        di(r#""estudios\n""#, r#""studies\n""#),
        di(r#"Hacen falta al menos 2.\n"#, r#"At least 2 are needed.\n"#),
        di("# todos los efectos son iguales", "# all effects are the same"),
        di("# efecto medio, IC 95 % e intervalo de predicción", "# mean effect, 95% CI and prediction interval"),
        di("# 1) Correlaciones: r de Pearson con su n (transformación z de Fisher)", "# 1) Correlations: Pearson's r with its n (Fisher's z transformation)"),
        di("# 2) Razones (OR, RR, HR) con su intervalo de confianza al 95 %: logaritmo y error típico", "# 2) Ratios (OR, RR, HR) with their 95% confidence interval: logarithm and standard error"),
        di("# 3) Lo que no entra: sin n o sin intervalo, o medidas que piden más datos (una d o una g, el tamaño de cada grupo)", "# 3) What is left out: no n or no interval, or measures that need more data (for d or g, the size of each group)"),
        di(r#"=== No entran\n"#, r#"=== Left out\n"#),
    )
}
