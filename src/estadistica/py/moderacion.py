# Moderación: ¿cambia con «m» lo que «x» se asocia con «y»? Un modelo lineal con el producto de los dos.
from scipy import optimize

y, x, m, cov = P["dependiente"], P["independiente"], P["moderador"], P["vars"]
robusto = P["opciones"].get("errores", "hc3") == "hc3"
d = leer([y, x, m] + cov)
Y = d[y].to_numpy(float)
if not np.ptp(Y):
    raise SystemExit(T(f"«{nombre(y)}» vale lo mismo en todos los casos: no hay nada que explicar.", f"“{nombre(y)}” has the same value in every case: there is nothing to explain."))
for v in (x, m):
    if d[v].nunique() < 2:
        raise SystemExit(T(f"«{nombre(v)}» vale lo mismo en todas las filas completas.", f"“{nombre(v)}” has the same value in every complete row."))
# lo que tiene dos valores se trata como dos grupos aunque sea numérico: «una desviación típica más» ahí no existe
en_grupos = lambda v: P["variables"][v]["tipo"] not in ("numerica", "ordinal") or d[v].nunique() == 2
por_grupos, x_dos = en_grupos(m), en_grupos(x)
nx = ordenados(d[x].unique())
if x_dos and len(nx) > 2:
    raise SystemExit(T(f"«{nombre(x)}» tiene {len(nx)} categorías. Ponla en «Lo que cambia esa relación» y pasa aquí la otra: la interacción es la misma vista desde el otro lado.", f"“{nombre(x)}” has {len(nx)} categories. Put it in “What changes that relationship” and move the other one here: the interaction is the same seen from the other side."))
grupos = ordenados(d[m].unique()) if por_grupos else []
for g in grupos:
    q = d.loc[d[m] == g, x]
    if len(q) < 3 or q.nunique() < 2:
        raise SystemExit(T(f"En «{nombre(m)}: {valor(m, g)}» hay {len(q)} {'caso' if len(q) == 1 else 'casos'} y {q.nunique()} {'valor' if q.nunique() == 1 else 'valores'} de «{nombre(x)}»: no da para calcular ahí su relación. Une categorías en «Variables».", f"In “{nombre(m)}: {valor(m, g)}” there {'is' if len(q) == 1 else 'are'} {len(q)} {'case' if len(q) == 1 else 'cases'} and {q.nunique()} {'value' if q.nunique() == 1 else 'values'} of “{nombre(x)}”: not enough to compute the relationship there. Merge categories in “Variables”."))
# centrados en su media: así el coeficiente de cada uno se lee para una persona media del otro
media_x, media_m = 0.0 if x_dos else d[x].mean(), 0.0 if por_grupos else d[m].mean()
Xc = (d[x] == nx[1]).to_numpy(float) if x_dos else d[x].to_numpy(float) - media_x
Mc = np.column_stack([(d[m] == g).to_numpy(float) for g in grupos[1:]]) if por_grupos else (d[m].to_numpy(float) - media_m)[:, None]
q = Mc.shape[1]
C, nom_c = np.empty((len(d), 0)), []
if cov:
    C, nom_c, _ = matriz(d, cov)
    C = C - C.mean(0)
X = np.column_stack([Xc, Mc, Xc[:, None] * Mc, C])
n, k = X.shape
gl = n - k - 1
if gl < 2:
    raise SystemExit(T("Hay muy pocos casos para tantos predictores.", "Too few cases for this many predictors."))
if (X.std(0) == 0).any() or np.linalg.matrix_rank((X - X.mean(0)) / X.std(0)) < k:
    raise SystemExit(T("Dos predictores dicen lo mismo (uno se calcula a partir de otros): quita uno.", "Two predictors say the same (one can be computed from others): remove one."))


def ajustar(X):
    X1, e = con_constante(X)
    base = sm.OLS(Y, X1).fit()
    return base, base.get_robustcov_results("HC3", use_t=True) if robusto else base, e


base, r, e = ajustar(X)
if base.rsquared > 1 - 1e-12:
    raise SystemExit(T(f"El modelo acierta «{nombre(y)}» sin ningún error: seguramente se calcula a partir de las otras variables. No hay nada que probar.", f"The model hits “{nombre(y)}” with no error at all: it is probably computed from the other variables. There is nothing to test."))
