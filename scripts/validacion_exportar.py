#!/usr/bin/env python3
"""Exporta las preguntas del conjunto de referencia a un CSV para que una persona las revise (apartado 1.1 del plan).
Uso: python3 -I scripts/validacion_exportar.py eval/privado/oro-con-texto.json revision.csv
Usa la versión CON texto (eval/privado/, que NO se versiona). Columnas que la persona rellena: pregunta_valida (si/no),
respuesta_correcta (si/no/corregir), pasaje_respalda (si/no), comentario. No se publica nada con texto de artículos."""
import csv, json, sys

def main(entrada, salida):
    d = json.load(open(entrada))
    with open(salida, "w", newline="", encoding="utf-8-sig") as f:
        w = csv.writer(f)
        w.writerow(["id", "particion", "pregunta", "respuesta_esperada", "pasaje_de_evidencia", "pregunta_valida", "respuesta_correcta", "pasaje_respalda", "comentario"])
        for q in d["preguntas"]:
            ev = " || ".join((e.get("fragmento") or "")[:400] for e in (q.get("evidencia") or []))
            w.writerow([q["id"], q.get("particion", ""), q["pregunta"], q.get("respuesta_esperada", ""), ev, "", "", "", ""])
    print(f"{len(d['preguntas'])} preguntas en {salida}")

if __name__ == "__main__":
    main(*sys.argv[1:3])
