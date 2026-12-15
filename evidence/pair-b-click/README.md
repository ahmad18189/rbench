# CLI-05: commands that apps add through Click

Run on 15 Dec 2026 in the dev container (Linux arm64), stock Bench 5.31.1 against rbench, on a
throwaway bench with Frappe 16.66.0. One run.

`tools/pair-b-click <stock bench> <rbench> <bench> <out>` installs four fixture apps and runs each
case with both tools. Exit status, stdout and stderr are compared whole.

| Fixture | What it has |
| --- | --- |
| `fix_a` | a plain command, a group with a nested command, a command that prints the Click context, a command named `dup`, a command that exits 7 |
| `fix_b` | another command named `dup` |
| `fix_none` | no commands module (an optional module that is missing) |
| `fix_broken` | a commands module whose import fails one level down |

Result (`summary.txt`): 21 of 21 cases the same. That covers arguments with spaces and Arabic text,
`--help`, a missing argument, an unknown option, the nested command, the context for no site,
`--site`, `--force --verbose` and `--profile`, the duplicate name in both app orders (the app later
in `apps.txt` wins in both tools), the exit status, an unknown command, and the command list in
`--help`. With the broken app present, both tools print the same import traceback and still run
the other apps' commands.

rbench passes these commands to the bench's own `frappe.utils.bench_helper`, so discovery is done
by the same code in both runs; what the comparison shows is that rbench hands over the arguments,
the context options and the streams unchanged.

Not covered: Linux x86-64 for this script, and prompts on a terminal.
