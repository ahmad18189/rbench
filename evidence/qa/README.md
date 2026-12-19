# Reruns with QA-04 records

Each folder is one run of `tools/qa-run`, which writes `manifest.json`: requirement and case,
pair, fixture, reference, release (rbench commit and binary SHA-256, `baseline.json`, platform),
actor, invocation, exit status, every output with its SHA-256, the summary file, status, start
and end times, reviewer and artifact link. A run is refused on an uncommitted tree, and a record
is refused if a JSON output holds a secret value.

| Folder | Requirements | Result |
|---|---|---|
| [env-06](env-06) | ENV-06 | rbench: all reads parsed and every key kept in both files; stock Bench: 2 half-written reads of `common_site_config.json` in 2,231 |
| [pair-b](pair-b) | CLI-01, 02, 03, 04, 06 | 28 of 31 cases the same as stock; the 3 others are documented differences (`docs/cli-differences.md`) |
| [cli-05](cli-05) | CLI-05, CLI-04 | 30 of 30 the same as stock, including the handler context under conflicting site selectors |
| [cli-06-sigint](cli-06-sigint) | CLI-06 | SIGINT to a running command: both exit 1, no process left |

All runs: Linux aarch64 (Docker, linuxkit kernel), 2026-12-19. Status in each record is
"candidate" until the owner signs it off; see `requirements/g1-results.md`.
