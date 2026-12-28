#!/usr/bin/env python3
"""Evaluación de la búsqueda de literatura de RAGIS con eval/literatura-oro.json (solo biblioteca estándar).

Uso (con una instancia de PRUEBA en marcha, nunca la de uso diario):
    python3 -I scripts/eval_literatura.py --url http://127.0.0.1:19995 --modo todas --salida eval/resultados/literatura-0.2.0.json
    python3 -I scripts/eval_literatura.py --comprobar-oro        # comprueba cada DOI del conjunto en doi.org y Crossref

Modos:
    openalex    equivale a la versión 0.1.0 (solo OpenAlex, por relevancia, 25 resultados). Se obtiene de la misma
                respuesta de «mejores», quedándose con lo que OpenAlex puso entre sus 25 primeros: así no se gasta el
                cupo diario de OpenAlex (≈ 100 búsquedas sin clave) en una segunda pasada
    mejores     las bases activas (OpenAlex, Crossref, PubMed, Europe PMC, DOAJ, arXiv), orden «mejores»
    relevancia  las mismas bases, orden «relevancia»
Mide, por modo: imprescindibles encontrados en el top 25 y en toda la lista, bases que respondieron, DOI repetidos
en la lista final, obras sin título, DOI de la lista que no existen en doi.org y tiempo mediano por búsqueda.
AVISO: el conjunto lo eligió un modelo de IA; sirve para comparar versiones, no como medida absoluta.
"""
import argparse, json, statistics, sys, time, urllib.parse, urllib.request

K = 25
BASES = "openalex,crossref,pubmed,europepmc,doaj,arxiv"


def http(url, datos=None, esperar=120):
    req = urllib.request.Request(url, data=json.dumps(datos).encode() if datos is not None else None,
                                 headers={"User-Agent": "RAGIS-eval/0.2", "Content-Type": "application/json", "X-RAGIS-Peticion": "1"})
    with urllib.request.urlopen(req, timeout=esperar) as r:
        return json.load(r)


def doi_existen(dois):
    """doi.org/ra en lotes de 20: devuelve {doi: True/False/None (no se pudo comprobar)}."""
    sal = {}
    lista = sorted(set(dois))
    for i in range(0, len(lista), 20):
        lote = lista[i:i + 20]
        url = "https://doi.org/ra/" + ",".join(urllib.parse.quote(d, safe="/") for d in lote)
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "RAGIS-eval/0.2"}), timeout=40) as r:
                for x in json.load(r):
                    sal[x["DOI"].lower()] = "status" not in x
        except Exception:
            for d in lote:
                sal.setdefault(d, None)
        time.sleep(0.3)
    return sal


def comprobar_oro(ruta):
    oro = json.load(open(ruta))
    dois = [i["doi"] for c in oro["consultas"] for i in c["imprescindibles"]]
    ex = doi_existen(dois)
    malos = [d for d in dois if ex.get(d) is not True]
    sin_titulo = []
    for c in oro["consultas"]:
        for i in c["imprescindibles"]:
            try:
                with urllib.request.urlopen(urllib.request.Request("https://api.crossref.org/works/" + urllib.parse.quote(i["doi"], safe="/"),
                                                                   headers={"User-Agent": "RAGIS-eval/0.2 (comprobacion)"}), timeout=30) as r:
                    t = (json.load(r)["message"].get("title") or [""])[0]
                if t.strip().lower() != i["titulo"].strip().lower():
                    sin_titulo.append((i["doi"], i["titulo"], t))
            except Exception as e:
                sin_titulo.append((i["doi"], i["titulo"], f"error: {e}"))
            time.sleep(0.35)
    print(json.dumps({"consultas": len(oro["consultas"]), "dois": len(dois), "no_existen_o_sin_comprobar": malos, "titulo_distinto": sin_titulo}, ensure_ascii=False, indent=1))
    return 0 if not malos and not sin_titulo else 1


def buscar(url, q, modo, sin_cache=False):
    p = {"q": q, "por_fuente": K, "fuentes": BASES_USADAS, "orden": "mejores" if modo == "mejores" else "relevancia"}
    if sin_cache:
        p["sin_cache"] = "true"
    t0 = time.time()
    try:
        r = http(f"{url}/api/literatura?" + urllib.parse.urlencode(p))
        return r, time.time() - t0
    except Exception as e:
        return {"error": str(e), "obras": [], "estado_fuentes": []}, time.time() - t0


def como_010(r):
    """Lo que habría devuelto la versión 0.1.0 (solo OpenAlex, sus 25 primeros) y lo que tardó OpenAlex."""
    obras = []
    for o in r.get("obras", []):
        pos = [p[1] for p in o.get("posiciones", []) if p[0] == "openalex" and p[1] <= K]
        if pos:
            obras.append((min(pos), o))
    obras.sort(key=lambda x: x[0])
    estados = [e for e in r.get("estado_fuentes", []) if e["fuente"] == "openalex"]
    seg = (estados[0]["ms"] / 1000) if estados else 0
    return {"obras": [o for _, o in obras], "estado_fuentes": estados, **({"error": r["error"]} if r.get("error") else {})}, seg


