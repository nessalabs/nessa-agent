---
id: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window"
title: "open, dismiss, and reopen the desktop window"
kind: "statechart"
status: "implemented"
summary: "Opening the desktop shows its native window and restores its local
  workspace view."
parent: "desktop-workspace"
sourceRevision: "a33b9ece96a1b5c4373d039f458b4e1f151f104f"
sources:
  - "src-tauri/src/desktop_window.rs"
  - "src-tauri/tests/dictation_close_acceptance/native.rs"
  - "src-tauri/tests/packaged_dictation_close/native.rs"
  - "src-tauri/tests/packaged_dictation_close/native/controls.rs"
  - "src-tauri/tests/packaged_dictation_close/native/dispatch.rs"
  - "src-tauri/tests/packaged_dictation_close/native/dispatch/admission.rs"
  - "src-tauri/tests/packaged_dictation_close/native/driver.rs"
  - "src-tauri/tests/packaged_dictation_close/navigation.rs"
  - "src-tauri/tests/packaged_dictation_close/process.rs"
  - "src-tauri/tests/packaged_dictation_close_gate.rs"
  - "src-tauri/tests/packaged_dictation_close/gate.rs"
  - "src-tauri/src/lib.rs"
  - "src-tauri/src/tray.rs"
  - "src-tauri/src/roles.rs"
  - "src-tauri/src/call_pill.rs"
  - "src/panel/ui/composer-tray.tsx"
  - "src-tauri/tauri.conf.json"
  - "src/desktop/main.tsx"
  - "src/desktop/dependencies.ts"
  - "src/desktop/voice/adapters/webrtc-transport.ts"
  - "docs/ARCHITECTURE.md"
  - "docs/adr/done/238-desktop-workspace-frontend.md"
diagramLinks: {}
diagramDetails:
  - diagram: 1
    node: Preparing
    section: One native Close and one desktop document
  - diagram: 1
    node: NotDismissed
    section: Fail visible and verify reopen
model:
  spec: tla/services/desktop/workspace/open-dismiss-and-reopen-the-desktop-window.tla
  config: tla/services/desktop/workspace/open-dismiss-and-reopen-the-desktop-window.cfg
work:
  - id: dictate-close-handoff
    title: Qualify retirement and microphone stop before native Close hides the
      desktop
    anchor: { diagram: 1, node: Preparing }
modelCheck:
  sourceRevision: "a33b9ece96a1b5c4373d039f458b4e1f151f104f"
  checker: tlc-1.7.4
  date: 2026-12-04T19:28:34.428Z
  config: tla/services/desktop/workspace/open-dismiss-and-reopen-the-desktop-window.cfg
  modelDigest: f2125464c23359c1c5381c01d12a3b453da363045c11540539bfd42d08c8b428
  states: 308
  held:
    - DockBeforeFocus
    - ReopenOrQuit
    - DockRemovalAfterHide
    - DockBeforeShow
    - HideNeedsLiveAck
    - AckNeedsPhysicalClear
    - HideNeedsRetiredRenderer
    - HideNeedsNativeSender
    - NoDeferredHide
    - NoRetiredWrite
    - NoEarlyReadmission
    - PermissionClearRequiresProof
    - ReplacementGrantRequiresClear
    - NoPriorFinalAfterOpenGrant
  broke: []
  unchecked: []
---
# open, dismiss, and reopen the desktop window

Opening the desktop shows its native window and restores its local workspace view. Dismissing hides that surface according to the native window policy.

Tray and Dock actions can bring it back. Window visibility does not say whether agent work stopped or whether a conversation was deleted.

## Current native window policy

