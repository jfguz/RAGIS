"""¿Da la respuesta la cifra que se pide, o una parecida de otro análisis? Con eval/cifra-pedida.json.

    python3 -I scripts/eval_cifra.py --url http://127.0.0.1:19995 --particion ajuste
"""
import argparse, json, pathlib, re, time, urllib.request

a = argparse.ArgumentParser()
a.add_argument('--url', default='http://127.0.0.1:19995')
a.add_argument('--particion', choices=['ajuste', 'reservada'], default='ajuste')
a.add_argument('--ids', default='', help='solo estas preguntas, separadas por comas')
a = a.parse_args()


def cifras(t):
    t = re.sub(r'\[[\d, ]+\]', '', t)
    return {float(('0' if x[0] in '.,' else '') + x.replace(',', '.')) for x in re.findall(r'(?<![\d.,])(?:\d+[.,]\d+|[.,]\d+|\d+)(?![\d])', t)}


todas = json.loads((pathlib.Path(__file__).resolve().parent.parent / 'eval/cifra-pedida.json').read_text())['preguntas']
bien = otra = nada = avisadas = 0
for q in (q for q in todas if q['particion'] == a.particion and (not a.ids or q['id'] in a.ids.split(','))):
    t = time.time()
    p = urllib.request.Request(a.url + '/api/preguntar', data=json.dumps({'pregunta': q['pregunta']}).encode(), headers={'Content-Type': 'application/json', 'X-RAGIS-Peticion': '1'})
    r = json.load(urllib.request.urlopen(p, timeout=300))
    suyas = cifras(r['respuesta'])
    si, no = any(float(x) in suyas for x in q['vale']), any(float(x) in suyas for x in q['no_vale'])
    estados = [f['estado'] for f in r['frases'] if not f.get('quitada')]
    que = 'bien' if si else 'otra cifra' if no else 'sin cifra'
    bien, otra, nada = bien + si, otra + (not si and no), nada + (not si and not no)
    avisadas += si and 'respalda' not in estados
    corr = [f['antes'] for f in r['frases'] if f.get('antes')]
    print(f"{q['id']} {time.time() - t:.0f} s · {que}{' (y otra)' if si and no else ''} · {','.join(estados)} · {q['pregunta']}\n   → {r['respuesta']}" + (f'\n   antes: {corr}' if corr else ''))
print(f'{a.particion}: {bien} con la cifra pedida · {otra} con otra cifra · {nada} sin cifra · {avisadas} buenas puestas en duda')
