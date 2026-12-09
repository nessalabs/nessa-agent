# Feature: Linux linger setup step

## User intent

From [launch-and-choose-the-first-surface.md](../../../docs/state/services/host/startup/launch-and-choose-the-first-surface.md): during onboarding on Linux, the setup window offers to keep Nessa running when logged out (`data-linger="offer"`), records acceptance via `linger_accept` (`data-linger-claim="yes"`), and displays an honest non-claim state when linger is unsupported (`data-linger="unsupported"`, `data-linger-claim="no"`).

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| LINGER-001 | The onboarding Linux linger step renders `offer` with `data-linger-claim="no"`, transitions to `data-linger-claim="yes"` on Keep it running, and renders `unsupported` without calling `linger_accept`. | `spec-test: verification/eval/desktop/stories/linux-linger.ts` |

## Scenarios

- `linux-linger-offer-enable-and-unsupported-states` (`LINGER-001`): drive the setup window with bridged `linger_status`/`linger_accept` through `offer` -> `enabled` (`accepts === 1`) and `unsupported` (`accepts === 0`).
