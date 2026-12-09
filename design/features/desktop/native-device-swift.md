# Feature: Native device Swift harnesses and bindings contract

## User intent

From [native-submissions.md](../../../docs/state/services/client/native-submissions.md) and [crates/nessa-device-client/README.md](../../../crates/nessa-device-client/README.md): the seven Swift 6 verification harnesses for `nessa-device-client` (`check-saved`, `check-paired`, `check-worker`, `check-submit-lane`, `check-product-request`, `check-simulator`, and `check-joined-record`) live beside the crate under `crates/nessa-device-client/tests/swift/`, match the production Swift worker sources and Rust ignored integration probes, and compile cleanly under Swift 6 strict concurrency on macOS.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| NATDEV-001 | All seven `nessa-device-client` Swift verification harnesses are present beside the crate, match the production Swift worker sources and Rust paired/joined-record test hooks, and pass Swift 6 strict concurrency checks when compiled on macOS. | `spec-test: verification/eval/desktop/stories/native-device-swift.ts` |

## Scenarios

- `native-device-swift-harnesses-and-bindings-contract` (`NATDEV-001`): verify the four production Swift files in `crates/nessa-device-client/swift/`, the seven Swift harnesses in `crates/nessa-device-client/tests/swift/`, the Rust paired and joined-record test hooks in `crates/nessa-server`, and on macOS with `swiftc` compile and run the standalone Swift 6 `check-submit-lane.swift` and `check-product-request.swift` probes.
