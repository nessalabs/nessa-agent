---
id: gateway-catalog-snapshot
title: One catalog snapshot for every reader
kind: statechart
status: proposed
summary: "The gateway builds one snapshot from the compiled baseline and the
  person's override.json plus local desktop model choices, numbers every publish with a new SnapshotId, and swaps
  it whole. An override can add priced models, which never offer Auto, and tighten
  version rules, nothing else. A launch is admitted only on a runtime status evaluated
  under the current SnapshotId."
parent: gateway
sourceRevision: "12ef554a9a310ba59d3f8ae8e6f1bcab0d253634"
sources:
  - crates/nessa-catalog/src/application/service.rs
  - crates/nessa-catalog/src/application/snapshot.rs
  - crates/nessa-server/src/composition/host_adapter/discovery.rs
  - crates/nessa-server/src/composition/host_adapter/installed_models.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/launched_provider.rs
  - crates/nessa-acp/src/vendors/discovery.rs
  - crates/nessa-catalog/src/application/catalog.rs
  - crates/nessa-catalog/src/infrastructure/baseline.rs
  - crates/nessa-catalog/src/infrastructure/files.rs
  - crates/nessa-gateway-machines/src/agents/application/gateway_catalog.rs
  - crates/nessa-gateway-sessions/src/following/view.rs
  - crates/nessa-server/src/composition/agent.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - crates/nessa-gateway/src/product/state.rs
  - crates/nessa-acp/src/vendors/mod.rs
  - crates/nessa-catalog/src/infrastructure/catalog_agents.rs
  - crates/nessa-gateway-machines/src/agents/application/enablement.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CatalogSnapshot.tla
  config: tla/services/gateway/CatalogSnapshot.cfg
  steps:
    Init: The gateway publishes snapshot 1 of its compiled baseline with no override.
    EditOverride: A person writes override.json, possibly one that fails validation.
    PollOverride: The gateway reads a valid override.json and keeps it as accepted.
    Publish: The catalog service publishes the merged snapshot under a new SnapshotId.
    Evaluate: HostRuntimes evaluates the agent's status under the current snapshot.
    Admit: HostRuntimes admits a launch at spawn.
    Crash: The gateway stops; in-memory status is gone.
    Start: The gateway starts on baseline plus the last valid override, snapshot 1
      of a new gatewayEpoch; the window receives it.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:50.843Z
  config: tla/services/gateway/CatalogSnapshot.cfg
  modelDigest: 4bd63cb915be3b3dd0cb5772cd7491090c2f2c019e1fdb2650ad81fa76c161b4
  states: 799
  held:
    - TypeOK
    - OverrideOnlyTightens
    - OverrideNeverGrantsModes
    - PublishedModelsPriced
    - AdmitMatchesCurrentRules
    - ClientFollowsRestart
    - InvalidOverrideChangesNothing
    - SnapshotIdGrows
    - SnapshotConverges
  broke: []
  unchecked: []
---
# One catalog snapshot for every reader

Related: [A turn is priced with the snapshot it started on](catalog-turn-pricing.md), [Which signed catalog revision a gateway runs (later phase)](catalog-activation.md).

