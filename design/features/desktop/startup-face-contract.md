# Feature: Startup face asset and page-load regression contract

## User intent

From [startup-observation.md](../../../docs/state/services/host/startup/startup-observation.md): the desktop host's `src-tauri/src/page_load.rs` diagnostic and its embedded startup face assets pass the synthetic Tauri boundary regression harness (`cargo test`).

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PAGELOAD-001 | Compiling and running `src-tauri/src/page_load.rs` and `src/host/startup-*` against the synthetic Tauri host harness (`probe.rs` / `host.rs` / `state_main.rs`) passes `cargo test`. | `spec-test: verification/eval/desktop/stories/startup-face-contract.ts` |

## Scenarios

- `startup-face-assets-and-refusal-catalogue-integrity` (`PAGELOAD-001`): stage `src-tauri/src/page_load.rs`, `src-tauri/src/page_load/state.rs`, `src/host/startup-*`, and the synthetic harness in a temporary crate seeded from `Cargo.lock`, and assert `cargo test` exits 0.
