# G1 results, 2026-12-19

G1 (SRS p.31): "Pair B can discover and run stock site commands. Pair C can create a
replacement site. ARC, BOT, CLI and ENV pass." The owner chose the literal reading: every ARC,
BOT, CLI and ENV requirement must pass under QA-04, a comparison against the reference with an
input manifest, signed off by a reviewer. Until D6 names reviewers, the reviewer is the owner.

**G1 is not closed.** On 2026-12-19 the owner signed off BOT-01, BOT-02, BOT-04 and BOT-06, and
they are marked passed in `register.csv`. Nothing else is marked passed.

Pairs: A stock CLI + stock framework, B rbench + stock framework, C stock CLI + replacement
framework, D rbench + replacement framework. Reference releases: `baseline.json` (Frappe
16.66.0 at e3c5247, Bench 5.31.1). Platform of every database run: Linux arm64 in the dev
container. The SRS profile is x86-64; whether arm64 runs count is an owner decision.

## Summary

| Result | IDs |
|---|---|
| Passed, signed off by the owner 2026-12-19, manifest below | BOT-01, BOT-02, BOT-04, BOT-06 |
| Passed, signed off by the owner 2026-12-19 (`evidence/qa/SIGNOFF.md`) | CLI-01, CLI-02, CLI-04, CLI-05, CLI-06, ENV-01, ENV-04, ENV-06 |
| Passed, signed off by the owner 2026-12-20 (`evidence/qa/SIGNOFF.md`) | CLI-03, ENV-02, ENV-03, ENV-05 |
| Passed, signed off by the owner 2026-12-20 (`evidence/qa/SIGNOFF.md`, record in RFrappe `evidence/arc-02`) | ARC-02 |
| Recorded, not signed off: patch execution not covered yet (RFrappe `evidence/bot-05`) | BOT-05 |
| Fails its check | BOT-03 |
| Passed, signed off by the owner 2026-12-20 (`evidence/qa/SIGNOFF.md`, records in RFrappe `evidence/p3-r2`, `evidence/m5-r3`) | ARC-01, ARC-04, ARC-05 |
| Passed, re-signed by the owner 2026-12-21 after a 5xx-path connection leak was found and fixed (`evidence/qa/SIGNOFF.md`, record in RFrappe `evidence/p3-r3`) | ARC-03 |
| Open: needs RFrappe's runtime | ARC-06 |

The gate's two pair sentences:
- "Pair B can discover and run stock site commands": shown in `evidence/pair-b*` (byte-identical
  outputs). Every CLI requirement has now passed.
- "Pair C can create a replacement site": **not yet.** The replacement creates and seeds a site
  with its own tools (BOT-01, BOT-02, BOT-04, BOT-06), but stock `bench new-site` calls
  `frappe.commands.site.new_site` in Python, which the replacement does not provide until its
  runtime exists.

## BOT (RFrappe, `evidence/m4`)

| ID | SRS pass condition | Result | Pair |
|---|---|---|---|
| BOT-01 | Two sites with different keys; repeat creation of the first; compare its database and file fingerprints | Two sites, different keys and passwords, each user refused the other's database. A repeat creation is refused with files and database unchanged; a reused database is refused. Config shape, folders, grants and charset are the same as a stock site. `site-create-final.txt` | Replacement tool against A |
| BOT-02 | Record the first schema operations on an empty database; compare the metadata with a fresh reference site | 359 schema operations, the same set in the same order as stock `bench new-site` (from MariaDB's general log); 4,587 metadata rows and 293 tables identical. A planted swap is caught. `bot02-final.txt` | Replacement seed against A |
| BOT-04 | Sign in, complete setup and reload; Guest restrictions; setup does not repeat | A Rust-built site served by stock Frappe: 20 of 20 outcomes the same as a stock site, including reload, Guest refusals before and after setup, and no second setup. 6,126 of 6,126 rows identical. `g1-compare-final.txt`, `install-compare-final.txt` | Replacement state against A |
| BOT-06 | Interrupt seed synchronization; verify the site is unavailable; recover it; compare the other site's fingerprint | See below. `bot06-final.txt`, `bot06-stock-final.txt` | Replacement tool; stock shown for reference |
| BOT-03 | Walk Link targets, imports and routes; fail for every unresolved framework object | **Fails** on the replacement: link targets 28/0 unresolved, imports 805/784 unresolved, routes 65/65 unresolved. The same walk on stock gives 0 unresolved. `bot03-final.txt` | Replacement against A |
| BOT-05 | Different site and common settings; throw during setup, reuse on another site, inspect effective values | **Candidate.** 47 of 47 steps the same as stock in one process each: console, jobs and requests on two sites, a broken config, a missing site, an invalid name and a failing database, each followed by another site; the config cache, `extra_config` hooks, a thread, the command-line site choice. Stock's Redis cache is warm, its normal path. Two cold-cache steps differ exactly as stated: stock leaves the context as Administrator before authentication, RFrappe stays Guest. Not covered: patch execution (no migrate in RFrappe yet), HTTP past `init_request`'s `connect`, a real RQ worker. RFrappe `evidence/bot-05` | Part of C (framework only, no CLI) |

BOT-06 in detail:
- The replacement builds a site in `sites/.provisioning/<site>/`, with a journal beside it
  (outside the new database and the site). It moves the site into `sites/` with one rename only
  when every stage is finished.
- Site B was killed with SIGKILL during the seed.
  - B was not in `sites/`.
  - Stock Frappe's `get_sites` did not list it, and `frappe.init` refused it with `IncorrectSitePath`.
  - A new creation of B was refused and pointed to `--recover`.
  - `--recover` printed what the run had made and the other sites it would not touch.
- `--recover --retry` resumed from the seed. B's 6,126 rows and 293 tables are identical to
  site A's, and stock Frappe opens it.
- Site C was killed the same way, then `--recover --cleanup` removed its database, user, staging
  folder and journal.
- Site A's file and database fingerprint (every file's mode and SHA-256, `CHECKSUM TABLE` of
  every table, its grants) was the same after both recoveries. B's was the same after C's cleanup.
