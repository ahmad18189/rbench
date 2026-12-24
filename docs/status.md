# Status in detail

What was compared with stock Bench, how, and what was not. The short version is in the
[README](../README.md#status).

No release gate of the specification is closed. Of the 156 requirements in the register, 21 are
`passed` and signed off by the owner (CLI-01 to CLI-06, ENV-01 to ENV-06, BOT-01, BOT-02, BOT-04,
BOT-06, ARC-01 to ARC-05), 7 are `implemented` (UPD-01 to UPD-06, BOT-05) and 128 are `unverified`.
The baseline the specification asks for first (G0) is frozen for Linux arm64 only: pins, locks and two matching stock
installs are in [baseline](../baseline/README.md), with what is still open for x86-64.

- Rust: 107 unit and integration tests pass on Linux arm64, macOS arm64 and emulated Linux x86-64 (`cargo test --workspace`, Rust
  1.100.1). The x86-64 log is recorded in
  [evidence/x86-64](../evidence/x86-64/README.md). They run against a stand-in helper, not against
  Frappe.
- Linux x86-64, emulated in Docker: rbench builds, the 107 tests pass, and the side-by-side runs
  that need no database gave the same result as stock Bench: default `init` 12 of 12, `setup
  supervisor` and `nginx` 10 of 10, the smaller commands 60 of 60, and the `init` and `get-app`
  options with the same verdict as on arm64 for every step (116 the same, 20 different on purpose).
  Runs that need a site (framework commands, `start`, `update`) have not been repeated there, and
  it is not a real x86-64 machine. See [evidence/x86-64](../evidence/x86-64/README.md).
- Commands that apps add through Click (CLI-05): 21 of 21 cases the same as stock Bench with
  fixture apps that have a nested command, a duplicate name and a broken import. See
  [evidence/pair-b-click](../evidence/pair-b-click/README.md).
- Config writes (ENV-06): every rbench setter takes the lock Frappe's `set-config` takes and
  replaces the file in one step. Two writers and a reader raced for 25 rounds without a lost key or
  an unreadable file. See [evidence/env-06](../evidence/env-06/README.md).
- Python environment (ENV-04): a bench built by rbench with the baseline lock as constraints has
  the same 231 distributions and wheel tags as the stock-built baseline. An incompatible wheel is
  refused by `pip` and by `get-app` with the environment unchanged and the site still working;
  stock Bench and rbench ended in the same state in all three cases. The lock is applied through
  uv's `UV_CONSTRAINT`; rbench has no lock option of its own. See
  [evidence/env-04](../evidence/env-04/README.md).
- Assets (ENV-05): the builds stay Frappe's. `rbench self assets` lists and checks what a build
  left (bundles, each app frontend's `index.html` and its files) and can write one manifest. A
  cold rebuild of the four apps with no network finished, all four application frontends were
  whole, and all 536 compared files matched the stock online build. Not checked in a browser. See
  [evidence/env-05](../evidence/env-05/README.md).
- The framework work below moved to its own repo, [RFrappe](https://github.com/ahmad18189/rfrappe), on 2026-12-19, with its
  history; the evidence links point there.
- M3 (size of the framework work) is done. By the owner's decisions, all of Frappe is rebuilt in
  Rust with a thin Python layer where the apps import or subclass it, and Rust owns the order of
  the document steps, calling each back through the Python object so app overrides still run
  ([decision 0002](https://github.com/ahmad18189/rfrappe/blob/main/docs/decisions/0002-document-lifecycle-ownership.md)). Frappe's client, templates and
  data are reused as they are ([inventory](https://github.com/ahmad18189/rfrappe/blob/main/evidence/m3-4/README.md)). The estimate is 191 to 460
  engineer-months for the traced surface, 423 to 1,011 for all of Frappe
  ([estimate](https://github.com/ahmad18189/rfrappe/blob/main/evidence/m3-5/README.md)).
- M4 (empty site) is done. Frappe's core schema is now built in Rust: on an empty database
  the new code makes the same 293 tables as a stock install, with no differences, and the same
  4,591 metadata rows ([evidence](https://github.com/ahmad18189/rfrappe/blob/main/evidence/m4/README.md)). It also imports a changed DocType
  file the way `migrate` does. All five parts of the initial records are done too: the 89 record
  files in Frappe's modules and the 29 Roles, the countries, currencies, languages and patch
  log, the Single settings with their defaults, the users and basic records of `after_install`,
  and the installed-apps record, Flow's tools, scheduled jobs and dashboards. Every table of a
  Rust-built Frappe database now has as many rows as a stock install's, and every compared row
  is identical. Site creation (BOT-01) is done as well: `frappe-new-site` makes the
  folders, config, encryption key, database and database user. M4's exit check passed too: a site
  created and built by Rust, served by stock Frappe, signs in, completes setup and boots into
  Desk as a stock site does. Recovery (BOT-06) is built: an interrupted build is quarantined,
  then retried or cleaned up without touching other sites.
- G1 is not closed. Every G1 requirement was checked against its SRS pass condition on
  2026-12-19; see [requirements/g1-results.md](../requirements/g1-results.md).
  - BOT-01, BOT-02, BOT-04 and BOT-06 passed, signed off by the owner on 2026-12-19.
  - BOT-03 fails on the replacement.
  - CLI-01, CLI-02, CLI-04, CLI-05, CLI-06, ENV-01, ENV-04 and ENV-06 passed, signed off on
    2026-12-19 from reruns with QA-04 records ([evidence/qa](../evidence/qa/README.md)).
  - CLI-03, ENV-02, ENV-03 and ENV-05 passed, signed off on 2026-12-20. Every CLI and ENV
    requirement of G1 has now passed.
  - ARC-02 passed, signed off on 2026-12-20 (record in RFrappe `evidence/arc-02`).
  - BOT-05 is recorded but not signed off: it does not cover patch execution yet.
  - M5 (one DocType's lifecycle in Rust) matches stock on 33 of 33 steps, and piece 3 runs it
    inside gunicorn requests and rq jobs with 0 differences on two tenants: ARC-01, ARC-03, ARC-04
    and ARC-05 passed, signed off on 2026-12-20 (records in RFrappe `evidence/p3-r2`,
    `evidence/m5-r3`).
  - ARC-06 needs RFrappe's runtime.
- The prototype (decision 0001) runs on mysqlclient, Frappe 16's default driver, and on PyMySQL:
  the probes pass on both, and 28 query cases through stock `frappe.db.sql` and the prototype give
  the same values, types and errors on each driver. See [evidence/m3-2](https://github.com/ahmad18189/rfrappe/blob/main/evidence/m3-2/README.md).
- Symbol ledger (PY-01, static part): 1,061 server-side names the three apps use from `frappe`,
  each resolved in stock Frappe 16.66.0 with its type, defining module, signature and size; 117
  hooks with their readers; 63 browser RPC paths. The definitions named directly come to 32,461
  lines, a floor for the size of the framework work. One name HRMS can reach, in a fallback normal
  use does not hit, is missing from Frappe itself (a defect of the reference). A traced run of install, two
  migrates, 22 web requests, 116 scheduled jobs, the worker and 165 app tests shows 3,948 Frappe
  functions running, 87,398 lines, 45% of Frappe outside tests and patches. See
  [evidence/py-01](https://github.com/ahmad18189/rfrappe/blob/main/evidence/py-01/README.md) and [its runtime part](https://github.com/ahmad18189/rfrappe/blob/main/evidence/py-01/runtime/README.md).
- `rbench self adopt` (ENV-02) inspects an existing bench without changing it and lists what would
  block rbench. Covered by a test that compares every file before and after; tried on the four-app
  bench. Not yet tried on a bench that stock Bench has run in production.
- Pair B (Rust CLI on stock Frappe 16.66.0): 16 of 16 cases gave byte-identical stdout, stderr
  and exit status to stock Bench 5.31.1 on a real site with only Frappe installed. See
  [evidence/pair-b](../evidence/pair-b/README.md).
- Native `rbench init` and `rbench get-app` (Frappe plus ERPNext): same output and exit status as
  stock Bench, and the two benches matched on what was compared: the folder layout to two levels,
  five generated files byte for byte (`Procfile`, `patches.txt`, `apps.txt`, `apps.json`,
  `common_site_config.json`), each app's git state, and the list of installed Python packages. That
  is not a comparison of every file on disk. An ERPNext site was then created on the bench `rbench`
  built. See [evidence/pair-b-ops](../evidence/pair-b-ops/README.md)
  and [docs/cli-differences.md](cli-differences.md).
- Every `init` and `get-app` option of Bench is implemented (`--dev`, `--apps_path`, `--install-app`,
  `--ignore-exist`, `--clone-from`, `--overwrite`, `--soft-link`, `--resolve-deps`, `--init-bench`,
  `--cache-key`, `--compress-artifacts`), and `app-cache` lists what `get-app --cache-key` stores.
  Each was run with stock Bench and with rbench on small made-up apps: where stock Bench finishes,
  output, exit status and the bench on disk were the same, and each tool could use the other's cache
  files. Where stock Bench prompts or breaks, rbench differs on purpose. One run on Linux arm64,
  repeated on emulated x86-64 with the same verdicts. See [evidence/pair-b-options](../evidence/pair-b-options/README.md).
- Framework and ERPNext commands, handed to Frappe: `--help` matched stock Bench for all 99. That
  shows each command is reachable with the same options, not that it works. 38 cases were then
  executed on an ERPNext site, covering 26 different commands: 32 were identical in stdout, stderr
  and exit status, 2 (`doctor`, `show-pending-jobs`) differed only in a Python memory address, and
  4 (`migrate`, `backup`, `build`, `run-tests`) were compared on exit status alone. Seven of the 38
  are error cases on purpose, where both tools must fail the same way. `migrate` was a no-op and
  `run-tests` only reached "Testing is disabled for the site", so no test ran. Bench's own commands
  were not part of that run. See [evidence/pair-b-all](../evidence/pair-b-all/README.md), which is a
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
  [evidence/pair-b-more](../evidence/pair-b-more/README.md).
- `rbench start`, `restart` and `socketio`: the ERPNext site ran under `rbench start` with no stock
  Bench on PATH and gave the same answers as under `bench start` on the probes that were made (ping,
  the login page, an unknown method, the realtime port, one worker online, a clean stop on Ctrl-C).
  This is development process management with Frappe's development web server. `restart` against
  supervisor is covered by a unit test only, and for systemd `rbench` prints the command.
  See [evidence/pair-b-start](../evidence/pair-b-start/README.md).
- `rbench update` with a journal, resume and rollback: 29 of 29 checks on a real bench with two
  sites and one small trial app, covering refusal before any change, a normal update, a failure on
  the second site followed by `--resume`, a killed CLI followed by `--resume`, and automatic
  rollback before any migration. One run each on Linux arm64 and x86-64. These sites had only Frappe and the trial app; the next entry covers a site with ERPNext,
  CRM and HRMS. Rollback
  returns code and config; it does not restore a migrated site's database, and a bench with a
  migrated site stays in maintenance mode until it is resumed or restored by hand. See
  [evidence/update-trial](../evidence/update-trial/README.md).
- Update, a failed migration, rollback and restore on a site with ERPNext, CRM and HRMS: 21 of 21
  checks. Rollback returned five apps to their commits and named the backup; restoring it removed
  the committed damage. One run each on Linux arm64 and x86-64, one site, little data. See
  [evidence/update-trial-apps](../evidence/update-trial-apps/README.md).
- Plain `rbench init PATH` works: Redis configs, Redis in the Procfile and the six-hourly backup job
  in the crontab were identical to stock Bench's in a side-by-side run. See
  [evidence/pair-b-init-default](../evidence/pair-b-init-default/README.md).
- ERPNext 16.63.0, CRM 16.9.0 and HRMS 16.60.3 installed together with Frappe 16.66.0 on a bench
  built and run only with `rbench`; each app's pages answered over HTTP and each saved and returned
  one simple record. The framework under them is stock Python Frappe; the Rust core is not
  involved. No business flow, app test suite or real browser was run, and nothing here was compared
  with stock Bench. See [evidence/four-apps](../evidence/four-apps/README.md).
- `rbench setup supervisor`, `nginx` and `production`: the generated files were identical to stock
  Bench's in ten cases (after three normalisations), and a site ran under supervisor behind nginx
  from them in one hand run as the bench user. `rbench` prints the root commands and does not run
  them; `setup production` was not run end to end on a server. See
  [evidence/pair-b-setup](../evidence/pair-b-setup/README.md).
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
[0001](https://github.com/ahmad18189/rfrappe/blob/main/docs/decisions/0001-http-and-worker-hosting.md): a Rust extension module (`frappe._core`)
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
