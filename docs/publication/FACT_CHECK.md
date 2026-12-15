# Fact check: "What if Frappe were built in Rust?"

Reviewed on 15 December 2026 against `rbench` commit
`2c2fcccce328369af58969b1203b11358bf06518` ("Build the remaining Bench commands"), which was the
head of `main` on GitHub at the time. Upstream pins are the ones in `baseline.json`: Bench 5.31.1
at `660bc289`, Frappe 16.66.0 at `e3c5247f`.

Later the same day a new commit reached `main`: `812af396ab5cd4c7df7a623e48ec211884b06b49`
("Readiness work for a standalone CLI preview"). The review was repeated for what it changed: six
more `setup` subcommands, `rbench self adopt`, a `file` check in `self doctor`, a rollback that
names the backup file, an emulated x86-64 run, and a second update trial on a site with ERPNext,
CRM and HRMS. Rows 20, 21, 23, 25, 27, 36 and 46 carry the newer facts. One status changed: row 25
went from Verified to Corrected. Line numbers given for files under `crates/` are those of the
first commit.

In the evening, before the article went out, `main` moved to
`ad671b94721ee554252904c637f8fb0e13085380` ("Version 0.1.1", tag `v0.1.1-preview`). That work makes
`rbench` accept the eleven `init` and `get-app` options it refused before, and freezes part of the
baseline for Linux arm64. Only what touches the article was checked at that commit: rows 27 and 46
carry the newer facts, and the clause about the eleven options was taken out of the article. No
other row was checked again there. A later commit that evening (`ae09f09`) shortened the README and
moved its Status section to `docs/status.md`; the rows in section 7 describe the README as it was
at the reviewed commits. The article was published on LinkedIn on 15 December 2026:
https://www.linkedin.com/pulse/what-frappe-were-built-rust-ahmed-abdelrahman-uecne/

"Original claim" is the text of the first article draft or of the README at that commit. Status is
one of:

- **Verified**: supported by the evidence; where it says "qualified", "explained" or "attributed", the article adds that qualification.
- **Corrected**: partly right; the wording changed.
- **Removed**: not supported, or not checkable from public sources; taken out.
- **Author's statement**: the author's own experience; it cannot be checked from outside.

Paths are in this repository unless they start with a repository name. Evidence files were read,
not changed.

## Totals

| | Count |
| --- | --- |
| Claims checked | 53 |
| Verified (some with a qualification added) | 21 |
| Corrected | 26 |
| Removed | 5 |
| Author's statement, not checkable | 1 |

## 1. History

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | In 2006 Rushabh Mehta started writing an ERP for the family furniture business | Verified | Frappe's own company history, in Rushabh Mehta's words: he joined the family furniture manufacturing business in 2006 and began the ERP there | https://frappe.io/story | Unchanged | Low |
| 2 | In 2008 that became a company called Web Notes Technologies | Verified | The story page says he started his own company in 2008 and does not name it; the 2015 announcement says the company had been Web Notes Technologies Pvt Ltd since inception | https://frappe.io/story, https://frappe.io/blog/announcements/welcome-frappe | Unchanged | Low |
| 3 | In 2011 the code moved to GitHub | Verified | `frappe/frappe` was created on 8 June 2011; its first commit says the framework was sourced from Google Code | GitHub API, `frappe/frappe` | "moved from Google Code to GitHub" | Low |
| 4 | Its command line was a single script named wnf.py | Corrected | `wnf.py` has commits from September 2011 to December 2013. Nothing shows it was the only command-line tool | GitHub history of `wnf.py` in `frappe/frappe` | "a script called wnf.py served as the developer command line" | Medium: a maintainer from that period can contradict "single" |
| 5 | On 14 February 2014, one commit renamed the framework | Corrected | Commit `024ddfcc`, Rushabh Mehta, 14 Feb 2014, titled "-webnotes +frappe", 300 files. The rename may span more than this commit | https://github.com/frappe/frappe/commit/024ddfcc5b295417eb92b330057b93f79f6c3b64 | "a commit titled '-webnotes +frappe' renamed the framework" | Low |
| 6 | In July 2014 Pratik Vyas pushed the first commit of bench | Corrected | The repository was created on 9 July 2014. Its oldest commit is "Create LICENSE.md" by Rushabh Mehta that day. Pratik Vyas's commit titled "first commit" is the second commit and the first code, on 10 July | https://github.com/frappe/bench/commit/a395b1553745c5c1f39d2fd95ea6273b577215f3 (it has one parent, `c5791c26`) | "On 9 July 2014 the Bench repository was created, and the next day Pratik Vyas pushed its first code" | Medium: easy to check, and it concerns who did what |
| 7 | The company became Frappe Technologies in March 2015 | Verified, tightened | Announcement dated 11 March 2015 | https://frappe.io/blog/announcements/welcome-frappe | "announced its new name, Frappe Technologies, on 11 March 2015" | Low |
| 8 | About 150 contributors later | Corrected | GitHub lists 125 contributors with accounts and 147 when commit authors without accounts are included (some people may be counted twice). The repository has 2,524 commits | GitHub API, `frappe/bench`, 15 Dec 2026 | "more than 2,500 commits later" | Medium: a round number nobody can reproduce |
| 9 | Every Frappe developer still starts the day by typing bench | Removed | An absolute nobody can show; Pilot now exists as another way to manage benches | https://github.com/frappe/pilot | "most of us still start the day by typing the same word" | Low |
| 10 | (New) I started with Frappe in September 2014; there was no documentation; I learned by debugging the code | Author's statement | Not checkable from outside. Frappe did publish some documentation in 2014, so "no documentation" was softened | none | "There was very little documentation for developers then, so I learned the framework by reading and debugging the code itself" | Medium if left as "no documentation": people who wrote the early docs could object |

