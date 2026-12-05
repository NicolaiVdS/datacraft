# User handbook — plan, structure and writing rules

> This is the concept behind [`docs/user/`](user/index.md). It decides who the
> handbook is for, how it is organised, what each page owes the reader and
> how the reference pages stay true. It is a planning document, not the
> handbook: the pages themselves are written chapter by chapter.

## 1. Why it exists

DataCraft has a complete technical record — architecture, format knowledge,
compatibility evidence, feature inventory, roadmap — and no instruction for
the people who use it. The roadmap names this gap as its third ring,
"Discoverability & onboarding": users have to find affordances unaided.

The handbook closes that gap. It never restates a compatibility claim: which
formats, paths and limits are verified lives only in the README matrix and
[COMPATIBILITY.md](COMPATIBILITY.md).

## 2. Readers and their paths

Three readers, three routes, one vocabulary — because the GUI, the CLI and an
MCP agent issue the same commands.

| Reader | Brings | Asks | Starts at |
| --- | --- | --- | --- |
| **Access switcher** | Ribbon, datasheet, QBE grid | "Where is what I know?" | Getting started, then the how-tos |
| **Newcomer** | Spreadsheets, no database tool | "How do I begin?" | The tutorials, in order |
| **Automator** | A script, an agent, another program | "Which command, which answer?" | CLI and MCP reference |

The switcher is the common case and the strictest measure: they compare every
sentence with prior knowledge and notice immediately when a page implies a
capability the matrix does not cover.

## 3. Principles

**Tasks before features.** A page opens with the reader's goal, not with the
feature. "Create a table" is a chapter; "the Create tab" is a reference row.

**One statement, one source.** Format, compatibility and limit claims exist
once, in the matrix. Handbook pages link. If a page and a matrix row disagree,
the page is wrong.

**Reproducible examples.** Every exercise uses a shipped sample (Bike Shop,
Contacts, Inventory) and names its starting point. No invented files, no
screenshots of foreign software.

**Generate where the code is the truth.** Shortcuts, ribbon structure, CLI
verbs and the command vocabulary are generated, not transcribed. A CI step
compares the generated page with the generator; a difference fails the build.

**User language, no internal identifiers.** No issue number, no phase name,
no ADR code in user text. Decisions are explained, not numbered.

**Exact UI wording.** Buttons and dialogs are quoted as the interface shows
them (`Pending Changes`, `Export XLSX…`). The English string is the
translation catalog's key, so a page stays valid in both languages.

**Two tracks, one vocabulary.** Every how-to ends with a "Same headless:" line
naming the command or MCP call. That is DataCraft's defining property and the
bridge to the automator.

**Language.** The Markdown sources in the repository are English. A German
edition is a translation of the same tree, never a second version with its own
content.

## 4. The four modes

| Part | Job | Tone | Length | Re-read when |
| --- | --- | --- | --- | --- |
| **Getting started** | Be able to begin | Guided | 3–5 pages | the shell changes |
| **Tutorials** | Learn by finishing | Step by step | 4–8 pages | a command changes |
| **How-to** | Reach a known goal | Terse, numbered | 1–3 pages | a capability lands |
| **Reference** | Look something up | Dense, complete | varies | every release (generated) |
| **Explanation** | Understand why | Discursive | 1–2 pages | rarely |

A page does not mix modes: a tutorial does not become a reference table, and a
reference page does not teach.

## 5. Structure

The tree lives in [`user/index.md`](user/index.md) and is fixed by this
document: 38 pages including the entry page — four getting-started pages,
five tutorials, twelve how-tos, ten reference pages and six explanation
pages (the FAQ included).

| Section | Contents |
| --- | --- |
| `getting-started/` | install, first-steps, concepts, glossary |
| `tutorials/` | first-table, query-and-filter, form-and-report, import-and-export, convert-and-compact |
| `how-to/` | open-a-database, edit-rows, sort-filter-find, design-a-table, build-a-query, design-a-form, design-a-report, import-and-export-tables, relationships, compact-and-salvage, migrate-from-access, customize |
| `reference/` | ui-map, keyboard-shortcuts, dialogs-and-windows, data-types, expressions-and-criteria, cli, mcp, files-and-sidecar, limitations, errors |
| `explanation/` | clean-room-and-access, sidecar-vs-native, no-vba-execution, one-command-one-action, safety-and-privacy, faq |

