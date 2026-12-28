# Architecture decision records

Folders show implementation progress; the `Status` inside a record shows whether
its architectural decision is proposed, accepted, or superseded. Acceptance alone
does not make an implementation done.

- **`todo/`** — proposals and decisions with implementation/integration remaining.
- **`done/`** — implemented decisions, retaining their original IDs and filenames.
- **`0000-template.md`** — template only; never a work item.

## Numbering: open the issue first

**A new record takes the number of the GitHub issue that proposed it.** Open the
issue, then write `todo/<issue>-<slug>.md`. The issue is where the decision is
argued and the record is where it is settled, and they share one number so
either one finds the other.

This is not bookkeeping. Numbering by "the next free one in this directory"
collided twice, both times the same way: two branches in flight, each reading a
directory that cannot see what the other is doing, and whichever merged second
was wrong the moment it landed — with green CI on both, because the filenames
differ and nothing compiles a Markdown directory. GitHub hands out issue numbers
centrally, one at a time, to everybody at once. Two branches cannot be given the
same one.

`0001`–`0014` were written before this rule and keep the numbers they have. A
four-digit number means "from that era" and nothing more; issues are past 140,
so the two ranges cannot meet. `pnpm architecture` refuses a number used twice
either way, for the mistake the rule does not prevent — a file copied and
half-renamed, or a number typed from memory.

The same habit applies past ADRs: anything significant enough to explain gets an
issue before it gets a branch. That is what makes the number available to name
it by.

## Done

[233 — Responsive gateway startup](done/233-responsive-gateway-startup.md) records
the Interactive macOS policy, local timing logs, and deferred follow-up work.

[1198 — Settings inheritance](done/1198-settings-inheritance.md) records the
typed broad-to-near selection rule. Each feature keeps its own storage,
authorization and parent identity.

