modelo = P["opciones"]["modelo"]  # [{"nombre": …, "items": […]}, …]
vs = [v for x in modelo for v in x["items"]]
if any(len(x["items"]) < 2 for x in modelo) or (len(modelo) == 1 and len(vs) < 4):
    raise SystemExit(T("Cada factor necesita al menos 2 ítems, y 4 si es el único.", "Each factor needs at least 2 items, and 4 if it is the only one."))
if len(set(vs)) < len(vs):
    raise SystemExit(T("Un ítem está en dos factores. Aquí cada ítem va en uno.", "An item is in two factors. Here each item belongs to one."))
d = leer(vs)
X = d[vs].to_numpy(float)
n = len(X)
C = np.cov(X, rowvar=False, ddof=0)
if np.linalg.slogdet(C)[0] <= 0 or np.linalg.cond(np.corrcoef(X, rowvar=False)) > 1e10:
    raise SystemExit(T("Hay ítems que no varían o que repiten a otros.", "Some items do not vary or repeat others."))
r = ajustar(C, [[vs.index(v) for v in x["items"]] for x in modelo], n)
if not r["converge"]:
    supuesto(T("El cálculo llegó a una solución", "The calculation reached a solution"), T("no, o hay una varianza de error en cero: el modelo no encaja con estos datos", "no, or an error variance is zero: the model does not suit these data"), False)
tabla(T("Ajuste del modelo", "Model fit"), ["χ²", T("gl", "df"), "p", "CFI", "TLI", "RMSEA", T("IC 90 %", "90% CI"), "SRMR"], [[f(r["chi"]), r["gl"], p(r["p"]), cero(r["cfi"], 3), cero(r["tli"], 3), cero(r["rmsea"], 3), ic(*r["rmsea_ic"], 3, True), cero(r["srmr"], 3)]],
      T("Máxima verosimilitud con datos continuos y normales. Con ítems de pocas opciones conviene un estimador para datos ordinales (WLSMV): baja el guion de R.", "Maximum likelihood for continuous, normal data. For items with few options an estimator for ordinal data (WLSMV) is preferable: download the R script."))
z = [r["L"][i, j] / e if e else float("nan") for (i, j), e in zip(r["pos"], r["ee"])]
tabla(T("Cargas estandarizadas", "Standardised loadings"), [T("Factor", "Factor"), T("Ítem", "Item"), "λ", T("ET", "SE"), "z", "p", "R²"], [[modelo[j]["nombre"], nombre(vs[i]), cero(r["L"][i, j]), cero(e, 3), f(w), p(2 * stats.norm.sf(abs(w))), cero(r["L"][i, j] ** 2)] for ((i, j), e), w in zip(zip(r["pos"], r["ee"]), z)])
fi, alreves, ave = [], [], []
for j, x in enumerate(modelo):
    l = r["L"][[vs.index(v) for v in x["items"]], j]
    signo = 1 if (l > 0).sum() * 2 >= len(l) else -1
    alreves += [nombre(v) for v, k in zip(x["items"], l) if k * signo < 0]
    l = abs(l)  # como si los ítems al revés se hubieran invertido: si no, la fiabilidad saldría más baja de lo que es
    ave.append((l**2).mean())
    fi.append([x["nombre"], cero(l.sum() ** 2 / (l.sum() ** 2 + (1 - l**2).sum())), cero(ave[-1])])
tabla(T("Fiabilidad y validez convergente", "Reliability and convergent validity"), [T("Factor", "Factor"), T("Fiabilidad compuesta", "Composite reliability"), "AVE"], fi, T("Calculada con los ítems al revés ya invertidos.", "Computed with the reversed items already inverted.") if alreves else "")
if alreves:
    supuesto(T("Todos los ítems de cada factor van en la misma dirección", "All items of each factor point the same way"), T("al revés: ", "reversed: ") + ", ".join(alreves), False)
if len(modelo) > 1:
    tabla(T("Correlación entre factores", "Factor correlations"), [T("Par", "Pair"), "φ", T("IC 95 %", "95% CI")], [[f"{modelo[j]['nombre']} – {modelo[i]['nombre']}", cero(r["F"][i, j]), ic(max(-1, r["F"][i, j] - 1.96 * e), min(1, r["F"][i, j] + 1.96 * e), 2, True)] for (i, j), e in zip(r["pares"], r["ee_phi"])])
