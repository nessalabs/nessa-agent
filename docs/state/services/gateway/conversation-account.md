---
id: gateway-conversation-account
title: "Run a chat on the account the person chose"
kind: statechart
status: proposed
parent: gateway
summary: "Each chat runs on one committed agent account, which belongs to the
  chat's agent and, unless it is a default account, to the chat's owner. The
  person moves it between turns through the existing handoff; a change of agent
  moves it to the owner's default account for that agent. Every opening (turn,
  resume, read, scheduled delivery, eraser) starts only while its account is
  there and signed in. A usage limit only names the account; Nessa never changes
  the account itself."
sources:
  - docs/design/agent-accounts.md
  - docs/design/conversation-handoffs.md
  - docs/design/usage-limit-continuation.md
  - crates/nessa-conversation/src/application/service/handoffs.rs
  - crates/nessa-conversation/src/application/service/parking.rs
  - crates/nessa-conversation/src/application/service/resumption.rs
  - crates/nessa-conversation/src/application/service/scheduled_messages.rs
  - crates/nessa-conversation/src/domain/scheduled_message.rs
  - crates/nessa-conversation/src/infrastructure/schema.sql
  - crates/nessa-server/src/composition/current_agent.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/ConversationAccount.tla
  config: tla/services/gateway/ConversationAccount.cfg
  steps:
    Init: "The chat sits idle on its owner's default account for its first agent,
      and every account is signed in."
    Switch: "The person asks to move the chat to another account of its agent; one
      pending switch row is written at the next version."
    ChangeAgent: "The person or a team profile changes the chat's agent; the pending
      row names the new agent and the owner's default account for it."
    Open: "The next opening goes through admission and launches the pending switch's
      account with its version."
    OpenRefused: "Admission refuses the pending switch's account, so the switch is
      not applied; words the person was told to send again stay kept."
    GiveUp: "The opening does not answer in time; the switch is settled not applied
      while that opening may still answer later."
    Answer: "An opening answers that the history holds its switch; the pending
      version commits its agent and account, and an older version's answer is
      dropped."
    Exit: "A given-up opening's process ends without answering, and its lease ends."
    Send: "The person sends words; admission launches them on the committed account,
      or refuses them and keeps them to send again."
    Resend: "The person sends the kept words again and admission launches them."
    Cancel: "The person cancels the kept words."
    Finish: "The turn ends."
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
    Erase: "The eraser opens the deleted chat's account folder through admission to
      erase its native session."
    Erased: "The native session is erased."
    Fork: "The person forks the chat; the fork takes the chat's account, or is
      refused when that account is gone."
    SignOut: "An account signs out or its login expires; a turn running on it runs on."
    SignIn: "The person signs the account in again."
    Remove: "The person removes a personal account; the registry marks it removing
      and admission refuses it from then on."
    Removed: "The removal completes once no opening holds the account."
