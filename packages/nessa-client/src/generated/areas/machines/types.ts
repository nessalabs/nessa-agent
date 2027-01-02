/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import type {
  ApprovalMode,
  ApprovalModeChoice,
  BudgetPeriod,
  FollowId,
  NativeHooksChoice,
  ProductGrant,
} from "../shared/types.js"
/** A harness whose own hooks the caller can allow. OpenCode is not in this set and stays suppressed. */
export const NativeHooksAgent = { Claude: "claude", Codex: "codex" } as const
export type NativeHooksAgent = (typeof NativeHooksAgent)[keyof typeof NativeHooksAgent]
/** One catalog model this configured agent can open. */
export interface AgentModelOption {
  /** Exact catalog model identifier. */
  modelId: string
  /** Catalog display name. */
  displayName: string
  /** Published context-window ceiling. */
  maxContextWindowTokens: number
  /** Catalog reasoning capability. */
  reasoning: boolean
  /** Catalog image-input capability. */
  imageInput: boolean
  /** Presets verified for this model. */
  approvalModes: ApprovalModeChoice[]
  /** Reasoning effort levels the model catalogue verified, lowest first; empty when it has none. A session may offer fewer, as its agent advertises. */
  effortLevels: string[]
  /** The effort levels a new conversation can start at, lowest first: those of effortLevels that an agent offers when it opens. */
  startLevels: string[]
  /** Whether the model offers a fast mode. */
  fastMode: boolean
  /** Present when the agent no longer puts this model forward. It still runs, so a conversation or a setting that names it keeps it; a picker leaves it out of the choices. */
  unlisted?: true
}
/** One agent configured on this gateway. */
export interface AgentOption {
  /** Agent identity. */
  agent: string
  /** Default catalog model identifier. */
  defaultModel: string
  /** Models runnable by this agent. */
  models: AgentModelOption[]
  /** The program this agent's processes start from on this run of the gateway. */
  launchSource: AgentStartedSource
}
/** The program an agent starts from: default is the agent's own program, however Nessa finds it; mock is its descriptor's mock command, found on the agent's search path, run with no account and no credential. */
export const AgentLaunchSource = { Default: "default", Mock: "mock" } as const
export type AgentLaunchSource = (typeof AgentLaunchSource)[keyof typeof AgentLaunchSource]
/** The source an agent's processes start from on this run of the gateway, read once at start. mockMissing: the mock was chosen but its command was not on the agent's search path at start, so the agent is refused rather than started on its own program. */
export const AgentStartedSource = {
  Default: "default",
  Mock: "mock",
  MockMissing: "mockMissing",
} as const
export type AgentStartedSource =
  (typeof AgentStartedSource)[keyof typeof AgentStartedSource]
