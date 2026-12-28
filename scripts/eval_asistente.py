#!/usr/bin/env python3
"""Mide si el asistente entiende lo que se le pide. Necesita RAGIS en marcha.

    python3 scripts/eval_asistente.py http://127.0.0.1:19991 [eval/asistente.txt]

Cada línea del archivo es «destino|idioma|pantalla|frase». El destino es la clave de src/asistente/ejemplos.rs que debería elegir; si valen
dos, separadas por «/».
"""
import json
import sys
import time
import urllib.request


def pide(url, frase, pantalla, idioma):
    d = json.dumps({"mensaje": frase, "titulo": pantalla, "idioma": idioma}).encode()
    r = urllib.request.Request(f"{url}/api/asistente", d, {"content-type": "application/json", "x-ragis-peticion": "1"})
    return json.load(urllib.request.urlopen(r, timeout=180))


def main():
    url = sys.argv[1].rstrip("/")
    archivo = sys.argv[2] if len(sys.argv) > 2 else "eval/asistente.txt"
    casos = [x.rstrip("\n").split("|") for x in open(archivo, encoding="utf-8") if x.strip() and x[0] != "#"]
    bien = cerca = 0
    tiempos = []
    for destino, idioma, pantalla, frase in casos:
        t = time.time()
        r = pide(url, frase, pantalla, idioma)
        tiempos.append(time.time() - t)
        valen = [destino] if destino.startswith("i:") else destino.split("/")
        otras = [o["clave"] for o in r.get("otras", [])]
        a = r.get("destino") in valen
        bien += a
        cerca += a or any(o in valen for o in otras)
        if not a:
            print(f"✗ {destino} → {r.get('destino')} | {frase} | otras: {', '.join(otras)}")
    tiempos.sort()
    print(f"{bien} de {len(casos)} a la primera; {cerca} contando «¿No era esto?». Mediana {tiempos[len(tiempos) // 2]:.1f} s, la peor {tiempos[-1]:.1f} s.")


main()