```mermaid card=lifecycle title="Native desktop window today"
stateDiagram-v2
    [*] --> Hidden
    Hidden --> Showing: Startup, Nessa Panel's Open Nessa app or tray Open Nessa, or Dock reopen
    Showing --> Visible: Show succeeds / unminimize and focus attempted
    Showing --> Hidden: Missing window or show failure / log
    Visible --> HiddenWithDock: Close [macOS Dock] / hide
    HiddenWithDock --> Showing: Dock reopen
    Visible --> Exited: Close [no Dock] / quit Nessa, Nessa Panel keeps running
    note right of Visible
        Logical window policy projection.
        Unminimize/focus success is not confirmed.
        Closing keeps workspace memory while app lives.
    end note
```

The desktop branch of [native window events](../../../../../src-tauri/src/lib.rs)
prevents destruction and hides on macOS, where the Dock reopens it. Elsewhere
Close quits Nessa; the tray belongs to Nessa Panel, a separate process
([run the menu-bar panel as its own app](../../host/startup/menu-bar-panel-app.md)),
which keeps running and opens Nessa again. Nessa itself has no tray, so the
model's tray branch is no longer reachable. A message from the panel and the
macOS open events run the same
[open owner](../../../../../src-tauri/src/desktop_window.rs), which reuses the
WebView; it does not remount the composer. Focus updates the
[Talk pill](../../../../../src-tauri/src/call_pill.rs), whose open action also
uses that owner. Neither focus nor a retained renderer is an acknowledgment of
dictation retirement or microphone cleanup.

## Proposed native Close when Dictate is enabled

This is a prerequisite for [Dictate into the composer](../chat/dictate-into-the-composer.md),
not available behavior. If a person uses native **Close** and the native policy
would hide rather than exit, keep the desktop visible until the current document
has retired Dictate and the exact capture adapter proves Dictate is no longer
capturing and cannot start a capture left over from that open. This promise
does not cover minimize, system Hide, focus or visibility events, `pagehide`,
quit, or destruction. It does not stop Talk, dismiss the pill, change the panel,
or alter the existing tray/Dock policy.

```mermaid card=lifecycle title="Proposed close-to-hide handoff"
stateDiagram-v2
    [*] --> Open
    Open --> Preparing: Native Close [would hide and Dictate enabled] / prevent Close, target Prepare
    Preparing --> Preparing: Current document dispatches Prepare / retire result and suspend admission
    Preparing --> Hidden: Live Ack [exact stop or no pending capture proved] / consume flight and hide in the same native turn
    Preparing --> NotDismissed: Live Ack [native hide fails] / consume flight and keep window state
    Preparing --> NotDismissed: Missing receiver, delivery failure, deadline, or superseded / no hide
    Hidden --> Open: Verified reopen / grant the new generation only
    NotDismissed --> Open: Verified open or document replacement / grant the current generation only
    class Open start
    class Preparing waiting
    class Hidden success
    class NotDismissed refused
```

### One native Close and one desktop document

The host owns the live flight; the desktop draft owner owns result admission;
the capture adapter owns physical stop. Use typed messages with the following
identity and direction, not a broadcast or a renderer-originated request to hide.

| Shape | Owner and meaning |
| --- | --- |
| `DocumentScope { desktopWebView, documentEpoch, openGeneration }` | Host-issued binding to the exact trusted top-level desktop document and its current open. A matching window label or URL alone is not document identity. Navigation invalidates the old identity before the replacement can register. |
| `CloseFlight { scope: DocumentScope, closeId }` | Host allocates a fresh one-use Close ID within that scope when it synchronously prevents a native Close-to-hide. Duplicated clicks while one flight is pending coalesce; a later explicit Close in that scope uses a different ID. |
| `Prepare { flight: CloseFlight }` | Host to the registered current document only. An unregistered, wrong, or obsolete target never authorizes hide. The renderer consumes a newer applicable Prepare once on its workspace mutation boundary. |
| `Ack { flight: CloseFlight, proof: DictateQuiescent }` | Current document to host on its bound reply path, after logical retirement and adapter confirmation. The host verifies the reply's real sender as well as the complete payload and consumes it at most once. Silence and errors are not acknowledgments. |
| `OpenGrant { scope: DocumentScope }` | Host to the registered current document only after successful show or verified replacement of a successfully presented desktop. A newer scope permits a new Dictate attempt; it never resumes an old attempt or authorizes an old callback. |

