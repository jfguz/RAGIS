# RAGIS and other tools

*(Español: [COMPARACION.md](COMPARACION.md).)*

Read on each tool's official pages on **23 December 2026** (ResearchRabbit, Consensus and the Zotero extension, on the 27th). Prices and limits change: check the links.

**How to read the tables.** “—” means that the pages we read do not say so, not that the tool cannot do it. For RAGIS, the last table
tells you how to check each claim yourself. **We did not ask every tool the same questions:** NotebookLM and Elicit require an account
and uploading the papers. So this compares what they offer, not which one is right more often.

## What each one offers

| | RAGIS | NotebookLM | Elicit | Zotero |
|---|---|---|---|---|
| Where it runs | On your computer; an external model only if you choose it | Google service | Online service | On your computer; syncing is optional [6] |
| Price | Free, AGPL-3.0 | Free plan: 50 sources per notebook [1] | Free plan to search and ask papers; systematic reviews, USD 49 a month billed yearly [3] | Free, AGPL-3.0 [7] |
| Answers from your documents, with citations | Yes, with the page and a verdict per sentence | Yes, citing the passage [2] | Yes: it answers from full-text papers [3] and extracts data with the supporting quote [4] | — |
| Says whether a citation supports a sentence of your draft | Yes | — | — | — |
| Screening | Yes | — | Yes, up to 5,000 papers on Pro [3] | — |
| PRISMA diagram | Yes | — | Yes [5] | — |
| Risk of bias and GRADE | Yes | — | — | — |
| Meta-analysis and data analysis | Yes | — | — | — |
| Interviews: turn them into text, code them and cite them with their minute | Yes, and the recording never leaves your computer. It mostly gets proper names wrong; measured **only with synthetic voices** | Takes audio and video as sources, on Google’s servers | — | — |
| Warns about retracted papers | Yes | — | — | Yes [8] |
| Citations inside the word processor | Writes them into your Word file, as Zotero does, and changes their style. It has a Word pane **not yet tried in real Word** | — | — | Plugins for Word, LibreOffice and Google Docs [9] |

| | RAGIS | ASReview | Rayyan | Covidence |
|---|---|---|---|---|
| Where it runs | On your computer or your server | You install it; there is a server version [10] | Online service | Online service |
| Price | Free, AGPL-3.0 | Free, Apache-2.0 [11] | Free up to 3 reviews; paid from USD 4.99 a month per person, billed yearly [12] | USD 339 a year for one review [14] |
| Ranks by what you have decided | Yes | Yes: it is what it does best [10] | Yes, also on the free plan [12] | Yes, after 25 decisions [16] |
| Says when to stop | No | No: the person decides [10] | — | — |
| Two people, blind | Yes | Several people, in the server version; the pages read do not say whether blind [10] | Yes, on every plan [13] | Yes [15] |
| Risk of bias | Yes | — | Paid, from Advanced: NOS and MMAT [12] | Yes [15] |
| PRISMA diagram | Yes | — | Paid, from Essential [12] | Yes [15] |
| Certainty (GRADE) and meta-analysis | Yes | — | — | — |

| | RAGIS | ResearchRabbit | Consensus | Zotero |
|---|---|---|---|---|
| Starts from your papers and finds related ones, with a map | Yes, through shared citations. In our test it found 4 out of 10 works of a review among the first 100 | Yes: it is what it does best; over 320 million papers [17] | — | — |
| How many published studies say yes or no | Yes. It labels 7 out of 10 correctly; you can correct them | — | Yes, from the 5 to 20 most relevant of over 400 million; it warns that it sometimes mislabels [18] | — |
| You see the query before it leaves | Yes, for each database | — | — | — |
| Saves from the browser | Yes, with its own extension, **not published in the stores**: you install it by hand. Tried only in Edge | — | — | Yes, in Chrome, Firefox, Edge and Safari [19] |

The figures for RAGIS come from [VALIDACION.md](VALIDACION.md), in Spanish. The others do not give theirs on the pages read, so they cannot be compared.

## When another tool suits you better

