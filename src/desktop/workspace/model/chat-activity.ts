import {
  fitRuleText,
  ruleState,
  type ProjectRule,
  type RuleBasisState,
} from "./decision-insights"

export type ActivityMeterTone = "neutral" | "good" | "bad"

export type ActivityStatusTone = "neutral" | "good" | "bad" | "warning" | "active"

export type ActivityBarTone =
  | "series-1"
  | "series-2"
  | "series-3"
  | "series-4"
  | "series-5"
  | "series-6"
  | "series-7"
  | "series-8"
  | "neutral"
  | "muted"

export interface UsageCostInput {
  readonly amount: number
  readonly currency: string
}

export interface ContextUsageInput {
  readonly contextWindowTokens: number
  readonly usedTokens?: number | null
  readonly sizeTokens?: number | null
  readonly inputTokens?: number | null
  readonly outputTokens?: number | null
  readonly reasoningTokens?: number | null
  readonly cacheReadTokens?: number | null
  readonly cost?: UsageCostInput | null
}

export interface TokenBreakdown {
  readonly inputTokens: number
  readonly outputTokens: number
  readonly reasoningTokens: number
  readonly cacheReadTokens: number
  readonly totalTokens: number
}

export interface ContextUsageView {
  readonly trail: string
  readonly usedTokens: number | null
  readonly limitTokens: number | null
  readonly fillPercent: number | null
  readonly fillRatio: number | null
  readonly meterTone: ActivityMeterTone
  readonly tokens: TokenBreakdown
  readonly tokenSummary: string | null
  readonly costText: string | null
}

function nonNegativeInt(value: number | null | undefined): number {
  if (value === undefined || value === null || !Number.isFinite(value) || value <= 0) {
    return 0
  }
  return Math.round(value)
}

function trimCompact(value: number): string {
  return value >= 10 ? String(Math.round(value)) : value.toFixed(1).replace(/\.0$/, "")
}

export function formatTokenCount(count: number): string {
  const safe = nonNegativeInt(count)
  if (safe >= 1_000_000) return `${trimCompact(safe / 1_000_000)}M`
  if (safe >= 1_000) {
    const thousands = safe / 1_000
    if (thousands >= 10 && Math.round(thousands) >= 1_000) return "1M"
    return `${trimCompact(thousands)}K`
  }
  return String(safe)
}

export function formatActivityDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "0s"
  if (ms < 100) return "<0.1s"
  if (ms < 10_000) {
    const tenths = Math.round(ms / 100)
    if (tenths >= 100) return "10s"
    return `${(tenths / 10).toFixed(1)}s`
  }
  const seconds = Math.round(ms / 1000)
  if (seconds < 60) return `${seconds}s`
  if (seconds < 3_600) {
    const minutes = Math.floor(seconds / 60)
    const remainder = seconds % 60
    return remainder === 0 ? `${minutes}m` : `${minutes}m ${remainder}s`
  }
  const hours = Math.floor(seconds / 3_600)
  const minutes = Math.floor((seconds % 3_600) / 60)
  return minutes === 0 ? `${hours}h` : `${hours}h ${minutes}m`
}

export function formatUsageCost(cost: UsageCostInput | null | undefined): string | null {
  if (!cost || !Number.isFinite(cost.amount) || cost.amount < 0) return null
  const rawCurrency = cost.currency.trim()
  const code = rawCurrency.toUpperCase()
  if (cost.amount > 0 && cost.amount < 0.0001) {
    if (code === "USD") return "<$0.0001"
    return code.length > 0 ? `<0.0001 ${code}` : "<0.0001"
  }
  const maximumFractionDigits = cost.amount > 0 && cost.amount < 0.1 ? 4 : 2
  if (/^[A-Z]{3}$/.test(code)) {
    try {
      return new Intl.NumberFormat("en-US", {
        style: "currency",
        currency: code,
        minimumFractionDigits: 2,
        maximumFractionDigits,
      }).format(cost.amount)
    } catch {
      const plain = new Intl.NumberFormat("en-US", {
        minimumFractionDigits: 2,
        maximumFractionDigits,
      }).format(cost.amount)
      return `${plain} ${code}`
    }
  }
  const plain = new Intl.NumberFormat("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits,
  }).format(cost.amount)
  return rawCurrency.length > 0 ? `${plain} ${rawCurrency}` : plain
}

const CONTEXT_HIGH_PERCENT = 90

export function formatContextUsage(input: ContextUsageInput): ContextUsageView {
  const liveSize =
    input.sizeTokens !== undefined &&
    input.sizeTokens !== null &&
    Number.isFinite(input.sizeTokens) &&
    input.sizeTokens > 0
      ? Math.round(input.sizeTokens)
      : null
  const catalogSize =
    Number.isFinite(input.contextWindowTokens) && input.contextWindowTokens > 0
      ? Math.round(input.contextWindowTokens)
      : null
  const limitTokens = liveSize ?? catalogSize

  const rawUsed = input.usedTokens
  const usedTokens =
    rawUsed !== undefined && rawUsed !== null && Number.isFinite(rawUsed) && rawUsed >= 0
      ? Math.round(rawUsed)
      : null

  let trail = "Context unavailable"
  let fillPercent: number | null = null
  let fillRatio: number | null = null
  let meterTone: ActivityMeterTone = "neutral"

  if (usedTokens !== null && limitTokens !== null) {
    trail = `${formatTokenCount(usedTokens)} / ${formatTokenCount(limitTokens)} context`
    const rawShare = usedTokens / limitTokens
    fillRatio = Math.min(1, Math.max(0, rawShare))
    fillPercent = Math.min(100, Math.max(0, Math.round(rawShare * 100)))
    meterTone = fillPercent >= CONTEXT_HIGH_PERCENT ? "bad" : "neutral"
  } else if (usedTokens !== null) {
    trail = `${formatTokenCount(usedTokens)} context used`
  } else if (limitTokens !== null) {
    trail = `${formatTokenCount(limitTokens)} context`
  }

  const inputTokens = nonNegativeInt(input.inputTokens)
  const outputTokens = nonNegativeInt(input.outputTokens)
  const reasoningTokens = nonNegativeInt(input.reasoningTokens)
  const cacheReadTokens = nonNegativeInt(input.cacheReadTokens)
  const totalTokens = inputTokens + outputTokens + reasoningTokens + cacheReadTokens

  const tokenParts: string[] = []
  if (inputTokens > 0) tokenParts.push(`${formatTokenCount(inputTokens)} in`)
  if (outputTokens > 0) tokenParts.push(`${formatTokenCount(outputTokens)} out`)
  if (reasoningTokens > 0) {
    tokenParts.push(`${formatTokenCount(reasoningTokens)} reasoning`)
  }
  if (cacheReadTokens > 0) {
    tokenParts.push(`${formatTokenCount(cacheReadTokens)} cached`)
  }

  return {
    trail,
    usedTokens,
    limitTokens,
    fillPercent,
    fillRatio,
    meterTone,
    tokens: {
      inputTokens,
      outputTokens,
      reasoningTokens,
      cacheReadTokens,
      totalTokens,
    },
    tokenSummary: tokenParts.length > 0 ? tokenParts.join(" · ") : null,
    costText: formatUsageCost(input.cost),
  }
}

