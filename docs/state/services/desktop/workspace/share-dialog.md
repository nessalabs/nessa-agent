---
id: desktop-workspace-share-dialog
title: Share work with a person or a team
kind: statechart
status: implemented
parent: desktop-workspace
summary: A project's Access page and the Share dialog read the shares on a piece
  of work (shares.list) and send each change naming the revision read; the
  gateway alone decides and a refusal reads again. What the person it is shared
  with sees is desktop-workspace-shared-with-you.
sources:
  - docs/state/tla/services/desktop/workspace/ShareDialog.tla
  - crates/nessa-gateway-people/src/sharing/changing.rs
  - crates/nessa-gateway-people/src/sharing/reading.rs
  - src/desktop/teams/model/team-reads.ts
  - src/desktop/shares/model/shares.ts
  - src/desktop/shares/adapters/shares-gateway.ts
  - src/desktop/shares/ui/shared-with-section.tsx
  - src/desktop/shares/ui/share-dialog.tsx
  - src/desktop/shares/ui/share-row.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ShareDialog.tla
  config: tla/services/desktop/workspace/ShareDialog.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T04:03:10.523Z
  config: tla/services/desktop/workspace/ShareDialog.cfg
  modelDigest: 13f6da3aedd3569d6415dbbeba1e8b72062f95c1ae96eb198d8b879be987499c
  states: 414
  held:
    - TypeOK
    - SavedFromShown
    - ShownIsNewest
    - ShownNeverAhead
  broke: []
  unchecked: []
---
# Share work with a person or a team

Sharing shows in Advanced mode only.

- **Project settings › Access** lists who the project is shared with
  (`shares.list`): each row is a person or a team with its access and end
  ("Can use · until Wed 10 Dec", or "Ended Mon 1 Dec" by the gateway's clock).
  A row's menu changes the access, the end date, or removes it. **Share…**
  opens the Share dialog.
- **The Share dialog** picks people and teams from `shares.getCandidates` (the
  organization's people and live teams, then those of the other organizations
  of its enterprise that it may share with, each named "In *organization*"), an access
  (Can read by default) and an optional end date, and sends one
  `shares.set` for each. Opened from a chat's or an issue's ⋯ menu, it
  lists the shares already on it, each with its own access menu.
- **Shared with you** is a sidebar row that shows only when something is
  shared with the person (`shares.listReceived`). It lists each piece of work with
  its owner, access and state, and opens it: a chat or a project's lead chat
  shows its transcript with **Read only**, a **Comment…** field whose notes
  the agent never acts on, or the full composer for Can use.

## One owner for each fact

| Fact | Owner | The window |
| --- | --- | --- |
| Who a piece of work is shared with, at what access, until when | the share store, through `shares.list` | shows the newest answer, never edits it locally |
| Whether a share change is allowed and lands | Cedar `shares.set` / `share.manage` and the store's revision | sends the revision it read, shows `revision_moved` and reads again |
| Whether a share has ended | the gateway's clock (`serverNowMs` beside the shares) | compares `endsAtMs` with that clock only |
| Who may be shared with | the organization's registry, and for other organizations the enterprise view it holds, under the policy that decides the share (`shares.getCandidates`) | lists what it answers |
| What the person it is shared with may do now | Cedar, at each read, comment and send | offers what the newest `shares.listReceived` says, shows the refusal |

## The owner's list and dialog

```mermaid
stateDiagram-v2
    [*] --> Reading: open Access, the dialog, or after any change
    Reading --> Shown: answer with seq n, newer than the one shown
    Reading --> Reading: answer older than the one shown / dropped
    Reading --> Unread: failed, nothing shown yet / Try again reads
    Shown --> Sending: change access, end date or remove, naming the revision read
    Sending --> Reading: saved
    Sending --> Refused: refused with a code
    Refused --> Reading: revision_moved / read again
    Refused --> Shown: any other code / its reason shown
```

## Model

`ShareDialog.tla` checks the owner's side while someone else in the owning
team changes the same share and its end time passes at any moment, with
answers arriving in any order:

- `SavedFromShown`: a change lands only from the revision the person was shown.
- `ShownIsNewest` and `ShownNeverAhead`: the window never replaces a newer
  answer with an older one, and shows only what was true.

The negative controls in `scripts/state-docs/probes/share-dialog.mjs` remove
each guard and each breaks its rule. The window holds every read through
`teams/model/team-reads.ts`, whose test drives answers in every order, and
names the revision it read on each change (`shares/adapters/shares-gateway.ts`). The person
it is shared with is modelled on
[Shared with you](shared-with-you.md).
