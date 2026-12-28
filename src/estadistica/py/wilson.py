# El intervalo de Wilson para un porcentaje, con población finita y efecto del diseño.
def efectiva(n, N, diseno):
    # Cuántas personas elegidas al azar simple, de una población sin límite, valdrían lo mismo que estas.
    return n / diseno * ((N - 1) / (N - n) if N else 1.0)


def wilson(prop, ne, conf=0.95):
    z = stats.norm.ppf(0.5 + conf / 2)
    centro, mitad = (prop + z * z / (2 * ne)) / (1 + z * z / ne), z * math.sqrt(prop * (1 - prop) / ne + z * z / (4 * ne * ne)) / (1 + z * z / ne)
    return max(0.0, centro - mitad), min(1.0, centro + mitad)


def poblacion_y_diseno():
    N, diseno = P["opciones"].get("poblacion"), float(P["opciones"].get("diseno", 1))
    if N is not None and (N < 2 or N % 1):
        raise SystemExit(T("La población es un número entero de personas. Déjala vacía si es muy grande o no la sabes.", "The population is a whole number of people. Leave it empty if it is very large or you do not know it."))
    if not 0.2 <= diseno <= 50:
        raise SystemExit(T("El efecto del diseño suele ir de 1 a 5. Pon 1 si cada persona se eligió al azar por separado.", "The design effect usually goes from 1 to 5. Enter 1 if each person was chosen at random separately."))
    return N, diseno


con_que = lambda N, diseno: "".join([T(f", de una población de {N:.0f}", f", from a population of {N:.0f}") if N else "", T(f", con un efecto del diseño de {diseno:g}", f", with a design effect of {diseno:g}") if diseno != 1 else ""])
al_azar = T("El margen solo cuenta el azar de haber elegido a unas personas y no a otras. Si contestó quien quiso, o faltan justo quienes piensan distinto, el error puede ser mayor y ningún margen lo dice.", "The margin only covers the chance of having chosen some people and not others. If whoever wanted to answered, or those who think differently are missing, the error can be larger and no margin shows it.")
