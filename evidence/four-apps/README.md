# Frappe, ERPNext, CRM and HRMS on a bench built and run by rbench

Done by hand in the dev container on 15 Dec 2026 (Linux arm64), on the bench `/benches/shots/demo`,
which was created with `rbench init`. No stock Bench command was used. The apps are unmodified
checkouts of the commits pinned in `baseline.json`.

| Step | Command | Result |
| --- | --- | --- |
| Add CRM | `rbench get-app --branch version-16 <crm at 77a694a4> --skip-assets` | exit 0 |
| Add HRMS | `rbench get-app --branch version-16 <hrms at 5853ecbd> --skip-assets` | exit 0 |
| Install CRM on the site | `rbench --site demo.localhost install-app crm` | exit 0 |
| Install HRMS on the site | `rbench --site demo.localhost install-app hrms` | exit 0 |
| Build assets for all apps | `rbench build` | exit 0 |
| List apps | `rbench --site demo.localhost list-apps` | frappe 16.66.0, erpnext 16.63.0, crm 16.9.0, hrms 16.60.3 |
| Run | `rbench start` | all processes up |

With the site running under `rbench start`, over HTTP as Administrator:

| Request | Result |
| --- | --- |
| Log in | 200 |
| `/desk` (reached from `/app`), `/crm`, `/hrms` | 200 each |
| Create a CRM Lead (CRM) | 200, record saved |
| Create a Customer (ERPNext) | 200, record saved |
| Create an Employee Grade (HRMS) | 200, record saved |
| Read each record type back | returned |

## What this does not show

- Nothing here was compared with stock Bench, so it is not a compatibility result. It shows the four
  apps install and answer on an rbench-built bench.
- The framework under the apps is stock Frappe in Python. The Rust framework core is not involved.
- One simple record per app. No business flow (quotation to invoice, payroll, leave) was run, the
  ERPNext setup wizard was not completed, and no page was opened in a real browser by this check.
- The apps' own test suites were not run.
- One run, arm64.
