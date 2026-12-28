# Ecuaciones estructurales: el modelo de medida y las regresiones entre factores y variables, a la vez.
empieza = time.time()
eq = P["opciones"]["ecuaciones"]
robusto = P["opciones"].get("estimador", "mlr") == "mlr"
fiml = P["opciones"].get("faltan", "fuera") == "fiml"
B = int(P["opciones"].get("remuestras", 0))
vs = eq["variables"]
d = leer(vs, completos=not fiml)
X = d[vs].to_numpy(float)
if fiml:
    X = X[~np.isnan(X).all(1)]
    S["n"], S["fuera"] = len(X), len(d) - len(X)
huecos = bool(np.isnan(X).any())
comprobar_datos(X, vs)
n, q = X.shape
plano = Plano(eq, vs, fijas=not fiml)
nom = lambda x: nombre(x) if x in P["variables"] else x
dv = np.nanstd(X, axis=0)
esc = plano.escalas(dv)
quietas = np.array([vs.index(v) for v in plano.quietas], int)
M = Modelo(q, len(plano.nodos), [Grupo(X / dv, plano.casillas(), quietas)], esc, plano.npar, fiml or plano.medias)
g = M.grupos[0]
ref = referencia(q, M.grupos, dv, robusto, [vs.index(v) for v in plano.ovx], fiml or plano.medias)
gl = ref["npar"] - M.npar
(mu_, C_), = ref["mc"]
inicio = lambda *a: plano.comienzo(mu_ * dv, C_ * np.outer(dv, dv), esc, *a)
de_fila = lambda z: {"=~": "{} =~ {}", "~": "{} ~ {}", "~~": "{} ~~ {}", "~1": "{} ~ 1"}[plano.filas[z][1]].format(plano.filas[z][0], plano.filas[z][2])
sobra, cuales = M.rango(inicio())
if gl < 0 or sobra:
    quienes = [de_fila(z) for z, r_ in enumerate(plano.filas) if r_[3] in set(cuales)][:8] if sobra else []
    raise SystemExit(T(f"El modelo no está identificado: pide {M.npar} parámetros y los datos dan {ref['npar']} cifras" if gl < 0 else "El modelo no está identificado: hay valores distintos que ajustarían igual", f"The model is not identified: it asks for {M.npar} parameters and the data provide {ref['npar']} figures" if gl < 0 else "The model is not identified: different values would fit equally well") +
                     (T(". No se pueden separar: ", ". These cannot be told apart: ") + "; ".join(quienes) if quienes else "") + T(". Quita alguna flecha, fija algún valor (1*x) o usa tres variables o más en cada factor.", ". Remove an arrow, fix a value (1*x), or use three or more variables per factor."))
for intento in ((), (0.5, 0.8), (0.3, 0.3), (1.2, 0.2)):
    r = estimar(M, inicio(*intento), ref, robusto, huecos, fiml or plano.medias)
    if r["llego"]:
        break
if not r["llego"]:
    raise SystemExit(T("El cálculo no llegó a una solución: el modelo no encaja con estos datos, o hay muy pocos casos para él. Prueba con un modelo más sencillo, empezando por los factores sin las flechas entre ellos.", "The calculation did not reach a solution: the model does not suit these data, or there are too few cases for it. Try a simpler model, starting with the factors and no arrows between them."))
t, V, x = r["t"], r["V"], r["indices"]
et = np.sqrt(np.maximum(np.diag(V), 0))

# ---------------------------------------------------------------- efectos indirectos
efectos = []  # (nombre, clase, recorridos: los números de sus filas)
for e in eq["efectos"]:
    (a, b_), c = (nom(e["de"]), nom(e["a"])), e["caminos"]
    efectos.append((" → ".join([a] + [nom(plano.filas[z][0]) for z in c[0]]) if e["clase"] == "uno" else T(f"Todo lo indirecto: {a} → {b_}", f"Total indirect: {a} → {b_}") if e["clase"] == "indirecto" else T(f"Efecto total: {a} → {b_}", f"Total effect: {a} → {b_}"), e["clase"], c))
suma = lambda v, cs: sum(math.prod(v[z] for z in c) for c in cs)