export type TimelineSegmentId =
  "thinking" | "tools" | "waitingOnYou" | "queueAndScreening"

export interface TimelineBucketsInput {
  readonly queueWaitMs: number
  readonly toolExecMs: number
  readonly waitingOnUserPermissionMs: number
  readonly waitingOnUserQuestionMs: number
  readonly waitingOnHelperScreeningMs: number
  readonly agentComputeMs: number
  readonly grossPermissionWaitMs?: number | null
  readonly grossQuestionWaitMs?: number | null
}

export interface TimelineSegment {
  readonly id: TimelineSegmentId
  readonly label: string
  readonly ms: number
  readonly value: number
  readonly percent: number
  readonly basisPoints: number
  readonly durationText: string
  readonly detailText: string
  readonly tone: ActivityBarTone
}

export interface HumanWaitBreakdown {
  readonly totalMs: number
  readonly permissionMs: number
  readonly questionMs: number
  readonly grossPermissionMs: number | null
  readonly grossQuestionMs: number | null
  readonly splitText: string
}

export interface QueueScreeningBreakdown {
  readonly totalMs: number
  readonly queueMs: number
  readonly helperScreeningMs: number
  readonly splitText: string
}

export interface TimelineBreakdownView {
  readonly totalMs: number
  readonly totalDurationText: string
  readonly segments: readonly TimelineSegment[]
  readonly humanWait: HumanWaitBreakdown
  readonly queueAndScreening: QueueScreeningBreakdown
  readonly summaryText: string
}

export function largestRemainderShares(
  values: readonly number[],
  targetTotal = 100,
): readonly number[] {
  const safeTarget = nonNegativeInt(targetTotal)
  const clean = values.map((each) => nonNegativeInt(each))
  const total = clean.reduce((sum, each) => sum + each, 0)
  if (total <= 0 || safeTarget <= 0) return clean.map(() => 0)

  const bigTotal = BigInt(total)
  const bigTarget = BigInt(safeTarget)
  const floors: number[] = []
  const candidates: { index: number; remainder: bigint; value: number }[] = []
  let allocated = 0

  for (let index = 0; index < clean.length; index += 1) {
    const value = clean[index] ?? 0
    if (value <= 0) {
      floors.push(0)
      continue
    }
    const product = BigInt(value) * bigTarget
    const quotient = Number(product / bigTotal)
    const remainder = product % bigTotal
    floors.push(quotient)
    allocated += quotient
    candidates.push({ index, remainder, value })
  }

  const remaining = safeTarget - allocated
  candidates.sort((a, b) => {
    if (b.remainder !== a.remainder) return b.remainder > a.remainder ? 1 : -1
    if (b.value !== a.value) return b.value - a.value
    return a.index - b.index
  })

  for (let pick = 0; pick < remaining && pick < candidates.length; pick += 1) {
    const candidate = candidates[pick]
    if (!candidate) continue
    floors[candidate.index] = (floors[candidate.index] ?? 0) + 1
  }

  return floors
}

function formatHumanWaitSplit(permissionMs: number, questionMs: number): string {
  const parts: string[] = []
  if (permissionMs > 0) {
    parts.push(`Permissions ${formatActivityDuration(permissionMs)}`)
  }
  if (questionMs > 0) {
    parts.push(`Questions ${formatActivityDuration(questionMs)}`)
  }
  return parts.length > 0 ? parts.join(" · ") : "No wait on you"
}

function formatQueueSplit(queueMs: number, helperScreeningMs: number): string {
  const parts: string[] = []
  if (queueMs > 0) parts.push(`Queue ${formatActivityDuration(queueMs)}`)
  if (helperScreeningMs > 0) {
    parts.push(`Helper screening ${formatActivityDuration(helperScreeningMs)}`)
  }
  return parts.length > 0 ? parts.join(" · ") : "No queue wait"
}