b, V = np.asarray(r.params) / e, np.asarray(r.cov_params()) / np.outer(e, e)
sin = sm.OLS(Y, con_constante(np.delete(X, range(1 + q, 1 + 2 * q), axis=1))[0]).fit()
de_int = np.arange(2 + q, 2 + 2 * q)  # dónde están los productos, contando la constante
Vi, tc = np.asarray(r.cov_params())[np.ix_(de_int, de_int)], stats.t.ppf(0.975, gl)
F = float(np.asarray(r.params)[de_int] @ np.linalg.solve(Vi, np.asarray(r.params)[de_int]) / q)
pF = float(stats.f.sf(F, q, gl))
dR2 = max(0.0, base.rsquared - sin.rsquared)
f2 = dR2 / (1 - base.rsquared) if base.rsquared < 1 else float("nan")


def suma(L):
    # Una combinación de coeficientes: valor, error, intervalo, t y p.
    v, s = float(L @ b), math.sqrt(max(0.0, float(L @ V @ L)))
    t = v / s if s else float("nan")
    return v, s, v - tc * s, v + tc * s, t, 2 * stats.t.sf(abs(t), gl)


def linea(xc, mc, efecto=False):
    # El vector del efecto de «x» en un punto del moderador, o el del valor esperado de «y».
    return np.concatenate([[0.0 if efecto else 1.0, 1.0 if efecto else xc], np.zeros(q) if efecto else mc, np.asarray(mc) * (1.0 if efecto else xc), np.zeros(C.shape[1])])


# dónde se mira: en cada grupo, o a una desviación típica por debajo, en la media y a una por encima
sm_, sx = d[m].std(ddof=1) if not por_grupos else 0, d[x].std(ddof=1) if not x_dos else 0
tres = [T("−1 DE", "−1 SD"), T("Media", "Mean"), T("+1 DE", "+1 SD")]
if por_grupos:
    donde = [(valor(m, g), None, np.eye(len(grupos))[i][1:]) for i, g in enumerate(grupos)]
else:
    donde = [(t, media_m + s, np.array([s])) for t, s in zip(tres, (-sm_, 0.0, sm_))]
en_x = [(valor(x, v), None, float(i)) for i, v in enumerate(nx)] if x_dos else [(t, media_x + s, s) for t, s in zip(tres, (-sx, 0.0, sx))]
efectos = [suma(linea(0, mc, True)) for _, _, mc in donde]
Dm, Dx, Dy = decimales(sm_), decimales(sx), decimales(Y.std(ddof=1))

que_x = f"{nombre(x)}: {valor(x, nx[1])} ({T('frente a', 'vs')} {valor(x, nx[0])})" if x_dos else nombre(x)
que_m = [f"{nombre(m)}: {valor(m, g)} ({T('frente a', 'vs')} {valor(m, grupos[0])})" for g in grupos[1:]] if por_grupos else [nombre(m)]
nom = [que_x, *que_m, *(f"{que_x} × {w}" for w in que_m), *nom_c]
coefs = [suma(np.eye(k + 1)[i]) for i in range(k + 1)]
fila = lambda z: [coef(z[0]), coef(z[1]), ic_coef(z[2], z[3]), f(z[4]), p(z[5])]
centradas = " ".join([T(f"El coeficiente de «{nombre(x)}» es su efecto {'en «' + valor(m, grupos[0]) + '»' if por_grupos else 'para alguien con la media de «' + nombre(m) + '»'}, no uno general.", f"The coefficient of “{nombre(x)}” is its effect {'in “' + valor(m, grupos[0]) + '”' if por_grupos else 'for someone at the mean of “' + nombre(m) + '”'}, not an overall one."), T("A los números se les resta su media.", "Numbers are centred on their mean.") if not (x_dos and por_grupos and not cov) else "", T("Errores típicos robustos (HC3).", "Robust standard errors (HC3).") if robusto else T("Errores típicos clásicos.", "Classic standard errors.")]).replace("  ", " ")
F_dice = f"F({q}, {gl}) = {f(F)}"
tabla(T("La interacción", "The interaction"), ["n", T("R² sin ella", "R² without it"), T("R² con ella", "R² with it"), "ΔR²", "f²", "F", "p"], [[n, cero(sin.rsquared, 3), cero(base.rsquared, 3), cero(dR2, 3), cero(f2, 3), F_dice, p(pF)]],
      T("Compara el modelo con el producto y sin él.", "It compares the model with the product and without it.") + (T(" F robusta (HC3), como los errores típicos.", " Robust F (HC3), like the standard errors.") if robusto else ""))
