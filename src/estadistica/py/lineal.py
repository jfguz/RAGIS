y, xs = P["dependiente"], P["vars"]
errores = P["opciones"].get("errores", "hc3")
robusto, juntos = errores == "hc3", P["opciones"].get("conjunto") if errores == "cr2" else None
d = leer([y] + xs + ([juntos] if juntos else []))
Y = d[y].to_numpy(float)
if not np.ptp(Y):
    raise SystemExit(T(f"«{nombre(y)}» vale lo mismo en todos los casos: no hay nada que explicar.", f"“{nombre(y)}” has the same value in every case: there is nothing to explain."))
X, nom, de = matriz(d, xs)
n, k = X.shape
if n < k + 3:
    raise SystemExit(T("Hay muy pocos casos para tantos predictores.", "Too few cases for this many predictors."))
X1, esc = con_constante(X)
base = sm.OLS(Y, X1).fit()
r = base.get_robustcov_results("HC3", use_t=True) if robusto else base
beta = base.params[1:] / Y.std(ddof=1)
b, et, c = en_sus_unidades(r, esc)
t_, p_, Ftxt, pF = r.tvalues, r.pvalues, f"F({k}, {n - k - 1}) = {f(r.fvalue)}", float(r.f_pvalue)
if juntos:
    cuantos = d[juntos].value_counts()
    if len(cuantos) < 3 or len(cuantos) == n:
        raise SystemExit(T(f"«{nombre(juntos)}» tiene {len(cuantos)} grupos en {n} filas: hacen falta al menos 3 grupos, y varias personas en alguno.", f"“{nombre(juntos)}” has {len(cuantos)} groups in {n} rows: at least 3 groups are needed, and several people in some of them."))
    if cuantos.iloc[0] > 3000:
        raise SystemExit(T(f"El grupo mayor tiene {cuantos.iloc[0]} personas: caben 3000.", f"The largest group has {cuantos.iloc[0]} people: up to 3000 fit."))
    V, gl_, todos = cr2(X1, np.asarray(base.resid), d[juntos].to_numpy())
    et, t_ = np.sqrt(np.diag(V)) / esc, np.asarray(base.params) / np.sqrt(np.diag(V))
    if np.isnan(et[1:]).all():
        raise SystemExit(T(f"Los predictores solo distinguen los grupos de «{nombre(juntos)}»: no queda con qué estimar su error. Usa los errores HC3 o quita ese predictor.", f"The predictors only tell the groups of “{nombre(juntos)}” apart: nothing is left to estimate their error. Use HC3 errors or remove that predictor."))
    p_, c = 2 * stats.t.sf(np.abs(t_), gl_), b[:, None] + np.outer(stats.t.ppf(0.975, gl_) * et, [-1, 1])
    prueba = todos(np.asarray(base.params))
    Ftxt, pF = (f"F({prueba[1]}, {f(prueba[2], 1)}) = {f(prueba[0])}", float(stats.f.sf(*prueba))) if prueba else ("—", float("nan"))
gls = lambda i: [f(gl_[i], 1)] if juntos else []
vif = inflacion(X)
poco = lambda *q: [f(x) if x == 0 or abs(x) >= 0.01 else coef(x) for x in q]  # la constante de una variable diminuta no es «0.00»
tabla(T("Coeficientes", "Coefficients"), [T("Predictor", "Predictor"), "b", T("ET", "SE"), T("IC 95 %", "95% CI"), "β", "t", *([T("gl", "df")] if juntos else []), "p", "VIF"], [[T("(Constante)", "(Intercept)"), *poco(b[0], et[0]), "[{}, {}]".format(*poco(*c[0])), "—", f(t_[0]), *gls(0), p(p_[0]), "—"]] +
      [[nom[i], coef(b[i + 1]), coef(et[i + 1]), ic_coef(*c[i + 1]), cero(beta[i]), f(t_[i + 1]), *gls(i + 1), p(p_[i + 1]), f(vif[i])] for i in range(k)],
      T("Errores típicos robustos (HC3): valen aunque la dispersión no sea constante.", "Robust standard errors (HC3): valid even if the spread is not constant.") if robusto else T(f"Errores típicos robustos por «{nombre(juntos)}» (CR2), con los grados de libertad de Satterthwaite: con pocos grupos, los errores por grupos de siempre salen pequeños.", f"Standard errors robust by “{nombre(juntos)}” (CR2), with Satterthwaite degrees of freedom: with few groups, the usual clustered errors come out too small.") if juntos else T("Errores típicos clásicos.", "Classic standard errors."))
tabla(T("El modelo", "The model"), ["n", "R²", T("R² ajustado", "Adjusted R²"), "F", "p", T("Error residual", "Residual error")], [[n, cero(base.rsquared), cero(base.rsquared_adj), Ftxt, p(pF) if np.isfinite(pF) else "—", *poco(math.sqrt(base.mse_resid))]],
      T("F robusta (HC3), como los errores típicos.", "Robust F (HC3), like the standard errors.") if robusto else T("F robusta por grupos (AHT, Pustejovsky y Tipton).", "F robust by groups (AHT, Pustejovsky & Tipton).") + ("" if prueba else T(" Hay demasiados predictores para tan pocos grupos: no se puede calcular.", " There are too many predictors for so few groups: it cannot be computed.")) if juntos else "")
