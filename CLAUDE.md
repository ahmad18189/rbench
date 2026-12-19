# Rust replacement for Bench and Frappe

Spec: `docs/SRS.pdf` (text in `docs/SRS.txt`). Requirements: `requirements/register.csv`.
Pinned upstream commits: `baseline.json`. Status and layout: `README.md`.
The Rust framework (RFrappe) is a separate repo: github.com/ahmad18189/rfrappe.

## Commands

- In Docker: `docker compose up -d`, then prefix commands with `docker compose exec dev`
- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --all --check`
- `tools/upstream <repo> <path>` prints a pinned upstream file

## Rules

- ERPNext, CRM and HRMS are never modified, patched or special-cased.
- Reference behaviour comes from the pinned source, cited as `repo:path:line`, not from memory.
- Nothing is "compatible" or "passed" without a comparison against the reference (SRS p.29).
- `crates/bench-protocol` is copied in RFrappe: change both together.
- The binary is `rbench`; never install it as `bench` outside an isolated test environment.
- Unknown or unimplemented commands fail visibly; they are never passed on silently.

## Personas and skills

- Agents: `frappe-expert` (reference behaviour, read-only), `rust-developer` (Rust side),
  `compat-qa` (verification and the register).
- Decisions on the Python/Rust boundary go through the `debate` skill and are recorded in
  RFrappe's `docs/decisions/`; CLI decisions go in `docs/decisions/` here. Use `requirement` to work an SRS ID and `upstream-ref` to read the reference.
