# Modelos de covarianzas y medias por máxima verosimilitud: ecuaciones estructurales, factores y varios grupos.
# x = A·x + u, con Var(u) = S y medias m. Lo observado va primero y los factores después. Con huecos en los datos, cada
# persona cuenta con lo que contestó (FIML); sin huecos es la máxima verosimilitud de siempre.
import time

from scipy import optimize


class Grupo:
    """Los datos de un grupo, por combinaciones de lo que se contestó, y las casillas de su modelo."""

    def __init__(self, Z, casillas, quietas):
        self.Z, self.casillas, self.quietas = Z, casillas, quietas  # quietas: posiciones de las x fijas en lo observado
        clases = {}
        for i, fila in enumerate(~np.isnan(Z)):
            clases.setdefault(fila.tobytes(), (np.flatnonzero(fila), []))[1].append(i)
        self.clases = [(o, np.array(f_)) for o, f_ in clases.values() if len(o)]
        self.resumir(None)

    def resumir(self, w):
        """Medias y covarianzas de cada combinación; `w`: cuántas veces cuenta cada fila (remuestreo)."""
        self.partes = []
        for o, filas in self.clases:
            v = np.ones(len(filas)) if w is None else w[filas]
            n = v.sum()
            if n:
                x = self.Z[np.ix_(filas, o)]
                m = v @ x / n
                self.partes.append((o, n, m, (x - m).T @ ((x - m) * v[:, None]) / n))
        self.n = sum(q[1] for q in self.partes)
        if len(self.quietas):
            _, _, m, C = self.partes[0]  # con x fijas no hay huecos
            self.fijas = m[self.quietas], C[np.ix_(self.quietas, self.quietas)]


