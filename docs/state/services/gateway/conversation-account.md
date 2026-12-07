---
id: gateway-conversation-account
title: "Run a chat on the account the person chose"
kind: statechart
status: proposed
parent: gateway
summary: "Each chat runs on one committed agent account. The person moves it to
  another account between turns, through the existing handoff; the next opening
  applies the switch and commits it. A turn runs only on the committed account
  while that account exists and is signed in, and is refused before launch
  otherwise. A usage limit offers Continue with another account, which cancels
  the old account's scheduled continuation. Nessa never changes the account
  itself."
sources:
  - docs/design/agent-accounts.md
  - docs/design/conversation-handoffs.md
  - docs/design/usage-limit-continuation.md
  - crates/nessa-conversation/src/application/service/handoffs.rs
  - crates/nessa-conversation/src/application/service/scheduled_messages.rs
  - crates/nessa-conversation/src/domain/scheduled_message.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/ConversationAccount.tla
  config: tla/services/gateway/ConversationAccount.cfg
  steps:
    Init: "The chat sits idle on its first account, which every account is signed in
      to."
    Switch: "The person asks to move the chat to the other account; one pending
      switch row is written at the next version."
    ContinueWith: "On the usage-limit row the person picks Continue with the other
      account: a switch, and the blocked words are kept to send again."
    Open: "The next opening launches the pending switch's account with its version."
    OpenRefused: "The pending switch's account is removed or signed out, so the
      opening is refused and the switch is not applied."
    GiveUp: "The opening does not answer in time; the switch is settled not applied
      while that opening may still answer later."
    Answer: "An opening answers that the history holds its switch; the pending
      version is committed, and an older version's answer is dropped."
    Send: "The person sends words; they run on the committed account if it is there
      and signed in, or are refused before launch."
    Resend: "After Continue with, the blocked words are sent again on the new account."
    Finish: "The turn ends."
    Limit: "The turn hits its account's usage limit; a scheduled continuation is
      written for that account."
    Deliver: "The scheduled continuation is due and is admitted like any turn, or
      refused when its account cannot run."
    SignOut: "An account signs out; a turn running on it fails."
    SignIn: "The person signs the account in again."
    Remove: "The person removes an account once nothing runs on it."
work:
  - id: chat-account-field
    title: "Conversation.account beside agent and model, taken from the project's
      default account"
    anchor: { diagram: 0, node: Idle }
  - id: switch-generalised
    title: "conversation.switchAgent takes an account; prior and requested compare
      agent, model and account"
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
  - id: opening-commits-account
    title: "The opening plan launches the pending account; settling the switch
      commits it"
    anchor:
      {
        diagram: 0,
        edge: { from: Opening, to: Idle, label: "answer for this version / commit account" }
      }
    dependsOn: [ switch-generalised ]
  - id: refuse-before-launch
    title: "Admission refuses a turn whose account is removed or signed out, before
      launch"
    anchor:
      {
        diagram: 0,
        edge: { from: Idle, to: Refused, label: "send [account removed or signed out]" }
      }
    dependsOn: [ chat-account-field ]
  - id: limit-records-account
    title: "The usage limit and its scheduled continuation record the account that
      hit it"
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
  - id: continue-with
    title: "Continue with another account: a switch plus a resend, cancelling the
      scheduled continuation"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Blocked,
            to: Pending,
            label: "Continue with another account / switch + resend"
          }
      }
    dependsOn: [ switch-generalised, limit-records-account ]
  - id: scheduled-keeps-account
    title: "A scheduled continuation is cancelled when the chat moves off its account"
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Blocked,
            to: Running,
            label: "continuation due [chat still on that account, signed in]"
          }
      }
    dependsOn: [ limit-records-account, opening-commits-account ]
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T00:22:35.178Z
  config: tla/services/gateway/ConversationAccount.cfg
  modelDigest: 7ecf50945fc517da00accec7613bbf64be9fa8722590568e55d02778f2c8e91e
  states: 1085
  held:
    - TypeOK
    - TurnRunsOnCommittedAccount
    - NeverRunsUnavailable
    - SwitchOnlyBetweenTurns
    - AtMostOnePending
    - StaleAnswerDropped
    - OnlyPersonChangesAccount
    - ScheduledFollowsAccount
    - Witness
  broke: []
  unchecked: []
