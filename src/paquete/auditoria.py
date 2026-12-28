"""Comprueba que nadie quitó ni cambió una anotación. / Checks that no entry was removed or changed.

    python3 comprobar.py        (check.py)

Cada huella es el SHA-256 de [huella anterior, id, segundos, persona, accion, ruta, detalle] en JSON.
Each hash is the SHA-256 of [previous hash, id, seconds, person, action, path, detail] as JSON."""
import csv
import hashlib
import json
import pathlib
import sys

csv.field_size_limit(10**9)
aqui = pathlib.Path(__file__).resolve().parent
archivo = next(p for p in (aqui / "auditoria.csv", aqui / "audit.csv") if p.exists())
antes = ""
n = 0
with archivo.open(encoding="utf-8-sig", newline="") as f:
    for x in csv.DictReader(f):
        n += 1
        texto = json.dumps([antes, int(x["id"]), int(x["segundos"]), x["persona"], x["accion"], x["ruta"], x["detalle"]], ensure_ascii=False, separators=(",", ":"))
        if int(x["id"]) != n or hashlib.sha256(texto.encode()).hexdigest() != x["huella"]:
            print(f"NO: {n}")
            sys.exit(1)
        antes = x["huella"]
print(f"ok: {n}  {antes}")
