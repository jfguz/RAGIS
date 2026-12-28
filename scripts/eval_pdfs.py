#!/usr/bin/env python3
"""Cobertura de PDF de acceso abierto por base, sobre las referencias con DOI de una biblioteca de PRUEBA.
Uso: python3 -I scripts/eval_pdfs.py --url http://127.0.0.1:19995 --n 40 [--descargar] --salida pdfs.json
Sin --descargar no se baja nada: solo se pregunta a cada documento qué direcciones de PDF abierto conocen las bases
(`GET /api/documentos/{id}/pdfs-abiertos`). Con --descargar se pide a RAGIS que baje el PDF (tarea «Buscar PDF abierto»)
de esos documentos y se cuenta con qué base lo consiguió. La versión 0.1.0 solo usaba OpenAlex."""
import argparse, collections, json, sys, time, urllib.error, urllib.request


def http(url, metodo="GET", timeout=180):
    req = urllib.request.Request(url, method=metodo, headers={"X-RAGIS-Peticion": "1", "User-Agent": "RAGIS-eval/0.2"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.load(e)
        except Exception:
            return e.code, {}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://127.0.0.1:19995")
    ap.add_argument("--n", type=int, default=40)
    ap.add_argument("--descargar", action="store_true")
    ap.add_argument("--salida")
    a = ap.parse_args()
    _, d = http(f"{a.url}/api/documentos?tipo=referencia")
    docs = [x for x in d["documentos"] if x["doi"]][: a.n]
    filas = []
    for x in docs:
        code, c = http(f"{a.url}/api/documentos/{x['id']}/pdfs-abiertos")
        origenes = sorted({k["origen"] for k in c.get("candidatos", [])}) if code == 200 else []
        fila = {"id": x["id"], "doi": x["doi"], "candidatos": origenes, "error": "" if code == 200 else c.get("error", str(code))}
        if a.descargar and origenes:
            _, t = http(f"{a.url}/api/documentos/{x['id']}/acceso-abierto", "POST")
            for _ in range(120):
                time.sleep(2)
                _, ts = http(f"{a.url}/api/tareas")
                f = next((y for y in ts["tareas"] if y["id"] == t["tarea"]), None)
                if f and f["estado"] != "en curso":
                    fila["descarga"] = f["estado"]
                    fila["origen_descarga"] = (f.get("resultado") or {}).get("origen", "")
                    fila["mensaje"] = f.get("mensaje", "")
                    break
        filas.append(fila)
        print(x["doi"], origenes, fila.get("origen_descarga", ""), flush=True)
    con = [f for f in filas if f["candidatos"]]
    con_oa = [f for f in filas if "OpenAlex" in f["candidatos"]]
    por_origen = collections.Counter(o for f in filas for o in f["candidatos"])
    r = {"documentos": len(filas), "con_pdf_conocido_0_2_0": len(con), "con_pdf_conocido_solo_openalex_0_1_0": len(con_oa), "por_origen": dict(por_origen),
         "errores": sum(1 for f in filas if f["error"])}
    if a.descargar:
        r["descargados"] = sum(1 for f in filas if f.get("descarga") == "terminada")
        r["descargados_por_origen"] = dict(collections.Counter(f["origen_descarga"] for f in filas if f.get("descarga") == "terminada"))
    print(json.dumps(r, ensure_ascii=False, indent=1))
    if a.salida:
        json.dump({"resumen": r, "detalle": filas}, open(a.salida, "w"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
