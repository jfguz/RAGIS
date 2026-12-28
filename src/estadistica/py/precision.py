# Antes de una encuesta: cuántas respuestas hacen falta. Después: qué margen tiene un porcentaje.
op = P["opciones"]
que, (N, diseno) = op["para"], poblacion_y_diseno()
niveles = (0.90, 0.95, 0.99)
pct = lambda x, d_=1: f(100 * x, d_) + T(" %", "%")
z_de = lambda c: stats.norm.ppf(0.5 + c / 2)


def pide(k, texto, bien):
    v = op.get(k)
    if v is None or not bien(v):
        raise SystemExit(texto)
    return float(v)


def var_media(n):
    # la varianza de la media, en unidades de la varianza de la variable
    return diseno * (1 / n - (1 / N if N else 0))


if que == "ya_hecha":
    n = pide("n", T("Pon cuántas personas contestaron: un número entero mayor que cero.", "Enter how many people answered: a whole number above zero."), lambda v: v >= 1 and v % 1 == 0)
    x = pide("dijeron", T("Pon cuántas personas dieron esa respuesta: de cero a las que contestaron.", "Enter how many people gave that answer: from zero to those who answered."), lambda v: 0 <= v <= n and v % 1 == 0)
    if N and n > N:
        raise SystemExit(T("No pueden haber contestado más personas de las que hay en la población.", "More people cannot have answered than there are in the population."))
    prop = x / n
    if N == n:
        raise SystemExit(T(f"Contestó toda la población: el {pct(prop)} es el dato, no una estimación, y no tiene margen.", f"The whole population answered: {pct(prop)} is the figure, not an estimate, and it has no margin."))
    ne = efectiva(n, N, diseno)
    if ne < 1:
        raise SystemExit(T("Con ese efecto del diseño la muestra vale menos de una persona.", "With that design effect the sample is worth less than one person."))
    ics = {c: wilson(prop, ne, c) for c in niveles}
    a, b = ics[0.95]
    tabla(T("El porcentaje y su intervalo", "The percentage and its interval"), [T("Confianza", "Confidence"), "%", T("De", "From"), T("A", "To")], [[pct(c, 0), pct(prop), pct(q[0]), pct(q[1])] for c, q in ics.items()], T(f"{x:.0f} de {n:.0f} personas{con_que(N, diseno)}. Intervalo de Wilson.", f"{x:.0f} of {n:.0f} people{con_que(N, diseno)}. Wilson interval."))
    S["crudo"] = {"p": prop, "bajo": a, "alto": b, "n_efectiva": ne, "todos": [list(q) for q in ics.values()]}
    S["n"], S["fuera"] = int(n), 0
    S["graficos"].append({"tipo": "intervalos", "titulo": T("El porcentaje, con tres confianzas", "The percentage, at three confidence levels"), "nombres": [pct(c, 0) for c in niveles], "valores": [100 * prop] * 3, "bajo": [100 * q[0] for q in ics.values()], "alto": [100 * q[1] for q in ics.values()]})
    lee(T(f"El {pct(prop)} de quienes contestaron dio esa respuesta. En la población, con una confianza del 95 %, estaría entre el {pct(a)} y el {pct(b)}.", f"{pct(prop)} of those who answered gave that answer. In the population, with 95% confidence, it would be between {pct(a)} and {pct(b)}."))
    if diseno != 1 or N:
        lee(T(f"Para el margen, estas {n:.0f} respuestas valen como {f(ne, 0)} elegidas al azar una a una en una población sin límite.", f"For the margin, these {n:.0f} answers are worth {f(ne, 0)} chosen at random one by one from an unlimited population."))
    if min(x, n - x) < 5:
        supuesto(T("Casos para ese porcentaje", "Cases for that percentage"), T(f"solo {min(x, n - x):.0f} {'persona' if min(x, n - x) == 1 else 'personas'} a un lado: el intervalo es ancho y desigual, y es lo correcto", f"only {min(x, n - x):.0f} {'person' if min(x, n - x) == 1 else 'people'} on one side: the interval is wide and uneven, as it should be"), False)
    S["apa"] = f"{pct(prop)} ({x:.0f}/{n:.0f}), {T('IC 95 % de Wilson', '95% Wilson CI')} [{f(100 * a, 1)}, {f(100 * b, 1)}]."
