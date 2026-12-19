# Working on rbench

The rest of this page is for people working on `rbench` itself. The project implements
a software requirements specification (review draft 1.0, 15 December 2026; the document itself is
not published in this repository, the requirement IDs and page numbers refer to it): a Rust Bench CLI plus a Rust
framework core that install and run the unmodified ERPNext, Frappe CRM and HRMS v16 trees on one
site. CPython stays for the applications, JavaScript for the clients, MariaDB for the database.

## Layout

| Path | Purpose |
| --- | --- |
| `baseline.json` | The five pinned upstream commits and declared version ranges (SRS p.2) |
| `requirements/register.csv` | All 156 requirements with owner, gate, SRS page, test case ID and status |
| `crates/bench-protocol` | Operation record and protocol version shared by CLI and core (copied in [RFrappe](https://github.com/ahmad18189/rfrappe)) |
| `crates/bench-workspace` | Workspace discovery, `apps.txt`, common config, site selection |
| `crates/rbench` | The CLI binary |
| `tools/pair-b-*`, `tools/update-trial` | Run stock Bench and `rbench` side by side on one bench |
| `evidence/` | Transcripts and manifests of comparison runs |
| `tools/upstream` | Prints a file from a pinned upstream repository at its baseline commit |
| `.claude/` | Personas (`frappe-expert`, `rust-developer`, `compat-qa`) and skills (`debate`, `requirement`, `upstream-ref`) |
| `tools/install` | Builds `rbench` and puts it in `~/.local/bin` |
| `docs/manual.md`, `docs/images/` | User manual and the terminal pictures it uses (`tools/capture-shots`, `tools/render-shots`) |
| `docs/decisions/` | Where decisions moved: the Python/Rust boundary decisions are in [RFrappe](https://github.com/ahmad18189/rfrappe/tree/main/docs/decisions) |
| `docs/publication/` | Fact-check, sources and text of the "What if?" article about this project |

The binary is named `rbench` on purpose. Do not install it as `bench` on a host; alias it only
inside an isolated test environment (SRS p.6).

## Build and test

```bash
cargo test --workspace
```

The dispatch tests in `crates/rbench/tests` need `python3` on PATH. They run against a stand-in
helper, not against Frappe; the comparison against stock Bench is the pair B runs in [status](status.md).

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

The Rust framework, its Python probes and the M3 and M4 comparisons are in
[RFrappe](https://github.com/ahmad18189/rfrappe), which has its own stack. Some tools here (`symbol-*`, `runtime-ledger`,
`trace-*`, `reuse-inventory`, `m32-*`, `m35-*`) made evidence that now lives in RFrappe.

```bash
docker compose down
```

Inside `dev`, the database is at `$DB_HOST` with root password `$DB_ROOT_PASSWORD`, and Redis at
`$REDIS_CACHE` and `$REDIS_QUEUE`. The default password is for throwaway local data only.

On Apple Silicon the image is arm64. `compose.amd64.yaml` is an emulated x86-64 container
without a database, and `tools/x86-run` runs the tests and database-free comparisons in it.
Qualification runs need the SRS's x86-64 profile on a real x86-64 host. Docker is also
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
