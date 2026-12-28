# Análisis factorial confirmatorio por máxima verosimilitud, con la varianza de cada factor fijada en 1.
from scipy import optimize


def ajustar(C, modelo, n, correlacionados=True):
    """`modelo`: lista de factores, cada uno con las posiciones de sus ítems. C: covarianzas divididas entre n."""
    q, k = len(C), len(modelo)
    dv = np.sqrt(np.diag(C))
    R = C / np.outer(dv, dv)
    pos = [(i, j) for j, its in enumerate(modelo) for i in its]
    pares = [(i, j) for i in range(k) for j in range(i)] if correlacionados else []
    nl, np_ = len(pos), len(pares)

    def armar(t):
        L, F = np.zeros((q, k)), np.eye(k)
        for (i, j), v in zip(pos, t[:nl]):
            L[i, j] = v
        for (i, j), v in zip(pares, t[nl : nl + np_]):
            F[i, j] = F[j, i] = v
        return L, F, t[nl + np_ :]

    lR = np.linalg.slogdet(R)[1]

    def coste(t):
        L, F, e = armar(t)
        Si = L @ F @ L.T + np.diag(e)
        s, ld = np.linalg.slogdet(Si)
        if s <= 0 or not np.isfinite(ld):
            return 1e10, np.zeros_like(t)
        I = np.linalg.inv(Si)
        G = I - I @ R @ I
        LF = G @ L @ F
        g = np.concatenate([[2 * LF[i, j] for i, j in pos], [2 * (L.T @ G @ L)[i, j] for i, j in pares], np.diag(G)])
        return ld + np.trace(R @ I) - lR - q, g

    t0 = np.concatenate([np.full(nl, 0.7), np.full(np_, 0.3), np.full(q, 0.5)])
    lim = [(None, None)] * nl + [(-0.999, 0.999)] * np_ + [(1e-4, None)] * q
    r = optimize.minimize(coste, t0, jac=True, method="L-BFGS-B", bounds=lim, options={"maxiter": 5000, "maxfun": 50000, "ftol": 1e-14, "gtol": 1e-8})
    L, F, e = armar(r.x)
    for j in range(k):  # el signo de un factor es arbitrario
        if L[:, j].sum() < 0:
            L[:, j] *= -1
            F[j, :] *= -1
            F[:, j] *= -1
    t = np.concatenate([[L[i, j] for i, j in pos], [F[i, j] for i, j in pares], e])
    Si = L @ F @ L.T + np.diag(e)
    # información esperada: n/2 · tr(Σ⁻¹ dΣ Σ⁻¹ dΣ)
    I = np.linalg.inv(Si)
    der = []
    for i, j in pos:
        D = np.zeros((q, k))
        D[i, j] = 1
        M = D @ F @ L.T
        der.append(I @ (M + M.T))
    for i, j in pares:
        D = np.zeros((k, k))
        D[i, j] = D[j, i] = 1
        der.append(I @ (L @ D @ L.T))
    for i in range(q):
        D = np.zeros((q, q))
        D[i, i] = 1
        der.append(I @ D)
    H = np.array([[np.sum(a * b.T) for b in der] for a in der]) * n / 2
    V = np.linalg.pinv(H)
    # cargas completamente estandarizadas y su error por el método delta
    dt = np.sqrt(np.diag(Si))
    J = np.zeros((nl, len(t)))
    for a, (i, j) in enumerate(pos):
        dS = {a: 2 * (L @ F)[i, j]}
        for b, (u, v) in enumerate(pos):
            if u == i:
                dS[b] = 2 * (L @ F)[i, v]
        for b, (u, v) in enumerate(pares):
            dS[nl + b] = 2 * L[i, u] * L[i, v]
        dS[nl + np_ + i] = 1
        for b, x in dS.items():
            J[a, b] = -L[i, j] * x / (2 * dt[i] ** 3)
        J[a, a] += 1 / dt[i]
    ee_carga = np.sqrt(np.maximum(0, np.diag(J @ V @ J.T)))
    ee_phi = np.sqrt(np.maximum(0, np.diag(V)[nl : nl + np_]))
    minimo = max(0.0, coste(t)[0])
    gl = q * (q + 1) // 2 - len(t)
    chi, chi0, gl0 = n * minimo, -n * lR, q * (q - 1) // 2
    cfi = 1 - max(0, chi - gl) / max(chi0 - gl0, chi - gl, 1e-12)
    tli = ((chi0 / gl0) - (chi / gl)) / ((chi0 / gl0) - 1) if gl else 1.0
    rmsea = math.sqrt(max(0, (chi - gl) / (gl * n))) if gl else 0.0

    def limite(c):
        if not gl or stats.chi2.cdf(chi, gl) < c:
            return 0.0
        g = lambda l: stats.ncx2.cdf(chi, gl, l) - c if l > 0 else stats.chi2.cdf(chi, gl) - c
        alto = 4 * chi + 10  # con 1 gl y ji cuadrado de 2.5, 4·chi se quedaba corto
        return math.sqrt(optimize.brentq(g, 0, alto) / (gl * n))

    dif = R - Si / np.outer(dt, dt)
    tri = np.tril_indices(q)
    return {"chi0": chi0, "L": L / dt[:, None], "F": F, "pos": pos, "pares": pares, "ee": ee_carga, "ee_phi": ee_phi, "chi": chi, "gl": gl, "p": stats.chi2.sf(chi, gl) if gl else float("nan"), "cfi": cfi, "tli": tli, "rmsea": rmsea,
            "rmsea_ic": (limite(0.95), limite(0.05)), "srmr": math.sqrt(np.mean((R - Si)[tri] ** 2)), "resid": dif, "converge": bool(r.success) and (e > 1.01e-4).all(), "crudas": L * dv[:, None], "error": e * dv**2}


def juicio(r):
    """Lo mismo dicho igual en todos los análisis que ajustan un modelo de factores: (vale, frase)."""
    cfi, rmsea, srmr = r["cfi"], r["rmsea"], r["srmr"]
    if cfi >= 0.95 and rmsea <= 0.06 and srmr <= 0.08:
        return True, T("El modelo ajusta bien según los valores orientativos de Hu y Bentler (CFI ≥ .95, RMSEA ≤ .06, SRMR ≤ .08).", "The model fits well by Hu and Bentler’s guideline values (CFI ≥ .95, RMSEA ≤ .06, SRMR ≤ .08).")
    if cfi >= 0.9 and rmsea <= 0.08 and srmr <= 0.08:
        return True, T("El ajuste es aceptable, no bueno.", "The fit is acceptable, not good.")
    if cfi >= 0.9 and srmr <= 0.08:
        pocos = T(" Con tan pocos grados de libertad el RMSEA suele salir alto aunque el modelo sea correcto (Kenny, Kaniskan y McCoach, 2015): mira su intervalo.", " With so few degrees of freedom RMSEA tends to be high even when the model is right (Kenny, Kaniskan & McCoach, 2015): look at its interval.") if r["gl"] <= 10 else ""
        return False, T(f"Los índices no coinciden: CFI = {cero(cfi, 3)} y SRMR = {cero(srmr, 3)} son aceptables, pero RMSEA = {cero(rmsea, 3)} es alto.", f"The indices disagree: CFI = {cero(cfi, 3)} and SRMR = {cero(srmr, 3)} are acceptable, but RMSEA = {cero(rmsea, 3)} is high.") + pocos
    return False, T("El modelo no ajusta bien a estos datos.", "The model does not fit these data well.")