else:
    media = que == "media"
    e = pide("margen", T("El margen de error tiene que ser mayor que cero.", "The margin of error must be above zero."), lambda v: v > 0)
    if media:
        s = pide("dispersion", T("Pon la desviación típica que esperas: la de un estudio parecido o la de una prueba previa.", "Enter the standard deviation you expect: from a similar study or from a pilot."), lambda v: v > 0)
    else:
        prop = pide("esperado", T("El porcentaje que esperas va de 1 a 99. Si no lo sabes, deja 50: es el caso que más respuestas pide.", "The percentage you expect goes from 1 to 99. If you do not know it, leave 50: it is the case that needs the most answers."), lambda v: 1 <= v <= 99) / 100
        if e >= 50:
            raise SystemExit(T("El margen de un porcentaje va en puntos y tiene que ser menor que 50.", "The margin of a percentage is in points and must be below 50."))
    pierde = float(op.get("perdida", 0)) / 100
    if not 0 <= pierde <= 0.95:
        raise SystemExit(T("Las personas que no contestarán van de 0 a 95 %.", "The people who will not answer go from 0 to 95%."))

    def margen_de(n, c):
        # el margen que da n, en puntos o en las unidades de la escala
        if N and n >= N:
            return 0.0
        if media:
            return stats.t.ppf(0.5 + c / 2, n - 1) * s * math.sqrt(var_media(n))
        return 100 * z_de(c) * math.sqrt(prop * (1 - prop) / efectiva(n, N, diseno))

    def respuestas(e, c):
        # el menor n que da ese margen; en un porcentaje es la cuenta de Cochran: z²·p(1−p)/e², con población finita
        bajo, alto = 2, 4
        while margen_de(alto, c) > e:
            bajo, alto = alto, alto * 2
            if alto > 10**9:
                raise SystemExit(T("Ese margen es tan estrecho que harían falta más de mil millones de respuestas.", "That margin is so narrow that more than a billion answers would be needed."))
        while bajo < alto:
            m_ = (bajo + alto) // 2
            bajo, alto = (bajo, m_) if margen_de(m_, c) <= e + 1e-12 else (m_ + 1, alto)
        return min(bajo, int(N)) if N else bajo

    ns = {c: respuestas(e, c) for c in niveles}
    n = ns[0.95]
    u = (lambda v: f"{v:g}") if media else (lambda v: T(f"{v:g} punto{'' if v == 1 else 's'}", f"{v:g} point{'' if v == 1 else 's'}"))
    pasos = [e * q for q in (0.5, 1, 1.5, 2) if media or e * q < 50]
    invitar = lambda n: math.ceil(n / (1 - pierde) - 1e-9)
    col = [T("Respuestas", "Answers")] + ([T("Invitaciones", "Invitations")] if pierde else [])
    tabla(T("Respuestas que hacen falta", "Answers needed"), [T("Confianza", "Confidence"), *col], [[pct(c, 0), q] + ([invitar(q)] if pierde else []) for c, q in ns.items()], T(f"Para un margen de ±{u(e)}{con_que(N, diseno)}.", f"For a margin of ±{u(e)}{con_que(N, diseno)}.") + (T(f" Invitaciones si no contesta el {pct(pierde, 0)}.", f" Invitations if {pct(pierde, 0)} do not answer.") if pierde else ""))
    tabla(T("Con otros márgenes (confianza del 95 %)", "With other margins (95% confidence)"), [T("Margen", "Margin"), *col], [[f"±{u(q)}", respuestas(q, 0.95)] + ([invitar(respuestas(q, 0.95))] if pierde else []) for q in pasos])
    S["crudo"] = {"n": list(ns.values()), "margen": margen_de(n, 0.95), "invitar": invitar(n)}
    S["n"], S["fuera"] = n, 0
    xs = sorted({int(v) for v in np.linspace(max(10, n // 8), min(n * 2.5, N or math.inf), 40)})
    if len(xs) > 2:
        S["graficos"].append({"tipo": "rectas", "titulo": T("Margen según las respuestas (confianza del 95 %)", "Margin by number of answers (95% confidence)"), "x": xs, "series": [{"nombre": T("Margen (±)", "Margin (±)"), "valores": [margen_de(v, 0.95) for v in xs]}], "referencia": e, "ejes": [T("Respuestas", "Answers"), T("Margen (±)", "Margin (±)")]})
    lee(T(f"Para estimar {'una media' if media else 'un porcentaje'} con un margen de ±{u(e)} y una confianza del 95 % hacen falta {n} respuestas{con_que(N, diseno)}.", f"To estimate {'a mean' if media else 'a percentage'} with a margin of ±{u(e)} and 95% confidence, {n} answers are needed{con_que(N, diseno)}."))
    if pierde:
        lee(T(f"Si no contesta el {pct(pierde, 0)}, invita a {invitar(n)}.", f"If {pct(pierde, 0)} do not answer, invite {invitar(n)}."))
        if N and invitar(n) > N:
            lee(T("Son más personas de las que hay en la población: ensancha el margen o consigue que conteste más gente.", "That is more people than there are in the population: widen the margin or get more people to answer."))
    lee(T("Ese margen es para toda la muestra. Si vas a dar resultados por grupos, cada grupo necesita sus propias respuestas.", "That margin is for the whole sample. If you will report results by group, each group needs its own answers."))
    if diseno == 1:
        lee(T("Si eliges centros o aulas enteros en vez de personas, hacen falta más: el efecto del diseño es 1 + (personas por grupo − 1) × correlación intraclase.", "If you choose whole centres or classrooms instead of people, more are needed: the design effect is 1 + (people per group − 1) × intraclass correlation."))
    if not media and min(prop, 1 - prop) * n < 10:
        supuesto(T("Porcentaje muy extremo", "Very extreme percentage"), T(f"con {n} respuestas solo se esperan {f(min(prop, 1 - prop) * n, 1)} a un lado: el margen real será desigual. Pon un margen más pequeño que el porcentaje", f"with {n} answers only {f(min(prop, 1 - prop) * n, 1)} are expected on one side: the real margin will be uneven. Enter a margin smaller than the percentage"), False)
    S["apa"] = T(f"Tamaño de muestra calculado para {'una media (DE = ' + format(s, 'g') + ')' if media else 'un porcentaje esperado del ' + pct(prop, 0)}, con un margen de ±{u(e)} y una confianza del 95 %{con_que(N, diseno)}: n = {n}.", f"Sample size computed for {'a mean (SD = ' + format(s, 'g') + ')' if media else 'an expected percentage of ' + pct(prop, 0)}, with a margin of ±{u(e)} and 95% confidence{con_que(N, diseno)}: n = {n}.")
lee(al_azar)
