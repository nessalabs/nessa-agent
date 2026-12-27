---
id: gateway-sandbox-mcp-channels
title: "MCP stand-ins of a sandbox turn are served through the run's channels"
kind: statechart
status: proposed
parent: gateway
summary: "A turn that runs in a team chat's sandbox reaches the gateway's MCP
  servers through stand-ins that connect to the runner. The runner gives each
  one a channel of the turn's run; the leader's run table holds the channel and
  the gateway's relay serves it as it serves a local stand-in. A channel is
  served only for the live run it belongs to and only under a grant of that
  run's chat, a run holds a bounded number of them, they end with the run, and a
  stand-in the leader does not serve is told to close."
sources:
  - docs/state/tla/services/gateway/SandboxMcpChannels.tla
  - crates/nessa-sandbox/src/domain/runs.rs
  - crates/nessa-sandbox-host/src/sandbox_runner/runs.rs
  - crates/nessa-conversation-local/src/mcp_servers/infrastructure/relay.rs
  - crates/nessa-sandbox-runner/src/bin/nessa-mcp-stand-in.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxMcpChannels.tla
  config: tla/services/gateway/SandboxMcpChannels.cfg
  steps:
    Connect: "A stand-in of the turn connects to the runner with a grant: the runner
      names its channel to the leader and the stand-in's hello follows as
      bytes."
    Drop: "The runner's connection drops: what was on its way either way is lost.
      The runner dials again and replays the bytes of every stand-in the leader
      does not serve. It does not say opened again."
    Adopt: "The runner is adopted again. It closes every stand-in the leader never
      answered, and the leader sends the closes of channels it closed while it
      could not send."
    Opened: "The opened frame reaches the leader: an admitted channel is held by the
      run table and served by the relay under a grant of the run's chat;
      anything else is told to close."
    Bytes: "Stand-in bytes reach the leader: fed to the server of a served channel,
      answered with a close on a channel the run table does not hold open."
    RelayEnds: "The relay's session ends: refused later, or its server ended."
    Close: "The close reaches the runner, which closes the stand-in's socket."
    Leave: "The stand-in leaves by itself and the runner says its channel closed."
    RunEnds: "The run ends in the leader's table: its channels end with it."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T16:54:38.059Z
  config: tla/services/gateway/SandboxMcpChannels.cfg
  modelDigest: 30e3b16f48a33d7dd9637b87880f16297b4acb59307490ff56d09b2f74da6e3d
  states: 922
  held:
    - TypeOK
    - ServedOnlyInLiveRun
    - OnlyOwnChatServed
    - ChannelsBounded
    - NoStrandedStandIn
    - Witness
  broke: []
  unchecked: []
---
# MCP stand-ins of a sandbox turn are served through the run's channels

A harness on this machine reaches the gateway's MCP servers through
stand-ins: small programs that connect to the gateway's relay socket, say
which server they stand for and which grant they hold, and then copy bytes
(`crates/nessa-conversation-local/src/mcp_servers/infrastructure/relay.rs`). A harness in a sandbox cannot reach that
socket. Its stand-ins connect to the runner's socket instead, and the bytes
travel over the runner's one connection to the leader.

```mermaid
sequenceDiagram
  participant H as Harness in the sandbox
  participant S as Stand-in
  participant R as Runner
  participant T as Leader run table
  participant G as Gateway relay
  H->>S: start with server, digest and grant
  S->>R: connect and name the server
  R->>T: mcpOpened on a new channel of the run
  S->>R: relay hello, then MCP bytes
  R->>T: output on that channel
  T->>G: the channel as one stand-in connection
  G->>G: admit as a local stand-in, bound to the run's chat
  G-->>S: accepted, then answers, back over the channel
```

The pieces and who owns each fact:

- **The runner** owns which turn a stand-in belongs to. It reads the uid of
  the process that connected, finds that uid's live turn, and gives the
  stand-in the next channel of that run (`mcp:0`, `mcp:1`, ...). It never
  reads the grant.
- **The leader's run table** (`RunTable`) owns the channels of a run, as it
  owns the run. It holds a channel only when the opened frame names a run
  that is live at the entry's command epoch, on the connection it adopted. It
  holds at most `MAX_MCP_CHANNELS` per run. Each channel has its own numbered
  output and its own unacknowledged input, exactly like the run's agent
  stream. When the run ends, every channel ends in the same step.
