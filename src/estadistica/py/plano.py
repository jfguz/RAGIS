# Del modelo escrito («F =~ a + b», «y ~ F») a sus parámetros. Lo que no se escribe se completa como hace `sem()` de lavaan:
# la primera carga de cada factor vale 1, los factores de los que solo salen flechas se relacionan entre sí, y los
# resultados que no predicen nada comparten lo que les queda sin explicar.


class Plano:
    """`filas`: (izquierda, operación, derecha, número de parámetro o None, valor si es fijo, etiqueta)."""

    def __init__(self, eq, vs, fijas=True):
        self.vs, self.factores = vs, eq["factores"]
        self.nodos = {x: i for i, x in enumerate(vs + self.factores)}
        dadas = eq["filas"]
        de = lambda op, lado: {r_[lado] for r_ in dadas if r_["op"] == op}
        ind, y, x = de("=~", "der"), de("~", "izq"), de("~", "der")
        F = self.factores
        self.lvx = [q for q in F if q not in ind | y]
        self.ovx = [v for v in vs if v in x and v not in ind | y]
        finales = [q for q in F + vs if q in y and q not in ind | x]
        self.quietas = self.ovx if fijas and eq["x_fijas"] else []
        self.medias = any(r_["op"] == "~1" for r_ in dadas)
        self.endogenas = [q for q in vs + F if q in y]
        dichas = {self._clave(r_["izq"], r_["op"], r_["der"]) for r_ in dadas}
        self.filas, self.npar, por_etiqueta = [], 0, {}

        def poner(izq, op, der, valor=None, etiqueta=None):
            a = None
            if valor is None:
                a = por_etiqueta.get(etiqueta)
                if a is None:
                    a, self.npar = self.npar, self.npar + 1
                    if etiqueta:
                        por_etiqueta[etiqueta] = a
            self.filas.append((izq, op, der, a, valor, etiqueta))

        def falta(izq, op, der, valor=None):
            if self._clave(izq, op, der) not in dichas and not {izq, der} & set(self.quietas):
                poner(izq, op, der, valor)

        primera, cuantos = {}, {}
        for r_ in dadas:
            if r_["op"] == "=~":
                primera.setdefault(r_["izq"], r_["der"])
                cuantos.setdefault(r_["izq"], []).append(r_["der"])
        for r_ in dadas:
            marca = r_["op"] == "=~" and primera[r_["izq"]] == r_["der"] and r_["fijo"] is None and not r_["libre"]
            poner(r_["izq"], r_["op"], r_["der"], 1.0 if marca else r_["fijo"], r_["etiqueta"])
        solos = {v[0] for v in cuantos.values() if len(v) == 1}
        for q in vs + F:
            falta(q, "~~", q, 0.0 if q in solos else None)
        for grupo in (self.lvx, finales, self.ovx):
            for i, b in enumerate(grupo):
                for a in grupo[:i]:
                    falta(a, "~~", b)
        for v in vs:
            falta(v, "~1", "")
        for q in F:
            falta(q, "~1", "", 0.0)
        # la escala de cada factor: la de su primera variable, o 1 si se fijó su varianza
        self.de_escala = {}
        for q in F:
            fijada = [r_[4] for r_ in self.filas if r_[:3] == (q, "~~", q) and r_[4]]
            self.de_escala[q] = fijada[0] ** 0.5 if fijada else primera.get(q)

    @staticmethod
    def _clave(izq, op, der):
        return (op, *sorted((izq, der))) if op == "~~" else (op, izq, der)

    def casillas(self, filas=None):
        n, v = self.nodos, []
        for izq, op, der, a, valor, _ in filas or self.filas:
            c = {"=~": ("A", n.get(der), n[izq]), "~": ("A", n[izq], n.get(der)), "~~": ("S", n[izq], n.get(der)), "~1": ("m", n[izq], n[izq])}[op]
            v.append((*c, a, valor))
        return v

    def escalas(self, dv):
        """La dispersión de cada variable y la que se le supone a cada factor."""
        d = dict(zip(self.vs, dv))
        def de(q, visto=()):
            e = self.de_escala.get(q, 1.0)
            return d[q] if q in d else e if isinstance(e, float) else 1.0 if e is None or e in visto else de(e, (*visto, q))
        return np.array([de(q) for q in self.vs + self.factores])

    def comienzo(self, mu, C, d, carga=0.8, propia=0.5):
        """De dónde parte la búsqueda: `mu` y `C` son las de los datos."""
        n, t = self.nodos, np.zeros(self.npar)
        q = len(self.vs)
        for izq, op, der, a, _, _ in self.filas:
            if a is None:
                continue
            i, j = n[izq], n.get(der)
            if op == "=~":
                marca = next((n[r_[2]] for r_ in self.filas if r_[0] == izq and r_[1] == "=~"), j)
                signo = -1 if j < q and marca < q and C[j, marca] < 0 else 1
                t[a] = signo * carga * d[j] / d[i]
            elif op == "~~" and i == j:
                t[a] = d[i] ** 2 * (1 if izq in self.ovx else propia)
            elif op == "~1" and i < q:
                t[a] = mu[i]
        return t

    def valores(self, t):
        return np.array([valor if a is None else t[a] for *_, a, valor, _ in self.filas])

    def estandar(self, M, t, g, filas=None):
        """Lo mismo con todas las variables y factores en desviaciones típicas."""
        A, Sm, m = M.matrices(t, g, True)
        B = np.linalg.inv(np.eye(M.k) - A)
        dt = np.sqrt(np.maximum(np.diag(B @ Sm @ B.T), 0))
        propia = np.diag(Sm)
        r = []
        with np.errstate(all="ignore"):
            for mat, i, j, a, valor in self.casillas(filas):
                x = valor if a is None else t[a]
                if mat == "A":
                    r.append(x * dt[j] / dt[i])
                elif mat == "m":
                    r.append(x / dt[i])
                else:
                    r.append(x / dt[i] ** 2 if i == j else x / math.sqrt(propia[i] * propia[j]) if min(propia[i], propia[j]) > 0 else float("nan"))
        return np.array(r)


