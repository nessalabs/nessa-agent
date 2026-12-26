---
id: desktop-workspace-team-chat-profile
title: Send in a team chat on a profile
kind: statechart
status: implemented
sourceRevision: "d50940454e47c6333ee0946f18a7b71dbcc8c8fb"
parent: desktop-workspace
summary: A team chat runs only on a profile its team may use. The composer shows
  the profile the next message goes with (the person's pick, else the one the
  chat is bound to, else the team's only usable profile when the chat is bound
  to none). Send binds it with sessions.setProfile first only when the
  person picked it or the last read showed the chat unbound. The gateway
  applies an implicit default only while the chat is still unbound. If a
  teammate bound it first, the window refreshes the binding and the gateway checks the expected selection. With profiles read and nothing to show, Send opens the profile
  picker and keeps the draft; a pick finishes the send. A started chat whose
  read failed or has not answered sends as it is and the gateway decides; a new
  chat never starts without a profile to start on. A refused bind or turn reopens the picker with the
  draft kept. The profile owns a new team chat's agent, model and access.
sources:
  - docs/state/tla/services/desktop/workspace/TeamChatProfile.tla
  - crates/nessa-conversation/src/application/service/sharing/team_registry.rs
  - crates/nessa-conversation/src/application/service/sharing/team_profiles.rs
  - src/desktop/workspace/model/team-chat-profile.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
  - src/desktop/workspace/adapters/store/profile-commands.ts
  - src/desktop/workspace/adapters/store/profile-commands.test.ts
  - src/desktop/workspace/ui/transcript/unsent-row.tsx
  - verification/eval/desktop/stories/model-selection-rows.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/workspace/ui/panes/composer-profile.ts
  - src/desktop/teams/model/team-profiles.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TeamChatProfile.tla
  config: tla/services/desktop/workspace/TeamChatProfile.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T10:32:18.452Z
  config: tla/services/desktop/workspace/TeamChatProfile.cfg
  modelDigest: 5fd5e3286223ba00af0eb1e6c613eca3fa45194aa3e9fba1e38576dec50c2cca
  states: 993
  held:
    - TypeOK
    - SendsWithProfile
    - DraftKept
    - RefusalAsks
    - DefaultOnlyWhenOne
    - QuietSendLands
    - RunsOnShown
    - PickBinds
    - NoSilentRevert
  broke: []
  unchecked: []
---
# Send in a team chat on a profile

A chat in a project a team owns is a team chat. The gateway refuses its turns
with `profile_required` until `sessions.setProfile` binds it to a profile
its team may use (owned by that team or by the organization), and with
`profile_not_usable` once the bound one stops being usable
([gateway-team-profile](../../gateway/team-profile.md)). The composer of a
team chat shows a profile in the place of the model.

## One owner for each fact

| Fact | Owner | The composer |
| --- | --- | --- |
| Which profiles the chat may be bound to, and which it is bound to | the gateway: `agentProfiles.list` with `sessionId` answers both from one read, by the rule `sessions.setProfile` applies | reads it when the chat is shown, after a profile refusal and on Retry after a selection change |
| Whether a turn may start | the gateway, at turn start | shows the refusal by opening the picker |
| The profile the next message goes with | the person's pick, held in the window until a bind of it is taken or a read no longer lists it; Send always binds it | shows it |
| The team's default | none is stored: the only usable profile, when there is exactly one | preselects it |
| A team's profiles themselves | the gateway's profile registry, changed at the revision Settings › Teams last read (`agentProfiles.save`, `agentProfiles.delete`) | Settings › Teams lists the team's own on its page, and Settings › Organization everyone's; a refused change keeps the sheet open with the gateway's reason and reads again |

## The composer

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Idle: pick a profile
    Idle --> Picking: Send, no profile to show
    Idle --> Binding: Send, a pick or no binding / setProfile(shown)
    Idle --> Submitting: Send, no pick, bound as the last read shows
    Binding --> Idle: answer lost / pick and request ID kept, draft kept
    Picking --> Binding: pick / setProfile(picked)
    Picking --> Idle: dismiss, draft kept
    Binding --> Submitting: binding reply / read the chat's current profile
    Binding --> Picking: refused / read again, draft kept
    Submitting --> Idle: taken
    Submitting --> Unsent: selection_changed / keep message and ID
    Unsent --> Refreshing: Retry / read conversation and profiles
    Refreshing --> Unsent: read failed or no usable profile
    Refreshing --> Binding: current profile needs binding
    Refreshing --> Submitting: current profile already bound
    Submitting --> Picking: profile_required or profile_not_usable / read again, draft kept