tabla(T("Coeficientes", "Coefficients"), [T("Predictor", "Predictor"), "b", T("ET", "SE"), T("IC 95 %", "95% CI"), "t", "p"], [[t, *fila(z)] for t, z in zip([T("(Constante)", "(Intercept)"), *nom], coefs)], centradas)
tabla(T(f"Efecto de «{nombre(x)}» según «{nombre(m)}»", f"Effect of “{nombre(x)}” by “{nombre(m)}”"), [nombre(m)] + (["n"] if por_grupos else [T("Valor", "Value")]) + ["b", T("ET", "SE"), T("IC 95 %", "95% CI"), "t", "p"],
      [[t, int((d[m] == g).sum()) if por_grupos else f(v, Dm), *fila(z)] for (t, v, _), z, g in zip(donde, efectos, grupos or tres)],
      (T(f"b es la diferencia en «{nombre(y)}» entre «{valor(x, nx[1])}» y «{valor(x, nx[0])}».", f"b is the difference in “{nombre(y)}” between “{valor(x, nx[1])}” and “{valor(x, nx[0])}”.") if x_dos else T(f"b es el cambio esperado en «{nombre(y)}» por cada unidad más de «{nombre(x)}».", f"b is the expected change in “{nombre(y)}” for each extra unit of “{nombre(x)}”.")))
if len(grupos) > 2:
    pares = [(f"{valor(m, grupos[j])} − {valor(m, grupos[i])}", suma(linea(0, donde[j][2], True) - linea(0, donde[i][2], True))) for i in range(len(grupos)) for j in range(i + 1, len(grupos))]
    aj = holm([z[5] for _, z in pares])
    tabla(T("Entre qué grupos cambia ese efecto", "Between which groups the effect changes"), [T("Par", "Pair"), T("Diferencia de b", "Difference in b"), T("ET", "SE"), T("IC 95 %", "95% CI"), "t", "p", T("p de Holm", "Holm’s p")], [[t, *fila(z), p(h)] for (t, z), h in zip(pares, aj)], T("Usa la p de Holm: corrige por hacer varias comparaciones. Los intervalos no están corregidos.", "Use Holm’s p: it corrects for multiple comparisons. Intervals are not corrected."))
S["crudo"] = {"b": b, "et": [z[1] for z in coefs], "R2": base.rsquared, "dR2": dR2, "f2": f2, "F": F, "p": pF, "gl": gl, "efectos": [z[0] for z in efectos], "et_efectos": [z[1] for z in efectos], "p_efectos": [z[5] for z in efectos]}

# Johnson-Neyman: entre qué valores del moderador el efecto de «x» se distingue de cero
tramos = []
if not por_grupos:
    menor, mayor = d[m].min(), d[m].max()
    b1, b3 = b[1], b[3] * sm_  # con el moderador en desviaciones típicas
    v1, v13, v3 = V[1, 1], V[1, 3] * sm_, V[3, 3] * sm_**2
    raices = np.roots([b3**2 - tc**2 * v3, 2 * (b1 * b3 - tc**2 * v13), b1**2 - tc**2 * v1])
    cortes = sorted(float(z.real) * sm_ + media_m for z in raices if abs(z.imag) < 1e-9)
    puntos = [menor, *(c for c in cortes if menor < c < mayor), mayor]
    for desde, hasta in zip(puntos, puntos[1:]):
        dentro = d[m].between(desde, hasta, inclusive="both" if hasta == mayor else "left").sum()
        tramos.append((desde, hasta, int(dentro), suma(linea(0, [(desde + hasta) / 2 - media_m], True))[5] < 0.05, suma(linea(0, [desde - media_m], True)), suma(linea(0, [hasta - media_m], True))))
    tabla("Johnson-Neyman", [T(f"{nombre(m)}: desde", f"{nombre(m)}: from"), T("hasta", "to"), T("Casos", "Cases"), T("b en esos dos valores", "b at those two values"), T("¿Se distingue de cero?", "Distinct from zero?")],
          [[f(a, Dm), f(z, Dm), f"{c} ({f(100 * c / n, 0)}{T(' %', '%')})", T(f"de {coef(u[0])} a {coef(w[0])}", f"from {coef(u[0])} to {coef(w[0])}"), T("sí", "yes") if s else "no"] for a, z, c, s, u, w in tramos],
          T(f"Todo el rango observado de «{nombre(m)}», partido donde el efecto de «{nombre(x)}» pasa a distinguirse de cero al 5 %. Cada punto se prueba por separado, sin corregir por mirar muchos.", f"The whole observed range of “{nombre(m)}”, split where the effect of “{nombre(x)}” becomes distinct from zero at 5%. Each point is tested on its own, without correcting for looking at many."))
    S["crudo"]["jn"] = cortes
