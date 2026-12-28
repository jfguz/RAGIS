from scipy import optimize
from statsmodels.multivariate.factor_rotation import rotate_factors


def extraer(R, q, metodo):
    """Cargas sin rotar. Máxima verosimilitud sobre las unicidades, como `factanal` de R, o ejes principales. Sin azar."""
    k = len(R)
    ini = 1 / np.diag(np.linalg.inv(R))
    if metodo == "ejes":
        h = 1 - ini
        for _ in range(2000):
            A = R.copy()
            np.fill_diagonal(A, h)
            w, V = np.linalg.eigh(A)
            L = V[:, -q:] * np.sqrt(np.maximum(w[-q:], 0))
            nuevo = np.minimum((L**2).sum(1), 0.995)
            if np.abs(nuevo - h).max() < 1e-8:
                return L, None
            h = nuevo
        raise SystemExit(T("El cálculo no llega a una solución estable: prueba con menos factores.", "The calculation does not settle: try fewer factors."))

    def cargas(u):
        w, V = np.linalg.eigh(R / np.sqrt(np.outer(u, u)))
        return w, V[:, -q:] * np.sqrt(np.maximum(w[-q:] - 1, 0)) * np.sqrt(u)[:, None]

    def coste(u):
        w, L = cargas(u)
        e = np.maximum(w[: k - q], 1e-12)
        return (e - np.log(e)).sum() + q - k, np.diag(L @ L.T + np.diag(u) - R) / u**2

    r = optimize.minimize(coste, np.clip((1 - 0.5 * q / k) * ini, 0.005, 1), jac=True, method="L-BFGS-B", bounds=[(0.005, 1)] * k, options={"maxiter": 2000, "ftol": 1e-13, "gtol": 1e-8})
    return cargas(r.x)[1], r

vs, op = P["vars"], P["opciones"]
if len(vs) < 4:
    raise SystemExit(T("Hacen falta al menos 4 ítems.", "At least 4 items are needed."))
d = leer(vs)
X = d[vs].to_numpy(float)
n, k = X.shape
R = np.corrcoef(X, rowvar=False)
if not np.isfinite(R).all() or np.linalg.det(R) < 1e-12:
    raise SystemExit(T("Hay ítems que no varían o que repiten a otros.", "Some items do not vary or repeat others."))
Ri = np.linalg.inv(R)
par = -Ri / np.sqrt(np.outer(np.diag(Ri), np.diag(Ri)))
fuera = ~np.eye(k, dtype=bool)
kmo = (R[fuera] ** 2).sum() / ((R[fuera] ** 2).sum() + (par[fuera] ** 2).sum())
chi = -(n - 1 - (2 * k + 5) / 6) * math.log(np.linalg.det(R))
propios = np.sort(np.linalg.eigvalsh(R))[::-1]
azar = np.random.default_rng(20260101)
sim = np.array([np.sort(np.linalg.eigvalsh(np.corrcoef(azar.standard_normal((n, k)), rowvar=False)))[::-1] for _ in range(300)])
corte = np.percentile(sim, 95, axis=0)
sugeridos = int(np.argmin(np.append(propios > corte, False)))
q = int(op.get("factores") or max(1, sugeridos))
if q > (k - 1) // 2:
    raise SystemExit(T(f"Con {k} ítems no se pueden sacar {q} factores.", f"{q} factors cannot be extracted from {k} items."))
rot = op.get("rotacion", "oblimin") if q > 1 else "ninguna"
ml = op.get("extraccion", "ml") == "ml"
L, sol = extraer(R, q, "ml" if ml else "ejes")
Phi = np.eye(q)
if rot == "oblimin":
    L, Q = rotate_factors(L, "quartimin")
    Phi = Q.T @ Q
elif rot == "varimax":
    h = np.sqrt((L**2).sum(1))[:, None]  # normalización de Kaiser, como en R y SPSS
    L = rotate_factors(L / h, "varimax")[0] * h
orden = np.argsort(-(L**2).sum(0))
signo = np.sign(L[:, orden].sum(0))
signo[signo == 0] = 1
L, Phi = L[:, orden] * signo, Phi[np.ix_(orden, orden)] * np.outer(signo, signo)
com = np.einsum("ij,jk,ik->i", L, Phi, L)
filas = sorted(range(k), key=lambda i: (int(np.argmax(np.abs(L[i]))), -np.abs(L[i]).max()))
tabla(T("Cargas", "Loadings"), [T("Ítem", "Item")] + [f"F{j + 1}" for j in range(q)] + [T("Comunalidad", "Communality")], [[nombre(vs[i])] + [("**" + cero(x) + "**") if abs(x) >= 0.4 else cero(x) for x in L[i]] + [cero(com[i])] for i in filas],
      T(f"Extracción por {'máxima verosimilitud' if ml else 'ejes principales'}, rotación {rot}. En negrita, cargas de .40 o más.", f"{'Maximum likelihood' if ml else 'Principal axis'} extraction, {'no' if rot == 'ninguna' else rot} rotation. In bold, loadings of .40 or more."))