def definidos(t):
    v = plano.valores(t)
    de = {r_[5]: v[z] for z, r_ in enumerate(plano.filas) if r_[5]}
    sale = []
    for y in eq["define"]:
        de[y["nombre"]] = calcular_definido(y["rpn"], de)
        sale.append(de[y["nombre"]])
    return [suma(v, c) for *_, c in efectos] + sale


def derivados(t):
    s = plano.estandar(M, t, g)
    return np.concatenate([plano.valores(t), s, definidos(t), [suma(s, c) for *_, c in efectos]])


J = jacobiano(derivados, t, et)
todo = derivados(t)
errores = np.sqrt(np.maximum(0, np.einsum("ij,jk,ik->i", J, V, J)))
F_, E_ = len(plano.filas), len(efectos) + len(eq["define"])
b, bs, ef = todo[:F_], todo[F_ : 2 * F_], todo[2 * F_ : 2 * F_ + E_]
eb, ebs, eef = errores[:F_], errores[F_ : 2 * F_], errores[2 * F_ : 2 * F_ + E_]
bajo, alto = ef - 1.959964 * eef, ef + 1.959964 * eef
hechas = 0
if B and E_:
    azar, muestras = np.random.default_rng(20260101), []
    for i in range(B):
        g.resumir(np.bincount(azar.integers(0, n, n), minlength=n).astype(float))
        tb, _, bien = M.ajustar(t, vueltas=80, tope=1e-9)
        if bien:
            muestras.append(definidos(tb))
        if time.time() - empieza > 170:
            B = i + 1
            break
    g.resumir(None)
    hechas = len(muestras)
    if hechas >= 100:
        bajo, alto = np.percentile(np.array(muestras), [2.5, 97.5], axis=0)
        eef = np.std(np.array(muestras), axis=0, ddof=1)

# ---------------------------------------------------------------- lo que se enseña
raras = [nom(r_[0]) for z, r_ in enumerate(plano.filas) if r_[1] == "~~" and r_[0] == r_[2] and r_[3] is not None and b[z] < 0]
pasadas = [f"{nom(r_[0])} – {nom(r_[2])}" for z, r_ in enumerate(plano.filas) if r_[1] == "~~" and r_[0] != r_[2] and r_[3] is not None and abs(bs[z]) > 1]
vale = not raras and not pasadas
z_de = lambda v, e: v / e if e > 0 else float("nan")
p_de = lambda v, e: 2 * stats.norm.sf(abs(z_de(v, e)))
filas_ajuste = [[T("Sin corregir", "Uncorrected"), f(x["chi"]), gl, p(x["p"]), cero(x["cfi"], 3), cero(x["tli"], 3), cero(x["rmsea"], 3), ic(*x["rmsea_ic"], 3, True), cero(x["srmr"], 3)]]
sufijo = ""
if "cfi_r" in x:
    sufijo = "_r"
    filas_ajuste.insert(0, [T("**Robusto**", "**Robust**"), f(x["chi_c"]), gl, p(x["p_c"]), cero(x["cfi" + sufijo], 3), cero(x["tli" + sufijo], 3), cero(x["rmsea" + sufijo], 3), ic(*x["rmsea" + sufijo + "_ic"], 3, True), cero(x["srmr"], 3)])
nota = T("Máxima verosimilitud con errores y ji cuadrado robustos (MLR, Yuan y Bentler)", "Maximum likelihood with robust errors and chi-square (MLR, Yuan & Bentler)") if robusto else T("Máxima verosimilitud, que supone datos normales", "Maximum likelihood, which assumes normal data")
nota += T(f"; factor de escala {f(x['c'], 3)}", f"; scaling factor {f(x['c'], 3)}") if robusto and "c" in x else ""
nota += T(". Con todos los datos (FIML): cada persona cuenta con lo que contestó; el CFI, el TLI y el RMSEA robustos corrigen también lo que falta (Zhang y Savalei, 2023).", ". With all the data (FIML): each person counts with what they answered; the robust CFI, TLI and RMSEA also correct for what is missing (Zhang & Savalei, 2023).") if huecos else "."
tabla(T("Ajuste del modelo", "Model fit"), ["", "χ²", T("gl", "df"), "p", "CFI", "TLI", "RMSEA", T("IC 90 %", "90% CI"), "SRMR"], filas_ajuste, nota)


