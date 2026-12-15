# Update, failure and rollback with ERPNext, CRM and HRMS

Run on 15 Dec 2026 in the dev container (Linux arm64). One site with Frappe 16.66.0, ERPNext
16.63.0, CRM 16.9.0 and HRMS 16.60.3 installed, plus a small app (`trialapp`) whose upstream the
script controls so that there is something to pull. One run; `summary.txt` is its output: 21 checks
passed, 0 failed. rbench only; stock Bench has no rollback to compare with.

`tools/update-trial-apps <bench> <site> <work dir> <out dir>`

| Case | What happened |
| --- | --- |
| 0 | ERPNext had a tracked file rewritten by an earlier asset build (`islands/yarn.lock`). `rbench update` refused, as stock Bench does. The file was put back with `git checkout`. |
| A | A full update: backup, pull, requirements for five apps, migrate, build of all apps, reload, maintenance off. Exit 0 in 145 s. The new patch ran once; the record counts were unchanged. |
| B | The next release's patch commits a change to every Customer and then fails. The update stopped with the bench in maintenance mode. `rbench update --rollback` put all five apps back on their old commits and printed the `restore` command with the backup file this update had taken. That command restored the site; the committed damage was gone, the change from case A was still there, the record counts matched, and `migrate` ran cleanly on the old code. |

Two things this trial found and that were fixed before the run recorded here:

- The reload step of `update` restarted supervisor groups whenever `supervisorctl` was installed,
  and failed the whole update when that did not work. It now does so only with
  `--restart-supervisor` or `restart_supervisor_on_update`, as the reference does.
- Rollback told the operator to restore "the backup" without saying which file. The journal now
  records each site's backup file and rollback prints the full command.

Worth knowing: after every asset build ERPNext 16.63.0 is left with `islands/yarn.lock` modified, so
the next update is refused until that file is put back (`git -C apps/erpnext checkout -- islands/yarn.lock`)
or the update is run with `--reset`. Stock Bench refuses in the same situation. ERPNext is not
modified or special-cased by rbench.

Not covered: more than one site; sites with real business volume (this one has 1 customer and 15
leads); a failure inside ERPNext's, CRM's or HRMS's own patches; restoring files as well as the
database; Linux x86-64.
