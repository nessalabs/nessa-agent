# Codebase structure: Testing conventions

Back to [Codebase structure](../codebase-structure.md).

This page maps where test builders live, how tests are mounted and invoked, and
how to structure repetitive test cases without hiding failures or breaking
evidence checks. Merge gates and evidence requirements live in
[CODING_STANDARDS.md](../../CODING_STANDARDS.md#rules-and-their-evidence).

## Canonical per-port test builders (`support/`)

Shared test harnesses, world builders, and fake port implementations live in
per-crate `tests/support/` directories (or feature-local `support.rs` modules),
such as:

- `crates/nessa-gateway-sessions/tests/support/`
- `crates/nessa-gateway-people/tests/support/`
- `crates/nessa-github-provider/tests/support/`
- `crates/nessa-github-access/tests/support/`
- `crates/nessa-client-core/tests/support/`
- `crates/nessa-device-client/tests/support/`
- `crates/nessa-catalog/tests/support/`
- `crates/nessa-local-storage/tests/support/`
- `crates/nessa-conversation-stores/tests/conversation/support.rs`

Before writing a bespoke mock for a port trait, check the owning crate's
`tests/support/` directory first and reuse or extend its builder. Bespoke mocks
drift when port contracts gain invariants or fields, and duplicate setup logic
across test files.

## Table-driven tests vs `macro_rules!` test generators

Choose between a table loop and a `macro_rules!` generator based on whether
cases are fast synchronous checks or async integration scenarios:

- **Table-driven loops** — use only for fast, stateless synchronous matrices
  (parsers, validators, codec round-trips, policy decision tables) via a
  `check(case)` helper. Collect every failing case into a `Vec<String>` and
  assert it is empty at the end so one failing row does not mask later rows in
  the same matrix.
- **`macro_rules!` test generators** — use for repeated async integration
  scenarios (for example, running the same contract against multiple store
  backends or protocol variants, as in `on_every_store!` in
  `crates/nessa-enterprise/tests/authority.rs` or `handoff_test!` in
  `crates/nessa-acp/tests/acp/contracts/model_steering.rs`). Generating one
  `#[tokio::test]` function per case preserves `cargo nextest` parallelism,
  per-test timeout and failure isolation, and verbatim `spec_*` test names for
  evidence checking.

## Running `crates/*/tests/` mounted via `#[path]` or `include!`

Many crates keep unit-test files under `crates/<crate>/tests/` but mount them
into the library crate using `#[path = "../tests/..."]` or `include!("../tests/...")`
rather than compiling them as Cargo integration-test binaries (for example,
`crates/nessa-conversation`, `crates/nessa-acp`, `crates/nessa-mcp-client`,
`crates/nessa-agent-tools`, `crates/nessa-server-backup`, and
`crates/nessa-gateway-cloud`).

Because those modules are compiled as part of the library target:

- Run them with `cargo test -p <crate> --lib <filter>` (not `--test <name>`).
- Running `cargo test -p <crate> --test <name>` only works for standalone Cargo
  integration-test targets directly under `crates/<crate>/tests/*.rs` (or listed
  in `[[test]]` in `Cargo.toml`).

## `spec_` naming and `Required scenarios:` mapping

Feature files under `design/features/` list behavior rules with a
`Required scenarios:` line in kebab-case:

```markdown
- Every rule states one behavior.
  Required scenarios: dropped-connection-resumes-where-it-was, newest-wins
```

Rust tests proving a rule use the naming pattern
`spec_<prefix>_<num>_<snake_slug>` (for example,
`spec_sim_001_a_list_says_what_there_is_or_the_first_thing_missing`), where
`<snake_slug>` matches the kebab-case scenario slug with `-` replaced by `_`.
TypeScript and Playwright tests use `[ID|test|scenario] title`.
`scripts/spec-evidence.sh` checks that every required scenario in a diff-affected
feature file has a matching test name; keep the verbatim `spec_<prefix>_<num>_<snake_slug>`
function name even when generating tests with `macro_rules!`.
