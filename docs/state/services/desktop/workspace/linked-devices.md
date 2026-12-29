---
id: desktop-linked-devices
title: Pair, approve and revoke a linked device
kind: statechart
status: implemented
summary: Settings shows the gateway's pairing state, approves the exact
  displayed device key, and rereads after uncertain changes.
parent: desktop-workspace
sourceRevision: "81a48dc900981a94058ea4d99d9586062105a60d"
sources:
  - src/desktop/settings/model/linked-devices.ts
  - src/desktop/settings/model/linked-devices.test.ts
  - src/desktop/settings/model/linked-devices-cancel.test.ts
  - src/desktop/settings/model/account-devices.ts
  - src/desktop/settings/ui/account-devices-group.tsx
  - src/desktop/settings/ui/linked-devices-tab.tsx
  - src/desktop/settings/ui/linked-devices-tab.test.tsx
  - src/desktop/settings/ui/settings-layout.tsx
  - src/desktop/adapters/linked-device.ts
  - src/desktop/settings/adapters/linked-devices-gateway.ts
  - src/desktop/settings/adapters/linked-devices-gateway.test.ts
  - docs/design/auth/device-pairing.md
  - src/desktop/devices/adapters/devices-gateway.ts
  - src/desktop/devices/adapters/introduced-phones.ts
  - src/desktop/devices/model/introduced-phones.ts
  - src/desktop/devices/ui/allow-phone-dialog.tsx
  - src/desktop/devices/ui/introduced-phone-tile.tsx
  - src/desktop/devices/ui/phone-request-notices.tsx
  - design/features/desktop/introduced-phone-approval.md
diagramLinks:
  Sharing: desktop-conversation-sharing
  Authority: auth
diagramDetails:
  - diagram: 0
    node: Ready
    section: Connection and request ownership
  - diagram: 0
    node: Acting
    section: Connection and request ownership
  - diagram: 1
    node: Claimed
    section: Approve the displayed key
  - diagram: 1
    node: Approved
    section: Approval is not activation
  - diagram: 2
    node: Shown
    section: The code's modal
  - diagram: 2
    node: Hidden
    section: The code's modal
  - diagram: 3
    node: Confirming
    section: Revoke and recover uncertainty
  - diagram: 3
    node: Rereading
    section: Revoke and recover uncertainty
model:
  spec: tla/services/desktop/workspace/linked-devices.tla
  config: tla/services/desktop/workspace/linked-devices.cfg
modelCheck:
  sourceRevision: "b14bdf40fc17117dba10024a3a9bd190d28cc990"
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:51.855Z
  config: tla/services/desktop/workspace/linked-devices.cfg
  modelDigest: a02a5ef3f73c35041ab5f6180be0a1ddae1500aee7923a239a7b811e093f0c83
  states: 32
  held:
    - ExactKeyApproval
    - RestartObserved
  broke: []
  unchecked: []
---
# Pair, approve and revoke a linked device

Settings → Devices → Phones shows the gateway's current linking state. Pair a device asks for a short-lived code; a claimed request shows a fingerprint for approval or denial. A paired owner phone may do what its owner may. A PeerRead gateway requires separate conversation shares; a same-person link adds no capability.

These charts follow the desktop reducer and its displayed invitation/device evidence. The gateway remains the authorization and physical enrollment owner. A sample window without a gateway offers no pairing action.

```mermaid
stateDiagram-v2
    [*] --> Checking
    Checking --> Off: Read says linking off
    Checking --> Refused: Owner admission refused
    Checking --> Ready: Linking on and current read answered
    Checking --> Unavailable: Read unanswered
    Unavailable --> Checking: Connected or quiet retry
    state Ready {
        [*] --> Idle
        Idle --> Acting: Action [connected and no request pending]
        Idle --> Reading: Quiet poll
        Reading --> Acting: Cancel [quiet poll and captured invitation still current]
        Acting --> Reading: Current response / retain action notice
        Reading --> Idle: Current read applies
    }
    Ready --> Unreachable: Transport unavailable / withhold controls
    Unreachable --> Checking: Reconnected
    Off --> Switching: Pair / request linking on, remember to pair after
    Ready --> Switching: Disable linking / request gateway change
    Switching --> Checking: Linking started in the running gateway / read again
    Switching --> Checking: Gateway drops and returns / read after reconnect
    Checking --> Ready: Read answers on [pair was pressed and nothing is open] / create a code
    Switching --> Unavailable: Wait expires / show saved or unconfirmed outcome
```

