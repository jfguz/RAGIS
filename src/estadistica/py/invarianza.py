# Invarianza: ¿mide la escala lo mismo en todos los grupos? Cuatro modelos, cada uno con más cosas iguales entre grupos.
modelo = P["opciones"]["modelo"]  # [{"nombre": …, "items": […]}, …]
de_grupo = P["grupo"]
libres = P["opciones"].get("parcial") or {}
libres = {k: list(libres.get(k, [])) for k in ("cargas", "interceptos", "residuos")}
robusto = P["opciones"].get("estimador", "mlr") == "mlr"
fiml = P["opciones"].get("faltan", "fuera") == "fiml"
vs = [v for x in modelo for v in x["items"]]
if any(len(x["items"]) < 2 for x in modelo) or (len(modelo) == 1 and len(vs) < 3):
    raise SystemExit(T("Cada factor necesita al menos 2 ítems, y 3 si es el único.", "Each factor needs at least 2 items, and 3 if it is the only one."))
d = leer(vs + [de_grupo], completos=not fiml)
antes = len(d) + S["fuera"]
d = d[d[de_grupo].notna() & d[vs].notna().any(axis=1)]
S["n"], S["fuera"] = len(d), antes - len(d)
niveles = ordenados(d[de_grupo].unique())
G, q, k = len(niveles), len(vs), len(modelo)
if G < 2:
    raise SystemExit(T(f"«{nombre(de_grupo)}» tiene un solo grupo: no hay nada que comparar.", f"“{nombre(de_grupo)}” has a single group: there is nothing to compare."))
if G > 12:
    raise SystemExit(T(f"«{nombre(de_grupo)}» tiene {G} grupos: aquí caben 12. Junta los que se parezcan en «Variables».", f"“{nombre(de_grupo)}” has {G} groups: 12 fit here. Merge similar ones in “Variables”."))
nivel = [valor(de_grupo, x) for x in niveles]
datos = [d.loc[d[de_grupo] == x, vs].to_numpy(float) for x in niveles]
for X, x in zip(datos, nivel):
    de_quien = T(f" en el grupo «{x}»", f" in the group “{x}”")
    if len(X) <= q:
        raise SystemExit(T(f"El grupo «{x}» tiene {len(X)} {'persona' if len(X) == 1 else 'personas'} y hay {q} ítems: hacen falta más personas que ítems, y mejor 100 o más. Deja fuera ese grupo o júntalo con otro en «Variables».", f"The group “{x}” has {len(X)} {'person' if len(X) == 1 else 'people'} and there are {q} items: more people than items are needed, preferably 100 or more. Leave that group out or merge it with another in “Variables”."))
    comprobar_datos(X, vs, de_quien)
huecos = any(np.isnan(X).any() for X in datos)
n = sum(len(X) for X in datos)
dv = np.nanstd(np.vstack(datos), axis=0)
esc = np.concatenate([dv, np.ones(k)])
donde = [(i, q + j) for j, x in enumerate(modelo) for i in range(q) if vs[i] in x["items"]]
PASOS = [("configural", T("Configural", "Configural")), ("metrica", T("Métrica", "Metric")), ("escalar", T("Escalar", "Scalar")), ("estricta", T("Estricta", "Strict"))]


def armar(paso, sin=None, cuales=range(G)):
    """El modelo de un paso (0 a 3). `sin`: un ítem más que se deja libre en lo que ese paso iguala."""
    de, comunes = {}, {}
    def num(que, g_, comun):
        c = (que, None if comun else g_)
        if c not in de:
            de[c] = len(de)
        return de[c]
    grupos = []
    for z, g_ in enumerate(cuales):
        libre = lambda clase, i, desde: vs[i] in libres[clase] or (sin == i and desde == paso)
        cas = [("A", i, f_, num(("carga", i), g_, paso >= 1 and not libre("cargas", i, 1)), 0.0) for i, f_ in donde]
        cas += [("m", i, i, num(("intercepto", i), g_, paso >= 2 and not libre("interceptos", i, 2)), 0.0) for i in range(q)]
        cas += [("S", i, i, num(("residuo", i), g_, paso >= 3 and not libre("residuos", i, 3)), 0.0) for i in range(q)]
        for j in range(k):
            cas.append(("S", q + j, q + j, num(("varianza", j), g_, False), 0.0) if paso >= 1 and z else ("S", q + j, q + j, None, 1.0))
            cas.append(("m", q + j, q + j, num(("media", j), g_, False), 0.0) if paso >= 2 and z else ("m", q + j, q + j, None, 0.0))
            cas += [("S", q + j, q + h, num(("cov", j, h), g_, False), 0.0) for h in range(j)]
        grupos.append(Grupo(datos[g_] / dv, cas, np.array([], int)))
    return Modelo(q, q + k, grupos, esc, len(de)), de


