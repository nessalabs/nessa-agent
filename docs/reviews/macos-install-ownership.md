# Review of Move to Applications recovery

SAU-9 and [#1528](https://github.com/nessalabs/nessa-agent/issues/1528). The
comparison base is baseline-docs draft [#1532](https://github.com/nessalabs/nessa-agent/pull/1532)
at `0095b3c8cc30acb77f6fbfac997da0bb9b05d610`. The frozen product
head remains `32c9a4d4d1a960dd74b3e6b857c30960fb07a74d`. Neither
the original installer nor the baseline charts were changed on their branches.

## Proposed model

The [corrected chart and transition table](../state/services/host/startup/observe-the-app-install.md)
separate the local unanswered input, observer health, and the native revision.
The native gate remains the only admission and controlled close owner. Its
worker invokes the injected copy only after the injected receipt adapter
acknowledges intent; a possibly applied copy without an acknowledged result is
Uncertain. This proposal does not model the physical copy, its cleanup
classification, arbitrary reloads, or signed installation.

Checked on 2026-11-29 with the Nessa Docs pinned TLC 1.7.4 runner (limit:
2,000 distinct states and 20 seconds per model run). The final config explored
1,576 distinct states, with 13 rules held and none broken or unchecked. The
canonical combined spec/config digest is
`cad5ec949b71cec67c6b3ee5aa1ec51dc77b92ebd97fd664a83b400e42720081`.
The spec hash is `52a354c8333c9871cba604244c106b6e77ca8b670b15c1adb4b884f0032b4b7a`
and the config hash is `74c0d4bfbcdc6a1e1bd08cd611733581d7df7cab04f8cd8b34233a496a729aa1`.
The catalog accepted 189 pages. The separate whole-atlas coverage report still
flags only `desktop-gateway-pairing`, also unmodeled on the exact comparison base.
The new chart rendered in the Nessa Docs browser.

The original hashes apply to the [exact #1533 tree](https://github.com/nessalabs/nessa-agent/tree/8b89461e11ffce5b6d34093f8e299e3b52a5ccc2). Check out that tree to reproduce them. The cumulative candidate retains those rules under the name MacAppInstallRecovery and adds the first-read rule described below. With a built Nessa Docs checkout in `NESSA_DOCS_ROOT` and its checker installed:

```sh
node scripts/state-docs/check.mjs --models --page=proposed-install-ownership
node scripts/state-docs/probe-models.mjs --page=proposed-install-ownership
```

Each control in [install-ownership.mjs](../../scripts/state-docs/probes/install-ownership.mjs)
changes only the specified rule's mechanism in memory. The original eleven broke their
expected rule with no unchecked rules:

| Control | Violation observed |
| --- | --- |
| Hide recovery behind the unanswered Move | `UnansweredCanRecover` |
| Let a disconnected observer mask a retained result | `TerminalRemainsVisible` |
| Hide Failed behind a pending status check | `TerminalRemainsVisible` and `FailureRetainsExit` |
| Hide Check status during an admitted copy behind the last successful read | `AdmittedWorkCanRecheck` |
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

Round two found the same dependence in a different state: the Move reply had
established Copying but an older status read never answered. The last success
still looked connected, so the screen waited for a failure that might never
arrive. This prompted an ownership change, not another transport special case.
An active copy always offers a read-only Check status; transport only gates
whether the renderer can offer a new Move. Native arbitration is unchanged.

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
  observer fails. Additional orderings keep Failed visible while a read hangs
  and let a person check Copying without waiting for a transport error.
  These use fake native IPC.
- The Rust tests run the admitted offer with an unavailable store, refused
  intent, an unacknowledged outcome, success, and a blocked copier. They check
  the observed result, the native arbitration, and whether adapters ran. A
  file receipt written through the admitted worker retains the same attempt,
  initiator, source, and destination in both records. This is independent of
  the mounted or signed packaged macOS test.

The source checkpoint is `7500c9d6419767607ca86d36b9e34f4231d5624b`.
The production load-fallback script held 26/26 across Chromium and WebKit.
Focused Vitest held 56/56; changed lint and typecheck passed.
The two original browser regressions failed when run against the
frozen renderer, and that run also exposed Cancel during a known copy after
observer loss. The Failed case failed against the first isolated candidate.
The held-read case failed against the second candidate and held on the
corrected tree.
The Linux Tauri host held 18/18 startup checks, including
the admitted storage, copier, receipt panic, and observer replacement tests;
targeted host Clippy passed. No Mac or signed acceptance is claimed.

Round three independently reviewed the final product commit against
`0095b3c8`. It traced native admission, observation and receipt correlation
and the renderer's recovery controls; it found no remaining implementation
defects in scope. Its renderer run held 13/13. It did not independently rerun
the model, Linux host suite, or browser matrix.

## Consolidated documentation

The cumulative source commit is `347143c67154ee8d9bc094554bb19b5df71a66a1`. Its
tree is identical to the complete reviewed #1533 tree before documentation
consolidation. The [current screen owner](../state/services/host/startup/observe-the-app-install.md)
uses the checked recovery rules. The old screen model and its deliberately
failing examples remain reproducible from the historical #1532 tree; they are
not a second active installer contract.

The prepared branch receipts for host composition, native installation, screen recovery
and retained storage publication apply to the cumulative source commit.
The four models held 29 rules, and 25 isolated negative controls broke the
expected rules. The gateway's independent deferred-stage source was unchanged
from its earlier checkpoint; that receipt is not advanced. These results do
not qualify a different main-target tree or a signed Mac build.

## Actual main comparison

The prerequisite #1527 landed as `f1db6a8f47e4adfc9bf6a77dc9d6892d6f4f7448`.
The cumulative source commit against that main is
`8546ee545619c49f03b516a28566d0bf6c675e59`. Its 55-file comparison includes
the installer and correction together. All changed installer and verification
paths match the prepared candidate. The shared probe registry also retains
the newer main controls for installed-app limits and teardown.

The four affected source owners listed above were compared against the
assembled main-based source and freshly checkpointed. Host composition,
native installation, screen recovery and storage publication again held 29
bounded rules. Gateway service source is unchanged; its independent
checkpoint was not advanced. This assembly inherits main's newer Cargo
lock and cannot reuse the exact #1533 package result as its own evidence.

The final main-based review found one additional ordering: the renderer had no
snapshot and both displayed actions were disabled if the first status read did
not answer. The [screen owner](../state/services/host/startup/observe-the-app-install.md)
now starts before the first reply. TLC explored 1,604 states and held 14 rules;
the two first-read controls independently remove Check status or Cancel while
the first sample is held, and both violate `FirstReadCanRecover`.

The production browser regression failed in Chromium and WebKit with the
previous renderer (26/28), and passed with the correction (28/28). It clicks
Check status before any snapshot, confirms a fresh read restores Move without
sending it, delivers a retired observer's higher revision, and verifies it has
no effect. Cancel goes through the host boundary. Native admission, the worker,
and retained storage are unchanged in this correction, so the native install
and storage pages keep their earlier source checkpoints. The first-surface and
screen-recovery checkpoints advance to `9a3251949f298b79a4586b7c40c642345b1ae7b8`.

An independent review of `1d15064` found that the same button could change
from Check status to Move between mouse-down or Space-down and release. The
native revision was now fresh, so the host could not distinguish the changed
intent. Check and Move now use separate DOM controls and the native gate is
unchanged. The production regression holds the first read, presses Check,
delivers Idle, and verifies that release sends no Move. A separate activation
then sends the visible revision once. Chromium and WebKit cover both input
methods. The bounded model holds 15 rules across 1,604 states, and a control
that lets the label at release reassign a Check press violates
`CheckReleaseCannotMove`. The screen and first-surface receipts record this
correction's committed source.

The final structural review found that the separate controls were correct but
used the dark label color for an outline drawn outside the button on black.
The two-engine focus probe measured 1.17:1 for both Check and Move before the
styling correction. The keyboard ring now uses the startup surface's light
foreground; both engines confirm the focused outline is at least 3:1.
The bounded lifecycle model intentionally does not model color or focus.

The remaining accessibility follow-up uses the existing status region to
announce when the first actionable Idle snapshot makes Move available. It
does not focus the newly available command; a separate Tab can reach it,
and an old Check activation still cannot trigger it. The production focus
probe checks both the readiness text and the absence of automatic focus.

## Failed retry after a replacement read

The renderer derives the retained Failed heading and live-region text from the
same readiness decision as Move. An older reply cannot reconnect the retained
snapshot. A current reply at the same Failed revision can reconnect it, and a
duplicate then leaves the text unchanged. The move command and native admission
are unchanged.

At source `f25da62051578f1fd4859133fb30fc30811064e1`, the 320 × 320
production fixture held in Chromium and WebKit: both recorded one live-region
change over the fresh reply and heartbeat, no Move autofocus or copy on release
of the held Check key, and one explicit retry at revision 2. Reverting the text
projection while keeping freshness restored Finder guidance and zero retry
announcements in both engines. With the freshness guard absent, both engines
offered Move after the lower revision. Independent review found that the retired
reader should return the same valid Failed revision as the fresh reader. The
fixture now checks that delivery separately from the current reader's lower
revision. These are browser DOM assertions, not a VoiceOver or signed acceptance
run.

On 2026-11-29, canonical TLC 1.7.4 held 19 rules over 1,604 states, with the same
one-admission bound and no fairness. All 18 screen-model controls broke their
expected rule. The four new controls retained Finder while Move was actionable,
reconnected retained Failed revision 2 from Copying revision 1, repeated the cue
on a same-revision heartbeat, and suppressed the cue when the retained Failed
revision reconnected. The raw spec and config SHA-256 are
`b784642ec2449c7d700d971b8086a548c4e9507760dfe0acc093df438e96e3bf` and
`c036398659ca3bec6b2555be9ed59c1d4e2f41c67cf770b3455ddd599c09559f`.
The [screen chart](../state/services/host/startup/observe-the-app-install.md)
stores the canonical combined digest and exact checkpoint. The commands are the
scoped model and probe commands above, plus:

```sh
node verification/desktop/scripts/load-fallback.mjs --mode prod --engine chromium,webkit
pnpm exec vitest run src/startup
```
