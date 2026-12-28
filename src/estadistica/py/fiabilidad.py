vs, inv = P["vars"], P["opciones"].get("invertidos", [])
if len(vs) < 3:
    raise SystemExit(T("Hacen falta al menos 3 ítems.", "At least 3 items are needed."))
d = leer(vs)
X = d[vs].to_numpy(float)
if (np.ptp(X, axis=0) == 0).any():
    raise SystemExit(T("Hay un ítem en el que todas las respuestas son iguales.", "One item has all its answers equal."))
if len(X) <= len(vs) + 1:
    raise SystemExit(T(f"Hay {len(X)} casos completos para {len(vs)} ítems: hacen falta más casos que ítems, y bastantes más para que la fiabilidad diga algo.", f"There are {len(X)} complete cases for {len(vs)} items: more cases than items are needed, and many more for the reliability to say anything."))
lo = float(P["opciones"].get("minimo", X.min()))
hi = float(P["opciones"].get("maximo", X.max()))
if inv and (X.min() < lo or X.max() > hi):
    raise SystemExit(T(f"Hay respuestas entre {f(X.min(), 0)} y {f(X.max(), 0)}, y dijiste que la escala va de {f(lo, 0)} a {f(hi, 0)}: así los ítems se invierten mal.", f"There are answers between {f(X.min(), 0)} and {f(X.max(), 0)}, and you said the scale goes from {f(lo, 0)} to {f(hi, 0)}: items would be reversed wrongly."))
for v in inv:
    X[:, vs.index(v)] = lo + hi - X[:, vs.index(v)]
n, k = X.shape


def alfa(Z):
    q = Z.shape[1]
    return q / (q - 1) * (1 - Z.var(axis=0, ddof=1).sum() / Z.sum(axis=1).var(ddof=1))


a = alfa(X)
F1, F2 = stats.f.ppf([0.975, 0.025], n - 1, (n - 1) * (k - 1))
bajo, alto = 1 - (1 - a) * F1, 1 - (1 - a) * F2
r = ajustar(np.cov(X, rowvar=False, ddof=0), [list(range(k))], n)
l, e = r["crudas"][:, 0], r["error"]
omega = l.sum() ** 2 / (l.sum() ** 2 + e.sum())
tot = X.sum(axis=1)
it = [np.corrcoef(X[:, i], tot - X[:, i])[0, 1] for i in range(k)]
tabla(T("Fiabilidad", "Reliability"), [T("Coeficiente", "Coefficient"), T("Valor", "Value"), T("IC 95 %", "95% CI")], [[T("ω de McDonald", "McDonald’s ω"), cero(omega), "—"], [T("α de Cronbach", "Cronbach’s α"), cero(a), ic(bajo, alto, 2, True)]],
      T(f"{k} ítems, {n} casos. ω sale de un modelo de un factor; el intervalo de α es el de Feldt.", f"{k} items, {n} cases. ω comes from a one-factor model; the interval of α is Feldt’s."))
sin = [alfa(np.delete(X, i, axis=1)) for i in range(k)]
tabla(T("Los ítems", "The items"), [T("Ítem", "Item"), "M", T("DE", "SD"), T("Correlación con el resto", "Correlation with the rest"), T("Carga", "Loading"), T("α sin él", "α without it")], [[nombre(v) + (T(" (invertido)", " (reversed)") if v in inv else ""), f(X[:, i].mean()), f(X[:, i].std(ddof=1)), cero(it[i]), cero(r["L"][i, 0]), cero(sin[i])] for i, v in enumerate(vs)])
malos = [nombre(vs[i]) for i in range(k) if it[i] < 0]
flojos = [nombre(vs[i]) for i in range(k) if 0 <= it[i] < 0.3]
supuesto(T("Todos los ítems van en la misma dirección", "All items point the same way"), T("sí", "yes") if not malos else T("al revés: ", "reversed: ") + ", ".join(malos), not malos)
uno, ajuste = juicio(r)
sueltos = stats.chi2.sf(r["chi0"], k * (k - 1) // 2) >= 0.05  # ni siquiera se distinguen de ítems sin relación
porque = T("con 3 ítems un factor siempre encaja", "with 3 items one factor always fits") if k == 3 else T("los ítems apenas se relacionan", "the items are hardly related") if sueltos else ""
supuesto(T("Un solo factor", "One single factor"), T("no se puede comprobar: ", "cannot be checked: ") + porque if porque else f"CFI = {cero(r['cfi'])}, RMSEA = {cero(r['rmsea'], 3)}, SRMR = {cero(r['srmr'])}", uno and not porque)
S["crudo"] = {"alfa": a, "bajo": bajo, "alto": alto, "omega": omega, "item_resto": it, "sin": sin}
lee(T(f"La consistencia interna es ω = {cero(omega)} y α = {cero(a)}.", f"Internal consistency is ω = {cero(omega)} and α = {cero(a)}."))
if a <= 0:
    lee(T("Una α de cero o negativa no se interpreta como fiabilidad: los ítems no van juntos, o hay alguno al revés sin invertir.", "An α of zero or below is not read as reliability: the items do not go together, or some reverse-worded item was not reversed."))
if porque:
    lee(T("ω supone que los ítems miden una sola cosa, y aquí queda sin comprobar: ", "ω assumes that the items measure a single thing, and that remains unchecked here: ") + porque + ".")
elif not uno:
    lee(T("ω supone un solo factor. ", "ω assumes a single factor. ") + ajuste)
if malos:
    lee(T("Parece que hay ítems redactados al revés que no se han invertido: ", "Some items seem reverse-worded and not reversed: ") + ", ".join(malos) + ".")
if flojos:
    lee(T("Se relacionan poco con el resto: ", "Weakly related to the rest: ") + ", ".join(flojos) + ".")
lee(T("Una fiabilidad alta no demuestra que la escala mida un solo rasgo ni que mida lo que dice.", "High reliability does not prove that the scale measures a single trait, or what it claims to."))
S["apa"] = f"ω = {cero(omega)}, α = {cero(a)}, {T('IC 95 %', '95% CI')} {ic(bajo, alto, 2, True)}."
