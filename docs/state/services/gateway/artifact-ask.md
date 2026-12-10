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
  - crates/nessa-sdk/src/domain/agent_execution/prompts/value_objects/artifact_ask.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/agent.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/scheduling.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/prompt_content.rs
  - crates/nessa-conversation/src/application/service/artifact_reads.rs
  - crates/nessa-conversation/src/application/service/artifact_comments.rs
  - crates/nessa-conversation/src/mcp_servers/artifact_tools.rs
  - crates/nessa-gateway/src/product/conversation.rs
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
sourceRevision: "dde4c96ede309f26b19b0950f097c85ac30dd9c4"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactAsk.tla
  config: tla/services/gateway/ArtifactAsk.cfg
modelCheck:
  sourceRevision: "dde4c96ede309f26b19b0950f097c85ac30dd9c4"
  checker: tlc-1.7.4
  date: 2026-12-10T12:50:17.251Z
  config: tla/services/gateway/ArtifactAsk.cfg
  modelDigest: edcb133723cf2e2e0d49be6868146c4dc0269ab3a0fb298e028cce3bdadccae2
  states: 792
  held:
    - AskedVersionShown
    - RenderedWhenGiven
    - PagesOneVersion
    - RepliesAreTheAgents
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
    Running --> Running: read_artifact, list_artifact_comments, reply_to_artifact_comment, edit_artifact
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
- **Comments.** `list_artifact_comments` pages threads as `artifact.comments`
  does and trims replies to fit one answer, naming `earlier` for the rest; a
  thread whose own text and passage are too long for one answer has them cut
  short and is marked `cut`, so no thread hides the ones after it.
  `threadId` with `before` pages older replies as `artifact.replies` does.
- **Replies are the agent's.** `reply_to_artifact_comment` writes a reply
  whose author is the agent, for the person who started the turn, with the
  turn's execution, through B's write path, so caps, rate and tombstones
  hold. It is written under the session lock only while the turn's lease is
  still the chat's live lease (`lease_ended` otherwise) and the artifact is
  still listed.
- **Who may.** Reading and listing are admitted as reading the chat's turns;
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

The negative controls are in
[artifact-ask.mjs](../../../../scripts/state-docs/probes/artifact-ask.mjs).