The native click or send is not a renderer mutation. A final accepted before
the renderer dispatches Prepare, including one accepted after the native
click, remains ordinary editable text. At that dispatch the renderer
atomically retires the old result binding and suspends new Dictate admission
before asking the adapter to settle. Every subsequent partial or final from
the old attempt is ignored. Cancellation or retirement is not physical proof.

The proof pertains to the outgoing Dictate scope and its exact adapter work.
If that scope was idle, confirm there was no outstanding request or handle.
If it was recording or already releasing, confirm that the exact handle
stopped. If permission was pending, obtain a terminal outcome that cannot
produce a grant, or wait for the late grant, dispose its exact handle, and
confirm stop. A free logical reservation, a stop request, a timer, a zero
track count before the permission callback, and renderer navigation prove
none of this. The adapter must keep unresolved obligations across renderer
replacement or availability must remain closed. A different attempt's stop
cannot satisfy that obligation. Idle or Talk-only on a Dictate-enabled build
can acknowledge without stopping Talk when the Dictate adapter is already
quiescent. When Dictate is disabled and no such obligation can exist, use the
existing native path directly.

### Fail visible and verify reopen

On a missing receiver, delivery error, deadline, or uncertain stop, do not
hide or remove Dock presence, and report that Close did not complete. Never
retry automatically and never arm Dictate from an error, timeout, or reply.
If Prepare never reaches the renderer, there is no renderer retirement to
claim; if it already reached or subsequently reaches the still-matching
renderer, retirement and outstanding cleanup still stand. A stale Prepare
cannot mutate a newer document or open generation. An explicit later Close
may use a fresh flight; repeated preparation does not restore authority.

Reopen or reload invalidates the old flight without consuming an old Ack. The
host serializes this invalidation, Ack validation and the ensuing native hide
attempt; a validation result cannot be queued as an unguarded future hide. A
duplicate, stale, or post-deadline Ack has no effect. A fresh Close at or
after the deadline may start a new flight even before the old timer is
delivered; that timer cannot expire the new flight. Failed hide leaves the
renderer suspended if retired. Only a verified open with a new scoped grant
and no unresolved prior Dictate capture re-enables admission. Merely focusing,
unminimizing, delivering a late Ack, or remounting a renderer does not do so.
The host does not wait synchronously on the renderer's reply.

The private renderer fixture dispatches one workspace mutation that retires
the result and suspends admission. Its runner tracks every outstanding
Dictate permission and stop in one ledger keyed by the workspace's
own lifetime identity from desktop store composition,
independent of the shared lease and of any runner façade. Recreating a
runner or wrapping the store's dispatch methods cannot make the ledger
appear empty or bind that workspace to a
different document. A request
rejected without a terminal guarantee or a stop that does not confirm the
exact handle leaves the endpoint unable to acknowledge or rearm. A
replacement document cannot infer proof from an empty new runner; the
native owner must withhold its open grant unless the outgoing work was
proved clear. The fixture does not wire a native transport or authorize
production Dictate.

The fixture composes the receiver only with its trusted document binding.
An ordinary runner cannot call OpenGrant or Prepare, and a raw workspace
action cannot install either transition. The bound receiver issues
one-use workspace evidence for the exact state being changed. The
workspace consumes it synchronously; neither a look-alike payload nor an
older action can change its accepted scope.

| Reentrant renderer ordering | Workspace decision |
| --- | --- |
| New OpenGrant arrives while retired permission is unresolved, including during Prepare's abort notification | Suspend and retire if needed. Refuse the grant without advancing its accepted generation or replacing the current Close flight. |
| New OpenGrant arrives with exact cleanup proved but Prepare was missed | Retire the old result and publish the new generation in the same workspace transition. A previously issued final cannot write afterward. |
| OpenGrant or Prepare runs in a subscriber while a start is being published | The start checks that its exact attempt still owns admission before it calls the permission adapter. |
| A newer transition is processed while a previously issued Ack is in flight | The Ack keeps its old flight. The host rejects it; transport delivery confers no authority. |