previstos = [[suma(linea(xc, mc)) for _, _, xc in en_x] for _, _, mc in donde]
tabla(T(f"«{nombre(y)}» esperado", f"Expected “{nombre(y)}”"), [nombre(m), nombre(x)] + ([] if x_dos else [T("Valor", "Value")]) + [T("Esperado", "Expected"), T("IC 95 %", "95% CI")],
      [[a, t] + ([] if x_dos else [f(v, Dx)]) + [f(z[0], Dy), ic(z[2], z[3], Dy)] for (a, _, _), zs in zip(donde, previstos) for (t, v, _), z in zip(en_x, zs)], T("Son los puntos de la primera gráfica.", "These are the points of the first chart.") + (T(" Con las covariables en su media.", " With covariates at their mean.") if cov else ""))
S["graficos"].append({"tipo": "rectas", "titulo": T(f"«{nombre(y)}» según «{nombre(x)}», por «{nombre(m)}»", f"“{nombre(y)}” by “{nombre(x)}”, for “{nombre(m)}”"), "x": [z for _, _, z in en_x] if x_dos else [v for _, v, _ in en_x], **({"rotulos": [t for t, _, _ in en_x]} if x_dos else {}), "series": [{"nombre": t if por_grupos else f"{nombre(m)}: {t}", "valores": [z[0] for z in zs]} for (t, _, _), zs in zip(donde, previstos)], "ejes": [nombre(x), nombre(y)]})
if por_grupos:
    S["graficos"].append({"tipo": "intervalos", "titulo": T(f"Efecto de «{nombre(x)}» en cada grupo", f"Effect of “{nombre(x)}” in each group"), "nombres": [t for t, _, _ in donde], "valores": [z[0] for z in efectos], "bajo": [z[2] for z in efectos], "alto": [z[3] for z in efectos], "referencia": 0})
else:
    eje = np.linspace(menor, mayor, 25)
    curva = [suma(linea(0, [v - media_m], True)) for v in eje]
    S["graficos"].append({"tipo": "rectas", "titulo": T(f"Efecto de «{nombre(x)}» a lo largo de «{nombre(m)}»", f"Effect of “{nombre(x)}” along “{nombre(m)}”"), "x": eje, "series": [{"nombre": T("Efecto", "Effect"), "valores": [z[0] for z in curva]}], "banda": {"nombre": T("IC 95 %", "95% CI"), "bajo": [z[2] for z in curva], "alto": [z[3] for z in curva]}, "referencia": 0, "cortes": puntos[1:-1], "ejes": [nombre(m), T(f"Efecto de «{nombre(x)}» (b)", f"Effect of “{nombre(x)}” (b)")]})

# comprobaciones
bp = sm.stats.diagnostic.het_breuschpagan(base.resid, con_constante(X)[0])
supuesto(T("Dispersión constante", "Constant spread"), f"Breusch-Pagan: {pe(bp[1])}" + (T(". Los errores robustos lo resuelven", ". Robust errors handle it") if robusto and bp[1] < 0.05 else ""), bp[1] >= 0.05 or robusto)
forma(base.resid, T("los residuos", "the residuals"))
cook = base.get_influence().cooks_distance[0]
if not np.isfinite(cook).all():
    supuesto(T("Casos que pesan demasiado", "Overly influential cases"), T(f"la fila completa {int(np.argmin(np.isfinite(cook))) + 1} fija ella sola un coeficiente", f"complete row {int(np.argmin(np.isfinite(cook))) + 1} alone determines a coefficient"), False)
