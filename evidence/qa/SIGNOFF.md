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

Platform for all: Linux aarch64. The sign-off accepts arm64 runs; an x86-64 run is still open.