export function buildTimelineBreakdown(
  input: TimelineBucketsInput,
): TimelineBreakdownView {
  const agentComputeMs = nonNegativeInt(input.agentComputeMs)
  const toolExecMs = nonNegativeInt(input.toolExecMs)
  const permissionMs = nonNegativeInt(input.waitingOnUserPermissionMs)
  const questionMs = nonNegativeInt(input.waitingOnUserQuestionMs)
  const queueMs = nonNegativeInt(input.queueWaitMs)
  const helperScreeningMs = nonNegativeInt(input.waitingOnHelperScreeningMs)

  const humanWaitMs = permissionMs + questionMs
  const queueAndScreeningMs = queueMs + helperScreeningMs
  const totalMs = agentComputeMs + toolExecMs + humanWaitMs + queueAndScreeningMs
  const totalDurationText = formatActivityDuration(totalMs)

  const rawDurations = [
    agentComputeMs,
    toolExecMs,
    humanWaitMs,
    queueAndScreeningMs,
  ] as const
  const percents = largestRemainderShares(rawDurations, 100)
  const basisPoints = largestRemainderShares(rawDurations, 10_000)

  const humanSplitText = formatHumanWaitSplit(permissionMs, questionMs)
  const queueSplitText = formatQueueSplit(queueMs, helperScreeningMs)

  const definitions: readonly {
    readonly id: TimelineSegmentId
    readonly label: string
    readonly ms: number
    readonly tone: ActivityBarTone
    readonly split: string | null
  }[] = [
    {
      id: "thinking",
      label: "Thinking",
      ms: agentComputeMs,
      tone: "series-1",
      split: null,
    },
    {
      id: "tools",
      label: "Tools",
      ms: toolExecMs,
      tone: "series-2",
      split: null,
    },
    {
      id: "waitingOnYou",
      label: "Waiting on you",
      ms: humanWaitMs,
      tone: "series-3",
      split: humanWaitMs > 0 ? humanSplitText : null,
    },
    {
      id: "queueAndScreening",
      label: "Queue & screening",
      ms: queueAndScreeningMs,
      tone: "neutral",
      split: queueAndScreeningMs > 0 ? queueSplitText : null,
    },
  ]

  const segments: TimelineSegment[] = definitions.map((def, index) => {
    const percent = percents[index] ?? 0
    const bps = basisPoints[index] ?? 0
    const durationText = formatActivityDuration(def.ms)
    const baseDetail = `${def.label}: ${durationText} (${percent}%)`
    const detailText = def.split ? `${baseDetail} · ${def.split}` : baseDetail
    return {
      id: def.id,
      label: def.label,
      ms: def.ms,
      value: def.ms,
      percent,
      basisPoints: bps,
      durationText,
      detailText,
      tone: def.tone,
    }
  })

  const grossPermissionMs =
    input.grossPermissionWaitMs !== undefined &&
    input.grossPermissionWaitMs !== null &&
    Number.isFinite(input.grossPermissionWaitMs)
      ? nonNegativeInt(input.grossPermissionWaitMs)
      : null
  const grossQuestionMs =
    input.grossQuestionWaitMs !== undefined &&
    input.grossQuestionWaitMs !== null &&
    Number.isFinite(input.grossQuestionWaitMs)
      ? nonNegativeInt(input.grossQuestionWaitMs)
      : null

  const activeSummary = segments
    .filter((segment) => segment.ms > 0)
    .map((segment) => `${segment.label} ${segment.durationText} (${segment.percent}%)`)
    .join(", ")

  return {
    totalMs,
    totalDurationText,
    segments,
    humanWait: {
      totalMs: humanWaitMs,
      permissionMs,
      questionMs,
      grossPermissionMs,
      grossQuestionMs,
      splitText: humanSplitText,
    },
    queueAndScreening: {
      totalMs: queueAndScreeningMs,
      queueMs,
      helperScreeningMs,
      splitText: queueSplitText,
    },
    summaryText: totalMs > 0 ? activeSummary : "No active time recorded",
  }
}

export interface ToolSummaryInput {
  readonly totalCalls: number
  readonly maxCallsInTurn: number
  readonly executedCalls: number
  readonly faultCalls: number
  readonly blockedCalls: number
  readonly cancelledCalls: number
  readonly maxConsecutiveFailures: number
  readonly editOscillations: number
}

export type ToolBadgeKind = "fault" | "blocked" | "cancelled" | "thrash"

export interface ToolBadgeView {
  readonly kind: ToolBadgeKind
  readonly label: string
  readonly tone: ActivityStatusTone
}

export interface ToolSummaryView {
  readonly totalCalls: number
  readonly maxCallsInTurn: number
  readonly executedCalls: number
  readonly okCalls: number
  readonly faultCalls: number
  readonly blockedCalls: number
  readonly cancelledCalls: number
  readonly reliabilityPercent: number | null
  readonly headline: string
  readonly faultLabel: string | null
  readonly blockedLabel: string | null
  readonly cancelledLabel: string | null
  readonly thrashWarnings: readonly string[]
  readonly hasThrash: boolean
  readonly badges: readonly ToolBadgeView[]
  readonly tone: ActivityStatusTone
}

const REPEAT_FAILURE_THRESHOLD = 2

export function buildToolSummary(input: ToolSummaryInput): ToolSummaryView {
  const faultCalls = nonNegativeInt(input.faultCalls)
  const executedCalls = Math.max(nonNegativeInt(input.executedCalls), faultCalls)
  const blockedCalls = nonNegativeInt(input.blockedCalls)
  const cancelledCalls = nonNegativeInt(input.cancelledCalls)
  const totalCalls = Math.max(
    nonNegativeInt(input.totalCalls),
    executedCalls + blockedCalls + cancelledCalls,
  )
  const maxCallsInTurn =
    totalCalls === 0
      ? 0
      : Math.min(totalCalls, Math.max(0, nonNegativeInt(input.maxCallsInTurn)))
  const okCalls = Math.max(0, executedCalls - faultCalls)
  const maxConsecutiveFailures = nonNegativeInt(input.maxConsecutiveFailures)
  const editOscillations = nonNegativeInt(input.editOscillations)

  const reliabilityPercent =
    executedCalls > 0 ? Math.round((okCalls / executedCalls) * 100) : null

  const headlineParts: string[] = []
  if (totalCalls === 0) {
    headlineParts.push("No tool calls")
  } else {
    headlineParts.push(`${totalCalls} ${totalCalls === 1 ? "call" : "calls"}`)
    if (maxCallsInTurn > 0) {
      headlineParts.push(`max ${maxCallsInTurn}/turn`)
    }
    if (executedCalls > 0) {
      headlineParts.push(`${okCalls}/${executedCalls} ok`)
    }
  }

  const faultLabel = faultCalls > 0 ? `${faultCalls} failed` : null
  const blockedLabel = blockedCalls > 0 ? `${blockedCalls} denied` : null
  const cancelledLabel = cancelledCalls > 0 ? `${cancelledCalls} stopped` : null

  const thrashWarnings: string[] = []
  if (maxConsecutiveFailures >= REPEAT_FAILURE_THRESHOLD) {
    thrashWarnings.push(`${maxConsecutiveFailures}x repeat failure`)
  }
  if (editOscillations === 1) {
    thrashWarnings.push("edit loop")
  } else if (editOscillations > 1) {
    thrashWarnings.push(`${editOscillations} edit loops`)
  }

  const hasThrash = thrashWarnings.length > 0

  const badges: ToolBadgeView[] = []
  if (faultLabel !== null) {
    badges.push({ kind: "fault", label: faultLabel, tone: "bad" })
  }
  if (blockedLabel !== null) {
    badges.push({ kind: "blocked", label: blockedLabel, tone: "neutral" })
  }
  if (cancelledLabel !== null) {
    badges.push({ kind: "cancelled", label: cancelledLabel, tone: "neutral" })
  }
  for (const warning of thrashWarnings) {
    badges.push({ kind: "thrash", label: warning, tone: "warning" })
  }

  let tone: ActivityStatusTone = "neutral"
  if (executedCalls > 0) {
    if (faultCalls > 0 && okCalls === 0) {
      tone = "bad"
    } else if (faultCalls > 0 || hasThrash) {
      tone = "warning"
    } else {
      tone = "good"
    }
  } else if (hasThrash) {
    tone = "warning"
  }

  return {
    totalCalls,
    maxCallsInTurn,
    executedCalls,
    okCalls,
    faultCalls,
    blockedCalls,
    cancelledCalls,
    reliabilityPercent,
    headline: headlineParts.join(" · "),
    faultLabel,
    blockedLabel,
    cancelledLabel,
    thrashWarnings,
    hasThrash,
    badges,
    tone,
  }
}

