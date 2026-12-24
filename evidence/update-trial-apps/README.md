# Update, failure and rollback with ERPNext, CRM and HRMS

Run on 24 Dec 2026 in the dev container (Linux x86-64). One site with Frappe 16.66.0, ERPNext
16.63.0, CRM 16.9.0 and HRMS 16.60.3 installed, plus a small app (`trialapp`) whose upstream the
script controls so that there is something to pull. One run; `summary.txt` is its output: 21 checks
passed, 0 failed. rbench only; stock Bench has no rollback to compare with.

`tools/update-trial-apps <bench> <site> <work dir> <out dir>`

| Case | What happened |
| --- | --- |
| 0 | ERPNext had a tracked file rewritten by an earlier asset build (`islands/yarn.lock`). `rbench update` refused, as stock Bench does. The file was put back with `git checkout`. |
| A | A full update: backup, pull, requirements for five apps, migrate, build of all apps, reload, maintenance off. Exit 0 in 69 s. The new patch ran once; the record counts were unchanged. |
| B | The next release's patch commits a change to every Customer and then fails. The update stopped with the bench in maintenance mode. `rbench update --rollback` put all five apps back on their old commits and printed the `restore` command with the backup file this update had taken. That command restored the site; the committed damage was gone, the change from case A was still there, the record counts matched, and `migrate` ran cleanly on the old code. |

Two things the first run of this trial found, fixed before it was first recorded:

- The reload step of `update` restarted supervisor groups whenever `supervisorctl` was installed,
  and failed the whole update when that did not work. It now does so only with
  `--restart-supervisor` or `restart_supervisor_on_update`, as the reference does.
- Rollback told the operator to restore "the backup" without saying which file. The journal now
  records each site's backup file and rollback prints the full command.

Worth knowing: after every asset build ERPNext 16.63.0 is left with `islands/yarn.lock` modified, so
the next update is refused until that file is put back (`git -C apps/erpnext checkout -- islands/yarn.lock`)
or the update is run with `--reset`. Stock Bench refuses in the same situation. ERPNext is not
modified or special-cased by rbench.

Not covered: more than one site; sites with real business volume (this one has 3 customers and 15
leads); a failure inside ERPNext's, CRM's or HRMS's own patches; restoring files as well as the
database.

## Earlier runs

The first recorded run, on 15 Dec 2026 (Linux arm64), also gave 21 passed, 0 failed; its files are in
the history of this folder. `get-app` was rewritten later that day. The rewritten version could not
install an app from a repository folder ending in `.git` on this machine, which is how this trial
gets `trialapp`; see [update-trial](../update-trial/README.md).

After that was fixed, a run on 24 Dec 2026 gave 20 passed, 1 failed and is not kept: the last check
expected the names in `sites/apps.txt` in the order of the bench used on 15 Dec. The four apps were
all there; the check now ignores the order. That site also had no customers or leads, so a few were
added before the run recorded here.
