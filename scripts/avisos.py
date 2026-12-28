#!/usr/bin/env python3
"""Escribe NOTICE con todo lo de otros que lleva RAGIS y, si se le da una carpeta, junta ahí los textos de sus licencias.

  python3 scripts/avisos.py                 → NOTICE
  python3 scripts/avisos.py licencias-rust  → además, licencias-rust/<paquete>-<versión>.txt
"""
import json, pathlib, re, subprocess, sys

RAIZ = pathlib.Path(__file__).resolve().parent.parent
CABEZA = """RAGIS
Copyright (C) 2026 José Fernando Guzmán Madrid
Licencia: AGPL-3.0-or-later (LICENSE)
Desarrollo: Claude (Anthropic). Creación, investigación y seguimiento: José Fernando Guzmán Madrid.

RAGIS lleva dentro, o usa, el trabajo de otras personas. Cada parte conserva su licencia.

== Dentro del programa ==
PDFium · The PDFium Authors · BSD-3-Clause y Apache-2.0 · https://pdfium.googlesource.com/pdfium/
  (con FreeType, ICU, OpenJPEG, libjpeg-turbo y otras: sus textos van en licencias-pdfium/)
SQLite · D. Richard Hipp y colaboradores · dominio público · https://sqlite.org
Estilos de cita · Citation Style Language · CC BY-SA 3.0 · https://citationstyles.org
  (los que trae Hayagriva, y los que la persona elige del repositorio oficial, con sus autores y su licencia dentro del
  archivo. Se guardan sin cambios; al usarlos, RAGIS completa los que no dicen cómo se escriben los autores)

== Programas y modelos aparte, si la persona los instala ==
Ollama · MIT · https://ollama.com
BGE-M3 · BAAI · MIT · https://huggingface.co/BAAI/bge-m3
Whisper (large-v3-turbo y small) · OpenAI · MIT y Apache-2.0 · https://huggingface.co/openai/whisper-large-v3-turbo https://huggingface.co/openai/whisper-small
Python · PSF · https://www.python.org
NumPy, SciPy, pandas, statsmodels · BSD-3-Clause · https://numpy.org https://scipy.org https://pandas.pydata.org https://www.statsmodels.org
Office.js · Microsoft · de Microsoft, no va dentro de RAGIS: lo baja Word al abrir el panel de citas · https://github.com/OfficeDev/office-js
Tesseract OCR · Apache-2.0 · https://github.com/tesseract-ocr/tesseract
Poppler · GPL-2.0-or-later · https://poppler.freedesktop.org

== Ideas de otros proyectos (sin copiar su código) ==
claude-scholar · Copyright (c) 2026 Gaorui Zhang · MIT · https://github.com/Galaxy-Dawn/claude-scholar
  Los recorridos para responder a los revisores, la ficha de la pregunta de investigación, no afirmar más que la fuente y
  el lienzo de Obsidian con la literatura.
affectUI · Copyright (c) 2026 Florian Höller (adfects) · MIT · https://github.com/flohoeller/affectui
  Los pasos que se abren, las fases del trabajo, lo que espera una decisión, la ficha al pasar por una cita y los filtros en etiquetas.
statcheck · Michèle B. Nuijten, Sacha Epskamp · GPL-3.0 · https://github.com/MicheleNuijten/statcheck
  Volver a calcular los valores p que publica un artículo.
scrutiny · Lukas Jung · MIT · https://github.com/lhdjung/scrutiny
  Comprobar si un porcentaje es posible con esa muestra.
Zotero · Corporation for Digital Scholarship · AGPL-3.0 · https://github.com/zotero/zotero
  El formato de los campos de cita en Word: un documento de RAGIS vale en Zotero, y al revés.
ODDPub · QUEST Center · AGPL-3.0 · https://github.com/quest-bih/oddpub
rtransparent · Stylianos Serghiou · GPL-3.0 · https://github.com/serghiou/rtransparent
  Encontrar qué declara un artículo: datos, código, registro, financiación y conflictos de interés.
robvis · Luke McGuinness · MIT · https://github.com/mcguinlu/robvis
  Las figuras del riesgo de sesgo y las columnas de su tabla.
ASReview · The ASReview Authors · Apache-2.0 · https://github.com/asreview/asreview
  Ordenar el cribado según las decisiones ya tomadas.
REFI-QDA · https://www.qdasoftware.org · formato de intercambio de análisis cualitativo

metafor · Wolfgang Viechtbauer · GPL-2.0-or-later · https://www.metafor-project.org
  Los resultados con los que se compara el metaanálisis; sus datos de ejemplo están en tests/datos/metafor.json.

== Métodos y guías que RAGIS sigue, explicados con palabras propias ==
PRISMA 2020 · Page y otros, 2021 · CC BY 4.0 · https://www.prisma-statement.org
PRISMA-P · Moher, Shamseer y otros, 2015 · CC BY 4.0 · PRISMA-S · Rethlefsen y otros, 2021 · CC BY 4.0
STROBE · von Elm y otros, 2007 · https://www.strobe-statement.org
COSMIN · Mokkink, Terwee, Prinsen y otros · https://www.cosmin.nl
SRQR · O'Brien y otros, 2014
COREQ · Tong, Sainsbury y Craig, 2007
RoB 2 · Sterne y otros, 2019 · ROBINS-I · Sterne y otros, 2016 · https://www.riskofbias.info
QUADAS-2 · Whiting y otros, 2011 · QUIPS · Hayden y otros, 2013
GRADE · The GRADE Working Group · https://www.gradeworkinggroup.org
Plantillas de prerregistro · Center for Open Science · https://osf.io

== Datos de los artículos, en el momento de buscarlos ==
OpenAlex, Crossref, PubMed, Europe PMC, DataCite, DOAJ, arXiv, Unpaywall y Open Library.
Gracias a arXiv por su acceso abierto e interoperable.
Scopus y Web of Science, solo con la clave de cada persona y según las condiciones de quien la da.

"""


