# Instalar RAGIS

Un solo instalador para macOS y Linux, para una persona o para un equipo, desde el paquete o desde el código.

*In English: [INSTALL.md](INSTALL.md).*

## Lo corto

1. Descarga el paquete de tu sistema y su archivo `.sha256`, y comprueba que es el bueno:

   ```sh
   shasum -a 256 -c rust-ragis-*.tar.gz.sha256
   tar -xzf rust-ragis-*.tar.gz
   ```

2. Entra en la carpeta y ejecuta el instalador:

   ```sh
   sh instalar.sh
   ```

Con el código (`git clone https://github.com/jfguz/RAGIS.git`), en su carpeta, es la misma orden: descarga Rust dentro de la carpeta, compila e instala. Tarda entre 5 y 20 minutos.

El instalador mira el equipo, pregunta lo necesario con un valor propuesto (Intro lo acepta), enseña un resumen y **no toca nada hasta que
dices que sí**. Al terminar comprueba que RAGIS responde y deja lo importante escrito en `INSTALACION.txt` (`INSTALACION-servidor.txt` en un servidor): la dirección, dónde están los
datos y cómo parar, actualizar, copiar, volver a una copia y quitar.

`sh instalar.sh --comprobar` enseña lo que haría, sin tocar nada.

## Qué pregunta

| | Individual | Servidor para un equipo |
|---|---|---|
| Quién entra | Solo tú, en ese equipo | Varias personas, cada una con su cuenta |
| Carpeta propuesta | `~/RAGIS` (con el código, su carpeta) | `~/RAGIS-equipo` (con el código, su carpeta) |
| Puerto | 19991 | 19990 |
| Copias | Cada cuántas horas, y otra carpeta donde repetirlas | Lo mismo, para cada proyecto nuevo |
| Quién responde | Ollama, otro programa de tu equipo, o decidirlo después | Ollama, aquí o en otro equipo, o decidirlo después |
| Sin internet | Sí o no | Sí o no, para los proyectos nuevos |
| Además | | Cómo se entra, con qué nombre, quién administra y cuándo arranca |

- **Nunca pide contraseñas ni claves.** La contraseña de quien administra se pone en el navegador, con una dirección de un solo uso que
  aparece al final; las claves de los servicios, en Ajustes.
- **Ollama puede esperar.** Al principio y al final dice si contesta, qué modelos faltan y cuánto ocupan. Pregunta antes de descargar. Lo
  mismo, dentro de RAGIS, en **Ajustes → Puesta a punto**.
- **El modelo que responde** depende del equipo: `qwen3.5:4b-mlx` en un Mac con Apple Silicon y `qwen3.5:4b` en los demás. Se cambia en
  **Ajustes → Modelos**.
- **En macOS**, `~/Documents`, `~/Downloads`, el escritorio y los discos externos piden permiso para `rust-ragis`, y otra vez tras cada
  actualización. En `~/RAGIS`, no.
- **El programa no está firmado.** Si lo bajaste con un navegador, macOS lo marca y no lo dejaría arrancar: el instalador lo dice y pregunta si
  le quita la marca. Comprueba antes la suma del paquete.

## Un servidor para un equipo

Qué puede hacer cada persona está en [EQUIPOS.md](EQUIPOS.md). Al instalar se elige **cómo se entra**:

- **Solo desde este equipo**, para probarlo. Se cambia después volviendo a ejecutar el instalador.
- **Detrás de un programa con HTTPS** en el mismo equipo (Caddy, nginx, Tailscale Serve). Deja dos ejemplos con tus datos en `servicio/`.
- **Con tu certificado**: se piden las rutas del certificado y de la llave, y se comprueba que valen.

Sin HTTPS, RAGIS se niega a escuchar fuera del equipo: las contraseñas viajarían a la vista.

Y **cuándo arranca**:

- **Con tu cuenta**, al entrar en ella. No hace falta `sudo`. En Linux se para al salir, salvo con `sudo loginctl enable-linger <cuenta>`.
- **Con el equipo**, como servicio del sistema y con una cuenta aparte. El instalador no usa `sudo`: escribe `servicio/con-sudo.sh`, que
  copia RAGIS a `/opt/ragis` y lo pone en marcha. Léelo y ejecútalo tú: `sudo sh servicio/con-sudo.sh`. En Linux crea la cuenta `ragis`. En
  macOS va a `/usr/local/ragis` con tu cuenta, salvo que indiques otra que ya exista.
