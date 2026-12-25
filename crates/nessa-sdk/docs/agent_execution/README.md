# Agent execution

How nessa-sdk works inside, for people who change it. To use it in a program of your own, read
[Embed an agent](../../../../docs/guides/embed-an-agent.md) instead.

The engine runs an external agent program through ports that the application owns. Domain
objects protect identities and transitions; adapters own provider translation, subprocesses and
delivery. A caller holds the handles (`Agent`, `Turn`, `Reviews` and the others). Behind them is
one runner, which only the engine can name, and these guides use its names:

| A caller's call | What it reaches in the engine |
| --- | --- |
| `AgentBuilder::open`, `Agent::open(AgentParts)` | `prepared`: load the session, no provider I/O |
| `start`, `start_after` | `authorize_attachment`, then `start_attachment` |
| `send` | `enqueue_with_notes` |
| `steer` | `steer` when the agent can take a message in, else `enqueue_steering` |
| `Turn::next` | the turn's own feed of saved observations |
| `Turn::stop` | `stop_turn`: a saved `StopAsked`, then a withdrawal or a cancel |
| `queue().list`, `reorder`, `remove` | `queued_messages`, `reorder_queued`, `remove_queued` |
| `reviews().choose`, `answer`, `withdraw` | `answer_permission`, `answer_question_known`, `cancel_permission` |
| `settings()` | `set_model`, `set_approval_mode`, `set_effort_level` |
| `recovery()` | `owed_messages`, `resume_message`, `decline_message`, `settle_known` |
| `close(how)` | `close_report(how)` |

| Guide | Responsibility |
| --- | --- |
| [Creation commands](commands.md) | Principal control receipts, original initialization attempts, recovery and host deletion authority |
| [Agent](agent.md) | Entry point, identity, model/operation capabilities, automatic storage, and UI flow |
| [Committed events](events.md) | Bounded semantic replay, stable cursors, adapter support and observation ownership |
| [Lifecycle](lifecycle.md) | Live sessions, execution boundaries, cleanup, and provider-context restoration |
| [Scheduling](scheduling.md) | FIFO follow-ups, boundary/native steering, withdrawal, idempotent retries, and retained evidence |
| [Hooks](hooks.md) | Typed before, permission-review, and after invocation callbacks, the bounded observation window, and failure semantics |
| [Permissions](permissions.md) | Offered choices, attribution, cancellation causes, and audit evidence |
| [Prompts](prompts.md) | Immutable system instructions, contribution provenance, and new user input |
| [Tools](tools.md) | Immutable sparse updates, observed snapshots, and review input |
| [Transport](transport.md) | ACP dispatch, framing, event delivery, limits, and process cleanup |
| [GenAI traces](traces.md) | Spans a turn records, and where the `nessa.*` attributes are defined |
| [Claude provider](../claude-acp.md) | Supported native profile, installation, composition, and live verification |
| [Codex provider](../codex-acp.md) | What is Codex's own: ordered session configuration, its read-only preset, and what that preset does not buy |
| [Opencode provider](../opencode-acp.md) | What is Opencode's own: a profile written from a recording, private process configuration, and the permission policy its launch pins |

## Composition and public modules

```text
host --> Agent --> SessionManager --> SessionStorageLease
           |-----> AgentProvider --> ProviderSession --> ACP adapter
           |-----> InvocationQueue --> invocation hooks
           |-----> native steering + optional subscribers
```

Arrows show calls. Agent owns invocation and controls. Composition injects the
provider, manager/storage, and required permission audit sink.
Application feature modules are `agents`, `subagents`, `providers`, `sessions`, `hooks`,
`executions`, `permissions`, `commands`, `tools`, and `traces`. Domain features retain their existing
live session, execution, tool, permission, and prompt boundaries, plus the subagent
lifetime graph. Gateway spawn, product protocol, and desktop relationship views are
not part of this SDK slice.

`ExecutionEvent` and `ExecutionUpdate` are application projections saved in session
snapshots before live publication; they are not domain events. `MessageChunk` is an immutable streamed fragment with a `MessageKind` (text or thought) and compact text storage;
a complete conversation message entity requires transcript identity and lifecycle
that this slice does not own.

See the [design index](../../../../docs/design/agent_execution/README.md) for
implemented ownership and separately labeled proposals. Start source review with
[SDK structure](../../README.md#ddd-layers).
