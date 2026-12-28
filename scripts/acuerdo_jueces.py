#!/usr/bin/env python3
"""Acuerdo entre dos jueces (kappa de Cohen) con intervalo de confianza por bootstrap. Solo biblioteca estándar.
Uso: python3 -I scripts/acuerdo_jueces.py etiquetas.csv columna_juez_1 columna_juez_2
El CSV tiene una fila por frase o pregunta y una columna por juez con etiquetas como «respaldada», «parcial», «sin_respaldo».
Meta del plan: kappa ≥ 0,70 entre jueces humanos; kappa ≥ 0,60 entre el verificador y el juez humano."""
import csv, random, sys, collections

def kappa(a, b):
    n = len(a)
    if n == 0:
        return float("nan")
    po = sum(x == y for x, y in zip(a, b)) / n
    ca, cb = collections.Counter(a), collections.Counter(b)
    pe = sum(ca[k] * cb[k] for k in set(ca) | set(cb)) / (n * n)
    return 1.0 if pe == 1 else (po - pe) / (1 - pe)

def main(ruta, c1, c2):
    filas = [r for r in csv.DictReader(open(ruta, encoding="utf-8-sig")) if r[c1].strip() and r[c2].strip()]
    a, b = [r[c1].strip() for r in filas], [r[c2].strip() for r in filas]
    k = kappa(a, b)
    random.seed(20261217)
    ks = []
    for _ in range(2000):
        idx = [random.randrange(len(a)) for _ in a]
        ks.append(kappa([a[i] for i in idx], [b[i] for i in idx]))
    ks = sorted(x for x in ks if x == x)
    print(f"n = {len(a)} · acuerdo = {sum(x == y for x, y in zip(a, b)) / len(a):.3f} · kappa = {k:.3f} · IC 95 % [{ks[int(0.025 * len(ks))]:.3f}, {ks[int(0.975 * len(ks)) - 1]:.3f}]")
    tabla = collections.Counter(zip(a, b))
    print("Tabla (juez 1, juez 2): n"); [print(f"  {x} | {y}: {n}") for (x, y), n in sorted(tabla.items())]

if __name__ == "__main__":
    main(*sys.argv[1:4])
