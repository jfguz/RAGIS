#!/usr/bin/env python3
"""¿Reconoce RAGIS un DOI que es de otra obra, y acierta con los que están bien? (solo biblioteca estándar)

Usa la propia biblioteca de una instancia de PRUEBA: escribe sus referencias en varios estilos y las comprueba.
  1. Falsas alarmas: cada referencia con su propio DOI. Todas deberían salir «verificado».
  2. Detección: las mismas referencias con los DOI cambiados entre sí. Ninguna debería salir «verificado».
Uso: python3 -I scripts/eval_referencias.py --url http://127.0.0.1:19995 --estilos vancouver mla ieee"""
import argparse, collections, json, re, time, urllib.request

a = argparse.ArgumentParser()
a.add_argument("--url", required=True)
a.add_argument("--estilos", nargs="+", default=["vancouver", "mla", "ieee"])
a = a.parse_args()
DOI = re.compile(r"10\.\d{4,9}/\S+")


def pedir(ruta, datos=None):
    q = urllib.request.Request(a.url + ruta, data=json.dumps(datos).encode() if datos else None,
                               headers={"Content-Type": "application/json", "X-RAGIS-Peticion": "1"})
    return json.load(urllib.request.urlopen(q, timeout=60))


def comprobar(lineas):
    t = pedir("/api/doi/verificar-texto", {"texto": "\n".join(lineas)})["tarea"]
    while True:
        x = next(y for y in pedir("/api/tareas")["tareas"] if y["id"] == t)
        if x["estado"] != "en curso":
            return x["resultado"]["resultados"]
        time.sleep(1)


for estilo in a.estilos:
    refs = [x["texto"] for x in pedir(f"/api/bibliografia/lista?estilo={estilo}&idioma=es")["referencias"]]
    con = [r for r in refs if DOI.search(r)]
    r = comprobar(con)
    print(f"{estilo} · {len(con)} con su DOI:", dict(collections.Counter(y["estado"] for y in r)))
    for y in r:
        if y["estado"] != "verificado":
            print(f"    [{y['estado']}] {y.get('linea', '')[:150]}")

dois = [DOI.search(r).group(0) for r in con]
for salto in (1, 7, 31):
    if salto >= len(con):
        break
    r = comprobar([x.replace(dois[i], dois[(i + salto) % len(con)]) for i, x in enumerate(con)])
    print(f"cambiados (salto {salto}) · {len(con)}:", dict(collections.Counter(y["estado"] for y in r)))
    for y in r:
        if y["estado"] == "verificado":
            print("    ESCAPA:", y.get("linea", "")[:150])
