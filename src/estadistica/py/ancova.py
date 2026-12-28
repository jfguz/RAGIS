# ANCOVA: comparar grupos después de algo descontando lo que ya había antes.
y, x, g = P["dependiente"], P["antes"], P["grupo"]
robusto = P["opciones"].get("errores", "hc3") == "hc3"
d = leer([y, x, g])
cuantos = d[g].value_counts()
solos = [k for k in ordenados(d[g].unique()) if cuantos[k] < 2]
if solos:
    d = d[~d[g].isin(solos)]
    S["fuera"], S["n"] = S["fuera"] + len(solos), len(d)
    lee(T(f"No entran los grupos con un solo caso, que no se pueden comparar: {', '.join(valor(g, q) for q in solos)}.", f"Groups with a single case are left out, as they cannot be compared: {', '.join(valor(g, q) for q in solos)}."))
niveles = ordenados(d[g].unique())
k, n = len(niveles), len(d)
if k < 2:
    raise SystemExit(T("Hacen falta 2 grupos o más con al menos 2 casos.", "2 or more groups with at least 2 cases are needed."))
Y, X = d[y].to_numpy(float), d[x].to_numpy(float)
for v, z in ((y, Y), (x, X)):
    if not np.ptp(z):
        raise SystemExit(T(f"«{nombre(v)}» vale lo mismo en todos los casos.", f"“{nombre(v)}” has the same value in every case."))
gl = n - k - 1
if gl < 2:
    raise SystemExit(T("Hay muy pocos casos para tantos grupos.", "Too few cases for this many groups."))
Xc = X - X.mean()
G = np.column_stack([(d[g] == q).to_numpy(float) for q in niveles])
A = np.column_stack([G, Xc / Xc.std(ddof=1)])  # una columna por grupo: su coeficiente es la media ajustada
if np.linalg.matrix_rank(A) < k + 1:
    raise SystemExit(T(f"«{nombre(x)}» vale lo mismo dentro de cada grupo: no se puede separar lo de antes de lo del grupo.", f"“{nombre(x)}” has the same value within each group: what was there before cannot be told apart from the group."))
base = sm.OLS(Y, A).fit()
if base.ssr <= 1e-12 * ((Y - Y.mean()) ** 2).sum():
    raise SystemExit(T(f"«{nombre(y)}» se calcula exactamente a partir de «{nombre(x)}» y el grupo: no hay nada que probar.", f"“{nombre(y)}” is computed exactly from “{nombre(x)}” and the group: there is nothing to test."))


def covar(m):
    return np.asarray(m.get_robustcov_results("HC3").cov_params()) if robusto else np.asarray(m.cov_params())


def wald(b, V, L, gl):
    # F de que todas las combinaciones de L valgan cero
    v = L @ b
    F = float(v @ np.linalg.solve(L @ V @ L.T, v) / len(L))
    return F, float(stats.f.sf(F, len(L), gl))


b, V = np.asarray(base.params), covar(base)
Lg = np.column_stack([-np.ones(k - 1), np.eye(k - 1), np.zeros(k - 1)])
Fg, pg = wald(b, V, Lg, gl)
Fx, px = wald(b, V, np.eye(k + 1)[[k]], gl)
sin_g, sin_x = sm.OLS(Y, sm.add_constant(Xc / Xc.std(ddof=1))).fit().ssr, sm.OLS(Y, G).fit().ssr
eta_g, eta_x = (sin_g - base.ssr) / sin_g, (sin_x - base.ssr) / sin_x
tc = stats.t.ppf(0.975, gl)
aj_ = [(b[i], math.sqrt(V[i, i])) for i in range(k)]
nom = [valor(g, q) for q in niveles]
ys, xs = [Y[G[:, i] == 1] for i in range(k)], [X[G[:, i] == 1] for i in range(k)]
D = decimales(*(z.std(ddof=1) for z in ys))
Dx = decimales(*(z.std(ddof=1) for z in xs))
junta = math.sqrt(sum((len(z) - 1) * z.var(ddof=1) for z in ys) / (n - k))
errores = T("Errores típicos robustos (HC3).", "Robust standard errors (HC3).") if robusto else T("Errores típicos clásicos.", "Classic standard errors.")
tabla(T("Los grupos", "The groups"), [nombre(g), "n", f"{nombre(x)}: M", T("DE", "SD"), f"{nombre(y)}: M", T("DE", "SD"), T("Media ajustada", "Adjusted mean"), T("ET", "SE"), T("IC 95 %", "95% CI")],
      [[nom[i], len(ys[i]), f(xs[i].mean(), Dx), f(xs[i].std(ddof=1), Dx), f(ys[i].mean(), D), f(ys[i].std(ddof=1), D), f(m, D), f(s, D), ic(m - tc * s, m + tc * s, D)] for i, (m, s) in enumerate(aj_)],
      T(f"La media ajustada es la que tendría cada grupo en «{nombre(y)}» si todos hubieran empezado con {f(X.mean(), Dx)} en «{nombre(x)}».", f"The adjusted mean is the one each group would have in “{nombre(y)}” if all had started with {f(X.mean(), Dx)} in “{nombre(x)}”.") + " " + errores)
