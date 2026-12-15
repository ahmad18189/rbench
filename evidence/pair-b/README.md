# Pair B run, 2026-12-15

Pair B (SRS p.3): Rust CLI on stock Frappe. It establishes CLI compatibility and dispatch only.

## Inputs

| Item | Value |
| --- | --- |
| Reference CLI | frappe-bench 5.31.1 from PyPI |
| Candidate CLI | `rbench` 0.1.0, debug build of this working tree (uncommitted) |
| Framework | stock Frappe 16.66.0 at `e3c5247fffaa20697c84d6acbda7e3d493c01d21` |
| Site | `trial.localhost`, created with the reference CLI, only `frappe` installed |
| Platform | dev container, Linux aarch64, CPython 3.14.11, Node 24, MariaDB 11.8.9 |

Both CLIs ran against the same bench directory and the same site, one after the other, reference
first. Not pinned: container image digests, Redis, JS and Python transitive dependencies.

## Method

`tools/pair-b-compare` runs each case through both executables with the same working directory,
environment and argument vector, and compares stdout, stderr and exit status byte for byte with no
normalisation. Transcripts are the `*.txt` files here; `summary.json` has the argument vectors.
`tools/pair-b-interrupt` sends SIGINT to the process group of a running `execute` call.

## Result

16 of 16 cases identical in stdout, stderr and exit status.

| Case | Requirement | Exit (stock / rbench) |
| --- | --- | --- |
| `list-apps` from the bench root, `sites/` and an app directory | CLI-01 | 0 / 0 |
| `version` | CLI-03 | 0 / 0 |
| `--site all` | CLI-04 | 0 / 0 |
| `FRAPPE_SITE` only | CLI-04 | 0 / 0 |
| `--site` given while `FRAPPE_SITE` names another site | CLI-04 | 0 / 0 |
| no site selected (empty output, nothing guessed) | CLI-04 | 0 / 0 |
| unknown site | CLI-04 | 2 / 2 |
| unknown command | CLI-02 | 2 / 2 |
| `frappe` app name in first position | CLI-05 | 2 / 2 |
| `--verbose` before the command | CLI-06 | 0 / 0 |
| `execute frappe.ping` | CLI-06 | 0 / 0 |
| `execute` with spaces, Arabic and Turkish text in a JSON argument | CLI-06 | 0 / 0 |
| `execute` of a function that raises | CLI-06 | 1 / 1 |
| `migrate` | CLI-02 | 0 / 0 |

Interrupt: both CLIs were running when signalled, both exited 1 within a second, neither left a
process in its group.

## What this does not show

- No Bench operation (`init`, `get-app`, `update`, `start`, ...): rbench implements none.
- No app other than `frappe`, so no third-party Click command, duplicate names or broken imports (CLI-05).
- No interactive prompt, redirected stdin or `--help` comparison (CLI-06).
- `migrate` ran second on an already migrated site, so it compared a no-op.
- Not the SRS profile (x86-64), one run, no reviewer. Under QA-04 this is not a pass.