## 2. Bench and what Frappe already uses

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 11 | 99 commands live inside Frappe and ERPNext | Verified | The framework helper reported 99 commands on a bench with Frappe 16.66.0 and ERPNext 16.63.0 | `evidence/pair-b-all/summary.json` (`framework_commands`: 99) | "On my test bench with Frappe and ERPNext, 99 commands ... belong to the framework and the apps" | Low |
| 12 | Only about 40 commands are bench's own | Corrected | Bench 5.31.1 registers 39 command objects under 42 names: `get` is a second name for `get-app`; `rm` and `remove` for `remove-app` | `bench:bench/commands/__init__.py` (39 `add_command` calls), `bench:bench/commands/make.py:130-132,208-210`, `crates/rbench/src/dispatch.rs` | "39 commands" | Medium |
| 13 | You can replace bench without touching one line of Frappe | Verified in scope | The apps and framework in every recorded run are unmodified checkouts of the pinned commits | `evidence/four-apps/README.md`, `evidence/pair-b/README.md`, `CLAUDE.md` rules | Unchanged in meaning | Low |
| 14 | Bench installs packages with uv | Verified, qualified | uv is a runtime dependency of Bench 5.31.1 and is used unless `BENCH_DISABLE_UV` is set to 1, true or yes | `bench:pyproject.toml`, `bench:bench/utils/__init__.py:40-46` | "installs Python packages with uv by default" | Low |
| 15 | Frappe checks its code with Ruff, reads JSON with orjson and cleans HTML with nh3; all four are written in Rust | Verified, qualified | orjson and nh3 are runtime dependencies of Frappe 16.66.0 and are imported in `frappe/__init__.py`, `frappe/utils/response.py`, `frappe/utils/html_utils.py`. Ruff is configured in `[tool.ruff]`: a development tool, not something a running site uses | `frappe:pyproject.toml:55,60,196-235` | "Frappe reads JSON with orjson and cleans HTML with nh3, and its developers lint the code with Ruff" | Low |