tabla("ANCOVA", [T("Fuente", "Source"), T("Estadístico", "Statistic"), "p", "η²p"], [
    [nombre(g), f"F({k - 1}, {gl}) = {f(Fg)}", p(pg), cero(eta_g)], [nombre(x), f"F(1, {gl}) = {f(Fx)}", p(px), cero(eta_x)]], T("F robusta (HC3), como los errores típicos. η²p sale de las sumas de cuadrados de siempre.", "Robust F (HC3), like the standard errors. η²p comes from the usual sums of squares.") if robusto else "")
pares = []
for i in range(k):
    for j in range(i + 1, k):
        L = np.zeros(k + 1)
        L[i], L[j] = -1, 1
        dif, s = float(L @ b), math.sqrt(float(L @ V @ L))
        pares.append([f"{nom[j]} − {nom[i]}", dif, dif - tc * s, dif + tc * s, 2 * float(stats.t.sf(abs(dif / s), gl)), dif / junta])
hs = holm([z[4] for z in pares])
tabla(T("Diferencias ajustadas", "Adjusted differences"), [T("Par", "Pair"), T("Diferencia", "Difference"), T("IC 95 %", "95% CI"), "p"] + ([T("p de Holm", "Holm’s p")] if k > 2 else []) + ["d"], [[z[0], f(z[1], D), ic(z[2], z[3], D), p(z[4])] + ([p(h)] if k > 2 else []) + [f(z[5])] for z, h in zip(pares, hs)],
      (T("Usa la p de Holm: corrige por hacer varias comparaciones. Los intervalos no están corregidos. ", "Use Holm’s p: it corrects for multiple comparisons. Intervals are not corrected. ") if k > 2 else "") + T(f"d es la diferencia ajustada entre la desviación típica conjunta de «{nombre(y)}».", f"d is the adjusted difference divided by the pooled standard deviation of “{nombre(y)}”."))
S["crudo"] = {"F": Fg, "p": pg, "gl": gl, "eta2p": eta_g, "F_antes": Fx, "p_antes": px, "eta2p_antes": eta_x, "ajustadas": [z[0] for z in aj_], "et_ajustadas": [z[1] for z in aj_], "pares": [z[1:] + [h] for z, h in zip(pares, hs)]}

# que lo de antes pese igual en todos los grupos
if all(np.ptp(z) and len(z) > 2 for z in xs) and n - 2 * k >= 2:
    todo = sm.OLS(Y, np.column_stack([G, G * (Xc / Xc.std(ddof=1))[:, None]])).fit()
    Lp = np.column_stack([np.zeros((k - 1, k)), -np.ones(k - 1), np.eye(k - 1)])
    Fp, pp = wald(np.asarray(todo.params), covar(todo), Lp, n - 2 * k)
    S["crudo"].update(F_pendientes=Fp, p_pendientes=pp)
    supuesto(T("Lo de antes pesa igual en todos los grupos", "The earlier measure weighs the same in every group"), T(f"pendientes distintas: F({k - 1}, {n - 2 * k}) = {f(Fp)}, {pe(pp)}", f"different slopes: F({k - 1}, {n - 2 * k}) = {f(Fp)}, {pe(pp)}"), pp >= 0.05)
