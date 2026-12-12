# Agents run from the CLIs installed on the computer

## User intent

Saurav, 2026-12-10: he installed Nessa on a computer that runs Claude Code
through Amazon Bedrock, and Nessa downloaded its own pinned Claude instead of
using the installed `claude`. He asked for Nessa to use the agent CLIs the
person already has (Claude, Codex, OpenCode, Kiro, Antigravity), to gate them on
minimum versions with a way to update, and to keep models, prices and version
rules in a catalog that can change without a new app. A Bedrock-configured
Claude must work end to end, whether Bedrock is set by the login shell or by
the `env` block of the CLI's user settings.

The goal: a gateway finds each agent's program on its own computer, says why
it cannot run one, starts only the file it verified, and never downloads an
agent CLI. Decision record: [ADR 2109](../../../docs/adr/todo/2109-use-installed-agent-clis.md).
State pages: [host agent runtimes](../../../docs/state/services/gateway/agent-runtimes/host-agent-runtimes.md),
[launch](../../../docs/state/services/gateway/agent-runtimes/host-agent-runtime-launch.md),
[handshake](../../../docs/state/services/gateway/agent-runtimes/host-agent-runtime-handshake.md),
[start](../../../docs/state/services/gateway/agent-runtimes/agent-runtime-start.md).

## Domain rules

`HostRuntimes` (nessa-gateway) is the one owner of which program an agent runs.
`HostEnvironment` owns the captured login-shell environment. Candidates, in
order: the pin (`agents.setExecutablePath`), the captured login-shell `PATH`,
the process `PATH`, the catalog's fallback paths for this platform. A
candidate is resolved to its file for the identity and safety checks, but it is
asked its version, and started, by the path it was found at, the way a shell
runs it: a launcher that serves several tools from one file tells them apart
by the name it was started under. Each piece names the phase that builds it;
P0 ships the types, ports and stubs.

### Capture (P1-R1a)

- **HOSTRT-011**: Every gateway, headless included, captures its own login shell; a profile that hangs costs at most the capture budget, once, at startup; after that it never blocks serving, and after a Re-check a conversation start waits at most the capture budget plus the reap. MCP server launches and the background-task runner keep the startup capture for the life of the process (a Re-check or a later capture updates agent launches only; using a changed `PATH` there needs a gateway restart), and when the startup capture fails or times out they start with the gateway's own environment and nothing else.
  Required scenarios: hanging-profile-does-not-block, ssh-host-reads-status
- **HOSTRT-014** [model]: At most one capture is in flight; a new one kills the old.
  Model rules: gateway-host-agent-runtimes#SingleFlight
  Required scenarios: recapture-kills-the-old
- **HOSTRT-025**: The capture carries the names of provider selectors and plumbing variables, the names (never values) of credential variables present in the shell, and no captured value reaches a log, a process record, a journal or a lease frame.
  Required scenarios: capture-names-only, capture-values-not-logged

### Resolution (P1-R1b)

- **HOSTRT-001** [model]: Never `missing` or `unresolved` while the capture that could find the program runs.
  Model rules: gateway-host-agent-runtimes#NoMissingWhileCapturing
- **HOSTRT-002** [model]: An answer from an older generation never changes what is known.
  Model rules: gateway-host-agent-runtimes#KnownTruthful, gateway-host-agent-runtimes#CaptureTruthful, gateway-host-agent-runtime-launch#VerifiedIsCurrent
  Required scenarios: out-of-order-probe-dropped
- **HOSTRT-004** [model]: `shadowed` only when a later candidate is verified, newer and in band.
  Model rules: gateway-host-agent-runtimes#ShadowedOnlyWithNewer
- **HOSTRT-005** [model]: After the last change and a Re-check or external re-probe, the status settles; nothing watches files.
  Model rules: gateway-host-agent-runtimes#Converges, gateway-agent-runtime-start#Converges
- **HOSTRT-012**: A candidate in an unsafe folder, a temporary folder, an unresolvable shim, or a non-regular file is never launched and is reported `invalid` with its reason; a pinned file that disappears stops at `invalid` and never falls through to a `PATH` copy.
  Required scenarios: unsafe-folder, temporary-folder, unsupported-shim, not-regular-file, pinned-missing
