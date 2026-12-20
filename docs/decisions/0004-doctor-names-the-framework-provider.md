# 0004: `rbench self doctor` names the framework provider

Status: decided 2026-12-20, with RFrappe's decision 0004 (site context and package identity).
Requirement: ARC-02 ("inspect module origins, installed distributions and CLI versions; reject an
environment with two providers").

## Question

How does an operator see, from the CLI, which `frappe` a bench runs, the replacement's build
apart from the Frappe release it targets, and that only one provider is installed?

## Decision

`rbench self doctor` gains one check, `frappe provider`. It runs the bench's own interpreter
from `sites/`, as the framework is run, imports `frappe` and lists the installed `frappe`
distributions. It writes nothing.

- RFrappe: `ok`, "RFrappe <build> (compatibility target Frappe <release>) from <path>", from
  `frappe.build_info()`.
- Stock Frappe: `ok`, "Frappe <version> from <path>".
- Two providers: `fail`, with RFrappe's refusal or the list of distributions, and how to keep one.
- No framework: `fail`, with the install command.

`bench version` is left as stock prints it: the `frappe` row shows the compatibility target, so
Bench's version checks and CRM's hooks see the release they expect. `rbench --version` stays
rbench's own.

## Rejected

- **A build line in `bench version`.** Its output is the framework's command, compared with stock
  by CLI-03; scripts parse it.
- **A new `rbench framework` command.** `self doctor` is where an operator already looks for an
  environment problem.

## What would reopen it

A tool that needs the build in `bench version`'s own output, or a cost of the import in doctor
that operators notice.