/** One agent's stored launch source. */
export interface AgentLaunchSourceChoice {
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** The program the next start of the gateway builds this agent from. */
  source: AgentLaunchSource
}
/** Store which program an agent starts from. The gateway reads it once when it starts, so the change applies after the gateway restarts; agents.list shows the source the running gateway started with beside the choice stored now. Refused invalid_request for mock on an agent that has no mock, and request_reused for a requestId already used for another choice or whose first attempt's choice has since moved. Each change is recorded with its caller before the stored choice moves and again after; agent_runtime_audit_failed means a record was not written: when the first one was not, nothing changed, and when the second was not, the change stands and agents.list shows it. */
export interface AgentsSetLaunchSourceParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** The program to store for this agent. */
  source: AgentLaunchSource
}
/** Whether the stored choice changed. */
export interface AgentsSetLaunchSourceResult {
  /** False when the agent already had that source stored. */
  applied: boolean
}
/** Restart the gateway so each configured agent starts from its stored launch source, when one started from another. The gateway answers first and then drains and starts itself again as one process, so running turns end the way a restart ends them. A retry of the same request id before the restart begins answers restarting true; a retry after it finds nothing owed and answers restarting false. Refused busy while a restart is already held or the gateway is stopping, gateway_cannot_restart where the gateway cannot start itself again, and agent_runtime_audit_failed when the restart could not be recorded with its caller and the agents it changes, in which case nothing restarts. */
export interface AgentsApplyLaunchSourcesParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Whether the gateway is starting again. */
export interface AgentsApplyLaunchSourcesResult {
  /** True when a configured agent's started source differs from its stored one and the restart was scheduled; false when nothing was owed. */
  restarting: boolean
}
/** Allow or stop allowing one harness to run its own hooks. The next launch of that harness omits Nessa's suppression request when enabled is true. OpenCode is not a value of agent. */
export interface AgentsSetNativeHooksParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Claude or Codex. */
  agent: NativeHooksAgent
  /** True omits the suppression request the next time that harness's agent starts. False restores it. */
  enabled: boolean
}
/** The choice now in effect for the named harness. When enabled is true, hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. Applies the next time each session's agent starts. */
export interface AgentsSetNativeHooksResult {
  /** Original action identifier. */
  requestId: string
  /** The harness this command changed. */
  agent: NativeHooksAgent
  /** The choice now in effect. */
  enabled: boolean
}
/** Configured agents and their model-specific choices. */
export interface AgentsListResult {
  /** Configured agents. */
  items: AgentOption[]
  /** The agent a session runs on when nothing names one: the gateway's agents.selected, or its one configured agent. Always one of agents. A surface starts a new session in no project on this agent's defaultModel. */
  defaultAgent: string
  /** The stored choice the next process start of Claude and Codex reads, whether or not that agent is in this catalog. This is the catalog's only copy of it: agent rows do not repeat it. OpenCode has no entry and stays suppressed. agents.follow reads the catalog again each time this choice changes. */
  nativeHooks: AgentsNativeHooks
  /** The launch source stored now for every agent, read again each time it changes. The next start of the gateway reads it; each agent row's launchSource is what this run started with. */
  launchSources: AgentLaunchSourceChoice[]
  /** Every agent's runtime status as agents.listRuntimes answers it now. agents.follow reads the catalog again each time a status is published, so a window waiting on a Re-check or pin generation gets it here. */
  runtimes: AgentRuntimeStatus[]
  /** The catalog snapshot current when this answer was built: its models, prices and agent runtime rules, from the compiled catalog and the gateway's override.json. */
  catalog: AgentCatalogStatus
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Random identity of one gateway process start. A new value means the gateway restarted: snapshot ids and generations start again. */
export type GatewayEpoch = string
/** The catalog snapshot an answer was built from. It grows with every publish within one gatewayEpoch. */
export type CatalogSnapshotId = number
/** Where this gateway's catalog snapshot came from. */
export interface AgentCatalogStatus {
  /** Published revision of the catalog the snapshot is based on. Used for anti-rollback only; staleness is judged by snapshotId. */
  revision: number
  /** baseline when the catalog compiled into this build is in use; remote when a signed catalog this gateway fetched is. */
  source: "baseline" | "remote"
  /** Whether the gateway's override.json is absent, applied, or refused as invalid (in which case the snapshot is what it was before it). */
  overrideState: "none" | "applied" | "invalid"
  /** Why the override was refused; present only when overrideState is invalid. */
  overrideProblem?: string
}
/** What the gateway knows about one agent's program on its computer: resolving while it looks; ready when the program is found at a version the snapshot allows; missing when no candidate exists; unresolved when the search could not finish; outdated below the minimum version; blocked at a blocked version; shadowed when a later candidate is newer and allowed; invalid when the chosen candidate cannot be run safely; managed when the program comes with a team sandbox or hosted image. */
export const AgentRuntimeState = {
  Resolving: "resolving",
  Ready: "ready",
  Missing: "missing",
  Unresolved: "unresolved",
  Outdated: "outdated",
  Blocked: "blocked",
  Shadowed: "shadowed",
  Invalid: "invalid",
  Managed: "managed",
} as const
export type AgentRuntimeState = (typeof AgentRuntimeState)[keyof typeof AgentRuntimeState]
/** Why a candidate program cannot be run. */
export const AgentRuntimeInvalidReason = {
  PinnedMissing: "pinned_missing",
  NotRegularFile: "not_regular_file",
  NotExecutable: "not_executable",
  UnsafeFolder: "unsafe_folder",
  TemporaryFolder: "temporary_folder",
  UnsupportedShim: "unsupported_shim",
  VersionUnreadable: "version_unreadable",
} as const
export type AgentRuntimeInvalidReason =
  (typeof AgentRuntimeInvalidReason)[keyof typeof AgentRuntimeInvalidReason]
/** Where updating one agent's program stands: possible when it can be updated; running from the start of an update, its wait for its turn included, until the program was looked for again and the outcome was recorded. */
export const AgentRuntimeUpdate = { Possible: "possible", Running: "running" } as const
export type AgentRuntimeUpdate =
  (typeof AgentRuntimeUpdate)[keyof typeof AgentRuntimeUpdate]
/** Why the last update of one agent's program did not end well: failed when the updater did not run, was stopped with the gateway or reported a failure; timed_out when it took too long and was stopped; not_enough when it ended well and the program found afterwards is still not ready; not_recorded when the update's record could not be written. */
export const AgentRuntimeUpdateTrouble = {
  Failed: "failed",
  TimedOut: "timed_out",
  NotEnough: "not_enough",
  NotRecorded: "not_recorded",
} as const
export type AgentRuntimeUpdateTrouble =
  (typeof AgentRuntimeUpdateTrouble)[keyof typeof AgentRuntimeUpdateTrouble]
/** One note on an agent's runtime status. */
export interface AgentRuntimeNote {
  /** What the note is about. */
  kind: AgentRuntimeNoteKind
  /** The variable names the note is about, never their values. */
  names: string[]
}
/** anthropic_model_in_settings: the account's settings env names ANTHROPIC_MODEL, which Nessa does not use because each chat picks its model; the remedy is modelOverrides (HOSTRT-027). provider_credentials_in_shell: credential variables this agent reads are set only in the login shell, its launch does not carry them, and their values are never passed to the agent; the note names them (HOSTRT-030). */
export const AgentRuntimeNoteKind = {
  AnthropicModelInSettings: "anthropic_model_in_settings",
  ProviderCredentialsInShell: "provider_credentials_in_shell",
} as const
export type AgentRuntimeNoteKind =
  (typeof AgentRuntimeNoteKind)[keyof typeof AgentRuntimeNoteKind]
/** One agent's program on this gateway's computer, as HostRuntimes published it. */
export interface AgentRuntimeStatus {
  /** The agent's wire name. */
  agent: string
  /** Where finding this agent's program stands. */
  state: AgentRuntimeState
  /** Ready from the gateway's own environment while the login-shell capture is still running. Shown only; a provisional status never admits a launch. */
  provisional: boolean
  /** The program comes from a path an admin set with agents.setExecutablePath. */
  pinned: boolean
  /** Absolute path of the chosen program. */
  path?: string
  /** Version the chosen program reported. */
  version?: string
  /** Minimum version the current snapshot requires. */
  required?: string
  /** A later candidate that is newer and allowed; present only when shadowed. */
  newerPath?: string
  /** Present only when invalid. */
  invalidReason?: AgentRuntimeInvalidReason
  /** The catalog's install command for this platform, to show and copy. Nessa never runs it. */
  installCommand?: string
  /** The command that updates the program in a terminal, to show and copy. Absent when no update leads to a version Nessa supports. */
  updateCommand?: string
  /** Whether agents.updateRuntimes can update this program or is updating it. Absent when this gateway cannot update it. */
  update?: AgentRuntimeUpdate
  /** Why the last update did not end well, whether or not the program can be updated now. Stays until the program is looked for again or updated. */
  updateTrouble?: AgentRuntimeUpdateTrouble
  /** Things in the person's own setup that the agent's launch does not use, each shown as one line. A note never stops a launch. */
  notes?: AgentRuntimeNote[]
  /** Grows with every input that can change this agent's status (capture, snapshot, pin, Re-check, update, re-probe) within one gatewayEpoch. A status with an older generation never replaces a newer one. */
  generation: number
}
/** Every agent's runtime status, read from what HostRuntimes published. Starts no process. */
export interface AgentsListRuntimesResult {
  /** One entry per agent this build knows. */
  items: AgentRuntimeStatus[]
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Capture the login shell again and look for each agent's program again. A command, rate limited per gateway: at most x-recheckBudget.perWindow Re-checks are accepted in any x-recheckBudget.windowMs. Only an accepted Re-check counts, and it counts even if HostRuntimes then refuses it; a refusal before acceptance (agent_runtime_managed, request_reused, rate_limited, or busy for a duplicate still running) and a replay of an answered requestId do not. Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsCheckRuntimesParams {
  /** Only this agent; every agent when absent. */
  agent?: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The generation a command started for one agent. */
export interface AgentRuntimeGeneration {
  /** The agent's wire name. */
  agent: string
  /** Wait for a status at or after this generation. */
  generation: number
}
/** The generations the Re-check started. */
export interface AgentsCheckRuntimesResult {
  /** One entry per agent the Re-check covers. */
  generations: AgentRuntimeGeneration[]
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Bring each agent's program up to date by running the program's own updater on the gateway's computer. The answer comes as soon as the updates are recorded and started; each agent's status then says how its update goes (update, updateTrouble). Updaters run one at a time. An agent already being updated is joined, not updated twice. An agent that has nothing to update to, or that this gateway cannot update, is left out of the answer. Chats that are running keep the program they started with. Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsUpdateRuntimesParams {
  /** Only this agent; every agent that can be updated when absent. */
  agent?: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The generations at which the updates started. */
export interface AgentsUpdateRuntimesResult {
  /** One entry per agent being updated; empty when none can be. */
  generations: AgentRuntimeGeneration[]
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Pin the program an agent starts from, or clear the pin. The path is validated on the gateway's own computer before anything is stored; a pin applies to the next start. A standard-acp agent runs only the program its catalog entry names, so pinning one is invalid_request (clearing is allowed). Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsSetExecutablePathParams {
  /** The agent's wire name. */
  agent: string
  /** Absolute path of the program, no control characters; null clears the pin. */
  path: string | null
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The agent's status after the pin was stored. */
export interface AgentsSetExecutablePathResult {
  /** The agent's runtime status after the pin was stored or cleared. */
  status: AgentRuntimeStatus
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** Enable or disable a standard-acp agent on this gateway. Enabling names the launch the admin approved (the ifLaunchDigest agents.listDetails showed) and records it with the catalog's default model and limits; the agent runs only while that launch is unchanged. Disabling also withdraws the enablement of an agent the catalog no longer lists. Refusals carry an AgentRuntimeCommandErrorCode. */
export interface AgentsSetEnabledParams {
  /** The agent's wire name. */
  agent: string
  /** true to enable the launch named by ifLaunchDigest; false to stop running the agent. */
  enabled: boolean
  /** Required when enabled is true (without it the request is invalid_request): the launch digest the admin approved, as agents.listDetails gave it. The gateway refuses with launch_changed when the catalog's launch is no longer this one. Ignored when enabled is false. */
  ifLaunchDigest?: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The agent's enablement after the command. */
export interface AgentsSetEnabledResult {
  /** The agent's wire name. */
  agent: string
  /** Whether the agent runs on this gateway now. */
  enabled: boolean
  /** The catalog snapshot this enablement was applied in (on a retry, the one the first attempt applied it in). agents.follow tells every window of it. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this enablement was applied in (on a retry after a restart, the earlier process, so the answer names the snapshot of that process; read agents.listDetails for this process's state). A client orders answers by (gatewayEpoch, snapshotId). */
  gatewayEpoch: GatewayEpoch
}
/** Why the gateway refused a method of the agents group. For agents.setEnabled (keyed by principal and requestId), request_reused is another agent, choice or launch, or an earlier attempt with that requestId that never finished because the gateway stopped (read agents.listDetails, then send a new requestId); a refused attempt may be sent again with the same requestId; launch_changed: the catalog's launch for the agent is no longer the one ifLaunchDigest names, and nothing was stored (enabled true without an ifLaunchDigest is invalid_request), so read agents.listDetails and ask the admin again; agent_runtime_storage_failed and agent_runtime_audit_failed mean the change may still be in effect, so read agents.listDetails again; not_a_catalog_agent: the agent is not a standard-acp agent the catalog lists now (and, for disabling, has no enablement stored), and nothing was stored. request_reused: nothing was done because the requestId was used before for another command. For agents.checkRuntimes, that is the same principal's requestId among the gateway's last x-recheckBudget.remembered Re-checks, asked for another agent; for agents.updateRuntimes, the same among its own last x-recheckBudget.remembered updates. For agents.setExecutablePath (keyed by agent, principal and requestId), it is another path, a launch-source choice, or an unfinished first attempt whose pin has since been changed by another command. A retry of the same command with the same requestId is answered as the first one was. agent_executable_invalid: the path is not a program this gateway would start, and nothing was stored (details: AgentExecutableInvalidDetails). rate_limited: the Re-check budget is spent, and nothing was started (details: AgentRuntimeRateLimitedDetails). agent_runtime_managed: the agent's program belongs to the image this gateway runs in, so it is neither pinned, updated nor looked for again. agent_runtime_storage_failed: the pin could not be made durable; it may still be in effect, so read the status again. agent_runtime_audit_failed: the pin's record could not be written; the pin may still be in effect, so read the status again; for agents.updateRuntimes no update was started. not_supported: this gateway runs no agents, so it has none to list, pin or change. busy: the gateway could not do it right now, and the same request may be sent again; the refusal's `applied` says whether something may have changed. For agents.setNativeHooks and agents.setLaunchSource, agent_runtime_storage_failed and agent_runtime_audit_failed mean the choice may still be in effect, so read agents.list again, and request_reused is another choice sent with a requestId that was used before. For agents.applyLaunchSources, agent_runtime_audit_failed means the restart could not be recorded, so it does not happen, and gateway_cannot_restart means this gateway cannot start itself again, so a stored choice takes effect the next time somebody starts it. */
export const AgentRuntimeCommandErrorCode = {
  RequestReused: "request_reused",
  AgentExecutableInvalid: "agent_executable_invalid",
  RateLimited: "rate_limited",
  AgentRuntimeManaged: "agent_runtime_managed",
  AgentRuntimeStorageFailed: "agent_runtime_storage_failed",
  AgentRuntimeAuditFailed: "agent_runtime_audit_failed",
  NotSupported: "not_supported",
  Busy: "busy",
  NotACatalogAgent: "not_a_catalog_agent",
  LaunchChanged: "launch_changed",
  GatewayCannotRestart: "gateway_cannot_restart",
} as const
export type AgentRuntimeCommandErrorCode =
  (typeof AgentRuntimeCommandErrorCode)[keyof typeof AgentRuntimeCommandErrorCode]
/** Attached to a refusal coded agent_executable_invalid. */
export interface AgentExecutableInvalidDetails {
  /** Why the path is not a program this gateway would start. */
  reason: AgentRuntimeInvalidReason
}
/** Attached to a refusal coded rate_limited. */
export interface AgentRuntimeRateLimitedDetails {
  /** Milliseconds, rounded up, until a Re-check can start again; at most x-recheckBudget.windowMs. */
  retryAfterMs: number
}
/** The choice in effect for the next process start of each harness. Off keeps Nessa's request to leave that harness's hooks off. On means hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. For Claude, on also applies the repo's .claude settings, including its allow rules and startup hooks, so turn it on only for projects you trust. Applies the next time each session's agent starts. */
export interface AgentsNativeHooks {
  /** Claude's stored choice. */
  claude: NativeHooksChoice
  /** Codex's stored choice. */
  codex: NativeHooksChoice
}
/** Every agent this gateway's build knows, in listing order, whether or not it is configured here. Clients read agent facts only from this answer. */
export interface AgentsListDetailsResult {
  /** Every agent, in listing order. */
  items: AgentDescription[]
  /** The catalog snapshot this answer was built from. */
  snapshotId: CatalogSnapshotId
  /** The gateway process this answer came from. A client orders answers by (gatewayEpoch, snapshotId) and by (gatewayEpoch, generation), and drops everything it held when the epoch changes. */
  gatewayEpoch: GatewayEpoch
}
/** How this gateway starts a standard-acp agent, as the catalog lists it now. */
export interface AgentLaunch {
  /** The program's name, looked for on this host the way the catalog's runtime rules say. */
  program: string
  /** The arguments the program is started with. */
  arguments: string[]
  /** The digest of the program, its arguments and the runtime rules that find it. agents.setEnabled names it to enable this launch. */
  launchDigest: string
}
/** One agent's facts, as its descriptor states them. */
export interface AgentDescription {
  /** The name the agent is known by on the wire and in stored records. */
  name: string
  /** compiled when the agent's driver is part of this build; standard-acp when the catalog lists it as a plain ACP agent. */
  kind: "compiled" | "standard-acp"
  /** The name a person reads. */
  displayName: string
  /** Whether being signed in somewhere is a precondition for running it. */
  needsSignIn: boolean
  /** The kinds of account it can run under, the first being the default. */
  accountKinds: AgentAccountKind[]
  /** Native when the agent keeps its own sign-in; kept when Nessa keeps a key for it. */
  credential: "native" | "kept"
  /** Whether a person may let it run its own hooks. */
  nativeHooks: boolean
  /** Whether a mock agent exists for it. */
  hasMock: boolean
  /** Whether, when Nessa keeps no key for it, it runs on the login its terminal sign-in command makes. */
  ownSignIn: boolean
  /** The command a person types in a terminal to sign the agent in. */
  terminalSignIn: string
  /** Whether its turns can fail on a usage limit it reports. */
  usageLimits: boolean
  /** Whether first-run setup offers it. */
  offeredAtSetup: boolean
  /** The model catalog provider whose models it runs. */
  catalogProvider: string
  /** The name people know the maker of its models by, which a model picker groups its models under. */
  modelMaker: string
  /** Whether team profiles may run it: a compiled agent that reaches its provider through sandbox egress, the same rule agentProfiles.save refuses by. A standard-acp agent never does. */
  runsTeamProfiles: boolean
  /** The id of the logo a client draws for it, a key of the client's own table of published marks. */
  mark: string
  /** The 3D figure first-run setup stands it on. Absent when it has none. */
  figure?: string
  /** The id of the light its sign-in card glows with. */
  signInArt: string
  /** What a person is told beside the key field when it signs in with a key Nessa keeps. Absent when there is nothing more to say. */
  keyHint?: string
  /** The names its program reports itself by inside a terminal. */
  terminalApps: string[]
  /** The entry of the adapter the desktop bundle ships for it, relative to the bundle's harness root. Absent when none is bundled. */
  bundledEntry?: string
  /** The catalog model its bundled adapter runs until someone configures another. Absent when none is bundled. */
  bundledModel?: string
  /** The variable naming the folder a folder account keeps its sign-in in. Absent when it has no folder account. */
  folderVariable?: string
  /** The catalog model a new chat's composer starts on when this agent is the first one offered. Absent when the composer starts on the catalog's first model. */
  composerDefaultModel?: string
  /** Whether this gateway runs it. Always true for a compiled agent. For a standard-acp agent, true only while an admin's agents.setEnabled covers the launch the catalog lists now; a change to the program, its arguments or how it is found makes it false until it is enabled again. */
  enabled: boolean
  /** For a standard-acp agent, the launch an admin approves by enabling it. Absent for a compiled agent. */
  launch?: AgentLaunch
}
/** Default is the sign-in the agent finds on its own; folder is a sign-in kept in a folder of its own; apiKey is a key Nessa keeps. */
export const AgentAccountKind = {
  Default: "default",
  Folder: "folder",
  ApiKey: "apiKey",
} as const
export type AgentAccountKind = (typeof AgentAccountKind)[keyof typeof AgentAccountKind]
/** An agent account's id: default, or acct_ and ten lowercase base32 characters. Ids are never reused. */
export type AgentAccountId = string
/** Active accounts can be opened on; a removing account is being removed and only its removal's logout runs on it. */
export const AgentAccountState = { Active: "active", Removing: "removing" } as const
export type AgentAccountState = (typeof AgentAccountState)[keyof typeof AgentAccountState]
/** The registry's cached answer from the agent's own status check for this account, checked again when the account's credential stamp moves. unknown until the first check answers. */
export const AgentAccountSignIn = {
  SignedIn: "signedIn",
  SignedOut: "signedOut",
  Unknown: "unknown",
} as const
export type AgentAccountSignIn =
  (typeof AgentAccountSignIn)[keyof typeof AgentAccountSignIn]
/** One agent account on this gateway. default is the sign-in the agent finds on its own and is shared; every other account belongs to the person who added it, and only that person's own chats run on it. */
export interface AgentAccount {
  /** The account's id. */
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** What the person calls the account, unique per agent and person; trimmed, no control characters. */
  label: string
  /** What the account is. */
  kind: AgentAccountKind
  /** Whether it takes new chats or is being removed. */
  state: AgentAccountState
  /** Whether the agent says this account is signed in. */
  signIn: AgentAccountSignIn
  /** When the account's login expires, in Unix milliseconds, when the agent's status check says. */
  loginExpiresAtMs?: number
  /** Whether it is the calling person's default for its agent. */
  isDefault: boolean
  /** Moves on every committed change of the account. */
  revision: number
  /** Whether an apiKey account has its key, as its last answered agentAccounts.setKey left it. Always false for other kinds. */
  keySet: boolean
}
/** Why an agent account was refused. */
export const AgentAccountErrorCode = {
  Unavailable: "unavailable",
  AccountNotFound: "account_not_found",
  AccountNotActive: "account_not_active",
  AccountLimitReached: "account_limit_reached",
  LabelTaken: "label_taken",
  AgentNotInstalled: "agent_not_installed",
  AgentUnavailable: "agent_unavailable",
  AgentSignsInWithItsProvider: "agent_signs_in_with_its_provider",
} as const
export type AgentAccountErrorCode =
  (typeof AgentAccountErrorCode)[keyof typeof AgentAccountErrorCode]
/** Whether a key is saved for an agent's threads on machines of their own. The key is never returned. */
export interface AwayKey {
  /** The agent the key is for. */
  agent: string
  /** Whether a key is saved. */
  saved: boolean
}
/** Every agent that can run on a key on a machine made for its thread, and whether one is saved (awayKeys.list, awayKeys.set, awayKeys.delete). */
export interface AwayKeys {
  /** One entry for each agent that takes a key. */
  items: AwayKey[]
  /** Every agent that takes a key is included. */
  complete: true
}
/** Keep a key in this gateway's vault for an agent's threads on machines of their own, in place of the one before (awayKeys.set). */
export interface AwayKeySetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent the key is for. */
  agent: string
  /** The provider's API key: printable ASCII with no spaces. */
  key: string
}
/** Delete the key of an agent's threads on machines of their own (awayKeys.delete). A message that runs already goes on with it. */
export interface AwayKeyDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent whose key goes. */
  agent: string
}
/** Let this gateway start an agent on a key until the gateway stops (awayKeys.lend). It is kept in memory only. Only a gateway on a machine that was made for a thread takes one (not_supported elsewhere): the Nessa that made the machine calls this before each message. */
export interface AwayKeyLendParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent the key is for. */
  agent: string
  /** The provider's API key: printable ASCII with no spaces. */
  key: string
}
/** What a chat is set to, sent along when it moves to another gateway. Its title stays with the gateway it began on. */
export interface SessionCard {
  /** The agent it runs on. */
  agent: string
  /** The model it uses. */
  model: string
  /** What its agent may do without asking. */
  approvalMode: ApprovalMode
}
/** How this gateway's copy of a chat stands. none: it has no whole copy. held: it has one, which takes no messages. open: the chat runs here. */
export const SessionCopyStands = { None: "none", Held: "held", Open: "open" } as const
export type SessionCopyStands = (typeof SessionCopyStands)[keyof typeof SessionCopyStands]
/** This gateway's copy of a chat that began on another one (sessionCopies.get), and which agents could go on with it here. */
export interface SessionCopy {
  /** How the copy stands. */
  stands: SessionCopyStands
  /** The move that brought it to this standing, or null when there is no copy. */
  trip: number | null
  /** The agents set up on this gateway. */
  agents: string[] | null
}
/** Ask how this gateway's copy of a chat stands (sessionCopies.get). */
export interface SessionCopiesGetParams {
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
}
/** Take a chat's history from the folder it was carried to, and hold the copy (sessionCopies.add). The Nessa that the chat began on carries the history to this machine first, then calls this. The copy takes no messages until sessionCopies.open. A history that does not begin with what is here is refused copy_unfit. */
export interface SessionCopiesAddParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
  /** The project here that the chat's files belong to. */
  projectId: string
  /** What the chat is set to. */
  card: SessionCard
}
/** Let the chat run here (sessionCopies.open). Called once its own gateway has saved that it no longer runs there. */
export interface SessionCopiesOpenParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
}
/** Stop the chat here, so that it can go home (sessionCopies.close). Refused copy_at_work while its agent works. From then on it takes no messages here. */
export interface SessionCopiesCloseParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
}
/** Delete the copy, its history and what was carried here for it (sessionCopies.delete). Called when the chat was deleted where it began, also when the copy never arrived whole. Nothing here for the chat is success. */
export interface SessionCopiesDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
}
/** Write the history of a closed copy into the folder it is carried home from (sessionCopies.pack). */
export interface SessionCopiesPackParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Which move this belongs to. Each time the chat sets out or turns back it gets the next number, so a late call of an earlier move is refused. */
  trip: number
}
/** The history is ready to be carried, and this is what the chat is set to now (sessionCopies.pack). */
export interface SessionCopiesPackResult {
  /** What the chat is set to. */
  card: SessionCard
}
/** Why a step of a chat's move was refused. copy_at_work: its agent works here. copy_not_now: it doesn't fit how the copy stands, for example a call of an earlier move. copy_unfit: the history can't be read, or does not begin with what is here. unavailable: something here could not be read or written. audit_unavailable: it could not be recorded. */
export const SessionCopyErrorCode = {
  CopyAtWork: "copy_at_work",
  CopyNotNow: "copy_not_now",
  CopyUnfit: "copy_unfit",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type SessionCopyErrorCode =
  (typeof SessionCopyErrorCode)[keyof typeof SessionCopyErrorCode]
/** Where a chat runs. here: on this gateway. going: it is on its way to a box, and takes no messages. there: on the box. returning: it is on its way back, and takes no messages. */
export const SessionWork = {
  Here: "here",
  Going: "going",
  There: "there",
  Returning: "returning",
} as const
export type SessionWork = (typeof SessionWork)[keyof typeof SessionWork]
/** What a chat wants of a folder. ask: that the person links it. list: what is in it. read: a file's text. write: a new file, or new text for one it read. edit: one passage of a file it read. */
export const FolderCallAction = {
  Ask: "ask",
  List: "list",
  Read: "read",
  Write: "write",
  Edit: "edit",
} as const
export type FolderCallAction = (typeof FolderCallAction)[keyof typeof FolderCallAction]
/** One thing a chat that runs on this machine wants from a folder on the computer it came from. That computer decides whether it may. */
export interface FolderCall {
  /** The call, for folderCalls.answer. */
  callId: string
  /** The chat that asks. */
  sessionId: string
  /** What it wants. */
  action: FolderCallAction
  /** The file or folder on that computer. */
  path: string
  /** What the chat needs the folder for. Only with ask. */
  why?: string
  /** The last name of the part listed before. Only with list. */
  after?: string
  /** The byte to read from. Only with read. */
  offset?: number
  /** What the chat read, so that a file changed since then is left alone. With edit, and with write onto a file that is there. */
  version?: string
  /** The file's new text. Only with write. */
  content?: string
  /** The passage to replace. Only with edit. */
  oldText?: string
  /** What takes its place. Only with edit. */
  newText?: string
}
/** Fetch the next thing that chats on this machine want from folders on the caller's computer (folderCalls.take). It waits for one as long as waitSeconds says. Each call is handed over once: when the answer is lost, its chat is told that the outcome isn't known. */
export interface FolderCallsTakeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chats that came from the caller's computer. Others are left out. */
  sessionIds: string[]
  /** The calls fetched before that the caller still works on. One that isn't named for a minute counts as lost. */
  workingCallIds: string[]
  /** How long to wait for one, in seconds. 0 answers at once. */
  waitSeconds: number
}
/** The next call, when there is one. */
export interface FolderCallsTakeResult {
  /** The call. Null when none came. */
  call: FolderCall | null
  /** The calls named in workingCallIds that no chat waits for any more, because its turn was stopped or it gave up. */
  endedCallIds: string[]
  /** Whether any of the chats is at work, so that more may come. */
  atWork: boolean
}
/** Say what came of a call (folderCalls.answer). A call nobody waits for any more is passed over. */
export interface FolderCallsAnswerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The call, as folderCalls.take gave it. */
  callId: string
  /** Whether it was done. */
  done: boolean
  /** What the chat's agent reads: the answer, or why there is none. */
  said: string
}
/** A folder on this computer that a chat elsewhere waits for. */
export interface SessionFolderAsk {
  /** The question, for folderAsks.answer. */
  askId: string
  /** The folder. */
  path: string
  /** What the chat needs it for, in its agent's words. */
  why: string
}
/** Where one chat runs that was moved to a box at least once (sessionPlaces.list). */
export interface SessionPlace {
  /** The chat. It keeps its id wherever it runs. */
  sessionId: string
  /** Where the chat runs. */
  work: SessionWork
  /** The box it moves to, runs on or comes back from. Null when it runs here. */
  boxId: string | null
  /** Why the step it is on failed last, in words for the person. The step is tried again by itself. Null when nothing failed. */
  trouble: string | null
  /** What the person should know of its last move, for example that its files couldn't be joined. Null when there is nothing to tell. */
  told: string | null
  /** The folder on this computer that the chat waits for. Null when it waits for none. */
  folderAsk: SessionFolderAsk | null
}
/** Every chat of this gateway that was moved to a box at least once. A chat that isn't listed runs here. */
export interface SessionPlaceList {
  /** The chats, in the order of their ids. */
  items: SessionPlace[]
  /** False when there are more than are listed, or one could not be read. */
  complete: boolean
}
/** Move a chat to a box, or back here (sessionPlaces.move). It answers once the move has begun. The rest goes on by itself, also after a restart, and sessionPlaces.list shows it. */
export interface SessionPlacesMoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. */
  sessionId: string
  /** The box it goes to. Null brings it back here, or calls off a move there that is still on its way. */
  boxId: string | null
}
/** What became of the asked move. */
export interface SessionPlacesMoveResult {
  /** Where the chat runs now, or null when it never moved. */
  place: SessionPlace | null
  /** Why the chat stays where it is, in words for the person, for example that it is at work. Null when the move has begun. Nothing was changed when it is set. */
  stays: string | null
}
/** Why a chat's place could not be read or changed. session_not_found: there is no such chat for the caller to move. unavailable: something here could not be read or written. audit_unavailable: it could not be recorded. */
export const SessionPlaceErrorCode = {
  SessionNotFound: "session_not_found",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type SessionPlaceErrorCode =
  (typeof SessionPlaceErrorCode)[keyof typeof SessionPlaceErrorCode]
/** Which side of a handover this gateway is on. given: a chat from here was handed to someone. received: someone's chat was accepted here. */
export const HandoverSide = { Given: "given", Received: "received" } as const
export type HandoverSide = (typeof HandoverSide)[keyof typeof HandoverSide]
/** How far a handover is. asked: the other person hasn't accepted yet. theirs: the other person has the chat. returning: it is on its way back to the one who handed it off. arriving: an accepted chat is being taken in. here: a received chat is open here. over: a received chat went back, and stays here to read. A chat takes messages only when it is here. */
export const HandoverStage = {
  Asked: "asked",
  Theirs: "theirs",
  Returning: "returning",
  Arriving: "arriving",
  Here: "here",
  Over: "over",
} as const
export type HandoverStage = (typeof HandoverStage)[keyof typeof HandoverStage]
/** One chat that is handed off, or that someone handed to this gateway (handovers.list). A chat that is back with its owner isn't listed. */
export interface Handover {
  /** The chat on this gateway. */
  sessionId: string
  /** Which side this gateway is on. */
  side: HandoverSide
  /** How far it is. */
  stage: HandoverStage
  /** The username of the other person. */
  username: string
  /** Why the step it is on failed last, in words for the person. The step is tried again by itself. Null when nothing failed. */
  trouble: string | null
  /** What the person should know of it, for example that the other person took it back. Null when there is nothing to tell. */
  told: string | null
}
/** The chats of this gateway that are handed off or were received. */
export interface HandoverList {
  /** The handovers, in the order of their chats' ids. */
  items: Handover[]
  /** False when there are more than are listed, or one could not be read. */
  complete: boolean
}
/** A chat that someone asks the person signed in here to take (handovers.listAsks). */
export interface HandoverAsk {
  /** The invitation. */
  invitationId: string
  /** The username of the person who asks. */
  username: string
  /** The chat's title. Null when it has none, or can't be opened with this gateway's account key. */
  title: string | null
  /** How much there is to fetch. */
  bytes: number
  /** When it was asked, in Unix milliseconds. */
  askedAtMs: number
}
/** Notice that a hand-off of this gateway's chats, or an invitation of the person signed in here, may have changed (handovers.listChanged). It says only to read handovers.list and handovers.listAsks again. Sent to a connection that has called either. */
export interface HandoversChanged {}
/** The invitations that wait for an answer of the person signed in here. They are read from Nessa Cloud. */
export interface HandoverAskList {
  /** The invitations, the oldest first. */
  items: HandoverAsk[]
  /** False when more wait than are listed. */
  complete: boolean
  /** Why they can't be read now, in words for the person. Null when they were read. The list is empty when it is set. */
  trouble: string | null
}
/** Hand a chat off to a person (handovers.start). The chat stops taking messages here at once. The rest goes on by itself, also after a restart, and handovers.list shows it. */
export interface HandoversStartParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. */
  sessionId: string
  /** The username of the person who gets it. */
  username: string
}
/** Take the chat of an invitation (handovers.accept). It answers once the chat is open here, or with why it isn't yet. */
export interface HandoversAcceptParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The invitation. */
  invitationId: string
  /** The project here that the chat goes in, one projects.list returns. Null puts it in none. */
  projectId: string | null
}
/** Say no to an invitation (handovers.decline). */
export interface HandoversDeclineParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The invitation. */
  invitationId: string
}
/** How a handover should end. cancel: only if the other person hasn't accepted yet. take_back: also when they have, without what they wrote. hand_back: the receiver returns the chat with what was written. */
export const HandoverWish = {
  Cancel: "cancel",
  TakeBack: "take_back",
  HandBack: "hand_back",
} as const
export type HandoverWish = (typeof HandoverWish)[keyof typeof HandoverWish]
/** End a handover (handovers.end). It goes on by itself, and handovers.list shows it. */
export interface HandoversEndParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat. */
  sessionId: string
  /** How it should end. */
  wish: HandoverWish
}
/** What became of what was asked of a handover. */
export interface HandoverResult {
  /** The handover as it stands, or null when there is none. */
  handover: Handover | null
  /** Why it isn't done, in words for the person, for example that nobody has this username. When handover is set too, it is tried again by itself. Null when it was done or goes on. */
  stays: string | null
}
/** Why a handover could not be read or changed. session_not_found: there is no such chat for the caller to hand over. unavailable: something here could not be read or written. audit_unavailable: it could not be recorded. */
export const HandoverErrorCode = {
  SessionNotFound: "session_not_found",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type HandoverErrorCode = (typeof HandoverErrorCode)[keyof typeof HandoverErrorCode]
/** Why a key for threads on machines of their own was refused. away_key_not_taken: this agent can't run on a key. unavailable: the vault could not be read or written. audit_unavailable: it could not be recorded. Nothing was done, unless the answer says that the outcome is unknown: then list the keys. vault_locked: unlock the vault first. */
export const AwayKeyErrorCode = {
  AwayKeyNotTaken: "away_key_not_taken",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  VaultLocked: "vault_locked",
} as const
export type AwayKeyErrorCode = (typeof AwayKeyErrorCode)[keyof typeof AwayKeyErrorCode]
/** Every account the calling person may run chats on, per agent, in listing order: default first, then their own accounts in the order they were added. */
export interface AgentAccountsListResult {
  /** The accounts. */
  items: AgentAccount[]
}
/** Add an account for an agent. The kind must be one the agent's descriptor lists, other than default. A folder account's folder is made before its row commits. A retry with the same requestId answers the account the first attempt made; the same requestId for another agent, label or kind is refused invalid_request. Refused label_taken when the caller already has that label for the agent, account_limit_reached when the caller already has as many accounts as one person may add, and unavailable when the store or the folder could not be written. */
export interface AgentAccountsAddParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** What the person calls the account, unique per agent and person; trimmed, no control characters. */
  label: string
  kind: AgentAccountKind
}
/** Rename an account, including default, at the revision the person saw. Refused when the revision moved or the label is taken. Only default and the caller's own accounts can be named; any other is refused account_not_found. A moved revision is refused revision_moved, a taken label label_taken. */
export interface AgentAccountsRenameParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** What the person calls the account, unique per agent and person; trimmed, no control characters. */
  label: string
  /** Moves on every committed change of the account. */
  ifRevision: number
}
/** Remove an account other than default. It is marked removing at once; idle chats on it are suspended, running turns are waited for, its own logout runs, then its folder or key and its row are deleted. */
export interface AgentAccountsDeleteParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** Moves on every committed change of the account. */
  ifRevision: number
}
/** The command that signs an account in, for the desktop to run in a terminal: the program this gateway resolved for the agent, its own sign-in words, and for a folder account the variable naming its folder. Answered for an active default or folder account; the desktop asks only the gateway on its own machine, since the program and folder are paths there. Refused agent_signs_in_with_its_provider for an account whose agent runs on a third-party provider, or busy when the agent cannot say which provider it signs in with. */
export interface AgentAccountsGetSignInCommandParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
}
/** The agent's own login program, its arguments, and the environment that points it at the account's folder, spelled byte for byte as the status check and the vendor's keyring use it. The desktop quotes each word. */
export interface AgentAccountsGetSignInCommandResult {
  /** Absolute path of the program. */
  program: string
  /** Its arguments. */
  args: string[]
  /** Variables to set for it. */
  environment: AgentAccountVariable[]
}
/** One environment variable the sign-in command runs with. */
export interface AgentAccountVariable {
  /** The variable. */
  name: string
  /** Its value. */
  value: string
}
/** Store the key of the caller's own active apiKey account in its Nessa keychain item, at the revision the person saw; the registry is the only writer of that entry, and the account's chats read it at each start. A retry with the same requestId answers the account the first attempt changed; the same requestId for another account or key is refused invalid_request. Refused account_not_found for an account that is not the caller's own, invalid_request for a key that is empty, too long or not printable ASCII and for an account that keeps no key, account_not_active while it is being removed, revision_moved when the revision moved, and unavailable when the keychain or the store could not be written, or this gateway has no keychain. */
export interface AgentAccountsSetKeyParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
  /** The key. Never echoed back or logged. */
  key: string
  /** Moves on every committed change of the account. */
  ifRevision: number
}
/** Make an active account the calling person's default for its agent: their new chats on that agent start on it. Cleared when the account is marked removing. Only default and the caller's own accounts can be named; any other is refused account_not_found, and an account being removed account_not_active. */
export interface AgentAccountsSetDefaultParams {
  accountId: AgentAccountId
  /** The agent, as agents.listDetails names it. */
  agent: string
}
/** Follow the agent catalog, told whole at once and each time it differs. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface AgentsFollowParams {
  followId: FollowId
}
/** Discover the native phone endpoint and canonical consent under the current authenticated bootstrap session. */
export interface PhonesGetEndpointParams {}
/** Exact original authenticated bootstrap linkage. These public identifiers describe correlation; the server reconstructs current authority independently. */
export interface PhoneOwnerSource {
  /** Original session owner. */
  ownerId: string
  /** Original organization. */
  organizationId: string
  /** Original membership. */
  membershipId: string
  /** Original gateway audience. */
  audience: string
  /** Original public bootstrap credential identifier; not a token. */
  credentialId: string
  /** Composition-resolved original gateway resource. */
  resourceId: string
}
/** Complete ordered consent published by Auth. The envelope admits bounded grants; Auth owns the exact class, actions, order and resource correspondence. */
export interface PhoneConsent {
  /** Canonical access class returned by discovery. */
  class: string
  /** Complete canonical ordered action/resource set. No singular grant alias. */
  grants: ProductGrant[]
}
/** Authenticated discovery facts for signing one original phone authorization. No endpoint is inferred from a product address. */
export interface PhoneDiscovery {
  /** Original bootstrap identity and gateway resource. */
  source: PhoneOwnerSource
  /** Explicit usable numeric SocketAddr destination, as composed by the gateway. Auth validates the numeric address; the wire envelope bounds its text. */
  nativeEndpoint: string
  /** Exact gateway TLS SPKI bytes; Auth validates its key grammar. */
  gatewayKey: number[]
  /** Canonical complete consent returned by Auth. */
  consent: PhoneConsent
}
/** One immutable signed original. Auth validates nonzero request identity, endpoint, pin and canonical consent before effects. */
export interface PhoneOriginal {
  /** Original allocated nonzero request UUID bytes, retained through lost replies. */
  requestId: number[]
  /** Exact discovery included in the signed original. */
  discovery: PhoneDiscovery
  /** Exact permanent device public key. No private key is published. */
  deviceKey: number[]
}
/** Authorize this exact signed original under fresh bootstrap management and complete consent admission. Exact replay rejoins the same original. */
export interface PhonesAuthorizeParams {
  /** Original to verify and persist before activation. */
  original: PhoneOriginal
  /** Ed25519 signature of the Auth-owned original transcript. */
  signature: number[]
}
/** Find or rejoin only this exact original in the current bootstrap namespace. Digest mismatch or another source cannot disclose or activate it. */
export interface PhonesGetAuthorizationParams {
  /** Original request UUID bytes. */
  ofRequestId: number[]
  /** SHA-256 digest computed by the cryptographic owner from the original transcript. */
  originalDigest: number[]
}
/** Complete historical status of one original phone authorization. Auth constructs phase, receiver, credential and cleanup together; historical activation is not current read/write authority. */
export interface PhoneAuthorizationStatus {
  /** Exact stored signed original, including complete consent. */
  original: PhoneOriginal
  /** Auth-computed digest of this original transcript. */
  originalDigest: number[]
  /** Original invitation identity. */
  invitationId: number[]
  /** Original immutable consent identity. */
  consentId: number[]
  /** Original consent generation. */
  generation: number
  /** Original creation time, Unix milliseconds. */
  createdAtMs: number
  /** Original exclusive expiry, Unix milliseconds. */
  expiresAtMs: number
  /** Auth-owned current enrollment phase. */
  phase: PairingOwnerPhase
  /** Public issued or reserved device credential identifier, once known. */
  credentialId?: string
  /** Original receiver and access epoch, once known. */
  receiver?: PairingReceiver
  /** First terminal cause and initiator, once ended. */
  terminal?: PairingTerminal
  /** Whether original physical cleanup remains owed. */
  cleanupPending: boolean
  /** Typed activation interruption, when present. */
  activationStopped?: PairingActivationStop
}
/** Who an invitation enrolls. device: one of the owner's own devices; its credential acts as the owner and reads what is shared with it. ownerPhone: the owner's own phone; its credential acts as the owner over every session the owner has, now and later, and may do whatever the owner may, administration included, with no per-session share. gateway: a peer gateway that reads; its credential names a principal of kind gateway, identified by the key it pinned at pairing, and holds only the sessions.get grant. All three use the same enrollment and listener; the choice is bound into the enrollment and cannot be changed by the enrolling side. */
export const PairingEnrollee = {
  Device: "device",
  OwnerPhone: "ownerPhone",
  Gateway: "gateway",
} as const
export type PairingEnrollee = (typeof PairingEnrollee)[keyof typeof PairingEnrollee]
/** Wire input for pairings.create. The owner, organization and gateway come from the connection, never from the request. */
export interface PairingsCreateParams {
  /** Immutable attribution choice for a peer gateway. This adds no capability and does not change enrollment class; absent means false. */
  samePerson?: boolean
  /** Who the invitation enrolls; absent means device. */
  enrollee?: PairingEnrollee
}
/** Wire input for pairings.get, pairings.deny and pairings.cancel: the invitation the owner names. The owner, organization and gateway come from the connection, never from the request. */
export interface PairingInvitationParams {
  /** Random identity of the invitation, as its bytes. */
  invitationId: number[]
}
/** Wire input for pairings.approve. Approval records consent to this exact key, then stages, pairs a receiver and publishes the device's credential. */
export interface PairingsApproveParams {
  /** Random identity of the invitation, as its bytes. */
  invitationId: number[]
  /** The exact device key the owner was shown as claimed, as its bytes. Any other key is refused. */
  deviceKey: number[]
}
/** Where an enrollment stands. available: a device can present the code. claimed: one device key completed the code exchange. approved: the owner consented to that key. staging: a credential and receiver are being prepared for it. active: the credential is issued; this is historical enrollment, not read authority. terminal: ended; see terminal. */
export const PairingOwnerPhase = {
  Available: "available",
  Claimed: "claimed",
  Approved: "approved",
  Staging: "staging",
  Active: "active",
  Terminal: "terminal",
} as const
export type PairingOwnerPhase = (typeof PairingOwnerPhase)[keyof typeof PairingOwnerPhase]
/** The first cause that ended the enrollment, kept across later cleanup. */
export const PairingTerminalCause = {
  CredentialRevoked: "credential_revoked",
  Denied: "denied",
  Cancelled: "cancelled",
  Expired: "expired",
  Restarted: "restarted",
  SignedOut: "signed_out",
} as const
export type PairingTerminalCause =
  (typeof PairingTerminalCause)[keyof typeof PairingTerminalCause]
