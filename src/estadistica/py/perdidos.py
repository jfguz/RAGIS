# Los datos que faltan: cuántos, dónde, en qué combinaciones y en qué se distinguen quienes no contestaron.
vs = P["vars"]
d = leer(vs, completos=False)
N, k = len(d), len(vs)
hueco = d.isna().to_numpy()
faltan = hueco.sum(0)
nom = {v: nombre(v) for v in vs}
enteras = int((~hueco.any(1)).sum())
S["n"], S["fuera"] = N, 0
cien = lambda x, d_=1: f(100 * x, d_) + T(" %", "%")
tabla(T("Cuántos faltan", "How many are missing"), [T("Variable", "Variable"), T("Con dato", "With data"), T("Faltan", "Missing"), "%"], [[nom[v], N - int(q), int(q), f(100 * q / N, 1)] for v, q in zip(vs, faltan)],
      T(f"{N} filas; {enteras} ({cien(enteras / N, 0)}) lo tienen todo. Es lo que usan los análisis que piden filas completas.", f"{N} rows; {enteras} ({cien(enteras / N, 0)}) have everything. These are the ones used by analyses that need complete rows."))
S["graficos"].append({"tipo": "barras", "titulo": T("Porcentaje que falta en cada variable", "Percentage missing in each variable"), "nombres": [nom[v] for v in vs], "valores": [100 * q / N for q in faltan]})
clave = ["".join("1" if x else "0" for x in fila) for fila in hueco]
patrones = pd.Series(clave).value_counts(sort=False)
patrones = sorted(patrones.items(), key=lambda z: (-z[1], z[0]))
if len(patrones) > 1:
    tabla(T("En qué combinaciones", "In which combinations"), [T("Lo que falta", "What is missing"), T("Filas", "Rows"), "%"], [["; ".join(nom[v] for v, x in zip(vs, q) if x == "1") or T("(nada)", "(nothing)"), c, f(100 * c / N, 1)] for q, c in patrones[:15]],
          T(f"Las 15 más frecuentes, de {len(patrones)}.", f"The 15 most frequent, out of {len(patrones)}.") if len(patrones) > 15 else "")
S["crudo"] = {"faltan": faltan, "completas": enteras, "patrones": len(patrones)}
total = hueco.mean()
lee(T(f"Falta el {cien(total)} de los datos, repartido en {int(hueco.any(1).sum())} de las {N} filas.", f"{cien(total)} of the data are missing, spread over {int(hueco.any(1).sum())} of the {N} rows.") if faltan.any() else T("No falta ningún dato en estas variables.", "No data are missing in these variables."))


def em(Z):
    # Media y covarianza de máxima verosimilitud con huecos (algoritmo EM, normal multivariante). Z va tipificada.
    n, p_ = Z.shape
    grupos = {}
    for i, fila in enumerate(~np.isnan(Z)):
        grupos.setdefault(tuple(fila), []).append(i)
    mu, C = np.zeros(p_), np.eye(p_)
    for _ in range(20000):
        x, xx = np.zeros(p_), np.zeros((p_, p_))
        for esta, filas in grupos.items():
            o = np.array(esta)
            A = np.tile(mu, (len(filas), 1))
            A[:, o] = Z[np.ix_(filas, o)]
            if o.any() and not o.all():
                B = np.linalg.solve(C[np.ix_(o, o)], C[np.ix_(o, ~o)])
                A[:, ~o] = mu[~o] + (A[:, o] - mu[o]) @ B
                xx[np.ix_(~o, ~o)] += len(filas) * (C[np.ix_(~o, ~o)] - C[np.ix_(~o, o)] @ B)
            x += A.sum(0)
            xx += A.T @ A
        nueva, Cn = x / n, xx / n - np.outer(x / n, x / n)
        cambio = max(np.abs(nueva - mu).max(), np.abs(Cn - C).max())
        mu, C = nueva, Cn
        if cambio < 1e-11:
            return mu, C, grupos
    return None


