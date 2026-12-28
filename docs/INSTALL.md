# Installing RAGIS

One installer for macOS and Linux, for one person or for a team, from the package or from the source code.

*En español: [INSTALAR.md](INSTALAR.md).*

## In short

1. Download the package for your system and its `.sha256` file, and check that it is the right one:

   ```sh
   shasum -a 256 -c rust-ragis-*.tar.gz.sha256
   tar -xzf rust-ragis-*.tar.gz
   ```

2. Go into the folder and run the installer:

   ```sh
   sh instalar.sh
   ```

With the source code (`git clone https://github.com/jfguz/RAGIS.git`), in its folder, it is the same command: it downloads Rust into the folder, builds and installs. It takes 5 to 20 minutes.

The installer looks at your computer, asks what it needs with a suggested answer (Enter accepts it), shows a summary and **touches nothing
until you say yes**. At the end it checks that RAGIS answers and writes down what matters in `INSTALACION.txt` (`INSTALACION-servidor.txt` on a server): the address, where the data
are, and how to stop, update, back up, restore and remove it.

`sh instalar.sh --comprobar` shows what it would do, without touching anything. The messages are in English if you choose it, or with
`--idioma en`.

## What it asks

| | Just me (`individual`) | Server for a team (`servidor`) |
|---|---|---|
| Who gets in | Only you, on that computer | Several people, each with an account |
| Suggested folder | `~/RAGIS` (with the source code, its folder) | `~/RAGIS-equipo` (with the source code, its folder) |
| Port | 19991 | 19990 |
| Backups | How often, and another folder to repeat them in | The same, for each new project |
| What answers | Ollama, another program on your computer, or decide later | Ollama, here or on another computer, or decide later |
| Offline | Yes or no | Yes or no, for new projects |
| Also | | How people get in, under which name, who administers it and when it starts |

- **It never asks for passwords or keys.** The administrator's password is set in the browser, with a one-time address shown at the end;
  service keys go in Settings.
- **Ollama can wait.** At the start and at the end it says whether Ollama answers, which models are missing and how big they are. It asks
  before downloading. The same is inside RAGIS, in **Settings → Setup checklist**.
- **The answering model** depends on the computer: `qwen3.5:4b-mlx` on a Mac with Apple Silicon and `qwen3.5:4b` on the rest. Change it in
  **Settings → Models**.
- **On macOS**, `~/Documents`, `~/Downloads`, the desktop and external disks need permission for `rust-ragis`, and again after each update.
  `~/RAGIS` does not.
- **The program is not signed.** If you downloaded it with a browser, macOS marks it and would not let it start: the installer says so and asks
  whether to remove the mark. Check the package's checksum first.

## A server for a team

What each person can do is in [TEAMS.md](TEAMS.md). When installing you choose **how people get in**:

- **Only from this computer**, to try it. Change it later by running the installer again.
- **Behind a program with HTTPS** on the same computer (Caddy, nginx, Tailscale Serve). It leaves two examples with your details in `servicio/`.
- **With your certificate**: it asks for the paths of the certificate and the key, and checks that they work.

Without HTTPS, RAGIS refuses to listen outside the computer: passwords would travel in the clear.

And **when it starts**:

- **With your account**, when you log in. No `sudo` needed. On Linux it stops when you log out, unless you run
  `sudo loginctl enable-linger <account>`.
- **With the computer**, as a system service with its own account. The installer does not use `sudo`: it writes `servicio/con-sudo.sh`, which
  copies RAGIS to `/opt/ragis` and starts it. Read it and run it yourself: `sudo sh servicio/con-sudo.sh`. On Linux it creates the account
  `ragis`. On macOS it goes to `/usr/local/ragis` with your account, unless you name another one that already exists.
- **By hand**, with `sh iniciar.sh servidor`.

## Updating

Unpack the new package and run its installer (with the source code, `git pull` first). It recognises what is there and keeps the settings, the
port and the data:

1. It backs up the database before touching anything.
2. It replaces the program and waits for it to answer.
3. If it does not, **it goes back to the previous version** with its settings and its database. The database the new version touched stays among
   the backups, as `antes-de-volver-….sqlite`.

If it is cut off halfway (a power cut), running it again first puts back what was there.

To change the port, the backups or how people get in, run it again and answer something else.

## More than one on the same computer

The installer does not stop or change anything that is not its own. If the service name belongs to another folder, or the port to another
program, it says so and suggests others. To have two:

```sh
sh instalar.sh --carpeta ~/RAGIS-tests --servicio org.ragis.tests --puerto 19992
```

## Getting in from your other computer

A personal installation only listens on its own computer. To get in from another one, set a password and the name you will use in
**Settings → Password**, and put a program that encrypts the connection in front, such as Tailscale Serve or Caddy. For several people,
install a server.

## Without questions

Everything can be said with options or variables (`sh instalar.sh --ayuda --idioma en` lists them). Without a terminal it does not ask, and
whatever you do not say takes a safe value.

```sh
sh instalar.sh --sin-preguntas --idioma en --carpeta /srv/ragis --copia-en /mnt/backups
RAGIS_MODO=servidor RAGIS_ENTRADA=proxy RAGIS_NOMBRE=ragis.university.edu RAGIS_IDIOMA=en \
  RAGIS_ADMIN_CORREO=ana@university.edu RAGIS_ADMIN_NOMBRE="Ana Pérez" sh instalar.sh --sin-preguntas
```

It ends with 0 if done, 1 if it failed, 2 if an option is wrong, 3 if the name or the port belongs to someone else (and nothing was touched)
and 130 if cancelled. The address to set the password is printed on the screen: do not leave it in an automation's log.

## Removing it

`sh desinstalar.sh`, in the installed folder, stops and removes the service. **It does not delete your data or the program**, and says where
they are. If you installed it as a system service: `sudo sh servicio/quitar-con-sudo.sh`.

## Using it without installing

`sh iniciar.sh` opens it at http://127.0.0.1:19991 until you press Ctrl+C, with the data in that same folder. If you later install it from
there, it keeps them.

## Scanned PDFs

A scanned PDF is a photograph: to search it, the images have to be read (OCR).

- **macOS:** the system does it. The package already includes it; if you install from the code, install Apple's tools first with
  `xcode-select --install` and run `sh instalar.sh` again.
- **Debian or Ubuntu:** `sudo apt install tesseract-ocr tesseract-ocr-spa poppler-utils`
- **Fedora:** `sudo dnf install tesseract tesseract-langpack-spa poppler-utils`

On Linux, restart RAGIS afterwards. **Settings → Status** shows whether it is ready.

## If it does not start

- The installer shows the last thing RAGIS said. The log is on the “Log” line of `INSTALACION.txt`.
- On macOS, look for a notice waiting to let `rust-ragis` into the folder.
- On a system without a PDFium build (Linux on ARM), RAGIS works but does not show PDF pages. If you have the library:
  `RAGIS_PDFIUM=/path/to/libpdfium.so sh instalar.sh`.