- **HOSTRT-015** [model]: `ready` is never reported below the minimum, or on a blocked version, of the current snapshot, provisional included.
  Model rules: gateway-host-agent-runtimes#ReadyInBand
- **HOSTRT-016** [model]: The winning candidate is the first present one in the order above.
  Model rules: gateway-host-agent-runtimes#OrderFollowsContract
  Required scenarios: process-path-rank
- **HOSTRT-041**: The catalog's fallback paths are always checked, however many folders the two `PATH`s hold; only the `PATH` candidates share the candidate cap.
  Required scenarios: fallback-past-long-path
- **HOSTRT-042** [model]: A candidate is asked its version, and a process is started, by the path it was found at or pinned by, never by the file that path resolves to. At spawn and at session creation the path must still resolve, through the same safety checks, to the verified file with the verified identity; otherwise `agent_runtime_changed` and a re-probe. The file and identity are read again after the version answer; if they changed while it was asked, the answer is dropped, not kept, and the candidate is asked again (at most three times, then `version_unreadable`). A kept answer stays per question (path asked, file and identity, arguments, search path) until a Re-check. Session creation also refuses with `agent_runtime_changed` when the file behind the path is no longer the one the process was admitted on, because a stable path no longer changes when an update replaces the file behind it. A link moved away and back while one version answer runs is not seen (the same accepted window as the exec, C1). Every folder a link passes through on the way to the file is held to HOSTRT-012's rules, because whoever can change one of them can change what runs.
  Model rules: gateway-host-agent-runtime-launch#LaunchVerified, gateway-host-agent-runtime-launch#CliIsVerified, gateway-host-agent-runtime-launch#LaunchRunsPinnedFile, gateway-host-agent-runtime-launch#VerifiedIsCurrent
  Required scenarios: multiplexer-answers-by-name, link-moved-before-spawn, link-moved-while-asked, file-changed-after-spawn
- **HOSTRT-024** [model]: A published status is the one the current inputs give.
  Model rules: gateway-agent-runtime-start#StatusCurrent, gateway-agent-runtime-status#StatusCurrent
- **HOSTRT-009** [model]: `GET /onboarding/agents` serves only the readiness answer the gateway kept, or waits for a probe already running; it starts no process and reads no file. Only the gateway itself (at start, on each `HostRuntimes` or sign-in evidence change, and on its own slow recheck while an agent is not ready and setup has read the route in the last two minutes) and the authenticated `agents.runtimeStatus` read start a probe, one at a time; a refresh asked for while one runs is answered by a probe after it.
  Model rules: gateway-agent-readiness-cache#RouteNeverProbes, gateway-agent-readiness-cache#RouteAnswersFresh, gateway-agent-readiness-cache#RefreshSettlesFresh, gateway-agent-readiness-cache#OwnerChangesFollowed, gateway-agent-readiness-cache#AtMostOneProbe
  Required scenarios: onboarding-reads-cached-status

### Launch (P1-R1b)

- **HOSTRT-003** [model]: A process starts only from the file the current pin names, with the identity that was verified and a version that satisfies the snapshot current at spawn; otherwise `agent_runtime_changed` and a re-probe. A change applies to the next spawn (new session, resume, respawn); an open harness keeps its process.
  Model rules: gateway-host-agent-runtime-launch#LaunchVerified, gateway-host-agent-runtime-launch#LaunchRunsPinnedFile, gateway-agent-runtime-start#SpawnRunsPin
  Required scenarios: file-swapped-before-spawn
- **HOSTRT-017** [model]: No launch and no readiness answer without the launch environment of the current capture.
  Model rules: gateway-host-agent-runtimes#LaunchHasCapturedEnv, gateway-host-agent-runtime-launch#LaunchHasCapturedEnv, gateway-agent-runtime-start#SpawnHasCurrentEnv
- **HOSTRT-018** [model]: A provisional `ready` never admits.
  Model rules: gateway-host-agent-runtimes#ProvisionalNeverAdmits
