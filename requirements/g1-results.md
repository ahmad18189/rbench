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
| Candidate on the comparison, manifest missing (rerun needed at a commit) | CLI-05, ENV-04, ENV-06 |
| Partial: named cases missing | CLI-01, CLI-03, CLI-04, CLI-06, ENV-01, ENV-05 |
| Not met | CLI-02, ENV-02, ENV-03 |
| Fails its check | BOT-03 |
| Open: needs RFrappe's runtime (M5 to M8) | ARC-01, ARC-02, ARC-03, ARC-04, ARC-05, ARC-06, BOT-05 |

The gate's two pair sentences:
- "Pair B can discover and run stock site commands": shown in `evidence/pair-b*` (byte-identical
  outputs). The partial and not-met CLI rows above are the cases still missing.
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
| BOT-05 | Site context for HTTP, console, worker and patches | Open: needs the runtime | — |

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

| ID | What is missing |
|---|---|
| CLI-01 | No run from a folder outside a bench. Implementation and target versions are not shown separately. |
| CLI-02 | No trace of which side owns each command, how many times it ran, and that it never went back through PATH. |
| CLI-03 | `get-frappe-help` never called; `get-frappe-commands` output never compared; `pair-b-all` is stale (from before many commands were built) and needs a rerun. |
| CLI-04 | `default_site` precedence and the legacy `currentsite.txt` warning are not compared. |
| CLI-05 | Comparison done (21/21). Manifest missing. |
| CLI-06 | No redirected input, prompts or shell-script replay. The `pair-b` "UTF-8" case sends ASCII escapes: `tools/pair-b-compare:40` uses `json.dumps` with its ASCII default. |
| ENV-01 | File permissions and owners are not compared. |
| ENV-02 | No evidence beyond a unit test. |
| ENV-03 | The two-site CRM scenario ran on rbench only, with no dependency report. |
| ENV-04 | Comparison done (231/231 distributions and wheel tags). Manifest missing. |
| ENV-05 | Assets equal (536/536), but nothing was served or loaded in a browser. |
| ENV-06 | Comparison done. Manifest missing. The race is weak: 25 rounds, and stock lost nothing either. |

"Manifest missing" means the run recorded no case ID, actor, reviewer or rbench commit. Several
`pair-b` runs used an uncommitted debug build, so a manifest can't be written after the fact.
They need a rerun at a recorded commit.

## ARC (RFrappe prototype)

The 25 prototype probes pass (`python/tests`, run 2026-12-19). They cover re-entrant save in
one transaction (ARC-04), a duplicate insert raised as `DuplicateEntryError` with the connection
still usable, and an aborted worker that gets replaced (ARC-05). They run on test-only DocTypes
in the prototype, and their own header says none of them is a reference comparison. So they
show the design can work; they do not pass ARC-04 or ARC-05. ARC-02 (one provider, separate
build and target versions, refusing a second provider) is not built: the package reports
version 0.0.0.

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
