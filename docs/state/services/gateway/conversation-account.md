---
id: gateway-conversation-account
title: "Run a chat on the account the person chose"
kind: statechart
status: proposed
parent: gateway
summary: "Each chat runs on one committed agent account. One rule, account_for,
  decides it for every path that sets a chat's owner, agent or account (create,
  switch, profile, owner transfer, fork), and every change goes through the
  switch journal between turns. The chat's history decides whether a switch
  happened; an opening is given up only after its process is confirmed stopped.
  Every opening starts only through the one admission, whose answer is the
  account view's Admissible(presence, signedIn, purpose) shared with the
  registry and sign-in models, and a send's admission and launch hold the same
  lock a suspension takes. The eraser needs the account's row, not a sign-in,
  and a deleted chat on a removed account settles as erased. A usage limit only
  names the account."
sources:
  - docs/design/agent-accounts.md
  - docs/design/conversation-handoffs.md
  - docs/design/usage-limit-continuation.md
  - crates/nessa-conversation/src/application/service/moving/handoffs.rs
  - crates/nessa-conversation/src/application/service/moving/group_owners.rs
  - crates/nessa-conversation/src/application/service/ending/parking.rs
  - crates/nessa-conversation/src/application/service/sending/resumption.rs
  - crates/nessa-conversation/src/application/service/sending/scheduled_messages.rs
  - crates/nessa-conversation/src/domain/scheduled_message.rs
  - crates/nessa-conversation-stores/src/infrastructure/schema.sql
  - crates/nessa-server/src/composition/current_agent.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/ConversationAccount.tla
  config: tla/services/gateway/ConversationAccount.cfg
  steps:
    Init: "The chat sits idle on the account account_for gives its owner for its
      first agent, and every account is signed in."
    Switch: "The person picks an agent and an account in the composer; account_for
      decides the account and one pending switch row is written."
    ChangeAgent: "The person or a team profile changes the chat's agent; account_for
      with no requested account gives the owner's default for that agent."
    OwnerTransfer: "The idle chat, owing no turn, moves to another owner; when
      account_for does not keep its account, a rebind row on the new owner's
      default is written in the same step."
    Open: "The next opening goes through admission and launches the pending row's
      account."
    Land: "The opening saves the handoff, so the chat's history holds this switch."
    Stop: "The opening's process is confirmed stopped without saving the handoff;
      the row stays pending."
    Settle: "The history holds the pending switch, so it settles applied and the
      chat's agent and account are committed."
    OpenRefused: "Admission refuses the pending row's account, so the person's
      switch is not applied; words the person was told to send again stay kept."
    GiveUp: "The opening stopped and the history does not hold the switch, so the
      person's switch settles not applied."
    Send: "The person sends words; under the submission lock admission launches them
      on the committed account, or refuses them and keeps them to send again."
    SendAdmitted: "Admission answers yes to a send, but the launch is a later step."
    SendLaunched: "The admitted send launches on the committed account."
    Resend: "The person sends the kept words again and admission launches them."
    Cancel: "The person cancels the kept words."
    Finish: "The turn ends; the harness stays warm on the account and keeps its lease."
    SignInRefused: "The account signed out while the turn ran; the turn ends in the
      sign-in refusal."
    Limit: "The turn hits its account's usage limit; a scheduled continuation is
      written for that account."
    Deliver: "The scheduled continuation is due and goes through admission, or is
      refused when its account cannot run."
    Read: "A read or a resume after restart opens the chat's agent through
      admission."
    ReadEnds: "The read's opening ends."
    Delete: "The person deletes the chat."
    Erase: "The eraser is admitted while the account's row is active, signed in or
      not, and opens the folder to erase the native session."
    Erased: "The native session is erased."
    ErasedWithAccount: "The account was removed, so the folder that held the native
      session is gone and the erasure settles as done."
    Fork: "The person forks the chat; account_for must keep the source chat's
      account, or the fork is refused with account_unavailable."
    SignOut: "An account signs out or its login expires; a turn running on it runs on."
    SignIn: "The person signs the account in again."
    Remove: "The person removes a personal account; the registry marks it removing
      and admission refuses it from then on."
    Suspend: "The registry asks the conversation service to suspend the chat's idle
      harness on the removing account, under the submission lock."
    Removed: "The removal completes once no opening and no warm harness holds the
      account."