class Modelo:
    """`casillas`, por grupo: (matriz «A», «S» o «m», fila, columna, número de parámetro o None, valor). Los datos llegan
    divididos entre `d`, para que las unidades grandes y las pequeñas se calculen igual de bien; los parámetros, no."""

    def __init__(self, q, k, grupos, d, npar, medias=True):
        # sin estructura de medias, «m» son las propias medias y no lo que queda al quitar lo demás
        self.q, self.k, self.grupos, self.d, self.npar, self.medias = q, k, grupos, np.asarray(d, float), npar, medias
        for g in grupos:
            g.libres = [(mat, i, j, a) for mat, i, j, a, _ in g.casillas if a is not None]
            g.par = np.array([a for *_, a in g.libres], int)
            g.esc = np.array([self._esc(mat, i, j) for mat, i, j, _ in g.libres])
            g.tipo = {t: np.array([z for z, c in enumerate(g.libres) if c[0] == t], int) for t in "ASm"}
            g.ij = np.array([(i, j) for _, i, j, _ in g.libres], int).reshape(-1, 2)

    def _esc(self, mat, i, j):
        d = self.d
        return d[j] / d[i] if mat == "A" else 1 / (d[i] * d[j]) if mat == "S" else 1 / d[i]

    def matrices(self, t, g, crudas=False):
        k = self.k
        A, Sm, m = np.zeros((k, k)), np.zeros((k, k)), np.zeros(k)
        for mat, i, j, a, v in g.casillas:
            x = v if a is None else t[a]
            x = x if crudas else x * self._esc(mat, i, j)
            if mat == "A":
                A[i, j] = x
            elif mat == "S":
                Sm[i, j] = Sm[j, i] = x
            else:
                m[i] = x
        if len(g.quietas):
            f_ = self.d[g.quietas] if crudas else 1
            m[g.quietas] = g.fijas[0] * f_
            Sm[np.ix_(g.quietas, g.quietas)] = g.fijas[1] * (np.outer(f_, f_) if crudas else 1)
        return A, Sm, m

    def implicadas(self, t, g, crudas=False):
        A, Sm, m = self.matrices(t, g, crudas)
        B = np.linalg.inv(np.eye(self.k) - A)
        return B, B @ Sm @ B.T, B @ m if self.medias else m

    def _derivadas(self, g, B, V, mu):
        q, z = self.q, len(g.libres)
        dS, dm = np.zeros((z, q, q)), np.zeros((z, q))
        a, s, m = g.tipo["A"], g.tipo["S"], g.tipo["m"]
        i, j = g.ij[:, 0], g.ij[:, 1]
        if len(a):
            x = B[:q, i[a]].T[:, :, None] * V[j[a], :q][:, None, :]
            dS[a] = x + x.transpose(0, 2, 1)
            dm[a] = B[:q, i[a]].T * mu[j[a]][:, None] * self.medias
        if len(s):
            x = B[:q, i[s]].T[:, :, None] * B[:q, j[s]].T[:, None, :]
            dS[s] = (x + x.transpose(0, 2, 1)) / np.where(i[s] == j[s], 2, 1)[:, None, None]
        if len(m):
            dm[m] = B[:q, i[m]].T if self.medias else np.eye(self.k)[i[m], :q]
        return dS * g.esc[:, None, None], dm * g.esc[:, None]

    def coste(self, t, deriva=True, informa=False):
        """−log L sin su constante, su gradiente y la información esperada. `None` si la matriz no vale."""
        q, total = self.q, 0.0
        grad, I = np.zeros(self.npar), np.zeros((self.npar, self.npar))
        for g in self.grupos:
            try:
                B, V, mu = self.implicadas(t, g)
            except np.linalg.LinAlgError:
                return None
            if not (np.isfinite(V).all() and np.isfinite(mu).all()):
                return None
            G, gm = np.zeros((q, q)), np.zeros(q)
            if informa:
                dS, dm = self._derivadas(g, B, V, mu)
                Ig = np.zeros((len(g.libres),) * 2)
            for o, n, media, C in g.partes:
                oo = np.ix_(o, o)
                try:
                    c = np.linalg.cholesky(V[oo])
                except np.linalg.LinAlgError:
                    return None
                L = np.linalg.solve(c, np.eye(len(o)))
                W = L.T @ L
                r = media - mu[o]
                E = C + np.outer(r, r)
                total += n / 2 * (2 * np.log(np.diag(c)).sum() + np.sum(W * E))
                if deriva:
                    G[oo] += n / 2 * (W - W @ E @ W)
                    gm[o] -= n * (W @ r)
                if informa and len(g.libres):
                    X = (L @ dS[:, o[:, None], o] @ L.T).reshape(len(dS), -1)
                    Y = dm[:, o] @ L.T
                    Ig += n * (X @ X.T / 2 + Y @ Y.T)
            if deriva and len(g.libres):
                if not informa:
                    dS, dm = self._derivadas(g, B, V, mu)
                np.add.at(grad, g.par, dS.reshape(len(dS), -1) @ G.ravel() + dm @ gm)
            if informa and len(g.libres):
                np.add.at(I, (g.par[:, None], g.par[None, :]), Ig)
        return total, grad, I

    def ajustar(self, t, vueltas=300, tope=1e-13):
        """Puntuaciones de Fisher con freno. Devuelve (parámetros, coste, llegó)."""
        r = self.coste(t, informa=True)
        if r is None:
            return t, np.inf, False
        freno = 0.0
        for _ in range(vueltas):
            f0, g, I = r
            e = 1 / np.sqrt(np.maximum(np.diag(I), 1e-300))
            H = I * np.outer(e, e)
            paso = None
            for _ in range(40):
                try:
                    c = np.linalg.cholesky(H + (freno + 1e-12) * np.eye(len(e)))
                    paso = -e * np.linalg.solve(c.T, np.linalg.solve(c, e * g))
                except np.linalg.LinAlgError:
                    freno = max(1e-6, freno * 10)
                    continue
                baja = -g @ paso
                if baja < tope and freno < 1e-3:
                    return t + paso if self.coste(t + paso, False) else t, f0, True
                r1 = self.coste(t + paso, informa=True)
                if r1 is not None and r1[0] <= f0 + 1e-12 * abs(f0):
                    t, r, freno = t + paso, r1, freno / 10 if freno > 1e-9 else 0.0
                    break
                freno = max(1e-4, freno * 8)
            else:
                # ni el paso más corto baja: o es el mínimo, o no se puede seguir
                return t, f0, bool(baja < 1e-7)
        return t, r[0], False

    def hessiana(self, t):
        """Información observada: derivada numérica del gradiente exacto."""
        e = 1 / np.sqrt(np.maximum(np.diag(self.coste(t, informa=True)[2]), 1e-300))
        H = np.empty((self.npar,) * 2)
        for a in range(self.npar):
            h = np.zeros(self.npar)
            h[a] = 1e-3 * e[a]
            # cuatro puntos: el error baja con la cuarta potencia del paso
            x = [self.coste(t + c * h) for c in (-2, -1, 1, 2)]
            if any(y is None for y in x):
                return None
            H[a] = (x[0][1] - 8 * x[1][1] + 8 * x[2][1] - x[3][1]) / (12 * h[a])
        return (H + H.T) / 2

    def puntuaciones(self, t):
        """La derivada de la verosimilitud de cada persona: de ahí salen los errores robustos."""
        v = []
        for g in self.grupos:
            B, V, mu = self.implicadas(t, g)
            dS, dm = self._derivadas(g, B, V, mu)
            s = np.zeros((len(g.Z), len(g.libres)))
            for o, filas in g.clases:
                W = np.linalg.inv(V[np.ix_(o, o)])
                U = (g.Z[np.ix_(filas, o)] - mu[o]) @ W
                D = dS[:, o[:, None], o]
                s[filas] = (np.einsum("ni,kij,nj->nk", U, D, U, optimize=True) - np.sum(D * W, axis=(1, 2))) / 2 + U @ dm[:, o].T
            r = np.zeros((len(g.Z), self.npar))
            np.add.at(r, (slice(None), g.par), s)
            v.append(r)
        return np.vstack(v)

    def rango(self, t):
        """Cuántas direcciones de los parámetros no cambian nada de lo observado, y qué parámetros llevan. Se mira cerca de `t`,
        no en `t`: un cero de partida puede esconder una relación."""
        r = self.coste(t, informa=True)
        if r is not None:
            n = sum(g.n for g in self.grupos)
            t = t + 0.1 * np.sqrt(n / np.maximum(np.diag(r[2]), 1e-300 * n)) * (np.diag(r[2]) > 0) * (0.5 + np.random.default_rng(1).random(len(t)))
        J = []
        for g in self.grupos:
            B, V, mu = self.implicadas(t, g)
            dS, dm = self._derivadas(g, B, V, mu)
            f_ = np.zeros((self.npar, self.q * self.q + self.q))
            np.add.at(f_, g.par, np.hstack([dS.reshape(len(dS), -1), dm]))
            J.append(f_)
        J = np.hstack(J)
        J = J / np.maximum(np.linalg.norm(J, axis=1, keepdims=True), 1e-300)
        U, s, _ = np.linalg.svd(J, full_matrices=True)
        s = np.concatenate([s, np.zeros(self.npar - len(s))]) if len(s) < self.npar else s
        malas = s < 1e-7 * s.max()
        return int(malas.sum()), np.flatnonzero((np.abs(U[:, malas]) > 1e-3).any(1))


