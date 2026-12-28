# Errores robustos cuando las personas van por grupos (clases, centros, familias) y los grupos son pocos: CR2 de Bell y McCaffrey (2002),
# con los grados de libertad de Satterthwaite y la prueba conjunta de Pustejovsky y Tipton (2018).
def cr2(X, e, grupos):
    """Varianza de los coeficientes, grados de libertad de cada uno y la prueba de que todos (menos la constante) son cero, como
    función de los coeficientes."""
    M = np.linalg.inv(X.T @ X)
    trozos = [np.flatnonzero(grupos == k) for k in pd.unique(grupos)]
    A, u = [], np.empty((len(trozos), X.shape[1]))
    for j, i in enumerate(trozos):
        v, w = np.linalg.eigh(np.eye(len(i)) - X[i] @ M @ X[i].T)
        # si un predictor solo cambia en este grupo, una dirección queda sin residuo: no cuenta
        A.append(w @ np.diag([1 / math.sqrt(x) if x > 1e-10 else 0.0 for x in v]) @ w.T @ X[i] @ M)
        u[j] = A[-1].T @ e[i]
    V = u.T @ u

    def productos(C):
        """G_s(g)·G_t(h) para cada par de contrastes y de grupos."""
        B = [a @ C for a in A]
        W = np.array([X[i].T @ b for i, b in zip(trozos, B)])  # grupo × coeficiente × contraste
        P_ = -np.einsum("gas,ab,hbt->stgh", W, M, W)
        for g, b in enumerate(B):
            P_[:, :, g, g] += b.T @ b
        return P_

    def gl_de(c):
        P_ = productos(c[:, None])[0, 0]
        return np.trace(P_) ** 2 / (P_**2).sum()

    k = X.shape[1]

    def todos(b):
        q = k - 1
        C = np.eye(k)[:, 1:]
        v, w = np.linalg.eigh(C.T @ M @ C)
        P_ = productos(C @ w @ np.diag(v**-0.5) @ w.T)
        # sum_st Var(D_st)
        var = np.einsum("ssgh,ttgh->", P_, P_) + np.einsum("stgh,tsgh->", P_, P_)
        eta = q * (q + 1) / var
        if eta <= q - 1 or np.isnan(V).any() or np.linalg.matrix_rank(V[1:, 1:]) < q:
            return None  # más predictores que lo que dan los grupos
        return float((eta - q + 1) / (eta * q) * (b[1:] @ np.linalg.solve(V[1:, 1:], b[1:]))), q, float(eta - q + 1)

    # si las columnas que no cambian dentro de cada grupo bastan para distinguirlos todos, su error no se puede estimar: sale pequeño, y
    # sería engañoso darlo
    fijas = np.array([all(np.ptp(X[i, a]) < 1e-12 for i in trozos) for a in range(k)])
    nulo = fijas & (np.linalg.matrix_rank(np.array([X[i[0]] for i in trozos])[:, fijas]) == len(trozos) if fijas.any() else False)
    V[nulo, nulo] = np.nan
    return V, np.array([np.nan if x else gl_de(c) for x, c in zip(nulo, np.eye(k))]), todos