def tabla_de(titulo, op, cabeza, si=lambda r_: True, nota="", con_ic=False):
    v = []
    for z, r_ in enumerate(plano.filas):
        if r_[1] == op and si(r_):
            fija = r_[3] is None
            v.append([nom(r_[0]), nom(r_[2]), coef(b[z]), T("(fija)", "(fixed)") if fija else coef(eb[z])] + ([("—" if fija else ic_coef(b[z] - 1.959964 * eb[z], b[z] + 1.959964 * eb[z]))] if con_ic else []) + ["—" if fija else f(z_de(b[z], eb[z])), "—" if fija else p(p_de(b[z], eb[z])), f(bs[z]) if abs(bs[z]) >= 1 else cero(bs[z])])
    if v:
        tabla(titulo, cabeza[:2] + ["b", T("ET", "SE")] + ([T("IC 95 %", "95% CI")] if con_ic else []) + ["z", "p", cabeza[2]], v, nota)


tabla_de(T("Regresiones", "Regressions"), "~", [T("Resultado", "Outcome"), T("Predictor", "Predictor"), "β"], con_ic=True)
tabla_de(T("Medida: cargas de cada factor", "Measurement: loadings of each factor"), "=~", [T("Factor", "Factor"), T("Variable", "Variable"), T("λ est.", "Std. λ")], nota=T("La carga fija en 1 da al factor las unidades de esa variable; la estandarizada no depende de cuál se fije.", "The loading fixed at 1 gives the factor the units of that variable; the standardised one does not depend on which is fixed."))
tabla_de(T("Relaciones sin dirección", "Undirected relations"), "~~", ["", "", "r"], lambda r_: r_[0] != r_[2], T("Entre resultados, es la relación de lo que les queda sin explicar.", "Between outcomes, it is the relation of what remains unexplained."))
if E_:
    es = np.concatenate([todo[2 * F_ + E_ :], np.full(len(eq["define"]), np.nan)])
    tabla(T("Efectos indirectos y totales", "Indirect and total effects"), [T("Recorrido", "Path"), "b", T("ET", "SE"), T("IC 95 %", "95% CI"), "p", "β"], [[nombre_, coef(ef[i]), coef(eef[i]), ic_coef(bajo[i], alto[i]), "—" if hechas >= 100 else p(p_de(ef[i], eef[i])), cero(es[i]) if abs(es[i]) < 1 or not np.isfinite(es[i]) else f(es[i])] for i, nombre_ in enumerate([e[0] for e in efectos] + [y["nombre"] for y in eq["define"]])],
          (T(f"Intervalos por remuestreo (percentiles) con {hechas} de {B} remuestras. Semilla fija: 20260101.", f"Bootstrap percentile intervals from {hechas} of {B} resamples. Fixed seed: 20260101.") if hechas >= 100 else T("Intervalos por el método delta, que supone simétrico el efecto indirecto. Mejor, pide remuestras.", "Intervals by the delta method, which assumes a symmetric indirect effect. Better, ask for bootstrap resamples.")))
r2 = {}
for y in plano.endogenas:
    z = next(i for i, r_ in enumerate(plano.filas) if r_[:3] == (y, "~~", y))
    r2[y] = 1 - bs[z]
if r2:
    tabla(T("Cuánto se explica", "How much is explained"), [T("Resultado", "Outcome"), "R²"], [[nom(y), cero(v)] for y, v in r2.items()])
D = r["residuos"][0]
peores = sorted(((abs(D[i, j]), i, j) for i in range(q) for j in range(i)), reverse=True)[:5]
if gl:
    tabla(T("Lo que el modelo no recoge", "What the model misses"), [T("Par de variables", "Pair of variables"), T("Correlación residual", "Residual correlation")], [[f"{nombre(vs[j])} – {nombre(vs[i])}", cero(D[i, j])] for _, i, j in peores], T("Las cinco mayores. Por encima de .10 en valor absoluto, el modelo se deja algo entre esas dos.", "The five largest. Above .10 in absolute value, the model leaves something out between those two."))

