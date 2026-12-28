x1, x2 = P["vars"][:2]
d = leer([x1, x2])
a, b = d[x1].to_numpy(float), d[x2].to_numpy(float)
# 52.3 − 50.1 no es 2.2 exacto: sin redondear ese ruido, dos diferencias iguales dejan de empatar y la p de Wilcoxon cambia
tope = max(np.abs(a).max(), np.abs(b).max()) or 1.0
dif = np.round((b - a) / tope, 12) * tope
n = len(dif)
if not np.ptp(dif):
    raise SystemExit(T("La diferencia es la misma en todos los casos: no hay nada que probar.", "The difference is the same in every case: there is nothing to test."))
r = stats.ttest_1samp(dif, 0)
e = stats.t.ppf(0.975, n - 1) * dif.std(ddof=1) / math.sqrt(n)
dz, z1, z2 = hedges(r.statistic, n - 1, n)
D = decimales(dif.std(ddof=1))
w = stats.wilcoxon(dif)
tabla(T("Las dos medidas", "The two measures"), [T("Medida", "Measure"), "n", "M", T("DE", "SD"), T("Mediana", "Median")], [[nombre(v), n, f(z.mean(), D), f(z.std(ddof=1), D), f(np.median(z), D)] for v, z in ((x1, a), (x2, b))])
tabla(T("Comparación", "Comparison"), [T("Prueba", "Test"), T("Estadístico", "Statistic"), "p", T("Diferencia media", "Mean difference"), T("IC 95 %", "95% CI"), T("Tamaño del efecto", "Effect size")], [
    [T("t de muestras relacionadas", "Paired t"), f"t({n - 1}) = {f(r.statistic)}", p(r.pvalue), f(dif.mean(), D), ic(dif.mean() - e, dif.mean() + e, D), f"gz = {f(dz)} {ic(z1, z2)}"],
    ["Wilcoxon", f"W = {f(w.statistic, 1)}", p(w.pvalue), T(f"mediana {f(np.median(dif), D)}", f"median {f(np.median(dif), D)}"), "—", "—"]],
    T("La diferencia es la segunda medida menos la primera.", "The difference is the second measure minus the first."))
forma(dif, T("la diferencia", "the difference"))
if n < 10:
    supuesto(T("Tamaño de la muestra", "Sample size"), T(f"{n} casos", f"{n} cases"), False)
S["crudo"] = {"t": r.statistic, "gl": n - 1, "p": r.pvalue, "dif": dif.mean(), "W": w.statistic, "p_w": w.pvalue, "gz": dz, "gz_bajo": z1, "gz_alto": z2}
S["graficos"].append({"tipo": "intervalos", "titulo": T("Diferencia media", "Mean difference"), "nombres": [f"{nombre(x2)} − {nombre(x1)}"], "valores": [dif.mean()], "bajo": [dif.mean() - e], "alto": [dif.mean() + e], "referencia": 0})
igual = abs(dif.mean()) < 1e-9 * dif.std(ddof=1)
lee((T("Las dos medidas tienen la misma media. ", "The two measures have the same mean. ") if igual else T(f"La segunda medida es, de media, {f(abs(dif.mean()), D)} puntos {'mayor' if dif.mean() > 0 else 'menor'}. ", f"The second measure is, on average, {f(abs(dif.mean()), D)} points {'higher' if dif.mean() > 0 else 'lower'}. ")) + (T("Con estos datos se descarta que no haya cambio (al 5 %).", "These data rule out no change (at 5%).") if r.pvalue < 0.05 else T("Con estos datos no se puede descartar que no haya cambio.", "These data cannot rule out no change.")))
lee(T("Sin un grupo de comparación, un cambio puede deberse al tiempo o a haber respondido antes.", "Without a comparison group, a change may be due to time or to having answered before."))
S["apa"] = f"M = {f(dif.mean(), D)}, {T('IC 95 %', '95% CI')} {ic(dif.mean() - e, dif.mean() + e, D)}, t({n - 1}) = {f(r.statistic)}, {pe(r.pvalue)}, gz = {f(dz)}."