## 3. What rbench does

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 16 | init and get-app produced the same files on disk as stock bench | Corrected | The comparison covered: output and exit status (after two normalisations), folder layout to depth 2, five generated files byte for byte, each app's git state, and the installed Python package list. Not every file | `evidence/pair-b-ops/README.md` | "matched stock Bench on what I compared: folder layout, five generated files, each app's git state and the installed Python packages" | High: "same files on disk" is a claim about every file |
| 17 | The help text of all 99 commands matched | Verified, explained | 99 of 99 `--help` outputs identical in stdout, stderr and exit status | `evidence/pair-b-all/summary.json`, `evidence/pair-b-all/README.md` | Added: "That shows the commands are reachable with the same options. It does not show that they work." | Medium without the explanation |
| 18 | 38 commands run on a real ERPNext site matched too, apart from a memory address in two outputs | Corrected | 38 execution cases covering 26 different commands. 32 identical in stdout, stderr and exit status. 2 (`doctor`, `show-pending-jobs`) differ only in a Python memory address. 4 (`migrate`, `backup`, `build`, `run-tests`) compared on exit status alone. 7 of the 38 expect a failure. `migrate` was a no-op. `run-tests` printed "Testing is disabled for the site" and ran no test | `evidence/pair-b-all/summary.json`, `evidence/pair-b-all/run/run-tests-one-module.txt` | "I then executed 38 cases ... 32 gave identical output and exit status, 2 differed only in a Python memory address, and 4 were compared on exit status alone. Some cases are errors on purpose" | High: "38 commands" overstates coverage by about half, and four were not compared on output |
| 19 | start and restart work with no Python process manager | Corrected (README); dropped from the article | `rbench start` runs the Procfile itself instead of honcho; tested once with Frappe's development server. `restart` against supervisor has a unit test only; for systemd the command is printed | `crates/rbench/src/supervise.rs`, `evidence/pair-b-start/README.md` | README now says this is development process management and lists what was probed | Medium |
| 20 | If an update fails, it can resume or roll back | Corrected | Before any migration: code, packages and config go back automatically. After a migration: maintenance mode stays on; `--resume` continues; `--rollback` returns code and config only and leaves every database as it is. The operator restores from the backup by hand. Since `812af39`, rollback prints the `restore` command with the backup file this update took for each migrated site, and a second trial on one small site with ERPNext, CRM and HRMS recorded 21 of 21 checks, including that restore | `crates/rbench/src/update.rs:545-634` (`rollback`), `evidence/update-trial/README.md`, `evidence/update-trial-apps/README.md` | "Rollback puts back the code and the configuration. It does not undo a database migration ..." | High: an operator could believe data is restored |
| 21 | Never calls sudo | Corrected | No call to `sudo` in the Rust source; the string appears only in printed messages. rbench does start other programs (git, uv, node, yarn, the Frappe helper, Procfile lines), which are outside this statement | search of `crates/` at both commits; unit test `root_commands_never_contain_sudo` in `crates/rbench/src/setup.rs` | "rbench's own code does not call sudo; it prints the commands that need root" | Medium: an absolute about subprocesses nobody tested |
| 22 | Adds two things bench doesn't have: a health check and tab completion | Removed | Stock Bench 5.31.1 has `bench completions --bash/--zsh` (and completes site names). Frappe has `doctor` for background workers | `bench:bench/commands/completions.py`, `frappe:frappe/commands/scheduler.py:130-139` | "Bench already has tab completion, and Frappe has a doctor command for background workers. rbench adds a health check of the bench itself ..." | High: a Bench maintainer disproves it in one command |
| 23 | What `rbench self doctor` checks (README, cli-differences) | Corrected | Interpreter runs; git, node, yarn, uv, pkg-config (and, since `812af39`, `file`) on PATH; JSON syntax of configs; TCP connection to the database port and the two Redis ports (no login); apps against apps.txt; default site; disk space; write permissions; root user. No check of installed Python packages | `crates/rbench/src/admin.rs:112-330` | "database and Redis ports", not "database connectivity" | Medium |
| 24 | ERPNext, CRM and HRMS v16 installed together on a bench built and run only with rbench | Verified, qualified | Frappe 16.66.0, ERPNext 16.63.0, CRM 16.9.0, HRMS 16.60.3. Install, asset build, login, three page loads, one record created and read back per app. Stock Python Frappe underneath. No comparison with stock Bench | `evidence/four-apps/README.md`, `baseline.json` | Opening paragraph plus "The apps were only smoke-tested ..." | High if read as "ERPNext runs on Rust" |
| 25 | Each comparison ran once, on ARM machines only, and nobody outside has reviewed it | Corrected | True at the first commit: every evidence README said one run, Linux arm64, no reviewer. `812af39` adds one emulated Linux x86-64 run on an arm64 host, covering the unit tests and the comparisons that need no database | `evidence/*/README.md`, `evidence/x86-64/README.md` | "ran once, almost all on ARM Linux in a container. On x86-64 only the runs that need no database were repeated, under emulation" | Medium: "nothing has run on x86-64" is no longer true |
| 26 | 34 bench commands are still refused | Corrected | 4 are refused: `install`, `renew-lets-encrypt`, `download-translations`, `src`. The "40 refused" in `evidence/pair-b-all` is a snapshot from earlier the same day, before most of Bench's own commands were built | `crates/rbench/src/more.rs:17-36`, `crates/rbench/src/main.rs` | "it runs 35 and refuses the other 4" | High: wrong by a factor of eight, in the project's disfavour |
| 27 | (New) rbench covers Bench's commands | Corrected | Partial: `setup` has 11 of 24 subcommands since `812af39` (5 at the first commit). `init` and `get-app` refused 11 options up to tag `v0.1.0-preview`. From `v0.1.1-preview` (`ad671b9`) the help of both commands lists all eleven, and `app-cache` lists what `get-app --cache-key` stores. The project records one side-by-side run of those options on Linux arm64 with small made-up apps: 46 steps, 31 the same as stock Bench, 15 different on purpose. That run was read, not repeated | `docs/cli-differences.md`, `crates/rbench/src/setup.rs:20-40`, `crates/rbench/src/help.rs`, `evidence/pair-b-options/README.md`, `evidence/pair-b-options/summary.json` | "Running a command is not the same as finishing it: setup has 11 of Bench's 24 subcommands." The clause "init and get-app refuse eleven of Bench's options" was removed before publication | High if complete compatibility is implied |
| 28 | Update trial: 29 checks | Verified | Two sites, one small app, failure on site two, resume, kill during the build, resume, automatic rollback before migration; 29 passed, 0 failed, one run | `evidence/update-trial/README.md` | "It was not an ERPNext production upgrade" added | Medium without the scope |
| 29 | Stock `bench update` leaves maintenance mode on after a failure (README table) | Verified from source only | `update()` sets maintenance mode, runs its stages and clears it at the end with no error handling around them | `bench:bench/utils/bench.py:442-515` | README now says the Bench column comes from reading the source, not a recorded failure | Medium |
| 30 | `bench init` on an existing folder prints an error but reports success | Verified | The command logs the message and returns, so the exit status is 0 | `bench:bench/commands/make.py:70-72`, `evidence/pair-b-ops/README.md` | "printing an error and still exiting with success" | Low |

