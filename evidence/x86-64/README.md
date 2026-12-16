# Linux x86-64 (emulated)

Run on 16 Dec 2026 in the container defined by `compose.amd64.yaml`: the project's image built for
`linux/amd64` and run under emulation on an arm64 machine. `platform.txt` records what it was.
One run, with the code of the commit this folder was last changed in.

```
docker compose -f compose.amd64.yaml up -d --build
docker compose -f compose.amd64.yaml exec dev tools/x86-run
```

| Check | Result |
| --- | --- |
| `cargo build --release` and `cargo test --workspace` | built; 107 passed, 0 failed (`tests.log`) |
| `init` with default options, stock Bench 5.31.1 against rbench (`tools/pair-b-init-default`) | 12 of 12 parts the same (`init-default.txt`) |
| `setup supervisor`, `setup nginx` (`tools/pair-b-setup`) | 10 of 10 cases the same (`setup.txt`) |
| The smaller commands and `setup` subcommands (`tools/pair-b-more`) | 60 of 60 cases the same, plus the two rbench-only cases (`more.txt`) |
| Every `init` and `get-app` option, 11 scenarios (`tools/pair-b-options`) | 116 steps and states the same, 20 different on purpose, none unexpected (`options/summary.json`). Every verdict and exit status equals the arm64 run in `evidence/pair-b-options` |

The option run first showed one unexpected difference, in the `--soft-link` step (`options.txt`):
stock Bench's `yarn install` printed "No lockfile found" and rbench's "Already up-to-date". A
soft-linked app is the shared fixture folder itself, and stock, which runs first, had left its
`yarn.lock` and `node_modules` there. The test now gives each tool a clean folder; the scenario was
run again and the step is the same (`options-soft-link-rerun.txt`). The arm64 run had not shown it
because its fixture folder already held those files from an earlier run, for both tools.

Left out of the comparison of `init` output, and counted in `init-default.txt`: rbench's line
announcing the crontab entry; stock's attempt to restart a supervisor group after installing
frappe; and git's "Updating files" progress lines, which appear only when a checkout is slow.

Not covered: anything that needs a database or a running site (framework commands, `start`,
`restart`, `update`, the three-app trial, the Click fixture run, the config race, ENV-04 and
ENV-05), and a real x86-64 machine. This container has no MariaDB or Redis.
