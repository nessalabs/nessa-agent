# One catalog of models, prices and agent version rules

## User intent

Saurav, 2026-12-10, in the request behind [host runtimes](host-runtimes.md):
move models, prices and runtime rules into a refreshable catalog so new models
and minimum-version bumps need no app update. Stated as the intent of this
feature: a gateway offers the models, prices and agent version rules of its
catalog, a person running a gateway can add a model or tighten a version rule
without a new app, and every part of the gateway agrees on what the catalog
says.

State pages: [catalog snapshot](../../../docs/state/services/gateway/agent-runtimes/catalog-snapshot.md),
[turn pricing](../../../docs/state/services/gateway/agent-runtimes/catalog-turn-pricing.md),
[remote catalog activation](../../../docs/state/services/gateway/agent-runtimes/catalog-activation.md),
[the composer follows the list](../../../docs/state/services/desktop/workspace/catalog-follow.md).

## Domain rules

`nessa-catalog` owns the catalog. A `CatalogSnapshot` holds models, prices and
runtime rules (and, in Phase 2, the agent registry), built and validated
together; readers take the current snapshot whole. `SnapshotId` grows on every
publish within one process and orders every answer; `CatalogRevision` is the
published revision of a catalog and serves only as a watermark. The compiled
baseline is `catalog/runtimes.json`, `catalog/models.json`,
`catalog/model-prices.json` and `catalog/revision.json`.
A person changes one gateway's catalog through `<namespace>/catalog/override.json`.

### Snapshot (P0 types, P1-C behaviour)

- **CATALOG-001**: Every reader takes one whole snapshot; nothing outside `nessa-catalog` opens a catalog file.
  Required scenarios: readers-share-snapshot
- **CATALOG-002**: A gateway starts on its compiled baseline plus its last accepted override, never waiting for a network, wherever it runs.
  Required scenarios: starts-offline
- **CATALOG-003** [model]: An override adds priced models with limits and tightens version rules only; it cannot replace or remove a model, lower a minimum or unblock a version.
  Model rules: gateway-catalog-snapshot#OverrideOnlyTightens, gateway-catalog-snapshot#PublishedModelsPriced
- **CATALOG-004** [model]: An override never grants a mode; a model it adds has only what its agent gives every model (Ask and, where the agent has it, Full), never Auto, at listing and at launch, and is never a configured default.
  Model rules: gateway-catalog-snapshot#OverrideNeverGrantsModes
  Required scenarios: override-model-never-auto
- **CATALOG-005** [model]: An invalid override is reported in `agents.list` and changes nothing, across a restart too.
  Model rules: gateway-catalog-snapshot#InvalidOverrideChangesNothing
  Required scenarios: invalid-override-keeps-last
- **CATALOG-006** [model]: Every publish has a new `SnapshotId`; a runtime status of an older id never admits a launch.
  Model rules: gateway-catalog-snapshot#SnapshotIdGrows, gateway-catalog-snapshot#AdmitMatchesCurrentRules
  Required scenarios: publish-raises-minimum
- **CATALOG-007** [model]: A change reaches new provider builds, `agents.follow` and the egress without a restart; a model the snapshot no longer has is refused at the next build as `model_unavailable`.
  Model rules: gateway-catalog-snapshot#SnapshotConverges
  Required scenarios: override-adds-a-model
- **CATALOG-011**: `agents.list` carries each model's effort levels and fast mode and the catalog status (revision, source, override state and problem); `agents.follow` tells every new snapshot.
  Required scenarios: list-carries-catalog-status
- **CATALOG-012**: Every change to the published override state or members, refusals and returns to the accepted file included, is audited before the accepted copy is saved and before it is published; a failed audit publishes nothing and the next poll retries; a failed accepted-copy write is audited as withdrawn and published as invalid with the accepted members kept, until `override.json` changes or the gateway restarts.
  Required scenarios: audit-before-publish
- **CATALOG-013**: A `config.json` naming `agents.catalog` is refused with an error naming the key to delete; a desktop gateway loads and validates `config.json` first (a bad file is refused and left untouched), then removes the key from it, and the MCP settings writer never writes it.
  Required scenarios: desktop-removes-catalog-key, catalog-key-refused
- **CATALOG-014**: A runtime rules file is refused whole unless every agent this build knows has rules and no other agent does; names are basenames; fallback paths are absolute or under `~/` with no `..`; each agent has one to four version arguments and a version pattern of at most 128 bytes with exactly one capture group; each has one to eight bands, no two for the same adapter, each with its minimum at or below its max-tested and at most 32 blocked versions; display text is at most 256 bytes with no control characters.
  Required scenarios: baseline-rules-parse, malformed-rules-refused

### Pricing (P1-C)

- **CATALOG-008** [model]: Every request of a turn is priced with the price table of the snapshot the turn started on; never unpriced. A team turn's facts and its turn token name the table by content digest (sha256 of the merged price book). A turn starts only on a model the current table prices; before it stamps a turn the gateway writes the table to `<namespace>/catalog/prices/<digest>.json`; the egress, in-process or `nessa egress serve`, reads that file by digest, holds the table for the turn, and refuses a request whose table it cannot read with `nessa_prices_pending` (503, retryable) without forwarding it.
  Model rules: gateway-catalog-turn-pricing#EgressCoversTurn, gateway-catalog-turn-pricing#EgressHoldsForTurn
  Required scenarios: egress-prices-follow-the-catalog