- **The gateway's relay** (`Relay`) owns admission, as it does locally: the
  grant says whose stand-in it is, the digest says the server is still
  configured that way, a team chat reaches only its profile's connectors, and
  every call there is checked by `connector.use` on the session. One thing is
  added for a sandbox: the grant must be the grant of the chat whose run the
  channel belongs to, and the hello must name the server the runner named.

Rules the model checks:

- `ServedOnlyInLiveRun`: a server is reached only through a channel of a run
  that is live. An opened frame that arrives after its run ended is refused,
  and a run's end closes its channels.
- `OnlyOwnChatServed`: a server is reached only under a grant of the run's
  own chat. A grant that leaked from another chat is useless in this sandbox.
- `ChannelsBounded`: a run holds at most the cap. One more is told to close.
- `NoStrandedStandIn`: a connected stand-in the leader does not serve always
  has a frame on its way that ends it, or the runner is reconnecting and
  will end it when it is adopted again. The runner sends the opened frame
  once, so a dropped connection can lose it. The runner is the one that knows
  which stand-ins exist, so it settles this itself: when it is adopted again
  it closes every stand-in the leader never answered. The stand-in exits and
  the harness reports the server as closed instead of waiting for ever.

## Checked in code

- `crates/nessa-sandbox/tests/run_table_channels.rs`: a channel opens only for a live turn
  at its epoch, the cap, bytes on an unknown channel answered with a close,
  channels closed at the run's end, per-channel resend after a re-adopt.
- `crates/nessa-conversation-local/tests/mcp_servers/`: a stand-in bound to a chat
  is refused under another chat's grant and under another server's name.
- `crates/nessa-sandbox-host/tests/sandbox_runner/runs.rs`: a channel is served
  for its run's chat and ends when either side ends; a gateway that serves no
  MCP maps no stand-in and closes what opens.
- Eval story `verification/eval/enterprise/stories/sandbox-mcp-and-background.ts`: two turns in a sandbox each call tools of the
  test MCP server through the runner, the gateway keeps every call with its
  status, and the window shows the agent's answer.

## A writer that waits for room

The gateway side of a channel stops writing when the runner has not
acknowledged 4 MiB of its bytes, and waits. What it waits for is "the answer
to my next write may have changed", not "an acknowledgement arrived": the
channel's end, the stand-in leaving and the run's end wake it too, and it
then finds the channel gone and stops. This holds for the agent's own stream
as well.

## A stand-in the leader never answered

A runner that dials again replays its unacknowledged bytes before it says it
is adopted, and until then the leader may not send it run frames. The leader
keeps no memory of channels it does not hold, so it cannot owe them a close.
The runner can: it marks a stand-in channel as answered at the first input,
acknowledgement or close the leader sends for it. When it is adopted again
at the same epoch, it closes every open stand-in channel that was never
answered, drops the bytes it kept for it, and replays nothing for it. The
cost is that a stand-in that connected in the instant before the drop is
closed even if the leader did hear of it: the leader then sees the channel
close and ends its session, and the agent sees that server as closed.

A channel the leader does hold remembers its own close in its stream and the
leader sends it again after adoption.

## A close that comes straight back

The runner names a channel to the leader and tells the stand-in's socket
which channel it got in the same step. The leader's answer can be a close
(the cap, a gateway that serves no MCP), and nothing says the socket's own
task runs before that close comes back. So the socket's writer is registered
under its channel in the step that names the channel, not by the socket's
task afterwards: a close that arrives at any later moment finds it.

## What a channel's end settles

A channel carries two counts besides its bytes: the gateway's writer that
may be waiting for room, and the runner's count of bytes the leader has not
acknowledged, which is shared by the whole run and kills the run past 4 MiB.
Both are settled when the channel ends, each by its owner:

- The gateway wakes the writer at every step that can change the answer to
  its next write (see above).
- The runner owns its count, so it never waits for the leader to free a
  stand-in's bytes. It drops what it kept for a stand-in channel, and stops
  counting it, when the stand-in leaves, when the leader closes the channel,
  and when it closes a stand-in the leader never answered. Only an open
  stand-in the leader is serving counts, and those bytes are acknowledged as
  the relay reads them.