supuesto(T("El modelo está identificado", "The model is identified"), T(f"{M.npar} parámetros, {gl} grados de libertad", f"{M.npar} parameters, {gl} degrees of freedom"), True)
supuesto(T("La solución es posible", "The solution is admissible"), (T("ninguna varianza negativa ni correlación mayor que 1", "no negative variances or correlations above 1") if vale else (T("varianza negativa (caso Heywood) en ", "negative variance (Heywood case) in ") + ", ".join(raras) if raras else "") + ("; " if raras and pasadas else "") + (T("correlación mayor que 1 en ", "correlation above 1 in ") + ", ".join(pasadas) if pasadas else "")), vale)
sueltos = [(u, v) for u in plano.lvx for v in plano.ovx if not any(r_[1] == "~~" and {r_[0], r_[2]} == {u, v} for r_ in plano.filas)]
if sueltos:
    supuesto(T("Lo que predice se relaciona entre sí", "Predictors are related to each other"), T("el modelo da por hecho que no se relacionan ", "the model takes for granted that these are unrelated: ") + ", ".join(f"{u} {T('y', 'and')} {nom(v)}" for u, v in sueltos[:4]) + T(". Así lo entiende también lavaan; si no lo crees, añade: ", ". So does lavaan; if you do not believe it, add: ") + "; ".join(f"{u} ~~ {v}" for u, v in sueltos[:4]), False)
supuesto(T("Tamaño de la muestra", "Sample size"), T(f"{n} casos, {f(n / M.npar, 1)} por parámetro. Suelen pedirse 200, y de 5 a 10 por parámetro", f"{n} cases, {f(n / M.npar, 1)} per parameter. The usual advice is 200, and 5 to 10 per parameter"), n >= 200 and n / M.npar >= 5)
if not huecos:
    W = np.linalg.inv(np.cov(X, rowvar=False, ddof=0).reshape(q, q))
    e_ = X - X.mean(0)
    curt = np.mean(np.einsum("ni,ij,nj->n", e_, W, e_) ** 2)
    zc = (curt - q * (q + 2)) / math.sqrt(8 * q * (q + 2) / n)
    supuesto(T("Datos normales en conjunto", "Multivariate normal data"), T(f"curtosis de Mardia: z = {f(zc)}", f"Mardia’s kurtosis: z = {f(zc)}") + (T(". La versión robusta lo tiene en cuenta", ". The robust version accounts for it") if robusto and abs(zc) >= 3 else ""), abs(zc) < 3 or robusto)
elif fiml:
    supuesto(T("Lo que falta, falta al azar", "What is missing is missing at random"), T(f"falta el {f(100 * np.isnan(X).mean(), 1)} % de los datos. FIML supone que lo que falta depende solo de lo que sí contestaron; con estos datos no se puede comprobar", f"{f(100 * np.isnan(X).mean(), 1)}% of the data are missing. FIML assumes that what is missing depends only on what they did answer; these data cannot check it"), False)
usan = [len(np.unique(X[~np.isnan(X[:, i]), i])) for i in range(q) if vs[i] not in plano.ovx]
if usan:
    supuesto(T("Variables con suficientes opciones", "Variables with enough options"), T(f"la que menos tiene usa {min(usan)}", f"the smallest number used is {min(usan)}") + (T(". Con menos de cinco conviene un estimador para datos ordinales (WLSMV), que está en R", ". With fewer than five an estimator for ordinal data (WLSMV), available in R, is preferable") if min(usan) < 5 else ""), min(usan) >= 5)

S["crudo"] = {"n": n, "npar": M.npar, "indices": x, "base": {k: ref[k] for k in ("chi0", "gl0", "c0")}, "remuestras": hechas, "r2": r2, "vale": vale,
              "filas": [[r_[0], r_[1], r_[2], b[z], eb[z], bs[z], ebs[z], r_[3] is not None] for z, r_ in enumerate(plano.filas)] + [[v, "~~", w, g.fijas[1][i, j] * dv[quietas[i]] * dv[quietas[j]], 0, None, 0, False] for i, v in enumerate(plano.quietas) for j, w in enumerate(plano.quietas[: i + 1])],
              "efectos": [[k, ef[i], eef[i], bajo[i], alto[i]] for i, k in enumerate([e[0] for e in efectos] + [y["nombre"] for y in eq["define"]])]}
