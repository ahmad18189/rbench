# Pair B, start and restart, 2026-12-15

`rbench start` against `bench start` (Bench 5.31.1, which hands the Procfile to honcho 2.0.0) on the
ERPNext bench from [../pair-b-ops](../pair-b-ops/README.md): Frappe 16.66.0, ERPNext 16.63.0, site
`erp.localhost`. Stock ran first. For the `rbench` run the stock tool's directory was removed from
PATH, so no process could fall back to stock `bench` or honcho.

## Result

`tools/pair-b-start` starts the bench, waits for it, probes it, interrupts it and checks what is left.

| Observation | Stock | rbench |
| --- | --- | --- |
| Processes started | web, socketio, watch, schedule, worker | same |
| `GET /api/method/ping` | 200 `{"message":"pong"}` | same |
| `GET /login` | 200 | same |
| `GET /api/method/no.such.method` | 417 | same |
| Realtime port accepting connections | yes | yes |
| `doctor` reports one worker online | yes | yes |
| Exit status after SIGINT | 130 | 130 |
| Web port closed, no process left in the bench | yes | yes |
| Time to stop | 2.0 s | 0.2 s |

`rbench restart --web` during the run replaced the web process (new pid) and the site answered
again. Stock Bench has no equivalent on a development bench without overmind.

## What this does not show

- Output format was not compared: it carries timestamps, pids and interleaving.
- `restart` against supervisor is covered by a unit test of group selection only; no supervisor was
  installed. systemd is refused by design.
- Not exercised: `--concurrency`, `--procfile`, `--man`, a process that ignores SIGTERM, a restart
  during a request, a browser session, a background job running to completion, realtime messages.
- The web process here is Frappe's development server, not gunicorn. This is not a production setup.
- One run, Linux arm64, no reviewer: not a pass under QA-04.
