---
id: "gateway"
title: "Local gateway"
kind: "service"
status: "implemented"
summary: "The local gateway receives authenticated Nessa commands."
parent: "nessa"
sources:
  - "crates/nessa-gateway/src/product/socket.rs"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-server/src/composition/root.rs"
diagramLinks:
  Product: "client-commands"
  Conversations: "gateway-conversation"
  SDK: "sdk"
  Reads: "gateway-record-reads"
  Attachments: "gateway-attachments"
  MCP: "mcp"
  Auth: "auth"
  Events: "gateway-external-events"
---

# Local gateway

The local gateway receives authenticated Nessa commands. It owns conversations, checks access and coordinates agents, stored history, images and app tool calls.

It can accept work before an agent is ready. Current views, command replies and deletion progress each describe different parts of that work.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Product[Authenticated product socket]
    Conversations[Conversation identity and deletion]
    SDK[SDK attachment and work]
    Reads[Bounded physical history reads]
    Attachments[Attachment ownership]
    MCP[MCP sessions and apps]
    Auth[Identity and access]
    Events[Optional inbound event router]
    Events -->|durable submit| Conversations
    Product -->|fresh admission| Auth
    Product --> Conversations
    Product --> Reads
    Conversations -->|one Agent per live slot| SDK
    Conversations --> Attachments
    Conversations --> MCP
