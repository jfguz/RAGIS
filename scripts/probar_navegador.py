#!/usr/bin/env python3
"""Prueba la extensión del navegador (carpeta `navegador/`) en un Edge, Chrome o Chromium sin ventana y con un perfil vacío que se
borra al acabar. Solo usa la biblioteca estándar.

  probar_navegador.py entera --ragis http://127.0.0.1:19991 --clave CLAVE   instala la extensión y guarda páginas de prueba
  probar_navegador.py bajar CARPETA                                         baja las 50 páginas de eval/navegador.json, una vez cada una
  probar_navegador.py leer CARPETA                                          pasa `leer.js` por las páginas guardadas en CARPETA
  probar_navegador.py medir CARPETA --ragis URL --clave CLAVE               lo leído y lo que propone RAGIS, contra lo que se ve en ellas
"""
import argparse, base64, gzip, json, os, queue, re, shutil, subprocess, sys, tempfile, threading, time, unicodedata
from pathlib import Path
from urllib import error, parse, request, robotparser

AQUI = Path(__file__).resolve().parent.parent
EXTENSION = AQUI / "navegador"
ORO = AQUI / "eval" / "navegador.json"
NAVEGADORES = ["/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
               "/Applications/Chromium.app/Contents/MacOS/Chromium", "/usr/bin/microsoft-edge", "/usr/bin/google-chrome", "/usr/bin/chromium"]