export const steerOriginKinds = [
  "person",
  "grant",
  "agent",
  "workflow",
  "event",
  "decision_helper",
  "auto_pick",
  "app",
  "plugin",
  "nudge",
  "internal",
] as const

export type SteerOriginKind = (typeof steerOriginKinds)[number]

export const steerSignalKinds = [
  "mid_turn_steer",
  "stop_reprompt",
  "permission_deny",
  "ask_override",
  "change_of_plan",
  "work_revert",
] as const

export type SteerSignalKind = (typeof steerSignalKinds)[number]

export const steerGroupIds = ["human", "agent", "workflow", "automation"] as const

export type SteerGroupId = (typeof steerGroupIds)[number]

const steerOriginGroup: Readonly<Record<SteerOriginKind, SteerGroupId>> = {
  person: "human",
  grant: "human",
  agent: "agent",
  workflow: "workflow",
  event: "workflow",
  decision_helper: "automation",
  auto_pick: "automation",
  app: "automation",
  plugin: "automation",
  nudge: "automation",
  internal: "automation",
}

const steerOriginLabels: Readonly<Record<SteerOriginKind, string>> = {
  person: "You",
  grant: "Grant",
  agent: "Agent",
  workflow: "Workflow",
  event: "Event",
  decision_helper: "Helper",
  auto_pick: "Auto-pick",
  app: "App",
  plugin: "Plugin",
  nudge: "Nudge",
  internal: "System",
}

type SignalBucket = "steer" | "override" | "deny" | "revert"

const steerSignalBucket: Readonly<Record<SteerSignalKind, SignalBucket>> = {
  mid_turn_steer: "steer",
  stop_reprompt: "steer",
  change_of_plan: "steer",
  ask_override: "override",
  permission_deny: "deny",
  work_revert: "revert",
}

export function parseSteerOriginKind(raw: string): SteerOriginKind | undefined {
  return Object.hasOwn(steerOriginGroup, raw) ? (raw as SteerOriginKind) : undefined
}

export function parseSteerSignalKind(raw: string): SteerSignalKind | undefined {
  return Object.hasOwn(steerSignalBucket, raw) ? (raw as SteerSignalKind) : undefined
}

export function isHumanSteerOrigin(origin: SteerOriginKind): boolean {
  return origin === "person" || origin === "grant"
}

export interface SteerEventInput {
  readonly origin: string
  readonly signal: string
  readonly count?: number | null
  readonly ownWords?: boolean
}

export interface SteerSummaryInput {
  readonly events?: readonly SteerEventInput[]
  readonly byOrigin?: Readonly<Record<string, number>>
}

export interface SteerRowView {
  readonly group: SteerGroupId
  readonly label: string
  readonly detailText: string
  readonly total: number
  readonly steers: number
  readonly overrides: number
  readonly ownWords: number
  readonly denials: number
  readonly reverts: number
  readonly byOrigin: Readonly<Partial<Record<SteerOriginKind, number>>>
}

export interface SteerSummaryView {
  readonly totalSteersAndOverrides: number
  readonly humanTotal: number
  readonly humanSteers: number
  readonly humanDisagreements: number
  readonly humanOwnWords: number
  readonly agentTotal: number
  readonly workflowTotal: number
  readonly automationTotal: number
  readonly ignoredEntries: number
  readonly byOrigin: Readonly<Record<SteerOriginKind, number>>
  readonly bySignal: Readonly<Record<SteerSignalKind, number>>
  readonly rows: readonly SteerRowView[]
  readonly summaryText: string
}

interface GroupAccumulator {
  total: number
  steers: number
  overrides: number
  ownWords: number
  denials: number
  reverts: number
  readonly origins: Map<SteerOriginKind, number>
}

function createGroupAccumulator(): GroupAccumulator {
  return {
    total: 0,
    steers: 0,
    overrides: 0,
    ownWords: 0,
    denials: 0,
    reverts: 0,
    origins: new Map(),
  }
}

function trailingSignalParts(acc: GroupAccumulator): string[] {
  const parts: string[] = []
  if (acc.overrides > 0) {
    parts.push(`${acc.overrides} ${acc.overrides === 1 ? "override" : "overrides"}`)
  }
  if (acc.ownWords > 0) {
    parts.push(`${acc.ownWords} in own words`)
  }
  if (acc.denials > 0) {
    parts.push(`${acc.denials} denied`)
  }
  if (acc.reverts > 0) {
    parts.push(`${acc.reverts} ${acc.reverts === 1 ? "revert" : "reverts"}`)
  }
  return parts
}

function actorForGroup(group: SteerGroupId, acc: GroupAccumulator): string {
  switch (group) {
    case "human":
      return "You"
    case "agent":
      return "Agent"
    case "workflow": {
      const workflowCount = acc.origins.get("workflow") ?? 0
      const eventCount = acc.origins.get("event") ?? 0
      if (workflowCount > 0 && eventCount > 0) return "Workflow & event"
      return eventCount > 0 ? "Event" : "Workflow"
    }
    case "automation": {
      if (acc.origins.size === 1) {
        for (const onlyOrigin of acc.origins.keys()) {
          return steerOriginLabels[onlyOrigin]
        }
      }
      return "Helper & automation"
    }
  }
}

function formatSteerRowLabel(group: SteerGroupId, acc: GroupAccumulator): string {
  const trailing = trailingSignalParts(acc)
  if (group === "human") {
    const parts: string[] = []
    if (acc.steers > 0) parts.push(`You steered ${acc.steers}`)
    parts.push(...trailing)
    return parts.join(" · ")
  }
  const actor = actorForGroup(group, acc)
  if (acc.steers > 0) {
    return [`${actor} steered ${acc.steers}`, ...trailing].join(" · ")
  }
  return `${actor}: ${trailing.join(" · ")}`
}