## Connection and request ownership

The reducer owns one current result and gives its request a sequence number. Only a reply matching that pending request can apply. Cancel may supersede a quiet poll while its read still physically runs. The old poll's reply cannot apply before or after cancellation and its reconciliation read. Other actions wait for the pending request; Cancel also waits for mutation-recovery reads, a linking restart or revoke confirmation. A poll does not erase an action's notice; an initial failed read can recover on a later poll.

Cancel carries the invitation identity displayed by the control. The reducer accepts it only while that invitation is still held. If a poll removes invitation A or replaces it with B before cancellation is admitted, the old A command is ignored. Cancel controls also change DOM identity with the invitation, so a gesture begun on A cannot be rebound to B. The adapter sends the captured identity to the gateway, which remains the cancellation authority.

Linking is turned on by pressing Pair while it is off; there is no switch
for it then. The reducer sends one linking change and keeps
`pairAfterLinking`; the first read after linking started, or for the gateway
that came back from a restart, settles it: on with nothing open creates a code, and off, an open code,
a refusal or a stalled restart drop the wait without a create (row L34 in
[device pairing](../../../../design/auth/device-pairing.md)). Turning phone
linking off is the switch under More options. Turning it on usually starts linking in the running gateway; turning it off restarts it. The switch holds the requested value through that restart and waits for a read after the connection has dropped. A lost acknowledgement does not prove the setting was unsaved. The restart deadline supplies a stalled/unconfirmed notice, not proof of process termination. UI unmount removes connection observers and timers; it does not undo an admitted gateway command.

```mermaid
stateDiagram-v2
    [*] --> AvailableCode: Create acknowledged / show code once
    AvailableCode --> Claimed: Current owner read shows claimed key
    Claimed --> Approved: Approve [displayed key and fingerprint] / send exact key
    Approved --> Staging: Current gateway status
    Staging --> Active: Current gateway status and credential list
    Approved --> Approved: Retryable activation stop / retain approval and offer retry
    Approved --> NeedsPairAgain: Permanent activation stop / retain approval
    NeedsPairAgain --> Terminal: Cancel confirmed
    Claimed --> Terminal: Deny acknowledged
    AvailableCode --> Terminal: Cancel or expiry confirmed
    Claimed --> Terminal: Terminal gateway status
    Active --> [*]
    Terminal --> [*]
```

## Approve the displayed key

Approve requires both the claimed key and its computed fingerprint. The command captures that exact key with the invitation identity. Without a fingerprint, approval is withheld while denial remains available. The gateway decides whether that invitation and key may be approved; the UI does not replace that authorization rule.

The Allow dialog for a phone of the account can also save "Always allow my devices". It approves the phone first and saves the choice after, so a phone that was not allowed changes nothing. The switch on the Devices page reads and saves the same choice (`pairings.getAccountDevices`, `pairings.setAccountDevices`); a refused change goes back to the saved one. The gateway owns the choice and does the allowing.

A code is returned once by creation and retained only in the mounted UI. A later pending read may show an invitation without recovering its secret. The view says the code was not shown rather than inventing one. Refresh first cancels the old invitation; a failed cancel prevents creation of another code.

## Approval is not activation

Approval can be committed while receiver staging or activation still needs work. A retryable activation stop offers retry; a permanent stop asks for cancellation and pairing again. NeedsPairAgain is a recovery instruction while approval can still be retained. Terminal requires a later cancellation or terminal enrollment status. Neither instruction proves that a previously approved credential has already been revoked.

A current read can skip intermediate phases shown in the chart. These boxes are evidence values, not a promise that the window observed every gateway step.