work:
  - id: chat-account-field
    title: "Conversation.account beside agent and model, set at create from
      account_for"
    anchor: { diagram: 0, node: Idle }
  - id: account-for
    title: "account_for(owner, agent, requested): one rule that checks the account
      is active, belongs to the agent and may serve the owner, and otherwise
      gives the owner's default"
    anchor: { diagram: 0, node: Pending }
    dependsOn: [ chat-account-field ]
  - id: switch-generalised
    title: "conversation.switchAgent takes an account; the switch row, same_request
      and the CHECK compare agent, model and account"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Pending,
            label: "switch [between turns, none pending] / account_for, pending row"
          }
      }
    dependsOn: [ account-for ]
  - id: agent-change-account
    title: "A change of agent or a team profile asks account_for with no requested
      account and goes through the switch journal"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Pending,
            label: "agent or profile change / account_for gives the owner's default"
          }
      }
    dependsOn: [ switch-generalised ]
  - id: owner-transfer-rebinds
    title: "owner.transfer asks account_for for the new owner and writes a rebind
      row; it is refused while a switch is pending, and a rebind is never given
      up"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Pending,
            label: "owner transfer [none pending, account_for moves the account] / rebind
              row"
          }
      }
    dependsOn: [ switch-generalised ]
  - id: history-decides
    title: "The switch settles only from the history; it is given up only after its
      opening is confirmed stopped"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Opening,
            to: Idle,
            label: "history holds this switch / commit agent and account"
          }
      }
    dependsOn: [ switch-generalised ]
  - id: one-admission
    title: "One admission for every opening checks the account and takes a lease; a
      refused send keeps its words"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Refused,
            label: "send [account signed out, removing or gone] / words kept"
          }
      }
    dependsOn: [ chat-account-field ]
  - id: suspend-under-lock
    title: "The registry's suspension request takes the same submission lock as a
      send's admission and launch"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Idle,
            label: "removal asks to suspend the idle harness [submission lock]"
          }
      }
    dependsOn: [ one-admission ]
  - id: eraser-admission
    title: "The eraser is admitted on an active row without a sign-in; a deleted
      chat on a removed account settles as erased"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Deleting,
            to: Erased,
            label: "account removed / erasure settles as done"
          }
      }
    dependsOn: [ one-admission ]
  - id: fork-keeps-account
    title: "A fork asks account_for with the source chat's account and is refused
      with account_unavailable when the rule does not keep it"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Idle,
            label: "fork [account_for does not keep it] / refused"
          }
      }
    dependsOn: [ account-for ]
  - id: limit-records-account
    title: "The usage limit and its scheduled continuation record the account that
      hit it; the limit row offers no move"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Running,
            to: Blocked,
            label: "usage limit on its account / scheduled row records it"
          }
      }
    dependsOn: [ chat-account-field ]
  - id: scheduled-keeps-account
    title: "An applied switch cancels the scheduled continuation; delivery goes
      through admission"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Blocked,
            to: Pending,
            label: "switch or change of agent / pending row, continuation cancelled when
              applied"
          }
      }
    dependsOn: [ limit-records-account, history-decides ]
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-14T21:49:44.022Z
  config: tla/services/gateway/ConversationAccount.cfg
  modelDigest: 2b2be8bb75c207a9e77af1b9312b6ddb2868ecde8d19b0e265c68ec1ebbae053
  states: 1498
  held:
    - TypeOK
    - TurnRunsOnCommittedAccount
    - OpensOnlyWhenAdmitted
    - NoLeaseOnGoneAccount
    - SwitchOnlyBetweenTurns
    - AtMostOnePending
    - AccountAgreesWithHistory
    - OnlyJournalChangesAccount
    - AccountOfChatAgent
    - AccountOwnedByChatOwner
    - RulePicksActiveAccount
    - ScheduledFollowsAccount
    - TransferOnlyWhenIdle
    - ForkKeepsSourceAccount
    - WordsKeptUntilSentOrCancelled
    - DeletionNeverStuck
    - SwitchModeIsTheRowsMode
    - SameAgentSwitchOnlyBySetModel
    - SettlementNeedsNoInitiator
    - NoAdmissionBetweenFailureAndHandoff
    - Witness
  broke: []
  unchecked: []