def calcular_definido(rpn, valores):
    """Un parámetro definido con «:=», ya partido en piezas: nunca se ejecuta lo que se escribió."""
    pila = []
    for c, x in rpn:
        if c == "num":
            pila.append(float(x))
        elif c == "et":
            pila.append(valores[x])
        elif x == "neg":
            pila.append(-pila.pop())
        else:
            b, a = pila.pop(), pila.pop()
            pila.append(a + b if x == "+" else a - b if x == "-" else a * b if x == "*" else (a / b if b else float("nan")) if x == "/" else a**b)
    return pila[0]


def jacobiano(fn, t, et):
    """Derivada de `fn` por cada parámetro, con pasos a la medida de su error típico."""
    J = []
    for a in range(len(t)):
        h = np.zeros(len(t))
        h[a] = 1e-3 * et[a] if et[a] > 0 else 1e-6
        J.append((fn(t - 2 * h) - 8 * fn(t - h) + 8 * fn(t + h) - fn(t + 2 * h)) / (12 * h[a]))
    return np.array(J).T


def comprobar_datos(X, vs, de_quien=""):
    """Para antes de empezar si los datos no dan para el modelo, y dice cuál es el problema."""
    for i, v in enumerate(vs):
        x = X[:, i][~np.isnan(X[:, i])]
        if len(x) < 2 or np.ptp(x) == 0:
            raise SystemExit(T(f"«{nombre(v)}» vale lo mismo en todos los casos{de_quien}: quítala del modelo.", f"“{nombre(v)}” has the same value in every case{de_quien}: remove it from the model."))
    if np.isnan(X).any():
        esta = (~np.isnan(X)).astype(int)
        juntas = esta.T @ esta
        i, j = np.unravel_index(juntas.argmin(), juntas.shape)
        if juntas[i, j] < 3:
            raise SystemExit(T(f"Casi nadie contestó a la vez «{nombre(vs[i])}» y «{nombre(vs[j])}»{de_quien}: su relación no se puede estimar.", f"Hardly anyone answered both “{nombre(vs[i])}” and “{nombre(vs[j])}”{de_quien}: their relation cannot be estimated."))
        return
    if len(X) <= len(vs):
        raise SystemExit(T(f"Hay {len(X)} personas{de_quien} y {len(vs)} variables: hacen falta más personas que variables, y muchas más para fiarse.", f"There are {len(X)} people{de_quien} and {len(vs)} variables: more people than variables are needed, and many more to trust the result."))
    R = np.corrcoef(X, rowvar=False)
    w, U = np.linalg.eigh(np.atleast_2d(R))
    if w[0] < 1e-9:
        cuales = ", ".join(f"«{nombre(vs[i])}»" for i in np.flatnonzero(np.abs(U[:, 0]) > 0.05))
        raise SystemExit(T(f"Unas variables repiten a otras{de_quien}: {cuales}. Una es copia, suma o resta de las demás; quita la que sobre.", f"Some variables repeat others{de_quien}: {cuales}. One is a copy, sum or difference of the rest; remove the redundant one."))
