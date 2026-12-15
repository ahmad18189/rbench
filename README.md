# Rust replacement for Bench and Frappe

Implementation workspace for [docs/SRS.pdf](docs/SRS.pdf) (review draft 1.0, 15 December 2026).

The goal is a Rust Bench CLI plus a Rust framework core that install and run the unmodified
ERPNext, Frappe CRM and HRMS v16 trees on one site. CPython stays for the applications,
JavaScript for the clients, MariaDB for the database.

## What it looks like

Real output from the dev container, on a bench with Frappe 16.66.0 and ERPNext 16.63.0. The
[manual](docs/manual.md) walks through every command.

Creating a bench:

![rbench init](docs/images/init.svg)

Running it, restarting the web process from another terminal, and stopping it:

![rbench start](docs/images/start.svg)

Checking its health:

![rbench self doctor](docs/images/doctor.svg)

Tab completion:

![rbench tab completion](docs/images/completion.svg)

The manual also shows what failures look like: a health check with Redis stopped, hints for typing
mistakes, and commands that are refused.

## Status

Nothing here is qualified. Five CLI rows in the register are `implemented`; every other row is
`unverified`, and none is `passed`.

- Rust: 32 unit and integration tests pass on macOS arm64 and in the Linux arm64 container.
- Pair B (Rust CLI on stock Frappe 16.66.0): 16 of 16 commands gave byte-identical stdout, stderr
  and exit status to stock Bench 5.31.1 on a real site. See [evidence/pair-b](evidence/pair-b/README.md).
- Native `rbench init` and `rbench get-app`: the bench they build (Frappe plus ERPNext) is identical
  on disk to the one stock Bench builds, and an ERPNext site was created on it. Only one flag set is
  implemented. See [evidence/pair-b-ops](evidence/pair-b-ops/README.md) and
  [docs/cli-differences.md](docs/cli-differences.md).
- All commands: `--help` for all 99 framework and ERPNext commands and 38 commands run for real on
  an ERPNext site match stock Bench, apart from memory addresses in two outputs. 40 Bench-owned
  commands are refused, not yet implemented. See [evidence/pair-b-all](evidence/pair-b-all/README.md).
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

Not started: every Bench operation (`init`, `get-app`, `update`, `start`, ...), which `rbench`
refuses with exit status 2 instead of passing on, and everything in the framework beyond the
prototype above.

## Layout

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
| `tools/pair-b-compare`, `tools/pair-b-interrupt`, `tools/pair-b-ops`, `tools/pair-b-all`, `tools/pair-b-start` | Run stock Bench and `rbench` side by side on one bench |
| `evidence/` | Transcripts and manifests of comparison runs |
| `tools/upstream` | Prints a file from a pinned upstream repository at its baseline commit |
| `.claude/` | Personas (`frappe-expert`, `rust-developer`, `compat-qa`) and skills (`debate`, `requirement`, `upstream-ref`) |
| `docs/manual.md`, `docs/images/` | User manual and the terminal pictures it uses (`tools/capture-shots`, `tools/render-shots`) |
| `docs/decisions/` | Recorded outcomes of persona debates on the Python/Rust boundary |

The binary is named `rbench` on purpose. Do not install it as `bench` on a host; alias it only
inside an isolated test environment (SRS p.6).

## Build and test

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

## Docker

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

## Gates

| Gate | Families due |
| --- | --- |
| G0 Baseline | Pin the full dependency lock, two reproducible reference installs, upgrade fixture |
| G1 Bootstrap | ARC, BOT, CLI, ENV |
| G2 Installation | CMD, INS, MIG, PY, HOK, MET, DOC, DBQ |
| G3 Business use | TXN, SEC, API, WEB, JOB, AUX, ERP, CRM, HRM |
| G4 Release | UPD, INT, OPS, NFR, QA |

## Open decisions from the SRS (p.32)

- Approve the MariaDB 11.8 and Linux x86-64 profile and pin patch versions and image digests
  (Rust is pinned to 1.100.1; the Docker tags are release lines only).
- Permitted reuse of Desk assets and static framework resources.
- Bench command coverage for the first release.
- Performance targets on p.28.
- The lower v16 release set used as the upgrade fixture.
- Named reviewers for accounting, HR, CRM, operations and security.
- A license for this repository. Bench is GPL-3.0 and Frappe is MIT; none is declared here yet.

## Licence

No licence has been chosen for this project yet. One constraint is already fixed: `rbench` embeds
three template files copied from Bench, which is GPL-3 (see
[crates/rbench/templates/README.md](crates/rbench/templates/README.md)), so a distributed `rbench`
binary falls under GPL-3 terms.