- **HOSTRT-019** [model]: A wrapped adapter's CLI is the verified file and satisfies the snapshot current at session creation.
  Model rules: gateway-host-agent-runtime-launch#CliIsVerified, gateway-host-agent-runtime-launch#CliSatisfiesSnapshotAtExec
  Required scenarios: adapter-cli-rechecked
- **HOSTRT-022** [model]: One admission shape: one synchronous step under a catalog read guard checks the status and generation (`ExecutableUse::admit`), takes the `AccountGate` lease without waiting (refused while a logout or removal holds the account), spawns, and drops the guard right after the spawn returns. A catalog publish takes the write guard, so a spawn satisfies the snapshot current at spawn, a block published before it is never bypassed, a publish never waits behind a lease, and a publish completes while an agent process runs.
  Model rules: gateway-agent-runtime-start#SpawnSatisfiesSnapshot, gateway-agent-runtime-start#BlockNeverBypassed, gateway-agent-runtime-start#GuardNeverWaits, gateway-agent-runtime-start#PublishLands, gateway-agent-registry#GuardOnlyAroundSpawn
  Required scenarios: publish-during-admit, publish-during-direct-admit, publish-while-agent-runs
- **HOSTRT-020**: Bundled adapters answer exactly the shipped version, read from the harness package Nessa installs them from. A direct agent (one whose descriptor names no bundled adapter: OpenCode, Kiro, Antigravity) answers, in `initialize`, exactly the version verified for the started file, inside its band; one nothing verified (its mock, or a command named in the gateway's configuration) answers a version inside the band of the snapshot its admission holds until the spawn returns. Both sides read the version with the catalog's `versionPattern` for the agent, so `1.19.0-nightly` from `--version` and `1.19.0` from `initialize` are the same version. The baseline patterns are not anchored: the version is found wherever it sits on the line, so `2.1.346 (Claude Code)`, `codex-cli 0.177.3` and a version after a word or inside colour codes all read. Anything else is refused with the runtime code on the open's error, and a direct agent whose admission checked no version never opens.
  Model rules: gateway-host-agent-runtime-handshake#ReadyRunsVerifiedFile, gateway-host-agent-runtime-handshake#ReadyFitsAdmittedBand
  Required scenarios: adapter-version-exact, direct-version-is-the-verified-one, direct-version-in-band, reported-version-changed-refused, unchecked-direct-never-opens
- **HOSTRT-021**: A blocked version, or one above an enforced max-tested, never runs a turn; one above an unenforced max-tested runs, and the process's execution audit records it (`untested_version_launch`, naming the agent, the version and the max-tested) before its first turn, for a direct agent from the version it reports and for a CLI a bundled adapter drives from the version verified for its file; an open whose record cannot be written fails. A process started only to delete a session runs no turn and has no execution audit, so it is not recorded.
  Model rules: gateway-host-agent-runtime-handshake#ReadyFitsAdmittedBand, gateway-host-agent-runtime-handshake#AboveTestedIsAudited, gateway-host-agent-runtime-handshake#AuditedOnlyAboveTested
  Required scenarios: blocked-never-runs, above-enforced-max-refused, above-unenforced-max-runs, above-unenforced-max-audited, unaudited-above-tested-never-opens, wrapped-cli-answers-for-the-verified-file, wrapped-cli-above-tested-audited, direct-agent-version-band
- **HOSTRT-029**: No code path downloads an agent CLI, and a program the old managed store left under `<data>/agents/<agent>/` never resolves or launches.
  Required scenarios: nothing-downloads

### Provider configuration (P1-R1c)

- **HOSTRT-006**: A Claude configured for Bedrock or Vertex by the login shell or by its user settings is ready without a Nessa sign-in (`claude auth status --json`, asked of the resolved program under the launch environment, after a key Nessa keeps, the credentials file and the keychain), and its turns reach the CLI with that provider. The captured shell's provider selectors, provider files and network plumbing reach every agent's launch as its own descriptor names them (Codex's `OPENAI_BASE_URL` too, as in the person's terminal), the gateway's own value filling a name the capture lacks; credential values from the shell never do. A team chat run on this machine keeps only the network plumbing (proxy, CA): it runs on the team's provider, not the person's. Nessa loads no settings source (project, local and user only where native hooks are on) and forwards from the account's own `settings.json` its `env` (into the process; Nessa's launch variables win) and `modelOverrides`, `awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh` and `apiKeyHelper` (as session settings; Nessa's own win), with `disableAllHooks` unless native hooks are on.
  Required scenarios: bedrock-by-shell, bedrock-by-settings, vertex-by-settings
- **HOSTRT-007**: Provider selectors are in the restoration fingerprint by their effective value (settings `env` over the captured shell, as the CLI applies it); credentials, plumbing, the program path and anything from the catalog are not.
  Required scenarios: fingerprint-selectors-only
- **HOSTRT-008**: A non-default account carries none of the gateway's provider selectors; its folder's user settings decide its provider and readiness.
  Required scenarios: account-folder-decides-provider
- **HOSTRT-010**: Terminal sign-in runs the resolved program, quoted safely, and is not offered for a `third_party` provider. The desktop card offers it only for the person's default account when that account is the built-in `default` kind; `agentAccount.signInCommand` also answers folder accounts.
  Required scenarios: sign-in-quotes-path, no-sign-in-for-third-party
- **HOSTRT-013**: A Codex with a custom provider is ready. Codex's own `login status` is asked first and its yes stands; it reports only an OpenAI login (measured), so after its no a custom `model_providers` entry selected in the account's `config.toml` (a profile's choice first) counts when it names no `env_key` or its `env_key` is in the launch. On the default account that key is taken from the gateway's environment, unless it names a variable Nessa's launch already sets or another agent's; other accounts and team chats get none of it. A mock launch stands in for Codex and carries it too. A `login status` that does not answer stays unanswered; when there is no Codex program to ask, the provider answers alone. Assumptions: a built-in provider other than `openai` with no `[model_providers]` entry is left to `login status`; an OpenAI login reads ready even when a selected custom provider's key is missing; the launch reads `config.toml` when the agent is composed, readiness on every probe.
  Required scenarios: codex-custom-provider
- **HOSTRT-026**: The picker's model is never silently ignored. Nessa sends the canonical catalog id; the id the adapter reports must be in the measured accept set, which on the minimum CLI is the requested id alone: `modelOverrides` and the CLI's own provider mapping change only the id sent to the provider. Anything else is a fault. The measured table is a golden fixture.
  Required scenarios: model-override-accepted, unmapped-model-refused
- **HOSTRT-027**: A user settings `env` that names `ANTHROPIC_MODEL` is a readiness note with the remedy "use modelOverrides", never a launch fault; other keys in settings `env` do not refuse a launch. Nessa's picked model goes through the adapter's model option, and, while native hooks are off, Nessa's launch variables are never taken from settings `env`; an output budget there that is smaller than Nessa's is used. With native hooks on, the person chose to load their own settings, so their `env` applies as the CLI applies it (measured: it outranks the process environment). The note is shown with native hooks on too: the picked model still goes through the adapter's model option, which `ANTHROPIC_MODEL` does not override.
  Required scenarios: anthropic-model-note
- **HOSTRT-028**: Native hooks are on until someone turns them off: a gateway with no saved choice starts Claude and Codex with their own hooks, and Claude with its `user`, `project` and `local` settings sources. While native hooks are off, user `permissions.allow`, `additionalDirectories`, plugins and hooks cannot widen Nessa's approval preset: the `user` settings source is not loaded (measured: on the minimum CLI it lets a user allow rule run Write and Bash without a request in Ask, and an `ask` rule Nessa adds to cancel it also asks in Full), only its provider keys are forwarded, and the SDK drops any other session key a host passes. Turning native hooks on loads the person's own settings sources, rules included; that is the default, and the Native hooks page warns of it beside the switch that turns it off.
  Required scenarios: settings-cannot-widen-preset, hooks-on-at-first-start
- **HOSTRT-030**: Credential variables that an agent reads from the login shell, that its launch does not carry and that its settings `env` does not set, are reported by name on that agent's status as `provider_credentials_in_shell`; their values are never passed on or shown. Another agent's variables are never named. Notes read the default account's settings; a chat on another account folder may differ.
  Required scenarios: shell-only-credentials-note

### Wire and identity (P0)

- **HOSTRT-040**: `agents.list`, `agents.describe` and `agents.runtimeStatus` each carry the `snapshotId` they were read from and the `gatewayEpoch` of the process that answered; the epoch is random per process start, so a client orders answers by `(gatewayEpoch, snapshotId)` and `(gatewayEpoch, generation)` and drops what it held when the epoch changes.
  Model rules: gateway-catalog-snapshot#ClientFollowsRestart, gateway-agent-runtime-status#ClientCurrent
  Required scenarios: status-names-snapshot-and-epoch

## Observations and assumptions

- Team sandboxes and hosted team images keep image-pinned binaries: status `managed`, no pin, no Re-check.
- The residual window where a wrapped adapter's CLI file is replaced between Nessa's check and the adapter's own exec is accepted for alpha (HOSTRT-019 re-checks at session creation).
- Windows still refuses ACP agents; nothing here changes that.
- `AGENTSEL-010` is rewritten in P1-R1d (ID kept): an agent found on this computer at a supported version answers a turn; a missing one shows its install command; after installing, Re-check makes it ready without restarting the gateway. Its scenario `missing-then-recheck` waits on mock-agents MA-1 and MA-5.
- P1-R1d landed in two parts. Part 1 deleted the installer's entry points: `nessa install-agent`, its composition, the desktop download views and the pin script. Part 2 deleted the `nessa-agent-install` crate with the managed store, the pins and the journals. What an older build left in `<data>/agents/<agent>/` stays on disk and is never read; the folder itself now holds the team token helper and team agent homes (`agents/team`).
- `GET /onboarding/agents` (HOSTRT-009) keeps its readiness words, sign-in state included, which the runtime status does not carry; see the [agent readiness cache](../../../docs/state/services/gateway/agent-readiness-cache.md) for when the gateway asks again.
- A runtime that is present but not runnable (blocked, outdated, invalid, shadowed) refuses a turn as unavailable and its readiness is undetermined, never "not installed"; the runtime status names the reason and the update command.

## Verification

- HOSTRT-020 reading: `the_version_pattern_reads_the_version_a_cli_prints` in `crates/nessa-catalog/tests/catalog.rs` (each agent's pattern against the `--version` lines Claude 2.1.346, Codex 0.177.3 and OpenCode 1.19.6 print, and a version after a word, inside colour codes, below a notice; the old anchored Claude pattern fails it).
- HOSTRT-001, 004, 015, 016, 018, 020, 021, 024: `spec_hostrt_*` in `crates/nessa-gateway/tests/agents/runtime_resolution.rs` (the decision over probed candidates).
- HOSTRT-002, 003, 005, 012, 017, 021: `spec_hostrt_*` in `crates/nessa-gateway/tests/agents/local_host_runtimes.rs` (generations, Re-check, admission re-stat).
- HOSTRT-009: `spec_hostrt_009_*` in `crates/nessa-gateway/tests/agents/http.rs` and `readiness_cache.rs`; eval story `hostrt-onboarding-reads-cached-status`.
- HOSTRT-029: eval story `hostrt-nothing-downloads` in `verification/eval/turns/stories/` plants the old store's layout and programs at `<namespace>/agents` and restarts; `agents.runtimeStatus` resolves the same programs as before, none inside the store. A control run that put the store's `opencode/bin` on the gateway's PATH turned it red. The download half is RUNUPD-008 `runupd-install-methods-gone` (no install method or command is left).
- HOSTRT-012: `spec_hostrt_012_*` in `crates/nessa-gateway/tests/agents/runtime_probe.rs` (unsafe, temporary, shim, not a regular file).
- HOSTRT-041, 042: `spec_hostrt_041_*` and `spec_hostrt_042_*` in `crates/nessa-gateway/tests/agents/local_host_runtimes.rs` (a fallback past 24 login `PATH` folders with a cap of 4; a launcher that answers only by the found name is ready, shown and admitted by that name; a link moved to another file before spawn is refused and re-probed; a link moved while its version is asked drops that answer and asks again), `runtime_probe.rs` (a real launcher script behind a symlink answers `--version` by the link and not by its own file; link hops through open or temporary folders are refused), `crates/nessa-server/tests/composition/host_adapter.rs` (`spec_hostrt_042_file_changed_behind_its_path_after_spawn`: the process admitted on the old file is refused at session open, the one admitted on the new file is not) and the SDK contract `spec_hostrt_042_a_process_whose_file_was_replaced_opens_no_session`. Eval stories `hostrt-fallback-past-long-path` and `hostrt-launcher-answers-by-name`. Negative controls: capping the fallback paths again, or asking the resolved file, turned the first two red (unit and eval); skipping the re-read after the answer, or the per-process session check, turned their tests red. Model [start only the program that was checked](../../../docs/state/services/gateway/agent-runtimes/host-agent-runtime-launch.md) (`SpawnByName` off breaks `LaunchRunsPinnedFile`; `CheckLinkAtSpawn`/`CheckLinkAtSession` off break `LaunchVerified`/`CliIsVerified`; `CheckFileAfterAnswer` off breaks `VerifiedIsCurrent`).
- HOSTRT-003, 018, 019, 020, 022: `spec_hostrt_*` in `crates/nessa-server/tests/composition/host_adapter.rs` (wrapped adapters, catalog guard at spawn, session re-check, the check each direct launch carries).
- HOSTRT-020, 021 at the handshake: `spec_hostrt_*` in `crates/nessa-gateway/tests/agents/reported_version.rs` (verified and band checks), `crates/nessa-sdk/tests/infrastructure/acp/contracts/opencode.rs` (a changed version refused, no check never opens, above-tested audited first) and `crates/nessa-conversation/tests/conversation/audit.rs` (the audit record); model [check the version the started agent reports](../../../docs/state/services/gateway/agent-runtimes/host-agent-runtime-handshake.md); eval story `hostrt-direct-agent-version-band` runs mock OpenCode and Kiro through launchers whose planted version (mock-agents MA-1) moves between sessions, with the bands read from `catalog/runtimes.json`: OpenCode above its enforced max-tested, below its minimum, and at its tested version once an `override.json` blocks it is refused after `initialize` with no `session/new` or prompt sent, while the tested version runs a turn; Kiro above its unenforced max-tested runs a turn and leaves one `untested_version_launch` record naming it. A control run whose override blocked a different version turned it red at the blocked step. The eval world runs a configured command, not a program found on this computer, so the `agent_runtime_changed` half (initialize differs from the verified `--version`) is checked by the SDK contract and server composition tests, and the person sees the generic `agent_operation_failed` for each refusal, as for every admission refusal on that path.
- HOSTRT-006, 007, 008: `spec_hostrt_006_*` in `crates/nessa-gateway/tests/agents/claude_auth_status.rs` (readiness answers measured on 2.1.257) and `crates/nessa-server/tests/conversation/configuration.rs` (captured selectors and the account's settings reach the launch); `spec_hostrt_007_*` in `launch_configuration.rs` (selectors hashed, plumbing not); `spec_launch_on_an_account_hands_no_login_or_provider_variable_*` in `crates/nessa-gateway/src/agents/application/accounts/launch.rs` and `spec_hostrt_008_*` (an account reads its own folder's settings); eval story `hostrt-bedrock-by-settings` (Bedrock chosen in the account settings, AWS_PROFILE from the login shell: the launch carries both, the session loads no settings source and gets `modelOverrides` and `awsAuthRefresh` but not the person's allow rules).
- HOSTRT-013: `spec_hostrt_013_*` in `crates/nessa-gateway/tests/agents/codex_provider.rs` and `codex.rs` (the selected provider read from `config.toml`, a profile first, reserved key names refused, Codex asked first and the provider answering its no) and `crates/nessa-server/tests/conversation/configuration.rs` (the key reaches the default account's launch only); eval story `hostrt-codex-custom-provider` (no OpenAI sign-in, the custom provider's key in the gateway's environment: Codex reads ready, a turn runs, the launch carries the key name and the mock runs on that provider, runtime status names no key value). Codex 0.175.0 answered `login status` "Not logged in" (exit 1) for a custom provider with its key set, and reported the OpenAI login for one marked `requires_openai_auth`.
- HOSTRT-010: `spec_hostrt_010_*` in `crates/nessa-gateway/src/agents/application/accounts/tests.rs` (an admin signs the shared default in with the resolved program; a third-party account is refused before the program is read, an agent that cannot say is refused as unavailable, a folder account signs in at the folder the gateway keeps whatever the agent answers), `crates/nessa-gateway/tests/agents/claude_auth_status.rs` (Claude's own `authMethod` names Bedrock and Vertex as `third_party`, measured on 2.1.257) and `codex_provider.rs` (a selected custom provider; an unreadable `config.toml` is not taken for the agent's own login), `src-tauri/tests/provider_authentication/sign_in.rs` (sign-in-quotes-path: the program the gateway resolved is run whatever its file name, such as a versioned install, with only the agent's own sign-in words, a path with spaces, quotes and `;` stays one shell word, `\` and `!` are refused so the line means the same in any login shell) and `src/provider-authentication/adapters/gateway-sign-in.test.ts` (the card asks the gateway for the person's default account and offers nothing for a folder default, a refusal, no gateway or no terminal); eval story `hostrt-terminal-sign-in` (no-sign-in-for-third-party: the default and a folder Codex account get the program runtime status resolved, or `agent_not_installed` where the runner has none, then a custom provider in the default account's `config.toml` refuses it with `agent_signs_in_with_its_provider` while the folder account still signs in). A control run with no provider selected turned it red at the refusal. The eval world runs a configured command, so Claude's `auth status` answer is not eval-reachable (as for HOSTRT-006). The desktop cannot see a chat's account, so the card signs in the person's default account for the agent; a folder default or a third-party provider gets no Terminal sign-in.
- HOSTRT-026: `spec_hostrt_026_*` in `crates/nessa-sdk/tests/infrastructure/acp/vendors/claude/sessions/configuration.rs` reads the measured table `fixtures/model-accept-table.json`.
- HOSTRT-027, 028: `spec_hostrt_027_*` and `spec_hostrt_028_*` in `crates/nessa-sdk/tests/infrastructure/acp/sessions/launch_capabilities.rs` (no settings source, only provider keys, Nessa's launch variables and session settings win). The measurements are in the pull request. The first-start choice: `a_first_start_lets_every_harness_that_may_run_its_own_hooks` and `turning_a_harness_off_after_a_first_start_is_kept_across_a_restart` in `crates/nessa-gateway/src/agents/infrastructure/native_hooks.rs`; eval story `hostrt-native-hooks-on-at-first-start` (a fresh gateway opens Claude with all three sources and no `disableAllHooks`; once turned off, the next chat loads none and asks for `disableAllHooks`). `hostrt-bedrock-by-settings` turns hooks off first, so it still checks the off path.
- HOSTRT-027, 030 notes: `spec_hostrt_027_*` and `spec_hostrt_030_*` in `crates/nessa-gateway/tests/agents/runtime_notes.rs` (the model note, shell-only credential names, names never values) and `crates/nessa-gateway/tests/agents/local_host_runtimes.rs` (a status carries the notes of the capture it was resolved from; Check again reads the settings file again); the desktop row and dialog in `src/desktop/settings/ui/agent-runtimes-tab.test.tsx`; eval stories `hostrt-anthropic-model-note` (the note is listed and the launch still starts) and `hostrt-shell-only-credentials-note` (the variable is named, its value is neither in the status nor in the launch).
- Eval stories `hostrt-missing-then-recheck`, `hostrt-shadowed-then-pin`, `hostrt-file-swapped-before-start` and `hostrt-override-blocks-version` wait on the scripted agent's version and install answers (mock-agents MA-1, MA-5).
