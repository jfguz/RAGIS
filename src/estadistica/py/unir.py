# El mismo análisis en cada copia, y todo unido con las reglas de Rubin (1987).
op, que = P["opciones"], P["analisis"]
copias, vueltas, semilla, ayudan = int(op["copias"]), int(op["vueltas"]), int(op["semilla"]), op.get("ayudan", [])
y, g_, xs = P.get("dependiente"), P.get("grupo"), P.get("vars", [])
usa = [v for v in [y, g_, *xs] if v]
d = leer(usa + ayudan, completos=False)
if S["lectura"]:
    raise SystemExit(T("Antes de imputar, declara los códigos de «no contestó» en «Variables»: ", "Before imputing, declare the “no answer” codes under “Variables”: ") + S["lectura"][0])
vacias = d[usa].isna().all(axis=1)
d = d[~vacias].reset_index(drop=True)
juntos = op.get("conjunto") if op.get("errores") == "cr2" else None
if juntos:  # el grupo no se imputa: quien no lo tiene, no entra
    quien = leer(usa + ayudan + [juntos], completos=False)[~vacias][juntos].reset_index(drop=True)
    d, quien = d[quien.notna()].reset_index(drop=True), quien.dropna().reset_index(drop=True)
    if not 3 <= quien.nunique() < len(d):
        raise SystemExit(T(f"«{nombre(juntos)}» tiene {quien.nunique()} grupos en {len(d)} filas: hacen falta al menos 3 grupos, y varias personas en alguno.", f"“{nombre(juntos)}” has {quien.nunique()} groups in {len(d)} rows: at least 3 groups are needed, and several people in some of them."))
S["fuera"] = len(vacias) - len(d)
n = S["n"] = len(d)
rotas = d[usa].isna().any(axis=1)
tablas_, trazas = imputar(d, copias, vueltas, semilla, rectas if op["numeros"] == "norm" else parecidos)
for v in [v for v in (y, g_) if v and not ordinal(v)]:
    if (k := d[v].nunique()) != 2:
        raise SystemExit(T(f"«{nombre(v)}» debe tener dos valores y tiene {k}. Para tres grupos o más, usa la regresión lineal con esa variable como predictor.", f"“{nombre(v)}” must have two values and has {k}. For three groups or more, use linear regression with that variable as a predictor."))


def de_medias(x):
    """Media de cada número y parte de cada categoría, con su varianza."""
    q, u, nom = [], [], []
    for v in xs:
        if ordinal(v):
            z = x[v].to_numpy(float)
            q.append(z.mean()), u.append(z.var(ddof=1) / len(z)), nom.append((v, None))
        else:
            for k in ordenados(x[v].unique()):
                z = (x[v] == k).mean()
                q.append(z), u.append(z * (1 - z) / len(x)), nom.append((v, k))
    return {"q": q, "u": u, "gl": len(x) - 1, "nom": nom, "de": [x[v].std(ddof=1) if k is None else float("nan") for v, k in nom]}


def de_grupos(x):
    """La diferencia de medias con las varianzas de cada grupo (Welch) y la g de Hedges."""
    k = ordenados(x[g_].unique())
    a, b = (x.loc[x[g_] == j, y].to_numpy(float) for j in k)
    if min(len(a), len(b)) < 2 or not np.ptp(a) + np.ptp(b):
        raise SystemExit(T("Cada grupo necesita al menos 2 casos con valores distintos.", "Each group needs at least 2 cases with different values."))
    va, vb, N = a.var(ddof=1) / len(a), b.var(ddof=1) / len(b), len(a) + len(b)
    junta = math.sqrt(((len(a) - 1) * a.var(ddof=1) + (len(b) - 1) * b.var(ddof=1)) / (N - 2))
    g = (a.mean() - b.mean()) / junta * math.exp(math.lgamma((N - 2) / 2) - math.lgamma((N - 3) / 2) - math.log((N - 2) / 2) / 2)
    return {"q": [a.mean() - b.mean(), g], "u": [va + vb, N / (len(a) * len(b)) + g * g / (2 * N)], "gl": [(va + vb) ** 2 / (va**2 / (len(a) - 1) + vb**2 / (len(b) - 1)), N - 2],
            "de": [len(a), len(b), a.mean(), b.mean(), a.std(ddof=1), b.std(ddof=1), junta], "nom": k}


