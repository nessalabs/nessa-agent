---
id: gateway-create-thread-first-message
title: Make a thread and send its first message in one call
kind: operation
status: implemented
sourceRevision: "5b8b1ce118ef076a841f692d6c6e42ecb167534d"
parent: gateway
summary: An agent's create_thread makes a thread and sends it the work the
  caller hands it, as its first turn. Retries under one requestId reach one
  thread and one first turn; a send cut off is settled from the thread's
  history, as the issue brief relay settles its sends; a thread made whose first
  message could not be sent is named in the answer, with how to finish.
sources:
  - docs/state/tla/services/gateway/CreateThreadFirstMessage.tla
  - crates/nessa-conversation/src/mcp_servers/conversation_tools.rs
  - crates/nessa-conversation/src/application/service/sending/submission_settlement.rs
  - crates/nessa-conversation/src/application/service/creating/owned_threads.rs
  - crates/nessa-server/src/composition/issue_briefs.rs
model:
  spec: tla/services/gateway/CreateThreadFirstMessage.tla
  config: tla/services/gateway/CreateThreadFirstMessage.cfg
  steps:
    Create: The call makes the request's thread, finds the one already made, or is
      refused before anything is saved; a call from a later turn that finds the
      thread made answers from the thread's history.
    Submit: The first message is sent under the request named by the call's request
      and its generation; a request already answered answers the same, and
      refuses another text or other attached words.
    Settle: A taken send is sent; one not settled is unconfirmed; a spent one is
      sent if its turn is in the thread's history, otherwise the call moves to
      the next generation.
    Crash: The gateway restarts; every call in flight ends and the stores keep what
      they saved.
    Retry: The agent calls again with the same requestId and arguments.
    CreatorSends: The caller, told the thread, sends it its next message.
diagramLinks: {}
modelCheck:
  sourceRevision: "5b8b1ce118ef076a841f692d6c6e42ecb167534d"
  checker: tlc-1.7.4
  date: 2026-12-15T02:04:47.377Z
  config: tla/services/gateway/CreateThreadFirstMessage.cfg
  modelDigest: 7f943b34108efe35b825b823eece57ba13ef3c3423fd7191fe082e4d650b9460
  states: 1418
  held:
    - TypeOK
    - FirstMessageOnce
    - TruthfulAnswer
    - NoMessageWithoutThread
    - FirstComesBeforeTheCallersNext
  broke: []
  unchecked: []
---
# Make a thread and send its first message in one call

`create_thread` is how an agent hands work to a new thread. It takes the
work as a required `message`: the call makes the thread and sends that
message as its first turn, so a thread an agent starts is never left with
nothing to do, and the agent makes one tool call instead of two. This page
owns what that call guarantees across retries, races and a gateway restart.
Which access the thread starts at is
[Start a thread at an asked access](create-thread-access.md).

## Who owns what

- **The SDK's spawn record**, keyed by the creation request, owns whether
  the request's thread was made (`ConversationService::creation_spawned`,
  which both the access admission and the thread limit read). The thread's id is derived from the caller's
  request, so a second call under the same `requestId` finds the same thread.
- **The thread's command store** owns each send's answer. The first message
  goes under a turn id and request derived from the caller's request and a
  *generation*; a send under a request it already answered answers the same,
  and refuses a different text as `request_reused`.
- **The thread's history** owns whether the first message's turn is on
  record. A send cut off after its attempt was saved is *spent*: it answers
  the same forever and never says whether its turn is there. The call reads
  the history ([`settle_submission`](../../../../crates/nessa-conversation/src/application/service/sending/submission_settlement.rs)),
  the same rule the [issue brief relay](issue-lead-brief.md) settles its
  sends by. A turn there is sent; none moves the call to the next
  generation, a new request and turn id, which a retry reaches in the same
  order.

The message is checked by the rule every submission is held to before the
thread is made, so a message no thread could take makes no empty thread.

## One call

```mermaid
sequenceDiagram
    participant A as Agent turn
    participant T as create_thread
    participant S as Creation store
    participant C as New thread
    A->>T: create_thread {message, requestId}
    T->>T: check the message
    T->>T: admit the source turn (access policy)
    T->>S: make the thread for requestId
    S-->>T: made, or the one made before
    T->>C: first message, request first-0
    C-->>T: taken
    T-->>A: sessionId, turnId, reportsBack
    C-->>A: report when the turn ends
```

