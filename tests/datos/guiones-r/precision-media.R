# RAGIS X.Y.Z · precision

margen <- 0.2
de <- 1.1
N <- 400
confianza <- c("90 %" = .90, "95 %" = .95, "99 %" = .99)
respuestas <- sapply(confianza, function(k) {
  n0 <- (qnorm(.5 + k / 2) * de / margen)^2 * 1
  n <- max(2, floor(n0 / (1 + n0 / N)))   # con la normal; desde ahí, con la t
  while (n < N && qt(.5 + k / 2, n - 1) * de * sqrt(1 * (1 / n - 1 / N)) > margen) n <- n + 1
  n
})
print(respuestas)
