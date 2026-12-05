---
id: desktop-workspace-team-chat-profile
title: Send in a team chat on a profile
kind: statechart
status: implemented
parent: desktop-workspace
summary: A team chat runs only on a profile its team may use. The composer shows
  the profile the next message goes with (the person's pick, else the one the
  chat is bound to, else the team's only usable profile) and binds it with
  conversation.setProfile right before every send. With nothing to show, Send
  opens the profile picker and keeps the draft; a pick finishes the send. A
  refused bind or turn reopens the picker with the draft kept.
sources:
  - docs/state/tla/services/desktop/workspace/TeamChatProfile.tla
  - crates/nessa-conversation/src/application/service/team_registry.rs
  - crates/nessa-conversation/src/application/service/team_profiles.rs
  - src/desktop/workspace/model/team-chat-profile.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
  - src/desktop/workspace/adapters/store/profile-commands.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/workspace/ui/panes/composer-profile.ts
  - src/desktop/teams/model/team-profiles.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TeamChatProfile.tla
  config: tla/services/desktop/workspace/TeamChatProfile.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T08:08:17.708Z
  config: tla/services/desktop/workspace/TeamChatProfile.cfg
  modelDigest: 93876c504f025f316ecdd3807d39c405d98ad34491e13968b16e007bebef79fe
  states: 652
  held:
    - TypeOK
    - SendsWithProfile
    - DraftKept
    - RefusalAsks
    - DefaultOnlyWhenOne
    - QuietSendLands
    - RunsOnShown
    - PickClears
  broke: []
  unchecked: []
---
# Send in a team chat on a profile

A chat in a project a team owns is a team chat. The gateway refuses its turns
with `profile_required` until `conversation.setProfile` binds it to a profile
its team may use (owned by that team or by the organization), and with
`profile_not_usable` once the bound one stops being usable
([gateway-team-profile](../../gateway/team-profile.md)). The composer of a
team chat shows a profile in the place of the model.

## One owner for each fact

| Fact | Owner | The composer |
| --- | --- | --- |
| Which profiles the chat may be bound to, and which it is bound to | the gateway: `profile.list` with `conversationId` answers both from one read, by the rule `conversation.setProfile` applies | reads it when the chat is shown and after every refusal |
| Whether a turn may start | the gateway, at turn start | shows the refusal by opening the picker |
| The profile the next message goes with | the person's pick, held in the window until a read shows the chat bound to it | shows it |
| The team's default | none is stored: the only usable profile, when there is exactly one | preselects it |
| A team's profiles themselves | the gateway's profile registry, changed at the revision Settings › Teams last read (`profile.save`, `profile.remove`) | Settings › Teams lists the team's own on its page; a refused change keeps the sheet open with the gateway's reason and reads again |

## The composer

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Idle: pick a profile
    Idle --> Picking: Send, no profile to show
    Idle --> Binding: Send / setProfile(shown)
    Picking --> Binding: pick / setProfile(picked)
    Picking --> Idle: dismiss, draft kept
    Binding --> Submitting: bound
    Binding --> Picking: refused / read again, draft kept
    Submitting --> Idle: taken
    Submitting --> Picking: profile_required or profile_not_usable / read again, draft kept
```

The bind runs before every send, not only when the read shows another
profile. `setProfile` answers `applied: false` when nothing changes, so it
costs one request. Skipping it whenever the last read showed the profile
already bound lets a late read send a turn on a profile the composer no
longer shows: the model found this (pick p2 and send, pick back the p1 a
stale read still shows, send again: the turn runs on p2).

## Model

`TeamChatProfile.tla` lets another team member bind the chat at any time, lets
a profile stop being usable, and delivers reads late:

- `SendsWithProfile`: nothing is bound or sent without a profile chosen.
- `DraftKept`: the draft stays until a turn is taken.
- `RefusalAsks`: a refused bind or turn leaves the picker open.
- `DefaultOnlyWhenOne`: a profile is preselected only when it is the chat's
  one usable profile.
- `QuietSendLands`: with nobody else changing anything, no send is refused.
- `RunsOnShown`: with nobody else binding, a turn runs on the profile the
  composer showed.
- `PickClears`: a pick is dropped once a read shows the chat bound to it.

## Negative controls

`scripts/state-docs/probes/team-chat-profile.mjs`:

| Probe | Expected to break |
| --- | --- |
| A refused send leaves the composer quiet instead of asking | `RefusalAsks` |
| A refused turn drops the draft | `DraftKept` |
| The composer preselects one of several usable profiles | `DefaultOnlyWhenOne` |
| Send skips the bind when the last read shows the profile bound | `RunsOnShown` |
| Send submits without binding | `QuietSendLands` |
| Send with no profile to show submits anyway | `SendsWithProfile`, `QuietSendLands` |