```

The existing rule model abstracts the gateway write. The service, gateway
adapter and store regressions cover the concurrent binding and the refresh
after a skipped default or a replayed choice.

Send binds only when the person picked a profile or the last read shows the
chat bound to none. The implicit request carries `ifUnbound`. If a teammate
has since picked a profile, the gateway keeps that binding. The window sends
the turn with the shown profile's expected selection and rereads the conversation's
profile list to show the new binding. A different agent or model at admission
can result in `selection_changed`. The button says **Retry** because the
profile can change again. Retry refreshes the conversation and its profiles
and sends the original words under the same message ID on the current profile.
A failed or superseded read leaves the row available for another try. The
last good profile can stay visible while Retry waits for a successful read.

The source review covers selection and profile refresh for #2268. The bounded
model predates that check. The store and gateway
adapter tests in `profile-commands.test.ts` and `gateway-source-profile.test.ts`
cover an existing chat changing agents and a lost binding reply.
`model-selection-rows.ts` simulates a changed team profile in Chromium and
WebKit and checks the Retry label, submitted words, message ID and model.

Retry and Send both reuse a held pick's request ID. The window reads the
current binding after each reply because the reply may describe a choice a
teammate has since replaced. A new pick has its own request ID, even for the same profile. A pick is always bound, even one the last read shows the
chat bound to: that read may be stale, and a bind whose answer was lost may
have changed the binding without the window learning it. A pick is bound whether or not
a read is at hand, and a read that fails keeps the last good one in place, so a
failed read never turns a held pick into a send with no bind (found in review
round 4). The pick, not a
read, says what the turn runs on (found in review round 3; the model now
delivers reads late and loses bind answers, and the controls below break
`RunsOnShown` when a pick is let go early). A chat the read shows bound is sent as it is: binding it
again on every send would silently put back the read's profile over one a
teammate chose since (found in review; the model now checks it as
`NoSilentRevert`). Each binding reply clears the prior read and starts a
conversation read even if the turn fails. If that read fails, the window
leaves the binding unconfirmed. After a binding reply, even an unpublished
chat is read by conversation. A channel list preserves the binding already
read for the chat and cannot supersede a pending conversation read. The
model abstracts the post-bind conversation read as immediate.

The profile, not the composer, owns a team chat's agent, model and access. A
new team chat starts on the agent, model and access of the profile it shows,
whichever way it is sent: a send waits for the newest profile read (one read
per chat is in flight at a time, and a send shares it), and a new chat with no
profile to start on is not sent but refused here as `profile_required`, which
opens the picker. A person's access choice held for the chat gives way to the
profile's before the start is asked, so a transcript arriving mid-send cannot
raise it again, and a profile access the model does not offer
fails the send rather than starting lower. The composer of a team chat offers
no model or access of its own. A started chat whose read failed or has not
answered sends as it is: the gateway holds its binding, and its refusal opens
the picker. Running every turn on the bound profile's agent and model is the
gateway's (enterprise-contracts §2.3, m7; P2-5a), so a chat whose profile
changes after it started follows once that lands. (Found by the final reviews.)

The team's only profile is preselected only for a chat bound to none. A chat
bound to a profile that has stopped being usable shows none and asks, as the
model's `Shown` keeps the binding until a refusal: preselecting the only
profile there would silently rebind it (found in review round 2; the random-run
test now draws `chose` as the model does and fails against that version).

## Model

`TeamChatProfile.tla` lets another team member bind the chat (once a run, to
stay inside the checker's 2000-state bound), lets a profile stop being usable,
answers a read with the binding at the moment it was asked, and can take a bind
while losing its answer:

- `SendsWithProfile`: nothing is bound or sent without a profile chosen. The
  model covers reads that answer; a send with no read at hand goes to the
  gateway, whose `profile_required` refusal is `Refused` here.
- `DraftKept`: the draft stays until a turn is taken.
- `RefusalAsks`: a refused bind or turn leaves the picker open.
- `DefaultOnlyWhenOne`: a profile is preselected only when it is the chat's
  one usable profile.
- `QuietSendLands`: with nobody else changing anything, no send is refused.
- `RunsOnShown`: with nobody else binding, a turn runs on the profile the
  composer showed.
- `PickBinds`: no turn is sent while a pick is held; the pick is bound first.
- `NoSilentRevert`: a send without a pick never rebinds a chat the last read
  showed bound.

## Negative controls

`scripts/state-docs/probes/team-chat-profile.mjs`:

| Probe | Expected to break |
| --- | --- |
| A refused send leaves the composer quiet instead of asking | `RefusalAsks` |
| A refused turn drops the draft | `DraftKept` |
| The composer preselects one of several usable profiles | `DefaultOnlyWhenOne` |
| Send binds again when the last read shows the chat bound | `NoSilentRevert` |
| A bind the gateway took leaves the shown binding as the old read said | `RunsOnShown` |
| Send submits without binding | `QuietSendLands` |
| Send with no profile to show submits anyway | `SendsWithProfile`, `QuietSendLands` |
| A pick of the profile the last read shows bound is let go | `RunsOnShown` |
| A bind the gateway took keeps a read asked before it | `RunsOnShown` |
| A bind whose answer was lost lets the pick go | `RunsOnShown` |
