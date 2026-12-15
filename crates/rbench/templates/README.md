# Templates taken from Bench

`supervisor.conf`, `nginx.conf` and `502.html` are unmodified copies of
`bench/config/templates/` from Bench 5.31.1 (commit
`660bc2898500dc33828056c1228e5a1d538573b1`, https://github.com/frappe/bench), which is licensed
under the GNU General Public License v3. They are rendered as they are so that the generated
configuration is the same text stock Bench writes. Do not edit them; a change in behaviour belongs
in `src/setup.rs` and in `docs/cli-differences.md`.

Decision (15 Dec 2026, project owner): the copies stay. Consequence: an `rbench` binary that embeds
them has to be distributed under GPL-3 terms. The project is licensed under GPL-3.0-or-later (see `LICENSE` at the top of the repository).