def de_pares(x):
    """Correlaciones en la escala z de Fisher, donde su error no depende de cuánto valgan."""
    q, u = [], []
    for i in range(len(xs)):
        for j in range(i):
            if not np.ptp(x[xs[i]]) or not np.ptp(x[xs[j]]):
                raise SystemExit(T(f"«{nombre(xs[i])}» y «{nombre(xs[j])}» no tienen bastantes datos distintos.", f"“{nombre(xs[i])}” and “{nombre(xs[j])}” do not have enough distinct data."))
            r = (stats.pearsonr if op["metodo"] == "pearson" else stats.spearmanr)(x[xs[i]], x[xs[j]])[0]
            q.append(math.atanh(max(-0.999999, min(0.999999, r)))), u.append((1 if op["metodo"] == "pearson" else 1 + r * r / 2) / (len(x) - 3))
    return {"q": q, "u": u, "gl": np.inf, "nom": [(j, i) for i in range(len(xs)) for j in range(i)]}


def de_modelo(x):
    """Una regresión: coeficientes en sus unidades, su matriz de varianzas y lo que se explica."""
    antes = list(S["lectura"])
    X, nom, de = matriz(x, xs)
    S["lectura"] = antes
    if len(X) < X.shape[1] + 3:
        raise SystemExit(T("Hay muy pocos casos para tantos predictores.", "Too few cases for this many predictors."))
    X1, esc = con_constante(X)
    if que == "lineal":
        Y = x[y].to_numpy(float)
        if not np.ptp(Y):
            raise SystemExit(T(f"«{nombre(y)}» vale lo mismo en todos los casos: no hay nada que explicar.", f"“{nombre(y)}” has the same value in every case: there is nothing to explain."))
        r = sm.OLS(Y, X1).fit()
        V = r.get_robustcov_results("HC3").cov_params() if op["errores"] == "hc3" else r.cov_params()
        gl = len(X) - X.shape[1] - 1
        if juntos:
            V, gl, _ = cr2(X1, np.asarray(r.resid), quien[x.index].to_numpy())
            if np.isnan(np.diag(V)).any():
                raise SystemExit(T(f"Un predictor solo distingue los grupos de «{nombre(juntos)}»: con errores por grupos no se puede estimar su error. Quítalo o usa HC3.", f"One predictor only tells the groups of “{nombre(juntos)}” apart: with clustered errors its own error cannot be estimated. Remove it or use HC3."))
        de_ = [r.rsquared, *(r.params[1:] / Y.std(ddof=1))]
    else:
        Y = (x[y] == ordenados(x[y].unique())[1]).to_numpy(float)
        with warnings.catch_warnings():
            warnings.simplefilter("error")
            try:
                r = sm.Logit(Y, X1).fit(disp=0, maxiter=200)
            except Exception:
                raise SystemExit(T("El modelo no converge en alguna copia: puede que un predictor separe del todo los dos grupos. Quita predictores o une categorías.", "The model does not converge in some copy: a predictor may separate the two groups completely. Remove predictors or merge categories."))
        V, de_ = r.cov_params(), [(1 - math.exp((r.llnull - r.llf) * 2 / len(Y))) / (1 - math.exp(2 * r.llnull / len(Y)))]
    V = np.asarray(V) / np.outer(esc, esc)
    return {"q": np.asarray(r.params) / esc, "u": np.diag(V), "V": V, "gl": gl if que == "lineal" else len(X) - X.shape[1] - 1, "nom": nom, "de": de_, "cual": de}