else:
    supuesto(T("Casos que pesan demasiado", "Overly influential cases"), T(f"distancia de Cook máxima {f(cook.max())}, en la fila completa {int(cook.argmax()) + 1}", f"largest Cook’s distance {f(cook.max())}, at complete row {int(cook.argmax()) + 1}"), cook.max() < 1)
# una curva puede hacerse pasar por interacción si los dos predictores van juntos (Ganzach, 1997)
cambia = False
curvas = [z**2 for z, dos in ((Xc, x_dos), (Mc[:, 0], por_grupos)) if not dos]
if curvas:
    X2 = np.column_stack([X, *curvas])
    if n - X2.shape[1] - 1 >= 2 and (X2.std(0) > 0).all() and np.linalg.matrix_rank((X2 - X2.mean(0)) / X2.std(0)) == X2.shape[1]:
        r2 = ajustar(X2)[1]
        bi, Vj = np.asarray(r2.params)[de_int], np.asarray(r2.cov_params())[np.ix_(de_int, de_int)]
        p2 = float(stats.f.sf(bi @ np.linalg.solve(Vj, bi) / q, q, n - X2.shape[1] - 1))
        S["crudo"]["p_con_curvas"] = p2
        cambia = (p2 < 0.05) != (pF < 0.05)
        supuesto(T("Que no sea una curva", "Not just a curve"), T(f"con los cuadrados en el modelo, la interacción tiene {pe(p2)}", f"with the squares in the model, the interaction has {pe(p2)}") + (T(": la conclusión cambia, así que mira si la relación es una recta", ": the conclusion changes, so check whether the relationship is a straight line") if cambia else ""), not cambia)
if por_grupos:
    pocos_casos(int(d[m].value_counts().min()))
    lejos = [valor(m, g) for g in grupos if not x_dos and (d.loc[d[m] == g, x].min() > media_x - sx or d.loc[d[m] == g, x].max() < media_x + sx)]
    if lejos:
        supuesto(T("Rectas dentro de los datos", "Lines within the data"), T(f"en {', '.join(f'«{g}»' for g in lejos)} nadie llega a alguno de los extremos de «{nombre(x)}» que se dibujan: parte de su recta es una suposición", f"in {', '.join(f'“{g}”' for g in lejos)} nobody reaches some of the ends of “{nombre(x)}” that are drawn: part of the line is an assumption"), False)
else:
    fuera_ = [t for t, v, _ in donde if not menor <= v <= mayor]
    if fuera_:
        supuesto(T("Rectas dentro de los datos", "Lines within the data"), T(f"nadie llega a {' ni a '.join(fuera_)} de «{nombre(m)}»: ese efecto es una suposición. Fíate de Johnson-Neyman", f"nobody reaches {' or '.join(fuera_)} of “{nombre(m)}”: that effect is an assumption. Rely on Johnson-Neyman"), False)
# lo menor que esta muestra puede ver: la F no central con λ = f²·n. La mediana de lo publicado es f² = .002 (Aguinis y otros, 2005)
minimo = optimize.brentq(lambda z: stats.ncf.sf(stats.f.ppf(0.95, q, gl), q, gl, z * n) - 0.8, 1e-9, 1e4) if gl > 1 else float("nan")
S["crudo"]["f2_minimo"] = minimo
supuesto(T("Potencia", "Power"), T(f"con {n} casos solo se detectan con un 80 % de probabilidad interacciones de f² = {cero(minimo, 3)} o más. Las publicadas suelen ser menores de .02", f"with {n} cases only interactions of f² = {cero(minimo, 3)} or more are detected with 80% probability. Published ones are usually below .02"), minimo <= 0.02)

# lectura
si = pF < 0.05
lee(T(f"El efecto de «{nombre(x)}» sobre «{nombre(y)}» cambia según «{nombre(m)}»: se descarta que sea el mismo (al 5 %). La interacción añade un {f(100 * dR2, 1)} % de varianza explicada.", f"The effect of “{nombre(x)}” on “{nombre(y)}” changes with “{nombre(m)}”: these data rule out it being the same (at 5%). The interaction adds {f(100 * dR2, 1)}% of explained variance.") if si
    else T(f"Con estos datos no se puede afirmar que el efecto de «{nombre(x)}» cambie según «{nombre(m)}». No significa que sea el mismo: las interacciones necesitan muchos más casos que un efecto simple.", f"These data do not show that the effect of “{nombre(x)}” changes with “{nombre(m)}”. That does not mean it is the same: interactions need many more cases than a simple effect."))