```mermaid
stateDiagram-v2
    [*] --> Offered: Linking on, no open code / Pair a device row
    Offered --> Shown: Create acknowledged / modal opens on the code
    Shown --> Hidden: Escape or close / code stays open, nothing sent
    Hidden --> Shown: Show code / same code, focus in the modal
    Shown --> Offered: Cancel confirmed / modal closes, focus to Pair a device
    Hidden --> Offered: Cancel confirmed from the row
    Shown --> Shown: New code / cancel then create
    Shown --> Spent: Injected clock passes the deadline / orb withdrawn
    Spent --> Offered: Current read omits invitation
```

## The code's modal

The reducer owns the code's state (open, used, cancelled, expired). Whether the modal shows it is view state only: closing remembers which invitation was closed, so the row offers Show code for that code, and a new code opens the modal again. Closing sends nothing. A device that uses the code is approved inside the modal, and a notice is said there while the modal is up.

The orb is drawn only for an open code whose deadline the window's injected clock (`useNow`, given by composition) has not passed, read again each second; the UI kit's countdown also reports expiry, which the reducer asks the gateway to record. The modal portals into Settings' own layer so it draws above the fixed Settings panel. The pairing screen handles the dialog's close-focus event and returns focus to the row's enabled control, or waits on the row while a read is out. That destination also holds when a pointer click left focus on an unrelated settings control before the dialog opened.

The active list is built from current credential metadata, excluding the session credential and revoked credentials. `linkedDeviceOf` recognizes an exact grant-action shape: `pairedReaderPermissions` from the client (`sessions.history`, `artifacts.read`: `shared`), or what the owner's phone holds, `ownerPhonePermissions`, in the issued order (`full`; the row says full access). A credential the gateway names in `outdated` of `credentials.list`, because none of its permissions is known or it no longer holds what its pairing gave, is `outdated` here: it can do nothing, says "set it up again" and can be removed. The share dialog offers `shared` devices only. The current metadata has no device marker or consent class, so it does not establish whether a row is a PeerRead gateway, a legacy DeviceRead credential, or a manually issued credential with the same actions. DeviceRead names the owner; PeerRead names the gateway principal. The gateway decides admission and share eligibility from its authoritative records. Creating a code here requests owner-phone enrollment; approval still names the displayed device key.

Web-tunnel controls share the adapter and Settings surface (drawn under `More options…` only while phone linking is on, since the tunnel carries the linking listener; kept open once shown or while a notice stands; the token field is never filled from the gateway) but have a separate [connectivity owner](../../gateway/tunnel-connectivity.md). Their lifecycle is outside these charts.

```mermaid
stateDiagram-v2
    [*] --> Listed
    Listed --> Confirming: Revoke [current listed credential]
    Confirming --> Listed: Cancel confirmation
    Confirming --> Revoking: Confirm [connected and no request pending]
    Revoking --> Rereading: Acknowledged or unanswered / retain distinct notice
    Rereading --> Removed: Current list omits credential
    Rereading --> Listed: Current list still contains credential
    Rereading --> Uncertain: Read unavailable / retain notice
    Uncertain --> Rereading: Next eligible read
    Removed --> [*]
```

## Phones introduced through Nessa Cloud

A phone signed in to the owner's Nessa Cloud account can ask to pair without a code ([ADR 2111](../../../../adr/todo/2111-account-introduced-phone-pairing.md)). The gateway lists it as an ordinary enrollment in phase `claimed` carrying an `introduction` (device name, platform), and pushes `pairings.waitingChanged`, the whole set still waiting, on every change and once when the session starts. The client hands a late subscriber the latest set, as it does `reviews.waitingChanged`.