import warnings
hacer = {"describir": de_medias, "dos_grupos": de_grupos, "correlaciones": de_pares}.get(que, de_modelo)
cada = [hacer(x) for x in tablas_]
R = rubin([c["q"] for c in cada], [c["u"] for c in cada], np.mean([np.broadcast_to(c["gl"], np.shape(c["q"])) for c in cada], axis=0))
extra = np.mean([c["de"] for c in cada], axis=0) if "de" in cada[0] else []
nom, fmi = cada[0]["nom"], R["fmi"]
# lo mismo con las filas completas, para ver cuánto cambia; si no dan para calcularlo, se dice con una raya
try:
    solas = d[usa][~rotas]
    c = hacer(solas) if len(solas) > 4 else None
    c = c if c and len(c["q"]) == len(R["q"]) else None
except (SystemExit, ValueError, np.linalg.LinAlgError):
    c = None
if c:
    e_ = stats.t.ppf(0.975, c["gl"]) * np.sqrt(c["u"])
    C = np.asarray(c["q"]), np.asarray(c["q"]) - e_, np.asarray(c["q"]) + e_
antes_ = T(f"Solo filas completas (n = {int((~rotas).sum())})", f"Complete rows only (n = {int((~rotas).sum())})")
pct = lambda x: f"{f(100 * x, 0)} %" if P["idioma"] == "es" else f"{f(100 * x, 0)}%"
sin = lambda i, h=lambda z: z, g=coef: f"{g(h(C[0][i]))} [{g(h(C[1][i]))}, {g(h(C[2][i]))}]" if c else "—"
S["crudo"] = {"copias": copias, "q": R["q"], "e": R["e"], "gl": R["gl"], "p": R["p"], "bajo": R["bajo"], "alto": R["alto"], "fmi": fmi, "extra": extra, "incompletas": int(rotas.sum())}
FMI = T("Info. perdida", "Missing info.")
nota = T("Info. perdida: qué parte de lo que se sabría con todos los datos se perdió con los huecos.", "Missing info.: the share of what complete data would tell that was lost to the gaps.")

if que == "describir":
    for v in [v for v in xs if ordinal(v)][:1]:
        filas = [(i, v_) for i, (v_, k) in enumerate(nom) if k is None]
        tabla(T("Medias", "Means"), [T("Variable", "Variable"), T("Perdidos", "Missing"), "M", T("ET", "SE"), T("IC 95 %", "95% CI"), T("DE", "SD"), FMI, antes_], [[nombre(v_), int(d[v_].isna().sum()), f(R["q"][i], D := decimales(extra[i])), coef(R["e"][i]), ic(R["bajo"][i], R["alto"][i], D), f(extra[i], D), pct(fmi[i]), sin(i, g=lambda z: f(z, D))] for i, v_ in filas], nota)
    for v in [v for v in xs if not ordinal(v)]:
        filas = [(i, k) for i, (v_, k) in enumerate(nom) if v_ == v]
        # el intervalo, por la escala logística: así no se sale de 0 y 100
        lim = {i: [1 / (1 + math.exp(-(math.log(q / (1 - q)) + s * stats.t.ppf(0.975, R["gl"][i]) * R["e"][i] / (q * (1 - q))))) if 0 < q < 1 else q for s in (-1, 1)] for i, _ in filas for q in [R["q"][i]]}
        tabla(nombre(v), [T("Valor", "Value"), "%", T("IC 95 %", "95% CI"), FMI, antes_], [[valor(v, k), f(100 * R["q"][i], 1), ic(100 * lim[i][0], 100 * lim[i][1], 1), pct(fmi[i]), f(100 * C[0][i], 1) if c else "—"] for i, k in filas], nota)
    S["apa"] = "; ".join(f"{nombre(v)}: M = {f(R['q'][i], decimales(extra[i]))}, {T('IC 95 %', '95% CI')} {ic(R['bajo'][i], R['alto'][i], decimales(extra[i]))}" for i, (v, k) in enumerate(nom) if k is None)[:600]
