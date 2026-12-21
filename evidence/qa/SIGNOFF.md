# Sign-off of the QA-04 records

The owner reviewed these records as the QA-04 reviewer (until D6 names others) and signed them
off on 2026-12-19. Each record keeps `"reviewer": "the owner: not yet signed"` as it was written;
this file is the sign-off, and names each record by the SHA-256 of its `manifest.json`, so a
record changed after the sign-off no longer matches.

| Requirement | Record | rbench commit | Run ended | manifest.json SHA-256 (first 16) |
|---|---|---|---|---|
| CLI-01 | `pair-b` | c38f6d7 | 2026-12-19T17:08:58+00:00 | `73c2b13c84405d3f` |
| CLI-02 | `cli-02` | 681d595 | 2026-12-19T18:17:51+00:00 | `bc2efe859f78f7fa` |
| CLI-04 | `pair-b` | c38f6d7 | 2026-12-19T17:08:58+00:00 | `73c2b13c84405d3f` |
| CLI-04 | `cli-05` | edd9e27 | 2026-12-19T17:19:15+00:00 | `2575c5ee19063076` |
| CLI-05 | `cli-05` | edd9e27 | 2026-12-19T17:19:15+00:00 | `2575c5ee19063076` |
| CLI-06 | `pair-b` | c38f6d7 | 2026-12-19T17:08:58+00:00 | `73c2b13c84405d3f` |
| CLI-06 | `cli-06-sigint` | 9c6bbbc | 2026-12-19T17:10:42+00:00 | `9a475f9a22d66cb3` |
| ENV-01 | `env-01` | 681d595 | 2026-12-19T18:08:50+00:00 | `91f040c673614310` |
| ENV-04 | `env-04` | 681d595 | 2026-12-19T18:35:39+00:00 | `9680b483d103b21b` |
| ENV-06 | `env-06` | f7337a4 | 2026-12-19T17:05:54+00:00 | `d8c33dd847d5742a` |


A second sign-off, on 2026-12-20, by the owner in the same role:

| Requirement | Record | rbench commit | Run ended | manifest.json SHA-256 (first 16) |
|---|---|---|---|---|
| CLI-03 | `cli-03` | a59fd79 | 2026-12-19T18:58:42+00:00 | `4866a7e4a4ae36d1` |
| ENV-02 | `env-02` | 33aef5f | 2026-12-19T20:02:48+00:00 | `b0c31b9849c2efef` |
| ENV-03 | `env-03` | 33aef5f | 2026-12-19T20:18:59+00:00 | `512239c6ef26ece5` |
| ENV-05 | `env-05-serve` | 0b9c774 | 2026-12-19T20:20:54+00:00 | `3ce1322a65d2a8f9` |
| ENV-05 | `../env-05` (the build; its `manifest.json` is rbench's asset manifest) | 0a4c965 | | `d66ae801dc19c545` |

ENV-05's serving check fetched every page, file and import over HTTP; it did not run the
JavaScript in a browser.

A third sign-off, on 2026-12-20, by the owner in the same role. The record is in RFrappe
(`evidence/arc-02` at https://github.com/ahmad18189/rfrappe):

| Requirement | Record | RFrappe commit | Run ended | manifest.json SHA-256 (first 16) |
|---|---|---|---|---|
| ARC-02 | RFrappe `evidence/arc-02` | 49d43ca | 2026-12-20T08:16:50+00:00 | `e194e7100ed18f2c` |

ARC-02's pair: part of C (stock Bench on RFrappe's environment) and part of D (`rbench self
doctor` on RFrappe). BOT-05 was not signed off: its pass condition names patch execution, which
RFrappe cannot run yet.

A fourth sign-off, on 2026-12-20, by the owner in the same role. The records are in RFrappe
(https://github.com/ahmad18189/rfrappe), both made at RFrappe 9ece733 (code as 8366de7):

| Requirement | Record | RFrappe commit | Run ended | manifest.json SHA-256 (first 16) |
|---|---|---|---|---|
| ARC-01, ARC-03, ARC-04, ARC-05 | RFrappe `evidence/p3-r2` (tools/p3-serve, 0 differences) | 9ece733 | 2026-12-20T13:24:24+00:00 | `eb7ee3fce10e357b` |
| ARC-01, ARC-04, ARC-05 | RFrappe `evidence/m5-r3` (tools/m5-lifecycle, 33 of 33) | 9ece733 | 2026-12-20T13:24:26+00:00 | `384d067665990df3` |

Pair C: stock-built sites on one bench, RFrappe framework, against stock Frappe 16.66.0 under
Frappe's gunicorn fork (54b59ca, `-w 2 --preload`) and rq 2.6.1. Accepted with ARC-05's stated
differences: a Rust panic is raised as a Python exception and the worker keeps serving (a
decision is still to be made), a non-deadlock InternalError in a job takes the generic path, and
an after-commit failure is logged rather than written as an Error Log.

Platform for all: Linux aarch64. The sign-off accepts arm64 runs; an x86-64 run is still open.

ARC-03 re-signed on 2026-12-21 by the owner in the same role. The record behind the fourth
sign-off (RFrappe `evidence/p3-r2`) had no step that ends in a 5xx response, and RFrappe's code
then left the request's database connection open after a 500 until that worker's next request
(found by QA in BOT-03 batch 5a; the same `application()` and refusal path at RFrappe 77c2db5).
It was fixed in RFrappe 643a785: the rollback runs before the refusal leaves and `application`
calls `frappe.destroy()` when no body is returned. `tools/p3-serve` gained a permanent step,
`arc03-500` (an unhandled error after a write), checked right after the call, and no longer
silences any ARC check. The new record:

| Requirement | Record | RFrappe commit | Run ended | manifest.json SHA-256 (first 16) |
|---|---|---|---|---|
| ARC-03 | RFrappe `evidence/p3-r3` (tools/p3-serve) | 643a785 | 2026-12-21T14:35:40+00:00 | `01cce3200f23d445` |

Pair C, as above. Every ARC check in it passes: on `arc03-500`, Threads_connected is back at
baseline on both sides right after the call, the write is rolled back and the probes are clean.
The record's own status is `fail` because the run also counts 21 BOT-03 differences (8 calls
that RFrappe does not build yet and refuses visibly with a 500: `/api/v2`, the 404 page,
RPC through `form_dict.cmd`, the Error Log snapshot, link titles, `expand`, and the checks on
those calls); none is an ARC check. The owner accepts ARC-03 on it with those differences.
