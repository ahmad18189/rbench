# rbench manual

`rbench` is the Rust command-line tool that stands in for Bench. It builds a bench, fetches apps,
runs the bench's processes, and passes every framework and app command (`migrate`, `new-site`,
`backup`, ...) to Frappe unchanged.

This manual covers what works today. It is an early build: read [Limits](#limits) before relying on it.

**Contents**

1. [Before you start](#before-you-start)
2. [Build rbench](#build-rbench)
3. [Create a bench](#create-a-bench)
4. [Add an app](#add-an-app)
5. [Create a site and run framework commands](#create-a-site-and-run-framework-commands)
6. [Run the bench](#run-the-bench)
7. [Restart](#restart)
8. [Check the bench's health](#check-the-benchs-health)
9. [Inspect what rbench resolved](#inspect-what-rbench-resolved)
10. [Tab completion](#tab-completion)
11. [Hints and errors](#hints-and-errors)
12. [Command reference](#command-reference)
13. [Files rbench writes](#files-rbench-writes)
14. [Limits](#limits)
15. [Where to read more](#where-to-read-more)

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

The project's [Docker setup](../README.md#docker) provides all of them:

```bash
docker compose up -d
```

```bash
docker compose exec dev bash
```

## Build rbench

```bash
cargo build -p rbench
```

The executable is `target/debug/rbench` (`/target/debug/rbench` in the container). It is named
`rbench` on purpose: do not install it as `bench` on a real server.

![rbench --version](images/version.svg)

## Create a bench

`init` creates the folder layout, a Python environment, the config files and the Frappe app.

```bash
rbench init demo --frappe-branch version-16 --skip-redis-config-generation --skip-assets --no-backups
```

![rbench init](images/init.svg)

| Option | Meaning |
| --- | --- |
| `--frappe-path SRC` | Where to clone Frappe from. Default: `https://github.com/frappe/frappe.git` |
| `--frappe-branch B` (or `--version B`) | Branch or tag of Frappe |
| `--python EXE` | Interpreter for the environment. Default: `python3` |
| `--skip-redis-config-generation` | Required for now: writing Redis configs is not implemented |
| `--no-backups` | Required for now: scheduling backups is not implemented |
| `--skip-assets` | Do not build JS and CSS during init |
| `--no-procfile` | Do not write a Procfile |
| `--verbose` | Show the package installer's output |

The result is the same bench stock Bench builds: in a side-by-side run the generated files, both
apps' git state and the installed Python packages were identical
([evidence](../evidence/pair-b-ops/README.md)).

## Add an app

Run `get-app` inside the bench. It clones the app into `apps/`, installs its Python and JS
packages, and records it in `sites/apps.txt`.

```bash
rbench get-app --branch version-16 https://github.com/frappe/erpnext
```

![rbench get-app](images/get-app.svg)

`get-app` fetches the app; it does not install it on a site. Use `install-app` or
`new-site --install-app` for that.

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

All 99 framework and ERPNext commands were compared with stock Bench through `--help`, and 38 were
run for real ([evidence](../evidence/pair-b-all/README.md)).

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

## Restart

While `rbench start` is running, `restart` from another terminal replaces its processes without
stopping the manager. `--web` restarts only the web process.

```bash
rbench restart --web
```

![rbench restart](images/restart.svg)

On a server managed by supervisor, `restart` runs `supervisorctl restart` for the bench's groups.
`rbench` never calls `sudo`: when more privileges are needed it prints the exact command for you to
run. If there is nothing to restart, it says so and exits with status 1.

## Check the bench's health

`self doctor` checks the tools, the config, the database and Redis, the apps and sites, disk space
and permissions. It changes nothing.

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
commands. The picture shows what each Tab press offers:

![What Tab offers](images/completion.svg)

The command list is read from Frappe once and kept in `config/rbench-commands.json`. It refreshes
by itself when the list of apps changes; `rbench self refresh-commands` forces it.

Completion was tried in bash. The zsh script has only been checked for syntax.

## Hints and errors

When you are at a terminal, `rbench` adds a `hint:` line for common mistakes. The original error
from Frappe is still printed, and scripts and pipes never see hints.

![Hints for a mistyped site, a mistyped option and a wrong folder](images/hints.svg)

Set `RBENCH_HINTS=0` to turn hints off, or `RBENCH_HINTS=1` to force them on.

Commands that are not implemented are refused before anything is changed:

![Refused commands](images/refused.svg)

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
| `rbench init PATH` | Create a bench | One set of options; see [Create a bench](#create-a-bench) |
| `rbench get-app SRC` | Fetch and install an app | `--branch`, `--skip-assets` |
| `rbench start` | Run the Procfile | Implemented |
| `rbench restart` | Restart running processes or supervisor groups | Supervisor path not tried on a real server |
| `rbench socketio` | Run the realtime server | Implemented |
| `rbench self doctor` | Health check | Implemented |
| `rbench self inspect` | Show the resolved bench and site | Implemented |
| `rbench self completion bash\|zsh` | Print a completion script | bash tried, zsh syntax-checked |
| `rbench self refresh-commands` | Rebuild the completion command list | Implemented |
| any framework or app command | Passed to Frappe unchanged | Compared with stock Bench |
| `update`, `setup`, `new-app`, `remove-app`, `switch-to-branch` and 35 more Bench commands | | Refused, not implemented |

## Files rbench writes

| File | Written by | Content |
| --- | --- | --- |
| `logs/rbench.operations.jsonl` | every command that reaches a bench | One line per operation: id, site, command, outcome. Passwords and tokens in arguments are redacted |
| `config/pids/rbench-start.pid` | `start` | Process id of the running manager; removed on exit |
| `config/rbench-commands.json` | completion | Cached list of framework and app commands |

Everything else in the bench is the same as stock Bench writes it.

## Limits

- **Not qualified.** The comparisons are single runs on Linux arm64 with no independent review. The
  specification's target is x86-64, and none of its requirements is marked passed.
- **No update.** `rbench update` does not exist yet.
- **No production setup.** nginx, supervisor and systemd configuration (`setup ...`) are not implemented.
- **One way to init.** Redis config generation, backup scheduling and several options are refused.
- **Only Frappe and ERPNext were used.** CRM and HRMS have not been fetched or run.
- **Failure paths are untested.** Network loss, a failed install and an interrupted clone were not tried.

## Where to read more

- [Project README](../README.md): status, layout, how to build and test.
- [Differences from Bench](cli-differences.md): every place `rbench` behaves differently, and why.
- [Decision 0001](decisions/0001-http-and-worker-hosting.md): how the Rust core will sit inside Frappe's Python workers.
- [Specification](SRS.pdf) and the [requirements register](../requirements/register.csv).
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
