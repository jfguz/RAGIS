#!/usr/bin/env python3
"""Reglas de CSS cuyas clases no aparecen en la interfaz. Con --quitar las borra de los archivos."""
import glob, re, sys

js = "".join(open(f).read() for f in glob.glob("web/js/*.js") + glob.glob("web/vistas/*.js") + ["web/index.html"])
usada = lambda c: re.search(r"(?<![\w-])" + re.escape(c) + r"(?![\w-])", js) is not None
for f in sorted(glob.glob("web/estilos/*.css")):
    css = open(f).read()
    def regla(m):
        sel = [s.strip() for s in re.sub(r"/\*.*?\*/", "", m[2], flags=re.S).split(",")]
        if sel[0].startswith("@") or sel[0] in ("from", "to", "50%"):
            return m[0]
        vivos = [s for s in sel if all(usada(c) for c in re.findall(r"\.([a-zA-Z][\w-]*)", s))]
        if len(vivos) == len(sel):
            return m[0]
        print(f"{f}: {', '.join(s for s in sel if s not in vivos)}")
        return m[1] + ", ".join(vivos) + " {" + m[3] + "}" if vivos else ""
    nuevo = re.sub(r"(^|(?<=[}{;/])\s*)([^{}@/;]+?)\s*\{([^{}]*)\}", regla, css)
    if "--quitar" in sys.argv and nuevo != css:
        nuevo = re.sub(r"/\* [^*]*\*/\n(?=\n|/\*|$)", "", re.sub(r"\n{3,}", "\n\n", nuevo))
        open(f, "w").write(nuevo)
