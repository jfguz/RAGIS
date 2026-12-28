from statsmodels.stats.power import FTestAnovaPower

op = P["opciones"]
que, efecto, alfa_, grupos = op["para"], abs(float(op["efecto"])), float(op.get("alfa", 0.05)), int(op.get("grupos", 3))
if efecto <= 0 or not 0 < alfa_ < 0.5:
    raise SystemExit(T("El tamaño del efecto y el nivel tienen que ser mayores que cero.", "The effect size and the level must be greater than zero."))
if que == "correlacion" and efecto >= 1:
    raise SystemExit(T("Una correlación va de −1 a 1: pon un efecto menor que 1.", "A correlation goes from −1 to 1: enter an effect below 1."))
if que == "varios_grupos" and grupos < 2:
    raise SystemExit(T("Para comparar grupos hacen falta 2 o más.", "Comparing groups needs 2 or more."))
if not 0 <= float(op.get("perdida", 0)) <= 90:
    raise SystemExit(T("El abandono que esperas va de 0 a 90 %.", "The dropout you expect goes from 0 to 90%."))
tal_cual = lambda x: f(x) if abs(x - round(x, 2)) < 1e-12 else f"{x:.6g}"  # el efecto y el nivel, como se escribieron
nivel = tal_cual(alfa_).replace("0.", ".", 1)


def potencia(n):
    """Potencia con n personas en total."""
    if que == "dos_grupos":
        return potencia_t(efecto * math.sqrt(n / 4), n - 2, alfa_)
    if que == "pareado":
        return potencia_t(efecto * math.sqrt(n), n - 1, alfa_)
    if que == "varios_grupos":
        return FTestAnovaPower().power(efecto, n, alfa_, k_groups=grupos)
    if que == "correlacion":
        z, c = math.atanh(min(efecto, 0.9999)) * math.sqrt(max(n - 3, 0.01)), stats.norm.ppf(1 - alfa_ / 2)
        return stats.norm.sf(c - z) + stats.norm.cdf(-c - z)
    gl2 = n - grupos - 1  # regresión: f², con `grupos` predictores
    return stats.ncf.sf(stats.f.ppf(1 - alfa_, grupos, gl2), grupos, gl2, efecto * n) if gl2 > 0 else 0.0


def llega(n, meta):
    x = potencia(n)
    if not np.isfinite(x):
        raise SystemExit(T("No se pudo calcular la potencia con estos valores.", "Power could not be computed with these values."))
    return x >= meta


def hace_falta(meta):
    n = {"dos_grupos": 4, "pareado": 3, "varios_grupos": 2 * grupos, "correlacion": 4}.get(que, grupos + 2)
    alto = n
    while not llega(alto, meta):
        alto *= 2
        if alto > 10**7:
            raise SystemExit(T("El efecto es tan pequeño que harían falta más de diez millones de personas.", "The effect is so small that more than ten million people would be needed."))
    bajo = n
    while bajo < alto:
        m = (bajo + alto) // 2
        bajo, alto = (bajo, m) if llega(m, meta) else (m + 1, alto)
    paso = {"dos_grupos": 2, "varios_grupos": grupos}.get(que, 1)
    return -(-bajo // paso) * paso


ns = {m: hace_falta(m) for m in (0.8, 0.9, 0.95)}
pierde = float(op.get("perdida", 0)) / 100
tabla(T("Personas necesarias", "People needed"), [T("Potencia", "Power"), T("Con datos completos", "With complete data")] + ([T(f"Si se pierde el {f(100 * pierde, 0)} %", f"If {f(100 * pierde, 0)}% are lost")] if pierde else []), [[f(100 * m, 0) + T(" %", "%"), n] + ([math.ceil(n / (1 - pierde))] if pierde else []) for m, n in ns.items()], T(f"Nivel de significación {nivel}, dos colas donde corresponde.", f"Significance level {nivel}, two-tailed where applicable."))
S["crudo"] = {"n": {str(m): n for m, n in ns.items()}}
S["n"], S["fuera"] = ns[0.8], 0
tope = int(ns[0.95] * 1.3) + 2
xs = sorted({int(x) for x in np.linspace(max(grupos + 3, 5), tope, 40)})
S["graficos"].append({"tipo": "lineas", "titulo": T("Potencia según el tamaño de la muestra", "Power by sample size"), "x": xs, "series": [{"nombre": T("Potencia", "Power"), "valores": [potencia(x) for x in xs]}], "referencia": 0.8})
lee(T(f"Para detectar un efecto de {tal_cual(efecto)} con un 80 % de potencia hacen falta {ns[0.8]} personas en total.", f"To detect an effect of {tal_cual(efecto)} with 80% power, {ns[0.8]} people in total are needed."))
if pierde:
    k = math.ceil(ns[0.8] / (1 - pierde))
    lee(T(f"Si esperas perder el {f(100 * pierde, 0)} %, recluta {k}.", f"If you expect to lose {f(100 * pierde, 0)}%, recruit {k}."))
lee(T("El efecto que pones debe salir de estudios previos o del menor cambio que importaría en la práctica, no del que te gustaría encontrar.", "The effect you enter should come from previous studies or from the smallest change that would matter in practice, not from the one you hope to find."))
S["apa"] = T(f"Tamaño de muestra calculado para un efecto de {tal_cual(efecto)}, α = {nivel} y potencia de .80: N = {ns[0.8]}.", f"Sample size computed for an effect of {tal_cual(efecto)}, α = {nivel}, and power of .80: N = {ns[0.8]}.")
