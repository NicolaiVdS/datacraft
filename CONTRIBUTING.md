# Contributing to DataCraft

> The binding working agreement is [`AGENTS.md`](AGENTS.md); the method is
> [`docs/PLAYBOOK.md`](docs/PLAYBOOK.md) and the review checklist is
> [`docs/LESSONS.md`](docs/LESSONS.md). This file is the practical entry:
> what to run, what has to stay green, and where the detail lives.

## Before you start

1. Read `AGENTS.md`, `docs/PLAYBOOK.md` and `docs/LESSONS.md`.
2. Pick work from [`BACKLOG.md`](BACKLOG.md) by priority, or the next open
   step of the active phase in [`PROGRESS.md`](PROGRESS.md).
3. Plan → package → implement. Implementation starts only after the human
   releases the step or phase; every step derives from an open backlog item.

No code without a step in `PROGRESS.md`; no known problem without an item
in `BACKLOG.md`.

## Test-first (RED → GREEN)

- Write the failing test first — a `test(scope): …` commit with the failure
  evidence — then the implementation in a `feat(scope): …` commit.
- Test names are snake_case behaviour descriptions. Assert on data and
  state, never on pixels; headless UI checks use the snapshot and the
  AccessKit tree.
- Exercise the real read/write path against committed fixtures. Mocks alone
  hide encoding and byte-order bugs.
- Fixtures are immutable evidence: `fixtures/manifest` pins their sha256.
  Never open them in Access or another writer-capable tool, and never
  regenerate them without the fixture gate.

## The canonical verification set

Run this before calling anything done:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo test --workspace
cargo llvm-cov --workspace --exclude datacraft-ui \
  --lcov --output-path lcov.info
```

The ≥ 95 % line gate is evaluated from the exported lcov — the same
explicit parse `ci.yml` runs — because the tool's embedded
`--fail-under-lines` check diverged from its own export (M64).
`datacraft-ui` is the registered coverage exception #1
([`docs/TESTING.md`](docs/TESTING.md) §3). A local `--fail-under-lines 95`
run is an approximation, not the gate.

On Windows the direct export hits the command-line limit (L71). Run
`pwsh -File scripts/coverage-local.ps1`: it reruns the instrumented suite,
merges the run's raw profiles into `datacraft.profdata`, writes the object
list to a response file, exports once and prints the same `DA:` verdict;
`-SkipTests` reuses the merged profdata.

Plus the file-size gate:

```bash
find . -name '*.rs' -not -path './target/*' -not -path './.git/*' \
  -exec wc -l {} \; | awk '$1 >= 500 {print $2}'
```

The raw-line count is deliberate (comments and inline tests included) and is
paired with the refactoring review of the 455–499 band at every phase
checkpoint; the decision and cadence are recorded in AGENTS §4 (L79).

The Jet/ACE oracle suite needs `mdbtools` (CI: ubuntu and macOS) and is
`#[ignore]` by default:

```bash
DATACRAFT_ORACLE_MDB=… cargo test -p datacraft-jet --test oracle -- --ignored
```

A local skip reads as `ignored`; it is not a green oracle.

### Change classes: documentation-only pushes

CI classifies the files of the **whole push range** (PR: the merge base)
with `scripts/ci_scope.py`. A push that only touches documentation
(`docs/**`, root `*.md`, the licence files, an asset README) runs the
`Documentation gate` job and skips the Rust matrix, coverage, oracle and
Image lanes; a code or mixed push runs the full set. The skipped jobs stay
declared, so their required checks report as skipped (success) — a
workflow-level `paths-ignore` would leave them pending and block the PR.

The documentation gate is binding on every push:

```bash
python3 -m unittest discover -s scripts/tests -v   # the guards' self-tests
python3 scripts/docs_links.py                      # links, anchors, images
```

On a documentation-only push it also runs the generated-reference parity
(`cargo test -p datacraft-ui -p datacraft-cli -p datacraft-mcp --test
user_reference`); on a code push the full test job covers it.

The classifier is fail-safe: an empty or unparsable range, an unknown
path or any file outside the documentation allowlist means the full run.
To force one, use **Actions → CI → Run workflow** (`workflow_dispatch`).

### The unix-side early catch (optional, WSL)

CI is the binding gate for every `cfg(unix)` code path — a Windows
checkout never compiles them, so unix-only findings surface only in the
push's run. With WSL Ubuntu, `scripts/unix-gate.sh` catches that class
locally before the push:

```bash
wsl -d Ubuntu -- bash -lc "cd /mnt/d/Development/datacraft && scripts/unix-gate.sh clippy"
```

Disk discipline is part of the script's contract (M105): the target
directory lives on the WSL-native filesystem (`~/.datacraft-target`,
never on a mounted Windows drive), and it is **removed after every run**
unless `--keep` is passed — nothing accumulates in the distro.
`scripts/unix-gate.sh tests` adds the full workspace test suite,
`clean` removes a leftover target. What remains is the pinned toolchain
in `~/.cargo`/`~/.rustup` and nothing else from a run. The script also
refuses a `CARGO_TARGET_DIR` on `/mnt/*` by construction.

### Bounded artifacts on this machine (Windows)

