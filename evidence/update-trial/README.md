# Update trial

`tools/update-trial` builds a bench with two sites (`one.localhost`, `two.localhost`), Frappe
16.66.0 and a tiny app, `trialapp`, whose upstream repository the script controls. Each case
publishes a new commit of `trialapp` containing a patch that inserts one ToDo, then runs
`rbench update` and checks the result.

Result of the recorded run: **29 passed, 0 failed** (Linux x86-64, dev container, 24 Dec 2026).

| Case | SRS | What was done | What was checked | Transcript |
| --- | --- | --- | --- | --- |
| A | UPD-01 | `update --dry-run` | exit 0; code, config and journal untouched | `a-dry-run.txt` |
| B | UPD-01 | `update` with an uncommitted change in the app | non-zero exit; no maintenance mode, no journal, code not moved | `b-dirty.txt` |
| B | UPD-02 | `--build --reset`; `--patch --no-backup` | both refused with exit 2 | `b-combination.txt`, `b-no-backup.txt` |
| C | UPD-04 | normal `update` | exit 0; app at the upstream commit; patch ran once per site; maintenance settings as before; journal finished; a backup per site | `c-success.txt` |
| D | UPD-05 | patch made to fail on site two only | non-zero exit; journal: site one done, site two failed; maintenance mode on; site one has the patch, site two does not; a new update is refused | `d-fail-site-two.txt`, `d-status.txt`, `d-second-update.txt` |
| D | UPD-05 | cause removed, `update --resume` | exit 0; patch exactly once per site; maintenance off; journal finished | `d-resume.txt` |
| E | UPD-06 | `update` killed (SIGKILL to its process group) during the build, after both migrations | maintenance mode still on | `e-killed.txt` |
| E | UPD-06 | `update --resume` from a new shell | exit 0; migrations not repeated (patch once per site); journal finished | `e-resume.txt` |
| F | UPD-05 | requirements step made to fail, before any migration | non-zero exit; code back at the old commit; maintenance settings restored; journal `rolled_back`; sites still answer | `f-auto-rollback.txt` |

The `op-*.json` files are the journals of the runs.

## What this does not show

- The files here are from one run on one machine, with no independent review. No UPD requirement is marked passed.
- There is no comparison with stock Bench here: stock `bench update` has no journal, resume or
  rollback to compare against. The differences are listed in `docs/cli-differences.md`.
- One small app and two sites. ERPNext was not updated through this path.
- UPD-03 is only partly covered: a second update is refused and maintenance settings are restored,
  but concurrent web requests, workers and scheduler activity during the update were not exercised.
- The kill was tried at one point (during the build). Kills during a migration or a pull were not.
- Rollback returns code and config. It does not restore a migrated site's database.
- Supervisor and systemd restarts were not exercised.

## Earlier runs

Four earlier runs were not valid and are not kept: one found a real fault (untracked files were
treated as uncommitted changes; fixed), one failed in setup because a database user from an earlier
run was left behind (script fixed), one ran out of memory because other work was using the
container, and one had a wrong check in the script (a count of 0 prints nothing).

The first valid run, on 15 Dec 2026 (Linux arm64), also gave 29 passed, 0 failed. Its files are in
the history of this folder. The same day `get-app` was rewritten and the trial was not run again
until 23 Dec 2026, when it failed in setup: for a repository folder ending in `.git` on this machine,
`rbench` looked for the app in `apps/upstream.git`, while `git clone` had made `apps/upstream`. That
is fixed, with a unit test, and the run recorded here is the first one after the fix.
