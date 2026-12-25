import type { WindowClient } from "@nessa/client/internal"
import type { Page } from "playwright"
import type { LegacyKind, LegacySuite } from "./layout.ts"

export type Capability =
  | "world.local"
  | "world.window.chromium"
  | "world.window.webkit"
  | "world.window.host"
  | "world.window.native"
  | "world.pair"
  | "world.postgres"
  | "world.hosted"
  | "world.cells"
  | "world.sandbox.root"
  | "people.many"
  | "people.window"
  | "records.read"
  | "agent.mock"
  | "agent.mock.native"
  | "agent.mock.claude"
  | "agent.mock.opencode"
  | "agent.mock.kiro"
  | "agent.modelClient"
  | "agent.apiKeyTurn"
  | "agent.adversarial"
  | "agent.realCli"
  | "agent.hold"
  | "provider.fake"
  | "clock.real"
  | "clock.warp.monotonic"
  | "clock.warp.wall"
  | "clock.jitter"
  | "clock.window"
  | "fault.kill"
  | "fault.proxy"
  | "fault.slowStore"
  | "fault.flags"
  | "fault.loginShell"
  | "fault.keyStore"
  | "catalog.modelChoices"
  | "catalog.agents"
  | "fault.partition"
  | "fault.agent"
  | "effects.canary"
  | "metrics"
  | "artifacts.listVersions"
  | "artifacts.listComments"
  | "artifact.agent"
  | "artifact.window"
  | "artifacts.list"
  | "enterprise.get"
  | "enterprise.link"
  | "enterprise.authority"
  | "enterprise.signer"
  | `legacy.${LegacyKind}`
  | "legacy.junit"

export type { Area, Phase, Tier } from "./layout.ts"

export type RuleId = `${Uppercase<string>}-${number}`

export type CheckKind = "test" | "property"

export type RuleScenario = {
  readonly rule: RuleId
  readonly scenario: string
}

export type ExitStatus = {
  readonly code: number | null
  readonly signal: NodeJS.Signals | null
}

export type GatewayEndpoint = {
  readonly url: string
  readonly ownerTokenFile: string
  readonly directory: string
  readonly namespace: string
  readonly appTokenFile: string
  readonly replicas?: Readonly<Record<string, string>>
}

export type ClientGateway = GatewayEndpoint & {
  readonly clientUrl: string
}

export type RunResult = {
  readonly status: number | null
  readonly stdout: string
  readonly stderr: string
}

export type Build = "stress" | "eval"

export type ProcessContext = {
  readonly worldId: string
  readonly controlDir: string
  readonly build: Build
  readonly webWindow?: string
  readonly agents?: readonly AgentLaunch[]
  run(
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
  ): RunResult
  runUntil(
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
    abort: AbortSignal,
  ): Promise<RunResult>
}

export type ChildProcessHandle = {
  readonly pid: number
  readonly exited: Promise<ExitStatus>
  exitStatus(): ExitStatus | undefined
  output(): string
  writeStdin?(chunk: string | Uint8Array): void
  endStdin?(): void
}

export type ProcessSpec = {
  readonly name: string
  readonly needs: readonly string[]
  readonly command: string
  readonly args: readonly string[]
  readonly env: Readonly<Record<string, string>>
  readonly cwd?: string
  readonly stopSignal?: NodeJS.Signals
  readonly graceMs?: number
  readonly startTimeoutMs?: number
  readonly acknowledges?: boolean
  readonly plannedCodes?: readonly number[]
  readonly holdStdin?: boolean
  leaves?(): readonly number[]
  ready(child: ChildProcessHandle, abort: AbortSignal): Promise<void>
}

export type HarnessCapabilities = {
  readonly hasPage: boolean
  readonly hasSimClock: boolean
  readonly needsRoot: boolean
  readonly hasPostgres: boolean
}

export type RecordSourceFactory = (gateway: GatewayEndpoint) => RecordSource

export type GatewayCommand = {
  readonly process: string
  readonly executable: string
  readonly env: Readonly<Record<string, string>>
}

export type PreparedHarness = {
  readonly processes: readonly ProcessSpec[]
  readonly gateway: GatewayEndpoint
  readonly records: RecordSource
  readonly command?: GatewayCommand
  pausing?(process: string): Promise<PauseGuard | undefined>
  issuePerson?(
    name: string,
    role: Exclude<PersonRole, "owner">,
    gatewayUrl: string,
  ): Promise<{ readonly secret: string }>
  dispose(): Promise<void>
}

