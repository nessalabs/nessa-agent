# Feature: Host service and remote SSH host CLI lifecycle

## User intent

From [host-install.md](../../../docs/state/services/host/remote/host-install.md) and [remote-operation.md](../../../docs/state/services/host/remote/remote-operation.md): `nessa service` stages, activates, rolls back, repairs, prunes, and uninstalls a Linux host gateway while issuing secret-redacted receipts and revocable credentials; `nessa host` manages remote SSH hosts end-to-end (`list`, `add`, `status`, `update`, held forward, `open`, refusal cases, and `remove --uninstall`).

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| HOSTSVC-001 | `nessa service` installs, serves health on unix socket and TCP, issues and revokes credentials without writing secrets to receipts, rolls back broken updates preserving data, enforces namespace locking, repairs after SIGKILL or uninstall, prunes, and purges cleanly. | `spec-test: verification/eval/desktop/stories/host-service.ts` |
| HOSTREM-001 | `nessa host` lists SSH config hosts, adds and updates remote hosts with rollback on broken bundles, maintains a held SSH forward across master recovery and auth/hang transitions, opens and revokes browser sessions, refuses forwarding-disabled/auth-required/wrong-gateway hosts, and removes cleanly. | `spec-test: verification/eval/desktop/stories/remote-host.ts`, `spec-test: verification/eval/desktop/stories/remote-host-rollback.ts` |

## Scenarios

- `host-service-install-rollback-repair-and-purge` (`HOSTSVC-001`): run `nessa service` against a fake systemd user session in an isolated `HOME` through status, install `0.0.1`, health, identity, credential issue/re-issue/revocation/wrong-gateway refusal, broken `0.0.2` rollback, `0.0.3` upgrade, namespace lock refusal, `SIGKILL` + repair, prune, uninstall keeping data, repair, and `uninstall --purge`.
- `remote-host-add-update-forward-open-and-remove` (`HOSTREM-001`): run `nessa host` against fake SSH hosts and a local laptop gateway through `list`, `add`, `status`, duplicate alias refusal, `0.0.3` update, idempotent re-add, held forward lifecycle, `host open` + `SIGINT` revocation, forwarding/auth refusals, wrong-gateway `remove --uninstall` refusal, `remove --uninstall`, and forgotten-host update refusal.
- `remote-host-broken-update-rolls-back` (`HOSTREM-001`): add `box` at `0.0.1`, then `nessa host update` with a bundle whose gateway exits at once is refused `health_failed_rolled_back`, the host still serves `0.0.1`, and the laptop keeps one remote row for the same gateway. It is its own check because the host waits out its full health window (90 attempts, 1 s apart) before it rolls back.
