vs, metodo = P["vars"], P["opciones"].get("metodo", "pearson")
d = leer(vs, completos=False)
if len(vs) < 2:
    raise SystemExit(T("Elige al menos dos variables.", "Choose at least two variables."))
d = d[d.notna().sum(axis=1) >= 2]  # una fila con un solo dato no entra en ningún par
S["fuera"], S["n"] = S["n"] - len(d), len(d)
pares = []
for i in range(len(vs)):
    for j in range(i):
        x = d[[vs[i], vs[j]]].dropna().to_numpy(float)
        if len(x) < 4 or not np.ptp(x[:, 0]) or not np.ptp(x[:, 1]):
            raise SystemExit(T(f"«{nombre(vs[i])}» y «{nombre(vs[j])}» no tienen bastantes datos distintos.", f"“{nombre(vs[i])}” and “{nombre(vs[j])}” do not have enough distinct data."))
        r, q = (stats.pearsonr if metodo == "pearson" else stats.spearmanr)(x[:, 0], x[:, 1])
        # Fisher; para Spearman, con el error de Bonett y Wright (2000)
        e = 1.959964 * math.sqrt((1 if metodo == "pearson" else 1 + r * r / 2) / (len(x) - 3))
        z = math.atanh(max(-0.999999, min(0.999999, r)))
        pares.append((i, j, r, q, math.tanh(z - e), math.tanh(z + e), len(x)))
aj = holm([x[3] for x in pares])
ns = [x[6] for x in pares]
casos = "" if min(ns) == max(ns) == len(d) else T(f" Cada par usa las filas que tienen los dos datos: de {min(ns)} a {max(ns)}.", f" Each pair uses the rows with both values: {min(ns)} to {max(ns)}.")
simb = "r" if metodo == "pearson" else "rs"
en = {(i, j): (r, h) for (i, j, r, *_), h in zip(pares, aj)}
estrella = lambda h: "***" if h < 0.001 else "**" if h < 0.01 else "*" if h < 0.05 else ""
tabla(T("Matriz de correlaciones", "Correlation matrix"), [T("Variable", "Variable"), "M", T("DE", "SD")] + [str(i + 1) for i in range(len(vs) - 1)],
      [[f"{i + 1}. {nombre(v)}", f(d[v].mean(), decimales(d[v].std(ddof=1))), f(d[v].std(ddof=1), decimales(d[v].std(ddof=1)))] + [cero(en[i, j][0]) + estrella(en[i, j][1]) if j < i else "—" if j == i else "" for j in range(len(vs) - 1)] for i, v in enumerate(vs)],
      T(f"{'Pearson' if metodo == 'pearson' else 'Spearman'}. * p < .05, ** p < .01, *** p < .001, con la corrección de Holm.", f"{'Pearson' if metodo == 'pearson' else 'Spearman'}. * p < .05, ** p < .01, *** p < .001, with Holm’s correction.") + casos)
tabla(T("Cada par", "Each pair"), [T("Par", "Pair"), "n", simb, T("IC 95 %", "95% CI"), "p", T("p de Holm", "Holm’s p")], [[f"{nombre(vs[j])} – {nombre(vs[i])}", n, cero(r), ic(a, b, 2, True), p(q), p(h)] for (i, j, r, q, a, b, n), h in zip(pares, aj)])
if metodo == "pearson":
    for v in vs:
        forma(d[v].dropna(), nombre(v))
S["crudo"] = {"pares": [[vs[j], vs[i], r, q, a, b, n] for i, j, r, q, a, b, n in pares]}
if len(vs) == 2:
    x = d[vs].dropna().to_numpy(float)
    m, c = np.polyfit(x[:, 0], x[:, 1], 1)
    sel = np.random.default_rng(1).choice(len(x), min(len(x), 600), replace=False)
    S["graficos"].append({"tipo": "dispersion", "titulo": f"{nombre(vs[1])} ~ {nombre(vs[0])}", "x": x[sel, 0], "y": x[sel, 1], "pendiente": m, "corte": c, "ejes": [nombre(vs[0]), nombre(vs[1])]})
else:
    S["graficos"].append({"tipo": "calor", "titulo": T("Correlaciones", "Correlations"), "nombres": [nombre(v) for v in vs], "valores": [[1 if i == j else en[max(i, j), min(i, j)][0] for j in range(len(vs))] for i in range(len(vs))]})
k = max(range(len(pares)), key=lambda x: abs(pares[x][2]))
(i, j, r, q, a, b, n), h, varios = pares[k], aj[k], len(pares) > 1
quienes = (f"«{nombre(vs[j])}» y «{nombre(vs[i])}»", f"“{nombre(vs[j])}” and “{nombre(vs[i])}”")
if h >= 0.05 and q < 0.05 and not a <= 0 <= b:  # entre muchos pares, alguno sale alto por azar
    comun = (f"; pero entre {len(pares)} pares una así puede salir por azar ({pe(h).replace('p', 'p de Holm', 1)}): con estos datos no se puede afirmar que se relacionen.", f"; but among {len(pares)} pairs one like this can arise by chance (Holm’s {pe(h)}): these data do not support a relationship.")
elif h >= 0.05 or a <= 0 <= b:
    comun = ("; su intervalo incluye el cero: con estos datos no se puede afirmar que se relacionen.", "; its interval includes zero: these data do not support a relationship.") if a <= 0 <= b else ("; con estos datos no se puede afirmar que se relacionen.", "; these data do not support a relationship.")
elif metodo == "pearson":
    comun = (f", comparten el {f(100 * r * r, 0)} % de la varianza.", f", sharing {f(100 * r * r, 0)}% of the variance.")
else:  # el cuadrado de una correlación de rangos no es varianza compartida entre las variables
    comun = (f". Cuando una es mayor, la otra tiende a ser {'mayor' if r > 0 else 'menor'}.", f". When one is higher, the other tends to be {'higher' if r > 0 else 'lower'}.")
lee(T(f"La relación más fuerte es entre {quienes[0]}: {simb} = {cero(r)}{comun[0]}", f"The strongest relationship is between {quienes[1]}: {simb} = {cero(r)}{comun[1]}"))
if varios:
    si = int((aj < 0.05).sum())
    lee(T(f"De {len(pares)} pares, {si} se {'sostiene' if si == 1 else 'sostienen'} tras corregir por haber mirado tantos (Holm).", f"Of {len(pares)} pairs, {si} {'holds' if si == 1 else 'hold'} after correcting for having looked at so many (Holm)."))
elif metodo == "pearson" and (h >= 0.05 or a <= 0 <= b):
    lee(T("Pearson solo mide relaciones en línea recta: mira en el gráfico si hay una curva.", "Pearson only measures straight-line relationships: check the chart for a curve."))
lee(T("Una correlación no dice qué causa qué.", "A correlation does not say what causes what."))
S["apa"] = f"{simb}({n - 2}) = {cero(r)}, {T('IC 95 %', '95% CI')} {ic(a, b, 2, True)}, {pe(h)}" + (T(f" (corregida por Holm entre {len(pares)} pares; el intervalo, sin corregir).", f" (Holm-corrected across {len(pares)} pairs; interval uncorrected).") if varios else ".")
