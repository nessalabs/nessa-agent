# See why an agent cannot run, and fix it

## User intent

Saurav, 2026-12-10, in the request behind [host runtimes](host-runtimes.md):
Nessa should gate agent CLIs on minimum versions and help the person update
them. Stated as the intent of this feature: an admin whose agent CLI is
missing, too old, blocked, hidden behind an older copy, or unusable sees why
and the exact command to run, can ask Nessa to look again, and can point Nessa
at another copy.

Saurav, 2026-12-28 ([#3145](https://github.com/nessalabs/nessa-agent/issues/3145)):
"Can we just support updating it from our own app? Like have a button to,
instead of saying update in terminal, when we click on that, just be able to
update them all. [...] to the side of installed agents, have a refresh like
button and an update button. Refreshing just refreshes, like checks all again,
and we can get rid of that. And then update updates everything." This replaces
the alpha rule that Nessa never runs an updater itself.

State pages: [runtime status](../../../docs/state/services/gateway/agent-runtimes/agent-runtime-status.md),
[pin command](../../../docs/state/services/gateway/agent-runtimes/runtime-pin-command.md),
[runtime update](../../../docs/state/services/gateway/agent-runtimes/agent-runtime-update.md).

## Domain rules

One status per agent, published by `HostRuntimes`: `resolving`, `ready`
(possibly `provisional`), `missing`, `unresolved`, `outdated`, `blocked`,
`shadowed`, `invalid` (with its reason) or `managed`, with `pinned`, `path`,
`version`, `required`, `newerPath` when shadowed, and a per-agent `generation`.
A launch the status does not admit is refused with
`agent_runtime_{resolving,missing,unresolved,outdated,blocked,shadowed,invalid,changed,managed}`.

### Methods (P0 wire, P1-U behaviour)

- **RUNUPD-001**: Only an active admin may call `agents.checkRuntimes`, `agents.setExecutablePath` or `agents.updateRuntimes`: the permission `agents.manage`, which counts only for an active admin; a member, peer gateway and guest are refused `not_allowed` before the handler. A plugin is admitted by its own right instead ([APPRIGHT-011](../gateway/plugin-rights.md)), never by this action. `agents.listRuntimes` is a read under `server.read`.
  Required scenarios: only-an-admin-reaches-the-runtime-commands
- **RUNUPD-002**: `agents.listRuntimes`, the `runtimes` of `agents.list` and every change told by `agents.follow` return HostRuntimes' published status and generation, never a copy, with the snapshot and gateway process it came from; they start no runtime check and no new generation (the sign-in reads a status read may start belong to readiness, HOSTRT-009, and to a standard agent's sign-in check, AGENT-038), and `agents.follow` tells them again each time HostRuntimes publishes.
  Model rules: gateway-agent-runtime-status#StatusCurrent
  Required scenarios: status-starts-no-runtime-check, catalog-carries-published-status
- **RUNUPD-003**: `agents.setExecutablePath` refuses an invalid candidate with `agent_executable_invalid` and its reason and stores nothing; a valid one is stored as the path it was asked for (HOSTRT-042: the program runs by that path, which resolves to the file that was checked) in `launch-sources.json`, beside the mock choice and without changing it, with requested and outcome records, and HostRuntimes starts a new generation before it answers; the same request id for another path or setting is `request_reused`, judged by that agent's setting alone; a path that cannot be kept (not absolute, too long, a control character) is `invalid_request` and nothing is checked or stored; `null` clears the pin.
  Model rules: gateway-runtime-pin-command#NothingInvalidStored
  Required scenarios: invalid-pin-stores-nothing, pin-recorded-before-answer, request-reused, path-refused-before-check, retry-after-other-agent
- **RUNUPD-004** [model]: Every input (pin, capture, snapshot, Re-check, external re-probe, the end of an updater) starts a new generation; a probe started before it never publishes. A pin command that reached the store starts one even when it answers a storage or audit failure, and the probe reads the pin stored when it starts.
  Model rules: gateway-agent-runtime-status#StatusCurrent, gateway-runtime-pin-command#PinSeen
- **RUNUPD-005**: A pin applies to the next spawn; a live chat keeps its process; a parked chat resumes its native session on the new path.
  Required scenarios: pin-applies-to-next-spawn
- **RUNUPD-007**: On a managed gateway every one of these commands answers `agent_runtime_managed` and changes nothing.
  Required scenarios: managed-refuses-commands
- **RUNUPD-008**: `agents.install` and `agents.installOptions` exist nowhere in the protocol, client, CLI or desktop.
  Required scenarios: install-methods-gone
- **RUNUPD-009**: Re-check is a rate-limited command and never a flag on a read: `x-recheckBudget.perWindow` per gateway in any `x-recheckBudget.windowMs`; a burst beyond the limit is `rate_limited` with `retryAfterMs`, spends nothing and starts no capture.
  Required scenarios: recheck-rate-limited
- **RUNUPD-010** [model]: A client holds the newest status it was sent: an answer of an older generation in the same epoch never replaces a newer one, and a new epoch replaces everything.
  Model rules: gateway-agent-runtime-status#ClientCurrent

### Updates

- **RUNUPD-023**: An agent's program can be updated when the catalog says how it updates itself, HostRuntimes has settled on it as `ready`, `outdated` or `blocked`, and there is a newer version Nessa supports: any newer one where the catalog sets no enforced upper limit, exactly that limit where it does and the updater takes a version. An update never goes to an older version or past what Nessa supports (proved by `proof_update_target_is_newer_and_allowed`), and any other program shows nothing to update. The same is asked again when the update's turn comes: an update whose program, version, target or file is no longer the one it was asked for does not run.
  Required scenarios: only-a-supported-target, never-leaves-what-nessa-supports, not-run-when-no-longer-wanted
- **RUNUPD-024** [model]: `agents.updateRuntimes` starts the update of one agent, or of every agent that can be updated, and answers at once with the generation each began at; an agent with nothing to update is left out and one whose update runs is not started again. Updaters run one at a time, each only after its request was recorded with the target, the initiator and the version before. The same request id answers the same generations and starts nothing; for another agent it is `request_reused`. The updater is the agent's own program, run with the environment of its launch, without credentials, and no input; it has ended when everything it started has, and is stopped with all of it when its time is up. Running chats keep their process.
  Model rules: gateway-agent-runtime-update#OneUpdaterAtATime, gateway-agent-runtime-update#RecordedBeforeItRuns, gateway-agent-runtime-update#RunsOnlyWhatIsWanted
  Required scenarios: one-at-a-time-between-records, unrecorded-does-not-run, retry-updates-nothing-again, no-question-answered, ended-with-what-it-started, stopped-with-what-it-started, updates-and-tells
- **RUNUPD-025** [model]: The agent's status says `running` from the request until the update has ended, on every path. HostRuntimes looks at the program again after its updater, whatever the updater said, and the outcome is recorded with the version found before the mark goes: updated only when the same program now has another version. A gateway that stops or restarts itself stops its updaters first and records them as interrupted. An update that failed, ran out of time, left a program Nessa can't use, or could not be recorded says so until the next look or update.
  Model rules: gateway-agent-runtime-update#RunningOnlyWhileItRuns, gateway-agent-runtime-update#UpdatedMeansFoundReady, gateway-agent-runtime-update#UpdatedMeansRecorded, gateway-agent-runtime-update#NoUpdaterWithoutOwner
  Required scenarios: ends-as-the-program-found-says, trouble-stays-until-the-next-look, counts-only-with-another-version, a-stopping-gateway-ends-and-records

### Desktop (UI, after an approved mock)

- **RUNUPD-020**: Every status has exactly one presentation with its actions; `provisional` and `pinned` are shown.
  Required scenarios: one-presentation-per-state
- **RUNUPD-021**: After Re-check the row shows "Checking" until a status at or after the returned generation arrives; an older status never replaces a newer one.
  Required scenarios: checking-until-generation
- **RUNUPD-022**: The copy button copies the catalog's command text and runs nothing. The update command shows only where Nessa can't run the update itself or an update failed.
  Required scenarios: copy-never-runs
- **RUNUPD-026**: Beside "Installed agents" stand Refresh, which looks at every agent again, and Update, which updates every agent; an agent's dialog has its own Update when that agent can be updated. A row says "Updating" from the press until that agent's update has ended, then what the program is; one that failed says "Update failed", and why in the dialog. Update is off while there is nothing to update.
  Required scenarios: updates-from-the-window

## Observations and assumptions

- P1-U builds the commands against the `HostRuntimes` port; R1b's
  `LocalHostRuntimes` reads the stored pin at each probe through
  `RuntimePins`. Pins reach a launch only through `HostLaunch` in a
  packaged gateway; the eval world runs standalone on configured commands, so
  RUNUPD-005 is checked in composition with two programs on disk
  (`spec_runupd_005_pin_applies_to_next_spawn` in
  `crates/nessa-server/tests/composition/current_agent.rs`: the live chat
  keeps its process, a new chat spawns the new program, and the chat closed
  in between resumes its own session on the new program). That test starts
  from the status a stored pin produces (HostRuntimes answering ready at the
  second program); the pin-to-status step is RUNUPD-003 and RUNUPD-004.
- RUNUPD-002 `status-starts-no-runtime-check`:
  `spec_runupd_002_status_starts_no_runtime_check` in
  `crates/nessa-gateway-machines/tests/agent_programs/runtimes.rs` (status reads
  admit, re-check and validate nothing and start no generation).
  Review decision (2026-12-17): RUNUPD-002 said a status read starts "no
  process", which was never true: an `agents.listRuntimes` read refreshes
  readiness (HOSTRT-009) and may start a standard agent's sign-in check
  (AGENT-038). The rule now says what it owns: no runtime check and no new
  generation.
- The Re-check limit (`x-recheckBudget`) is the brief's recommended
  answer; each Re-check runs the person's shell profile.
- A `launch-sources.json` that cannot be read loses its pins as it loses its
  mock choices; the file is only replaced atomically, so this needs outside
  damage.
- The admin rule is the permission `agents.manage`, one of administration's
  ([AUTHZ-007](../enterprise/access-policy.md)).
- Members who could download runtimes before can no longer change them.
- Kiro's `kiro-cli update` has no option that skips its questions. It gets no
  input, so where it asks one it ends without updating and the window falls
  back to the command to run in a terminal.
- A gateway killed while an updater runs forgets the update; the updater may
  still end, and the next look finds what it left.
