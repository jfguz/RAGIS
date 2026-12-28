# RAGIS guide

For researchers who do not program. *(Español: [GUIA.md](GUIA.md).)*

1. [Install](#1-install) · 2. [Getting around](#2-getting-around) · 3. [Project](#3-project) · 4. [Library](#4-library) ·
5. [Literature](#5-literature) · 6. [Systematic review](#6-systematic-review) · 7. [Ask](#7-ask) · 8. [Matrix](#8-matrix) ·
9. [Map](#9-map) · 10. [Data analysis](#10-data-analysis) · 11. [My research](#11-my-research) ·
12. [Verify what you write](#12-verify-what-you-write) · 13. [Settings](#13-settings) · 14. [Use it well](#14-use-it-well) ·
15. [What it does not do well](#15-what-it-does-not-do-well) · 16. [If something fails](#16-if-something-fails)

**From start to finish:** declare your project → gather papers in *Literature* → screen them in *Review* → compare them in a
*Matrix* → ask questions and look for gaps in the *Map* → analyse your data → organise everything in *My research* → write in your word
processor and check the text in *Verify*. Each part also works on its own.

## 1. Install

You need a Mac or Linux computer with at least **8 GB of memory** (16 GB recommended) and 10 GB of disk.

1. Download the package for your system, unpack it and, in a terminal, run the installer inside its folder. With the source code instead of
   the package it is the same command, and it takes longer because it builds everything:

   ```sh
   sh instalar.sh
   ```

   It asks for your language and whether it is for you or for a team, looks at your computer, suggests a value for each thing and shows a
   summary. **It touches nothing until you say yes.** At the end it writes down the address and how to stop, update, back up and remove it.
2. Install [Ollama](https://ollama.com), which is free and runs the models on your computer. The installer says whether it answers and which
   models are missing (about 5 GB for both), and downloads them if you ask it to. By hand:

   ```sh
   ollama pull bge-m3
   ollama pull qwen3.5:4b-mlx
   ```

   The `-mlx` variant is for Apple Silicon; on Linux or an Intel Mac it is `qwen3.5:4b`, and the installer already allows for that.
3. Open http://127.0.0.1:19991. **Settings → Setup checklist** says what is missing and takes you to each thing.

Everything else (a server, installing without questions, updating, removing it, using it without installing) is in
[INSTALL.md](INSTALL.md).

You can change the language on the welcome page, in **Settings → General** or with `rust-ragis idioma en`.

## 2. Getting around

The menu follows the phases of a study: **Gather** (Literature, Review, Library), **Analyse** (Ask, Matrix, Map, Analysis) and
**Write** (My research, Verify). Whatever you open stays in a tab at the top, up to twelve.

- **⌘K** (Ctrl+K on Linux) takes you to any screen, paper or matrix by typing its name, even with a typo.
- **/** searches the text of all your documents.
- **Two things at once:** in the **…** button next to the tabs, “View side by side” opens another tab on the right: two papers, a paper and
  its matrix, your plan and an answer. Each side works on its own. The window must be at least 1000 px wide.
- In the same button, “Pin this tab” puts it first and keeps it from closing by itself.
- Drag the line between two panels to resize them. The menu can be collapsed.

Slow jobs go to **Tasks**: you can keep working, or stop them. Long ones show their phases (Search, Read, Write, Check) and which one they are
really in; a two-part question may go back from Read to Search.

### What is waiting for your decision

On **Home**, “To decide” gathers what the AI proposed or a database says and does not count until you decide: ideas taken from your
articles, matrix cells to review, references that do not match their official record, DOIs that do not exist or belong to another work,
contradictions between studies and disagreements between two people.
Each item shows what it is based on (the sentence in the article with its page, or your reference next to the official one) and, where
possible, its two answers. If the sentence is not word for word in the article there are no quick answers: open it with “View it”.
Everything you answer can be undone with “Undo” until you reload the page.

### See the source without leaving what you read

Hover a citation, reach it with Tab or tap it: a card shows the author, the page and the passage, with the supporting sentence highlighted.
You can move into the card with the mouse or with Tab; Escape closes it. It works in the answers of Ask, in the assistant, in the cells and
synthesis of a matrix, and in “While you write”. Clicking the citation does the same as always. On a touch screen, the first tap on a
citation in Ask or in the synthesis opens the card, and its button opens the source; in a cell, in the assistant and in “While you write”, a
tap opens what it always did, which already shows it.

### Filters

In Library and Literature, each active filter appears as a tag: tap it to remove it, or use “Clear all”. In Literature, the filters sent to
the databases (years, type, language, open access) search again when removed; those applied to what was already found do not.

### The assistant

The round button on the right (at the bottom; at the top in a narrow window) opens a panel that goes with you on every screen. Write to it in your own words:

- **“What do my papers say about…?”** It answers like Ask in Agent mode, with the citation and the page. The answer is saved there too.
- **“Create a matrix called Grief”, “sort by year”, “download my plan in Word”.** It takes the step on the screen in front of you. Moving around
  or opening a menu it does by itself; anything else, downloading a file included, it proposes first and waits for your “Do it”. It types only what you said. **It never
  presses what deletes or removes something**: it shows you the button and you decide.
- **“How do I work with someone else?”** A step-by-step guide that takes you to each screen and shows you what to press.
- **“What does I² mean?”, “why is this cell yellow?”** A fixed definition, written and checked beforehand, with the figure on your screen.
- **“Check this table”**, or the “Review this screen” button. With fixed rules, without AI, it looks for what is missing or in doubt: cells to
  review, studies without weight, objectives with nothing to support them. It does not judge whether a study is good.
- **“Can I trust you?”** It answers with what was measured in [VALIDACION.md](VALIDACION.md) (in Spanish), including what goes wrong.

If it is unsure, it does the likeliest thing and offers the others under “Wasn't it this?”. When it explains something on the screen with the
model, it checks each sentence against what is visible and leaves out those that do not hold. **It makes mistakes:** it misreads some unusual
requests. Without a model, the guides, the definitions and the review still work. So they do in a shared
project without the AI permission: it only shows you what you can do and, if a permission is missing, tells you which.

## 3. Project

- **Project details:** what you study, in which countries, and whether your data are anonymous or could identify someone. If they
  could, RAGIS only allows models that run on your computer, unless you authorise others, and that is recorded.
- **Ethics:** the requirements of each country with their article and source (Uruguay, Argentina, Spain, the European Union, Brazil,
  Chile, Mexico, Colombia and the United States, plus Helsinki and CIOMS), a protocol, a consent form for each country, and dated
  versions with a fingerprint. For other countries there is no checked list, and the app says so. For Mexico, the Regulation of
  the General Health Act on Health Research is missing, because it could not be read on the official site.
- **Preregistration:** four templates to write it before you collect data.
- **AI use:** what was asked of which model, when, and what it answered. Exports as an appendix.
- **Audit record:** every change with its date, in a chain that shows if anyone tampers with it.
- **Reproducible package:** data, scripts, results and references in a ZIP ready for OSF or Zenodo, with a program that repeats the
  analyses. You upload it yourself.

## 4. Library

**Add** takes PDF, Word (`.docx`), OpenDocument, EPUB, Markdown, HTML and text files; a whole folder; your **Zotero** (tags, highlights and
notes included); a DOI or an ISBN; and reference lists in RIS, BibTeX, PubMed (`.nbib`), EndNote (`.enw`, `.xml`), CSL-JSON, Web of
Science and CSV with a title column.

When you type authors by hand, an institution ends with a comma: `United Nations,`. That way it is not split into first and last name. In the
CSV files you download, an apostrophe before `=`, `+`, `-` or `@` stops the spreadsheet from reading it as a formula; RAGIS removes it when it
reads the file back.

RAGIS keeps a copy of each file, reads its text page by page and looks up its official details. **The file never leaves your
computer;** its DOI or title does, to ask Crossref and other databases. In offline mode, not even that.

If you import a reference you already had, its empty fields are filled in and whatever you wrote is left alone.

**If a paper contradicts itself, its record says so:** the mean age in the abstract that is not the one in the method, men and women adding up
to more people than there are, or a percentage that does not come from its base. You see both sentences, and a button opens the PDF on each.
RAGIS only compares numbers, without any model, and says nothing when it is not clear that they are about the same people: silence does not
mean the paper is right. **Ask** warns you too: if it answers with one of those two figures, it gives the other and its page. And if it
takes from a table a percentage of the whole sample, it says how much that is within the group.

When you open a document, the PDF is shown next to these tabs:

- **Record:** the details of the work and which database each one comes from. If the year or DOI is not the one on record, it says so
  at the top and again when you export, because that is what your citation would show. If no database knows the work, RAGIS reads its
  authors and year from the first page and asks you to check them; if it is not sure, it leaves them blank. In **Edit the details** you can
  change any of them, and also the key you cite it with as you write (`@soto2020`).
- **Ideas:** what the paper says (findings, definitions, limitations…), each with its sentence and page. The model proposes them; they
  count once you accept them.
- **Notes and excerpts:** select text in the PDF to save it, code it or copy it with its citation. If you type it in, RAGIS looks for
  it in the text word for word and, if it is not there, tells you before saving it as a quote.
- **Figures:** the statistics in the text, the ones that do not add up when recalculated, and what the paper declares about data,
  registration, funding, conflicts of interest and ethics.

In the Library's **More** menu:

- **Check the identifiers:** that they exist, belong to that work, and that it has not been retracted.
- **Complete the details:** ORCID, keywords, licence, funding.
- **Titles in APA case:** turns “Meaning In Life” into “Meaning in life” and keeps the proper names it recognises. Read them before
  you accept.
- **Attach the PDFs I already have** and **find missing PDFs**, only from legal open-access copies.
- **Reference list** in 28 styles (APA 7, Vancouver, Chicago, MLA, IEEE, ABNT, ISO 690…) or with your journal's CSL file. If your
  department wants “y” instead of “&” in Spanish, choose “APA 7 in Spanish (with “y”)”.
- **Your library in figures:** works by year, type and journal.
- **Notes for Obsidian**, linked by paper, topic and code, with a canvas of the literature.

**Translations and theses.** A translation or reissue is cited with both years: fill in “Year of the original work” in its record and you get
“(Frankl, 1946/2015)”. For a thesis, “Repository” is where it is published; if it is not, write “Tesis de doctorado no publicada” as its type.

### Take your own work with you

**Library → More → Take my notes with me** (or “Export” with several works selected, or a document’s menu) exports your notes, your
highlights with their page, and the reading status:
- **Markdown** and **CSV** come back exactly.
- **RIS** (`N1`) and **BibTeX** (`annote`): references with your notes inside, for Zotero, EndNote or Mendeley. Line breaks travel as “¶”.

To bring them back, **Add → References** and choose the file. Nothing already there is repeated, and nothing you wrote is changed. Codes and
interviews are not included: they have their own export.

### Change several records at once

Select the works and press **Change their data**: tags (add and remove), year, journal, type and reading status. You see each record before
and after, before applying. **Undo** puts every record back as it was, even after reloading or closing RAGIS: see **More → Changes to
several records**, which keeps the last 100. If someone in your team changed a record afterwards, it is left alone and you are told.

### Read and listen

In an article, **Read its text** swaps the PDF pages for its text, on the same page; **See the PDF** goes back. **Text and voice** sets the
size, line spacing, width and background (light, sepia or dark); that browser remembers them. You can highlight just as in the PDF.

**Listen** reads from what you see, or from your selection, and marks the sentence. Keys, with the text focused: `P` reads or pauses, `←`
and `→` change sentence, `Esc` stops. While reading, click a sentence to go on from there. Only voices installed on your computer are used;
if the browser only offers internet voices, RAGIS says so and does not use them.

### Save from the browser
You are reading an article on its page, you press the RAGIS button and the reference goes into your library.

1. In RAGIS, open **Settings, Browser** and press **Download the extension**. Unzip it and keep the “ragis-navegador” folder somewhere permanent.
2. Install it:
   - **Chrome**: open `chrome://extensions`, turn on “Developer mode”, press “Load unpacked” and choose the folder.
   - **Edge**: the same, at `edge://extensions`.
   - **Firefox**: open `about:debugging#/runtime/this-firefox`, press “Load Temporary Add-on…” and choose “manifest.json”. Firefox removes it when it closes, because it is not yet signed by Mozilla.
   - **Safari**: not yet.
3. On the same screen, press **Create key**, copy all of it and paste it into the extension. It is shown only once. Create one per browser.

From then on, on the page of an article:

- Press the RAGIS icon. You will see the title, authors, year, journal and DOI, and you can correct them.
- RAGIS checks the DOI and tells you whether the work is retracted, whether there is an open version and whether you already have it. If there is no DOI and it finds one that fits, it suggests it.
- Add tags or a note if you like, and press **Save**. Nothing is saved before that.
- If the page is a list of results, you choose which ones (up to 50 at a time).
- The PDF is saved if it is open access. If you already have it open in the tab, you can press **Also save this PDF**. The extension does not get around paywalls.

The key can only save: it cannot read your library. The extension only talks to a RAGIS on the same computer. To cut off access, press **Revoke** in Settings, Browser.

### Keep Zotero and RAGIS up to date
To bring in your library for the first time, with its PDFs and highlights, keep using **Library, Add, From Zotero**: it needs no internet and no key. To keep both up to date:

1. Open **Settings, Zotero**. Create a key on zotero.org with “Allow library access”. If you want to send changes to Zotero, also tick “Allow write access”. Paste it into RAGIS.
2. Press **Compare now**. You will see what each side says: title, authors, year, DOI, journal, volume, issue, pages, abstract and tags.
3. Decide field by field: leave as is, bring into RAGIS or send to Zotero. Tags can also be merged. RAGIS suggests an action based on which side changed since last time. If both changed, it suggests nothing.
4. Press **Apply**. Anything that changed after the comparison is skipped, and you are told what it was.

Nothing is ever deleted on either side. Notes, attachments, collections, item type and group libraries are not compared. Zotero is not available on a team server.

## 5. Literature

Searches OpenAlex, Crossref and PubMed at once (and Europe PMC, DOAJ, arXiv, SciELO, Redalyc and Latin American health journals if you turn them on), removes duplicates and ranks.

| You type | What it does |
|---|---|
| `meaning in life in older adults` | Searches the topic |
| `author:Steger "meaning in life" year:2006-2012` | Fields (`author:`, `title:`, `journal:`, `year:`), exact phrase, and `-word` to exclude |
| `10.1037/0022-0167.53.1.80` | A DOI, PMID, PMCID, ISBN or arXiv number (or several) |
| A reference copied from another paper | Finds it |

A search written in Spanish also runs in English; you can edit the translation.

For each result you see the abstract, the metadata and where they come from, the PDF if there is an open copy, and what it cites and
who cites it. **Add with its PDF** saves it with its text ready for questions. **Import all of it into a review** takes the results of
the search, up to 1,000 per database (or as many as you set, 5,000 at most). If a database found more, it says how many: narrow the search or
download them from its own page.

**Watch** saves a search. When you look at it again under **What's new**, only what had not appeared before is shown.

**With your university's subscription:** in **Settings → Scientific databases** you can enter your own Scopus or Web of Science key and
your library's access address. If there is no open copy, RAGIS writes the letter asking the author for the paper. It does not use
Sci-Hub or similar sites.

Without a key, OpenAlex shares a small daily quota among everyone on your network. A [free key](https://openalex.org/settings/api)
solves that.

### Discover: from articles you know to related ones

In **Literature → Discover** you choose some articles, the *seeds*, and get others related to them through citations. No AI is used.

1. **Choose the seeds.** In the Library select one or more documents (or filter and use “Select all”) and press “Discover from these”. You can
   also start from a document's page, under “More”, or type DOIs in “New collection”. One is enough; five or six on the same topic work better.
   The limit is 100.
2. **Wait.** It usually takes less than a minute. You can see the progress and stop it: what was already checked is kept.
3. **See why each one is there.** For example: “Cited by 4 of your 7 articles · Shares 12 references with 3 of them”. “With which ones” shows
   the breakdown, seed by seed.
4. **Decide.** “Add to the library”, “Discard” (it does not come back; you can restore it under “Discarded”) or “Explore from here” (it becomes
   a seed and the search runs again). You can select several at once.

There are five views: **list** (closest first), **map** (the 60 closest; solid dots are your seeds; it can be arranged by year), **by author**,
**timeline** and **discarded**. The year, language, type, open access and “Hide those I already have” filters apply to all. Retracted works are
marked.

**Collections** are saved under their name. Opening one again asks the internet nothing. If you add or remove seeds, “Search with the changes”
only asks for what was not known yet. “More → Check everything again” requests it all again.

**Alerts.** “Tell me about new ones” watches the collection. “What's new” shows articles from last year onwards that cite a seed or share at
least three references with them, and says why. They are checked when you ask, like your other watched searches.

**What it looks for.** What your seeds cite, who cites them, works that share references with them and works cited together with them. The total
number of citations counts for little, so that recent work and work from less-cited regions is not buried.

**What it does not do.**
- If a seed is not in OpenAlex (many books and journals without DOIs), it says which one and goes on with the others. If Crossref has its
  reference list, that is used.
- Two articles on the same topic with no citation in common are not found this way: use the word search for that. This is more frequent in
  topics with few journals in OpenAlex or with many books.
- “By author” groups by surname and initial: two people with the same name show up as one.
- Without a key, OpenAlex gives a small daily quota to your whole network. A collection with five seeds spends about 2% of it. With the free
  key (Settings → Scientific databases) it is ten times larger. If it runs out, Crossref reference lists are used and you are told.

### Latin American journals

**Literature** has three new sources and a country filter (with “Latin America and the Caribbean”):
- **SciELO** does not allow programs to search it. RAGIS searches its journals through OpenAlex.
- **Redalyc** has no search for programs (only full harvesting through OAI-PMH). RAGIS searches, through OpenAlex, the part of Redalyc that
  OpenAlex holds.
- **Health, Latin America**: LILACS does not admit programs without a BIREME key. Instead, RAGIS searches the region's health journals that
  are in OpenAlex. **It is not LILACS**: for a systematic review, search the VHL by hand as well and import the RIS file.

The country is that of the authors' affiliation (or the journal's in DOAJ). Crossref does not know the country: with the filter on, it is
not asked.

## 6. Systematic review

1. **Records:** bring them from Literature, from files or from your library. For each search it keeps the database, the query, the date
   and the number of results. Duplicates are removed automatically, can be seen and can be undone; two reports of the same study can be
   linked. A paper and its preprint, conference paper or protocol are two publications of the same study: say so there and PRISMA counts
   them as one.
2. **Title and abstract:** decide with the keyboard. After some decisions, RAGIS can put first what most resembles what you included.
   **It excludes nothing and never tells you when to stop.**
   If you change the criteria once records have been decided, it asks why, keeps what they said before and puts it in the search appendix.
   Once the protocol is saved, it always asks. It does not screen again for you.
3. **Full text:** answers each criterion with its passage and page. You decide.
4. **Second person:** screens blind, sees the agreement (kappa) and settles disagreements. On a server, each person sees what the others
   decided once they finish their own. Once the disagreements are shown, what each person decided is fixed: changes are agreed there,
   recording who settles them. The sentence for your methods comes from those notes. If almost everything is excluded, kappa drops even
   when you agree: the screen says so and gives the adjusted kappa.
5. **Risk of bias:** RoB 2, ROBINS-I, QUADAS-2, QUIPS or questions for surveys and qualitative studies. Helper questions suggest a judgement;
   the one that counts is yours, with its reason. A second person can do it too. Produces the figure and the table.
   Write which outcome you are assessing: RoB 2 judges one outcome, not the whole study. The proposal follows its algorithm.
6. **Certainty:** the GRADE summary-of-findings table, by outcome, with the reasons to rate down or up. Each one shows “Not rated” until
   you decide the five reasons for lowering it; “Not lowered” is also a decision. If you enter how many people per 1000 have the outcome
   without the intervention, it works out how many more or fewer there would be, with its interval, from an OR, RR or HR.
7. **PRISMA:** the 2020 diagram with both arms and the PRISMA-S list of searches. If you removed records in the database before importing
   them, enter them under **Removed before import**: RAGIS cannot know. If you saved a version of the preregistration before you started, you
   see here what has changed since, when and why. What it marks **To review** is not always a change: it compares words, not meanings.

Records travel to and from ASReview and Rayyan. The risk-of-bias helper questions are RAGIS's own, not the official wording of each
tool: it links to the original.

## 7. Ask

First you see passages from your library; the answer is written below, with citations `[1]` that open the PDF on its page.

| Mark | Meaning |
|---|---|
| ✓ | The cited passage says it |
| ? | Not found in the passage: check it |
| ✗ | The passage says something else. RAGIS corrects or removes it, and tells you |

If your library does not cover the topic, it says **what is missing** instead of making something up. If you ask why something *causes*
something else and your papers only report an association, it says so and tells you what they did find.

- **Agent** (the default): if you ask for several things, it makes a plan and searches for each one; if what it finds is not enough, it
  searches again under other names, with other words or inside the closest papers, three rounds at most. It answers what is there and says
  which part is missing. In **How it searched** each step opens (what it looked for, what it found and how long it took), and you can **correct the plan**: one question per line.
  If you ask how many studies meet a condition, it also counts them in your matrices; if you ask about *your data*, it brings the sentence
  from your analyses. The count counts words exactly as written: with “not”, “or”, numbers or comparisons it does not count, and you have to
  check the matrix. If you name the author (“the cohort of Howard”), it reads that paper first. “Not found” means it was not in the passages
  read, not that it is missing from your library. With **If it is not there, also search the literature databases** you get candidates for what is missing: only the
  question leaves your computer, and nothing enters your library without you. It does not search outside in offline mode, nor when the
  conversation is about documents you chose, interviews or your study data: the question would go out to the internet.
  With “which studies found that…?” it reads the six closest papers one by one and says what each one found, including the one that
  qualifies it; it takes one to three minutes. It is not a complete search: to go through all of them, use a matrix. With “do Sutin et al.
  (2024) and Howard et al. (2025) agree on whether…?” it reads both, checks in each what you ask whether they share, and says what each found.
- **Quick:** searches once and answers. On the test computer (Mac mini M4) it takes 5 to 20 seconds; up to a minute and a half for a
  difficult figure.
- **In depth:** reads the papers one by one and says what each contributes. It finds more and takes minutes. Papers that
  only touch on something close are looked at again in full, in case they say it in passing; if not, they are listed apart and stay out of
  the summary; with few papers, the summary tells what each one found, by
  name. At the top there is a summary checked against what those papers say: if a sentence claimed too much, it is
  replaced by what they do say, and you can see the original. If you ask for several things at once, it searches for each; if you ask for a
  figure from one particular study, it does not take it from another. A figure that a paper copies from other work is not presented as its
  own. For two or three specific facts in one question, **Agent** gets more right and takes less time.

“How many studies use the PIL?” needs a matrix, and RAGIS offers you one.

### Asking the open literature

Open **Ask** and press **Open literature**. Type your question and press **See what would be searched**. RAGIS suggests a few words, in your
language and in English, and shows the exact string each database would receive. Nothing has left yet. Change what you like and press
**Accept and search**.

There are two separate answers:
- **In your library**: the same one Ask gives in quick mode.
- **In the open literature**: what the studies found say, with a number in each sentence. Each sentence is checked against the text that was
  read; what does not hold is marked or removed.

What is read from outside is the **abstract**. If the abstract does not answer and the article is open in Europe PMC, the paragraphs about
your question are read as well. Each study says which of the two was read: an abstract is not the article.

**How many support it.** If it is a yes/no question and five or more studies answer it, you will see how many support the yes, how many do
not and how many give mixed results. Press a number to see its list, with the sentence, design and sample of each study. Reviews are counted
apart, because they pool studies that may already be on the list. A repeated study counts once; preprints are marked; retracted studies are
shown and not counted. **Counting studies is not weighing the evidence**, and a model makes the classification; in our test it was right
about 7 times in 10: check it against the sentence. Its most common mistake is to count a study about something similar as an answer. On each study you can
say yes or change it: the count is updated, and the export says how many a person checked and which ones they changed.

**Saving.** Select studies and take them to your library, a matrix or a review. **Export** gives a text with the answer, a paragraph for the
methods section (databases, date, query, how many were looked at) and the table of studies.

With identifiable participant data, or in offline mode, nothing leaves: only your library and this computer's model answer.

## 8. Matrix

One row per paper and one column per fact: design, n, country, instruments, result, effect size… There are templates for
psychometrics, theoretical framework, quality and trials, and you can write your own columns. It fills in the background, paper by paper. The
trials one extracts n, mean and SD for each group, or how many people had the event, and goes straight into the meta-analysis: check it
against its quotes first.

Each cell keeps its literal quote and page:

- **Verified:** the quote exists and the figures match. It does not guarantee that the fact was understood: in the ten-paper test, 3 in
  100 were wrong and another 6 incomplete. With three other papers it did worse: 25 of 30 right, and 1 of the wrong ones carried this mark.
- **To review:** the exact quote was not found. **Not stated:** the paper does not say. **Corrected by you:** never touched again.

Under **Compare → Second person**, someone else extracts the same data without seeing yours. Then the two are compared, you settle what does
not match, and you get a sentence for your methods. If they had already seen the matrix, say so: it is not independent.

From a matrix you get:

- **Contradictions:** studies that say opposite things, and how they differ (population, measure, design).
- **Meta-analysis:** random effects (REML with Knapp-Hartung), forest plot, heterogeneity, subgroups and, with enough studies,
  meta-regression and publication bias. It also downloads the R script for `metafor`. If every study uses the same scale, choose the mean
  difference in points. "Before you trust it" flags a study entered twice, the same comparison group in several rows, off-centre intervals
  and standard errors entered as standard deviations. It warns; it removes nothing. If one study contributes several rows, the interval that
  takes it into account appears alongside, and whether the conclusion changes.
- **Scales and instruments:** which scales appear in your library, in which studies and with what reliability.
- **Export** to Excel (with the quote and page of every cell on a second sheet), Word, OpenDocument, CSV, R and Markdown. Word files use
  A4 or letter, as set in **Settings → General**.

## 9. Map

- **Topics:** what is studied together, and how strongly. Tap a topic or a line to see the papers.
- **Citations:** who cites whom inside your library, and which works several of your papers cite and you do not have.
- **Gaps:** combinations of topics, populations or methods hardly anyone has looked at **in your library**. Missing there does not mean
  it does not exist: search the databases before you call it a gap.
- **History of a concept:** how each author defines it, by year.

They download as SVG or GraphML (Gephi, Cytoscape, R).

## 10. Data analysis

Bring your table in Excel, SPSS (`.sav`), OpenDocument or CSV. It tells you which analysis each question needs:

- **Know your data:** describe, percentages with their interval, and which values are missing and where.
- **Compare:** two groups, three or more, before and after, three or more time points from the same people, and groups adjusting for where each
  person started (ANCOVA).
- **Relate:** correlations, cross tables, linear and logistic regression, mediation and moderation: whether the relationship changes with
  another variable, and from which value.
- **Measure:** reliability, exploratory and confirmatory factor analysis, and invariance across groups.
- **Model:** structural equations, with indirect effects.
- **Plan:** how many people you need, and the margin of error of a survey.

Each one gives you the APA sentence, a plain-language reading, the tables, a chart, **the assumptions that are not met**, and the Python
and R scripts to repeat it. Python does the calculations: the first time, a button downloads what is missing (your
computer needs Python 3.9 or later). With few cases, the conclusion of a table comes
from the exact test; with many correlations, p is Holm-corrected. If data are missing, RAGIS does not fill them in on
its own: you can ask for multiple imputation, and the complete-case result is shown next to it.

**Interviews and codes** crosses what each person said with what they answered in the survey. Before you import an interview, RAGIS marks
names, phone numbers, e-mail addresses and places so you can remove them. An interview with no codes yet is left out of the table, and RAGIS says how many there are. The audit log records
what you did with an interview, not what the person said. If you delete an interview, your
memos about it stay: delete them in Memos if the person withdraws.

### Structural equations

**Analysis → Predict and explain → Structural equations.** Factors and regressions in a single model. There are two ways to write it, and
they are the same model: with the buttons (a factor, an arrow, a relation with no direction) or in the box, in lavaan syntax (example
above). A name with spaces goes in quotes `` `like this` ``. Two values with the same label are the same value. You get coefficients with
their error, p and standardised value; χ², CFI, TLI, RMSEA with its interval, and SRMR; each indirect path and the total with a bootstrap
interval (1000 or 5000 resamples); R², the largest residuals and the diagram.

- **Estimation.** MLR (the default) corrects errors and chi-square when the data are not normal. ML is the classic one.
- **If data are missing.** FIML uses everyone. It assumes that what is missing depends only on what was answered, which cannot be checked.
- **It warns** if the model is not identified (and says which values cannot be told apart), if it does not reach a solution, or if the
  solution is impossible (a negative variance): then it is not interpreted.
- **It does not do** items with fewer than five options with WLSMV, multilevel models, or modification indices. The R script is a starting
  point.

### Invariance across groups

**Analysis → Validate a scale → Invariance across groups.** Four steps, each stricter: configural, metric, scalar and strict. It gives Δχ²,
ΔCFI and ΔRMSEA, and says what can be compared as far as it holds: relationships (metric), factor means (scalar), summed scores (strict). A
step is accepted if CFI drops by no more than .010 and RMSEA rises by no more than .015: guidelines, not a test.

**Partial** invariance is done only if you ask for it and tick what stays free; the result says so. RAGIS shows which item hurts fit the
most, but never frees it on its own.

### Imputing what is missing

In **Describe, Compare two groups, Correlations, Linear regression and Logistic regression**, under “If data are missing”, choose **Impute
several times and pool**. Each gap is filled in several times with plausible values, the analysis runs in each copy, and everything is
pooled with Rubin’s rules. What complete rows alone would give is always shown alongside.

- **Copies, rounds and seed** are visible. The same seed always gives the same result.
- **Other variables that help** do not enter the result, but improve the imputation.
- **Missing info.** is the share of what complete data would tell that was lost to the gaps.
- **How numbers are filled in.** “A similar person” (pmm) always gives real values of the scale. If a lot is missing, mostly among high or
  low values, its intervals come out narrow: use “a regression and its noise” (norm) and compare.
- It assumes the gaps depend only on what is in the table (MAR). The data cannot check this: you have to argue for it.
- To compare three groups or more with imputation, use linear regression with the group as a predictor.

### People who come in groups

In **Linear regression**, choose **Robust by groups (CR2)** errors and say who belongs together (class, school, family). It also works with
few groups: each coefficient has its own degrees of freedom (Satterthwaite). Below 4, its p cannot be trusted, and RAGIS says so.

### Data with its codebook

**Analysis → your file**, in the gear menu, **Download with its codebook** gives a ZIP with two CSV files: the data, and its labels, codes
and missing values. RAGIS reads that ZIP back without losing anything.

## 11. My research

- **Plan:** questions, aims, hypotheses, variables, method and the sections of your text: an article, a report, a book or a thesis. To each you attach what supports it: ideas, excerpts, checked
  answers, cells, analyses. Each question's sheet also asks **what would refute it**.
- **Alignment matrix**, built from the plan.
- **Codes** and **memos** for qualitative analysis. When you merge two codes, the description of the one that
  disappears is added to the other. They export as REFI-QDA, the format QualCoder, ATLAS.ti
  and NVivo read; opening them in any of the three has not been tested. **Export** also downloads the codebook and the memos for your
  appendix, in Word, OpenDocument, Markdown, LaTeX or CSV. If a code's description contains “When to use:”, “When not to use:” or
  “Example:”, each goes in its own column. Check the examples: they are your participants' words.
  - **Second person.** In Codes → Method, someone else codes the same interview without seeing your coding. When you compare, you see how far
    you agree on each code and Cohen's kappa, and you resolve each disagreement and say why. With fewer than 20 units, kappa is not reliable.
  - **History of the codes:** when each one was created, changed, merged, split or deleted, by whom and why.
  - **New codes per interview:** how many each interview adds. It does not say whether you have enough: that is your decision.
  - **Correct the text** of an interview that is already coded, for a typo or a name that slipped through: excerpts and their codes stay in
    place. The old wording may remain in backups, notes, memos and past questions.
- **Present:** a talk that fits your minutes, or an A0 poster, in PowerPoint, with the sources in the notes.
- **AI use:** the statement for your publication.

You write the text: RAGIS does not write it for you.

### Interviews with their minutes

**Codes → Add interview** takes text and also transcripts with times: **.srt**, **.vtt** (from Teams, Zoom and YouTube) and **.sbv**. RAGIS
keeps who speaks and when. Each turn shows its minute, and when you code or quote, the excerpt carries its own (“min 12:40”). If the file is
damaged, what can be read is imported and you are told what could not be.

**Export**, on the interview's page, gives it back as .vtt, .srt or CSV (one row per sentence, with its times), and as Word, OpenDocument,
Markdown and LaTeX. Correcting the text or removing personal data does not move the minutes.

### From the recording to text, without leaving your computer

In the same place, choose the recording (.m4a, .mp3, .wav, .mp4, .mov, .flac or .ogg; up to 2 GB). Whisper turns it into text inside RAGIS:
neither the audio nor the text leaves your computer. It needs a model, which is **only downloaded if you ask for it**; first you see its size,
its licence and where it comes from:

- **Whisper large-v3-turbo:** 1.62 GB, MIT licence. The one that understands best.
- **Whisper small:** 0.97 GB, Apache-2.0 licence. Smaller, and makes more mistakes.

An hour of interview takes about 18 minutes on an M4; you can stop it, and go on working meanwhile. The result always comes in as **to be
reviewed**: the model changes words, skips others and **does not know who is speaking**. Correct it with the recording beside it (**Alt+P**
plays from the cursor) and press **Mark as reviewed**. RAGIS points out the minutes where the model was least sure.
**Look closely at the names of people and places:** they are what it gets wrong most, and a misspelt name can also slip past **Remove
personal data**.

It only works on a Mac. On another system, transcribe with another program and import its .srt or .vtt. WhatsApp voice notes (.opus) are not
read: export them first as .m4a or .mp3. **Recordings are not included in RAGIS backups:** keep them where your data plan says. **More →
Delete the recording** removes RAGIS's copy and keeps the text.

### Import a project from another program

**Import a REFI-QDA project**, under Add interview, brings codes with the name of whoever applied them, coded texts and memos from QualCoder,
NVivo, ATLAS.ti or MAXQDA. For each text it suggests what to do, and you change it if it is wrong: add it as an **interview**, as an
**article** in the library, **merge** the coding into a text you already have (even if you changed names or typos in it), or **do not
import** it.

Merging leaves your words, codes and notes as they are and only adds what is missing. Importing the same thing twice repeats nothing. PDFs,
audio and video are not imported, and it does not look for personal data: remove it first, or afterwards with “More → Remove personal data”.
It takes up to 300 MB and 200 levels of codes. It has been tested with files made for the test, not with one from those programs.

## 12. Verify what you write

- **A manuscript** (Word, OpenDocument, Markdown, Quarto, LaTeX or PDF): reads each cited paper you own and says whether it supports your
  sentence. It also flags citations missing from the list, references nobody cites, DOIs that do not exist or belong to another work,
  and retracted papers.
- **While you write:** follows your file, or a pasted paragraph, and tells you for each sentence what supports it, what contradicts it,
  which citation has another year or does not exist, and which figures do not add up. If a sentence claims more than its source, it
  suggests how far you can go.
- **Insert citations:** type `[@key]` in your document and RAGIS turns them into citations and adds the reference list.
- **Reporting guideline:** what is missing according to PRISMA (all 42 parts), STROBE, COSMIN, SRQR or COREQ (interviews and focus groups).
- **Examiners:** the questions a committee would ask, with the weak point behind each one.
- **Reviewers:** splits the journal's letter into comments, attaches to each the change and the paper behind it, and builds the reply. The AI draft only says
  what you noted: the more you tell it, the better it gets.
- **A sentence** and **References:** to check something on its own. If Crossref cannot find a reference, RAGIS says so: it may be a
  book or a thesis, or it may not exist.

RAGIS does not change your file: it gives you another one.

### Cite in Word and change style
A Word document with RAGIS citations can move from one style to another whenever you like, reference list included. Citations are stored in
the same format Zotero uses: the document works in both programs, and without either it reads as plain text.

1. In **Verify, Insert citations**, choose your document (`.docx`). RAGIS tells you how many citations it has, which style they are in and
   which ones are not in your library.
2. Choose the style and the language of the list, and press **Insert citations**.
3. Download the result. Your file is not kept in RAGIS.

To add citations, type their key in the text and upload the document again:

| You type | In APA |
|---|---|
| `[@soto2020]` | (Soto, 2020) |
| `[see @soto2020, p. 15; @perez2019]` | (Pérez, 2019; see Soto, 2020, p. 15) |
| `@soto2020` | Soto (2020) |
| `[-@soto2020]` | (2020) |
| `[@bibliografia]` | The reference list, in that place |

- They work inside tables, footnotes and text boxes.
- Anything that is not a citation stays the same: comments, images, notes and tracked changes.
- If you changed a citation by hand, it stays as you left it. You can tick a box to have it written again.
- A citation inside a change you have not accepted is not touched, and you are told.
- With a footnote style, citations move to footnotes; if you go back to a parenthetical style, they return to the text.

**LibreOffice:** open the `.docx` and save it as `.docx`. **Google Docs:** when you upload the document, citations become plain text and can
no longer change style. Write there with keys, download it with File, Download, Microsoft Word, and insert the citations at the end.

### Your journal's style
Next to the style, press **Search by journal**. The first time, RAGIS downloads the official list of styles (about 3 MB). After that you
search on your computer and, when you pick one, only that one is downloaded. If the journal uses another one's style, RAGIS downloads that
too and tells you. Journal names come out in full: if your journal wants them abbreviated, shorten them at the end.

### Word pane (not yet tried in real Word)
A pane on the right of Word to search your library, cite at the cursor, change style and check whether the source says what you write. It
needs Word 16.70 or later (Office 2024 or Microsoft 365). Try it first with a copy of your document.

1. In **Verify, Insert citations, Word pane**, press **Turn on the pane** and copy the key. It is shown only once.
2. Word only opens the pane if your computer trusts RAGIS's certificate. That is your decision: the screen gives you the Terminal command,
   or you can download it and open it with Keychain Access. It is only valid for "localhost" and cannot sign others. RAGIS does not install
   it for you.
3. Download the pane file and save it in `~/Library/Containers/com.microsoft.Word/Data/Documents/wef`. If the folder does not exist, create
   it. On Windows, the screen explains how to use a shared folder.
4. Quit Word completely and open it again. The pane is under Home, Add-ins, RAGIS. Paste the key.

- With footnote or superscript number styles the pane cannot change the citations: save the document and upload it in "Insert citations".
- **Turn off the pane** deletes RAGIS's key and certificate. If you told your computer to trust it, remove it in Keychain Access too: search
  for "RAGIS en este equipo".

## 13. Settings

- **Models:** by default, the ones on your computer (Ollama, LM Studio or another compatible server). Also Claude, OpenAI, Gemini or
  OpenRouter with your key: then **your questions and the passages used go to that provider**, and you are warned first. More in
  [PRIVACY.md](PRIVACY.md).
- **Backups:** one a day with the PDFs, keeping the last 7. You can keep another on a second disk. Copying the `datos/` folder copies all
  of RAGIS, also to another computer.
- **Setup checklist:** everything you decide at the start, how it stands, what is missing and where to change it.
- **Password:** if someone else uses this computer. RAGIS only listens on it: to get in from another one you also need a program that carries
  the connection with encryption (Tailscale Serve, Caddy…) and to write here the name you use to get in. To work as a team, see
  [TEAMS.md](TEAMS.md).
- **With Claude:** `claude mcp add ragis -- <folder>/bin/rust-ragis mcp` gives it access to your library.

## 14. Use it well

1. **Read the passage before citing.** ✓ means the source says it, not that it is true.
2. **Cite the paper, not RAGIS.**
3. **Association is not causation.** The checker takes it into account; you should too.
4. **Re-read the numbers**, above all those that come from tables.
5. **No search is exhaustive.** For a review, search the databases of your field as well.
6. **What the AI proposes is a proposal** until you accept it: ideas, cells, judgements, codes.
7. **Check your university's or journal's rules** on declaring the use of artificial intelligence.

## 15. What it does not do well

- **The quality figures were measured by the same AI that wrote the program**, on a single psychology library. Questions and labels made
  by people are still missing. Details in [VALIDACION.md](VALIDACION.md) (in Spanish).
- **The local model is small.** Sometimes it stays silent about something that is there, or doubts a good sentence.
- **Tables in PDFs** are read better than before, but complicated ones get mixed up. Scanned PDFs depend on OCR (Vision on macOS,
  Tesseract on Linux).
- **The matrix does not detect a bad translation.** A real case: it wrote “Spanish-speaking” where the paper said *English-speaking*.
- **“Best” favours highly cited work**, that is, older and written in English. For what is new, sort by date.
- **Not every open paper can be shown:** some publishers block the download even when the paper is free.
- **SciELO, Redalyc and LILACS** do not let programs search them. RAGIS reaches their journals through OpenAlex, and says so. It is not the same as
  searching LILACS.
- **Open literature** classifies about 7 studies in 10 correctly: it sometimes takes a study about something similar as an answer, and it hardly
  recognises mixed results.
- **The R scripts** have been run with R 4.6.2 and made-up data; almost every number matches. Other versions have not been tested.
- **Turning speech into text** only works on a Mac. In English it changed fewer than 1 word in 100, and in Spanish 1 to 3, but that was measured
  with synthetic voices: real people will be harder. Always check the result against the recording.
- **Linux** has only been tested in simulation and **Windows**, never.

## 16. If something fails

**Settings → Status** checks the database, Ollama, the models, OCR and backups, and says how to fix what is missing. If the problem
persists, open an issue in the repository with what you did, what you expected and what happened; do not paste text from your papers.