- **Devices**, in the sidebar and in Settings, draws each waiting phone first, as a phone tile with the attention dot ("Wants to connect"). `devices-gateway.ts` is the window's one reader of `pairings.waitingChanged` (`scripts/architecture/stream-owners.mjs`) and the only place the page, the notices and the sidebar's count take these phones from: the gateway sends the whole set when a session starts, so a window that lost its connection is right again as soon as it is back, and the page's quiet reads leave them alone.
- **Allow and Decline** are the existing `pairings.approve` (the exact claimed key) and `pairings.deny`, called through the linked-devices gateway, so their refusals are this page's sentences (`noticeText`). The dialog's deadline is the injected clock: past `expiresAtMs` it says the request expired and offers no Allow. Allow closes once activation finishes and the list reads again; an activation stop says the same retry or pair-again sentence as a code pairing.
- **This tab** shows the same phone as a Review row in Waiting for approval, which opens the same dialog (`devices/ui/allow-phone-dialog.tsx`); a code-paired device keeps its inline Approve.
- **The short fingerprint** (`shortFingerprint`, beside `deviceKeyFingerprint`) is the first 16 hex characters of the device key fingerprint in four groups, the string the phone shows.
- **The end.** A request goes when the owner answers it, when it lapses, or when the computer's Nessa Cloud sign-in ends ([how](../../gateway/introduced-phone-sign-out.md)).
- **Notices.** A request not seen before is announced once. One the person dismissed stays dismissed when the window is covered in between, because the notices stay mounted under the cover (`devices/ui/phone-request-notices.tsx`). The desktop app's host notices carry only waiting reviews, so until the host gains a notice kind that opens Devices, only a browser preview with notifications shows one.

The Nessa Cloud row says whether the Mac is on the account's device list, so a signed-in iPhone can find it: one line per directory state, nothing while it is pending.

## Revoke and recover uncertainty

Revoke asks for confirmation before dispatching. Its result is followed by a current read, including when acknowledgement was lost. The view distinguishes a confirmed revoke from an uncertain one rather than removing the row optimistically.

Revocation takes effect at later server admission/read boundaries; the UI acknowledgement is not proof that all previously admitted work or sockets have physically ended. Sharing grants have a separate lifecycle and are inspected through the conversation's Share dialog.

## Evidence and browse

The [L1–L33 ordering table](../../../../design/auth/device-pairing.md#desktop-linked-devices) maps the reducer, adapter and UI regressions. [Reducer tests](../../../../../src/desktop/settings/model/linked-devices.test.ts) cover sequence refusal, unavailable controls and uncertain outcomes. [Cancellation ordering tests](../../../../../src/desktop/settings/model/linked-devices-cancel.test.ts) cover quiet-poll supersession, late replies, protected recovery reads and stale captured invitation identities. [UI tests](../../../../../src/desktop/settings/ui/linked-devices-tab.test.tsx) check displayed fingerprint, revoke confirmation, the modal's close and reopen, focus return, and the orb leaving at the injected clock's deadline. This source review does not rerun native OPAQUE/TLS enrollment or establish physical receiver cleanup.

```mermaid
flowchart LR
    Sharing[Share a conversation with a linked device]
    Authority[Identity and access authority]
```

## Bounded rule model

Two displayed keys cover fingerprint-gated approval of the captured key. A linking restart settles only after the old connection dropped. Invitation expiry, modal secret retention, cancel-before-refresh, activation retry and credential revocation are separate gateway/UI contracts and not checked by this abstraction. Quiet-poll supersession, cancellation sequence fencing, captured Cancel invitation identities and keyed DOM controls are also outside the model. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: the complete page was reconciled with the reducer, UI,
adapter, metadata classifier, Settings layer and regression declarations at
`a2c1a915e58ca5c2514e4ba2fefc72b097731cd6`. These desktop sources are unchanged since
`ea66af43`; the integration retains main's named-computer placement beside the
gateway-pairing stress entry. Quiet-poll cancellation, captured targets and keyed
DOM controls keep their existing owner and ordering. The subsequent attachment
and peer-gateway crate extractions change composition imports, not these
desktop ordering owners.

The diagram bodies are unchanged. The earlier six-diagram Chromium rendering
receipt keeps its source cut. This source review does not refresh the historical
model source mapping, model files or checker receipt and makes no new execution
claim. A model result establishes bounded design safety only.

The gateway [pairing owner](../../gateway/device-pairing.md) separately models approval versus activation with current receiver proof. The desktop key-display/restart model does not certify activation or credential cleanup.

The November 13 source review includes main `826ea15fb` and the device-pairing
crate extraction. The Human adapter, immutable selection, cancellation and late
completion boundaries were traced at this checkpoint; the native protocol,
credential classes and share-grant authority remain separate. Main's composer
and voice changes are retained. This checkpoint does not certify their UI,
refresh a model receipt, or claim a new browser/native execution.
