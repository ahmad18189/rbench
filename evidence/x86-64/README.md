# Linux x86-64 (emulated)

Run on 15 Dec 2026 in the container defined by `compose.amd64.yaml`: the project's image built for
`linux/amd64` and run under emulation on an arm64 machine. `platform.txt` records what it was.
One run.

```
docker compose -f compose.amd64.yaml up -d --build
docker compose -f compose.amd64.yaml exec dev tools/x86-run
```

| Check | Result |
| --- | --- |
| `cargo build --release` and `cargo test --workspace` | built; 89 passed, 0 failed (`tests.log`) |
| `init` with default options, stock Bench 5.31.1 against rbench (`tools/pair-b-init-default`) | 12 of 12 parts the same (`init-default.txt`) |
| `setup supervisor`, `setup nginx` (`tools/pair-b-setup`) | 10 of 10 cases the same (`setup.txt`) |
| The smaller commands and `setup` subcommands (`tools/pair-b-more`) | 60 of 60 cases the same, plus the two rbench-only cases (`more.txt`) |

Left out of the comparison of `init` output, and counted in `init-default.txt`: rbench's line
announcing the crontab entry; stock's attempt to restart a supervisor group after installing
frappe; and git's "Updating files" progress lines, which appear only when a checkout is slow.

Not covered: anything that needs a database or a running site (framework commands, `start`,
`restart`, `update`, the three-app trial, the Click fixture run, the config race), and a real
x86-64 machine. This container has no MariaDB or Redis.
