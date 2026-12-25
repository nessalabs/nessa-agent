---
id: desktop-workspace-enterprise-admin-screens
title: Join an enterprise and run its people in Settings
kind: statechart
status: implemented
parent: desktop-workspace
summary: Settings › Enterprise joins an enterprise from an invite token (review
  its fingerprint, then join), and lets an enterprise admin invite an
  organization, withdraw invites and set the admins. One call is in flight at a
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
  - src/desktop/settings/enterprise/ui/admin-sections.tsx
  - src/desktop/settings/enterprise/ui/join-dialog.tsx
diagramLinks: {}
---

# Join an enterprise and run its people in Settings

Section 7 of `docs/design/enterprise-layer/contracts.md` names the product
methods: `enterprise.getInvite` and `enterprise.join` for an organization
admin, `enterprise.createInvite`, `enterprise.listInvites`, `enterprise.revokeInvite`,
`enterprise.admins`, `enterprise.setAdmins` and `enterprise.listPeople` for an
enterprise admin. The window talks to them through the `EnterpriseAdmin` port,
whose types the desktop owns; the gateway adapter for each method arrives with
that method's backend (ENT-2d, ENT-3). Until then no adapter is provided and
the screens are absent. A method the gateway answers `method_not_found` hides
its screen and shows no error.

## One owner for each fact

| Fact | Owner | The window |
| --- | --- | --- |
| The invite's enterprise, organization, origin and fingerprint | the gateway (`enterprise.getInvite`, no network) | shows them; never derives the fingerprint |
| Whether a join happened | the gateway (`enterprise.join`) | closes the dialog and reads the status again |
| The invite token and its fingerprint after `enterprise.createInvite` | the gateway | shows both once, with Copy |
| Who the admins are, the invites, the people | the gateway's held view and authority | shows the answer; rereads after a change |
| Which call's answer counts | `adminCall` / `joinFlow` (numbered versions) | an answer for any other version is dropped |
| The revision, the sign-in token | the adapter | the port takes only the change |

## Join

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Token: open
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
nothing. The join starts only from a Review of the token that was inspected.

## An admin change

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: start
    Running --> Running: start / ignored
    Running --> Idle: answered, same version
    Running --> Refused: failed, same version / reason shown
    Running --> Unavailable: method_not_found
    Refused --> Idle: dismiss
    Refused --> Running: start
```

## Verification

`[ENTORG-032|property|one-call-at-a-time]` and `[ENTORG-029|property|join-review-before-join]`
walk every order of events up to four to five steps against these charts; each fails
when a stale answer is applied or a start replaces a call in flight.
`admin-sections.test.tsx` covers each screen with a fake port, including a
gateway without the methods and a refused change.