def comienzo(de, mc, previo=None):
    t = np.zeros(len(de))
    for ((que, g_), a) in de.items():
        i = que[1]
        g1 = 0 if g_ is None else g_
        if previo and (que, g1) in previo:
            t[a] = previo[(que, g1)]
        elif que[0] == "carga":
            j = next(f_ for u, f_ in donde if u == i)
            marca = next(u for u, f_ in donde if f_ == j)
            C = mc[g1][1]
            t[a] = (0.7 if C[i, marca] >= 0 else -0.7) * dv[i]
        else:
            t[a] = {"intercepto": mc[g1][0][i] * dv[i] if que[0] == "intercepto" else 0, "residuo": 0.5 * dv[i] ** 2 if que[0] == "residuo" else 0, "varianza": 1.0, "media": 0.0, "cov": 0.3 if que[0] == "cov" else 0}[que[0]]
    return t


def suelto(de, t):
    """Los parámetros por nombre y grupo, para empezar el paso siguiente donde acabó este."""
    v = {}
    for (que, g_), a in de.items():
        for z in range(G) if g_ is None else [g_]:
            v[(que, z)] = t[a]
    return v


M0, de0 = armar(0)
ref = referencia(q, M0.grupos, dv, robusto)
hechos, previo, avisos = [], None, []
for z, (_, como) in enumerate(PASOS):
    M, de = armar(z)
    if M.rango(comienzo(de, ref["mc"], previo))[0]:
        raise SystemExit(T(f"El modelo del paso «{como}» no está identificado. Deja al menos un ítem de cada factor igual entre grupos.", f"The model of the “{como}” step is not identified. Keep at least one item of each factor equal across groups."))
    r = estimar(M, comienzo(de, ref["mc"], previo), ref, robusto, huecos, True)
    if not r["llego"]:
        r = estimar(M, comienzo(de, ref["mc"]), ref, robusto, huecos, True)
    if not r["llego"]:
        if z:
            avisos.append(T(f"El paso «{como}» no llegó a una solución: no se informa.", f"The “{como}” step did not reach a solution: it is not reported."))
            break
        malos = []
        for g_ in range(G):
            Mg, dg = armar(0, cuales=[g_])
            if not Mg.ajustar(comienzo(dg, ref["mc"]))[2]:
                malos.append(T(f"«{nivel[g_]}»", f"“{nivel[g_]}”") + f" (n = {len(datos[g_])})")
        raise SystemExit(T("El modelo no llegó a una solución", "The model did not reach a solution") + (T(" en ", " in ") + ", ".join(malos) if malos else "") + T(". Comprueba antes el confirmatorio en cada grupo por separado.", ". Check the confirmatory model in each group separately first."))
    hechos.append((z, como, M, de, r))
    previo = suelto(de, r["t"])

# ---------------------------------------------------------------- comparar los pasos
if (robusto or huecos) and not hechos[0][4]["indices"]["gl"]:  # un factor de 3 ítems: el primer paso ajusta siempre y no hay nada que corregir
    hechos[0][4]["indices"] |= {"chi_c": 0.0, "p_c": float("nan"), "cfi_r": 1.0, "tli_r": 1.0, "rmsea_r": 0.0, "rmsea_r_ic": (0.0, 0.0)}
s_ = "_r" if all("cfi_r" in h[4]["indices"] for h in hechos) else ""
filas, veredicto, pasos_crudo = [], {0: True}, []
for z, como, M, de, r in hechos:
    x = r["indices"]
    fila = [como, f"{f(x.get('chi_c', float('nan')) if robusto else x['chi'])} ({x['gl']})", p(x["p_c"] if "p_c" in x else x["p"]), cero(x["cfi" + s_], 3), cero(x["rmsea" + s_], 3), cero(x["srmr"], 3)]
    crudo_ = {"paso": PASOS[z][0], "indices": x}
    if z:
        a = hechos[z - 1][4]["indices"]
        gl = x["gl"] - a["gl"]
        c = (x["gl"] * x.get("c", 1) - a["gl"] * a.get("c", 1)) / gl if robusto and gl else 1.0
        dif = (x["chi"] - a["chi"]) / c if c > 0 else float("nan")
        pd_ = stats.chi2.sf(dif, gl) if gl and np.isfinite(dif) else float("nan")
        dc, dr, ds = (x[h] - a[h] for h in ("cfi" + s_, "rmsea" + s_, "srmr"))
        veredicto[z] = dc >= -0.010 and (dr <= 0.015 or not a["gl"])
        fila += [f"{f(dif)} ({gl})", p(pd_), cero(dc, 3), cero(dr, 3)]
        crudo_ |= {"dif": dif, "gl": gl, "p": pd_, "dcfi": dc, "drmsea": dr, "dsrmr": ds}
    else:
        fila += ["—"] * 4
    filas.append(fila)
    pasos_crudo.append(crudo_)
