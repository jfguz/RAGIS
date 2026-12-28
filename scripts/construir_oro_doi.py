#!/usr/bin/env python3
"""Construye eval/doi-oro.json (una vez): DOI reales al azar, inventados, retractados y pares «DOI con el título de otra obra».
Solo biblioteca estándar. Fuentes: Crossref (muestra al azar y avisos de retractación). Semilla fija para los inventados.
Uso: python3 -I scripts/construir_oro_doi.py eval/doi-oro.json
AVISO: guarda solo DOI y títulos (datos bibliográficos), nada de resúmenes ni textos."""
import json, random, sys, time, urllib.parse, urllib.request

UA = {"User-Agent": "RAGIS-eval/0.2 (conjunto de comprobacion de DOI)"}


def get(url, intentos=4):
    for i in range(intentos):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=40) as r:
                return json.load(r)
        except Exception:
            time.sleep(2 + i * 3)
    raise SystemExit(f"no se pudo leer {url}")


def existen(dois):
    sal = {}
    for i in range(0, len(dois), 20):
        lote = dois[i:i + 20]
        for x in get("https://doi.org/ra/" + ",".join(urllib.parse.quote(d, safe="/") for d in lote)):
            sal[x["DOI"].lower()] = "status" not in x
        time.sleep(0.3)
    return sal


def main(salida):
    random.seed(20261215)
    reales = []
    while len(reales) < 100:
        m = get("https://api.crossref.org/works?sample=60&select=DOI,title,issued,type")["message"]["items"]
        for w in m:
            t = (w.get("title") or [""])[0].strip()
            y = ((w.get("issued") or {}).get("date-parts") or [[None]])[0][0]
            if t and len(t) > 15 and y and w["type"] in ("journal-article", "book-chapter", "proceedings-article") and all(w["DOI"].lower() != r["doi"] for r in reales):
                reales.append({"doi": w["DOI"].lower(), "titulo": t, "anio": y})
        time.sleep(1)
    reales = reales[:100]
    # inventados: 50 con el sufijo alterado (3 caracteres) y 50 con un prefijo que no existe
    alterados = []
    for r in reales[:50]:
        pref, suf = r["doi"].split("/", 1)
        s = list(suf)
        for i in random.sample(range(len(s)), min(3, len(s))):
            s[i] = random.choice("abcdefghijklmnopqrstuvwxyz0123456789".replace(s[i], ""))
        alterados.append(f"{pref}/{''.join(s)}")
    sin_prefijo = [f"10.{random.randint(90000, 99999)}/{''.join(random.choices('abcdefghijklmnopqrstuvwxyz0123456789', k=10))}" for _ in range(50)]
    inventados = alterados + sin_prefijo
    ex = existen(inventados)
    inventados = [d for d in inventados if ex.get(d.lower()) is False]
    # retractados: avisos de retractación de Crossref (la base de Retraction Watch): el DOI de la obra retractada
    retractados = []
    cursor = "*"
    while len(retractados) < 30:
        m = get("https://api.crossref.org/works?filter=update-type:retraction&rows=100&select=DOI,update-to&cursor=" + urllib.parse.quote(cursor))["message"]
        cursor = m["next-cursor"]
        for w in m["items"]:
            for u in w.get("update-to", []):
                if u.get("type") == "retraction" and u["DOI"].lower() not in [x["doi"] for x in retractados] and random.random() < 0.15:
                    retractados.append({"doi": u["DOI"].lower(), "aviso": w["DOI"].lower()})
        if not m["items"]:
            break
        time.sleep(1)
    retractados = retractados[:30]
    ex = existen([r["doi"] for r in retractados])
    retractados = [r for r in retractados if ex.get(r["doi"])]
    # pares discrepantes: DOI real con el título de OTRA obra real
    pares = []
    for i in range(50):
        a, b = reales[i], reales[(i * 7 + 13) % 100]
        if a["doi"] != b["doi"]:
            pares.append({"doi": a["doi"], "titulo_de_otra_obra": b["titulo"], "anio_de_otra_obra": b["anio"]})
    json.dump({"descripcion": "DOI reales al azar (Crossref), inventados (50 con sufijo alterado y 50 con prefijo inexistente, confirmados como inexistentes en doi.org), retractados (Retraction Watch vía Crossref) y pares discrepantes (DOI real con el título de otra obra real). Solo datos bibliográficos.",
               "creado": time.strftime("%Y-%m-%d"), "reales": reales, "inventados": inventados, "retractados": retractados, "pares_discrepantes": pares},
              open(salida, "w"), ensure_ascii=False, indent=1)
    print({k: len(v) for k, v in (("reales", reales), ("inventados", inventados), ("retractados", retractados), ("pares", pares))})


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "eval/doi-oro.json")
