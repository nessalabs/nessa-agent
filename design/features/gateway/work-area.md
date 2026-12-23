# Feature: The gateway's work area

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "the goal is to maximally
cover this decrease our build times and blat raidus for any change use DDD to
properly seperate concers and build hexagoanl design and dependency inversions
and such so we can maximally test everything as well"
([issue 2634](https://github.com/nessalabs/nessa-agent/issues/2634)).

The work area is what sessions work on: artifacts, issues, plugins and the
records plugins keep. Its handlers and the parts behind them sat in
`nessa-gateway`, so a small change to one compiled the whole gateway again.
Nothing a person sees changes. [One way into the gateway](gateway-call.md) owns
how a request reaches an area, and [Borders and build times](../tooling/borders.md)
owns which crate may name which.

## Requirements

- **WORKAREA-001**: What installing, updating, setting up and removing a plugin does is decided in `nessa-installed-apps`, which itself touches no file, database, telemetry or wire contract. The types of the package crate it uses still live beside that crate's store.
  Required scenarios: the-border-check
- **WORKAREA-002**: Work on the plugin store runs away from the async threads, in the run that asked for it. Work that breaks is answered as lost, and the caller is told that the store is unavailable.
  Required scenarios: keeps-its-run, breaks, never-ran
- **WORKAREA-003**: The sizes a transfer allows are the sizes the wire contract publishes.
  Required scenarios: the-build

## Plan

| Part | Crate | Layer |
| --- | --- | --- |
| Use cases of plugins, and the ports `AppStore`, `AppsAudit`, `AppCredentialAuthority`, `AppConversations`, `AppProjects` | `nessa-installed-apps` | use cases |
| The plugins' store and audit | `nessa-gateway-work` | adapters |
| Putting them together | `nessa-server/src/composition/installed_apps.rs` | composition |

The store is synchronous, so its port has two parts: the work itself, and
`runner`, which says how that work leaves the async threads. `HeldStore` owns
the one lock and brings the answer back. Work that started finishes, also when
nobody waits for it any more, so a runner may not stop it.

What still sits in `nessa-gateway`, and why:

- The handlers of `apps.*`. They read and end transfers that belong to one
  connection, and the way in doesn't know the connection yet.
- What a plugin itself calls (records, issues, artifacts). Plugins don't come
  through the way in yet.
- The words of `nessa-apps-core` in the `apps.*` handlers. The gateway reads them
  through `nessa-installed-apps`, and stops when the handlers move.
- The tests of the use cases in `crates/nessa-gateway/tests/installed_apps`.
  They measure a list with the gateway's own answer, so they move with the
  handlers.

## Verification

- WORKAREA-001: `nessa-installed-apps` in `scripts/architecture/crate-layers.json`,
  checked by `node scripts/check-architecture.mjs`.
- WORKAREA-002: `store_work_keeps_its_run_and_a_broken_one_is_lost` in
  `crates/nessa-gateway-work/src/installed_apps/store.rs` for the real store, and
  `crates/nessa-installed-apps/tests/store_work.rs`.
- WORKAREA-003: two compile-time assertions in
  `crates/nessa-gateway/src/product/installed_apps.rs`.
