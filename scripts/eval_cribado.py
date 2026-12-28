"""Hace listas de cribado etiquetadas con PubMed para medir el orden de cribado de RAGIS.

Cada lista es una búsqueda amplia; se dan por pertinentes los artículos que las personas de la NLM indizaron con un término
MeSH concreto. RAGIS solo ve el título y el resumen. Los resúmenes son de sus autores: el archivo no se publica.

    python3 -I scripts/eval_cribado.py listas.json && rust-ragis eval --cribado listas.json
"""
import json, sys, time, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

LISTAS = [  # nombre, búsqueda, término MeSH de lo pertinente, pregunta de la revisión, para ajustar o para medir
    ('Sentido de la vida y suicidio', '"meaning in life"[tiab] OR "purpose in life"[tiab]', ['Suicide', 'Suicidal Ideation', 'Suicide, Attempted', 'Suicide Prevention'], 'Meaning or purpose in life and suicidal ideation or suicide', 'ajuste'),
    ('Soledad y demencia', '"loneliness"[tiab] AND "aged"[mh]', ['Dementia', 'Alzheimer Disease'], 'Loneliness and dementia in older adults', 'ajuste'),
    ('Jubilación y depresión', '"retirement"[tiab]', ['Depression', 'Depressive Disorder', 'Depressive Disorder, Major'], 'Depression after retirement', 'medir'),
    ('Resiliencia y enfermería', '"resilience, psychological"[mh] AND "burnout"[tiab]', ['Students, Nursing', 'Nurses', 'Nursing Staff, Hospital'], 'Resilience and burnout in nurses', 'medir'),
    ('Mindfulness y dolor', '"mindfulness"[mh]', ['Chronic Pain', 'Low Back Pain', 'Fibromyalgia', 'Pain'], 'Mindfulness for chronic pain', 'medir'),
    ('Yoga y cáncer', '"yoga"[mh]', ['Neoplasms', 'Breast Neoplasms'], 'Yoga for people with cancer', 'medir'),
]
CUANTOS = 1000
API = 'https://eutils.ncbi.nlm.nih.gov/entrez/eutils/'


def pide(ruta, **d):
    time.sleep(0.5)
    datos = urllib.parse.urlencode({'db': 'pubmed', 'tool': 'ragis-eval', **d}).encode()
    return urllib.request.urlopen(urllib.request.Request(API + ruta, datos, {'User-Agent': 'RAGIS-eval'}), timeout=120).read()


sale = []
for nombre, busqueda, pertinentes, guia, parte in LISTAS:
    ids = json.loads(pide('esearch.fcgi', term=f'({busqueda}) AND hasabstract AND medline[sb]', retmax=CUANTOS, retmode='json', sort='pub_date'))['esearchresult']['idlist']
    registros = []
    for i in range(0, len(ids), 200):
        for a in ET.fromstring(pide('efetch.fcgi', id=','.join(ids[i:i + 200]), retmode='xml')).iter('PubmedArticle'):
            mesh = {d.text for d in a.iter('DescriptorName')}
            titulo = ''.join(a.find('.//ArticleTitle').itertext())
            resumen = ' '.join(''.join(x.itertext()) for x in a.iter('AbstractText'))
            if mesh and resumen:
                registros.append({'pmid': a.findtext('.//PMID'), 'titulo': titulo, 'resumen': resumen, 'incluir': bool(mesh & set(pertinentes))})
    print(nombre, len(registros), 'registros,', sum(r['incluir'] for r in registros), 'pertinentes', file=sys.stderr)
    sale.append({'nombre': nombre, 'parte': parte, 'guia': guia, 'registros': registros})
json.dump(sale, open(sys.argv[1], 'w'), ensure_ascii=False)
