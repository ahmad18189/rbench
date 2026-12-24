<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/header-dark.svg">
    <img src="docs/images/header-light.svg" alt="rbench: the Bench CLI for Frappe, rebuilt in Rust" width="720">
  </picture>
</p>

`rbench` is a Rust replacement for the [Bench](https://github.com/frappe/bench) command line that
manages [Frappe](https://github.com/frappe/frappe) sites. You type the commands you already know
(`init`, `get-app`, `new-site`, `start`, `update`, `migrate`), and in the cases compared so far they
do the same things to the same bench, with unmodified ERPNext, CRM and HRMS running on the stock
Python Frappe framework. What it changes is on the operations side: an update that keeps a journal
and can be resumed, or have its code and configuration put back (site databases are not rolled
back), a health check of the bench itself, and no `sudo` call in its own code.

It is a preview for test machines. Read [Status](#status) before trusting it with real data.

![rbench --help](docs/images/banner.svg)

[Install](#install) · [Start](#five-minute-start) · [Commands](#everyday-commands) ·
[Differences from Bench](#what-is-different-from-bench) · [Progress](#progress) · [Status](#status) ·
[Manual](docs/manual.md)

## Install

You need Rust, Python 3.14, Node 24 with Yarn, git, Redis, and a MariaDB server, the same things
Bench needs. Then:

```bash
git clone --branch v0.1.1-preview https://github.com/ahmad18189/rbench
cd rbench
tools/install
```

That builds `rbench` and puts it in `~/.local/bin`, where `pip` puts `bench`. It needs no root
access and writes nothing else. The command is called `rbench` on purpose so it can sit next to
`bench`; do not rename it to `bench` on a real server.

This is a preview for test machines. `rbench --version` prints the version; if something breaks or
differs from Bench, [open an issue](https://github.com/ahmad18189/rbench/issues/new/choose) with
that version and the command's output.
## Five-minute start

Create a bench in your home folder and go into it:

```bash
rbench init ~/frappe-bench --frappe-branch version-16
```

```bash
cd ~/frappe-bench
```

Add ERPNext, create a site with it, and run:

```bash
rbench get-app --branch version-16 https://github.com/frappe/erpnext
```

```bash
rbench new-site mysite.localhost --install-app erpnext
```

```bash
rbench start
```

Open `http://mysite.localhost:8000`. Press Ctrl-C in that terminal to stop.

![rbench start](docs/images/start.svg)
## Everyday commands

Run these from inside the bench folder. `rbench COMMAND --help` shows the options of any of them.

| You want to | Command |
| --- | --- |
| Create a bench | `rbench init PATH` |
| Add an app to the bench | `rbench get-app URL` |
| Create a site | `rbench new-site NAME` |
| Install an app on a site | `rbench --site NAME install-app APP` |
| Run everything | `rbench start` |
| Restart after a change | `rbench restart` (or `--web` for the web process only) |
| See what an update would do | `rbench update --dry-run` |
| Update | `rbench update` |
| Continue or undo a failed update | `rbench update --resume`, `rbench update --rollback` |
| Migrate, back up, open a console | `rbench --site NAME migrate`, `backup`, `console` |
| Check the bench's health | `rbench self doctor` |
| Prepare production | `rbench setup production USER` |
| Turn on tab completion | `eval "$(rbench self completion bash)"` (or `zsh`) |

Any command that belongs to Frappe or to an app (`migrate`, `backup`, `console`, `execute` and the
rest: 99 on a bench with Frappe and ERPNext) is handed to Frappe the way Bench hands it over: the
same Python module, the same arguments, the same working folder. `rbench` does not reimplement
these commands.

![rbench self doctor](docs/images/doctor.svg)
## What is different from Bench

| | Bench | rbench |
| --- | --- | --- |
| An update fails before any site is migrated | stops, site left in maintenance mode | puts code, packages and config back by itself |
| An update fails during or after a migration | stops, no record of how far it got | keeps a journal: `--resume` or `--rollback` |
| Rolling back a migrated database | not offered | not automatic: rollback prints the `restore` command with the backup this update took |
| Uncommitted changes in an app | found after the backup has run | found before anything is changed |
| `sudo` | called by `restart`, `update`, `setup production` | never called; the root commands are printed for you |
| A command that is not supported | | refused with the reason, never passed on silently |
| Mistyped site or option | Python error | a "did you mean" hint |
| Health of the bench itself | | `rbench self doctor` |
| Two programs changing the config at once | a reader can see half a file (seen 2 times in 2,231 reads) | locked and replaced in one step; never seen half written |
| `init` on a folder that already has a bench | prints an error, exits 0 | the same error, exits 1, so scripts see the failure |

The Bench column comes from reading the Bench 5.31.1 source. Every difference, with its reason, is
in [docs/cli-differences.md](docs/cli-differences.md). Colours, banner and tagline can be changed:
see [Change how it looks](docs/manual.md#change-how-it-looks) in the manual.

## Progress

Updated 2026-12-24, at the end of BOT-03 batch 1c (templates, server scripts, expressions, sign-in
links: the second part of the rest of `frappe.utils`), after batches 5c and 1b.

```text
Milestones to v1   ████████░░░░░░░░░░░░   40%   4 of 10 done (M1, M3, M4, M5)
G1 gate            ██████████████████░░   91%   21 of 23 requirements passed
BOT-03 imports     ███████████████░░░░░   75%   608 of 805 framework names
BOT-03 routes      ███████░░░░░░░░░░░░░   36%   24 of 65 routes the apps call
```

```mermaid
flowchart LR
    M0["M0 Baseline<br/>arm64 only"]:::part --> M1["M1 CLI complete"]:::done --> M2["M2 CLI preview"]:::part
    M3["M3 Size known"]:::done --> M4["M4 Empty site"]:::done --> M5["M5 One DocType"]:::done
    M5 --> M6["M6 ERPNext installs<br/>BOT-03 under way"]:::now --> M7["M7 Three apps"]:::todo
    M7 --> M8["M8 Business use"]:::todo --> M9["M9 First release"]:::todo
    classDef done fill:#2da44e,stroke:#1a7f37,color:#fff
    classDef now fill:#d4a72c,stroke:#9a6700,color:#000
    classDef part fill:#8fd19e,stroke:#2da44e,color:#000
    classDef todo fill:#eaeef2,stroke:#8c959f,color:#57606a
```

Green is done, light green partly done, amber in progress, grey not started. The bars count
names and requirements, not effort: the remaining BOT-03 areas (the rest of core, desk, the
routes, DuckDB) sit on top of what is built so far.

## Status

**A preview for test machines. Do not put it near production.** The results below are single
runs on Linux arm64 in Docker. The ones marked passed were compared with stock Bench, recorded
with every input and output, and signed off by the project owner; nobody outside the project has
reviewed them yet.

**The G1 gate** (the first of the SRS's release gates) is not closed. 21 of its 23 requirements
have passed:

| | Requirements |
| --- | --- |
| Passed | CLI-01 to CLI-06 (the command line), ENV-01 to ENV-06 (benches, apps, packages, assets, config), BOT-01, BOT-02, BOT-04, BOT-06 (creating a site, in RFrappe), ARC-01 to ARC-05 (core ownership, package identity, process model, re-entry, failure mapping) |
| Recorded, not yet signed off | BOT-05 (site context; patch execution not covered) |
| Needs the new framework's runtime | BOT-03, ARC-06 |

Each result, with its run record, is in [requirements/g1-results.md](requirements/g1-results.md)
and [evidence/qa](evidence/qa/README.md).

| Area | Result so far |
| --- | --- |
| Bench's own commands | 35 of 39 run; `install`, `renew-lets-encrypt`, `download-translations` and `src` are refused with a reason. `setup` has 11 of 24 subcommands; the other 13 are refused: 10 need root, and `env`, `socketio` and `manager` are not built yet |
| Framework and app commands | handed to Frappe unchanged; help matched stock Bench for all 99. Of 38 cases run on an ERPNext site, 32 were identical, 2 differed only in a memory address, and 4 were compared on exit status alone |
| `init` and `get-app` | every Bench option is accepted. The bench matched stock Bench on what was compared (layout, permissions, five generated files, git state, Python packages, and each tool opening the other's bench), not on every file. Of 46 steps run with the eleven extra options, 31 were the same and 15 differ on purpose, where stock Bench prompts or breaks |
| `start`, `restart` | an ERPNext site ran and answered the same probes as under `bench start` |
| `update` | journal, resume and rollback: 29 of 29 checks on two sites; 21 of 21 on a site with ERPNext, CRM and HRMS, including restore after a failed migration |
| ERPNext, CRM and HRMS together | installed and started with `rbench` only; one record saved per app. No business flows tested |
| Linux x86-64 | emulated, and only the runs that need no database |
| Production setup | generated files match stock Bench; not run end to end on a server |
| Tests | 103 unit and integration tests pass |

The full account, with the evidence for each line, is in [docs/status.md](docs/status.md). The
pinned versions (Bench 5.31.1, Frappe 16.66.0, ERPNext 16.63.0, CRM 16.9.0, HRMS 16.60.3) and two
matching stock installs are recorded in [baseline](baseline/README.md).

Found a problem? [Open an issue](https://github.com/ahmad18189/rbench/issues/new/choose).

## For developers

```bash
cargo test --workspace
```

Layout, Docker setup, the requirement gates and open decisions are in
[docs/development.md](docs/development.md). The Rust framework that runs under it is a separate
project, [RFrappe](https://github.com/ahmad18189/rfrappe) (beta); [docs/status.md](docs/status.md) says where both stand.

## Licence

`rbench`'s own code is declared GPL-3.0-or-later; see [LICENSE](LICENSE) and `Cargo.toml`. Bench
5.31.1 declares GPL-3.0-only in its `pyproject.toml`, so the two declarations are close but not the
same. `rbench` embeds three template files copied unmodified from Bench
([crates/rbench/templates/README.md](crates/rbench/templates/README.md)). Those files stay under
Bench's licence, so a binary that includes them has to be distributed under version 3 of the GPL.
Whether "or later" can apply to the combined binary is an open question for review, noted in
[docs/publication/REVIEW_SUMMARY.md](docs/publication/REVIEW_SUMMARY.md).

Frappe, ERPNext, CRM and HRMS are separate projects with their own licences. `rbench` runs them and
does not include them.
