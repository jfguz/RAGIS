y, xs = P["dependiente"], P["vars"]
d = leer([y] + xs)
niveles = ordenados(d[y].unique())
if len(niveles) != 2:
    raise SystemExit(T(f"«{nombre(y)}» debe tener dos valores y tiene {len(niveles)}.", f"“{nombre(y)}” must have two values and has {len(niveles)}."))
Y = (d[y] == niveles[1]).to_numpy(float)
X, nom, de = matriz(d, xs)
n, k = X.shape
import warnings
with warnings.catch_warnings():
    warnings.simplefilter("error")
    try:
        X1, esc = con_constante(X)
        r = sm.Logit(Y, X1).fit(disp=0, maxiter=200)
    except Exception:
        raise SystemExit(T("El modelo no converge: puede que un predictor separe del todo los dos grupos. Quita predictores o une categorías.", "The model does not converge: a predictor may separate the two groups completely. Remove predictors or merge categories."))
(b, et, c), vif = en_sus_unidades(r, esc), inflacion(X)
cs = 1 - math.exp((r.llnull - r.llf) * 2 / n)
nag = cs / (1 - math.exp(2 * r.llnull / n))
pr = r.predict()
auc = stats.mannwhitneyu(pr[Y == 1], pr[Y == 0]).statistic / (Y.sum() * (n - Y.sum()))
tabla(T("Coeficientes", "Coefficients"), [T("Predictor", "Predictor"), "b", T("ET", "SE"), "z", "p", "OR", T("IC 95 % de la OR", "95% CI of the OR"), "VIF"], [[T("(Constante)", "(Intercept)"), f(b[0], 3), f(et[0], 3), f(r.tvalues[0]), p(r.pvalues[0]), "—", "—", "—"]] +
      [[nom[i], coef(b[i + 1]), coef(et[i + 1]), f(r.tvalues[i + 1]), p(r.pvalues[i + 1]), razon(math.exp(b[i + 1])), "[{}, {}]".format(*map(razon, np.exp(c[i + 1]))), f(vif[i])] for i in range(k)],
      T(f"Se predice «{valor(y, niveles[1])}» frente a «{valor(y, niveles[0])}».", f"The model predicts “{valor(y, niveles[1])}” versus “{valor(y, niveles[0])}”."))
tabla(T("El modelo", "The model"), ["n", T("Casos del suceso", "Events"), "χ²", "p", T("R² de Nagelkerke", "Nagelkerke’s R²"), T("Área bajo la curva", "Area under the curve")], [[n, int(Y.sum()), f"χ²({k}) = {f(r.llr)}", p(r.llr_pvalue), cero(nag), cero(auc)]], T("El área se mide con los mismos datos con que se hizo el modelo: con casos nuevos suele ser menor.", "The area is measured on the same data used to build the model: with new cases it is usually lower."))
porvar = min(Y.sum(), n - Y.sum()) / k
supuesto(T("Sucesos por predictor", "Events per predictor"), T(f"{f(porvar, 1)}; se suelen pedir 10 o más", f"{f(porvar, 1)}; 10 or more are usually required"), porvar >= 10)
supuesto(T("Predictores que se solapan", "Overlapping predictors"), T(f"VIF máximo {f(max(vif))}", f"largest VIF {f(max(vif))}"), max(vif) < 5)
S["crudo"] = {"b": b, "et": et, "llr": r.llr, "p": r.llr_pvalue, "auc": auc, "nagelkerke": nag}
S["graficos"].append({"tipo": "intervalos", "titulo": T("Razones de ventajas (OR)", "Odds ratios (OR)"), "nombres": nom, "valores": np.exp(b[1:]), "bajo": np.exp(c[1:, 0]), "alto": np.exp(c[1:, 1]), "referencia": 1, "log": True})
for i in range(k):
    if r.pvalues[i + 1] < 0.05:
        o = math.exp(b[i + 1])
        lee(T(f"Con lo demás igual, {por_cada(de[i], nom[i])} las ventajas de «{valor(y, niveles[1])}» se multiplican por {razon(o)}.", f"Other things equal, {por_cada(de[i], nom[i])} multiplies the odds of “{valor(y, niveles[1])}” by {razon(o)}."))
escala(nom, b[1:])
lee(T("Es una asociación: para hablar de causas hace falta un diseño que lo permita.", "This is an association: speaking of causes needs a design that allows it."))
lee(T("Una razón de ventajas no es una probabilidad: que se dupliquen las ventajas no significa que se duplique el riesgo.", "An odds ratio is not a probability: doubling the odds does not mean doubling the risk."))
S["apa"] = f"χ²({k}, N = {n}) = {f(r.llr)}, {pe(r.llr_pvalue)}, R² ({'Nagelkerke'}) = {cero(nag)}."
