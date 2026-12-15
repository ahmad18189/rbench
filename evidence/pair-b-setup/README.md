# setup supervisor and setup nginx, stock Bench and rbench side by side

`tools/pair-b-setup` runs the same `setup` command with stock Bench 5.31.1 and with `rbench` on one
bench, starting from the same `common_site_config.json` each time, and compares the exit status,
stdout, stderr, the generated file and `common_site_config.json` afterwards. The sites are made-up
folders holding only a `site_config.json`, which is all these commands read.

Three things are normalised before comparing, and nothing else: the program path in
`supervisor.conf` (`<EXE>`), the folder of the 502 page in `nginx.conf` (`<ERRORS>`), and the random
suffix of the nginx map variable (`<RANDOM>`).

Recorded run (Linux arm64, dev container, 15 Dec 2026): 10 of 10 the same.

| Case | What it covers | Result |
| --- | --- | --- |
| `supervisor-default` | defaults, three sites | same |
| `supervisor-skip-redis` | `--skip-redis --user deploy` | same |
| `supervisor-custom` | one web worker, three background workers, timeout, two custom worker queues | same |
| `nginx-ports` | port-based sites: 80, 8001 preset, next free port | same |
| `nginx-logging-site`, `nginx-logging-none`, `nginx-log-format` | the logging options, custom timeout and socketio port | same |
| `nginx-dns` | `dns_multitenant` with extra domains and a site with its own certificate | same |
| `nginx-dns-wildcard` | the same with a wildcard certificate | same |
| `nginx-port-conflict-refused` | two sites on one port | both exit 1, neither writes the file, both name the same conflict; stock prints a traceback, rbench one message |

## Run for real, once, by hand

Not a comparison. On the demo bench (Frappe, ERPNext, CRM, HRMS) with `rbench setup supervisor
--skip-redis` and `rbench setup nginx`, a supervisord and an nginx started as the bench user with
small wrapper configs that include the generated files:

- `nginx -t` accepted the generated config.
- supervisor showed web, socketio, schedule and both workers RUNNING.
- Through nginx on port 80: ping 200, login page 200, a CSS asset 200 with the cache header from the
  generated config, login 200, desk 200, socket.io 200.

## What this does not show

- `setup production` end to end on a server: the root commands it prints were not run, and no
  system supervisor or nginx service was used.
- `rbench restart --supervisor` against these groups: in the hand run supervisor listened on a
  non-default socket, which `supervisorctl` without options cannot reach.
- SSL was rendered and compared, but no certificate was served.
- Redis under supervisor, systemd units, Let's Encrypt: not run or not implemented.
- `allow_rate_limiting`: refused by rbench; stock Bench crashes on it.
- One run, arm64, one nginx and supervisor version.