The count is deliberately small: every page has a job, none exists because a
feature does.

## 6. Page briefs

### Getting started

| Page | Goal | Key content |
| --- | --- | --- |
| install | Be able to start | archives for three systems, checksums, build from source, first launch |
| first-steps | Understand the shell | backstage, a sample, ribbon, navigation pane, datasheet, staged edits, closing |
| concepts | Share the vocabulary | database, table, field, record, design versus runtime, sidecar, command |
| glossary | Settle the words | Access term ↔ DataCraft term ↔ code name |

### Tutorials

Each tutorial ends with a tangible result ("the table has three fields and five
rows") and a check the reader can pass.

| Page | Result | Exercises |
| --- | --- | --- |
| first-table | an own table with three fields and data | design view, data entry |
| query-and-filter | a saved query that filters and sorts | QBE grid, criteria |
| form-and-report | a form that edits a record; a report as PDF | runtime, print preview |
| import-and-export | a CSV imported, the table exported as XLSX | New Data Source, export |
| convert-and-compact | a copy in the other family, then compacted | Convert, Compact |

### How-to

One goal per page, numbered steps, no theory. Each ends with a "Same
headless:" line. The limit each page must name:

| Page | Goal | Limit to state |
| --- | --- | --- |
| open-a-database | open every supported source | passwords, read-only sessions, Excel is always read-only |
| edit-rows | change and commit data | staged batches only on atomic drivers |
| sort-filter-find | narrow data down | filters are session state, never written |
| design-a-table | change and secure the schema | index and relationship rules, duplicate guard |
| build-a-query | QBE or SQL | the dialect follows the source; write statements are refused in the SQL window |
| design-a-form | build a surface | no macro or VBA actions |
| design-a-report | lay out and print | page model, grouping, PDF metadata |
| import-and-export-tables | exchange data | the target must not exist, whole table, no filtered views |
| relationships | maintain relationships | cascades, composite-key boundary |
| compact-and-salvage | maintain and rescue a file | Jet3, password-protected and locked sessions refuse |
| migrate-from-access | bring Access designs over | only the supported control subset |
| customize | adjust the surface | settings live in `ui.json`, not in the database |

### Reference

| Page | Content | Generated from |
| --- | --- | --- |
| ui-map | every tab, group and button with its effect | ribbon specification |
| keyboard-shortcuts | every chord, platform-formatted | the key table |
| dialogs-and-windows | every window: purpose, fields, cancel path | UI code |
| data-types | field kinds, decimals, NULL, display | the type vocabulary |
| expressions-and-criteria | function families, operators, wildcards, refusals | the expression engine |
| cli | three verbs, flags, exit codes, JSON output | the CLI crate |
| mcp | transport, methods, command vocabulary, one full example | MCP crate, command type |
| files-and-sidecar | what appears next to a database, and when | sidecar code |
| limitations | what does not work, linking | README matrix |
| errors | frequent refusals: text, cause, remedy | error strings |

### Explanation

Six pages nobody's how-to asks for: why DataCraft is a clean-room
reimplementation, why designs live in a sidecar, why VBA is only read, why a
click and an agent issue the same command, why the application never
leaves the machine, and a FAQ that answers the recurring questions with
links to the long version.

## 7. Generated reference and drift control

Four reference pages are generated rather than written:

| Page | Generator source | Check |
| --- | --- | --- |
| keyboard-shortcuts | `crates/datacraft-ui/src/keys.rs` | generated file equals generator output |
| ui-map | `crates/datacraft-core/src/ribbon.rs` | same |
| cli | `crates/datacraft-cli` (verbs, flags, exit codes) | same |
| mcp | the `Command` type and the transport | same |

The CI step is cheap: run the generator, compare with the committed page, fail
on a difference — the same logic the project already uses for samples and
fixtures. The remaining reference pages stay hand-written and carry a dated
"status" line so a reader can spot a stale section.

## 8. Definition of done for a page

1. one goal in the first line, and the page meets it;
2. every example runs on a shipped sample;
3. every UI string it quotes exists in the translation catalog;
4. no statement contradicts a matrix row (reviewed by sampling);
5. every limit the page would otherwise disappoint on is named;
6. one topic, under 500 lines;
7. a how-to carries its headless line;
8. no internal identifiers, phases or ADR numbers;
9. links resolve (CI-checked);
10. a non-specialist finishes the task without asking.

## 9. Writing order

| Milestone | Content | Pages | Value |
| --- | --- | --- | --- |
| **M1 — Foundation** | index, install, first-steps, concepts, glossary | 5 | a newcomer reaches a first record |
| **M2 — Core tasks** | open, edit-rows, sort-filter-find, design-a-table, import-and-export, compact-and-salvage | 6 | the six most common jobs are explained |
| **M3 — Limits** | errors, limitations, files-and-sidecar | 3 | refusals become understandable |
| **M4 — Completeness** | tutorials, remaining how-tos, explanation | 16 | the handbook is complete |
| **M5 — Reference** | keyboard-shortcuts, ui-map, dialogs, data-types, expressions, cli, mcp | 7 | look up instead of search |

Rough effort for one experienced author: M1 about three days, M2 five, M3
two, M4 ten, M5 five — five weeks including review, without screenshots. An
order of magnitude, not a promise.

M1 and M2 close the gap the roadmap names. M3 prevents the most common
disappointment: a precise refusal nobody explains.

## 10. Tooling and packaging

**Source.** Markdown under `docs/user/`, one topic per file, English. Markdown
is the truth; DOCX and PDF are derivations.

**Typesetting.** WordCraft builds DOCX and PDF from the Markdown sources in a
three-stage pipeline. `scripts/handbook_prep.py` (tested) turns the pages into
one book source: a cover and edition line, a table-of-contents marker, the
entry page as front matter, five parts as the only first-level headings, every
page as a chapter, and image paths pointing at the local `images/` copy.
`docs/handbook/format.json` is the committed WordCraft command script (cover,
contents field, heading styles); the build asserts the structure from
`wordcraft-cli inspect` (five parts, 37 chapters, no leftover markers) and
converts with `--strict`, so a missing glyph or picture fails the build. The
Word file is a build artifact: it is not committed,
it is regenerated on demand — the same rule as a coverage report. The
committed rebuild path is `scripts/build-user-handbook.ps1`; it reads the
37 pages in reading order, typesets them, writes the package under the
ignored `.zcode/handbook/` and verifies the checksum manifest before the
zip is written. `-SkipTypeset` builds the Markdown package only.

**Optional site.** `mdbook` can build the same tree as a searchable site
(GitHub Pages). That is a separate decision, because it adds tooling and a CI
job.

**Package.** A release bundle carries:

```text
datacraft-user-handbook-<version>.zip
  datacraft-user-handbook.docx      Word edition
  datacraft-user-handbook.pdf       print edition
  md/                               the Markdown sources
  checksums-sha256.txt              one checksum per file
```

Checksums are not decoration: the project verifies its sample archives the
same way, and a handbook someone forwards should be recognisably the same
edition.

## 11. Open decisions

| Question | Why it is due now | Proposal / decision |
| --- | --- | --- |
| A German edition? | The source is English; a translation doubles maintenance | **Decided 2026-12-04:** English first; a German edition starts only after the English tree is stable, as a translation of the same tree. No second content tree. |
| A website, or the repository only? | mdbook adds tooling and a CI job | Repository first, site after M2 |
| How many screenshots? | Every screenshot is upkeep | **Decided 2026-12-05:** Getting-started plus the visual how-tos (ten images, light theme), generated from the real shell and checked by the `screenshots` job; captions come from the image alt text |
| Versioning | Behaviour moves fast before 1.0 | Each page carries a dated status line; the package carries the version |
| Who reviews UI statements? | Drift comes from new surface | The person who changed the UI |
| Reference from code or snapshot? | The snapshot is more stable, the code more complete | **Decided 2026-12-04:** four pages are generated and pinned by `cargo test` (ui-map, keyboard-shortcuts, cli, mcp); the rest are hand-written with a dated status line. |
