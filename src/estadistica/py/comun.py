# Lo común: leer los datos, dar formato y guardar el resultado.
import json
import math
import platform
import re

import numpy as np
import pandas as pd
import scipy
import statsmodels
import statsmodels.api as sm
from scipy import stats

ES = P["idioma"] != "en"
S = {"tablas": [], "lectura": [], "supuestos": [], "graficos": [], "apa": "", "crudo": {}}


def T(es, en):
    return es if ES else en


def leer(usadas, completos=True):
    """Las variables que se usan, con sus valores perdidos fuera. Dice cuántas filas se dejan."""
    d = pd.read_csv(P["datos"], dtype=str, keep_default_na=False, encoding="utf-8")[list(dict.fromkeys(usadas))]
    for v in d.columns:
        info = P["variables"][v]
        s = d[v].str.strip()
        s = s.where(~s.isin([""] + info["perdidos"]))
        d[v] = pd.to_numeric(s, errors="coerce") if info["tipo"] in ("numerica", "ordinal") else s.astype(object).where(s.notna(), None)
    codigos(d)
    n = len(d)
    if completos:
        d = d.dropna()
    S["n"], S["fuera"] = len(d), n - len(d)
    if len(d) < 3:
        raise SystemExit(T("Quedan menos de 3 filas completas: no se puede calcular.", "Fewer than 3 complete rows remain: it cannot be computed."))
    return d


def codigos(d):
    """«999 años»: un código de «no contestó» que nadie declaró cambia todos los resultados. Se avisa, no se quita."""
    for v in d.columns:
        if P["variables"][v]["tipo"] not in ("numerica", "ordinal"):
            continue
        x = d[v].dropna().to_numpy(float)
        raros = np.isin(x, [8, 9, 88, 98, 99, 888, 998, 999, 8888, 9998, 9999, -1, -7, -8, -9, -77, -88, -99, -888, -999, -9999])
        resto = x[~raros]
        if not raros.any() or len(resto) < 5 or np.ptp(resto) == 0:
            continue
        lejos = [c for c in np.unique(x[raros]) if (c > 9 and c - resto.max() >= np.ptp(resto)) or (c < 0 <= resto.min())]
        # una escala de respuestas que llega como mucho a 7 y salta de golpe a 8 o a 9
        if 0 <= resto.min() and resto.max() <= 7 and not (resto % 1).any():
            sueltos = [c for c in (8, 9) if (x == c).any()]
            lejos += sueltos if sueltos and sueltos[0] - resto.max() >= 2 else []
        if lejos:
            n = int(np.isin(x, lejos).sum())
            cuales = ", ".join(str(int(c)) for c in lejos)
            lee(T(f"Mira «{nombre(v)}»: {n} {'caso tiene' if n == 1 else 'casos tienen'} el valor {cuales}, y los demás van de {f(x[~np.isin(x, lejos)].min(), 0)} a {f(x[~np.isin(x, lejos)].max(), 0)}. Suele ser un código de «no contestó». Si lo es, ponlo como valor perdido en «Variables» y repite el análisis: ahora cuenta como un dato más.", f"Check “{nombre(v)}”: {n} {'case has' if n == 1 else 'cases have'} the value {cuales}, and the others go from {f(x[~np.isin(x, lejos)].min(), 0)} to {f(x[~np.isin(x, lejos)].max(), 0)}. It is often a code for “no answer”. If so, set it as a missing value in “Variables” and repeat the analysis: right now it counts as data."))


def nombre(v):
    return P["variables"][v]["etiqueta"] or v


def valor(v, x):
    k = str(int(x)) if isinstance(x, (float, np.floating)) and float(x).is_integer() else str(x)
    return P["variables"][v]["valores"].get(k, k)


def ordenados(valores):
    """Las categorías en su orden: 1, 2, 10 y no 1, 10, 2. La primera es la referencia."""
    v = list(valores)
    numeros = all(re.fullmatch(r"-?\d+(\.\d+)?", str(x)) for x in v)
    return sorted(v, key=lambda x: (float(x), str(x)) if numeros else str(x))


def f(x, d=2):
    if x is None or not np.isfinite(x):
        return "—"
    t = f"{x:.{d}f}"
    return t[1:] if t.startswith("-") and not t.strip("-0.") else t  # sin «-0.00»


def decimales(*dispersion):
    """Dos decimales, o los que hagan falta para que una dispersión pequeña (0.0004 kg) no salga «0.00»."""
    s = [x for x in dispersion if np.isfinite(x) and x > 0]
    return max(2, min(12, 1 - math.floor(math.log10(min(s))))) if s else 2


