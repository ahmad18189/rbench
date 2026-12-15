<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/header-dark.svg">
    <img src="docs/images/header-light.svg" alt="rbench: the Bench CLI for Frappe, rebuilt in Rust" width="720">
  </picture>
</p>

`rbench` is a Rust replacement for the [Bench](https://github.com/frappe/bench) command line that
manages [Frappe](https://github.com/frappe/frappe) sites. You type the commands you already know
(`init`, `get-app`, `new-site`, `start`, `update`, `migrate`) and they do the same things to the same
bench, with unmodified ERPNext, CRM and HRMS. What it adds is on the operations side: an update that
can be resumed or undone, a health check, tab completion, and no `sudo`.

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
Bench needs. Then, from this folder:

```bash
tools/install
```

That builds `rbench` and puts it in `~/.local/bin`, where `pip` puts `bench`. It needs no root
access and writes nothing else. The command is called `rbench` on purpose so it can sit next to
`bench`; do not rename it to `bench` on a real server.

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

Any command that belongs to Frappe or to an app (`migrate`, `backup`, `console`, `execute` and about
a hundred more) is handed to Frappe exactly as Bench hands it over, so it behaves the same.

![rbench self doctor](docs/images/doctor.svg)

## What is different from Bench

| | Bench | rbench |
| --- | --- | --- |
| A failed update | stops where it is, site left in maintenance mode | undoes itself, or keeps a journal so you can `--resume` or `--rollback` |
| Problems that block an update | found after the backup has started | found before anything is changed |
| `sudo` | called by `restart`, `update` and `setup production` | never called; the commands that need root are printed for you |
| A command rbench does not run | | refused with the reason, never passed on silently |
| Mistyped site name or option | Python error | a "did you mean" hint |
| Health check, tab completion | | `rbench self doctor`, `rbench self completion` |

The complete list, with the reason for each difference, is in
[docs/cli-differences.md](docs/cli-differences.md). Every Bench command has an answer in `rbench`: 38
are built, and 4 (`install`, `renew-lets-encrypt`, `download-translations`, `src`) are refused with
the reason. `rbench --help` lists them all.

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

Nothing here is qualified under the specification. Eleven rows in the register are `implemented`
(CLI and UPD); every other row is `unverified`, and none is `passed`.

- Rust: 95 unit and integration tests pass on Linux arm64 (the dev container).
- Pair B (Rust CLI on stock Frappe 16.66.0): 16 of 16 commands gave byte-identical stdout, stderr
  and exit status to stock Bench 5.31.1 on a real site. See [evidence/pair-b](evidence/pair-b/README.md).
- Native `rbench init` and `rbench get-app`: the bench they build (Frappe plus ERPNext) is identical
  on disk to the one stock Bench builds, and an ERPNext site was created on it. See
  [evidence/pair-b-ops](evidence/pair-b-ops/README.md) and
  [docs/cli-differences.md](docs/cli-differences.md).
- Every `init` and `get-app` option of Bench is implemented (`--dev`, `--apps_path`, `--install-app`,
  `--ignore-exist`, `--clone-from`, `--overwrite`, `--soft-link`, `--resolve-deps`, `--init-bench`,
  `--cache-key`, `--compress-artifacts`), and `app-cache` lists what `get-app --cache-key` stores.
  Each was run with stock Bench and with rbench on small made-up apps: where stock Bench finishes,
  output, exit status and the bench on disk were the same, and each tool could use the other's cache
  files. Where stock Bench prompts or breaks, rbench differs on purpose. One run on Linux arm64. See
  [evidence/pair-b-options](evidence/pair-b-options/README.md).
- All commands: `--help` for all 99 framework and ERPNext commands and 38 commands run for real on
  an ERPNext site match stock Bench, apart from memory addresses in two outputs. Bench's own
  commands were not part of that run. See [evidence/pair-b-all](evidence/pair-b-all/README.md).
- The smaller Bench commands (`config`, `set-*-host`, `set-nginx-port`, `set-ssl-*`, `set-url-root`,
  `exclude-app`, `include-app`, `remote-*`, `switch-to-branch`, `validate-dependencies`, `find`,
  `app-cache`, `pip`, `drop`, `new-app`, `remove-app`, `backup-all-sites`, `migrate-env`): 47 cases
  run with stock Bench and with rbench on the same bench left the same files and the same
  success or failure, and creating and removing a trial app left the same state. rbench differs on
  purpose in five places where stock crashes or damages the bench. `completions`,
  `disable-production` and `retry-upgrade` work differently from stock by design and were tried
  with rbench only. `switch-to-branch --upgrade` across a major version was not tried. See
  [evidence/pair-b-more](evidence/pair-b-more/README.md).
- `rbench start`, `restart` and `socketio`: the ERPNext site ran under `rbench start` with no stock
  Bench on PATH and behaved as under `bench start` on every probe.
  See [evidence/pair-b-start](evidence/pair-b-start/README.md).
- `rbench update` with a journal, resume and rollback: 29 of 29 checks on a real bench with two
  sites, covering refusal before any change, a normal update, a failure on the second site, a killed
  CLI and automatic rollback. One run, one small app. See
  [evidence/update-trial](evidence/update-trial/README.md).
- Plain `rbench init PATH` works: Redis configs, Redis in the Procfile and the six-hourly backup job
  in the crontab were identical to stock Bench's in a side-by-side run. See
  [evidence/pair-b-init-default](evidence/pair-b-init-default/README.md).
- ERPNext, CRM and HRMS at their pinned versions installed together on a bench built and run only
  with `rbench`; each app's pages load and each saved a record. Not compared with stock Bench. See
  [evidence/four-apps](evidence/four-apps/README.md).
- `rbench setup supervisor`, `nginx` and `production`: the generated files were identical to stock
  Bench's in ten cases, and a site ran under supervisor behind nginx from them. `rbench` prints the
  root commands and never runs them. See [evidence/pair-b-setup](evidence/pair-b-setup/README.md).
- `--help` for every `rbench` command, and `tools/install` to put `rbench` in `~/.local/bin` the way
  `pip` does for `bench`.
- `rbench self doctor` and tab completion exist; they have no counterpart in Bench.
- The SRS profile is Linux x86-64; nothing has run there.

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
transaction and 12 related probes against a real MariaDB. It is not a usable framework: it knows
one document operation (insert) and has no metadata, permissions, hooks registry or HTTP layer.

Not built: 4 Bench commands (`install`, `renew-lets-encrypt`, `download-translations`, `src`),
which `rbench` refuses with the reason and exit status 2; the `setup` subcommands other than
`supervisor`, `nginx`, `production`, `redis` and `backups`; and everything in the framework beyond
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

On Apple Silicon the image is arm64. Qualification runs need the SRS's x86-64 profile: build with
`DOCKER_DEFAULT_PLATFORM=linux/amd64` (slow under emulation) or on an x86-64 host. Docker is also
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

GPL-3.0-or-later, the same licence as Bench; see [LICENSE](LICENSE). `rbench` embeds three template
files copied unmodified from Bench
([crates/rbench/templates/README.md](crates/rbench/templates/README.md)).

Frappe, ERPNext, CRM and HRMS are separate projects with their own licences. `rbench` runs them and
does not include them.
