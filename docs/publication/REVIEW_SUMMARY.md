# Review summary

Fact-check of the article "What if Frappe were built in Rust?" and of this repository's
documentation. Done on 15 December 2026 against commit
`2c2fcccce328369af58969b1203b11358bf06518`, then repeated the same day for commit
`812af396ab5cd4c7df7a623e48ec211884b06b49`, which reached `main` while the review was being
written up. The corrections in this folder are merged on top of that second commit.

The article was published on 15 December 2026; see [Published](#published) for what changed on
the way out.

## Result

**Publication recommendation: READY WITH CAVEATS.** The corrected article can be defended line by
line. The caveats are about what has to happen before it goes out; see
[Before publishing](#before-publishing).

| | |
| --- | --- |
| Claims checked | 53 |
| Verified (some with a qualification added) | 21 |
| Corrected | 26 |
| Removed | 5 |
| Author's own statement, not checkable | 1 |
| Tests run in this review | `cargo test --workspace` on macOS arm64, Rust 1.100.1: 83 passed at the first commit, 89 passed at the second, 0 failed |
| Links checked | 11 in the article and sources, all answering |

The table of every claim is [FACT_CHECK.md](FACT_CHECK.md).

## The corrections that mattered most

1. **"34 Bench commands are refused" was wrong.** Four are. The older number came from an evidence
   file recorded before most commands were built.
2. **"38 commands ran and matched" was wrong.** It was 38 cases over 26 commands: 32 identical, 2
   differing in a memory address, 4 compared on exit status only. `run-tests` ran no test.
3. **"Bench has no health check or tab completion" was wrong.** Bench has `bench completions`;
   Frappe has `doctor`. `rbench self doctor` is a different, bench-level check.
4. **"Roll back" needed its limit.** Code and config go back. Databases do not. A bench with a
   migrated site stays in maintenance mode until someone resumes or restores it.
5. **"Same files on disk" was too wide.** The comparison covered a named list of things.
6. **"Same licence as Bench" was not exact.** GPL-3.0-or-later here, GPL-3.0-only there.
7. **Bench's first commit.** The repository's first commit is a licence file by Rushabh Mehta on
   9 July 2014. Pratik Vyas's "first commit" is the first code, one day later.
8. **Bench has 39 commands under 42 names**, not "about 40" or "42". Three names are aliases.

## What the second commit changed

The second commit made four statements of the first pass out of date. They were updated in the
article, the post and the documentation:

1. `setup` has 11 of Bench's 24 subcommands, not 5.
2. "Nothing has run on x86-64" is no longer true. The unit tests and the comparisons that need no
   database were repeated in an emulated x86-64 container. Nothing that needs a site was, and it is
   not a real x86-64 machine.
3. Rollback still does not restore a database, but it now prints the `restore` command with the
   backup file it took. A second trial did this on one small site with ERPNext, CRM and HRMS (21
   recorded checks).
4. 89 unit and integration tests, not 83; 16 requirements marked `implemented`, not 11.

`evidence/pair-b-more/README.md` still says 47 cases; its `summary.txt` has 60. Evidence files are
not edited in this review, so that line was left alone.

## Documentation changed in this review

| File | What changed |
| --- | --- |
| `README.md` | Opening paragraph; the "What is different from Bench" table (update, rollback, sudo, health check and tab completion rows) and the command counts under it; seven Status entries (test count, which the second commit then raised to 89, "cases" not "commands", what the bench comparison covered, the 38 cases, start and restart, the update trial, the four apps, doctor and completion); the prototype paragraph; the Licence section; one new row in the layout table |
| `docs/cli-differences.md` | Introduction now says where each column comes from and gives the command counts; one new row for `update --rollback` after a migration; the last section retitled from "Commands with no counterpart in Bench", with the overlap explained; the `self doctor` row now says exactly what is checked |
| `docs/manual.md` | What the bench comparison covered; the 38 cases; `restart` under supervisor is unit-tested only; update "undone" replaced by what is actually put back; stock Bench's completion mentioned; "everything else is the same" qualified |

Not changed: anything under `evidence/`, `crates/`, `tools/`, `python/`, `requirements/`,
`LICENSE`, `Cargo.toml` or `baseline.json`. No behaviour, test result or licence term was touched.

Two older evidence files, `evidence/pair-b/README.md` and `evidence/pair-b-all/README.md`, say
that `rbench` implements none, or two, of Bench's commands. That was true when they were recorded.
They are left as snapshots, and `README.md` now says so next to the link.

## Files created

All under `docs/publication/`:

- `FACT_CHECK.md`: the claim table
- `ARTICLE.md`: the corrected article, about 1,390 words without the title and headings
- `LINKEDIN_POST.md`: the 189-word post
- `IMAGE_CAPTIONS.md`: captions and the facts each image must carry
- `SOURCES.md`: every source, pin and evidence file
- `REVIEW_SUMMARY.md`: this file

## What could not be verified

- **The author's own history** (started with Frappe in September 2014, learned from the code).
  Only the author can stand behind it. The first wording, "no documentation", was softened to
  "very little documentation for developers", because Frappe did publish some documentation then.
- **The recorded evidence itself.** Every run under `evidence/` was read, not repeated. Each is a
  single run on Linux arm64 with no outside reviewer, and the files say so themselves.
- **The 13 prototype probes.** Recorded as passing in the decision record. Not run again.
- **Stock Bench's behaviour after a failed update.** Taken from reading the pinned source. Nobody
  has recorded a stock failure next to an `rbench` one.
- **Other projects' status.** Karat's milestones and bench-rs's benchmark are quoted as their
  authors' statements.
- **The specification.** It is not in the public repository, so the article now cites the public
  register of 156 requirements instead of a page count.

## Open concerns

### Licence (for review by someone qualified; not a legal conclusion)

1. `Cargo.toml` declares GPL-3.0-or-later. Three files in `crates/rbench/templates/` are unmodified
   copies from Bench, which declares GPL-3.0-only. The copied files cannot be offered under a later
   version by this project, so "or later" can only describe the project's own code. The README now
   says this. A clearer option is a per-file note, or declaring the binary as GPL-3.0-only.
2. `crates/rbench/src/ops.rs` rebuilds Bench's Procfile and Redis configuration text in Rust
   (`bench/config/templates/Procfile`, `bench/config/redis.py`). `crates/rbench/templates/README.md`
   names only the three copied files. If those generators count as derived from Bench, the
   attribution note should mention them too.
3. `python/frappe/` uses Frappe's package name and mirrors a few of its class names. Frappe is MIT
   licensed. Nothing substantial appears copied, but if the prototype grows from Frappe's code it
   will need Frappe's licence notice.

### Technical

1. The source still says "no counterpart in the reference CLI" in a comment at the top of
   `crates/rbench/src/admin.rs`, and "rbench never calls sudo" in the help text in
   `crates/rbench/src/help.rs`. This review did not change source files. The comment is now wrong
   for completion; the help text is accurate for `rbench`'s own code.
2. "Does not call sudo" was checked by searching the source and by one unit test on the printed
   commands. It was not checked by tracing a real production setup.
3. `self doctor` reports "accepts connections" for the database after opening a TCP port. A wrong
   password or a missing database would still show as ok.
4. On Linux x86-64, the target the specification names, only the unit tests and the comparisons
   that need no database have run, under emulation. Nothing that needs a site has run there.
5. No comparison has been repeated on the same platform. One run cannot show that a result is
   stable.

## Before publishing

1. **Publish the article only from the text in [ARTICLE.md](ARTICLE.md).** An earlier draft said
   "34 commands refused" and used an older timeline image.
2. **Check `main` once more on the day of publication.** This project moves fast: one commit
   already changed four statements while this review was being written.
3. **Decide on one sentence.** "When I checked the first draft of this post against the code,
   several numbers in it were wrong." It is true and it makes the point about accountability. If
   the author prefers not to say it, the paragraph works without it.
4. **Confirm the personal paragraph** about September 2014 is exactly how the author wants to tell it.
5. **Take a decision on the licence note** above, or leave the README wording as it now stands.
6. The numbers most likely to move with the next commit: commands refused (4), `setup` subcommands
   (11 of 24), unit tests (89) and the Status list in the README.

## Published

The article went out on LinkedIn on 15 December 2026: https://www.linkedin.com/pulse/what-frappe-were-built-rust-ahmed-abdelrahman-uecne/

- `main` was checked again right before publication, as point 2 above asks. It had moved to
  `ad671b9` (tag `v0.1.1-preview`), where `init` and `get-app` accept the eleven options they
  refused before.
- One clause was therefore removed from the article: "init and get-app refuse eleven of Bench's
  options". The sentence now reads "Running a command is not the same as finishing it: setup has
  11 of Bench's 24 subcommands." [ARTICLE.md](ARTICLE.md) is the published text.
- Nothing was added to the article about the new options. They were compared once, on Linux
  arm64, with small made-up apps; see row 27 of [FACT_CHECK.md](FACT_CHECK.md).
- The unit tests were run once more at `ad671b9` on macOS arm64: 101 passed, 0 failed. The
  article does not quote a test count.
- The share post is the text in [LINKEDIN_POST.md](LINKEDIN_POST.md), unchanged.
- Later the same evening the README was shortened (`ae09f09`) and its Status section moved to
  [docs/status.md](../status.md). The corrections this review made to that section are kept
  there. The short table now in the README was written after this review and was not part of it.
