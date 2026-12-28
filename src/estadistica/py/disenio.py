# Los predictores como matriz: los números van tal cual y las categorías, en columnas de 0 y 1 frente a la primera.
def matriz(d, predictores):
    cols, nombres, de = [], [], []
    for v in predictores:
        if P["variables"][v]["tipo"] in ("numerica", "ordinal"):
            cols.append(d[v].to_numpy(float))
            nombres.append(nombre(v))
            de.append(v)
            continue
        niveles = ordenados(d[v].unique())
        solos = [valor(v, k) for k in niveles if (d[v] == k).sum() == 1]
        if solos:
            lee(T(f"En «{nombre(v)}» hay un solo caso de {', '.join(solos)}: su resultado describe a esa persona, no a un grupo, y su intervalo no es de fiar. Une categorías.", f"In “{nombre(v)}” there is a single case of {', '.join(solos)}: its result describes that person, not a group, and its interval cannot be trusted. Merge categories."))
        for k in niveles[1:]:
            cols.append((d[v] == k).to_numpy(float))
            nombres.append(f"{nombre(v)}: {valor(v, k)} ({T('frente a', 'vs')} {valor(v, niveles[0])})")
            de.append(v)
    X = np.column_stack(cols)
    if (np.ptp(X, axis=0) == 0).any():
        raise SystemExit(T("Hay un predictor que no varía en las filas completas.", "One predictor does not vary in the complete rows."))
    # tipificados: si no, un predictor en billones y otro en milésimas parecen el mismo
    if np.linalg.matrix_rank((X - X.mean(0)) / X.std(0)) < X.shape[1]:
        raise SystemExit(T("Dos predictores dicen lo mismo (uno se calcula a partir de otros): quita uno.", "Two predictors say the same (one can be computed from others): remove one."))
    return X, nombres, de


def con_constante(X):
    """La matriz con su constante y cada predictor dividido por su dispersión, y por cuánto se dividió cada columna. Sin esto, uno
    en billones junto a otro en milésimas hace que el cálculo tire uno de los dos sin avisar."""
    e = np.concatenate([[1.0], X.std(axis=0, ddof=1)])
    return sm.add_constant(X / e[1:]), e


def en_sus_unidades(r, e):
    """Coeficientes, errores e intervalos en las unidades de los datos."""
    return np.asarray(r.params) / e, np.asarray(r.bse) / e, np.asarray(r.conf_int()) / e[:, None]


def por_cada(v, rotulo):
    """Cómo se nombra el cambio de un predictor dentro de una frase: un número sube una unidad; una categoría, no."""
    if P["variables"][v]["tipo"] in ("numerica", "ordinal"):
        return T(f"por cada unidad más de «{rotulo}»", f"each extra unit of “{rotulo}”")
    return T(f"en «{rotulo}»", f"being in “{rotulo}”")


def inflacion(X):
    if X.shape[1] < 2:
        return [1.0]
    return list(np.diag(np.linalg.inv(np.corrcoef(X, rowvar=False))))