---
# Run a chat on the account the person chose

A person can sign in to more than one account of an agent, for example a
personal Claude subscription and a work one
([the plan](../../../design/agent-accounts.md)). This page owns which account
one chat runs on: the chat's committed account, how the person moves the chat
to another account, why a turn is refused rather than run elsewhere, and what
a usage limit on one account offers. The gateway's account registry owns the
accounts themselves; this page only asks it whether an account is there and
signed in. This is a proposal: nothing here is built yet.

## The chat's account

Every chat has one committed account, `Conversation.account`, beside its agent
and model. A new chat takes its project's default account for that agent, or
`default` when the project names none. Only the person changes it, and only
with a switch. Nessa never moves a chat to another account on its own, not on
a usage limit and not when the account is signed out.

```mermaid
stateDiagram-v2
    [*] --> Idle: chat created on the project's default account
    Idle --> Running: send [account there and signed in] / launch on it
    Idle --> Refused: send [account removed or signed out]
    Refused --> Idle: person signs in or switches account
    Running --> Idle: turn ends, or its account signs out
    Running --> Blocked: usage limit on its account / scheduled row records it
    Blocked --> Running: continuation due [chat still on that account, signed in]
    Blocked --> Refused: continuation due [account removed or signed out]
    Blocked --> Pending: Continue with another account / switch + resend
    Idle --> Pending: switch [between turns, none pending] / pending row
    Pending --> Opening: next opening launches the requested account
    Pending --> Idle: requested account removed or signed out / not applied
    Opening --> Idle: answer for this version / commit account
    Opening --> Idle: no answer in time / not applied
    Idle --> Idle: answer for an older version / dropped
    class Idle waiting
    class Running working
    class Blocked waiting
    class Pending working
    class Opening working
    class Refused refused
```

## Who owns what

| Fact | Owner | Asks |
| --- | --- | --- |
| Which account the chat runs on | `Conversation.account`, changed only by a settled switch | nothing |
| Whether a switch happened | the chat's history (the handoff the opening saved) | the switch journal follows it |
| Which switch is pending and its version | the switch journal (`agent_switches`), one pending row per chat | the submission lock |
| Whether an account is there and signed in | the account registry and the agent's own login status | asked at every launch |
| When a blocked turn continues, and on which account | the scheduled continuation row | delivery goes through ordinary admission |

## Switching between turns

A switch is the existing handoff, widened from "another agent" to "another
agent or account". The request names agent, model and account, and is refused
when all three equal the chat's current ones. It is accepted only between
turns: no turn is running, waiting or owed after a restart, and no other switch
is pending. Today a second request while one is pending carries the pending one
on and answers `request_conflict`; that stays.

Each switch has a version: its request id. The handoff the opening saves is
made from that id, so the history says exactly which request it applied. The
switch writes one pending row and suspends the chat's agent. The next opening
of the chat runs the pending row's account, with the chat's history handed
over, because a new account folder has no native session to resume. When that
opening answers that the history holds this version's handoff, the switch
settles applied and the chat's account is committed.

An answer that names an older version is dropped: it neither settles the
pending switch nor commits an account. That happens when an opening was given
up (the switch settled not applied) but its agent answered later. Today the
gateway stops every agent of the requested switch before settling it not
applied, so a late save should not happen; the version check is the rule that
keeps the account right if one does.

## Refused before launch

A turn is admitted only when the chat's committed account exists and is signed
in. Otherwise it is refused before anything launches: `account_unavailable`
with an offer to pick another account when the account was removed, or the
sign-in card naming that account when it is signed out. The turn never runs on
another account, even one that is signed in. The same check runs for a
scheduled continuation and for the opening a switch makes.

Removing an account waits until nothing runs on it, the registry's rule. A
chat that sits on it keeps the account id and refuses its next turn. Signing
an account out fails a turn running on it; the next turn is refused until the
person signs in again or switches.

## Usage limits

When a turn hits its account's usage limit, the limit row names that account
and when it resets. With the person's continuation preference on, one
scheduled continuation row is written, and it records the account. The row
offers Continue with each other signed-in account of the same agent.