export type PauseGuard = () => Promise<void>

export type HarnessVariant = {
  readonly name: "local" | "postgres" | "pair" | "hosted" | "cells" | "sandbox"
  readonly provides: readonly Capability[]
  readonly capabilities: HarnessCapabilities
  prepare(context: ProcessContext): Promise<PreparedHarness>
}

export type PersonRole = "owner" | "admin" | "member"

export type PersonSpec = {
  readonly role: PersonRole
}

export type PersonClient = WindowClient

export type WindowEngine = "chromium" | "webkit"

export type WindowOptions = {
  readonly host?: "desktop"
  readonly userAgent?: string
  readonly firstLaunch?: boolean
}

export type HostAppConfirm = {
  readonly appId: string
  readonly digest?: string
  readonly accepted?: readonly string[]
  readonly localCode?: true
}

export type HostAppPackage = { readonly appId: string; readonly digest: string }

export type HostAsks = {
  readonly appConfirms: readonly HostAppConfirm[]
  readonly appPlaced: readonly HostAppPackage[]
  readonly appOpens: readonly HostAppPackage[]
  readonly appRemoved: readonly string[]
  readonly appCredentials: readonly {
    readonly appId: string
    readonly credential: string
    readonly expiresAt: string | null
  }[]
  readonly appGrantChanges: readonly {
    readonly appId: string
    readonly request: string
    readonly on: boolean
  }[]
  readonly picked: readonly ("folder" | "folders" | "files" | "program" | "appFolder")[]
  readonly zooms: readonly number[]
  readonly windowActs: readonly ("move" | "zoom")[]
  readonly replays: number
}

export type AppFolderPick =
  | string
  | {
      readonly manifest: string
      readonly assets: readonly { readonly path: string; readonly bytes: string }[]
    }

export type DesktopHost = {
  asked(): Promise<HostAsks>
  answerApps(answers: readonly boolean[]): Promise<void>
  queuePicks(picks: {
    readonly folders?: readonly (string | null)[]
    readonly resources?: readonly (readonly string[])[]
    readonly programs?: readonly (string | null)[]
    readonly appFolders?: readonly (AppFolderPick | null)[]
  }): Promise<void>
  emit(event: string, payload: unknown): Promise<number>
  appGrants(appId: string): Promise<{
    readonly requested: readonly string[]
    readonly granted: readonly string[]
  }>
  appHasCredential(appId: string): Promise<boolean>
}

export type Window = {
  readonly engine: WindowEngine
  readonly page: Page
  readonly host?: DesktopHost
  errors(): readonly string[]
  close(): Promise<void>
}

export type Person = {
  readonly name: string
  readonly role: PersonRole
  readonly principalId: string
  readonly membershipId: string | undefined
  request(path: string, init?: RequestInit): Promise<Response>
  client(options?: { readonly replica?: string }): Promise<PersonClient>
  connect(options?: { readonly app?: boolean }): Promise<PersonClient>
  app(): Promise<PersonClient>
  window(engine?: WindowEngine, options?: WindowOptions): Promise<Window>
}

export type GatewayRestart = {
  readonly args?: readonly string[]
  readonly env?: Readonly<Record<string, string>>
  readonly whileStopped?: () => Promise<void> | void
}

export type GatewayRun = {
  readonly env?: Readonly<Record<string, string>>
  readonly timeoutMs?: number
}

export type GatewayServer = {
  readonly directory: string
  readonly namespace: string
  restart(options?: GatewayRestart): Promise<void>
  run(args: readonly string[], options?: GatewayRun): Promise<RunResult>
  output(): string
}

export type AgentKind = "claude" | "codex" | "opencode" | "kiro"

export type AgentSpec = {
  readonly kind: AgentKind
  readonly native: boolean
  readonly realCli?: boolean
}

export type ModelCall = {
  readonly seq: number
  readonly process: number
  readonly path: string
  readonly credentialKind: string
  readonly status: number
  readonly purpose: string
}

export type AgentFrame = {
  readonly seq: number
  readonly direction: "sent" | "received"
  readonly frame: unknown
}

export type AdversarialBehaviour = {
  readonly kind: string
  readonly detail?: Readonly<Record<string, unknown>>
}

export type AgentLaunch = {
  readonly name: string
  readonly kind: AgentKind
  readonly control: string
  readonly command: string
  readonly stagedRuntime: readonly string[]
  readonly args: readonly string[]
  readonly model: string
  readonly realCli?: boolean
}

