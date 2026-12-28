# Codebase structure: Testing layout

Back to [Codebase structure](../codebase-structure.md).

Normative testing rules—reusing `support/` builders, table-driven sync loops vs
`macro_rules!` async test generators, and `spec_*` / `Required scenarios:`
naming—live in
[CODING_STANDARDS.md](../../CODING_STANDARDS.md#rules-and-their-evidence).
This page maps where those harnesses, generators, mounted test files, and
evidence checks live in the repository.

## Canonical per-port test builders (`support/`)

Shared test harnesses, world builders, and fake port implementations live in
per-crate `tests/support/` directories (or feature-local `support.rs` modules):

- `crates/nessa-gateway-sessions/tests/support/`
- `crates/nessa-gateway-people/tests/support/`
- `crates/nessa-github-provider/tests/support/`
- `crates/nessa-github-access/tests/support/`
- `crates/nessa-client-core/tests/support/`
- `crates/nessa-device-client/tests/support/`
- `crates/nessa-catalog/tests/support/`
- `crates/nessa-local-storage/tests/support/`
- `crates/nessa-conversation-stores/tests/conversation/support.rs`

## Existing `macro_rules!` async test generator examples

Reference examples for generating per-case `#[tokio::test]` functions across
multiple backends or scenarios:

- `on_every_store!` and `on_sql_stores!` in
  `crates/nessa-enterprise/tests/authority.rs` and `crates/nessa-enterprise/tests/calls.rs`
- `handoff_test!` in
  `crates/nessa-acp/tests/acp/contracts/model_steering.rs`

## Running `crates/*/tests/` mounted via `#[path]` or `include!`

Many crates keep unit-test files under `crates/<crate>/tests/` but mount them
into the library crate using `#[path = "../tests/..."]` or `include!("../tests/...")`
rather than compiling them as standalone Cargo integration-test binaries (for
example, `crates/nessa-conversation`, `crates/nessa-acp`,
`crates/nessa-mcp-client`, `crates/nessa-agent-tools`,
`crates/nessa-server-backup`, and `crates/nessa-gateway-cloud`).

Because those modules compile into the library target:

- Run them with `cargo test -p <crate> --lib <filter>` (not `--test <name>`).
- `cargo test -p <crate> --test <name>` only targets standalone integration-test
  binaries directly under `crates/<crate>/tests/*.rs` (or declared under
  `[[test]]` in `Cargo.toml`).

## Feature scenario evidence locations

- Feature files listing `Required scenarios:` in kebab-case live under
  `design/features/`.
- Evidence verification runs via `scripts/spec-scope.mjs` and
  `scripts/spec-evidence.sh`, matching kebab-case scenario slugs against the
  naming rules in
  [CODING_STANDARDS.md](../../CODING_STANDARDS.md#rules-and-their-evidence)
  (for example,
  `spec_sim_001_a_list_says_what_there_is_or_the_first_thing_missing` in
  `crates/nessa-gateway-simulators/tests/simulators.rs`).