else:
    pp = 1.0
    supuesto(T("Lo de antes pesa igual en todos los grupos", "The earlier measure weighs the same in every group"), T("con tan pocos casos en algún grupo no se puede comprobar", "cannot be checked with so few cases in some group"), False)
bp = sm.stats.diagnostic.het_breuschpagan(base.resid, sm.add_constant(A[:, 1:]))
supuesto(T("Dispersión constante", "Constant spread"), f"Breusch-Pagan: {pe(bp[1])}" + (T(". Los errores robustos lo resuelven", ". Robust errors handle it") if robusto and bp[1] < 0.05 else ""), bp[1] >= 0.05 or robusto)
forma(base.resid, T("los residuos", "the residuals"))
pocos_casos(min(map(len, ys)))
# cuánto se llevaban ya los grupos al empezar
sx = math.sqrt(sum((len(z) - 1) * z.var(ddof=1) for z in xs) / (n - k))
lleva = (max(z.mean() for z in xs) - min(z.mean() for z in xs)) / sx
S["crudo"]["antes_d"] = lleva
supuesto(T("Cómo empezaron los grupos", "How the groups started"), T(f"la mayor diferencia en «{nombre(x)}» es de {f(lleva)} desviaciones típicas", f"the largest difference in “{nombre(x)}” is {f(lleva)} standard deviations"), lleva < 0.5)
S["graficos"].append({"tipo": "intervalos", "titulo": T(f"Medias ajustadas de «{nombre(y)}»", f"Adjusted means of “{nombre(y)}”"), "nombres": nom, "valores": [z[0] for z in aj_], "bajo": [m - tc * s for m, s in aj_], "alto": [m + tc * s for m, s in aj_]})
lee(T(f"Descontando «{nombre(x)}», con estos datos se descarta que los grupos tengan la misma media en «{nombre(y)}» (al 5 %).", f"Adjusting for “{nombre(x)}”, these data rule out the groups having the same mean in “{nombre(y)}” (at 5%).") if pg < 0.05
    else T(f"Descontando «{nombre(x)}», con estos datos no se puede descartar que los grupos tengan la misma media en «{nombre(y)}». No significa que la tengan.", f"Adjusting for “{nombre(x)}”, these data cannot rule out the groups having the same mean in “{nombre(y)}”. That does not mean they do."))
if k == 2:
    lee(T(f"«{nom[1]}» queda {f(abs(pares[0][1]), D)} puntos por {'encima' if pares[0][1] > 0 else 'debajo'} de «{nom[0]}» habiendo empezado igual.", f"“{nom[1]}” ends {f(abs(pares[0][1]), D)} points {'above' if pares[0][1] > 0 else 'below'} “{nom[0]}” having started the same."))
else:
    si = [z[0] for z, h in zip(pares, hs) if h < 0.05]
    lee((T("Tras corregir, se distinguen estos pares: ", "After correction, these pairs differ: ") + "; ".join(si) + ".") if si else T("Tras corregir, ningún par se distingue por separado.", "After correction, no single pair differs."))
if pp < 0.05:
    lee(T(f"La diferencia entre grupos depende de cómo empezó cada persona, así que una sola media ajustada la resume mal. Haz «Moderación» con «{nombre(y)}», «{nombre(g)}» y «{nombre(x)}».", f"The difference between groups depends on how each person started, so a single adjusted mean summarises it poorly. Run “Moderation” with “{nombre(y)}”, “{nombre(g)}”, and “{nombre(x)}”."))
lee(T("Si los grupos no se formaron por sorteo, descontar lo de antes no los hace comparables: puede haber otras diferencias entre ellos.", "If the groups were not formed at random, adjusting for the earlier measure does not make them comparable: there may be other differences between them."))
S["apa"] = f"F({k - 1}, {gl}) = {f(Fg)}, {pe(pg)}, η²p = {cero(eta_g)}{T(', con errores robustos (HC3)', ', with robust (HC3) errors') if robusto else ''}" + (f"; {pares[0][0]} = {f(pares[0][1], D)}, {T('IC 95 %', '95% CI')} {ic(pares[0][2], pares[0][3], D)}." if k == 2 else ".")
