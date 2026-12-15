# ENV-06: concurrent config writes

Run on 15 Dec 2026 in the dev container (Linux arm64) on a bench with two real sites. One run of
25 rounds per writer.

`tools/env06-race <exe> <bench> <site> <out>` starts two writers on the same file, each setting a
different key 25 times, and a reader that parses the file in a loop:

- `common_site_config.json`: `config set-common-config` against the framework's `set-config -g`
- `site_config.json`: `set-url-root` against the framework's `set-config`

Before the race a nested third-party key and a typed number are added to the file.

| | reads parsed | both writers' last value kept | third-party key kept | typed value kept |
| --- | --- | --- | --- | --- |
| rbench, common config | 471 of 471 | yes | yes | yes |
| rbench, site config | 490 of 490 | yes | yes | yes |
| stock Bench, common config | 545 of 545 | yes | yes | yes |
| stock Bench, site config | 600 of 600 | yes | yes | yes |

rbench's setters take the lock Frappe's `set-config` takes and replace the file by rename
(`crates/rbench/src/cfglock.rs`). Stock Bench's setters take no lock and rewrite in place; in this
run they lost nothing either, so the run shows that rbench passes, not that stock fails. `set-config`
and `use` themselves are passed to Frappe unchanged.

Not covered: file ownership when the writer is another user, and Linux x86-64.
