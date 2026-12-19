"""Scheduled-jobs scenario for tools/trace-run: every enabled Scheduled Job Type, run once.

Usage (from the bench's sites folder, under tools/trace-run ... script):
    jobs.py <site> <result.json>

Each job runs through ScheduledJobType.execute, the method the worker calls for a scheduled event
(frappe:frappe/core/doctype/scheduled_job_type/scheduled_job_type.py:146-163), in this process. Jobs
that enqueue more work leave it in the bench's queue; the runner drains it with a burst worker.
"""

import json
import sys
import time

import frappe

site, result_path = sys.argv[1:3]
frappe.init(site)
frappe.connect()
results = []
try:
	names = frappe.get_all("Scheduled Job Type", filters={"stopped": 0}, pluck="name", order_by="name")
	for name in names:
		job = frappe.get_doc("Scheduled Job Type", name)
		statuses = []
		original = job.log_status
		job.log_status = lambda status, _o=original, _s=statuses: (_s.append(status), _o(status))[1]
		started = time.monotonic()
		job.execute()
		results.append({"job": name, "method": job.method, "frequency": job.frequency,
			"status": statuses[-1] if statuses else "?", "seconds": round(time.monotonic() - started, 2)})
finally:
	frappe.destroy()

with open(result_path, "w") as handle:
	json.dump(results, handle, indent=1)
failed = [r for r in results if r["status"] != "Complete"]
print(f"jobs: {len(results) - len(failed)} of {len(results)} complete")
for r in failed:
	print(f"  {r['status']}: {r['method']}")