Choosing Continue with B is a switch to B plus a resend of the blocked words.
When the switch applies, the scheduled continuation is cancelled (the same
selection invalidation an agent switch commits today, before the switch is
marked applied), and the words are sent again on B. A switch made any other
way also cancels it. So a scheduled continuation never fires after the chat
moved off the account it was blocked on, and switching back later does not
bring it back. A continuation that is due while its own account is removed or
signed out is refused like any turn.

## Rules

- `TurnRunsOnCommittedAccount`: a running turn runs on the chat's committed
  account. This is the no-silent-fallback rule.
- `NeverRunsUnavailable`: a running turn's account is there and signed in.
- `SwitchOnlyBetweenTurns`: while a switch is pending, no turn runs.
- `AtMostOnePending`: a chat has at most one pending switch.
- `StaleAnswerDropped`: the switch the history last saved is the one the
  chat's account was committed from.
- `OnlyPersonChangesAccount`: the committed account is the one the person
  asked for in the switch that committed it, or the chat's first account.
- `ScheduledFollowsAccount`: an open scheduled continuation belongs to the
  chat's committed account, and a delivered one ran on the account it was
  blocked on.

## Scenario

One chat and two accounts, starting on the first. At most two switches, one
usage limit with the preference on, and at most one account signed out or
removed at a time. Openings can be given up and answer later. The default
account is not modelled; it behaves like any signed-in account except that it
cannot be removed. A turn owed after a restart is not modelled: the existing
switch already refuses it, and the model checks only a running turn.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Switch`: a switch arrives while a turn runs | `IdleOnly` | Accept a switch while a turn runs | `SwitchOnlyBetweenTurns` |
| `Switch`: a second switch arrives while one is pending | `OnePending` | Write a second switch while one is pending | `AtMostOnePending` |
| `Answer`: a given-up opening answers after a newer switch was written | `CheckVersion` | Settle the pending switch on any opening's answer, whatever version it names | `StaleAnswerDropped` |
| `Send`: the chat's account was signed out or removed | `AdmitChecksAccount` | Launch a turn without asking whether its account is there and signed in | `NeverRunsUnavailable` |
| `Send`: the chat's account cannot run but another account can | `Fallback` | Run a turn on another signed-in account when the chat's own cannot run | `TurnRunsOnCommittedAccount`, `ScheduledFollowsAccount` |
| `Limit`: the account hits its usage limit while another is signed in | `PersonPicks` | Move the chat to another signed-in account when a usage limit is hit | `OnlyPersonChangesAccount` |
| `Answer`: Continue with B applies while A's continuation is scheduled | `SwitchCancelsScheduled` | Leave the old account's scheduled continuation in place when a switch applies | `ScheduledFollowsAccount` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/conversation-account.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Accept a switch while a turn runs | `SwitchOnlyBetweenTurns` |
| Write a second switch while one is pending | `AtMostOnePending` |
| Settle the pending switch on any opening's answer, whatever version it names | `StaleAnswerDropped` |
| Launch a turn without asking whether its account is there and signed in | `NeverRunsUnavailable` |
| Run a turn on another signed-in account when the chat's own cannot run | `TurnRunsOnCommittedAccount`, `ScheduledFollowsAccount` |
| Move the chat to another signed-in account when a usage limit is hit | `OnlyPersonChangesAccount` |
| Leave the old account's scheduled continuation in place when a switch applies | `ScheduledFollowsAccount` |
| Witness: a switch applies between turns and the next turn runs on the new account | `Witness` |
| Witness: Continue with the other account after a limit moves the chat and cancels the scheduled continuation | `Witness` |
| Witness: an older switch's opening is still out when a newer switch applies | `Witness` |

The model checks the design, not code. Review was a separate critical pass by
the author, not an independent reviewer.

## Open questions for the plan

- The plan does not say what happens to a scheduled continuation whose account
  is removed or signed out before it is due. This page refuses it at delivery;
  cancelling it at removal is the other choice.
- The scheduled row's stale-work token (preference revision, history
  generation, agent and model) must also hold the account, or an account switch
  and back could be read as no change.
- The selection invalidation has two kinds today, model and agent. An account
  switch needs to use the agent kind or a new account kind.