class Navegador:
    """Habla con el navegador por su protocolo de desarrollo, a través de dos tuberías."""

    def __init__(self, ruta=None):
        ruta = ruta or next((n for n in NAVEGADORES if os.path.exists(n)), None)
        if not ruta:
            sys.exit("No hay Edge, Chrome ni Chromium: indica dónde está con --navegador.")
        self.perfil = tempfile.mkdtemp(prefix="ragis-navegador-")
        a_el, de_el = os.pipe(), os.pipe()

        def tuberias():
            r, w = os.dup(a_el[0]), os.dup(de_el[1])
            os.dup2(r, 3), os.dup2(w, 4)

        self.proceso = subprocess.Popen(
            [ruta, "--headless=new", "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", f"--user-data-dir={self.perfil}", "--no-first-run", "--no-default-browser-check",
             "--disable-sync", "--disable-background-networking", "--disable-component-update", "--mute-audio", "--lang=es", "--host-resolver-rules=MAP *.ejemplo.test 127.0.0.1", "--window-size=1200,900", "about:blank"],
            preexec_fn=tuberias, close_fds=False, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(a_el[0]), os.close(de_el[1])
        self.salida, self.entrada = os.fdopen(a_el[1], "wb", 0), os.fdopen(de_el[0], "rb", 0)
        self.n, self.espera, self.turno, self.al_llegar = 0, {}, threading.Lock(), {}
        threading.Thread(target=self._leer, daemon=True).start()

    def _leer(self):
        resto = b""
        while True:
            try:
                b = os.read(self.entrada.fileno(), 1 << 16)
            except OSError:
                break
            if not b:
                break
            *mensajes, resto = (resto + b).split(b"\0")
            for m in mensajes:
                v = json.loads(m)
                if "id" in v:
                    self.espera.pop(v["id"]).put(v)
                elif v["method"] in self.al_llegar:
                    threading.Thread(target=self.al_llegar[v["method"]], args=(v,), daemon=True).start()

    def pide(self, metodo, sesion=None, plazo=30, **p):
        q = queue.Queue()
        with self.turno:
            self.n += 1
            self.espera[self.n] = q
            b = memoryview(json.dumps({"id": self.n, "method": metodo, "params": p, **({"sessionId": sesion} if sesion else {})}).encode() + b"\0")
            while b:  # una página grande no cabe de una vez en la tubería
                b = b[self.salida.write(b):]
        v = q.get(timeout=plazo)
        if "error" in v:
            raise RuntimeError(f"{metodo}: {v['error']['message']}")
        return v["result"]

    def pestana(self, url="about:blank"):
        t = self.pide("Target.createTarget", url=url)["targetId"]
        return t, self.unir(t)

    def unir(self, destino):
        return self.pide("Target.attachToTarget", targetId=destino, flatten=True)["sessionId"]

    def js(self, sesion, codigo, **p):
        r = self.pide("Runtime.evaluate", sesion, expression=codigo, returnByValue=True, awaitPromise=True, **p)
        if "exceptionDetails" in r:
            raise RuntimeError(json.dumps(r["exceptionDetails"], ensure_ascii=False)[:600])
        return r["result"].get("value")

    def hasta(self, sesion, codigo, plazo=20):
        fin = time.time() + plazo
        while time.time() < fin:
            v = self.js(sesion, codigo)
            if v:
                return v
            time.sleep(0.1)
        raise TimeoutError(f"no llegó: {codigo}\n{self.js(sesion, 'document.body.innerText')}")

    def cerrar(self):
        try:
            self.pide("Browser.close", plazo=5)
        except Exception:
            pass
        try:
            self.proceso.wait(10)
        except subprocess.TimeoutExpired:
            self.proceso.kill()
        shutil.rmtree(self.perfil, ignore_errors=True)


# ------------------------------------------------------------------ la extensión entera, contra un RAGIS en marcha

# El DOI de prueba de Crossref: una obra de broma, firmada por un autor que no existe
OBRA = '<meta name="citation_title" content="Toward a Unified Theory of High-Energy Metaphysics: Silly String Theory"><meta name="citation_author" content="Josiah Carberry"><meta name="citation_publication_date" content="2008/08/13"><meta name="citation_journal_title" content="Journal of Psychoceramics"><meta name="citation_doi" content="10.5555/12345678">'
PAGINAS = {
    "/articulo": f'<html lang="en"><head>{OBRA}</head><body><h1>Silly String Theory</h1>',
    "/trampa": '<html lang="es"><head><meta name="citation_title" content="&lt;img src=x onerror=&quot;window.mal=1&quot;&gt;Una página con &lt;b&gt;trampa&lt;/b&gt; de prueba"><meta name="citation_author" content="Vera, Ana"><meta name="citation_date" content="2019"></head><body>',
    "/lista": '<html lang="es"><body><ul>' + "".join(f'<li><h3>Resultado de búsqueda número {i}</h3> <a href="https://doi.org/{d}">https://doi.org/{d}</a></li>' for i, d in enumerate(["10.5555/12345678", "10.5555/ragis-no-existe-1"], 1)) + "</ul>",
    "/portada": "<html lang=es><body><h1></h1><p>Nada que guardar</p>",
}


def pdf(texto):
    c = f"BT /F1 12 Tf 72 720 Td ({texto}) Tj ET"
    o = ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>", "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
         "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>", f"<< /Length {len(c)} >>\nstream\n{c}\nendstream"]
    s, pos = "%PDF-1.4\n", []
    for i, x in enumerate(o, 1):
        pos.append(len(s))
        s += f"{i} 0 obj\n{x}\nendobj\n"
    xref = len(s)
    s += f"xref\n0 {len(o) + 1}\n0000000000 65535 f \n" + "".join(f"{p:010} 00000 n \n" for p in pos) + f"trailer\n<< /Size {len(o) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    return s.encode()


def servir():
    """Una revista de mentira. Su PDF solo se da a quien trae la cookie que puso la página, como con un acceso por suscripción."""
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    class Revista(BaseHTTPRequestHandler):
        def do_GET(self):
            ruta = self.path.split("?")[0]
            if ruta == "/articulo.pdf":
                dentro = "acceso=si" in (self.headers.get("cookie") or "")
                tipo, cuerpo = ("application/pdf", pdf("Un articulo de suscripcion inventado sobre la memoria de las personas mayores en Montevideo.")) if dentro else ("text/html", b"<h1>Inicia sesion</h1>")
                self.send_response(200 if dentro else 403)
            else:
                tipo, cuerpo = "text/html; charset=utf-8", PAGINAS.get(ruta, "").encode()
                self.send_response(200 if ruta in PAGINAS else 404)
                self.send_header("set-cookie", "acceso=si; Path=/; HttpOnly; SameSite=Lax")
            self.send_header("content-type", tipo), self.send_header("content-length", str(len(cuerpo))), self.end_headers()
            self.wfile.write(cuerpo)

        def log_message(self, *a):
            pass

    s = ThreadingHTTPServer(("127.0.0.1", 0), Revista)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return f"http://revista.ejemplo.test:{s.server_port}"


