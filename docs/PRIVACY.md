# Privacy

*(Español: [PRIVACIDAD.md](PRIVACIDAD.md).)*

By default your documents, questions, answers, notes, data and manuscripts **never leave your computer**. RAGIS has no telemetry and no
accounts. There are **three ways something can leave**, and you decide on all three: querying scientific databases, using an external
model, and connecting an assistant.

## What stays on your computer

- `datos/ragis.sqlite` (your work), `datos/indice.sqlite` (vectors and saved database replies), `datos/originales/` (a copy of your
  files) and `datos/respaldos/` (backups).
- Interview recordings, if you add any, in `datos/audios/`. They are deleted with their interview and are not included in the backups. They are
  turned into text on your computer.
- Vectors are computed inside the program, and answers are written by the model on your computer.
- Keys and the contact e-mail, if you enter them, in `datos/config.json`. The interface never shows them in full and they do not appear
  in the logs.

**RAGIS does not encrypt any of this.** If you choose a second backup folder, the whole database goes there, also unencrypted. Without a
password, another account on the same computer can open RAGIS. If the computer holds participants' data, encrypt the disk: FileVault on macOS, LUKS on Linux.
Check the external disk too, if the folder is on one.

## 1. Scientific databases

They are queried when you search the literature, add a work, check references or open an open-access PDF. **Also when you import a
file:** RAGIS asks about its DOI or title to complete its details. These queries **reveal your research topic and your IP address to
third parties**:

| Service | What it receives | When |
|---|---|---|
| OpenAlex, Crossref, PubMed | The search and its filters, or a DOI or title; your key or e-mail if you entered them | Literature, details of an imported file, citations, retractions |
| OpenAlex, and Crossref if something is missing | The identifiers (DOI, PMID) of your seed articles and of nearby works; your key if you entered it. No titles, texts or notes | Discover and its alerts, when you ask |
| Europe PMC, DOAJ, arXiv | The search or the identifier | Literature, if you turn them on. Europe PMC also receives the DOI of a work, even if you do not turn it on, when looking for its record or open copy |
| The databases you choose in “Open literature” (OpenAlex, Crossref, PubMed, Europe PMC, DOAJ) | The search words you have seen and accepted, with their filters; Europe PMC also gets the number of up to five open articles. The question as you typed it is not sent. SciELO, Redalyc and Latin American health journals are queried in OpenAlex, not on those sites | Ask → Open literature |
| Scopus, Web of Science | The search and your key | Only if you enter the key |
| Open Library | The ISBN | Books |
| doi.org, DataCite | The DOIs | Checking that they exist and which work they belong to |
| Unpaywall | The DOI and your e-mail | Finding open copies, only if you entered the e-mail |
| Publishers, repositories and your library | The address of the paper | Viewing or adding a copy, or opening it with your subscription |
| Zotero (api.zotero.org) | Your Zotero key and, if you approve it, the bibliographic data you want to send there. Never the PDF, notes or anything from your participants | Only if you enter the key, when you press “Compare now” and “Apply” |
| zotero.org | The request for the list of styles, nothing of yours. Your search runs on your computer | The first time you search by journal, and when you press update |
| raw.githubusercontent.com (CSL repository) | The name of the chosen style and, if it points to another, that one's name | When you pick a style |
| Microsoft (officeapis.public.onecdn.static.microsoft) | Your computer's internet address and that an add-in is in use | Every time Word opens the pane, only if you turned it on |

**The browser extension** only talks to RAGIS, on the same computer. It reads the tab when you press its button, has no permission over all pages
and keeps no history. When the reference arrives, RAGIS looks up its DOI in the usual databases.

When you **check a manuscript**, the DOIs in your reference list are sent and, for references without one, the reference as written. You can
turn that off on the same screen. If you press “Find papers that say…”, up to six words of that sentence are sent. The rest of your text,
never. Searches are translated by the model.

When you open **Settings → Status**, RAGIS asks each active database whether it responds, with a sample search
that says nothing about you, and the AI provider, if you chose an external one.

**To stop it:** *offline mode*, in Settings → Scientific databases. Everything else keeps working.

## 2. An external model

By default the model runs on your computer. If you choose Claude, OpenAI, Gemini, OpenRouter or another service in **Settings →
Models**, **your questions and the passages of your documents needed to answer them go to that provider**. The same happens when you
fill in a matrix, extract ideas or check a draft. **The assistant on the right** sends what you type, the names of the buttons you see and, if you ask
it to explain something on the screen, up to 6000 characters of what is there. It never sends passwords or keys. It only reads when you write to it.

Ollama on another computer of your network also counts as external, and so do the Ollama models that run in its cloud (ending in “-cloud”).
RAGIS cannot tell whether a program on your computer forwards the texts to the internet.

RAGIS warns you first, sums up each provider's terms with a link to their page, and asks you to confirm. While it is active, the screen
shows it. Every request is recorded in **Project → AI use**.

**If you declare that your data could identify someone, RAGIS only allows models on your computer**, unless you authorise others. Before
you do, check that your informed consent and your ethics committee allow it.

## 3. Another program connected to RAGIS (MCP)

If you connect RAGIS to Claude or another assistant, **whatever the assistant reads, including passages from your documents, goes to that
assistant's provider**. Offline mode and declaring identifiable data **do not prevent it**: to stop it, disconnect RAGIS in the assistant.
Interviews and participants' tables are not handed over this way; notes you write on an article are. If a matrix has rows from interviews, the
assistant receives the other rows and a note saying some are missing.

## On a team server

The server also stores each person's name and e-mail, their password hashed with Argon2, and what each one did. Whoever administers the
server can read the disk, and with it every project. [TEAMS.md](TEAMS.md) explains this.

## When installing

`instalar.sh` downloads Rust (rustup.rs), the dependencies (crates.io) and PDFium (GitHub). Ollama downloads the models. For data
analysis, RAGIS downloads the Python libraries (pypi.org) the first time, if you agree. The model that turns speech into text, only if you ask
for it, comes from huggingface.co: it receives the request for those files and your IP address, and nothing from your interviews. RAGIS checks
that the download is the expected one.

## Copyright

RAGIS does not upload or share your PDFs, and only downloads copies that a database marks as open access. If you share your `datos/`
folder, remember that it holds your PDFs, your questions and your answers.

## What RAGIS does not promise

It helps you comply with data-protection rules, but it does not certify that you do. That depends on your study, your country and your
committee.