def saturado(q, grupos, d, juntas=None):
    """El modelo que lo deja todo libre; o, con `juntas`, el que solo relaciona esas variables: frente a ellos se mide el ajuste."""
    a, nuevos = 0, []
    for g in grupos:
        fijas, cas = set(g.quietas), []
        for i in range(q):
            for j in range(i + 1):
                if i in fijas and j in fijas or (juntas is not None and i != j and not {i, j} <= juntas):
                    continue
                cas.append(("S", i, j, a, 0.0))
                a += 1
            if i not in fijas:
                cas.append(("m", i, i, a, 0.0))
                a += 1
        nuevos.append(Grupo(g.Z, cas, g.quietas))
    return Modelo(q, q, nuevos, d, a)


def momentos(g, q):
    """Medias y covarianzas de máxima verosimilitud de un grupo; con huecos, por el algoritmo EM."""
    if len(g.partes) == 1 and len(g.partes[0][0]) == q:
        return g.partes[0][2], g.partes[0][3]
    n = sum(p_[1] for p_ in g.partes)
    mu = np.nan_to_num(np.nanmean(g.Z, axis=0))
    C = np.diag(np.maximum(np.nanvar(g.Z, axis=0), 1e-3))
    for _ in range(5000):
        x, xx = np.zeros(q), np.zeros((q, q))
        for o, c, m, S_ in g.partes:
            f_ = np.setdiff1d(np.arange(q), o)
            K = np.zeros((q, len(o)))
            K[o] = np.eye(len(o))
            K[f_] = np.linalg.solve(C[np.ix_(o, o)], C[np.ix_(o, f_)]).T
            e = mu + K @ (m - mu[o])
            x += c * e
            xx += c * (K @ S_ @ K.T + np.outer(e, e))
            xx[np.ix_(f_, f_)] += c * (C[np.ix_(f_, f_)] - K[f_] @ C[np.ix_(o, f_)])
        m1, C1 = x / n, xx / n - np.outer(x / n, x / n)
        cambio = max(np.abs(m1 - mu).max(), np.abs(C1 - C).max())
        mu, C = m1, C1
        if cambio < 1e-9:
            break
    return mu, C


