"""Repite cada análisis de esta carpeta y lo compara con lo guardado.
Repeats each analysis in this folder and compares it with what was saved.

    python3 -m pip install -r requirements.txt
    python3 comprobar.py        (check.py)

No cambia nada: corre cada guion en una carpeta temporal. / Changes nothing: each script runs in a temporary folder."""
import json
import math
import pathlib
import shutil
import subprocess
import sys
import tempfile

AQUI = pathlib.Path(__file__).resolve().parent


def distintos(a, b, donde=""):
    """Los sitios donde no dan lo mismo. Los números, con seis cifras: cambian un poco de un equipo a otro."""
    if isinstance(a, dict) and isinstance(b, dict):
        return [x for k in sorted(set(a) | set(b)) for x in distintos(a.get(k), b.get(k), f"{donde}/{k}")]
    if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        return [x for i, (p, q) in enumerate(zip(a, b)) for x in distintos(p, q, f"{donde}/{i}")]
    if type(a) in (int, float) and type(b) in (int, float):
        return [] if math.isclose(a, b, rel_tol=1e-6, abs_tol=1e-8) else [f"{donde}: {a} ≠ {b}"]
    return [] if a == b else [f"{donde}: {a!r} ≠ {b!r}"]


mal = hechos = 0
for guion in sorted([*AQUI.glob("*/guion.py"), *AQUI.glob("*/script.py")]):
    carpeta = guion.parent
    resultado = "resultado.json" if guion.name == "guion.py" else "result.json"
    guardado = json.loads((carpeta / resultado).read_text(encoding="utf-8"))
    if (carpeta / "sin-datos.txt").exists() or (carpeta / "no-data.txt").exists():
        print(f"—   {carpeta.name}: sin datos / no data")
        continue
    with tempfile.TemporaryDirectory() as t:
        for x in (guion.name, "datos.csv"):
            if (carpeta / x).exists():
                shutil.copy(carpeta / x, t)
        r = subprocess.run([sys.executable, "-X", "utf8", guion.name], cwd=t, capture_output=True, text=True, encoding="utf-8")
        salida = pathlib.Path(t) / "salida.json"
        if r.returncode or not salida.exists():
            fallos = [(r.stderr.strip().splitlines() or ["?"])[-1]]
        else:
            nuevo = json.loads(salida.read_text(encoding="utf-8"))
            fallos = distintos({k: guardado.get(k) for k in ("n", "fuera", "crudo")}, {k: nuevo.get(k) for k in ("n", "fuera", "crudo")})
    hechos += 1
    mal += bool(fallos)
    print(f"{'NO ' if fallos else 'ok '} {carpeta.name}")
    for x in fallos[:5]:
        print(f"      {x}")
print(f"\n{hechos - mal} / {hechos}")
sys.exit(1 if mal else 0)