con = T("Máxima verosimilitud robusta (MLR): ji cuadrado corregido y diferencia de Satorra y Bentler (2001)", "Robust maximum likelihood (MLR): corrected chi-square and Satorra-Bentler (2001) difference") if robusto else T("Máxima verosimilitud, que supone datos normales", "Maximum likelihood, which assumes normal data")
tabla(T("Los cuatro pasos", "The four steps"), [T("Paso", "Step"), T("χ² (gl)", "χ² (df)"), "p", "CFI", "RMSEA", "SRMR", T("Δχ² (Δgl)", "Δχ² (Δdf)"), "p", "ΔCFI", "ΔRMSEA"], filas,
      con + (T("; con todos los datos (FIML), y CFI y RMSEA corregidos por lo que falta (Zhang y Savalei, 2023)", "; using all the data (FIML), with CFI and RMSEA corrected for what is missing (Zhang & Savalei, 2023)") if huecos else "") + T(". Cada paso se compara con el anterior. Se da por bueno si el CFI no baja más de .010 ni el RMSEA sube más de .015 (Chen, 2007; Cheung y Rensvold, 2002).", ". Each step is compared with the previous one. It holds if CFI does not drop by more than .010 nor RMSEA rise by more than .015 (Chen, 2007; Cheung & Rensvold, 2002)."))
base_vale = juicio({h: hechos[0][4]["indices"][h + (s_ if h != "srmr" else "")] for h in ("cfi", "rmsea", "srmr")} | {"gl": hechos[0][4]["indices"]["gl"]})
if not hechos[0][4]["indices"]["gl"]:
    base_vale = False, T("con un solo factor de 3 ítems no se puede comprobar: el paso configural ajusta siempre", "it cannot be checked with a single 3-item factor: the configural step always fits")
permite = [T("Nada en números todavía: solo dice que los mismos ítems van con los mismos factores.", "Nothing numeric yet: it only says that the same items go with the same factors."), T("Relaciones: correlaciones y regresiones de los factores con otras cosas.", "Relations: correlations and regressions of the factors with other things."), T("Medias de los factores.", "Factor means."), T("Puntuaciones sumadas, medidas con la misma precisión en cada grupo.", "Sum scores, measured with the same precision in each group.")]
iguala = [T("la estructura", "the structure"), T("las cargas", "the loadings"), T("las cargas y los interceptos", "the loadings and intercepts"), T("las cargas, los interceptos y las varianzas de error", "the loadings, intercepts and error variances")]
llega = 0
while llega + 1 < len(hechos) and veredicto[llega + 1]:
    llega += 1
x0 = hechos[0][4]["indices"]
if x0["cfi" + s_] < 0.9 or x0["srmr"] > 0.08:  # si los índices se contradicen, se sigue, pero se avisa abajo
    llega = -1
tabla(T("Qué se puede comparar", "What can be compared"), [T("Paso", "Step"), T("Iguala", "It equates"), T("Si se sostiene, permite comparar", "If it holds, it allows comparing"), T("¿Se sostiene?", "Does it hold?")], [[PASOS[z][1], iguala[z], permite[z], T("Sí", "Yes") if z <= llega else T("No", "No") if z == llega + 1 else "—"] for z in range(4)])

raros = []
for z, como, M, de, r in hechos:
    v = suelto(de, r["t"])
    raros += [f"{nombre(vs[i])} ({nivel[g_]}, {como.lower()})" for i in range(q) for g_ in range(G) if v[(("residuo", i), g_)] < 0]
v0 = suelto(hechos[0][3], hechos[0][4]["t"])
cargas = [[0.0] * G for _ in vs]
for i, _ in donde:
    for g_ in range(G):
        l, e = v0[(("carga", i), g_)], v0[(("residuo", i), g_)]
        cargas[i][g_] = l / math.sqrt(l * l + e) if l * l + e > 0 else float("nan")
