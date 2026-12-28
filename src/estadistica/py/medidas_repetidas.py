# Las mismas personas en tres momentos o más: F con la corrección de Greenhouse-Geisser, Friedman y los pares.
vs = P["vars"]
d = leer(vs)
Z = d.to_numpy(float)
n, k = Z.shape
q = k - 1
fuera = S["fuera"]
M, gran, persona = Z.mean(0), Z.mean(), Z.mean(1)
R = Z - M - persona[:, None] + gran
if np.abs(R).max() <= 1e-10 * np.abs(Z).max():
    raise SystemExit(T("Todas las personas cambian lo mismo: sin variación en los cambios no hay nada que probar.", "Everybody changes by the same amount: with no variation in the changes there is nothing to test."))
sct, scp, sce = n * ((M - gran) ** 2).sum(), k * ((persona - gran) ** 2).sum(), (R**2).sum()
gl1, gl2 = q, q * (n - 1)
F = (sct / gl1) / (sce / gl2)
eta_p, eta_g = sct / (sct + sce), sct / (sct + scp + sce)
# esfericidad: que los cambios entre momentos varíen todos por igual. Se mira en contrastes ortonormales (Helmert)
H = np.array([[1.0] * i + [-i] + [0.0] * (k - i - 1) for i in range(1, k)])
H /= np.linalg.norm(H, axis=1)[:, None]
C = H @ np.cov(Z, rowvar=False) @ H.T
gg = np.trace(C) ** 2 / (q * (C * C).sum())
hf = min(1.0, (n * q * gg - 2) / (q * (n - 1 - q * gg))) if n - 1 > q * gg else 1.0
p0, pg, ph = (float(stats.f.sf(F, gl1 * e, gl2 * e)) for e in (1.0, gg, hf))
W = pW = float("nan")
if n > k and np.linalg.matrix_rank(C) == q:
    W = np.linalg.det(C) / (np.trace(C) / q) ** q
    rho, gw = 1 - (2 * q * q + q + 2) / (6 * q * (n - 1)), q * (q + 1) / 2 - 1
    ji = -(n - 1) * rho * math.log(W)
    w2 = (q + 2) * (q - 1) * (q - 2) * (2 * q**3 + 6 * q * q + 3 * q + 2) / (288 * ((n - 1) * q * rho) ** 2)
    pW = float(stats.chi2.sf(ji, gw) + w2 * (stats.chi2.sf(ji, gw + 4) - stats.chi2.sf(ji, gw)))
fr = stats.friedmanchisquare(*Z.T)
kendall = fr.statistic / (n * q)
t_ = stats.t.ppf(0.975, n - 1)
D = decimales(*Z.std(axis=0, ddof=1))
nom = [nombre(v) for v in vs]
tabla(T("Las medidas", "The measures"), [T("Medida", "Measure"), "n", "M", T("DE", "SD"), T("Mediana", "Median"), T("IC 95 % de la media", "95% CI of the mean")], [[nom[i], n, f(M[i], D), f(Z[:, i].std(ddof=1), D), f(np.median(Z[:, i]), D), ic(M[i] - t_ * Z[:, i].std(ddof=1) / math.sqrt(n), M[i] + t_ * Z[:, i].std(ddof=1) / math.sqrt(n), D)] for i in range(k)],
      T("Solo quienes tienen todas las medidas.", "Only those who have all the measures."))
g1 = lambda x: f(x, 0) if abs(x - round(x)) < 1e-9 else f(x)
tabla(T("Prueba global", "Overall test"), [T("Prueba", "Test"), T("Estadístico", "Statistic"), "p", T("Tamaño del efecto", "Effect size")], [
    [f"Greenhouse-Geisser (ε = {cero(gg)})", f"F({g1(gl1 * gg)}, {g1(gl2 * gg)}) = {f(F)}", p(pg), f"η²p = {cero(eta_p)}, η²G = {cero(eta_g)}"],
    [f"Huynh-Feldt (ε = {cero(hf)})", f"F({g1(gl1 * hf)}, {g1(gl2 * hf)}) = {f(F)}", p(ph), "—"],
    [T("Sin corregir", "Uncorrected"), f"F({gl1}, {gl2}) = {f(F)}", p(p0), "—"],
    ["Friedman", f"χ²({q}) = {f(fr.statistic)}", p(fr.pvalue), T("W de Kendall", "Kendall’s W") + f" = {cero(kendall)}"]],
    T("Usa la de Greenhouse-Geisser. Friedman compara órdenes, no medias: es la que vale con datos ordinales o muy asimétricos. η²p solo cuenta la variación dentro de las personas; η²G cuenta también la que hay entre ellas, y es la que se puede comparar con estudios de grupos distintos.", "Use the Greenhouse-Geisser one. Friedman compares ranks, not means: it is the one for ordinal or very skewed data. η²p only counts the variation within people; η²G also counts the variation between them, and it is the one that can be compared with studies of different groups."))
pares = []
for i in range(k):
    for j in range(i + 1, k):
        tope = np.abs(Z[:, [i, j]]).max() or 1.0
        dif = np.round((Z[:, j] - Z[:, i]) / tope, 12)  # sin el ruido de la coma flotante, como en «antes y después»
        todos_igual, dif = not np.ptp(dif), dif * tope
        s = dif.std(ddof=1) / math.sqrt(n)
        if todos_igual:
            pares.append([f"{nom[j]} − {nom[i]}", dif.mean(), dif.mean(), dif.mean(), float("nan"), float("nan"), 1.0 if dif.mean() == 0 else 0.0])
            continue
        t = dif.mean() / s
        pares.append([f"{nom[j]} − {nom[i]}", dif.mean(), dif.mean() - t_ * s, dif.mean() + t_ * s, t, hedges(t, n - 1, n)[0], 2 * float(stats.t.sf(abs(t), n - 1))])