function formatSteerRowDetail(acc: GroupAccumulator): string {
  const parts: string[] = []
  for (const kind of steerOriginKinds) {
    const count = acc.origins.get(kind) ?? 0
    if (count > 0) parts.push(`${steerOriginLabels[kind]} ${count}`)
  }
  return parts.join(" · ")
}

function isSteerEventArray(
  input: SteerSummaryInput | readonly SteerEventInput[],
): input is readonly SteerEventInput[] {
  return Array.isArray(input)
}

export function buildSteerSummary(
  input: SteerSummaryInput | readonly SteerEventInput[],
): SteerSummaryView {
  const events = isSteerEventArray(input) ? input : (input.events ?? [])
  const byOriginExtra = isSteerEventArray(input) ? undefined : input.byOrigin

  const originTotals: Record<SteerOriginKind, number> = {
    person: 0,
    grant: 0,
    agent: 0,
    workflow: 0,
    event: 0,
    decision_helper: 0,
    auto_pick: 0,
    app: 0,
    plugin: 0,
    nudge: 0,
    internal: 0,
  }

  const signalTotals: Record<SteerSignalKind, number> = {
    mid_turn_steer: 0,
    stop_reprompt: 0,
    permission_deny: 0,
    ask_override: 0,
    change_of_plan: 0,
    work_revert: 0,
  }

  const groups: Record<SteerGroupId, GroupAccumulator> = {
    human: createGroupAccumulator(),
    agent: createGroupAccumulator(),
    workflow: createGroupAccumulator(),
    automation: createGroupAccumulator(),
  }

  let ignoredEntries = 0

  const recordEntry = (
    origin: SteerOriginKind,
    signal: SteerSignalKind,
    amount: number,
    ownWords: boolean,
  ) => {
    if (amount <= 0) return
    originTotals[origin] += amount
    signalTotals[signal] += amount
    const groupId = steerOriginGroup[origin]
    const acc = groups[groupId]
    acc.total += amount
    acc.origins.set(origin, (acc.origins.get(origin) ?? 0) + amount)
    const bucket = steerSignalBucket[signal]
    switch (bucket) {
      case "steer":
        acc.steers += amount
        break
      case "override":
        if (ownWords) acc.ownWords += amount
        else acc.overrides += amount
        break
      case "deny":
        acc.denials += amount
        break
      case "revert":
        acc.reverts += amount
        break
    }
  }

  for (const event of events) {
    const origin = parseSteerOriginKind(event.origin)
    const signal = parseSteerSignalKind(event.signal)
    if (!origin || !signal) {
      ignoredEntries += 1
      continue
    }
    const amount =
      event.count === undefined || event.count === null ? 1 : nonNegativeInt(event.count)
    recordEntry(origin, signal, amount, event.ownWords === true)
  }

  if (byOriginExtra) {
    for (const rawOrigin of Object.keys(byOriginExtra)) {
      if (!Object.hasOwn(byOriginExtra, rawOrigin)) continue
      const origin = parseSteerOriginKind(rawOrigin)
      if (!origin) {
        ignoredEntries += 1
        continue
      }
      const amount = nonNegativeInt(byOriginExtra[rawOrigin])
      recordEntry(origin, "mid_turn_steer", amount, false)
    }
  }

  const rows: SteerRowView[] = []
  for (const groupId of steerGroupIds) {
    const acc = groups[groupId]
    if (acc.total <= 0) continue
    const groupByOrigin: Partial<Record<SteerOriginKind, number>> = {}
    for (const kind of steerOriginKinds) {
      const count = acc.origins.get(kind) ?? 0
      if (count > 0) groupByOrigin[kind] = count
    }
    rows.push({
      group: groupId,
      label: formatSteerRowLabel(groupId, acc),
      detailText: formatSteerRowDetail(acc),
      total: acc.total,
      steers: acc.steers,
      overrides: acc.overrides,
      ownWords: acc.ownWords,
      denials: acc.denials,
      reverts: acc.reverts,
      byOrigin: groupByOrigin,
    })
  }

  const humanAcc = groups.human
  const humanTotal = humanAcc.total
  const humanSteers = humanAcc.steers
  const humanOwnWords = humanAcc.ownWords
  const humanDisagreements =
    humanAcc.steers + humanAcc.overrides + humanAcc.denials + humanAcc.reverts
  const agentTotal = groups.agent.total
  const workflowTotal = groups.workflow.total
  const automationTotal = groups.automation.total
  const totalSteersAndOverrides =
    humanTotal + agentTotal + workflowTotal + automationTotal

  return {
    totalSteersAndOverrides,
    humanTotal,
    humanSteers,
    humanDisagreements,
    humanOwnWords,
    agentTotal,
    workflowTotal,
    automationTotal,
    ignoredEntries,
    byOrigin: originTotals,
    bySignal: signalTotals,
    rows,
    summaryText: rows.length > 0 ? rows.map((row) => row.label).join(" · ") : "No steers",
  }
}

export const ruleUseSources = ["turn", "ask_owner", "helper"] as const

export type RuleUseSource = (typeof ruleUseSources)[number]

const ruleUseSourceLabels: Readonly<Record<RuleUseSource, string>> = {
  turn: "Replies",
  ask_owner: "Decisions",
  helper: "Helper",
}

export function parseRuleUseSource(raw: string): RuleUseSource | undefined {
  return Object.hasOwn(ruleUseSourceLabels, raw) ? (raw as RuleUseSource) : undefined
}

export interface CitedRuleInput {
  readonly id: string
  readonly rev: number
  readonly text?: string | null
  readonly count?: number | null
  readonly source?: string | null
  readonly sources?: readonly string[]
}

export interface ActiveProjectRuleInput {
  readonly id: string
  readonly rev: number
  readonly text: string
  readonly source?: string
}

export interface CitedRuleView {
  readonly id: string
  readonly rev: number
  readonly text: string
  readonly count: number
  readonly sources: readonly RuleUseSource[]
  readonly sourcesLabel: string | null
  readonly trailText: string
  readonly basisState: RuleBasisState
}

export interface RuleUsageSummaryOptions {
  readonly activeRules?: readonly ActiveProjectRuleInput[]
  readonly rulesTruncated?: boolean
}

export interface RuleUsageSummaryView {
  readonly rules: readonly CitedRuleView[]
  readonly uniqueRuleCount: number
  readonly totalUses: number
  readonly headline: string
}

