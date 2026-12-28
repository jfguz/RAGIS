"""Compara la respuesta rápida y la de «A fondo» con las preguntas amplias de eval/preguntas-amplias.json: qué parte de los
artículos que debía nombrar nombra, y cuántos nombra sin que traten de eso. Las preguntas valen para la biblioteca de prueba.

    python3 -I scripts/eval_a_fondo.py --url http://127.0.0.1:19995 --modo fondo --particion ajuste
"""
import argparse, json, pathlib, time, urllib.request

a = argparse.ArgumentParser()
a.add_argument('--url', default='http://127.0.0.1:19995')
a.add_argument('--modo', choices=['rapida', 'fondo'], default='rapida')
a.add_argument('--particion', choices=['ajuste', 'reservada'], default='ajuste')
a.add_argument('--ids', default='', help='solo estas preguntas, separadas por comas')
a = a.parse_args()


def pide(metodo, ruta, datos=None):
    p = urllib.request.Request(a.url + ruta, method=metodo, data=None if datos is None else json.dumps(datos).encode(),
                               headers={'Content-Type': 'application/json', 'X-RAGIS-Peticion': '1'})
    return json.load(urllib.request.urlopen(p, timeout=900))


def a_fondo(pregunta):
    i = pide('POST', '/api/preguntar/a-fondo', {'pregunta': pregunta})['tarea']['id']
    while True:
        t = next(x for x in pide('GET', '/api/tareas')['tareas'] if x['id'] == i)
        if t['estado'] != 'en curso':
            break
        time.sleep(3)
    assert t['estado'] == 'terminada', t
    return next(x for x in pide('GET', '/api/preguntas')['preguntas'] if x['id'] == t['resultado']['pregunta'])


todas = json.loads((pathlib.Path(__file__).resolve().parent.parent / 'eval/preguntas-amplias.json').read_text())['preguntas']
cobertura, en_resumen, ajenos, nombrados = [], [], 0, 0
for q in (q for q in todas if q['particion'] == a.particion and (not a.ids or q['id'] in a.ids.split(','))):
    t0 = time.time()
    r = pide('POST', '/api/preguntar', {'pregunta': q['pregunta']}) if a.modo == 'rapida' else a_fondo(q['pregunta'])
    if a.modo == 'fondo':
        articulos = (r.get('detalle') or {}).get('articulos', [])
        docs = {x['doc_id'] for x in articulos}
        # lo que se lee primero es el resumen: ¿están ahí los artículos que mejor contestan?
        citados = {articulos[n - 1]['doc_id'] for z in r['frases'] if not z.get('quitada') for n in z.get('citas') or []}
        if q['debe']:
            en_resumen.append(len(citados & set(q['debe'])) / len(q['debe']))
    else:
        docs = {f['doc_id'] for f in r['fuentes'] if any(f['n'] in (z.get('citas') or []) and not z.get('quitada') for z in r['frases'])}
    debe, puede = set(q['debe']), set(q['puede'])
    ajenos, nombrados = ajenos + len(docs - debe - puede), nombrados + len(docs)
    if debe:
        cobertura.append(len(docs & debe) / len(debe))
    print(f"{q['id']} {q['pregunta']} · {time.time() - t0:.0f} s\n  {len(docs & debe)} de {len(debe)} · faltan {sorted(debe - docs)} · ajenos {sorted(docs - debe - puede)}\n  {r['respuesta']}")
if cobertura:
    print(f'{a.modo}, {a.particion}: nombra el {100 * sum(cobertura) / len(cobertura):.0f} % de lo que debía · {ajenos} ajenos de {nombrados}'
          + (f' · en el resumen, el {100 * sum(en_resumen) / len(en_resumen):.0f} %' if en_resumen else ''))