```

## Browse this area

- [GitHub reads](github-reads.md)
- [Share one GitHub budget and answer cache per sign-in](github-read-budget.md)
- [Background tasks](background-tasks.md)
- [External event admission](external-events.md)
- [Attachments and content](attachments/README.md)
- [Conversation identity and deletion](conversation.md)
- [Bounded physical history reads](record-reads.md)
- [Outbound webhook foundation and remaining integration](webhook-foundation.md)
- [Outbound webhook credential and principal admission](webhook-admission.md)
- [Webhook credential issuance and receipt identity](webhook-issuance.md)
- [Durable outbound webhook state and audit](webhook-outbox.md)

## Model coverage

This component index routes to the feature owners. Their finite models check only the safety slices stated on each owner page; no single aggregate application lifecycle is claimed. Source checkpoints do not inherit to child pages.


## Additional gateway feature owners

These operations have separate admission and resource lifetimes. Their bounded
models link back to the source that owns those decisions.

- [Export a consistent backup cut](backup-export.md)
- [Verify, quarantine and accept a backup](backup-restore.md)
- [Delegate to another agent thread](agent-thread-tools.md)
- [Check a change guide against a fresh listing](change-guide-check.md)
- [List a repository's change once for everyone waiting](change-listing.md)
- [Follow the chat list](follow-list.md)
- [Follow one chat's view](follow-view.md)
- [Enroll, read and forget peer gateways](peer-gateways.md)
- [Announce a paired gateway on the local network](peer-discovery.md)
- [Reach a gateway through a tunnel](tunnel-connectivity.md)
- [Pair a device through current receiver holding](device-pairing.md)
- [Pair a phone introduced by its Nessa Cloud account](account-introduced-phone.md)
- [End what a phone asked when the computer signs out of Nessa Cloud](introduced-phone-sign-out.md)
- [Tell the owner which phones are waiting](pairing-waiting.md)
- [Answer a store outage as a wait, not a sign-out](admission-answers.md)
- [Carry one request through the gateway](gateway-call.md)
- [Keep work with the connection it belongs to](connection-work.md)
- [Pair a gateway as the same person and recover attribution](same-person.md)
- [Release a native connection pool slot](pool-membership.md)
- [Install the gateway's release on a new cloud box](cloud-box-install.md)
- [The machine of a Cloud Box](cloud-box-machine.md) (proposed)
- [A thread on another machine](away-thread.md)
- [The place of a thread on another machine](away-place.md)
- [A chat's own copy of its project](own-copies.md)
- [Where a chat works when nobody says](place-by-itself.md)
- [Where a chat's threads work](thread-places.md)
- [Choosing and suggesting the tools of a project](project-tools.md)
- [Removing a kept worktree and bringing it back](removed-copies.md)
- [Clearing up worktrees that no chat has](old-worktrees.md)
- [A worktree that shares disk space](shared-files.md)
- [Get a chat's worktree ready](worktree-setup.md)
- [Add a chat's work to its project](chat-work.md)
- [Let a chat's agent combine its work](chat-work-combine.md)
- [Keep what each turn changed](turn-snapshots.md)
- [Whose change it was, in a copy two chats share](turn-sharing.md)
- [Undo the latest turn and go back to an earlier one](turn-undo.md) (proposed)
- [A worktree's own databases](worktree-databases.md)
- [Setting a worktree's database back](set-back-database.md)
- [A worktree's own Postgres databases](worktree-server-databases.md)
- [Move one chat to a box and back](chat-move.md)
- [Use a folder on this computer from a chat on a box](linked-folder.md)
- [The key of a thread's machine](thread-key.md)
- [Put a persistent cloud gateway to sleep](cloud-box-sleep.md)
- [Let a remote agent use one folder on this computer](directory-grants.md)
- [Stop captured parent and descendant turns](parent-stop.md)
- [Thread tools across a swarm](swarm-access.md)
- [Make a thread and send its first message in one call](create-thread-first-message.md)
- [Start a thread at an asked access](create-thread-access.md)
- [What a chat that shows only posts shows](turn-posts.md)
- [Tell a lead what the person writes in other chats](project-notices.md)
- [Messages and reports across a swarm](swarm-delivery.md)
- [Count what an installed app keeps and runs](app-principal-gate.md)
- [End an installed app's work on revoke or uninstall](app-principal-teardown.md)
- [Edit a document together](live-doc.md)
- [Versions and agent edits of a live document](live-doc-versions.md)
- [When a live document runs out of versions](live-doc-cap.md)
- [Save a whole document into a live one](live-doc-whole.md)
- [Ask the agent to show a file its reply names](named-file-nudge.md)
- [Publish an artifact as a page](page-publish.md)
- [Move a page between public and private](page-access.md)
- [Carry edits between a document and people outside](shared-doc.md) (proposed)
- [Change who can open a shared document or app](shared-doc-switch.md) (proposed)
- [Sign out of Nessa Cloud while work is under way](sign-in-door.md) (proposed)
- [One call to Nessa Cloud](cloud-call.md) (implemented)
- [Answer a call about Nessa Cloud](cloud-area.md) (implemented)
- [Sign in to Nessa Cloud, and out of it](cloud-sign-in.md) (implemented)
- [A phone's sign-in to Nessa Cloud](phone-cloud-account.md) (implemented)
- [Taking webhooks from Nessa Cloud](webhook-hand-over.md) (proposed)
- [Starting a webhook's turn](webhook-turn.md) (proposed)
- [One socket to Nessa Cloud](cloud-socket.md) (implemented)
- [Move an artifact with its chat to a new owner](artifact-owner.md) (proposed)
- [Link and unlink by hand](artifact-link-requests.md) (proposed)
- [Folders in the Library](library-folders.md)
- [Two windows move one artifact](library-placement.md)
- [Follow changes across lost connections](follow.md) (proposed)
- [Send a fresh start in parts](follow-start.md) (proposed)
- [Facts that have no place](follow-live.md) (proposed)
- [Several follows on one connection](follow-places.md) (proposed)
- [Read, ask and send one change](follow-batch.md) (proposed)
- [Repeat deletions after a restore](artifact-restore.md) (proposed)
- [Order the Library by when each artifact was last opened or published](artifact-recents.md)
- [Keep an agent's page in the panel](kept-pages.md)
- [Settle a model change before an agent opens](model-change-settle.md)
- [Call a gateway method from the CLI or MCP](call-a-method-from-the-cli-or-mcp.md)
- [Find each agent's program on this computer](agent-runtimes/host-agent-runtimes.md) (proposed, #2109)
- [Start only the program that was checked](agent-runtimes/host-agent-runtime-launch.md) (proposed, #2109)
- [One conversation start across its owners](agent-runtimes/agent-runtime-start.md) (proposed, #2109)
- [One agent's runtime status, Re-check and pin](agent-runtimes/agent-runtime-status.md) (proposed, #2109)
- [Update an agent's CLI from Nessa](agent-runtimes/agent-runtime-update.md)
- [One catalog snapshot for every reader](agent-runtimes/catalog-snapshot.md) (proposed, #2109)
- [A turn is priced with the snapshot it started on](agent-runtimes/catalog-turn-pricing.md) (proposed, #2109)
- [Which signed catalog revision a gateway runs](agent-runtimes/catalog-activation.md) (later phase, #2109)
- [Which agents this gateway can run, snapshot by snapshot](agent-runtimes/agent-registry.md) (proposed, #2109)
- [Keeping what belongs to an agent that is not listed](agent-runtimes/retired-agent-data.md) (proposed, #2109)
- [One leader per org deployment, fenced at every store](deployment-leader.md) (proposed, ADR 1705)
- [External effects are at least once, keyed by intent](deployment-leader-effects.md) (proposed, ADR 1705)
- [Run teammates' turns in one team chat's sandbox](sandbox-turn.md) (proposed, ADR 1705)
- [Each per-turn sandbox defence is needed](sandbox-turn-defences.md) (proposed, ADR 1705)
- [Send a turn's model requests through the cell's egress proxy](model-egress.md) (proposed, ADR 1705)
- [One ledger row per model request, spend within a stated bound](model-egress-budget.md) (proposed, ADR 1705)
- [Refresh a team connector's token once, and bind consent to its attempt](connector-refresh.md) (proposed, ADR 1705)
- [Edit a team's agent profile while its chats run](team-profile.md) (proposed, ADR 1705)
- [Wake, sleep and adopt a team chat's sandbox](sandbox-lifecycle.md) (proposed, ADR 1705)
- [A lease whose runner was lost is let go once the sandbox accounts for it](sandbox-lost-lease.md) (proposed, ADR 1705)
- [MCP stand-ins of a sandbox turn are served through the run's channels](sandbox-mcp-channels.md) (proposed, ADR 1705)
- [A sandboxed turn starts behind the allow set its chat reaches now](sandbox-egress-refresh.md) (proposed, ADR 1705)
- [A lost wake leaves at most an orphan the leader refuses, and a restore never asks for a destroyed key](sandbox-lost-wake.md) (proposed, ADR 1705)
- [The runner in a team chat's sandbox adopts one term and runs only its runs](sandbox-runner.md) (proposed, ADR 1705)
- [One instance key at EC2: the client token makes one instance](sandbox-ec2-key.md) (ADR 1705)
- [One instance key at Boat: the Idempotency-Key makes one sandbox, a label retires it](sandbox-boat-key.md) (ADR 1705)
- [Set up a team gateway in the team's AWS account](aws-team-gateway-setup.md) (proposed)
- [Restore one org deployment to a point in time, in place](hosted-restore.md) (proposed, ADR 1705)
- [Hold every org, team and person cost limit at the egress proxy](cost-limits.md) (proposed, ADR 1705)
- [Keep several accounts for an agent](agent-accounts.md) (proposed)
- [Know which account needs signing in](agent-account-sign-in.md) (proposed)
- [Run a chat on the account the person chose](conversation-account.md) (proposed)
- [Answer setup's agent question without starting anything](agent-readiness-cache.md)


[Busy record discovery](record-read-discovery.md) owns the distinction between
occupied cache checkout, validation progress and the active work budget. An
occupied stream waits for its own release rather than ending a watch or waiting
for every unrelated stream.
