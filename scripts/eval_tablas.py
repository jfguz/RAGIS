"""¿Encuentra la búsqueda la fila de la tabla donde está el dato? Con eval/tablas.json. No usa el modelo que redacta.

    python3 -I scripts/eval_tablas.py --url http://127.0.0.1:19995
"""
import argparse, json, pathlib, urllib.parse, urllib.request

a = argparse.ArgumentParser()
a.add_argument('--url', default='http://127.0.0.1:19995')
a = a.parse_args()


def llano(s):
    return s.replace('−', '-').replace('–', '-')


def pedir(ruta):
    return json.load(urllib.request.urlopen(a.url + ruta, timeout=120))


todas = json.loads((pathlib.Path(__file__).resolve().parent.parent / 'eval/tablas.json').read_text())['preguntas']
puestos = []
for q in todas:
    r = pedir('/api/buscar?k=10&q=' + urllib.parse.quote(q['pregunta']))
    pasajes = next(v for v in r.values() if isinstance(v, list))
    p = next((i for i, x in enumerate(pasajes, 1) if x.get('titulo', '').startswith(q['documento'][:60]) and all(llano(z) in llano(x['texto']) for z in q['debe'])), 0)
    puestos.append(p)
    if not 0 < p <= 5:
        print(f"{q['id']} {'no sale' if not p else f'puesto {p}'} · {q['pregunta']}")
print(f"entre los 5 primeros: {sum(0 < p <= 5 for p in puestos)} de {len(todas)} · entre los 8: {sum(0 < p <= 8 for p in puestos)}")