export function buildRuleUsageSummary(
  citations: readonly CitedRuleInput[],
  options?: RuleUsageSummaryOptions,
): RuleUsageSummaryView {
  const activeProjectRules: readonly ProjectRule[] | undefined =
    options?.activeRules?.map((rule) => ({
      id: rule.id,
      rev: rule.rev,
      text: rule.text,
      source: rule.source ?? "",
    }))
  const activeById = new Map<string, ActiveProjectRuleInput>()
  if (options?.activeRules) {
    for (const rule of options.activeRules) {
      activeById.set(rule.id, rule)
    }
  }

  const deduplicated = new Map<
    string,
    {
      readonly id: string
      readonly rev: number
      text: string
      count: number
      readonly sources: Set<RuleUseSource>
    }
  >()

  for (const citation of citations) {
    const id = citation.id.trim()
    if (id.length === 0 || !Number.isFinite(citation.rev)) continue
    const rev = Math.round(citation.rev)
    if (rev < 1) continue
    const count =
      citation.count === undefined || citation.count === null
        ? 1
        : nonNegativeInt(citation.count)
    if (count <= 0) continue

    const key = `${id.length}:${id}@${rev}`
    const providedText = citation.text ? fitRuleText(citation.text) : ""
    let entry = deduplicated.get(key)
    if (!entry) {
      entry = {
        id,
        rev,
        text: providedText,
        count: 0,
        sources: new Set(),
      }
      deduplicated.set(key, entry)
    } else if (entry.text.length === 0 && providedText.length > 0) {
      entry.text = providedText
    }

    entry.count += count

    if (citation.source) {
      const parsed = parseRuleUseSource(citation.source)
      if (parsed) entry.sources.add(parsed)
    }
    if (citation.sources) {
      for (const rawSource of citation.sources) {
        const parsed = parseRuleUseSource(rawSource)
        if (parsed) entry.sources.add(parsed)
      }
    }
  }

  const uniqueIds = new Set<string>()
  let totalUses = 0
  const rules: CitedRuleView[] = []

  for (const entry of deduplicated.values()) {
    uniqueIds.add(entry.id)
    totalUses += entry.count
    const activeMatch = activeById.get(entry.id)
    const fallbackText =
      activeMatch && activeMatch.rev === entry.rev
        ? fitRuleText(activeMatch.text)
        : activeMatch
          ? fitRuleText(activeMatch.text)
          : entry.id
    const text = entry.text.length > 0 ? entry.text : fallbackText
    const orderedSources = ruleUseSources.filter((kind) => entry.sources.has(kind))
    const sourcesLabel =
      orderedSources.length > 0
        ? orderedSources.map((kind) => ruleUseSourceLabels[kind]).join(" & ")
        : null
    const basisState: RuleBasisState = activeProjectRules
      ? ruleState(
          activeProjectRules,
          { id: entry.id, rev: entry.rev },
          options?.rulesTruncated === true,
        )
      : "current"
    const trailParts = [`v${entry.rev}`]
    if (entry.count > 1) trailParts.push(`${entry.count}x`)
    if (basisState === "changed") trailParts.push("updated")
    else if (basisState === "retired") trailParts.push("retired")

    rules.push({
      id: entry.id,
      rev: entry.rev,
      text,
      count: entry.count,
      sources: orderedSources,
      sourcesLabel,
      trailText: trailParts.join(" · "),
      basisState,
    })
  }

  rules.sort((a, b) => {
    if (b.count !== a.count) return b.count - a.count
    if (a.id !== b.id) return a.id < b.id ? -1 : 1
    return b.rev - a.rev
  })

  const uniqueRuleCount = uniqueIds.size
  const headline =
    rules.length === 0
      ? "No project rules cited"
      : `${uniqueRuleCount} ${uniqueRuleCount === 1 ? "rule" : "rules"} cited · ${totalUses} ${totalUses === 1 ? "use" : "uses"}`

  return {
    rules,
    uniqueRuleCount,
    totalUses,
    headline,
  }
}

export const workDispositions = [
  "pending",
  "added",
  "undone",
  "manual_revert",
  "none",
] as const

export type WorkDisposition = (typeof workDispositions)[number]

const workDispositionLookup: Readonly<Record<WorkDisposition, true>> = {
  pending: true,
  added: true,
  undone: true,
  manual_revert: true,
  none: true,
}

export function parseWorkDisposition(raw: string): WorkDisposition | undefined {
  return Object.hasOwn(workDispositionLookup, raw) ? (raw as WorkDisposition) : undefined
}

export const pullRequestStatuses = ["draft", "open", "merged", "closed"] as const

export type PullRequestStatus = (typeof pullRequestStatuses)[number]

const pullRequestStatusMeta: Readonly<
  Record<PullRequestStatus, { readonly word: string; readonly tone: ActivityStatusTone }>
> = {
  draft: { word: "Draft", tone: "neutral" },
  open: { word: "Open", tone: "active" },
  merged: { word: "Merged", tone: "good" },
  closed: { word: "Closed", tone: "warning" },
}

export function parsePullRequestStatus(raw: string): PullRequestStatus | undefined {
  return Object.hasOwn(pullRequestStatusMeta, raw)
    ? (raw as PullRequestStatus)
    : undefined
}

export interface LinkedPullRequestInput {
  readonly number: number
  readonly status: string
  readonly title?: string | null
  readonly url?: string | null
}

export interface OutcomeSummaryInput {
  readonly verificationExitCode?: number | null
  readonly verificationCommand?: string | null
  readonly workDisposition?: string | null
  readonly targetBranch?: string | null
  readonly changedFiles?: number | null
  readonly pullRequest?: LinkedPullRequestInput | null
}

export interface VerificationOutcomeView {
  readonly exitCode: number
  readonly passed: boolean
  readonly label: string
  readonly command: string | null
  readonly tone: ActivityStatusTone
}

export interface WorkOutcomeView {
  readonly disposition: WorkDisposition
  readonly label: string
  readonly targetBranch: string | null
  readonly changedFiles: number | null
  readonly tone: ActivityStatusTone
}

export interface PullRequestOutcomeView {
  readonly number: number
  readonly status: PullRequestStatus | "unknown"
  readonly label: string
  readonly title: string | null
  readonly url: string | null
  readonly tone: ActivityStatusTone
}

