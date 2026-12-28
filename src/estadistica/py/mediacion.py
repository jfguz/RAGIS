y, x, m = P["dependiente"], P["independiente"], P["mediador"]
cov = P["vars"]
B = int(P["opciones"].get("remuestras", 5000))
d = leer([y, x, m] + cov)
n = len(d)
Y, XX, M = (d[v].to_numpy(float) for v in (y, x, m))
if not (np.ptp(Y) and np.ptp(XX) and np.ptp(M)):
    raise SystemExit(T("Alguna de las tres variables vale lo mismo en todos los casos.", "One of the three variables has the same value in every case."))
C = matriz(d, cov)[0] if cov else np.empty((n, 0))
# en unidades de su dispersión, para que las muy grandes y las muy pequeñas se calculen igual de bien
sy, sx, sm_ = (v.std(ddof=1) for v in (Y, XX, M))
Y, XX, M, C = Y / sy, XX / sx, M / sm_, C / (C.std(axis=0, ddof=1) if cov else 1)
uno = np.ones((n, 1))
A1 = sm.OLS(M, np.column_stack([uno, XX, C])).fit()
B1 = sm.OLS(Y, np.column_stack([uno, XX, M, C])).fit()
T1 = sm.OLS(Y, np.column_stack([uno, XX, C])).fit()
ea, eb, ec = sm_ / sx, sy / sm_, sy / sx
a, b, directo, total = A1.params[1] * ea, B1.params[2] * eb, B1.params[1] * ec, T1.params[1] * ec
azar = np.random.default_rng(20260101)
indirectos = np.empty(B)
D1, D2 = np.column_stack([uno, XX, C]), np.column_stack([uno, XX, M, C])
for i in range(B):
    s = azar.integers(0, n, n)
    indirectos[i] = np.linalg.lstsq(D1[s], M[s], rcond=None)[0][1] * np.linalg.lstsq(D2[s], Y[s], rcond=None)[0][2]
indirectos *= ec
lo, hi = np.percentile(indirectos, [2.5, 97.5])
std = sx / sy
fila = lambda que, r, i, e: [que, coef(r.params[i] * e), coef(r.bse[i] * e), ic_coef(*(r.conf_int()[i] * e)), p(r.pvalues[i])]
tabla(T("Los caminos", "The paths"), [T("Efecto", "Effect"), "b", T("ET", "SE"), T("IC 95 %", "95% CI"), "p"], [
    fila(f"a: {nombre(x)} → {nombre(m)}", A1, 1, ea), fila(f"b: {nombre(m)} → {nombre(y)}", B1, 2, eb), fila(T("c: efecto total", "c: total effect"), T1, 1, ec), fila(T("c′: efecto directo", "c′: direct effect"), B1, 1, ec),
    [T("a × b: efecto indirecto", "a × b: indirect effect"), coef(a * b), coef(indirectos.std(ddof=1)), ic_coef(lo, hi), "—"]],
    T(f"El intervalo del efecto indirecto sale de {B} remuestras con reposición (percentiles). Semilla fija: 20260101.", f"The interval of the indirect effect comes from {B} bootstrap resamples (percentiles). Fixed seed: 20260101.") + (T(f" Covariables: {', '.join(nombre(v) for v in cov)}.", f" Covariates: {', '.join(nombre(v) for v in cov)}.") if cov else ""))
forma(B1.resid * sy, T("los residuos", "the residuals"))
S["crudo"] = {"a": a, "b": b, "c": total, "directo": directo, "indirecto": a * b, "bajo": lo, "alto": hi, "indirecto_std": a * b * std}
S["graficos"].append({"tipo": "caminos", "titulo": T("Modelo de mediación", "Mediation model"), "x": nombre(x), "m": nombre(m), "y": nombre(y), "a": coef(a), "b": coef(b), "c": coef(directo), "ab": f"{coef(a * b)} {ic_coef(lo, hi)}"})
lee(T(f"El efecto indirecto es {coef(a * b)} ({coef(a * b * std)} estandarizado); su intervalo del 95 % {'no incluye' if lo * hi > 0 else 'incluye'} el cero.", f"The indirect effect is {coef(a * b)} ({coef(a * b * std)} standardised); its 95% interval {'excludes' if lo * hi > 0 else 'includes'} zero."))
lee(T("Con datos de un solo momento, el orden de las flechas lo pone la teoría, no los datos: otro orden podría ajustar igual.", "With data from a single time point, theory sets the order of the arrows, not the data: another order could fit equally well."))
S["apa"] = f"ab = {coef(a * b)}, {T('IC 95 % por remuestreo', '95% bootstrap CI')} {ic_coef(lo, hi)}."
