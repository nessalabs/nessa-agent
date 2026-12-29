---
id: desktop-gateway-pairing
title: Pair a gateway with explicit Human sign-in
kind: flow
status: implemented
sourceRevision: "74771086bd3dd0bee2e0bc437796141e238e2a24"
parent: desktop-workspace
summary: Choose before creating a code, authenticate the Human separately, and recover canonical invitations after uncertain replies.
sources:
  - src/desktop/devices/ui/add-gateway.tsx
  - src/desktop/devices/ui/add-gateway-cards.tsx
  - src/desktop/devices/ui/add-gateway.test.tsx
  - src/desktop/devices/ui/gateway-invitation.ts
  - src/desktop/devices/ui/gateway-invitation.test.ts
  - src/desktop/devices/ui/devices-view.tsx
  - src/desktop/devices/adapters/gateway-pairing.ts
  - src/desktop/devices/adapters/gateway-pairing.test.ts
  - src/desktop/devices/model/gateway-pairing.ts
  - src/desktop/devices/model/gateway-pairing.test.ts
  - src/desktop/dependencies.ts
  - packages/nessa-client/src/entrances/connected-client.ts
  - verification/eval/desktop/stories/gateway-pairing-invitation.ts
diagramLinks: {}
---
# Pair a gateway with explicit Human sign-in

Settings → Devices → Add device → Gateway invites a gateway that reads separately shared
conversations. The person chooses whether both gateways belong to them before
creating the invitation. Phone pairing keeps its existing consent class.

A true choice asks for the Human owner's token on this page. The normal panel
connection keeps its Integration identity. A separate session opens at the
panel's current endpoint, checks the gateway and organization, and exposes only
pairing methods to the view. The credential registry decides whether the owner
is Human. An administrator role or a caller label cannot supply that fact.

```mermaid
stateDiagram-v2
    [*] --> Choosing
    Choosing --> SigningIn: Continue, both mine [explicit token]
    Choosing --> PairingPage: Continue, not marked
    SigningIn --> PairingPage: Same gateway, organization and audience
    SigningIn --> Choosing: Refused or closed
    state "Pairing page" as PairingPage {
        [*] --> Reading
        Reading --> Ready: Pending invitations answered
        Reading --> Unconfirmed: Read unavailable
        Ready --> Creating: Explicit create
        Creating --> Invitation: Canonical invitation and one-use code
        Creating --> Unconfirmed: Answer lost or refused
        Unconfirmed --> Reading: Try again
        Ready --> Invitation: Resume and read fresh nonterminal status
        Ready --> Removing: Resume fresh unfinished terminal
        Invitation --> Invitation: Read or retryable approval
        Invitation --> CannotComplete: Permanent approval outcome
    }
    PairingPage --> Choosing: Back, Change, Pair another, pagehide or UI deadline
    Ready --> Receipt: Resume fresh complete terminal
    Invitation --> Receipt: Approval completes or terminal observed
    CannotComplete --> Receipt: Explicit cancel answered
    Removing --> Receipt: Explicit Finish removal answered
    Receipt --> [*]
```

Continue is the only action before sign-in. The gateway lists pending invitations
to the identity that created them, so the same choice that made an invitation
finds it again under Unfinished. The gateway keeps one open code across all
identities, so a refused create for an occupied slot reads the list again and points at the
listed invitation, or at the other choice when none is listed. Resuming never asks for or changes its saved
choice. When the gateway reports no pairing listener, the page says linking is
off and opens Settings.

The chart follows the page’s operation, not the registry phase machine. An
uncertain read does not change the canonical phase.

A terminal observation discards the old code and activation notice, retires the
old scope and stops polling. Cleanup pending remains an honest unfinished
receipt. A fresh explicit resume reads status again and retains its new scope
only for unfinished removal through Finish removal. Ending the UI scope does
not claim the native cleanup committed.