/** Who ended the enrollment: the local operator, an authenticated principal, the enrolling device, or the gateway itself (expiry, restart). */
export const PairingInitiatorKind = {
  LocalOperator: "local_operator",
  Principal: "principal",
  Device: "device",
  System: "system",
} as const
export type PairingInitiatorKind =
  (typeof PairingInitiatorKind)[keyof typeof PairingInitiatorKind]
/** The actor that ended an enrollment. Exactly the field its kind names is present. */
export interface PairingInitiator {
  /** Which kind of actor. */
  kind: PairingInitiatorKind
  /** The principal, when kind is principal. */
  principalId?: string
  /** The device key, when kind is device. */
  deviceKey?: number[]
}
/** How an enrollment ended. */
export interface PairingTerminal {
  /** First cause that ended the enrollment. */
  cause: PairingTerminalCause
  /** Who caused it. */
  initiator: PairingInitiator
}
/** Receiver paired for an enrollment, with the access epoch of its original pair receipt; absent before a receiver is paired. */
export interface PairingReceiver {
  /** Receiver the device's reads are admitted through. */
  receiverId: string
  /** Receiver access epoch recorded with the enrollment. */
  accessEpoch: number
}
/** An owner's view of one enrollment. This is historical enrollment, not read authority: every later read is authorized again. */
export interface PairingOwnerStatus {
  /** The immutable choice saved on a peer-gateway invitation, including false. Omitted for other enrollment classes and by older gateways; absence is unknown, not an inferred false choice. This is historical consent, not proof that a person link has committed or that a read is authorized. */
  samePerson?: boolean
  /** Random identity of the invitation, as its bytes. */
  invitationId: number[]
  /** Identity of the immutable consent the invitation carries. */
  consentId: number[]
  /** Consent generation the device enrolls under. */
  generation: number
  /** Fixed class of access the consent is for, which also says who it enrolls: gateway-session-read for one of the owner's devices, peer-gateway-session-read for a peer gateway that reads, peer-gateway-environment-serve for a peer gateway or worker that serves as an environment. */
  class: string
  /** The exact action and resource the consent covers. */
  grant: ProductGrant
  /** When the invitation was created, Unix milliseconds. */
  createdAtMs: number
  /** Exclusive deadline for presenting the code, Unix milliseconds. */
  expiresAtMs: number
  /** Where the enrollment stands. */
  phase: PairingOwnerPhase
  /** The device key that claimed the invitation, once one has. Approval must name exactly this key. */
  claimedDeviceKey?: number[]
  /** Credential reserved for the device, once staging has begun. */
  credentialId?: string
  /** Receiver recorded for the enrollment, once known. */
  receiver?: PairingReceiver
  /** How the enrollment ended, when phase is terminal. */
  terminal?: PairingTerminal
  /** Whether physical cleanup of a staged receiver is still owed. Read from the record, never stored separately. */
  cleanupPending: boolean
  /** Present when a phone signed in to this gateway's Nessa Cloud account asked to pair, rather than a device redeeming a code. The account check proves who asked; approval still names claimedDeviceKey. */
  introduction?: PairingIntroduction
}
/** How a phone signed in to Nessa Cloud introduced itself. */
export interface PairingIntroduction {
  /** Where the introduction came from: a phone signed in to the same Nessa Cloud account. */
  source: "nessaCloud"
  /** The name the phone gave for itself, checked against the device directory's name rules. */
  deviceName: string
  /** The phone's platform. */
  platform: "ios"
  /** The phone's Nessa Cloud key, as its bytes: the signing key the account's device list names for it. Approval names claimedDeviceKey, never this key. */
  phoneKey: number[]
}
/** Phones waiting for the owner's Allow. A later event replaces this one; an empty list means none are waiting. */
export interface PairingWaiting {
  /** Every introduced enrollment still waiting for the owner (phase claimed), oldest first. At most the gateway's open introduction cap, so the list is always whole. */
  items: PairingOwnerStatus[]
}
/** Why an approval stopped before active. retryable: a failure that can clear (storage, receiver or worker unavailable, another approval of the same enrollment in progress, or the owner's connection expired or membership is inactive, cleared by signing in again or an admin re-enabling the membership); approving again continues from status. permanent: approving again would stop the same way (the receiver no longer holds the pairing, the owner no longer holds the grant, a conflicting record); cancel the enrollment and pair again. */
export const PairingActivationStop = {
  Retryable: "retryable",
  Permanent: "permanent",
} as const
export type PairingActivationStop =
  (typeof PairingActivationStop)[keyof typeof PairingActivationStop]
/** Result of pairings.approve: the enrollment after approval and activation, and why activation stopped if it did. */
export interface PairingsApproveResult {
  /** The enrollment as it now stands. The approval itself is committed whatever else happened. */
  status: PairingOwnerStatus
  /** Present when activation or its next person-attribution write stopped. The credential may already be Active; approving again retries the owed link without another credential or receiver. */
  activationStopped?: PairingActivationStop
}
/** Result of pairings.create: a code for one device, valid until status.expiresAtMs. */
export interface PairingsCreateResult {
  /** The one-time code in its grouped display form, two groups joined by a hyphen. Shown once: it is not stored and cannot be read again. A lost code means cancelling the invitation and creating another. */
  code: string
  /** The invitation as committed. */
  status: PairingOwnerStatus
}
/** Result of pairings.list: the enrollments an owner can still act on, without any code. */
export interface PairingsListResult {
  /** All unfinished enrollments visible to the caller are included. */
  complete: true
  /** The caller's unfinished enrollments, including ended ones still owed cleanup. Bounded by the registry's configured capacity rather than a wire constant. */
  items: PairingOwnerStatus[]
}
/** Turn native linking on or off for this gateway. The gateway saves the choice in its config.json. Turning it on starts linking in the running gateway; what can't change while it runs, such as turning it off, restarts it. Turning it on keeps a listen address already named there, or names 0.0.0.0:47650; turning it off keeps the native settings and marks them off. */
export interface PairingsSetLinkingParams {
  /** True turns native linking on; false turns it off. Sending the same value again changes nothing, so a retry is safe. */
  enabled: boolean
}
/** How the choice takes effect. unchanged: the running gateway already matches it. started: linking now runs in this gateway, which keeps serving. restarting: the gateway is restarting itself now; the connection closes and reconnects to a gateway that matches it. A signal that stops the gateway before it restarts wins: it stays stopped, and the choice applies the next time it starts. */
export const PairingLinkingApply = {
  Unchanged: "unchanged",
  Started: "started",
  Restarting: "restarting",
} as const
export type PairingLinkingApply =
  (typeof PairingLinkingApply)[keyof typeof PairingLinkingApply]
/** Result of pairings.setLinking. */
export interface PairingsSetLinkingResult {
  /** The saved choice. */
  enabled: boolean
  /** How the saved choice takes effect. */
  applies: PairingLinkingApply
}
/** How the web tunnel is carried. quick: a free Cloudflare quick tunnel at a random trycloudflare.com address, which changes whenever cloudflared starts again (it is kept running across gateway restarts, so it changes only when cloudflared itself has to start again). named: a tunnel made in the person's Cloudflare account, at their own hostname, which never changes. */
export const PairingTunnelMode = { Quick: "quick", Named: "named" } as const
export type PairingTunnelMode = (typeof PairingTunnelMode)[keyof typeof PairingTunnelMode]
/** Turn the web tunnel on or off for this gateway, so a paired phone reaches it from anywhere. Needs native linking on. The gateway saves the choice in its config.json (the token in a private file beside its state, never in config.json) and, when the running gateway does not already match it, restarts itself to apply it. A field left out keeps what is saved. */
export interface PairingsSetTunnelParams {
  /** True turns the tunnel on; false turns it off and keeps its other settings. Sending the same request again changes nothing, so a retry is safe. */
  enabled: boolean
  /** Quick or named. Left out, the saved mode, or quick when none is saved. */
  mode?: PairingTunnelMode
  /** A named tunnel's public address, https://host or https://host:port, with no path. Left out, the saved one. */
  hostname?: string
  /** A named tunnel's token from Cloudflare's dashboard: printable ASCII with no spaces. Left out, the saved one. It is never sent back. */
  token?: string
}
/** Result of pairings.setTunnel. */
export interface PairingsSetTunnelResult {
  /** The saved choice. */
  enabled: boolean
  /** The saved mode. */
  mode: PairingTunnelMode
  /** How the saved choice takes effect. */
  applies: PairingLinkingApply
}
/** Where the running gateway's tunnel stands. off: this run has no tunnel. starting: it is being started, or started again. ready: it answers at address. failed: the last attempt failed for failure; it is tried again. */
export const PairingTunnelStatus = {
  Off: "off",
  Starting: "starting",
  Ready: "ready",
  Failed: "failed",
} as const
export type PairingTunnelStatus =
  (typeof PairingTunnelStatus)[keyof typeof PairingTunnelStatus]
/** What happens when a device signed in to this computer's Nessa Cloud account asks to be linked. ask: it waits until an owner allows it. always: it is allowed as soon as an owner's connection is open, in that owner's name. */
export const PairingAccountDevices = { Ask: "ask", Always: "always" } as const
export type PairingAccountDevices =
  (typeof PairingAccountDevices)[keyof typeof PairingAccountDevices]