- **A mano**, con `sh iniciar.sh servidor`.

## Actualizar

Descomprime el paquete nuevo y ejecuta su instalador (con el código, `git pull` antes). Reconoce lo que ya hay y conserva la configuración, el
puerto y los datos:

1. Copia la base antes de tocar nada.
2. Cambia el programa y espera a que responda.
3. Si no responde, **vuelve a la versión anterior** con su configuración y su base. La base que tocó la versión nueva queda entre las copias,
   como `antes-de-volver-….sqlite`.

Si se corta a mitad (un apagón), al volver a ejecutarlo repone primero lo que había.

Para cambiar el puerto, las copias o cómo se entra, ejecútalo otra vez y contesta otra cosa.

## Más de uno en el mismo equipo

El instalador no para ni cambia nada que no sea suyo. Si el nombre del servicio es de otra carpeta, o el puerto es de otro programa, lo dice y
propone otros. Para poner dos:

```sh
sh instalar.sh --carpeta ~/RAGIS-pruebas --servicio org.ragis.pruebas --puerto 19992
```

## Entrar desde tu otro equipo

En una instalación individual RAGIS solo escucha en su equipo. Para entrar desde otro, pon una contraseña y el nombre con el que entrarás en
**Ajustes → Contraseña**, y delante un programa que cifre la conexión, como Tailscale Serve o Caddy. Para varias personas, instala un servidor.

## Sin preguntas

Todo se puede decir con opciones o con variables (`sh instalar.sh --ayuda` las enumera). Sin terminal no pregunta, y lo que no digas toma un
valor seguro.

```sh
sh instalar.sh --sin-preguntas --carpeta /srv/ragis --copia-en /mnt/copias
RAGIS_MODO=servidor RAGIS_ENTRADA=proxy RAGIS_NOMBRE=ragis.universidad.edu \
  RAGIS_ADMIN_CORREO=ana@universidad.edu RAGIS_ADMIN_NOMBRE="Ana Pérez" sh instalar.sh --sin-preguntas
```

Acaba con 0 si está hecho, 1 si falló, 2 si una opción no vale, 3 si el nombre o el puerto son de otro (y no tocó nada) y 130 si se canceló.
La dirección para poner la contraseña sale por la pantalla: no la dejes en el registro de una automatización.

## Quitarlo

`sh desinstalar.sh`, en la carpeta instalada, para y quita el servicio. **No borra tus datos ni el programa**, y dice dónde quedan. Si lo
instalaste como servicio del sistema: `sudo sh servicio/quitar-con-sudo.sh`.

## Usarlo sin instalar

`sh iniciar.sh` lo abre en http://127.0.0.1:19991 hasta que pulses Ctrl+C, con los datos en esa misma carpeta. Si después lo instalas desde
ahí, los conserva.

## PDF escaneados

Un PDF escaneado es una foto: para buscar en él hay que leer las imágenes (OCR).

- **macOS:** lo hace el propio sistema. El paquete ya lo trae; si instalas desde el código, instala antes las herramientas de Apple con
  `xcode-select --install` y vuelve a pasar `sh instalar.sh`.
- **Debian o Ubuntu:** `sudo apt install tesseract-ocr tesseract-ocr-spa poppler-utils`
- **Fedora:** `sudo dnf install tesseract tesseract-langpack-spa poppler-utils`

En Linux, reinicia RAGIS después. En **Ajustes → Estado** se ve si está listo.

## Si no arranca

- El instalador enseña lo último que dijo RAGIS. El registro está en la línea «Registro» de `INSTALACION.txt`.
- En macOS, mira si hay un aviso esperando para dejar que `rust-ragis` entre en la carpeta.
- En un sistema sin copia de PDFium (Linux en ARM), RAGIS funciona, pero no enseña las páginas de los PDF. Si tienes la biblioteca:
  `RAGIS_PDFIUM=/ruta/a/libpdfium.so sh instalar.sh`.
