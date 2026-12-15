# Runtime architecture: how Nessa runs agents on one machine, and then on many

Owner: [#252](https://github.com/nessalabs/nessa-agent/issues/252). Status:
proposed design map, the companion to
[ADR 252](../adr/todo/252-runtime-roles-and-execution-leases.md). The ADR
holds the decision in one page; this document explains it for someone who
has not read the rest of the repository, then records the boundaries, the
current-versus-proposed state, where code goes, and the build order. It
builds on [0008](../adr/todo/0008-agent-client-api.md) (runtime),
[0009](../adr/todo/0009-reusable-event-stream-crate.md) (records),
[0011](../adr/todo/0011-nessa-session-protocol-and-authorities.md) (shared
delivery), [0010](../adr/done/0010-local-authentication.md) (identity),
[483](../adr/done/483-protocol-and-client-core-crates.md) (crate direction),
[0014](../adr/todo/0014-nessa-owned-policy-hooks.md) (policy),
[344](../adr/done/344-mcp-ui.md) and [392](../adr/todo/392-remote-mcp-servers.md)
(extensions), and the sync lanes under #257, #263, #267, #270 and #273. It
redefines none of their protocols. Nothing here authorizes a runtime rewrite;
each slice is an issue of its own.

> **Retired in part (ADR 1417, #1421).** Every gateway now runs only its own
> agents: a conversation runs where its gateway is, and a machine of your own
> or a Cloud Box runs a gateway of its own that the desktop and phone reach
> directly. The SSH environment role (`nessa env serve`, `env dial`, the lease
> protocol and its fingerprint), first-use install and release host builds,
> paired-worker pools, SFTP artifact channels, the agent's
> `environments_list` / `run` tools and remote terminals are gone from the
> code. The sections below that describe them ([Slice B](#slice-b-a-conversation-on-an-ssh-host-699),
> [Slice C](#slice-c-environments_list-and-run-for-the-agent-700),
> [Slice F](#slice-f-first-use-install-over-ssh-703),
> [Three transports](#three-transports-one-contract) and
> [Artifacts across devices](#artifacts-across-devices)) are kept as the
> record of that design, not as a description of this build. A conversation
> an older build placed elsewhere is refused `environment_not_configured`
> and its history stays readable.

## How to read this

Start with [the words](#the-words), then [the picture](#the-picture), then
[seven situations](#seven-situations), which walk through what happens on one
laptop, with a phone, with a home server, with another machine you can SSH
into, with a machine that is not yours, when you build on the Mac mini and
run the result here, and when you share one conversation with a friend. Then [what the agent gets](#what-the-agent-gets): the tools an agent is
given once the mesh exists, and [reaching your gateway from outside](#reaching-your-gateway-from-outside).
Everything after that is the contract behind those stories. [What we borrowed](#what-we-borrowed) says
where the ideas come from, with sources.

## The words

| Word | Meaning in Nessa |
| --- | --- |
| **Agent** or **harness** | The program that runs the model loop and its tools: Claude Code, Codex or OpenCode, started as a child process. Nessa does not run the model itself. |
| **Binding** | Nessa's adapter to one harness, over the [Agent Client Protocol](https://agentclientprotocol.com) (ACP). It starts the process, sends prompts, receives events, forwards permission requests, and cleans up. |
| **Conversation** | One thread of work with one agent: its prompts, replies, tool calls, approvals and outcome. It has an id that survives restarts and reconnects. |
| **Record** | One committed fact about a conversation: a prompt was accepted, a turn started, text arrived, a tool asked for permission, a turn ended. Records are appended to a stream in SQLite and never edited. Every view of a conversation is built by folding its records. |
| **Gateway** | The `nessa server` process. It is the only thing that accepts commands, writes records, evaluates policy and holds the credentials [Identity and trust](#identity-and-trust) assigns to it. On a laptop it also runs the agents. |
| **Surface** | Anything a person looks at or types into: the desktop window, the floating panel, the CLI, a phone. A surface draws from records and sends intents. It never runs an agent and never writes a record. |
| **Environment** | A place an agent can run: this gateway's own machine (the default), another machine you own, a container, or someone else's gateway. The agent and the files it works on are in the same environment. |
| **Lease** | The gateway's recorded permission for one environment to run one conversation's agent for a bounded time with named limits. The only way execution moves. |
| **Authority** | Who gets the final say. The gateway that owns a conversation is its **conversation authority**. The gateway (or service) that owns a machine is that machine's **environment authority**. One process can be both; on a laptop it is. |
| **Replica** | A copy of records with no authority: a phone's cache, a relay's buffer, a backup. It can never act. |
| **Pairing** | How two things that have never met come to trust each other: a short code typed once, which produces a credential bound to a key. Used for phones, for other people's gateways, and for hosted workers. |
| **Mesh** | The set of gateways and devices a gateway has paired with or can reach over SSH, with each one's pinned key and last known addresses. Not a network of its own; it rides on whatever network exists. |
| **Relay** | A server that forwards encrypted bytes between two parties that cannot reach each other directly. It cannot read them. |
| **Sandbox** | A boundary the operating system or a container enforces around what the agent's commands may touch. A property of an environment, declared honestly. |
| **Preview** | A loopback port on the environment, owned by the leased agent's processes, reached on the laptop's own loopback for the life of the lease. How a dev server that runs there is opened here. |

## The picture

```mermaid
flowchart LR
    subgraph Surfaces
        D["Desktop window / panel"]
        C["CLI"]
        P["Phone"]
    end
    subgraph G["Gateway (nessa server): the conversation authority"]
        A["Admission + policy (Cedar)"]
        R["Records (event-stream SQLite)"]
        K["Credentials, leases, audit"]
        F["Artifacts (by digest)"]
    end
    subgraph Envs["Environments: where the agent and its files are"]
        L["Here (same process; default)<br/>agent runs here"]
        H["Your other machine, over SSH<br/>agent runs here under a lease"]
        E["Someone else's Nessa, or a hosted worker, paired<br/>agent runs here under a lease"]
    end
    D -- "intents + record subscription" --> A
    C -- "intents + record subscription" --> A
    P -- "paired TLS, direct or via relay" --> A
    A --> R
    A --> K
    A --> F
    A -- "lease over in-process port" --> L
    A -- "lease over SSH stdio" --> H
    A -- "lease over paired TLS (outbound from E)" --> E
    L -- "events, effect requests, cleanup evidence" --> A
    H -- "events, effect requests, cleanup evidence" --> A
    E -- "events, effect requests, cleanup evidence" --> A
    Y["Relay: forwards encrypted bytes, reads nothing, stores nothing"] -.-> A
    P -.-> Y
    E -.-> Y
```

Arrows are calls. The **agent itself**, the Claude, Codex or OpenCode
process, lives inside whichever environment holds the lease, together with
the files it edits and the commands it runs. It never runs in a surface, a
replica or the relay. There is **one lease contract** and **three ways to
carry it**: an in-process port (the default), an SSH connection to a machine
you already have access to, and a paired, encrypted connection to a machine
that is not yours or cannot be reached by SSH. The gateway does not change
between them, and neither do the records, the approvals or the audit.

## Seven situations

**1. One laptop.** You install Nessa. Setup creates the owner credential and
the panel's credential, starts the gateway, and the desktop window connects
to it. You start a conversation; the gateway issues itself a lease, starts
Claude Code as a child process in your account, and commits every event to
the conversation's record stream. The window folds those records into the
transcript. There is nothing to configure. The lease exists so that the
audit record says "ran here, as you, from this time to this time", in the
same shape it would have anywhere else.

**2. A phone.** In Settings › Linked devices you see an eight-character
code. You type it on the phone. Pairing (OPAQUE over TLS with the gateway's
key pinned) issues the phone a credential bound to the phone's own key, with
the grant to read your conversations. The phone keeps a private cache and
reads records as they are committed, directly on your network, or through a
relay when you are away. If the laptop is asleep, the phone shows what it
has and says fresh activity is waiting. When device commands land (#267),
you can send a prompt or stop a turn from the phone; the phone keeps the
intent until the gateway's receipt comes back, so a lost reply never runs a
prompt twice. The phone never runs an agent.

**3. A home server.** You want agents to keep running when the laptop is
closed. Run `nessa server` on the Mac mini. Pair the laptop's desktop app to
it the same way the phone paired: the laptop is now a surface over the home
server's conversations, with full grants because it is you. The records,
approvals, device registry and provider keys live on the Mac mini. Nothing
in this story needs a lease wire; the gateway moved whole, and that is the
recommended way to get a home server.

**4. Your other machine, over SSH.** You are on the laptop and want one
conversation to run on the build box, where the repository and the toolchain
are. You can already `ssh buildbox`. In the composer you pick "run on
buildbox". The gateway opens an SSH connection, on first use installs the
Nessa runtime there (the way VS Code's Remote-SSH installs its server), and
starts `nessa env serve`, which speaks the lease contract over the SSH
connection's standard input and output. The agent runs on buildbox, with
buildbox's files, under a lease that says which conversation, which
binding, which sandbox profile, and until when. Events come back over the
same SSH connection and the gateway commits them; a permission request
appears in your window exactly as a local one would; Stop ends the lease
and buildbox reports what it cleaned up. No new ports, no new credentials,
no relay: SSH is the authentication and the transport, and whatever makes
buildbox reachable (your LAN, Tailscale, a VPN) is not Nessa's concern. The
provider credential the agent uses is the one on buildbox, and buildbox
sees the whole conversation, because that is where the model loop runs.

**5. A machine that is not yours.** A friend offers their GPU box, or your
organization runs workers in containers. You cannot SSH there, and you
should not hold their credentials. Their gateway (or the worker, which is a
gateway with only the environment role enabled) pairs with yours using the
same eight-character code, and from then on connects **outbound** to your
gateway, directly or through a relay, the way a phone does. Your gateway
asks for a lease; theirs admits it under **their** policy, which may narrow
it (this binding only, this sandbox, no network, two hours) or refuse. The
conversation stays in your record stream; they keep their own audit of what
ran on their machine. The same mechanism, in the other direction, lets a
friend watch or command one of your conversations as a surface, under what
you grant. A conversation is never owned by both.

**6. Build on the Mac mini, run it here.** You are on the laptop. The Rust
build and the iPhone build belong on the Mac mini, where Xcode and the
toolchain are, and you want the DMG back on the laptop to run, and the
simulator's screenshots in the transcript as they happen. Two ways, both
inside the model:

- *Move the conversation.* Pick "run on macmini" for this conversation.
  The gateway leases it to the Mac mini over SSH (situation 4); the agent
  builds there. When it produces the DMG, the agent attaches it to the
  conversation: the environment publishes the file **by digest** to the
  gateway's artifact store over a separate artifact channel (sftp on the
  same SSH connection), the gateway records the hold, and every surface
  sees it in the transcript with a Download that fetches by digest and
  verifies it. A screenshot from the simulator is the same path with an
  image, so it appears in the pane on the laptop and on the phone as the
  agent takes it. To run the DMG here, the next turn is leased "here"; the
  laptop is itself an environment, and the agent opens the artifact it
  fetched by digest, after your approval. The harness session does not
  move with the lease; the new environment's harness starts fresh with
  Nessa's transcript as its context, and the map says so rather than
  pretending the native session resumed.
- *Delegate the build.* Keep the conversation on the laptop and have the
  agent hand "build the DMG and the screenshots" to a **child
  conversation** leased to the Mac mini ([ADR 329](../adr/todo/329-subagents.md)
  subagents, with the lease choosing the child's environment). The child's
  artifacts are delivered to the parent as results, by digest, and the
  parent carries on locally with its own context intact. This is the
  better fit when the local conversation is long-lived and the remote
  work is a step in it.

If the work is a web app rather than a DMG, the thing to bring back is
not a file but a running server. The agent starts it on the Mac mini and
asks for a **preview**: the port its own process is listening on is
forwarded over the same SSH connection to the laptop's loopback, the
composer shows `http://localhost:3000`, and the forward ends with the
lease ([Previews](#previews-a-port-not-a-file)).

Either way the files travel only as artifacts: content-addressed, held by
the conversation, verified on receipt, audited on both sides. Nothing
mounts a filesystem across machines, and no file byte rides the lease's
control channel.

```mermaid
sequenceDiagram
    participant L as Laptop surface
    participant G as Gateway (laptop)
    participant M as Mac mini (nessa env serve over SSH)
    L->>G: "build the DMG" (run on macmini)
    G->>M: lease: conversation, binding, sandbox profile, deadline
    M-->>G: granted
    M->>M: harness runs cargo build, xcodebuild, simulator
    M-->>G: events (text, tool calls) tagged lease + turn
    M-->>G: artifact by digest over the artifact channel (screenshot.png)
    G->>G: commit records, record hold
    G-->>L: transcript shows the screenshot
    M-->>G: artifact by digest (Nessa.dmg)
    M-->>G: turn complete, cleanup evidence, lease ends
    L->>G: download Nessa.dmg
    G-->>L: bytes by digest, verified
    L->>G: "install and run it" (run here)
    G->>G: lease to the local environment, agent opens the artifact after approval
```

**7. Share one conversation with a friend.** You want Priya to see one
conversation, maybe to drive it, but never your others, and never with a
tool that could do harm on your machine. Her Nessa is paired with yours
(situation 5). In the conversation's header, Share: pick Priya, pick a
role, pick a tool policy. The grant names exactly one conversation id and
nothing else, so Cedar admits her commands on that resource and refuses
every other. The roles:

| Role | What Priya can do | Built on |
| --- | --- | --- |
| Read | Fold the records, watch it live | `conversation.read` on that id; the same grant a phone has |
| Comment | Leave notes the agent will see on the next turn you start, without starting one | 0011 phase B `record_only` and `next_turn` messages |
| Drive | Start turns, steer, stop, answer approvals, under her tool policy | `turn.start` and controls on that id |

The **tool policy** is per person, per conversation. Yours might be "all
tools, ask as usual"; hers "read-only tools" or "everything but shell
commands matching these patterns". It is a policy under 0014: a turn
Priya starts carries her policy revision in its acceptance record, the
gateway evaluates verdicts for that turn against it, and the environment
enforces the pre-tool verdicts from the snapshot the lease carries. Her
denied tool call is recorded with her as initiator and the rule as cause,
so the audit says who tried what and which rule said no. Your turns in the
same conversation run under your policy. Revoke is one row; her next
command is refused, and a turn she already started finishes under the
policy it was accepted with.

What is honest here: a pre-tool denial covers only calls the binding
gates through its permission exchange (0014). For Claude Code over ACP
that includes shell commands, so "no `rm -rf`" is enforceable as a deny
on the permission request; a tool the harness runs without asking is not
covered, and the share dialog says which tools the policy can and cannot
gate for this binding, from the capability declaration of #142.

## Leases

A lease is the only way execution moves. It is a record in the
conversation's stream, with an `ActionContext` (who asked, from which
surface, why), so replay shows who ran what, where, and when.

| Field | Meaning |
| --- | --- |
| Conversation, optional turn | What may run. A conversation lease covers successive turns while live; a turn lease covers one. |
| Environment | Which environment: this process, an SSH host, or a paired principal, identified by its pinned key. |
| Work | What to run: an **agent** (binding and model) for a conversation, or a **command** (argv, working directory, timeout, captured output) for one bounded run. Both have the same lifecycle, cleanup evidence and audit; a command is the small case of the same contract, not a second mechanism. A command lease is a **child** of the conversation's live agent lease when an agent asked for it (the `run` tool), or stands alone when a person asked; a child ends with its command and ends when its parent ends. |
| Sandbox profile | What the environment must enforce around the agent's commands: none, the harness's own sandbox with these roots and domains, or a container. The environment declares what it can enforce; a profile it cannot enforce is refused at configuration, not silently weakened. |
| Grants | Held artifacts the environment may fetch by digest; the Nessa tools the agent may call through the relay; the policy snapshot revision to enforce before a tool runs. |
| Deadline and revision | When it lapses without renewal; which issuance this is. |

Rules that keep authority where it belongs:

- One conversation holds at most one live **agent** lease. Command leases
  nest under it: an agent calling `run` holds its own lease while its
  tool call is open, so a build on another box does not end the harness
  that is waiting for the result; many may be live at once, each bounded
  by its timeout and budget, and all end when the parent ends. Moving a
  conversation is: end the agent lease, then issue another. Whether the harness's own session can
  resume elsewhere is unknown per binding and is treated as unknown.
- The environment may narrow or refuse. The gateway records what was
  granted, not what was asked.
- Events are accepted only while the lease is live and only when they carry
  its id and the turn's id. Late or unlabelled output is dropped with
  evidence, never attached to the next turn (0008).
- A lease carries no right to write records and no right to answer
  approvals. The gateway commits what the environment reports. Ending a
  lease removes what the lease created: the harness process tree, its
  session state, terminals and temporary files. It does not remove the
  workspace: repository files on the environment belong to the
  environment and persist, as they do for any tool run there. The
  environment keeps no conversation records and no conversation
  credentials past the lease; it keeps its own audit and its cleanup
  evidence.
- Ending a lease follows the 0008 Stop contract on the environment's side:
  cancel over ACP, close the process supervision scope, reap descendants,
  report exit and released resources within the deadline. Missing evidence
  makes the turn `interrupted` and the environment unavailable until it is
  accounted for.
- A replica never holds a lease. A restored gateway issues new leases only
  after the restore is explicitly accepted (#272).
- A Live lease may **sleep**: after the idle budget the environment stops
  the harness process and keeps the lease; the next prompt wakes it
  through the binding's native resume. A resume that fails is a typed
  `process_lost` and the turn is `interrupted`; the environment never
  starts a fresh harness and presents it as the old session, because
  Nessa's transcript does not prove a native session resumed (0008).

Choosing where a conversation runs is choosing who sees it. The environment
runs the model loop with the prompt and its context, so it sees the whole
conversation, and the composer says so at the choice.

### Lease states and orderings

The states, the events that move them, and what happens when events
arrive together. Slice A derives its regression table from these rows;
a row without a test is not implemented.

States: **Requested** (recorded, not yet admitted), **Refused** (never
admitted; no work ran), **Live** (admitted, possibly narrowed; work may run), **Ending** (end requested, cleanup
evidence awaited), **Ended** with a cause (completed, stopped, revoked,
expired, closed, lost), **Interrupted** (ended without cleanup evidence
within the deadline; the environment is unavailable for new leases until
accounted for). Final states never reopen. A replacement agent lease for
the same conversation is issued only after the previous one is Ended or
Interrupted and that record is committed.

Requested is recorded only by a transport that can defer admission. The
in-process environment admits or refuses inside the call that asks, so its
first record is already Live or the refusal; no Requested record precedes
it.

| Row | Input or order | Decision and durable meaning |
| --- | --- | --- |
| L1 | Request admitted, possibly narrowed | Commit Live with what was granted, never what was asked; events accepted from this cursor on |
| L2 | Request refused, or no admission by its deadline | Commit Refused with the refusal, or Ended(expired) past the deadline; no work ran; the surface says why |
| L3 | Renewal before the deadline | Extend the deadline in place; revision unchanged; the environment learns the new deadline before the old one passes |
| L4 | Deadline passes with work running | Ending; the environment must stop and report within the cleanup deadline; a terminal result already committed stays as the turn's outcome |
| L5 | Stop, conversation close, grant revoked, or policy stop while Live | Ending with that cause recorded first; the same cleanup contract as 0008; a late terminal result is recorded as evidence, never as a second outcome |
| L6 | Terminal event, expiry and cleanup evidence arrive together | The first committed of terminal result or Ending cause owns the turn's outcome; the others are appended as evidence; the lease becomes Ended with the earliest cause |
| L7 | Cleanup evidence arrives within the deadline | Ended; the environment is available again |
| L8 | Cleanup deadline passes without evidence | Interrupted; the turn is `interrupted` under 0008; the environment is unavailable until it reports or a person clears it with the reason recorded |
| L9 | Event carries an unknown, ended or interrupted lease id, or a turn id the lease does not cover | Dropped with evidence (lease id, turn id, cursor); never applied to another turn or a later lease |
| L10 | Control channel lost while Live (SSH or paired connection drops) | Ending(lost) after the reconnect budget; an environment that reconnects first resumes the same lease at the last acknowledged cursor; one that reconnects after Ending reports cleanup evidence against the ended lease |
| L11 | Gateway restarts with a Live lease | Recovery replays the lease; the environment is asked for its state; absent an answer within the cleanup deadline the lease is Interrupted, never silently Live |
| L12 | Environment restarts with a Live lease | On reconnect it has no process for the lease and says so; Ended(lost) with that evidence; the turn is `interrupted` |
| L13 | Second agent lease requested while one is Live | Refused with `lease_busy`; the surface offers Stop; never two agents for one conversation |
| L14 | Command lease requested by the agent under its Live agent lease | Live as a child; ends with its command, its timeout, or its parent's end, whichever first; its evidence names the parent |
| L15 | Command lease outlives the tool call that opened it (caller gone) | Ended(closed) on the parent's end or the call's cancellation; captured output is retained as evidence under its budget |
| L17 | Idle budget passes while Live and no turn is running | Live(sleeping): the harness process is stopped with its session state kept; the lease, its deadline and its grants are unchanged; `environments.list` shows sleeping |
| L18 | Prompt arrives while sleeping | The environment resumes the harness natively; on success Live and the turn proceeds; on failure `process_lost` is recorded, the turn is `interrupted`, and a new lease is needed |
| L19 | Environment paused for low disk while leases are Live | Workloads frozen and the pause recorded on each lease; deadlines do not advance while paused; Stop still ends a lease; new leases refused with `environment_paused` until space returns |
| L20 | The harness exits on its own while Live | The turn's failure is the Agent's to report; the lease stays Live until something ends it, so a surface shows it as allowed to run, never as running |
| L21 | Opening while the latest lease is of a kind this build cannot read | Refuse the opening and write nothing: it may be a later build's lease still Live, and issuing over it would make that build refuse the history; the surface says the conversation's state cannot be read here |
| L16 | Replacement lease requested after Ended or Interrupted | Admitted as a new lease with a new revision; the harness starts fresh with Nessa's transcript as context; native session resume is unknown per binding and recorded as such |

Slice A's regressions, by row. "Domain" is the lease aggregate's rule
(`crates/nessa-sdk/tests/domain/agent_execution/leases.rs`), "fold" is the
recorded stream's (`crates/nessa-sdk/tests/application/agent_execution/sessions/leases.rs`),
and "in process" drives a real conversation through the port with the
in-process adapter or a substitute, or for L9 also the lease's fence alone
(`crates/nessa-conversation/tests/conversation/leases.rs` and
`environment.rs` beside it). The domain and in-process tests are named for
their rows; the fold's are named for what they show.

| Row | Domain | Fold | In process |
| --- | --- | --- | --- |
| L1 | yes | yes | yes: the lease is Live with the harness default before the first turn; a peer environment may narrow a lease under its owner's grants (a command's timeout), and what it granted is recorded, while an answer wider than or other than asked is refused and nothing runs (`l1_an_environment_granting_other_terms_than_asked_is_refused_and_nothing_runs`, `i5_a_narrowed_command_is_recorded_as_granted_and_a_wider_one_is_refused`; rows I4 to I6 in `docs/design/auth/peer-gateways.md`) |
| L2 | yes | yes | yes: a profile the environment cannot hold is refused, nothing runs; a refusal that cannot be saved answers a storage failure and is asked again once storage recovers (see below); the deadline half is not reachable, as L3 |
| L3 | yes | | not reachable: in-process leases carry no deadline |
| L4 | yes | | not reachable in process, as L3; a peer environment that grants a lease a duration (`leaseMs`) is that lease's one authority on it: it stops everything at the deadline and says `Ending`, and the gateway records the lease's deadline as its own clock read before it asked plus that duration (its earliest-possible observation; the environment's timer is the authority), and records the lease ending as expired, by the system, then ended with the environment's cleanup or interrupted past the cleanup bound (`an_environment_expiry_is_recorded_ending_then_ended_with_its_cleanup`, `an_expiry_whose_end_goes_unanswered_is_interrupted`; row I7 in `docs/design/auth/peer-gateways.md`) |
| L5 | yes | | yes: a person's close and a desktop stop each record their cause first; a failed opening retries its issued lease records before opening again, and a stop whose cleanup record cannot be saved still lets the conversation open again (see below); a paired environment whose credential is revoked while it runs a lease has it recorded ending as revoked, by the system, then ended with the environment's cleanup or interrupted past the cleanup bound, and the environment records the same cause (`an_environment_revocation_is_recorded_ending_then_ended_with_its_cleanup`, `a_revocation_whose_end_goes_unanswered_is_interrupted`; row I8 in `docs/design/auth/peer-gateways.md`) |
| L6 | yes | | yes, as far as it can arise: a stop during a close waits behind it and records nothing more; the join is the aggregate's |
| L7 | yes | yes | yes: a close whose cleanup record cannot be saved says so, and the next opening accounts for the lease (see below) |
| L8 | yes | yes | yes: a close past its deadline, with or without a turn running, and a close that fails, interrupt; late confirmation accounts once. The running-turn regression observes the handed-off Interrupted record before releasing the provider and awaits close completion under the CI step bound. Its later shared snapshot reader retains its existing five-second read timeout (#935). |
| L9 | yes | yes | fence: events settle while Ending and are dropped with lease, turn and cursor once closed (see below) |
| L10 | yes | | not reachable: in process there is no control channel to lose |
| L11 | | | yes, at the next opening: a lease an earlier run left is accounted for before the next is issued (see below) |
| L12 | yes | | yes, as L11: the in-process environment reports it holds nothing (`not_held`) |
| L13 | yes | yes | yes: concurrent commands open one lease and one agent |
| L14 | | | not in slice A: command leases are slice C's (#700), rows C1 and C2 |
| L15 | | | not in slice A, as L14: row C3 |
| L16 | yes | yes | yes, as L11: the replacement takes the next revision |
| L17 | | | not in slice A: idle sleep is an environment limit from B (#699) |
| L18 | | | not in slice A, as L17 |
| L19 | | | not in slice A: low-disk pause is an environment limit from B |
| L20 | | | not in slice A: the lease does not watch the harness; the client words Live as "Allowed to run" |
| L21 | | yes: the fold keeps it Unreadable and accepts a later revision after it | yes: the opening is refused as `conversation_state_unreadable` and nothing is written, a refusal included |

A row marked "not in slice A" is not implemented, under the rule above.

How slice A meets L9 in process. The fence drops events once the Agent's
own close has returned, not at the moment the lease is recorded
Interrupted. Until then the Agent is still stopping the turn and is its one
authority, and it settles that turn from those events; dropping them at the
deadline leaves the turn unsettled and the close waiting for it forever.
Once the close has returned, the stream's only reader has ended with it, so
in a running gateway nothing reaches the drop path: dropping with evidence
is held by the fence's own tests as the contract for an environment whose
events can still arrive after its lease ends.

How slice A meets L11 and L12 in process. There is no recovery pass at
start: a lease an earlier run left unfinished is accounted for when its
conversation next opens. Every command, and every read but one answered
while a mode change awaits recovery, opens the conversation first, so they
do not show that lease as Live. The in-process environment
answers at once, so the lease ends as Ended(lost) and is never Interrupted
for want of an answer. Its evidence is `not_held`: this process holds
nothing for the lease. That is all it can truthfully say, because a harness
an earlier run started is killed when its handle drops, which a crash skips,
so whether one outlived the gateway is not known. A passive reader of the
committed records sees the last lease recorded until the conversation next
opens.

How slice A keeps lease records durable. One rule: a lease record a
command made is saved, or that command answers a storage failure. A record
that fails to save stays retained and is written by the next save while
the Agent lives. A refusal is reported as the refusal only once its record
is durable. A close or stop answers success only once every record it made
is durable. When it confirmed cleanup but could not save that, it answers a
storage failure carrying the cleanup it confirmed, and its agent is let go
all the same, since it holds nothing: the records then show the lease
still Live or Ending, and the next opening accounts for it as it does a
lease an earlier run left (L11), so it ends `not_held` rather than with the
confirmed cleanup that was never saved. A delete does not answer that
failure, because the record belongs to the history it erases; until the
erasure finishes, which the tombstone retries, the history shows the lease
as the stop left it. Before awaiting issuance the opening retains the prepared
agent, its writer and the opening actor. If the writer panics after committing,
`LiveLease` still sees the exact issuance in the writer's observed records and
closes it as it would an issuance whose save failed. Stop or the next
opening retries the same agent and writer. Only a confirmed release with a
saved end or late cleanup frees that slot. An opening after a storage outage
therefore takes the revision following the recovered issuance
(`l5_l11_reopening_flushes_the_failed_issuance_before_the_next_lease`).
A pending switch also needs its failed opening's diagnostic before settlement.

### Slice B: a conversation on an SSH host (#699)

**What runs where (decision B′).** The agent binding stays on the gateway:
the agent protocol (ACP), its permission requests, its events and the
execution audit are the gateway's, exactly as for a local child. Only the
harness process runs on the host, under `nessa env serve`, which owns its
executable, arguments, the account's variables and credentials, its working
directory and its process tree. The lease frames carry the harness's
standard input and output, labelled by lease and channel. So events,
approvals and Stop behave on a host as they do here, because they are the
same code, and the host never sees a conversation record or a gateway
credential. A binding opts in with `AgentProvider::on_host`; Claude and
Codex do, OpenCode does not yet (its open is refused as the host's
`agent_unavailable`). What the binding sets for a launch is only its own
allowlisted variables (model, output budget, preset); a path or credential
of the gateway's machine never crosses.

The alternative, ACP events relayed by the host, would have put a second
copy of the binding, its permission flow and its audit on every host, with
two builds to keep in step for every protocol change. B′ keeps one owner of
each.

```mermaid
sequenceDiagram
    participant S as Surface
    participant G as Gateway service and binding
    participant A as SSH adapter (HostLink)
    participant H as nessa env serve on the host
    participant P as Harness process
    S->>G: conversation.create with environment devbox
    G->>G: placement written before the record
    S->>G: message
    G->>A: open(lease, terms, binding)
    A->>H: ssh -T devbox nessa env serve, then the hello
    H-->>A: Hello build, lease protocol and workspace
    A->>H: Grant lease and agent
    H-->>A: Granted
    G->>A: binding starts its harness (Start lease and channel)
    H->>P: spawn from the host's own config.json
    G->>P: ACP over Input and Output frames
    P-->>G: events, permission requests, answered here
    A->>H: Keepalive whenever nothing else was sent for 15 s
    S->>G: Stop
    G->>A: harness cleanup: its input pump sends the last Input, InputClosed, then Stop
    H-->>A: Stopped with cleanup evidence
    G->>A: lease end (End frame)
    H-->>A: Ended with cleanup evidence
    G->>G: lease Ended, or Interrupted without evidence
```

**Where a conversation runs.** `config.json` names the hosts under
`sshHosts`; `agents.list` returns them as `environments` — always present,
empty when there are none, under the one-current-contract rule rather than
an optional field — and the composer offers them under "Run on" only when
there is at least one. A conversation
is placed when it is created and never moves: one file per conversation,
`conversations/places/<id>.json` (here included, written as `"here"`),
written and synced before the conversation's record exists and erased with
its history. A conversation with no record, or only an earlier build's
`placements/<id>.json`, is read as that build wrote it; no record at all
means here, so a gateway that names no host never reaches SSH
code (gate 5). A placement this build cannot read refuses that
conversation alone (`conversation_state_unreadable`); one naming a host the
configuration no longer names is refused (`environment_not_configured`),
never run somewhere else.

**Defaults chosen.**

| What | Default | Why |
| --- | --- | --- |
| Hosts | at most 16 in `sshHosts`, each an OpenSSH destination: ASCII letters, digits, `.`, `_`, `-`, `@`, starting with a letter or digit, at most 253 bytes | never an `ssh` option or a shell word; a port, jump host or IPv6 literal goes in `~/.ssh/config` under an alias |
| `ssh` command | `ssh -T -o BatchMode=yes -o ForwardAgent=no -o ForwardX11=no -o ClearAllForwardings=yes -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -- <host> sh -c 'exec "$HOME/.nessa/env/<digest>/nessa" env serve'` (slice F, `<digest>` this build's SHA-256; slice B ran `nessa env serve` from the host's search path) | the user's own keys and config; no prompt, no forwarding; a silent network is noticed in about 45 s |
| Connect and hello | 30 s | longer than a host's own 15 s wait for the previous serving process |
| A grant's or an account's answer | 15 s | |
| Harness stop | the binding's own grace and kill budgets; the host caps each at 60 s. The gateway waits for the answer through every step the host takes — the input the harness already accepted and its end, delivered within the grace before the grace begins; the grace; three forced steps; one more for the output to end (`lease::stop_steps`) — and 5 s more for the record and the way back | the same budgets as a local child; the binding never gives up before the host does |
| Order of a harness's frames | one sender per harness, its input pump: input, input end, then the Stop, however the stop was asked (cleanup, let go, output overflow) | a stop never overtakes the bytes written before it, so a normal stop drops nothing and records no drop |
| A stop or end asked with the queue full | queued behind what is waiting, on a task of its own; an End waits for every harness pump under its lease to finish, and is marked sent only once it is queued, so a close that gives up first still leaves the hold's drop to end it | never dropped for want of room, and never ahead of a Stop already asked |
| Host-side stop of an ended lease | 2 s grace, then 5 s per forced step | |
| Connections | one per host, shared by its leases | one `ssh` process per host |
| Liveness | the gateway sends a `keepalive` frame whenever it sent nothing for 15 s; the host takes 45 s with nothing read (keepalives included), or a frame it cannot answer for that long, as the gateway gone: it ends every lease as lost, records it, and exits, releasing `serve.lock` | `ServerAliveInterval` only tells the gateway's side; a network that went away silently would otherwise leave the host serving, and every new connection `busy`, until TCP gives up |
| Serving processes | one per host data directory, by a lock on `<data>/environment/serve.lock`, waited for up to 15 s, else `busy` | a second gateway, or a reconnect racing the old process's cleanup |
| Host audit | `<data>/environment/leases.jsonl`, one JSON line per grant, refusal, start, stop, end and drop, at most 64 drops recorded per connection; accounting, and the duplicate-grant check, read its last 64 MiB on every `Account` and `Grant` | the host's own evidence, kept past the lease. Known limit: the file is never rotated, so a lease recorded only before the last 64 MiB is answered `not_held` and its id could be granted again, and each read costs up to 64 MiB of I/O |
| Gateway audit | `conversations/audit/environments/`, one record per connect, version refusal, busy, unconfigured, lost connection, dropped frame and output overflow | |
| Frames | four-byte length then JSON, at most 256 KiB; harness bytes at most 64 KiB a frame, base64; a launch whose variables do not fit is refused to its binding, and the connection other leases share goes on | the pairing frame reader, bounded before allocation |
| Harness output queued for a binding | 64 KiB pipe, then 128 frames; past that the harness is stopped and the overflow audited | a binding that stops reading never grows the gateway's memory |
| Harness input queued on the host | 256 chunks; past that, or once the harness stops reading for good, the host records the input overflow, stops the harness at once and sends its `Stopped` unasked; the gateway then ends that harness's input pump and output, so the binding's writes fail and its own stop is answered with the host's cleanup | a harness's input is never cut short or missing bytes while its write looked successful |
| Version | the host's lease protocol must equal the gateway's. The protocol is a fingerprint of the sources that define the frames and how both ends read them (the frames, their framing, the host's `serve` and the gateway's `HostLink`), taken when they compile, so it changes with any of them and nothing needs bumping; a test fails if a source that names a frame is left out. The package version is only reported: every revision shares it | a typed refusal (`environment_version_mismatch`), and nothing is sent |
| Lost connection | the lease ends as lost at once (no reconnect budget yet); its end is asked of a new connection with `Account` | the host ends every lease of a lost connection and records what that took |

**Orderings the SSH adapter meets** (gate 15). Each row has its test, in
`crates/nessa-conversation/tests/conversation/ssh_environment.rs` (adapter),
`crates/nessa-env-serve/tests/serve.rs` (host), `tests/env_serve_binary.rs` (the real
binary over pipes) and `tests/conversation/leases.rs` (service).

| Row | Input or order | Decision | Test |
| --- | --- | --- | --- |
| S1 | Grant answered Granted | Live; the binding starts its harness through the lease | adapter `a_lease_runs_its_harness_on_the_host_and_ends_with_the_hosts_evidence`, binary `a_lease_runs_its_harness_on_the_host_and_ends_with_evidence_in_the_ledger` |
| S2 | Hello names another lease protocol, none, or is no hello, even from the same package version | Refused `environment_version_mismatch`; nothing sent; audited with the build and protocol it named | adapter `another_protocol_is_refused_and_sent_nothing`, `the_same_package_speaking_another_lease_protocol_is_refused`, host `every_source_of_the_lease_contract_names_the_protocol` (frames, all of `env serve`, launch variables, harness cleanup), protocol `a_protocols_fingerprint_follows_every_byte_of_its_sources_but_line_endings` |
| S3 | Host serving another connection, or not configured | Hello, then Unavailable; refused `environment_unavailable` | adapter `a_host_serving_another_gateway_is_busy`, host `a_host_that_cannot_serve_says_its_protocol_then_why`, binary `a_host_with_no_agents_configured_says_so_after_its_hello` |
| S4 | Agent the host or the binding cannot run, or a grant of a lease id the host already granted, on this connection or an earlier one | Refused with its reason; nothing ran | adapter `an_agent_the_host_or_its_binding_cannot_run_is_refused`, host `grants_are_refused_with_their_reason`, binary (duplicate) |
| S5 | Host unreachable, or no answer in time | Refused `environment_unreachable` at opening, and a grant answered late is ended on the host; at an end, Unanswered, so Interrupted | adapter `with_the_host_unreachable_a_lost_lease_has_no_evidence`, `a_grant_not_answered_in_time_is_ended_on_the_host` |
| S6 | Stop, close or delete while Live | Stop and End frames; Ended with the host's cleanup. A stop asked again, or while the first is still stopping, is answered with that stop's cleanup, and its channel is never started again | adapter S1 test, host `a_stop_is_answered_with_the_harness_cleanup`, `a_stop_asked_twice_while_stopping_answers_the_same_cleanup`, service `b_a_conversation_created_on_a_host_runs_there_and_its_lease_names_the_host` |
| S7 | Connection lost while Live | The host ends every lease as lost and records it; the gateway stops the conversation as lost, asks a new connection, and ends the lease with what was recorded, or Interrupted | adapter `a_lost_connection_is_seen_and_the_end_is_accounted_on_a_new_one`, host `the_gateway_gone_ends_every_lease_as_lost_with_recorded_cleanup`, binary `a_lease_held_when_the_gateways_stream_ends_is_ended_as_lost_and_accounted_after`, service `b_gate2_a_lost_connection_stops_the_conversation_and_ends_its_lease_as_lost` |
| S8 | A frame naming a lease or channel not held, or unreadable | Dropped and audited on the side that received it | adapter and host `frames_naming_nothing_held_are_dropped_with_evidence` |
| S9 | Account for a lease from an earlier connection | What the ledger recorded for its last grant, `not_held` when it recorded nothing | host `account_answers_only_what_was_recorded`, ledger `accounting_answers_the_last_grant_s_end` |
| S10 | A binding stops reading its harness's output | Overflow audited, harness stopped; the binding's own stop after it is answered with the host's cleanup | adapter `output_a_binding_does_not_read_is_bounded_and_stops_the_harness` |
| S11 | No host named, unknown host, host no longer configured | Here, never SSH; refused `environment_not_configured`; refused, never run here | service `b_gate5_a_conversation_naming_no_host_never_reaches_one`, `b_a_host_the_configuration_does_not_name_is_refused_and_nothing_is_created`, `b_a_conversation_whose_host_is_no_longer_configured_is_refused_never_run_here` |
| S12 | A harness stopped right after its binding's last write | The last Input and InputClosed reach the host before the Stop; no drop recorded | adapter `a_stop_follows_the_last_input_and_drops_nothing` |
| S13 | A harness's stop racing its lease's End, or asked after it | No Stop once the End is queued; the stop is answered by the host's `Ended`, or after it by what the host recorded (`Account`) | adapter `a_stop_racing_the_lease_end_is_answered_with_the_hosts_evidence` |
| S14 | Connection lost right after Granted, before the service watches it | The lease's watch is taken at its grant, so it resolves at once and the conversation stops as lost | adapter `a_connection_lost_before_its_watch_is_asked_for_is_still_seen` |
| S15 | The network goes silent; the stream does not end | Gateway: keepalives while idle. Host: past 45 s every lease ends as lost, recorded, and serving ends | adapter `an_idle_connection_sends_keepalives`, host `a_silent_gateway_is_lost_and_serving_ends`, `keepalives_keep_a_quiet_gateway_served` |
| S16 | A stop, an abandoned harness, an abandoned hold, or a close that gave up, while the host's queue is full | Each Stop and End is delivered once there is room, after the input before it; a lease's End waits for every pump under it, so it follows a Stop already asked (a harness not asked to stop sends none: the End stops it) | adapter `a_stop_or_end_asked_while_the_queue_is_full_still_reaches_the_host` |
| S17 | `Account`, or `End` of a lease not held, while that lease's own End is under way on the host | Answered with that End's cleanup once recorded, never `uncertain` from a ledger that does not hold it yet | host `an_account_asked_while_the_lease_is_ending_answers_that_end` |
| S18 | A stop's answer when the host takes every step it may | The gateway waits through all of them | adapter `a_stop_is_waited_for_through_every_step_the_host_takes` |
| S19 | A creation retried, or its receipt read, naming another environment | A conflict: the environment is part of the creation's fingerprint, and `conversation.receipt` repeats it; a reopen never moves a placed conversation | `creation_commands::a_creation_identity_refuses_a_changed_environment`, service `b_a_reopen_keeps_the_host_the_conversation_was_created_on` |
| S21 | The gateway's audit cannot record an output overflow or a lost connection | The harness is still stopped and the lease still ended, but neither settles as confirmed: the harness's stop answers uncertain and the lease's end has no evidence, so it is Interrupted. A dropped frame's record failing is only logged, as no lease transition depends on it | adapter `an_overflow_whose_audit_fails_is_not_settled_as_confirmed`, `a_loss_whose_audit_fails_leaves_the_lease_unanswered` |
| S22 | A close that failed while the host confirmed the lease's end | The host's confirmation answers only the close's doubt about what it still held; a failed audit, a failed save or any other failure of the close stays in its answer | service `b_a_hosts_confirmed_release_answers_only_cleanup_uncertainty` |
| S23 | A harness stops reading its input, past the host's input queue | The host records `input_overflow`, stops the harness, and says `Stopped` unasked (uncertain when that record failed); the gateway fails the channel: writes fail, output ends, its stop answers the host's cleanup | host `input_a_harness_does_not_read_stops_it_and_says_so`, `an_unrecorded_input_overflow_stops_the_harness_uncertain`, adapter `input_a_harness_does_not_read_fails_its_channel` |
| S24 | A message linking a file by its path on this machine, for a conversation on a host | Refused `linked_file_unreachable` before its command is staged or anything is recorded or sent: the host reads its own files, where the path names nothing or something else. Images carry their bytes and are taken. The panel offers "Add images" alone there and refuses a picked or dropped non-image with its reason | service `b_a_file_linked_by_path_is_refused_for_a_conversation_on_a_host`, `a_submit_linking_a_file_is_refused_on_a_host_before_it_is_staged`, panel `use-file-attachments-picker.test.ts`, `composer-tray.test.tsx` |
| S25 | A conversation on a host, shown in details | Its runtime's workspace is the one the host's hello reported, carried on its lease; the gateway's own only for a conversation run here | service `b_a_conversation_on_a_host_shows_the_hosts_workspace` |
| S20 | A draft names a host the catalog no longer offers | The panel drops it from the draft, which then runs here as "Run on" shows | panel `use-agent-choices.test.ts` |

Slice B's lease rows, beside slice A's above:

| Row | Over SSH |
| --- | --- |
| L1, L5, L7 | yes: rows S1 and S6 |
| L2 | yes: S2 to S5, recorded as Refused with the host's reason |
| L8 | yes: an end with no answer is Interrupted (S5); late evidence accounts at the next opening, as slice A |
| L9 | yes: S8 on both sides, and the lease's own fence as slice A |
| L10 | in part: a lost connection ends the lease as lost at once (S7); there is no reconnect budget and no resume at a cursor |
| L11, L12 | yes: the next opening asks the host (`Account`), as slice A asks the in-process environment |
| L13 | yes: the gateway's one slot per conversation, and the host refuses a second grant of a lease id its audit records (S4) |
| L17 to L19 | not in slice B: no idle sleep and no low-disk pause yet |

**Not in slice B.** First-use install (slice F, below); a reconnect budget; idle sleep and low-disk pause;
`environments.list` health; previews and artifacts; MCP servers for an
agent on a host; OpenCode on a host; deleting the provider's own session on
the host when a conversation is deleted (the erase answers `no_handler` for
a placed conversation, and the host keeps it); rotating the host ledger;
a passphrase or second factor prompt (`BatchMode=yes` refuses instead).

### Slice C: `environments_list` and `run` for the agent (#700)

**What the agent gets.** Two tools, `environments_list` and `run`, on a
server the gateway serves itself, `nessa-environments`. It is offered to a
conversation's harness beside its configured MCP servers, as one more
stand-in (`nessa mcp-relay`), and reached through the same relay socket,
admitted by the conversation's grant and a digest of the server's
configuration. The tools exist only when `config.json` names
`environmentTools` and the agent's runtime has tools on; otherwise the
harness is never told of them. A stand-in handed out under another tool
policy, or by another gateway run, is refused `configuration-changed`, so
an outdated tool list grants nothing. A `run` reaches the person's
ordinary approval cards because the harness asks before an MCP tool call
as before any other, and `run` is marked `destructiveHint`.

**Deviations from "What the agent gets", and why.**

- The tools are served in the gateway's own process, not by `nessa-mcp`.
  A command lease is a record in the conversation's stream, written under
  the agent lease it nests in, and only the conversation service holds
  that stream and knows the turn running now; a separate process would
  need a second authority for both. The relay already knows whose
  conversation a stand-in belongs to (its grant), so it hands each call to
  the service with that identity, and the service decides.
- The names are `environments_list` and `run`, not `environments.list`: a
  model API's tool names allow letters, digits, `_` and `-` only.
- No product method stands behind them yet (`environment.list`,
  `environment.run`). A surface's `run` would need a receipt for its
  `requestId` across a gateway restart, which a command bounded by its
  call does not keep; both methods come with the first surface that asks.

**The contract settled here** (formerly an unresolved contract):

| What | Settled as | Why |
| --- | --- | --- |
| Lifetime | Bounded by its tool call. A command is stopped when its timeout passes, when its call is cancelled or its stand-in goes, when its conversation's grant is revoked, or when its parent agent lease ends (L15); its end is recorded while that agent lease is still the conversation's latest, and only logged once a later one replaced it, whose predecessor's end already accounts for it. No receipt to poll | A command outliving its call needs a receipt and a store the person can read later; that is a later slice, if any. A long build fits a long timeout |
| Timeout | 120 s when the call names none; at most 1 h. A host stops a command past it and answers `timed_out` | |
| Output | The host keeps the newest 64 KiB of both streams together (one frame) and counts what it dropped; the record keeps the newest 2 KiB of each, as text, with both streams' sizes and the dropped count | output is evidence, bounded like every record; the agent's answer carries the 64 KiB |
| Artifacts | Its own publish point, opened with the grant and closed when the command lease ends. A file it publishes is kept with that command lease as the cause and the command's actor as who asked; `run` lists each one. `artifacts_publish` (slice D3a) still publishes only under the agent's own lease, and refuses a command host the agent does not run on `environment_not_leased` | |
| Concurrency | At most 4 commands at once under one agent lease; a fifth is refused `budget_exceeded` | each holds a process scope on the host |
| What runs | `argv` exactly, no shell; at most 256 arguments and 4 KiB together; in the host's workspace, or a directory beneath it (at most 1 KiB) | |
| Its environment | The host's account, with its variables cleared to `PATH`, `HOME`, `USER`, `LOGNAME`, `TMPDIR`, `LANG` and `LC_ALL`; nothing encloses it (sandbox `none`). A host serves commands only when its own `config.json` says `envServe.commands: true` | a command does not inherit what the host's harnesses are started with; a host owner opts in |
| Who it runs for | The person whose turn is running, with the tool call as the request (`ActionContext`); a call with no turn running is not decided and nothing is recorded | the audit names the caller as initiator |
| Where | An SSH host the gateway names in `environmentTools.commandHosts`, each also in `sshHosts`. A turn a Drive grant started uses only those its grant's policy names too (`commandHosts`), and none when it names none; `environments_list` shows that turn `here`, the conversation's current placement, and only the hosts its policy names. `here` runs no commands: the agent's own shell tool is its way to run one here | the gateway's tool policy is per host, and a grant's per grant; both are asked of the command policy in Cedar (`commands.cedar`, ADR 803 step 4) |
| Tool policy | `allowPrograms` (when given) and `denyPrograms`, each a program's file name; a denial wins, and with `allowPrograms` only a bare name (found on the host's `PATH`) is allowed, so a file the agent wrote under an allowed name is not run. It is a policy, not a sandbox: an allowed program can run another | |
| Stopping | The gateway ends the command lease; the host stops the command (2 s grace, then forced, then the last of its output), answers `Ran`, then `Ended`. The gateway waits at most the command's timeout, 10 s for its stop (`COMMAND_STOP_WAIT`), and an answer's 15 s, then calls it unanswered and asks the host what it recorded | |

```mermaid
sequenceDiagram
    participant M as Harness (model)
    participant R as Stand-in and relay
    participant T as nessa-environments (gateway)
    participant C as Conversation service
    participant A as SSH adapter
    participant H as nessa env serve on the host
    M->>R: tools/call run {environment, argv}
    R->>T: call for the grant's conversation
    T->>C: run_command(conversation, call)
    C->>C: the running turn's person, its Live agent lease
    C->>C: grant, tool policy, sandbox, budget
    alt refused
        C->>C: CommandRefused{refusal, actor}
        C-->>M: refused, with its code
    else admitted
        C->>A: grant(lease, command)
        A->>H: GrantCommand
        H-->>A: Granted
        C->>C: CommandIssued{actor} under the agent lease
        A->>H: Run
        H->>H: Shepherd runs argv, NESSA_ARTIFACTS set when the point opened
        H-->>A: Published, while it runs
        A-->>C: kept, the command lease as cause
        H-->>A: Ran{end, stdout, stderr, droppedBytes, cleanup}
        A->>H: End, after every file already offered is answered
        H-->>A: Ended
        C->>C: CommandEnded, after those files are answered
        C-->>M: exit, output, and the files
    end
    Note over M,H: a cancelled call, a revoked grant, or the parent's end: End, then Ran{stopped} and Ended
```

**Command leases publish** ([#766](https://github.com/nessalabs/nessa-agent/issues/766)).

A command lease gets the same publish point a harness lease gets. The host opens it when the command is granted and passes its address into the cleared environment as `NESSA_ARTIFACTS`, and only then. The process publishes through that point; the host stages, records, and offers the file on the command lease's route, the same frames a harness uses. The gateway keeps it with an artifact collector of the command's own, a fresh per-lease budget, and records it before `CommandEnded`. `run` lists each file it kept or refused, at most the lease's file budget: held, already held, or refused. One offered past that list is answered `budgetExceeded` and not listed.

The cause is one value. The conversation's artifact record and the attachment hold both name the command lease, and the actor is the person the command runs for (the `CommandIssued` actor, the tool call as the request). A record is admitted only while that command is still in the live parent lease's commands. Once `CommandEnded` drops the command, the file is historical and kept as written, as a file under an earlier agent lease is.

No new Cedar action. The command was already admitted by `command.run`. Publishing is that command's output.

| Row | Situation | Outcome |
| --- | --- | --- |
| C12 | The command publishes through its point while it runs | Staged, offered, kept with the command lease as cause and the command's actor as initiator; `run` lists it held |
| C13 | The command ends, or the connection is lost, with a file still unanswered | The point closes. An end the gateway asked answers `leaseEnded`. A loss leaves the file unanswered |
| C14 | The publish point cannot be opened | The command still runs. The runner is told of no point. `run` lists nothing |
| C15 | The file would pass the command's own file or byte budget, or the conversation's record cap | Refused, nothing read, listed on the result. The command still returns. The budget is the command's, not what the parent agent lease has already spent |
| C16 | The file cannot be recorded, or the path is not one this build accepts | The host is told the refusal, nothing is held, `run` lists it, and the command's end is still recorded |
| C17 | The command's `Ran` arrives and no End was asked | End is asked after every file already offered is answered. The route stays until the host's `Ended`, so a copy still being read is read through, and the host closes the publish point. The publication stream ends with `Ran`, so collecting does not wait for `Ended` |
| C18 | A later command is granted while an earlier one's `End` is not yet processed | The earlier command stays, and its publish point stays open, until its own `End` or the connection is lost |
| C19 | The host never closes the publication stream, or the caller is gone, while files are still being collected | Collection stops at the publish-call bound, or at once when the caller is gone. What was already kept is listed, and the command's end is still recorded |
| C20 | A file is offered after `run` already lists the lease's file budget of publications | Answered `budgetExceeded`, nothing read, and not listed. What was already listed stays. The command still ends |
| C21 | The host drains after a command's `Ran` and before its `End` | The command stays held and its publish point stays open. Serving ends once that `End` is asked |
| C22 | The host says `Ran`, keeps the connection up, and never answers `Ended` | Once `End` is queued, the route is released after the command stop wait. Its organization command place is given back |

Invariants:

- The record and the hold name the same lease: the command's.
- Collection finishes before `CommandEnded` is recorded, so the command is still live to admit the record.
- `route.command` stays true for a command lease that publishes. Having a publish channel does not make it an agent lease.
- The cleared environment gains `NESSA_ARTIFACTS` only when a point opened. It does not gain the harness's variables.
- A command served through the relay and the same command served directly leave the same command-ledger checkpoint: granted, started, ran, ended (`docs/design/auth/relay.md` RL14).
- A drain stays open while a command lease is still held, including one whose `Ran` was already said. Its `End` is what lets serving finish.
- `run` lists at most the lease file budget (`artifact.environment_files`). A file offered past that is answered `budgetExceeded`, unread, and not listed.
- A command route whose `Ran` was said and whose `End` is queued is released if `Ended` does not arrive within the command stop wait (`command.stop_wait_ms`). The organization command place goes with the route.

Alternatives that lose:

- The attachment hold names the command lease while the artifact record names the parent agent lease. Two causes for one file.
- Give the command the harness environment so `NESSA_ARTIFACTS` is already set. The command would inherit the harness's credentials.
- A second publish protocol for commands. A second authority beside the artifact channel.
- Share the parent collector's spent budget. A command's room would depend on what the agent had already published.
- A new Cedar action for the subprocess. Cedar already admitted the command; a second decider would split one grant.

**Review brief.** Intended behavior: a command publishes through its own point and `run` lists the files with the command lease as their cause; a command reached only through the relay leaves the same command-ledger checkpoint as one reached directly. Owned scope: that checkpoint (#706) and the publish path (#766). Gates 13, 15, 16 and 18. Known limit: a file the process did not wait to hear collected can be settled `leaseEnded` on the host when `End` arrives, while the gateway may still be reading it — the same class of split as a harness lost against an end that was asked. Local discovery is out of scope, and slice I of ADR 252 stays open because of it.

**Records.** Three lease records, each naming its parent agent lease:
`command_issued` (terms and actor), `command_refused` (terms, refusal and
actor) and `command_ended` (exit, output and cleanup). Only an issued,
unended command is kept in the saved lease, so a reader sees what runs
now and the view shows its count; the rest stay in the stream as evidence.
A `command_ended` that arrives after its parent is final, while that
parent is still the latest lease, is accepted as late evidence, once, and
only for a command that was live when the parent ended: its `command_issued`
stays in the saved lease until that end arrives, so a resumed lease still
knows which ends are owed. A command
refused before it reaches a host is still recorded, with who asked. A
`command_issued` that could not be saved is kept with a `command_ended`
(`not_started`) beside it, so a later save never shows a command that ran
forever. A call cancelled before its grant asks nothing of the host; one
cancelled during the grant is issued, never run, and ended. A
`command_ended` that cannot be saved, even once more, stays retained for
the next save, and the answer says `recorded: false` as an error with the
command's output, so the agent knows it ran and the records do not hold
it yet. Output is counted per stream as captured; what was dropped past
the bound is one total for both, since the capture drops from both
together.

**Orderings slice C meets.**

| Row | Input or order | Decision | Test |
| --- | --- | --- | --- |
| C1 (L14) | `run` during a turn, on a granted host, with an allowed program | `command_issued` naming the turn's person and the call, the command runs on the host, `command_ended` with its exit and output; the view counts it while it runs | service `l14_a_command_runs_for_the_persons_turn_under_its_agent_lease_and_its_end_is_recorded`, adapter `a_command_runs_on_the_host_and_answers_how_it_ended_and_what_it_printed`, host `crates/nessa-env-serve/tests/serve.rs` command tests |
| C2 | An environment not granted or not named, `here`, a denied program, a sandbox other than `none`, a fifth command, an unreachable host | Refused, typed, and recorded with who asked; nothing runs | service `l14_each_refusal_is_typed_recorded_for_the_turns_person_and_runs_nothing`, adapter `a_command_is_refused_by_a_host_that_runs_none_or_cannot_be_reached` |
| C3 (L15) | The call cancelled, or its stand-in gone | The command is stopped on the host, and ends `stopped` with the parent's cause when the parent is ending, else `closed` | service `l15_a_command_whose_caller_went_away_is_stopped_and_its_end_recorded`, adapter `a_stopped_command_is_stopped_on_the_host_and_answers_the_stops_cause`, relay `a_cancelled_call_is_stopped_and_not_answered` |
| C4 | The conversation's grant revoked while a call runs | Every call on that stand-in is stopped and its connection ends | relay `a_stand_in_gone_or_a_grant_revoked_stops_every_call_and_ends_the_connection` |
| C5 | Tools not configured, or a stand-in from another policy or run | No tool offered; a stale stand-in refused `configuration-changed` | config `environment_tools_are_off_until_configured`, relay `a_stand_in_handed_out_for_another_configuration_or_line_too_long_is_turned_away`, composition `the_built_in_server_is_handed_over_beside_the_configured_and_takes_its_name` |
| C6 | No turn running | Not decided; nothing recorded | service `a_command_with_no_turn_running_or_no_tools_configured_records_nothing` |
| C7 | The connection lost while a command runs | The host stops it as lost and records it; the gateway answers `unanswered` | adapter `a_command_whose_connection_is_lost_is_unanswered_with_what_the_host_recorded` |
| C8 | A granted command never run | Its End reaches the host, which ends it | adapter `a_granted_command_never_run_is_ended_on_the_host` |
| C9 | A command's end, or its issue, cannot be saved | An unsaved issue never runs and never counts; an unsaved end is answered `recorded: false` and saved by the next save | service `a_command_whose_issue_cannot_be_saved_never_runs_and_never_counts`, `a_command_whose_end_cannot_be_saved_says_so_and_its_end_is_saved_later` |
| C10 | A command ends after its agent lease ended | Recorded beside the final parent as late evidence; an end whose parent a later lease replaced is answered `recorded: false` and logged in full | service `a_command_that_ends_after_its_agent_lease_ended_is_recorded_as_late_evidence` |
| C11 | A bare program name, with the workspace, `.` or an empty entry on the host's `PATH` | Looked up only in absolute `PATH` directories outside the workspace, and run by that path; not found is `not_started` | host `a_file_written_in_the_workspace_is_never_run_under_a_bare_name`, `a_bare_name_is_searched_for_only_outside_the_workspace_in_absolute_directories` |

**First use.** A `run` on a host with no copy of this build installs one
first, as an agent lease does (slice F), and its install records name the
command's lease. A host that cannot take one refuses the call with
`environment_platform_unsupported` or `environment_install_failed`.

**Not in slice C.** Commands here, on a paired peer or a worker;
receipts for a command that outlives its call; the `environment.list` and
`environment.run` product methods; artifacts; a sandbox other than `none`;
per-person tool policy (the policy is the gateway's).

### Slice F: first-use install over SSH (#703)

**What is installed, and where.** Only `nessa` itself: this gateway's own
executable on a host it runs on — the same system and processor, and on
Linux the GNU C library it links. On a host of another platform it is that
platform's build of the same sources, which a release publishes and this
build pins (below, [#734](https://github.com/nessalabs/nessa-agent/issues/734)).
Either copy speaks this build's lease protocol, which is a fingerprint of
its sources; a build that pins none (every development build) refuses a
host of another platform (`environment_platform_unsupported`) rather than
send something unverified. It goes to `~/.nessa/env/<digest>/nessa` on the
host, `<digest>` the copy's SHA-256: the directory names the exact bytes,
so the gateway runs exactly its own build. The serve command and the probe
look for this build's own digest first, then each pinned one, and use the
first copy kept there. A build whose lease
protocol is unchanged but whose harness or dependencies changed (the host
runs the harness too) is absent until it is installed, a host keeps one
copy per build, and two gateways of different builds never replace each
other's. The protocol is still checked on the copy itself. Every build on a
host shares that host's data directory, and so its one serving lock and its
lease ledger: the ledger is `env_serve`'s, all of whose sources the
protocol names, so builds of one protocol read it alike, and one still
serving holds another off as `environment_busy`. The serve command runs that
path and no other; a `nessa` the host's search path would find is never
used. The harness, its account and its credentials stay the host's own
(below).

```mermaid
sequenceDiagram
    participant G as Gateway (SshEnvironment)
    participant A as Gateway audit
    participant H as Host over ssh
    G->>H: sh -c 'exec ~/.nessa/env/D/nessa env serve' (D: this build's SHA-256)
    alt this build is there
        H-->>G: Hello with protocol P, as slice B
    else nothing there
        H-->>G: the stream ends with nothing said
        G->>H: probe
        H-->>G: absent, with its system, processor and C library
        alt neither this build nor any it pins runs there
            G->>A: InstallRefused platform
            G-->>G: refused environment_platform_unsupported
        else it runs there, or a pinned release build does
            G->>G: open this executable again (still D?), or the release build (its pin?)
            G->>A: InstallStarted, before a byte is sent
            G->>H: upload: the bytes on stdin, the digest and P in the command
            H->>H: private temporary file, then its SHA-256 equals the digest?
            H->>H: it runs, and env protocol says P?
            H->>H: rename into ~/.nessa/env/D/nessa
            H-->>G: installed, or refused with the reason and what it saw
            G->>A: Installed, or InstallRefused with the reason
            G->>H: the serve command again, then the hello checked as always
        end
    end
```

**Defaults chosen.**

| What | Default | Why |
| --- | --- | --- |
| When it runs | Only when opening a lease, after the serve command's stream ended with nothing said; a host already serving this build gets no probe and no write. Accounting for a lost lease never installs. A probe that finds the copy there (another gateway of this build just put it there) is followed by one more connection, as an install is | gate 2: a host with the right version is not touched; a copy installed only to account could answer nothing but `not_held` |
| Commands | each one `sh -c '<script>'`, the script with no single quote, `!`, backslash or newline, and only hex put into it | `sshd` hands the command to the account's login shell; bash, zsh, fish and tcsh all pass one single-quoted word on unread (each run for real, below) |
| Present | an executable at this build's path (its SHA-256) whose `env protocol` says the protocol; one that no longer runs (a C library changed, a home now mounted without execution) is absent, so it is installed again or refused with the reason | |
| Platform | `uname -s`, `uname -m` (`arm64` read as `aarch64`, `amd64` as `x86_64`), and `getconf GNU_LIBC_VERSION` for the GNU C library | a GNU build fails to load without it; no Rosetta or emulation is assumed |
| Verification | on the host, before anything is found there: its SHA-256 (`sha256sum`, or `shasum -a 256` on macOS) must be the digest taken of the bytes sent, then the copy must run and `nessa env protocol` must print this build's protocol; then one `mv` within `~/.nessa/env` | a copy cut short, damaged, unrunnable (an old C library, a home mounted without execution) or of another build is never put where the serve command finds it |
| The bytes sent | the executable opened when the gateway starts (on Linux `/proc/self/exe`, elsewhere what `current_exe` names then) and held, so an update that later puts another file at its path is neither measured nor sent; measured once per process for the serve command, read from its start for each send, one send at a time, and a send whose bytes no longer match the measurement is not made (`source`); `ssh` compresses them on the way | a path can name a newer executable than the one running |
| Files | the directory made under umask 077; the copy mode 700; a temporary file left by an install cut off is removed by a later install after 60 minutes | |
| Timeouts | probe 30 s; upload, verification and placing 10 minutes. An upload whose answer is lost is probed again: a copy found there is recorded `InstallFound` (no digest claimed: another gateway of this build may have placed it) and used; none found is recorded `InstallUnsettled`, never refused, and the lease is refused `environment_unreachable` | the rename may have happened before the word was lost, or may still happen: the host's script is not stopped by the gateway giving up, and a copy it places is verified and served to a later lease, recorded `Connected` |
| Gateway audit | Each install record names the host and the lease whose opening found no copy, which joins it to that lease's issuance and actor and pairs a start with its outcome (a lease opens at most one install). `InstallStarted` before the first byte (and nothing is sent if it cannot be recorded), then `Installed`, `InstallFound` (below), `InstallUnsettled` (below) or `InstallRefused` with its reason (`platform`, `source`, `release`, `fingerprint`, `version`, `unrunnable`, `digest_tool`, `failed`) and what the host said | the install's evidence beside slice B's connection records |
| Refusals | the host's platform, `environment_platform_unsupported`; a release build not downloaded or not its pin, a fingerprint, an unrunnable copy, no digest tool, or a step that failed, `environment_install_failed`; a copy that speaks another protocol, `environment_version_mismatch`; no answer, `environment_unreachable` | each said in the composer; an install refusal is stored as `refused_v3`, a kind earlier builds read as unreadable rather than corrupt |
| Old copies | kept | a gateway of an older build may still use its own; removing them is a later `nessa env` command |
| Retries | none of its own: each lease that opens on a host without this build tries the install again, sending the whole build | known limit: a host whose link is too slow for the timeout, or that keeps refusing, is sent the build on every attempt |

**Orderings.** Each row has its test, in
`tests/conversation/ssh_environment.rs` (the installer against a scripted
host), `crates/nessa-env-serve/tests/install.rs` (the host's commands, run by this
machine's own `sh` with its own tools, so on Linux and macOS in CI) and
`tests/env_serve_binary.rs` (the real binary installed and served).

| Row | Input or order | Decision | Test |
| --- | --- | --- | --- |
| F1 | The host serves this build | Nothing probed, nothing written; only the connection recorded | `a_host_with_this_build_is_not_touched` |
| F2 | Nothing there, the host runs this build | Probed, recorded, sent with its digest, verified, placed; recorded installed; served | `a_host_without_this_build_gets_it_installed_and_then_serves`, `an_upload_that_verifies_is_installed_where_the_probe_and_serve_look`, `this_build_installs_on_a_host_without_it_and_then_serves_there` |
| F3 | Another system or processor | Refused `environment_platform_unsupported`; nothing sent | `a_host_this_build_cannot_run_on_is_refused_and_sent_nothing`, `a_build_runs_only_on_its_own_system_and_processor` |
| F4 | Bytes that are not the ones sent, or cut short | Refused `environment_install_failed` with the digest the host saw; nothing left | `bytes_that_are_not_the_ones_sent_are_refused_and_nothing_is_left`, `a_copy_cut_short_is_refused_by_its_fingerprint`, `an_install_the_host_refuses_is_refused_with_its_reason` |
| F5 | A copy speaking another protocol | Refused `environment_version_mismatch` with the protocol it said; nothing left | `a_copy_speaking_another_protocol_is_refused_and_nothing_is_left` |
| F6 | A copy that does not run, no digest tool, a step that fails | Refused `environment_install_failed` with its reason | `a_copy_that_does_not_run_there_is_refused`, `a_home_that_cannot_hold_it_is_a_failed_step` |
| F7 | The probe says present, yet nothing served | Refused `environment_unreachable`; nothing written | `a_host_that_has_this_build_and_does_not_serve_is_unreachable_and_untouched` |
| F8 | The install, or its outcome, cannot be recorded | Its start unrecorded: nothing sent. Its `Installed` or `InstallFound` unrecorded: not used, `environment_install_failed`; the verified copy stays and serves the next lease, recorded `Connected`. Its `InstallRefused` unrecorded: `environment_install_failed`, not the host's reason | `an_install_that_cannot_be_recorded_sends_nothing`, `an_install_whose_outcome_cannot_be_recorded_is_not_used`, `an_install_refusal_that_cannot_be_recorded_is_a_failed_install` |
| F9 | A command reaching a login shell other than `sh` | Passed to `sh` whole | `every_command_survives_any_login_shell`, `every_command_runs_the_same_through_each_login_shell_here` (each of bash, zsh, fish, tcsh, dash and ksh the machine has), and over real `ssh` below |
| F10 | A home whose path has spaces | Used as it is | `a_home_with_spaces_in_its_path_is_used_as_it_is` |
| F11 | The upload's answer lost after the copy was placed | Probed again; found, so recorded `InstallFound` and served | `an_upload_whose_answer_was_lost_is_found_installed_by_the_probe` |
| F12 | The probe or the upload not answered in time | Refused `environment_unreachable`; nothing sent after an unanswered probe; an unanswered upload whose copy is not found is recorded `InstallUnsettled`, not refused | `a_probe_or_upload_not_answered_in_time_is_unreachable`, `an_upload_neither_answered_nor_found_is_unsettled_not_refused` |
| F13 | An account of a lost lease on a host without this build | Nothing installed; no evidence, so Interrupted | `an_account_never_installs` |
| F14 | A copy there that no longer runs or speaks another protocol | Absent, so installed again | `a_copy_that_no_longer_runs_or_speaks_another_protocol_is_absent` |
| F15 | Another build of the same protocol on the host (a harness or dependency change) | Not this build's path, so absent: this build is installed and served beside it | `an_upload_that_verifies_is_installed_where_the_probe_and_serve_look`, `a_host_without_this_build_gets_it_installed_and_then_serves` |
| F16 | The executable replaced at its path, or its bytes changed since they were measured | The file opened at start is still the one measured and sent; bytes that no longer match are not sent: `InstallRefused` `source`, `environment_install_failed` | `an_executable_replaced_at_its_path_is_still_the_one_measured_and_sent`, `an_executable_replaced_since_it_was_measured_is_not_sent` |
| F17 | Something other than a file where the copy goes (a directory at `~/.nessa/env/<digest>/nessa`) | Nothing is moved into it: `InstallRefused` `failed` `publish`, `environment_install_failed` | `a_directory_where_the_copy_goes_is_a_failed_step_and_nothing_goes_in_it` |
| F18 | A login shell that prints a long banner before the answer | Its output is read to the end and only the last 4 KiB kept, so the answer on the last line is still read | `a_long_login_banner_does_not_hide_the_answer` |
| F19 | A host of another platform, from a release that pins its build (#734) | The pinned build is downloaded once (kept in the gateway's `host-builds` under its digest), sent with its digest, verified and placed by the host as any copy, recorded with that digest, and served | `a_host_of_another_platform_gets_the_release_build_pinned_for_it`, `a_gateway_of_another_platform_installs_its_release_build_with_the_hosts_own_scripts`, `a_release_build_is_downloaded_once_and_kept_by_its_digest` |
| F20 | A download that is not the pinned bytes, longer than its pin, or not reached | Refused before a byte is sent: `InstallRefused` `release` (with the digest it had), `environment_install_failed`; nothing kept | `a_release_build_that_is_not_the_pinned_one_is_refused_and_sent_nothing`, `a_download_that_is_not_the_pin_is_measured_and_not_kept`, `a_download_longer_than_its_pin_or_failed_is_an_error_and_not_kept` |
| F21 | A pinned build whose copy speaks another protocol | Refused by the host's own check: `environment_version_mismatch` | `a_release_build_speaking_another_protocol_is_refused_by_the_host`, `a_gateway_of_another_platform_installs_its_release_build_with_the_hosts_own_scripts` |
| F22 | A platform nothing is pinned for, a build with no pins (a development build), or pins that do not read | Refused `environment_platform_unsupported`, nothing downloaded | `a_platform_nothing_is_pinned_for_is_still_refused`, `a_host_this_build_cannot_run_on_is_refused_and_sent_nothing`, `pins_that_do_not_read_are_refused_whole` |
| F23 | A host keeping another platform's copy of this build | The probe and serve command find it among the digests, so it is served and not installed again | `of_one_builds_copies_the_first_kept_there_is_found_and_served` |

**Release builds (#734).** The release workflow builds a standalone `nessa`
for each target first (`host-builds`: macOS aarch64 and x86_64, Linux
x86_64 GNU), from the tagged commit, and then compiles each app build with
their SHA-256s and lengths (`NESSA_HOST_BUILDS`, as
`<target>=<sha256>:<bytes>`) and the release's download address
(`NESSA_HOST_BUILDS_FROM`); the release publishes them as
`nessa-<target>`. So the pin is part of the build that uses it, and nothing
is trusted at run time but the digest. A gateway downloads a platform's
build (HTTPS only, bounded by its pinned length) the first time a host of
that platform needs it, and keeps it under its digest; a kept copy that no
longer measures is downloaded again. A draft release serves no downloads,
so this works once the release is published.

**Local builds carry the Linux build.** A Boat VM runs Linux x86_64, so a
Mac app built locally needs that build too, and no release exists for it.
A local macOS build (`scripts/desktop/prepare-runtime.mjs`) cross-builds
the Linux `nessa` from the same checkout with cargo-zigbuild (glibc 2.35, as
the release's Ubuntu 22.04), compiles the gateway with its pin and
`NESSA_HOST_BUILDS_FROM=bundled`, and ships the file in
`runtime/host-builds/`. `bundled` means that folder beside the gateway's own
executable; the file is read with the same length bound and digest check as
a download. A release's own pins skip this; `NESSA_SKIP_HOST_BUILDS=1`
builds an app that cannot start Boat chats, said in the build output.

**Verified on hosts.** The host commands run on both CI systems (Linux and
macOS) with their own `sh`, `uname`, digest tool, `mktemp`, `find` and
`mv`, through each login shell the runner has (macOS: bash, zsh, tcsh),
and the real binary is installed and served through them on both.
Over real `ssh`, `first_use_over_real_ssh` (run by hand, given hosts)
installed, served and leased on Linux accounts whose login shells were
bash, fish, zsh and tcsh, and then found each copy and touched nothing.

**The harness's account.** First use creates no account. Creating one
needs root, which `BatchMode=yes` cannot ask for, and an account Nessa made
would change what the person's own SSH trust means. The harness runs as the
account the destination logs in to, with that account's own `config.json`
naming its harness and its own sign-in: the environment authority holds the
provider's credentials (ADR 252), and the gateway sends none. A person who
wants the harness apart from their own files makes that account themselves
and names `harness@host`; the sandbox profile stays the harness default
either way, and the conversation names the destination, account included.

## Three transports, one contract

| Transport | For | Who connects to whom | Authentication | Reachability |
| --- | --- | --- | --- | --- |
| In-process port | This machine (the default) | Nobody; a function call | None needed | None needed |
| SSH | Machines you already have shell access to | The gateway runs `nessa env serve` over `ssh host`, installing it there on first use, and multiplexes the lease frames over its stdio | SSH's: your keys, your agent, your config | Whatever makes the host reachable today: LAN, Tailscale, a VPN, a bastion |
| Paired | Phones, other people's gateways, hosted workers | The less reachable or less trusted side connects **outbound** to the gateway; the relay carries it when neither can reach the other | A credential bound to a key, issued once by pairing, revocable in one row | LAN discovery, then direct, then relay |

The frames are the same on all three; only the pipe differs. That is what
keeps the gateway's conversation code from knowing where an agent runs.

**Why SSH is the first remote transport.** It is already there, already
authenticated, already reachable on every machine a developer owns, and it
is what people reach for first ("SSHing into that machine is pretty good
already"). VS Code's Remote-SSH, Codex's self-hosted executor and Cursor's
self-hosted workers all run the agent where the files are and carry the
control connection over something that already exists. Nessa does the
same, and builds no VPN.

**Why pairing is the second.** A phone has no SSH server; a friend will not
give you a shell; a container's lifetime is minutes. For these, the
existing pairing flow (an eight-character code, OPAQUE, a key-bound
credential) is the one way in, and the connection is outbound from their
side so nothing inbound ever opens on a machine that is not yours. A relay
is the fallback, and it forwards TLS it cannot open because the gateway's
key was pinned at pairing.

**Keeping every transport on one protocol.** A gateway speaks only its own
lease protocol, so every update of the gateway that changes it would strand
the machines serving it. Each transport gets the gateway's build its own way.
Over SSH the gateway installs it (above), and a cloud VM gets it over its own
SSH connection (ADR 1160). A paired machine dials in, so the gateway cannot
start anything there; instead it answers a hello on another protocol with
`VersionRefused{protocol}` and nothing else, and the machine decides.

```text
paired machine ── Hello{P'} ──▶ gateway ── VersionRefused{P} ──▶ machine (connection ends)
machine: does its owner let this gateway run commands here? no ──▶ logs it, keeps dialing
machine ── UpdateWanted{os, arch, libc} ──▶ gateway (a new connection, first frame)
gateway ── Update{digest, size, P}, UpdatePart…, UpdateEnd ──▶ machine
machine: size, SHA-256 and `env protocol` == P? ──▶ environment/builds/<digest>/nessa
  ──▶ exec it with the same arguments; later starts of the old build exec it too
```

These frames (`nessa_protocol::build_update`) are the one part of the
contract that never changes shape, so a machine and a gateway of any two
builds can still agree on how to bring one to the other. The machine's owner
decides through the same lease policy that decides its leases
(`build.update`, allowed with commands only): a gateway that may run any
command there could replace the build anyway, and one allowed only agents,
whose harnesses may be sandboxed, never gets a build run outside them.

## Connecting to a dev environment

The goal is that reaching a dev box through Nessa feels like `ssh` and
costs nothing more than `ssh` already cost you.

- **Name it the way you already do.** An environment over SSH is any
  OpenSSH destination: a `~/.ssh/config` alias, `user@host`, a Tailscale
  name. Nessa drives the system OpenSSH client, so your keys, agent,
  jump hosts and per-host options are inherited and never retyped. Nessa
  manages no SSH keys and issues no credential for a host.
- **One session, three channels.** The gateway opens one multiplexed SSH
  session per environment and carries the lease frames, the artifact
  channel and any previews on it. Nothing else is opened; nothing listens
  on the host.
- **Nothing installed until asked.** The first lease installs
  `nessa env serve` ([first-use install](#slice-f-first-use-install-over-ssh-703));
  until then the host is untouched, and a host that has this build is never
  touched. A host this build cannot run on, or a copy that does not verify,
  is a typed refusal the composer says.
- **Agent forwarding is never used**, and the environment doctor says so
  if a host's config turns it on. The host's key is pinned through the
  same `known_hosts` your shell trusts; a changed key is a refusal, not a
  prompt.
- **A sign-in is handed to you, not hidden.** When OpenSSH needs a
  passphrase or a second factor, the composer says so and offers a
  terminal; the lease waits with a deadline rather than hanging.
- **Reconnect is bounded and said.** A dropped connection retries within
  the budget; the lease is Live(lost) meanwhile and Ended(lost) after it
  (rows L10 to L12). The transcript shows the gap. Slice B has no budget
  yet: a dropped connection ends the lease as lost at once.
- **Health is in the list.** `environments.list` and the composer's chip
  show reachable, version, sandbox profiles, disk, paused or sleeping, and
  open previews, so an agent or a person can choose a box with its state
  in view.
- **A container on the host is an environment too.** A host may be asked
  to run the harness inside a container it starts (a dev container
  definition in the repository, or an image the lease names); that is the
  Container sandbox profile with the host as its environment authority.
  Deferred until the plain-host path lands.

## What the agent gets

Once the mesh exists, the agent should not need to know how any of it
works. It gets a few tools through `nessa-mcp`, the stdio MCP server that
already carries every Nessa-provided tool ([ADR 0012](../adr/todo/0012-agent-harnesses-and-optional-tools.md)),
and an environment is just a name it passes in. Every tool is a thin
wrapper over a product method the gateway already authorizes (slice C
serves the first two in process, ahead of their product methods; see
"Slice C" above for why); the tool
adds no behavior, keeps `requestId` for retries, and returns typed
refusals.

| Tool | What it does | Product method behind it | Gateway checks |
| --- | --- | --- | --- |
| `environments.list` | The environments this conversation may use: `here`, SSH hosts, paired peers and workers, each with platform, declared sandbox profiles, reachability now, and what this caller may do there (`agent`, `command`) | `environment.list` | Caller's grants; peers filtered to what they grant this principal |
| `thread.create` | Start a child conversation on a named environment with a prompt, a binding and a sandbox profile; returns the child's id and receipt | `conversation.create` with `environment`, under [ADR 329](../adr/todo/329-subagents.md) parent ownership | Caller's tool policy allows delegation; environment grants `agent`; budgets; parent closure fences children |
| `run` | Run one command on a named environment with a timeout and bounded output; returns exit status, captured output, and each file the command published (held, already held, or refused). `artifacts_publish` acts only under the agent's own lease, so a file the agent names on a command host it does not run on is refused `environment_not_leased` | `environment.run`: a lease whose work is a command | Caller's tool policy on the command (allowlist, deny patterns); environment grants `command`; sandbox profile; budgets; everything audited with the caller as initiator |
| `preview.open`, `preview.close` | Forward a loopback port the agent's own processes listen on to the surface's loopback for the life of the lease; returns the local URL once a request through it succeeds | The forward on the SSH session, or a bounded stream on a paired connection | The port is owned by the lease's process scope; HTTP, WebSocket and SSE only; recorded and shown; closed with the lease |
| `artifacts_publish` | Attach a file from where the agent runs to the conversation by digest; returns `held` or `alreadyHeld` with its digest, size and name, or a typed refusal (slice D3a, served in process) | The artifact channel, asked by the gateway (`Publish`) | Only under the conversation's Live agent lease, where the agent runs; the turn's person as initiator, the lease as cause; per-lease byte budgets |
| `artifacts_fetch` | Place a file the conversation holds, named by digest, media type and size, in the workspace where the agent runs; returns `placed` or `alreadyPlaced` with its path, digest, size and whether its end is recorded, or a typed refusal, `audit_unavailable` when it could not be recorded (slice D3b, served in process) | The artifact channel the other way, asked by the gateway (`Fetch`): sftp writes to a part on the host | Only under the conversation's Live agent lease, where the agent runs, on a host that opted in (`envServe.artifactsIn`); recorded asked for the turn's person before the host is asked, and ended once; every range read from the hold for the turn's person; per-lease byte budget; never replaces anything at the destination |
| `conversation.read`, `message.send`, `turn.cancel` | Already planned under 0012: read a thread's records, leave a note, stop a turn | Existing product methods | Existing grants |

The signatures are the same whatever the box: `run({environment:
"macmini", command: ["cargo", "build", "--release"], cwd: "nessa-agent",
timeout_s: 1200})` reads the same for `here`, for a build box over SSH,
and for a friend's worker, and the gateway answers with the same typed
outcomes. "Build the DMG on the Mac mini and show me the screenshots" is
then an agent calling `environments.list`, `run` a few times, and
`artifacts.publish`, with every step admitted, bounded and audited by the
gateway, and the person seeing the same approval cards they see for a
local shell command.

What the gateway refuses, typed: an environment the caller has no grant
on; a command the caller's tool policy denies; a sandbox profile the
environment cannot enforce; a budget exceeded; an environment unreachable
now, paused for disk, or asleep and failing to wake; a parent that is
closing; a preview port the lease's processes do not own. The agent can read the refusal and choose
another environment or ask the person.

**Why not let the agent `ssh macmini cargo build` itself?** It can, today,
if its permission mode allows the shell command, and nothing here forbids
a person from allowing that. But then the command runs under the agent's
own SSH keys, outside any Nessa policy, with no audit, no artifact, no
cleanup evidence and no per-person tool policy, and a friend driving the
conversation would inherit your SSH access. The `run` tool is the same
action with the gateway in the loop, which is the whole point of the
gateway. The sandbox profile can close the direct path where that matters.

## Reaching your gateway from outside

A gateway listens on loopback for its own machine's surfaces and, when
configured, on a native address for paired devices and peers. Getting a
phone on a cellular network to that address is a reachability question,
and Nessa's answer is to use what exists, in this order of preference:

| Way | How | What Nessa adds | Trade |
| --- | --- | --- | --- |
| Same LAN | The phone finds the gateway by local discovery or its last address | Nothing | Works only at home |
| Private overlay (Tailscale, a VPN) | The gateway's native listener binds its overlay address; the phone joins the same overlay | Nothing; Nessa does not know it is there | The overlay's own setup, once; strongest default |
| A tunnel (Cloudflare Tunnel, Tailscale Funnel, ngrok) | The native listener is published at a public name; the phone connects to it | Nothing, but the listener is now internet-facing | Simplest to explain; widest exposure; the gateway must hold up on its own |
| Nessa relay (#266) | Gateway and phone both connect outbound to a relay that pairs them by id | The relay; no inbound anywhere | Depends on a relay being run; the relay sees metadata |

In every case the gateway's native listener accepts **only** what pairing
minted. The connection is TLS with raw public keys on both sides: the
phone pins the gateway's key at pairing, and the gateway admits a session
only from a key it issued a credential to; every request then passes
current credential, receiver binding and owner admission before any read,
and Cedar before any command. An unknown key cannot complete the
protected session. The one unauthenticated path is enrollment itself, and
it exists only while an invitation is open: ten minutes, five attempts,
bounded frames, a 40-bit one-use secret, then it closes. A tunnel
therefore exposes a handshake and an enrollment window, not a product
API, and the honest statement is that an internet-facing listener is
exposed to denial of service and to any defect in that handshake, which is
why the overlay is preferred and the relay exists.

Today: one-use pairing and scoped device grants (#264) and authenticated
direct device-to-gateway reads over the native listener (#265) are done;
the listener exists only when `native.listenAddress` is in `config.json`;
the loopback `/session` socket refuses anything without a minted
credential; the relay is #266. The
tunnel and overlay rows need nothing from Nessa beyond that listener.

## The mesh

A gateway keeps a **peer table**: for every paired device or gateway, and
every SSH host it has been given, an id, a pinned public key, the grants in
each direction, and the last addresses it was reached at. That table is the
mesh. There is no coordination server, no overlay network and no address
assignment; Nessa rides on whatever network is there.

Finding a peer, in order:

1. **Local discovery.** A paired gateway announces itself on the LAN; a
   peer that hears it connects directly. (Syncthing's local discovery.)
2. **Last known address.** Try where it was last reached.
3. **Relay.** Both sides keep an outbound connection to a relay; the relay
   pairs them by id and forwards. Move back to direct when direct works.
   (Tailscale's DERP; Syncthing's relays.)

A tunnel's public name or an overlay address is just another last-known
address in that table. Trust never comes from the network. A peer is trusted because its key was
pinned at pairing, and what it may do comes from the grants in the table,
checked by Cedar on every command and every lease. Revoking a peer removes
its row; its next connection is refused.

Later, for ease of use, one gateway can **introduce** its peers to a new
device so a phone paired once sees the home server, the laptop and the
build box without three codes. That is Syncthing's introducer and is
deferred until there are three things to introduce.

## Sandboxes, honestly

Nessa does not sandbox the agent itself; the harness does, or the
environment does. Claude Code encloses its shell commands with Seatbelt on
macOS and bubblewrap on Linux, with a filesystem allowlist and a network
proxy, and leaves its file tools, MCP servers and hooks outside that
boundary; a separate runtime package can wrap the whole process. A
container encloses everything. A plain account encloses nothing.

So a sandbox profile in a lease is a request the environment answers with
what it can actually do:

| Profile | Enforced by | Covers | Does not cover |
| --- | --- | --- | --- |
| None | Nothing | Nothing | Everything; the agent runs as the account |
| Separate account | The environment runs the harness as a dedicated non-admin account that cannot read `nessa env serve`'s credentials, audit or peer table | The environment authority's own secrets and evidence; anything outside that account's permissions | Anything that account may already read; the model loop's network |
| Harness sandbox | The harness's own OS sandbox, configured by the binding | Shell commands and their children | The harness's file tools, MCP servers, hooks, the model loop's network |
| Container | The container runtime the environment was started in | The whole process tree | The container's own escape surface; whatever the lease let through |

The binding declares which profiles it can set up; the environment declares
which it can enforce; a request for more is refused at configuration time,
loudly (0014, #142). 0008 forbids claiming a sandbox that is not there.

## Sharing a conversation

A grant is `(principal, conversation id, role, tool policy revision)`,
stored by the gateway, evaluated by Cedar on every command and every
subscription batch, and recorded as a semantic record with the owner as
initiator. Nothing is granted by conversation list, by folder or by
default; a peer with no grant on an id cannot tell it exists.
The proposal to make this the one grant for a directory, a live subscribe,
and a webhook is [access grants](access-grants.md). This section is what
is built.

Where it stands: grants per conversation id are built (slice G,
[read grants](read-grants.md)), and each grant has its role and, for Drive,
its tool policy and policy revision (#707). Each role allows everything the
roles before it do: Read lists, reads and watches; Comment also leaves notes
(`conversation.message`) and asks where its own note stands
(`conversation.messageStatus`); Drive also starts, steers and stops turns,
answers or cancels their permission requests and questions, and looks up
those commands' receipts, with text only and every tool call checked against
the grant's policy at the revision the turn was admitted under. A paired peer
gateway comments and drives when its grant names that capability, text only,
and every other command that changes a conversation is still refused to a
paired party.

- **Role** is Read, Comment or Drive, as in situation 7. Drive never
  includes delete, export, re-share or changing the model; those stay the
  owner's.
- **Tool policy** is a named 0014 policy: a preset ("read-only tools",
  "no shell", "ask for everything") or an allowlist and deny patterns.
  The turn's acceptance record carries the initiator's policy revision;
  verdicts and their evidence name it. Changing a policy affects turns
  accepted after the change.
- **Environment** is the owner's choice, not the sharer's. Priya driving a
  conversation leased to the owner's Mac mini runs on the owner's Mac mini
  under Priya's policy; the environment's own admission may narrow further.
- **Disclosure** follows the role: Read and Comment see the records;
  Drive additionally has its prompts become part of the conversation the
  environment sees.

## What syncs, and which way

Nothing syncs by default. Each gateway owns its own conversations in its
own store, and two gateways are two authorities with two stores that are
never merged. A conversation leaves its gateway only as a **replica** on a
peer that was granted it and chose to follow it, and the sync engine
replicates exactly that intersection, in one direction, from the owner to
the follower. Execution is granted separately and per peer, so what a
machine may *see* and what it may *run* are two different tables.

Take a MacBook, a dev desktop and a phone, all paired:

| From → To | What the MacBook sees of the dev desktop | What the dev desktop sees of the MacBook | What the phone sees |
| --- | --- | --- | --- |
| Grant (owner's choice) | Each of the dev desktop's conversations, one grant per id (a bulk action in the UI makes them in one go); a new conversation needs a new grant | Nothing | The MacBook's and the dev desktop's, Read; prompt and exact-turn Stop when #267 lands; full Drive with #707 |
| Follow (follower's choice) | Only the `nessa-agent` channel; keep two weeks | Not applicable | Everything granted; keep 200 MB |
| Replica on the follower | Those conversations' records, folded locally, kept to the follow rule | None | A cache bounded by the follow rule |

And the execution table, which is independent of the one above:

| Environment → Who may use it | The MacBook as environment | The dev desktop as environment |
| --- | --- | --- |
| The MacBook's gateway | `agent`, `command`, any declared sandbox | `agent` with a read-only tool policy; no `command`; container sandbox only |
| The dev desktop's gateway | Nothing | `agent`, `command` |
| The phone | Nothing | Nothing |

So the MacBook can watch and drive the dev desktop's threads and can lease
an agent onto it that may only read and respond, while the dev desktop
can neither see the MacBook's threads nor run anything on it. Reversing
any cell is a change to one row in the grantor's table, and a conversation
never granted never leaves the machine it was created on.

The pieces this rests on:

- **Grant** (owner's table): per peer, per conversation id, with a role
  and a tool policy ([Sharing a conversation](#sharing-a-conversation)).
  There is no grant by channel, project or filter: a new or moved
  conversation never becomes visible without its own explicit grant. The
  UI may create many grants in one action, and they are listed one by one.
- **Follow** (follower's table): per peer, what of the granted set to
  replicate and how much to keep. The sync engine's scope, generation and
  reset receipts ([read-only sync](read-only-sync-example.md)) are keyed
  by that choice; changing it is an explicit reset, not a silent purge.
- **Environment policy** (environment's table): per peer, which work
  kinds (`agent`, `command`), which sandbox profiles, which tool policy
  ceiling, which budgets. A lease that asks for more is narrowed or
  refused ([Leases](#leases)).
- **Direction**: records flow owner → follower; commands flow follower →
  owner and are admitted there; leases flow conversation authority →
  environment and are admitted there. No table is pushed to a peer; each
  side reads the other's grants when it connects.

## Artifacts across devices

An artifact is bytes identified by digest, media type and size, held by a
conversation, with one owner: the gateway's artifact store
(`attachments`, extended by #273). Everything that moves a file between
machines is a transfer of an artifact:

| Movement | Channel | Verified by |
| --- | --- | --- |
| Agent output on an environment to the gateway (a DMG, a screenshot, a log) | The **artifact channel**: sftp on the SSH connection; a bounded artifact stream on a paired connection | Digest on receipt; hold recorded with the lease as cause |
| Gateway to a surface (download, preview) | `artifact.read`, by range over the surface's own authenticated connection: the product socket for a desktop or browser, the device's protected channel for a phone | Size and digest of the assembled file, on receipt |
| Gateway to an environment (a file the agent needs: `artifacts_fetch`) | The **artifact channel** the other way: sftp writes over the lease's own SSH connection into a part on the host, resumed by the part's length (slice D3b) | Size and SHA-256 of the part as it is on disk, on the host, before it is linked |
| Surface upload (a screenshot you drag in) | The existing ticketed upload | Digest at the gateway |

The lease's control channel carries events and effect requests, never
file bytes. Artifact transfers are bounded per lease and per device
(budgets below), resumable by digest, and audited on both sides. A large
build output is an artifact like any other; what differs is only the
budget it is checked against.

### Artifact channel bounds and resumption

Settled by slice D ([#701](https://github.com/nessalabs/nessa-agent/issues/701))
for SSH hosts. An agent on a host publishes a file with
`nessa artifact publish <path>`, a shell command it runs like any other,
under the person's approval. That command asks `nessa env serve` on a
socket only that lease's harnesses are told of (`NESSA_ARTIFACTS`).

```mermaid
sequenceDiagram
    participant A as Agent on the host
    participant E as nessa env serve
    participant G as Gateway (SSH adapter)
    participant S as attachments
    A->>E: publish /work/build/Nessa.dmg
    E->>E: inside the workspace? copy to the outbox, hashing as it copies
    E->>G: Published{lease, artifact, name, type, size, digest, path} (no bytes)
    G->>G: under the lease's budget? room for its record?
    G->>S: keep_published(file, bytes not yet read)
    S->>S: the conversation already holds it? AlreadyHeld, nothing read
    S->>G: pull the bytes
    G->>E: sftp over the lease's own SSH connection (ControlMaster), 32 KiB reads
    Note over G,E: a channel that fails is reopened, reading on from the offset reached
    S->>S: size and digest equal? pending hold, HoldCreated (cause: the lease), confirm
    S->>G: recorded? SessionChange::Artifact in the conversation's stream
    S->>S: refused: taken back (not_recorded)
    G->>E: Collected{lease, artifact, outcome}
    E->>E: delete the staged copy
    E->>A: Held{digest, size}, or the typed refusal
```

- **No bytes on the control channel.** `Published` carries only what the
  file is and where its staged copy lies. The bytes are read over the
  `sftp` subsystem of the lease's own SSH connection, multiplexed by
  OpenSSH's control socket, so nothing new is authenticated or reached; a
  channel never falls back to a connection of its own.
- **What the gateway reads is a snapshot.** The host copies the file into
  its outbox when it is published and hashes what it copied. A file the
  agent changes afterwards changes nothing the gateway receives, and the
  digest the gateway checks against is the copy's.
- **Bounds.** One file is at most `artifact.max_file_bytes` (64 MiB, the
  attachment store's own bound); a lease keeps at most
  `artifact.environment_files` files and `artifact.environment_bytes` bytes;
  a host holds at most `artifact.host_in_flight` unanswered publishes per
  lease; a conversation records at most `artifact.conversation_records`.
  Past any of them the file is refused unread, never truncated. Reads are
  32 KiB with at most 16 outstanding, so at most 640 KiB of a file is held
  in memory, read-ahead included, and the whole read is bounded by `artifact.publish_deadline`.
  The values are in [docs/limits.md](../limits.md).
- **Resumption.** Within a live lease, a channel that fails is reopened
  and the read goes on from the offset already received, at most
  `artifact.read_resumes` times; past that it is refused
  `channelUnavailable`. A lease that ends mid-read is refused `leaseEnded`
  at once, a read still waiting included: its staged copies go with it. A
  lost connection stops the read at once too; the gateway refuses the file
  `leaseEnded`, while the host, which can no longer hear that, records it
  `unanswered` (see Records below). Resuming
  across leases is by digest: published again, a file the conversation
  already holds answers `alreadyHeld` without a byte read. One that a
  concurrent publish lands only while this one is being read still answers
  `alreadyHeld`, once its bytes are read. Whatever stops a
  read, no hold is visible: one is written only after the bytes match.
- **Records.** A kept file is a `SessionChange::Artifact` in the
  conversation's stream naming its lease, the turn running when it was
  kept, its name and the lease's issuer (for a file the agent asked for
  with `artifacts_publish`, the turn it asked in and that turn's person;
  see slice D3a); the conversation view lists the newest. The same file
  in another turn, or for another person, is recorded again. A file is recorded only once its hold is usable, so the
  conversation never names a file it does not hold; a lease that began
  ending, or a conversation with no room left, refuses the record, and the
  hold is taken back at once. The host is answered before the lease's End
  is sent, so it never answers as ended a file the gateway kept. When the
  connection is lost instead, a publish the gateway had not answered is
  answered `unanswered` and recorded so on the host: the conversation's
  record is then the only word on it, and publishing again answers which.
  Its hold is the conversation's, released with its other files; the
  record stays as history.

### Reading a held file back (slice D2)

A surface reads any file a conversation holds (an artifact its agent
published, or an image uploaded into it) with `artifact.read`, one range
of at most `artifact.read_range_bytes` (32 KiB) at a time, base64 in an
ordinary answer. It names the file exactly as the view does: digest, media
type and size, since the same bytes held as another type are another file.

```mermaid
sequenceDiagram
    participant U as Surface (desktop, browser or phone)
    participant P as Product socket
    participant H as HeldReads (attachments)
    participant S as Attachment store
    U->>P: artifact.read{conversation, digest, type, size, offset, maxBytes}
    P->>P: conversation.read grant, admitted to the conversation (a device only if shared)
    P->>H: read(caller, conversation, file, range)
    H->>H: the caller's conversation? (as an upload asks)
    H->>S: read_held(file, range): the hold for exactly this file, and its bytes opened, in one step
    S-->>H: at most 32 KiB
    H-->>P: the range
    P-->>U: {offset, data}
    U->>U: next range, then size and digest of the whole, before it is shown or kept
```

- **One authority for what may be read.** The hold is: only a file the
  caller's conversation keeps now, whatever else names its digest. Every
  range checks again, in the step that opens the bytes, so a release between
  two ranges answers the next `attachment_not_found`, and no range of other
  bytes is served under its name. A file kept again in the meantime reads on.
- **One path for every surface.** The answer is ordinary, so it fits the
  socket's 64 KiB frame and the protected channel's alike; no unauthenticated
  route or ticket is needed, since each surface already holds an
  authenticated connection. A 64 MiB file is 2048 ranges, which is cheap on
  the loopback a desktop uses and slow on a distant phone; a streamed route
  is a later change if that matters.
- **Verified by the receiver.** A range is not checked on its own. The
  surface assembles the file and checks its size and digest before it shows
  or keeps it, which is the only check that holds for what arrived.
- **Contention.** The store reads with one slot, held for one record read
  and one range. Ranges queue for it in arrival order, each at most
  `artifact.read_busy_wait`, then answer `temporarily_unavailable`, and the
  same range can be asked again. At most `server.artifact_reads` ranges are
  read or waiting at once, on capacity of their own, so a burst of them never
  holds the requests every other method needs; a surface reads its ranges
  one after another.
- **Not audited.** A read changes nothing and is admitted exactly as
  `conversation.read` is, which is not audited either.

On the client, `attachments.fetch` in `@nessa/client` is the one reader:
it asks for 32 KiB ranges from offset 0, one after another, holds each answer
to the range asked (its offset, canonical base64, and exactly the bytes left,
fewer only at the end), asks a busy range again after each of
`HELD_FILE_BUSY_RETRY_DELAYS_MS`, and returns a `Blob` only once the whole
has the named size and SHA-256 (`NessaHeldFileError` otherwise, `integrity`
for bytes that are not the file). The panel and the desktop window read
through the conversation vertical's `heldFileReader`, the one place the
client's codes become the panel's `HeldFileFailure`. Its `HeldFilesProvider`
reads a file when something first shows it, keeps one object URL per
conversation and file while anything shows it, and revokes it after; a newer
view of the conversation reads nothing again. Every read a window makes, for
showing or saving, waits in one queue two at a time: the panel and the
desktop window each take two of the gateway's four read slots. That is not a
guarantee — a read abandoned mid-range can hold its slot until the gateway
finishes that range, and other devices read too — so a read refused busy
recovers through the retries below rather than failing. A file that is not held, a deleted conversation and bytes that did not
verify are kept while shown; a file that could not be read now is asked for
again after a growing wait, or at once from its Retry. The transcript places
each file with `placePublished`, the one rule the panel and the desktop share:
under the turn that published it, before the first turn when that turn is one
the bounded view left out, and after the last when no turn ran. A picture up
to the gateway's image bound is shown once verified; a larger one, and any
other file, is read only to save it. Saving goes through the host's own port
(`saveFile`). A plain browser downloads from an object URL it revokes after.
The desktop app's webviews have no download handler and its link policy
refuses `blob:`, so there the host writes the file (`src-tauri/src/saving/`)
in bounded steps:

- `save_file_begin` shows the save dialog. It answers cancelled, or a token
  for a temporary file created new beside the chosen path.
- `save_file_part` carries one raw part of at most 1 MiB under that token.
  A JSON body is accepted only within the same bound.
- `save_file_finish` syncs the file and renames it over the chosen path.
- `save_file_abort` removes the temporary file. The page calls it on any
  failure.

A file past 64 MiB is refused and its temporary file removed. A part after
finish or abort is refused. A save left idle for about 60 s is let go and its
temporary file removed. So the chosen path holds either the whole file or
what was there before. Images a turn names by reference are painted from the
same reader, saying why when they cannot be. `published-files.mjs` checks
this surface in the browser
([checklist](../../verification/desktop/CHECKLIST.md#published-files-701)).

```mermaid
sequenceDiagram
    participant T as Transcript card (panel or desktop)
    participant C as HeldFilesProvider (queue, 2 at a time, object URL per file shown)
    participant R as heldFileReader (conversation vertical)
    participant A as attachments.fetch (@nessa/client)
    participant P as Product socket
    participant H as Host (src-tauri saving, desktop only)
    T->>C: show {conversation, digest, type, size}
    C->>R: read, once while it is shown, when its turn in the queue comes
    R->>A: fetch(conversation, file, signal)
    loop each 32 KiB range from 0
        A->>P: artifact.read{offset, maxBytes 32768}
        P-->>A: {offset, data} or temporarily_unavailable (asked again, bounded)
        A->>A: offset, base64 and length are the range asked
    end
    A->>A: size and SHA-256 of the whole
    A-->>R: Blob, or NessaHeldFileError
    R-->>C: Blob, or HeldFileReadError(not-held, deleted, damaged, unavailable)
    C-->>T: object URL, or the reason, revoked when nothing shows it
    Note over C: unavailable: asked again after a growing wait, or on Retry
    T->>C: Save
    C-->>T: the bytes shown, the read going, or a queued read
    alt browser
        T->>T: saveFile: object URL download, revoked after
    else desktop app
        T->>H: save_file_begin{name}
        H-->>T: cancelled, or token (temporary file created beside the chosen path)
        loop each part of at most 1 MiB
            T->>H: save_file_part (raw body, token header)
            H-->>T: written, or refused (past 64 MiB, not open)
        end
        T->>H: save_file_finish{token}
        H->>H: sync, rename over the chosen path
        Note over T,H: any failure: save_file_abort removes the temporary file, idle 60 s: let go
    end
```

A paired device reads the same way over its protected channel:
`nessa-client-core`'s `fetch PROFILE CONVERSATION DIGEST MIMETYPE SIZE OUT`
(`fetch_held_file`) asks one 32 KiB range per operation, holds each answer to
the range asked, and retries a busy range after each of
`BUSY_RETRY_DELAYS_MS`. It asks at least one range every time, the last one
again when a part is already complete, so a part never stands in for the
gateway's answer. It assembles into `OUT.<key>.part`, keyed on the
conversation, digest, media type and size, held with an exclusive lock and
resumed from its length after a failure, and hard-links
it at `OUT` only once the part as it is on disk has the named size and SHA-256
and is synced; the link itself refuses anything at `OUT`, so nothing there is
ever replaced. A part that is not the file is removed or emptied, so `OUT`
holds only verified bytes. `show` lists the artifacts that
name what to fetch. A Terminal enrollment's purge empties the device's cache
and leaves files it fetched untouched; the order is in
[the example's fetch rows](read-only-sync-example.md#fetching-a-held-file).

### The agent publishes a file (slice D3a)

The agent publishes a file with the `artifacts_publish` tool on the
in-process `nessa-environments` server (beside `environments_list` and
`run`, revision `environment-tools/2`), rather than a shell command:
`{environment, path, mediaType?}`, `path` absolute or relative to the
workspace. The conversation service decides it as it decides `run`: the
person whose turn is running asks, with the tool call as their request,
and only under the conversation's Live agent lease. `environment` must
name where the agent runs now (`environments_list`'s name for it, `here`
when it is not placed); anything else, a command host included, is refused
`environment_not_leased`, since the agent holds no lease there to publish
under. A file a command publishes goes through the command lease's own
point, above, not through this tool.

```mermaid
sequenceDiagram
    participant A as Agent (tool call)
    participant C as ConversationService::publish_artifact
    participant Q as PublishRequests (per live conversation)
    participant L as HostLink (SSH adapter)
    participant E as nessa env serve
    participant K as ArtifactCollector
    participant S as attachments
    A->>C: artifacts_publish{environment, path, mediaType?}
    C->>C: a turn running under the Live agent lease? (no_turn)
    C->>C: environment is where the agent runs? (environment_not_leased)
    C->>Q: ask(lease, call, turn, person + call) (duplicate_request)
    C->>L: LeaseHold::publish (here: publish_unavailable)
    L->>E: Publish{lease, request, path, mediaType} (no bytes)
    E->>E: ledger: publish_asked, then as the publish point: workspace, bound, outbox copy, hash
    alt staged
        E->>L: Published{lease, artifact, request, file}
        L->>K: ArtifactOffer{request} on the lease's one receiver
        K->>Q: take(lease, request): the turn and its person
        K->>S: keep_published(requested by the person, cause: the lease)
        S->>E: sftp read, verified, held, recorded (as slice D)
        K->>E: Collected{lease, artifact, outcome}
        K->>C: outcome, after the host is answered
        C-->>A: held | alreadyHeld {digest, size, name}
    else not staged
        E->>L: NotPublished{lease, request, reason}
        L->>C: the reason, Q lets the call go
        C-->>A: refused {code, message}
    end
```

| Ordering | Holds because | Enforced by |
| --- | --- | --- |
| Who asked is held before the environment is asked, so an offer never arrives for a request the conversation has not seen | `PublishRequests::ask` returns before `LeaseHold::publish` is called | `a_publish_asked_by_the_turns_person_is_held_with_the_call_as_initiator_and_the_lease_as_cause` |
| A requested file is recorded for the turn's person in the turn they asked in, the lease as its cause; any other actor is refused | `ArtifactRecord::admit` accepts the lease's issuer, or the person of the turn the record names; read back by the same rule. A turn does not record its lease, so that the turn is the one running under this Live lease is the gateway's check (`publish_artifact`), not the record's | the same test; `a_record_its_turns_person_asked_for_under_the_live_lease_is_admitted_and_nobody_elses` |
| The same file asked for in another turn, or by another person, is its own record; asked again by the same person in the same turn, under any call, it adds nothing and the first call's record stands | `ArtifactRecord::is_same_record` (lease, file, turn, and the actor's principal and surface) is the one duplicate key, for recording and for room; the collector checks room for the very record it commits, an issuer's turn decided once by `issuer_turn` | `a_file_asked_again_in_a_later_turn_is_recorded_for_that_turn`; `a_file_asked_twice_in_one_turn_is_recorded_once`; `the_same_file_asked_in_another_turn_or_by_another_person_is_recorded_again` |
| The host is answered before the call: its `Collected` is queued, so it no longer counts the file in flight, before `artifacts_publish` answers | `ArtifactAnswer::answer` waits until the answer is queued (`HostLink::collected`), and the collector tells the waiter only after | `a_publish_is_answered_only_after_the_hosts_answer_is_queued` |
| One publish per tool call at a time | a second ask for the same lease and call is refused `duplicate_request` while the first is held: asked, or its file being kept, until that outcome settles; then it may be asked again. A second offer naming a request whose first offer is being kept is refused `invalid` | `a_publish_for_a_call_already_publishing_is_refused_and_a_cancelled_one_keeps_its_asker`; `a_publish_asked_again_while_its_file_is_kept_is_a_duplicate_until_it_settles` |
| A cancelled or timed-out call drops only its waiter; a file that arrives after is still kept for who asked | `abandon` keeps the asker; only the environment's answer lets it go | the same test; `a_publish_not_kept_within_its_wait_answers_timed_out_and_a_late_file_keeps_its_asker` |
| An ask the environment does not stage is let go, so the same call can ask again | `NotPublished`, a refused offer or `Unanswered` forget the request | `a_publish_whose_environment_is_lost_before_it_answers_is_unanswered` |
| An ask never outlives its lease | the link answers every waiting ask `Unanswered` when the lease's route ends or the connection is lost; the host answers `leaseEnded` | `a_gateway_asked_publish_after_the_lease_ended_or_was_lost_is_answered_so`; `a_gateway_asked_publish_in_flight_is_settled_by_its_lease_end` |
| A lease that ends between the ask and its offer keeps nothing | the offer is read only while the lease is Live, as every file is | `a_publish_whose_lease_ends_before_its_offer_is_refused_lease_ended` |
| The host stages it as it stages a harness's file: the same workspace rule, bound (`busy`), outbox and ledger | `Publish` enters `Publisher::publish`; `publish_asked` is on the ledger before anything is staged (`auditUnavailable` otherwise) | `a_publish_frame_stages_as_the_publish_point_does_and_is_refused_busy_past_the_bound` |
| The call waits at most `artifact.publish_call_wait` from its ask. That is longer than one read's `artifact.publish_deadline`, but a lease's files are kept one at a time, so a file queued behind others can outlast its call; the call then answers `timed_out` and the file, once read, is still kept for the person who asked | `PUBLISH_CALL_WAIT`; `abandon` keeps the asker | `the_publish_call_wait_outlasts_the_reads_own_deadline`; `a_publish_not_kept_within_its_wait_answers_timed_out_and_a_late_file_keeps_its_asker` |

- **Codes.** Decided by the conversation: `no_turn`,
  `environment_not_leased`, `duplicate_request`, `publish_unavailable`
  (where the agent runs is this gateway itself), `unanswered`, `timed_out`,
  `cancelled`. Otherwise the host's reason (`outside_workspace`,
  `unreadable`, `size`, `invalid`, `busy`, `staging_failed`,
  `audit_unavailable`, `lease_ended`) or the conversation's refusal to keep
  it (`budget_exceeded`, `channel_unavailable`, `mismatch`, `not_kept`,
  `invalid`, `lease_ended`). `timed_out` means not known yet: the file may
  still be kept and recorded.
- **Who it is for.** Attribution follows the turn running when the call
  arrives, as `run`'s does: a tool call does not name its turn, so the
  newest running turn under the Live agent lease is the one the record
  names, with its person as the actor.
- **One record per turn and person.** The same file asked for again in the
  same turn by the same person, under any tool call, adds nothing, and the
  first call's record stands; asked in another turn, or for
  another person, it is held once (`alreadyHeld`) and recorded again for
  them, within the conversation's record bound.
- **Over a paired connection** there is no second channel to open, so the
  gateway reads the staged copy over the lease frames, by artifact and
  range, at most four 64 KiB ranges of one file unanswered; the
  environment answers only for a copy still waiting for its `Collected`.
  The budgets, records and refusals above hold unchanged, but nothing is
  resumed: when the connection goes, the lease goes with it (row I9 in
  [peer gateways](auth/peer-gateways.md#reading-a-published-file-over-the-connection-row-i9)).
- **`here` is not served yet.** In process there is no artifact channel, so
  a conversation not placed on a host is refused `publish_unavailable`;
  staging a copy for `here` is a follow-up. A paired connection has none
  either, but its files are read over the lease frames (row I9), so a
  publish there is asked as anywhere else.
- **No bytes on the control channel.** `Publish` carries the path and,
  when the agent named one, the media type; `Published` carries the file's
  metadata (what it is and where its staged copy lies); `NotPublished`
  carries the refusal's reason. None of these frames carries the file's
  bytes.

### The agent fetches a file (slice D3b)

The agent places a file the conversation holds in its workspace with the
`artifacts_fetch` tool, beside `artifacts_publish` (revision
`environment-tools/3`): `{environment, digest, mediaType, size,
destination}`, the file named exactly as the view names it, `destination`
absolute or relative to the workspace. It is decided as `artifacts_publish`
is: the running turn's person asks, with the tool call as their request,
only under the conversation's Live agent lease, and `environment` must name
where the agent runs now (`environment_not_leased` otherwise). The host
takes files only when its `config.json` sets `envServe.artifactsIn`;
otherwise every fetch is refused `fetch_unavailable`, as it is for `here`
and for a paired connection, which has no artifact channel. Fetch and
publish run only inside a lease the peer's grant admitted, so the agent
grant covers them; a per-peer flag for files is a follow-up.

```mermaid
sequenceDiagram
    participant A as Agent (tool call)
    participant C as ConversationService::fetch_artifact
    participant Q as FetchRequests (per live conversation)
    participant H as ConversationAttachments::read_held (HeldReads)
    participant L as HostLink (SSH adapter)
    participant E as nessa env serve (LeaseFetches, FileInbox)
    participant S as SessionManager::record_lease (the conversation's records)
    A->>C: artifacts_fetch{environment, digest, mediaType, size, destination}
    C->>C: a turn under the Live agent lease? where the agent runs? one file, one destination? (no_turn, environment_not_leased, invalid)
    C->>L: LeaseHold::fetch, not yet polled (here: fetch_unavailable)
    C->>Q: take(lease, call, size) (duplicate_request, budget_exceeded)
    C->>S: FetchAsked{lease, call, file, destination, the turn's person} while the lease is the latest and Live (no_turn), with fewer than 4 under way (busy)
    Note over C,S: not saved: audit_unavailable, its size given back, the environment never asked, FetchEnded{auditUnavailable} kept beside it
    C->>H: its first byte, for the turn's person (not_held, source_unavailable), each range under a server.fetch_reads permit
    L->>E: Fetch{lease, request, destination, digest, mediaType, size} (no bytes)
    E->>E: in flight, size, digest? destination inside the workspace, its directory there, nothing at it?
    alt exactly this file already there
        E->>E: ledger: fetched(alreadyPlaced)
        E->>L: Fetched{alreadyPlaced{path}}
    else refused
        E->>E: ledger: fetched(refused)
        E->>L: FetchRefused{reason}
    else free
        E->>E: an empty private part, named by the host's number, ledger: fetch_accepted
        E->>L: FetchAccepted{path of the part}
        loop each range of at most 32 KiB
            L->>H: read_held(person, file, offset): held now? (not_held stops it)
            L->>E: sftp WRITE to the part, on an artifact channel
        end
        Note over L,E: a channel that fails is reopened, the write goes on from the part's length (FSTAT) or what was acknowledged, whichever is less
        Note over L,E: given up before Delivered (or a FetchAccepted nobody waits for): Undelivered, the part let go, ledger fetch_unanswered
        L->>E: Delivered{request}
        E->>E: the part as it is on disk: size and SHA-256 (mismatch)
        E->>E: mode 0666 less the umask, link that very file at the destination resolved again, never over anything (occupied), held to it by inode, part let go
        E->>E: ledger: fetched(outcome)
        E->>L: Fetched{placed{path} | refused{reason}}
    end
    L->>C: placed | already placed | the reason (or timed_out, cancelled: the wait or the stop dropped it)
    C->>Q: finish: its size given back unless it may be placed
    C->>S: FetchEnded{lease, call, outcome}, once for every FetchAsked, while the lease is still the latest (saved once more if not)
    C-->>A: placed | alreadyPlaced {path, digest, size, recorded} | refused {code, message}
```

| Ordering | Holds because | Enforced by |
| --- | --- | --- |
| The environment is asked only for a file the turn's person's conversation holds now, and every range is read again for them, so a file let go mid-write stops there and nothing is placed | `fetch_artifact` reads the first byte before `LeaseHold::fetch` is polled; `HeldFile::read` asks `ConversationAttachments::read_held` for every range, which asks `HeldReads` (ownership, then the hold) each time | `a_file_not_held_or_let_go_mid_fetch_is_refused_not_held_and_nothing_is_placed`; `a_hold_let_go_mid_write_stops_it_not_held_and_nothing_is_placed`; `a_held_file_reads_back_for_a_fetch_only_as_its_owner_and_while_held` |
| A lease's fetches write at most `artifact.fetch_bytes`. A fetch's size is reserved before the environment is asked. It is given back when its answer says this call placed nothing (any refusal, or `alreadyPlaced`), or when no answer came (`unanswered`, `timed_out`, `cancelled`, the call dropped) and `Delivered` was never queued. It stays counted when placed, or when no answer came after `Delivered` was queued, since the host may place it | `FetchRequests::take` before the probe read; `FetchAsk::delivered`, set by the SSH adapter just before it queues `Delivered`; `Taken`'s drop calls `finish` with the answer's `FetchCallRefusal::placed_nothing` (for an answer with none, `!delivered`, the flag it carries), or `!delivered` when the call is dropped before it answers | `a_fetch_past_the_leases_budget_is_refused_before_the_host_is_asked`; `a_fetch_stopped_before_delivery_gives_its_size_back_and_one_after_does_not`; `a_fetched_file_is_written_over_an_artifact_channel_and_placed_verified` (the flag is set); `a_fetch_the_host_refuses_is_answered_by_its_reason_and_replaces_nothing` (it is not) |
| Every fetch that reaches the environment is first recorded in the conversation's records as `FetchAsked`, naming the lease, the tool call, the file, the destination as asked and the turn's person (principal, surface, the call as request), and is recorded `FetchEnded` once with what it came to, whatever that is: placed, already placed, the host's reason, `not_held`, `source_unavailable`, `channel_unavailable`, or `unanswered`, `timed_out` or `cancelled` with whether every byte was delivered, so an end never says a file may be placed when the environment was never asked or never sent it all. An asking that cannot be saved is refused `audit_unavailable`, the environment never asked and its size given back; an end that cannot be saved, even once more, is answered `recorded: false` (an error to the agent), a placement or a refusal alike, and logged. A refusal decided before the asking (`no_turn`, `environment_not_leased`, `invalid`, `fetch_unavailable`, `duplicate_request`, `budget_exceeded`, `busy`) records nothing. A lease keeps at most `CurrentLease::MAX_ASKED_FETCHES` askings without an end, the most a host takes in flight, so they never crowd out its own records | `fetch_within` calls `ask_fetch` after `FetchRequests::take` and before `LeaseHold::fetch`'s future is first polled; `ask_fetch` decides under `record_lease`'s lock and marks the end owed as the asking is folded; `fetch_artifact` records the end with `end_fetch` after the wait and the stop, from the outcome `fetch_within` set or, when it was dropped, from which of the two dropped it; `CurrentLease::apply` refuses an asking that is not its asker's request, is asked twice, is past the bound or is under a lease no longer Live, and an end never asked | `a_fetch_is_recorded_asked_for_the_turns_person_before_the_host_is_asked_and_ended_once`; `a_fetch_that_cannot_be_recorded_asked_is_refused_audit_unavailable_and_never_asked`; `a_fetch_timed_out_or_cancelled_is_recorded_ended_timed_out_or_cancelled`; `a_fetch_whose_end_cannot_be_saved_is_answered_unrecorded`; `a_fetch_answer_says_where_the_file_is_and_is_an_error_unless_placed_and_recorded`; `a_fetch_timed_out_while_its_asking_is_saved_ends_undelivered_and_never_asked`; `a_fetch_with_no_answer_says_it_may_be_placed_only_once_every_byte_was_delivered`; `a_fetch_past_what_a_lease_may_have_under_way_is_refused_busy_and_never_asked`; `a_fetch_without_this_conversations_lease_or_turn_is_refused_typed` (nothing recorded); `a_fetch_is_kept_while_under_way_and_changes_nothing_the_lease_holds`; `fetch_records_the_lease_rules_refuse_are_corrupt`; `a_fetch_record_past_its_bounds_is_corrupt`; `a_checkpoint_keeps_a_fetch_under_way_and_folds_it_again` |
| One fetch per tool call at a time; a cancelled call lets its call go | `FetchRequests::take` refuses a held call; `Taken` drops with the call | `a_fetch_for_a_call_already_fetching_is_refused_and_a_cancelled_one_lets_its_call_go` |
| Every `Fetch` the host answers ends in exactly one terminal ledger entry, `fetched` or `fetch_unanswered`, written before any frame that says it, and every fetch entry (`fetch_accepted` too) carries what was asked (destination, digest, media type, size), so each stands on its own: a refusal at ask time is `fetched(refused)`, `unavailable` on a host that takes no files included; a taken fetch is settled once, by its placing, by `Undelivered` (`fetch_unanswered`, nothing sent), or by the lease's end. Three exceptions write none: a `Fetch` repeating a request the host still holds is logged and dropped, so the first one's entry stays its only one; an acceptance that cannot be recorded is refused `auditUnavailable` with no entry, its part let go; and a last word that cannot be recorded is said `Fetched{refused: auditUnavailable}`, never as it was, a file this fetch placed taken back first (only while its name is still that file, by device and inode) and one already there left; one that cannot be taken back is still said placed, unrecorded on the host, its lease's end uncertain. A fetch given up while being accepted is recorded `fetch_unanswered` whatever the acceptance finds | `LeaseFetches::ask` drops a held request before anything is recorded; `settle`, `undelivered`, `answer` and `end` each record before sending, and each removes the fetch from `taken` under the same lock; `settle` calls `ArtifactInbox::take_back` with the `PlacedFile` that `place` answered | `a_fetch_is_taken_into_a_part_and_placed_once_delivered_each_step_recorded_first`; `a_fetch_whose_outcome_cannot_be_recorded_is_answered_audit_unavailable_and_taken_back`; `a_placed_file_is_taken_back_only_while_its_name_is_still_that_file`; `a_fetch_is_refused_with_its_reason_and_takes_nothing` (the repeated request); `a_fetch_that_cannot_be_recorded_is_refused_and_its_part_let_go`; `a_fetch_given_up_while_being_accepted_lets_its_part_go_once_made`; `a_fetch_given_up_while_being_accepted_is_unanswered_even_when_refused`; `a_placed_file_that_cannot_be_taken_back_is_still_said_placed`; `a_fetch_cut_off_by_a_lost_connection_is_recorded_unanswered` |
| A fetch the lease's end finds unanswered is answered `leaseEnded` before `Ended`, and every part is let go, whatever ends the lease: the gateway's `End`, or its granted deadline passing. A lease any of whose fetch entries went unrecorded ends `uncertain` | `Served::end`, which `expire` calls too, awaits `LeaseFetches::end` before it records and answers the lease's end; `ArtifactInbox::close`; `LeaseFetches::end` resolves `false` once any fetch entry failed | `a_lease_end_answers_every_fetch_under_way_before_its_ended`; `a_fetch_under_way_when_its_lease_expires_is_answered_lease_ended`; `a_fetch_entry_that_cannot_be_recorded_makes_its_leases_end_uncertain` |
| A fetch the gateway gives up on (cancelled, timed out, its source let go, its channel failing) before `Delivered` is queued places nothing, holds no part and frees its place under `artifact.host_fetches_in_flight`, wherever it was: from the moment its `Fetch` is queued until the host's last word or `Delivered`, `Fetching`'s drop sends `Undelivered`, so one given up before `FetchAccepted` arrived, or with it arrived but unread, lets its part go too; the late `FetchAccepted` then finds no waiter and is dropped. The host remembers an `Undelivered` it gets while still accepting and lets the part go once made, lets an accepted part go at once, and logs and drops one for a request it no longer holds (refused, already placed). The host places only on `Delivered`, so a later `Delivered` names nothing held. Each ask names itself on the wire by its call and the connection's count of fetches (`<call>#<n>`), so a call asked again after one given up is a new name, and nothing the host still says of the first reaches the second | `Fetching` (drop guard) in `link.rs`, the one sender of `Undelivered`; `Routes::fetches_asked`; `LeaseFetches::undelivered` and `Taken::undelivered`; the sftp write opens the part WRITE only, so a part let go is never made again (`NoSuchFile`, answered `leaseEnded`) | `an_undelivered_fetch_lets_its_part_go_and_places_nothing`; `a_fetch_given_up_while_being_accepted_lets_its_part_go_once_made`; `a_fetch_given_up_before_its_acceptance_leaves_no_part_and_frees_its_place`; `a_fetch_given_up_with_its_acceptance_unread_lets_its_part_go`; `a_hold_let_go_mid_write_stops_it_not_held_and_nothing_is_placed`; `a_part_the_host_let_go_is_no_such_file_and_never_made_again`; `a_fetch_asked_again_under_a_call_given_up_is_named_apart_on_the_wire` |
| What is placed is what was named: the very file hashed on disk after the last write | `FileInbox::place` hashes one open of the part, links that descriptor (`/proc/self/fd` with `AT_SYMLINK_FOLLOW` where there is one, else by path), then holds what is at the name to it by device and inode (`same_file`): anything else there is `mismatch`, and is taken back only when it is what the link was made from (the part's path, or the copy's name, now that very file); a file someone else put at the name after the link is left. A check-then-unlink window remains, since no call removes a name only if it is a given file | `a_part_that_is_not_the_file_asked_is_refused_mismatch_and_nothing_is_placed`; `a_link_that_is_not_the_hashed_file_is_a_mismatch_and_only_what_was_linked_is_taken_back`; `a_fetch_the_host_refuses_is_answered_by_its_reason_and_replaces_nothing` |
| Fetch reads never crowd out a surface's: at most `server.fetch_reads` ranges are read for fetches at once, apart from `server.artifact_reads`; a range the store answers busy waits `FETCH_BUSY_BACKOFF` (250 ms, 500 ms, then `artifact.fetch_busy_backoff` each time), its permit let go, before asking again | `HeldFile::read` holds one of the service's `fetch_reads` permits for each range read | `concurrent_fetches_never_read_more_than_the_gateways_bound_at_once`; `a_file_not_held_or_let_go_mid_fetch_is_refused_not_held_and_nothing_is_placed` (the pause) |
| Nothing at the destination is ever replaced, even something put there after the check | the file is hard-linked (`linkat`), which refuses an existing name; across file systems a private copy is linked the same way | `a_link_never_replaces_what_is_at_the_destination` |
| The destination stays inside the workspace however it is reached, and its last component is never followed | resolved by `FileInbox::resolve` at the check and again at placing: the canonical parent under the canonical workspace, opened `O_NOFOLLOW` and compared by device and inode | `a_destination_outside_the_workspace_is_refused_however_it_is_reached` |
| A write cut mid-way resumes from what the host has, never past what it acknowledged | `SftpSession::write_file` starts from the lesser of the part's `FSTAT` length and the acknowledged offset, at most `artifact.read_resumes` times | `a_cut_write_resumes_by_the_parts_length_and_reproduces_the_exact_bytes`; `a_resume_starts_from_the_shorter_of_acknowledged_and_on_the_host`; `a_channel_cut_mid_write_is_resumed_by_the_parts_length_and_still_verifies` |
| No file bytes on the lease's control stream | `Fetch`, `FetchAccepted`, `Delivered`, `Fetched` carry paths and names only | `a_fetch_names_its_file_and_its_answers_carry_no_bytes`; `a_fetched_file_is_written_over_an_artifact_channel_and_placed_verified` |
| A host that did not opt in takes nothing | `serve` holds `NoInbox` unless `envServe.artifactsIn`; each fetch is refused `unavailable` at its destination, recorded as any refusal (`auditUnavailable` when it cannot be) | `a_fetch_is_refused_with_its_reason_and_takes_nothing` |
| A fetch call never waits past its wait or its caller: every step that can wait, the placement store's and the held file's reads included, runs inside `artifact.fetch_call_wait` and the call's stop | `fetch_artifact` bounds all of `fetch_within` by both; what it reserved is let go by `Taken`'s drop | `a_fetch_whose_placement_read_stalls_is_timed_out_or_cancelled`; `a_fetch_not_answered_within_its_wait_answers_timed_out` |
| Fetch-budget fixture / original Lost host actually reached after admission I/O | Logical time stays stationary through real admission I/O; original delivery marker and Unanswered(true) retain the reserved bytes, with no five-second I/O throughput promise | `a_fetch_stopped_before_delivery_gives_its_size_back_and_one_after_does_not`; `a_fetch_budget_fixture_controls_time_while_admission_io_is_pending` (finite six-second external save gate, entered/release handshake) |
| Fetch-budget fixture / exact Silent or DeliveredSilent host arrival | Advance the unchanged five-second logical wait only after that boundary; TimedOut(false) refunds, TimedOut(true) retains, and the next call proves budget accounting. Resume real time before awaiting final physical saves | `a_fetch_stopped_before_delivery_gives_its_size_back_and_one_after_does_not`; `a_fetch_timed_out_or_cancelled_is_recorded_ended_timed_out_or_cancelled` (exact durable outcomes) |
| Fetch-budget fixture / exact Silent host arrival, then caller stop | Cancelled(false) refunds; no deadline advance substitutes a timeout for cancellation | `a_fetch_stopped_before_delivery_gives_its_size_back_and_one_after_does_not`; `a_fetch_timed_out_or_cancelled_is_recorded_ended_timed_out_or_cancelled` |
| Fetch-budget fixture / actual FetchAsked save entered but held before physical I/O | Advance the unchanged wait: TimedOut(false), no host ask, retained asking/end saved and the entire budget remains available | `a_fetch_timed_out_while_its_asking_is_saved_ends_undelivered_and_never_asked` |
| Fetch-budget fixture / parked blocking task inhibits automatic clock advance; test explicitly advances, including an unexpected duration | Test-only `FrozenFetchTime` owns pause, the finite keeper and resume; original production timers expire only with the explicit advance. A duration different from the intended ordering returns typed ClockAdvanced and releases clock ownership | `an_explicit_fetch_wait_expires_the_actual_timer_with_auto_advance_inhibited`; `a_fetch_clock_rejects_a_different_logical_duration_and_releases_ownership`; finite held-save regression |
| Fetch-budget fixture / original thirty-second real watchdog expires, or assertion unwinds | Watchdog expiry is a typed failure even if the fetch returned its expected timeout. Cleanup resumes time and releases the parked task on normal finish and unwind; no CPU spin or unbounded blocking receive. Final physical saves consume the remaining real watchdog instead of restarting it; an existing shorter post-cancel watchdog stays shorter | `an_expired_wall_watchdog_cannot_turn_auto_advance_into_a_passing_timeout`; `dropping_a_fetch_clock_during_unwind_resumes_and_releases_it`; strict timeout/cancellation cases above |
| A connection with no file channel (a paired one) is never asked to fetch: the agent is refused `fetch_unavailable` before any frame, and the host makes and records nothing | `HostLink::writes_files` (true only for `ArtifactTransport::Channels`); `SshHold::fetch` answers `None` then | `a_paired_connection_is_never_asked_to_fetch` |

- **Codes.** Decided by the conversation: `no_turn`,
  `environment_not_leased`, `invalid`, `fetch_unavailable`,
  `duplicate_request`, `budget_exceeded`, `busy` (as many under way as a
  lease may have), `audit_unavailable` (it could not be recorded, so the
  environment was not asked), `not_held`, `source_unavailable`,
  `channel_unavailable`, `unanswered`, `timed_out`, `cancelled`. Otherwise
  the host's reason: `fetch_unavailable` (not opted in), `outside_workspace`,
  `no_directory`, `occupied`, `size`, `invalid`, `busy`, `mismatch`,
  `placing_failed`, `audit_unavailable`, `lease_ended`. `unanswered`,
  `timed_out` and `cancelled` carry `delivered`: whether every byte reached
  the environment first. Delivered, it is not known whether the file is
  placed, and its size stays counted against the lease. Not delivered,
  nothing is placed and its size is given back; the environment may never
  have been asked, as when the call's wait runs out while its asking is
  saved.
- **Records.** The gateway records each fetch in the conversation's own
  records, beside the host's ledger: `fetch_asked` (the lease, the call,
  the file, the destination as asked, and the turn's person) before the
  host is asked, and `fetch_ended` (placed or already placed with its path,
  or the reason, with `delivered` for one that had no answer) once it is
  over. A saved lease keeps a `fetch_asked` until
  its end arrives, so it says which ends are still owed.
- **Bounds.** One file is at most `artifact.max_file_bytes`; a lease's
  fetches write at most `artifact.fetch_bytes`; a host takes at most
  `artifact.host_fetches_in_flight` unanswered fetches per lease; a call
  waits at most `artifact.fetch_call_wait`. Ranges are the hold's own
  (`artifact.read_range_bytes`), at most 16 writes outstanding, and at most
  `server.fetch_reads` read at once across the gateway; a busy store is
  asked again only after a pause (`artifact.fetch_busy_backoff`).
- **The part.** It lives in the host's private inbox beside its outbox,
  under the lease's digest, named by the host's own number for the fetch
  (the gateway's request is any text), made empty with mode 0600 by the
  host and only ever opened by the gateway, never created, and never
  reused. Every part of a lease goes when the lease ends, and every part
  an earlier serving process left goes when serving starts.
- **Mode.** A placed file gets the mode this account's other new files
  get: 0666 less the umask, read once when the process starts (while it is
  the only thread, since reading the umask sets it), or 0644 when it was
  not read.

## Previews: a port, not a file

A dev server the agent started on an environment should open in the
browser on the laptop without public hosting or any change to how the
server binds. That is a **preview**: a loopback port on the environment,
forwarded to the surface's own loopback, for the life of the lease.

- **Scope.** Only ports the leased agent's process scope is listening on.
  The environment supervises that scope, so it can list those ports
  precisely rather than mirror everything on the host. A port outside the
  scope is a typed refusal.
- **Transport.** Over SSH it is a forward on the session the lease
  already holds. Over a paired connection it is a bounded stream the
  environment accepts only for ports its agent account listens on.
- **Lifetime.** Opened by the agent (`preview.open`) or from the composer;
  closed by either, or by the lease ending. The server keeps running until
  the lease ends; the forward does not.
- **Visibility.** Every open preview is recorded on the lease and shown on
  the composer's chip and in `environments.list`. A forwarded port is
  reachable by every process on the laptop and gets the browser's
  `localhost` treatment, so it is an explicit act, never a default, and
  the person sees which ports are open.
- **Bounds.** HTTP, WebSocket and SSE on loopback; a count per lease; the
  port check is admission, not a sandbox.

## Records and replication

- One commit, one layer. The SDK coordinator (0008, 0011) admits a command
  under the gateway's verified `ActionContext` and commits the record on
  the one event-stream runtime the gateway opened; that commit is the
  gateway's canonical record and the caller's receipt. The gateway keeps
  no second record of its own beside it, and the `Environment` port sits
  below that commit, not beside it.
- The record is the unit. A semantic fact committed to a conversation
  stream, or to the principal's control stream for creation. Streams have
  incarnations and cursors; a cursor from another incarnation is a typed
  refusal, not a guess.
- One fold. `nessa-protocol` owns `ConversationView` and the projection.
  Every surface draws from it; nothing keeps a second transcript model.
- Delivery is replay then live, from the client's last applied cursor, in
  bounded batches, with the subscription closed when the client lags and
  reopened from its checkpoint (0009, 0011). The gateway's
  `conversation.subscribe` and `conversation.subscribeList` do this for its
  bounded views, folded by the same read path as `conversation.read`, and the
  desktop workspace and the conversation panel follow them; their polling is
  gone (#702, [record subscriptions](record-subscriptions.md)). The phone's
  live reads (#296, #277) are planned to use the same subscriptions, so there
  is one read path to measure and secure.
- Replicas verify, they do not trust. The phone cache keeps scope,
  generation, deletion fences and reset receipts and refuses a record
  whose identity changed meaning ([read-only sync](read-only-sync-example.md)).
- Checkpoints of the fold are deferred until measured. The trigger: an
  attach whose replay from zero exceeds the interactive budget on the
  longest real history.
- Backup is an export cut, not a cache: records, metadata and audit from
  their owners at one consistent boundary, plus a deletion inventory
  (#270). The cut's order is [the export cut](export-cut.md). It keeps
  live leases and the grants, follow rules and peer table. An oversized
  conversation is named, not copied. Restore writes a sealed quarantine
  directory and becomes live only by renaming that directory onto an empty
  path ([quarantined restore](quarantined-restore.md)). A revoked grant does
  not return. An open lease is closed in the restored ledger as uncertain,
  and acceptance waits for an operator receipt rather than contacting the
  executor.   The restored gateway does not keep the old private key; peers
  re-pair. `nessa-backup-plan` stays inspection-only. `nessa-backup-restore`
  stages the quarantine and accepts it onto an empty live path. A gateway
  whose namespace points at a tree that is not that accepted live path
  refuses to listen. `conversation.read` fetches one deferred conversation
  before it starts an agent, and says so when the recorded source is gone.

## Commands

One contract across every surface, already specified in 0008 and used by
the desktop today:

- Every mutation has a `requestId` chosen once by the surface. The accepted
  record is the receipt. An identical retry returns the receipt; a
  different payload under the same id is refused.
- A surface that may lose its process persists the intent before first
  send and, after restart, looks the receipt up before any retry. The
  phone outbox (#269) is the first implementation; the desktop adopts it
  to close gap G04, so a crashed window and a backgrounded phone recover
  the same way.
- Stop names the exact turn. `turn_busy` returns to the surface's draft
  and is never retried automatically.

## Identity and trust

| Principal | Credential | Grants | Issued by |
| --- | --- | --- | --- |
| Person (owner) | Local bootstrap, OS-protected | Everything on their organization | Setup; recovered offline |
| Bundled surface (panel, desktop window) | Private surface credential served by the host once the gateway is ready | Product methods for that surface | Provisioning (`--provision-local`) |
| Linked device | Key-bound credential from pairing | `conversation.read` first; prompt and exact-turn Stop with #267; Drive with #707 | The owner, in Settings › Linked devices |
| SSH host | None of Nessa's; SSH's own | Environment only, for leases this gateway issues | The owner, by naming the host |
| Peer gateway | Key-bound credential from pairing | Environment grants (admit leases, report events, request effects) and/or surface grants, each narrowed by the grantor's policy. Never both authorities over one conversation | The owner of each gateway, for the other |
| Hosted worker | Key-bound credential from pairing | Environment grants only, for one organization. No reads outside its leases | The organization |
| Extension | The opening's relay token | The tools its server exposes, under policy | The gateway, per harness opening |

Who holds which credential is decided here and nowhere else; other
sections link to this table rather than restate it.

| Credential | Held by | Never held by |
| --- | --- | --- |
| Owner bootstrap | The gateway's private registry, OS-protected | An environment, a surface, a peer |
| Surface credential (panel, desktop window) | The host serves it to its own windows; the gateway verifies it | Any other process |
| Device credential | The device, bound to its key; the gateway holds the key's public half and the grant | The relay; another device |
| Peer gateway credential | Each gateway holds its own private key; the other holds the pinned public key and the grants | The relay; a worker of another organization |
| Provider credential (API keys, harness logins) | The environment that runs the agent, in its private credential store | The gateway unless it is that environment; a surface; a lease; a tool argument |
| Lease | Issued and recorded by the gateway; the environment holds a copy while the lease is live | A surface; a replica |
| Extension relay token | The gateway, per harness opening | The extension past that opening |
| SSH keys and host trust | The person's OpenSSH: their keys, agent and `known_hosts` | Nessa; it issues nothing for a host |

Scale is by organization and by environments. One conversation authority
per organization deployment holds the records; environments are added for
capacity; surfaces are added for people. That authority may run as several
gateway processes: one leads at a time under a deployment lease and an
epoch, every store keeps its own fence, and standby processes relay sockets
to the leader ([ADR 1705](../adr/todo/1705-logical-gateway-per-organization.md)).
Splitting one organization's authority per conversation across processes is
not designed here; it waits until an organization is measured to outgrow
one leading process.

## Mediated effects

Three kinds of effect leave the environment and each has an owner. The
lease channel carries them when the environment is remote; nothing changes
locally.

| Effect | Path | Decided by |
| --- | --- | --- |
| A tool needs permission | Harness → binding's permission exchange → gateway interaction record → a surface answers → the answer returns over the lease | The person, through any surface; hooks under 0014 may deny first |
| The agent calls a Nessa tool | Harness → MCP stand-in → relay token → gateway product method under Cedar | The gateway, as for any caller |
| The agent reads an artifact | Environment asks for held bytes by digest under a lease-scoped ticket | The gateway's hold and ticket owner (`attachments`) |

## Current versus proposed

| Concern | Today | Proposed | Owner | Tracking |
| --- | --- | --- | --- | --- |
| Admission and policy | Mandatory `/session` auth, Cedar per operation, verified `ActionContext` into the SDK | Unchanged. Peer and worker principals get grant kinds of their own | Gateway `auth` application | 0010 done; #481 |
| Turn state and receipts | SDK `Agent` per conversation; creation receipts; `requestId` on every mutation | Unchanged. The same receipt path answers the phone outbox and a desktop outbox | SDK scheduling; gateway `conversation` | 0008; #267, #268 |
| Records | Semantic records on one event-stream SQLite runtime; bounded head/page reads; replay-to-live view and list subscriptions from the client's cursor, the desktop workspace and the conversation panel off polling (#702) | Read grants checked per batch where subscriptions admit one (`authorize_batch`); the phone on the same subscriptions | SDK `session_storage`; gateway delivery | 0009; E [#702](https://github.com/nessalabs/nessa-agent/issues/702), G |
| Phone reads | Device client with private cache and finite checkpoint passes; live conversation activity through `conversation.subscribe`, the only live read path since the product-socket watch was deleted (#257). One-use pairing (#264) and authenticated direct reads (#265) done | Grant-scoped device list subscriptions are supported; CLI catalogue follow and the optional relay (#266) remain separate | `nessa-client-core`; gateway `device_pairing` | #257, #263, #262, #724 |
| Phone commands | None | Durable intent outbox, receipt lookup before retry, exact-turn Stop | `nessa-client-core`; gateway receipts | #267 |
| Where agents run | In process only: gateway composes the SDK `Agent` and its ACP binding per conversation; Nessa advertises no ACP client filesystem or terminal | An `Environment` port in the conversation application with the in-process adapter first; a lease recorded for every run | Gateway `conversation` composition | A [#698](https://github.com/nessalabs/nessa-agent/issues/698) |
| SSH environments | None | `nessa env serve` on the remote host, installed on first use; lease frames over SSH stdio | Gateway environment adapter; `nessa-server` CLI | B [#699](https://github.com/nessalabs/nessa-agent/issues/699), F [#703](https://github.com/nessalabs/nessa-agent/issues/703) |
| Peer gateways and hosted workers | A gateway invites a peer with the device enrollment under its own consent class; the credential names a `gateway` principal that can hold only reads. The peer enrolls with its own key and reads the conversations shared with it, directly or through the relay (H: [peer gateways](auth/peer-gateways.md)). A paired environment holding `environment.serve` dials the native listener and serves leases over that connection as an SSH host does (I, parts 1a and 1b: [environment peers](auth/peer-gateways.md#environment-peers)), and the files it publishes are read over that same connection (I-2b); the agent catalogue a surface follows (`agents.subscribe`) changes as paired environments connect, disconnect and are revoked (I-3). Hosted workers are K ([#708](https://github.com/nessalabs/nessa-agent/issues/708)) | Local discovery of a paired gateway on the LAN ([the mesh](#the-mesh)); whether to announce, and what an announcement reveals, is unresolved | Gateway `device_pairing`, environment role; `nessa-auth` | H [#705](https://github.com/nessalabs/nessa-agent/issues/705), I [#706](https://github.com/nessalabs/nessa-agent/issues/706), K [#708](https://github.com/nessalabs/nessa-agent/issues/708) |
| Sandboxes | Whatever the harness does by default | Sandbox profiles in the lease, declared per binding and per environment, refused when unenforceable | SDK bindings; environment adapters | A [#698](https://github.com/nessalabs/nessa-agent/issues/698) declares; later profiles per binding |
| Policy hooks | Capability reporting merged (#142); no configured pre-tool runtime | Verdicts at the gateway; pre-tool verdicts enforced by the environment's SDK from the snapshot the lease carries, with evidence | SDK application owner (0014) | #130 slices |
| Extensions | MCP Apps in a sandboxed iframe; one MCP connection per harness session; remote MCP with gateway-owned OAuth | Unchanged; an extension holds only the opening's token | Gateway `mcp_servers`, `mcp_authorization` | 344, 392 |
| Artifacts | Held by digest; single-use upload tickets; local manifest and range reads; uploads from surfaces only | An artifact channel from environments (sftp over SSH; bounded stream over a paired connection); lease-scoped tickets for environments; protected sync to devices | Gateway `attachments` | #273; D [#701](https://github.com/nessalabs/nessa-agent/issues/701) |
| Agent tools for the mesh | `nessa-mcp` serves shell and other Nessa tools locally; no environment argument | `environments.list`, `thread.create` with an environment, `run` on an environment, `artifacts.publish`/`fetch`, all thin over product methods and validated by the gateway | `nessa-mcp`; gateway `environment.*` methods | 0012; C [#700](https://github.com/nessalabs/nessa-agent/issues/700), I [#706](https://github.com/nessalabs/nessa-agent/issues/706) |
| Reaching the gateway from outside | Loopback `/session`; native listener with pairing to Approved when configured | Overlay or tunnel are the person's choice and need nothing new; the relay is #266; the native listener admits only minted credentials on both paths | Gateway `device_pairing`, composition | #263, #265, #266 |
| Directional sync | A linked device replicates every conversation it is granted. A peer gateway replicates only the intersection of that peer's grants and the follower's `peer.follow` rule (which conversations, and how many bytes to keep); the default follows nothing, and the grantor is not sent the rule | Follow rules per peer (which granted conversations, how much to keep) beside grants per peer (which conversations, which role); two gateways never merge stores; environment policy per peer and per work kind | `nessa-client-core` follow table; gateway grants; sync engine scope | #257, #262; G [#704](https://github.com/nessalabs/nessa-agent/issues/704) |
| Sharing | Grants per conversation id, each with a capability set and, for drive, a tool policy revision. A paired device and a peer gateway comment and drive the one conversation whose grant names that capability ([Sharing a conversation](#sharing-a-conversation)) | The environment enforces a Drive grant's pre-tool verdicts from the snapshot the lease carries, and the share dialog names which tools that policy can gate | Gateway `auth`, `conversation`; 0014 policy owner | 0011 phase B; #130 slices; G [#704](https://github.com/nessalabs/nessa-agent/issues/704), J [#707](https://github.com/nessalabs/nessa-agent/issues/707), [#891](https://github.com/nessalabs/nessa-agent/issues/891) |
| Previews | None | Lease-scoped loopback forwards over the SSH session or a paired stream, only for the lease's own ports, recorded and shown | Gateway environment adapters; `nessa-mcp` | B [#699](https://github.com/nessalabs/nessa-agent/issues/699), I [#706](https://github.com/nessalabs/nessa-agent/issues/706) |
| Environment health and limits | None | Idle sleep with native resume, low-disk pause, health in `environments.list` | `nessa env serve`; environment adapters | B [#699](https://github.com/nessalabs/nessa-agent/issues/699) |
| Backup and restore | None | Export cut with deletion inventory; quarantined restore | New gateway module | #270 |
| Budgets | Every lane bounded; [limits.md](../limits.md) rendered from owners | Per-lease, per-peer and per-organization rows in the same table | `config.json`, protocol fixed values | Each slice |

## Where the code goes

```text
nessa-local-storage, nessa-local-database        leaves: files, SQLite
        ▲                     ▲
nessa-auth            nessa-sdk  ◄── event-stream (pinned)
        ▲                 ▲
        └──── nessa-protocol ◄── nessa-sync (pinned)      what both ends agree on
                   ▲         ▲
   nessa-client-core         nessa-server (one binary: `nessa server`,
   (phone, CLI, desktop-     ▲   `nessa env serve`; client-core as dev-dep only)
    as-device)               │
                       src-tauri host (reads endpoint + credential;
                                       never links the server)
```

Arrows point at the dependency. The rules already enforced by
`scripts/architecture/rust-dependency-graphs.mjs` stay. No new crate is
proposed. What is added, and where:

- **Lease frames** in `nessa-protocol`, because both ends of a connection
  agree on them (483's admission rule). The same frames travel the
  in-process port, SSH stdio and the paired channel.
- **`Environment` port** in the gateway's conversation application: open
  under a lease; prompt, steer, cancel; a stream of normalized events
  tagged with lease and turn; effect requests the gateway must answer;
  close with cleanup evidence. The in-process adapter is today's SDK
  composition behind that interface. The SSH adapter and the paired
  adapter are the other two implementations and the only code that knows
  a pipe.
- **`nessa env serve`** in the server CLI: the environment role alone,
  speaking lease frames on stdio (for SSH) or over a paired connection
  (for peers and workers). Its auth and audit are its own; it has no
  conversation streams and no surfaces.
- Inside the gateway, the two authorities are module boundaries:
  `conversation/` is the conversation authority; the SDK composition,
  `agents/` and the environment adapters are the environment role;
  `device_pairing/` and `product/` are the way in for surfaces and peers;
  `attachments/` is artifacts; `mcp_servers/` and `mcp_authorization/` are
  extensions. No module moves.

## Budgets

Every lane is bounded and every bound has one owner that
[limits.md](../limits.md) is rendered from. Rows added by the slice that
needs them:

| Row | What it bounds |
| --- | --- |
| `lease.event_buffer_bytes`, `lease.event_batch` | Events an environment may have in flight before backpressure or lease end |
| `lease.cleanup_deadline` | How long an environment has to report cleanup before the turn is `interrupted` |
| `peer.connections`, `peer.leases` | Live connections and leases per paired peer |
| `organization.leases`, `organization.commands` | Agent leases and commands running at once across one organization's paired environments (a gateway is one organization); `organization.environments` is `environment.connections` today, and artifact bytes per organization are [#1041](https://github.com/nessalabs/nessa-agent/issues/1041) |
| `device.subscriptions`, `device.outbox_bytes` | Subscriptions one device may hold; intents it may hold unsent |
| `lease.idle_sleep` | How long a leased harness may sit idle before the environment stops its process and the lease sleeps; a prompt wakes it by native resume, and a failed resume is `process_lost` |
| `lease.previews` | Open previews one lease may hold |
| `environment.disk_pause_bytes` | Free space below which an environment freezes its workloads, keeps the gateway's history readable, and refuses new leases until space returns |
| `artifact.lease_bytes` | Bytes one lease may fetch by digest |
| `artifact.environment_bytes`, `artifact.environment_files` | Bytes and files one lease may publish to the gateway |
| `artifact.max_file_bytes`, `artifact.host_in_flight`, `artifact.host_open_publishers`, `artifact.conversation_records` | One published file's size; publishes a host holds unanswered per lease; publishers one lease's publish point holds open before they send; artifacts one conversation records |
| `artifact.read_resumes`, `artifact.publish_deadline` | How often a failed artifact channel is reopened; how long reading and checking one file may take |
| `share.grants_per_conversation` | Grants one conversation may hold |

## Performance

- **What a person sees** is commit latency plus one socket write now that
  subscriptions replace polling. Local commit p95 measured 108 ms over 64
  commits (#299). Commit to frame measured p50 27 ms, p95 30 ms on the
  largest realistic fixture, a 990-turn conversation of 2 KiB answers, in a
  debug build (#702; ADR 0009's gate table). Measure again on the longest
  real conversation.
- **Replay** is linear in history; bounded pages keep each read small;
  checkpoints are built when the recorded trigger fires.
- **Remote environments** batch events at the SDK's commit cadence (100 ms,
  16 KiB or 64 messages). Over SSH that is one multiplexed stream; the
  lease buffer bounds what a slow link may hold. Bounded text crosses the
  control channel: events, tool output and a command's captured output,
  each under its budget. File bytes never do; they travel the artifact
  channel, because the agent is where the files are.
- **Phone bandwidth** is cursor deltas in 16-record, 64 KiB pages with
  metered scheduling (#262).
- **Gateway CPU** is the SDK and SQLite. Leasing a conversation elsewhere
  moves the harness off the gateway machine, which is the first real
  scaling step.

## Security

- The gateway is the only writer of its records and the only place
  conversation policy runs. An environment is the only place its
  machine's policy runs. Which credential lives where is the one table in
  [Identity and trust](#identity-and-trust). The
  lease bounds what the environment may do to the conversation; the
  environment's admission bounds what the conversation may do on the
  machine.
- Principals carry grant kinds that cannot express what their role must
  not do: a device cannot hold an environment grant; a worker cannot read
  outside its leases; a peer cannot hold both authorities over one
  conversation.
- SSH environments inherit SSH's trust and add none: Nessa issues no
  credential for a host you named, and the host's agent runs as the account
  you logged in as.
- Paired connections are outbound from the less trusted side; nothing
  inbound opens on a phone, a worker or a friend's machine. Pinned keys
  mean a relay forwards what it cannot read and cannot substitute.
- Credentials live in the private credential store, never in settings,
  prompts, URLs, tool arguments or logs. Pairing secrets are 40 bits of
  generated entropy, one use, with a durable attempt budget.
- No implicit promotion. Copies cannot become the authority; restore is an
  explicit, audited, quarantined act.
- Audit is part of the behavior on both sides: every lease issued, narrowed
  and ended, every effect mediated, every verdict, with target,
  before/after, cause and initiator, on cleanup and failure paths too. The
  environment's audit and the conversation's audit are separate facts.
- Sandboxes are declared, not assumed. Disclosure is said at the choice:
  the environment sees the conversation it runs.
- Extensions are sandboxed by origin and CSP and reach only their own
  server through the gateway under policy.

## Ease of use

- **Local first.** No account, no network, no signup. Setup provisions the
  owner and the panel; the desktop just works.
- **One code to pair, one host to name.** A phone or another Nessa links by
  typing eight characters. A machine you can SSH into needs only its name.
  Revoke is one row; forget a host is one row.
- **Honest state everywhere.** A sleeping gateway leaves the phone's cache
  readable and says fresh activity is waiting. An uncertain send shows as
  uncertain. A lease an environment narrowed shows what was granted. A
  sandbox that cannot be enforced is refused before the run, not after.
- **Same behavior on every surface.** Send, Stop, approve and queue mean
  the same thing from the panel, the window, the CLI and the phone.
- **Where it runs is one chip on the composer.** "Here", "buildbox", "Priya's
  Nessa", "org workers", each saying what it discloses and what sandbox it
  can give. Transcript, approvals and audit look the same for all of them.
- **Build there, run here, in one thread.** The DMG the Mac mini built is
  a Download in the transcript on every surface; the next turn can run on
  the laptop and open it. Screenshots arrive as the agent takes them. A
  dev server started there opens here at `localhost`, for as long as the
  lease lives.
- **A dev box is an `ssh` name.** Whatever you type after `ssh` today is
  an environment, with your keys, jump hosts and Tailscale names
  inherited; nothing is installed until the first lease asks.
- **Share one conversation, not your machine.** Pick a person, a role and
  a tool policy in the conversation's header. They see that thread and
  nothing else, and the audit says what they did.
- **Sync is a choice, both ends.** See your dev desktop's threads on the
  MacBook and not the other way around; follow one channel on the phone
  and everything on the laptop. Each is one row, and nothing leaves a
  machine that was not granted.
- **The agent gets names, not plumbing.** `run` on `macmini`, `thread.create`
  on `org-workers`: the same signature everywhere, and the gateway says no
  with a reason the agent can act on.
- **Your phone reaches home your way.** Tailscale if you have it, a
  tunnel if you want it simple, the relay when neither; the gateway
  accepts only the credential it minted for that phone regardless.
- **Nothing to run that is not already running.** No daemon on the phone
  beyond the app, no VPN to install, no server on the build box until the
  first lease asks for it.

## Build order

The order, the gates and the check-boxes live in one place, the ADR's
[implementation plan](../adr/todo/252-runtime-roles-and-execution-leases.md#implementation-plan),
and are checked off there as each slice merges. In short: the environments
lane runs A #698 (port and local lease), B #699 (SSH environment), C #700
(`run` and `environments.list`), D #701 (artifact channel), E #702 (record
subscriptions), F #703 (first-use install), G #704 (Read grants), H #705
(peer gateways), I #706 (environment grants to peers), J #707 (Drive and
tool policy), K #708 (hosted workers); the phone
lane (#263, #266, #267, #270, #273) runs beside it. Each slice is inert
until configured, lands with its gate's evidence, and deletes what it
replaces in the same change.

## What we borrowed

- **Run the agent where the files are; carry only control.** VS Code's
  Remote-SSH installs its server on the remote host over SSH and keeps the
  UI local; OpenAI's self-hosted Codex runs the harness on their side and a
  `codex exec-server` executor in your environment that connects outbound
  over WebSocket with a key that can do nothing else; Cursor's self-hosted
  workers run the CLI and hold a long-lived outbound HTTPS connection. All
  three avoid inbound ports and avoid moving files over the control link.
  Nessa's SSH and paired transports follow that shape.
- **Control plane and data plane apart; relays that cannot read.**
  Tailscale's coordination server is a "key drop box" that distributes
  public keys and policy and never sees traffic; DERP relays forward
  already-encrypted packets. Nessa's gateway holds keys and policy, and its
  relay forwards TLS it cannot open.
- **Identity is a key; find by id, not by address.** Syncthing's device id
  is the hash of the device's certificate, peers are added by id, and
  discovery (local broadcast, then a discovery server, then a relay) finds
  the address. Nessa's pinned keys from pairing, its peer table and its
  find-order follow that; introducers are the later convenience.
- **Sandboxing belongs to the thing that runs the commands.** Claude Code
  encloses shell commands with Seatbelt or bubblewrap and leaves file tools,
  MCP servers and hooks outside; Codex cloud and Cursor cloud run each task
  in a fresh container. Nessa asks for a profile and records what the
  environment could enforce.
- **Do not build the client filesystem seam.** ACP v1 lets a client serve
  files and terminals to the agent, but neither clients nor agents adopted
  it, Nessa advertises it as unsupported today, and ACP's v2 draft removes
  it in favor of agent-owned sandboxing and execution configuration. An
  earlier draft of this map proposed a "workspace lease" over that seam; it
  is withdrawn.

Sources: [How Tailscale works](https://tailscale.com/blog/how-tailscale-works),
[DERP servers](https://tailscale.com/kb/1232/derp-servers),
[Tailscale SSH](https://tailscale.com/blog/tailscale-ssh),
[Syncthing security](https://www.mankier.com/7/syncthing-security),
[Syncthing local discovery](https://docs.syncthing.net/specs/localdisco-v4.html),
[Syncthing introducer](https://docs.syncthing.net/users/introducer.html),
[VS Code Remote SSH](https://code.visualstudio.com/docs/remote/ssh),
[VS Code Server](https://code.visualstudio.com/docs/remote/vscode-server),
[Codex self-hosted environments](https://developers.openai.com/api/docs/guides/agents-api/environments/self-hosted),
[Claude Code sandboxing](https://code.claude.com/docs/en/sandboxing),
[ACP v2 RFD: client filesystem and terminal capabilities](https://agentclientprotocol.com/rfds/v2/client-filesystem-terminal-capabilities).

## Unresolved contracts

Named so they are not mistaken for settled:

- **Lease frame format.** Slice A ([#698](https://github.com/nessalabs/nessa-agent/issues/698))
  put the lease in the conversation's stream as typed SDK records and
  defined its control vocabulary as types (`LeaseTerms`, `LeaseEndCause`,
  `LeaseCleanup`, `LeaseRefusal`). The frames themselves are B's: a
  serialization of the SDK provider contract (requests, events, permission
  answers, cleanup reports) with the existing record codec, plus lease
  control frames for grant, end and cleanup. The Environment port is new
  vocabulary only where the lease adds meaning; where it would restate the
  provider contract, it references it, because a second statement of that
  contract would be a second contract. Open for B: a permission authority
  does not serialize, so a remote environment answers permissions through
  the lease's control channel and the gateway's fence mints the authority.
- **First-use install to a host of another platform.** Settled for a host
  the gateway's own build runs on ([slice F](#slice-f-first-use-install-over-ssh-703));
  a build per platform, published and pinned, is
  [#734](https://github.com/nessalabs/nessa-agent/issues/734).
- **Workspace bootstrap.** When the files are not already on the host (a
  fresh container, a new box), how a lease names a repository to clone or
  an archive to push, and its size bound.
- **Preview over a paired connection.** The bounded stream's framing and
  how the environment proves a port belongs to the lease's process scope.
- **Idle sleep per binding.** Which bindings support native resume well
  enough to sleep at all; a binding without it does not sleep.
- **Sandbox profiles.** Which profiles each pinned binding can set up and
  how an environment proves what it enforces; today's answer for every
  binding is "harness default", declared beside each binding and admitted
  as the profile both the binding and the environment hold.
- **Peer policy vocabulary.** What an environment may narrow in a lease and
  how that is written in Cedar.
- **Local discovery.** A paired gateway announces a dial address, a port, and
  one rotating token per paired peer. The announcement does not carry a key
  or a stable id. See [local discovery](auth/peer-gateways.md#local-discovery).
- **Which tools a policy can gate, per binding.** The share dialog must
  say it; the answer comes from the #142 declaration and the 0014 survey.
- **Listener hardening for a tunnel.** Answered in
  [reaching the gateway through a tunnel](auth/tunnel.md#the-edge-before-anything-runs):
  a tunnel connection whose key holds no credential is closed right after
  the TLS handshake, so pairing stays on the local network, and tunnel
  connections take a pool of their own. Rate limits per source stay open:
  every tunnel connection arrives from `cloudflared` on loopback.
- **Delegating to an environment.** How a parent names the child's
  environment under ADR 329, and how the child's artifacts are delivered
  as results.
- **Hook enforcement at the environment.** Which verdicts must land before
  a tool runs remotely and how the snapshot travels (0014).
- **Fold checkpoints.** Deferred with a written trigger.
- **Relay with storage.** A relay that holds a catch-up feed is a replica
  with an address; separate decision.
- **Provider session portability.** Unknown per binding.
- **Absent-person approvals** (#141).
- **Multi-replica conversation authority.** Not planned.
