#!/usr/bin/env python3
"""Mide las preguntas que piden varias cosas a la vez, contra una instancia de prueba en marcha (nunca la de uso diario).

  python3 -I scripts/eval_compuestas.py --url http://127.0.0.1:19995 --modo rapida|fondo|agente --particion ajuste
"""
import argparse, json, os, re, time, unicodedata, urllib.request

a = argparse.ArgumentParser()
a.add_argument("--url", default="http://127.0.0.1:19995"); a.add_argument("--modo", default="agente", choices=["rapida", "fondo", "agente"])
a.add_argument("--particion", default="ajuste"); a.add_argument("--ids", default=""); a.add_argument("--salida", default="")
o = a.parse_args()
RUTA = {"rapida": "/api/preguntar", "fondo": "/api/preguntar/a-fondo", "agente": "/api/preguntar"}[o.modo]
FALTA = ["no respond", "no encontr", "no encuentr", "no hay", "no consta", "no mencion", "no se mencion", "no figura", "no aparece", "no dice", "no contest", "no esta en", "no est", "no se especific", "no se indica", "no proporcion", "sin respuesta", "falta", "ninguno de los", "el resumen no"]


def llano(t):
    t = "".join(c for c in unicodedata.normalize("NFD", t.lower()) if unicodedata.category(c) != "Mn")
    t = re.sub(r"(?<=\d)[.\u202f\u00a0 ,](?=\d{3}\b)", "", t)
    return " " + re.sub(r"(?<=\d),(?=\d)", ".", t)


def dicho(v, x):
    """Una cifra tiene que estar entera («5» no está en «15» ni en «0.5») y una palabra corta, suelta («ni» no está en «significativo»)."""
    v = llano(v).strip()
    if re.fullmatch(r"[\d.]+", v):
        return re.search(r"(?<![\d.])" + ("0?" if v.startswith(".") else "") + re.escape(v) + r"(?!\d|\.\d)", x) is not None
    return re.search(r"\b" + re.escape(v) + r"\b", x) is not None if len(v) <= 3 else v in x


def pide(metodo, ruta, d=None):
    q = urllib.request.Request(o.url + ruta, json.dumps(d).encode() if d is not None else None, {"content-type": "application/json", "X-RAGIS-Peticion": "1"}, method=metodo)
    return json.load(urllib.request.urlopen(q, timeout=1800))


def tarea(r):
    t = r["tarea"]; t = t["id"] if isinstance(t, dict) else t
    while True:
        x = next(x for x in pide("GET", "/api/tareas")["tareas"] if x["id"] == t)
        if x["estado"] != "en curso":
            d = x.get("resultado") if isinstance(x.get("resultado"), dict) else {}
            return next(p for p in pide("GET", "/api/preguntas")["preguntas"] if p["id"] == d["pregunta"]) if d.get("pregunta") else {"respuesta": str(x)}
        time.sleep(1)


raiz = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
P = [q for q in json.load(open(os.path.join(raiz, "eval", "compuestas.json")))["preguntas"] if (q["id"] in o.ids.split(",") if o.ids else q["particion"] == o.particion)]
bien = total = faltan_bien = faltan = malas = dadas = 0; tiempos = []; guarda = []
for q in P:
    t0 = time.time(); r = pide("POST", RUTA, {"pregunta": q["pregunta"], "modo": o.modo}); r = tarea(r) if "tarea" in r else r; s = time.time() - t0; tiempos.append(s)
    x = llano(re.sub(r"\[\d+\]", "", r.get("respuesta") or "")); marcas = []
    for p in q["partes"]:
        if p.get("falta"):
            si = any(f in x for f in FALTA); faltan += 1; faltan_bien += si; marcas.append("dice que falta" if si else "NO DICE QUE FALTA")
        else:
            si = all(any(dicho(v, x) for v in g) for g in p["hechos"]); total += 1; bien += si; marcas.append("sí" if si else "NO")
    fr = [f for f in r.get("frases", []) if not f.get("quitada")]; dadas += sum(f["estado"] == "respalda" for f in fr); malas += sum(f["estado"] in ("no_consta", "contradice", "sin_cita") for f in fr)
    print(f"{q['id']} · {s:.0f} s · {' | '.join(marcas)} · {q['pregunta'][:110]}\n   → {(r.get('respuesta') or '')[:700]}", flush=True)
    guarda.append({"id": q["id"], "s": round(s, 1), "marcas": marcas, "r": r})
print(json.dumps({"modo": o.modo, "preguntas": len(P), "partes_contestadas": f"{bien} de {total}", "dice_lo_que_falta": f"{faltan_bien} de {faltan}", "frases_respaldadas": dadas, "frases_en_duda": malas, "segundos_media": round(sum(tiempos) / max(1, len(tiempos)), 1), "segundos_max": round(max(tiempos, default=0), 1)}, ensure_ascii=False))
if o.salida:
    json.dump(guarda, open(o.salida, "w"), ensure_ascii=False, indent=1)
