# docs

[Gateway chat setup and current contracts](guides/gateway-chat.md)


Project-specific documentation for Nessa. All contributors follow the
[canonical coding standards](../CODING_STANDARDS.md), including the
[organization gate](../CODING_STANDARDS.md#organization-across-the-repository).
Keep guides with their feature, distinguish current contracts from proposals,
and update indexes and links whenever files move. Extend the authoritative guide
instead of creating a competing copy.

| Document | What it is for |
| --- | --- |
| [System state atlas](state/README.md) | System and service navigation, feature flows, scoped statecharts, source/test evidence, and gaps. Markdown here is the input to the separate local state browser. |
| [../CODING_STANDARDS.md](../CODING_STANDARDS.md) | Repository-wide merge gates: organization, typed errors, boundaries, tests, and audit evidence. Every contributor checks these before merge. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | The map of the code as it stands: what each file owns, the boundaries, the invariants, and where a given change goes. Read this first. |
| [codebase-structure.md](codebase-structure.md) | The general structural rules applied to Nessa specifically — the target shape, the Nessa absences, the host/shell seam, and what the core must never learn. |
| [Pane frame budget](design/pane-frame-budget.md) | Where a pane insert, a subagents open, and a pane drop spend their frame, and the rule that keeps each at or under 50 ms. |
| [Tool disclosure scroll](design/transcript-tool-disclosure-scroll.md) | Opening a tool keeps the clicked header still and opens downward; the end of the transcript still follows while the reader is there. |
| [Worker pool preferences](design/worker-pool-preferences.md) | Retired (ADR 1417). Which paired computer a `peer:any` thread ran on: Devices › Thread order, a channel's own order, busy computers passed over, Boat as overflow, and the config-only live thread cap. |
| [Embed an agent](guides/embed-an-agent.md) | Run a coding agent inside a Rust program of your own. |
| [Run a CI job on your own Mac](guides/own-mac-runner.md) | Connect a Mac to GitHub for one macOS job, safely for a public repository, and turn it off again. |
| [Your first plugin](guides/your-first-plugin.md) | From an empty folder to a page inside Nessa that asks an agent, in about ten minutes. |
| [Agent SDK](../crates/nessa-sdk/docs/agent_execution/README.md) | How nessa-sdk works inside: sessions, hooks, the queue, steering and retries. |
| [Runtime architecture](design/runtime-architecture.md) | Read this to learn how Nessa runs agents on one machine and then on many: the words, the picture, seven situations (laptop, phone, home server, SSH host, someone else's machine, build on the Mac mini and run it here, share one conversation with a friend), leases, the mesh, sandboxes, sharing, directional sync, artifacts, build order and what was borrowed from Tailscale, Syncthing, VS Code and Codex; companion to ADR 252. |
| [Which comments stay](design/remaining-comments.md) | The comments left in the source after the sweep of #1518, and why each kind stays. |
| [Module notes](design/module-notes/) | What the opening comments of single modules explained and no other page did, one page per area; moved out of the source under #1518. |
| [Agent execution design](design/agent_execution/README.md) | Ownership review and separately labeled future gateway/conversation proposals. |
| [Authentication](design/auth/README.md) | Design references; [local usage](guides/local-auth.md) and [gateway review](reviews/local-auth-gateway.md). |
| [What an installed app owns](design/app-resources.md) | Which resources an installed app owns (its conversations and their turns), which it only uses (the owner's agents, never `full`, channels, environments or local files), which it cannot reach, its limits (10,000 kept, 32 running at once), and how Stop, revoke and uninstall end what it started. |
| [Application framework](design/application-framework.md) | Proposal for one package as a plugin or a standalone app: gateway authentication, MCP App mounts, the access grant, and the implementation slices. Nothing in it is built. |
| [Backup verification](design/backup-verification.md) | Read-only export-format and integrity checking; remaining restore contracts. |
| [Offline restore planning](design/offline-restore-planning.md) | Verified-cut inspection and unresolved import/quarantine prerequisites; no activation. |
| [Quarantined restore](design/quarantined-restore.md) | Stage into quarantine, accept onto an empty live path, and fetch one deferred conversation on open. |
| [Gateway alpha review](reviews/gateway-alpha-review.md) | Local architecture review, fixed findings, external comparisons, validation, and remaining release limits. |
| [Runtime staging profile](reviews/runtime-staging-profile.md) | Reproducible macOS measurements of packaged runtime copy, sync, validation, publication, and reuse costs (issue 109). |
| [todo/](todo/README.md) | Pending implementation tasks, including SDK context-first organization and caller updates. |
| [adr/](adr/README.md) | Architecture decisions by implementation progress: [done](adr/done) and [todo](adr/todo). See the index for current scope and external work. |

## The skills

Linked at `.claude/skills/`, and readable directly:

- **`coding`** — the working method for any change. What to settle before
  writing, failure-first design, tests, performance method, how to shape a
  change, how to review your own diff. Includes Rust and React/TypeScript
  references, both of which apply to this repo.
- **`system-architect`** — how to structure a system so the next change stays
  cheap. `codebase-structure.md` above is this applied to Nessa.
- **`method`** — how defects get found, verified, and kept from coming back.

They are symlinks into a checkout of the skills repo. To set them up on a fresh
machine:

```bash
git clone https://github.com/nessalabs/skills.git ../skills && mkdir -p .claude/skills && for s in coding system-architect method; do ln -sfn "$PWD/../skills/skills/engineering/$s" .claude/skills/$s; done
```

Proposed implementation contracts: [session and stream design](design/session-and-stream-contracts.md), [surfaces and collaboration](design/surfaces-and-collaboration.md),
and [sequence diagrams and MCP](design/collaboration-sequences-and-mcp.md).

Completed authentication decisions are in [ADR 0010](adr/done/0010-local-authentication.md);
auth API readiness and operating bounds are in [ADR 0007](adr/done/0007-authentication-delivery.md).

The SDK owns admitted follow-up queueing and steering. UI drafts and the
gateway's authenticated routing are separate responsibilities. Read the current
SDK guides before the proposed conversation contract in [ADR 0008](adr/todo/0008-agent-client-api.md).

[Authorized bounded record reads](design/authorized-record-reads.md) describes
issue #296’s implemented product transport, byte budgets, source lifetime and recovery tests.
