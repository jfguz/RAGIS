<p align="center"><img src="docs/imagenes/portada-en.svg" alt="RAGIS: from your PDFs to a verified claim, with its page" width="100%"></p>

<p align="center">
  <a href="README.md"><img src="https://img.shields.io/badge/English-3b5bdb?style=for-the-badge" alt="English"></a>
  <a href="README.es.md"><img src="https://img.shields.io/badge/Espa%C3%B1ol-8791aa?style=for-the-badge" alt="Español"></a>
</p>

<p align="center">
  <a href="CHANGELOG.md"><img src="https://img.shields.io/badge/version-0.1.0_Beta-3b5bdb" alt="Version 0.1.0 Beta"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-AGPL--3.0-18794e" alt="AGPL-3.0 licence"></a>
  <img src="https://img.shields.io/badge/built_with-Rust-9a5b00" alt="Built with Rust">
  <img src="https://img.shields.io/badge/macOS_%C2%B7_Linux-2f4a7d" alt="macOS and Linux">
</p>



<p align="center">
  <a href="#what-makes-it-different">What makes it different</a> · <a href="#everything-it-does">Everything it does</a> · <a href="#getting-started">Getting started</a> ·
  <a href="#how-well-it-works">How well it works</a> · <a href="#documentation">Documentation</a>
</p>

