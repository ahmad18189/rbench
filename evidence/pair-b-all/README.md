# Pair B, all commands, 2026-12-15

Every command through stock Bench 5.31.1 and `rbench` on one bench: Frappe 16.66.0 and ERPNext
16.63.0 at the pinned commits, site `erp.localhost`, same container as [../pair-b](../pair-b/README.md).
The bench was the one `rbench init`/`get-app` built. Stock ran first, `rbench` second, on the same site.

## Result

| Part | Cases | Result |
| --- | --- | --- |
| `--help` of every command the framework helper reports (Frappe and ERPNext) | 99 | 99 identical |
| Commands run for real, compared on stdout, stderr and exit | 34 | 32 identical, 2 differ only in a memory address |
| Commands run for real, compared on exit status only | 4 | 4 identical |
| Bench-owned commands | 42 | 2 implemented (`init`, `get-app`), 40 refused with exit 2, 0 passed on silently |

The two differences are `doctor` and `show-pending-jobs`, which print a Python function with its
memory address (`<function build_index_for_all_routes at 0x...>`). The address changes on every
run of either tool. `tools/pair-b-all` now masks it; this run was not repeated after that change.

An earlier run of this tool showed `add-system-manager` differing: the stock run created the user,
so the second run hit a duplicate. Running the tools in the other order reversed the result. The
tool now deletes the user between the two runs, and the case is identical.

## What this does not show

- `--help` shows a command is reachable with the same options, not that it works.
- Only 38 of the 99 commands were executed. Not executed: restore, reinstall, drop-site, new-site
  comparison, serve, worker, schedule, watch, anything interactive, translations, data import.
- `run-tests` only reached "Testing is disabled for the site"; no test ran.
- `migrate`, `backup` and `build` were compared on exit status only; `migrate` was a no-op.
- 40 Bench-owned commands (`update`, `start`, `setup`, `restart`, ...) are not implemented.
- CRM and HRMS are not installed. One run, Linux arm64, no reviewer: not a pass under QA-04.

The site's database password and encryption key in the two `show-config` transcripts were replaced
with `<REDACTED>` before committing; the comparison ran on the unredacted output.