export interface OutcomeItemView {
  readonly kind: "verification" | "work" | "pullRequest"
  readonly label: string
  readonly tone: ActivityStatusTone
}

export interface OutcomeSummaryView {
  readonly verification: VerificationOutcomeView | null
  readonly work: WorkOutcomeView | null
  readonly pullRequest: PullRequestOutcomeView | null
  readonly items: readonly OutcomeItemView[]
  readonly overallTone: ActivityStatusTone
  readonly headline: string
}

export function buildOutcomeSummary(input: OutcomeSummaryInput): OutcomeSummaryView {
  let verification: VerificationOutcomeView | null = null
  if (
    input.verificationExitCode !== undefined &&
    input.verificationExitCode !== null &&
    Number.isFinite(input.verificationExitCode)
  ) {
    const exitCode = Math.trunc(input.verificationExitCode)
    const passed = exitCode === 0
    const command = input.verificationCommand?.trim() || null
    verification = {
      exitCode,
      passed,
      label: passed ? "Checks passed (exit 0)" : `Checks failed (exit ${exitCode})`,
      command,
      tone: passed ? "good" : "bad",
    }
  }

  const targetBranch = input.targetBranch?.trim() || null
  const changedFiles =
    input.changedFiles !== undefined &&
    input.changedFiles !== null &&
    Number.isFinite(input.changedFiles) &&
    input.changedFiles >= 0
      ? Math.round(input.changedFiles)
      : null
  const parsedDisposition = input.workDisposition
    ? parseWorkDisposition(input.workDisposition)
    : undefined

  let work: WorkOutcomeView | null = null
  if (parsedDisposition === "added") {
    work = {
      disposition: "added",
      label: targetBranch ? `Added to ${targetBranch}` : "Added",
      targetBranch,
      changedFiles,
      tone: "good",
    }
  } else if (parsedDisposition === "undone") {
    work = {
      disposition: "undone",
      label: "Undone",
      targetBranch,
      changedFiles,
      tone: "warning",
    }
  } else if (parsedDisposition === "manual_revert") {
    work = {
      disposition: "manual_revert",
      label: targetBranch ? `Reverted in git on ${targetBranch}` : "Reverted in git",
      targetBranch,
      changedFiles,
      tone: "warning",
    }
  } else if (parsedDisposition === "pending") {
    const pendingLabel =
      changedFiles !== null && changedFiles > 0
        ? `${changedFiles} ${changedFiles === 1 ? "file" : "files"} not added yet`
        : targetBranch
          ? `Not in ${targetBranch} yet`
          : "Not added yet"
    work = {
      disposition: "pending",
      label: pendingLabel,
      targetBranch,
      changedFiles,
      tone: changedFiles !== null && changedFiles > 0 ? "active" : "neutral",
    }
  } else if (changedFiles !== null && changedFiles > 0) {
    work = {
      disposition: parsedDisposition ?? "none",
      label: `${changedFiles} ${changedFiles === 1 ? "file" : "files"} changed`,
      targetBranch,
      changedFiles,
      tone: "neutral",
    }
  }

  let pullRequest: PullRequestOutcomeView | null = null
  if (
    input.pullRequest &&
    Number.isFinite(input.pullRequest.number) &&
    Math.trunc(input.pullRequest.number) > 0
  ) {
    const prNumber = Math.trunc(input.pullRequest.number)
    const parsedStatus = parsePullRequestStatus(input.pullRequest.status)
    const meta = parsedStatus ? pullRequestStatusMeta[parsedStatus] : null
    pullRequest = {
      number: prNumber,
      status: parsedStatus ?? "unknown",
      label: meta ? `PR #${prNumber} · ${meta.word}` : `PR #${prNumber}`,
      title: input.pullRequest.title?.trim() || null,
      url: input.pullRequest.url?.trim() || null,
      tone: meta ? meta.tone : "neutral",
    }
  }

  const items: OutcomeItemView[] = []
  if (verification) {
    items.push({
      kind: "verification",
      label: verification.label,
      tone: verification.tone,
    })
  }
  if (work) {
    items.push({ kind: "work", label: work.label, tone: work.tone })
  }
  if (pullRequest) {
    items.push({
      kind: "pullRequest",
      label: pullRequest.label,
      tone: pullRequest.tone,
    })
  }

  let overallTone: ActivityStatusTone = "neutral"
  if (items.some((item) => item.tone === "bad")) {
    overallTone = "bad"
  } else if (items.some((item) => item.tone === "warning")) {
    overallTone = "warning"
  } else if (items.some((item) => item.tone === "good")) {
    overallTone = "good"
  } else if (items.some((item) => item.tone === "active")) {
    overallTone = "active"
  }

  return {
    verification,
    work,
    pullRequest,
    items,
    overallTone,
    headline:
      items.length > 0
        ? items.map((item) => item.label).join(" · ")
        : "No outcome recorded yet",
  }
}

export interface ChatActivityInput {
  readonly context: ContextUsageInput
  readonly timeline: TimelineBucketsInput
  readonly tools: ToolSummaryInput
  readonly steers: SteerSummaryInput | readonly SteerEventInput[]
  readonly citedRules: readonly CitedRuleInput[]
  readonly ruleOptions?: RuleUsageSummaryOptions
  readonly outcome: OutcomeSummaryInput
}

export interface ChatActivityScorecard {
  readonly context: ContextUsageView
  readonly timeline: TimelineBreakdownView
  readonly tools: ToolSummaryView
  readonly steers: SteerSummaryView
  readonly citedRules: RuleUsageSummaryView
  readonly outcome: OutcomeSummaryView
}

export function buildChatActivityScorecard(
  input: ChatActivityInput,
): ChatActivityScorecard {
  return {
    context: formatContextUsage(input.context),
    timeline: buildTimelineBreakdown(input.timeline),
    tools: buildToolSummary(input.tools),
    steers: buildSteerSummary(input.steers),
    citedRules: buildRuleUsageSummary(input.citedRules, input.ruleOptions),
    outcome: buildOutcomeSummary(input.outcome),
  }
}

export interface ChatActivityState {
  readonly context: ContextUsageInput
  readonly timeline: TimelineBucketsInput
  readonly tools: ToolSummaryInput
  readonly steers: readonly SteerEventInput[]
  readonly citedRules: readonly CitedRuleInput[]
  readonly activeRules: readonly ActiveProjectRuleInput[]
  readonly rulesTruncated: boolean
  readonly outcome: OutcomeSummaryInput
}