tabla(T("Cargas estandarizadas en cada grupo", "Standardised loadings in each group"), [T("Ítem", "Item"), *[f"{x} (n = {len(X)})" for x, X in zip(nivel, datos)]], [[nombre(vs[i]), *[cero(y) if abs(y) < 1 else f(y) for y in cargas[i]]] for i, _ in donde], T("Del modelo configural, sin igualar nada.", "From the configural model, with nothing equated."))

# ---------------------------------------------------------------- qué ítem cambia más, en el primer paso que falla
if 0 <= llega < len(hechos) - 1:
    z = llega + 1
    clase = ("", "cargas", "interceptos", "residuos")[z]
    v = suelto(hechos[z][3], hechos[z][4]["t"])
    cambia = []
    for i in range(q):
        if vs[i] in libres[clase]:
            continue
        Mi, di_ = armar(z, sin=i)
        ti, ci, bien = Mi.ajustar(comienzo(di_, ref["mc"], v))
        if bien:
            y = 2 * (hechos[z][4]["coste"] - ci)
            cambia.append((y, i))
    cambia.sort(reverse=True)
    if cambia:
        tabla(T(f"Qué ítems rompen el paso «{hechos[z][1]}»", f"Which items break the “{hechos[z][1]}” step"), [T("Ítem", "Item"), "Δχ²", T("gl", "df"), "p"], [[nombre(vs[i]), f(y), G - 1, p(stats.chi2.sf(y, G - 1))] for y, i in cambia[:8]], T("Cuánto mejora el ajuste si solo ese ítem queda libre (sin la corrección robusta). Pensar por qué ese ítem se entiende distinto vale más que soltarlo.", "How much the fit improves if only that item is freed (without the robust correction). Thinking about why that item is understood differently is worth more than freeing it."))
    S["items"] = [[vs[i], y] for y, i in cambia]

# ---------------------------------------------------------------- medias de los factores
if len(hechos) > 2:
    _, _, M, de, r = hechos[2]
    et = np.sqrt(np.maximum(np.diag(r["V"]), 0))
    medias = [(j, g_, r["t"][de[(("media", j), g_)]], et[de[(("media", j), g_)]]) for j in range(k) for g_ in range(1, G)]
    S["medias"] = medias
    if llega >= 2:
        tabla(T("Diferencia de medias de los factores", "Difference in factor means"), [T("Factor", "Factor"), T("Grupo", "Group"), T("Diferencia", "Difference"), T("ET", "SE"), T("IC 95 %", "95% CI"), "z", "p"], [[modelo[j]["nombre"], f"{nivel[g_]} − {nivel[0]}", f(m), f(e, 3), ic(m - 1.959964 * e, m + 1.959964 * e), f(m / e), p(2 * stats.norm.sf(abs(m / e)))] for j, g_, m, e in medias], T(f"En desviaciones típicas del factor en «{nivel[0]}», del modelo escalar.", f"In standard deviations of the factor in “{nivel[0]}”, from the scalar model."))

vale = not raros
supuesto(T("El modelo ajusta sin igualar nada", "The model fits with nothing equated"), base_vale[1].rstrip("."), base_vale[0])
supuesto(T("La solución es posible", "The solution is admissible"), T("ninguna varianza negativa", "no negative variances") if vale else T("varianza negativa (caso Heywood) en ", "negative variance (Heywood case) in ") + ", ".join(raros[:6]), vale)
menor = min(range(G), key=lambda g_: len(datos[g_]))
supuesto(T("Personas en cada grupo", "People in each group"), T(f"el menor, «{nivel[menor]}», tiene {len(datos[menor])}. Suelen pedirse 100 o más, mejor 200", f"the smallest, “{nivel[menor]}”, has {len(datos[menor])}. The usual advice is 100 or more, better 200"), len(datos[menor]) >= 100)
usan = min(len(np.unique(X[~np.isnan(X[:, i]), i])) for X in datos for i in range(q))
supuesto(T("Ítems con suficientes opciones", "Items with enough options"), T(f"el que menos tiene usa {usan}", f"the smallest number used is {usan}") + (T(". Con menos de cinco conviene un estimador para datos ordinales (WLSMV), que está en R", ". With fewer than five an estimator for ordinal data (WLSMV), available in R, is preferable") if usan < 5 else ""), usan >= 5)
if fiml and huecos:
    supuesto(T("Lo que falta, falta al azar", "What is missing is missing at random"), T("FIML supone que lo que falta depende solo de lo que sí contestaron; con estos datos no se puede comprobar", "FIML assumes that what is missing depends only on what they did answer; these data cannot check it"), False)