def paquetes():
    d = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=RAIZ, check=True, capture_output=True, text=True).stdout)
    raiz = d["resolve"]["root"]
    return sorted((p for p in d["packages"] if p["id"] != raiz), key=lambda p: (p["name"].lower(), p["version"]))


def main():
    if any(a.startswith("-") for a in sys.argv[1:]):
        sys.exit("Uso: python3 scripts/avisos.py [carpeta donde dejar los textos de las licencias]")
    ps = paquetes()
    lineas = []
    for p in ps:
        autores = ", ".join(re.sub(r"\s*(<[^>]*>|\S+@\S+)", "", a) for a in p["authors"][:3])  # sin correos
        lineas.append(" · ".join(x for x in [f"{p['name']} {p['version']}", autores, p["license"] or "ver su archivo de licencia", p["repository"] or ""] if x))
    (RAIZ / "NOTICE").write_text(f"{CABEZA}== Bibliotecas de Rust ({len(ps)}) ==\n" + "\n".join(lineas) + "\n", encoding="utf-8")
    print(f"NOTICE: {len(ps)} bibliotecas; sin licencia declarada: {[p['name'] for p in ps if not p['license']]}")
    if len(sys.argv) > 1:
        destino = pathlib.Path(sys.argv[1])
        destino.mkdir(parents=True, exist_ok=True)
        sin = []
        for p in ps:
            carpeta = pathlib.Path(p["manifest_path"]).parent
            textos = sorted(f for f in carpeta.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|copyright|unlicense)", f.name))
            if not textos:
                sin.append(p["name"])
                continue
            cuerpo = "\n\n".join(f"--- {f.name} ---\n{f.read_text(encoding='utf-8', errors='replace').strip()}" for f in textos)
            (destino / f"{p['name']}-{p['version']}.txt").write_text(cuerpo + "\n", encoding="utf-8")
        print(f"{len(ps) - len(sin)} textos en {destino}; sin archivo propio (vale el texto estándar de la licencia que declaran): {len(sin)}")


main()
