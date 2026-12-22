import type { OwnerAsk } from "./workspace-index"

export interface HelperSettings {
  readonly screen: boolean
  readonly sendBack: boolean
  readonly answer: boolean
  readonly askWhy: boolean
  readonly ruleQuestions: boolean
}

export const helperSettingKeys = [
  "screen",
  "sendBack",
  "answer",
  "askWhy",
  "ruleQuestions",
] as const satisfies readonly (keyof HelperSettings)[]

export type HelperSettingKey = (typeof helperSettingKeys)[number]

export const helperOff: HelperSettings = {
  screen: false,
  sendBack: false,
  answer: false,
  askWhy: false,
  ruleQuestions: false,
}

export interface DecisionTotals {
  readonly decided: number
  readonly byYou: number
  readonly byHelper: number
  readonly against: number
  readonly sentBack: number
  readonly guessed: number
  readonly predicted: number
  readonly rules: number
}

export interface DecisionDay {
  readonly dayMs: number
  readonly byYou: number
  readonly byHelper: number
}

export interface ProjectRow {
  readonly projectId: string
  readonly name: string
  readonly totals: DecisionTotals
  readonly vision: boolean
}

export interface RuleOrigin {
  readonly askId: string
  readonly assumption?: number
}

export interface ProjectRule {
  readonly id: string
  readonly rev: number
  readonly text: string
  readonly source: string
  readonly from?: RuleOrigin
}

export interface ProjectRulesList {
  readonly rules: readonly ProjectRule[]
  readonly truncated: boolean
}

export interface RuleProposal {
  readonly id: string
  readonly text: string
  readonly source: string
  readonly ruleId?: string
  readonly baseRev?: number
  readonly stale?: boolean
}

export interface HelperNote {
  readonly id: string
  readonly text: string
  readonly source: string
}

export type DecidedBy = "you" | "helper" | "sent-back"

export interface RecentDecision {
  readonly askId: string
  readonly question: string
  readonly answer: string
  readonly by: DecidedBy
  readonly against: boolean
  readonly taught?: string
}

export interface AgentGuess {
  readonly text: string
  readonly count: number
}

export interface RuleQuestion {
  readonly sessionId: string
  readonly askId: string
  readonly question: string
}

export interface DecisionInsights {
  readonly projectId: string | null
  readonly days: readonly DecisionDay[]
  readonly totals: DecisionTotals
  readonly projects: readonly ProjectRow[]
  readonly helper: {
    readonly defaults: HelperSettings
    readonly own?: HelperSettings
    readonly rev: number
  }
  readonly notes: readonly HelperNote[]
  readonly proposals: readonly RuleProposal[]
  readonly guesses: readonly AgentGuess[]
  readonly nextQuestion?: RuleQuestion
  readonly recent: readonly RecentDecision[]
  readonly truncated?: boolean
}

export interface HelperAnswer {
  readonly sessionId: string
  readonly askId: string
  readonly question: string
  readonly answer: string
  readonly why: string
  readonly projectName: string
}

export interface HelperReturn {
  readonly sessionId: string
  readonly askId: string
  readonly question: string
  readonly why: string
}

export interface HelperQueue {
  readonly screening: number
  readonly answered: readonly HelperAnswer[]
  readonly returned: readonly HelperReturn[]
}

export const emptyHelperQueue: HelperQueue = { screening: 0, answered: [], returned: [] }

export type RuleChange =
  | { readonly kind: "confirm"; readonly text: string; readonly from?: RuleOrigin }
  | {
      readonly kind: "accept"
      readonly proposalId: string
      readonly text: string
      readonly ruleId?: string
      readonly baseRev?: number
    }
  | {
      readonly kind: "edit"
      readonly ruleId: string
      readonly baseRev: number
      readonly text: string
    }
  | { readonly kind: "retire"; readonly ruleId: string; readonly baseRev: number }
  | { readonly kind: "reject"; readonly proposalId: string }
  | {
      readonly kind: "decline"
      readonly ruleId?: string
      readonly baseRev?: number
      readonly text?: string
      readonly askId?: string
    }

export type HelperChange =
  | { readonly kind: "set"; readonly key: HelperSettingKey; readonly on: boolean }
  | { readonly kind: "inherit" }
  | { readonly kind: "own" }

export type RuleAnswer = "done" | "stale" | "refused" | "unavailable"

export type ReasonAnswer = "saved" | "late" | "refused" | "unavailable"

export type ChangeAnswer = "sent" | "gone" | "refused" | "unavailable"

export function helperFor(insights: Pick<DecisionInsights, "helper">): HelperSettings {
  return insights.helper.own ?? insights.helper.defaults
}

export function inherits(insights: Pick<DecisionInsights, "helper">): boolean {
  return insights.helper.own === undefined
}

export function percent(part: number, whole: number): number | undefined {
  if (whole <= 0) return undefined
  return Math.round((part / whole) * 100)
}

export function dayTotal(day: DecisionDay): number {
  return day.byYou + day.byHelper
}

export function chartTop(days: readonly DecisionDay[]): number {
  const most = Math.max(0, ...days.map(dayTotal))
  if (most <= 4) return 4
  const step = most <= 20 ? 5 : 10
  return Math.ceil(most / step) * step
}

export function findProjects(
  projects: readonly ProjectRow[],
  query: string,
): readonly ProjectRow[] {
  const words = query.trim().toLowerCase().replace(/^#/, "")
  if (!words) return projects
  return projects.filter((project) => project.name.toLowerCase().includes(words))
}

export type RuleBasisState = "current" | "changed" | "retired" | "unknown"

export function ruleState(
  rules: readonly ProjectRule[],
  basis: { readonly id: string; readonly rev: number },
  truncated = false,
): RuleBasisState {
  const rule = rules.find((each) => each.id === basis.id)
  if (!rule) return truncated ? "unknown" : "retired"
  return rule.rev === basis.rev ? "current" : "changed"
}

export function hasStaleRuleBasis(
  ask: Pick<OwnerAsk, "assumptions">,
  rules: readonly ProjectRule[] | undefined,
  truncated = false,
): boolean {
  if (!rules || !ask.assumptions?.length) return false
  return ask.assumptions.some((assumption) => {
    if (assumption.basis !== "rule") return false
    const state = ruleState(rules, assumption.rule, truncated)
    return state === "changed" || state === "retired"
  })
}

export function proposalStale(
  proposal: Pick<RuleProposal, "stale" | "ruleId" | "baseRev">,
  rules: readonly ProjectRule[] | undefined,
  truncated = false,
): boolean {
  if (proposal.stale === true) return true
  if (
    proposal.ruleId !== undefined &&
    proposal.baseRev !== undefined &&
    rules !== undefined
  ) {
    const state = ruleState(
      rules,
      { id: proposal.ruleId, rev: proposal.baseRev },
      truncated,
    )
    return state === "changed" || state === "retired"
  }
  return false
}

export const maxRuleTextBytes = 240

export function fitRuleText(raw: string, maxBytes = maxRuleTextBytes): string {
  const trimmed = raw.trim()
  let bytes = 0
  let out = ""
  for (const ch of trimmed) {
    const cp = ch.codePointAt(0) ?? 0
    const width = cp <= 0x7f ? 1 : cp <= 0x7ff ? 2 : cp <= 0xffff ? 3 : 4
    if (bytes + width > maxBytes) break
    bytes += width
    out += ch
  }
  return out.trimEnd()
}

export const reasonAsksPerWindow = 3