/** Result of pairings.getAccountDevices. */
export interface PairingsGetAccountDevicesResult {
  /** The choice in force, ask when nobody chose. */
  allow: PairingAccountDevices
}
/** Choose whether devices of this computer's Nessa Cloud account are allowed without asking. The gateway saves the choice in its config.json and follows it at once, also for devices that already wait. Devices that are linked stay linked when the choice goes back to ask. */
export interface PairingsSetAccountDevicesParams {
  /** Stable action identifier retained for retries of one logical command. The change's audit records name it. */
  requestId: string
  /** The new choice. Sending the saved choice again changes nothing. */
  allow: PairingAccountDevices
}
/** Result of pairings.setAccountDevices. */
export interface PairingsSetAccountDevicesResult {
  /** The saved choice. */
  allow: PairingAccountDevices
}
/** Result of pairings.getTunnel: the saved tunnel setting and the running tunnel. The token is never included. */
export interface PairingsGetTunnelResult {
  /** Whether the saved setting turns the tunnel on. */
  enabled: boolean
  /** The saved mode, quick when none is saved. */
  mode: PairingTunnelMode
  /** The saved named tunnel's address, when one is saved. */
  hostname?: string
  /** Whether a named tunnel's token is saved. */
  hasToken: boolean
  /** The loopback address the tunnel forwards to: where a named tunnel's public hostname must point in Cloudflare's dashboard, as http://<ingress>. */
  ingress: string
  /** The running tunnel's status. */
  status: PairingTunnelStatus
  /** The running tunnel's public address, when it is ready. */
  address?: string
  /** Why the last attempt failed, when status is failed: unsupported (no pinned cloudflared for this machine), download, unverified (the download did not match its pin), storage, token, ingress (the loopback ingress could not be bound), start or not_ready. */
  failure?: string
  /** The relay this gateway serves through in this run, the same one gateway.getReach gives a paired device: a relay's `host:port`, at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). Absent: this run serves through no relay. */
  relay?: string
}
/** What one machine reports about itself: its name, system and how busy it is. The gateway reads its own. */
export interface DeviceMachine {
  /** The machine's own name for itself; empty when it has none. */
  hostname: string
  /** The operating system family: macos, linux, windows, … */
  os: string
  /** The system's version, e.g. 15.4 or 24.04; empty when unknown. */
  osVersion: string
  /** The processor architecture: aarch64, x86_64, … */
  arch: string
  /** Logical processors. */
  cpus: number
  /** Processor use across all of them, in thousandths. */
  cpuPermille: number
  /** Memory installed. */
  memoryTotalBytes: number
  /** Memory in use; never more than memoryTotalBytes. */
  memoryUsedBytes: number
  /** Size of every disk in disks together. */
  diskTotalBytes: number
  /** Space used on them together; never more than diskTotalBytes. */
  diskUsedBytes: number
  /** Each local disk, once however many volumes share it, the root first. Absent or empty when none could be read. */
  disks?: DeviceDisk[]
}
/** One local disk of a machine. */
export interface DeviceDisk {
  /** Where it is mounted, e.g. / or /Volumes/Archive. */
  mount: string
  /** Its size. */
  totalBytes: number
  /** Space used on it; never more than totalBytes. */
  usedBytes: number
}
/** Result of machines.getOverview: this gateway's own machine (the hub) and where its native listener is bound. Every gateway runs only its own agents (ADR 1417); another computer runs a gateway of its own. */
export interface MachinesGetOverviewResult {
  /** The machine this gateway runs on, on the first page (one asked with no after); absent on later pages and when it cannot be read. */
  hub?: DeviceMachine
  /** Where this gateway's native listener, which paired devices dial, is bound: host:port, [v6]:port for IPv6. Absent while native linking is off. A loopback host means only this machine can reach it. */
  listening?: string
}
/** Why the gateway refused a pairing method it dispatched. not_supported: native pairing is off in this gateway's configuration. pairing_not_found: no such invitation. pairing_slot_occupied: an invitation is already open; cancel it first. pairing_limit_reached: too many unfinished enrollments. pairing_conflict: the request names a different key or outcome than the one recorded. pairing_ineligible: the enrollment cannot take this step now (expired, ended, or not yet claimed). busy: another create is running; or, for pairings.setLinking and pairings.setTunnel, config.json is locked by another change or the gateway is already restarting or stopping, and nothing was saved. unavailable: storage or a worker failed; retry later. pairing_address_in_use: pairings.setLinking could not turn linking on because its listen address cannot be bound on this machine (another program holds the port, or the address is not one of this machine's); nothing was saved. audit_unavailable: pairings.setLinking could not keep the change's audit record; if that was before the change nothing was saved, and if after it the choice is saved and the gateway did not restart, so it applies the next time the gateway starts (read the state again to see which). pairings.setTunnel refuses with the same codes: busy and unavailable as above, pairing_address_in_use when the tunnel's loopback ingress cannot be bound, and audit_unavailable as above. pairing_linking_off: pairings.setTunnel cannot turn the tunnel on while native linking is off; nothing was saved. pairing_tunnel_incomplete: a named tunnel needs a hostname and a token, given or saved; nothing was saved. */
export const PairingErrorCode = {
  NotSupported: "not_supported",
  PairingNotFound: "pairing_not_found",
  PairingSlotOccupied: "pairing_slot_occupied",
  PairingLimitReached: "pairing_limit_reached",
  PairingConflict: "pairing_conflict",
  PairingIneligible: "pairing_ineligible",
  Busy: "busy",
  Unavailable: "unavailable",
  PairingAddressInUse: "pairing_address_in_use",
  AuditUnavailable: "audit_unavailable",
  PairingLinkingOff: "pairing_linking_off",
  PairingTunnelIncomplete: "pairing_tunnel_incomplete",
} as const
export type PairingErrorCode = (typeof PairingErrorCode)[keyof typeof PairingErrorCode]
/** Wire input for peerGateways.add. This gateway enrolls with its own native key, so the peer knows it as one principal however often it is enrolled. */
export interface PeerGatewaysAddParams {
  /** The peer gateway's native listen address, as an IP address and port (`192.0.2.7:7443`, `[2001:db8::7]:7443`). No name is resolved. */
  address: string
  /** The one-time code the peer's owner was shown for a gateway invitation, in its grouped display form. */
  code: string
  /** Where to ask for the peer when its address does not answer: a relay's `host:port`, the host a name or an address (an IPv6 one in brackets), at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). Looked up at each dial. It carries no trust: the peer must still present its pinned key through it. Enrollment itself always dials the address; the relay is kept for reading the peer afterwards. Absent: none. */
  relay?: string
}
/** Wire input for peerGateways.remove: the peer to forget, named by its key. */
export interface PeerGatewaysRemoveParams {
  /** The peer's key, as peerGateways.list shows it. */
  peerKey: number[]
}
/** Wire input for peerGateways.setRelay: set or clear the relay kept for a peer. A read of that peer in progress is stopped first, and the next read uses the new relay. */
export interface PeerGatewaysSetRelayParams {
  /** The peer's key, as peerGateways.list shows it. */
  peerKey: number[]
  /** Where to ask for the peer when its address does not answer: a relay's `host:port`, the host a name or an address (an IPv6 one in brackets), at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). Looked up at each dial. It carries no trust: the peer must still present its pinned key through it. Null clears it, so the peer is read only at its address. */
  relay: string | null
}
/** Wire input for peerGateways.setCopied: which of the peer's granted sessions to replicate, and how much of the local replica to keep. The peer is not dialed. */
export interface PeerGatewaysSetCopiedParams {
  /** The peer's key, as peerGateways.list shows it. */
  peerKey: number[]
  /** The granted sessions this gateway replicates from that peer, and keeps in its local replica. Empty follows none. Naming a session the peer did not grant does not grant it, and this list is not sent to the peer. */
  sessions: string[]
  /** How many bytes of that peer's local replica to keep. Changing the session list or this number drops the replica; the same choice again does not. 1048576 is the smallest replica, 268435456 the retained cache's own ceiling. */
  keepBytes: number
}
/** Result of peerGateways.setCopied. The grantor's catalogue is not in this result, and the peer is not told the rule. */
export interface PeerGatewaysSetCopiedResult {
  /** The peer the rule was stored for. */
  peerKey: number[]
  /** The sessions the stored rule replicates, in id order. */
  sessions: string[]
  /** The replica ceiling the stored rule keeps. */
  keepBytes: number
  /** The local replica was dropped because the rule changed. False when the stored rule was already this choice. */
  replicaReset: boolean
}
/** Where this gateway's enrollment with a peer stands, as this gateway last heard. pending: claimed, waiting on the peer's owner to approve, or not yet confirmed. active: the peer issued this gateway a credential. revoked: the peer ended the enrollment (its owner revoked the credential, or denied, cancelled or let expire the claim), its retained cache is removed and it is no longer read; only peerGateways.remove helps. unreadable: the peer's record is there but this build cannot read it, or it was made with a key that is no longer this gateway's; only peerGateways.remove helps. */
export const PeerPhase = {
  Pending: "pending",
  Active: "active",
  Revoked: "revoked",
  Unreadable: "unreadable",
} as const
export type PeerPhase = (typeof PeerPhase)[keyof typeof PeerPhase]
/** One peer gateway this gateway enrolled into. Result of peerGateways.add, peerGateways.setRelay and peerGateways.remove; peerGateways.list adds sync for a pending or active peer. */
export interface PeerGateway {
  /** The peer's key: what identifies the peer, whatever address it answers at. Its TLS key is pinned to exactly this. */
  peerKey: number[]
  phase: PeerPhase
  /** The address that last answered as this peer. Absent when the record is unreadable. */
  address?: string
  /** The relay this gateway asks for the peer at when its address does not answer. Absent when none is set, or the record is unreadable. */
  relay?: string
  /** The credential the peer issued this gateway, once active. An identifier, not a secret. */
  credentialId?: string
  /** The receiver the peer paired with that credential, once active. */
  receiverId?: string
  /** What this gateway's poller last saw reading the peer. Only in peerGateways.list, and only for a pending or active peer; absent for a revoked or unreadable one, and in the results of peerGateways.add and peerGateways.remove. */
  sync?: PeerSync
}
/** How reading a peer last went, since this gateway started. waiting: not read yet, or still pending on the peer. synced: the last read brought the retained cache up to what the peer grants. syncing: the last read saved some of what the peer grants and stopped at a bound (a page bound or its time budget); the next continues it. A read an owner command stops leaves the state as it was. unreachable: the peer could not be reached, or the last read ran out of its time budget before it saved anything; reads back off. away: the peer's address did not answer and its relay said the peer is not registered with it (asleep, quit or offline, as far as the relay can tell; nothing authenticates that word); the retained cache is kept and readable, and reads back off as for unreachable. failed: the peer answered but the read failed; reads back off. quota: this gateway's retained cache of the peer is full; each read still withdraws what the peer no longer grants, and reads back off until the peer grants less. */
export const PeerSyncState = {
  Waiting: "waiting",
  Synced: "synced",
  Syncing: "syncing",
  Unreachable: "unreachable",
  Away: "away",
  Failed: "failed",
  Quota: "quota",
} as const
export type PeerSyncState = (typeof PeerSyncState)[keyof typeof PeerSyncState]
/** What this gateway last saw reading a peer: its poller reads each pending or active peer's status and grants on a cadence. */
export interface PeerSync {
  state: PeerSyncState
  /** When the last read of this peer that saved something, or found the cache up to date, finished, in Unix milliseconds. A failed read leaves it as it was. Absent until one has since this gateway started. */
  lastSyncedAtMs?: number
  /** Sessions the peer granted that this gateway's retained cache holds, as the last read counted. Absent until one has. */
  sessions?: number
}
/** Result of peerGateways.list. */
export interface PeerGatewaysListResult {
  /** Every peer this gateway keeps, by key. */
  items: PeerGateway[]
}
/** Why the gateway refused a peer method it dispatched. not_supported: native pairing is off in this gateway's configuration, so it has no key to enroll with. peer_not_found: no peer with that key. peer_exists: a record for that peer is already kept; forget it first. peer_limit_reached: this gateway keeps as many peers as it may. busy: another enrollment or forget is running; retry once it ends. A read of a peer makes a command busy only if a stopped read does not give back its turn within peer.preempt: the command stops the read and takes its turn once the read gives it back, and the read carries on later. peer_unreachable: nothing answered at the address, the connection failed, or what answered is not a gateway enrolling peers; an open port is not told from a closed one. peer_invitation_refused: the peer refused the code: no open invitation, or an expired, used or wrong code; it does not say which. peer_wrong_invitation: the code is for a device, not a gateway. peer_own_gateway: the address is this gateway's own. unavailable: storage, the key or a worker failed, or the gateway is stopping and refused the command before any effect; retry later. audit_unavailable: the command's audit record could not be kept; if that was before its effect nothing changed, and if after, the effect stands and peerGateways.list shows it. */
export const PeerErrorCode = {
  NotSupported: "not_supported",
  PeerNotFound: "peer_not_found",
  PeerExists: "peer_exists",
  PeerLimitReached: "peer_limit_reached",
  Busy: "busy",
  PeerUnreachable: "peer_unreachable",
  PeerInvitationRefused: "peer_invitation_refused",
  PeerWrongInvitation: "peer_wrong_invitation",
  PeerOwnGateway: "peer_own_gateway",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type PeerErrorCode = (typeof PeerErrorCode)[keyof typeof PeerErrorCode]
/** The local vault state. Unlock belongs to the connection that proved its passphrase; closing its owner locks the vault. */
export const VaultState = {
  Unconfigured: "unconfigured",
  Locked: "locked",
  Unlocked: "unlocked",
} as const
export type VaultState = (typeof VaultState)[keyof typeof VaultState]
/** The current state of the local encrypted vault; never includes secret contents. */
export interface VaultStatus {
  /** Whether protected local credentials are unconfigured, locked, or available to this app session. */
  state: VaultState
  /** Whether this computer has a key store, so a password under minimumAloneCharacters (defaults/vault-contract.json) is taken once a recovery code is saved. */
  shortPassword: boolean
  /** Seconds until the gateway takes another password after wrong ones. A recovery code never waits. */
  retryAfterSeconds: number
  /** When the recovery code that opens this vault was set, in milliseconds since the Unix epoch. Absent when it has none. */
  recoveryCodeSetAtMs?: number
}
/** A confirmed passphrase change seals the vault; explicitly unlock again with the new phrase. */
export const VaultPassphraseChangeState = { Locked: "locked" } as const
export type VaultPassphraseChangeState =
  (typeof VaultPassphraseChangeState)[keyof typeof VaultPassphraseChangeState]
/** Confirmed passphrase replacement. Its complete success payload is locked; this does not confirm audit-failed or unknown publication outcomes. */
export interface VaultPassphraseChangeStatus {
  /** The vault is sealed after a confirmed passphrase change; explicitly unlock with the new phrase before protected use. */
  state: VaultPassphraseChangeState
}
/** Transient passphrase proof for creating or unlocking the local vault. Mutations must never be automatically replayed. */
export interface VaultPassphraseParams {
  /** Transient secret input, never logged or saved. Strength and byte bounds are owned by defaults/vault-contract.json. */
  passphrase: string
}
/** A new recovery code for the person to write down. It opens nothing until vault.confirmRecoveryCode is sent the same code on this connection. */
export interface VaultRecoveryCode {
  /** Seven groups of four letters and digits joined by dashes. Never logged or saved by the gateway. */
  code: string
}
/** A recovery code the person typed. Case, spaces, dashes and look-alike letters are forgiven. */
export interface VaultRecoveryCodeParams {
  /** Transient secret input, never logged or saved. */
  code: string
}
/** One key a person gave Nessa a name for. The key itself is never returned. */
export interface Secret {
  /** The name it is used by. */
  name: string
  /** Whose key it is, to show, such as OpenAI. */
  service?: string
  /** The last four letters of the key, to tell it from another one. */
  lastFour: string
  /** memory: until the gateway stops, or a day. vault: until it is deleted. */
  keptIn: "memory" | "vault"
  /** When a key kept in memory is forgotten, in Unix milliseconds. Left out for one in the vault. */
  endsAtMs?: number
  /** Whether the session that was asked about may use it now. Left out when none was. */
  inSession?: boolean
}
/** The calling person's named keys (secrets.list, secrets.set, secrets.lend, secrets.replace, secrets.revoke, secrets.delete). */
export interface Secrets {
  /** Each key, those in memory first. */
  items: Secret[]
  /** The vault is locked, so the keys in it are missing here. False when it was never set up: then it has none. */
  vaultLocked: boolean
}
/** Which session to say of each key whether it may use it (secrets.list). */
export interface SecretListParams {
  /** The session to say inSession for. */
  sessionId?: string
}
/** Keep a key under a name and give it to one session (secrets.set). The same name with the same key again only gives it to the session, or moves it to the vault. The same name with another key is refused. */
export interface SecretSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The name to use it by. */
  name: string
  /** The key. It is kept as asked, and never returned, recorded or logged. */
  value: string
  /** The session that may use it. */
  sessionId: string
  /** memory: until the gateway stops, or a day. vault: until it is deleted. */
  keptIn: "memory" | "vault"
  /** Whose key it is, to show, such as OpenAI. */
  service?: string
}
/** Let one more session use a key that is kept (secrets.lend). */
export interface SecretLendParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The key. */
  name: string
  /** The session that may use it from now on. */
  sessionId: string
}
/** Put another key under a name that is kept (secrets.replace). It stays where it is kept and with the sessions that have it. When memory and the vault both hold the name, the one that sessionId may use is replaced. Without sessionId, or when that session may use neither, it is the one in memory. */
export interface SecretReplaceParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The key. */
  name: string
  /** The new key. Never returned, recorded or logged. */
  value: string
  /** The session whose key this is. It picks which one is replaced when two are kept under the name, and inSession in the answer is for it. */
  sessionId?: string
}
/** Take a key back from one session (secrets.revoke). It stays kept. A command that is running with it goes on. */
export interface SecretRevokeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The key. */
  name: string
  /** The session that may not use it any more. */
  sessionId: string
}
/** Forget a key (secrets.delete). A command that is running with it goes on. */
export interface SecretDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The key. */
  name: string
}
/** Why a named key was refused. secret_name_taken: the name holds another key, and nothing was replaced. secret_not_found: no saved key has this name. secret_limit_reached: there is no room for one more. vault_locked: unlock the vault or set it up first. audit_unavailable: it could not be recorded. unavailable: it could not be read or kept. Nothing was done, unless the answer says that the outcome is unknown: then list the keys. */
export const SecretErrorCode = {
  SecretNameTaken: "secret_name_taken",
  SecretNotFound: "secret_not_found",
  SecretLimitReached: "secret_limit_reached",
  VaultLocked: "vault_locked",
  AuditUnavailable: "audit_unavailable",
  Unavailable: "unavailable",
} as const
export type SecretErrorCode = (typeof SecretErrorCode)[keyof typeof SecretErrorCode]
/** Redacted local-vault failures. vault_device_key_missing: this computer's key store has no key for this vault, so only the recovery code opens it. vault_device_key_unavailable: this computer has no key store, or it would not answer. vault_recovery_code_needed: a short password needs a recovery code made and typed back first. vault_recovery_code_invalid: the code was mistyped. vault_wrong_recovery_code: a well-formed code for something else. vault_recovery_code_not_confirmed: the new code may or may not open the vault, which is locked now. vault_password_change_needed: this vault was opened with a recovery code or has an older password, so set a password first. Wrong passphrase can also mean damaged authenticated ciphertext; no failure resets the vault. */
export const VaultErrorCode = {
  Unavailable: "unavailable",
  VaultLocked: "vault_locked",
  VaultPassphrasePolicy: "vault_passphrase_policy",
  VaultWrongPassphrase: "vault_wrong_passphrase",
  Busy: "busy",
  VaultCooldown: "vault_cooldown",
  VaultConnectionClosed: "vault_connection_closed",
  VaultHeldElsewhere: "vault_held_elsewhere",
  VaultAlreadyConfigured: "vault_already_configured",
  VaultLimitReached: "vault_limit_reached",
  AuditUnavailable: "audit_unavailable",
  VaultUnchanged: "vault_unchanged",
  VaultUnchangedUnrecorded: "vault_unchanged_unrecorded",
  VaultChangeUnconfirmed: "vault_change_unconfirmed",
  VaultChangeUnconfirmedUnrecorded: "vault_change_unconfirmed_unrecorded",
  VaultChangedUnrecorded: "vault_changed_unrecorded",
  VaultDeviceKeyMissing: "vault_device_key_missing",
  VaultDeviceKeyUnavailable: "vault_device_key_unavailable",
  VaultRecoveryCodeNeeded: "vault_recovery_code_needed",
  VaultRecoveryCodeInvalid: "vault_recovery_code_invalid",
  VaultWrongRecoveryCode: "vault_wrong_recovery_code",
  VaultRecoveryCodeNotConfirmed: "vault_recovery_code_not_confirmed",
  VaultPasswordChangeNeeded: "vault_password_change_needed",
} as const
export type VaultErrorCode = (typeof VaultErrorCode)[keyof typeof VaultErrorCode]
/** Connect a user-owned Boat account. The gateway validates the token and its release worker image, configures its dedicated agent environment, then encrypts the token in the unlocked vault. Does not authenticate a model subscription. */
export interface BoatConnectParams {
  /** Boat infrastructure token. Never returned or logged. */
  token: string
}
/** Typed Boat connection refusals. boat_sign_in_unavailable: this build names no Boat OAuth app, so boat.signIn is not offered; a pasted token still is. Worker unavailable requires a matching Nessa release image; environment blocks credentials requires allowing connected agents in the dedicated Boat environment. No code or diagnostic contains credential values. */
export const BoatErrorCode = {
  VaultLocked: "vault_locked",
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
  BoatResourceMissing: "boat_resource_missing",
  BoatUnreachable: "boat_unreachable",
  BoatEnvironmentBlocksCredentials: "boat_environment_blocks_credentials",
  BoatSignInUnavailable: "boat_sign_in_unavailable",
} as const
export type BoatErrorCode = (typeof BoatErrorCode)[keyof typeof BoatErrorCode]
/** Secret-free saved Boat connection state. Connected means validation succeeded when saved; it does not attest a current model turn or revoke credentials in existing VMs. */
export interface BoatStatus {
  /** Locked when the vault cannot be read, disconnected when no connection is saved, or connected after validation and encrypted persistence. */
  state: "locked" | "disconnected" | "connected"
  /** The dedicated Boat environment saved with this connection; present only while connected. */
  environment?: string
  /** The release-owned shared worker image saved with this connection; present only while connected. */
  image?: string
  /** How the saved connection was made: Sign in with Boat, whose access token the gateway renews itself, or a pasted API token. Present only while connected. */
  via?: "signIn" | "token"
  /** The Boat account Sign in with Boat signed in as; present only while connected via signIn. */
  login?: string
  /** Whether boat.signIn is offered: this build names a Boat OAuth app. */
  signInAvailable?: boolean
  /** The Sign in with Boat in progress, or the one that last failed; absent when none is running and none failed. */
  signIn?: BoatSignInState
}
/** Where the gateway's Sign in with Boat stands. boat.signIn starts one (ending any earlier one): the gateway listens on this machine's loopback for Boat's redirect, exchanges the code with PKCE, reads the account, validates and saves the connection like boat.connect, and renews the one-hour access token itself from then on. boat.cancelSignIn stops waiting. */
export interface BoatSignInState {
  /** Waiting for the browser to come back from Boat, or the last sign-in ended without a connection. Absent (no signIn) when no sign-in is running and none failed. */
  state: "waiting" | "failed"
  /** While waiting: the Boat page where the person approves Nessa. Holds no secret: the code it leads to is useless without the verifier the gateway keeps. */
  url?: string
  /** When failed: denied (the person chose Cancel on Boat), expired (no answer in 10 minutes), rejected (the redirect was not Boat's), boat_unreachable (Boat refused or did not answer the code exchange), or a BoatErrorCode from saving the connection. */
  cause?: string
}
/** Connect a user-owned Agent37 workspace. The gateway makes this install's SSH key, registers it with the workspace, checks the release's pinned runtime template, then encrypts the key, the SSH key and the template in the unlocked vault. */
export interface Agent37ConnectParams {
  /** Agent37 workspace API key (sk_live_...). Never returned or logged. */
  key: string
}
/** Typed Agent37 connection refusals. Not configured: no workspace is saved. Unavailable: the key was refused, the wallet or instance limit does not allow it, or the release's runtime template is not published there. No code or diagnostic contains credential values. */
export const Agent37ErrorCode = {
  VaultLocked: "vault_locked",
  Agent37NotConnected: "agent37_not_connected",
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
  Agent37ResourceMissing: "agent37_resource_missing",
  Agent37Unreachable: "agent37_unreachable",
  Agent37Unavailable: "agent37_unavailable",
} as const
export type Agent37ErrorCode = (typeof Agent37ErrorCode)[keyof typeof Agent37ErrorCode]
/** Secret-free saved Agent37 connection state. Connected means validation succeeded when saved. */
export interface Agent37Status {
  /** Locked when the vault cannot be read, disconnected when no workspace is saved, or connected after validation and encrypted persistence. */
  state: "locked" | "disconnected" | "connected"
  /** The pinned runtime template release new VMs are made from; present only while connected. */
  template?: string
}
/** A cloud that makes thread VMs. */
export const Cloud = { Boat: "boat", Agent37: "agent37" } as const
export type Cloud = (typeof Cloud)[keyof typeof Cloud]
/** Make new thread VMs on this cloud, which must be connected. A thread whose VM exists stays on the cloud it was made on. */
export interface BoxesSetProviderParams {
  cloud: Cloud
}
/** Typed refusals of the cloud choice. Not configured: the cloud chosen has no saved connection. Storage unavailable: the choice, or its record, could not be read or kept. */
export const CloudErrorCode = {
  VaultLocked: "vault_locked",
  BoxProviderNotConnected: "box_provider_not_connected",
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
} as const
export type CloudErrorCode = (typeof CloudErrorCode)[keyof typeof CloudErrorCode]
/** The cloud new thread VMs are made on. */
export interface CloudChoice {
  /** The cloud chosen for new thread VMs. */
  cloud: Cloud
}
/** A usual place on a computer. */
export const MachinePlaceKind = {
  Home: "home",
  Desktop: "desktop",
  Documents: "documents",
  Downloads: "downloads",
} as const
export type MachinePlaceKind = (typeof MachinePlaceKind)[keyof typeof MachinePlaceKind]
/** A usual place on this computer. */
export interface MachinePlace {
  /** Which one it is. */
  kind: MachinePlaceKind
  /** The folder's name. */
  name: string
  /** The folder, as a whole path. */
  path: string
}
/** The usual places of this computer. */
export interface MachineFoldersListPlacesResult {
  /** The home folder first, then the ones that are there. */
  items: MachinePlace[]
}
/** What a name in a folder is. */
export const MachineEntryKind = { Folder: "folder", File: "file" } as const
export type MachineEntryKind = (typeof MachineEntryKind)[keyof typeof MachineEntryKind]
/** One name in a folder of this computer. */
export interface MachineEntry {
  /** The name. */
  name: string
  /** Where it is, as a whole path. */
  path: string
  /** What it is. A link is what it leads to. */
  kind: MachineEntryKind
  /** True for a folder that git keeps. */
  repository: boolean
  /** When it was last changed, in milliseconds since 1970. Absent when the computer doesn't say. */
  changedAtMs?: number
}
/** List what is in a folder of this computer (machineFolders.list). Only for who may administer it. */
export interface MachineFoldersListParams {
  /** The folder, as a whole path. */
  path: string
  /** The previous page's next. Omit for the first page. */
  after?: string
}
/** One page of what is in a folder. */
export interface MachineFoldersListResult {
  /** The folder, as a whole path. */
  path: string
  /** Its folders and files by name, without those that begin with a dot. */
  items: MachineEntry[]
  /** Send as after to read the next page. Absent at the end. */
  next?: string
}
/** Look for a name below a folder of this computer (machineFolders.search). Only for who may administer it. */
export interface MachineFoldersSearchParams {
  /** Where to look, as a whole path. */
  path: string
  /** Part of the name, in any case. */
  words: string
}
/** The names found below a folder, the nearest first. */
export interface MachineFoldersSearchResult {
  /** The folders and files found. */
  items: MachineEntry[]
  /** True when there may be more than was found in time. */
  truncated: boolean
}
/** Make a folder on this computer (machineFolders.create). Only for who may administer it. */
export interface MachineFoldersCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The folder to make it in, as a whole path. */
  path: string
  /** The new folder's name. */
  name: string
}
/** Why a folder of this computer could not be listed or made. path_not_found: there is no such folder. not_a_folder: the path is a file. folder_denied: the computer doesn't let Nessa in. folder_exists: something there has the name. folder_name_refused: a folder can't have the name. */
export const MachineFolderErrorCode = {
  PathNotFound: "path_not_found",
  NotAFolder: "not_a_folder",
  FolderDenied: "folder_denied",
  FolderExists: "folder_exists",
  FolderNameRefused: "folder_name_refused",
} as const
export type MachineFolderErrorCode =
  (typeof MachineFolderErrorCode)[keyof typeof MachineFolderErrorCode]
