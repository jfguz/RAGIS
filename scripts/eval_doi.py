#!/usr/bin/env python3
"""Evalúa la verificación de DOI de RAGIS con eval/doi-oro.json (solo biblioteca estándar).
Uso (instancia de PRUEBA en marcha):  python3 -I scripts/eval_doi.py --url http://127.0.0.1:19995 --salida eval/resultados/doi-0.2.0.json
Metas: 0 inventados como «verificado»; 0 discrepantes como «verificado»; todos los retractados marcados;
≥ 98 % de los DOI reales como «verificado» o «sin_metadatos» (el resto, «sin_comprobar» por la red)."""
import argparse, collections, json, sys, time, urllib.request


def post(url, datos):
    req = urllib.request.Request(url, data=json.dumps(datos).encode(), headers={"Content-Type": "application/json", "X-RAGIS-Peticion": "1", "User-Agent": "RAGIS-eval/0.2"})
    with urllib.request.urlopen(req, timeout=300) as r:
        return json.load(r)


def verificar(url, entradas):
    sal = []
    for i in range(0, len(entradas), 40):
        r = post(f"{url}/api/doi/verificar", {"referencias": entradas[i:i + 40]})
        sal += r["resultados"]
    return sal


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://127.0.0.1:19995")
    ap.add_argument("--oro", default="eval/doi-oro.json")
    ap.add_argument("--salida")
    a = ap.parse_args()
    oro = json.load(open(a.oro))
    t0 = time.time()
    grupos = {
        "reales_con_referencia": [{"doi": r["doi"], "titulo": r["titulo"], "anio": r["anio"]} for r in oro["reales"]],
        "reales_solo_doi": [{"doi": r["doi"], "titulo": ""} for r in oro["reales"]],
        "inventados": [{"doi": d, "titulo": "Obra inventada"} for d in oro["inventados"]],
        "retractados": [{"doi": r["doi"], "titulo": ""} for r in oro["retractados"]],
        "pares_discrepantes": [{"doi": p["doi"], "titulo": p["titulo_de_otra_obra"], "anio": p["anio_de_otra_obra"]} for p in oro["pares_discrepantes"]],
    }
    res = {g: verificar(a.url, e) for g, e in grupos.items()}
    matriz = {g: dict(collections.Counter(x["estado"] for x in r)) for g, r in res.items()}
    n = lambda g, e: matriz[g].get(e, 0)
    reales_ok = n("reales_con_referencia", "verificado") + n("reales_con_referencia", "sin_metadatos")
    reales_solo_ok = n("reales_solo_doi", "verificado") + n("reales_solo_doi", "sin_metadatos")
    marcados = sum(1 for x in res["retractados"] if x["retractado"])
    resumen = {
        "matriz": matriz,
        "falsos_verificados_inventados": n("inventados", "verificado"),
        "falsos_verificados_pares": n("pares_discrepantes", "verificado"),
        "inventados_no_existe": f'{n("inventados", "no_existe")}/{len(oro["inventados"])}',
        "pares_discrepante": f'{n("pares_discrepantes", "discrepante")}/{len(oro["pares_discrepantes"])}',
        "retractados_marcados": f"{marcados}/{len(oro['retractados'])}",
        "reales_verificado_o_sin_metadatos": f"{reales_ok}/{len(oro['reales'])}",
        "reales_solo_doi_verificado_o_sin_metadatos": f"{reales_solo_ok}/{len(oro['reales'])}",
        "reales_sin_comprobar": n("reales_con_referencia", "sin_comprobar") + n("reales_solo_doi", "sin_comprobar"),
        "reales_discrepantes": n("reales_con_referencia", "discrepante"),
        "segundos": round(time.time() - t0),
    }
    metas = {
        "0 inventados como verificado": resumen["falsos_verificados_inventados"] == 0,
        "0 discrepantes como verificado": resumen["falsos_verificados_pares"] == 0,
        "retractados 100 %": marcados == len(oro["retractados"]),
        "reales >= 98 %": reales_ok >= 0.98 * len(oro["reales"]),
    }
    print(json.dumps({"resumen": resumen, "metas": metas}, ensure_ascii=False, indent=1))
    if a.salida:
        malos = {g: [{"doi": x["doi"], "estado": x["estado"], "nota": x["nota"], "diferencias": x["diferencias"]} for x in r if (g.startswith("reales") and x["estado"] not in ("verificado", "sin_metadatos")) or (g == "inventados" and x["estado"] != "no_existe") or (g == "pares_discrepantes" and x["estado"] != "discrepante") or (g == "retractados" and not x["retractado"])] for g, r in res.items()}
        json.dump({"fecha": time.strftime("%Y-%m-%d"), "resumen": resumen, "metas": metas, "casos_fuera_de_lo_esperado": malos}, open(a.salida, "w"), ensure_ascii=False, indent=1)
    sys.exit(0 if all(metas.values()) else 1)


if __name__ == "__main__":
    main()