# Little (1988): ¿tienen la misma media los que dejaron huecos distintos?
num = [v for v in vs if P["variables"][v]["tipo"] in ("numerica", "ordinal") and d[v].nunique() > 1]
little = T("no se calcula: hacen falta dos variables numéricas o más y algún hueco en ellas", "not computed: two or more numeric variables with some gap in them are needed")
pL = None
if len(num) > 1 and d[num].isna().any().any() and len({q for q in map(tuple, d[num].isna().to_numpy()) if not all(q)}) > 1:
    Z = d[num].dropna(how="all").to_numpy(float)
    Z = (Z - np.nanmean(Z, axis=0)) / np.nanstd(Z, axis=0, ddof=1)
    little = T("no se puede calcular: hay demasiados huecos para tantas variables, o dos dicen lo mismo", "it cannot be computed: too many gaps for this many variables, or two of them say the same")
    juntas = (~np.isnan(Z)).astype(int)
    if (juntas.T @ juntas).min() > len(num) and len(Z) > 2 * len(num):
        try:
            r = em(Z)
            if r and np.linalg.eigvalsh(r[1]).min() > 1e-7:
                mu, C, grupos = r
                ji, gl = 0.0, -len(num)
                for esta, filas in grupos.items():
                    o = np.array(esta)
                    e = Z[np.ix_(filas, o)].mean(0) - mu[o]
                    ji += len(filas) * float(e @ np.linalg.solve(C[np.ix_(o, o)], e))
                    gl += int(o.sum())
                pL = float(stats.chi2.sf(ji, gl))
                S["crudo"].update(little=ji, gl_little=gl, p_little=pL)
                little = f"χ²({gl}) = {f(ji)}, {pe(pL)}"
        except np.linalg.LinAlgError:
            pass
if faltan.any():
    supuesto(T("Que falten por puro azar (Little)", "Missing purely at random (Little)"), little + ("" if pL is None or pL >= 0.05 else T(": no faltan por puro azar", ": not missing purely at random")), pL is not None and pL >= 0.05)
    if pL is not None:
        chicos = sum(1 for g in grupos.values() if len(g) < 5)
        if chicos:
            supuesto(T("Combinaciones con pocos casos", "Combinations with few cases"), T(f"{chicos} de {len(grupos)} tienen menos de 5 filas: la p de Little es aproximada", f"{chicos} of {len(grupos)} have fewer than 5 rows: Little’s p is approximate"), chicos <= len(grupos) / 2)

# quienes dejaron un hueco frente a quienes no, en todo lo demás
comp = []
for j, v in enumerate(vs):
    if not 2 <= faltan[j] <= N - 2:
        continue
    for w in vs:
        if w == v:
            continue
        si, no = d.loc[hueco[:, j], w].dropna(), d.loc[~hueco[:, j], w].dropna()
        if len(si) < 2 or len(no) < 2:
            continue
        if P["variables"][w]["tipo"] in ("numerica", "ordinal"):
            a, b = si.to_numpy(float), no.to_numpy(float)
            va, vb = a.var(ddof=1), b.var(ddof=1)
            if va + vb == 0 or max(va, vb) < 1e-20 * max(1e-300, (np.abs(b).max() + np.abs(a).max()) ** 2):
                continue
            t = stats.ttest_ind(a, b, equal_var=False)
            junta = math.sqrt(((len(a) - 1) * va + (len(b) - 1) * vb) / (len(a) + len(b) - 2))
            D = decimales(junta)
            comp.append([v, w, len(si), f"M = {f(a.mean(), D)}", f"M = {f(b.mean(), D)}", f"t({f(t.df, 1)}) = {f(t.statistic)}", f"d = {f((a.mean() - b.mean()) / junta)}", float(t.pvalue)])
        else:
            q = pd.crosstab(np.repeat([1, 0], [len(si), len(no)]), pd.concat([si, no]).to_numpy())
            if q.shape[1] < 2:
                continue
            x2, px, g2, _ = stats.chi2_contingency(q, correction=False)
            modo = (q.loc[1] / q.loc[1].sum() - q.loc[0] / q.loc[0].sum()).abs().idxmax()
            comp.append([v, w, len(si), f"{valor(w, modo)}: {cien(q.loc[1, modo] / q.loc[1].sum(), 0)}", f"{valor(w, modo)}: {cien(q.loc[0, modo] / q.loc[0].sum(), 0)}", f"χ²({g2}) = {f(x2)}", f"V = {cero(math.sqrt(x2 / len(pd.concat([si, no]))))}", float(px)])