/** Typed refusals of the AWS setup and sign-in methods. Unavailable: this gateway does not offer the setup. Not open: no setup is open. Moved on: the press named a setup or an attempt that is over. Signed out: the profile signs in with the browser and has to be signed in again. Denied, unavailable and stuck say why opening the profile's AWS clients or reading the release failed. Region unknown: Nessa cannot sign in through that region. No browser sign-in: the profile gets its keys another way. Sign-in not open and moved on: no sign-in was started, or the press named one that is over or something that was not shown. Audit unavailable: the record of who asked could not be kept, so nothing was asked for or its record is missing. */
export const AwsSetupErrorCode = {
  InvalidRequest: "invalid_request",
  NotSupported: "not_supported",
  AwsSetupNotOpen: "aws_setup_not_open",
  AwsSetupMovedOn: "aws_setup_moved_on",
  AwsProfileUnknown: "aws_profile_unknown",
  AwsRegionNeeded: "aws_region_needed",
  AwsSignedOut: "aws_signed_out",
  AwsDenied: "aws_denied",
  AwsUnavailable: "aws_unavailable",
  AwsStackStuck: "aws_stack_stuck",
  AwsRegionUnknown: "aws_region_unknown",
  AwsNoBrowserSignIn: "aws_no_browser_sign_in",
  AwsSignInNotOpen: "aws_sign_in_not_open",
  AwsSignInMovedOn: "aws_sign_in_moved_on",
  AuditUnavailable: "audit_unavailable",
} as const
export type AwsSetupErrorCode = (typeof AwsSetupErrorCode)[keyof typeof AwsSetupErrorCode]
/** How an AWS profile gets its keys. */
export const AwsProfileKind = {
  Console: "console",
  Keys: "keys",
  SingleSignOn: "singleSignOn",
  AssumedRole: "assumedRole",
  Process: "process",
  Other: "other",
} as const
export type AwsProfileKind = (typeof AwsProfileKind)[keyof typeof AwsProfileKind]
/** One AWS profile found on this computer. */
export interface AwsProfile {
  /** Profile name as the AWS files spell it. */
  name: string
  /** Region the profile names, when it names one. */
  region?: string
  /** How the profile gets its keys. */
  kind: AwsProfileKind
  /** The AWS account the profile signs in to, for a profile that signs in with the browser. */
  account?: string
  /** Who the profile signs in as: the user or role name, for a profile that signs in with the browser. */
  identity?: string
}
/** One AWS region. */
export interface AwsRegion {
  /** The region's id. */
  id: string
  /** Where the region is, in words. */
  name: string
}
/** The AWS profiles this computer has. */
export interface AwsSetupListProfilesResult {
  /** Profiles in the AWS config and credentials files, in file order. At most 64. */
  items: AwsProfile[]
  /** True when the files hold more profiles than are listed. */
  truncated: boolean
  /** The AWS regions a person can pick. */
  regions: AwsRegion[]
}
/** Where the AWS team gateway setup stands. */
export const AwsSetupStep = {
  Looking: "looking",
  Foreign: "foreign",
  Offering: "offering",
  Planning: "planning",
  Shown: "shown",
  Executing: "executing",
  Following: "following",
  Protecting: "protecting",
  Verifying: "verifying",
  Removable: "removable",
  Removing: "removing",
  Ready: "ready",
  Undone: "undone",
  NotServing: "notServing",
} as const
export type AwsSetupStep = (typeof AwsSetupStep)[keyof typeof AwsSetupStep]
/** What the setup offers to do to the stack. */
export const AwsSetupOffer = { Create: "create", Update: "update" } as const
export type AwsSetupOffer = (typeof AwsSetupOffer)[keyof typeof AwsSetupOffer]
/** What a change set does to one resource. */
export const AwsChangeAction = { Add: "add", Modify: "modify", Remove: "remove" } as const
export type AwsChangeAction = (typeof AwsChangeAction)[keyof typeof AwsChangeAction]
/** One resource a change set would change. */
export interface AwsChange {
  /** What happens to the resource. */
  action: AwsChangeAction
  /** The resource's name in the template. */
  logicalId: string
  /** The resource's CloudFormation type. */
  kind: string
  /** True when the change replaces the resource instead of changing it in place. */
  replaces: boolean
}
/** Why the setup's last step did not finish. */
export interface AwsSetupTrouble {
  /** Stable code for the kind of trouble. */
  code: string
  /** What AWS or this computer said. */
  message: string
}
/** The AWS team gateway setup as the gateway holds it. */
export interface AwsSetupView {
  /** Names this setup; a press must carry it. */
  setup: number
  /** Names this attempt within the setup; a press must carry it. */
  run: number
  /** The AWS profile the setup uses. */
  profile: string
  /** The AWS region the setup works in. */
  region: string
  /** The Nessa release the setup installs. */
  release: string
  /** Where the setup stands. */
  step: AwsSetupStep
  /** What the setup does, from the offer to its end. Absent when it has none or AWS does not say. */
  offer?: AwsSetupOffer
  /** The form the change set was made from, for a first setup. */
  form?: AwsSetupForm
  /** The changes of the change set being shown or applied. At most 256. */
  changes: AwsChange[]
  /** The resources AWS has begun on, in the order it began. At most 256. */
  made: AwsMade[]
  /** True once AWS began to take the change back. */
  undoing: boolean
  /** True when either list holds more than is listed. */
  truncated: boolean
  /** Why the last step did not finish, when it did not. */
  trouble?: AwsSetupTrouble
}
/** The setup after a request. */
export interface AwsSetupResult {
  /** The setup after the request was taken. */
  setup: AwsSetupView
}
/** The open AWS setup, when there is one. */
export interface AwsSetupGetResult {
  /** The open setup, absent when none is open. */
  setup?: AwsSetupView
}
/** Open a setup for one AWS profile, leaving any earlier one. */
export interface AwsSetupBeginParams {
  /** The AWS profile to use. */
  profile: string
  /** The region to work in when the profile names none or another is wanted. */
  region?: string
}
/** What the admin fills in for a first setup. */
export interface AwsSetupForm {
  /** The name the gateway will answer at. */
  gatewayAddress: string
  /** The first admin's email address. */
  adminEmail: string
  /** The sizes written into the CloudFormation file. */
  sizes: AwsSetupSizes
  /** The company's own sign-in. Absent: the stack makes accounts for the team in AWS. */
  signIn?: AwsSetupSignIn
}
/** A sign-in the company already has, such as Okta or Microsoft Entra. */
export interface AwsSetupSignIn {
  /** The https address of the company's OpenID Connect sign-in. */
  issuer: string
  /** The client id Nessa has there. It has no secret. */
  clientId: string
  /** The name of the enterprise this stack also starts, for several organizations with this sign-in. Absent: it starts none. */
  enterpriseName?: string
}
/** The EC2 instance type the gateway runs on. */
export const AwsGatewaySize = {
  T3Micro: "t3.micro",
  T3Small: "t3.small",
  T3Medium: "t3.medium",
  T3Large: "t3.large",
} as const
export type AwsGatewaySize = (typeof AwsGatewaySize)[keyof typeof AwsGatewaySize]
/** The RDS instance class of the database. */
export const AwsDatabaseSize = {
  DbT4gMicro: "db.t4g.micro",
  DbT4gSmall: "db.t4g.small",
  DbT4gMedium: "db.t4g.medium",
  DbT4gLarge: "db.t4g.large",
} as const
export type AwsDatabaseSize = (typeof AwsDatabaseSize)[keyof typeof AwsDatabaseSize]
/** The sizes an admin picks for a first setup. */
export interface AwsSetupSizes {
  /** The gateway's instance type. */
  gateway: AwsGatewaySize
  /** The database's instance class. */
  database: AwsDatabaseSize
  /** Whether a standby database is kept in a second zone. */
  twoZones: boolean
}
/** Ask for the CloudFormation file a first setup uploads. */
export interface AwsSetupGetTemplateParams {
  /** The sizes to write into the file; absent, it keeps its own. */
  sizes?: AwsSetupSizes
}
/** The CloudFormation file. */
export interface AwsSetupGetTemplateResult {
  /** The CloudFormation file, exactly as it is uploaded. */
  template: string
}
/** Where one resource stands in the change AWS is applying. Stopped: AWS gave up on it because another one failed. Undone: AWS put it back as it was. Kept: AWS left it in the account on purpose when it undid the rest. Not removed: AWS could not take it back. */
export const AwsMadeState = {
  Working: "working",
  Done: "done",
  Failed: "failed",
  Stopped: "stopped",
  Undoing: "undoing",
  Undone: "undone",
  Kept: "kept",
  NotRemoved: "notRemoved",
} as const
export type AwsMadeState = (typeof AwsMadeState)[keyof typeof AwsMadeState]
/** One resource of the change AWS is applying. */
export interface AwsMade {
  /** The resource's name in the CloudFormation file. */
  logicalId: string
  /** The CloudFormation resource type. */
  kind: string
  /** Where it stands. */
  state: AwsMadeState
  /** Why AWS could not make it, in AWS's words, empty when AWS gave none. Kept while AWS takes the change back; absent for one that did not fail. */
  failure?: string
  /** When AWS began, in milliseconds since 1970. */
  beganAtMs: number
  /** When AWS ended, absent while it works. */
  endedAtMs?: number
  /** What AWS said about one it could not take back. */
  reason?: string
}
/** Ask AWS for the change set of what is offered. */
export interface AwsSetupPlanParams {
  /** The setup the window saw. */
  setup: number
  /** The attempt the window saw. */
  run: number
  /** The form, for a first setup. */
  form?: AwsSetupForm
}
/** A press on the setup the window saw. */
export interface AwsSetupPressParams {
  /** The setup the window saw. */
  setup: number
  /** The attempt the window saw. */
  run: number
}
/** Close a setup; AWS keeps whatever it was doing. */
export interface AwsSetupCloseParams {
  /** The setup to close. */
  setup: number
}
/** Ask where the gateway of the open setup answers. */
export interface AwsSetupGetGatewayParams {
  /** The open setup. */
  setup: number
}
/** Where the team gateway answers. */
export interface AwsSetupGetGatewayResult {
  /** The https origin the gateway answers at, absent while the stack names none. */
  origin?: string
  /** The gateway's public address, absent while the stack names none. */
  pointAt?: string
  /** Whether the stack made the name's DNS record. When false, the name must be pointed at pointAt by hand. */
  recorded: boolean
  /** The company's own sign-in the stack uses, absent when it made accounts in AWS. */
  issuer?: string
}
/** Where signing in to AWS stands. */
export const AwsSignInStep = {
  Opening: "opening",
  Waiting: "waiting",
  Finishing: "finishing",
  Account: "account",
  Role: "role",
  Done: "done",
  Failed: "failed",
} as const
export type AwsSignInStep = (typeof AwsSignInStep)[keyof typeof AwsSignInStep]
/** Why signing in to AWS failed. Not recorded: the profile was saved, but the record of it was not. */
export const AwsSignInCause = {
  Cancelled: "cancelled",
  Expired: "expired",
  NotAllowed: "notAllowed",
  Refused: "refused",
  Unreachable: "unreachable",
  UnknownAddress: "unknownAddress",
  NoAccess: "noAccess",
  NotSaved: "notSaved",
  NotRecorded: "notRecorded",
} as const
export type AwsSignInCause = (typeof AwsSignInCause)[keyof typeof AwsSignInCause]
/** One AWS account a company sign-in reaches. */
export interface AwsSignInAccount {
  /** The account's number. */
  id: string
  /** The account's name. */
  name: string
}
/** Signing in to AWS with the browser. */
export interface AwsSignInView {
  /** Names this sign-in; every later press must carry it. */
  attempt: number
  /** Where the sign-in stands. */
  step: AwsSignInStep
  /** The AWS page to open in the browser, while waiting for the person. */
  url?: string
  /** The accounts to choose from. */
  accounts?: AwsSignInAccount[]
  /** True when there are more accounts, or more roles, than are listed. */
  truncated?: boolean
  /** The chosen account, while its role is chosen. */
  account?: AwsSignInAccount
  /** The roles to choose from. */
  roles?: string[]
  /** The AWS profile that is signed in, once done. */
  profile?: string
  /** Why it failed. */
  cause?: AwsSignInCause
}
/** The sign-in after a request. */
export interface AwsSignInResult {
  /** The sign-in as it now stands. */
  signIn: AwsSignInView
}
/** The latest AWS sign-in, when there was one. */
export interface AwsSignInGetResult {
  /** The latest sign-in, absent when none was started. */
  signIn?: AwsSignInView
}
/** Sign in to AWS with the browser, leaving any earlier sign-in. */
export interface AwsSignInBeginParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The region to sign in through and work in. */
  region: string
  /** The company's AWS access portal address. Absent for an AWS account's own sign-in. */
  startUrl?: string
}
/** Sign a profile in again. */
export interface AwsSignInRenewParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The AWS profile to sign in again. */
  profile: string
}
/** Choose an account, or a role in the chosen account. */
export interface AwsSignInAnswerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Names this sign-in; every later press must carry it. */
  attempt: number
  /** The account's number. */
  account: string
  /** The role, when roles are shown. */
  role?: string
}
/** Stop signing in. */
export interface AwsSignInCancelParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Names this sign-in; every later press must carry it. */
  attempt: number
}
/** Where a Cloud Box stands. asking: its cloud was asked for a machine and has not given a clear answer. setting_up: its machine is there and Nessa is installed on it. stopping: its cloud was asked to stop it and has not said that it did. refused: its machine is gone or is not what Nessa asked for (refusedFor says which). removing: it is being removed, and is asked for again until its cloud has nothing left of it. failed: it has no machine, and asking for the box again gets it one. */
export const CloudBoxState = {
  Asking: "asking",
  SettingUp: "setting_up",
  Running: "running",
  Stopping: "stopping",
  Sleeping: "sleeping",
  Refused: "refused",
  Removing: "removing",
  Failed: "failed",
} as const
export type CloudBoxState = (typeof CloudBoxState)[keyof typeof CloudBoxState]
/** Secret-free summary of a persistent cloud gateway VM. */
export interface CloudBoxSummary {
  /** Stable UUID identifying this cloud box. */
  boxId: string
  /** Human-readable display name for this cloud box. */
  name: string
  /** Cloud provider hosting this persistent gateway VM. */
  cloud: Cloud
  /** The cloud's own id for the box's machine, once the cloud gave one. */
  machine?: string
  /** Where the box's gateway was last reached (wss://), once it was set up. */
  url?: string
  /** Where the box stands. */
  state: CloudBoxState
  /** The box may have a machine that runs, and so may cost money. False only when its cloud said that it rests, or that it has none. */
  mayRun: boolean
  /** Why the box's machine is not used. Given only while the box is refused. */
  refusedFor?: CloudBoxRefusedFor
  /** Other machines the cloud has under this box's key, by the cloud's id for them. Each may cost money. Deleting the box deletes them too. */
  extraMachines: string[]
  /** The machine lost the label that names it, so Nessa cannot delete it. It has to be deleted on the cloud's own site. */
  lostItsLabel: boolean
  /** The box was made with a cloud account other than the one connected now, or none is connected. Nothing is asked about it until its own account is connected again. */
  onAnotherAccount: boolean
  /** Unix epoch timestamp in milliseconds when provisioning was requested. */
  createdAtMs: number
  /** Unix epoch timestamp in milliseconds of the latest state transition. */
  updatedAtMs: number
}
/** Why a Cloud Box's machine is not used. gone: its cloud no longer has it. another_machine: its own machine is gone and another one carries its key. not_as_agreed: the machine is not what Nessa asked for; it is kept, because it may hold work. lost_its_label: the machine exists and no longer carries its key, so Nessa can neither use nor delete it. */
export const CloudBoxRefusedFor = {
  Gone: "gone",
  AnotherMachine: "another_machine",
  NotAsAgreed: "not_as_agreed",
  LostItsLabel: "lost_its_label",
} as const
export type CloudBoxRefusedFor =
  (typeof CloudBoxRefusedFor)[keyof typeof CloudBoxRefusedFor]