### Release qualification

The packaged fixture opens a real Tauri/Wry native window serving the packaged
desktop origin. Attach through Tauri's public main-thread WebView seam and
preserve the original Wry navigation delegate's policy and callbacks. Stage
the first fixture navigation only after the observer is attached; startup of
the existing configured product desktop is outside that evidence. Use the
actual native sender, current-document marker and exact navigation, rather
than a window label, a URL alone or a caller-supplied epoch.

After a same-view, same-URL replacement, release a parked reply from the old
document so its continuation actually submits a Close Ack. Require an
observed old-sender refusal; absence of delivery doesn't prove rejection.
Before release of the current reply, keep the replacement visible. An
independent synthetic adapter withholds proof until it either proves a
terminal no-grant outcome or confirms disposal of the exact capture handle.
Try an Ack without that proof, a wrong-handle stop, a late reply after expiry,
and a replacement-scope payload from the retired sender. Require current
success to consume the flight and attempt native hide before returning from
the same main-thread callback. A failure must leave the existing policy
unchanged, including whether Dock presence is retained. Exercise tray and
Dock reopen, and keep Talk and its pill independent of Dictate-only cleanup.
Where the fixture exercises a routing entry point rather than a physical click,
name that limit. The fixture must not call any microphone or provider API.

#### Fixture dispatch and live teardown

This describes the test host, not product Close. The worker sequences the
test, but the queued action gains authority only on the main thread. `State`
and `Gate` retain authority over the document and Close flight. The
installation owns held replies, WebKit handlers, and the navigation proxy.
The fixture supplies the same route and handler identity to the embedded
scripts, the native bridge, and the separate observation probes.

```mermaid
stateDiagram-v2
    [*] --> Queued
    Queued --> Refused: main reaches action at or after deadline
    Queued --> Admitted: main enters before deadline
    Admitted --> Exercising: exact state permits the effect
    Admitted --> Stopping: catch Rust action unwind
    Refused --> Stopping: fixture fails
    Exercising --> Stopping: test ends or reports an error
    Stopping --> Witnessed: main settles held replies and restores the live view
    Stopping --> Failed: cleanup failed or could not be witnessed
    Witnessed --> Exited: observe sentinel request and normal runtime exit
    Witnessed --> Failed: exit evidence missing
```

| Ordering | Authority and disposition | Fixture evidence |
| --- | --- | --- |
| Worker timeout precedes main admission | The worker cancels only unclaimed work. The main-thread claim checks its own cutoff before effects. A missed cutoff cannot consume Ready or bind. | Hold the real callback until worker timeout, then observe refusal and still-pending Ready. A pure admission check also expires a queued claim without worker cancellation. |
| Main admission precedes worker timeout | The callback has already started; a lost response does not retract the action. The fixture fails without claiming rollback. | The normal bind is the timely neighbor. The admission check verifies that a worker cancellation and a second main claim both lose once main is admitted. |
| Bind is attempted after the document changed | `State` checks view, committed navigation, marker and native sender; `Gate` requires exact synthetic clearance. Dispatch timing alone is not document authority. | Same-URL replacement and both old-sender ACK refusals remain required. |
| Rust action unwinds before taking Ready | The main-thread action catch takes the installation once and begins live cleanup; it does not wait for Tauri Exit to do so. | Inject a panic inside the real bind callback before it takes Ready. Require the typed unwind and exact WebKit promise rejection. |
| Live cleanup precedes Exit | Stop fixture effects, remove handlers and verify the Wry delegate identity. WebKit evaluation observes handler absence in the registered worlds and Ready rejection when it was held. Exit attests normal shutdown separately. | The child controls require ordered fault, cleanup and Exit receipts and their distinct nonzero statuses. The normal path still requires the ordinary PASS receipt. |

