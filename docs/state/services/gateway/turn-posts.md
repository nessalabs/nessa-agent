---
id: gateway-turn-posts
title: What a chat that shows only posts shows
kind: operation
status: implemented
sourceRevision: "3841b63974c13422bed273b6ed1329993a9692e9"
parent: gateway
summary: A project's lead chat shows only what its agent posts with
  post_message, and works unseen the rest of the time. A turn the person wrote
  to that posts nothing after their message shows its last reply instead, so the
  person is never left without an answer.
sources:
  - docs/state/tla/services/gateway/TurnPosts.tla
  - crates/nessa-projection-core/src/posts.rs
  - crates/nessa-projection/src/posts.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/posts.rs
  - crates/nessa-conversation/src/application/service/sending/posts.rs
  - crates/nessa-conversation/src/mcp_servers/post_tool.rs
model:
  spec: tla/services/gateway/TurnPosts.tla
  config: tla/services/gateway/TurnPosts.cfg
  steps:
    Woken: A report or another chat's message starts a turn.
    Writes: The person writes, and their message is a turn of its own.
    WritesInto: The person writes, and their message goes into the running turn.
    Start: The queued turn runs.
    Works: The agent writes text or calls a tool; the turn is one step further.
    Posts: The agent posts; the post is saved at the place the turn has reached.
    Tells: The agent is told that the post shows.
    Ends: The turn is done, stopped or failed.
    Crash: The gateway restarts; the running turn ends as failed and what was saved
      stays.
diagramLinks: {}
modelCheck:
  sourceRevision: "3841b63974c13422bed273b6ed1329993a9692e9"
  checker: tlc-1.7.4
  date: 2026-12-25T23:49:00.331Z
  config: tla/services/gateway/TurnPosts.cfg
  modelDigest: 4b27f9bdbddb6f00f8e41b0da3ccbb7ffc964c00c2e742f5eaf77b626b263335
  states: 399
  held:
    - TypeOK
    - ThePersonIsAnswered
    - BackgroundIsSilent
    - ToldIsSaved
    - EndedIsNotWorking
  broke: []
  unchecked: []
---
# What a chat that shows only posts shows

An agent that runs a project does much that the person need not read: it takes
in reports, checks on threads and hands out work. Its chat shows only the
messages it posts. The rules are in
[posts](../../../../design/features/agents/posts.md).

## Who owns what

- **The chat's history** owns whether it shows only posts
  (`SessionSnapshot::posts`: `None` shows everything). It is set when the chat
  is first opened and never after its first turn, so no turn changes how it
  shows.
- **The chat's history** also owns each post: the turn that made it, how many
  events that turn had, and the text.
- **`PostedTurn::shows`** decides what a turn shows, from the history alone.
  Nothing about it is saved.
- **The view** (`PostedTurns::cut_view`) is where the rest is left out, so the
  Mac app, the phone and a plugin all read the same chat.

## One post

```mermaid
sequenceDiagram
    participant A as Agent turn
    participant T as post_message
    participant H as Chat's history
    participant V as View
    participant P as Person
    A->>T: post_message {text}
    T->>T: check the text, admit the turn (access policy)
    T->>H: Post {turn, afterEvents, text}
    H-->>T: saved
    H-->>V: history changed
    V-->>P: the post, as a message
    T-->>A: posted
```

## What a turn shows

```mermaid
stateDiagram-v2
    [*] --> Working: running or waiting
    Working --> Posts: ended / it posted after the person's last message, or the person wrote nothing to it
    Working --> Reply: ended / the person wrote and no post came after
    Posts --> [*]
    Reply --> [*]
```

A turn's posts always show, as does why it failed and what the person wrote. A
message is the person's when they, an app or a plugin sent it. A turn sent
again after a restart or a usage limit answers for the one it goes on with. A
turn the person wrote to that said and posted nothing shows what it did.

| What happened | What the person sees |
| --- | --- |
| They write, the agent posts | the post |
| They write, the agent only replies | the reply |
| The agent posts, they write into the same turn, it only replies | the post, then the reply |
| A report wakes the agent, it posts | the post |
| A report wakes the agent, it posts nothing | nothing |
| A turn fails | that it failed, and why |

A post and a message that went in at the same place have no order between
them, so the post is not taken as an answer. The worst case is a reply shown
beside a post that already said it.

## What the model checks

[`TurnPosts.tla`](../../tla/services/gateway/TurnPosts.tla) follows one
turn, as what a turn shows depends on that turn alone: two messages from the
person, a post at any place and a restart at any point. It keeps the place of the last message and the last post alone, as the
decision reads no other.

- `ThePersonIsAnswered`: a turn the person wrote to ends with a post made
  after their last message, or shows its reply.
- `BackgroundIsSilent`: a turn nobody wrote to shows nothing but its posts.
- `ToldIsSaved`: what the agent was told shows is saved.
- `EndedIsNotWorking`: an ended turn never looks like one at work.

Not modelled: a turn that goes on with an earlier one (it takes that one's
answer, `a_turn_that_goes_on_with_the_persons_answers_for_it`), and the limits
on a turn's posts. `PostedTurn::shows` is proved for every input by
`proof_post_002`. The negative controls are in
`scripts/state-docs/probes/turn-posts.mjs`.