class Extension:
    def __init__(self, n):
        self.n, self.id = n, n.pide("Extensions.loadUnpacked", path=str(EXTENSION))["id"]

    def pulsar(self, url):
        """Abre `url` y pulsa el icono: devuelve la ventana de la extensión."""
        t, s = self.n.pestana(url)
        self.n.pide("Target.activateTarget", targetId=t)
        self.n.hasta(s, "document.readyState === 'complete'") if not url.endswith(".pdf") else time.sleep(2)
        tab = next(x for x in self.n.pide("Target.getTargets", filter=[{"type": "tab"}])["targetInfos"] if (x.get("embedderData") or {}).get("tabActive"))
        self.n.pide("Extensions.triggerAction", id=self.id, targetId=tab["targetId"])
        for _ in range(50):
            v = [x for x in self.n.pide("Target.getTargets", filter=[{"type": "page"}])["targetInfos"] if self.id in x["url"]]
            if v:
                self.pagina = s
                v = self.n.unir(v[-1]["targetId"])
                self.n.hasta(v, "document.readyState === 'complete' && !!document.querySelector('button')")
                return v
            time.sleep(0.1)
        raise TimeoutError("la ventana de la extensión no se abrió")

    def cerrar(self):
        for x in self.n.pide("Target.getTargets", filter=[{"type": "page"}])["targetInfos"]:
            if self.id in x["url"] or "revista.ejemplo" in x["url"]:
                self.n.pide("Target.closeTarget", targetId=x["targetId"])
        time.sleep(0.3)

    def pulsa(self, v, texto):
        self.n.js(v, f"[...document.querySelectorAll('button')].find((b) => b.innerText.startsWith({json.dumps(texto)})).click()", userGesture=True)


