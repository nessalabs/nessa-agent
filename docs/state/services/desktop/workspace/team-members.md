---
id: desktop-workspace-team-members
title: Add people to a team, and remove them
kind: statechart
status: implemented
sourceRevision: "8fdac35e690cf63bc83772c8fbde3631352d3a63"
parent: desktop-workspace
summary: A team's page in Settings › Groups adds the people picked in Add people…
  one groups.addMember at a time, each naming the revision the last answer left,
  and stops at the first refusal. Remove sends one groups.removeMember. A person
  already in, or already out, counts as done. After every change, saved or
  refused, the page reads its people again. The root group holds everyone, so the
  gateway refuses membership changes there, and it has no team page.
sources:
  - docs/state/tla/services/desktop/workspace/TeamMembers.tla
  - crates/nessa-auth/src/domain/group.rs
  - crates/nessa-auth-adapters/src/local/registry/groups.rs
  - src/desktop/teams/model/team-page.ts
  - src/desktop/teams/ui/team-page.tsx
  - src/desktop/teams/ui/add-people-dialog.tsx
  - src/desktop/settings/adapters/teams-gateway.ts
  - src/desktop/settings/ui/teams-tab.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TeamMembers.tla
  config: tla/services/desktop/workspace/TeamMembers.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T04:40:29.350Z
  config: tla/services/desktop/workspace/TeamMembers.cfg
  modelDigest: d0bef85ccb04dc2549887b211d29b9dcddb334edaecd48709e5a2a1f3a4ba284
  states: 1174
  held:
    - TypeOK
    - SavedFromCurrent
    - StopsWhenRefused
    - QuietChangesLand
    - ShowsOwnChange
  broke: []
  unchecked: []
---
# Add people to a team, and remove them

A team's page lists its people. **Add people…** opens a sheet of the
organization's people who are not in the team (the root group's people, which
are everyone, less the ones shown), where several can be picked. **Remove**
on a row takes that person out. The root group has no such page: everyone in the
organization is in it, People lists them, and the gateway refuses
`group_root_fixed` for a membership change there.

## One owner for each fact

| Fact | Owner | The page |
| --- | --- | --- |
| Who is in a team | the group registry (`groups.listMembers`). A team holds people: a change naming a person's window means the person, and the window reaches what its person reaches | reads it again after every change |
| Which row is you | the gateway, among who reaches the team (`owners.listPeople`) | names that row You |
| Who is in the organization | the registry: the root group lists every person | shows the root group's people less the team's |
| The revision a change names | the newest the page learned: the list it read, or its own last change's answer | keeps the larger of the two |
| Whether a change is saved | the gateway (`groups.addMember`, `groups.removeMember`) | shows the refusal's reason |

## The page

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Adding: Add people…
    Adding --> Adding: pick or unpick people
    Adding --> Idle: Cancel
    Adding --> Sending: Add, with at least one picked
    Idle --> Sending: Remove on a row
    Sending --> Idle: saved / read the people and teams again
    Sending --> Idle: refused / its reason shown, read again
```

## Adding several people

```mermaid
sequenceDiagram
    participant W as Team page
    participant G as Gateway
    W->>G: groups.addMember(revision n, first person)
    G-->>W: saved at n+1
    W->>G: groups.addMember(revision n+1, second person)
    alt already in the team
        G-->>W: group_member_exists, counted as added
    else another admin changed the team
        G-->>W: revision_moved, nothing more is sent
    end
    W->>G: groups.list, groups.listMembers again
```

A batch is never replayed after a refusal: the page reads again and the
person decides. The adds already saved stay saved.

## Model

`TeamMembers.tla` lets another admin add or remove people at any time and
answers arrive late:

- `SavedFromCurrent`: no change is saved from a revision other than the one
  the registry holds.
- `StopsWhenRefused`: a refused batch sends nothing more.
- `QuietChangesLand`: started from the newest revision with nobody else
  changing the team, no change is refused, because each add names the
  revision the last one left and an older read never lowers it.
- `ShowsOwnChange`: once the page is done changing and reading, what it
  shows is at least as new as its own last change.

The negative controls in `scripts/state-docs/probes/team-members.mjs` keep the
read revision for every add, keep sending after a refusal, skip the read after
an add, let the gateway save from any revision, and let an older answer lower
the revision learned; each breaks its rule.
