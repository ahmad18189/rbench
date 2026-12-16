# ENV-05: asset builds and one manifest

Run on 16 Dec 2026 (Linux arm64, Docker). One recorded run; two earlier runs are described below.

## What rbench does

The builds stay Frappe's: `rbench build` hands over to Frappe's own build command, which bundles
every app and runs the apps' frontend builds (`frappe:frappe/commands/utils.py:51-110`). rbench
adds what the reference lacks, a statement of what was built: `rbench self assets` reads
`assets.json` and each app frontend's `index.html`, checks that every file they name exists, and
with `--write` records all built files with digests in `sites/assets/rbench-manifest.json`;
`--check` compares the disk with that record. It runs no build.

## The run

`tools/env05-offline <bench> <out dir> <reference assets-normalized.txt>`, on the second baseline
bench (stock-built, with Frappe, ERPNext, HRMS and CRM and their `node_modules` installed):

1. every build output is deleted (cold cache);
2. `rbench build --force` runs in a container started with `--network none`;
3. the result is checked.

Result (`summary.txt`): 12 passed, 0 failed. The build finished offline in about 200 s with no
network error in `build.log`. `assets.txt`: 110 bundles and the four application frontends
(ERPNext banking, the CRM frontend, the HRMS frontend and roster), each `index.html` with every
file it loads present. `manifest.json` is the manifest. All 536 built files have the same content
as in the reference build made online with stock Bench, compared by the baseline's
path-independent rule (`tools/assets-normalized`).

## Two earlier runs

- The first was killed for lack of memory (exit 137): the machine was also running a site and
  another test. `rbench self assets` passed anyway, because apps without any frontend folder gave
  no finding. It now warns when an app's `package.json` has a build script and no built frontend.
- The second finished, and showed that raw files are not stable between two builds in the same
  folder: 68 of 903 differed, all CSS source maps and the hashed names that depend on them. The
  comparison was changed to the baseline's rule.

In every build ERPNext's tracked `islands/yarn.lock` was rewritten (a baseline defect).

Not covered: served pages in a browser, a build from an empty `node_modules` with an offline
package mirror, a bench whose build rbench orchestrates itself (it does not), and Linux x86-64.
