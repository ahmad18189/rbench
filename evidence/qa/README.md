# Reruns with QA-04 records

Each folder is one run of `tools/qa-run`, which writes `manifest.json`: requirement and case,
pair, fixture, reference, release (rbench commit and binary SHA-256, `baseline.json`, platform),
actor, invocation, exit status, every output with its SHA-256, the summary file, status, start
and end times, reviewer and artifact link. A run is refused on an uncommitted tree, and a record
is refused if a JSON output holds a secret value.

| Folder | Requirements | Result |
|---|---|---|
| [env-04](env-04) | ENV-04 | 231/231 packages and wheel tags as the baseline; incompatible wheels fail alike and change nothing (9/9) |
| [env-06](env-06) | ENV-06 | rbench: all reads parsed and every key kept in both files; stock Bench: 2 half-written reads of `common_site_config.json` in 2,231 |
| [pair-b](pair-b) | CLI-01, 02, 03, 04, 06 | 28 of 31 cases the same as stock; the 3 others are documented differences (`docs/cli-differences.md`) |
| [cli-05](cli-05) | CLI-05, CLI-04 | 26 of 26 the same as stock (21 CLI-05 cases and 5 handler-context cases); verdicts in `run.txt` (the record names `summary.txt`, which this tool does not write) |
| [cli-02](cli-02) | CLI-02 | init, migrate and a custom command: one owner, one execution in the started process, no PATH recursion; refused at the handoff limit |
| [env-01](env-01) | ENV-01 | the two benches are the same on disk, permissions included; output differs only where documented, and in git's progress counter |
| [cli-06-sigint](cli-06-sigint) | CLI-06 | SIGINT to a running command: both exit 1, no process left |

All runs: Linux aarch64 (Docker, linuxkit kernel), 2026-12-19. Status in each record is
"candidate" until the owner signs it off; see `requirements/g1-results.md`.
