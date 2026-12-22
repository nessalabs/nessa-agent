import type { OwnerAsk } from "./workspace-index"

export type EasyChoices = "you" | "wait" | "helper"

export const easyChoiceOptions: readonly {
  readonly id: EasyChoices
  readonly label: string
  readonly short: string
}[] = [
  { id: "you", label: "Wait for me", short: "You" },
  { id: "wait", label: "Pick after a wait", short: "Wait" },
  { id: "helper", label: "Helper answers", short: "Helper" },
]

export interface HelperSettings {
  readonly screen: boolean
  readonly sendBack: boolean
  readonly easyChoices: EasyChoices
  readonly easyAfterSeconds: number
  readonly askWhy: boolean
  readonly ruleQuestions: boolean
  readonly agent?: string
  readonly model?: string
}

export const helperSettingKeys = [
  "screen",
  "sendBack",
  "askWhy",
  "ruleQuestions",
] as const satisfies readonly (keyof HelperSettings)[]

export type HelperSettingKey = (typeof helperSettingKeys)[number]

const GUESSES_BEFORE_SUGGESTING = 20
const SUGGEST_AT_PERCENT = 80

export function suggestsHelperAnswers(
  settings: HelperSettings,
  totals: Pick<DecisionTotals, "guessed" | "predicted">,
): boolean {
  return (
    settings.screen &&
    settings.easyChoices !== "helper" &&
    totals.predicted >= GUESSES_BEFORE_SUGGESTING &&
    totals.guessed * 100 >= totals.predicted * SUGGEST_AT_PERCENT
  )
}

export function agreementCopy(guessed: number, predicted: number): string {
  const count = agreementCount(guessed, predicted)
  return predicted <= 0 ? count : `Guessed your choice in ${count}`
}

export function agreementCount(guessed: number, predicted: number): string {
  if (predicted <= 0) return "No predictions yet"
  return `${guessed} of ${predicted} decision${predicted === 1 ? "" : "s"}`
}

export const helperOff: HelperSettings = {
  screen: false,
  sendBack: false,
  easyChoices: "wait",
  easyAfterSeconds: 300,
  askWhy: false,
  ruleQuestions: false,
}

export const helperDefault: HelperSettings = {
  screen: true,
  sendBack: false,
  easyChoices: "wait",
  easyAfterSeconds: 300,
  askWhy: true,
  ruleQuestions: true,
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
  readonly projectId?: string
  readonly ruleId?: string
  readonly ruleRev?: number
}

export type DecidedBy = "you" | "helper" | "sent-back"

export interface RecentDecision {
  readonly askId: string
  readonly sessionId?: string
  readonly question: string
  readonly answer: string
  readonly by: DecidedBy
  readonly against: boolean
  readonly canShowAnyway?: true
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
  readonly helper: HelperScopeState
  readonly notes: readonly HelperNote[]
  readonly notesTruncated?: boolean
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
  readonly atMs: number
}

export interface HelperReturn {
  readonly sessionId: string
  readonly askId: string
  readonly question: string
  readonly why: string
  readonly atMs: number
}

export interface HelperQueue {
  readonly screening: number
  readonly answered: readonly HelperAnswer[]
  readonly returned: readonly HelperReturn[]
  readonly truncated: boolean
  readonly failed: boolean
}

export const emptyHelperQueue: HelperQueue = {
  screening: 0,
  answered: [],
  returned: [],
  truncated: false,
  failed: false,
}

function newestFirst<T extends { readonly atMs: number }>(items: readonly T[]) {
  return [...items].sort((a, b) => b.atMs - a.atMs)
}

export function joinHelperQueues(queues: readonly HelperQueue[]): HelperQueue {
  return {
    screening: queues.reduce((all, each) => all + each.screening, 0),
    answered: newestFirst(queues.flatMap((each) => each.answered)),
    returned: newestFirst(queues.flatMap((each) => each.returned)),
    truncated: queues.some((each) => each.truncated),
    failed: queues.some((each) => each.failed),
  }
}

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
  | {
      readonly kind: "setEasyChoices"
      readonly easyChoices: EasyChoices
      readonly easyAfterSeconds: number
    }
  | { readonly kind: "inherit" }
  | { readonly kind: "own" }
  | { readonly kind: "setModel"; readonly agent: string; readonly model: string }
  | { readonly kind: "clearModel" }

