"""Pide a RAGIS cómo decir, sin pasarse, las frases de eval/juez-casos.json que su fuente no respalda, y las enseña para leerlas.
No puntúa solo: si cada propuesta dice lo que dice su fuente lo tiene que juzgar quien lee.

    python3 -I scripts/eval_matizar.py --url http://127.0.0.1:19995 --parte ajuste
"""
import argparse, json, pathlib, time, urllib.request

a = argparse.ArgumentParser()
a.add_argument('--url', default='http://127.0.0.1:19995')
a.add_argument('--parte', default='ajuste', help='ajuste o segunda (la segunda no se usa para cambiar nada)')
a.add_argument('--casos', type=int, default=999)
a = a.parse_args()
casos = json.loads((pathlib.Path(__file__).resolve().parent.parent / 'eval/juez-casos.json').read_text())
casos = casos if isinstance(casos, list) else casos['casos']
casos = [c for c in casos if c['parte'] == a.parte and c['esperado'] != 'respalda'][:a.casos]
con, t0 = 0, time.time()
for c in casos:
    t = time.time()
    p = urllib.request.Request(a.url + '/api/escribir/matizar', json.dumps({'frase': c['afirmacion'], 'pasajes': [c['pasaje']]}).encode(),
                               {'Content-Type': 'application/json', 'X-RAGIS-Peticion': '1'})
    m = json.load(urllib.request.urlopen(p, timeout=300))
    con += bool(m['nueva'])
    print(f"{c['id']} · {c['tipo']} · {m['clase']} · {time.time() - t:.1f} s\n  dice:   {c['afirmacion']}\n  fuente: {c['pasaje'][:300]}\n  nueva:  {m['nueva'] or '— ' + m['fuente']}")
print(f'{con} de {len(casos)} con propuesta · {time.time() - t0:.0f} s')
