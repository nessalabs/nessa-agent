export type ScorecardTab = "overview" | "tools" | "rules" | "steers"

export type Standing =
  | { readonly state: "working" }
  | { readonly state: "stopped" }
  | {
      readonly state: "ready"
      readonly isPushed: boolean | null
      readonly stillFailing: string | null
    }
  | { readonly state: "needs_ok"; readonly tool: string }
  | { readonly state: "needs_answer"; readonly question: string }
  | { readonly state: "stuck"; readonly failedTimes: number }

export type TestsStand =
  | { readonly state: "passed" | "failing"; readonly command: string }
  | { readonly state: "not_run" }

export interface TimeSpent {
  readonly totalMs: number
  readonly waitedOnYouMs: number
  readonly longestWait: { readonly ms: number; readonly on: string } | null
}

export interface ScorecardOverview {
  readonly standing: Standing
  readonly tests: TestsStand | null
  readonly changes: { readonly additions: number; readonly deletions: number } | null
  readonly rules: { readonly corrected: number } | null
  readonly steers: number | null
  readonly toolCalls: number | null
  readonly costMicros: number | null
  readonly time: TimeSpent | null
}

export interface ChatSpot {
  readonly turnId: string
  readonly toolCallId?: string
}

export interface Part<T> {
  readonly items: readonly T[]
  readonly more: { readonly left: number; readonly cursor: string } | null
}

export interface After {
  readonly cursor: string
  readonly limit: number
}

export type ToolGroupKind = "command" | "edit" | "read" | "search" | "other"

export type ToolFailure =
  "exit_code" | "timed_out" | "refused_by_rule" | "connection" | "agent_error"

export type ToolRunEnd =
  | { readonly state: "waiting" | "running" }
  | { readonly state: "completed"; readonly ms: number | null }
  | { readonly state: "failed"; readonly why: ToolFailure | null }
  | { readonly state: "not_run"; readonly by: "you" | "stop" }

export interface ToolRun {
  readonly id: string
  readonly turn: number
  readonly turnText: string
  readonly spot: ChatSpot
  readonly end: ToolRunEnd
}

export interface ToolGroup {
  readonly key: string
  readonly kind: ToolGroupKind
  readonly target: string
  readonly runs: number
  readonly failures: number
  readonly isFailing: boolean
  readonly latest: ToolRun
}

export type ToolSectionId = "failing" | "failed" | "command" | "edit" | "look" | "other"

export interface ToolSection {
  readonly id: ToolSectionId
  readonly count: number
  readonly groups: Part<ToolGroup>
}

export type ToolShow = "everything" | "look" | "edit" | "command" | "failed"

export interface ToolAsk {
  readonly find: string
  readonly show: ToolShow
}

export type RuleState = "corrected" | "followed" | "not_used" | "told"

export interface RuleUse {
  readonly id: string
  readonly turn: number
  readonly note: string
  readonly spot: ChatSpot
}

export interface ScorecardRule {
  readonly id: string
  readonly rev: number
  readonly text: string
  readonly state: RuleState
  readonly uses: readonly RuleUse[]
}

export type SteerKind =
  "steered" | "stopped" | "refused" | "other_answer" | "changed_plan" | "undone"

export interface Steer {
  readonly id: string
  readonly kind: SteerKind
  readonly words: string | null
  readonly atMs: number
  readonly sentAtMs: number | null
  readonly chatTitle: string
  readonly before: string
  readonly target: string | null
  readonly after: string | null
}

export type SteerPlace = "chat" | "project" | "everywhere"
export type SteerDays = 7 | 30

export interface SteerAsk {
  readonly place: SteerPlace
  readonly kind: SteerKind | "any"
  readonly days: SteerDays | null
  readonly isUnsentOnly: boolean
}

export interface SteerSend {
  readonly requestId: string
  readonly steerIds: readonly string[]
  readonly prompt: string
  readonly agentId: string
  readonly place: SteerPlace
}

export interface ScorecardAgent {
  readonly id: string
  readonly name: string
}

export const everyTool: ToolAsk = { find: "", show: "everything" }

export const chatSteers: SteerAsk = {
  place: "chat",
  kind: "any",
  days: null,
  isUnsentOnly: false,
}

export const firstGroups = ({ find, show }: ToolAsk): number =>
  show === "everything" && find.trim() === "" ? 5 : 20

export const firstRuns = 5
export const moreAtOnce = 20

export function passedLater(runs: readonly ToolRun[], at: number): boolean {
  return (
    runs[at]?.end.state === "failed" &&
    runs.slice(0, at).some((newer) => newer.end.state === "completed")
  )
}