Missing native evidence is a failed run. A destroyed document cannot attest a
promise result. The fixture does not claim recovery from native abort, foreign
unwind, permanent event-loop failure, or an effect already in progress.

Keep Dictate disabled on each operating system, native WebView, and adapter
combination until it demonstrates the exact document binding and serialized
native ordering, including both retained policies wherever applicable. Use
browser fakes for dispatch-order races; use the actual packaged app and
adapter for capture/indicator stop, permission denied and unanswered, late
grant and confirmed disposal, false or missing proof (including timeout),
reopen/reload and stale or duplicate replies. Verify idle and Talk-only
close, Talk pill/reopen, no-tray exit and hide-failure behavior without
regression. Preserve the macOS 14.0 deployment target; no platform support
or device behavior is established by this model.

## Further reading

[Source](../../../../../src-tauri/src/desktop_window.rs) · [Related source](../../../../../src-tauri/src/lib.rs)

## Model coverage

Disposition: direct model. The bounded rule model section names this owner, its guarded transitions and the finite design checked. Pure value parsing and geometry stay with the linked source contracts. No claim is made that a checked design is an implementation proof.

The source checkpoint covers the shipped Close paths, the standalone
Cocoa probe, and the test-only packaged fixture. The hosted macOS 26.7.2
run on the earlier fixture head `cb8282ff` observed both retired replies
refused, exact synthetic stop before hide, and timeout without hide.
That is not runtime evidence for this checkpoint or the installed app.
The private host and renderer proofs are design provenance,
not product code at that checkpoint. There is no product Dictate adapter
on main. Talk's browser transport can stop the exact returned DOM tracks,
but a local cancellation, timeout or destroyed document supplies no
terminal permission receipt. No packaged Close transport, native Close
hide execution, or physical microphone stop is qualified by the standalone
probe.

## Bounded rule model

The native desktop_window owner sets Dock presence before show/focus. A failed show can leave Dock presence enabled. Dismiss removes Dock presence only after hide succeeded; a failed hide does not pretend the window disappeared. Without tray or Dock reopen capability close requests Quit. Each native command is serialized at its synchronous owner boundary; this is command ordering, not an OS visibility guarantee, and failed focus/unminimize remain tolerated effects. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

The legacy branch retains those transitions and four invariants. Separate
proposed schedules cover idle Close and failure, one live capture, one pending
permission that can grant after cancellation, one eligible final, or two Close
flights with old acknowledgments still deliverable. The second flight can
follow a timeout in the same scope, a new open generation, or a replacement
document. Quiescence is one independent physical state, not inferred from
logical retirement; “Clear” follows a modeled terminal permission outcome or
exact stop, or starts with no capture work. The pending-permission schedule
also times out and replaces the document before the old work settles; the
replacement cannot receive an open grant until there is terminal evidence.
The model abstracts one capture obligation and a trusted adapter. It splits
actual native sender identity from payload correlation: an old document can
present otherwise-current data without earning authority. Ack consumption and
the success or failure of the hide attempt are one host transition; there is
no persisted state with accepted Ack and a deferred hide. It does not prove sender authentication, adapter
stop semantics, native visibility, document registration, or every combination
of its schedules. An unanswered request may remain pending indefinitely;
deadlock checking is off and no progress/fairness condition is asserted.

Run the scoped baseline and controls with the existing Nessa Docs checker:

```sh
page=desktop-workspace-open-dismiss-and-reopen-the-desktop-window
node scripts/state-docs/check.mjs --models --page="$page"
node scripts/state-docs/probe-models.mjs --page="$page"
node docs/state/tla/services/desktop/workspace/DesktopClose-witnesses.mjs \
  "$NESSA_DOCS_ROOT" "$TLC_JAVA" "$TLC_JAR"
```

The canonical controls weaken hide on send or deadline, exact close identity,
permission quiescence, and retirement before a final. The witness command
checks reachability on unchanged model text by looking for counterexamples to
the negation of each intended path; those are not safety failures or receipts.
