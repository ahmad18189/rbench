# The `init` and `get-app` options, stock Bench and rbench side by side, 2026-12-15

The eleven options rbench used to refuse (`--dev`, `--apps_path`, `--clone-from`, `--install-app`,
`--ignore-exist`, `--overwrite`, `--soft-link`, `--resolve-deps`, `--init-bench`, `--cache-key`,
`--compress-artifacts`) against the same options in Bench 5.31.1 (ENV-01, ENV-03, ENV-04).

## Inputs

- Stock Bench 5.31.1 and Frappe 16.66.0 at the commits in `baseline.json`, Frappe cloned from a
  local mirror. `rbench` was a debug build of the tree this folder was committed with.
- Dev container, Linux arm64 (not the specification's x86-64), Python 3.14.11, Node 24, Redis 8.0.2,
  git 2.47.3, uv.
- Small made-up apps written by the tool (`rb_alpha` .. `rb_epsilon`) stand in for real apps. A
  `git daemon` on 127.0.0.1 serves them where a URL is needed. `--resolve-deps`, `--init-bench` and
  the short-name case reach GitHub (`frappe/payments`, `frappe/frappe`), as the reference does.

## Method

`tools/pair-b-options` gives each tool its own folder and its own home folder per scenario, runs the
same commands with both, and compares stdout, stderr and exit status of every step, then what was
left behind: `Procfile`, `patches.txt`, `apps.txt`, `apps.json`, `common_site_config.json`, the
layout to depth 2, every app's commit, branch, remotes, shallowness, cleanliness and tracked-file
hash (or link target), the installed Python packages, `archived/apps`, and the names and member
lists of the cache files.

Normalised on both sides alike: folders, yarn's timing, today's date, md5 sums, sizes, timestamps,
git's "Updating files" progress lines; the rows of an `app-cache` listing are compared sorted.
Stock Bench's three lines about restarting supervisor after an install are left out of the stdout
comparison (rbench does not do that, see [docs/cli-differences.md](../../docs/cli-differences.md));
the transcripts keep them.

Each scenario folder holds `stock.txt`, `rbench.txt` (every step's argv, exit status, stdout,
stderr) and the two state snapshots. `summary.json` has the verdict for every step and snapshot.

## Result

46 steps: 31 the same, 15 different on purpose, none different without a reason. Every snapshot was
the same except the six that follow from those steps.

| Option | Same in both (exit status, stdout, stderr, state) | Different on purpose |
| --- | --- | --- |
| `init --dev` | `developer_mode` in the config; development packages of frappe at `init` and of an app at `get-app` | |
| `init --apps_path` | two apps from a JSON file, one with a branch, one without | |
| `init --install-app` | the app is fetched on frappe's branch | |
| `init --ignore-exist` | on a folder that exists and holds a file | when `apps/frappe` is there: stock stops with a traceback, rbench keeps it and goes on |
| `init --clone-from` | bench on disk after `init . --clone-from` of a bench holding frappe only (apps, files, layout, packages, assets built) | stdout there (stock builds assets twice); `--skip-assets` (stock builds anyway); a source with two apps (stock fails); any path but `.` (stock exits 167). rbench completed all four |
| `get-app --overwrite` | for a `git://` source: archived to `archived/apps/<app>-<date>`, cloned on the new branch, installed | for a path: stock archives the app, then fails to clone it from github.com; rbench clones it from the path. Without the option: stock prompts, rbench refuses |
| `get-app --soft-link` | link, install from the real folder, `apps.json`; again with `--overwrite` | without `--overwrite` on an existing link: as above |
| `get-app --cache-key` | storing (with the `node_modules` of a Vite sub-folder dropped), `app-cache` listing, taking the app out in a second bench, a key longer than ten characters, a damaged file (dropped, cloned, stored again) | a cache hit for an app that is in the bench: stock deletes the folder, rbench refuses, or with `--overwrite` archives it |
| `get-app --compress-artifacts` | `.tgz` stored, listed as compressed, taken out in a second bench | |
| `get-app --resolve-deps` | plan printed, `frappe/payments` cloned from GitHub and installed first, then the app; `required` in `apps.json` | run again with both apps installed: stock stops with a traceback, rbench keeps them and says so |
| `get-app --init-bench` | bench on disk: files, layout, both apps, packages, assets built, crontab line (apart from the executable) | stdout: rbench announces the crontab line, and asset file names carry a hash of the folder. The refusal without the option is the same sentence, on stderr instead of stdout |

Also compared:

- **Cache files cross over.** Stock Bench took `rb_alpha` (tar) and `rb_delta` (tgz) out of a cache
  rbench had filled, and rbench took them out of a cache stock Bench had filled: same output, same
  bench (`cache-exchange`).
- **A short name.** `get-app payments` found the app under the frappe account and installed it the
  same way with both; a name that exists nowhere gives the same sentence, with a traceback in stock.

## What this does not show

- One run per scenario, on Linux arm64, no reviewer. Under QA-04 this is not a pass.
- Made-up apps with no JavaScript build of their own, one small real app (`payments`). ERPNext, CRM
  and HRMS were not fetched with these options; `--resolve-deps` on HRMS (which names ERPNext) was
  not tried.
- `init --clone-from` leaves the same bench as stock only in the one form in which stock works.
  For the other three forms there is nothing to compare rbench's result with.
- Twice before the recorded run of `init-clone-from`, and once for `init-bench`, stock's asset build
  was killed by the container's memory limit (exit 137) while other containers were busy; those
  runs were discarded and the scenario repeated alone. The recorded transcripts have no kill.
- Not tried with either tool: `--apps_path` as a URL, `--clone-from` with a bench that has
  `node_modules` at its top, `--cache-key` together with `--init-bench`, name tags with `@tag`,
  ssh URLs, a cache archive with links pointing outside it (unit test only), `BENCH_DISABLE_UV`.
- Tried with rbench only: the refusals of `--soft-link` with a URL, of `--resolve-deps` with
  `--cache-key` and of `--overwrite` on an app's own folder (unit tests). The message for a
  `file://` URL that is not there was not tried.
- Failure paths (network loss, failed install, interrupted clone) were not exercised.
