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

It is an early, unqualified build. Read [Status](#status) before trusting it with real data.

![rbench --help](docs/images/banner.svg)

## Contents

- [Install](#install)
- [Five-minute start](#five-minute-start)
- [Everyday commands](#everyday-commands)
- [What is different from Bench](#what-is-different-from-bench)
- [Make it yours](#make-it-yours)
- [Status](#status)
- [For developers](#for-developers)

The full walkthrough, with a picture for every step, is the [manual](docs/manual.md).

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
these commands. How far that was compared is under [Status](#status).

![rbench self doctor](docs/images/doctor.svg)

## What is different from Bench

| | Bench | rbench |
| --- | --- | --- |
| An update that fails before any site is migrated | stops where it is, site left in maintenance mode | puts the code, packages and config back by itself |
| An update that fails during or after a migration | stops where it is, site left in maintenance mode, no record of how far it got | stays in maintenance mode and keeps a journal, so you can `--resume` or `--rollback` |
| Rolling back a migrated database | not offered | not offered either: `--rollback` returns code and config only, and prints the `restore` command with the backup file this update took for each migrated site. Running that restore is a manual step |
| Uncommitted changes in an app | found after the backup has run | found before anything is changed, with the other checks |
| `sudo` | called by `restart`, `update` and `setup production` | not called by `rbench` itself; the commands that need root are printed for you |
| A command rbench does not run | | refused with the reason, never passed on silently |
| Mistyped site name or option | Python error | a "did you mean" hint, on a terminal |
| Health check | Frappe's `bench doctor` reports on background workers | that command still works (`rbench --site NAME doctor`). `rbench self doctor` is a different check, of the bench itself: tools, config files, database and Redis ports, apps, sites, disk space, permissions |
| Tab completion | `bench completions --bash` or `--zsh` writes a script and offers to add it to your shell profile | `rbench completions` writes the script and touches the profile only with `--yes`; `rbench self completion bash` or `zsh` prints a script for `eval` |

The Bench column for updates and `sudo` comes from reading the pinned Bench 5.31.1 source, not from
a recorded failure of stock Bench. The complete list, with the reason for each difference, is in
[docs/cli-differences.md](docs/cli-differences.md).

Bench 5.31.1 registers 39 top-level commands under 42 names (`get`, and `rm` and `remove`, are
second names for `get-app` and `remove-app`). `rbench` runs 35 of the 39 itself (38 of the 42
names) and refuses the other 4 (`install`, `renew-lets-encrypt`, `download-translations`, `src`)
with the reason. Running a command is not the same as covering all of it: `setup` has 11 of
Bench's 24 subcommands, and some commands were tried on a single case (see [Status](#status)). `rbench --help` lists them all.

## Make it yours

On a terminal, `rbench` shows a small banner and uses Rust orange for headings. Piped output is
always plain text, so scripts are not affected. To change the look, create
`~/.config/rbench/config.toml`:

```toml
[ui]
color = "auto"          # auto, always or never
banner = true           # the mark at the top of --help and --version
accent = "#CE422B"      # any colour as #RRGGBB, for example your company's
tagline = "Rust Bench for Frappe"   # the line under the name, for example "Acme ERP servers"
```

The environment wins over the file: `NO_COLOR=1`, `RBENCH_COLOR=auto|always|never`,
`RBENCH_BANNER=0|1`, and `RBENCH_HINTS=0|1` for the "did you mean" hints. To see what is in effect:

```bash
rbench self theme
```

![rbench self theme](docs/images/theme.svg)

The logo is [docs/images/logo.svg](docs/images/logo.svg): a bench on a Rust-orange square. It is an
original mark for this project and is not the Frappe logo.

## Status

Nothing here is qualified under the specification. Sixteen rows in the register are `implemented`
(CLI, UPD and four of ENV); every other row is `unverified`, and none is `passed`. The baseline the
specification asks for first (G0) is frozen for Linux arm64 only: pins, locks and two matching stock
installs are in [baseline](baseline/README.md), with what is still open for x86-64.

- Rust: 101 unit and integration tests pass on Linux arm64 (`cargo test --workspace`, Rust
  1.100.1). The 89 that existed before the `init` and `get-app` options were added also passed on
  macOS arm64 and emulated Linux x86-64. The x86-64 log is recorded in
  [evidence/x86-64](evidence/x86-64/README.md). They run against a stand-in helper, not against
  Frappe.
- Linux x86-64, emulated in Docker: rbench builds, the 89 tests pass, and the side-by-side runs
  that need no database gave the same result as stock Bench in every case (default `init` 12 of 12,
  `setup supervisor` and `nginx` 10 of 10, the smaller commands 60 of 60). Runs that need a site
  (framework commands, `start`, `update`) have not been repeated there, and it is not a real x86-64
  machine. See [evidence/x86-64](evidence/x86-64/README.md).
- Commands that apps add through Click (CLI-05): 21 of 21 cases the same as stock Bench with
  fixture apps that have a nested command, a duplicate name and a broken import. See
  [evidence/pair-b-click](evidence/pair-b-click/README.md).
- Config writes (ENV-06): every rbench setter takes the lock Frappe's `set-config` takes and
  replaces the file in one step. Two writers and a reader raced for 25 rounds without a lost key or
  an unreadable file. See [evidence/env-06](evidence/env-06/README.md).
- `rbench self adopt` (ENV-02) inspects an existing bench without changing it and lists what would
  block rbench. Covered by a test that compares every file before and after; tried on the four-app
  bench. Not yet tried on a bench that stock Bench has run in production.
- Pair B (Rust CLI on stock Frappe 16.66.0): 16 of 16 cases gave byte-identical stdout, stderr
  and exit status to stock Bench 5.31.1 on a real site with only Frappe installed. See
  [evidence/pair-b](evidence/pair-b/README.md).
- Native `rbench init` and `rbench get-app` (Frappe plus ERPNext): same output and exit status as
  stock Bench, and the two benches matched on what was compared: the folder layout to two levels,
  five generated files byte for byte (`Procfile`, `patches.txt`, `apps.txt`, `apps.json`,
  `common_site_config.json`), each app's git state, and the list of installed Python packages. That
  is not a comparison of every file on disk. An ERPNext site was then created on the bench `rbench`
  built. See [evidence/pair-b-ops](evidence/pair-b-ops/README.md)
  and [docs/cli-differences.md](docs/cli-differences.md).
- Every `init` and `get-app` option of Bench is implemented (`--dev`, `--apps_path`, `--install-app`,
  `--ignore-exist`, `--clone-from`, `--overwrite`, `--soft-link`, `--resolve-deps`, `--init-bench`,
  `--cache-key`, `--compress-artifacts`), and `app-cache` lists what `get-app --cache-key` stores.
  Each was run with stock Bench and with rbench on small made-up apps: where stock Bench finishes,
  output, exit status and the bench on disk were the same, and each tool could use the other's cache
  files. Where stock Bench prompts or breaks, rbench differs on purpose. One run on Linux arm64,
  not repeated on x86-64. See [evidence/pair-b-options](evidence/pair-b-options/README.md).
- Framework and ERPNext commands, handed to Frappe: `--help` matched stock Bench for all 99. That
  shows each command is reachable with the same options, not that it works. 38 cases were then
  executed on an ERPNext site, covering 26 different commands: 32 were identical in stdout, stderr
  and exit status, 2 (`doctor`, `show-pending-jobs`) differed only in a Python memory address, and
  4 (`migrate`, `backup`, `build`, `run-tests`) were compared on exit status alone. Seven of the 38
  are error cases on purpose, where both tools must fail the same way. `migrate` was a no-op and
  `run-tests` only reached "Testing is disabled for the site", so no test ran. Bench's own commands
  were not part of that run. See [evidence/pair-b-all](evidence/pair-b-all/README.md), which is a
  snapshot from before most of Bench's own commands were built.
- The smaller Bench commands (`config`, `set-*-host`, `set-nginx-port`, `set-ssl-*`, `set-url-root`,
  `exclude-app`, `include-app`, `remote-*`, `switch-to-branch`, `validate-dependencies`, `find`,
  `app-cache`, `pip`, `drop`, `new-app`, `remove-app`, `backup-all-sites`, `migrate-env`, and `setup
  procfile`, `config`, `requirements`, `add-domain`, `remove-domain`, `sync-domains`): 60 cases
  run with stock Bench and with rbench on the same bench left the same files and the same
  success or failure, and creating and removing a trial app left the same state. rbench differs on
  purpose in five places where stock crashes or damages the bench. `completions`,
  `disable-production` and `retry-upgrade` work differently from stock by design and were tried
  with rbench only. `switch-to-branch --upgrade` across a major version was not tried. See
  [evidence/pair-b-more](evidence/pair-b-more/README.md).
- `rbench start`, `restart` and `socketio`: the ERPNext site ran under `rbench start` with no stock
  Bench on PATH and gave the same answers as under `bench start` on the probes that were made (ping,
  the login page, an unknown method, the realtime port, one worker online, a clean stop on Ctrl-C).
  This is development process management with Frappe's development web server. `restart` against
  supervisor is covered by a unit test only, and for systemd `rbench` prints the command.
  See [evidence/pair-b-start](evidence/pair-b-start/README.md).
- `rbench update` with a journal, resume and rollback: 29 of 29 checks on a real bench with two
  sites and one small trial app, covering refusal before any change, a normal update, a failure on
  the second site followed by `--resume`, a killed CLI followed by `--resume`, and automatic
  rollback before any migration. One run. These sites had only Frappe and the trial app; the next entry covers a site with ERPNext,
  CRM and HRMS. Rollback
  returns code and config; it does not restore a migrated site's database, and a bench with a
  migrated site stays in maintenance mode until it is resumed or restored by hand. See
  [evidence/update-trial](evidence/update-trial/README.md).
- Update, a failed migration, rollback and restore on a site with ERPNext, CRM and HRMS: 21 of 21
  checks. Rollback returned five apps to their commits and named the backup; restoring it removed
  the committed damage. One run, one site, little data. See
  [evidence/update-trial-apps](evidence/update-trial-apps/README.md).
- Plain `rbench init PATH` works: Redis configs, Redis in the Procfile and the six-hourly backup job
  in the crontab were identical to stock Bench's in a side-by-side run. See
  [evidence/pair-b-init-default](evidence/pair-b-init-default/README.md).
- ERPNext 16.63.0, CRM 16.9.0 and HRMS 16.60.3 installed together with Frappe 16.66.0 on a bench
  built and run only with `rbench`; each app's pages answered over HTTP and each saved and returned
  one simple record. The framework under them is stock Python Frappe; the Rust core is not
  involved. No business flow, app test suite or real browser was run, and nothing here was compared
  with stock Bench. See [evidence/four-apps](evidence/four-apps/README.md).
- `rbench setup supervisor`, `nginx` and `production`: the generated files were identical to stock
  Bench's in ten cases (after three normalisations), and a site ran under supervisor behind nginx
  from them in one hand run as the bench user. `rbench` prints the root commands and does not run
  them; `setup production` was not run end to end on a server. See
  [evidence/pair-b-setup](evidence/pair-b-setup/README.md).
- `--help` for every `rbench` command, and `tools/install` to put `rbench` in `~/.local/bin` the way
  `pip` does for `bench`.
- `rbench self doctor` exists and checks the bench itself: the Python interpreter, git, node, yarn,
  uv, pkg-config and `file` on PATH, JSON syntax of the config files, whether the database and Redis ports
  accept a connection (no login is attempted), apps against `apps.txt`, the default site, disk
  space, write permissions, and running as root. It does not check installed Python packages.
  Frappe's own `doctor`, which reports on background workers, is a different command and still works.
- Tab completion: stock Bench has `bench completions`. `rbench` has the same command and
  `rbench self completion`. Completion was tried in bash; the zsh script was only syntax-checked.
- The SRS profile is Linux x86-64. Only the database-free runs have been repeated there, under
  emulation.

What exists is the start of the first engineering milestone (SRS p.31), CLI side only:

- workspace discovery from any directory inside a bench (CLI-01)
- command ownership: Bench operation or framework/app command, one owner per call (CLI-02)
- handoff to `python -m frappe.utils.bench_helper frappe <argv>` with the absolute workspace
  interpreter, `sites/` as working directory and the argument vector untouched (CLI-03, CLI-06)
- site selection order `--site` (including `all`), `FRAPPE_SITE`, `default_site`, never a guess (CLI-04)
- the shared operation record, with secret option values redacted (SRS p.3)

There is also a prototype of the framework side, built to test decision
[0001](docs/decisions/0001-http-and-worker-hosting.md): a Rust extension module (`frappe._core`)
inside a minimal `frappe` Python package. It proves a re-entrant controller save in one Rust-owned
transaction and 12 related probes against a real MariaDB (13 of 13 recorded as passing in the
decision record, one run, Linux arm64). Rust decides the order of steps and owns the transaction
state; a Python database driver still sends the SQL. It is not a usable framework: it knows one
document operation (insert) and has no metadata, permissions, hooks registry, query layer or HTTP
layer, and no app runs on it.

Not built: 4 Bench commands (`install`, `renew-lets-encrypt`, `download-translations`, `src`),
which `rbench` refuses with the reason and exit status 2; the `setup` subcommands that need root
(`sudoers`, `firewall`, `lets-encrypt`, `systemd` and others) plus `setup env`, `manager` and
`requirements --dev`; and everything in the framework beyond
the prototype above.

## For developers

The rest of this page is for people working on `rbench` itself. The project implements
a software requirements specification (review draft 1.0, 15 December 2026; the document itself is
not published in this repository, the requirement IDs and page numbers refer to it): a Rust Bench CLI plus a Rust
framework core that install and run the unmodified ERPNext, Frappe CRM and HRMS v16 trees on one
site. CPython stays for the applications, JavaScript for the clients, MariaDB for the database.

### Layout

| Path | Purpose |
| --- | --- |
| `baseline.json` | The five pinned upstream commits and declared version ranges (SRS p.2) |
| `requirements/register.csv` | All 156 requirements with owner, gate, SRS page, test case ID and status |
| `crates/bench-protocol` | Operation record and protocol version shared by CLI and core |
| `crates/bench-workspace` | Workspace discovery, `apps.txt`, common config, site selection |
| `crates/rbench` | The CLI binary |
| `crates/frappe-core` | Rust framework core; so far the transaction state machine |
| `crates/frappe-py` | PyO3 extension module `frappe._core` (prototype) |
| `python/` | Prototype `frappe` package and the G1 probe tests |
| `tools/pair-b-*`, `tools/update-trial` | Run stock Bench and `rbench` side by side on one bench |
| `evidence/` | Transcripts and manifests of comparison runs |
| `tools/upstream` | Prints a file from a pinned upstream repository at its baseline commit |
| `.claude/` | Personas (`frappe-expert`, `rust-developer`, `compat-qa`) and skills (`debate`, `requirement`, `upstream-ref`) |
| `tools/install` | Builds `rbench` and puts it in `~/.local/bin` |
| `docs/manual.md`, `docs/images/` | User manual and the terminal pictures it uses (`tools/capture-shots`, `tools/render-shots`) |
| `docs/decisions/` | Recorded outcomes of persona debates on the Python/Rust boundary |
| `docs/publication/` | Fact-check, sources and text of the "What if?" article about this project |

The binary is named `rbench` on purpose. Do not install it as `bench` on a host; alias it only
inside an isolated test environment (SRS p.6).

### Build and test

```bash
cargo test --workspace
```

The dispatch tests in `crates/rbench/tests` need `python3` on PATH. They run against a stand-in
helper, not against Frappe; the comparison against stock Bench is the pair B run above.

```bash
cargo run -p rbench -- self inspect
```

Run that inside an existing bench to see the resolved workspace, apps, sites and selected site.
It writes nothing.

### Docker

The development stack is a Linux image with CPython 3.14, Node 24, Yarn and Rust, next to
MariaDB 11.8 and two Redis instances (cache and queue). Source is mounted at `/workspace`;
`/benches` is a volume for disposable benches.

```bash
docker compose up -d
```

```bash
docker compose exec dev cargo test --workspace
```

```bash
docker compose exec dev tools/proto-test
```

That last command builds the extension into a virtualenv and runs the prototype probes against
the MariaDB container.

```bash
docker compose down
```

Inside `dev`, the database is at `$DB_HOST` with root password `$DB_ROOT_PASSWORD`, and Redis at
`$REDIS_CACHE` and `$REDIS_QUEUE`. The default password is for throwaway local data only.

On Apple Silicon the image is arm64. `compose.amd64.yaml` is an emulated x86-64 container
without a database, and `tools/x86-run` runs the tests and database-free comparisons in it.
Qualification runs need the SRS's x86-64 profile on a real x86-64 host. Docker is also
not yet a supported deployment manager in the SRS (p.7 names Procfile and systemd only).

### Gates

| Gate | Families due |
| --- | --- |
| G0 Baseline | Pin the full dependency lock, two reproducible reference installs, upgrade fixture |
| G1 Bootstrap | ARC, BOT, CLI, ENV |
| G2 Installation | CMD, INS, MIG, PY, HOK, MET, DOC, DBQ |
| G3 Business use | TXN, SEC, API, WEB, JOB, AUX, ERP, CRM, HRM |
| G4 Release | UPD, INT, OPS, NFR, QA |

### Open decisions from the SRS (p.32)

- Approve the MariaDB 11.8 and Linux x86-64 profile and pin patch versions and image digests
  (Rust is pinned to 1.100.1; the Docker tags are release lines only).
- Permitted reuse of Desk assets and static framework resources.
- Bench command coverage for the first release.
- Performance targets on p.28.
- The lower v16 release set used as the upgrade fixture.
- Named reviewers for accounting, HR, CRM, operations and security.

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
