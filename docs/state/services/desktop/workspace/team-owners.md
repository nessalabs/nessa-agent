---
id: desktop-workspace-team-owners
title: Give a project to a team, and manage teams
kind: statechart
status: implemented
sourceRevision: "8fdac35e690cf63bc83772c8fbde3631352d3a63"
parent: desktop-workspace
summary: Settings › Groups and Details, the New project owner question and a project's Access
  read what the gateway answers (groups.list, owners.list, owners.listPeople) and
  send changes naming what they read. The gateway alone decides who may own what
  and which team change is saved; the window shows its refusal and reads again.
  An answer to an older read is dropped by its sequence number, and a read
  started for another page is never shown for this one.
sources:
  - docs/state/tla/services/desktop/workspace/TeamOwners.tla
  - crates/nessa-gateway-people/src/owners.rs
  - crates/nessa-auth-adapters/src/local/registry/groups.rs
  - src/desktop/teams/model/team-reads.ts
  - src/desktop/teams/ui/use-team-read.ts
  - src/desktop/teams/ui/move-owner-dialog.tsx
  - src/desktop/settings/adapters/teams-gateway.ts
  - src/desktop/settings/ui/teams-tab.tsx
  - src/desktop/settings/ui/organization-tab.tsx
  - src/desktop/teams/ui/project-access.tsx
  - src/desktop/workspace/ui/channel-creation/new-channel.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TeamOwners.tla
  config: tla/services/desktop/workspace/TeamOwners.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T00:51:54.368Z
  config: tla/services/desktop/workspace/TeamOwners.cfg
  modelDigest: 9740623ec0c6e3b90ece51d36c33d0802ebea4bc8f6ce691fee0325c9653099d
  states: 1204
  held:
    - TypeOK
    - OwnedByLive
    - GivenOnlyWhenReached
    - SavedFromCurrent
    - ShownIsNewest
    - ShownNeverAhead
    - ShownIsOwnKey
  broke: []
  unchecked: []
---
# Give a project to a team, and manage teams

The window calls the teams inside an organization **groups**, and the
organization itself a **team**; this page uses the code's words. Four places
use them once the active workspace is an organization:

- **Settings › Groups** lists the organization's teams (`groups.list`, admins
  only) and opens one team's page: its people (`groups.listMembers`), the teams
  inside it, and the projects it owns. Its ⋯ menu renames it, moves it into
  another team or to the top level, or deletes it. The root group is not a team,
  so the list leaves it out.
- **Settings › Details** shows what the root group holds for everyone: the
  model keys, the profiles and the projects it owns.
- **New project** asks "Who should own it?" after the name, when the person
  reaches at least one team. The answers are `owners.list`: you, then each
  team you reach, deepest first.
- **Project settings › Access** shows the owner; pressing the name moves
  the project to another owner (`owners.set`), and who can use it
  (`owners.listPeople`).

## One owner for each fact

| Fact | Owner | The window |
| --- | --- | --- |
| Which teams exist, their names and places | the group registry | shows `groups.list` at its revision |
| Who is in a team, Everyone included | the group registry: the root lists every person in the organization, the same people who reach it | shows `groups.listMembers`, never counts it itself |
| Who is an admin | the membership's role in the auth registry | shows the `role` of `groups.listMembers`, never works it out |
| Who the person may give work to | the registry's closure, the same read the access policy makes | shows `owners.list`, never filters it |
| Who may see who reaches an owner | Cedar's `owner.list`, the rule that lets them list that owner's work | shows `owners.listPeople`, or its refusal |
| Whether a give, delete or move is allowed | the gateway (`projects.create`, `owners.set`, `groups.*`) | shows the refusal's reason |
| Who owns a project | the channel store (`Channel.owner`) | reads it again after a move |

The window never works out whether a team may be deleted, moved or given
work. It sends the change and shows what the gateway answers.

## A read and what it shows

```mermaid
stateDiagram-v2
    [*] --> Reading: open the page, or after any change
    Reading --> Shown: answer with seq n, newer than the one shown
    Reading --> Unread: failed, nothing shown yet / says so, Try again reads
    Reading --> Reading: answer older than the one shown, or asked for another page / dropped
    Shown --> Sending: rename, move, delete or give, naming the revision read
    Sending --> Reading: saved
    Sending --> Refused: refused with a code
    Refused --> Reading: revision_moved / read again
    Refused --> Shown: any other code / its reason shown
```

## Giving work to a team

```mermaid
sequenceDiagram
    participant W as Window
    participant G as Gateway
    participant R as Registry
    W->>G: owners.list
    G->>R: closure of the caller
    R-->>G: groups reached, with who reaches each
    G-->>W: you, then each team, deepest first
    W->>G: owners.set to a team
    G->>R: hold admission, read the closure again
    alt the person reaches both owners now
        G-->>W: moved
        W->>G: projects.list, owners.list again
    else they no longer do
        G-->>W: forbidden, nothing moved
    end
```

## Model

`TeamOwners.tla` checks the rules above with another admin changing the
person's membership and deleting the team at any time, and answers arriving
in any order:

- `OwnedByLive`: work is never owned by a deleted team.
- `GivenOnlyWhenReached`: a give lands only when the person reaches the new
  owner at that moment, whatever the window showed.
- `SavedFromCurrent`: a team change is saved only from the revision it names.
- `ShownIsNewest`: the window never replaces a newer answer with an older one.
- `ShownNeverAhead`: what the window shows was true at some revision.
- `ShownIsOwnKey`: when the window turns to another page (another team's
  people), nothing read for the page before is shown for it, even an answer
  that arrives later.

The negative controls in `scripts/state-docs/probes/team-owners.mjs` remove
each guard (the gateway checking only the owner the work leaves, delete
without the owns check, a save from any revision, an answer shown whatever its
sequence, an answer shown whatever page it was asked for) and each breaks its
rule.

A page never shows a read it has not had as an empty answer. Team pages and
Access take a read as `Shown` (reading, failed with a retry, or read), never
as a bare list, so the compiler refuses a page that passes an unread list as
empty: until the people arrive there is no count, and a failed read says so
with Try again. A refused change, a new team included, shows the gateway's
reason where it was asked.
New project asks who should own it even when the owners arrive after every
other step was answered.

A move from the Access page or from a blocked team delete goes through one
dialog that owns the send: it closes only when the move lands, and a refusal
stays in it with the gateway's reason.