estrella = lambda z: "" if plano.filas[z][3] is None or not p_de(b[z], eb[z]) < 0.05 else "*"
S["graficos"].append({"tipo": "modelo", "titulo": T("El modelo, con sus valores estandarizados", "The model, with standardised values"), "factores": plano.factores,
                      "nodos": [{"id": v, "nombre": nom(v), "r2": cero(r2[v]) if v in r2 else ""} for v in plano.nodos],
                      "flechas": [{"de": r_[0] if r_[1] == "=~" else r_[2], "a": r_[2] if r_[1] == "=~" else r_[0], "clase": {"=~": "carga", "~": "camino", "~~": "junto"}[r_[1]], "vale": (cero(bs[z]) if abs(bs[z]) < 1 else f(bs[z])) + estrella(z), "firme": bool(estrella(z)) or r_[3] is None} for z, r_ in enumerate(plano.filas) if r_[1] in ("=~", "~") or (r_[1] == "~~" and r_[0] != r_[2])]})
if vale:
    if gl:
        lee(juicio({"cfi": x["cfi" + sufijo], "rmsea": x["rmsea" + sufijo], "srmr": x["srmr"], "gl": gl})[1])
    else:
        lee(T("El modelo tiene tantos parámetros como datos: ajusta siempre, así que el ajuste no dice nada de él. Mira los coeficientes.", "The model has as many parameters as data: it always fits, so its fit says nothing about it. Look at the coefficients."))
    for z, r_ in enumerate(plano.filas):
        if r_[1] == "~" and r_[3] is not None and p_de(b[z], eb[z]) < 0.05:
            lee(T(f"Con lo demás igual, «{nom(r_[2])}» y «{nom(r_[0])}» van {'en la misma dirección' if b[z] > 0 else 'en direcciones contrarias'}: β = {cero(bs[z])}, {pe(p_de(b[z], eb[z]))}.", f"Other things equal, “{nom(r_[2])}” and “{nom(r_[0])}” go {'in the same direction' if b[z] > 0 else 'in opposite directions'}: β = {cero(bs[z])}, {pe(p_de(b[z], eb[z]))}."))
    for i, (k, clase, _) in enumerate(efectos):
        if clase == "uno" and bajo[i] * alto[i] > 0:
            lee(T(f"El recorrido {k} se distingue de cero: {coef(ef[i])}, IC 95 % {ic_coef(bajo[i], alto[i])}.", f"The path {k} is distinct from zero: {coef(ef[i])}, 95% CI {ic_coef(bajo[i], alto[i])}."))
else:
    lee(T("La solución no es posible en la realidad (mira las comprobaciones): estos números no se interpretan ni se informan. Suele pasar con pocos casos, con factores de dos variables o con un modelo que no corresponde a los datos.", "The solution is not possible in reality (see the checks): these figures are not to be interpreted or reported. It often happens with few cases, with two-variable factors, or with a model that does not suit the data."))
if eq["circulo"]:
    lee(T("Las flechas forman un círculo, o hay demasiados recorridos: los efectos indirectos no se calculan. Puedes definir uno con «:=».", "The arrows form a loop, or there are too many paths: indirect effects are not computed. You can define one with “:=”."))
lee(T("Que ajuste no prueba que sea el verdadero: otros modelos, con flechas en otro sentido, pueden ajustar igual. El orden lo pone la teoría o el diseño, no los datos.", "Good fit does not prove it is the true one: other models, with arrows the other way, may fit equally well. Theory or design sets the order, not the data."))
s_ = sufijo
if vale:
    S["apa"] = f"χ²({gl}) = {f(x['chi_c'] if s_ else x['chi'])}, {pe(x['p_c'] if s_ else x['p'])}, CFI = {cero(x['cfi' + s_], 3)}, TLI = {cero(x['tli' + s_], 3)}, RMSEA = {cero(x['rmsea' + s_], 3)}, {T('IC 90 %', '90% CI')} {ic(*x['rmsea' + s_ + '_ic'], 3, True)}, SRMR = {cero(x['srmr'], 3)}" + (" (MLR)" if robusto and s_ else "") + (T(", con todos los datos (FIML)", ", using all the data (FIML)") if fiml else "") + "." if gl else ""
