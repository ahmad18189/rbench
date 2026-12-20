# rbench manual

`rbench` is the Rust command-line tool that stands in for Bench. It builds a bench, fetches apps,
runs the bench's processes, and passes every framework and app command (`migrate`, `new-site`,
`backup`, ...) to Frappe unchanged.

This manual covers what works today. It is an early build: read [Limits](#limits) before relying on it.

**Contents**

1. [Before you start](#before-you-start)
2. [Install rbench](#install-rbench)
3. [Create a bench](#create-a-bench)
4. [Add an app](#add-an-app)
5. [Create a site and run framework commands](#create-a-site-and-run-framework-commands)
6. [Run the bench](#run-the-bench)
7. [Restart](#restart)
8. [Update the bench](#update-the-bench)
9. [Set up production](#set-up-production)
10. [Use rbench on a bench you already have](#use-rbench-on-a-bench-you-already-have)
11. [Check the bench's health](#check-the-benchs-health)
12. [Inspect what rbench resolved](#inspect-what-rbench-resolved)
13. [Tab completion](#tab-completion)
14. [Change how it looks](#change-how-it-looks)
15. [Hints and errors](#hints-and-errors)
16. [Command reference](#command-reference)
17. [Files rbench writes](#files-rbench-writes)
18. [Limits](#limits)
19. [Where to read more](#where-to-read-more)

All pictures are real output, captured in the project's dev container on a bench with Frappe 16.66.0
and ERPNext 16.63.0. [How the pictures are made](#how-the-pictures-are-made) is at the end.

## Before you start

`rbench` drives the same tools Bench does, so they must be installed:

| Needed | Version used here | Why |
| --- | --- | --- |
| Python | 3.14 | Frappe and the apps run on it |
| Node.js and yarn | 24 and 1.22 | Building and watching assets, the realtime server |
| MariaDB | 11.8 | The sites' databases |
| Redis | any current | Cache and job queue |
| git, [uv](https://docs.astral.sh/uv/), pkg-config | current | Fetching apps and installing their Python packages |

The project's [Docker setup](development.md#docker) provides all of them:

```bash
docker compose up -d
```

```bash
docker compose exec dev bash
```

## Install rbench

Bench is installed with `pip install frappe-bench`, which puts a `bench` command in your user's
`~/.local/bin`. `rbench` is installed the same way, as one file:

```bash
tools/install
```

That builds a release copy and places it at `~/.local/bin/rbench`. It writes nothing else and needs
no root access. If `~/.local/bin` is not on your PATH yet, the script prints the line to add to your
shell profile. Run it again after pulling new code to upgrade.

![rbench --version](images/version.svg)

The command is named `rbench` on purpose: do not install it as `bench` on a real server.

After that, the workflow is the one Bench users know, with benches in your home folder:

| Step | Bench | rbench |
| --- | --- | --- |
| Install the tool | `pip install frappe-bench` | `tools/install` |
| Create a bench | `bench init ~/frappe-bench --frappe-branch version-16` | `rbench init ~/frappe-bench --frappe-branch version-16` |
| Go to it | `cd ~/frappe-bench` | same |
| Add an app | `bench get-app erpnext --branch version-16` | `rbench get-app --branch version-16 https://github.com/frappe/erpnext` |
| Create a site | `bench new-site mysite.localhost` | `rbench new-site mysite.localhost` |
| Run | `bench start` | `rbench start` |
| Update | `bench update` | `rbench update` |

Like Bench, `rbench` finds the bench from the folder you are in, so run it from inside the bench
(or any folder below it).

In the project's dev container, run `tools/install` once after the container is created. Benches
there are kept in `/benches`, because that folder survives when the container is recreated and the
home folder does not.

## Create a bench

`init` creates the folder layout, a Python environment, the config files and the Frappe app.

```bash
rbench init ~/frappe-bench --frappe-branch version-16
```

With no other options this does what `bench init` does, including two things outside the code:

- **Redis.** It writes `config/redis_cache.conf` and `config/redis_queue.conf` and adds both to the
  Procfile, so `rbench start` runs the bench's own Redis. This needs `redis-server` installed.
- **Backups.** It adds one line to your crontab that backs up every site every six hours, and prints
  that line. It is the only thing `init` changes outside the bench folder. This needs `crontab`.

If either tool is missing, `init` says so and creates nothing. When Redis already runs elsewhere, as
in the project's dev container, skip both. That is the command in the picture:

```bash
rbench init demo --frappe-branch version-16 --skip-redis-config-generation --skip-assets --no-backups
```

![rbench init](images/init.svg)

| Option | Meaning |
| --- | --- |
| `--frappe-path SRC` | Where to clone Frappe from. Default: `https://github.com/frappe/frappe.git` |
| `--frappe-branch B` (or `--version B`) | Branch or tag of Frappe |
| `--python EXE` | Interpreter for the environment. Default: `python3` |
| `--skip-redis-config-generation` | Do not write Redis configs or run Redis from the Procfile |
| `--no-backups` | Do not add the backup job to your crontab |
| `--skip-assets` | Do not build JS and CSS during init |
| `--no-procfile` | Do not write a Procfile |
| `--verbose` | Show the package installer's output |

In a side-by-side run with stock Bench, everything that was compared matched: the folder layout to
two levels, five generated files byte for byte, both apps' git state and the list of installed
Python packages ([evidence](../evidence/pair-b-ops/README.md)), and the Redis configs, Procfile and
crontab entry of a default `init` ([evidence](../evidence/pair-b-init-default/README.md)). That is
not a comparison of every file on disk.

## Add an app

Run `get-app` inside the bench. It clones the app into `apps/`, installs its Python and JS
packages, and records it in `sites/apps.txt`.

```bash
rbench get-app --branch version-16 https://github.com/frappe/erpnext
```

![rbench get-app](images/get-app.svg)

`get-app` fetches the app; it does not install it on a site. Use `install-app` or
`new-site --install-app` for that.

To get the same Python package versions on every machine, give the installer a constraints file.
`rbench` installs with uv, as Bench does, and uv reads `UV_CONSTRAINT`:

```bash
UV_CONSTRAINT=/path/to/constraints.txt rbench get-app URL
```

The apps do not pin all of their dependencies, so without this two installs on different days can
differ. After a build, `rbench self assets` shows whether every bundle and app frontend is whole.

## Create a site and run framework commands

Anything `rbench` does not own goes to Frappe exactly as typed, so the usual commands work:

```bash
rbench new-site demo.localhost --install-app erpnext
```

```bash
rbench --site demo.localhost migrate
```

![Listing apps on the new site](images/apps.svg)

Site selection follows Bench: `--site NAME` (or `--site all`), then the `FRAPPE_SITE` environment
variable, then `default_site` in `sites/common_site_config.json`.

All 99 framework and ERPNext commands were compared with stock Bench through `--help`, which shows
they are reachable with the same options, not that they work. 38 cases, covering 26 different
commands, were then executed on an ERPNext site: 32 identical in output and exit status, 2
differing only in a Python memory address, and 4 compared on exit status alone
([evidence](../evidence/pair-b-all/README.md)).

## Run the bench

`start` runs every process in the bench's `Procfile` and prints their output with a time and a
process name. Stock Bench needs a separate program (honcho) for this; `rbench` does it itself.

```bash
rbench start
```

![rbench start](images/start.svg)

Press Ctrl-C to stop. Every process gets a stop signal, and any still running after five seconds
is killed. If one process stops by itself, the others are stopped too and `rbench` exits with that
process's status.

![The site answering while rbench start runs](images/ping.svg)

A second `rbench start` on the same bench is refused, as the picture shows.

| Option | Meaning |
| --- | --- |
| `--no-dev` | Do not set `DEV_SERVER=true` for the processes |
| `--no-prefix` | Print output without the time and process name |
| `-c`, `--concurrency web=2,worker=3` | Run more than one copy of a process |
| `-p`, `--procfile FILE` | Use another Procfile |
| `-m`, `--man PROGRAM` | Hand over to another process manager instead |

This runs Frappe's development server. It is not a production setup.

### Open the site in a browser

The dev container publishes the web port on this machine as 8016 (set `RBENCH_WEB_PORT` to change
it) and realtime as 9016. In the bench you want to open, set the realtime port once:

```bash
rbench set-config -g -p socketio_port 9016
```

Then run `rbench start` and open `http://SITE:8016`, for example `http://demo.localhost:8016`.
Names ending in `.localhost` reach this machine without any hosts-file change.

## Restart

While `rbench start` is running, `restart` from another terminal replaces its processes without
stopping the manager. `--web` restarts only the web process.

```bash
rbench restart --web
```

![rbench restart](images/restart.svg)

On a server managed by supervisor, `restart` runs `supervisorctl restart` for the bench's groups
(covered by a unit test of group selection; not yet run against a real supervisor).
`rbench` itself does not call `sudo`: when more privileges are needed it prints the exact command
for you to run. If there is nothing to restart, it says so and exits with status 1.

## Update the bench

`rbench update` does what `bench update` does (back up, pull, install requirements, migrate every
site, build assets, reload), with three additions: every check that can refuse the update runs
before anything is changed, each step is written to a journal, and an update that fails or is
interrupted can be continued, or have its code and config put back. It does not undo a database
migration; see [If it fails](#update-the-bench) below.

See the plan first. This changes nothing:

```bash
rbench update --dry-run
```

![rbench update --dry-run](images/update-dry-run.svg)

Then run it:

```bash
rbench update
```

**Refused before anything changes.** Uncommitted changes in an app, an app on no branch, a backup
folder that cannot be written, a major version jump without `--force`, and option combinations that
make no sense all stop the update with nothing touched.

![Refusals](images/update-refused.svg)

**If it fails.** What happens depends on how far it got:

| Failure happens | What rbench does |
| --- | --- |
| Before any site is migrated | Undoes the update by itself: code back to the old commits, packages reinstalled, config restored |
| During or after a migration | Stops, keeps the bench in maintenance mode, and tells you the two ways out |

The two ways out are `rbench update --resume`, which continues from the failed step and never
repeats a step that finished, and `rbench update --rollback`, which returns the code to the old
commits. `rbench update --status` shows the journal at any time. A new update is refused while one
is unfinished.

![A failed update and its status](images/update-failed.svg)

Rollback returns code, not data: a site that was already migrated keeps its migrated database.
Rollback prints, for each such site, the `restore` command with the backup file this update took
at its start. Running it is your decision; the bench stays in maintenance mode until you do and
switch maintenance off.

If an update is refused because an app "has local changes" that you did not make, an asset build
probably rewrote a tracked file (ERPNext 16.63.0's `islands/yarn.lock` is one). Stock Bench
refuses too. Put the file back with `git -C apps/APP checkout -- FILE`, or update with `--reset`.

The same applies if the terminal is closed or the machine restarts in the middle: open a new shell
and run `rbench update --resume`.

This was tried on a real bench with two sites; see
[evidence/update-trial](../evidence/update-trial/README.md).

## Set up production

In production a bench runs under supervisor (which keeps the processes alive) behind nginx (which
serves files and passes requests on). `rbench setup` writes both configuration files:

```bash
rbench setup production frappe
```

`frappe` is the Linux user the bench runs as.

![rbench setup production](images/setup-production.svg)

The two files it writes, `config/supervisor.conf` and `config/nginx.conf`, are the same text stock
Bench writes for the same bench ([evidence](../evidence/pair-b-setup/README.md)).

The difference is the last step. `bench setup production` must be run with `sudo`: it installs
packages and links the files into `/etc` itself. `rbench` itself does not call `sudo` and installs nothing.
It prints the handful of commands that need root, and you run them after reading them.

| Command | Writes |
| --- | --- |
| `rbench setup supervisor [--user USER] [--skip-redis] [--yes]` | `config/supervisor.conf` |
| `rbench setup nginx [--logging none\|site\|combined] [--log_format NAME] [--yes]` | `config/nginx.conf` |
| `rbench setup production USER [--yes]` | both, then prints the root commands |
| `rbench setup redis` | the Redis config files |
| `rbench setup backups` | the backup job in your crontab |

An existing file is kept unless you pass `--yes`. Port conflicts between sites and a broken site
config are found before anything is written.

Each site gets a port unless `dns_multitenant` is set in `common_site_config.json`: the first site
gets 80, the rest 8001 and up, or the `nginx_port` from the site's own config. With
`dns_multitenant` every site is served on port 80 by its name, and sites with `ssl_certificate` and
`ssl_certificate_key` in their config on 443.

## Use rbench on a bench you already have

`rbench` works on a bench that Bench created; nothing has to be converted. Before the first
command, let it look:

```bash
cd ~/frappe-bench
rbench self adopt
```

It reads the bench and changes nothing. A `FAIL` line is something that would make an rbench
command refuse, most often an app with uncommitted changes or an app that is on no branch, and
the line under it says how to clear it. A `warn` line is something rbench does differently on this
bench, for example a supervisor setup (rbench prints the restart command; it never calls sudo) or
custom Procfile entries (they are run as written). Keys in `common_site_config.json` that are not
Bench's own are listed and kept as they are.

Your `bench` command keeps working next to `rbench`; both read the same files.

## Check the bench's health

`self doctor` checks the tools, the config, the database and Redis, the apps and sites, disk space
and permissions. It changes nothing. Its `frappe provider` line says which framework the bench
runs and from where: stock Frappe with its version, or RFrappe with its build and the Frappe
release it targets. It fails if two copies of `frappe` are installed in the environment.

```bash
rbench self doctor
```

![rbench self doctor on a healthy bench](images/doctor.svg)

Each problem comes with the fix, and the exit status is 1 when anything failed, so it can be used
in scripts and monitoring. Here Redis was stopped on purpose:

![rbench self doctor with Redis stopped](images/doctor-fail.svg)

`rbench self doctor --json` prints the same report as JSON.

Frappe has its own `doctor` command for background workers. It is still there:
`rbench --site NAME doctor`.

## Inspect what rbench resolved

`self inspect` shows which bench, interpreter, apps and sites `rbench` found, and which site a
command would act on. It writes nothing.

![rbench self inspect](images/inspect.svg)

## Tab completion

Add one line to your shell profile:

```bash
eval "$(rbench self completion bash)"
```

```bash
eval "$(rbench self completion zsh)"
```

Then Tab completes command names, site names after `--site`, and the options of `rbench`'s own
commands. Stock Bench has completion too (`bench completions --bash` or `--zsh`); `rbench
completions` is the matching command and writes the script to a file. The picture shows what each
Tab press offers:

![What Tab offers](images/completion.svg)

The command list is read from Frappe once and kept in `config/rbench-commands.json`. It refreshes
by itself when the list of apps changes; `rbench self refresh-commands` forces it.

Completion was tried in bash. The zsh script has only been checked for syntax.

## Change how it looks

On a terminal `rbench` shows a banner at the top of `--help` and `--version` and colours headings
in Rust orange. Output that goes to a file or another program is always plain.

![rbench self theme](images/theme.svg)

Settings live in `~/.config/rbench/config.toml` (or the file named by `RBENCH_CONFIG`):

```toml
[ui]
color = "auto"
banner = true
accent = "#CE422B"
tagline = "Rust Bench for Frappe"
```

| Setting | Values | Environment override |
| --- | --- | --- |
| `color` | `auto` (terminal only), `always`, `never` | `RBENCH_COLOR`, `NO_COLOR=1` |
| `banner` | `true`, `false` | `RBENCH_BANNER=1` or `0` |
| `accent` | a colour as `#RRGGBB` | |
| `tagline` | any text, shown under the name | |

A mistake in the file is reported and the defaults are used.

## Hints and errors

When you are at a terminal, `rbench` adds a `hint:` line for common mistakes. The original error
from Frappe is still printed, and scripts and pipes never see hints.

![Hints for a mistyped site, a mistyped option and a wrong folder](images/hints.svg)

Set `RBENCH_HINTS=0` to turn hints off, or `RBENCH_HINTS=1` to force them on.

Four Bench commands are not run by rbench. Each one says why, and nothing is changed:

![Commands rbench does not run](images/refused.svg)

| Exit status | Meaning |
| --- | --- |
| 0 | Done |
| 1 | The operation failed or could not start |
| 2 | Bad or unsupported invocation; nothing was changed |
| 130 | `start` was stopped with Ctrl-C |
| 167 | A Python package failed to install |
| other | For forwarded commands, whatever Frappe returned |

## Command reference

| Command | What it does | Status |
| --- | --- | --- |
| `rbench init PATH` | Create a bench | All of Bench's options; compared with stock Bench |
| `rbench get-app SRC` | Fetch and install an app | All of Bench's options; compared with stock Bench |
| `rbench start` | Run the Procfile | Implemented |
| `rbench restart` | Restart running processes or supervisor groups | Supervisor path not tried on a real server |
| `rbench socketio` | Run the realtime server | Implemented |
| `rbench update` | Update with a journal; `--dry-run`, `--status`, `--resume`, `--rollback` | Tried on a two-site bench and on a bench with ERPNext, CRM and HRMS; see [Update the bench](#update-the-bench) |
| `rbench setup supervisor\|nginx\|production\|redis\|backups` | Write production config files | Files compared with stock Bench |
| `rbench setup procfile [--yes]`, `setup config` | Write the Procfile; fill in default settings | Compared with stock Bench |
| `rbench setup requirements [--python] [--node] [APPS]` | Reinstall the apps' Python and JS packages | `--python` for one app compared with stock; `--dev` refused |
| `rbench setup add-domain\|remove-domain\|sync-domains ... --site SITE` | Change a site's extra domains | Compared with stock Bench |
| `rbench config NAME on\|off`, `config http_timeout N`, `config set-common-config -c KEY VALUE`, `config remove-common-config KEY...` | Change bench settings in `common_site_config.json` | Compared with stock Bench |
| `rbench set-mariadb-host HOST`, `set-redis-cache-host`, `set-redis-queue-host`, `set-redis-socketio-host` | Set where the database and Redis are | Compared with stock Bench |
| `rbench set-nginx-port SITE PORT`, `set-ssl-certificate SITE PATH`, `set-ssl-key SITE PATH`, `set-url-root SITE URL` | Set one value in a site's config | Compared with stock Bench; an existing `nginx.conf` is kept |
| `rbench exclude-app APP`, `include-app APP` | Leave an app out of updates, or put it back | Compared with stock Bench |
| `rbench remote-urls`, `remote-set-url URL`, `remote-reset-url APP` | Show or change an app's upstream remote | Compared with stock Bench |
| `rbench switch-to-branch BRANCH [APPS] [--upgrade]`, `switch-to-develop` | Switch apps to another branch | Same-version switch compared with stock; a major upgrade was not tried |
| `rbench validate-dependencies` | Check apps' `frappe-dependencies` | Compared with stock Bench on a passing bench only |
| `rbench new-app NAME [--no-git]` | Create an app and install it | Compared with stock Bench |
| `rbench remove-app APP [--no-backup] [--force]` (also `remove`, `rm`) | Remove an app; refused while a site has it installed | Compared with stock Bench |
| `rbench get ...` | Another name for `get-app` | Implemented |
| `rbench pip ARGS` | pip in the bench's environment | Compared with stock Bench |
| `rbench backup-all-sites` | Back up every site | Tried on a two-site bench |
| `rbench migrate-env PYTHON [--no-backup]` | Rebuild the Python environment with another interpreter | Compared with stock Bench; a failed rebuild puts the old one back |
| `rbench find [FOLDER]` | List benches below a folder | Compared with stock Bench |
| `rbench drop PATH` | Delete a bench that has no sites | Compared with stock Bench |
| `rbench app-cache [--clear] [--remove-app A] [--remove-key K]` | List or clean the cache `get-app --cache-key` fills | Compared with stock Bench |
| `rbench completions [--bash\|--zsh] [--yes]` | Write the completion script to a file | Tried with rbench only |
| `rbench disable-production` | Print the root commands that undo `setup production` | Prints only; the commands were not run |
| `rbench retry-upgrade` | Continue the last unfinished update | Same as `update --resume` |
| `rbench COMMAND --help` | Options of a command | Implemented for every rbench command |
| `rbench self adopt` | Check an existing bench before using rbench on it | Implemented; changes nothing |
| `rbench self assets` | List and check what the asset builds left; `--write` a manifest, `--check` against it | Implemented; runs no build |
| `rbench self doctor` | Health check | Implemented |
| `rbench self inspect` | Show the resolved bench and site | Implemented |
| `rbench self completion bash\|zsh` | Print a completion script | bash tried, zsh syntax-checked |
| `rbench self theme` | Show colour and banner settings | Implemented |
| `rbench self refresh-commands` | Rebuild the completion command list | Implemented |
| any framework or app command | Passed to Frappe unchanged | Compared with stock Bench |
| `install`, `renew-lets-encrypt`, `download-translations`, `src` | | Not run; each says why |

A few of the smaller commands in use:

![Settings, remotes and other small commands](images/more-commands.svg)

## Files rbench writes

| File | Written by | Content |
| --- | --- | --- |
| `logs/rbench-update/OPERATION.json` | `update` | The journal of one update: plan, old and new commits, state of each step |
| `config/rbench-update.lock` | `update` | Held while an update runs so two cannot run at once |
| `config/supervisor.conf`, `config/nginx.conf`, `config/502.html` | `setup` | Production config; `502.html` is the page nginx shows while the bench is down |
| `logs/rbench.operations.jsonl` | every command that reaches a bench | One line per operation: id, site, command, outcome. Passwords and tokens in arguments are redacted |
| `config/pids/rbench-start.pid` | `start` | Process id of the running manager; removed on exit |
| `config/rbench-commands.json` | completion | Cached list of framework and app commands |

Apart from these, the files that were compared in the recorded runs were the same as stock Bench
writes them. Not every file in a bench was compared.

## Limits

- **Not qualified.** The comparisons are single runs on Linux arm64 with no independent review. The
  specification's target is x86-64, and none of its requirements is marked passed.
- **Update was tried on two cases.** Two sites with one tiny app, and one site with ERPNext, CRM and HRMS
  (update, a failed migration, rollback, restore). One run each. Rollback restores code; the site
  database is restored by the command it prints. `--restart-systemd` only prints the command.
- **Production setup stops at root.** The supervisor and nginx files are written; installing the packages,
  linking the files into `/etc`, systemd units, Let's Encrypt, firewall and fail2ban are not done by `rbench`.
- **`init` and `get-app` options were compared on small made-up apps.** Where stock Bench prompts or
  breaks, `rbench` differs on purpose; see [the comparison](../evidence/pair-b-options/README.md).
- **CRM and HRMS were only smoke-checked.** They install, load and save a record on an rbench bench
  ([evidence](../evidence/four-apps/README.md)); no business flow or app test suite was run.
- **Failure paths are untested.** Network loss, a failed install and an interrupted clone were not tried.

## Where to read more

- [Project README](../README.md), [status in detail](status.md), [working on rbench](development.md).
- [Differences from Bench](cli-differences.md): every place `rbench` behaves differently, and why.
- [Decision 0001](https://github.com/ahmad18189/rfrappe/blob/main/docs/decisions/0001-http-and-worker-hosting.md): how the Rust core will sit inside Frappe's Python workers.
- The [requirements register](../requirements/register.csv). The specification it refers to is not
  published here.
- Evidence: [handing commands to Frappe](../evidence/pair-b/README.md),
  [init and get-app](../evidence/pair-b-ops/README.md),
  [all commands](../evidence/pair-b-all/README.md),
  [start and restart](../evidence/pair-b-start/README.md).
- Upstream documentation: [Bench](https://github.com/frappe/bench),
  [Frappe Framework](https://docs.frappe.io/framework), [ERPNext](https://docs.frappe.io/erpnext).

## How the pictures are made

`tools/capture-shots` runs the commands in the dev container and saves their output as text in
[`images/raw/`](images/raw). `tools/render-shots` draws each text file as a picture with
`tools/term-shot`. Nothing is edited by hand. Things to know when reading them:

- A line repeated three or more times in a row is drawn once, followed by a grey note with the count.
- The `warning` lines in the `init` and `get-app` pictures come from yarn and the apps' own JavaScript
  packages; stock Bench prints the same ones.
- Hints were forced on with `RBENCH_HINTS=1`, because captured output is not a terminal.
- The `start` picture is shortened: asset-watcher lines and request logs are left out, and `⋮`
  marks where lines were skipped. `^C` marks where the interrupt was sent.
- The completion picture lists what the installed bash completion function returned for each line;
  a Tab press cannot be captured as text.