export type AgentHandle = {
  readonly name: string
  readonly kind: AgentKind
  queueTurn(scenario: unknown): Promise<void>
  holdTool(tool: string): Promise<void>
  releaseTool(tool: string): Promise<void>
  calls(): Promise<readonly ModelCall[]>
  frames(): Promise<readonly AgentFrame[]>
  adversarial(behaviour: AdversarialBehaviour): Promise<void>
}

export type RecordKey = readonly (number | string)[]

export type RecordRow<T = unknown> = {
  readonly record: string
  readonly key: RecordKey
  readonly value: T
}

export type RecordSource = {
  readonly records: readonly string[]
  rows(record: string, scope?: string): Promise<readonly RecordRow[]>
}

export type RecordReader = {
  readonly records: readonly string[]
  read<T = unknown>(record: string, scope?: string): Promise<readonly RecordRow<T>[]>
  last<T = unknown>(record: string, scope?: string): Promise<RecordRow<T> | undefined>
  snapshot(records: readonly string[], scope?: string): Promise<RecordSnapshot>
}

export type RecordSnapshot = Readonly<Record<string, readonly RecordRow[]>>

export type Effect = {
  readonly seq: number
  readonly source: string
  readonly kind: string
  readonly target: string
  readonly detail: Readonly<Record<string, unknown>>
}

export type CanaryEndpoints = {
  readonly mcpUrl: string
  readonly watched: string
}

export type EffectLog = {
  all(): Promise<readonly Effect[]>
  since(seq: number): Promise<readonly Effect[]>
  canary(): CanaryEndpoints
}

export type MetricSample = {
  readonly rssBytes: number
  readonly heapBytes: number | null
  readonly fileDescriptors: number
  readonly cpuMs: number
  readonly latencyMs: number | null
  readonly frameMs: number | null
}

export type Metrics = {
  sample(process: string): Promise<MetricSample>
}

export type WarpKind = "monotonic" | "wall"

export type ClockPage = {
  readonly clock: {
    fastForward(ticks: number | string): Promise<void>
  }
}

export type ClockSpec =
  | { readonly kind: "real" }
  | {
      readonly kind: "sim"
      readonly reaches: "gateway" | "gateway+agents" | "gateway+agents+window"
      readonly jitter?: Jitter
    }

export type Jitter = {
  readonly seed: number
  readonly maxMs: number
}

export type ClockHandle = {
  readonly kind: "real" | "sim"
  readonly warps: readonly WarpKind[]
  wallNow(): number
  warp(kind: WarpKind, ms: number): Promise<void>
  bridge(page: ClockPage): Promise<void>
}

export type FaultProxy = {
  delay(ms: number): Promise<void>
  stall(): Promise<void>
  drop(): Promise<void>
  heal(): Promise<void>
}

export type SlowStoreFault = {
  set(options: { readonly seed: number; readonly maxMs: number }): Promise<void>
  clear(): Promise<void>
}

export type FaultFlags = {
  set(flags: readonly string[]): Promise<void>
  clear(): Promise<void>
}

export type JitterFault = {
  set(jitter: Jitter): Promise<void>
  clear(): Promise<void>
}

export type Faults = {
  readonly proxy: FaultProxy
  readonly slowStore: SlowStoreFault
  readonly jitter: JitterFault
  readonly flags: FaultFlags
  processes(): readonly string[]
  kill(process: string, signal?: NodeJS.Signals): Promise<ExitStatus>
  pause(process: string): Promise<void>
  resume(process: string): Promise<void>
  exited(
    process: string,
    abort: AbortSignal,
  ): Promise<{ readonly status: ExitStatus; readonly planned: boolean }>
  restart(process: string): Promise<void>
}

export type FaultKind =
  | "kill"
  | "restart"
  | "agentCrash"
  | "agentHang"
  | "jitter"
  | "proxyDelay"
  | "proxyStall"
  | "proxyDrop"
  | "slowStore"
  | "partition"
  | "clockWarp"

export type ProfileName = "quiet" | "default" | "brutal"

export type FaultSchedule = {
  readonly seed: number
  draw(step: number, allowed: readonly FaultKind[]): FaultKind | undefined
}

export type ChaosProfile = {
  readonly name: ProfileName
  schedule(seed: number): FaultSchedule
}

export type WorldOptions = {
  readonly needs: readonly Capability[]
  readonly gateway?: HarnessVariant
  readonly agents?: Readonly<Record<string, AgentSpec>>
  readonly people?: Readonly<Record<string, PersonSpec>>
  readonly clock?: ClockSpec
  readonly chaos?: ChaosProfile
  readonly metrics?: boolean
  readonly records?: readonly RecordSourceFactory[]
}