## The first message's states

```mermaid
stateDiagram-v2
    [*] --> Checked: message is one a thread can take
    [*] --> Refused: message refused / nothing made
    Checked --> Made: thread made or found for requestId
    Checked --> Refused: creation refused / nothing made
    Made --> Sending: send under generation g
    Sending --> Sent: taken, or spent with its turn on record
    Sending --> Sending: spent with no turn / next generation
    Sending --> Unconfirmed: not settled, or spent past the last generation / sessionId and requestId in the answer
    Sending --> Gone: the thread is gone / nothing sent
    Sending --> Conflict: same requestId, other text or attached words
    Unconfirmed --> Made: retry in the same turn, same requestId
    Checked --> Earlier: requestId made its thread in an earlier turn or with other arguments / history read
    Checked --> Refused: requestId was used by a creation that made no thread / request_reused
    Sent --> [*]
```

| Answer | What is true | What the caller can do |
| --- | --- | --- |
| `sessionId`, `turnId` | the thread exists and its first message is on record | wait with `subscribe`, or end the turn and the report wakes it |
| `first_message_not_sent: …` (not confirmed) | the thread exists; whether this call's first message is on record is not known (refused before a save, or the history could not be read) | in the same turn, call again with the same `requestId` and message, or `close_thread` it |
| `command_unconfirmed` inside `first_message_not_sent` | every generation up to `LAST_FIRST_GENERATION` (in `conversation_tools.rs`) was spent without a turn on record | call again in the same turn; the retry reads the same history |
| `first_message_not_sent: session_not_found` | the thread is gone; nothing was sent | nothing to retry |
| `request_reused` (another first message) | the same `requestId` was used for another text or other attached words, which the answer says is or is not on record | use a new `requestId`, or `send_message` the thread |
| `request_reused` (earlier turn or other arguments) | the `requestId` made its thread in an earlier turn or with other arguments; the answer names the thread and whether a first message is on record, read from its history | use a new `requestId`, or `send_message` the thread |
| `request_reused` (made no thread) | the `requestId` was used by a creation that made no thread | use a new `requestId` |
| any other refusal | nothing was made | fix what it names |

A gateway restart ends the call and the agent's turn with it. What the
stores saved stays. The SDK binds a request's thread to the turn that made
it (`OwnershipError::RequestConflict`), so a retry from a later turn makes
and sends nothing: it answers `request_reused` with the thread and whether
its first message is on record, and the agent finishes with `send_message`
or `close_thread`. Without
a `requestId` the call's own id names the request, so a retry is a new
thread; the description asks for a `requestId` for that reason.

If the agent is not signed in or not installed, nothing differs from
`send_message`: the turn is saved, fails with the sign-in card in the new
thread, and its report reaches the caller.

## Ordering

After a sent answer, the caller's own next message to the thread lands
after the first one. An unconfirmed answer also names the thread, so a
caller that sends to it before retrying `create_thread` may land ahead of
the first message; the description tells it to retry first. The person may open the
new thread and type before the first message lands; their message queues
first and the first message queues behind it, once. A thread is named by its
first message, which is the person's in that case.

## What the model checks

[`CreateThreadFirstMessage.tla`](../../tla/services/gateway/CreateThreadFirstMessage.tla)
has two calls under one `requestId`, with the same or another text, one fault
(an unsettled answer, a spent answer with or without its turn, or a refused
creation), one restart and one retry each. A retry after the restart runs in
a later turn; a retry after an answer may run in the same turn or a later
one.

- `FirstMessageOnce`: the first message is on record at most once, however
  the calls retry or race.
- `TruthfulAnswer`: a sent answer means that call's text is on record, and
  a conflict's or a later turn's answer says truly whether a first message
  is, under any generation.
- `NoMessageWithoutThread`: a first message only where the thread was made.
- `FirstComesBeforeTheCallersNext`: after a sent answer, the caller's next
  message lands after the first one.

Not modelled: the person's own message in the new thread (it only queues;
no rule here reads it); calls with no `requestId` (each is its own
request, so none can collide); a thread deleted meanwhile (answered
`session_not_found`, nothing sent); and a same-turn retry with other
arguments, which the SDK refuses as it refuses a later turn's. The access the thread starts at is the
[access model](create-thread-access.md)'s. The negative controls are in
`scripts/state-docs/probes/create-thread.mjs`.