- **CATALOG-009** [model]: Nothing from the catalog enters the restoration fingerprint: the token limits it hashes are the configured values whatever the snapshot holds.
  Model rules: gateway-catalog-turn-pricing#FingerprintIgnoresCatalog
  Required scenarios: fingerprint-inputs
- **CATALOG-015** [model]: A price file a stamped turn names stays readable while any live turn names it. The gateway never removes a price file.
  Model rules: gateway-catalog-turn-pricing#StampedDigestReadable
  Required scenarios: stamped-digest-kept
- **CATALOG-010**: An image is fitted to the conversation's own model; an image-capable Codex model missing explicit limits uses PNG/JPEG, 5,000,000 base64 bytes and a 2048 px long edge. Explicit limits win. Text-only models, other models with no limits and unsupported encodings still refuse images. `agents.list`, the conversation view, send and upload apply one rule, and a held image the current model's limits refuse (after a switch) is refused at send before it is accepted. An upload ticket follows the conversation's committed model; while an agent or model switch is being committed the view and send follow the running agent, so for that moment a ticket or a send can be refused.
  Required scenarios: per-model-images

### Installed model discovery

A person can pick newly advertised models without waiting for a catalog release.
Saurav, 2026-12-28: the installed agent is asked for its current models first,
and the handwritten list is used only when asking fails.

- **CATALOG-016**: Use the unique ACP model select values as launch identities (Codex), or the exact ID each stands for (Claude, CATALOG-037), and require exact per-model evidence for new image support.
  Required scenarios: advertised-choices, modality-evidence
- **CATALOG-017**: A bounded local probe replaces the previous discovery in the audited snapshot, preserves compiled and override metadata and prices, and drops stale additions on failure.
  Required scenarios: refresh-discovery, offline-fallback, discovery-worker
- **CATALOG-018**: When an adapter's choices are catalog IDs and list every model its account offers (Codex), `agents.list` leaves out the compiled models of its provider that the account did not list, except an override's additions and the agent's configured default. An empty list, or a list with a row discovery rejected, hides nothing. Claude's list follows CATALOG-038 instead. Launches still take the whole catalog, except that CATALOG-036 refuses an unoffered model's turn. A team chat runs on a team's key, so this list never decides for it (MACC-008).
  Required scenarios: the-picker-hides-what-codex-does-not-offer, a-dropped-row-hides-nothing

- **CATALOG-037**: Claude and Codex are asked for their models on every desktop gateway that runs them on the person's own account, beside team chats too. Claude's select values are moving aliases, so the installed CLI is also asked, with no prompt sent, which exact ID each stands for; a choice is listed under that ID, with the effort levels and fast mode the CLI reports, and is the same model as a compiled one with that ID. A value the CLI gives no `claude-` ID for adds nothing. A `[1m]` suffix names the same model.
  Required scenarios: the-installed-claude-names-its-models, claude-choices-need-the-exact-id, a-new-claude-model-joins-the-list-once, claude-and-codex-are-asked-for-their-models
- **CATALOG-038**: When every row of Claude's list was read, `agents.list` marks each compiled Claude model missing from it `unlisted`, except an override's additions. Pickers leave an unlisted model out, unless it is the one in use. It still launches, so a saved chat, project or role that names it keeps it, with its name and levels. When Claude does not answer, or a row cannot be read or its default is on no other row, nothing is marked and the compiled list stands. A new chat opens on the composer default while Claude lists it, else on the model Claude itself opens on; `agents.list` names that model as the default when the configured one is unlisted. The list never decides for a team chat (MACC-008).
  Required scenarios: an-older-claude-model-is-unlisted-and-still-runs, a-claude-row-without-an-id-unlists-nothing, a-claude-that-does-not-answer-leaves-the-compiled-list, the-listing-marks-what-claude-no-longer-lists, the-picker-shows-the-agents-own-list

- **CATALOG-039**: OpenCode offers the Claude and GPT models its Zen key reaches, listed under OpenCode with OpenCode's own IDs, and every OpenCode chat picks its own model. The compiled list names only models the enforced OpenCode version carries, because Nessa starts it with its own model refresh off.
  Required scenarios: opencode-chat-runs-claude-then-gpt
  Tier: pr

- **CATALOG-034**: When Codex runs on a custom model provider (a non-OpenAI `model_provider` in its `config.toml`), discovery runs on that account and the picker offers exactly the IDs Codex lists, under the provider's own names, except where CATALOG-035 offers a listed alias under its catalog model. When the configured default is not among them, `agents.list` opens on the model the account's own configuration selects, if Codex lists it. That model keeps its place among the 256 discovered models a provider may add, so the default is always a listed model.
  Required scenarios: a-custom-provider-account-has-a-sign-in-version, a-custom-provider-offers-only-its-own-ids, a-custom-provider-opens-on-its-own-model, the-account-model-is-kept-when-the-list-is-full