def entera(a):
    n = Navegador(a.navegador)
    hechas = []
    si = lambda que, bien, detalle="": (hechas.append(bool(bien)), print(("bien  " if bien else "MAL   ") + que + (f"  {detalle}" if detalle and not bien else "")))
    try:
        e, web = Extension(n), servir()
        titulo, cuerpo = "(document.getElementById('titulo')?.innerText ?? '')", "document.body.innerText"
        v = e.pulsar(web + "/articulo")
        si("sin clave, pide conectarse", "Conectar con RAGIS" in n.hasta(v, titulo))
        for mala, dice in [("hola", "no es una clave"), ("http://ragis.ejemplo.org#" + "0" * 64, "en este equipo"), (f"{a.ragis}#" + "0" * 64, "no vale")]:
            n.js(v, f"document.getElementById('clave').value = {json.dumps(mala)}"), e.pulsa(v, "Conectar")
            si(f"rechaza «{mala[:26]}…»", n.hasta(v, f"document.getElementById('estado').innerText.includes({json.dumps(dice)})"))
        n.js(v, f"document.getElementById('clave').value = {json.dumps(f'{a.ragis}#{a.clave}')}"), e.pulsa(v, "Conectar")
        si("se conecta", n.hasta(v, f"{titulo} === 'Conectado'"))
        e.cerrar()

        v = e.pulsar(web + "/articulo")
        n.hasta(v, "!!document.getElementById('guardar')", 40)
        t = n.js(v, cuerpo)
        si("comprueba el DOI y avisa de que está retractado", "DOI comprobado" in t and "está retractado" in t, t)
        si("pone los autores en su orden", n.js(v, "document.getElementById('autores').value") == "Carberry, Josiah", n.js(v, "document.getElementById('autores').value"))
        n.js(v, "document.getElementById('etiquetas').value = 'Prueba, Navegador'; document.getElementById('nota').value = 'Nota de prueba'; document.getElementById('pdf').checked = false")
        if a.capturas:
            captura(n, v, a.capturas, "obra")
        e.pulsa(v, "Guardar")
        si("guarda", n.hasta(v, f"/^(Guardado en RAGIS|Ya estaba)/.test({titulo})"), n.js(v, cuerpo))
        e.cerrar()
        v = e.pulsar(web + "/articulo")
        n.hasta(v, "!!document.getElementById('guardar')", 40)
        si("la segunda vez dice que ya está", "Ya está en tu biblioteca" in n.js(v, cuerpo), n.js(v, cuerpo))
        e.cerrar()

        v = e.pulsar(web + "/trampa")
        n.hasta(v, "!!document.getElementById('guardar')", 40)
        si("el HTML de la página no se ejecuta ni se guarda", n.js(v, "document.getElementById('titulo-obra').value") == "Una página con trampa de prueba" and not n.js(v, "window.mal || document.querySelector('main img')"), n.js(v, "document.getElementById('titulo-obra').value"))
        e.cerrar()

        v = e.pulsar(web + "/lista")
        si("en una lista, deja elegir", "Hay 2 obras" in n.hasta(v, titulo + ".startsWith('Hay') && " + titulo), n.js(v, cuerpo))
        n.js(v, "document.querySelector('main input[type=checkbox]').click()"), e.pulsa(v, "Comprobar")
        n.hasta(v, "[...document.querySelectorAll('button')].some((b) => b.innerText.startsWith('Comprobar') && !b.disabled) && [...document.querySelectorAll('small.mal')].length === 2", 60)
        t = n.js(v, cuerpo)
        si("dice cuál ya está, cuál está retractada y cuál no existe", all(x in t for x in ("ya está en tu biblioteca", "retractada", "el DOI no existe")), t)
        if a.capturas:
            captura(n, v, a.capturas, "lista")
        n.js(v, "document.querySelector('ul.obras input').click()"), e.pulsa(v, "Guardar 1")
        si("guarda solo lo elegido", "0 guardadas, 1 ya estaban" in n.hasta(v, f"{titulo} === 'Guardado en RAGIS' && {cuerpo}"), n.js(v, cuerpo))
        e.cerrar()

        v = e.pulsar(web + "/portada")
        si("donde no hay obra, lo dice", "No hay nada que guardar" in n.hasta(v, titulo + " !== 'Guardar en RAGIS' && " + titulo))
        e.cerrar()
        v = e.pulsar("chrome://version")
        si("en una página del navegador, también", "no deja leer" in n.hasta(v, f"{titulo} === 'No hay nada que guardar' && {cuerpo}"))
        e.cerrar()

        n.pestana(web + "/articulo"), time.sleep(1)
        v = e.pulsar(web + "/articulo.pdf")
        n.hasta(v, "[...document.querySelectorAll('button')].some((b) => b.innerText === 'Guardar este PDF')")
        e.pulsa(v, "Guardar este PDF")
        t = n.hasta(v, f"(/^(Guardado|Ya estaba)/.test({titulo}) || document.getElementById('estado').className === 'error') && {cuerpo}", 60)
        si("guarda el PDF abierto con el acceso de la persona", t.startswith("Guardado en RAGIS") or t.startswith("Ya estaba"), t)
        e.cerrar()
    finally:
        n.cerrar()
    print(f"{sum(hechas)} de {len(hechas)}")
    return 0 if all(hechas) else 1


# ------------------------------------------------------------------ el lector, sobre páginas guardadas

