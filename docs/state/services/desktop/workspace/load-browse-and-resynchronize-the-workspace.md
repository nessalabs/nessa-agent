---
id: "desktop-workspace-load-browse-and-resynchronize-the-workspace"
title: "load, browse, and resynchronize the workspace"
kind: "statechart"
status: "mixed"
summary: "The desktop loads a workspace source and uses it to show sessions and
  summaries."
parent: "desktop-workspace"
sources:
  - "src/desktop/workspace/application/ports.ts"
  - "src/desktop/dependencies.ts"
  - "src/desktop/workspace/ui/layouts/workspace-shell.tsx"
  - "src/desktop/workspace/ui/layouts/use-workspace-window.ts"
  - "src/desktop/workspace/adapters/store/commands.ts"
  - "src/desktop/workspace/adapters/store/index-commands.ts"
  - "src/desktop/workspace/adapters/store/effects.ts"
  - "src/desktop/workspace/application/usecases/updates.ts"
  - "src/desktop/workspace/adapters/gateway/gateway-source.ts"
  - "src/desktop/workspace/adapters/gateway/gateway-views.ts"
  - "src/desktop/workspace/application/workspace-state.ts"
  - "src/desktop/issues/ui/lead-choice.ts"
  - "src/desktop/workspace/application/usecases/panes.ts"
  - "src/desktop/workspace/adapters/store/place-commands.ts"
  - "src/desktop/workspace/adapters/store/channel-commands.ts"
  - "src/desktop/workspace/adapters/gateway/channel-gateway.ts"
  - "src/desktop/workspace/model/project-join.ts"
  - "src/desktop/workspace/model/retention.ts"
  - "src/desktop/workspace/application/usecases/updates.test.ts"
  - "src/desktop/workspace/adapters/store/commands.test.ts"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.tla
  config: tla/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:52.535Z
  config: tla/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.cfg
  modelDigest: be51bb64f77de58c56e3255660a4d176d275706d09095cacffffca00d8c896e3
  states: 16
  held:
    - RemovalFence
    - RevisionBound
  broke: []
  unchecked: []
---
# load, browse, and resynchronize the workspace

The desktop loads a workspace source and uses it to show sessions and summaries. Refreshing replaces those summaries while preserving valid local selections.

When the source removes a visible session, its pane closes. The last pane
shows a new draft if a current channel permits one; otherwise it clears.

The selected [connection mode](README.md#connection-modes) supplies gateway data, a seeded workspace, or an in-memory sample. Some preferences persist, but the complete arrangement of panes does not. Losing a local view is different from deleting a server conversation.

```mermaid
stateDiagram-v2
    [*] --> Loading
    Loading --> Ready: indexLoaded [usable read]
    Loading --> Failed: indexFailed
    Failed --> Loading: indexRequested / Try Again
    Ready --> Ready: Newer summary or transcript replacement / apply
    Ready --> Ready: Older or contradictory replacement / ignore
    Ready --> Ready: Resync / ask index and shown transcripts
    Ready --> Ready: Index resync fails / preserve open workspace
    note right of Ready
        Reads and subscription overlap; revisions decide.
        Read identity records updates that overtook it.
        Removal tombstones prevent stale reappearance.
        Transcript failure waits for explicit retry.
    end note
```

## Where a new session starts

The gateway owns which agent a conversation runs on when nothing names one:
its config's `agents.selected`, or its one configured agent. `agents.list`
names it as `defaultAgent`, always one of its `agents`, and the client
refuses a catalog where it is not. Each read of the channels also reads
`agents.list`, inside the same live read, and the default channel carries
that agent's default model as its `defaults`. The window does not guess from
which agent first-run setup offers while the gateway's answer is known.

- A draft holds a model only once one is picked for it (the person's pick,
  or a model its caller names). Until then it starts on its channel's
  defaults as they are when it is shown or sent (`draftModel`), so a later
  read of the channels moves an untouched draft too. A first message that
  is discarded before the gateway began the chat goes back to a draft that
  holds only the pick it had, if any.
- A cloud twin starts on its root's defaults, else on the default of the
  gateway it is made on (`gatewayStartsOn`). With neither known, as for a box
  whose index has not been read yet, the twin step fails and Try again makes
  it once the box's index has been read.
- A draft opened in place of a session (its pane closed, or it was taken
  out) keeps that session's model only when the channel's gateway runs that
  model's agent (`channelRuns`); else it follows the channel's default. A
  project whose home is a cloud twin the window holds says that twin's
  `agents` and defaults (`joinProjects`), so drafts and lead choices read the
  gateway its new sessions start on. A channel never starts on a default
  whose agent its gateway does not run (`channelStartsOn`).
- An `agents.list` answer that arrives after its read was let go is dropped.
- The window has no index from a gateway until it has read that gateway's
  `agents.list` once: a first read that fails fails the index read, and the
  source owes an index (`indexOwed`, kept apart from the stream's `gap`), so
  its retry clock says resync and the window reads the index again with no
  one asking. A later `agents.list` that fails keeps the catalog last read;
  the channels are still listed. Rows said before the first answer are said
  again once the default model is known.
- A channel starts on the model the gateway names for it (for the default
  channel, its default agent's default model) as the window's catalogue lists
  it for that agent, else on the first other model the gateway says that
  agent runs that the catalogue lists (`agentStartsOn`). A model id matched
  under another agent never counts. A gateway channel with no such model has
  no default, and no new session, project or cloud twin starts from it on a
  guess: the window's own default (`defaultModel`) is only for a channel whose
  source says nothing of the agents it runs. A channel the gateway answers
  when it is made, placed or switched is read with the gateway's catalog,
  read then if none was; one read without it runs no agent the window knows
  until the next index.
- Every gateway channel carries `agents`: each agent its gateway runs, on the
  model a new session on it starts on. A new project on a gateway starts on
  that gateway's default channel's model (`gatewayStartsOn`), and none opens
  while the window holds none of that gateway's channels, or holds them but
  not its default channel.
- The issue lead choices (New task, Hand it to an agent) are the project's
  `agents`, the agent its channel starts on (`channelStartsOn`) first on that
  model; a source that says no `agents` offers the catalogue's. The New task
  choice follows the project until the person picks an agent or
  "Nobody yet".
- New projects start on the model the gateway's default channel starts on,
  and a row the window has not read yet is labelled with it.

Checked by AGENTSEL-011: the gateway source's tests (every sequence of three
reads, each answered, lost or unlisted), the first-index test, the lead
choice tests, and the eval story `agentsel-home-composer-runs-on-gateway-default`.

## Further reading

[Source](../../../../../src/desktop/workspace/application/ports.ts) · [Related source](../../../../../src/desktop/dependencies.ts) · [Related tests](../../../../../src/desktop/workspace/application/usecases/updates.test.ts)

## Bounded rule model

One session and three source revisions explore streamed/read summaries, remembered removal and later reappearance. A stale read cannot resurrect removal. Index read outrunning, bounded transcript retention, local optimistic sends and connection modes remain separate owner contracts, not claims made by this small model. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
