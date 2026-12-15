# Pair B, native operations, 2026-12-15

`rbench init` and `rbench get-app` against the same commands in Bench 5.31.1 (ENV-01, ENV-03, ENV-04).

## Inputs

Same container and pins as [../pair-b](../pair-b/README.md), plus ERPNext 16.63.0 at
`316a03a7b660b672b40f23c75c920128a924669e`. Apps were cloned from local mirrors at the pinned
commits. `rbench` was a debug build of the uncommitted working tree. Python and JS dependencies were
resolved from the network at run time and are not pinned beyond the apps' own lock files.

## Method

`tools/pair-b-ops` gives each tool an empty parent directory and runs: `init b` with Frappe,
`get-app` ERPNext, `get-app` again, `init b` again, `list-apps`. Output is compared after two
normalisations (work directory, yarn timing). Then the two benches are compared on disk: layout to
depth 2, the five generated files byte for byte, each app's commit, branch, remotes, shallowness,
cleanliness and tracked-file hash, and the installed Python package list.

## Result

| Check | Result |
| --- | --- |
| `init`: stdout, stderr, exit | identical |
| `get-app` ERPNext: stdout, stderr, exit | identical |
| `list-apps` afterwards | identical |
| Procfile, patches.txt, apps.txt, apps.json, common_site_config.json | byte-identical |
| Bench layout, both apps' git state, installed Python packages | identical |
| `get-app` again; `init` on an existing path | differ on purpose, see [docs/cli-differences.md](../../docs/cli-differences.md) |

Functional check, not a comparison: on the bench `rbench` built, `rbench new-site erp.localhost
--install-app erpnext` exited 0 and `list-apps` reported frappe 16.66.0 and erpnext 16.63.0.
`new-site` itself is Frappe's command, forwarded by `rbench`.

## What this does not show

- Only the flag set above; every other option is refused. No redis config, crontab, assets build or supervisor step.
- Failure paths (network loss, failed install, interrupted clone) were not exercised.
- CRM and HRMS were not fetched. No site was created on the stock-built bench for comparison.
- One run on Linux arm64, no reviewer. Under QA-04 this is not a pass.