def leer(a):
    """Cada subcarpeta trae `pagina.html` y `ficha.json` ({"url", "final"}). La página se abre en su dirección de siempre, pero se
    sirve del disco: no sale ninguna petición a internet."""
    n, guion, sal = Navegador(a.navegador), (EXTENSION / "leer.js").read_text(), {}
    try:
        _, s = n.pestana()
        actual = {}

        def pedida(v):
            q, p, sin = v["params"]["requestId"], v["params"], lambda u: re.sub(r"^https?|#.*$", "", u)  # Edge cambia http por https
            try:
                if sin(p["request"]["url"]) == sin(actual["url"]) and p["resourceType"] == "Document":
                    n.pide("Fetch.fulfillRequest", s, requestId=q, responseCode=200, responseHeaders=[{"name": "content-type", "value": actual["tipo"]}], body=actual["cuerpo"])
                else:
                    n.pide("Fetch.failRequest", s, requestId=q, errorReason="BlockedByClient")
            except RuntimeError:
                pass  # la página ya se fue a otra parte

        n.al_llegar["Fetch.requestPaused"] = pedida
        n.pide("Fetch.enable", s, patterns=[{"urlPattern": "*"}])
        n.pide("Page.enable", s)
        for d in sorted(x for x in Path(a.carpeta).iterdir() if (x / "pagina.html").exists() and (not a.solo or x.name in a.solo.split(","))):
            f = json.loads((d / "ficha.json").read_text())
            actual.update(url=f.get("final") or f["url"], tipo=f.get("tipo") or "text/html", cuerpo=base64.b64encode((d / "pagina.html").read_bytes()).decode())
            n.pide("Page.navigate", s, url=actual["url"])
            time.sleep(0.2)
            try:
                n.hasta(s, "location.href !== 'about:blank' && document.readyState !== 'loading'", 15)
                m = n.pide("Page.createIsolatedWorld", s, frameId=n.pide("Page.getFrameTree", s)["frameTree"]["frame"]["id"])["executionContextId"]
                sal[d.name] = n.js(s, guion, contextId=m)
            except Exception as e:
                sal[d.name] = {"clase": "fallo", "obras": [], "error": str(e)[:300]}
            n.pide("Page.navigate", s, url="about:blank")
    finally:
        n.cerrar()
    if a.orden == "leer":
        print(json.dumps(sal, ensure_ascii=False, indent=1))
        return 0
    return sal


# ------------------------------------------------------------------ la medida: eval/navegador.json

AGENTE = "Mozilla/5.0 (compatible; RAGIS; prueba de lectura, una vez por pagina)"


def bajar(a):
    """Las páginas de eval/navegador.json, una vez cada una y con calma. Respeta robots.txt, y si un sitio dice que no, se apunta y ya."""
    for x in json.loads(ORO.read_text())["paginas"]:
        d = Path(a.carpeta) / x["n"]
        if (d / "ficha.json").exists():
            continue
        d.mkdir(parents=True, exist_ok=True)
        u, f = parse.urlsplit(x["url"]), {"url": x["url"]}
        pide = lambda url: request.urlopen(request.Request(url, headers={"User-Agent": AGENTE, "Accept": "text/html,application/xhtml+xml"}), timeout=30)
        try:
            robots = robotparser.RobotFileParser()
            try:
                robots.parse(pide(f"{u.scheme}://{u.netloc}/robots.txt").read(500_000).decode("utf-8", "replace").splitlines())
            except (error.URLError, OSError):
                robots.allow_all = True
            if not robots.can_fetch(AGENTE, x["url"]):
                raise OSError("robots.txt no lo permite")
            r = pide(x["url"])
            b = r.read(20_000_000)
            (d / "pagina.html").write_bytes(gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b)
            f.update(final=r.geturl(), tipo=r.headers.get("content-type"))
        except Exception as e:
            f["no"] = str(e)[:200]
        (d / "ficha.json").write_text(json.dumps(f))
        print(x["n"], f.get("no") or "bien", x["url"], flush=True)
        time.sleep(2)
    return 0


def llano(t):
    t = str(t or "").translate({ord(a): b for a, b in zip("łŁøØđĐıæÆœŒ", "lLoOdDiaAoO")})  # estas no se separan de su tilde
    return " ".join(re.findall(r"[^\W_]+", "".join(c for c in unicodedata.normalize("NFKD", str(t or "")).casefold() if not unicodedata.combining(c))))


PARTICULAS = r"^(?:(?:de|da|do|dos|das|del|la|los|van|von|der) )+"


def personas(t):
    """«Apellido, Nombre; …» → [(apellido, inicial, todas las palabras)]"""
    v = []
    for x in (y for y in (t if isinstance(t, list) else t.split(";")) if y.strip()):
        ap, _, nom = x.partition(",")
        v.append((re.sub(PARTICULAS, "", llano(ap)), llano(nom)[:1], set(llano(x).split())))
    return v


