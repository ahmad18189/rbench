"""HTTP scenario for tools/trace-run: requests through Frappe's own WSGI application, in process.

Usage (from the bench's sites folder, under tools/trace-run ... script):
    http.py <site> <password file> <result.json>

Each step is a request a browser or API client makes. A step that fails is recorded with its
status and goes on; the result file lists every step.
"""

import json
import re
import sys

site, password_file, result_path = sys.argv[1:4]
password = open(password_file).read().strip()

from werkzeug.test import Client  # noqa: E402

from frappe.app import application  # noqa: E402

client = Client(application)
BASE = {"HTTP_HOST": site, "wsgi.url_scheme": "http"}
csrf = {"token": None}
results = []
TODAY = "2026-12-19"


def call(name, method, path, data=None, query=None, expect=(200,)):
	headers = {"Accept": "application/json"}
	if csrf["token"]:
		headers["X-Frappe-CSRF-Token"] = csrf["token"]
	kwargs = {"headers": headers, "environ_base": BASE, "query_string": query, "base_url": f"http://{site}/"}
	if data is not None:
		kwargs["data"] = json.dumps(data)
		kwargs["content_type"] = "application/json"
	response = client.open(path, method=method, follow_redirects=method == "GET", **kwargs)
	body = response.get_data(as_text=True)
	ok = response.status_code in expect
	results.append({"step": name, "request": f"{method} {path}", "status": response.status_code, "ok": ok,
		"error": None if ok else body[:300]})
	try:
		return json.loads(body)
	except ValueError:
		return body


def message(value, *keys):
	value = value.get("message", value.get("data")) if isinstance(value, dict) else None
	for key in keys:
		value = value.get(key) if isinstance(value, dict) else None
	return value


call("login", "POST", "/api/method/login", {"usr": "Administrator", "pwd": password})
page = call("desk page", "GET", "/app", expect=(200,))
if isinstance(page, str) and (found := re.search(r'csrf_token\W+([0-9a-f]{20,})', page)):
	csrf["token"] = found.group(1)
call("setup wizard", "POST", "/api/method/frappe.desk.page.setup_wizard.setup_wizard.setup_complete", {"args": {
	"language": "English", "country": "United States", "timezone": "America/New_York", "currency": "USD",
	"full_name": "Trace Admin", "email": "trace@example.com", "company_name": "Trace Co", "company_abbr": "TC",
	"chart_of_accounts": "Standard", "fy_start_date": "2026-01-01", "fy_end_date": "2026-12-31", "setup_demo": 0,
}})
page = call("desk page after setup", "GET", "/app/home")
if isinstance(page, str) and (found := re.search(r'csrf_token\W+([0-9a-f]{20,})', page)):
	csrf["token"] = found.group(1)
call("logged user", "GET", "/api/method/frappe.auth.get_logged_user")
call("doctype meta", "GET", "/api/method/frappe.desk.form.load.getdoctype", query={"doctype": "Sales Invoice"})

call("customer", "POST", "/api/resource/Customer", {"customer_name": "Trace Customer", "customer_type": "Company"})
call("item", "POST", "/api/resource/Item", {"item_code": "TRACE-ITEM", "item_name": "Trace Item",
	"item_group": "All Item Groups", "stock_uom": "Nos", "is_stock_item": 0, "standard_rate": 100})
invoice = call("sales invoice, submitted", "POST", "/api/resource/Sales Invoice", {
	"customer": "Trace Customer", "company": "Trace Co", "posting_date": TODAY, "due_date": TODAY,
	"set_posting_time": 1, "items": [{"item_code": "TRACE-ITEM", "qty": 2, "rate": 100}], "docstatus": 1})
invoice_name = message(invoice, "name")
if invoice_name:
	call("invoice read", "GET", f"/api/resource/Sales Invoice/{invoice_name}")
	call("form load", "GET", "/api/method/frappe.desk.form.load.getdoc",
		query={"doctype": "Sales Invoice", "name": invoice_name})
	call("print view", "GET", "/printview", query={"doctype": "Sales Invoice", "name": invoice_name}, expect=(200,))
	call("general ledger report", "POST", "/api/method/frappe.desk.query_report.run", {
		"report_name": "General Ledger", "filters": {"company": "Trace Co", "from_date": "2026-01-01",
		"to_date": TODAY, "group_by": "Group by Voucher (Consolidated)"}})
	call("invoice cancel", "POST", "/api/method/frappe.client.cancel",
		{"doctype": "Sales Invoice", "name": invoice_name})
call("list view", "POST", "/api/method/frappe.desk.reportview.get", {
	"doctype": "Sales Invoice", "fields": '["name","customer","grand_total","docstatus"]', "page_length": 20})
call("link search", "POST", "/api/method/frappe.desk.search.search_link", {"doctype": "Customer", "txt": "Trace"})

call("employee", "POST", "/api/resource/Employee", {"first_name": "Trace", "last_name": "Person", "gender": "Male",
	"date_of_birth": "1990-01-01", "date_of_joining": "2025-01-01", "company": "Trace Co", "status": "Active"})
call("hrms app page", "GET", "/hrms")
call("crm lead", "POST", "/api/resource/CRM Lead", {"first_name": "Trace", "last_name": "Lead", "email": "lead@example.com"})
call("crm app page", "GET", "/crm")
call("crm leads list", "POST", "/api/method/frappe.client.get_list", {"doctype": "CRM Lead", "fields": ["name", "status"]})
call("logout", "POST", "/api/method/logout")

with open(result_path, "w") as handle:
	json.dump(results, handle, indent=1)
print(f"http: {sum(r['ok'] for r in results)} of {len(results)} steps ok")
for r in results:
	if not r["ok"]:
		print(f"  failed: {r['step']} ({r['status']}): {(r['error'] or '')[:160]}")