export type RuleAnswer = "done" | "stale" | "refused" | "unavailable"

export type ReasonAnswer = "saved" | "late" | "refused" | "unavailable"

export type ForgetAnswer = "done" | "gone" | "refused" | "unavailable"

export type HelperSaved =
  | { readonly status: "done"; readonly helper: HelperScopeState }
  | { readonly status: "stale" | "refused" | "unavailable" }

export type ShowAnywayAnswer =
  "shown" | "not-returned" | "another-open" | "deleted" | "refused" | "unavailable"

export type ShownAnyway =
  | { readonly answer: "shown"; readonly askId: string }
  | { readonly answer: Exclude<ShowAnywayAnswer, "shown"> }

export const showAnywayWords: Readonly<Record<ShowAnywayAnswer, string>> = {
  shown: "It is back in Decisions.",
  "not-returned": "This was already shown again.",
  "another-open": "Another question is open in that chat. Answer it, then try again.",
  deleted: "That chat is no longer there.",
  refused: "That is not yours to change.",
  unavailable: "Could not reach the gateway. Try again.",
}

export function canRetryShowAnyway(answer: ShowAnywayAnswer | undefined): boolean {
  return answer === undefined || answer === "another-open" || answer === "unavailable"
}

export const helperSaveWords: Readonly<
  Record<Exclude<HelperSaved["status"], "done">, string>
> = {
  stale: "Not saved: these settings changed elsewhere. Check them, then try again.",
  refused: "Not saved: that change is not allowed here.",
  unavailable: "Could not reach the gateway to save that. Try again.",
}

export const noteWords: Readonly<Record<Exclude<ForgetAnswer, "done">, string>> = {
  gone: "That note was already gone.",
  refused: "Not deleted: that note is not yours to change.",
  unavailable: "Could not reach the gateway to delete that. Try again.",
}

export function latestHelper(
  read: HelperScopeState,
  saved: HelperScopeState | undefined,
): HelperScopeState {
  return saved !== undefined && saved.rev > read.rev ? saved : read
}

export function helperFor(insights: Pick<DecisionInsights, "helper">): HelperSettings {
  return insights.helper.own ?? insights.helper.defaults
}

export function inherits(insights: Pick<DecisionInsights, "helper">): boolean {
  return insights.helper.own === undefined
}

export interface HelperScopeState {
  readonly defaults: HelperSettings
  readonly own?: HelperSettings
  readonly rev: number
}

export type HelperTransitionResult =
  | { readonly status: "done"; readonly next: HelperScopeState }
  | { readonly status: "stale" | "refused"; readonly next: HelperScopeState }

function dropModel(settings: HelperSettings): HelperSettings {
  const { agent: _agent, model: _model, ...rest } = settings
  return rest
}

function changedSettings(
  settings: HelperSettings,
  change: Exclude<HelperChange, { readonly kind: "inherit" | "own" }>,
): HelperSettings | undefined {
  switch (change.kind) {
    case "set":
      return { ...settings, [change.key]: change.on }
    case "setEasyChoices":
      return {
        ...settings,
        easyChoices: change.easyChoices,
        easyAfterSeconds: change.easyAfterSeconds,
      }
    case "setModel":
      return change.agent.trim() && change.model.trim()
        ? { ...settings, agent: change.agent, model: change.model }
        : undefined
    case "clearModel":
      return dropModel(settings)
  }
}

export function applyHelperSettingsChange(
  state: HelperScopeState,
  scopedProject: boolean,
  change: HelperChange,
  baseRev: number,
): HelperTransitionResult {
  if (baseRev !== state.rev) return { status: "stale", next: state }
  const { defaults } = state
  const rev = state.rev + 1
  if (change.kind === "inherit" || change.kind === "own") {
    if (!scopedProject) return { status: "refused", next: state }
    const own = change.kind === "own" ? (state.own ?? defaults) : undefined
    return { status: "done", next: { defaults, ...(own ? { own } : {}), rev } }
  }
  const settings = changedSettings(
    scopedProject ? (state.own ?? defaults) : defaults,
    change,
  )
  if (!settings) return { status: "refused", next: state }
  return {
    status: "done",
    next: scopedProject
      ? { defaults, own: settings, rev }
      : { ...state, defaults: settings, rev },
  }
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
