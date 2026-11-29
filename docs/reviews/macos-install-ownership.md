# Review of Move to Applications recovery

SAU-9 and [#1528](https://github.com/nessalabs/nessa-agent/issues/1528). The
comparison base is baseline-docs draft [#1532](https://github.com/nessalabs/nessa-agent/pull/1532)
at `0095b3c8cc30acb77f6fbfac997da0bb9b05d610`. The frozen product
head remains `32c9a4d4d1a960dd74b3e6b857c30960fb07a74d`. Neither
the original installer nor the baseline charts were changed on their branches.

## Proposed model

The [proposed chart and transition table](../state/services/host/startup/proposed-install-ownership.md)
separate the local unanswered input, observer health, and the native revision.
The native gate remains the only admission and controlled close owner. Its
worker invokes the injected copy only after the injected receipt adapter
acknowledges intent; a possibly applied copy without an acknowledged result is
Uncertain. This proposal does not model the physical copy, its cleanup
classification, arbitrary reloads, or signed installation.

Checked on 2026-11-29 with the Nessa Docs pinned TLC 1.7.4 runner (limit:
2,000 distinct states and 20 seconds per model run). The final config explored
1,576 distinct states, with 12 rules held and none broken or unchecked. The
canonical combined spec/config digest is
`0e33f544ded77b2fa71d8c31cc442b5781893470e738f0c5562085f388016815`.
The spec hash is `79f7d51cc3e8ff925e54c1fced2ae86d9c547136830ef8f1446b461d90823857`
and the config hash is `9d2d759fda3f8efb8eed301e1fdcd97a9dd6a08c68844bde7bef50bf04b6a911`.
The catalog accepted 189 pages. The separate whole-atlas coverage report still
flags only `desktop-gateway-pairing`, also unmodeled on the exact comparison base.
The new chart rendered in the Nessa Docs browser.

With a built Nessa Docs checkout in `NESSA_DOCS_ROOT` and its checker installed:

```sh
node scripts/state-docs/check.mjs --models --page=proposed-install-ownership
node scripts/state-docs/probe-models.mjs --page=proposed-install-ownership
```

Each control in [install-ownership.mjs](../../scripts/state-docs/probes/install-ownership.mjs)
changes only the specified rule's mechanism in memory. All ten broke their
expected rule with no unchecked rules:

| Control | Violation observed |
| --- | --- |
| Hide recovery behind the unanswered Move | `UnansweredCanRecover` |
| Let a disconnected observer mask a retained result | `TerminalRemainsVisible` |
| Hide Failed behind a pending status check | `TerminalRemainsVisible` and `FailureRetainsExit` |
| Admit an old Move against the actionable Failed revision | `AdmissionAlwaysFresh` |
| Close after Move reserves the worker | `CancelCannotInterrupt` |
| Admit the queued Move after Cancel closes first | `CancelFencesDelivery` |
| Dispatch Move from Check status | `CheckNeverDispatches` |
| Accept an older observation over the newer revision | `ProjectionNeverRegresses` |
| Copy before intent is acknowledged | `CopyFollowsIntent` |
| Report Installed without an acknowledged outcome receipt | `InstalledRequiresAcknowledgement` and `UnacknowledgedIsUncertain` |

An independent read-only review compared the chart, model, and tests to the
exact frozen renderer and native gate. It found that the first abstraction hid
Closing on observer loss, erased retired callbacks, and overstated retry and
receipt coverage. The model now retains Closing and checks dropped workers. It
tags Check separately from the effects tested by its read-only invariant. A
hung check can be replaced while admission is unconfirmed. The ordering table
identifies the native refusal branch and the late callback cases. Captured
stale Move replies, retired observers, actual retries, and receipt adapter
failures have executable tests rather than being counted as bounded model
facts. The unchanged baseline native model owns publication and cleanup
classification.

Round one of local code review reproduced a confirmed Failed result stranded
behind a hung Check. It also found that retired reads could still accumulate in
the native host and that the worker drop rule lacked an admitted-path regression.
The revised model treats confirmed Failed as authoritative, makes retry a
separate connected action, and retains the native wait separately from the
screen's observation session. The release path has one replaceable native
waiter. A new native read wakes the superseded read without a heartbeat or
effect. An injected panic at outcome recording now exercises the admitted
worker, which settles Uncertain through its reservation drop.

## Executable boundaries

- `startup-refused.test.ts` retires one observer, delivers its obsolete result,
  publishes Installed from the fresh observer, and then delivers an older
  Copying acknowledgement. The renderer keeps Done. It also delivers Failed
  while a check is pending and proves that only a connected, explicit retry
  sends the new revision.
- `load-fallback.mjs` delivers two same-revision heartbeats after a lost observer
  without answering the original Move, and separately fails the old observer
  after the Move reply has already shown Done. In both engines, each case sends
  one Move; the recovery case also reaches native Cancel. The reload fixture
  confirms Cancel stays disabled when an admitted copy is known but the
  observer fails. A third ordering retains Failed and both recovery controls
  while an observation is still hung. These use fake native IPC.
- The Rust tests run the admitted offer with an unavailable store, refused
  intent, an unacknowledged outcome, success, and a blocked copier. They check
  the observed result, the native arbitration, and whether adapters ran. A
  file receipt written through the admitted worker retains the same attempt,
  initiator, source, and destination in both records. This is independent of
  the mounted or signed packaged macOS test.

The source checkpoint is `48fda7ad9fbb061944eb00c00517743218bbf09f`.
The full focused load-fallback script held 24/24 in Chromium and WebKit in
both dev and production modes. The two original browser regressions failed when run against the
frozen renderer, and that run also exposed Cancel during a known copy after
observer loss. The new Failed case failed against the first isolated
candidate and held on the corrected tree. Focused Vitest held 56/56; changed lint
and typecheck passed. The Linux Tauri host held 18/18 startup checks, including
the admitted storage, copier, receipt panic, and observer replacement tests;
targeted host Clippy passed. No Mac or signed acceptance is claimed.