Status, one-use code, exact approval outcome and the keyed fingerprint are one
immutable selected-invitation value. Create and explicit resume replace it; reads
carry details only for the same invitation, and fingerprints match both the
invitation and claimed key. Change, Pair another, pagehide and the UI deadline clear the whole
value, preventing a later invitation from inheriting an old permanent outcome.
This is UI presentation data, not a second registry or admission lifecycle.

Entry, new selection, permanent stop and receipt changes hand focus to the page
region; a ready new invitation focuses Create, unless unfinished invitations are listed. Repeated status reads preserve
the selected control. During a read, selected invitation commands remain focused
and expose their unavailable state through `aria-disabled`; their handlers and
the operation guard prevent another command from starting. Approval without a
fingerprint remains natively disabled. Uncertain answers direct the always-visible Back action
to reopen Gateway and resume canonical invitations.

The invitation label uses the server's saved choice, including false. Absence
is unknown. A recovered invitation has no code. Cancel and create another to
change the choice or obtain a new code; recovery does not relabel the old one.
Only one operation runs at a time. Polling reads cannot replace a later command
answer, and a closed generation ignores late responses. A lost create answer
requires a successful pending read before another create is offered.

Approval can return Active while attribution remains owed. A retryable outcome
then offers Retry activation and says attribution is unconfirmed. A permanent
outcome removes retry and directs cancellation/new pairing. The exact stop is
retained across same-invitation polls. A fresh resume has canonical status,
which does not carry the earlier session’s stop; explicit approval obtains a
current result from the existing authority. The
[gateway authority](../../gateway/same-person.md) commits the credential and
receiver before the link and audit, and retry keeps those identities. Neither
Active nor the saved choice is presented as a share or a committed person link.
The existing Linked devices credential revoke removes attribution.

The page clears its token input on submission and retains no application storage
or URL credential. Its separate client disables reconnect. Completion, observed
terminal status,
Change, navigation, pagehide and the scheduled ten-minute UI timer
close that client. The timer depends on the browser event loop and does not
expire credentials or impose a server session TTL. Aborting connection or
identity reads promptly detaches this scope from shared panel work; late owned
connection completion closes before exposing commands. JavaScript
string zeroization is not promised. An unfinished invitation stays with the
registry and requires fresh explicit sign-in after reopening.

Source review checkpoint: `74771086bd3dd0bee2e0bc437796141e238e2a24`. This page reconciles
the new Devices entry, immutable display selection, scoped adapter, composition,
SDK endpoint and focused regressions. Current main's ambient elapsed clock is
separate from this flow's injected `after` timer; the integration adds no pairing
state or authority. The upstream Place decision changes no pairing, principal,
grant, admission or wire contract. Its internal `Creation::Person` means ordinary
client creation, not Human credential proof. Mandatory harness corrections preserve the
catalogue and read-only inventory contracts. The source checkpoint is a review record,
not an execution receipt. Native lifecycle, unrelated desktop pages and
the historical OwnerPhone model-check receipt keep their own earlier checkpoints. Browser and mutation
receipts are in [completion evidence](../../../../reviews/893-desktop-completion.md).
The source checkpoint includes reconciliation with main `6f4a46ec0`. The desktop
implementation and its selected-command focus correction are unchanged since
`ea66af43`; the merged stress plan retains both named-computer placement and
gateway pairing. Main's grouped product routes still dispatch to the existing
pairing authority. The attachment and peer-gateway crate extractions retain
that authority and its registry provenance; their composition imports add no
identity, grant or admission lifecycle.

The diagram bodies are unchanged. The earlier six-diagram Chromium rendering
receipt keeps its original source cut; this review makes no new rendering or
execution claim. The chart has no formal model. It does not refresh the separate
OwnerPhone model or claim to verify native host IPC, WKWebView, or deployed gateways.

The November 13 source review includes main `826ea15fb` and the device-pairing
crate extraction. The Human adapter, immutable selection, cancellation and late
completion boundaries were traced at this checkpoint; the native protocol,
credential classes and share-grant authority remain separate. Main's composer
and voice changes are retained. This checkpoint does not certify their UI,
refresh a model receipt, or claim a new browser/native execution.
