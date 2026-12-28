#!/usr/bin/env python3
"""Textos de la interfaz (argumentos de t(…) y tn(…), y listas de rótulos) que no están en web/idiomas/en.json.

Uso: python3 scripts/textos_interfaz.py            # los que faltan y los que sobran
     python3 scripts/textos_interfaz.py --todos    # todos, uno por línea
"""
import glob, json, re, sys

CADENA = r"'((?:[^'\\\n]|\\.)*)'"


def textos():
    sal = {}
    for f in sorted(glob.glob("web/js/*.js") + glob.glob("web/vistas/*.js")):
        s = open(f).read()
        for m in re.finditer(r"(?<![\w.])t\(\s*" + CADENA, s):
            sal.setdefault(m[1], f)
        # t(condición ? 'uno' : 'otro')
        for m in re.finditer(r"(?<![\w.])t\(([^()'`]*(?:\([^()]*\))?[^()'`]*)\?\s*" + CADENA + r"\s*:\s*" + CADENA, s):
            sal.setdefault(m[2], f); sal.setdefault(m[3], f)
        for m in re.finditer(r"(?<![\w.])tn\((?:[^,()]|\([^()]*\))+,\s*" + CADENA + r",\s*" + CADENA, s):
            sal.setdefault(m[1], f); sal.setdefault(m[2], f)
        # rótulos en listas: constantes en mayúsculas y listas en línea [['clave', 'Rótulo'], …].map(…)
        bloques = [m[0] for m in re.finditer(r"^const [A-Z_]+ = .*?;\n", s, re.S | re.M)] + [m[0] for m in re.finditer(r"\[\[.*?\]\]\.map", s)]
        for b in bloques:
            for m in re.finditer(CADENA, b):
                if re.match(r"[A-ZÁÉÍÓÚÑ¿][a-záéíóúñ]", m[1]) or re.match(r"[a-záéíóúñ]+ [a-záéíóúñ]+", m[1]):
                    sal.setdefault(m[1], f)
    html = open("web/index.html").read()
    for m in re.finditer(r"data-t>([^<]+)<", html):
        sal.setdefault(m[1].strip(), "web/index.html")
    for m in re.finditer(r"<[^>]*data-t-atributos[^>]*>", html):
        for x in re.finditer(r'(?:placeholder|aria-label|title)="([^"]+)"', m[0]):
            sal.setdefault(x[1], "web/index.html")
    return {k.replace("\\'", "'").replace("\\n", "\n"): v for k, v in sal.items()}


if __name__ == "__main__":
    tx = textos()
    if "--todos" in sys.argv:
        print("\n".join(sorted(tx)))
        sys.exit()
    en = json.load(open("web/idiomas/en.json"))
    faltan = {k: v for k, v in tx.items() if k not in en}
    for k, v in sorted(faltan.items(), key=lambda x: (x[1], x[0])):
        print(f"{v}\t{k}")
    sobran = [k for k in en if k not in tx]
    print(f"{len(tx)} textos, faltan {len(faltan)}, sobran {len(sobran)}", *sobran[:20], sep="\n  ", file=sys.stderr)
    sys.exit(1 if faltan else 0)
