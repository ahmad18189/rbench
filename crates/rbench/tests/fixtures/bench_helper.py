"""Stand-in for frappe.utils.bench_helper used by rbench's dispatch tests.

It reports what it was called with instead of running anything, so the tests
can check argument boundaries, working directory and exit codes without a
Frappe installation. It is not part of the replacement framework.
"""

import json
import os
import sys


def main():
	argv = sys.argv[1:]
	if argv[:1] == ["get-frappe-help"]:
		print("Usage: bench [OPTIONS] COMMAND\n\nCommands:\n  fixture-command  Echo the call")
		return 0
	print(
		json.dumps(
			{
				"argv": argv,
				"cwd": os.getcwd(),
				"depth": os.environ.get("RBENCH_DISPATCH_DEPTH"),
				"operation_id": os.environ.get("RBENCH_OPERATION_ID"),
			},
			ensure_ascii=False,
		)
	)
	if "--exit-with" in argv:
		return int(argv[argv.index("--exit-with") + 1])
	return 0


if __name__ == "__main__":
	sys.exit(main())