def en_parametros(M, mc):
    """Los momentos de cada grupo, escritos como parámetros de un modelo de `saturado`."""
    t = np.zeros(M.npar)
    for g, (mu, C) in zip(M.grupos, mc):
        for (mat, i, j, a), e in zip(g.libres, g.esc):
            t[a] = (C[i, j] if mat == "S" else mu[i]) / e
    return t


def referencia(q, grupos, d, robusto, juntas=(), medias=True):
    """Lo que no depende del modelo que se prueba: el saturado y el de nada relacionado (salvo `juntas`, las que solo
    predicen), con sus correcciones."""
    H1, H0 = saturado(q, grupos, d), saturado(q, grupos, d, set(juntas))
    mc = [momentos(g, q) for g in grupos]
    t1 = en_parametros(H1, mc)
    huecos = any(len(g.partes) > 1 for g in grupos)
    if huecos:
        t1, _, llego = H1.ajustar(t1)
        if not llego or min(np.linalg.eigvalsh(H1.implicadas(t1, g)[1])[0] for g in H1.grupos) < 1e-5:
            raise SystemExit(T("Faltan demasiados datos para tan pocas personas: las relaciones entre las variables no se pueden estimar y el ajuste no significaría nada. Quita las variables con más huecos o usa un modelo más pequeño.", "Too much is missing for so few people: the relations among the variables cannot be estimated and the fit would mean nothing. Remove the variables with the most gaps or use a smaller model."))
        mc = [(mu, V) for _, V, mu in (H1.implicadas(t1, g) for g in H1.grupos)]
    t0 = H0.ajustar(en_parametros(H0, mc if juntas else [(np.nanmean(g.Z, axis=0), np.diag(np.nanvar(g.Z, axis=0))) for g in grupos]))[0]
    f1, f0 = H1.coste(t1, False)[0], H0.coste(t0, False)[0]
    r = {"mc": mc, "coste": f1, "npar": H1.npar, "chi0": 2 * (f0 - f1), "gl0": H1.npar - H0.npar, "traza": None, "c0": 1.0}
    if robusto:
        r["traza"] = traza(H1, t1, medias)
        r["c0"] = (r["traza"] - traza(H0, t0, medias)) / r["gl0"] if r["gl0"] else 1.0
    if huecos:
        # como si estuvieran todos: la información que habría con los momentos estimados y sin huecos
        r["enteros"] = lambda M: [setattr(g, "partes", [(np.arange(q), g.n, *m)]) for g, m in zip(M.grupos, mc)]
        p_, Hs, copia = H1.puntuaciones(t1), H1.hessiana(t1), saturado(q, grupos, d)
        # con datos normales, la dispersión de las puntuaciones es la propia información
        J, inv = p_.T @ p_ if robusto else Hs, np.linalg.inv(Hs)
        r["enteros"](copia)
        Wc = copia.coste(t1, informa=True)[2]
        r |= {"H1": H1, "Hs": Hs, "J": J, "JW": J @ inv @ Wc, "Wc": Wc, "tr": np.sum(Wc * (inv @ J @ inv)), "coste_e": copia.coste(t1, False)[0]}
        r["chi0_h"], r["c0_h"] = con_huecos(H0, t0, r)
    return r


