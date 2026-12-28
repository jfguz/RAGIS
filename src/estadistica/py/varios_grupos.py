y, g = P["dependiente"], P["grupo"]
d = leer([y, g])
cuantos = d[g].value_counts()
solos = [k for k in ordenados(d[g].unique()) if cuantos[k] < 2]
if solos:
    d = d[~d[g].isin(solos)]
    S["fuera"], S["n"] = S["fuera"] + len(solos), len(d)
    lee(T(f"No entran los grupos con un solo caso, que no se pueden comparar: {', '.join(valor(g, q) for q in solos)}.", f"Groups with a single case are left out, as they cannot be compared: {', '.join(valor(g, q) for q in solos)}."))
niveles = ordenados(d[g].unique())
xs = [d.loc[d[g] == k, y].to_numpy(float) for k in niveles]
k, n = len(xs), sum(map(len, xs))
if k < 3:
    raise SystemExit(T("Hacen falta 3 grupos o más con al menos 2 casos. Para dos, usa «Comparar dos grupos».", "3 or more groups with at least 2 cases are needed. For two, use “Compare two groups”."))
if any(x.var(ddof=1) == 0 for x in xs):
    raise SystemExit(T("Hay un grupo en el que todos los valores son iguales.", "One group has all its values equal."))
nom = [valor(g, q) for q in niveles]
D = decimales(*(x.std(ddof=1) for x in xs))
F = stats.f_oneway(*xs)
media = np.concatenate(xs).mean()
entre = sum(len(x) * (x.mean() - media) ** 2 for x in xs)
dentro = sum(((x - x.mean()) ** 2).sum() for x in xs)
eta, omega = entre / (entre + dentro), max(0.0, (entre - (k - 1) * dentro / (n - k)) / (entre + dentro + dentro / (n - k)))
# Welch (1951): no supone varianzas iguales
w = np.array([len(x) / x.var(ddof=1) for x in xs])
mw = sum(w * [x.mean() for x in xs]) / w.sum()
A = sum(w * (np.array([x.mean() for x in xs]) - mw) ** 2) / (k - 1)
lam = sum((1 - w / w.sum()) ** 2 / (np.array([len(x) for x in xs]) - 1))
Fw, gl2 = A / (1 + 2 * (k - 2) / (k**2 - 1) * lam), (k**2 - 1) / (3 * lam)
pw = stats.f.sf(Fw, k - 1, gl2)
omega_w = max(0.0, (k - 1) * (Fw - 1) / ((k - 1) * (Fw - 1) + n))  # con la F de Welch, no con la clásica
H = stats.kruskal(*xs)
eps = max(0.0, (H.statistic - k + 1) / (n - k))
tabla(T("Los grupos", "The groups"), [nombre(g), "n", "M", T("DE", "SD"), T("Mediana", "Median")], [[q, len(x), f(x.mean(), D), f(x.std(ddof=1), D), f(np.median(x), D)] for q, x in zip(nom, xs)])
tabla(T("Prueba global", "Overall test"), [T("Prueba", "Test"), T("Estadístico", "Statistic"), "p", T("Tamaño del efecto", "Effect size")], [
    [T("ANOVA de Welch", "Welch’s ANOVA"), f"F({k - 1}, {f(gl2, 1)}) = {f(Fw)}", p(pw), f"ω² = {cero(omega_w)}"],
    [T("ANOVA clásica", "Classic ANOVA"), f"F({k - 1}, {n - k}) = {f(F.statistic)}", p(F.pvalue), f"η² = {cero(eta)}, ω² = {cero(omega)}"],
    ["Kruskal-Wallis", f"H({k - 1}) = {f(H.statistic)}", p(H.pvalue), f"η²H = {cero(eps)}"]])
pares = []
for i in range(k):
    for j in range(i + 1, k):
        a, b = xs[i], xs[j]
        va, vb = a.var(ddof=1) / len(a), b.var(ddof=1) / len(b)
        gl = (va + vb) ** 2 / (va**2 / (len(a) - 1) + vb**2 / (len(b) - 1))
        dif, e = a.mean() - b.mean(), stats.t.ppf(0.975, gl) * math.sqrt(va + vb)
        s = math.sqrt(((len(a) - 1) * a.var(ddof=1) + (len(b) - 1) * b.var(ddof=1)) / (len(a) + len(b) - 2))
        pares.append([f"{nom[i]} − {nom[j]}", dif, dif - e, dif + e, 2 * stats.t.sf(abs(dif) / math.sqrt(va + vb), gl), dif / s * (1 - 3 / (4 * (len(a) + len(b)) - 9))])
aj = holm([q[4] for q in pares])
tabla(T("Comparaciones de dos en dos", "Pairwise comparisons"), [T("Par", "Pair"), T("Diferencia", "Difference"), T("IC 95 %", "95% CI"), "p", T("p de Holm", "Holm’s p"), "g"], [[q[0], f(q[1], D), ic(q[2], q[3], D), p(q[4]), p(h), f(q[5])] for q, h in zip(pares, aj)], T("t de Welch para cada par. Usa la p de Holm: corrige por hacer varias comparaciones. Los intervalos no están corregidos.", "Welch’s t for each pair. Use Holm’s p: it corrects for multiple comparisons. Intervals are not corrected."))
lev = stats.levene(*xs, center="median")
supuesto(T("Varianzas parecidas", "Similar variances"), T(f"Levene: {pe(lev.pvalue)}. No afecta a la ANOVA de Welch", f"Levene: {pe(lev.pvalue)}. It does not affect Welch’s ANOVA"), lev.pvalue > 0.05)
forma(np.concatenate([x - x.mean() for x in xs]), T("los residuos", "the residuals"))
pocos_casos(min(map(len, xs)))
S["crudo"] = {"F": F.statistic, "p": F.pvalue, "Fw": Fw, "gl2": gl2, "pw": pw, "H": H.statistic, "p_h": H.pvalue, "eta2": eta, "omega2": omega, "omega2_welch": omega_w}
mitad = [stats.t.ppf(0.975, len(x) - 1) * x.std(ddof=1) / math.sqrt(len(x)) for x in xs]
S["graficos"].append({"tipo": "intervalos", "titulo": nombre(y), "nombres": nom, "valores": [x.mean() for x in xs], "bajo": [x.mean() - e for x, e in zip(xs, mitad)], "alto": [x.mean() + e for x, e in zip(xs, mitad)]})
si = [q[0] for q, h in zip(pares, aj) if h < 0.05]
lee(T("Con estos datos se descarta que todas las medias sean iguales (al 5 %).", "These data rule out all means being equal (at 5%).") if pw < 0.05 else T("Con estos datos no se puede descartar que todas las medias sean iguales. No significa que lo sean.", "These data cannot rule out all means being equal. That does not mean they are."))
lee((T("Tras corregir, se distinguen estos pares: ", "After correction, these pairs differ: ") + "; ".join(si) + ".") if si else T("Tras corregir, ningún par se distingue por separado.", "After correction, no single pair differs."))
S["apa"] = f"{T('ANOVA de Welch', 'Welch’s ANOVA')}: F({k - 1}, {f(gl2, 1)}) = {f(Fw)}, {pe(pw)}, ω² = {cero(omega_w)}."
