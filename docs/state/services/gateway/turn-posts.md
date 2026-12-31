---
id: gateway-turn-posts
title: What a chat that shows only posts shows
kind: operation
status: implemented
sourceRevision: "2e29532259573b85be3371d3e26ee460a43db6a2"
parent: gateway
summary: A project's lead chat shows only what its agent posts with
  post_message, and works unseen the rest of the time. A turn the person wrote
  to that posts nothing after their message shows its last reply instead, so the
  person is not left without an answer, but for the one gap below.
sources:
  - docs/state/tla/services/gateway/TurnPosts.tla
  - crates/nessa-projection-core/src/posts.rs
  - crates/nessa-projection/src/posts.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/posts.rs
  - crates/nessa-conversation/src/application/service/sending/posts.rs
  - crates/nessa-agent-tools/src/post_tool.rs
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
  sourceRevision: "e99abbb89578ef5075e4ea07268bfee4513aec86"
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

A turn's posts always show, as do what the person wrote, a question that was
answered, why a turn failed and Nessa's notice of why it stopped one. Only another agent's message starts a
turn the person need not hear of: a thread's report, or what another chat's
agent sent. Every other turn answers for itself, also one an app, a plugin, an
event or a finished background task started. A turn sent again answers for the
one it goes on with. The reply is what the agent said since the person last
wrote, with the sentence it was in the middle of. When it said nothing since,
what it did since shows, after what it said before if it had not posted.

| What happened | What the person sees |
| --- | --- |
| They write, the agent posts | the post |
| They write, the agent only replies | the reply |
| The agent asks, they answer, the agent posts | the answered question, then the post |
| The agent posts, they write into the same turn, it only replies | the post, then the reply |
| The agent posts, they write into the same turn, it only calls tools | the post, then the calls |
| A report wakes the agent, it posts | the post |
| A report wakes the agent, it posts nothing | nothing |
| A turn fails | that it failed, and why |

A post and a message that went in at the same place have no order between
them, so the post is not taken as an answer. The worst case is a reply shown
beside a post that already said it.

Each post also keeps the last message sent into its turn before it. That tells
a call made again from the same words said after another message, and keeps a
message after the posts it followed when they share a place. A post that lands
before the chat list has the message that asked for it is written to the list
again after that message, so the list ends on the post. That second write is
made apart from the send, which never waits for it, and only happens
while that message is still the newest thing in the list, told by its time:
everything said in a chat has a later time than what was said before it.

One gap is left. A message goes in when the gateway takes it, a moment before
the agent reads it. A post the agent was already writing then counts as made
after it, so if the agent answers in its reply alone, that reply does not
show. The lead's job tells it to post when the person writes while it works.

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

Not modelled: the moment between a message going in and the agent reading it
(the gap above), a turn that goes on with an earlier one (it takes that one's
answer, `a_turn_that_goes_on_with_the_persons_answers_for_it`), and the limits
on a turn's posts. `PostedTurn::shows` is proved for every input by
`proof_post_002`. The negative controls are in
`scripts/state-docs/probes/turn-posts.mjs`.
