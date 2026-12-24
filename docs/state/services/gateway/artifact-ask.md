---
id: gateway-artifact-ask
title: Ask agent about an artifact
kind: statechart
status: implemented
parent: gateway
summary: A send or steer can name an artifact; the ask is kept on the turn as
  sent and rendered from what the chat lists each time the turn is given to the
  agent, which reads, lists comments and replies through its own tools.
sources:
  - crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/artifact_ask.rs
  - crates/nessa-agent-engine/src/agent_execution/sessions/manager.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/agent.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs
  - crates/nessa-acp/src/executions/prompt_content.rs
  - crates/nessa-conversation/src/application/service/publishing/artifact_reads.rs
  - crates/nessa-conversation/src/application/service/publishing/artifact_comments.rs
  - crates/nessa-conversation/src/application/service/publishing/artifacts.rs
  - crates/nessa-conversation/src/application/service/publishing/publish_file.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/artifacts.rs
  - crates/nessa-conversation/src/mcp_servers/artifact_tools.rs
  - src/desktop/workspace/ui/artifacts/artifact-document.tsx
  - src/desktop/workspace/ui/artifacts/artifact-comments.tsx
  - crates/nessa-gateway-sessions/src/sending/handlers.rs
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
sourceRevision: "c1968f862450edd853740b85230c2bc9b91b1b51"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactAsk.tla
  config: tla/services/gateway/ArtifactAsk.cfg
modelCheck:
  sourceRevision: "99b17d3764bbdfda4753ce4e3553c28a8bd570e6"
  checker: tlc-1.7.4
  date: 2026-12-22T14:00:56.400Z
  config: tla/services/gateway/ArtifactAsk.cfg
  modelDigest: 7833d8869e6d6e95767d2ed66a6900cf072e2019164bfb6e9a45fca70d2c33f4
  states: 426
  held:
    - AskedVersionShown
    - RenderedWhenGiven
    - PagesOneVersion
    - RepliesAreTheAgents
    - WritesFromLiveDelivery
    - LeaseIsCurrent
  broke: []
  unchecked: []
---
# Ask agent about an artifact

Ask agent sends a turn that names an artifact: its id, the version the person
was looking at, and optionally a quote or the comment thread they asked
from. The agent then works on it with its artifact tools.

```mermaid
stateDiagram-v2
    [*] --> Queued: send or steer with artifact / ask kept on the turn as sent
    Queued --> Running: turn given to the agent / render the ask from what the chat lists now
    Running --> Queued: restart / render again at the next delivery
    Running --> Running: list_artifacts, read_artifact, list_artifact_comments
    Running --> Running: reply_to_artifact_comment, edit_artifact naming the thread [this delivery's lease is live, store holds the thread]
    Running --> Ended: turn settles
    Ended --> [*]
```

- **The ask is stored, what it shows is not.** The turn's message keeps the
  ask exactly as sent (`artifact` on the saved user message and on the
  conversation view). Each time the turn is given to the agent, its first
  dispatch, a restart or a native steer, the agent's session reads the chat's
  records for that artifact under the session and tells the agent its name,
  media type and newest version, or that it was removed. A version published
  between the send and the delivery is the one the agent is told about.
- **Reading is paged by one version.** `read_artifact` without a version
  answers the newest and names it; the agent names that version for the next
  pages, so every page is of one version even when a newer one lands while
  it reads. Only a document or page is read, at most 8 MiB.
- **Finding an artifacts.** `list_artifacts` lists what the chat shows now,
  the most recently versioned first, each with its newest version and its
  open threads, so a later turn can find a document with no artifactId in
  the person's message. Its cursor is a place in that order (the newest
  version's time and the id), not a count.
- **Comments.** `list_artifact_comments` pages threads as `artifacts.listComments`
  does and trims replies to fit one answer, naming `earlier` for the rest; a
  thread whose own text and passage are too long for one answer has them cut
  short and is marked `cut`, so no thread hides the ones after it.
  `sessionId` with `before` pages older replies as `artifacts.listReplies` does.
- **Replies are the agent's.** `reply_to_artifact_comment` writes a reply
  whose author is the agent, for the person who started the turn, with the
  turn's execution, through B's write path, so caps, rate and tombstones
  hold. It is written under the session lock only while the turn's lease is
  still the chat's live lease (`lease_ended` otherwise) and the artifact is
  still listed.
- **Asking from a comment thread.** An ask may name a thread (the desktop's
  ways to send one, from a reply, the thread's "Ask agent to edit" box or by
  typing the agent's name, are plan item E's desktop phase). The send is
  refused `comment_target_gone` unless the comment store holds that thread
  on that artifact; a retry of a send already admitted is answered as it
  was. Each
  delivery opens a lease that a restart or the turn's end closes, and every
  write for the turn, a reply in the thread or an edit naming the thread as
  its cause, carries the lease of the delivery that made it. It lands under
  the session lock only while that lease is live (`lease_ended`) and the
  store holds the thread (`comment_target_gone`), so a process left from an
  earlier delivery writes nothing. An edit names the thread with
  `edit_artifact`'s `commentId`; the thread check runs in the transaction
  that records the version, under the session lock, and the new version records the
  thread (`commentId` on the version), which is where the thread's "Edited"
  rows are read from. The ask tells the agent to answer in the thread and keep
  its chat reply to one line, since the thread holds the answer. The
  thread's own life (replies, resolve, removal) is
  the artifact store's (ARTSTORE-016 to -019): a resolved thread still
  takes the agent's replies, a removed one takes none. Which turn runs next
  is the chat's turn queue; one turn answers one ask. What the desktop shows
  meanwhile is
  [Show the agent working on a thread](../desktop/workspace/artifact-thread-working.md).
- **Who may.** Reading and both listings are admitted as reading the chat's turns;
  replying and editing as publishing. Both run in report-started turns, which
  are not owner-initiated.

Status: built. The client's send field and the window's Ask agent are the
desktop phase's.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `AskedVersionShown` | The running turn is shown the version the person asked about. |
| `RenderedWhenGiven` | Each delivery renders the artifact as the chat lists it at that delivery. |
| `PagesOneVersion` | Every page of one read is of the version its first page answered. |
| `RepliesAreTheAgents` | The agent's replies are the agent's, for the person, from a running turn on a listed artifact. |
| `WritesFromLiveDelivery` | A reply or caused edit lands only from the turn's current, running delivery, into a thread the store still holds. |
| `LeaseIsCurrent` | The chat's live lease always belongs to the current delivery of a running turn. |

The negative controls are in
[artifact-ask.mjs](../../../../scripts/state-docs/probes/artifact-ask.mjs).
