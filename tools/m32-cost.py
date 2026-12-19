"""Boundary cost of the prototype on each driver (decision 0001, M3.2). Indicative only.

    /target/venv/bin/python tools/m32-cost.py [calls]

Run in the dev container with the prototype installed (tools/proto-test builds it). Makes a
throwaway database with the root account from $DB_ROOT_PASSWORD, times `select 1` and a
single-row insert raw through the driver and through `frappe._core`, and drops the database.
"""

import json
import os
import statistics
import sys
import tempfile
import time
import uuid

import pymysql

import frappe

CALLS = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
ROOT = {"host": os.environ.get("DB_HOST", "127.0.0.1"), "user": "root", "password": os.environ.get("DB_ROOT_PASSWORD", "")}
db_name = "rbench_cost_" + uuid.uuid4().hex[:8]
admin = pymysql.connect(**ROOT, autocommit=True)
with admin.cursor() as cursor:
	cursor.execute(f"create database `{db_name}` character set utf8mb4 collate utf8mb4_unicode_ci")
	cursor.execute(f"create table `{db_name}`.`tabProbe Parent` (name varchar(140) primary key, title varchar(140)) engine=InnoDB")


def per_call(function):
	"""Median of five rounds, in microseconds per call."""
	rounds = []
	for _ in range(5):
		start = time.perf_counter()
		for i in range(CALLS):
			function(i)
		rounds.append((time.perf_counter() - start) / CALLS * 1e6)
	return round(statistics.median(rounds))


def raw_connection(driver):
	settings = {"host": ROOT["host"], "user": ROOT["user"], "password": ROOT["password"], "database": db_name, "charset": "utf8mb4"}
	if driver == "mysqlclient":
		import MySQLdb

		return MySQLdb.connect(**settings)
	return pymysql.connect(**settings)


results = {}
try:
	with tempfile.TemporaryDirectory() as sites:
		os.mkdir(os.path.join(sites, "cost.localhost"))
		for driver, flag in (("mysqlclient", 1), ("pymysql", 0)):
			with open(os.path.join(sites, "cost.localhost", "site_config.json"), "w") as handle:
				json.dump({"db_name": db_name, "db_user": ROOT["user"], "db_password": ROOT["password"],
					"db_host": ROOT["host"], "use_mysqlclient": flag}, handle)
			raw = raw_connection(driver)
			cursor = raw.cursor()

			def raw_select(i):
				cursor.execute("select 1")
				cursor.fetchall()

			def raw_insert(i, prefix=f"raw-{driver}-"):
				cursor.execute("insert into `tabProbe Parent` (name, title) values (%s, %s)", (f"{prefix}{i}-{time.perf_counter_ns()}", "t"))

			row = {"raw select 1": per_call(raw_select), "raw insert": per_call(raw_insert)}
			raw.rollback()
			raw.close()

			frappe.init("cost.localhost", sites_path=sites)
			frappe.connect()

			def rust_select(i):
				frappe.db.sql("select 1")

			def rust_insert(i, prefix=f"doc-{driver}-"):
				frappe.get_doc({"doctype": "Probe Parent", "name": f"{prefix}{i}-{time.perf_counter_ns()}", "title": "t"}).insert()
				if i % 400 == 399:
					frappe.db.commit()  # stay under the prototype's write budget

			row["select 1 through Rust"] = per_call(rust_select)
			row["document insert through Rust"] = per_call(rust_insert)
			frappe.db.rollback()
			frappe.destroy()
			results[driver] = row
finally:
	with admin.cursor() as cursor:
		cursor.execute(f"drop database `{db_name}`")
	admin.close()

print(f"calls per round: {CALLS}; median of 5 rounds; microseconds per call")
print(f"{'':32}{'mysqlclient':>12}{'pymysql':>10}")
for key in results["mysqlclient"]:
	print(f"{key:32}{results['mysqlclient'][key]:>12}{results['pymysql'][key]:>10}")
