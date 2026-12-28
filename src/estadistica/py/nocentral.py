# La t no central, con una cuadratura propia: la de scipy devuelve «nan» para algunas muestras y ahí se perdía el resultado.
from scipy import optimize

NODOS, PESOS = np.polynomial.legendre.leggauss(400)


def t_no_central(t, gl, delta):
    # P(T ≤ t): la media de Φ(t·s − δ) sobre s = √(χ²/gl).
    a, b = np.sqrt(stats.chi2.ppf(1e-15, gl) / gl), np.sqrt(stats.chi2.isf(1e-15, gl) / gl)
    s = (a + b) / 2 + (b - a) / 2 * NODOS
    w = (b - a) / 2 * PESOS * 2 * gl * s * stats.chi2.pdf(gl * s * s, gl)
    return float((w * stats.norm.cdf(t * s - delta)).sum() / w.sum())


def potencia_t(delta, gl, alfa):
    # Potencia de una t de dos colas.
    c = stats.t.isf(alfa / 2, gl)
    return 1 - t_no_central(c, gl, delta) + t_no_central(-c, gl, delta)


def hedges(t, gl, n_efectivo):
    # La g de Hedges y su intervalo exacto del 95 %, a partir de la t (con varianza común) y de n1·n2/(n1+n2), o n si es pareada.
    j = math.exp(math.lgamma(gl / 2) - math.log(gl / 2) / 2 - math.lgamma((gl - 1) / 2)) if gl > 1 else float("nan")
    k = j / math.sqrt(n_efectivo)

    def limite(q):
        margen = 10 + abs(t) * 4
        while t_no_central(t, gl, t - margen) < q or t_no_central(t, gl, t + margen) > q:
            margen *= 2
            if margen > 1e6:
                return float("nan")
        return optimize.brentq(lambda d: t_no_central(t, gl, d) - q, t - margen, t + margen, xtol=1e-10)

    return t * k, limite(0.975) * k, limite(0.025) * k
