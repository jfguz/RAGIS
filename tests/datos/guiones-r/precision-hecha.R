# RAGIS X.Y.Z · precision

n <- 137
x <- 34
# El intervalo de Wilson es el de prop.test sin corrección. Con población finita o efecto del diseño, con las personas que valdrían lo mismo elegidas una a una.
efectiva <- n / 1.5 * (900 - 1) / (900 - n)
confianza <- c("90 %" = .90, "95 %" = .95, "99 %" = .99)
wilson <- t(sapply(confianza, function(k) prop.test(x / n * efectiva, efectiva, correct = FALSE, conf.level = k)$conf.int))
print(100 * x / n)
print(100 * wilson)
