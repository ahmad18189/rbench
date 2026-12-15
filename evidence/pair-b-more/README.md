# The smaller Bench commands, compared with stock Bench

Run on 15 Dec 2026 in the dev container (Linux arm64), stock Bench 5.31.1 against rbench, on a
throwaway bench with Frappe 16.66.0. One run each.

## What was run

`tools/pair-b-more <stock bench> <rbench> <bench> <out>` puts the bench back to the same state
before every command, runs it with one tool, and saves what the command is meant to change; then
the same with the other tool. Compared for each case: success or failure, and the saved state.
Output is compared too where the script says `yes`.

`summary.txt` is the result: 47 cases the same, 0 different, and 2 cases that are run with rbench
only because stock crashes (`config set-common-config` with a URL value) or deletes a bench that
has sites (`drop` from another folder).

`../pair-b-more-apps` holds the cases that need more than a file comparison:

| Case | Stock | rbench | Compared |
| --- | --- | --- | --- |
| `new-app Trial-App` | exit 0 | exit 0 | apps.txt, apps folder, installed package, file count, apps.json: same |
| `remove-app trial_app` | exit 0 | exit 0 | same, incl. the archived folder name |
| `new-app trial_app --no-git` | exit 0 | exit 0 | same, no `.git` in either |
| `rm trial_app --no-backup` | exit 0 | exit 0 | same |
| `remove frappe`, `remove-app ghost` | exit 1 | exit 1 | both refuse |
| `backup-all-sites` (two sites) | exit 0, one new backup per site | exit 0, one new backup per site | counts |
| `migrate-env python3.14` | exit 0 | exit 0 | interpreter, `import frappe`, one archived environment: same |
| `migrate-env python3.14 --no-backup` | exit 1, environment untouched | exit 0, rebuilt, nothing archived | differs on purpose |
| `migrate-env env/bin/python` | exit 1, bench left without an environment | exit 1, nothing changed | differs on purpose |
| `migrate-env /usr/bin/python3.13` | exit 1, bench left on 3.13 without frappe | exit 1, old environment put back | differs on purpose |

## Not covered

- `switch-to-branch --upgrade` across a major version, and `switch-to-develop` on a repository that
  has a `develop` branch (the local mirror has none; both tools fail the same way).
- `validate-dependencies` on a bench that fails the check.
- `completions`, `disable-production`, `retry-upgrade`: different from stock by design, tried with
  rbench only. The root commands `disable-production` prints were not run.
- `remove-app` on a bench with sites was tried with rbench only (it refused while the demo site had
  the app installed).
- Linux x86-64, the SRS target.