**RAGIS goes with a study from start to finish.** It gathers the literature, screens it, compares it, analyses your data, organises your work
and checks that each citation says what you say it says. It runs on your own computer with local [Ollama](https://ollama.com) models: by
default, your documents never leave it.

![A RAGIS answer: every sentence with its citation, page and verdict](docs/imagenes/en/preguntar.webp)

## What makes it different

| | |
|---|---|
| **Every sentence carries its proof** | ✓ the source says so · ? not found · ✗ the source says otherwise. The citation opens the PDF on its page |
| **It says "not there"** | If your papers do not answer part of the question, it tells you which part instead of filling it in |
| **Everything stays on your computer** | No accounts, no telemetry. What it looks up outside, and how to stop it, is in [Privacy](docs/PRIVACY.md) |
| **One place** | From searching scientific databases to replying to reviewers, without hopping between programs |
| **You decide** | It does not write for you. What the AI proposes is a proposal until you accept it |
| **No lock-in** | Exports to Word, Excel, CSV, R, Python, RIS, BibTeX, REFI-QDA, GraphML, PowerPoint and Obsidian |

## One complete path

![Gather, analyse and write](docs/imagenes/recorrido-en.svg)

## Everything it does

### 1 · Gather

![The library, with open-access papers](docs/imagenes/en/biblioteca.webp)

**Literature.** Searches OpenAlex, Crossref and PubMed at once and, if you turn them on, Europe PMC, DOAJ, arXiv and others; Scopus and Web
of Science with your key. It removes duplicates and saves each work with its open PDF. **Discover** starts from papers you already know and
finds others related through citations, with the reason for each one.

**Library.** PDF, Word, EPUB, HTML, whole folders and your **Zotero**, kept up to date both ways. A **browser extension** saves the paper you
are reading. It checks every DOI or ISBN, warns about retracted works and papers that contradict themselves, and reads the text aloud.

**Systematic review.** Duplicates, blinded screening by two people, full text, double extraction, risk of bias, GRADE certainty and the
PRISMA 2020 diagram.

![The PRISMA 2020 diagram, drawn from the decisions in the review](docs/imagenes/en/revision.webp)

<details>
<summary><b>Gathering, in detail</b></summary>

| | |
|---|---|
| **Search the way you think** | A topic, fields (`author:Steger "meaning in life" year:2006-2012`), a DOI, PMID, ISBN or arXiv number, or a reference pasted from another paper. A search written in Spanish also runs in English |
| **Databases** | OpenAlex, Crossref, PubMed, Europe PMC, DOAJ and arXiv. SciELO, Redalyc and Latin American health journals, through OpenAlex. Scopus and Web of Science with your key |
| **Watch** | Save a search and see only what is new since last time |
| **Discover** | Up to 100 seed papers; results as a list, a map, by author or on a timeline. No AI is used |
| **Import** | PDF, Word, OpenDocument, EPUB, Markdown, HTML, text; RIS, BibTeX, PubMed, EndNote, CSL-JSON, Web of Science and CSV; Zotero with its tags, highlights and notes |
| **Each paper's record** | Official data with its source, ideas with their quote and page, notes and highlights, statistics that do not add up when recalculated, and what it declares about data, funding and ethics |
| **Scanned PDFs** | Read with OCR: Vision on macOS, Tesseract on Linux |
| **Systematic review** | Import and deduplicate, screen from the keyboard, second blinded reviewer with kappa, RoB 2, ROBINS-I, QUADAS-2 or QUIPS, GRADE table, PRISMA 2020 and PRISMA-S. Records travel to and from ASReview and Rayyan. It ranks what to read first but never excludes anything for you |
</details>

### 2 · Analyse

**Ask.** Three ways: *Quick*, *Agent* (makes a plan you can correct, searches for each part and retries what it does not find) and *In depth*
(reads paper by paper). **Open literature** also asks the public databases and counts how many studies support a "yes" and how many do not.

**Evidence matrix.** One row per paper and one column per fact, each cell with its literal quote. From there come contradictions between
studies and the **meta-analysis**: random effects, forest plot, subgroups and publication bias.

![An evidence matrix filled in from the PDFs](docs/imagenes/en/matriz.webp)

**Map.** Which topics are studied together, who cites whom, what gaps your library has and how a concept has changed.

![Works that several of your papers cite and you do not have yet](docs/imagenes/en/mapa.webp)

**Data analysis.** Excel, SPSS or CSV, and 21 analyses: from comparing groups to **structural equations**, invariance and multiple
imputation. Each comes with its APA sentence, a plain reading, the assumptions that do not hold, and the Python and R script to repeat it.
The calculations are done by statistical scripts, not by the AI.

![A structural equation model, with invented data](docs/imagenes/en/analisis.webp)

<details>
<summary><b>Analysing, in detail</b></summary>

| | |
|---|---|
| **The three ways to ask** | *Quick*: one search. *Agent*, the default: splits the question, searches each part and says what is missing. *In depth*: goes through the papers one by one and says what each one says |
| **Matrix** | Ready-made or your own columns; each cell is checked, to review, not found or corrected by you. A second person can extract blind. Exports to Excel, Word, OpenDocument, CSV, R and Markdown |
| **Meta-analysis** | REML with Knapp-Hartung, forest plot, heterogeneity, subgroups, meta-regression and publication bias, with its R script for `metafor`. It warns about repeated studies and suspicious errors |
| **Map** | Topics, citations, gaps and the history of a concept. Exports to SVG and GraphML (Gephi, Cytoscape, R) |

**The 21 analyses:** describe variables · percentages with their margin · missing data · compare two groups · before and after · three or more groups ·
three or more time points · ANCOVA · correlations · cross-tabulation · linear regression · logistic regression · mediation · moderation ·
structural equations · reliability · exploratory factor analysis · confirmatory factor analysis · invariance between groups · sample size ·
survey precision.
</details>

### 3 · Write

**My research.** Questions, aims, hypotheses, method and sections, each linked to what supports it. RAGIS points out what has no evidence
yet, builds the consistency matrix and prepares the talk or poster in PowerPoint.

![A research plan and what is still missing](docs/imagenes/en/investigacion.webp)

**Interviews and qualitative analysis.** From recording to text without leaving your computer (on a Mac), with the minute of every sentence.
Codes, memos, a blinded second coder with Cohen's kappa, and REFI-QDA exchange.

**Verify.** Follows your draft and says which paper supports each sentence, which does not and which figures do not add up. It finds
citations without a reference, DOIs that do not exist and retracted works. It prepares the reply to reviewers and the questions of a committee.

![A draft with citations that say something else, and one missing from the list](docs/imagenes/en/verificar.webp)

**Citations in Word.** Type `[@soto2020]` and RAGIS adds the citation and the reference list in 28 styles, or in your journal's. Changing the
style leaves the rest of the document alone, and the citations also work in Zotero.

<details>
<summary><b>Writing, in detail</b></summary>

| | |
|---|---|
| **Check a manuscript** | Word, OpenDocument, Markdown, Quarto, LaTeX or PDF. It reads every cited paper you have and says whether it supports your sentence |
| **While you write** | Follows your file. If a sentence claims more than its source, it suggests how far you can go |
| **Reporting guidelines** | What is missing according to PRISMA, STROBE, COSMIN, SRQR or COREQ |
| **Reviewers and committee** | Splits the journal's letter into comments and builds the reply from your notes; asks you the questions a committee would |
| **Interviews** | Text, `.srt`, `.vtt`, `.sbv` or a recording. Whisper runs inside RAGIS and its model is downloaded only if you ask. The transcript always comes in as "to review" |
| **Personal data** | Flags names, phones, emails and places in an interview so that you can remove them |
| **Exchange** | Codes and memos in REFI-QDA, tested with files made for the purpose, not yet with NVivo, ATLAS.ti or MAXQDA themselves |
| **Word pane** | Search and cite where the cursor is. Included, but not yet tried in real Word: use it on a copy |
</details>

### And around all of it

| | |
|---|---|
| **Project** | Ethics requirements by country, consent, preregistration, AI-use log and a reproducible package for OSF or Zenodo |
| **Assistant** | A button on every screen: answers from your papers, shows you the steps and proposes actions. It never deletes |
| **Teams** | One computer acts as the server: accounts, roles and permissions, with every project kept apart ([TEAMS.md](docs/TEAMS.md)) |
| **Claude and other assistants** | Your library over MCP: `claude mcp add ragis -- <folder>/bin/rust-ragis mcp` |

## How it works inside

```mermaid
flowchart LR
  A[Your PDFs, Word files, Zotero] --> B[Text page by page]
  B --> C[Search by meaning<br/>bge-m3]
  Q[Your question] --> C
  C --> D[Local model<br/>via Ollama]
  D --> E{Does the source<br/>say so?}
  E -->|✓ ? ✗| F[Answer with citation,<br/>page and verdict]
```

One Rust program serves a local web interface and keeps everything in SQLite. A second check compares every sentence with the passage it cites.
More in [Architecture](docs/ARQUITECTURA.md) (Spanish).

## Your data

| Stays on your computer | Goes out only when you decide |
|---|---|
| PDFs, questions, answers, notes, interviews, recordings, datasets and manuscripts | Searches, DOIs and titles sent to the scientific databases, also when you import a file. *Offline mode* turns this off |
| The model that answers and the search index | Passages and questions, if you choose Claude, OpenAI, Gemini or OpenRouter instead of the local model |
| A chained log of every change | What an assistant reads, if you connect one over MCP |

If you declare that your data can identify someone, RAGIS only allows models on your computer unless you authorise otherwise. RAGIS does not
encrypt its folder: turn on FileVault or LUKS if you handle participants' data.

## Getting started

You need macOS or Linux, 8 GB of memory (16 is better) and about 10 GB of disk.

```sh
git clone https://github.com/jfguz/RAGIS.git && cd RAGIS
sh instalar.sh
```

The installer asks what it needs, shows a summary before touching anything and tells you what is missing: [Ollama](https://ollama.com) and
two models, about 5 GB. Then open `http://127.0.0.1:19991`. The same command updates it.

**Just want to see it?** The home screen offers an [example library](ejemplo/LEEME.md) of open-access papers: the one in these screenshots.

<details>
<summary>Other commands</summary>

```
sh instalar.sh --comprobar     checks whether it can be installed, changing nothing
sh iniciar.sh                  opens it without installing it as a service
sh desinstalar.sh              removes the program and keeps your data
rust-ragis mcp                 server for assistants
rust-ragis equipos             server for several people
rust-ragis idioma es|en        interface language
rust-ragis vincular <folder>   links your PDFs to the documents already there
rust-ragis restaurar [copy]    goes back to a backup
rust-ragis fuentes             checks the literature databases
rust-ragis eval                measures quality with the reference set
```

Everything of yours is in `datos/`: copying that folder copies the whole of RAGIS.
</details>

It has been installed from scratch on macOS; **on Linux, only in simulation**, and it is untested on Windows. Step by step:
[docs/INSTALL.md](docs/INSTALL.md).

## How well it works

Measured on a 16 GB Mac mini M4 with a small local model:

| | |
|---|---|
| A reviewer's questions about 13 papers RAGIS had never seen | **24 of 34 right (71%)** |
| Held-out questions on the usual library, used only once | 28 of 30 with every fact; it abstained on all 6 with no answer |
| Questions that ask for several things (Agent) | 23 of 26 parts; it said which were missing in 6 of 6 |
| Accepted matrix cells, new papers | 51 of 54 correct in one measurement and 23 of 26 in another |
| Citation checker, cases seen before | 0 of 120 false sentences accepted; 2 of 80 true ones not confirmed |

**With your own papers, expect about three good answers out of four.** That is why every sentence carries its citation, verdict and page: open
the PDF before you cite.

> **Status: V 0.1.0 Beta, the first public version.** So far one person has used it. The figures were measured by the AI that wrote the program
> and by others that had not seen the code, not yet by outside people. The limits, what fails and how to repeat each measurement are in
> [docs/VALIDACION.md](docs/VALIDACION.md) (in Spanish).

> **Language, for now:** the interface and the answers come in English or Spanish, but the text the AI writes in matrix cells and the reasons
> given by *Verify* still come out in Spanish, as the screenshots show. The quotes stay in the language of the paper.

## Documentation

| To use it | To decide whether to trust it | To contribute |
|---|---|---|
| [User guide](docs/GUIDE.md) | [Validation](docs/VALIDACION.md) (Spanish) | [Architecture](docs/ARQUITECTURA.md) (Spanish) |
| [Install](docs/INSTALL.md) | [Privacy](docs/PRIVACY.md) | [Contributing](CONTRIBUTING.md) (Spanish) |
| [Teams](docs/TEAMS.md) | [How it compares](docs/COMPARISON.md) | [Changes](CHANGELOG.md) (Spanish) |
| | [Security](SECURITY.md) | [Licences](docs/LICENCIAS.md) (Spanish) |

## Licence and citation

[AGPL-3.0 or later](LICENSE). Using it in your research puts you under no obligation; publishing a modified version, or running one on a server
for other people, means sharing its code. The projects it builds on are in [NOTICE](NOTICE). To cite it: [CITATION.cff](CITATION.cff).

Made by **José Fernando Guzmán Madrid** · [jfguz.com](https://jfguz.com) · [ORCID](https://orcid.org/0000-0001-6447-2048)

<sub>The paper shown in the first screenshot is Sias & Turtle (2026), *The importance of baseline health in linking life purpose to longevity*,
[PLOS One](https://doi.org/10.1371/journal.pone.0349401), CC BY 4.0. The data in the analysis are invented.</sub>