work:
  - id: chat-account-field
    title: "Conversation.account beside agent and model, taken from the owner's
      default account for that agent"
    anchor: { diagram: 0, node: Idle }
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
            label: "switch [between turns, none pending] / pending row"
          }
      }
    dependsOn: [ chat-account-field ]
  - id: owner-check
    title: "Only a chat its owner owns may take that owner's own account; group and
      shared chats take default accounts only"
    anchor: { diagram: 0, node: Pending }
    dependsOn: [ switch-generalised ]
  - id: agent-change-account
    title: "A change of agent, a team profile or a model that crosses agents
      resolves the account to the owner's default for the new agent"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Idle,
            to: Pending,
            label: "agent or profile change / pending row on the owner's default account"
          }
      }
    dependsOn: [ switch-generalised, owner-check ]
  - id: opening-commits-account
    title: "The opening plan launches the pending account; settling the switch
      commits agent and account"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Opening,
            to: Idle,
            label: "answer for this version / commit agent and account"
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
  - id: non-turn-openings
    title: "A resume after restart, a read and the eraser go through the same
      admission"
    anchor:
      {
        diagram: 0,
        edge: { from: Deleting, to: Erasing, label: "eraser [account there and signed in]" }
      }
    dependsOn: [ one-admission ]
  - id: fork-keeps-account
    title: "A fork takes the source chat's account and is refused with
      account_unavailable when it is gone"
    anchor:
      {
        diagram: 0,
        edge: { from: Idle, to: Idle, label: "fork [source account gone] / refused" }
      }
    dependsOn: [ chat-account-field ]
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
    title: "A switch cancels the scheduled continuation; delivery goes through
      admission"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Blocked,
            to: Pending,
            label: "switch from the composer / pending row, continuation cancelled when
              applied"
          }
      }
    dependsOn: [ limit-records-account, opening-commits-account ]
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T00:44:02.095Z
  config: tla/services/gateway/ConversationAccount.cfg
  modelDigest: 778fac0dce728639eb7888ba6f4e712ae6fdfdb95b7209f05ebd90f288d30386
  states: 1569
  held:
    - TypeOK
    - TurnRunsOnCommittedAccount
    - OpensOnlyOnReadyAccount
    - NoLeaseOnGoneAccount
    - SwitchOnlyBetweenTurns
    - AtMostOnePending
    - StaleAnswerDropped
    - OnlyPersonChangesAccount
    - AccountOfChatAgent
    - AccountOwnedByChatOwner
    - ScheduledFollowsAccount
    - ForkKeepsSourceAccount
    - WordsKeptUntilSentOrCancelled
    - Witness
  broke: []
  unchecked: []
---
# Run a chat on the account the person chose

A person can sign in to more than one account of an agent, for example a
personal subscription and a work one
([the plan](../../../design/agent-accounts.md)). This page owns which account
one chat runs on: the chat's committed account, how it changes, why every
opening of the chat is refused rather than run elsewhere, and what a usage
limit on one account does. The gateway's account registry owns the accounts
themselves, their sign-in state and their removal; this page only asks it
whether an account is there and signed in. This is a proposal: nothing here is
built yet.

## The chat's account

Every chat has one committed account, `Conversation.account`, beside its agent
and model. The account always belongs to the chat's agent. A new chat takes
its owner's default account for that agent, kept per person, or `default`
when the person names none. Only a chat owned by the person who added an
account may run on it; a group-owned or shared chat runs on `default` only.
Only the person changes the account, and only with a switch. Nessa never
moves a chat to another account on its own, not on a usage limit and not when
the account is signed out.

