# Eval suite census: time sources

Read at nessa-agent ea562d80 (2026-12-07). Part of the [evaluation suite](../eval-suite.md) contract. Print the current table with `node verification/eval/census/time-sources.mjs --markdown` (`--json` for data, no flag for every site at file:line). The scanner skips `#[cfg(test)]` and `#[cfg(kani)]` items, `tests/`, `benches/` and `examples/`, and counts all of `nessa-timer` as the clock.

## Rust call sites outside the clock

| Crate | Total | Instant::now | allow disallowed_methods | certificate validity | elapsed | sql time | tokio::time::Instant | tokio::time::interval | tokio::time::interval_at | tokio::time::sleep | tokio::time::timeout | tokio::time::timeout_at |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| nessa-gateway | 65 | 0 | 0 | 0 | 0 | 0 | 12 | 8 | 0 | 0 | 38 | 7 |
| nessa-conversation | 40 | 4 | 1 | 0 | 0 | 0 | 4 | 1 | 0 | 8 | 18 | 4 |
| nessa-sandbox | 13 | 0 | 0 | 13 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| nessa-server | 11 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 8 | 1 |
| nessa-app | 9 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 8 | 0 |
| nessa-postgres | 9 | 0 | 0 | 0 | 0 | 9 | 0 | 0 | 0 | 0 | 0 | 0 |
| nessa-attachments | 6 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 5 | 0 |
| nessa-sdk | 6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 6 | 0 |
| nessa-webhooks | 6 | 0 | 1 | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 2 |
| nessa-client-core | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 3 | 0 |
| nessa-sandbox-runner | 5 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 3 | 0 |
| nessa-mcp-authorization | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 2 |
| nessa-auth | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| nessa-changes | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| nessa-deployment | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| nessa-device-pairing | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 |
| nessa-mcp | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 |
| nessa-model-egress | 2 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 |
| nessa-aws-setup | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| nessa-cognito-aws | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| nessa-placement | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| **all** | **193** | 4 | 3 | 14 | 2 | 10 | 26 | 11 | 2 | 8 | 97 | 16 |

Clean: nessa-agent-credentials, nessa-agent-launch, nessa-app-package, nessa-aws, nessa-backup, nessa-desktop-notices, nessa-device-client, nessa-gateway-endpoint, nessa-host-core, nessa-images, nessa-issues, nessa-kms-aws, nessa-local-database, nessa-local-storage, nessa-peer-gateways, nessa-policy-table, nessa-projection, nessa-protocol, nessa-secrets, nessa-sql, nessa-ssh-forward, nessa-telemetry, nessa-terminal-helper, nessa-timer, nessa-types, nessa-vault

| Area | Kind | Date.now() | performance.now() | setTimeout( |
|---|---|---:|---:|---:|
| src | production | 8 | 15 | 62 |
| src | test | 21 | 8 | 90 |
| verification | production | 317 | 125 | 105 |
| verification | test | 14 | 4 | 12 |

`verification/eval/clock-clean/` holds one empty file per clean crate. A T0 pull request moves one crate's sites onto `nessa_timer::clock` and adds an empty file named after that crate.

## Who keeps time, and whether a sim clock can reach it

| Source | Where | Reachable by a warp? | What a test does instead |
|---|---|---|---|
| `nessa_timer::clock` | `crates/nessa-timer/src/clock.rs` | yes, with `sim-clock` (E3) | |
| Module-wide escape in the conversation service | `crates/nessa-conversation/src/application/mod.rs:217` (`mod service`) | no, until T0 removes it | T0 |
| Other `allow` escapes | `nessa-attachments/src/lib.rs:117`, `nessa-webhooks/src/infrastructure/mod.rs:23` (test doubles and a test certificate) | not needed | |
| tokio `timeout`/`timeout_at`/`interval`/`interval_at`/`Instant` outside the clock | 152 sites, table above | no, until T0 moves them | T0 |
| Postgres `clock_timestamp()` for leases and audit | `nessa-postgres/src/lease.rs:64-212`, `audit.rs:12` | no: the database keeps its own clock | the lease TTL is a setting (`lease.rs:131-175`, minimum 10 ms) |
| Egress ledger time | `SqlLedger::now` in `nessa-model-egress/src/infrastructure/ledger_sql.rs`: `nessa_timer::clock` on SQLite, `clock_timestamp()` on Postgres | the gateway's own reads on SQLite; not on Postgres, whose clock replicas share, and not in `nessa egress serve`, which reads no control folder, so a story that starts it must not warp the wall | `set_store_clock` under `contract-tests`, already in the stress build |
| Sandbox certificate validity | `nessa-sandbox/src/infrastructure/secret_workload.rs:229-236` checks against the `now` it is given; `workload_signing.rs:23-24,60-61,90-91` dates certificates | wall warps only where no sandbox or egress runs | short TTLs |
| Egress server certificate | `SERVER_CERTIFICATE_TTL`, `nessa-server/src/composition/egress.rs` (24 h default) | no | `NESSA_EGRESS_CERTIFICATE_TTL_SECS` (60 s to 7 days) |
| Local namespace lease | `DEFAULT_LOCAL_LEASE_TTL`, `nessa-gateway/src/env/namespace_lock.rs` (1 h default) | no | `NESSA_LOCAL_LEASE_TTL_MS` (100 ms to 24 h) |
| Pairing TLS | `nessa-auth/src/adapters/pairing/tls.rs` (`verify_server_cert`, `verify_client_cert`) | not a time read: raw public keys carry no dates and both verifiers ignore rustls's `UnixTime` (`_`); the scanner counts only a named `UnixTime` | nessa-auth is clock-clean |
| Real agent CLIs, sandbox runners, MCP servers | child processes | no | durations set per run; a real CLI a story starts talks to a scripted model |
| mock-agents and fake providers | child processes | yes, through `clock.jsonl` in their control folder (E2a, E3) | |
| Desktop window | Chromium and WebKit pages | yes, through `page.clock` (`clock.window`, E3); used today by `usage-limit.mjs:67` and `gateway-states.mjs:414` | |
| Native window (tauri-driver) | outside the suite | no | stays outside |
| Harness `Date.now()` | 317 in `verification/` production files (table above) | not a participant | the eval core reads time only through `verification/eval/src/time.ts` |

## Corrections to the plan

- The module-wide escape is at line 217, not 216.
- T0's size: 126 tokio timeout and interval sites plus 26 tokio `Instant` uses in 23 crates, not about 115 in about 62 files. `socket.rs` is part of nessa-gateway's 65.
- On Postgres the egress ledger reads its time from the database, not from `nessa_timer`, so a warp cannot cross a budget day there; stories that cross a day use `set_store_clock`, which the stress build already compiles.
