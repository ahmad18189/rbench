# ENV-04: the Python environment and an incompatible wheel

Run on 16 Dec 2026 in the dev container (Linux arm64). One run of each script.

## Locked versions (`locked/`)

`tools/env04-locked <rbench> <work dir> <out dir> <python-lock.txt> <wheel-tags.txt>` builds a
bench with rbench only (`init`, then `get-app` for ERPNext, HRMS and CRM at the pinned commits)
and compares its Python packages with the stock-built baseline.

Result (`locked/summary.txt`): all 231 distributions and all 231 wheel tags (interpreter, ABI and
platform) are the same as in `baseline/`, and the four apps import.

The build was given the baseline lock as a constraints file through `UV_CONSTRAINT`, which the
installer both tools use (uv) reads. Without it the result depends on the day: the apps do not pin
their transitive dependencies, and a bench rbench built one day earlier had `multidict` 7.2.1
where the baseline has 7.3.0. That is true of stock Bench as well. rbench has no option of its own
for a lock; the environment variable is the way, and the manual says so.

## An incompatible wheel (this folder)

`tools/env04-wheel <stock bench> <rbench> <bench> <site> <out dir>` runs three cases with stock
Bench 5.31.1 and with rbench on the same bench (Frappe, ERPNext, CRM, HRMS and one site), resetting
in between, and records the exit status and the state afterwards.

| Case | Exit | Installed packages | `apps.txt` | `import frappe` | Framework command on the site | Stock and rbench |
| --- | --- | --- | --- | --- | --- | --- |
| `pip install` of a wheel tagged `cp39-cp39-win_amd64` | 1 | unchanged | unchanged | works | runs | same |
| `pip install` of a compatible wheel (control) | 0 | the wheel added | unchanged | works | runs | same |
| `get-app` of an app whose only dependency exists only as that incompatible wheel | 167 | unchanged | unchanged | works | runs | same |

Result (`summary.txt`): 9 checks passed, 0 failed; the three cases ended in the same state with
both tools. After a failed `get-app` the app's folder stays in `apps/` with both tools (it is not in
`apps.txt` and not installed); remove it with `rm -rf apps/NAME` or fix the dependency and run
`rbench setup requirements`.

Not covered: a wheel that installs but fails at import (a wrong native library), `setup
requirements --dev` and `setup env`, which rbench refuses, an incompatible JS package, and Linux
x86-64.
