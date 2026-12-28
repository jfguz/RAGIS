# Imputación múltiple por ecuaciones encadenadas (van Buuren y Groothuis-Oudshoorn, 2011): cada variable con huecos se predice con las
# demás, por turnos, y cada hueco se rellena con un valor posible, no con el más probable. Sale una copia completa por cadena.
import time


def ordinal(v):
    return P["variables"][v]["tipo"] in ("numerica", "ordinal")


def sorteo_normal(y, X, azar):
    """Una regresión posible con estos datos: coeficientes estimados y sorteados, con la pizca de freno de mice (1e-5)."""
    G = X.T @ X
    V = np.linalg.inv(G + 1e-5 * np.diag(np.diag(G)))
    b = V @ X.T @ y
    s = math.sqrt(((y - X @ b) ** 2).sum() / azar.chisquare(max(len(y) - X.shape[1], 1)))
    return b, b + s * np.linalg.cholesky((V + V.T) / 2) @ azar.standard_normal(len(b)), s


def rectas(y, X, Xf, azar):
    """Números: lo que predice una regresión sorteada, más su azar. Acierta mejor si los huecos están en los valores extremos, donde
    quedan pocas personas parecidas; a cambio, puede dar decimales o valores fuera de la escala."""
    _, sorteada, s = sorteo_normal(y, X, azar)
    return Xf @ sorteada + s * azar.standard_normal(len(Xf))


def parecidos(y, X, Xf, azar, donantes=5):
    """Números: el valor de una de las cinco personas con la predicción más cercana. Nunca sale un valor que nadie dio."""
    b, sorteada, _ = sorteo_normal(y, X, azar)
    mezcla = azar.permutation(len(y))  # los empates, al azar
    cerca = mezcla[np.argsort((X @ b)[mezcla], kind="stable")]
    v, w = (X @ b)[cerca], Xf @ sorteada
    k = min(donantes, len(y))
    # los k más cercanos de una lista ordenada están entre los k de cada lado
    sitios = np.searchsorted(v, w)[:, None] + np.arange(-k, k)
    lejos = np.where((sitios >= 0) & (sitios < len(v)), np.abs(v[np.clip(sitios, 0, len(v) - 1)] - w[:, None]), np.inf)
    elige = np.argsort(lejos, axis=1)[np.arange(len(w)), azar.integers(0, k, len(w))]
    return y[cerca[sitios[np.arange(len(w)), elige]]]