def comparar(oro, r):
    """Qué no coincide con lo que se ve en la página. «apellidos»: están las personas, pero el apellido se cortó mal."""
    mal, a, b = [], personas(oro["autores"]), personas(r.get("autores") or "")
    if llano(r.get("titulo")) not in map(llano, oro["titulo"]):
        mal.append("titulo")
    if len(a) != len(b) or any(not set(x[0].split()) <= y[2] or (x[1] and y[1] and x[1] not in {p[0] for p in y[2]}) for x, y in zip(a, b)):
        mal.append("autores")
    elif any(x[0] != y[0] for x, y in zip(a, b)):
        mal.append("apellidos")
    if r.get("anio") not in oro["anio"]:
        mal.append("anio")
    if llano(r.get("revista")) not in map(llano, oro["revista"]):
        mal.append("revista")
    if (r.get("doi") or "").lower() not in {oro["doi"].lower(), oro.get("doi_registro", oro["doi"]).lower()}:
        mal.append("doi")
    return mal


def medir(a):
    oro = {x["n"]: x for x in json.loads(ORO.read_text())["paginas"] if a.parte in ("todas", x["parte"])}
    a.solo = ",".join(oro)
    leidas, bien, sale = leer(a), {"pagina": 0, "ragis": 0}, {}
    for n, x in oro.items():
        o = (leidas.get(n) or {}).get("obras") or [{}]
        q = request.Request(a.ragis + "/api/navegador/mirar", json.dumps({"obras": o[:1]}).encode(), {"content-type": "application/json", "x-ragis-clave": a.clave, "origin": "chrome-extension://" + "a" * 32})
        try:
            m = (json.loads(request.urlopen(q, timeout=90).read())["obras"] or [{}])[0]
        except Exception as e:
            m = {"error": str(e)}
        sola = dict(o[0], autores=[y if "," in y else " ".join(y.split()[-1:]) + ", " + " ".join(y.split()[:-1]) for y in o[0].get("autores", [])], anio=int((re.search(r"\b(1[5-9]|20)\d\d\b", o[0].get("fecha", "")) or [0])[0]))
        r = m.get("referencia") or {}
        v = {"pagina": comparar(x, sola), "ragis": comparar(x, r)}
        for k in bien:
            bien[k] += not v[k]
        sale[n] = {**v, "leida": o[0], "mirada": m}
        print(n, "BIEN" if not v["ragis"] else "MAL ", x["url"][:60], v["ragis"] or "", f"(solo la página: {v['pagina']})" if v["pagina"] else "", f"propone {m['propuesta']['doi']}" if m.get("propuesta") else "", m.get("error") or m.get("sin_respuesta") or "")
        for k in v["ragis"]:
            print("      ", k, "·", (r.get("autores" if k == "apellidos" else k)), "· se ve:", x["autores" if k == "apellidos" else k])
        time.sleep(0.3)
    print(f"\n{a.parte}: {bien['ragis']} de {len(oro)} bien (solo con la página, sin comprobar nada: {bien['pagina']})")
    if a.salida:
        Path(a.salida).write_text(json.dumps(sale, ensure_ascii=False, indent=1))
    return 0


def captura(n, v, carpeta, nombre):
    for modo in ("light", "dark"):
        n.pide("Emulation.setEmulatedMedia", v, features=[{"name": "prefers-color-scheme", "value": modo}])
        d = n.pide("Page.captureScreenshot", v, format="png", captureBeyondViewport=True)["data"]
        Path(carpeta).mkdir(parents=True, exist_ok=True)
        (Path(carpeta) / f"{nombre}-{modo}.png").write_bytes(base64.b64decode(d))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--navegador", help="dónde está Edge, Chrome o Chromium")
    s = p.add_subparsers(dest="orden", required=True)
    x = s.add_parser("entera")
    x.add_argument("--ragis", required=True), x.add_argument("--clave", required=True), x.add_argument("--capturas")
    x = s.add_parser("leer")
    x.add_argument("carpeta"), x.add_argument("--solo", help="nombres de subcarpeta, separados por comas")
    s.add_parser("bajar").add_argument("carpeta")
    x = s.add_parser("medir")
    x.add_argument("carpeta"), x.add_argument("--ragis", required=True), x.add_argument("--clave", required=True), x.add_argument("--parte", default="todas", choices=["ajuste", "medida", "todas"]), x.add_argument("--salida")
    a = p.parse_args()
    sys.exit({"entera": entera, "leer": leer, "bajar": bajar, "medir": medir}[a.orden](a))


if __name__ == "__main__":
    main()