## 4. Other projects

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 31 | Faris Ansari from the Frappe team published bench-rs in March | Verified | Repository created 16 March 2026 by `netchampfaris`; GitHub profile lists the company as @frappe. README calls it experimental and not a drop-in replacement | https://github.com/netchampfaris/bench-rs | "Faris Ansari, who works at Frappe" | Low |
| 32 | bench --help went from about half a second to 2 milliseconds | Verified, attributed | His README: macOS on Apple Silicon, best of three, `--help` 504 ms against 2 ms | https://github.com/netchampfaris/bench-rs (README, performance table) | "By his own benchmark ... That is his number, not mine, and a faster command line does not make ERPNext itself faster" | High if read as an rbench result. rbench has no benchmark |
| 33 | roomcast replaces the Node realtime server with Rust | Verified | Created 27 November 2026 by the `dutlabs` organisation, MIT; its README calls it an early preview | https://github.com/dutlabs/roomcast | Unchanged | Low |
| 34 | Karat is trying the whole Frappe server in Rust | Verified, extended | Created 12 December 2026, MIT; "unofficial Rust implementation"; its README lists milestones M0 to M4 as done and says it is not production-ready. Those are its own statements; not tested here | https://github.com/xhijack/karat | "by its own status page it is further along than my prototype" | Low |
| 35 | Pilot, Frappe's new server manager for v16 | Verified | `frappe/pilot`, "Frappe Server Manager", created 21 May 2026, Python, AGPL-3.0, needs Frappe v16 or later. It is not a Rust project | https://github.com/frappe/pilot | Unchanged | Low |

## 5. The framework side

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 36 | I prepared a 33-page requirements document | Corrected | The document is not in the public repository, so the page count cannot be checked. The register with 156 requirements is public | `requirements/register.csv` (156 rows; 16 `implemented`, 140 `unverified`, 0 `passed` at `812af39`) | "a specification with 156 requirements" | Low |
| 37 | Pairs A to D | Verified | Pair B is the name used in the evidence; the README describes the CLI and core split | `README.md`, `evidence/pair-b/README.md` | Unchanged | Low |
| 38 | Pair D "with the originals removed" | Removed | Not stated anywhere in the public repository | none | "Rust Bench + Rust core." | Low |
| 39 | A Rust module inside Python that can insert one document in one transaction. No permissions, no hooks, no web layer | Corrected | PyO3 module `frappe._core`. Rust orders the steps and holds the transaction state (commit, rollback, savepoint); a Python driver (PyMySQL) sends the SQL. Controller hooks are called and may re-enter, so "no hooks" was wrong; there is no hooks registry. 13 of 13 probes recorded as passing, one run; not re-run in this review | `crates/frappe-py/src/lib.rs`, `crates/frappe-core/src/txn.rs`, `docs/decisions/0001-http-and-worker-hosting.md` (Prototype results), `python/tests/` | "Rust keeps the order of steps and the transaction state while Python controller hooks run, and a Python driver still sends the SQL. It has no metadata, permissions or web layer, and no app runs on it" | High if read as "a Rust Frappe core exists" |
| 40 | The Rust CLI and the Rust core are one achievement | Corrected | The four-apps run used stock Python Frappe; the prototype runs no app | `evidence/four-apps/README.md` | Stated in the second paragraph and again in the prototype section | High |

