"""The same queries through `frappe.db.sql`, for stock Frappe and for the prototype (M3.2).

    <python> m32-driver-cases.py <site> <sites path> <out.json>

Run it once with a stock bench's interpreter and once with the prototype's; it imports whichever
`frappe` that interpreter has. Each case records the returned rows as (type name, repr) pairs, or
the exception's class name and MariaDB error code. Nothing is written to the site's tables: the
only table is a temporary one, which lives in this session alone.
"""

import json
import sys

import frappe

site, sites_path, out = sys.argv[1:4]
frappe.init(site, sites_path=sites_path)
frappe.connect()
db = frappe.local.db

CASES = [
	("integer", "select 1", None),
	("decimal", "select cast(1.25 as decimal(10,2))", None),
	("datetime(6)", "select cast('2026-01-02 03:04:05.123456' as datetime(6))", None),
	("datetime", "select cast('2026-01-02 03:04:05' as datetime)", None),
	("date", "select cast('2026-01-02' as date)", None),
	("time", "select timediff('10:00:00', '08:30:00')", None),
	("null and empty", "select null, ''", None),
	("unicode", "select 'نص عربي', 'ü'", None),
	("binary", "select cast(x'00ff' as binary)", None),
	("json", "select json_object('a', 1)", None),
	("float", "select cast(1.5 as double)", None),
	("bigint", "select 9223372036854775807", None),
	("tinyint", "select cast(1 as signed) = 1", None),
	("parameter text", "select %s", ("a'b",)),
	("parameter number", "select %s", (1.5,)),
	("parameter none", "select %s", (None,)),
	("parameter tuple (IN list)", "select 2 in %s", ((1, 2, 3),)),
	("percent without parameters", "select 'a%b'", None),
	("doubled percent with a parameter", "select 'a%%b', %s", ("x",)),
	("dict parameter refused", "select %s", ({"a": 1},)),
	("empty result", "select 1 from dual where 1 = 0", None),
	("syntax error", "selec 1", None),
	("unknown table", "select * from `tabNo Such Doctype`", None),
	("temporary table", "create temporary table rbench_m32 (name varchar(10) primary key)", None),
	("first insert", "insert into rbench_m32 values ('a')", None),
	("duplicate key", "insert into rbench_m32 values ('a')", None),
	("read back", "select name from rbench_m32", None),
	("rows as dicts", "select 1 as one, 'x' as two", "as_dict"),
]


def describe(value):
	if isinstance(value, (list, tuple)):
		return [describe(v) for v in value]
	if isinstance(value, dict):
		return {k: describe(v) for k, v in value.items()}
	return [type(value).__name__, repr(value)]


results = []
for name, query, values in CASES:
	try:
		if values == "as_dict":
			rows = db.sql(query, as_dict=True)
		elif values is None:
			rows = db.sql(query)
		else:
			rows = db.sql(query, values)
		outcome = {"rows": describe(rows)}
	except Exception as error:  # noqa: BLE001
		code = error.args[0] if error.args and isinstance(error.args[0], int) else None
		outcome = {"error": type(error).__name__, "code": code}
		try:
			db.rollback()
		except Exception:  # noqa: BLE001
			pass
	results.append({"case": name, "query": query, **outcome})

# Stock opens its connection on the first query; the prototype keeps its own inside the Rust core.
connection = getattr(db, "_conn", None)
driver = type(connection).__module__ if connection is not None else "inside frappe._core"
try:
	db.rollback()
finally:
	frappe.destroy()
with open(out, "w") as handle:
	json.dump({"frappe": frappe.__file__, "database": f"{type(db).__module__}.{type(db).__name__}", "driver": driver, "cases": results}, handle, indent=1, ensure_ascii=False)