def con_huecos(M, t, ref):
    """El ji cuadrado que habría sin huecos y su factor, para el CFI y el RMSEA con datos que faltan (Zhang y Savalei, 2023)."""
    De = np.zeros((ref["npar"], M.npar))
    for g, h in zip(M.grupos, ref["H1"].grupos):
        dS, dm = M._derivadas(g, *M.implicadas(t, g))
        for (mat, i, j, a), e in zip(h.libres, h.esc):
            np.add.at(De[a], g.par, (dS[:, i, j] if mat == "S" else dm[:, i]) / e)
    inv = np.linalg.inv(De.T @ ref["Hs"] @ De)
    traza_ = ref["tr"] - 2 * np.sum((De.T @ ref["JW"] @ De) * inv) + np.sum((De.T @ ref["J"] @ De @ inv) * (De.T @ ref["Wc"] @ De @ inv).T)
    partes = [g.partes for g in M.grupos]
    ref["enteros"](M)
    chi = 2 * (M.coste(t, False)[0] - ref["coste_e"])
    for g, x in zip(M.grupos, partes):
        g.partes = x
    gl = ref["npar"] - M.npar
    return chi, traza_ / gl if gl else 1.0


def traza(M, t, medias=True, H=None, B0=None):
    """Cuánto se dispersan las puntuaciones frente a lo que harían con datos normales: de ahí sale el factor de escala.
    Sin estructura de medias, las medias no cuentan."""
    if B0 is None:
        p_ = M.puntuaciones(t)
        B0, H = p_.T @ p_, M.hessiana(t)
    si = np.ones(M.npar, bool)
    for g in M.grupos:
        si[g.par[g.tipo["m"]]] = medias
    si = np.ix_(si, si)
    return float(np.sum(B0[si] * np.linalg.inv(H[si])))


