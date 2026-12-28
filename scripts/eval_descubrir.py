"""¿Encuentra «Descubrir» lo que ya se sabe que está relacionado? Cada tema de eval/descubrir.json es una revisión publicada: con
cinco de sus referencias de semilla, cuenta cuántas de las demás salen entre las primeras sugerencias.

La revisión no puede servir de puente: se descarta antes de buscar, y con ella sus gemelas (las obras que copian su lista de
referencias, como las que publican algunas revistas con la revisión por pares). Lo descartado no une a otras dos.

    python3 -I scripts/eval_descubrir.py --url http://127.0.0.1:19995 --particion ajuste --salida /tmp/ajuste.json

Usa un servidor de RAGIS de prueba, crea en él una colección por tema y la borra. Gasta unas 25 peticiones de lista a OpenAlex por
tema (0,0025 $ del cupo gratuito diario). La partición «reservada» se mide una sola vez, con los pesos ya fijados.

Con --relaciones cuenta además cuántos de los conocidos no tienen ninguna relación de citas con las semillas: esos no los puede
encontrar nadie que solo mire quién cita a quién. Son hasta 50 peticiones más por tema.
"""
import argparse, json, os, pathlib, time, urllib.error, urllib.parse, urllib.request

a = argparse.ArgumentParser()
a.add_argument('--url', default='http://127.0.0.1:19995')
a.add_argument('--openalex', default=os.environ.get('RAGIS_OPENALEX', 'https://api.openalex.org'))
a.add_argument('--particion', choices=['ajuste', 'reservada'], default='ajuste')
a.add_argument('--salida', default='')
a.add_argument('--relaciones', action='store_true')
a = a.parse_args()
COPIA = 0.6  # con esta parte de las referencias de la revisión, es la misma revisión


def pide(metodo, ruta, datos=None):
    p = urllib.request.Request(a.url + ruta, method=metodo, data=None if datos is None else json.dumps(datos).encode(), headers={'Content-Type': 'application/json', 'X-RAGIS-Peticion': '1'})
    try:
        return json.load(urllib.request.urlopen(p, timeout=300))
    except urllib.error.HTTPError as e:
        raise SystemExit(f'{metodo} {ruta}: {e.read().decode()}')


def openalex(ruta, **q):
    time.sleep(0.15)
    return json.load(urllib.request.urlopen(f'{a.openalex}/{ruta}' + ('?' + urllib.parse.urlencode(q) if q else ''), timeout=60))


corto = lambda x: x.rsplit('/', 1)[-1]
refs = lambda o: {corto(x) for x in o['referenced_works']}


def esperar(tarea):
    while True:
        t = next(x for x in pide('GET', '/api/tareas')['tareas'] if x['id'] == tarea)
        if t['estado'] != 'en curso':
            return t
        time.sleep(1)


def relaciones(conocidos, semillas, copian, fuera):
    """De qué manera, la más directa, se une cada conocido con alguna semilla. Las obras apartadas no unen."""
    suyas = {corto(s['id']) for s in semillas}
    suyas_refs = set().union(*map(refs, semillas))
    v = openalex('works', filter='openalex:' + '|'.join(k['id'] for k in conocidos), **{'per-page': 100, 'select': 'id,referenced_works'})['results']
    cuenta = {'se_citan': 0, 'comparten_referencias': 0, 'se_citan_juntas': 0, 'ninguna': len(conocidos) - len(v)}
    for o in v:
        w = corto(o['id'])
        if w in suyas_refs or refs(o) & suyas:
            cual = 'se_citan'
        elif refs(o) & suyas_refs:
            cual = 'comparten_referencias'
        else:
            q = openalex('works', filter=f"cites:{w},cites:{'|'.join(sorted(suyas))}", **{'per-page': 100, 'select': 'id,referenced_works'})['results']
            cual = 'se_citan_juntas' if any(corto(x['id']) not in fuera and not copian(x) for x in q) else 'ninguna'
        cuenta[cual] += 1
    return cuenta


def con_motivo(o):
    m = o['motivos']
    return bool(m['la_citan'] or m['cita_a'] or m['junto_a'] or m['comparte_con'])


