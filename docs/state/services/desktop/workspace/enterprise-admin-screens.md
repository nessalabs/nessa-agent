---
id: desktop-workspace-enterprise-admin-screens
title: Join an enterprise and run its people in Settings
kind: statechart
status: implemented
sourceRevision: "67212cc1be94b4e9f7de421973aa5714a5e91e77"
parent: desktop-workspace
summary: Settings joins an enterprise from an invite token (review its
  fingerprint, then join), and lets an enterprise admin invite an organization,
  withdraw invites and set the admins, confirming each change with a sign-in in
  the browser. One call is in flight at a
  time, an answer to an older call moves nothing, and a gateway without a method
  hides its screen.
sources:
  - design/features/enterprise/enterprise-membership.md
  - docs/design/enterprise-layer/contracts.md
  - src/desktop/settings/enterprise/model/admin-call.ts
  - src/desktop/settings/enterprise/model/admin-call.test.ts
  - src/desktop/settings/enterprise/model/join-flow.ts
  - src/desktop/settings/enterprise/model/join-flow.test.ts
  - src/desktop/settings/enterprise/model/enterprise-admin.ts
  - src/desktop/settings/enterprise/adapters/enterprise-admin.ts
  - src/desktop/settings/enterprise/adapters/enterprise-admin-gateway.ts
  - src/desktop/settings/enterprise/adapters/admin-sign-in.ts
  - src/desktop/settings/enterprise/ui/admin-sections.tsx
  - src/desktop/settings/enterprise/ui/admin-changes.tsx
  - src/desktop/settings/enterprise/ui/join-dialog.tsx
  - src/desktop/settings/ui/organization-tab.tsx
diagramLinks: {}
---

# Join an enterprise and run its people in Settings

Section 7 of `docs/design/enterprise-layer/contracts.md` names the product
methods: `enterprise.getInvite`, `enterprise.getWaitingInvite` and
`enterprise.join` for an organization admin, `enterprise.createInvite`, `enterprise.listInvites`, `enterprise.revokeInvite`,
`enterprise.setAdmins` and `enterprise.listPeople` for an enterprise admin,
and `enterprise.listAdmins` for every member. The window talks to them through
the `EnterpriseAdmin` port, whose types the desktop owns;
`enterpriseAdminGateway` answers it from the active gateway. A method the
gateway answers `method_not_found` hides its screen and shows no error.

Joining starts from the Organization page's header, because an organization
alone in its enterprise has no Enterprise page. Everything else is on the
Enterprise page, which appears once the joined enterprise's view arrives.

## One owner for each fact

| Fact | Owner | The window |
| --- | --- | --- |
| The invite's enterprise, organization, origin and fingerprint | the gateway (`enterprise.getInvite`, no network) | shows them; never derives the fingerprint |
| Whether an invite waits for this organization | the gateway (`enterprise.getWaitingInvite`) | Join shows while this is read; when one waits the header also has Start, which opens on the review. It is read again when the dialog closes |
| Whether a join happened | the gateway (`enterprise.join`) | closes the dialog and reads the status again |
| The invite token and its fingerprint after `enterprise.createInvite` | the gateway | shows both once, with Copy |
| Who the admins are, the invites, the people | the gateway's held view and authority | shows the answer; rereads after a change |
| Which call's answer counts | `adminCall` / `joinFlow` (numbered versions) | an answer for any other version is dropped |
| The revision a change builds on | the page that was read | the screen passes it with the change |
| The nonce, sign-in source and client id for a change | the gateway (`enterprise.prepareChange`) | the adapter compares the source with the one the gateway signs in with, and stops when they differ |
| The ID token | the adapter, for one call | sent with that change and kept nowhere |

## Join

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Token: open
    Closed --> Review: open with the invite that waits
    Token --> Inspecting: next (token not empty)
    Inspecting --> Review: inspected, same version
    Inspecting --> Token: failed, same version / refusal shown
    Review --> Joining: join
    Review --> Token: back
    Joining --> Closed: joined, same version
    Joining --> Review: failed, same version / refusal shown
    Inspecting --> Unavailable: method_not_found
    Joining --> Unavailable: method_not_found
    Token --> Closed: close
    Review --> Closed: close
```

An answer arriving after Close or Back, or carrying another version, changes
nothing. The join starts only from a Review of the token that was inspected. An
invite that waits was read with what it says, so it opens on its Review.

## An admin change

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: start
    Running --> Running: start / ignored
    Running --> Idle: answered, same version
    Running --> SigningIn: browser opened, same version
    SigningIn --> SigningIn: open again
    SigningIn --> Running: back from the browser, same version
    SigningIn --> Idle: cancelled, same version
    SigningIn --> Refused: failed, same version / reason shown
    Running --> Idle: given up before it was sent, same version
    Running --> Refused: failed, same version / reason shown
    Running --> Unavailable: method_not_found
    Refused --> Idle: dismiss
    Refused --> Running: start
```

`SigningIn` is `Running` with the browser open: the same call holds the slot.
`AdminChanges` holds the one slot for the page, so while any change runs every
section's buttons wait, and the section that asked shows its status.
What the adapter does inside one call, in a served enterprise:

```mermaid
sequenceDiagram
    participant W as Window
    participant G as Gateway
    participant B as Browser and sign-in source
    participant A as Enterprise authority
    W->>G: enterprise.prepareChange (method, params)
    G-->>W: revision, nonce, issuer, client id
    alt the revision is not the one shown
        W->>W: refused as moved, page read again, no sign-in
    else
        W->>B: sign in with that nonce (code and PKCE)
        B-->>W: ID token carrying the nonce
        W->>G: the change, the revision, the ID token
        G->>A: relay the change
        A-->>G: committed, or refused (another person, another change, moved)
        G-->>W: answer
    end
```

In an enterprise of one the nonce is null and the change goes straight to the
gateway. Cancel, or closing the screen or dialog that asked, gives the change up
at any step before it is sent: no browser opens after that, nothing is sent, and
a sign-in finished later is dropped.

## Verification

`[ENTORG-032|property|one-call-at-a-time]` and `[ENTORG-029|property|join-review-before-join]`
walk every order of events up to four to five steps against these charts; each fails
when a stale answer is applied or a start replaces a call in flight.
`[ENTORG-033|property|cancelled-sign-in-is-not-a-refusal]` does the same with the
sign-in events. `enterprise-admin-gateway.test.ts` and `admin-sign-in.test.ts`
cover the sequence above, and the eval story `enterprise-admin-window.ts` runs it
in a real window against a real authority.
`admin-sections.test.tsx` covers each screen with a fake port, including a
gateway without the methods and a refused change.
