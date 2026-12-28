# RAGIS X.Y.Z · logistica
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Resultado", "Satisfacción vital", "Centro")]
names(d) <- c("Resultado", "Satisfacci_n_vital", "Centro")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$Resultado <- en_orden(d$Resultado)
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$Centro <- en_orden(d$Centro)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

cat("Se predice:", levels(d$Resultado)[2], "frente a", levels(d$Resultado)[1], "\n")
m <- glm(Resultado ~ Satisfacci_n_vital + Centro, data = d, family = binomial, control = glm.control(epsilon = 1e-12, maxit = 100))
print(summary(m))
print(exp(cbind(OR = coef(m), confint.default(m))))
nulo <- update(m, . ~ 1)
print(anova(nulo, m, test = "Chisq"))
p <- fitted(m)
si <- m$y == 1
ajuste <- c(
  Nagelkerke = (1 - exp((m$deviance - m$null.deviance) / nobs(m))) / (1 - exp(-m$null.deviance / nobs(m))),
  AUC = (sum(rank(p)[si]) - sum(si) * (sum(si) + 1) / 2) / (sum(si) * sum(!si))
)
print(ajuste)
X <- model.matrix(m)[, -1, drop = FALSE]
# VIF de cada columna del modelo. car::vif() da otra cosa con categorías (GVIF) y, en la logística, usa los pesos del modelo.
if (ncol(X) > 1) {
  vif_columnas <- diag(solve(cor(X)))
  print(vif_columnas)
}