elif que == "dos_grupos":
    A, B_ = (valor(g_, k) for k in nom)
    D = decimales(extra[6])
    tabla(T("Los dos grupos", "The two groups"), [nombre(g_), "n", "M", T("DE", "SD")], [[A, f(extra[0], 0), f(extra[2], D), f(extra[4], D)], [B_, f(extra[1], 0), f(extra[3], D), f(extra[5], D)]], T("Medias de todas las copias.", "Averages over all copies."))
    tabla(T("Comparación", "Comparison"), ["", T("Valor", "Value"), T("IC 95 %", "95% CI"), "t", T("gl", "df"), "p", FMI, antes_], [
        [T("Diferencia de medias", "Mean difference"), f(R["q"][0], D), ic(R["bajo"][0], R["alto"][0], D), f(R["q"][0] / R["e"][0]), f(R["gl"][0], 1), p(R["p"][0]), pct(fmi[0]), sin(0, g=lambda z: f(z, D))],
        [T("g de Hedges", "Hedges’ g"), f(R["q"][1]), ic(R["bajo"][1], R["alto"][1]), "—", "—", "—", pct(fmi[1]), sin(1, g=f)]], T("t de Welch, que no supone varianzas iguales. ", "Welch’s t, which does not assume equal variances. ") + nota)
    alta, baja, s_ = (A, B_, 1) if R["q"][0] > 0 else (B_, A, -1)
    lee(T(f"«{alta}» tiene una media {f(abs(R['q'][0]), D)} puntos mayor que «{baja}», con un intervalo del 95 % entre {f(min(s_ * R['bajo'][0], s_ * R['alto'][0]), D)} y {f(max(s_ * R['bajo'][0], s_ * R['alto'][0]), D)}.", f"“{alta}” has a mean {f(abs(R['q'][0]), D)} points higher than “{baja}”, with a 95% interval from {f(min(s_ * R['bajo'][0], s_ * R['alto'][0]), D)} to {f(max(s_ * R['bajo'][0], s_ * R['alto'][0]), D)}."))
    lee(T("Con estos datos se descarta que las medias sean iguales (al 5 %).", "These data rule out equal means (at 5%).") if R["p"][0] < 0.05 else T("Con estos datos no se puede descartar que las medias sean iguales. No significa que lo sean.", "These data cannot rule out equal means. That does not mean they are equal."))
    S["apa"] = f"t({f(R['gl'][0], 1)}) = {f(R['q'][0] / R['e'][0])}, {pe(R['p'][0])}, g = {f(R['q'][1])}, {T('IC 95 %', '95% CI')} {ic(R['bajo'][1], R['alto'][1])}"
elif que == "correlaciones":
    aj, simb = holm(R["p"]), "r" if op["metodo"] == "pearson" else "rs"
    r_, b_, a_ = np.tanh(R["q"]), np.tanh(R["bajo"]), np.tanh(R["alto"])
    S["crudo"]["r"] = [r_, b_, a_]
    tabla(T("Cada par", "Each pair"), [T("Par", "Pair"), simb, T("IC 95 %", "95% CI"), "p", T("p de Holm", "Holm’s p"), FMI, antes_], [[f"{nombre(xs[i])} – {nombre(xs[j])}", cero(r_[z]), ic(b_[z], a_[z], 2, True), p(R["p"][z]), p(aj[z]), pct(fmi[z]), sin(z, math.tanh, cero)] for z, (i, j) in enumerate(nom)], T("Unidas en la escala z de Fisher. ", "Pooled on Fisher’s z scale. ") + nota)
    z = int(np.argmax(np.abs(r_)))
    i, j = nom[z]
    lee(T(f"La relación más fuerte es entre «{nombre(xs[i])}» y «{nombre(xs[j])}»: {simb} = {cero(r_[z])}", f"The strongest relationship is between “{nombre(xs[i])}” and “{nombre(xs[j])}”: {simb} = {cero(r_[z])}") + (T("; con estos datos no se puede afirmar que se relacionen.", "; these data do not support a relationship.") if aj[z] >= 0.05 else "."))
    lee(T("Una correlación no dice qué causa qué.", "A correlation does not say what causes what."))
    S["graficos"].append({"tipo": "intervalos", "titulo": T("Correlaciones", "Correlations"), "nombres": [f"{nombre(xs[i])} – {nombre(xs[j])}" for i, j in nom], "valores": r_, "bajo": b_, "alto": a_, "referencia": 0})
    S["apa"] = f"{simb} = {cero(r_[z])}, {T('IC 95 %', '95% CI')} {ic(b_[z], a_[z], 2, True)}, {pe(aj[z])}" + (T(f" (Holm entre {len(nom)} pares)", f" (Holm across {len(nom)} pairs)") if len(nom) > 1 else "")
