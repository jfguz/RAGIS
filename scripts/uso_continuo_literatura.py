#!/usr/bin/env python3
"""Uso continuo de la literatura externa contra una instancia de PRUEBA (nunca la de uso diario). Solo biblioteca estándar.
Mezcla búsquedas en varias bases (frías y en caché), comprobaciones de DOI, importaciones a una revisión y consultas a la
biblioteca; toma muestras de memoria y descriptores del proceso y cuenta las peticiones y los 429 por base.
Uso: python3 -I scripts/uso_continuo_literatura.py --url http://127.0.0.1:19995 --pid 12345 --minutos 60 --salida uso-lit.json"""
import argparse, json, random, statistics, subprocess, sys, time, urllib.error, urllib.parse, urllib.request

random.seed(20261215)


def http(url, datos=None, timeout=120):
    req = urllib.request.Request(url, data=json.dumps(datos).encode() if datos is not None else None,
                                 headers={"Content-Type": "application/json", "X-RAGIS-Peticion": "1", "User-Agent": "RAGIS-uso/0.2"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.load(e)
        except Exception:
            return e.code, {}


def muestra(pid):
    try:
        rss = int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)]).strip()) // 1024
        fds = len(subprocess.run(["lsof", "-p", str(pid)], capture_output=True, text=True).stdout.splitlines()) - 1
        return rss, fds
    except Exception:
        return None, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://127.0.0.1:19995")
    ap.add_argument("--pid", type=int, required=True)
    ap.add_argument("--minutos", type=float, default=60)
    ap.add_argument("--oro", default="eval/literatura-oro.json")
    ap.add_argument("--doi-oro", default="eval/doi-oro.json")
    ap.add_argument("--salida", default="uso-lit.json")
    a = ap.parse_args()
    consultas = [c["consulta"] for c in json.load(open(a.oro))["consultas"]]
    reales = [r["doi"] for r in json.load(open(a.doi_oro))["reales"]]
    falsos = json.load(open(a.doi_oro))["inventados"]
    bases = ["openalex", "crossref", "pubmed", "europepmc", "doaj", "arxiv"]
    _, rev = http(f"{a.url}/api/revisiones", {"nombre": "Uso continuo", "pregunta": ""})
    rev_id = rev["revision"]["id"]
    ult = []
    tiempos, errores, estados_base = {}, [], {}
    muestras = []
    t0 = time.time()
    fin = t0 + a.minutos * 60
    proxima_muestra = t0
    ops = 0

    def anotar(op, seg):
        tiempos.setdefault(op, []).append(seg)

    while time.time() < fin:
        if time.time() >= proxima_muestra:
            rss, fds = muestra(a.pid)
            muestras.append({"t_min": round((time.time() - t0) / 60, 1), "rss_mb": rss, "fds": fds})
            proxima_muestra += 60
        op = random.choices(["buscar", "verificar", "importar", "biblioteca"], [60, 20, 8, 12])[0]
        s0 = time.time()
        try:
            if op == "buscar":
                q = random.choice(consultas)
                fu = ",".join(random.sample(bases, random.randint(3, 6)))
                code, d = http(f"{a.url}/api/literatura?" + urllib.parse.urlencode({"q": q, "fuentes": fu, "por_fuente": 10}))
                if code >= 500 and code != 502:
                    errores.append((op, code, str(d)[:120]))
                if code == 200:
                    ult = d["obras"][:6]
                    for e in d["estado_fuentes"]:
                        estados_base.setdefault(e["nombre"], {}).setdefault(e["estado"], 0)
                        estados_base[e["nombre"]][e["estado"]] += 1
                time.sleep(max(0, 20 - (time.time() - s0)))  # una búsqueda cada ~20 s
            elif op == "verificar":
                dois = random.sample(reales, 8) + random.sample(falsos, 2)
                code, d = http(f"{a.url}/api/doi/verificar", {"dois": dois})
                if code != 200:
                    errores.append((op, code, str(d)[:120]))
                elif any(x["estado"] == "verificado" for x in d["resultados"] if x["doi"] in falsos):
                    errores.append((op, "falso verificado", ""))
            elif op == "importar" and ult:
                code, d = http(f"{a.url}/api/revisiones/{rev_id}/importar-obras", {"obras": ult})
                if code != 200:
                    errores.append((op, code, str(d)[:120]))
            else:
                op = "biblioteca"
                for ruta in (f"/api/buscar?q={urllib.parse.quote(random.choice(['sentido de vida', 'resiliencia', 'depresión', 'soledad']))}&k=5", "/api/documentos", "/api/salud"):
                    code, _ = http(a.url + ruta)
                    if code >= 500:
                        errores.append((op, code, ruta))
        except Exception as e:
            errores.append((op, "excepción", str(e)[:120]))
        anotar(op, time.time() - s0)
        ops += 1
    _, f = http(f"{a.url}/api/fuentes")
    rss, fds = muestra(a.pid)
    muestras.append({"t_min": round((time.time() - t0) / 60, 1), "rss_mb": rss, "fds": fds})
    resumen = {
        "minutos": round((time.time() - t0) / 60, 1), "operaciones": ops, "errores_5xx_o_excepciones": len(errores), "lista_errores": errores[:20],
        "por_operacion": {k: {"n": len(v), "p50_s": round(statistics.median(v), 2), "p95_s": round(sorted(v)[int(0.95 * (len(v) - 1))], 2), "max_s": round(max(v), 2)} for k, v in tiempos.items()},
        "estado_por_base": estados_base, "peticiones_por_base": f.get("peticiones"), "respuestas_429_por_base": f.get("respuestas_429"), "muestras": muestras,
    }
    json.dump(resumen, open(a.salida, "w"), ensure_ascii=False, indent=1)
    print(json.dumps({k: v for k, v in resumen.items() if k != "muestras"}, ensure_ascii=False, indent=1))
    sys.exit(0 if not errores else 1)


if __name__ == "__main__":
    main()
