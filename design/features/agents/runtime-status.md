# See why an agent cannot run, and fix it

## User intent

Saurav, 2026-12-10, in the request behind [host runtimes](host-runtimes.md):
Nessa should gate agent CLIs on minimum versions and help the person update
them. Stated as the intent of this feature: an admin whose agent CLI is
missing, too old, blocked, hidden behind an older copy, or unusable sees why
and the exact command to run, can ask Nessa to look again, and can point Nessa
at another copy. In alpha Nessa never runs an updater itself: it shows the
vendor's command, Re-check and "Use newer path".

State pages: [runtime status](../../../docs/state/services/gateway/agent-runtimes/agent-runtime-status.md),
[runtime update (deferred design)](../../../docs/state/services/gateway/agent-runtimes/agent-runtime-update.md).

## Domain rules

One status per agent, published by `HostRuntimes`: `resolving`, `ready`
(possibly `provisional`), `missing`, `unresolved`, `outdated`, `blocked`,
`shadowed`, `invalid` (with its reason) or `managed`, with `pinned`, `path`,
`version`, `required`, `newerPath` when shadowed, and a per-agent `generation`.
A launch the status does not admit is refused with
`agent_runtime_{resolving,missing,unresolved,outdated,blocked,shadowed,invalid,changed,managed}`.

### Methods (P0 wire, P1-U behaviour)

- **RUNUPD-001**: Only an active admin may call `agents.recheckRuntimes` or `agents.setExecutablePath`: Cedar action `runtime.manage`, permitted to an active admin holding the `credential.manage` grant, like every other admin action; a member, paired phone, app, peer gateway and guest are refused `forbidden` before the handler. `agents.runtimeStatus` is a read under `server.read`.
  Required scenarios: only-an-admin-reaches-the-runtime-commands
- **RUNUPD-002**: `agents.runtimeStatus` returns HostRuntimes' published status and generation, never a copy, with the snapshot and gateway process it came from; it starts no process.
  Model rules: gateway-agent-runtime-status#StatusCurrent
  Required scenarios: status-starts-no-process
- **RUNUPD-003**: `agents.setExecutablePath` refuses an invalid candidate with its reason and stores nothing; a valid one is stored in `launch-sources.json` with requested and outcome records before it answers; the same request id for another path is `request_reused`; `null` clears the pin.
  Required scenarios: invalid-pin-stores-nothing, pin-recorded-before-answer, request-reused
- **RUNUPD-004** [model]: Every input (pin, capture, snapshot, Re-check, external re-probe) starts a new generation; a probe started before it never publishes.
  Model rules: gateway-agent-runtime-status#StatusCurrent
- **RUNUPD-005**: A pin applies to the next spawn; a live chat keeps its process; a parked chat resumes its native session on the new path.
  Required scenarios: pin-applies-to-next-spawn
- **RUNUPD-007**: On a managed gateway both commands answer `agent_runtime_managed` and change nothing.
  Required scenarios: managed-refuses-commands
- **RUNUPD-008**: `agents.install` and `agents.installOptions` exist nowhere in the protocol, client, CLI or desktop.
  Required scenarios: install-methods-gone
- **RUNUPD-009**: Re-check is a rate-limited command and never a flag on a read; a burst beyond the limit is `rate_limited` and starts no capture.
  Required scenarios: recheck-rate-limited
- **RUNUPD-010** [model]: A client holds the newest status it was sent: an answer of an older generation in the same epoch never replaces a newer one, and a new epoch replaces everything.
  Model rules: gateway-agent-runtime-status#ClientCurrent

### Desktop (UI, after an approved mock)

- **RUNUPD-020**: Every status has exactly one presentation with its actions; `provisional` and `pinned` are shown.
  Required scenarios: one-presentation-per-state
- **RUNUPD-021**: After Re-check the row shows "Checking" until a status at or after the returned generation arrives; an older status never replaces a newer one.
  Required scenarios: checking-until-generation
- **RUNUPD-022**: The copy button copies the catalog's command text; nothing in the UI runs it.
  Required scenarios: copy-never-runs

## Observations and assumptions

- P0 ships the methods with a stub `HostRuntimes`: every agent is `resolving`
  at generation 0, and both commands answer `temporarily_unavailable` once
  Cedar admits them. P1-U replaces the stub.
- The admin rule uses the existing `credential.manage` grant rather than a new
  grant: every admin action is shaped that way, and a new grant would leave
  every existing admin credential without it (no migration in alpha).
- Members who could download runtimes before can no longer change them.
- A Nessa-run vendor self-update is modelled ([runtime update](../../../docs/state/services/gateway/agent-runtimes/agent-runtime-update.md)) and deferred until Saurav asks for it.