/** A machine on the person's cloud account that Nessa can't tell whose it is. Nessa never deletes one. */
export interface CloudMachine {
  /** The cloud that has it. */
  cloud: Cloud
  /** The cloud's own id for it. */
  id: string
}
/** Create and bootstrap a persistent cloud gateway VM, or finish the creation of the one the caller already named. */
export interface BoxesCreateParams {
  /** UUID the caller chose for this cloud box. Asking again with the same boxId resumes the same creation (a lost answer, a failed enrollment) instead of making a second VM; a box already admitted answers with a fresh credential. */
  boxId: string
  /** Display name for the new persistent cloud gateway VM. */
  name: string
  /** Connected cloud provider on which to create the VM. */
  cloud: Cloud
}
/** Answer the person's box on a cloud (boxes.ensure): the newest one this gateway holds being made or made is created again under its own id, resuming it or enrolling it again; with none, a new one named Cloud box is made. Nothing is deleted. Answered as boxes.create answers. */
export interface BoxesEnsureParams {
  /** The cloud whose box to find or make. */
  cloud: Cloud
}
/** Identify a persistent cloud gateway VM by its box ID. */
export interface CloudBoxIdParams {
  /** UUID identifying the target cloud box. */
  boxId: string
}
/** Rename a persistent cloud gateway VM. */
export interface BoxesRenameParams {
  /** UUID identifying the cloud box to rename. */
  boxId: string
  /** New display name for the cloud box. */
  name: string
}
/** Every Cloud Box, and what else the connected cloud accounts have. */
export interface BoxesListResult {
  /** Every box, machine and unread cloud is included. */
  complete: true
  /** Every box that has not been removed, whatever became of its machine, ordered by creation time. */
  items: CloudBoxSummary[]
  /** Machines on the connected accounts that belong to nothing Nessa knows, as the last list of each account had them. */
  otherMachines: CloudMachine[]
  /** The connected clouds whose machines could not be listed the last time, or were not listed yet. otherMachines and extraMachines may be old or missing for them. */
  unread: Cloud[]
}
/** Newly created cloud gateway VM summary and one-time enrollment credential. */
export interface CloudBoxCreateResult {
  /** Summary of the newly created cloud gateway VM. */
  cloudBox: CloudBoxSummary
  /** Enrollment credential the box's gateway issued for this answer, so the caller can pair immediately. Never the gateway's owner token. */
  credential: string
}
/** Endpoint returned after waking a persistent cloud gateway VM; which gateway answers there is checked from its own handshake. */
export interface BoxesWakeResult {
  /** UUID of the woken cloud box. */
  boxId: string
  /** Current wss:// endpoint URL, refreshed if rotated on wake. */
  url: string
}
/** Updated persistent cloud gateway VM summary. */
export interface CloudBoxResult {
  /** Updated cloud box summary. */
  cloudBox: CloudBoxSummary
}
/** What became of a Cloud Box that was asked to be deleted. */
export interface BoxesDeleteResult {
  /** UUID of the deleted cloud box. */
  boxId: string
  /** True once the box's cloud answered that it has nothing left of the box. False while the box is still being removed: it stays on the list as removing, and Nessa asks again by itself. */
  deleted: boolean
}
/** Take a box off the list without touching its machine. Only for a box whose own cloud account is not the one connected (box_on_this_account otherwise). */
export interface BoxesRemoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** UUID of the box to take off the list. */
  boxId: string
}
/** The box is off the list. Its machine was not touched and may still cost money on the account it was made with. */
export interface BoxesRemoveResult {
  /** The requestId that was sent. */
  requestId: string
  /** UUID of the box. */
  boxId: string
}
/** Typed refusal codes for persistent cloud gateway VM lifecycle operations. box_in_use: boxes.delete named a box some project's new sessions start on (projects.setHome); nothing was deleted. box_stopping: the box was asked to stop and its cloud does not yet say whether it did; asking again shortly settles it. box_still_running: its cloud did not stop it. box_being_removed: the box is being removed and can only go. box_on_another_account: the box was made with another account of its cloud; nothing was asked about it. box_on_this_account: boxes.remove named a box whose own account is connected; boxes.delete removes it. box_not_offered: the cloud cannot make such a box. box_not_running: the box's machine does not run yet. box_held: the machine is being moved. box_sign_in_refused: the cloud no longer accepts the saved sign-in. box_no_funds: the cloud account has no money or room left for this. box_account_not_ready: the cloud account is not ready to make boxes. box_no_clear_answer: the cloud did not answer clearly, so a machine may exist; asking again with the same box id never makes a second one. box_several_machines: the cloud has more than one machine for this box. box_still_being_set_up: the machine is not finished yet. box_admission_refused: the machine is not what Nessa asked for. box_machine_gone: the cloud no longer has the machine. box_another_machine: the box's own machine is gone and another one carries its key. box_lost_its_label: the box's machine exists and no longer carries its key. box_image_missing: the cloud no longer has the system Nessa starts boxes from. box_no_release: Nessa could not get a published release of itself to set a new box up with, so it asked its cloud for no machine. box_bootstrap_failed: the box has its machine, and setting Nessa up on it failed. Whether anything changed is said by the refusal's applied field, never by its code. */
export const CloudBoxErrorCode = {
  InvalidRequest: "invalid_request",
  VaultLocked: "vault_locked",
  BoxProviderNotConnected: "box_provider_not_connected",
  BoxNotFound: "box_not_found",
  BoxExists: "box_exists",
  BoxNotActive: "box_not_active",
  BoxActiveWork: "box_active_work",
  BoxInUse: "box_in_use",
  BoxStopping: "box_stopping",
  BoxStillRunning: "box_still_running",
  BoxBeingRemoved: "box_being_removed",
  BoxOnAnotherAccount: "box_on_another_account",
  BoxOnThisAccount: "box_on_this_account",
  BoxNotOffered: "box_not_offered",
  BoxNotRunning: "box_not_running",
  BoxHeld: "box_held",
  BoxSignInRefused: "box_sign_in_refused",
  BoxNoFunds: "box_no_funds",
  BoxAccountNotReady: "box_account_not_ready",
  BoxNoClearAnswer: "box_no_clear_answer",
  BoxSeveralMachines: "box_several_machines",
  BoxStillBeingSetUp: "box_still_being_set_up",
  BoxAdmissionRefused: "box_admission_refused",
  BoxMachineGone: "box_machine_gone",
  BoxAnotherMachine: "box_another_machine",
  BoxLostItsLabel: "box_lost_its_label",
  BoxImageMissing: "box_image_missing",
  BoxNoRelease: "box_no_release",
  BoxBootstrapFailed: "box_bootstrap_failed",
  Unavailable: "unavailable",
} as const
export type CloudBoxErrorCode = (typeof CloudBoxErrorCode)[keyof typeof CloudBoxErrorCode]
/** Disable automatic stop or stop after a positive duration, including active work. */
export const VmLifetimeMode = { Never: "never", After: "after" } as const
export type VmLifetimeMode = (typeof VmLifetimeMode)[keyof typeof VmLifetimeMode]
/** Positive whole seconds representable by the Boat provider. */
export type VmLifetimeSeconds = number
/** Use the default (or reset the global initial choice), disable auto-stop, or choose a finite lifetime. */
export const BoatRuntimeSelection = {
  Default: "default",
  Never: "never",
  After: "after",
} as const
export type BoatRuntimeSelection =
  (typeof BoatRuntimeSelection)[keyof typeof BoatRuntimeSelection]
/** A gateway on another machine this gateway keeps, added with `nessa host add <ssh-name>`. Its credential stays in this gateway's vault; only remoteGateways.getCredential reads it. */
export interface RemoteGateway {
  /** This laptop's id for the registration. */
  remoteGatewayId: string
  /** The host as the person's ssh config names it (what `nessa host add` was given). */
  sshAlias: string
  /** The remote gateway's id, as its ready reply names it. Pinned when the host was added. */
  gatewayId: string
  /** The remote gateway's build, from its ready reply when it was last added or updated. */
  buildVersion: string
  /** The loopback port the desktop app holds for this gateway's listener, kept across restarts. */
  localPort: number
  /** Unix seconds when the host was first added. */
  addedAtSeconds: number
}
/** Result of remoteGateways.list. */
export interface RemoteGatewaysListResult {
  /** Every remote gateway this gateway keeps. */
  items: RemoteGateway[]
}
/** Notice that this gateway's remote gateways list changed (remoteGateways.listChanged). Sent to a connection that has called remoteGateways.list. */
export interface RemoteGatewaysChanged {}
/** Why the gateway refused a remote gateway method. vault_locked: the vault keeps the list, and it is locked. wrong_gateway: another remote with that SSH alias is kept, and it is a different gateway. remote_exists: this remote is already kept. remote_not_found: no remote with that id. remote_limit_reached: this gateway keeps as many remotes as it may. remote_no_port: no local port is free for the connection. audit_unavailable: the record of the change could not be kept, so the change was taken back. */
export const RemoteErrorCode = {
  VaultLocked: "vault_locked",
  WrongGateway: "wrong_gateway",
  RemoteExists: "remote_exists",
  RemoteNotFound: "remote_not_found",
  RemoteLimitReached: "remote_limit_reached",
  RemoteNoPort: "remote_no_port",
  AuditUnavailable: "audit_unavailable",
} as const
export type RemoteErrorCode = (typeof RemoteErrorCode)[keyof typeof RemoteErrorCode]
/** Wire input for remoteGateways.add: register a gateway `nessa host add` installed and checked. The same ssh host and gateway again updates its build and credential and keeps its id and port; the same host with another gateway is refused wrong_gateway (a reinstalled host: remove it, then add it). */
export interface RemoteGatewaysAddParams {
  /** The host as the person's ssh config names it (what `nessa host add` was given). */
  sshAlias: string
  /** The remote gateway's id, as its ready reply names it. Pinned when the host was added. */
  gatewayId: string
  /** The remote gateway's build, from its ready reply when it was last added or updated. */
  buildVersion: string
  /** The credential the remote gateway minted for this laptop and accepted in its ready reply. Kept in the vault, never shown. */
  credential: string
}
/** Wire input for remoteGateways.remove and remoteGateways.getCredential: the registration, by its id. */
export interface RemoteIdParams {
  /** This laptop's id for the registration. */
  remoteGatewayId: string
}
/** Result of remoteGateways.getCredential: the credential for one remote gateway, for Nessa's own clients to connect with. */
export interface RemoteGatewaysGetCredentialResult {
  /** This laptop's id for the registration. */
  remoteGatewayId: string
  /** The bearer credential the remote gateway accepts from this laptop. */
  credential: string
}
export interface BudgetChangeResult {
  revision: number
}
/** Why the gateway refused a budget or usage method. The refusal's outcome says whether anything may have changed. invalid_request: malformed scope, period, amount or date. revision_moved: limits moved past the revision the change named (details: RevisionConflictDetails). budget_subject_not_found: no live team or active person of the organization has that id. budget_limit_reached: the organization already has 1024 limits. unavailable: the ledger scope could not be read or written. usage_window_too_long: to is more than 366 days after from. */
export const BudgetErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  BudgetSubjectNotFound: "budget_subject_not_found",
  BudgetLimitReached: "budget_limit_reached",
  Unavailable: "unavailable",
  UsageWindowTooLong: "usage_window_too_long",
} as const
export type BudgetErrorCode = (typeof BudgetErrorCode)[keyof typeof BudgetErrorCode]
export interface BudgetLimitView {
  scope: BudgetScopeRef
  period: BudgetPeriod
  limitMicros: CostMicros
  spentMicros: CostMicros
  /** Worst case of requests in flight now. */
  reservedMicros: CostMicros
  periodEndMs: number
  setBy?: string
  setAtMs?: number
  /** The limits' revision when this limit was last set. */
  revision: number
}
/** Request one page of the organization's cost limits. */
export interface BudgetsListParams {
  /** The previous page's next cursor. Omit for the first page. */
  after?: string
}
/** One page of the organization's cost limits. */
export interface BudgetsListResult {
  /** The limits' revision; every change names it. */
  revision: number
  items: BudgetLimitView[]
  /** Send as after to read the next page. Absent on the last page. */
  next?: string
}
export interface BudgetsDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The revision budgets.list last read; any other is refused revision_moved. */
  ifRevision: number
  scope: BudgetScopeRef
  period: BudgetPeriod
}
/** Whose spend a limit caps. organization: every model request of the organization, whoever pays. team: requests of turns in chats the team owned directly when the turn started, whichever key pays. person: requests of turns the person started, whichever team pays. */
export interface BudgetScopeRef {
  kind: "organization" | "team" | "person"
  /** The team's group id or the person's principal id; absent for organization. */
  id?: string
}
/** Set how much one scope may spend in each period, in place of the limit it had. */
export interface BudgetsSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The revision budgets.list last read; any other is refused revision_moved. */
  ifRevision: number
  /** Whose spend the limit caps. */
  scope: BudgetScopeRef
  /** How often the spend counts from zero again. */
  period: BudgetPeriod
  /** The most the scope may spend in one period. */
  limitMicros: CostMicros
}
/** US dollars times 1,000,000, from the gateway's price table. */
export type CostMicros = number
/** A saved model account change. */
export interface ModelAccountChangeResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether anything changed. */
  applied: boolean
  /** The model accounts revision that saved it. */
  revision: number
}
/** Remove a group's provider key. A running turn whose payer is this account fails its next model request with model_account_key_removed; it never moves to another payer. */
export interface ModelKeysDeleteParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As modelKeys.list. */
  ifRevision: number
  /** A group of the caller's organization, or a deleted one, so a key left behind can be removed; the root group is the organization itself. */
  groupId: string
  provider: ModelProviderName
}
/** Why the gateway refused a model account method. The refusal's outcome says whether anything may have changed. model_key_rejected: the provider refused the key on the probe. model_provider_unanswered: the provider did not answer the probe; try again. revision_moved: the modelKeys.list revision moved (details: RevisionConflictDetails). */
export const ModelAccountErrorCode = {
  InvalidRequest: "invalid_request",
  RevisionMoved: "revision_moved",
  GroupNotFound: "group_not_found",
  ModelKeyRejected: "model_key_rejected",
  ModelProviderUnanswered: "model_provider_unanswered",
  Unavailable: "unavailable",
} as const
export type ModelAccountErrorCode =
  (typeof ModelAccountErrorCode)[keyof typeof ModelAccountErrorCode]