export function createChatActivityState(
  contextWindowTokens = 200_000,
): ChatActivityState {
  return {
    context: { contextWindowTokens },
    timeline: {
      queueWaitMs: 0,
      toolExecMs: 0,
      waitingOnUserPermissionMs: 0,
      waitingOnUserQuestionMs: 0,
      waitingOnHelperScreeningMs: 0,
      agentComputeMs: 0,
    },
    tools: {
      totalCalls: 0,
      maxCallsInTurn: 0,
      executedCalls: 0,
      faultCalls: 0,
      blockedCalls: 0,
      cancelledCalls: 0,
      maxConsecutiveFailures: 0,
      editOscillations: 0,
    },
    steers: [],
    citedRules: [],
    activeRules: [],
    rulesTruncated: false,
    outcome: {},
  }
}

export type ToolCallDisposition = "ok" | "fault" | "blocked" | "cancelled"

export type ChatActivityEvent =
  | {
      readonly kind: "contextReported"
      readonly usedTokens?: number | null
      readonly sizeTokens?: number | null
      readonly addInputTokens?: number
      readonly addOutputTokens?: number
      readonly addReasoningTokens?: number
      readonly addCacheReadTokens?: number
      readonly cost?: UsageCostInput | null
    }
  | {
      readonly kind: "timelineAdded"
      readonly delta: Partial<TimelineBucketsInput>
    }
  | {
      readonly kind: "turnToolsSettled"
      readonly dispositions: readonly ToolCallDisposition[]
      readonly consecutiveFailures?: number
      readonly editOscillations?: number
    }
  | {
      readonly kind: "steerRecorded"
      readonly event: SteerEventInput
    }
  | {
      readonly kind: "ruleCited"
      readonly citation: CitedRuleInput
    }
  | {
      readonly kind: "activeRulesUpdated"
      readonly rules: readonly ActiveProjectRuleInput[]
      readonly truncated?: boolean
    }
  | {
      readonly kind: "outcomeUpdated"
      readonly patch: Partial<OutcomeSummaryInput>
    }

export function stepChatActivity(
  state: ChatActivityState,
  event: ChatActivityEvent,
): ChatActivityState {
  switch (event.kind) {
    case "contextReported": {
      const nextInput =
        nonNegativeInt(state.context.inputTokens) + nonNegativeInt(event.addInputTokens)
      const nextOutput =
        nonNegativeInt(state.context.outputTokens) + nonNegativeInt(event.addOutputTokens)
      const nextReasoning =
        nonNegativeInt(state.context.reasoningTokens) +
        nonNegativeInt(event.addReasoningTokens)
      const nextCache =
        nonNegativeInt(state.context.cacheReadTokens) +
        nonNegativeInt(event.addCacheReadTokens)
      return {
        ...state,
        context: {
          ...state.context,
          ...(event.usedTokens !== undefined ? { usedTokens: event.usedTokens } : {}),
          ...(event.sizeTokens !== undefined ? { sizeTokens: event.sizeTokens } : {}),
          inputTokens: nextInput,
          outputTokens: nextOutput,
          reasoningTokens: nextReasoning,
          cacheReadTokens: nextCache,
          ...(event.cost !== undefined ? { cost: event.cost } : {}),
        },
      }
    }
    case "timelineAdded":
      return {
        ...state,
        timeline: {
          queueWaitMs:
            state.timeline.queueWaitMs + nonNegativeInt(event.delta.queueWaitMs),
          toolExecMs: state.timeline.toolExecMs + nonNegativeInt(event.delta.toolExecMs),
          waitingOnUserPermissionMs:
            state.timeline.waitingOnUserPermissionMs +
            nonNegativeInt(event.delta.waitingOnUserPermissionMs),
          waitingOnUserQuestionMs:
            state.timeline.waitingOnUserQuestionMs +
            nonNegativeInt(event.delta.waitingOnUserQuestionMs),
          waitingOnHelperScreeningMs:
            state.timeline.waitingOnHelperScreeningMs +
            nonNegativeInt(event.delta.waitingOnHelperScreeningMs),
          agentComputeMs:
            state.timeline.agentComputeMs + nonNegativeInt(event.delta.agentComputeMs),
        },
      }
    case "turnToolsSettled": {
      let ok = 0
      let fault = 0
      let blocked = 0
      let cancelled = 0
      for (const disposition of event.dispositions) {
        switch (disposition) {
          case "ok":
            ok += 1
            break
          case "fault":
            fault += 1
            break
          case "blocked":
            blocked += 1
            break
          case "cancelled":
            cancelled += 1
            break
        }
      }
      const turnTotal = ok + fault + blocked + cancelled
      return {
        ...state,
        tools: {
          totalCalls: state.tools.totalCalls + turnTotal,
          maxCallsInTurn: Math.max(state.tools.maxCallsInTurn, turnTotal),
          executedCalls: state.tools.executedCalls + ok + fault,
          faultCalls: state.tools.faultCalls + fault,
          blockedCalls: state.tools.blockedCalls + blocked,
          cancelledCalls: state.tools.cancelledCalls + cancelled,
          maxConsecutiveFailures: Math.max(
            state.tools.maxConsecutiveFailures,
            nonNegativeInt(event.consecutiveFailures),
          ),
          editOscillations:
            state.tools.editOscillations + nonNegativeInt(event.editOscillations),
        },
      }
    }
    case "steerRecorded":
      return {
        ...state,
        steers: [...state.steers, event.event],
      }
    case "ruleCited":
      return {
        ...state,
        citedRules: [...state.citedRules, event.citation],
      }
    case "activeRulesUpdated":
      return {
        ...state,
        activeRules: event.rules,
        rulesTruncated: event.truncated === true,
      }
    case "outcomeUpdated":
      return {
        ...state,
        outcome: {
          ...state.outcome,
          ...event.patch,
        },
      }
  }
}

export function scorecardOfState(state: ChatActivityState): ChatActivityScorecard {
  return buildChatActivityScorecard({
    context: state.context,
    timeline: state.timeline,
    tools: state.tools,
    steers: state.steers,
    citedRules: state.citedRules,
    ...(state.activeRules.length > 0 || state.rulesTruncated
      ? {
          ruleOptions: {
            activeRules: state.activeRules,
            rulesTruncated: state.rulesTruncated,
          },
        }
      : {}),
    outcome: state.outcome,
  })
}
