"""¿Encuentra la búsqueda el artículo que toca cuando la pregunta no usa las palabras del campo? No redacta nada.
   python3 -I scripts/eval_llano.py --url http://127.0.0.1:19995"""
import argparse
import json
import pathlib
import urllib.parse
import urllib.request

a = argparse.ArgumentParser()
a.add_argument('--url', default='http://127.0.0.1:19995')
a = a.parse_args()
casos = json.loads((pathlib.Path(__file__).parent.parent / 'eval/llano.json').read_text())['casos']
seis = ocho = 0
for c in casos:
    r = json.load(urllib.request.urlopen(f"{a.url}/api/buscar?{urllib.parse.urlencode({'q': c['pregunta'], 'k': 8})}", timeout=120))
    docs = [x['doc_id'] for x in r['encontrados']]
    puesto = next((i + 1 for i, d in enumerate(docs) if d in c['docs']), None)
    seis += bool(puesto and puesto <= 6)
    ocho += bool(puesto)
    print(f"{puesto or '—':>2}  {c['pregunta']}")
print(f'{seis} entre los 6 primeros y {ocho} entre los 8 primeros, de {len(casos)}')