def sorteo_categorias(y, X, Xf, k, azar):
    """Categorías: regresión logística (de dos o más valores) con coeficientes sorteados. Las filas añadidas de White, Daniel y
    Royston (2010) evitan que un predictor que separa del todo dos categorías la rompa."""
    p_ = X.shape[1] - 1
    Z = X[:, 1:]
    n2 = 2 * p_ * k
    extra = np.tile(Z.mean(0), (n2, 1)) + np.array([[(0.5 if i % 2 == 0 else -0.5) if i // (2 * k) == j else 0.0 for j in range(p_)] for i in range(n2)]).reshape(n2, p_) * Z.std(0)
    XX = np.vstack([X, np.column_stack([np.ones(n2), np.clip(extra, Z.min(0), Z.max(0)) if p_ else extra])])
    yy = np.concatenate([y, (np.arange(n2) // 2) % k]).astype(int)
    pesos = np.concatenate([np.ones(len(y)), np.full(n2, (p_ + 1) / max(n2, 1))])
    q = XX.shape[1]
    B, Y = np.zeros((k - 1, q)), np.eye(k)[yy][:, 1:]

    def partes(B, X):
        e = np.column_stack([np.zeros(len(X)), X @ B.T])
        e = np.exp(e - e.max(axis=1, keepdims=True))
        return e / e.sum(axis=1, keepdims=True)

    def informacion(pr):
        H = np.empty((k - 1, q, k - 1, q))
        for a in range(k - 1):
            for c in range(k - 1):
                H[a, :, c, :] = XX.T @ (XX * (pesos * pr[:, a] * ((a == c) - pr[:, c]))[:, None])
        H = H.reshape(((k - 1) * q,) * 2)
        return H + 1e-6 * np.diag(np.diag(H)) + 1e-10 * np.eye(len(H))

    for _ in range(30):
        pr = partes(B, XX)[:, 1:]
        paso = np.linalg.solve(informacion(pr), (((Y - pr) * pesos[:, None]).T @ XX).ravel())
        paso *= min(1, 5 / max(np.abs(paso).max(), 1e-12))
        B = B + paso.reshape(B.shape)
        if np.abs(paso).max() < 1e-8:
            break
    V = np.linalg.inv(informacion(partes(B, XX)[:, 1:]))
    B = B + (np.linalg.cholesky((V + V.T) / 2) @ azar.standard_normal(len(V))).reshape(B.shape)
    return (partes(B, Xf).cumsum(axis=1) < azar.random(len(Xf))[:, None]).sum(axis=1).clip(0, k - 1)


def imputar(d, copias, vueltas, semilla, numeros=parecidos):
    """`copias` tablas completas, y la media y la dispersión de lo imputado en cada vuelta."""
    vs = list(d.columns)
    falta = {v: d[v].isna().to_numpy() for v in vs}
    niveles = {v: ordenados(d[v].dropna().unique()) for v in vs if not ordinal(v)}
    for v in vs:
        if falta[v].all():
            raise SystemExit(T(f"«{nombre(v)}» no tiene ningún dato.", f"“{nombre(v)}” has no data."))
        if v in niveles and len(niveles[v]) > 20:
            raise SystemExit(T(f"«{nombre(v)}» tiene {len(niveles[v])} categorías: para imputar caben 20. Une categorías o quítala.", f"“{nombre(v)}” has {len(niveles[v])} categories: up to 20 fit for imputation. Merge categories or remove it."))
    base = {v: d[v].to_numpy(float) if ordinal(v) else np.array([niveles[v].index(x) if x is not None and x == x else -1 for x in d[v]]) for v in vs}
    centro = {v: (np.nanmean(base[v]), np.nanstd(base[v]) or 1.0) for v in vs if ordinal(v)}
    turno = sorted((v for v in vs if falta[v].any()), key=lambda v: falta[v].sum())
    trazas = {v: np.empty((copias, vueltas, 2)) for v in turno}

    def predictores(v, x):
        cols = [np.ones(len(d))]
        for w in vs:
            if w == v:
                continue
            cols += [(x[w] - centro[w][0]) / centro[w][1]] if ordinal(w) else [(x[w] == j).astype(float) for j in range(1, len(niveles[w]))]
        X = np.column_stack(cols)
        return X[:, [0] + [j for j in range(1, X.shape[1]) if np.ptp(X[~falta[v], j]) > 0]]

    hechas, desde = [], time.monotonic()
    for c in range(copias):
        azar = np.random.default_rng([semilla, c])
        x = {v: base[v].copy() for v in vs}
        for v in turno:
            x[v][falta[v]] = azar.choice(base[v][~falta[v]], falta[v].sum())
        for it in range(vueltas):
            for v in turno:
                X, si = predictores(v, x), falta[v]
                x[v][si] = numeros(base[v][~si], X[~si], X[si], azar) if ordinal(v) else sorteo_categorias(base[v][~si], X[~si], X[si], len(niveles[v]), azar) if len(niveles[v]) > 1 else 0
                trazas[v][c, it] = (z := x[v][si] if ordinal(v) else (x[v][si] == x[v][~si].max()).astype(float)).mean(), z.std()
        hechas.append(pd.DataFrame({v: x[v] if ordinal(v) else np.array(niveles[v], dtype=object)[x[v].astype(int)] for v in vs}, index=d.index))
        if (time.monotonic() - desde) / (c + 1) * copias > 170:
            raise SystemExit(T("Imputar tantos datos tardaría demasiado: pide menos copias o quita variables que ayudan.", "Imputing this much data would take too long: ask for fewer copies or remove helper variables."))
    return hechas, trazas


def mezcladas(z):
    """R̂ de Gelman y Rubin con la segunda mitad de cada cadena: cerca de 1, las copias ya no dependen de dónde empezaron."""
    z = z[:, z.shape[1] // 2:]
    n, dentro = z.shape[1], z.var(axis=1, ddof=1).mean()
    return math.sqrt((n - 1) / n + z.mean(axis=1).var(ddof=1) / dentro) if dentro > 0 else 1.0


def rubin(Q, U, completos=np.inf):
    """Une lo hallado en cada copia (una fila por copia): estimación, error, grados de libertad (Barnard y Rubin, 1999) y qué parte de
    la información se perdió con los huecos."""
    Q, U, completos = np.asarray(Q, float), np.asarray(U, float), np.asarray(completos, float)
    m = len(Q)
    u, entre = U.mean(0), (1 + 1 / m) * Q.var(axis=0, ddof=1)
    total = u + entre
    lam = np.maximum(entre / total, 1e-4)
    viejos = (m - 1) / lam**2
    with np.errstate(invalid="ignore"):
        vistos = (completos + 1) / (completos + 3) * completos * (1 - lam)
        gl = np.where(np.isfinite(completos), viejos * vistos / (viejos + vistos), viejos)
    r = entre / u
    q, e = Q.mean(0), np.sqrt(total)
    t_ = stats.t.ppf(0.975, gl) * e
    return {"q": q, "e": e, "gl": gl, "bajo": q - t_, "alto": q + t_, "p": 2 * stats.t.sf(np.abs(q) / e, gl), "fmi": (r + 2 / (gl + 3)) / (r + 1), "entre": Q.var(axis=0, ddof=1), "dentro": u}


def varios_a_la_vez(Q, V, completos):
    """¿Son todos cero? D1 (Li, Raghunathan y Rubin, 1991), con los grados de libertad de Reiter (2007) para muestras pequeñas."""
    Q, V = np.asarray(Q, float), np.asarray(V, float)
    m, k = Q.shape
    u, q = V.mean(0), Q.mean(0)
    r = (1 + 1 / m) * np.trace(np.cov(Q, rowvar=False, ddof=1).reshape(k, k) @ np.linalg.inv(u)) / k
    F = float(q @ np.linalg.solve((1 + r) * u, q) / k)
    t = k * (m - 1)
    if k == 1:
        g2 = float(rubin(Q, V[:, 0], completos)["gl"][0])
    elif r < 1e-10:
        g2 = (completos + 1) / (completos + 3) * completos
    else:
        a, vis = r * t / (t - 2), (completos + 1) / (completos + 3) * completos
        c0, c1, c2 = 1 / (t - 4), vis - 2 * (1 + a), vis - 4 * (1 + a)
        g2 = 4 + 1 / (1 / c2 + c0 * (a**2 * c1 / ((1 + a) ** 2 * c2) + 8 * a**2 * c1 / ((1 + a) * c2**2) + 4 * a**2 / ((1 + a) * c2) + 4 * a**2 / (c2 * c1) + 16 * a**2 * c1 / c2**3 + 8 * a**2 / c2**2))
        if c2 <= 0 or g2 <= 0:  # casi no queda información: lo prudente
            g2 = 4.0
    return F, k, g2, stats.f.sf(F, k, g2)
