a, b = P["vars"][:2]
d = leer([a, b])
t = pd.crosstab(d[a], d[b])
t = t.loc[ordenados(t.index), ordenados(t.columns)]
if min(t.shape) < 2:
    raise SystemExit(T("Cada variable necesita al menos dos valores distintos.", "Each variable needs at least two distinct values."))
o = t.to_numpy()
r = stats.chi2_contingency(o, correction=False)
n, m = o.sum(), min(o.shape) - 1
V = math.sqrt(r.statistic / (n * m))
filas = [[valor(a, i)] + [f"{x} ({f(100 * x / fila.sum(), 1)}{T(' %', '%')})" for x in fila] + [fila.sum()] for i, fila in zip(t.index, o)]
tabla(f"{nombre(a)} × {nombre(b)}", [nombre(a)] + [valor(b, c) for c in t.columns] + ["Total"], filas + [["Total"] + list(o.sum(0)) + [n]], T("Entre paréntesis, porcentaje de la fila.", "Row percentages in parentheses."))
pocas = (r.expected_freq < 5).mean()
escasa = pocas > 0.2 or r.expected_freq.min() < 1  # Cochran: así la ji cuadrado no es de fiar
que, pv = f"χ²({r.dof}, N = {n}) = {f(r.statistic)}", r.pvalue
nota = ""
prueba = [[T("Ji cuadrado", "Chi-square"), f"χ²({r.dof}) = {f(r.statistic)}", p(r.pvalue), f"V = {cero(V)}"]]
S["crudo"] = {"chi2": r.statistic, "gl": r.dof, "p": r.pvalue, "V": V}
if o.shape == (2, 2):
    fi = stats.fisher_exact(o)
    vacia = (o == 0).any()
    q = o + (0.5 if vacia else 0)
    lor, ee = math.log(q[0, 0] * q[1, 1] / (q[0, 1] * q[1, 0])), math.sqrt((1 / q).sum())
    prueba.append([T("Exacta de Fisher", "Fisher’s exact"), f"OR = {f(math.exp(lor))} {ic(math.exp(lor - 1.96 * ee), math.exp(lor + 1.96 * ee))}", p(fi.pvalue), "—"])
    S["crudo"].update({"p_fisher": fi.pvalue, "OR": math.exp(lor)})
    nota = (T("Para la OR se sumó 0.5 a cada casilla, porque hay una vacía. ", "For the OR, 0.5 was added to each cell because one is empty. ") if vacia else "") + T("El intervalo de la OR es aproximado (Woolf): con pocos casos puede no coincidir con la prueba exacta.", "The interval of the OR is approximate (Woolf): with few cases it may disagree with the exact test.")
    if escasa:
        que, pv = T(f"Prueba exacta de Fisher (N = {n})", f"Fisher’s exact test (N = {n})"), fi.pvalue
elif escasa:
    # tablas al azar con los mismos totales; la semilla es fija
    B = 9999
    sim = stats.random_table(o.sum(1), o.sum(0), seed=20260101).rvs(size=B)
    x2 = ((sim - r.expected_freq) ** 2 / r.expected_freq).sum(axis=(1, 2))
    pv = (1 + (x2 >= r.statistic * (1 - 1e-9)).sum()) / (B + 1)
    prueba.append([T("Ji cuadrado, por simulación", "Chi-square, by simulation"), f"χ² = {f(r.statistic)}", p(pv), "—"])
    S["crudo"]["p_simulada"] = pv
    nota = T(f"La simulación compara con {B} tablas al azar con los mismos totales (semilla fija): vale aunque haya casillas con pocos casos.", f"The simulation compares with {B} random tables with the same totals (fixed seed): valid even when cells have few cases.")
    que = T(f"χ² = {f(r.statistic)} (N = {n}), por simulación", f"χ² = {f(r.statistic)} (N = {n}), by simulation")
tabla(T("Prueba", "Test"), [T("Prueba", "Test"), T("Estadístico", "Statistic"), "p", T("Tamaño del efecto", "Effect size")], prueba, nota)
res = (o - r.expected_freq) / np.sqrt(r.expected_freq * (1 - o.sum(1, keepdims=True) / n) * (1 - o.sum(0, keepdims=True) / n))
tabla(T("Residuos ajustados", "Adjusted residuals"), [nombre(a)] + [valor(b, c) for c in t.columns], [[valor(a, i)] + [f(x) for x in fila] for i, fila in zip(t.index, res)], T("Por encima de 2 o por debajo de −2, esa casilla se aparta de lo esperado.", "Above 2 or below −2, that cell departs from what is expected."))
supuesto(T("Casos esperados por casilla", "Expected cases per cell"), T(f"el {f(100 * pocas, 0)} % de las casillas espera menos de 5", f"{f(100 * pocas, 0)}% of cells expect fewer than 5") + ("" if r.expected_freq.min() >= 1 else T(" y alguna, menos de 1", " and one or more, fewer than 1")), not escasa)
if escasa:
    cual = T("la prueba exacta de Fisher", "Fisher’s exact test") if o.shape == (2, 2) else T("la simulación", "the simulation")
    lee(T(f"Hay casillas con pocos casos y la ji cuadrado no es de fiar: aquí se usa {cual}.", f"Some cells have few cases and chi-square is not reliable: {cual} is used here."))
lee(T("Con estos datos se descarta que las dos variables sean independientes (al 5 %).", "These data rule out the two variables being independent (at 5%).") if pv < 0.05 else T("Con estos datos no se puede descartar que las dos variables sean independientes. No significa que lo sean.", "These data cannot rule out the two variables being independent. That does not mean they are."))
if not escasa and o.shape == (2, 2) and (r.pvalue < 0.05) != (fi.pvalue < 0.05):
    lee(T("La ji cuadrado y la prueba exacta no coinciden: el resultado está en el límite. Informa de las dos.", "Chi-square and the exact test disagree: the result is borderline. Report both."))
if pv < 0.05:
    lee(T("Es una asociación: no dice que una variable cause la otra.", "This is an association: it does not say that one variable causes the other."))
S["apa"] = f"{que}, {pe(pv)}, V = {cero(V)}."