## 6. AI, licence, format

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 41 | Three agent roles that argue, and the decision gets written down | Verified | Three agent definitions and a `debate` skill; one decision recorded | `.claude/agents/`, `.claude/skills/debate/`, `docs/decisions/0001-http-and-worker-hosting.md` | "When they disagree, the decision is written down" | Low |
| 42 | An experiment that once needed a team now mostly needs curiosity | Removed | Suggests AI replaces engineers; the first draft's own errors show the opposite | this file | "The agents write fast. The engineer still decides what is true and puts a name on it." | Medium: reputational |
| 43 | rbench is under GPL-3, the same licence as bench | Corrected | rbench declares GPL-3.0-or-later; Bench 5.31.1 declares GPL-3.0-only | `Cargo.toml`, `LICENSE`, `bench:pyproject.toml` | "My code is GPL-3.0-or-later; Bench itself is GPL-3.0-only" | Medium |
| 44 | Eight hashtags | Corrected | Editorial limit of five | brief | `#Frappe #ERPNext #Rust #OpenSource #WhatIf` | Low |
| 45 | Title "What if Frappe was built in Rust?" | Corrected | Grammar | brief | "What if Frappe were built in Rust?" | Low |

## 7. README and documentation at the reviewed commit

| # | Original claim | Status | Supporting evidence | Source | Corrected wording | Risk if published incorrectly |
| --- | --- | --- | --- | --- | --- | --- |
| 46 | 74 unit and integration tests pass on macOS arm64 | Corrected | `cargo test --workspace`, Rust 1.100.1, macOS arm64: 83 passed, 0 failed at the first commit; 89 passed, 0 failed (4 + 10 + 5 + 62 + 8) at `812af39`; 101 passed, 0 failed (4 + 10 + 5 + 74 + 8) at `ad671b9`. The project records the 89 on emulated Linux x86-64, not the 101 | run during this review; `evidence/x86-64/tests.txt` | "101 unit and integration tests pass on Linux arm64", with the 89 named for macOS arm64 and emulated x86-64 (in `docs/status.md` since `ae09f09`) | Low |
| 47 | Pair B: 16 of 16 commands byte-identical | Corrected | 16 cases, not 16 commands; the site had only Frappe installed | `evidence/pair-b/README.md` | "16 of 16 cases" | Low |
| 48 | Every Bench command has an answer: 38 are built, 4 refused | Corrected | 42 names, 39 commands; 35 run, 4 refused | see row 12 | "runs 35 of the 39 itself (38 of the 42 names)" | Medium |
| 49 | `rbench self doctor` and tab completion have no counterpart in Bench | Removed | See row 22 | see row 22 | Two new rows in the README table; section retitled in `docs/cli-differences.md` | High |
| 50 | The bench they build is identical on disk | Corrected | See row 16 | see row 16 | Lists what was compared | High |
| 51 | GPL-3.0-or-later, the same licence as Bench | Corrected | See row 43 | see row 43 | Both declarations named; open question noted | Medium |
| 52 | "Each entry is observable in `evidence/`" (cli-differences) and "Everything else in the bench is the same as stock Bench writes it" (manual) | Corrected | Not every entry has its own recorded run; not every file was compared | `docs/cli-differences.md`, `docs/manual.md` | Both qualified | Medium |
| 53 | 12 related probes against a real MariaDB (prototype) | Verified as recorded | 13 probes in total, recorded as 13 of 13 passing, one run, Linux arm64. Not re-run in this review: it needs the Docker stack | `docs/decisions/0001-http-and-worker-hosting.md`, `python/tests/test_g1_probes.py` (11), `python/tests/test_worker_replacement.py` (2) | README now says "recorded" and that a Python driver sends the SQL | Low |

## Not verifiable from here

- The author's start date with Frappe and how they learned it (row 10).
- Whether the commit of 14 February 2014 was the only rename commit (row 5); the article does not
  claim it.
- Karat's and roomcast's own status claims (rows 33 and 34): quoted as theirs, not tested.
- Stock Bench's behaviour after a failed update (row 29): read from source, not reproduced.
- Every result in `evidence/`: read as recorded. Only the Rust unit and integration tests were run
  again in this review, at all three commits.
- The `init` and `get-app` options run (`evidence/pair-b-options/`): one run on Linux arm64 with
  small made-up apps, not repeated on x86-64 and not repeated here.
- The x86-64 results (`evidence/x86-64/`): an emulated container without a database, one run.
  Not a real x86-64 machine.