A snapshot (`CatalogSnapshot`) is one immutable value: the models, prices,
runtime rules and (Phase 2) agent registry of one baseline (later: one
fetched revision), with the person's override already merged, validated
together. The catalog service owns it and swaps it whole once its
reader/writer gate has no admission open (a waiting publish holds new
admissions back); a spawn holds an admission while it reads it (contract N4). What a snapshot holds and the two numbers on it
(`CatalogRevision`, `SnapshotId`) are owned by
[contract C6](https://github.com/nessalabs/nessa-agent/issues/2109).

```mermaid card=lifecycle title="Snapshot"
stateDiagram-v2
    [*] --> Published: start [baseline + override.json if valid, else last accepted; audit write fails: last accepted reported invalid, unaudited, retried next poll]
    Published --> Published: override.json bytes unchanged, or the result equals the current snapshot / nothing
    Published --> Merging: override.json changed
    Published --> Merging: installed choices changed or expired
    Merging --> Published: local choices change members / audit, publish SnapshotId+1, tell agents.follow
    Merging --> Published: merged snapshot valid / audit, save accepted copy, publish SnapshotId+1, tell agents.follow
    Merging --> Published: merged snapshot invalid / keep accepted members, audit, publish the report under SnapshotId+1, tell agents.follow
    Merging --> Published: audit write fails / publish nothing, retry next poll
    Merging --> Published: accepted copy write fails / audit the withdrawal, publish the failure as invalid, retry when override.json changes
    Published --> Down: process stops
    Merging --> Down: process stops
    Down --> Published: start / SnapshotId restarts at 1
    class Published working
    class Merging waiting
    class Down ended
```

## Installed choices on a local desktop

After startup, one worker per supported adapter checks the admitted CLI under
the default account. The worker requests choices through its `ModelDiscovery`
port. The injected desktop adapter opens a session in an empty directory
without a prompt, conversation content or MCP servers. The SDK checks the shipped
adapter version. The worker compares the CLI path, file identity, captured
environment and sign-in version before and after each probe. A change discards
the result. A missing sign-in version or a read that exceeds the resolution
deadline leaves only configured choices. Each worker permits one sign-in
read at a time. A timed-out read holds its permit until it returns so a
stalled keychain cannot accumulate background requests. The catalog keeps one
result per agent in memory.
The worker checks the identity every 30 seconds and on runtime changes. It
probes on a changed identity or after 15 minutes. An unavailable runtime or
failed session removes its additions. An audit failure leaves the published
snapshot in place and the worker retries after 30 seconds.

The ACP model select owns the choices and their labels. Codex's values are model
IDs. Claude's are moving aliases, so the worker also starts the installed CLI
once, sends only its `initialize` control request and reads the exact ID,
effort levels and fast mode of each value. A choice is listed under that ID, so
a later release that compiles the same model names the same model.
A successful selection confirms the adapter's choice. It does not establish
account entitlement or which upstream model served a turn. A catalog refresh
does not rewrite committed conversation IDs. A choice missing after restart
can be unavailable until the first successful refresh. Registered launches use
the configured entries before default-account discovery, including their
original image limits. A gateway that hosts agents in sandboxes, or runs them on
an account of its own, retains the configured catalog. A desktop gateway that can
also run team turns asks Claude and Codex too; its team chats never use those
lists, because another key pays for them. What a team's key has is read
separately (MACC-007).

Configured entries win on the exact provider and model ID. Missing modality
evidence retains their recorded image support. An explicit text-only native
response narrows it. A new Codex choice needs both adapter image support and
an exact native `model/list` match with image input before the existing image
defaults apply. Claude's CLI says nothing about images, so a Claude model no
release has compiled takes none. The binding supplies admission ceilings for
new choices. Discovery supplies no price, training cutoff or additional
approval presets, and effort levels and fast mode only for Claude. A team turn still requires a price stamp.

Codex's choices are its own model IDs and the whole list its account offers.
A compiled OpenAI model missing from a non-empty Codex list is marked
unoffered in the snapshot (`CatalogSnapshot::offered`), and `agents.list`
leaves it out unless it is the agent's configured default or an override
added it. It stays in `models()`, so a conversation already on it still
builds. A list with a row discovery rejected marks nothing.

Claude's list is the models it puts forward now, not all its account can run.
A compiled Claude model missing from it is marked unlisted
(`CatalogSnapshot::unlisted`): `agents.list` still carries it with
`unlisted: true`, pickers leave it out unless it is the one in use, and it
launches as before. When the configured default is unlisted, `agents.list` names
the model Claude opens on as the default. Without an answer from Claude nothing is marked, so the
compiled list is what a person sees. A discovered model that Claude stops
listing before a release compiles it is gone from the snapshot, and a chat on
it is refused as `model_unavailable` until another model is chosen.

On a custom model provider (a non-OpenAI `model_provider` in Codex's
`config.toml`, such as Amazon Bedrock), Codex lists the provider's own IDs,
for example `global.openai.gpt-6-astra`, and no compiled ID. The account's
sign-in version is then a mark of that `config.toml`, so discovery runs on it,
when the provider is usable (its `env_key`, if it names one, is set). A key
Nessa keeps or an `auth.json` credential comes first and gives the version
instead. With neither, a custom provider whose `env_key` is unset gets no
version, and discovery does not run.
A compiled model whose `providerIds` (in `models.json`) name a listed ID stays
offered under its catalog ID and name, and that alias is not added as a model
of its own; `CatalogSnapshot::served_ids` maps the catalog ID to the alias
that comes first in `providerIds` among those the account lists, whatever
order the account lists them in. This mapping holds even when discovery
rejected a row and the list is not whole; only hiding needs a whole list. The default account's launch copies that map into
`ProviderSettings::model_ids`, so Codex is configured with the alias, for new
and existing conversations alike, while records, prices and approval modes keep
the catalog ID. Every other compiled OpenAI model is unoffered and the
provider's other IDs are added. The model option's current value is the model
the account's own configuration opens on; `CatalogSnapshot::account_default`
keeps it (as the catalog ID when it is an alias), and `agents.list` uses it as
Codex's default when the configured default is unoffered. A new model it names
is admitted ahead of the 256-model cap, so the default is always in the list.

A gateway-hosted or fixed agent's turn on its default account, on a compiled model the
snapshot marks unoffered, is refused before the agent is asked with
`model_not_offered_by_provider` (`model_offer_audit.rs` in the server's
composition), and a record naming the agent, provider, model and snapshot is
written under `audit/model-offer`, with the principal, surface and request of
the command that opened the agent when one did (`AgentBrief::initiator`) and the
chat it was opened for (`AgentBrief::conversation`). A
record that cannot be written fails the turn as `audit_unavailable`. A model served under a provider ID is not
unoffered and launches on that ID.

## Readers

| Reader | Takes one `Arc<CatalogSnapshot>` | Keeps it for |
|---|---|---|
| Provider build (`provider_for_fixed`, managed adapter, keyed policy) | each build | that binding's `EffectiveCapabilities` |
| `agents.list` / `agents.follow` | each answer, each change | one answer |
| Team profile model check, conversation view | each call | one call |
| Image limits | each upload, for the conversation's agent and model | one upload |
| `HostRuntimes` (resolution, admission) | each evaluation; a new `SnapshotId` bumps every agent's generation | one status |
| Egress | the turn's snapshot ([turn pricing](catalog-turn-pricing.md)) | one turn |

No reader opens a catalog file. No conversation stores a snapshot. Nothing
from a snapshot enters the restoration fingerprint.

## Override

`<namespace>/catalog/override.json` is written only by a person. What it may
contain is owned by [contract C6](https://github.com/nessalabs/nessa-agent/issues/2109).
The merge: an added model must carry a price row and limits, never offers
Auto and otherwise has what its agent gives every model (the
listing and the launch both read `composition::agent::offered_modes`). An
image-capable Codex model without explicit limits uses the [gateway image
profile](../../../../design/codex-phone-images.md). Other models require
explicit image limits. A minimum version is the higher
of the two; blocked versions are the union. No field grants an approval mode,
lowers a minimum, removes a model, names a path or maps a model id.

The gateway reads the file at start and every 10 s on `nessa_timer::clock`,
and acts only when its bytes differ from the last read it acted on. A read
during which the file changed (its identity before and after the read
differ) is skipped until the next poll; write the file by renaming a
finished copy into place. A file
that does not parse, or whose merge with the baseline fails validation, is
reported in `agents.list` (`catalog.overrideState = "invalid"` and
`catalog.overrideProblem`, at most 512 bytes) and changes no member: the last accepted override (kept in
`<namespace>/catalog/accepted-override.json`, written with
`PrivateTempFile::persist_beneath` + `sync_directory` before the publish)
stays in force, across a restart too. A missing file is a valid empty
override. The report itself is published as a snapshot with the same
members and a new `SnapshotId`, so `agents.follow` tells it; a runtime
status re-evaluates under the new id and reaches the same answer.

One step owns a change: it computes the next members and override state
from the read, and when they equal what is published nothing happens (an
identical refusal is audited once). Otherwise it writes the outcome
(applied, cleared, refused) to `<namespace>/audit/catalog/`, then saves
the accepted copy if it changed (a refusal never touches it), then
publishes; what it holds moves only once the publish succeeds. When the
audit write fails nothing is saved or published and the next poll tries
again, logging the problem once. When the save fails a second record
withdraws the first, the failure is published as invalid with the accepted
members kept, and the save is tried again when override.json changes or the
gateway restarts. A record is written before its change takes effect, so a
crash between the two leaves an applied record with no snapshot; the next
start reads override.json again and audits what it finds. A half-written
file is refused until the finished file is read.
Returning to the accepted file after a refusal is a change and is audited.
At start, with override.json absent, an accepted copy that no longer
applies is audited as cleared and removed. Only the refresh, under the
service's lock, publishes. A withdrawn change leaves an applied record and
a later refused record under one `snapshotAfter`; the later one is final. A configured default model must be a compiled catalog model, so
clearing an override never takes away an agent's default. The file is at most 256 KiB, and adds at most 64
models and 64 price rows. A price row repeats its model's limits and must
equal them; only models of an egress-priced provider (Anthropic, OpenAI)
need one. A `config.json` that still names `agents.catalog` is refused; the
desktop start deletes the key first.

## Catalog agents and enablement (P2b)

Two more inputs feed the same one step that owns a change, under the same
lock and audit: the catalog's agent layer and this host's enablements. The
baseline `catalog/agents.json` lists no agent; the agent layer
(`{agents, models, runtimes}`, at most 256 KiB) is where a later remote
catalog (P1-C2) will put `standard-acp` agents. Until then only an eval build
reads one, from `<eval control>/catalog-agents.json`, polled with
override.json; every other build has no layer. An entry is validated as the
[agent registry](agent-registry.md) table states, its models must belong to a
layer agent's provider, and its runtime rules must name its program with a
`direct` band. Anything invalid refuses the layer, audited
(`agent_layer_changed`), and keeps the snapshot.

`agents.setEnabled` (Cedar `agents.manage`) enables one launch by name: the
request carries the launch digest the admin saw in `agents.listDetails`
(`launch.launchDigest`, with the program and arguments), and the step refuses
`launch_changed`, storing nothing, when the snapshot's digest for that agent
is no longer that one. The digest is the sha256 of one canonical form (keys
sorted) of the program, its arguments and the agent's runtime rules, so any
change to what is found and started disables the agent, and a reordered file
does not. A catalog agent's launch has one owner, its entry: it must find
its program by that one name, with no other names, no fallback paths and
only `direct` bands, and the gateway refuses an executable-path pin for it
(and a launch refuses one an older state left), so the program the admin
sees is the one looked for. The program, arguments and version-probe
arguments are printable ASCII only; other entry text refuses control,
bidirectional and invisible format characters. Enabling records
`{launch digest, default model, context and output limits}` for the agent in
`<namespace>/agents/enablement.json` (private temp file, persisted, directory
synced). Enabling again replaces the row with the catalog's current default model
and limits. Disabling removes the row, also for an agent the layer no longer
lists, so a retired agent's enablement can be withdrawn before it returns.

The step runs in the override's order: build the members, write the catalog
audit (`agent_enablement`, naming the agent, `correlationId` = the
principal and request id), save the file,
publish. A failed audit changes nothing; a failed save writes a `refused`
record and changes nothing; a publish that finds the catalog moved puts the
previous file back (or, if that fails, refuses every later enablement until
restart). An `enablement.json` that cannot be read at start enables nothing
and refuses every enablement until a restart reads it, so a write never
replaces rows it could not read; a file naming an agent twice is unreadable,
and so is a layer giving one agent's runtime rules twice.

The model and limits are configured values from then on: a later catalog
change to that model does not move them, and nothing of the catalog enters a
conversation's fingerprint. An entry whose launch digest differs from the
recorded one is offered (in `agents.listDetails`, `enabled: false`) and not
listed, and its models and runtime rules leave the snapshot with it. The
command's own records go to `<namespace>/audit/agent-enablement/`, keyed by
principal, request id and attempt number, never replaced: a `requested`
record (initiator, agent, the state observed before, choice and named
digest) before the change, and an `outcome` record after it, for every
attempt: `applied` (enablement before and after, the snapshot it was applied
in) or `refused` (its code). A retry after an applied attempt is answered as
that attempt was, naming the same snapshot and the gateway epoch it was
applied in; after a refused one it runs as
the next attempt; a request id reused for another command, or whose last
attempt has no outcome (the gateway stopped mid-change), is refused
`request_reused`, so an old attempt can never undo a later command.

## Runtime status follows the snapshot, not the revision

An override that raises a minimum or blocks a version changes the snapshot
but not `CatalogRevision`. `HostRuntimes` keys staleness on `SnapshotId`: a
new id bumps every agent's generation, the old status is dropped, and
admission at spawn needs a status evaluated under the current id. Keying on
the revision admits a now-outdated CLI (control S5).

## Restarts: SnapshotId is per process

`SnapshotId` starts at 1 in every process, so it orders answers only within
one process. Every answer that carries it (`agents.list`, `agents.listDetails`,
`agents.listRuntimes`) also carries `gatewayEpoch`, a random value chosen at
start (contract N5). A window orders listings by `(gatewayEpoch, snapshotId)`
and replaces what it holds when the epoch differs. A window that compared
`snapshotId` alone would refuse the new process's listings until their id
passed the one it last saw, and keep showing models the restarted gateway no
longer lists (rule `ClientFollowsRestart`).

## Where it is checked

`crates/nessa-server/tests/composition/host_adapter/discovery.rs` exercises
the worker with controlled model replies and an in-memory catalog. It checks
that a late result for a replaced executable never publishes, a failure removes
the extra choices and a later refresh restores them.
`crates/nessa-catalog/tests/override/discovery.rs` checks replacement, fallback,
exact Claude IDs and unlisted models (`spec_catalog_037_*`, `spec_catalog_038_*`), image evidence, the unpriced turn refusal and the models a
Codex list leaves unoffered (`spec_catalog_018_*`) and a custom provider's
own IDs and default (`spec_catalog_034_*`).
`crates/nessa-catalog/tests/override.rs` (`spec_catalog_002` to `_012`),
`crates/nessa-server/tests/composition/local_auth.rs`
(`spec_catalog_004_a_model_the_override_adds_never_offers_auto_and_is_never_a_default`),
`runtime_config.rs` (`spec_catalog_013`), `crates/nessa-catalog/tests/agents.rs`
(`spec_agent_036_*`, `spec_agent_037_*`, `spec_agent_041_*`), and the eval stories
`verification/eval/turns/stories/catalog-*.ts` and `registry-standard-agent-runs.ts`,
`registry-digest-change.ts` against a running gateway.
`scripts/check-architecture.mjs` refuses a catalog file named outside
`crates/nessa-catalog` and tests (CATALOG-001), and a change to a file under
`catalog/` without a higher `catalog/revision.json`.

## Owners and what is dropped as stale

| Fact | Owner | Stale input dropped by |
|---|---|---|
| Baseline members | the program (compiled in) | — |
| Enabled launches | catalog service (`agents/enablement.json`), changed only by `agents.setEnabled` | an entry whose digest differs is offered, not listed |
| Agent layer | the catalog source (eval control file until P1-C2) | an invalid layer is refused; the snapshot stays |
| Desktop choices | catalog service, in memory | replacement per adapter after checking the admitted runtime again |
| Accepted override | catalog service (`accepted-override.json`) | byte compare with the last read acted on; a read that raced a write is skipped; invalid file ignored |
| Current snapshot and `SnapshotId` | catalog service, write guard on publish | readers re-take on their next unit of work |
| `gatewayEpoch` | the gateway process, chosen at random at start | a window resets what it holds on a new epoch |
| Agent runtime status | `HostRuntimes` ([contract C7](https://github.com/nessalabs/nessa-agent/issues/2109)) | per-agent generation; a status of an older `SnapshotId` |
| CLI path | `HostRuntimes` ([contract C1](https://github.com/nessalabs/nessa-agent/issues/2109)) | — |

## Rules

The recorded TLC run covers the baseline and override transitions. It excludes
the local discovery input and its unpriced choices. The review checkpoint
covers the source and tests for snapshot publication and discovery. The
upstream serving model and account entitlement are outside this review.

| Rule | Kind | Meaning |
|---|---|---|
| OverrideOnlyTightens | invariant | Every published snapshot keeps the baseline's models and at least its minimum version. |
| OverrideNeverGrantsModes | invariant | The models that allow Auto are exactly the code's (later: the signed catalog's); an override adds none. Full belongs to the agent, not to a model, so it is not part of this rule. |
| PublishedModelsPriced | invariant | Every model in a published snapshot has a price row. |
| AdmitMatchesCurrentRules | invariant | No launch is admitted for a CLI version the current snapshot refuses. |
| InvalidOverrideChangesNothing | step | While override.json is invalid, the accepted override does not change, across restarts too. |
| SnapshotIdGrows | step | Within one process, every publish that changes the snapshot has a larger `SnapshotId`. |
| ClientFollowsRestart | invariant | While the gateway runs, the listing a window holds is the published snapshot's, across restarts. |
| SnapshotConverges | liveness | After the last edit, the published snapshot is baseline + the last valid override. |

A step rule compares each step with the one before it. The model checks it as
an invariant: every action adds the rule's name to `slips` when its step
breaks the rule, so the checker reports the break by name.