res = base.resid
bp = sm.stats.diagnostic.het_breuschpagan(res, X1)
supuesto(T("Dispersión constante", "Constant spread"), f"Breusch-Pagan: {pe(bp[1])}" + (T(". Los errores robustos lo resuelven", ". Robust errors handle it") if errores != "clasico" and bp[1] < 0.05 else ""), bp[1] >= 0.05 or errores != "clasico")
if juntos:
    menos = np.nanmin(gl_[1:])
    if np.isnan(et[1:]).any():
        lee(T("Los coeficientes con «—» solo distinguen unos grupos de otros: con errores por grupos no tienen error propio y no se interpretan.", "The coefficients with “—” only tell some groups from others: with clustered errors they have no error of their own and are not interpreted."))
    supuesto(T("Grupos suficientes", "Enough groups"), T(f"{len(cuantos)} grupos, de {cuantos.min()} a {cuantos.max()} personas; el coeficiente con menos información tiene {f(menos, 1)} grados de libertad" + ("" if menos >= 4 else ": con menos de 4, su p no es de fiar"), f"{len(cuantos)} groups, of {cuantos.min()} to {cuantos.max()} people; the coefficient with the least information has {f(menos, 1)} degrees of freedom" + ("" if menos >= 4 else ": below 4, its p cannot be trusted")), menos >= 4)
forma(res, T("los residuos", "the residuals"))
supuesto(T("Predictores que se solapan", "Overlapping predictors"), T(f"VIF máximo {f(max(vif))}", f"largest VIF {f(max(vif))}"), max(vif) < 5)
cook = base.get_influence().cooks_distance[0]
if not np.isfinite(cook).all():  # palanca 1: el modelo pasa justo por ese caso
    supuesto(T("Casos que pesan demasiado", "Overly influential cases"), T(f"la fila completa {int(np.argmin(np.isfinite(cook))) + 1} fija ella sola un coeficiente", f"complete row {int(np.argmin(np.isfinite(cook))) + 1} alone determines a coefficient"), False)
else:
    supuesto(T("Casos que pesan demasiado", "Overly influential cases"), T(f"distancia de Cook máxima {f(cook.max())}, en la fila completa {int(cook.argmax()) + 1}", f"largest Cook’s distance {f(cook.max())}, at complete row {int(cook.argmax()) + 1}"), cook.max() < 1)
S["crudo"] = {"b": b, "et": base.bse / esc, "R2": base.rsquared, "F": base.fvalue, "p_f": base.f_pvalue, "F_robusta": float(r.fvalue), "et_robusto": et, "vif": vif} | ({"gl": gl_, "p": p_, "F_grupos": prueba, "p_F": pF, "grupos": len(cuantos)} if juntos else {})
ve = np.flatnonzero(np.isfinite(et[1:]))
S["graficos"].append({"tipo": "intervalos", "titulo": T("Coeficientes estandarizados", "Standardised coefficients"), "nombres": [nom[i] for i in ve], "valores": beta[ve], "bajo": [min(q) for q in zip(*(c[ve + 1].T * X.std(axis=0, ddof=1)[ve] / Y.std(ddof=1)))], "alto": [max(q) for q in zip(*(c[ve + 1].T * X.std(axis=0, ddof=1)[ve] / Y.std(ddof=1)))], "referencia": 0})
ord_ = np.argsort(base.fittedvalues)[:: max(1, n // 600)]
S["graficos"].append({"tipo": "dispersion", "titulo": T("Residuos frente a lo predicho", "Residuals against predictions"), "x": base.fittedvalues[ord_], "y": res[ord_], "pendiente": 0, "corte": 0, "ejes": [T("Predicho", "Predicted"), T("Residuo", "Residual")]})
lee(T(f"El modelo explica el {f(100 * base.rsquared, 0)} % de la varianza de «{nombre(y)}» ({f(100 * max(0, base.rsquared_adj), 0)} % ajustado).", f"The model explains {f(100 * base.rsquared, 0)}% of the variance of “{nombre(y)}” ({f(100 * max(0, base.rsquared_adj), 0)}% adjusted)."))
for i in range(k):
    if p_[i + 1] < 0.05:
        lee(T(f"Con lo demás igual, {por_cada(de[i], nom[i])} se espera un cambio de {coef(b[i + 1])} en «{nombre(y)}».", f"Other things equal, {por_cada(de[i], nom[i])} goes with an expected change of {coef(b[i + 1])} in “{nombre(y)}”."))
escala(nom, b[1:])
lee(T("Es una asociación: para hablar de causas hace falta un diseño que lo permita.", "This is an association: speaking of causes needs a design that allows it."))
S["apa"] = f"R² = {cero(base.rsquared)}" + (f", {Ftxt}, {pe(pF)}" if np.isfinite(pF) else "") + (T(", con errores robustos (HC3)", ", with robust (HC3) errors") if robusto else T(f", con errores robustos por grupos (CR2, {len(cuantos)} grupos)", f", with cluster-robust errors (CR2, {len(cuantos)} groups)") if juntos else "") + "."