- Stock, for comparison: after the same kill, the site folder and its `site_config.json` stay,
  so stock lists the half-built site and opens it, with 53 of 333 DocTypes. It keeps no record of what the run created, and
  its rollback runs only after a Python exception that someone at a terminal confirms
  (`frappe:frappe/commands/site.py:150-157`, `frappe:frappe/installer.py:81-82,167-168`).

The bootstrap evidence paragraph (SRS p.9) also asks for a comparison on "a configured company".
That needs ERPNext installed on a replacement site, so it is open.

## CLI and ENV (rbench, `evidence/`)

Audited by the compat-qa persona against each SRS pass condition, then checked in part by hand.
Reruns from 2026-12-19 are in `evidence/qa/`, each with a QA-04 record (`manifest.json`: case,
pair, fixture, reference, rbench commit and binary, actor, invocation, outputs with SHA-256,
status, times, reviewer). They were made with `tools/qa-run`, which refuses to run on an
uncommitted tree and refuses to record secret values.

| ID | Where it stands | Evidence |
|---|---|---|
| CLI-01 | **Passed** (signed off 2026-12-19). From the bench root, `sites/` and an app folder: the same as stock. Outside any bench, both refuse; rbench says why, and stock fails on an unrelated option error (documented in `docs/cli-differences.md`). `--version` shows the implementation and target versions on separate lines. | `qa/pair-b` |
| CLI-02 | **Passed** (signed off 2026-12-19). `init`, `migrate` and a custom Click command, through both tools with a PATH trap in front: neither tool reached `bench` or `rbench` on PATH; the custom command ran once, in the process that was started (both hand over with exec); `migrate` migrated the site once; rbench wrote one operations record per call, owner `replacement` for `init` and `reference` (the bench's frappe helper) for the other two. With its handoff counter at the limit rbench refuses and runs nothing. | `qa/cli-02` |
| CLI-03 | **Passed** (signed off 2026-12-20). The helper called directly from `sites/` with the bench's interpreter, as both tools call it (`bench:bench/cli.py:192-220`): `get-frappe-commands` parses as a JSON list of 198 commands, and each command's `--help` is the same directly, through stock Bench and through rbench (198 of 198, exit, stdout and stderr). So are a site command (exit 0) and an unknown command (exit 2). Both tools' framework help is exactly the helper's; both run the bench's `env/bin/python`; each forwarded call leaves one record naming its provider. 11 of 11. | `qa/cli-03` |
| CLI-04 | **Passed** (signed off 2026-12-19). All 10 selector cases are the same as stock: `--site all`, `FRAPPE_SITE`, the flag over the variable, no selection, an unknown name, `default_site` alone, unknown, under `FRAPPE_SITE` and under `--site`, and `currentsite.txt`. The handler's Click context gets the same sites as stock when selectors conflict: `--site` over `FRAPPE_SITE` over `default_site`. | `qa/pair-b`, `qa/cli-05` |
| CLI-05 | **Passed** (signed off 2026-12-19). 21 of 21 cases the same as stock: a nested command, the duplicate name in both app orders, a broken transitive import, the missing optional module, and the context options. | `qa/cli-05` |
| CLI-06 | **Passed** (signed off 2026-12-19). The same as stock: real UTF-8 in argv, a shell script with quoting and UTF-8, a script that must not report success, redirected input to the console, a prompt answered "n" and one at end of input, an exception's exit status, and SIGINT to a running command (both exit 1, no process left). | `qa/pair-b`, `qa/cli-06-sigint` |
| ENV-01 | **Passed** (signed off 2026-12-19). A bench built by stock Bench and one built by rbench with the same commands are the same on disk: layout, permissions (mode, owner, group), the five generated files, each app's commit, branch, remotes and files, and the Python packages. Each tool opens the other's bench alike. Printed output differs only where documented (`init` on an existing bench exits 1, no supervisor restart, no online update check) and in git's progress counter. | `qa/env-01` |
| ENV-02 | **Passed** (signed off 2026-12-20). A 4.1 GB copy of a stock-built bench (frappe, erpnext, crm, hrms) with one of each blocker the SRS names: a tracked edit, an untracked file, an app on no branch, an environment made at another path, `release_bench`, an unknown config key and a custom Procfile entry. `rbench self adopt` reports all seven, and all 225,288 input files are byte-identical afterwards. The first run found four faults, fixed before this record: `git status` rewrote three apps' `.git/index`, the moved environment was missed, and the untracked file and the unknown key were listed as ok. Stock Bench has no inspection, so the reference is the list of planted changes. 10 of 10. | `qa/env-02` |
| ENV-03 | **Passed** (signed off 2026-12-20). On one bench with two sites, each tool in turn fetches CRM once by URL with a named branch, and a local repository by path, installs CRM on one site, and tries to remove it. Both refuse, naming only the site that uses CRM (the dependency report), and leave CRM's code, `apps.txt` and the packages unchanged; both keep the upstream remote, the branch and `apps.txt`'s order. 9 of 9 checks, and 14 of 14 points the same as stock. Stock prints the refusal with a traceback; rbench prints one line (documented). | `qa/env-03` |
| ENV-04 | **Passed** (signed off 2026-12-19). A bench built by rbench under the baseline lock has the same 231 Python distributions and 231 wheel tags as the stock-built baseline, and the four apps import. An incompatible wheel through `pip`, and through `get-app` of an app that needs one, fail the same way with stock Bench and rbench, and leave the packages, `apps.txt`, `import frappe` and a framework command as they were; a compatible wheel installs (the control). JS packages and native libraries are not compared. | `qa/env-04` |
| ENV-05 | **Passed** (signed off 2026-12-20). The build, offline and from a cold cache, with its log and the content of all 536 built files compared with the stock-built reference: `env-05` (12 of 12). Served from a cold cache by `rbench serve`: Desk and the four application frontends (ERPNext banking, CRM, the HRMS frontend and roster, at the URLs the apps link to) each return their page. Each page loads nothing from another host, and every file it names and every module those files import is served with the digest in rbench's manifest. Sounds and images, which are not build output, are served but not in the manifest. 23 of 23. JavaScript was fetched and its imports followed, not run in a browser. | `env-05`, `qa/env-05-serve` |
| ENV-06 | **Passed** (signed off 2026-12-19). 100 rounds per writer. Stock Bench's reader saw a half-written `common_site_config.json` twice in 2,231 reads (exit 1). rbench: every one of 4,201 reads parsed, both writers' last values, the typed value and the third-party key kept, in both files. | `qa/env-06` |

Fixed along the way:
- The `pair-b` "UTF-8" case had sent ASCII escapes (`json.dumps`); it now sends UTF-8.
- The SIGINT tool slept in a function that doesn't exist at the pinned commit, so nothing was
  ever interrupted; it now sleeps inside the framework process.
- `evidence/env-06/*/site.final.json` held a test site's database password and Flow secret.
  Both were rotated on that site (the published password is refused), the files are blanked,
  and the tools now keep such values out.

## ARC (RFrappe prototype)

The 25 prototype probes pass (`python/tests`, run 2026-12-19). They cover re-entrant save in
one transaction (ARC-04), a duplicate insert raised as `DuplicateEntryError` with the connection
still usable, and an aborted worker that gets replaced (ARC-05). They run on test-only DocTypes
in the prototype, and their own header says none of them is a reference comparison. So they
show the design can work; they do not pass ARC-04 or ARC-05.

M5 (2026-12-20, RFrappe `evidence/m5`): one DocType's lifecycle driven by Rust, compared with stock
Frappe 16.66.0 on two stock-built sites through MariaDB's general log. 33 of 33 steps the same:
hooks in order, errors (class, bases, message), messages, warnings, rows, Deleted Document data, and
the writes, locks and transaction control, by kind and table. It covers insert, save, submit,
cancel and delete; a duplicate, a missing field, a bad link, a negative amount, a stale save and a
bad docstatus change; a linked delete; a clerk allowed and then refused by a permission hook;
Guest; commits inside hooks; steps overridden by the controller (decision 0002's virtual
dispatch); and ARC-04's hook that reads its parent and inserts another document, as Administrator
and as the clerk, with the same user, site and connection and no extra commit. Pair C.

Piece 3 (RFrappe `evidence/p3-r2`, 0 differences; M5 rerun `evidence/m5-r3`, 33 of 33, both at
RFrappe 9ece733): requests through Frappe's gunicorn fork (`-w 2 --preload`) and jobs through rq
2.6.1 burst workers, on two stock sites against two RFrappe sites of one bench, the tenants
interleaved. Per call it compares status, body, headers, cookies, rows and the statements of each
connection. ARC-01: traces of a save in a gunicorn request and in a job, from before site binding,
carry all five responsibilities with their Rust owners (checked to exist) and Python callbacks;
empty with tracing off. ARC-03: two workers alive together each serve both tenants with a
leak-checked probe of the other tenant after every call; connections equal requests served, none
without a marker, Redis connections per worker no more than stock's, nothing left in
`frappe.local`. ARC-04: the SRS case (save an existing parent whose hook reads it and inserts
another document, nested three levels) as a request and a job: one commit, every level on the
call's own connection as MariaDB logs it, within 10 s. ARC-05: duplicate insert 409 as stock; a
worker killed mid-request is replaced, nothing committed, the next request served by the
replacement; a killed job horse fails with rq's message and the next job finishes. Stated
differences: jobs' non-deadlock InternalError path and after-commit failures logged rather than
written as an Error Log; a Rust panic is raised as an exception and the worker keeps serving (to be
decided). `delete_dynamic_links` is now queued after commit, as stock does. Decision 0005: stock's
Redis key for installed apps, no extra connection. Pair C. ARC-01, ARC-03, ARC-04 and ARC-05
**passed**, signed off by the owner on 2026-12-20. ARC-02 **passed**, signed off by the owner on 2026-12-20: installed from its wheel, RFrappe reports
`__version__`, distribution and app identity as stock 16.66.0, and its build apart through
`build_info()` and `rbench self doctor`. Stock Bench runs its environment, and `bench version`
(json and plain) matches stock's output for the same layout. Seven two-provider cases are refused,
including an editable stock install beside it. 30 of 30 checks; RFrappe `evidence/arc-02`.
Pair: part of C and part of D.

## QA-04 manifests for the passed BOT requirements

| Field | BOT-01 | BOT-02 | BOT-04 | BOT-06 |
|---|---|---|---|---|
| Case | T-BOT-01 | T-BOT-02 | T-BOT-04 | T-BOT-06 |
| Fixture | Empty sites folder, MariaDB 11.8 in compose | Empty database; seed: Frappe e3c5247, 363 DocType files, digest 393feb4fec5ba258 | Rust-built database served by stock Frappe 16.66.0 | Empty sites folder with the bench's `apps.txt` and common config |
| Reference | Stock site core-ref9 | Fresh stock site bot02-ref.localhost | Fresh stock site | Stock `bench new-site` killed the same way |
| Release | RFrappe 55055a5; Frappe e3c5247 | same | same | same |
| Actor | Claude (agent) in the dev container, for the owner | same | same | same |
| Invocation | `evidence/m4/site-create.sh` | `evidence/m4/bot02-check.sh` | `evidence/m4/install-compare.sh`, `g1-flow.py` | `evidence/m4/bot06-check.sh`, `bot06-stock.sh` |
| Outputs and diff | `site-create-final.txt` | `bot02-final.txt`, `bot02-ops-*.json` | `g1-compare-final.txt`, `install-compare-final.txt` | `bot06-final.txt`, `bot06-stock-final.txt` |
| Status | passed | passed | passed | passed |
| Timestamp | 2026-12-19 | 2026-12-19 | 2026-12-19 | 2026-12-19 |
| Reviewer | the owner, signed 2026-12-19 | the owner, signed 2026-12-19 | the owner, signed 2026-12-19 | the owner, signed 2026-12-19 |

Platform for all four: Linux arm64. The sign-off accepts these results on arm64; whether the
x86-64 profile needs its own run is still open.