/** Name one group's model account; the root group is the organization's. Organization admins only. */
export interface ModelKeysListParams {
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId: string
}
/** Set or replace a group's provider key. The gateway probes the provider once with it before saving. Running turns keep their payer; a replaced key is used from the next request. */
export interface ModelKeysSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** As modelKeys.list. */
  ifRevision: number
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId: string
  provider: ModelProviderName
  /** The provider API key. Never echoed, logged or returned. */
  apiKey: string
}
/** One group's model account: which providers it holds a key for. A key is never returned. A team chat is billed to its owning group's account when that account has a key for the agent's provider, otherwise to the organization's; which one is fixed in the turn record when the turn starts. Cost limits are budget.* (organization admins). */
export interface ModelAccountView {
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId: string
  /** The model accounts revision this was read at. */
  revision: number
  /** Providers this account holds a key for. */
  items: ModelProviderName[]
  /** True when this is a team account with no key for a provider the organization holds a key for, so that provider's turns are billed to the organization. */
  fallsBackToOrganization: boolean
}
/** The provider wire the key is for: Anthropic Messages (Claude) or OpenAI Responses (Codex). */
export const ModelProviderName = { Anthropic: "anthropic", Openai: "openai" } as const
export type ModelProviderName = (typeof ModelProviderName)[keyof typeof ModelProviderName]
/** Page through the organization's model usage ledger, oldest admission first. A request still in flight holds back every row admitted after it, so no row is skipped: a page with rows then carries a cursor even when it is short, and the held-back rows appear after that cursor (or after the cursor you sent, if the page was empty) once the request ends. Organization admins only (grant usage.read). */
export interface UsageListModelRequestsParams {
  /** Rows written at or after this instant. */
  sinceMs?: number
  /** A live group of the caller's organization; the root group is the organization itself. */
  groupId?: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId?: string
  /** The cursor the previous page returned. */
  after?: string
  /** At most this many rows; default 100. */
  limit?: number
}
/** Result of usage.listModelRequests. */
export interface UsageListModelRequestsResult {
  items: ModelUsageRow[]
  /** Absent on the last page. */
  next?: string
}
/** settled: the provider reported usage; costMicros is the price of it. forfeit: the request was forwarded and no usage arrived (stream cut, proxy crash); costMicros is the reservation, an upper bound. refused_budget: a cost limit had no room; not forwarded, cost 0. refused_key_removed: the payer's key was removed after the turn started; not forwarded, cost 0. provider_refused: the provider answered 4xx or 5xx before any stream; cost 0. */
export const ModelUsageOutcome = {
  Settled: "settled",
  Forfeit: "forfeit",
  RefusedBudget: "refused_budget",
  RefusedKeyRemoved: "refused_key_removed",
  ProviderRefused: "provider_refused",
} as const
export type ModelUsageOutcome = (typeof ModelUsageOutcome)[keyof typeof ModelUsageOutcome]
/** One model request that reached the egress with a valid turn token: the egress ledger row, written only by the egress, once per upstream request (key: requestId), and kept when usage arrives after the turn ended, the leader changed or the deployment was restored. Every attribution field was fixed when the turn started. */
export interface ModelUsageRow {
  /** The egress's own UUIDv7 for this upstream request; never the agent's. */
  requestId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The turn (execution) the token was minted for. */
  turnId: string
  /** The leader epoch of the run the token was minted for. */
  runEpoch: number
  /** The deployment store incarnation the token was minted under. */
  storeIncarnation: string
  /** The provider's own id for the request (Anthropic request-id, OpenAI x-request-id). Absent when the provider sent none (refused before forwarding) or sent one longer than 256 bytes. */
  providerRequestId?: string
  /** The group that owned the session when the turn started. Hosted gateways refuse person-owned sessions (owner_required), so every row has one. */
  owningGroupId: string
  /** The person the turn is attributed to (plan contract 19). */
  initiatorId: string
  /** TurnOrigin::kind() of the turn (nessa-session turn_origins.rs). A successor turn is resumed and keeps its predecessor's attribution. */
  originKind:
    | "person"
    | "grant"
    | "agent"
    | "resumed"
    | "continued"
    | "event"
    | "autoPick"
    | "decisionHelper"
    | "plugin"
    | "internal"
  /** Whose key paid: the owning team's, or the organization's. */
  payerKind: "team" | "organization"
  /** The paying group's id; the root group for the organization. */
  payerId: string
  /** True when the owning team had no key for this provider and the organization paid. */
  payerFallback: boolean
  provider: ModelProviderName
  /** The model the request named, cut to 256 bytes. Absent when the request named none (a body the egress could not read, refused before forwarding). */
  model?: string
  /** Absent unless outcome is settled. */
  usage?: ModelUsageTokens
  /** Cost in millionths of a US dollar from the price table named by priceVersion. */
  costMicros: number
  /** The reservation W the request was admitted with (0 when refused). */
  reservedMicros: number
  /** The catalog/model-prices.json version the cost was computed with. */
  priceVersion: string
  outcome: ModelUsageOutcome
  /** When the egress store admitted the request, on the store's clock. The request counts in the cost-limit period this instant falls in. */
  admittedAtMs: number
  /** When the row was settled, on the store's clock. Absent while the request is in flight. */
  settledAtMs?: number
}
/** Provider-reported usage of one request, as the provider counted it. */
export interface ModelUsageTokens {
  /** Input tokens billed at the uncached input rate. Disjoint from every cache bucket. */
  uncachedInput: number
  /** Output tokens, reasoning included. */
  output: number
  /** Reasoning tokens (a part of output). */
  reasoning: number
  /** Input tokens read from the prompt cache. */
  cacheRead: number
  /** Input tokens written to the cache with a 5-minute lifetime. */
  cacheWrite5m: number
  /** Input tokens written to the cache with a 30-minute lifetime. */
  cacheWrite30m: number
  /** Input tokens written to the cache with a 1-hour lifetime. */
  cacheWrite1h: number
  /** Input tokens written to the cache with a 12-hour lifetime. */
  cacheWrite12h: number
  /** Input tokens whose bucket the provider did not report, priced at the unsplitCeiling rate. */
  unsplitInput: number
  /** The costliest bucket the unsplit tokens could be in. Present exactly when unsplitInput is above 0. */
  unsplitCeiling?:
    "uncached" | "cacheWrite5m" | "cacheWrite30m" | "cacheWrite1h" | "cacheWrite12h"
  /** Provider-side tool uses billed per use, such as web search. */
  serverToolUses: number
}
/** One subject's spend and work in the window. A person's cost is what turns they started cost, though their team paid; a team's is what its chats cost; issues an agent opened count under the owning team, not a person. */
export interface UsageRow {
  subject: BudgetScopeRef
  costMicros: CostMicros
  requests: number
  /** Turns with at least one model request. */
  turns: number
  /** Chats with at least one model request in the window. */
  sessionsActive: number
  sessionsCreated: number
  issuesCreated: number
  /** Moves to done or canceled in the window. */
  issuesClosed: number
}
/** Ask what model requests cost in a span of days, for each organization, team or person. */
export interface UsageGetSummaryParams {
  /** The first UTC day counted. */
  from: string
  /** Exclusive. At most 366 days after from. */
  to: string
  /** What each row stands for. */
  by: "organization" | "team" | "person"
  /** With by=person: only turns of chats this team owns. */
  teamId?: string
  /** The next value of the previous page; absent for the first page. */
  after?: string
}
/** What model requests cost in the days asked for, one page of rows at a time. */
export interface UsageGetSummaryResult {
  /** The first UTC day counted, as asked for. */
  from: string
  /** The first UTC day after those counted, as asked for. */
  to: string
  /** Every request settled by this instant is counted; requests still in flight are not. */
  asOfMs: number
  /** The last UTC day checked against the provider's own usage report, or null. */
  reconciledThrough: string | null
  /** Provider-reported spend no ledger row explains, organization level only. */
  unattributedMicros?: CostMicros
  /** One row for each subject with something to count. */
  rows: UsageRow[]
  /** Everything counted, on every page. */
  total: UsageRow
  /** Present when more rows follow: pass it as cursor to read them. Absent on the last page. */
  next?: string
}
/** Whether a simulator is on, as Apple's Simulator says. */
export const SimulatorPower = {
  Off: "off",
  Starting: "starting",
  On: "on",
  Stopping: "stopping",
} as const
export type SimulatorPower = (typeof SimulatorPower)[keyof typeof SimulatorPower]
/** What this computer lacks for simulators. mac: simulators run only on a Mac. silicon: Xcode is not there, and the one Apple offers needs a Mac with Apple silicon. macos: Xcode is not there, and the one Apple offers needs a newer macOS. xcode: Xcode is not installed. xcode_opened: Xcode must be opened once, where the person agrees to Apple's terms. system: there is no iOS to run. phone: there is no simulator. node: Node.js, which runs serve-sim, is not installed; the person installs it. helper: serve-sim, which reads the screen and does input, is not installed. */
export const SimulatorsMissing = {
  Mac: "mac",
  Silicon: "silicon",
  Macos: "macos",
  Xcode: "xcode",
  XcodeOpened: "xcode_opened",
  System: "system",
  Phone: "phone",
  Node: "node",
  Helper: "helper",
} as const
export type SimulatorsMissing = (typeof SimulatorsMissing)[keyof typeof SimulatorsMissing]
/** What Nessa can install itself. system: iOS, which Apple's Xcode downloads; it is several gigabytes. phone: one simulator, of the newest iPhone. helper: serve-sim. */
export const SimulatorsPart = {
  System: "system",
  Phone: "phone",
  Helper: "helper",
} as const
export type SimulatorsPart = (typeof SimulatorsPart)[keyof typeof SimulatorsPart]
/** An install that runs, or the last one when it failed or when how it ended could not be recorded. */
export interface SimulatorsInstall {
  /** What is installed. */
  part: SimulatorsPart
  /** How far it is. Absent until that is known. */
  percent?: number
  /** Why it failed. Absent while it runs. At most 600 characters. */
  failed?: string
}
/** Begin installing what is missing (simulators.install). */
export interface SimulatorsInstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** What to install: the first thing missing. When it is not missing nothing is done. */
  part: SimulatorsPart
}
/** End the install that runs (simulators.cancelInstall). It answers once the install has ended and that is recorded. One that was done before it could be ended stays installed, which the list shows. */
export interface SimulatorsCancelInstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Attached to a refusal coded simulators_not_ready. */
export interface SimulatorsNotReadyDetails {
  /** The first thing missing. */
  missing: SimulatorsMissing
}
/** Attached to a refusal coded simulator_failed. */
export interface SimulatorFailedDetails {
  /** Why, in the words of Apple's Simulator or of the helper. At most 600 characters. */
  reason: string
}
/** Why a simulator method did not do what was asked. simulators_not_ready: this computer lacks something; details say what. simulator_not_found: no such simulator. simulator_off: start it first. simulator_stopped: it was stopped while this was waiting or running. simulator_element_gone: the element is no longer on the screen, so nothing was touched; read the screen again. simulator_touch_off: Apple's Device Hub has switched off touch and keys on it, so the phone took nothing, though a paste may already be on its clipboard; simulators.repair switches them on again and closes the open apps, and answers this when something switched them off again at once. simulator_failed: Apple's Simulator or the helper failed; details say why. */
export const SimulatorErrorCode = {
  SimulatorsNotReady: "simulators_not_ready",
  SimulatorNotFound: "simulator_not_found",
  SimulatorOff: "simulator_off",
  SimulatorStopped: "simulator_stopped",
  SimulatorElementGone: "simulator_element_gone",
  SimulatorTouchOff: "simulator_touch_off",
  SimulatorFailed: "simulator_failed",
} as const
export type SimulatorErrorCode =
  (typeof SimulatorErrorCode)[keyof typeof SimulatorErrorCode]
/** One iPhone or iPad that Apple's Simulator has on this computer. */
export interface Simulator {
  /** Its id, as Apple's Simulator gives it. */
  simulatorId: string
  /** Its name, such as iPhone 17. */
  name: string
  /** The system it runs, such as iOS 26.2. */
  system: string
  /** Whether it is on. */
  power: SimulatorPower
  /** Which phone or tablet it is. Left out when Apple’s files don’t say. */
  model?: SimulatorModel
}
/** Which of Apple’s phones or tablets a simulator is. */
export interface SimulatorModel {
  /** Apple’s name for it, such as iPhone 17, whatever the simulator itself is called. */
  name: string
  /** How many pixels its screen is wide, held upright. For one that folds, the screen on its outside. */
  width: number
  /** How many pixels that screen is high. */
  height: number
  /** Whether it has a hinge, and a second screen inside. */
  folds: boolean
}
/** The iOS simulators on this computer (simulators.list): those that are on first, then the newest system. */
export interface Simulators {
  /** The simulators. At most 200. */
  items: Simulator[]
  /** False when some did not fit. */
  complete: boolean
  /** The first thing this computer lacks. Absent when simulators can be used. */
  missing?: SimulatorsMissing
  /** What Nessa is installing, or why it could not. Absent otherwise. */
  install?: SimulatorsInstall
  /** Free space on this computer. There while iOS is missing. */
  freeMegabytes?: number
}
/** One simulator (simulators.getScreen, simulators.getLook, simulators.watch). */
export interface SimulatorParams {
  /** The simulator, from simulators.list. */
  simulatorId: string
}
/** Turn one simulator on or off, or check that it takes touches and mend it when it doesn't (simulators.start, simulators.stop, simulators.repair). */
export interface SimulatorPowerParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
}
/** A place on a simulator's screen, in ten-thousandths of its width and height the way it is turned now. The middle is 5000, 5000. */
export interface SimulatorSpot {
  /** From the left edge, 0, to the right edge, 10000. */
  x: number
  /** From the top edge, 0, to the bottom edge, 10000. */
  y: number
}
/** One thing on a simulator's screen. */
export interface SimulatorElement {
  /** Its name for simulators.tap. It holds until the screen is read again. */
  elementId: string
  /** What it is, such as button. */
  role: string
  /** Its words. Absent when it has none. */
  label?: string
  /** What it holds, such as the text in a field. Absent when it holds nothing. */
  value?: string
  /** Whether it can be used. */
  enabled: boolean
  /** Its left edge, in ten-thousandths of the screen's width. */
  x: number
  /** Its top edge, in ten-thousandths of the screen's height. */
  y: number
  /** Its width, in ten-thousandths of the screen's. */
  width: number
  /** Its height, in ten-thousandths of the screen's. */
  height: number
}
/** What is on a simulator's screen (simulators.getScreen). */
export interface SimulatorScreen {
  /** Its elements, in the order a screen reader goes through them. */
  items: SimulatorElement[]
  /** False when some did not fit. */
  complete: boolean
}
/** A picture of a simulator's screen (simulators.getPicture). */
export interface SimulatorPicture {
  /** How it is encoded. */
  mediaType: "image/jpeg"
  /** The picture, in base64. */
  data: string
}
/** A live feed that is ready to be opened (simulators.watch). */
export interface LiveFeed {
  /** Opens the feed once, within 15 seconds, as the first message on /live. It is a secret. */
  ticket: string
}
/** Touch a simulator's screen (simulators.tap). Exactly one of elementId and spot is given; anything else is refused invalid_request. An element is looked up again right before the touch. */
export interface SimulatorTapParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** An element from the last simulators.getScreen. */
  elementId?: string
  /** A place on the screen. */
  spot?: SimulatorSpot
}
/** Move a finger over a simulator's screen (simulators.drag). */
export interface SimulatorDragParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** Where the finger goes down. */
  from: SimulatorSpot
  /** Where it is lifted. */
  to: SimulatorSpot
  /** How long it takes. Left out, 300. */
  milliseconds?: number
}
/** One step of a finger on a simulator's screen, told while it moves (simulators.touch). */
export interface SimulatorTouchParams {
  /** Names this one step for the caller. What keeps a step from being done twice is its touchId and step. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** Names this finger from when it goes down until it is lifted. Its caller makes it up. */
  touchId: string
  /** 0 puts the finger down, and each step after it has a larger number. A step that is not after the last one, or whose finger is no longer down, does nothing. */
  step: number
  /** Where the finger is now. */
  spot: SimulatorSpot
  /** Whether it is lifted there. A finger nobody tells about for 3 seconds is lifted, and so is one that is down when any other input comes. */
  lifted: boolean
}
/** How far a phone with a hinge is to be open (simulators.fold). */
export interface SimulatorFoldParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** The angle between its two halves: 0 is closed, 180 is open and flat. */
  degrees: number
}
/** How a phone is held: upright, upside down, or with its top to the left or to the right, as Apple names them. */
export const SimulatorOrientation = {
  Portrait: "portrait",
  PortraitUpsideDown: "portrait_upside_down",
  LandscapeLeft: "landscape_left",
  LandscapeRight: "landscape_right",
} as const
export type SimulatorOrientation =
  (typeof SimulatorOrientation)[keyof typeof SimulatorOrientation]
/** How a phone is to be held (simulators.turn). */
export interface SimulatorTurnParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** How it is held after the call. */
  orientation: SimulatorOrientation
}
/** Light or dark, as in the phone’s settings. */
export const SimulatorAppearance = { Light: "light", Dark: "dark" } as const
export type SimulatorAppearance =
  (typeof SimulatorAppearance)[keyof typeof SimulatorAppearance]