if cambia and si:
    lee(T("Pero esa interacción desaparece si se admite que la relación sea una curva. Puede que lo que hay sea eso y no una moderación: mira la nube de puntos antes de contarla como hallazgo.", "But that interaction disappears if the relationship is allowed to be a curve. That may be what there is, and not moderation: look at the scatter plot before reporting it as a finding."))
for (t, _, _), z in zip(donde, efectos):
    en_t = f"«{t}»" if por_grupos else T(f"«{nombre(m)}» en {'su media' if t == tres[1] else t}", f"“{nombre(m)}” at {'its mean' if t == tres[1] else t}")
    lee(T(f"Con {en_t}, b = {coef(z[0])}, IC 95 % {ic_coef(z[2], z[3])}{'' if z[5] < 0.05 else ': no se distingue de cero'}.", f"With {en_t.replace('«', '“').replace('»', '”')}, b = {coef(z[0])}, 95% CI {ic_coef(z[2], z[3])}{'' if z[5] < 0.05 else ': not distinct from zero'}."))
if not si and len({z[5] < 0.05 for z in efectos}) == 2:
    lee(T("Que un efecto se distinga de cero en un punto y en otro no, no prueba que sean distintos entre sí: eso lo dice la prueba de la interacción.", "An effect being distinct from zero at one point and not at another does not prove that they differ from each other: that is what the interaction test tells."))
if tramos:
    vale = [z for z in tramos if z[3]]
    entre = lambda z: T(f"por encima de {f(z[0], Dm)}", f"above {f(z[0], Dm)}") if z[1] == mayor else T(f"por debajo de {f(z[1], Dm)}", f"below {f(z[1], Dm)}") if z[0] == menor else T(f"entre {f(z[0], Dm)} y {f(z[1], Dm)}", f"between {f(z[0], Dm)} and {f(z[1], Dm)}")
    if len(vale) == len(tramos):
        lee(T(f"El efecto de «{nombre(x)}» se distingue de cero en todo el rango observado de «{nombre(m)}» (de {f(menor, Dm)} a {f(mayor, Dm)}).", f"The effect of “{nombre(x)}” is distinct from zero across the whole observed range of “{nombre(m)}” ({f(menor, Dm)} to {f(mayor, Dm)})."))
    elif vale:
        lee(T(f"El efecto de «{nombre(x)}» se distingue de cero con «{nombre(m)}» {T(' y ', ' and ').join(entre(z) for z in vale)}: {sum(z[2] for z in vale)} de los {n} casos.", f"The effect of “{nombre(x)}” is distinct from zero with “{nombre(m)}” {T(' y ', ' and ').join(entre(z) for z in vale)}: {sum(z[2] for z in vale)} of the {n} cases."))
    else:
        lee(T(f"El efecto de «{nombre(x)}» no se distingue de cero en ningún punto del rango observado de «{nombre(m)}».", f"The effect of “{nombre(x)}” is not distinct from zero anywhere in the observed range of “{nombre(m)}”."))
escala(nom, b[1:])
lee(T("Es una asociación que cambia, no una causa. Cuál de los dos es el que «modera» no lo deciden los datos: la interacción es la misma vista desde el otro.", "This is an association that changes, not a cause. Which of the two is the one that “moderates” is not decided by the data: the interaction is the same seen from the other side."))
extremos = list(zip(donde, efectos)) if por_grupos and len(donde) < 4 else [(donde[0], efectos[0]), (donde[-1], efectos[-1])]
S["apa"] = f"ΔR² = {cero(dR2, 3)}, {F_dice}, {pe(pF)}{T(', con errores robustos (HC3)', ', with robust (HC3) errors') if robusto else ''}. " + "; ".join(f"{t if por_grupos else nombre(m) + ' ' + t}: b = {coef(z[0])}, {T('IC 95 %', '95% CI')} {ic_coef(z[2], z[3])}, {pe(z[5])}" for (t, _, _), z in extremos) + "."