def coef(x):
    """Un coeficiente que no es cero no puede salir «0.000»: si es muy pequeño lleva dos cifras significativas."""
    if x is None or not np.isfinite(x) or x == 0 or abs(x) >= 0.001:
        return f(x, 3)
    if abs(x) >= 0.0001:
        return f"{x:.2g}"
    m, e = f"{x:.1e}".split("e")
    return f"{m} × 10" + str(int(e)).translate(str.maketrans("-0123456789", "⁻⁰¹²³⁴⁵⁶⁷⁸⁹"))


def ic_coef(a, b):
    return f"[{coef(a)}, {coef(b)}]"


def razon(x):
    """Lo mismo para una razón: 1.00002 no es 1.00."""
    return f(x) if not np.isfinite(x) or x == 1 or abs(x - 1) >= 0.005 else f(x, 1 - math.floor(math.log10(abs(x - 1))))


def escala(nombres, b):
    """Si el coeficiente es diminuto por las unidades del predictor, se dice."""
    q = [n for n, x in zip(nombres, b) if 0 < abs(x) < 0.001]
    if q:
        cuales = ", ".join(f"«{n}»" for n in q)
        lee(T(f"El coeficiente de {cuales} es muy pequeño por sus unidades. Para leerlo mejor, exprésalo en unidades mayores (miles, por ejemplo): el resultado de la prueba no cambia.", f"The coefficient of {cuales} is very small because of its units. To read it better, express it in larger units (thousands, for example): the test result does not change."))


def cero(x, d=2):
    """Lo que no puede pasar de 1 va sin el cero, como pide APA."""
    t = f(x, d)
    return t.replace("0.", ".", 1) if t.startswith(("0.", "-0.")) else t


def p(x):
    return "—" if x is None or not np.isfinite(x) else "< .001" if x < 0.001 else cero(x, 3)


def pe(x):
    """Para dentro de una frase: «p = .034» o «p < .001»."""
    return f"p {p(x)}" if x < 0.001 else f"p = {p(x)}"


def ic(a, b, d=2, sin_cero=False):
    g = cero if sin_cero else f
    return f"[{g(a, d)}, {g(b, d)}]"


def tabla(titulo, columnas, filas, nota=""):
    S["tablas"].append({"titulo": titulo, "columnas": columnas, "filas": [[str(c) for c in x] for x in filas], "nota": nota})


def supuesto(que, dice, bien):
    S["supuestos"].append({"que": que, "dice": dice, "bien": bool(bien)})


def holm(ps):
    ps = np.asarray(ps, float)
    orden, m, r, tope = np.argsort(ps), len(ps), np.empty(len(ps)), 0.0
    for i, k in enumerate(orden):
        tope = max(tope, min(1.0, (m - i) * ps[k]))
        r[k] = tope
    return r


def forma(x, que):
    """Asimetría y curtosis: con muestras medianas y grandes dicen más que una prueba de normalidad."""
    x = np.asarray(x, float)
    if len(x) < 4 or np.ptp(x) == 0:
        supuesto(T(f"Forma de {que}", f"Shape of {que}"), T(f"con {len(x)} casos no se puede comprobar", f"cannot be checked with {len(x)} cases") if len(x) < 4 else T("todos los valores son iguales", "all the values are equal"), False)
        return
    a, k = stats.skew(x, bias=False), stats.kurtosis(x, bias=False)
    bien = abs(a) < 2 and abs(k) < 7
    supuesto(T(f"Forma de {que}", f"Shape of {que}"), T(f"asimetría {f(a)}, curtosis {f(k)}", f"skewness {f(a)}, kurtosis {f(k)}") + ("" if bien else T(": se aparta mucho de la normal", ": far from normal")), bien)


def pocos_casos(menor):
    if menor < 10:
        supuesto(T("Tamaño de los grupos", "Group size"), T(f"el menor tiene {menor} casos", f"the smallest has {menor} cases"), False)


def lee(texto):
    S["lectura"].append(texto)


def terminar():
    S["versiones"] = {"Python": platform.python_version(), "numpy": np.__version__, "scipy": scipy.__version__, "pandas": pd.__version__, "statsmodels": statsmodels.__version__}
    def limpio(x):
        if isinstance(x, dict):
            return {str(k): limpio(v) for k, v in x.items()}
        if isinstance(x, (list, tuple, np.ndarray)):
            return [limpio(v) for v in x]
        if isinstance(x, (np.floating, float)):
            return float(x) if np.isfinite(x) else None
        return int(x) if isinstance(x, np.integer) else bool(x) if isinstance(x, np.bool_) else x
    with open("salida.json", "w", encoding="utf-8") as a:
        json.dump(limpio(S), a, ensure_ascii=False)
    # lo mismo, para leerlo en la consola
    for t in S["tablas"]:
        print("\n" + t["titulo"])
        print(pd.DataFrame(t["filas"], columns=t["columnas"]).to_string(index=False))
    print("\n" + "\n".join(S["lectura"] + [S["apa"]]))