flojos = [f"{x['nombre']} ({cero(q)})" for x, q in zip(modelo, ave) if q < 0.5]
supuesto(T("Cada factor explica la mitad de sus ítems o más", "Each factor explains half of its items or more"), T("AVE por debajo de .50 en ", "AVE below .50 in ") + ", ".join(flojos) + T(". Es un criterio exigente (Fornell y Larcker, 1981)", ". It is a strict criterion (Fornell & Larcker, 1981)") if flojos else T("AVE de .50 o más en todos", "AVE of .50 or more in all"), not flojos)
iguales = []
if len(modelo) > 1:
    (i, j), fi_max = max(((q, abs(r["F"][q])) for q in r["pares"]), key=lambda q: q[1])
    iguales = [f"«{modelo[b]['nombre']}» {T('y', 'and')} «{modelo[a]['nombre']}» (φ = {cero(r['F'][a, b])})" for a, b in r["pares"] if abs(r["F"][a, b]) >= 0.85]
    comparten = [f"«{modelo[b]['nombre']}» {T('y', 'and')} «{modelo[a]['nombre']}»" for a, b in r["pares"] if r["F"][a, b] ** 2 > min(ave[a], ave[b])]
    supuesto(T("Los factores se distinguen entre sí", "The factors are distinct from each other"), T(f"la mayor correlación es φ = {cero(r['F'][i, j])}", f"the largest correlation is φ = {cero(r['F'][i, j])}") + (T("; desde .85 suele entenderse que miden lo mismo (Brown, 2015)", "; from .85 they are usually taken to measure the same thing (Brown, 2015)") if iguales else "") +
             (T("; comparten entre sí más de lo que alguno explica de sus ítems: ", "; they share more with each other than one of them explains of its items: ") + ", ".join(comparten) if comparten else ""), not iguales and not comparten)
res = sorted(((abs(r["resid"][i, j]), i, j) for i in range(len(vs)) for j in range(i)), reverse=True)[:5]
tabla(T("Lo que el modelo no recoge", "What the model misses"), [T("Par de ítems", "Item pair"), T("Correlación residual", "Residual correlation")], [[f"{nombre(vs[j])} – {nombre(vs[i])}", cero(r["resid"][i, j])] for _, i, j in res], T("Los cinco mayores. Por encima de .10 en valor absoluto, mira si los dos ítems dicen casi lo mismo.", "The five largest. Above .10 in absolute value, check whether the two items say almost the same."))
asim = [abs(stats.skew(X[:, i], bias=False)) for i in range(len(vs))]
pocas = min(len(np.unique(X[:, i])) for i in range(len(vs)))
supuesto(T("Ítems con suficientes opciones", "Items with enough options"), T(f"el que menos tiene usa {pocas}", f"the smallest number used is {pocas}"), pocas >= 5)
supuesto(T("Forma de los ítems", "Shape of the items"), T(f"asimetría máxima {f(max(asim))}", f"largest skewness {f(max(asim))}"), max(asim) < 2)
supuesto(T("Tamaño de la muestra", "Sample size"), T(f"{n} casos", f"{n} cases"), n >= 200)
S["crudo"] = {k: r[k] for k in ("chi", "gl", "p", "cfi", "tli", "rmsea", "rmsea_ic", "srmr", "ee")} | {"cargas": [r["L"][i, j] for i, j in r["pos"]], "phi": r["F"]}
if r["converge"]:
    lee(juicio(r)[1])
else:
    lee(T("El cálculo no llegó a una solución válida: estos índices no se interpretan ni se informan. Suele pasar con factores de 2 ítems que apenas se relacionan entre sí, con pocos casos o con un modelo que no corresponde a los datos.", "The calculation did not reach a valid solution: these indices are not to be interpreted or reported. It often happens with 2-item factors that are hardly related, with few cases, or with a model that does not suit the data."))
if iguales and r["converge"]:
    lee(T("Que ajuste no basta: apenas se distinguen ", "Good fit is not enough: these are hardly distinct: ") + "; ".join(iguales) + T(". Compara con un modelo que los una en un solo factor.", ". Compare with a model that merges them into one factor."))
if r["converge"]:
    lee(T("Esos valores orientan, no deciden: compara con otros modelos posibles y no cambies el modelo solo para que ajuste.", "Those values guide, they do not decide: compare with other plausible models, and do not change the model just to make it fit."))
S["apa"] = "" if not r["converge"] else f"χ²({r['gl']}) = {f(r['chi'])}, {pe(r['p'])}, CFI = {cero(r['cfi'], 3)}, TLI = {cero(r['tli'], 3)}, RMSEA = {cero(r['rmsea'], 3)}, {T('IC 90 %', '90% CI')} {ic(*r['rmsea_ic'], 3, True)}, SRMR = {cero(r['srmr'], 3)}."