| ADR | Implemented scope |
| --- | --- |
| [0001 — Redux product state](done/0001-redux-toolkit-for-product-state.md) | Product state and dispatchable conversation actions |
| [0002 — Conversation vertical](done/0002-conversation-vertical-and-gateway.md) | Gateway seam and UI projection; real agent turns continue in 0008 |
| [0003 — Panel vertical](done/0003-panel-vertical.md) | Panel chrome, host adapters, and module boundaries |
| [0004 — Server-owned shortcuts](done/0004-server-owned-keybindings.md) | Server defaults, local cache, and shortcut matching |
| [0005 — Stage-scoped data](done/0005-stage-scoped-local-data.md) | Stage/instance local data roots |
| [0006 — Session ping](done/0006-server-ping-round-trip.md) | Historical dev-only spike ping; the serving gateway now uses 0010 |
| [0007 — Authentication API readiness](done/0007-authentication-delivery.md) | Existing APIs verified, durable lost-response retry tested, registry/gateway bounds measured, retention recorded |
| [0010 — Local authentication](done/0010-local-authentication.md) | Owner bootstrap/recovery, scoped tokens, SDK/CLI, and mandatory gateway authorization |
| [0013 — Files by path](done/0013-files-by-path-not-by-payload.md) | Host file picker, a path attachment on the wire, a `resource_link` in the prompt, and its audit record |
| [173 — Download native agent runtimes on demand](done/173-fetch-agent-runtimes.md) | Superseded by [2109](todo/2109-use-installed-agent-clis.md) |
| [182 — Archiving and deleting conversations](done/182-conversation-deletion.md) | Gateway archive and permanent delete, erasing each agent's own session over ACP, and the panel's Messages list with archive, delete and undo. A Recently Deleted area, bulk delete, an archived view, and what an agent's own delete leaves behind are separate decisions ("Not decided here") |
| [196 — Conversation metadata in an embedded database](done/196-conversation-metadata-database.md) | Ownership, tombstones and summaries in one private SQLite file through `nessa-data`, and a list that reads only its caller's conversations with `complete` exact per caller. No migration: earlier files are deleted by hand. Deferred, watched: a covering index on `summaries`, then page tokens |
| [217 — Linger at Linux setup](done/217-linux-linger-at-setup.md) | Linux setup offers linger and reports only what logind confirms. The app does not turn linger off |
| [221 — Startup refusals are handled or said plainly](done/221-startup-refusals.md) | Setup opens a window instead of aborting, the one shared-read repair, named startup steps and the panel's startup notice, named retirement refusals, and the host's stop of a gateway whose data is gone, on launchd and systemd |
| [231 — Model and tool approval per conversation](done/231-model-and-approval-per-conversation.md) | Catalog-backed model selection fixed at creation, Claude/Codex native approval presets, durable idle-only mode changes and recovery. OpenCode remains fixed Ask; its additional modes are deferred and not advertised |
| [238 — Desktop workspace frontend](done/238-desktop-workspace-frontend.md) | Frontend only: a `workspace` vertical for the desktop window — pure pane layouts, a `WorkspaceSource` port with an in-memory adapter, a desktop store, shared components behind both layouts (plus Classic), a Settings catalogue, the Agents overview, and an icon provider mirroring nessa_ui's contract. Remaining (the record's own list): nessa_ui's icon contract and an access-mode icon slot ([nessa_ui#101](https://github.com/nessalabs/nessa_ui/issues/101)); a watch on the drop's commit frame under load ([#250](https://github.com/nessalabs/nessa-agent/issues/250)). The in-memory audit records a same-tick message and answer in carry-out order ([#249](https://github.com/nessalabs/nessa-agent/issues/249)) |
| [253 — Split panes are one module the workspace wraps](done/253-split-panes-component.md) | `src/desktop/split-panes/` owns the pane model, the drag and its preview, FLIP, and the grid behind one `SplitPanesSource`; the workspace wraps it with nothing a person sees changed, and an architecture rule holds the boundary both ways. Remaining: the move into nessa_ui ([nessa_ui#102](https://github.com/nessalabs/nessa_ui/issues/102)); the sidebar layout's drag frames ([#281](https://github.com/nessalabs/nessa-agent/issues/281)) |
| [315 — Bounded terminal discovery](done/315-bounded-terminal-discovery.md) | Product record reads validate at most sixteen frames / one MiB per step against a captured tail and answer `Ready` or typed `Preparing`; progress lives in `RecordStorage`'s sixteen-entry, incarnation-keyed, exclusively checked-out cache of framing metadata; generic `RecordSource::head` is unchanged. Outside this record: transport permits and shutdown ([#296](https://github.com/nessalabs/nessa-agent/issues/296)); semantic folding and checkpoints ([#277](https://github.com/nessalabs/nessa-agent/issues/277)) |
| [326 — Widgets](done/326-widgets.md) | A plugin view hosted inline, in a pane, or over the panes: `WidgetRef`, registration, the three hosts, Escape, and one import direction for the desktop verticals. Slices #327 and #328 are closed |
| [344 — MCP UI](done/344-mcp-ui.md) | Nessa hosts MCP Apps: a gateway MCP client, tool identity and `_meta`, app calls with policy and audit, and a sandboxed iframe host. Slices #346–#349 are closed. Amends 326 (plugin kinds) and 333 (where an experiment view is built) |
| [483 — Gateway protocol and device client crates](done/483-protocol-and-client-core-crates.md) | Shared wire/read model in `nessa-protocol`, device enrollment and retained sync in `nessa-client-core`, gateway links the client without its `cli` feature (amended, #705) and portable dependency boundaries |
| [596 — Observe every owned conversation](done/596-observe-every-owned-conversation.md) | The desktop index walks `conversation.observe` when `conversation.list` is incomplete. The list bound stays 500. The page size is the catalogue's. Listing and observing open no provider |
| [136 — A stopped turn says so](done/136-a-stopped-turn-says-so.md) | A configured stop names its rule on the turn, in the snapshot, and in the audit. A hook stop names the tool and the hook's reason. The gateway still installs a continue refusal, so #989 keeps #130 open |
| [141 — Unanswered permissions settle at a deadline](done/141-permission-deadlines.md) | A pending review's class deadline answers it, the deadline is its own audit decider, and a third-party harness that cannot defer is reported unavailable. Remembered approvals, notifications, BYOK deferral, and elicitation stay on #141 |
| [768 — Native harness hooks are a per-harness choice](done/768-native-harness-hooks.md) | Claude and Codex read the stored choice at each process start. OpenCode stays suppressed. Default and Drive refusal superseded by [2177](done/2177-native-hooks-on-by-default.md) |
| [2177 — Native hooks are on until someone turns them off](done/2177-native-hooks-on-by-default.md) | A gateway with no saved choice runs Claude's and Codex's own hooks; Drive and shared-use turns run with them on, and the share dialog says so |
| [803 — Every policy decision goes through Cedar](done/803-policy-goes-through-cedar.md) | Gate 18 and the placement check in `scripts/architecture/policy-engine.mjs`. Gateway identity, conversation access, agent commands and MCP App calls, and environment host grants are Cedar policies behind ports, and a Drive grant names its own command hosts. SDK artifact recording was dropped as not policy. Follow-ups: paging `conversation.shares` so a grant can name more hosts ([#832](https://github.com/nessalabs/nessa-agent/issues/832)); the revoke-during-admission window recorded in the record |
| [109 — Stage the bundled runtime in parallel](done/109-parallel-runtime-staging.md) | One `clonefile` of the tree, then one thread seals and `sync_all`s. Ten copy workers lost on a signed Mac. Ready stays ahead of the copy. Signed-Mac comparison remains #562 |
| [270 — Quarantined restore](done/270-quarantined-restore.md) | Stage a verified cut into quarantine, accept by renaming onto an empty live path, and fetch one deferred conversation when it is opened. The desktop and `conversation.read` are not wired. `nessa-backup-plan` stays inspection-only. Ordering table: [quarantined restore](../design/quarantined-restore.md) |
| [1120 — `read_window` says the focused chat's panel](done/1120-read-window-panel.md) | `workspace.publish` carries whether the focused chat's right panel is drawn, its tabs, and the tab in front. `read_window` says the same. State table: [1120](done/1120-read-window-panel.md#states) |
| [1185 — Bound native relay audit retention](done/1185-bound-native-relay-audit-retention.md) | A direct gap and a CLI acceptance trim the audit store they write in that transaction. State table: [1185](done/1185-bound-native-relay-audit-retention.md#states) |
| [1195 — Isolate saved GitHub sign-in](done/1195-isolate-github-sign-in.md) | The GitHub token's only durable copy is the passphrase-sealed vault entry. A plaintext sign-in file is deleted and not imported. An agent command that knows the path does not obtain the token bytes. State table: [1195](done/1195-isolate-github-sign-in.md#states) |
| [746 — A busy discovery source does not end the watch](done/746-a-busy-source-does-not-end-the-watch.md) | An occupied discovery cache is not a spent step, and the work budget starts when discovery does. Amends the occupied row of 315. State table: [746](done/746-a-busy-source-does-not-end-the-watch.md#states) |
| [1138 — A second product submission waits its turn](done/1138-queue-product-submissions.md) | The phone's product hand-off waits in arrival order instead of refusing a second send. Reply waits stay side by side. `busy` remains for the session worker and for Ready and events. State table: [1138](done/1138-queue-product-submissions.md#states). nessa-ios still regenerates `Vendor/NessaNative` and drops the 2 ms retry |
| [1034 — A captured stop is finished after a restart](done/1034-finish-a-captured-stop-after-restart.md) | A person's stop or a session close saved before its scheduling edge is recorded and not continued. A settled stop receipt is still declined by the gateway Stop owner. State table: [1034](done/1034-finish-a-captured-stop-after-restart.md#states) |
| [1671 — The terminal engine runs in one kept helper](done/1671-supervised-terminal-helper.md) | The PTY pump and the one Ghostty model per session run in a Shepherd kept helper. The hub keeps admission, the list, the size owner, and row frames. A server restart adopts the helper and its shells. State table: [1671](done/1671-supervised-terminal-helper.md#states) |

## Todo — implementation priority

[2269 — Issue and review providers](todo/2269-issue-and-review-providers.md) proposes the provider process and host enforcement boundary.

Completed ADR numbers stay unchanged. The pending records below happen to be
numbered in their agreed priority order, because they were written when a number
meant "next in line"; 0010 is already implemented. That coincidence ends with
this list — an issue number says when a decision was proposed and nothing about
when it should be done, so the `Priority` column is the only thing that orders
this table. None of it changes implementation or approval status.

| Priority | ADR | Remaining work |
| --- | --- | --- |
| 2 | [0008 — Reusable Rust agent SDK](todo/0008-agent-client-api.md) | Shared conversation/turn APIs, gateway integration, discovery, and durable event-stream coordination; local Agent/ACP, snapshots, hooks, and scheduling are implemented |
| 3 | [0009 — Event-stream integration](todo/0009-reusable-event-stream-crate.md) | Records and bounded committed reads are integrated (#290, #293, #299, #319). Remaining: replay/live subscriptions with lagging-subscriber errors and slow-subscriber isolation ([#296](https://github.com/nessalabs/nessa-agent/issues/296)), gateway views from committed records ([#277](https://github.com/nessalabs/nessa-agent/issues/277)), recovering creations from records rather than a separate audit, telling one-stream from whole-store failures, a test of two instances' separate stores, and recorded limits for the expected workload |
| 4 | [0011 — Shared conversations and collaboration](todo/0011-nessa-session-protocol-and-authorities.md) | Multiple-surface attachment, authorized transcript replay, and collaboration inboxes |
| 5 | [0012 — Harnesses and optional tools](todo/0012-agent-harnesses-and-optional-tools.md) | Optional MCP/CLI interfaces while preserving external harness behavior |
| 6 | [0014 — Nessa-owned policy hooks](todo/0014-nessa-owned-policy-hooks.md) | Proposed hook enforcement, context disclosure, capability degradation and attributed policy stops |
| — | [133 — Invocation window for a permission-review hook](todo/133-hook-invocation-context.md) | Proposed slice of 0014: every event kind is visible, thinking spends the same 256-event and 64 KiB budget, and a refusal continues unless it says otherwise. The numeric caps remain 0014 |
| 8 | [195 — `tracing` is the telemetry port](todo/195-tracing-is-the-telemetry-port.md) | Superseded by [1491](todo/1491-one-telemetry-dispatcher.md) |
| 9 | [252 — Gateway owns conversations; agents run under a lease; one contract, three transports](todo/252-runtime-roles-and-execution-leases.md) | Proposed: the gateway is the conversation authority; an environment (here, an SSH host, or a paired gateway or worker) runs an agent only under a recorded lease it may narrow; in-process, SSH and paired transports carry one contract; replicas gain none. Companion [runtime architecture map](../design/runtime-architecture.md) holds boundaries, current-versus-proposed state and build order; each step is its own issue |
| 10 | [202 — Versioned local datasets](todo/202-versioned-local-datasets.md) | Accepted. Implemented, in review: conversation metadata and the browser-session journal refuse the gateway as `datasetRefused` — not retried, recorded, said by the host — when they hold something this build cannot read. Session record batches and transcript checkpoints carry a `schemaVersion`. A batch from an earlier version is converted by its steps when read; one no step reaches is refused as that one conversation (`conversation_state_unreadable`, #437). Remaining: steps for the other stores as they change shape |
| 13 | [302 — Effort levels and fast mode in the model catalogue](todo/302-catalogue-reasoning-options.md) | Implemented, in review: each model's verified effort levels, in its provider's names and order, and its fast mode, through the SDK to `EffectiveCapabilities` and the desktop's model and thinking picker. The Claude and Codex bindings send a level and narrow the levels to what their agent advertises ([#310](https://github.com/nessalabs/nessa-agent/issues/310)). Remaining: carrying a chosen level through the server protocol and the desktop, and fast mode, which no binding sends |
| 15 | [329 — Subagents](todo/329-subagents.md) | Proposed: ordinary child Agents with durable parent ownership, inherited approval configuration and recursive parent closure; runtime creation, recovery and regression tables; a joined desktop source, panel and header accessory. Desktop slices #330–#332; runtime slices to be filed under #329 |
| 16 | [333 — Experiments](todo/333-experiments.md) | Proposed: an experiment drawn from its definition (metric, splits, guardrails, verdicts), validated at its adapter, with the best run named by the harness, so any kind reads the same way; `ExperimentSource`; its swarm as subagents. Slices #334–#337 |
| — | [392 — Remote MCP](todo/392-remote-mcp-servers.md) | Accepted and implemented in the gateway and desktop: owned HTTP sessions, OAuth/refresh/revoke, generation fencing, honest app-call outcomes, and authorize/revoke/consent. Remaining: an owner-run check against a consenting remote server. Priority not assigned |
| — | [782 — Native phone retained client](todo/782-native-phone-retained-client.md) | Proposed. Merged slices cover the retained boundary and Swift session. The remaining in-repo slice is the publication lease, catalogue presence, and held-file freshness. Physical-device execution and the product iOS app are outside this repository |
| — | [716 — Open a chat when a record cannot be read](todo/716-open-a-chat-when-a-record-cannot-be-read.md) | A saved record that cannot be read is one transcript line; the chat opens on the records that can. Fatal only for a decoded `Opened` naming another session before a snapshot exists; a foreign record scope becomes one gap, and an unread position is retryable |
| — | [921 — Close product method classification at the gateway](todo/921-close-product-method-classification.md) | Proposed generated `ProductMethod` identity and one exhaustive gateway-owned handler, response-lane, execution-capacity and admission plan. [Source catalogue and migration plan](../design/product-method-classification.md) hold implementation detail; runtime behavior is unchanged |
| — | [1075 — Usage limit blocks ordinary retry](todo/1075-usage-limit-scheduled-continuation.md) | Proposed: one typed usage-limit error, no ordinary resume while a window is exhausted, and one scheduled continuation through `submit`. The [design note](../design/usage-limit-continuation.md) holds the state table |
| — | [2109 — Agents run from the installed CLIs under a catalog of version rules](todo/2109-use-installed-agent-clis.md) | Accepted. P0 (contracts, ports, stubs, protocol, models) in progress; resolution, provider configuration, runtime status, catalog and the runtime status UI follow as separate phases |
| — | [1150 — A tunnel request proves a paired device before it takes a permit](todo/1150-paired-tunnel-admission.md) | Accepted. The gateway, the relay, and the device client in this repository check a per-device secret before a tunnel permit and publish the current tunnel address on the #266 relay. The iOS app calls `rememberRelay`. State table: [1150](todo/1150-paired-tunnel-admission.md#states) |
| — | [2111 — Phones signed in to the owner's Nessa Cloud account introduce themselves to the owner's Macs](todo/2111-account-introduced-phone-pairing.md) | Proposed: an account device directory lets a signed-in phone find the owner's Macs; an introduction creates an owner-phone pairing record that starts Claimed and still needs the owner's Allow. Amends [811](todo/811-owner-phone-authorization.md#pairing-by-account-introduction). State table: [2111](todo/2111-account-introduced-phone-pairing.md#lifecycle) |
| — | [1186 — Stress checks measure the contract they name](todo/1186-stress-check-contracts.md) | Accepted. WebKit control chords, tool-report queue time, and registering restart reports only after scheduling has settled. State table: [1186](todo/1186-stress-check-contracts.md#states) |
| — | [1417 — Gateways everywhere: headless `nessa-server` on remote/cloud VMs + multi-gateway Desktop](todo/1417-gateways-everywhere.md) | Proposed: run `nessa-server` directly on Mac, devboxes, and persistent Cloud VMs over `wss://`, connect Desktop/Phone to 1..N gateways via `GatewayRegistry`, and retire `nessa-env-serve` / SSH lease workers. Slices #1418–#1421 |
| — | [1491 — Telemetry is one dispatcher of generic events; turn origins are audit](todo/1491-one-telemetry-dispatcher.md) | Proposed: `nessa-telemetry` dispatches generic events to the sinks `config.json` turns on (OTel first); each send's origin, client and spoken flag is a durable audit record. State table: [1491](todo/1491-one-telemetry-dispatcher.md#states) |
| — | [1705 — One logical gateway per organization](todo/1705-logical-gateway-per-organization.md) | Proposed: one leader per organization deployment under an epoch, one fence per store, wake-then-read changes, external effects keyed by intent, agents in each team chat's sandbox, model calls through a cell egress proxy with a per-request ledger, every outside service behind an application-owned port. Contracts and models land in P2-0; phases P2-1 to P2-H in [phases.json](../design/logical-gateway/phases.json) |
| — | [1884 — An enterprise above organizations owns who a person is](todo/1884-enterprise-above-organizations.md) | Proposed: an enterprise authority mints person ids and holds member organizations and the sign-in source; each organization keeps roles, teams, work and its own listing and sharing rule, decides from a signed view with a maximum age, and admits sibling visitors on statements from their home organization. Contracts in [enterprise-layer/contracts.md](../design/enterprise-layer/contracts.md) |
| — | [3132 — Nessa Cloud serves artifacts and multiplayer docs from multi-tenant cells](todo/3132-nessa-cloud-multiplayer-docs.md) | Accepted. Phase 0 P0 bugfixes and index hardening in progress; Phase 1 (S3 blobs, unified checkpoints, batched WAL, CRDT comment anchors, legacy draft removal) and Phase 2 (binary WS sync, `DocId`-sharded workers, multi-tenant cells) tracked on [#3132](https://github.com/nessalabs/nessa-agent/issues/3132) |

Auth API readiness and operating-bound work is complete. The
[current Rust SDK](../../crates/nessa-sdk/docs/agent_execution/README.md) provides
Agent composition, local session snapshots, hooks, scheduling, native steering,
operation capabilities, and idempotent submission recovery. ADR 0008 stays in
`todo` because its shared conversation/gateway scope is incomplete. ADR 0009 still
owns durable stream integration and replay; local snapshot restoration does not
complete that work. UI integration is also outstanding.

Primers, research, and detailed auth designs live in
[design/auth](../design/auth/README.md). Operational commands live in the
[local auth guide](../guides/local-auth.md); review findings live in
[reviews](../reviews/local-auth-gateway.md). ADR folders contain decisions only.

Native service audit corrections under review: [688 — shared service directory
permissions](688-shared-service-directory-permissions.md) and [689 — Linux
service-definition replacement](689-linux-service-definition-replacement.md),
including #690's PATH generation replacement.

## Keeping this current

Move a record from `todo/` to `done/` when its implementation scope is complete,
update this index, and repair incoming and relative outgoing links in the same
change. Keep its ID and filename; do not renumber records or keep duplicate copies.
External work stays in `todo/` until Nessa's required integration is complete.
The folder and index own implementation tracking; avoid another status field
that can disagree with them.

Accepted decisions retain their historical rationale. If an architectural decision
changes, add a new numbered record that supersedes it. Proposed records may be
refined during review. Moving files or fixing links does not change a decision.

## What earns a record

- A boundary: what a context owns, and what it does not.
- A dependency direction, especially where the obvious direction was rejected.
- Anything that would be costly to undo: a storage format, a wire contract, a
  concurrency model, a persistence choice, a third-party dependency at the core.
- A deliberate exception to a rule in [../codebase-structure.md](../codebase-structure.md)
  or in the `system-architect` skill.

## What does not

- Anything reversible in an afternoon. Decide it in the pull request.
- Style, naming conventions, formatting. Those live in the `coding` skill.
- Restating a rule that already exists elsewhere.

## Format

Follow [Numbering: open the issue first](#numbering-open-the-issue-first),
then copy [0000-template.md](0000-template.md) into `todo/<issue>-<slug>.md`.
Keep it to one page. If it needs more than a page, the decision is probably two decisions.

[501 — Provider authentication recovery](todo/501-provider-authentication-recovery.md) records typed ACP recovery and the remaining Claude internal-error limitation.

## Hosted GitHub ingress

[1107 — GitHub webhook receiver](todo/1107-github-webhook-receiver.md) records
the Cloudflare Workers Free/D1 ingress contract. Desktop event delivery is
explicitly outside that initial receiver. Live deployment evidence is tracked
on [#1107](https://github.com/nessalabs/nessa-agent/issues/1107).

[1185 — Bound native relay audit retention](done/1185-bound-native-relay-audit-retention.md)
records that a direct gap and a CLI acceptance trim the audit store they write
in that same transaction. The state table is in the record.
