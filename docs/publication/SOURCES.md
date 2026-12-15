# Sources

Everything the article and [FACT_CHECK.md](FACT_CHECK.md) rely on. Checked on 15 December 2026.
All web links below answered with HTTP 200 on that day.

## The reviewed commit

| What | Value |
| --- | --- |
| Repository | https://github.com/ahmad18189/rbench |
| Commit reviewed first | `2c2fcccce328369af58969b1203b11358bf06518`, "Build the remaining Bench commands", 15 Dec 2026 |
| Commit re-checked | `812af396ab5cd4c7df7a623e48ec211884b06b49`, "Readiness work for a standalone CLI preview", 15 Dec 2026 |
| Head of `main` on GitHub when the review ended | the second commit |
| Commit checked for rows 27 and 46 before publication | `ad671b94721ee554252904c637f8fb0e13085380`, "Version 0.1.1", tag `v0.1.1-preview`, 15 Dec 2026 |
| Commits in the repository | 15 when the review ended; 23 at `ad671b9` |
| Published article | https://www.linkedin.com/pulse/what-frappe-were-built-rust-ahmed-abdelrahman-uecne/ |

## Pinned upstream versions (`baseline.json`)

| Project | Version | Commit |
| --- | --- | --- |
| Bench | 5.31.1 | `660bc2898500dc33828056c1228e5a1d538573b1` |
| Frappe | 16.66.0 | `e3c5247fffaa20697c84d6acbda7e3d493c01d21` |
| ERPNext | 16.63.0 | `316a03a7b660b672b40f23c75c920128a924669e` |
| Frappe CRM | 16.9.0 | `77a694a4e0c6820781923654da9b48237ec53b96` |
| HRMS | 16.60.3 | `5853ecbd9564134305cd8ea47323f2c273f4840a` |

## History

| Fact | Source |
| --- | --- |
| The ERP began in 2006 in a family furniture manufacturing business; a company was started in 2008; the code was on Google Code from 2009 and moved to GitHub in 2011 | https://frappe.io/story |
| The company was Web Notes Technologies Pvt Ltd from its start and announced the name Frappe Technologies on 11 March 2015 | https://frappe.io/blog/announcements/welcome-frappe |
| `frappe/frappe` created on GitHub on 8 June 2011 | https://github.com/frappe/frappe (GitHub API, `created_at`) |
| `wnf.py`: commits from September 2011 to December 2013 | Git history of `wnf.py` in https://github.com/frappe/frappe |
| Rename commit "-webnotes +frappe", Rushabh Mehta, 14 February 2014 | https://github.com/frappe/frappe/commit/024ddfcc5b295417eb92b330057b93f79f6c3b64 |
| `frappe/bench` created 9 July 2014; oldest commit "Create LICENSE.md", Rushabh Mehta | https://github.com/frappe/bench/commit/c5791c26b2242d279839764396bc2f883db4acc5 |
| "first commit", Pratik Vyas, 10 July 2014 (second commit, first code) | https://github.com/frappe/bench/commit/a395b1553745c5c1f39d2fd95ea6273b577215f3 |
| Bench today: 2,524 commits; 125 contributors with GitHub accounts, 147 counting commit authors without one | GitHub API for https://github.com/frappe/bench, 15 Dec 2026 |

## Pinned Bench 5.31.1 source

| Fact | File at `660bc289` |
| --- | --- |
| 39 commands registered; `get`/`get-app` and `remove`/`rm`/`remove-app` share a command | `bench/commands/__init__.py`, `bench/commands/make.py:130-132,208-210` |
| `setup` has 24 subcommands | `bench/commands/setup.py:444-467` |
| `bench completions --bash/--zsh` exists and completes site names | `bench/commands/completions.py` |
| Licence declared as GPL-3.0-only; depends on `uv` and `honcho` | `pyproject.toml` |
| uv is on unless `BENCH_DISABLE_UV` is 1, true or yes | `bench/utils/__init__.py:40-46` |
| `update` turns maintenance mode on, runs its stages and turns it off at the end, with nothing to catch a failure in between | `bench/utils/bench.py:442-515` |
| `sudo` is used for supervisor, systemd, nginx and ansible | `bench/utils/bench.py:336-383`, `bench/config/production_setup.py:26,117-120,205` |
| `init` on an existing path logs a message and returns | `bench/commands/make.py:70-72` |

## Pinned Frappe 16.66.0 source

| Fact | File at `e3c5247f` |
| --- | --- |
| `orjson` and `nh3` are runtime dependencies; Ruff is configured for linting and formatting | `pyproject.toml:55,60,196-235` |
| `orjson` used for JSON, `nh3` for cleaning HTML | `frappe/__init__.py:33`, `frappe/utils/response.py:17`, `frappe/utils/html_utils.py:4,34,98` |
| `doctor`: "Get diagnostic info about background workers" | `frappe/commands/scheduler.py:130-139` |

## rbench source (line numbers are those of the first commit)