---
# Run a chat on the account the person chose

A person can sign in to more than one account of an agent, for example a
personal subscription and a work one
([the plan](../../../design/agent-accounts.md)). This page owns which account
one chat runs on: the one rule that decides it, how it changes, why every
opening of the chat is refused rather than run elsewhere, and what a usage
limit on one account does. The gateway's account registry owns the accounts
themselves, their sign-in state and their removal
([Keep several accounts for an agent](agent-accounts.md)); this page only asks
it whether an account's row is active and whether it is signed in. This is a
proposal: nothing here is built yet.

## The chat's account

Every chat has one committed account, `Conversation.account`, beside its agent
and model. One rule decides it, `account_for(owner, agent, requested)`: a
requested account is kept only if it is active, belongs to the agent, and may
serve the owner (a person's own account serves only chats that person owns).
Otherwise the answer is the owner's default for the agent: the person's own
default, or `default` for a group owner. Every path that sets a chat's owner,
agent or account asks this rule and goes through the switch journal. No path
writes the account by itself, and Nessa never moves a chat to another account
on its own, not on a usage limit and not when the account is signed out.

| Path | `requested` | Applied |
| --- | --- | --- |
| New chat | the person's default for the agent | at create |
| Switch from the composer | the picked agent and account | through the switch journal |
| Change of agent, team profile | none | through the switch journal |
| Owner transfer | the chat's account | through the switch journal; a move to a group lands on `default` |
| Fork, a thread an agent starts | the source chat's account | at create; refused unless the rule keeps it |

```mermaid
stateDiagram-v2
    [*] --> Idle: chat created on account_for's answer
    Idle --> Running: send [account signed in] / launch on it under the submission lock
    Idle --> Refused: send [account signed out, removing or gone] / words kept
    Refused --> Running: send again [account signed in]
    Refused --> Idle: person cancels the words
    Refused --> Pending: switch to another account / words kept
    Running --> Idle: turn ends / harness stays warm
    Running --> Idle: account signed out meanwhile / turn ends in the sign-in refusal
    Running --> Blocked: usage limit on its account / scheduled row records it
    Blocked --> Running: continuation due [chat still on that account, signed in]
    Blocked --> Idle: continuation due [account cannot run] / refused
    Blocked --> Pending: switch or change of agent / pending row, continuation cancelled when applied
    Idle --> Idle: removal asks to suspend the idle harness [submission lock]
    Idle --> Pending: switch [between turns, none pending] / account_for, pending row
    Idle --> Pending: agent or profile change / account_for gives the owner's default
    Idle --> Pending: owner transfer [none pending, account_for moves the account] / rebind row
    Pending --> Opening: next opening [requested account signed in]
    Pending --> Idle: requested account cannot run [a person's switch] / not applied, words kept
    Opening --> Pending: process confirmed stopped / row stays pending
    Pending --> Idle: given up [opening stopped, history does not hold it] / not applied
    Opening --> Idle: history holds this switch / commit agent and account
    Idle --> Idle: fork [account_for does not keep it] / refused
    Idle --> Reading: read or resume [account signed in]
    Reading --> Idle: opening ends
    Idle --> Deleting: chat deleted
    Deleting --> Erasing: eraser [row active, signed in or not]
    Deleting --> Erased: account removed / erasure settles as done
    Erasing --> Erased: native session erased
    Erased --> [*]
    class Idle waiting
    class Running working
    class Blocked waiting
    class Pending working
    class Opening working
    class Reading working
    class Deleting working
    class Erasing working
    class Refused refused
    class Erased done
```

## Who owns what

| Fact | Owner | Asks |
| --- | --- | --- |
| Which account the chat runs on | `Conversation.account`, changed only by a settled switch | nothing |
| Which account a create, switch, profile, transfer or fork takes | `account_for`, the one rule | the registry for the row's state and owner, the chat for its owner and agent |
| Whether a switch happened | the chat's history (the handoff the opening saved) | the switch journal settles from it |
| Which switch is pending | the switch journal (`agent_switches`), one pending row per chat, naming agent, model and account | the submission lock |
| Who owns the chat | the owner transfer, which writes the rebind row in the same step | `account_for` for the new owner |
| Whether an account's row is active and whether it is signed in | the account registry and the agent's own login status | asked by the one admission at every opening |
| When an idle harness on a removing account is suspended | the conversation service, under the submission lock | the registry asks |
| When removal of an account completes | the account registry, once no lease is held | the leases admission took |
| Words a refused send kept | the composer, until a send or a cancel | nothing |
| When a blocked turn continues, and on which account | the scheduled continuation row | delivery goes through the one admission |

## Switching between turns

A switch is the existing handoff, widened from "another agent" to "another
agent or account". The request names agent, model and account, and is refused
when agent and account both stay the same. The `agent_switches` row and
`same_request` gain the account, and the row's CHECK compares agent and
account. A switch is accepted only between turns: no turn is running, no
other opening holds the chat, and no other switch is pending. The gateway settles a pending request before evaluating the next choice
against the resulting selection. Reusing a request identifier for a different
target or method returns `request_conflict`. The implemented
[model change](model-change-settle.md) can also use this journal to hand off
between models on one agent. Its origin distinguishes that case from the
public cross-agent command. Account selection remains proposed.

The switch writes one pending row and suspends the chat's agent. The next
opening runs the pending row's account with the chat's history handed over,
because a new account folder has no native session to resume. That opening
goes through the same admission as a turn.

The history decides whether a switch happened, as today
(`handoffs.rs`: when the agent being left does not confirm its stop, the
switch is settled from the history). A switch settles applied only when the
history holds its handoff, and then the chat's agent and account are
committed. A person's switch is given up only after its opening's process is
confirmed stopped and the history does not hold it. So no late save can
arrive after the journal moved on, and no version check on answers is needed.

## When the agent or the owner changes

A switch of agent or a team profile (`conversation.setProfile`) asks
`account_for` with no requested account, so the chat lands on the owner's
default for the new agent, never on the old agent's account. A composer switch
that names an account of another agent gets the same default. A fork, and a
thread an agent starts, ask `account_for` with the source chat's account. When
the rule does not keep it (the account is gone, or the source chat's owner may
not use it) they are refused with `account_unavailable`; they never fall back
to a default account.

An owner transfer (`owner.transfer`) asks `account_for` for the new owner with
the chat's account. A chat moving from a person to a group is on that person's
own account, which the group may not use, so the transfer writes a rebind row
on `default` in the same step as the owner change. A chat moving back to the
person stays on `default`, which the rule keeps. Two things the plan does not
yet say, which the model needs:

- The transfer is refused while a switch is pending. Otherwise a person's
  pending switch to their own account would still apply after the chat moved
  to a group.
- A rebind is never given up or refused like a person's switch. If its opening
  stops, it is opened again; if `default` is signed out, it waits. Otherwise a
  given-up rebind would leave a group chat on a person's account with nothing
  pending.

## One admission for every opening

Every opening of a chat goes through one admission, which checks the account
and takes a lease that lasts until the opening's process ends: a turn, the
opening a switch makes, a resume after restart, a read, a scheduled delivery,
an app call, and the eraser. A turn, a switch, a read and a delivery start
only while the account's row is active and it is signed in. Otherwise they are
refused before anything launches: `account_unavailable` with an offer to pick
another account when the account is removing or removed, or the sign-in card
naming that account when it is signed out. They never run on another account.
A refused send keeps the person's words until they send them again or cancel
them; a refused or given-up switch does not clear them.

A send's admission and its launch happen under the submission lock, the same
lock the conversation service takes when the registry asks it to suspend an
idle harness on an account being removed. So a next turn and a suspension
cannot both win: either the turn launches first and the removal waits for it,
or the harness is suspended first and the turn is refused.

An account can sign out, or its login expire, while a turn runs on it.
Nothing stops that turn: it runs on and ends, usually in the sign-in refusal.

## Deleting a chat

The eraser deletes a deleted chat's native session from the account's folder.
It needs the folder, not a login, so the admission lets it in while the row is
active, signed in or not. While the account is being removed the eraser waits;
the removal does not wait for it, because a waiting eraser holds no lease. Once
the account is removed, the folder that held the native session is gone, so
the erasure settles as done. A deleted chat therefore never stays stuck behind
a sign-in.

## Usage limits

When a turn hits its account's usage limit, the limit row names that account
and when it resets, and nothing more. With the person's continuation
preference on, one scheduled continuation row is written, and it records the
account. The limit row offers no other account: a one-tap move at the moment a
limit hits reads as getting round the limit.

The person can change the chat's account or agent from the composer at any
time, which is the same switch. When it applies, the scheduled continuation is
cancelled (the same selection invalidation an agent switch commits today, with
a new account kind). The scheduled row's stale-work token holds agent, model
and account. So a scheduled continuation never fires after the chat moved off
the account it was blocked on, and switching back later does not bring it
back. A continuation that is due while its account is removing, removed or
signed out is refused at delivery like any opening.

## Rules

- `TurnRunsOnCommittedAccount`: a running turn runs on the chat's committed
  account. This is the no-silent-fallback rule.
- `OpensOnlyWhenAdmitted`: no opening started on an account its admission
  would refuse: a turn, switch, read or delivery on an account that was signed
  out, removing or removed, or the eraser on one that was removing or removed.
  This is a rule about the moment of admission; an account may sign out
  afterwards while the turn runs on.
- `NoLeaseOnGoneAccount`: no opening and no warm harness holds a lease on a
  removed account.
- `SwitchOnlyBetweenTurns`: while a switch is pending, no turn runs.
- `AtMostOnePending`: a chat has at most one pending switch.
- `AccountAgreesWithHistory`: once nothing is pending or in flight, the
  committed agent and account are the ones the history last saved, or the
  chat's first ones.
- `OnlyJournalChangesAccount`: the committed account is the one the switch
  that committed it named, or the chat's first account.
- `AccountOfChatAgent`: the chat's account belongs to the chat's agent.
- `AccountOwnedByChatOwner`: a group-owned chat is never switching to a
  person's own account, and sits on one only while a rebind is pending.
- `RulePicksActiveAccount`: `account_for` never answered with an account that
  was removing or removed.
- `ScheduledFollowsAccount`: an open scheduled continuation belongs to the
  chat's committed account.
- `TransferOnlyWhenIdle`: an owner transfer happens only while the chat is
  between turns and owes none (no refused words kept, no scheduled
  continuation), whether or not it rebinds the account.
- `ForkKeepsSourceAccount`: a fork that was made sits on the source chat's
  account.
- `WordsKeptUntilSentOrCancelled`: words a refused send kept stay kept until
  the person sends them or cancels them.
- `DeletionNeverStuck`: a deleted chat with no eraser running can always take
  a step towards erased that does not wait for a sign-in: the eraser is
  admitted, the removed account's erasure settles, or the removal completes.
  This is a safety stand-in for "a deleted chat is erased in the end"; the
  model checks no liveness.

## Scenario

One chat, two agents and three accounts: the first agent has `default` and the
person's own account, the second has `default`. The chat starts on the first
agent, owned either by the person (on their own account) or by a group (on
`default`). At most two switches, at most two owner transfers, any number of
usage limits with the preference on, at most one account not signed in at a
time, and one fork. Only the person's own account can be removed, and only a
harness on it is kept warm, since only a removal needs to suspend one. An
opening can be stopped and opened again. A read, a resume and the eraser stand
for every non-turn opening. App calls are not modelled separately; they take
the same admission.

To stay under the checker's 2,000-state bound, `ControlScope` explores some
parts only separately. These are bounds on the search, not claims about the
product:

- An owner transfer is explored with switches, sign-outs and removals, but not
  with a usage limit, a read or deletion, a fork, kept words or a change of
  agent.
- A group chat that never changed owner is explored with switches and changes
  of agent (twice), but not with a usage limit, a read or deletion, a fork or
  kept words.
- A fork, a read or deletion, kept words and a usage limit are not explored
  together; a fork is not explored after a switch, and a read or deletion not
  after a switch.
- A change of agent is explored with a usage limit only with one switch.
- Kept words are explored with at most one switch.
- Each control narrows the scope further to the part its defence guards.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Init`: a group chat is created by a person whose default is their own account | `RuleChecksOwner` | Let account_for keep a person's own account for a group owner | `AccountOwnedByChatOwner` |
| `Switch`: the composer names an account of another agent | `RuleChecksAgent` | Let account_for keep a requested account of another agent | `AccountOfChatAgent` |
| `Fork`: the source chat's account was removed | `RuleChecksActive` | Let account_for keep a requested account that is removing or gone | `RulePicksActiveAccount` |
| `OwnerTransfer`: a chat on a person's own account moves to a group | `TransferRebinds` | Transfer the chat to a group without rebinding its account | `AccountOwnedByChatOwner` |
| `OwnerTransfer`: a chat whose account the new owner keeps moves while a turn runs | `TransferWhenIdle` | Let an owner transfer that keeps the account go through while a turn runs | `TransferOnlyWhenIdle` |
| `GiveUp`: the rebind's opening is stopped before it saves the handoff | `RebindRetries` | Give up a transfer's rebind like a switch the person asked for | `AccountOwnedByChatOwner` |
| `Switch`: a switch arrives while a turn runs | `IdleOnly` | Accept a switch while a turn runs | `SwitchOnlyBetweenTurns` |
| `Switch`: a second switch arrives while one is pending | `OnePending` | Write a second switch while one is pending | `AtMostOnePending` |
| `Land`: an opening saves its handoff after its switch was given up | `StopFirst` | Give up a switch while its opening is still in flight, write a second switch, then let the first opening save its handoff | `AccountAgreesWithHistory` |
| `Send`: the chat's account is signed out, removing or removed | `AdmitChecksAccount` | Start an opening without asking whether its account is there and signed in | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| `Read`: a read or a resume after restart opens a chat whose account cannot run | `ReadUsesAdmission` | Open the chat's agent for a read or a resume without going through the admission | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| `Erase`: the eraser opens a deleted chat's folder on an account being removed | `EraserUsesAdmission` | Erase a deleted chat's native session without going through the admission | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| `SignOut`: a deleted chat's account signs out before the eraser runs | `EraserNeedsRowOnly` | Admit the eraser only while the account is signed in | `DeletionNeverStuck` |
| `Removed`: a deleted chat's account is removed before the eraser runs | `GoneSettles` | Keep a deleted chat on a removed account waiting for an eraser | `DeletionNeverStuck` |
| `Removed`: a removal completes between a send's admission and its launch | `OneLock` | Admit a send, then launch it in a later step a suspension can come between | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| `Send`: the chat's account cannot run but another account of its agent can | `NoFallback` | Run a turn on another signed-in account when the chat's own cannot run | `TurnRunsOnCommittedAccount` |
| `Limit`: the account hits its usage limit while another is signed in | `PersonPicks` | Move the chat to another signed-in account when a usage limit is hit | `OnlyJournalChangesAccount`, `AccountAgreesWithHistory` |
| `Settle`: a switch applies while the old account's continuation is scheduled | `SwitchCancelsScheduled` | Leave the old account's scheduled continuation in place when a switch applies | `ScheduledFollowsAccount` |
| `Fork`: account_for does not keep the source chat's account | `ForkRefusesGone` | Make a fork on the rule's fallback when it does not keep the source chat's account | `ForkKeepsSourceAccount` |
| `GiveUp`: the switch opening that should carry kept words is given up or refused | `KeepWords` | Clear the kept words when a switch's opening is refused or given up | `WordsKeptUntilSentOrCancelled` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/conversation-account.mjs` edits the
spec in memory. The three controls on `account_for` flip one check inside the
one rule, so each reaches every caller at once. A witness that names a change
of agent stops the composer switch from changing agent, so only
`ChangeAgent` can reach it. The StopFirst control lets the late save land
only after a second switch was written, so its trace is: give up while in
flight, second switch, first save lands. Two witnesses narrow a step the
same way: the erased-while-signed-out witness signs out only a live chat's
account, and the suspension witness removes the account only while a warm
harness sits on it.

| Probe | Expected to break |
| --- | --- |
| Let account_for keep a person's own account for a group owner | `AccountOwnedByChatOwner` |
| Let account_for keep a requested account of another agent | `AccountOfChatAgent` |
| Let account_for keep a requested account that is removing or gone | `RulePicksActiveAccount` |
| Transfer the chat to a group without rebinding its account | `AccountOwnedByChatOwner` |
| Let an owner transfer that keeps the account go through while a turn runs | `TransferOnlyWhenIdle` |
| Give up a transfer's rebind like a switch the person asked for | `AccountOwnedByChatOwner` |
| Accept a switch while a turn runs | `SwitchOnlyBetweenTurns` |
| Write a second switch while one is pending | `AtMostOnePending` |
| Give up a switch while its opening is still in flight, write a second switch, then let the first opening save its handoff | `AccountAgreesWithHistory` |
| Start an opening without asking whether its account is there and signed in | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| Open the chat's agent for a read or a resume without going through the admission | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| Erase a deleted chat's native session without going through the admission | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| Admit the eraser only while the account is signed in | `DeletionNeverStuck` |
| Keep a deleted chat on a removed account waiting for an eraser | `DeletionNeverStuck` |
| Admit a send, then launch it in a later step a suspension can come between | `OpensOnlyWhenAdmitted`, `NoLeaseOnGoneAccount` |
| Run a turn on another signed-in account when the chat's own cannot run | `TurnRunsOnCommittedAccount` |
| Move the chat to another signed-in account when a usage limit is hit | `OnlyJournalChangesAccount`, `AccountAgreesWithHistory` |
| Leave the old account's scheduled continuation in place when a switch applies | `ScheduledFollowsAccount` |
| Make a fork on the rule's fallback when it does not keep the source chat's account | `ForkKeepsSourceAccount` |
| Clear the kept words when a switch's opening is refused or given up | `WordsKeptUntilSentOrCancelled` |
| Witness: a switch applies between turns and the next turn runs on the new account | `Witness` |
| Witness: a switch from the composer after a limit cancels the scheduled continuation, and the next turn runs on the new account | `Witness` |
| Witness: a switch is given up after its opening stopped, and a newer switch applies | `Witness` |
| Witness: a chat moves from a person to a group, its account is rebound to the default, and the next turn runs there | `Witness` |
| Witness: a chat moves to a group and back to the person, staying on the default account | `Witness` |
| Witness: an account signs out while a turn runs on it, and the turn runs on | `Witness` |
| Witness: a refused send keeps its words in a chat whose switch was not applied | `Witness` |
| Witness: a change of agent lands the chat on that agent's default account | `Witness` |
| Witness: a group chat changes agent twice and lands on each agent's default account | `Witness` |
| Witness: a change of agent after a usage limit cancels the scheduled continuation | `Witness` |
| Witness: a fork of a chat whose account is gone is refused | `Witness` |
| Witness: a deleted chat on a signed-out account is erased | `Witness` |
| Witness: a deleted chat on a removed account settles as erased | `Witness` |
| Witness: a removal suspends the chat's idle harness and completes | `Witness` |
| Save a handoff without confirming the target approval mode | `SwitchModeIsTheRowsMode` |
| Admit a same-agent switch through `switchAgent` | `SameAgentSwitchOnlyBySetModel` |
| Require the initiator's lock to settle a saved switch | `SettlementNeedsNoInitiator` |
| Release the selection lock before fallback handoff | `NoAdmissionBetweenFailureAndHandoff` |

The bounded run checks account removal with at most one switch and checks
two switches with ready accounts. All 38 controls still reach their intended
rule or witness. The latest model receipt covers the design changes for
issue #2268. The source checkpoint awaits integrated review.

The model checks the design, not code. The first version was reviewed only by
its author. A first independent review found that the admission rule held by
construction, that non-turn openings and the eraser skipped admission, that
the limit row still offered a move, that a change of agent and a fork kept no
account rule, that the owner rule was missing, that a second limit was
unreachable, and that a refused switch opening dropped the kept words. A
second independent review found that the owner never changed, so the owner
rule held without being tested; that each caller kept its own copy of the
account rule; that the eraser asked for a sign-in it does not need and had no
way to settle on a removed account; that a late answer and a version check
stood beside the history as a second authority for whether a switch happened;
that a next turn could race a suspension; and that a change of agent was never
explored for a group chat or with a scheduled continuation. Each is fixed
above and has a control or a witness.