aj = holm([x[6] for x in pares])
tabla(T("Comparaciones de dos en dos", "Pairwise comparisons"), [T("Par", "Pair"), T("Diferencia media", "Mean difference"), T("IC 95 %", "95% CI"), "t", "p", T("p de Holm", "Holm’s p"), "gz"], [[x[0], f(x[1], D), ic(x[2], x[3], D), f"t({n - 1}) = {f(x[4])}" if np.isfinite(x[4]) else "—", p(x[6]), p(h), f(x[5])] for x, h in zip(pares, aj)],
      T("t de muestras relacionadas para cada par: la medida posterior menos la anterior. Usa la p de Holm: corrige por hacer varias comparaciones. Los intervalos no están corregidos.", "Paired t for each pair: the later measure minus the earlier one. Use Holm’s p: it corrects for multiple comparisons. Intervals are not corrected."))
S["crudo"] = {"F": F, "p": p0, "gg": gg, "hf": hf, "p_gg": pg, "p_hf": ph, "eta2p": eta_p, "eta2g": eta_g, "mauchly": W, "p_mauchly": pW, "friedman": fr.statistic, "p_friedman": fr.pvalue, "kendall": kendall, "pares": [x[1:] + [h] for x, h in zip(pares, aj)]}
if np.isfinite(W):
    supuesto(T("Esfericidad", "Sphericity"), T(f"Mauchly: W = {cero(W)}, {pe(pW)}. ", f"Mauchly: W = {cero(W)}, {pe(pW)}. ") + T("Greenhouse-Geisser ya lo corrige", "Greenhouse-Geisser already corrects for it"), True)
else:
    supuesto(T("Esfericidad", "Sphericity"), T("no se puede comprobar con estos datos (pocos casos o medidas que dicen lo mismo); Greenhouse-Geisser la corrige igual", "cannot be checked with these data (few cases or measures that say the same); Greenhouse-Geisser corrects for it anyway"), False)
forma(R.ravel(), T("los residuos", "the residuals"))
if n < 10:
    supuesto(T("Tamaño de la muestra", "Sample size"), T(f"{n} casos", f"{n} cases"), False)
if fuera:
    supuesto(T("Personas sin alguna medida", "People without some measure"), T(f"{fuera} de {n + fuera} quedan fuera ({f(100 * fuera / (n + fuera), 0)} %)", f"{fuera} of {n + fuera} are left out ({f(100 * fuera / (n + fuera), 0)}%)"), fuera / (n + fuera) < 0.05)
S["graficos"].append({"tipo": "rectas", "titulo": T("La media en cada momento", "The mean at each time point"), "x": list(range(k)), "rotulos": nom, "series": [{"nombre": T("Media", "Mean"), "valores": M}], "ejes": [T("Medida", "Measure"), T("Media", "Mean")]})
S["graficos"].append({"tipo": "intervalos", "titulo": T("Cambio entre cada par", "Change between each pair"), "nombres": [x[0] for x in pares], "valores": [x[1] for x in pares], "bajo": [x[2] for x in pares], "alto": [x[3] for x in pares], "referencia": 0})
lee(T("Con estos datos se descarta que la media sea la misma en todos los momentos (al 5 %).", "These data rule out the mean being the same at all time points (at 5%).") if pg < 0.05 else T("Con estos datos no se puede descartar que la media sea la misma en todos los momentos. No significa que lo sea.", "These data cannot rule out the mean being the same at all time points. That does not mean it is."))
si = [f"{x[0]} ({'+' if x[1] > 0 else ''}{f(x[1], D)})" for x, h in zip(pares, aj) if h < 0.05]
lee((T("Tras corregir, se distinguen estos cambios: ", "After correction, these changes are distinct: ") + "; ".join(si) + ".") if si else T("Tras corregir, ningún cambio se distingue por separado.", "After correction, no single change is distinct."))
if (pg < 0.05) != (fr.pvalue < 0.05):
    lee(T("La prueba de las medias y la de Friedman no dicen lo mismo: suele pasar con valores extremos o repartos muy asimétricos. Mira cada medida con «Describir variables» antes de elegir una, y cuenta las dos.", "The test of the means and Friedman’s do not agree: it often happens with extreme values or very skewed data. Look at each measure with “Describe variables” before choosing one, and report both."))
if fuera:
    lee(T(f"No {'entra' if fuera == 1 else 'entran'} {fuera} {'persona' if fuera == 1 else 'personas'} sin todas las medidas. Si dejaron de responder por algo que tiene que ver con el resultado, lo que queda no representa a todas.", f"{fuera} {'person' if fuera == 1 else 'people'} without all the measures {'is' if fuera == 1 else 'are'} left out. If they stopped answering for something related to the outcome, those who remain do not represent everyone."))
lee(T("Sin un grupo de comparación, un cambio puede deberse al tiempo o a haber respondido antes.", "Without a comparison group, a change may be due to time or to having answered before."))
S["apa"] = f"F({g1(gl1 * gg)}, {g1(gl2 * gg)}) = {f(F)}, {pe(pg)}, η²p = {cero(eta_p)}, η²G = {cero(eta_g)} ({T('con la corrección de Greenhouse-Geisser', 'Greenhouse-Geisser corrected')}, ε = {cero(gg)})."
