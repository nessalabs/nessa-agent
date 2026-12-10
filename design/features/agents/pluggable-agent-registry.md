# Agents from the catalog

## User intent

Saurav, 2026-12-10, in the plan he pasted for using installed agent CLIs: after
the host runtimes and the catalog, agents become config-driven, so adding an
agent that speaks plain ACP is configuration, not a Nessa release. The plan
narrows that (approved with the plan, 2026-12-10): Claude, Codex, OpenCode,
Kiro and Antigravity stay compiled, because their differences are behaviour
(sign-in stores, presets, usage readers, sandbox kinds), and one data kind,
`standard-acp`, comes from the catalog's agent list, runs only after an admin
enables it on a host, and takes the plain value of every behaviour field.
Builds on [one descriptor per coding agent](agent-descriptors.md).

State pages: [agent registry](../../../docs/state/services/gateway/agent-runtimes/agent-registry.md),
[retired agent data](../../../docs/state/services/gateway/agent-runtimes/retired-agent-data.md).

## Domain rules

`AgentRegistry` is a member of `CatalogSnapshot`, published with it. `AgentId`
becomes a name-keyed slug; whether an agent is listed is the registry's answer.

### Registry snapshot and tolerance (P2a)

- **AGENT-030**: Every agent view in one answer comes from one snapshot and carries its `SnapshotId`.
  Required scenarios: one-snapshot
- **AGENT-031** [model]: An agent the current snapshot does not list gets no harness open and no turn; open and admission check under the catalog read guard, in the admission shape of HOSTRT-022.
  Model rules: gateway-agent-registry#NoOpenForUnlisted, gateway-agent-registry#RetiredGetsNothingNew
  Required scenarios: registry-retire-mid-turn
- **AGENT-032** [model]: A running turn keeps its driver through any publish.
  Model rules: gateway-agent-registry#LiveTurnKeepsItsDriver
- **AGENT-033**: A changed entry reaches the next harness open, never a running turn.
  Required scenarios: change-reaches-next-open
- **AGENT-034** [model]: Start and serving never fail because data names an unlisted agent; rows and folders are kept; names up to the identifier bound round-trip.
  Model rules: gateway-retired-agent-data#StartupNeverFails, gateway-retired-agent-data#RowsSurviveStart, gateway-retired-agent-data#RetiredAccountKept
  Required scenarios: long-name-round-trips, registry-restart-with-retired-agent
- **AGENT-035** [model]: Deleting a conversation of an unlisted agent owes its erasure; it is final only after erasing.
  Model rules: gateway-retired-agent-data#FinalMeansErased
  Required scenarios: registry-delete-owed
- **AGENT-040** [model]: A sign-in that finishes after its agent left the registry adds no account.
  Model rules: gateway-retired-agent-data#NoAccountForUnlisted
  Required scenarios: sign-in-across-retire

### Standard ACP agents (P2b)

- **AGENT-036**: A catalog agent entry is valid only as its validation table states; anything else refuses the publish and keeps the snapshot.
  Required scenarios: entry-table, program-with-slash-refused, behaviour-field-refused, environment-block-refused, unpriced-provider-refused
- **AGENT-037**: A catalog agent runs on a host only while its enablement (`agents.setEnabled`, Cedar `runtime.manage`) matches its current launch digest.
  Required scenarios: digest-change-disables
- **AGENT-038**: A standard agent is `ready` only after the generic probe reported signed in for the resolved program.
  Required scenarios: generic-probe-readiness
- **AGENT-039**: A standard agent is never placed in a team sandbox and never reaches sandbox egress.
  Required scenarios: no-sandbox-for-standard
- **AGENT-041**: An enabled agent's model and limits are configured values recorded at enablement; a catalog change never changes a conversation's fingerprint.
  Required scenarios: limits-are-configured

## Observations and assumptions

- AGENT-002 is kept: the fixture agent becomes a test catalog entry rather than a cargo feature (P2b).
- AGENT-005 is kept: a standard agent's environment is the shared variables only.
- Operator-written `standard-acp` entries in `config.json` are a later, separate change with the same validation and enablement.
