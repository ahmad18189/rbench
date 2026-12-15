# Default init, stock Bench and rbench side by side

`tools/pair-b-init-default` runs `init d --frappe-path ... --frappe-branch version-16 --python
python3 --skip-assets` with stock Bench 5.31.1 and with `rbench`, each in its own folder and each
starting from an empty crontab, then compares the results. Paths are normalised to `<ROOT>` and the
executable in the crontab line to `<EXE>`.

Recorded run (Linux arm64, dev container, Redis 8.0.2, 15 Dec 2026):

| Compared | Result |
| --- | --- |
| Exit status | same (0/0) |
| stderr | same |
| stdout | same, apart from the two lines in which rbench announces the crontab line (deliberate) |
| Crontab after init | same |
| `Procfile` (with the two Redis entries) | same |
| `config/redis_cache.conf`, `config/redis_queue.conf` | same |
| `config/redis_cache.acl`, `config/redis_queue.acl` | same (both empty) |
| `sites/common_site_config.json`, `patches.txt` | same |
| Listing of `config` and `config/pids` | same |

Also tried once, by hand, not compared with stock: `rbench start` in the bench rbench built started
`redis_cache` and `redis_queue` from the generated configs and both reported ready.

## What this does not show

- One run, one Redis version. The templates have branches for Redis older than 6.0 and 2.2; those
  are covered only by unit tests.
- The cache memory limit depends on the machine's memory; both tools ran on the same machine.
- The backup job was not left to fire, so the backup it would run was not observed.
- A crontab that already has other entries is covered only by a unit test.
- macOS was not tried.