/** The size of the text, from the smallest to the largest, as Apple names them. large is what a new phone has. */
export const SimulatorTextSize = {
  ExtraSmall: "extra_small",
  Small: "small",
  Medium: "medium",
  Large: "large",
  ExtraLarge: "extra_large",
  ExtraExtraLarge: "extra_extra_large",
  ExtraExtraExtraLarge: "extra_extra_extra_large",
  AccessibilityMedium: "accessibility_medium",
  AccessibilityLarge: "accessibility_large",
  AccessibilityExtraLarge: "accessibility_extra_large",
  AccessibilityExtraExtraLarge: "accessibility_extra_extra_large",
  AccessibilityExtraExtraExtraLarge: "accessibility_extra_extra_extra_large",
} as const
export type SimulatorTextSize = (typeof SimulatorTextSize)[keyof typeof SimulatorTextSize]
/** How a simulator looks (simulators.getLook). A part the phone doesn’t say is left out. */
export interface SimulatorLook {
  /** Whether it shows its light or its dark side. */
  appearance?: SimulatorAppearance
  /** How large its text is. */
  textSize?: SimulatorTextSize
}
/** How a simulator is to look (simulators.setLook). At least one of the two. */
export interface SimulatorSetLookParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** Whether it shows its light or its dark side. */
  appearance?: SimulatorAppearance
  /** How large its text is. */
  textSize?: SimulatorTextSize
}
/** Put text into the field in use on a simulator (simulators.type). It is pasted, which replaces what the simulator's clipboard held, unless byKeys is true. */
export interface SimulatorTypeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** The text. It is kept in no log and no record. */
  text: string
  /** Press the keys instead, as a person at a keyboard does, for at most 200 letters. What a US keyboard has no key for is pasted. A pasted text can get a space before it from iOS. */
  byKeys?: boolean
}
/** A button of the phone, or a key of its keyboard. side locks and wakes it. delete takes away what is before the cursor. */
export const SimulatorButton = {
  Home: "home",
  Side: "side",
  Delete: "delete",
  Return: "return",
} as const
export type SimulatorButton = (typeof SimulatorButton)[keyof typeof SimulatorButton]
/** Press a button of a simulator (simulators.press). */
export interface SimulatorPressParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The simulator, from simulators.list. */
  simulatorId: string
  /** The button. */
  button: SimulatorButton
}
/** A provider that rents machines. boat is the account signed in for cloud boxes and has no GPUs. */
export const ComputeCloud = { Boat: "boat", Modal: "modal", Lambda: "lambda" } as const
export type ComputeCloud = (typeof ComputeCloud)[keyof typeof ComputeCloud]
/** Attached to a refusal coded compute_account_refused, compute_rejected, compute_unavailable, compute_uncertain or compute_left_running. */
export interface ComputeReasonDetails {
  /** Why, in the provider's own words where it gave any; for compute_left_running, why the start failed and why its machines may still run. At most 600 characters. */
  reason: string
}
/** Why a compute method did not do what was asked. compute_not_configured: this gateway rents no machines. compute_not_connected: no account of that provider is saved. compute_already_connected: disconnect the saved account first. compute_in_use: the account still has machines of Nessa's, or something is starting there, so it cannot be disconnected yet. compute_key_refused, compute_account_refused, compute_quota, compute_no_room, compute_rejected: the provider said no, and nothing was changed. compute_shape_not_offered: the provider has no such machine. compute_out_of_bounds: a size, time or script outside the limits. compute_group_differs, compute_job_differs: the name is in use for something else. compute_not_found: no such group, machine or job. compute_unavailable: nothing was changed; ask again. compute_uncertain: it may have happened; asking the same again is safe for every method but computeGroups.runScript. compute_left_running: the start failed and machines of it may still run; stop the group. compute_unrecorded: the record could not be kept. Nothing new was started; what was asked to end may have ended. compute_storage_unavailable: the vault could not save or delete the account; computeAccounts.list says whether it is saved. vault_locked: unlock Nessa first. */
export const ComputeErrorCode = {
  ComputeNotConfigured: "compute_not_configured",
  ComputeNotConnected: "compute_not_connected",
  ComputeAlreadyConnected: "compute_already_connected",
  ComputeInUse: "compute_in_use",
  ComputeKeyRefused: "compute_key_refused",
  ComputeAccountRefused: "compute_account_refused",
  ComputeQuota: "compute_quota",
  ComputeNoRoom: "compute_no_room",
  ComputeShapeNotOffered: "compute_shape_not_offered",
  ComputeOutOfBounds: "compute_out_of_bounds",
  ComputeGroupDiffers: "compute_group_differs",
  ComputeJobDiffers: "compute_job_differs",
  ComputeRejected: "compute_rejected",
  ComputeNotFound: "compute_not_found",
  ComputeUnavailable: "compute_unavailable",
  ComputeUncertain: "compute_uncertain",
  ComputeLeftRunning: "compute_left_running",
  ComputeUnrecorded: "compute_unrecorded",
  ComputeStorageUnavailable: "compute_storage_unavailable",
  VaultLocked: "vault_locked",
} as const
export type ComputeErrorCode = (typeof ComputeErrorCode)[keyof typeof ComputeErrorCode]
/** Whether a provider's account is connected. The keys are never returned. */
export interface ComputeAccount {
  /** The provider. */
  cloud: ComputeCloud
  /** Whether an account is saved in the gateway's vault. For boat, whether the person is signed in to Boat. */
  connected: boolean
  /** Why Nessa could not end machines whose time is up when it last tried, a minute ago or less. They may still run and cost money. Left out when it could, and when the provider does it itself. */
  sweepProblem?: string
  /** Whether the provider ends a machine when its time is up. When false, only a running, unlocked gateway does, and a machine costs money until then. */
  endsMachinesItself: boolean
}
/** Every provider and whether it is connected (computeAccounts.list, computeAccounts.connect, computeAccounts.disconnect). */
export interface ComputeAccounts {
  /** One entry for each provider. */
  items: ComputeAccount[]
  /** Every provider is included. */
  complete: true
}
/** Check a provider's key and save it in the gateway's vault (computeAccounts.connect). */
export interface ComputeConnectParams {
  /** The provider. */
  cloud: ComputeCloud
  /** Modal's token ID. Left out for Lambda, whose key has no ID. */
  keyId?: string
  /** Modal's token secret, or Lambda's API key. */
  key: string
}
/** Forget a provider's account (computeAccounts.disconnect). Refused with compute_in_use while it has machines of Nessa's. */
export interface ComputeDisconnectParams {
  /** The provider. */
  cloud: ComputeCloud
  /** Forget the account even though the provider refuses its key or the account itself, so that Nessa cannot tell whether machines still run there and cost money. Left out, that is refused with the provider's reason. */
  leaveMachines?: boolean
}
/** Names one provider. */
export interface ComputeCloudParams {
  /** The provider. */
  cloud: ComputeCloud
}
/** A shape of machine a provider rents. */
export interface ComputeOffer {
  /** The name computeGroups.start takes. */
  shape: string
  /** The GPU. Left out for a machine without one. */
  gpu?: string
  /** How many GPUs one machine has. */
  gpus: number
  /** Price of one machine in US cents an hour. Left out when the provider does not say. */
  centsPerHour?: number
  /** Regions with room now. Left out when the provider does not say. */
  regions?: string[]
}
/** What a provider rents now (computeOffers.list). */
export interface ComputeOffers {
  /** The shapes. */
  items: ComputeOffer[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** What a provider publicly asks for one machine of a shape. An estimate: it leaves out taxes, plans and, at modal, the CPU and memory beside a GPU. */
export interface ComputePrice {
  /** The provider. */
  cloud: ComputeCloud
  /** The name computeGroups.start takes. */
  shape: string
  /** The GPU. Left out for a machine without one. */
  gpu?: string
  /** How many GPUs one machine has. */
  gpus: number
  /** Its virtual CPUs, when the provider says. */
  cpus?: number
  /** Its memory in GiB, when the provider says. */
  memoryGib?: number
  /** Millionths of a US dollar an hour for the whole machine. */
  microsPerHour: number
}
/** The public prices Nessa last downloaded, for an estimate before an account is connected (computePrices.list). */
export interface ComputePrices {
  /** The day someone last compared the list with the providers' pages, as YYYY-MM-DD. Left out when there is no list yet. */
  checkedOn?: string
  /** One for each shape. Empty when there is no list yet. */
  items: ComputePrice[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** broken: the machine failed, or Nessa's labels on it cannot be read. It still costs money until it is stopped. */
export const ComputeMachineState = {
  Starting: "starting",
  Ready: "ready",
  Stopping: "stopping",
  Broken: "broken",
} as const
export type ComputeMachineState =
  (typeof ComputeMachineState)[keyof typeof ComputeMachineState]
/** One rented machine. */
export interface ComputeMachine {
  /** Its place in the group, from 0. 65535 when its labels cannot be read. */
  machine: number
  /** The provider's own ID. */
  id: string
  /** Its shape. */
  shape: string
  /** Its region, when known. */
  region?: string
  /** Its state now. */
  state: ComputeMachineState
  /** When its time is up, in Unix seconds. 0 when its labels cannot be read. */
  endsAtSeconds: number
}
/** A group of equal machines, read from the provider. */
export interface ComputeGroup {
  /** Its name. */
  group: string
  /** Whether every machine is ready. */
  ready: boolean
  /** Its machines, in order. */
  machines: ComputeMachine[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** A group without its machines. */
export interface ComputeGroupSummary {
  /** Its name. */
  group: string
  /** How many machines it has. */
  machines: number
  /** Whether every machine is ready. */
  ready: boolean
  /** When the first of them runs out of time, in Unix seconds. */
  endsAtSeconds: number
}
/** The groups that run at a provider (computeGroups.list). */
export interface ComputeGroups {
  /** By name. */
  items: ComputeGroupSummary[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** Names one group. */
export interface ComputeGroupParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
}
/** Start a group of equal machines, whole or not at all (computeGroups.start). Asking the same again answers the same group. It costs the account's money until the group is stopped or its time is up. */
export interface ComputeStartParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** How many machines. */
  size: number
  /** A shape from computeOffers.list. */
  shape: string
  /** A region. Left out, one with room is taken. */
  region?: string
  /** What the machine starts with: a container image at Modal, an image family at Lambda. Left out, the provider's usual one. */
  image?: string
  /** How long the machines may run. Modal allows a day, Boat and Lambda 30 days. */
  seconds: number
}
/** A stopped group (computeGroups.stop). */
export interface ComputeStopResult {
  /** How many machines were stopped. 0 when the group did not run. */
  stopped: number
}
/** The addresses a group's machines reach each other by (computeGroups.listAddresses). */
export interface ComputeAddresses {
  /** In the order of the machines. */
  items: ComputeAddress[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** One machine's private address. */
export interface ComputeAddress {
  /** The machine's place in its group, from 0. */
  machine: number
  /** An IP address. Left out when the machine has none. */
  address?: string
}
/** Run a short script on one machine and wait for its end (computeGroups.runScript). Longer work is a job. */
export interface ComputeRunParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** A POSIX shell script. */
  script: string
  /** Bytes for the script's standard input, base64: at most 24 KiB of them. */
  input?: string
  /** How long the script may take. */
  seconds: number
}
/** How a script ended. */
export interface ComputeRunResult {
  /** Its exit code. */
  code: number
  /** The start of what it wrote to standard output, base64. */
  stdout: string
  /** The start of what it wrote to standard error, base64. */
  stderr: string
  /** Whether some of either is left out. */
  cut: boolean
}
/** Start a long script on one machine and return at once (computeJobs.start). Asking the same again answers the same run. */
export interface ComputeStartJobParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** The job's name on that machine: up to 40 lower-case letters, digits and dashes. */
  job: string
  /** A POSIX shell script. */
  script: string
}
/** Read a job's state and a part of its output (computeJobs.get). */
export interface ComputeReadJobParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** The job's name on that machine: up to 40 lower-case letters, digits and dashes. */
  job: string
  /** The first byte of output to answer. */
  from: number
}
/** Names one job. */
export interface ComputeJobParams {
  /** The provider. */
  cloud: ComputeCloud
  /** The group: up to 40 lower-case letters, digits and dashes. */
  group: string
  /** The machine's place in its group, from 0. */
  machine: number
  /** The job's name on that machine: up to 40 lower-case letters, digits and dashes. */
  job: string
}
/** lost: it ended without saying how, for example because the machine restarted. */
export const ComputeJobState = {
  Running: "running",
  Ended: "ended",
  Stopped: "stopped",
  Lost: "lost",
} as const
export type ComputeJobState = (typeof ComputeJobState)[keyof typeof ComputeJobState]
/** A job's state and a part of its output. */
export interface ComputeJobRead {
  /** Its state now. */
  state: ComputeJobState
  /** Its exit code, once ended. */
  code?: number
  /** Output from the byte asked for, base64. Ask again from the next byte for more. */
  output: string
  /** How much output there is so far. */
  outputBytes: number
}
/** Why a phone's alerts were not changed. device_not_paired: the caller is not the owner's paired phone, and only a phone asks for alerts for itself. unavailable: what the phone asked for could not be read or kept. audit_unavailable: the change could not be recorded, so it was not made. */
export const PhoneAlertErrorCode = {
  DeviceNotPaired: "device_not_paired",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type PhoneAlertErrorCode =
  (typeof PhoneAlertErrorCode)[keyof typeof PhoneAlertErrorCode]
/** Which of Apple's two push services the phone's token belongs to: development for a build run from Xcode, production for one from TestFlight or the App Store. */
export const PhoneAlertEnvironment = {
  Development: "development",
  Production: "production",
} as const
export type PhoneAlertEnvironment =
  (typeof PhoneAlertEnvironment)[keyof typeof PhoneAlertEnvironment]
/** What a phone can be told of. needsYou: a chat waits for an answer. finished: a chat ended its work. failed: a chat stopped on a failure. handoff: a person hands a chat over. */
export const PhoneAlertKind = {
  NeedsYou: "needsYou",
  Finished: "finished",
  Failed: "failed",
  Handoff: "handoff",
} as const
export type PhoneAlertKind = (typeof PhoneAlertKind)[keyof typeof PhoneAlertKind]
/** Say which alerts the calling phone wants and where Apple reaches it, replacing what it asked for before. The same values again change nothing. Only a paired device asks, and only for itself. They are kept with the phone's credential and go when it is revoked, or when the same phone asks again under another one. While the phone isn't connected, the gateway sends its alerts through Nessa Cloud. An alert carries the computer, the chat, what it is about and the kind, and no text of the chat. */
export interface PhoneAlertsSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The token Apple gave this phone for this app, as hexadecimal digits. It is never listed, logged or written to the audit record. */
  deviceToken: string
  /** Which push service the token belongs to. */
  environment: PhoneAlertEnvironment
  /** What the phone wants to be told of, in any order. None keeps the token and sends nothing. */
  kinds: PhoneAlertKind[]
}
/** Forget the calling phone's token and the alerts it wants. A phone with none changes nothing. */
export interface PhoneAlertsRemoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The change to make to how the gateway makes worktrees for chats and clears them up. What is left out stays as it is. */
export interface WorktreeSettingsChange {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the worktrees made from now on share the files they have in common with the project's folder, on a disk that can. */
  shareDiskSpace?: boolean
  /** Whether a worktree whose chat was deleted is removed by itself, once nothing in it changed for a week. */
  clearOldWorktrees?: boolean
}
/** How the gateway makes worktrees for chats and clears them up. Sharing disk space holds for the worktrees made after a change. */
export interface WorktreeSettings {
  /** Whether a new worktree shares the files it has in common with the project's folder, on a disk that can. It is on until it is turned off. */
  shareDiskSpace: boolean
  /** Whether a worktree whose chat was deleted is removed by itself, once nothing in it changed for a week. What is in it is saved first, except files Git ignores. It is on until it is turned off. */
  clearOldWorktrees: boolean
}
/** What gets a repository's worktrees ready. */
export interface WorktreeSetup {
  /** The repository's folder on this computer. */
  folder: string
  /** What runs in each new worktree, one after the other. Commands that differ from the kept ones are the person's own, and nobody is asked about that folder again. */
  commands: string[]
  /** Whether they run. */
  isOn: boolean
}
/** Change what gets a repository's worktrees ready. */
export interface WorktreesSetSetupParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The repository's folder on this computer. */
  folder: string
  /** What runs in each new worktree, one after the other. Commands that differ from the kept ones are the person's own, and nobody is asked about that repository again. */
  commands: string[]
  /** Whether they run. */
  isOn: boolean
}
/** The repositories a person answered for. */
export interface WorktreesListSetupsResult {
  /** Sorted by folder. */
  items: WorktreeSetup[]
  /** True when there are more. */
  truncated: boolean
}
/** A folder Nessa made for one chat. */
export interface Worktree {
  /** The chat the worktree was made for. */
  sessionId: string
  /** The project's folder on this computer. */
  project: string
  /** The branch made for it. */
  branch: string
  /** Its own folder on this computer, or where that was. */
  folder: string
  stands: WorktreeStands
  /** Unix epoch timestamp in milliseconds when it was removed. Only for a removed one. */
  removedAtMs?: number
  /** Unix epoch timestamp in milliseconds when it is removed by itself, if nothing in it changes until then and it can be saved. Only for a kept one, while clearing up is on. */
  goesAtMs?: number
}
/** The worktrees Nessa made on this computer. */
export interface WorktreesListResult {
  /** Sorted by project. */
  items: Worktree[]
  /** True when there are more. */
  truncated: boolean
}
/** Look into the folder of one worktree. */
export interface WorktreesGetContentsParams {
  /** The chat the worktree was made for. */
  sessionId: string
}
/** What is in the folder of one worktree. */
export interface WorktreeContents {
  /** The most disk space that comes free without it. Space it shares with the project may be counted. Absent when the folder is gone. */
  freesBytes?: number
  heldBy?: WorktreeHeldBy
}
/** Remove a worktree no chat works in. What is in it is saved first, except files Git ignores. */
export interface WorktreesRemoveParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat the worktree was made for. */
  sessionId: string
}
/** What became of it. */
export interface WorktreesRemoveResult {
  outcome: WorktreeRemoval
}
/** Bring a removed worktree back, with its open changes. */
export interface WorktreesRestoreParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The chat the worktree was made for. */
  sessionId: string
}
/** What became of it. */
export interface WorktreesRestoreResult {
  outcome: WorktreeRestoral
}
/** Whether a chat works in it, it stays because it has work and no chat, or it was removed and can come back. */
export const WorktreeStands = { Used: "used", Kept: "kept", Removed: "removed" } as const
export type WorktreeStands = (typeof WorktreeStands)[keyof typeof WorktreeStands]
/** Why it can not be saved whole, so it stays: another repository is inside, Git has not finished something in it, Git was told not to look at a change in it, or it would not come back as it is. */
export const WorktreeHeldBy = {
  OtherRepository: "other_repository",
  GitAtWork: "git_at_work",
  HiddenChanges: "hidden_changes",
  NotWhole: "not_whole",
} as const
export type WorktreeHeldBy = (typeof WorktreeHeldBy)[keyof typeof WorktreeHeldBy]
/** Done, or why it stays: a chat works in it or it is gone already, or it can not be saved whole. */
export const WorktreeRemoval = {
  Done: "done",
  NotKept: "not_kept",
  OtherRepository: "other_repository",
  GitAtWork: "git_at_work",
  HiddenChanges: "hidden_changes",
  NotWhole: "not_whole",
} as const
export type WorktreeRemoval = (typeof WorktreeRemoval)[keyof typeof WorktreeRemoval]
/** Done, or why it did not come back: it is not removed, its project's folder is gone or lost what was saved, or something else is in its place. */
export const WorktreeRestoral = {
  Done: "done",
  NotRemoved: "not_removed",
  NoProject: "no_project",
  FolderTaken: "folder_taken",
} as const
export type WorktreeRestoral = (typeof WorktreeRestoral)[keyof typeof WorktreeRestoral]
/** What stands between Nessa and the person's text messages. mac: this computer is no Mac. full_disk_access: macOS has not let Nessa read them; the person allows it in System Settings. messages: Messages has never been used on this Mac. */
export const MessagesMissing = {
  Mac: "mac",
  FullDiskAccess: "full_disk_access",
  Messages: "messages",
} as const
export type MessagesMissing = (typeof MessagesMissing)[keyof typeof MessagesMissing]
/** Whether Nessa can read the person's text messages on this computer (messages.getAccess). */
export interface MessagesAccess {
  /** What is missing. Absent when they can be read. */
  missing?: MessagesMissing
  /** The program the person lets in, by its full path. There while Full Disk Access is missing. */
  program?: string
}
/** A phone number or an email address of a person in Contacts. */
export interface MessageAddress {
  /** The number or address, as Contacts has it. */
  address: string
  /** What Contacts calls it, such as mobile. */
  label?: string
}
/** A moment, for a program and in words. */
export interface MessageMoment {
  /** Milliseconds since 1970. */
  unixMs: number
  /** The same moment on this computer's clock, such as Wed 2026-12-30 09:15. */
  here: string
}
/** A person the words match. */
export interface MessagePerson {
  /** Their name in Contacts, or their number or address when it is not there. */
  name: string
  /** Their numbers and addresses. At most 50. */
  addresses: MessageAddress[]
  /** When the last message with them was. Absent when there is none. */
  last?: MessageMoment
  /** How many more they have than fit. Absent when all are here. */
  moreAddresses?: number
}
/** The people found (messages.findPeople): those with the newest messages first. */
export interface MessagePeople {
  /** The people. At most 200. */
  items: MessagePerson[]
  /** False when some did not fit. */
  complete: boolean
}
/** Which people to find (messages.findPeople). */
export interface MessagesFindPeopleParams {
  /** Part of a name, a number or an address. A number matches however it is written. */
  text: string
  /** How many people at most. 20 when left out. */
  limit?: number
}
/** A kind of picture. */
export const MessagePictureKind = { Jpeg: "jpeg", Png: "png" } as const
export type MessagePictureKind =
  (typeof MessagePictureKind)[keyof typeof MessagePictureKind]
/** A small picture of a person in Contacts. */
export interface MessagePicture {
  /** What kind of picture it is. */
  kind: MessagePictureKind
  /** The picture in base64. At most 256 KiB before that. */
  data: string
}
/** Whom Contacts has behind a number or address (messages.getPerson). */
export interface MessageContact {
  /** Their name. Empty when Contacts does not have it, and more than one when several people share it. At most 5. */
  names: string[]
  /** False when more people share it than are named. */
  complete: boolean
  /** Their picture. There when it is one person who has one. */
  picture?: MessagePicture
}
/** Whose number or address it is (messages.getPerson). */
export interface MessagesGetPersonParams {
  /** A phone number, however it is written, or an email address. */
  address: string
}
/** Someone in a talk. */
export interface MessageMember {
  /** Their number or address in Messages. */
  address: string
  /** Their name in Contacts. Absent when it is not there. */
  name?: string
}
/** One talk in Messages, with one person or a group. */
export interface MessageTalk {
  /** Its id, for messages.list. */
  talkId: string
  /** The name of the group, or of the people in it. */
  name: string
  /** Whether more than one other person is in it. */
  group: boolean
  /** The others in it. At most 50. */
  people: MessageMember[]
  /** How many messages the person has not read. */
  unread: number
  /** When its last message was. */
  last?: MessageMoment
  /** Its last message or reaction. Of its words the first 200 letters, of its files the first. */
  newest?: MessageEntry
  /** How many more are in it than fit. Absent when all are here. */
  morePeople?: number
}
/** The person's talks in Messages (messages.listTalks): the newest first. */
export interface MessageTalks {
  /** The talks. At most 200. */
  items: MessageTalk[]
  /** False when some did not fit. */
  complete: boolean
}
/** Which talks to list (messages.listTalks). */
export interface MessagesListTalksParams {
  /** Part of the talk's name, or of a name, a number or an address in it, over all talks. A number matches however it is written. */
  text?: string
  /** Only those with messages the person has not read. */
  unread?: boolean
  /** How many talks at most. 20 when left out. */
  limit?: number
}
/** How somebody reacted to a message. other: with an emoji or a sticker. */
export const MessageReactionKind = {
  Loved: "loved",
  Liked: "liked",
  Disliked: "disliked",
  Laughed: "laughed",
  Emphasized: "emphasized",
  Questioned: "questioned",
  Other: "other",
} as const
export type MessageReactionKind =
  (typeof MessageReactionKind)[keyof typeof MessageReactionKind]
/** A reaction to an earlier message, which Messages keeps as a message. */
export interface MessageReaction {
  /** Which one. */
  kind: MessageReactionKind
  /** The emoji. There when it was one. */
  emoji?: string
  /** The id of the message it is about. */
  to: string
}
/** A picture or another file in a message. */
export interface MessageFile {
  /** Its name. */
  name: string
  /** Where it is on this computer. Absent when it is not there. */
  path?: string
}
/** One message. */
export interface MessageEntry {
  /** Its id. */
  messageId: string
  /** The talk it is in. */
  talkId: string
  /** That talk's name. */
  talkName: string
  /** Whether the person wrote it. */
  fromMe: boolean
  /** Who wrote it. Absent when the person did. */
  from?: MessageMember
  /** When it was sent. */
  at: MessageMoment
  /** Its words. Empty when it only has files or is a reaction. */
  text: string
  /** Whether the person has not read it yet. */
  unread: boolean
  /** There when it is a reaction. */
  reaction?: MessageReaction
  /** Its files. At most 50. */
  files: MessageFile[]
  /** How many more files it has than fit. Absent when all are here. */
  moreFiles?: number
  /** There when its words were too long to fit and end early. */
  cut?: true
}
/** Messages (messages.list): the newest that fit, told oldest first. */
export interface MessageEntries {
  /** The messages. At most 200. */
  items: MessageEntry[]
  /** Give it as before to get the ones before these. Absent when there are none. */
  next?: string
}
/** Which messages to list (messages.list). Everything named must fit. */
export interface MessagesListParams {
  /** A name, number, address or talk id. A name takes everybody it matches, and the groups they are in. */
  with?: string
  /** Words the message holds, whatever their case. */
  text?: string
  /** The first day or minute, on this computer's clock: 2026-12-30 or 2026-12-30 09:15. */
  since?: string
  /** The last day or minute, that one included, written the same way. */
  until?: string
  /** Only those the person has not read. */
  unread?: boolean
  /** next of an earlier answer, for the ones before it. */
  before?: string
  /** How many messages at most. 50 when left out. */
  limit?: number
}
/** Attached to a refusal coded messages_not_ready. */
export interface MessagesNotReadyDetails {
  /** What is missing. */
  missing: MessagesMissing
}
/** Attached to a refusal coded messages_failed. */
export interface MessagesFailedDetails {
  /** Why. At most 600 characters. */
  reason: string
}
/** Send the text of an open message card to the number or address it shows, through Messages (messages.send). The card's agent asked for a button that sends. Only the person whose Mac it is may ask, and no plugin. What the agent last wrote on a card goes out once at most. revision_moved when the card is no longer the one that was shown. */
export interface MessagesSendParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The session that shows the card. */
  sessionId: string
  /** The card, kept through every change. */
  viewId: string
  /** The version of the card the person saw. */
  version: string
  /** The words the card shows, exactly as they are sent. */
  text: string
}
/** sent: Messages took it. unknown: Messages did not say whether it went out, so the same request is not tried again. */
export const MessageOutcome = { Sent: "sent", Unknown: "unknown" } as const
export type MessageOutcome = (typeof MessageOutcome)[keyof typeof MessageOutcome]
/** How sending a text ended (messages.send). */
export interface MessageSent {
  /** How it ended. */
  outcome: MessageOutcome
  /** The words that went out, or may have. They are not the ones asked for when the card's text already went out with others. */
  text: string
}
/** What stood in the way. not_on_this_computer: Nessa does not run on a Mac of one person. waits_for_their_yes: macOS asked whether Nessa may use Messages, and nobody answered in time. not_allowed: they said no. failed: anything else. */
export const MessagesNotSentWhy = {
  NotOnThisComputer: "not_on_this_computer",
  WaitsForTheirYes: "waits_for_their_yes",
  NotAllowed: "not_allowed",
  Failed: "failed",
} as const
export type MessagesNotSentWhy =
  (typeof MessagesNotSentWhy)[keyof typeof MessagesNotSentWhy]
/** Attached to a refusal coded messages_not_sent. */
export interface MessagesNotSentDetails {
  /** What stood in the way. */
  why: MessagesNotSentWhy
  /** What the computer said about it. At most 600 characters. */
  reason?: string
}
/** Why a call about the person's text messages was refused. messages_not_ready: something is missing first; its details say what. messages_nobody_found: nobody in Contacts and no talk goes by that name, number or address. messages_failed: Messages or Contacts could not be read; its details say why. messages_not_sent: the text surely did not go out; its details say what stood in the way. */
export const MessagesErrorCode = {
  MessagesNotReady: "messages_not_ready",
  MessagesNobodyFound: "messages_nobody_found",
  MessagesFailed: "messages_failed",
  MessagesNotSent: "messages_not_sent",
} as const
export type MessagesErrorCode = (typeof MessagesErrorCode)[keyof typeof MessagesErrorCode]
export const vmLifetimeSeconds = { minimum: 1, maximum: 4294967295 } as const
export const simulatorLimits = { dragMs: 5000, textBytes: 16384, keys: 200 } as const