else:
    logit, k = que == "logistica", len(nom)
    F, k1, k2, pF = varios_a_la_vez([c_["q"][1:] for c_ in cada], [c_["V"][1:, 1:] for c_ in cada], cada[0]["gl"]) if not juntos else [float("nan")] * 4
    # R² no se promedia tal cual: Harel (2009), por la z de Fisher de su raíz
    R2 = math.tanh(np.mean([math.atanh(min(0.999999, math.sqrt(max(0, c_["de"][0])))) for c_ in cada])) ** 2
    S["crudo"] |= {"F": F, "gl_F": [k1, k2], "p_F": pF, "R2": R2}
    fila = lambda i, x: [x, coef(R["q"][i]), coef(R["e"][i]), ic_coef(R["bajo"][i], R["alto"][i]), *([] if logit else ["—" if not i else cero(extra[i])]), f(R["q"][i] / R["e"][i]), f(R["gl"][i], 1), p(R["p"][i]), *(["—" if not i else f"{razon(math.exp(R['q'][i]))} [{razon(math.exp(R['bajo'][i]))}, {razon(math.exp(R['alto'][i]))}]"] if logit else []), pct(fmi[i]), sin(i)]
    sucesos = [valor(y, v) for v in ordenados(d[y].dropna().unique())] if logit else []
    tabla(T("Coeficientes", "Coefficients"), [T("Predictor", "Predictor"), "b", T("ET", "SE"), T("IC 95 %", "95% CI"), *([] if logit else ["β"]), "t", T("gl", "df"), "p", *([T("OR e IC 95 %", "OR and 95% CI")] if logit else []), FMI, antes_], [fila(0, T("(Constante)", "(Intercept)"))] + [fila(i + 1, x) for i, x in enumerate(nom)],
          (T(f"Se predice «{sucesos[1]}» frente a «{sucesos[0]}». ", f"The model predicts “{sucesos[1]}” versus “{sucesos[0]}”. ") if logit else T("Errores típicos robustos (HC3). ", "Robust standard errors (HC3). ") if op["errores"] == "hc3" else T(f"Errores típicos robustos por «{nombre(juntos)}» (CR2, {quien.nunique()} grupos). ", f"Standard errors robust by “{nombre(juntos)}” (CR2, {quien.nunique()} groups). ") if juntos else T("Errores típicos clásicos. ", "Classic standard errors. ")) + nota)
    tabla(T("El modelo", "The model"), ["n", T("R² de Nagelkerke", "Nagelkerke’s R²") if logit else "R²", "F", "p"], [[n, cero(R2), *([f"F({k1}, {f(k2, 1)}) = {f(F)}", p(pF)] if not juntos else ["—", "—"])]], T("F: todos los predictores a la vez (D1, con los grados de libertad de Reiter). R², unido por la z de Fisher (Harel).", "F: all the predictors at once (D1, with Reiter’s degrees of freedom). R², pooled through Fisher’s z (Harel).") + (T(" Con errores por grupos, la prueba conjunta no se une.", " With clustered errors, the joint test is not pooled.") if juntos else ""))
    esc_ = np.exp if logit else lambda z: z
    S["graficos"].append({"tipo": "intervalos", "titulo": T("Razones de ventajas (OR)", "Odds ratios (OR)") if logit else T("Coeficientes", "Coefficients"), "nombres": nom, "valores": esc_(R["q"][1:]), "bajo": esc_(R["bajo"][1:]), "alto": esc_(R["alto"][1:]), "referencia": 1 if logit else 0, "log": logit})
    for i in range(k):
        if R["p"][i + 1] < 0.05:
            como = por_cada(cada[0]["cual"][i], nom[i])
            lee(T(f"Con lo demás igual, {como} las ventajas de «{sucesos[1]}» se multiplican por {razon(math.exp(R['q'][i + 1]))}.", f"Other things equal, {como} multiplies the odds of “{sucesos[1]}” by {razon(math.exp(R['q'][i + 1]))}.") if logit else
                T(f"Con lo demás igual, {como} se espera un cambio de {coef(R['q'][i + 1])} en «{nombre(y)}».", f"Other things equal, {como} goes with an expected change of {coef(R['q'][i + 1])} in “{nombre(y)}”."))
    lee(T("Es una asociación: para hablar de causas hace falta un diseño que lo permita.", "This is an association: speaking of causes needs a design that allows it."))
    S["apa"] = f"R² = {cero(R2)}" + ("" if juntos else f", F({k1}, {f(k2, 1)}) = {f(F)}, {pe(pF)}")

