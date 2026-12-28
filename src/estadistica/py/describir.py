vs = P["vars"]
d = leer(vs, completos=False)
num = [v for v in vs if P["variables"][v]["tipo"] in ("numerica", "ordinal")]
cat = [v for v in vs if v not in num]
if num:
    filas = []
    for v in num:
        x = d[v].dropna().to_numpy(float)
        if not len(x):
            filas.append([nombre(v), 0, len(d)] + ["—"] * 8)
            continue
        m, s = x.mean(), x.std(ddof=1) if len(x) > 1 else float("nan")
        e = stats.t.ppf(0.975, len(x) - 1) * s / math.sqrt(len(x)) if len(x) > 1 else float("nan")
        q, D = np.percentile(x, [25, 50, 75]), decimales(s)
        filas.append([nombre(v), len(x), len(d) - len(x), *(f(z, D) for z in (m, s)), ic(m - e, m + e, D), f(q[1], D), ic(q[0], q[2], D), f(x.min(), D), f(x.max(), D), f(stats.skew(x, bias=False)) if len(x) > 2 and np.ptp(x) else "—"])
        S["crudo"][v] = {"n": len(x), "media": m, "de": s}
        if P["variables"][v]["tipo"] == "numerica" and len(np.unique(x)) > 8:
            c, b = np.histogram(x, bins=min(30, max(6, int(np.ceil(np.log2(len(x)) + 1)))))
            S["graficos"].append({"tipo": "histograma", "titulo": nombre(v), "cuentas": c, "bordes": b})
        elif len(np.unique(x)) <= 12:
            c = d[v].value_counts().sort_index()
            S["graficos"].append({"tipo": "barras", "titulo": nombre(v), "nombres": [valor(v, k) for k in c.index], "valores": c.values})
    tabla(T("Variables numéricas", "Numeric variables"), [T("Variable", "Variable"), "n", T("Perdidos", "Missing"), "M", T("DE", "SD"), T("IC 95 % de la media", "95% CI of the mean"), T("Mediana", "Median"), T("Cuartiles 1 y 3", "Quartiles 1 and 3"), T("Mín.", "Min."), T("Máx.", "Max."), T("Asimetría", "Skewness")], filas)
for v in cat:
    c = d[v].value_counts()
    tabla(nombre(v), [T("Valor", "Value"), "n", "%", T("% válido", "Valid %")], [[valor(v, k), n, f(100 * n / len(d), 1), f(100 * n / c.sum(), 1)] for k, n in c.items()] + ([[T("Perdidos", "Missing"), len(d) - c.sum(), f(100 * (1 - c.sum() / len(d)), 1), "—"]] if c.sum() < len(d) else []))
    S["graficos"].append({"tipo": "barras", "titulo": nombre(v), "nombres": [valor(v, k) for k in c.index[:15]], "valores": c.values[:15]})
S["n"], S["fuera"] = len(d), 0
falta = 1 - d.notna().to_numpy().mean()
if falta == 0:
    lee(T(f"Hay {len(d)} casos y no falta ningún dato de estas variables.", f"There are {len(d)} cases, and no data are missing in these variables."))
else:
    cuanto = f(100 * falta, 1) if falta >= 0.001 else T("menos del 0.1", "less than 0.1")
    lee(T(f"Hay {len(d)} casos y falta {'' if falta < 0.001 else 'el '}{cuanto} % de los datos de estas variables.", f"There are {len(d)} cases, and {cuanto}% of the data in these variables are missing."))
if falta > 0.05:
    lee(T("Falta más del 5 %: conviene explicar por qué y cómo se trata.", "More than 5% are missing: explain why and how it is handled."))