todas = json.loads((pathlib.Path(__file__).resolve().parent.parent / 'eval/descubrir.json').read_text())['temas']
sal = []
for t in (t for t in todas if t['particion'] == a.particion):
    c = pide('POST', '/api/descubrir', {'nombre': 'Medida: ' + t['tema'], 'dois': '\n'.join(t['semillas'])})['id']
    rev = openalex('works/doi:' + t['revision']['doi'], select='id,referenced_works')
    semillas = [openalex('works/doi:' + d, select='id,referenced_works') for d in t['semillas']]
    suyas = [corto(s['id']) for s in semillas]
    copian = lambda o: len(refs(o) & refs(rev)) >= COPIA * len(rev['referenced_works'])
    juntas = openalex('works', filter=','.join('cites:' + s for s in suyas), **{'per-page': 100, 'select': 'id,referenced_works'})['results']
    fuera = {corto(rev['id'])} | {corto(o['id']) for o in juntas if copian(o)}
    for w in fuera:
        pide('POST', f'/api/descubrir/{c}/descartes', {'obra': w})
    t0 = time.time()
    fin = esperar(pide('POST', f'/api/descubrir/{c}/buscar', {})['tarea'])
    seg = time.time() - t0
    assert fin['estado'] == 'terminada', fin
    r = pide('GET', f'/api/descubrir/{c}')
    # las gemelas que no citan a las cinco se ven ahora
    for o in [o for o in r['obras'] if len(o['motivos']['cita_a']) >= 2 and copian(openalex('works/' + o['obra'], select='id,referenced_works'))]:
        pide('POST', f'/api/descubrir/{c}/descartes', {'obra': o['obra']})
        fuera.add(o['obra'])
    r = pide('GET', f'/api/descubrir/{c}')
    pide('DELETE', f'/api/descubrir/{c}')
    con = {k['id'] for k in t['conocidos']}
    dois = {k['doi'] for k in t['conocidos'] if k['doi']}
    acierta = lambda o: o['obra'] in con or o['doi'] in dois
    # como filtraría quien lee: hasta el año en que se publicó la revisión, que no pudo citar lo posterior
    hasta = [o for o in r['obras'] if (o['anio'] or 0) <= t['revision']['anio']]
    n = len(t['conocidos'])
    fila = {'tema': t['tema'], 'conocidos': n, 'gemelas': len(fuera) - 1, 'en_100': sum(map(acierta, hasta[:100])), 'en_100_sin_filtro': sum(map(acierta, r['obras'][:100])), 'en_todas': sum(map(acierta, r['obras'])),
            'sugerencias': len(r['obras']), 'con_motivo': sum(map(con_motivo, r['obras'])), 'segundos': round(seg, 1), 'aviso': r['aviso']}
    if a.relaciones:
        fila['relaciones'] = relaciones(t['conocidos'], semillas, copian, fuera)
    sal.append(fila)
    print(f"{t['tema'][:58]:58} {fila['en_100'] / n:5.0%} ({fila['en_100']}/{n})  sin filtrar por año {fila['en_100_sin_filtro'] / n:4.0%}  entre {len(r['obras'])}: {fila['en_todas'] / n:4.0%}  con motivo {fila['con_motivo']}/{len(r['obras'])}  {seg:.0f} s  {r['aviso']} {fila.get('relaciones', '')}", flush=True)
media = lambda k: sum(f[k] / f['conocidos'] for f in sal) / len(sal)
juntos = sum(f['en_100'] for f in sal) / sum(f['conocidos'] for f in sal)
print(f"{a.particion}: media de los temas {media('en_100'):.0%} (sin filtrar por año {media('en_100_sin_filtro'):.0%}); todos los conocidos juntos {juntos:.0%}; entre todas las sugerencias {media('en_todas'):.0%}")
if a.relaciones:
    print(f"sin ninguna relación de citas con las semillas: {sum(f['relaciones']['ninguna'] for f in sal)} de {sum(f['conocidos'] for f in sal)}")
if a.salida:
    pathlib.Path(a.salida).write_text(json.dumps({'particion': a.particion, 'fecha': time.strftime('%Y-%m-%d'), 'temas': sal}, ensure_ascii=False, indent=1) + '\n')