- **CATALOG-035**: A compiled model may name the IDs other providers serve it under (`providerIds` in `models.json`, most preferred first). When an account's list names one of them and not the catalog ID, the model stays offered under its catalog ID and name, the listed alias is not added as a model of its own, and a chat on that model, new or existing, is launched on the alias that comes first in `providerIds` among those listed, whatever order the account lists them in. This holds whether or not the list is whole (CATALOG-018). A provider ID names one model of its provider and is never another model's own ID.
  Required scenarios: a-provider-id-offers-its-catalog-model, an-existing-chat-is-sent-the-provider-id, provider-ids-are-unique, a-partial-list-still-sends-the-provider-id

- **CATALOG-036**: A turn of a gateway-hosted or fixed agent on its default account, in a channel's folder or with a job or reply style or with neither, on a compiled model the snapshot marks unoffered (CATALOG-018) and serves under no provider ID (CATALOG-035), is refused before the agent is asked, with `model_not_offered_by_provider`. A team chat's turn is checked against its paying key instead (MACC-009). Nothing is sent, and a record of the refusal naming the agent, provider, model and catalog snapshot is written under `audit/model-offer`, with the chat it was opened for and who asked (principal, surface and request) when an explicit command opened the agent: creating a chat, changing its model or approval mode, switching its agent, or a send that opens it. An opening the gateway makes on its own records no initiator. If the record cannot be written, the turn fails with `audit_unavailable` instead.
  Required scenarios: a-model-the-account-does-not-offer-is-refused-before-the-turn

The worker accepts an injected source of model choices. A late answer for a replaced runtime cannot publish. A failed refresh withdraws additions and a later probe can restore them.

Plan. Probe the admitted desktop default account in an empty directory without a prompt. Match Codex native modalities by exact model. Apply the binding ceilings when upstream omits limits. Use the existing catalog publication and switch acknowledgments.

Adversarial review. Recheck runtime identity after I/O, exclude registered accounts from default-account additions and merge after validating overrides. Preserve explicit negatives and use verified metadata only for exact keys.

### Desktop (P1-C-desktop)

- **CATALOG-020** [model]: The picker lists exactly the models the chat's gateway lists, with their effort levels and fast mode, and follows a new snapshot without a reload. A listing is taken only from the current `agents.follow` or from a read nothing was written after, never older than the one held by `(gatewayEpoch, snapshotId)`; nothing under `src/` names a catalog file.
  Model rules: desktop-workspace-catalog-follow#NeverBackward, desktop-workspace-catalog-follow#Converges, desktop-workspace-catalog-follow#PickerFollowsChatGateway
  Required scenarios: picker-follows-catalog-change

### Remote signed catalog (later, after a published release)

- **CATALOG-030** [model]: Only a bundle signed with this build's catalog key, of kind `nessa-catalog` and this build's schema, valid, and newer than its schema's watermark and the baseline is stored.
  Model rules: gateway-catalog-activation#CacheOnlyGood, gateway-catalog-activation#CacheTrustedWhenUp, gateway-catalog-activation#WatermarkCoversCache
- **CATALOG-031** [model]: No watermark ever decreases; the running revision never decreases within a build; an unreadable `state.json` is never reset.
  Model rules: gateway-catalog-activation#WatermarkNeverDecreases, gateway-catalog-activation#ActiveNeverDecreasesWhileUp, gateway-catalog-activation#ActiveNeverDecreasesAcrossRestart, gateway-catalog-activation#UnreadableStateServesBaseline
- **CATALOG-032** [model]: A downgraded app accepts newer bundles of its own schema.
  Model rules: gateway-catalog-activation#OwnSchemaNeverStuck
- **CATALOG-033**: A failed fetch leaves the snapshot as it was and is retried on the clock.
  Required scenarios: failed-fetch-keeps-snapshot

## Observations and assumptions

- CATALOG-006 `publish-raises-minimum`: `spec_catalog_006_publish_raises_minimum` in `crates/nessa-gateway-machines/tests/agents/local_host_runtimes.rs` (a ready status settled under the older snapshot is refused `agent_runtime_outdated` at the next admission and re-settles as outdated under the new minimum). CATALOG-033 waits on the remote signed catalog (P1-C2), which waits on a published release.
- Token limits have one owner, `models.json`; a price row repeats its model's limits and is refused unless they are equal.
- Data never names something Nessa runs, except detection facts, display-only install and update command text (never executed) and, in Phase 2, a `standard-acp` program basename with bounded arguments behind per-host enablement.
- Shared (enterprise) replicas each read their own accepted override and can differ for one poll interval.
- `catalog/runtimes.json` minimums are today's pinned versions until P1-R1b measures them. Kiro and Antigravity do not enforce their max-tested version; OpenCode does, at 1.19.6, the only version whose permission behaviour and model list are recorded: its launch turns its own model refresh off, so the compiled OpenCode models are exactly checked against that version. Antigravity's install command text is a placeholder until measured.