gl = ((k - q) ** 2 - k - q) // 2
if ml and gl > 0:
    x2 = max(0.0, sol.fun) * (n - 1 - (2 * k + 5) / 6 - 2 * q / 3)
    S["crudo"].update({"chi": x2, "gl": gl})
    tabla(T("Ajuste", "Fit"), ["χ²", T("gl", "df"), "p"], [[f(x2), gl, p(stats.chi2.sf(x2, gl))]], T("Prueba si con estos factores basta. Con muestras grandes casi siempre dice que no.", "Tests whether these factors are enough. With large samples it almost always says they are not."))
if ml and sol.x.min() < 0.006:
    supuesto(T("Ningún ítem explicado del todo", "No item fully explained"), T(f"«{nombre(vs[int(sol.x.argmin())])}» no deja error: puede sobrar un factor", f"“{nombre(vs[int(sol.x.argmin())])}” leaves no error: there may be one factor too many"), False)
if q > 1 and rot == "oblimin":
    tabla(T("Correlación entre factores", "Factor correlations"), [""] + [f"F{j + 1}" for j in range(q)], [[f"F{i + 1}"] + [cero(Phi[i, j]) if j < i else "—" if i == j else "" for j in range(q)] for i in range(q)])
tabla(T("Cuántos factores", "How many factors"), [T("Factor", "Factor"), T("Valor propio", "Eigenvalue"), T("Al azar (percentil 95)", "By chance (95th percentile)")], [[i + 1, f(propios[i]), f(corte[i])] for i in range(min(k, 10))], T("Análisis paralelo: se conservan los factores que superan a los de datos sin relación.", "Parallel analysis: factors above those from unrelated data are kept."))
supuesto(T("Los ítems comparten bastante", "Items share enough"), f"KMO = {cero(kmo)}", kmo >= 0.7)
supuesto(T("Hay correlaciones que resumir", "There are correlations to summarise"), f"Bartlett: χ²({k * (k - 1) // 2}) = {f(chi)}, {pe(stats.chi2.sf(chi, k * (k - 1) // 2))}", stats.chi2.sf(chi, k * (k - 1) // 2) < 0.05)
supuesto(T("Tamaño de la muestra", "Sample size"), T(f"{n} casos, {f(n / k, 1)} por ítem", f"{n} cases, {f(n / k, 1)} per item"), n >= 200 or n / k >= 10)
S["crudo"] |= {"kmo": kmo, "bartlett": chi, "sugeridos": sugeridos, "cargas": L, "phi": Phi, "propios": propios, "comunalidad": com}
S["graficos"].append({"tipo": "lineas", "titulo": T("Análisis paralelo", "Parallel analysis"), "series": [{"nombre": T("Tus datos", "Your data"), "valores": propios}, {"nombre": T("Al azar", "By chance"), "valores": corte}]})
if not sugeridos:
    lee(T(f"El análisis paralelo no encuentra ningún factor: estos ítems no se relacionan más que unos datos al azar. {'El factor de la tabla no se debe' if q == 1 else 'Los factores de la tabla no se deben'} interpretar.", f"Parallel analysis finds no factor: these items are no more related than random data. The {'factor' if q == 1 else 'factors'} in the table should not be interpreted."))
else:
    lee(T(f"El análisis paralelo sugiere {sugeridos} {'factor' if sugeridos == 1 else 'factores'}; aquí se han sacado {q}.", f"Parallel analysis suggests {sugeridos} {'factor' if sugeridos == 1 else 'factors'}; {q} {'was' if q == 1 else 'were'} extracted here."))
cruz = [nombre(vs[i]) for i in range(k) if (np.abs(L[i]) >= 0.3).sum() > 1]
nada = [nombre(vs[i]) for i in range(k) if np.abs(L[i]).max() < 0.4]
if cruz:
    lee(T("Cargan en más de un factor: ", "Load on more than one factor: ") + ", ".join(cruz) + ".")
if nada:
    lee(T("No cargan con claridad en ninguno: ", "Do not load clearly on any: ") + ", ".join(nada) + ".")
lee(T("Los nombres de los factores los pones tú, con la teoría. Confírmalos con otra muestra.", "You name the factors, guided by theory. Confirm them with another sample."))
S["apa"] = f"KMO = {cero(kmo)}, χ²({k * (k - 1) // 2}) = {f(chi)}, {pe(stats.chi2.sf(chi, k * (k - 1) // 2))}."