def evaluar(url, oro, modo, verificar_existencia, respuestas, sin_cache=False):
    filas = []
    todos_dois = []
    for c in oro["consultas"]:
        if modo == "openalex":
            r, seg = como_010(respuestas["mejores"][c["consulta"]][0])
        else:
            r, seg = buscar(url, c["consulta"], modo, sin_cache)
            respuestas.setdefault(modo, {})[c["consulta"]] = (r, seg)
        obras = r.get("obras", [])
        dois = [(o.get("doi") or "").lower() for o in obras]
        todos_dois += [d for d in dois if d]
        imp = [i["doi"].lower() for i in c["imprescindibles"]]
        top = set(dois[:K])
        filas.append({
            "consulta": c["consulta"], "idioma": c["idioma"], "area": c["area"], "segundos": round(seg, 2),
            "imprescindibles": len(imp), "en_top25": sum(1 for d in imp if d in top), "en_lista": sum(1 for d in imp if d in set(dois)),
            "obras": len(obras), "bases_ok": sum(1 for e in r.get("estado_fuentes", []) if e["estado"] == "ok"),
            "bases": len(r.get("estado_fuentes", [])), "doi_repetidos": len([d for d in dois if d]) - len({d for d in dois if d}),
            "sin_titulo": sum(1 for o in obras if not (o.get("titulo") or "").strip()), "error": r.get("error", ""),
        })
        print(f"[{modo}] {c['consulta'][:50]:50} top25 {filas[-1]['en_top25']}/{len(imp)} lista {filas[-1]['en_lista']}/{len(imp)} bases {filas[-1]['bases_ok']}/{filas[-1]['bases']} {seg:.1f}s", flush=True)
    ex = doi_existen(todos_dois) if verificar_existencia else {}
    inexistentes = sorted(d for d, v in ex.items() if v is False)
    n_imp = sum(f["imprescindibles"] for f in filas)
    return {
        "modo": modo, "consultas": len(filas), "imprescindibles": n_imp,
        "encontrados_top25": sum(f["en_top25"] for f in filas), "pct_top25": round(100 * sum(f["en_top25"] for f in filas) / n_imp, 1),
        "encontrados_lista": sum(f["en_lista"] for f in filas), "pct_lista": round(100 * sum(f["en_lista"] for f in filas) / n_imp, 1),
        "por_idioma": {i: round(100 * sum(f["en_top25"] for f in filas if f["idioma"] == i) / max(1, sum(f["imprescindibles"] for f in filas if f["idioma"] == i)), 1) for i in ("en", "es")},
        "doi_repetidos": sum(f["doi_repetidos"] for f in filas), "obras_sin_titulo": sum(f["sin_titulo"] for f in filas),
        "doi_en_listas": len(set(todos_dois)), "doi_inexistentes": inexistentes if verificar_existencia else None,
        "busquedas_con_error": sum(1 for f in filas if f["error"]),
        "segundos_mediana": round(statistics.median(f["segundos"] for f in filas), 2), "segundos_p95": round(sorted(f["segundos"] for f in filas)[int(0.95 * (len(filas) - 1))], 2),
        "bases_ok_media": round(statistics.mean(f["bases_ok"] for f in filas), 2), "detalle": filas,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://127.0.0.1:19995")
    ap.add_argument("--oro", default="eval/literatura-oro.json")
    ap.add_argument("--modo", default="todas", choices=["openalex", "mejores", "relevancia", "todas"])
    ap.add_argument("--salida")
    ap.add_argument("--bases", default=BASES, help="bases que se consultan (las de serie son openalex,crossref,pubmed)")
    ap.add_argument("--sin-existencia", action="store_true", help="no comprobar en doi.org que existen los DOI de las listas")
    ap.add_argument("--comprobar-oro", action="store_true")
    ap.add_argument("--sin-cache", action="store_true", help="no usar la caché del servidor (mide tiempos en frío, pero gasta cupo de OpenAlex)")
    a = ap.parse_args()
    global BASES_USADAS
    BASES_USADAS = a.bases
    if a.comprobar_oro:
        sys.exit(comprobar_oro(a.oro))
    oro = json.load(open(a.oro))
    modos = ["mejores", "relevancia", "openalex"] if a.modo == "todas" else [a.modo]
    if "openalex" in modos and "mejores" not in modos:
        modos = ["mejores"] + modos
    respuestas = {}
    res = {m: evaluar(a.url, oro, m, not a.sin_existencia, respuestas, a.sin_cache) for m in modos}
    resumen = {m: {k: v for k, v in r.items() if k != "detalle"} for m, r in res.items()}
    print(json.dumps(resumen, ensure_ascii=False, indent=1))
    if a.salida:
        json.dump({"fecha": time.strftime("%Y-%m-%d"), "k": K, "resumen": resumen, "detalle": {m: r["detalle"] for m, r in res.items()}}, open(a.salida, "w"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