The daily scheduled task **DataCraft Clean Cargo Targets** (03:00,
`StartWhenAvailable`) enforces the keep-only-the-last-build policy
through `scripts/clean-targets.ps1 -Apply -Quiet`: a `target` dir unused
for 21 days is removed; a fresh dir above 20 GB is **soft-cleaned**
first — `<target>/*/deps/*.pdb`, `<target>/*/incremental` and
`<target>/llvm-cov-target` are the debris Cargo never garbage-collects,
so they go while `.exe`/`.rlib`/`.rmeta` stay and nothing relinks — and
only if the dir is still above the threshold is it emptied entirely
(`M166`, `L84`). Everything else stays untouched. The detection probed two levels deep
per project (so Tauri's `src-tauri\target` counts) and covers three
classes: cargo targets (parent carries a `Cargo.toml`), `node_modules`
(parent carries a `package.json`) and `.venv`/`venv` — the age rule
applies to all of them, the size rule to whatever it measures. Foreign
`target` dirs without a manifest are never touched.
Every action lands in `%LOCALAPPDATA%\datacraft-clean-targets.log`;
remove the automation with
`schtasks /Delete /TN "DataCraft Clean Cargo Targets" /F`, inspect it
with `schtasks /Query /TN "DataCraft Clean Cargo Targets"`.

## What CI enforces

| Gate | Enforcement |
| --- | --- |
| Test coverage ≥ 95 % | lcov export parsed explicitly; `datacraft-ui` is the registered exception |
| Source files < 500 lines | the job fails on any `.rs` file ≥ 500 lines; split below the gate, not at it |
| No technical debt | tracked files carry none of the four banned technical-debt markers (named only in the hygiene job of `.github/workflows/ci.yml`; append-only archives excluded) |
| Formatting and lints | `rustfmt --check`, `clippy -D warnings` |
| Cross-platform tests | ubuntu-latest, windows-latest, macos-latest; the test job runs a CLI smoke over the checkout fixture, the release workflow smokes the packaged binary |
| Fixture pin integrity | `fixtures/manifest` sha256 check (`sha256sum -c`); a drifted or hand-edited fixture fails the build |
| Source language guard | the UI paint-site scan (`i18n::bypass`, T12) runs inside the hygiene job: a raw literal at an egui text call must reach it through `t()`/`tr()` or sit in the explicit painted-glyph allowlist |
| Format oracle | libmdb cross-check of the decoded Jet4/ACE fixture tables and rows |
| Dependency boundaries | `.github/scripts/dependency_boundaries.py` — acyclic graph, composition roots only |
| Rustdoc | `cargo doc` with `-D warnings` |
| Run concurrency | one live `CI` run per ref: a push cancels the superseded run through the workflow `concurrency` group, so the newest commit owns the checks and queued duplicates never accumulate |

## Push discipline

- **One push per phase, at the phase gate.** Commits stay local until then; a
  status or documentation commit never needs a CI run of its own. Phase
  gates, release checkpoints and an explicit human request are the pushes
  that matter.
- **Never push while your own previous run is still in flight.** The
  optional hook enforces it per clone:

  ```bash
  git config core.hooksPath scripts/git-hooks
  ```

  It refuses a branch push while the previous `ci.yml` run of that branch is
  queued or running. Tags are never blocked (the release tag is pushed on
  purpose), and a finished run — green or red — never blocks, so fix-forward
  after a failure stays possible. Deliberate override:
  `DATACRAFT_PUSH_FORCE=1 git push …`.
- The `ci.yml` `concurrency` group is the safety net: if two pushes do
  overlap, the newer run supersedes the older one instead of queueing a
  second full matrix.

## Commits and documentation

- Commit after every completed step; a phase ends with its gate commit.
- Messages are imperative, lowercase English with conventional prefixes
  (`feat:`, `test:`, `fix:`, `docs:`). Never amend — fix forward.
- Before committing: inspect `git status`, `git diff` and `git log`.
- Update `PROGRESS.md` after every step (🔄 before, ✅ after verification),
  `BACKLOG.md` for every found problem, and `CHANGELOG.md` at every
  completed phase.
- The README changes only when the user-visible surface changes (format
  path, client, platform, compatibility claim); feature detail belongs in
  `docs/FEATURES.md`, evidence in `docs/COMPATIBILITY.md`, gates here.
- Completed items and phases move unchanged into
  `docs/archive/` via the stepwell tools — never hand-edit those structures.

## Where things live

| Question | Document |
| --- | --- |
| Working method, gates, archive rules | [`docs/PLAYBOOK.md`](docs/PLAYBOOK.md) |
| Review checklist and recurring traps | [`docs/LESSONS.md`](docs/LESSONS.md) |
| System design, crate graph, ADRs | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |
| Test strategy, coverage exceptions | [`docs/TESTING.md`](docs/TESTING.md) |
| Jet/ACE binary-format knowledge | [`docs/FORMAT-JET.md`](docs/FORMAT-JET.md) |
| Compatibility claims and evidence | [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) |
| Feature inventory | [`docs/FEATURES.md`](docs/FEATURES.md) |
| Publishing, Semver, release checklist | [`docs/PUBLISHING.md`](docs/PUBLISHING.md) |
| Current work and next step | [`PROGRESS.md`](PROGRESS.md) |
| Open work items | [`BACKLOG.md`](BACKLOG.md) |