sueltos = {T("cargas", "loadings"): libres["cargas"], T("interceptos", "intercepts"): libres["interceptos"], T("varianzas de error", "error variances"): libres["residuos"]}
parcial = "; ".join(f"{h}: {', '.join(nombre(v) for v in x)}" for h, x in sueltos.items() if x)
if parcial:
    pocos = [x["nombre"] for x in modelo if min(len([v for v in x["items"] if v not in libres[c]]) for c in ("cargas", "interceptos")) < 2]
    supuesto(T("Invarianza parcial, porque lo pediste", "Partial invariance, because you asked for it"), T("quedan libres entre grupos ", "free across groups: ") + parcial + (T(f". En {', '.join(pocos)} quedan menos de dos ítems iguales, y la comparación se apoya en uno solo", f". In {', '.join(pocos)} fewer than two items remain equal, and the comparison rests on a single one") if pocos else T(". Dilo en tu texto, con el motivo", ". Say so in your text, with the reason")), not pocos)

S["crudo"] = {"pasos": pasos_crudo, "llega": llega, "grupos": [[x, len(X)] for x, X in zip(nivel, datos)], "cargas": cargas, "medias": S.pop("medias", []), "items": S.pop("items", []), "vale": vale}
if G <= 6:
    S["graficos"].append({"tipo": "rectas", "titulo": T("Cargas estandarizadas por grupo", "Standardised loadings by group"), "x": list(range(q)), "rotulos": [nombre(vs[i]) for i, _ in donde], "series": [{"nombre": x, "valores": [cargas[i][g_] for i, _ in donde]} for g_, x in enumerate(nivel)], "ejes": [T("Ítem", "Item"), T("Carga", "Loading")]})
con_parcial = T(" (parcial)", " (partial)") if parcial else ""
if llega < 0:
    lee(T("El modelo ya no ajusta sin igualar nada entre grupos: antes de hablar de invarianza hay que arreglar la escala.", "The model does not fit even with nothing equated across groups: the scale has to be fixed before speaking of invariance."))
else:
    lee(T(f"Se sostiene hasta la invarianza {PASOS[llega][1].lower()}{con_parcial}: {['los mismos ítems van con los mismos factores, pero todavía no se compara nada en números', 'puedes comparar entre grupos las relaciones de los factores con otras cosas, pero no sus medias', 'puedes comparar las medias de los factores entre grupos', 'puedes comparar entre grupos también las puntuaciones sumadas'][llega]}.",
          f"It holds up to {PASOS[llega][1].lower()} invariance{con_parcial}: {['the same items go with the same factors, but nothing can be compared numerically yet', 'you can compare across groups how the factors relate to other things, but not their means', 'you can compare factor means across groups', 'you can also compare sum scores across groups'][llega]}."))
    if llega + 1 < len(hechos):
        y = pasos_crudo[llega + 1]
        lee(T(f"El paso «{PASOS[llega + 1][1].lower()}» no: el CFI cambia {cero(y['dcfi'], 3)} y el RMSEA {cero(y['drmsea'], 3)}.", f"The “{PASOS[llega + 1][1].lower()}” step does not: CFI changes by {cero(y['dcfi'], 3)} and RMSEA by {cero(y['drmsea'], 3)}."))
    choca = [PASOS[z][1].lower() for z in range(1, len(hechos)) if z <= llega and pasos_crudo[z]["p"] < 0.05]
    if choca:
        lee(T(f"En {', '.join(choca)} el Δχ² sí es significativo. Con muestras grandes salta por diferencias muy pequeñas; informa de las dos cosas.", f"In {', '.join(choca)} the Δχ² is significant. With large samples it reacts to very small differences; report both."))
for x in avisos:
    lee(x)
lee(T("Los cortes de ΔCFI y ΔRMSEA son orientativos, no una prueba.", "The ΔCFI and ΔRMSEA cut-offs are guidelines, not a test."))
S["apa"] = "" if not vale else "; ".join([f"{hechos[0][1]}: χ²({hechos[0][4]['indices']['gl']}) = {filas[0][1].split(' ')[0]}, CFI = {filas[0][3]}, RMSEA = {filas[0][4]}"] + [f"{h[1].lower()}: Δχ²({y['gl']}) = {f(y['dif'])}, {pe(y['p'])}, ΔCFI = {cero(y['dcfi'], 3)}, ΔRMSEA = {cero(y['drmsea'], 3)}" for h, y in zip(hechos[1:], pasos_crudo[1:])]) + "."