export type WorldVerdict = "pass" | "fail"

export type WorldReport = {
  readonly verdict: WorldVerdict
  readonly problems: readonly string[]
}

export type World = {
  readonly id: string
  readonly controlDir: string
  readonly gateway: ClientGateway | undefined
  readonly server: GatewayServer
  readonly records: RecordReader
  readonly effects: EffectLog
  readonly metrics: Metrics
  readonly faults: Faults
  readonly clock: ClockHandle
  readonly chaos: ChaosProfile
  person(name: string): Person
  agent(name: string): AgentHandle
  groupRuns(groupId: number): boolean
  stop(): Promise<WorldReport>
}

export type CheckContext = {
  readonly world: World
  readonly people: Readonly<Record<string, Person>>
  readonly agents: Readonly<Record<string, AgentHandle>>
  readonly seed: number
  readonly abort: AbortSignal
}

export type WorldShape = Omit<WorldOptions, "needs" | "chaos">

export type Story = {
  readonly kind: "story"
  readonly rule: RuleId
  readonly scenario: string
  readonly title: string
  readonly needs: readonly Capability[]
  readonly world: WorldShape
  run(context: CheckContext): Promise<void>
}

export type ActionOutcome = {
  readonly reached?: readonly RuleScenario[]
}

export type Action = {
  readonly name: string
  enabled?(context: CheckContext): boolean
  run(context: CheckContext, random: Random): Promise<ActionOutcome | void>
}

export type Random = {
  next(): number
  int(maxExclusive: number): number
  pick<T>(items: readonly T[]): T
}

export type OracleControl = {
  readonly name: string
  plant(snapshot: RecordSnapshot): RecordSnapshot
}

export type InvariantVerdict =
  { readonly holds: true } | { readonly holds: false; readonly why: string }

export type InvariantRead = "effects"

export type Invariant = {
  readonly name: string
  readonly rule: RuleId
  readonly records: readonly string[]
  readonly reads?: readonly InvariantRead[]
  readonly faults: readonly FaultKind[]
  readonly control: OracleControl
  check(snapshot: RecordSnapshot, effects: readonly Effect[]): InvariantVerdict
}

export type Envelope = {
  readonly faults: readonly FaultKind[]
}

export type ModelRun = {
  readonly kind: "modelRun"
  readonly name: string
  readonly rules: readonly RuleId[]
  readonly needs: readonly Capability[]
  readonly world: WorldShape
  readonly actions: readonly Action[]
  readonly invariants: readonly Invariant[]
  readonly atEnd: readonly Invariant[]
  readonly settle?: (context: CheckContext) => Promise<void>
  readonly envelope: Envelope
  readonly steps: number
}

export type TraceStep =
  | { readonly action: string; readonly seed: number }
  | { readonly fault: FaultKind; readonly seed: number }

export type Check = Story | ModelRun

export type CheckResult =
  | { readonly status: "passed" }
  | { readonly status: "failed"; readonly message: string; readonly detail?: string }
  | {
      readonly status: "notReached"
      readonly missing: readonly Capability[]
      readonly reason?: string
    }
  | { readonly status: "unknown"; readonly reason: string }

export type TaggedCase = {
  readonly suite: string
  readonly classname: string
  readonly rule: RuleId
  readonly kind: CheckKind
  readonly scenario: string
  readonly title: string
  readonly seconds: number
  readonly result: CheckResult
}

export type LegacyCase = {
  readonly suite: LegacySuite
  readonly classname: string
  readonly title: string
  readonly seconds: number
  readonly result: CheckResult
}

export type RunCase = {
  readonly suite: string
  readonly classname: string
  readonly title: string
  readonly seconds: number
  readonly result: CheckResult
}

export type ReceiptCase = TaggedCase | LegacyCase | RunCase

export class UndeclaredError extends Error {
  readonly capability: Capability

  constructor(capability: Capability) {
    super(`the check did not declare ${capability} among its needs`)
    this.name = "UndeclaredError"
    this.capability = capability
  }
}

export class NotReachedError extends Error {
  readonly missing: readonly Capability[]
  readonly reason: string | undefined

  constructor(missing: readonly Capability[], reason?: string) {
    super(
      `not reached: ${missing.join(", ")}${reason === undefined ? "" : ` (${reason})`}`,
    )
    this.name = "NotReachedError"
    this.missing = missing
    this.reason = reason
  }
}
