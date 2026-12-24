# Deliberate differences between `rbench` and Bench 5.31.1

Everything not listed here is meant to behave as the reference does. The `rbench` column describes
what the code does; most entries were observed in the runs recorded under `evidence/`. The Bench
column comes from those runs where both tools were run, and otherwise from reading the pinned Bench
5.31.1 source (commit `660bc289`).

Counts: Bench 5.31.1 registers 39 top-level commands under 42 names (`get` is a second name for
`get-app`; `rm` and `remove` for `remove-app`). `rbench` runs 35 of the 39 itself and refuses 4.
Bench's `setup` group has 24 subcommands; `rbench` has 11 (`supervisor`, `nginx`, `production`,
`redis`, `backups`, `procfile`, `config`, `requirements`, `add-domain`, `remove-domain`,
`sync-domains`) and refuses the other 13.

| Situation | Bench 5.31.1 | `rbench` | Why |
| --- | --- | --- | --- |
| `init` on a path that exists | prints `ERROR: Bench instance already exists`, exit 0 | same message on stderr, exit 1 | A failed operation must not report success to scripts |
| `get-app` for an app whose folder exists | asks whether to overwrite it, then whether to reinstall it; aborts without a terminal | refuses, exit 1, changes nothing; `--overwrite` moves the folder to `archived/apps` and fetches the app again | No prompts; nothing is replaced unless asked |
| `init` step fails | asks whether to delete the partial bench | leaves it in place and says so, exit 1 | Rollback belongs with the journaled operations (UPD); nothing is deleted implicitly |
| `init` adding the backup job | adds the line to the crontab silently | adds the same line and prints it | It is a change outside the bench folder |
| `init` without `redis-server` or `crontab` installed | fails part-way, leaving a partial bench | refuses before creating anything, naming the option that skips it | Fail before changing anything |
| Command in the backup job | the `bench` executable that ran `init` | the `rbench` executable that ran `init` | Same rule, different tool |
| `get-app --overwrite` for a source on this machine (a path or a `file://` URL) | moves the app to `archived/apps`, then tries to clone `https://github.com/<path>.git` and fails, leaving the bench without the app (`bench:bench/app.py:228-229`, `150-158`) | clones from the path again | Do what the option says |
| `get-app --overwrite` naming the app's own folder in the bench | archives the folder, then has nothing to clone | refuses before changing anything | Fail before changing anything |
| `get-app` with a relative path to a folder | found from the current folder, then cloned or linked from inside `apps/`, where the path points elsewhere | found and fetched from the current folder | One meaning for one path |
| `get-app --soft-link` with a URL or a folder that is not there | makes a link that points nowhere, then fails to install | refuses, exit 2 | Fail before changing anything |
| `get-app --cache-key` when the cache has the app and its folder exists | deletes the folder and extracts the cached one (`bench:bench/app.py:368-370`) | refuses without `--overwrite`; with it, moves the folder to `archived/apps` first | Nothing deleted implicitly |
| `get-app --cache-key --init-bench` outside a bench | extracts the cached app into `./apps` of the current folder before the bench exists | extracts into the bench it creates | Not tried with either tool |
| `get-app` for a bare repository on this machine (`file:///srv/app.git`) | stops with a traceback (`bench:bench/app.py`, `setup_details`) | clones it into the folder `git clone` names, `apps/app` | The repository is on the machine |
| `get-app file:///no/such/folder` | looks the URL up on GitHub as an app name | says the folder does not exist | Readable failure |
| `get-app --resolve-deps` when an app in the plan is already in the bench | stops with a traceback while recording it, or asks whether to replace it (`bench:bench/app.py:851-858`) | keeps the installed app, says so, goes on with the rest | No prompts; nothing replaced unless asked |
| `get-app --resolve-deps` for an app given as an absolute path | takes the path for an app in the bench and asks GitHub for its hooks, finds none, installs no dependencies (`bench:bench/app.py:93-96`, `280-290`) | reads `required_apps` from the app's own `hooks.py` | The file is on the machine |
| `get-app --resolve-deps`, local app with no `required_apps` line, or two apps that require each other | Python error | no dependencies; each app once | Readable outcome |
| GitHub lookups for `--resolve-deps` and short app names | GitHub API, then github.com when the API refuses | github.com and raw.githubusercontent.com | Same answers without the API's rate limit |
| `get-app --resolve-deps` with `--cache-key` or `--soft-link` | accepted; the cache is never written and a cached app meets the prompt above | refused, exit 2 | The combination cannot do what it says |
| `get-app` outside a bench without `--init-bench` | the message on stdout, exit 1 | the same message on stderr, exit 1 | Errors go to stderr |
| `init --ignore-exist` when `apps/frappe` is already there | stops with a traceback (it installs frappe from a path relative to the wrong folder, `bench:bench/bench.py:364-394`), then asks whether to delete the bench | installs frappe's Python package again, keeps the folder, rewrites config, Procfile and patches.txt | Repair an existing bench without replacing its apps |
| `init --clone-from` into any path but `.` | installs the copied apps into the current folder instead of the new bench and exits 167 (`bench:bench/utils/bench.py:557`) | installs them into the new bench | Do what the option says |
| `init --clone-from` and assets | builds assets after each copied app, also with `--skip-assets`; with more than one app the first build fails | builds once at the end, not at all with `--skip-assets` | Do what the options say |
| `init --apps_path` or `--clone-from` naming something unusable | found after the environment is built | found before anything is created | Fail before changing anything |
| Invalid `--frappe-branch` | detected after the skeleton is written | detected before anything is created | Fail before changing the disk |
| Package name of an app | pyproject.toml, then setup.cfg, then setup.py | pyproject.toml only | The three v16 apps use pyproject.toml |
| Supervisor reload after `get-app` | runs `supervisorctl restart` if present, possibly with sudo | not done | Service control is not implemented; rbench never calls sudo |
| PyPI update check at exit | contacts pypi.org | not done | No network access outside the requested operation |
| `start` | execs honcho with the Procfile | runs the Procfile itself; a leading `bench` in each Procfile command is pointed at the running `rbench` executable | No Python process manager, and no dependency on a `bench` on PATH |
| `start` while the bench is already started | starts a second set, which fails on the ports | refuses, exit 1 | One manager per bench, tracked in `config/pids/rbench-start.pid` |
| `restart` on a development bench | does nothing unless overmind is running, exit 0 | restarts the processes of the running `rbench start` (`--web`: web only) | Useful restart without supervisor |
| `restart` with nothing to restart | silent, exit 0 | says so, exit 1 | A restart that restarted nothing is a failure |
| `restart` needing privileges | re-runs `supervisorctl` and `systemctl` under `sudo` | never calls sudo; prints the exact command to run | Privilege escalation stays with the operator |
| `setup production` and root | must run under sudo; installs ansible, nginx, supervisor, fail2ban; links files into `/etc`; reloads services | writes the two files, prints the commands that need root, installs nothing | rbench never calls sudo and does not install system packages |
| `setup production` with an nginx problem | writes `supervisor.conf` and changes the config, then fails | finds the problem first and writes nothing | Fail before changing anything |
| `setup supervisor` / `setup nginx` when the file exists | asks at a prompt | keeps the file unless `--yes` | No prompts in a tool that must run unattended |
| `setup supervisor` without `supervisorctl` | refuses | writes the file | Writing a file does not need supervisor installed |
| `setup supervisor` without `redis-server` | writes `command=None ...` | refuses, naming `--skip-redis` | A config that cannot start is not written |
| Program in `supervisor.conf` | `which bench` | the `rbench` that ran the command | Same rule, different tool |
| 502 page in `nginx.conf` | inside the installed Bench package | `config/502.html` in the bench | rbench has no package folder |
| Port conflict in `setup nginx` | Python traceback, exit 1 | one message naming the port and sites, exit 1 | Same outcome, readable |
| `allow_rate_limiting` in `setup nginx` | crashes (hashing a str) | refuses, says it is not supported | Fail visibly |
| supervisord permissions check | reads `supervisord.conf` and prints advice | prints the same two settings every time | Not parsing a root-owned file |
| `update` checks | backs up first, then finds the uncommitted changes and stops | all checks (uncommitted changes, branch, backup folder, major version) run before anything is changed | SRS UPD-01: fail closed before changing code |
| `update` option combinations | accepts any combination | refuses `--reset` or `--apps` without a pull, and `--no-backup` with a migration unless `--force`; exit 2 | SRS UPD-02 |
| `update` record | none | a journal per update in `logs/rbench-update`, with one operation ID and the state of every step | SRS UPD-04, UPD-05 |
| `update` failing before a migration | stops where it is, maintenance mode left on | undoes itself: old commits, packages, config | Nothing irreversible has happened yet, so return to the start |
| `update` failing during or after a migration | stops where it is, maintenance mode left on, no record of how far it got | stays in maintenance mode, names the failed step and site, offers `--resume` and `--rollback` | SRS UPD-05, UPD-06 |
| `update --rollback` after a site was migrated | no rollback command | returns the apps to the old commits, reinstalls their requirements and rebuilds if those steps had started; does not touch any database. The migrated sites are named, the bench stays in maintenance mode, and for each one the backup file this update took is printed as a ready `restore` command. Running that restore is left to the operator | A schema change cannot be undone by moving code; restoring data is the operator's decision |
| `update` and maintenance settings | writes `maintenance_mode` and `pause_scheduler` as 0 at the end | restores the values from before the update | SRS UPD-03: restore the original pause state |
| Two updates at once | not prevented | second one refused | SRS UPD-03: one owner |
| `update --restart-systemd` | runs `sudo systemctl` | prints the command | rbench never calls sudo |
| Untracked files in an app | block the update | ignored; only changes to tracked files block | Caches and build output are not local changes |
| `config set-common-config` with a value Python cannot parse (`redis://h:1`) | stops with a SyntaxError, writes nothing | stores it as text | A URL is a normal config value |
| `set-nginx-port`, `set-ssl-certificate`, `set-ssl-key` when `config/nginx.conf` exists | asks whether to overwrite it | keeps it and names the command that regenerates it | No prompt in the middle of a setter; `rbench setup nginx --yes` is explicit |
| `remote-urls` | prints the URL as a Python bytes literal, `b'https://...'` | prints the URL | The literal is an accident of the reference |
| `switch-to-branch` on several apps | checks and switches app by app, so a refusal on a later app leaves earlier ones switched | fetches and checks every app, then switches | Refuse before changing anything |
| `switch-to-branch` with uncommitted changes in an app | discards them (`git checkout -f`) | refuses | Local work is not thrown away silently |
| `switch-to-branch --upgrade` across a major version | installs requirements, backs up, migrates and builds straight away | switches, then names `rbench update --requirements --patch --build` | The migration goes through the journaled update, which can resume and roll back |
| `remove-app` when a site uses the app | `ERROR: Cannot remove, app is installed on site: SITE` and a Python traceback, exit 1 (`bench:bench/utils/bench.py:648-650`) | `Cannot remove, app is installed on site: SITE. Nothing was removed.` and the `uninstall-app` command to run first, exit 1 | Same outcome and site named; readable (ENV-03) |
| `remove-app` when it cannot tell which sites use the app | falls back to another check, then removes | refuses unless `--force` | Not knowing is not the same as not installed |
| After `remove-app`, `new-app` | restarts supervisor or systemd, possibly with sudo | names `rbench restart` | rbench never calls sudo |
| `migrate-env` when the new environment cannot be built | bench is left without a working environment | the old environment is put back | Tried with Python 3.13, which Frappe 16 rejects |
| `migrate-env --no-backup` | fails, because the old environment is still in the way | rebuilds, then deletes the old environment | Do what the option says |
| `migrate-env env/bin/python` (relative path into the bench's own environment) | not detected; the bench loses its environment | refused | The interpreter is about to be deleted |
| `drop PATH` for a bench that has sites, run from another folder | deletes it (sites are looked for relative to the current folder, `bench:bench/bench.py:101`) | refuses from any folder | A bench with sites is never dropped |
| `disable-production` | removes links in `/etc` and reloads services with sudo | prints those commands | rbench never calls sudo |
| `completions` | writes the script and edits the shell profile after a prompt | writes the script and prints the line; edits the profile only with `--yes` | No prompt; no silent change to a profile |
| `retry-upgrade` | pulls, migrates and builds again from the start | continues the journal of the last unfinished update | Same as `update --resume` |
| `validate-dependencies` with a version rule other than `>= > <= < == !=` | evaluated | refused, says it cannot check it | Fail visibly instead of guessing |
| `install`, `renew-lets-encrypt`, `download-translations`, `src` | implemented | refused with the reason, exit 2 | Need root or ansible, or have no meaning for a single executable; the downloader is not built |
| Writing `common_site_config.json` or a `site_config.json` | Bench's own setters rewrite the file in place with no lock | every rbench setter takes the lock Frappe's `set-config` takes (`config/site_config.lock`, `sites/<site>/locks/site_config.lock`) and replaces the file in one step | SRS ENV-06: concurrent writers must not lose each other's keys, and a reader must never see half a file |
| `setup procfile` when a Procfile exists | asks whether to overwrite | keeps it unless `--yes` | No prompt; the same rule as the other generated files |
| `setup add-domain`, `remove-domain`, `sync-domains` without `--site` | asks at a prompt | refused, exit 2 | No prompt |
| `setup requirements --dev`, `setup env`, `setup socketio`, `setup manager` | implemented | refused, exit 2 | Not implemented |
| `setup sudoers`, `fonts`, `firewall`, `ssh-port`, `fail2ban`, `lets-encrypt`, `wildcard-ssl`, `systemd`, `role`, `reload-nginx` | implemented, with sudo | refused, exit 2 | Need root; rbench never calls sudo |
| Hints | none | extra `rbench: hint:` lines on stderr when stderr is a terminal (`RBENCH_HINTS=1`/`0` forces it) | Guidance for operators; piped and scripted output is unchanged |
| `--help`, `--version` | Bench's own text | rbench's own text; `--version` shows rbench's version and the Bench version it targets on separate lines | Identifies the implementation (SRS CLI-01); command help, `version` and the framework's help are unchanged (`evidence/qa/pair-b`) |
| A framework command (`--site X list-apps`, `migrate`) outside any bench | prints `WARN: Command not being executed in bench directory` on stdout, then fails on its own options (`No such option: --site`), exit 2 | refused on stderr, naming the folder and what a bench needs, exit 1 | SRS CLI-01 asks for an actionable failure; nothing is run (`evidence/qa/pair-b`, cases `outside-*`) |

## Commands rbench adds under `self`

Kept under `self` so they cannot shadow a framework or app command. Two of them overlap with
something that already exists, and are not replacements for it:

- Frappe has its own `doctor`, which reports on background workers. `rbench --site NAME doctor`
  still runs it. `rbench self doctor` checks the bench instead (see the table).
- Stock Bench has `bench completions --bash|--zsh`, and `rbench completions` is `rbench`'s version
  of that command (see the table above). `rbench self completion` only prints the script.

| Command | What it does |
| --- | --- |
| `rbench self inspect [--site S]` | Prints the resolved bench, apps, sites and site selection as JSON. Read-only. |
| `rbench self assets [--write] [--check] [--json]` | Lists what the asset builds left: every bundle in `assets.json`, each app frontend's `index.html` and the files it loads, with digests. Exit 1 if a named file is missing; a warning if an app has a build script and no built frontend. `--write` records it as `sites/assets/rbench-manifest.json` (the one file rbench adds under `sites/assets`), `--check` compares the disk with that record. Runs no build. |
| `rbench self adopt [--json]` | Looks at an existing bench before rbench is used on it: edited apps, apps on no branch, the Python environment, a release bench, supervisor or systemd setup, custom Procfile entries, config keys that are not Bench's own. Lists what would make an rbench operation refuse. Read-only; exit 1 if there is a blocker. |
| `rbench self doctor [--json]` | Checks that the bench's Python interpreter runs; that git, node, yarn, uv, pkg-config and `file` are on PATH; JSON syntax of the common and site configs; that the database port and the two Redis ports accept a TCP connection (no login is attempted); apps against apps.txt; the default site; disk space; write permissions; running as root. It does not check installed Python packages. Each problem comes with a fix. Read-only; exit 1 if anything failed. |
| `rbench self completion bash\|zsh` | Prints a tab-completion script. Completes commands, site names after `--site`, and options of `init`/`get-app`. |
| `rbench self refresh-commands` | Rebuilds the command list completion uses (`config/rbench-commands.json`). It refreshes by itself when apps.txt changes. |
