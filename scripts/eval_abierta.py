#!/usr/bin/env python3
"""¿Coincide lo que RAGIS dice de cada estudio (apoya, no apoya, mixto, no responde) con quien leyó el resumen antes?

Las etiquetas de eval/abierta.json las puso una IA leyendo cada resumen, antes de que existiera el lector: falta una persona.
Los resúmenes no se guardan en el repositorio (tienen dueño): la primera vez se bajan de Europe PMC, DOAJ y Crossref a --textos.

  python3 scripts/eval_abierta.py --url http://127.0.0.1:20014 --textos resumenes.json --parte ajuste
La parte «reserva» se usa UNA vez, con el lector ya cerrado: repetirla después de cambiarlo deja de medir nada.
"""
import argparse, collections, html, json, os, pathlib, re, time, urllib.parse, urllib.request

AGENTE = {"User-Agent": "RAGIS/1.0 (local research library)"}
CLASES = ["apoya", "no_apoya", "mixto", "no_responde"]


def limpia(s):
    s = re.sub(r"</?[A-Za-z][A-Za-z0-9:]*(\s[^<>]*)?/?>", " ", s or "")
    return re.sub(r"\s+", " ", html.unescape(html.unescape(s))).strip()


def pide(url, datos=None, espera=300):
    cab = dict(AGENTE)
    if datos is not None:
        cab |= {"content-type": "application/json", "x-ragis-peticion": "1"}
        datos = json.dumps(datos).encode()
    with urllib.request.urlopen(urllib.request.Request(url, datos, cab), timeout=espera) as r:
        return json.load(r)


def resumen(p):
    """El resumen de la misma base de la que salió al etiquetar."""
    time.sleep(0.5)
    if p["base"] == "europepmc":
        q = f'EXT_ID:{p["pmid"]} AND SRC:MED' if p["pmid"] else f'DOI:"{p["doi"]}"'
        v = pide("https://www.ebi.ac.uk/europepmc/webservices/rest/search?" + urllib.parse.urlencode({"query": q, "format": "json", "resultType": "core"}))
        return limpia((v["resultList"]["result"] or [{}])[0].get("abstractText"))
    if p["base"] == "doaj":
        q = f'doi:"{p["doi"]}"' if p["doi"] else f'bibjson.title:"{p["titulo"]}"'
        v = pide("https://doaj.org/api/search/articles/" + urllib.parse.quote(q))
        return limpia((v["results"] or [{"bibjson": {}}])[0]["bibjson"].get("abstract"))
    return limpia(pide("https://api.crossref.org/works/" + urllib.parse.quote(p["doi"]))["message"].get("abstract"))


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--url", default="http://127.0.0.1:19991")
    a.add_argument("--pares", default=pathlib.Path(__file__).parent.parent / "eval/abierta.json")
    a.add_argument("--textos", required=True, help="dónde se guardan los resúmenes bajados")
    a.add_argument("--parte", choices=["ajuste", "reserva"], default="ajuste")
    a.add_argument("--salida", help="guardar aquí lo que contestó, par a par; si ya existe, sigue por donde iba")
    a.add_argument("--maximo", type=int, default=1000, help="pares que se leen esta vez (para repartir el turno del modelo)")
    o = a.parse_args()
    e = json.load(open(o.pares))
    pares = [p for p in e["pares"] if p["parte"] == o.parte]
    textos = json.load(open(o.textos)) if os.path.exists(o.textos) else {}
    for p in pares:
        if not textos.get(p["id"]):
            textos[p["id"]] = resumen(p)
            json.dump(textos, open(o.textos, "w"), ensure_ascii=False, indent=1)
    hecho = json.load(open(o.salida)) if o.salida and os.path.exists(o.salida) else []
    afirmaciones, ya = {h["id"].rsplit("-", 1)[0]: h["afirmacion"] for h in hecho}, {h["id"] for h in hecho}
    for p in [p for p in pares if p["id"] not in ya][:o.maximo]:
        q = p["id"].rsplit("-", 1)[0]
        t = time.time()
        r = pide(o.url + "/api/abierta/leer", {"pregunta": e["preguntas"][q], "afirmacion": afirmaciones.get(q, ""), "titulo": p["titulo"], "resumen": textos[p["id"]]})
        r["segundos"] = round(time.time() - t, 1) if q in afirmaciones else None  # la primera de cada pregunta también prepara la afirmación
        afirmaciones[q] = r["afirmacion"]
        literal = not r["frase"] or " ".join(r["frase"].split()) in " ".join(textos[p["id"]].split())
        hecho.append({"id": p["id"], "mia": p["postura"], "otra": p["otra"], "literal": literal, **r})
        if o.salida:
            json.dump(hecho, open(o.salida, "w"), ensure_ascii=False, indent=1)
    if len(hecho) < len(pares):
        return print(f"van {len(hecho)} de {len(pares)}: repite la orden para seguir")
    for h in hecho:
        if h["postura"] != h["mia"]:
            print(f'{h["id"]:16} etiqueta {h["mia"]:12} {("(o " + h["otra"] + ")") if h["otra"] else "":17} RAGIS {h["postura"]:12} {h["frase"][:110]}')
    n, tabla, tiempos = len(hecho), collections.Counter((h["mia"], h["postura"]) for h in hecho), [h["segundos"] for h in hecho if h["segundos"]]
    con = [h for h in hecho if h["mia"] != "no_responde"]
    cuenta = lambda v, f: f"{sum(map(f, v))}/{len(v)} ({100 * sum(map(f, v)) / max(len(v), 1):.0f} %)"
    igual, laxo = (lambda h: h["postura"] == h["mia"]), (lambda h: h["postura"] in (h["mia"], h["otra"]))
    print(f"\n{o.parte}: {n} pares, {len(afirmaciones)} preguntas")
    print("coinciden:", cuenta(hecho, igual), "· contando la otra etiqueta defendible:", cuenta(hecho, laxo))
    print("solo los que responden (apoya, no apoya, mixto):", cuenta(con, igual), "· con la otra:", cuenta(con, laxo))
    print("frase literal del resumen:", cuenta([h for h in hecho if h["frase"]], lambda h: h["literal"]))
    print(f"segundos por estudio: mediana {sorted(tiempos)[len(tiempos) // 2]:.1f}, total {sum(tiempos):.0f}")
    print(f'\n{"etiqueta ↓ · RAGIS →":22}' + "".join(f"{c:>13}" for c in CLASES))
    for c in CLASES:
        print(f"{c:22}" + "".join(f"{tabla[c, d]:13}" for d in CLASES))


if __name__ == "__main__":
    main()