| Fact | File |
| --- | --- |
| The 42 Bench command names | `crates/rbench/src/dispatch.rs` |
| The 4 refused commands and their reasons | `crates/rbench/src/more.rs:17-36` |
| How a command is run, refused or handed to Frappe | `crates/rbench/src/main.rs` |
| Hand-off: `python -m frappe.utils.bench_helper frappe <arguments>` from the `sites` folder | `crates/rbench/src/main.rs` (`forward_to_framework`) |
| `setup`: 11 subcommands built, 13 refused (5 and 19 at the first commit) | `crates/rbench/src/setup.rs`, `crates/rbench/src/help.rs` |
| Options of `init` and `get-app` that are refused | `crates/rbench/src/ops.rs:637-687` |
| Update journal, resume, rollback; "Databases are not touched" | `crates/rbench/src/update.rs:545-634` |
| `start`, `restart`, `socketio` | `crates/rbench/src/supervise.rs` |
| `self doctor` checks; `self completion` | `crates/rbench/src/admin.rs` |
| `self adopt`; the config lock | `crates/rbench/src/adopt.rs`, `crates/rbench/src/cfglock.rs` |
| Prototype of the core | `crates/frappe-core/src/`, `crates/frappe-py/src/lib.rs`, `python/` |
| Licence declaration | `Cargo.toml`, `LICENSE`, `crates/rbench/templates/README.md` |
| Requirements and their status | `requirements/register.csv` |
| Agent roles and the recorded decision | `.claude/agents/`, `.claude/skills/debate/`, `docs/decisions/0001-http-and-worker-hosting.md` |

## Recorded evidence (read, not changed)

| Run | File | Used for |
| --- | --- | --- |
| Pair B, 16 cases, Frappe-only site | `evidence/pair-b/README.md` | dispatch and site selection |
| `init` and `get-app` against stock Bench | `evidence/pair-b-ops/README.md` | what "the same bench" means |
| Default `init` | `evidence/pair-b-init-default/README.md` | Redis configs, Procfile, crontab |
| 99 help outputs and 38 execution cases | `evidence/pair-b-all/README.md`, `summary.json`, `run/`, `help/` | command comparison |
| Smaller Bench commands, 60 cases | `evidence/pair-b-more/summary.txt`, `evidence/pair-b-more-apps/` | config, app and `setup` commands. The README in that folder still says 47, the count before `812af39` |
| `start` and `restart` | `evidence/pair-b-start/README.md` | process management |
| `setup supervisor` and `setup nginx`, 10 cases | `evidence/pair-b-setup/README.md` | generated files |
| Update trial, 29 checks | `evidence/update-trial/README.md` | journal, resume, rollback |
| Update, failed migration, rollback and restore with ERPNext, CRM and HRMS, 21 checks | `evidence/update-trial-apps/README.md` | what rollback and restore do on a site with the apps |
| Emulated Linux x86-64: 89 tests, `init` 12 of 12, `setup` 10 of 10, smaller commands 60 of 60 | `evidence/x86-64/README.md`, `summary.txt` | the x86-64 sentence |
| Commands added by apps through Click, 21 cases | `evidence/pair-b-click/README.md` | hand-off of app commands |
| Concurrent config writes | `evidence/env-06/README.md` | config locking |
| The eleven `init` and `get-app` options against stock Bench, 46 steps | `evidence/pair-b-options/README.md`, `summary.json` | row 27, after `ad671b9` |
| Frappe, ERPNext, CRM and HRMS together | `evidence/four-apps/README.md` | the opening claim |

`evidence/pair-b/README.md` and `evidence/pair-b-all/README.md` are snapshots from earlier on 15
December. They say `rbench` implements no, or only two, Bench commands, which was true when they
were recorded. They were left as they are; the current count is in `README.md`.

## Tests run during this review

| Command | Where | Result |
| --- | --- | --- |
| `cargo test --workspace` | macOS arm64, Rust 1.100.1, commit `2c2fccc` | 83 passed, 0 failed |
| `cargo test --workspace` | macOS arm64, Rust 1.100.1, commit `812af39` | 89 passed, 0 failed |
| `cargo test --workspace` | macOS arm64, Rust 1.100.1, commit `ad671b9` | 101 passed, 0 failed |

Not run again: the comparison tools under `tools/` and `tools/proto-test`. They need the project's
Docker stack with MariaDB, Redis and stock Bench.

## Other projects

| Project | Facts taken from its repository | Link |
| --- | --- | --- |
| bench-rs | By Faris Ansari (GitHub profile: company @frappe). Created 16 March 2026. "Experimental", "not a drop-in replacement". Benchmark: macOS on Apple Silicon, best of 3, `--help` 504 ms against 2 ms. No licence file detected by GitHub | https://github.com/netchampfaris/bench-rs |
| roomcast | By the dutlabs organisation. Created 27 November 2026. MIT. A Rust replacement for `bench socketio`. "Early preview" | https://github.com/dutlabs/roomcast |
| Karat | By xhijack. Created 12 December 2026. MIT. "Unofficial Rust implementation of Frappe"; milestones M0 to M4 marked done, M5 in progress; "not production-ready" | https://github.com/xhijack/karat |
| Pilot | By Frappe. Created 21 May 2026. Python, AGPL-3.0. "Frappe Server Manager", for Frappe v16 or later | https://github.com/frappe/pilot |
| Bench | The reference | https://github.com/frappe/bench |
| Frappe | The framework | https://github.com/frappe/frappe |