def indices(chi, gl, c, ref, n, k, medias, imp, huecos=None):
    """χ², CFI, TLI, RMSEA con su intervalo del 90 % y SRMR. Los que acaban en «_r» son los robustos: a la falta de normalidad
    (Brosseau-Liard y Savalei, 2014) y, con `huecos`, también a lo que falta."""
    chi0, gl0, c0 = ref["chi0"], ref["gl0"], ref["c0"]

    def comparativos(x, x0, a, a0):
        d, d0 = max(x - a * gl, 0), max(x0 - a0 * gl0, 0)
        cfi = 1.0 if max(d, d0) == 0 else 1 - d / max(d, d0)
        tli = 1 - (x - a * gl) / gl * gl0 / (x0 - a0 * gl0) if gl and x0 != a0 * gl0 else 1.0
        return cfi, tli

    def cercania(x, a):
        """`x` ya dividido entre `a` para el intervalo, como en Li y Bentler (2006)."""
        if not gl:
            return 0.0, (0.0, 0.0)
        def limite(p_):
            if stats.chi2.cdf(x, gl) < p_:
                return 0.0
            h = lambda l: (stats.ncx2.cdf(x, gl, l) if l > 0 else stats.chi2.cdf(x, gl)) - p_
            return math.sqrt(a * k * optimize.brentq(h, 0, 4 * x + 10, xtol=1e-10) / (gl * n))
        return math.sqrt(max(0, a * (x - gl) / (gl * n)) * k), (limite(0.95), limite(0.05))

    r = {"chi": chi, "gl": gl, "p": stats.chi2.sf(chi, gl) if gl else float("nan")}
    r["cfi"], r["tli"] = comparativos(chi, chi0, 1, 1)
    r["rmsea"], r["rmsea_ic"] = cercania(chi, 1)
    if gl and c > 0 and (c != 1 or huecos):
        r |= {"c": c, "chi_c": chi / c, "p_c": stats.chi2.sf(chi / c, gl), "cfi_e": comparativos(chi / c, chi0 / c0, 1, 1)[0]}
        y, cy, y0, cy0 = (*huecos, ref["chi0_h"], ref["c0_h"]) if huecos else (chi, c, chi0, c0)
        if min(cy, cy0) > 0:
            r["cfi_r"], r["tli_r"] = comparativos(y, y0, cy, cy0)
            r["rmsea_r"], r["rmsea_r_ic"] = cercania(max(y, 0) / cy, cy)
    srmr = 0
    for (m, C), (mu, V), ng in imp:
        q = len(m)
        s_ = np.sqrt(np.diag(C))
        z = (((C - V) / np.outer(s_, s_))[np.tril_indices(q)] ** 2).sum()
        z = (z + (((m - mu) / s_) ** 2).sum()) / (q * (q + 1) / 2 + q) if medias else z / (q * (q + 1) / 2)
        srmr += ng / n * math.sqrt(z)
    return r | {"srmr": srmr}


def estimar(M, t, ref, robusto, huecos, medias):
    """Ajusta y reúne lo que se cuenta de un modelo: parámetros, sus covarianzas, los índices y si vale."""
    n = sum(g.n for g in M.grupos)
    t, coste, llego = M.ajustar(t)
    if not llego:
        return {"llego": False}
    r = {"llego": True, "t": t, "coste": coste, "n": n}
    gl = ref["npar"] - M.npar
    I = M.hessiana(t) if robusto or huecos else M.coste(t, informa=True)[2]
    if I is None:
        return {"llego": False}
    e = 1 / np.sqrt(np.maximum(np.abs(np.diag(I)), 1e-300))
    # si la curvatura no es la de un mínimo, los errores no existen
    if np.linalg.eigvalsh(I * np.outer(e, e)).min() < 1e-9:
        return {"llego": False, "plano": True, "t": t}
    Vt = np.linalg.inv(I * np.outer(e, e)) * np.outer(e, e)
    c, h_ = 1.0, con_huecos(M, t, ref) if huecos and gl else None
    if robusto:
        p_ = M.puntuaciones(t)
        B0 = p_.T @ p_
        if gl:
            c = (ref["traza"] - traza(M, t, medias, I, B0)) / gl
        Vt = Vt @ B0 @ Vt
    r["V"] = Vt
    r["chi"] = 2 * (coste - ref["coste"])
    imp = [(mc, (mu[: M.q], V[: M.q, : M.q]), g.n) for g, mc, (_, V, mu) in ((g, mc, M.implicadas(t, g)) for g, mc in zip(M.grupos, ref["mc"]))]
    r["indices"] = indices(max(0.0, r["chi"]), gl, c, ref, n, len(M.grupos), medias, imp, h_)
    r["residuos"] = [(C - V) / np.sqrt(np.outer(np.diag(C), np.diag(C))) for (_, C), (_, V), _ in imp]
    return r