```mermaid
stateDiagram-v2
    [*] --> Idle: chat created on its owner's default account
    Idle --> Running: send [account there and signed in] / launch on it
    Idle --> Refused: send [account signed out, removing or gone] / words kept
    Refused --> Running: send again [account there and signed in]
    Refused --> Idle: person cancels the words
    Refused --> Pending: switch to another account / words kept
    Running --> Idle: turn ends
    Running --> Idle: account signed out meanwhile / turn ends in the sign-in refusal
    Running --> Blocked: usage limit on its account / scheduled row records it
    Blocked --> Running: continuation due [chat still on that account, signed in]
    Blocked --> Idle: continuation due [account cannot run] / refused
    Blocked --> Pending: switch from the composer / pending row, continuation cancelled when applied
    Idle --> Pending: switch [between turns, none pending] / pending row
    Idle --> Pending: agent or profile change / pending row on the owner's default account
    Pending --> Opening: next opening [requested account there and signed in]
    Pending --> Idle: requested account cannot run / not applied, words kept
    Opening --> Idle: answer for this version / commit agent and account
    Opening --> Idle: no answer in time / not applied
    Idle --> Idle: answer for an older version / dropped
    Idle --> Idle: fork [source account gone] / refused
    Idle --> Reading: read or resume [account there and signed in]
    Reading --> Idle: opening ends
    Idle --> Deleting: chat deleted
    Deleting --> Erasing: eraser [account there and signed in]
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
| Which account a new chat or a change of agent takes | the owner's default account for that agent, kept per person | the chat's owner |
| Whether this chat may use a personal account | the chat's owner (only the person who added the account) | the account's owner in the registry |
| Whether a switch happened | the chat's history (the handoff the opening saved) | the switch journal follows it |
| Which switch is pending and its version | the switch journal (`agent_switches`), one pending row per chat, naming agent, model and account | the submission lock |
| Whether an account is there and signed in | the account registry and the agent's own login status | asked by the one admission at every opening |
| When removal of an account completes | the account registry, once no lease is held | the leases admission took |
| Words a refused send kept | the composer, until a send or a cancel | nothing |
| When a blocked turn continues, and on which account | the scheduled continuation row | delivery goes through the one admission |

## Switching between turns

A switch is the existing handoff, widened from "another agent" to "another
agent or account". The request names agent, model and account, and is refused
when all three equal the chat's current ones. The `agent_switches` row and
`same_request` gain the account, and the row's CHECK compares agent and
account. A switch is accepted only between turns: no turn is running, waiting
or owed after a restart, no other opening holds the chat, and no other switch
is pending. Today a second request while one is pending carries the pending one
on and answers `request_conflict`; that stays. A group-owned or shared chat may
only be switched to a default account.

Each switch has a version: its request id. The handoff the opening saves is
made from that id, so the history says exactly which request it applied. The
switch writes one pending row and suspends the chat's agent. The next opening
of the chat runs the pending row's account, with the chat's history handed
over, because a new account folder has no native session to resume. That
opening goes through the same admission as a turn. When it answers that the
history holds this version's handoff, the switch settles applied and the
chat's agent and account are committed.

An answer that names an older version is dropped: it neither settles the
pending switch nor commits an account. That happens when an opening was given
up (the switch settled not applied) but its agent answered later. Today the
gateway stops every agent of the requested switch before settling it not
applied, so a late save should not happen; the version check is the rule that
keeps the account right if one does.

## When the agent changes

A switch of agent, a team profile (`conversation.setProfile`), or a model
change that crosses agents is the same switch, and its account is the chat
owner's default account for the new agent, never the old agent's account. A
fork, and a thread an agent starts, take the source chat's account. When that
account is gone they are refused with `account_unavailable`; they never fall
back to a default account. The new chat inherits the source's owner, so the
owner rule still holds for it.

## One admission for every opening

Every opening of a chat goes through one admission, which checks the account
and takes a lease that lasts until the opening's process ends: a turn, the
opening a switch makes, a resume after restart, a read, a scheduled delivery,
an app call, and the eraser that deletes a deleted chat's native session from
the account's folder. An opening starts only while its account is there and
signed in. Otherwise it is refused before anything launches:
`account_unavailable` with an offer to pick another account when the account
is removing or removed, or the sign-in card naming that account when it is
signed out. It never runs on another account, even one that is signed in. A
refused send keeps the person's words until they send them again or cancel
them; a refused or given-up switch opening does not clear them. A refused
eraser waits and tries again; it does not erase from another folder.

An account can sign out, or its login expire, while a turn runs on it.
Nothing stops that turn: it runs on and ends, usually in the sign-in refusal.
The next opening is refused until the person signs in again or switches.

Removing an account is the registry's job. The registry marks it removing, so
admission refuses every new opening on it, and the removal completes only once
no opening holds a lease on it. A chat that sits on it keeps the account id
and refuses its next opening.

## Usage limits

When a turn hits its account's usage limit, the limit row names that account
and when it resets, and nothing more. With the person's continuation
preference on, one scheduled continuation row is written, and it records the
account. The limit row offers no other account: a one-tap move at the moment a
limit hits reads as getting round the limit.

The person can change the chat's account from the composer at any time, which
is the same switch. When it applies, the scheduled continuation is cancelled
(the same selection invalidation an agent switch commits today, before the
switch is marked applied). So a scheduled continuation never fires after the
chat moved off the account it was blocked on, and switching back later does not
bring it back. The new account can hit its own limit later and gets its own
continuation. A continuation that is due while its own account is removing,
removed or signed out is refused like any opening.

## Rules

- `TurnRunsOnCommittedAccount`: a running turn runs on the chat's committed
  account. This is the no-silent-fallback rule.
- `OpensOnlyOnReadyAccount`: no opening of any kind started while its account
  was signed out, removing or removed. This is a rule about the moment of
  admission; an account may sign out afterwards while the turn runs on.
- `NoLeaseOnGoneAccount`: no opening holds a lease on a removed account.
- `SwitchOnlyBetweenTurns`: while a switch is pending, no turn runs.
- `AtMostOnePending`: a chat has at most one pending switch.
- `StaleAnswerDropped`: the switch the history last saved is the one the
  chat's account was committed from.
- `OnlyPersonChangesAccount`: the committed account is the one the person
  asked for in the switch that committed it, or the chat's first account.
- `AccountOfChatAgent`: the chat's account belongs to the chat's agent.
- `AccountOwnedByChatOwner`: a group-owned chat is never on, or switching to,
  a person's own account.
- `ScheduledFollowsAccount`: an open scheduled continuation belongs to the
  chat's committed account.
- `ForkKeepsSourceAccount`: a fork that was made sits on the source chat's
  account.
- `WordsKeptUntilSentOrCancelled`: words a refused send kept stay kept until
  the person sends them or cancels them.

## Scenario

One chat, two agents and three accounts: the first agent has a default account
and the person's own account, the second has a default account. The chat
starts on the first agent, owned either by the person (on their own account) or
by a group (on the default account). At most two switches, any number of usage
limits with the preference on, at most one account not signed in at a time,
and one fork. Only the person's own account can be removed. Openings can be
given up and answer later or end without answering. A read, a resume and the
eraser stand for every non-turn opening and do not overlap a turn. App calls
are not modelled separately; they take the same admission.

To stay inside the checker's bound, `ControlScope` keeps unrelated parts
apart: a group chat explores one switch only; a fork, a read or deletion,
kept words and a usage limit are not explored together; a change of agent is
not explored with a usage limit or kept words. A control narrows the scope
further to the part its defence guards. These are bounds on the search, not
claims about the product.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Switch`: a switch arrives while a turn runs | `IdleOnly` | Accept a switch while a turn runs | `SwitchOnlyBetweenTurns` |
| `Switch`: a second switch arrives while one is pending | `OnePending` | Write a second switch while one is pending | `AtMostOnePending` |
| `Answer`: a given-up opening answers after a newer switch was written | `CheckVersion` | Settle the pending switch on any opening's answer, whatever version it names | `StaleAnswerDropped` |
| `Send`: the chat's account is signed out, removing or removed | `AdmitChecksAccount` | Start an opening without asking whether its account is there and signed in | `OpensOnlyOnReadyAccount`, `NoLeaseOnGoneAccount` |
| `Read`: a read or a resume after restart opens a chat whose account cannot run | `ReadUsesAdmission` | Open the chat's agent for a read or a resume without going through the admission | `OpensOnlyOnReadyAccount`, `NoLeaseOnGoneAccount` |
| `Erase`: the eraser opens a deleted chat's folder on an account that cannot run | `EraserUsesAdmission` | Erase a deleted chat's native session without going through the admission | `OpensOnlyOnReadyAccount`, `NoLeaseOnGoneAccount` |
| `Send`: the chat's account cannot run but another account of its agent can | `Fallback` | Run a turn on another signed-in account when the chat's own cannot run | `TurnRunsOnCommittedAccount`, `ScheduledFollowsAccount` |
| `Limit`: the account hits its usage limit while another is signed in | `PersonPicks` | Move the chat to another signed-in account when a usage limit is hit | `OnlyPersonChangesAccount` |
| `Answer`: a switch from the composer applies while the old account's continuation is scheduled | `SwitchCancelsScheduled` | Leave the old account's scheduled continuation in place when a switch applies | `ScheduledFollowsAccount` |
| `ChangeAgent`: a team profile or agent change moves the chat to another agent | `FollowsAgent` | Keep the old agent's account when the chat's agent changes | `AccountOfChatAgent` |
| `Switch`: a group chat is switched to a person's own account | `OwnerCheck` | Let a group chat take a person's own account | `AccountOwnedByChatOwner` |
| `Fork`: the source chat's account was removed | `ForkRefusesGone` | Make a fork on the default account when the source chat's account is gone | `ForkKeepsSourceAccount` |
| `GiveUp`: the switch opening that should carry kept words is given up or refused | `KeepWords` | Clear the kept words when a switch's opening is refused or given up | `WordsKeptUntilSentOrCancelled` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/conversation-account.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Accept a switch while a turn runs | `SwitchOnlyBetweenTurns` |
| Write a second switch while one is pending | `AtMostOnePending` |
| Settle the pending switch on any opening's answer, whatever version it names | `StaleAnswerDropped` |
| Start an opening without asking whether its account is there and signed in | `OpensOnlyOnReadyAccount`, `NoLeaseOnGoneAccount` |
| Open the chat's agent for a read or a resume without going through the admission | `OpensOnlyOnReadyAccount`, `NoLeaseOnGoneAccount` |
| Erase a deleted chat's native session without going through the admission | `OpensOnlyOnReadyAccount`, `NoLeaseOnGoneAccount` |
| Run a turn on another signed-in account when the chat's own cannot run | `TurnRunsOnCommittedAccount`, `ScheduledFollowsAccount` |
| Move the chat to another signed-in account when a usage limit is hit | `OnlyPersonChangesAccount` |
| Leave the old account's scheduled continuation in place when a switch applies | `ScheduledFollowsAccount` |
| Keep the old agent's account when the chat's agent changes | `AccountOfChatAgent` |
| Let a group chat take a person's own account | `AccountOwnedByChatOwner` |
| Make a fork on the default account when the source chat's account is gone | `ForkKeepsSourceAccount` |
| Clear the kept words when a switch's opening is refused or given up | `WordsKeptUntilSentOrCancelled` |
| Witness: a switch applies between turns and the next turn runs on the new account | `Witness` |
| Witness: a switch from the composer after a limit cancels the scheduled continuation, and the next turn runs on the new account | `Witness` |
| Witness: an older switch's opening is still out when a newer switch applies | `Witness` |
| Witness: an account signs out while a turn runs on it, and the turn runs on | `Witness` |
| Witness: a refused send keeps its words in a chat whose switch was not applied | `Witness` |
| Witness: a change of agent lands the chat on that agent's default account | `Witness` |
| Witness: a fork of a chat whose account is gone is refused | `Witness` |
| Witness: a removal completes once nothing runs on the account, and the deleted chat is erased | `Witness` |

The model checks the design, not code. The first version was reviewed only by
its author. An independent review then found that the admission rule held by
construction (sign-out stopped the running turn and removal took no lease),
that non-turn openings and the eraser skipped admission, that the limit row
still offered a move, that a change of agent and a fork kept no account rule,
that the owner rule was missing, that a second limit was unreachable, and that
a refused switch opening dropped the kept words. Each is fixed above and has a
control.

## Open questions for the plan

- The plan does not say what happens to a scheduled continuation whose account
  is removed or signed out before it is due. This page refuses it at delivery;
  cancelling it at removal is the other choice.
- The scheduled row's stale-work token (preference revision, history
  generation, agent and model) must also hold the account, or an account switch
  and back could be read as no change.
- The selection invalidation has two kinds today, model and agent. An account
  switch needs to use the agent kind or a new account kind.
- Whether the sign-in card offers to send the interrupted turn's words again
  after a sign-in refusal is not decided; the model keeps words only for a
  send refused before launch.
