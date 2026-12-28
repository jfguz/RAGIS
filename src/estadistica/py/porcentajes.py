# Los porcentajes de cada respuesta con su intervalo de Wilson.
vs = P["vars"]
N, diseno = poblacion_y_diseno()
d = leer(vs, completos=False)
S["crudo"]["variables"] = {}
if diseno == 1:
    lee(T("Se cuenta cada respuesta como de una persona elegida al azar por separado. Si se eligieron centros o aulas enteros, pon el efecto del diseño: el margen de verdad es mayor.", "Each answer counts as that of a person chosen at random separately. If whole centres or classrooms were chosen, enter the design effect: the real margin is larger."))
ancho, frases = (0, ""), []
for i, v in enumerate(vs):
    x = d[v].dropna()
    n = len(x)
    if not n:
        lee(T(f"«{nombre(v)}» no tiene ningún dato.", f"“{nombre(v)}” has no data."))
        continue
    if N and n > N:
        raise SystemExit(T(f"En «{nombre(v)}» contestaron {n} personas, más de las que hay en la población.", f"{n} people answered “{nombre(v)}”, more than there are in the population."))
    ne = efectiva(n, N, diseno) if n != N else math.inf
    if ne < 1:
        raise SystemExit(T("Con ese efecto del diseño la muestra vale menos de una persona.", "With that design effect the sample is worth less than one person."))
    niveles = ordenados(x.unique())
    filas = []
    for q in niveles:
        c = int((x == q).sum())
        a, b = wilson(c / n, ne) if ne < math.inf else (c / n, c / n)
        filas.append((valor(v, q), c, c / n, a, b))
        if b - a > ancho[0]:
            ancho = (b - a, nombre(v))
    tabla(nombre(v), [T("Respuesta", "Answer"), "n", "%", T("IC 95 %", "95% CI")], [[t, c, f(100 * q, 1), ic(100 * a, 100 * b, 1)] for t, c, q, a, b in filas],
          T(f"{n} respuestas{con_que(N, diseno)}", f"{n} answers{con_que(N, diseno)}") + (T(f"; {len(d) - n} sin contestar, que no cuentan en el porcentaje.", f"; {len(d) - n} without an answer, not counted in the percentage.") if len(d) > n else ".") + T(" Intervalo de Wilson para cada porcentaje por separado.", " Wilson interval for each percentage separately."))
    S["crudo"]["variables"][v] = [[c, q, a, b] for _, c, q, a, b in filas]
    if i < 4 and len(filas) <= 15:
        S["graficos"].append({"tipo": "intervalos", "titulo": f"{nombre(v)} (%)", "nombres": [z[0] for z in filas], "valores": [100 * z[2] for z in filas], "bajo": [100 * z[3] for z in filas], "alto": [100 * z[4] for z in filas]})
    t, c, q, a, b = max(filas, key=lambda z: z[1])
    frases.append(T(f"«{nombre(v)}»: {t}, {f(100 * q, 1)} %, IC 95 % {ic(100 * a, 100 * b, 1)}", f"“{nombre(v)}”: {t}, {f(100 * q, 1)}%, 95% CI {ic(100 * a, 100 * b, 1)}"))
    if len(d) - n > 0.2 * len(d):
        supuesto(T(f"Respuestas en «{nombre(v)}»", f"Answers to “{nombre(v)}”"), T(f"no contestó el {f(100 * (len(d) - n) / len(d), 0)} %: mira en «Datos que faltan» si son distintos de los demás", f"{f(100 * (len(d) - n) / len(d), 0)}% did not answer: check in “Missing data” whether they differ from the rest"), False)
if not frases:
    raise SystemExit(T("Ninguna de estas variables tiene datos.", "None of these variables has data."))
lee(T(f"El intervalo más ancho está en «{ancho[1]}»: ±{f(50 * ancho[0], 1)} puntos.", f"The widest interval is in “{ancho[1]}”: ±{f(50 * ancho[0], 1)} points."))
lee(al_azar)
S["apa"] = "; ".join(frases[:4]) + "."
