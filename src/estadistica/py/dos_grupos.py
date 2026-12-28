y, g = P["dependiente"], P["grupo"]
d = leer([y, g])
niveles = ordenados(d[g].unique())
if len(niveles) != 2:
    raise SystemExit(T(f"«{nombre(g)}» tiene {len(niveles)} grupos y aquí hacen falta 2.", f"“{nombre(g)}” has {len(niveles)} groups; 2 are needed here."))
a, b = (d.loc[d[g] == k, y].to_numpy(float) for k in niveles)
if min(len(a), len(b)) < 2:
    raise SystemExit(T("Cada grupo necesita al menos 2 casos.", "Each group needs at least 2 cases."))
A, B = valor(g, niveles[0]), valor(g, niveles[1])
if not np.ptp(a) and not np.ptp(b):
    raise SystemExit(T("Todos los valores son iguales: no hay nada que comparar.", "All the values are equal: there is nothing to compare.") if a[0] == b[0] else
                     T(f"Dentro de cada grupo todos los valores son iguales ({A}: {a[0]:g}; {B}: {b[0]:g}): sin variación no hay prueba que hacer. Revisa los datos.", f"Within each group all the values are equal ({A}: {a[0]:g}; {B}: {b[0]:g}): without variation there is no test to run. Check the data."))
r = stats.ttest_ind(a, b, equal_var=False)
va, vb = a.var(ddof=1) / len(a), b.var(ddof=1) / len(b)
gl = (va + vb) ** 2 / (va**2 / (len(a) - 1) + vb**2 / (len(b) - 1))
dif, e = a.mean() - b.mean(), stats.t.ppf(0.975, gl) * math.sqrt(va + vb)
n = len(a) + len(b)
junta = math.sqrt(((len(a) - 1) * a.var(ddof=1) + (len(b) - 1) * b.var(ddof=1)) / (n - 2))
ef = len(a) * len(b) / n
hg, g1, g2 = hedges(dif / junta * math.sqrt(ef), n - 2, ef)
D = decimales(junta)
u = stats.mannwhitneyu(a, b, alternative="two-sided")
rb = 2 * u.statistic / (len(a) * len(b)) - 1
tabla(T("Los dos grupos", "The two groups"), [nombre(g), "n", "M", T("DE", "SD"), T("Mediana", "Median")], [[k, len(x), f(x.mean(), D), f(x.std(ddof=1), D), f(np.median(x), D)] for k, x in ((A, a), (B, b))])
tabla(T("Comparación", "Comparison"), [T("Prueba", "Test"), T("Estadístico", "Statistic"), "p", T("Tamaño del efecto", "Effect size"), T("IC 95 %", "95% CI")], [
    [T("t de Welch", "Welch’s t"), f"t({f(gl, 1)}) = {f(r.statistic)}", p(r.pvalue), f"g = {f(hg)}", ic(g1, g2)],
    ["Mann-Whitney", f"U = {f(u.statistic, 1)}", p(u.pvalue), T(f"r biserial = {cero(rb)}", f"rank-biserial r = {cero(rb)}"), "—"]],
    T("La t de Welch no supone que las varianzas sean iguales. g es la d de Cohen corregida para muestras pequeñas, con su intervalo exacto (t no central).", "Welch’s t does not assume equal variances. g is Cohen’s d corrected for small samples, with its exact interval (noncentral t)."))
forma(a, f"{nombre(y)} ({A})")
forma(b, f"{nombre(y)} ({B})")
pocos_casos(min(len(a), len(b)))
lev = stats.levene(a, b, center="median")
supuesto(T("Varianzas parecidas", "Similar variances"), T(f"Levene: {pe(lev.pvalue)}. No afecta a la t de Welch", f"Levene: {pe(lev.pvalue)}. It does not affect Welch’s t"), lev.pvalue > 0.05)
S["graficos"].append({"tipo": "intervalos", "titulo": nombre(y), "nombres": [A, B], "valores": [a.mean(), b.mean()], "bajo": [x.mean() - stats.t.ppf(0.975, len(x) - 1) * x.std(ddof=1) / math.sqrt(len(x)) for x in (a, b)], "alto": [x.mean() + stats.t.ppf(0.975, len(x) - 1) * x.std(ddof=1) / math.sqrt(len(x)) for x in (a, b)]})
S["crudo"] = {"t": r.statistic, "gl": gl, "p": r.pvalue, "g": hg, "U": u.statistic, "p_u": u.pvalue, "bajo": dif - e, "alto": dif + e, "g_bajo": g1, "g_alto": g2}
alta, baja = (A, B) if dif > 0 else (B, A)
li, ls = (dif - e, dif + e) if dif > 0 else (-dif - e, -dif + e)
if abs(dif) < 1e-9 * junta:
    lee(T(f"Los dos grupos tienen la misma media ({f(a.mean(), D)}); el intervalo del 95 % de la diferencia va de {f(li, D)} a {f(ls, D)}.", f"Both groups have the same mean ({f(a.mean(), D)}); the 95% interval of the difference goes from {f(li, D)} to {f(ls, D)}."))
else:
    lee(T(f"«{alta}» tiene una media {f(abs(dif), D)} puntos mayor que «{baja}», con un intervalo del 95 % entre {f(li, D)} y {f(ls, D)}.", f"“{alta}” has a mean {f(abs(dif), D)} points higher than “{baja}”, with a 95% interval from {f(li, D)} to {f(ls, D)}."))
lee(T("Con estos datos se descarta que las medias sean iguales (al 5 %).", "These data rule out equal means (at 5%).") if r.pvalue < 0.05 else T("Con estos datos no se puede descartar que las medias sean iguales. No significa que lo sean.", "These data cannot rule out equal means. That does not mean they are equal."))
if (r.pvalue < 0.05) != (u.pvalue < 0.05):
    lee(T("Las dos pruebas no coinciden: mira la forma de los datos y si hay valores extremos antes de decidir.", "The two tests disagree: check the shape of the data and any extreme values before deciding."))
S["apa"] = f"{A} (M = {f(a.mean(), D)}, {T('DE', 'SD')} = {f(a.std(ddof=1), D)}), {B} (M = {f(b.mean(), D)}, {T('DE', 'SD')} = {f(b.std(ddof=1), D)}): t({f(gl, 1)}) = {f(r.statistic)}, {pe(r.pvalue)}, g = {f(hg)}, {T('IC 95 %', '95% CI')} {ic(g1, g2)}."