- **Zotero**, to save from any browser and cite as you write: it has done so for years and recognises many more pages. RAGIS reads your
  Zotero, and its citations work there: use them together.
- **ResearchRabbit**, to explore a field from a few papers: its database is much larger.
- **Consensus**, to find out quickly what the literature says about a yes-or-no question, with nothing to install.
- **NotebookLM**, if your sources are not confidential and you want something immediate, with nothing to install, that also takes audio
  and video. Its model runs on Google's servers.
- **Elicit**, to screen thousands of papers with AI. It publishes its figures: 97% sensitivity on titles and abstracts [5]. They come
  from the company itself.
- **ASReview**, if what you need is to rank a large screening with a method that has been studied. RAGIS reads and writes its format.
- **Rayyan or Covidence**, for a team that does not want to run a server. They have been in use for years; no published review has used
  RAGIS yet.
- **R, SPSS, NVivo or ATLAS.ti**, for analyses RAGIS does not do. RAGIS exports R scripts and REFI-QDA projects;
  the latter have not yet been opened in NVivo or ATLAS.ti.

## What RAGIS has that we did not see in the others

The whole path in one place, on your computer: search, screen, compare, analyse, organise the research and check the draft, with every fact
tied to its sentence and page. In exchange, **only one person has used it**, its model is small, and its figures were measured by whoever
programmed it ([VALIDACION.md](VALIDACION.md), in Spanish).

## Check it yourself

The last five need the [source code](../CONTRIBUTING.md), not the ready-made package.

| Claim | How to see it |
|---|---|
| It works offline | Settings → Scientific databases → Offline mode; turn off the wifi and ask something |
| Every sentence with its page and verdict | Load the sample library from Home, accept downloading its PDFs, and ask a question |
| The checker does not accept false sentences | `rust-ragis eval --juez eval/juez-casos.json --particion todas` |
| The analyses match published values | `cargo test --test estadistica -- --nocapture`, with the calculation packages installed: if it says “OMITIDA”, nothing was checked |
| The meta-analysis matches `metafor` | `cargo test --test metafor` |
| Neither reviewer sees what the other decided | `cargo test --lib segundo` |
| One project cannot see another's data | `cargo test --test equipos` |

If anyone runs the questions in `eval/` through another tool with the same papers, the result can be added here.

## Sources

1. [Gemini Notebook plans (formerly NotebookLM)](https://support.google.com/notebooklm/answer/16213268?hl=en)
2. [Gemini Notebook FAQ](https://support.google.com/notebooklm/answer/16269187?hl=en)
3. [Elicit pricing](https://elicit.com/pricing)
4. [Systematic reviews in Elicit](https://support.elicit.com/en/articles/14759154-systematic-reviews-in-elicit)
5. [Elicit and PRISMA 2020, with its figures](https://elicit.com/blog/evaluating-elicit-slr)
6. [Zotero data](https://www.zotero.org/support/zotero_data)
7. [Zotero licence](https://www.zotero.org/support/licensing)
8. [Zotero and Retraction Watch](https://www.zotero.org/blog/retracted-item-notifications/)
9. [Zotero and word processors](https://www.zotero.org/support/word_processor_integration)
10. [ASReview LAB documentation](https://asreview.readthedocs.io/en/stable/lab/about.html)
11. [ASReview source code](https://github.com/asreview/asreview)
12. [Rayyan pricing](https://www.rayyan.ai/pricing/)
13. [Rayyan blind mode](https://help.rayyan.ai/hc/en-us/articles/35305653554705-Understanding-Blinding-Labels-Reasons-and-Ratings-in-Collaborative-Reviews)
14. [Covidence pricing](https://www.covidence.org/pricing/)
15. [Covidence for reviewers](https://www.covidence.org/reviewers/)
16. [Covidence: sorting by most relevant](https://support.covidence.org/help/ai-feature-most-relevant-sorting)
17. [ResearchRabbit](https://www.researchrabbit.ai/)
18. [The Consensus Meter](https://help.consensus.app/en/articles/10069920-the-consensus-meter)
19. [Adding items to Zotero](https://www.zotero.org/support/adding_items_to_zotero)