# ---------------------------------------------------------------- lo que hay que mirar de la imputación
parte, peor = rotas.mean(), float(np.max(fmi))
hay = list(trazas)
if not hay:
    lee(T("No falta ningún dato en estas variables: imputar no cambia nada.", "No data are missing in these variables: imputing changes nothing."))
else:
    lee(T(f"Faltaban datos en {int(rotas.sum())} de {n} filas ({f(100 * parte, 0)} %). Se rellenaron en {copias} copias y se unieron los resultados con las reglas de Rubin.", f"Data were missing in {int(rotas.sum())} of {n} rows ({f(100 * parte, 0)}%). They were filled in across {copias} copies, and the results were pooled with Rubin’s rules."))
    supuesto(T("Lo que falta, falta al azar (MAR)", "What is missing is missing at random (MAR)"), T("se supone que los huecos dependen solo de lo que sí está en la tabla. Con estos datos no se puede comprobar: razónalo, y añade variables que ayuden a predecir los huecos", "the gaps are assumed to depend only on what is in the table. These data cannot check it: argue for it, and add variables that help predict the gaps"), False)
    if juntos:
        supuesto(T("La imputación tiene en cuenta los grupos", "The imputation accounts for the groups"), T(f"no: rellena sin mirar «{nombre(juntos)}». Si los grupos son muy distintos entre sí, hace falta una imputación por niveles (en R, mice con 2l.pan)", f"no: it fills in without looking at “{nombre(juntos)}”. If the groups differ a lot, multilevel imputation is needed (in R, mice with 2l.pan)"), False)
    pide = max(5, math.ceil(100 * max(peor, 0)))
    supuesto(T("Copias suficientes", "Enough copies"), T(f"{copias}, y se pierde hasta el {f(100 * peor, 0)} % de la información" + ("" if copias >= pide else f": mejor {pide} o más, para que otra semilla dé lo mismo"), f"{copias}, with up to {f(100 * peor, 0)}% of the information lost" + ("" if copias >= pide else f": better {pide} or more, so that another seed gives the same")), copias >= pide)
    rh = {v: max(mezcladas(trazas[v][:, :, z]) for z in (0, 1)) for v in hay}
    malo = max(rh, key=rh.get)
    supuesto(T("Las copias se han mezclado", "The copies have mixed"), T(f"R̂ máximo {f(rh[malo])}, en «{nombre(malo)}»" + ("" if rh[malo] < 1.2 else ": pide más vueltas"), f"largest R̂ {f(rh[malo])}, in “{nombre(malo)}”" + ("" if rh[malo] < 1.2 else ": ask for more rounds")), rh[malo] < 1.2)
    mucho = [v for v in hay if d[v].isna().mean() > 0.5]
    if mucho:
        supuesto(T("Variables con más hueco que dato", "Variables with more gaps than data"), ", ".join(T(f"«{nombre(v)}» ({f(100 * d[v].isna().mean(), 0)} %)", f"“{nombre(v)}” ({f(100 * d[v].isna().mean(), 0)}%)") for v in mucho), False)
    lejos_ = [v for v in hay if ordinal(v) and d[v].isna().mean() > 0.25] if op["numeros"] == "pmm" else []
    if lejos_:
        supuesto(T("Personas parecidas suficientes", "Enough similar people"), T(f"falta más del 25 % en {', '.join(f'«{nombre(v)}»' for v in lejos_)}. Si faltan sobre todo los valores altos o los bajos, quedan pocas personas parecidas y los intervalos salen algo estrechos: repite con la regresión y compara", f"more than 25% is missing in {', '.join(f'“{nombre(v)}”' for v in lejos_)}. If mostly high or low values are missing, few similar people remain and the intervals come out slightly narrow: repeat with the regression and compare"), False)
    # lo que se puso en los huecos, frente a lo que había
    puesto = lambda v: np.concatenate([x[v][d[v].isna()].to_numpy(float) for x in tablas_])
    fil = [[nombre(v), int(d[v].isna().sum()), f(d[v].mean(), D := decimales(d[v].std())), f(d[v].std(), D), f((z := puesto(v)).mean(), D), f(z.std(), D)] if ordinal(v) else [nombre(v), int(d[v].isna().sum()), "—", "—", "—", "—"] for v in hay]
    tabla(T("Lo que se puso en los huecos", "What went into the gaps"), [T("Variable", "Variable"), T("Huecos", "Gaps"), T("M de lo que había", "Observed M"), T("DE de lo que había", "Observed SD"), T("M de lo puesto", "Imputed M"), T("DE de lo puesto", "Imputed SD")], fil,
          T(f"{copias} copias, {vueltas} vueltas, semilla {semilla}. Números: {'el valor de una persona parecida (5 candidatas)' if op['numeros'] == 'pmm' else 'regresión con su azar'}; categorías: regresión logística.", f"{copias} copies, {vueltas} rounds, seed {semilla}. Numbers: {'the value of a similar person (5 candidates)' if op['numeros'] == 'pmm' else 'regression with its noise'}; categories: logistic regression.") + (T(" También ayudan a predecir: ", " These also help to predict: ") + ", ".join(nombre(v) for v in ayudan) + "." if ayudan else ""))
    v = max((v for v in hay if ordinal(v)), key=rh.get, default=malo)
    S["graficos"].append({"tipo": "lineas", "titulo": T(f"Vueltas de «{nombre(v)}»: media de lo puesto, frente a la observada (en DE)", f"Rounds of “{nombre(v)}”: mean of what was filled in, against the observed one (in SD)"), "x": list(range(1, vueltas + 1)), "series": [{"nombre": T(f"Copia {c_ + 1}", f"Copy {c_ + 1}"), "valores": (trazas[v][c_, :, 0] - d[v].mean()) / (d[v].std() or 1) if ordinal(v) else trazas[v][c_, :, 0]} for c_ in range(min(5, copias))]})
S["apa"] += T(f" ({copias} copias imputadas; filas con huecos: {f(100 * parte, 0)} %).", f" ({copias} imputed copies; rows with gaps: {f(100 * parte, 0)}%).") if S["apa"] else ""