So stand-ins that come and go cannot use up the run's budget, and no
acknowledgement the leader sends once has to arrive. The cost: if the
connection drops just as a stand-in leaves, bytes it sent last that had not
reached the leader are not replayed. The stand-in is gone, so nothing waits
for their answer.

## What the agent's input waits for

When a chat's next turn is bound, the run table holds the agent's own input
until the last turn's model token is revoked at the egress (the turn token
rules own that wait) and until the chat's allow set was sent again
([sandbox-egress-refresh](sandbox-egress-refresh.md)). A stand-in channel
waits for neither. The agent process and its MCP servers outlive one turn, so
a channel can be opened, written to and closed while those are still on
their way, and a re-adopt in that window sends the channel's kept input again
while the agent's input stays held.
`a_channel_does_not_wait_for_what_the_agents_input_waits_for` checks this.

## Which servers a sandbox chat is offered

The list of MCP servers a chat's agent is given belongs to the server's
`StandIns::servers_for`, which answers per chat: a team chat is not offered
a server that only a person may use. A hosted open asks that owner for its
own chat, at the open, and then maps each command through the host's relay
(`AcpConfig::on_host` keeps the source and the relay, it keeps no list of
its own). An open that read one list for every chat offered a team chat a
person's server, the relay refused the stand-in, and the chat never
opened. Checked by
`a_hosted_open_is_offered_what_the_source_says_for_its_session` and by the
`sandboxEgress` stress step, whose chat is a team chat in a sandbox.

## Where the stand-in program is

The agent protocol takes only an absolute command for an MCP server, and the
gateway writes that command, so the gateway has to know where the stand-in
is inside the sandbox. In a sandbox image it is always
`/opt/nessa/bin/nessa-mcp-stand-in` (`nessa_protocol::mcp_stand_in::IMAGE_PATH`,
the same constant the runner's image check reads). The `local-process`
provider has no image: there the stand-in is the file beside
`NESSA_SANDBOX_RUNNER`, or the absolute path in `NESSA_SANDBOX_MCP_STAND_IN`
when the runner is started through a wrapper, as the stress helper does.

A helper finds the runner's sockets from `NESSA_RUNNER_ROOT`. Outside an
image the socket folder is named by a digest of that root, so the runner and
its helpers read the root by its path components: a trailing slash names the
same root.

| Probe | Expected to break |
| --- | --- |
| Hold a channel whose opened frame arrives after its run ended | `ServedOnlyInLiveRun` |
| Leave a run's channels served when the run ends | `ServedOnlyInLiveRun` |
| Hold every channel a turn opens | `ChannelsBounded` |
| Keep a stand-in the leader never answered when the runner is adopted again | `NoStrandedStandIn` |
| Serve a stand-in under any live grant, whatever chat it belongs to | `OnlyOwnChatServed` |
| Witness: a stand-in is served | `Witness` |
| Witness: a second stand-in is served after the first one left | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Opened`: an opened frame reaches the leader after its run ended | `OpenOnlyLiveRun` | Hold a channel whose opened frame arrives after its run ended | `ServedOnlyInLiveRun` |
| `RunEnds`: the run ends with stand-ins still connected | `CloseWithRun` | Leave a run's channels served when the run ends | `ServedOnlyInLiveRun` |
| `Connect`: a turn starts stand-in after stand-in | `CapChannels` | Hold every channel a turn opens | `ChannelsBounded` |
| `Drop`: the connection drops with the opened frame on it, and the replayed bytes arrive when the leader may not send | `SettleUnanswered` | Keep a stand-in the leader never answered when the runner is adopted again | `NoStrandedStandIn` |
| `Connect`: a process in the sandbox presents another chat's grant | `BoundToChat` | Serve a stand-in under any live grant, whatever chat it belongs to | `OnlyOwnChatServed` |

## What the model leaves out

The command epoch and the adopted connection: the run table drops any frame
of another epoch or connection before it looks at the channel
([sandbox-runs](sandbox-runs.md)). The numbering, acknowledgement and replay
of bytes on a channel, which are the run's agent stream rules applied per
channel. What the relay decides once it has the hello (digest, team
connectors, `connector.use`), which is unchanged. In the model the grant is read when the
channel opens; in code it is read from the hello, the first bytes on the
channel, and nothing reaches a server before it.