distintos = []
if comp:
    aj = holm([c[-1] for c in comp])
    orden = np.argsort([c[-1] for c in comp], kind="stable")
    distintos = [comp[i] for i in orden if aj[i] < 0.05]
    S["crudo"]["comparaciones"] = [[c[0], c[1], c[-1], h] for c, h in zip(comp, aj)]
    tabla(T("Quienes no contestaron, frente a los demás", "Those who did not answer, against the rest"), [T("Falta", "Missing"), T("Se compara", "Compared on"), T("Sin contestar: n", "No answer: n"), T("Sin contestar", "No answer"), T("Los demás", "The rest"), T("Prueba", "Test"), T("Tamaño", "Size"), "p", T("p de Holm", "Holm’s p")],
          [[nom[comp[i][0]], nom[comp[i][1]], *comp[i][2:7], p(comp[i][7]), p(aj[i])] for i in orden[:20]],
          (T(f"Las 20 con menor p, de {len(comp)}. ", f"The 20 with the smallest p, out of {len(comp)}. ") if len(comp) > 20 else "") + T("t de Welch o ji cuadrado. Usa la p de Holm: corrige por hacer tantas comparaciones. En las de categorías se enseña la que más cambia.", "Welch’s t or chi-square. Use Holm’s p: it corrects for so many comparisons. For categories, the one that changes most is shown."))
for c in distintos[:5]:
    lee(T(f"Quienes no contestaron «{nom[c[0]]}» son distintos en «{nom[c[1]]}» ({c[3]} frente a {c[4].split(': ')[-1].replace('M = ', '')}): al quitarlos, la muestra cambia.", f"Those who did not answer “{nom[c[0]]}” differ on “{nom[c[1]]}” ({c[3]} against {c[4].split(': ')[-1].replace('M = ', '')}): removing them changes the sample."))
if faltan.any():
    peor = int(np.argmax(faltan))
    if enteras / N < 0.95:
        lee(T(f"Con filas completas te quedas con {enteras} de {N}. Lo que más quita es «{nom[vs[peor]]}» ({cien(faltan[peor] / N)}): si no es imprescindible, déjala fuera del análisis.", f"With complete rows you keep {enteras} of {N}. What takes away most is “{nom[vs[peor]]}” ({cien(faltan[peor] / N)}): if it is not essential, leave it out of the analysis."))
    if pL is not None:
        lee(T("La prueba de Little descarta que falten por puro azar: quedarse con las filas completas puede torcer los resultados.", "Little’s test rules out that they are missing purely at random: keeping only complete rows may distort the results.") if pL < 0.05
            else T("La prueba de Little no encuentra señales de que falten por algo. No lo demuestra: con pocos huecos apenas puede verlo.", "Little’s test finds no sign that they are missing for a reason. It does not prove it: with few gaps it can hardly see it."))
    lee(T("Ninguna prueba puede saber si alguien calló justo por lo que habría contestado: eso lo dice cómo se recogieron los datos. RAGIS no rellena huecos; si faltan bastantes, valora la imputación múltiple (en R, el paquete «mice») y cuenta los resultados de las dos maneras.", "No test can tell whether someone kept silent precisely because of what they would have answered: that depends on how the data were collected. RAGIS does not fill in gaps; if many are missing, consider multiple imputation (in R, the “mice” package) and report the results both ways."))
S["apa"] = T(f"Faltaba el {cien(total)} de los datos; {enteras} de {N} casos ({cien(enteras / N, 0)}) estaban completos", f"{cien(total)} of the data were missing; {enteras} of {N} cases ({cien(enteras / N, 0)}) were complete") + (T(f". Prueba de Little: {little}", f". Little’s MCAR test: {little}") if pL is not None else "") + "."
