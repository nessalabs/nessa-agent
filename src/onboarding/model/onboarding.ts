import type { AgentDescription, AgentsListDetailsResult } from "@nessa/client/internal"
import type { LingerView } from "./linger"

export type AgentId = string

export type AgentReadiness =
  | "ready"
  | "needs-authentication"
  | "not-installed"
  | "not-configured"
  | "unverified"
  | "not-supported"
  | "unknown"

export type AgentReadinessFailure = "unreachable" | "unreadable"

export type AgentReadinessReport = Readonly<Partial<Record<AgentId, AgentReadiness>>>

export interface AgentChoice {
  id: AgentId
  name: string
  supported: boolean
  offeredAtSetup: boolean
  description: AgentDescription
}

export interface DescribedStamp {
  readonly gatewayEpoch: string
  readonly snapshotId: number
}

export function supersedes(
  held: DescribedStamp | undefined,
  next: DescribedStamp,
): boolean {
  return (
    held === undefined ||
    next.gatewayEpoch !== held.gatewayEpoch ||
    next.snapshotId >= held.snapshotId
  )
}

export interface AgentDescriptions {
  begin(bundled: AgentsListDetailsResult): void
  learn(answer: AgentsListDetailsResult): void
  choices(): readonly AgentChoice[]
  stamp(): DescribedStamp | undefined
  atOrAfter(stamp: DescribedStamp): boolean
  subscribe(watcher: () => void): () => void
  subscribeStamp(watcher: () => void): () => void
}

export function createAgentDescriptions(): AgentDescriptions {
  let described: readonly AgentChoice[] = Object.freeze([])
  let describedAt: DescribedStamp | undefined
  const watchers = new Set<() => void>()
  const stampWatchers = new Set<() => void>()
  const watch = (all: Set<() => void>) => (watcher: () => void) => {
    all.add(watcher)
    return () => {
      all.delete(watcher)
    }
  }
  return {
    begin(bundled) {
      if (describedAt !== undefined) return
      described = choicesFrom(bundled)
      for (const watcher of watchers) watcher()
    },
    learn(answer) {
      if (!supersedes(describedAt, answer)) return
      describedAt = { gatewayEpoch: answer.gatewayEpoch, snapshotId: answer.snapshotId }
      if (!sameDescriptions(described, answer)) {
        described = choicesFrom(answer)
        for (const watcher of watchers) watcher()
      }
      for (const watcher of stampWatchers) watcher()
    },
    choices: () => described,
    stamp: () => describedAt,
    atOrAfter: (stamp) =>
      describedAt !== undefined &&
      describedAt.gatewayEpoch === stamp.gatewayEpoch &&
      supersedes(stamp, describedAt),
    subscribe: watch(watchers),
    subscribeStamp: watch(stampWatchers),
  }
}

function choicesFrom(answer: AgentsListDetailsResult): readonly AgentChoice[] {
  return Object.freeze(
    answer.items.map((description) =>
      Object.freeze({
        id: description.name,
        name: description.displayName,
        supported: true,
        offeredAtSetup: description.offeredAtSetup,
        description,
      }),
    ),
  )
}

function sameDescriptions(
  held: readonly AgentChoice[],
  answer: AgentsListDetailsResult,
): boolean {
  return (
    held.length === answer.items.length &&
    JSON.stringify(held.map((choice) => choice.description)) ===
      JSON.stringify(answer.items)
  )
}

export const windowAgents: AgentDescriptions = createAgentDescriptions()

export const beginWithAgents = windowAgents.begin

export const learnAgents = windowAgents.learn

export const agentsStamp = windowAgents.stamp

export const subscribeAgents = windowAgents.subscribe

export const agentChoices = windowAgents.choices

export function setupAgents(): readonly AgentChoice[] {
  return agentChoices().filter((choice) => choice.offeredAtSetup)
}

export function teamProfileAgents(): readonly AgentId[] {
  return agentChoices()
    .filter((choice) => choice.description.runsTeamProfiles)
    .map((choice) => choice.id)
}

export function agentForCatalogProvider(provider: string): AgentId | undefined {
  return agentChoices().find((choice) => choice.description.catalogProvider === provider)
    ?.id
}

export type OnboardingStep = "welcome" | "agent" | "summon" | "linger" | "done"

export type OnboardingOutcome = "completed" | "dismissed"

export interface OnboardingState {
  step: OnboardingStep
  outcome?: OnboardingOutcome
  agent?: AgentId
  summon?: "shown" | "hidden"
  summonTaught?: boolean
  readiness?: AgentReadinessReport
  readinessFailure?: AgentReadinessFailure
  linger?: LingerView
}

export function beginOnboarding(): OnboardingState {
  return { step: "welcome" }
}

export function agentChoice(id: AgentId): AgentChoice | undefined {
  return agentChoices().find((choice) => choice.id === id)
}

function withAnswer(
  state: OnboardingState,
  readiness: AgentReadinessReport | undefined,
  readinessFailure: AgentReadinessFailure | undefined,
): OnboardingState {
  const answered = { ...state, readiness, readinessFailure }
  return keepChoosable(
    isPastPicker(state) && awaitsAnswer(state) && !agentStands(answered)
      ? leaveSummon({ ...answered, step: "agent" })
      : answered,
  )
}

function isPastPicker(state: OnboardingState): boolean {
  return state.step === "summon" || state.step === "linger"
}

function agentStands(state: OnboardingState): boolean {
  return state.agent === undefined || isChoosable(state, state.agent)
}

function keepChoosable(state: OnboardingState): OnboardingState {
  if (state.step !== "agent" && state.step !== "welcome") return state
  return agentStands(state) ? state : { ...state, agent: undefined }
}

function leaveSummon(state: OnboardingState): OnboardingState {
  const { summon: _summon, summonTaught: _taught, linger: _linger, ...kept } = state
  return kept
}

function awaitsAnswer(state: OnboardingState): boolean {
  return state.readiness === undefined && state.readinessFailure === undefined
}

export function recordReadiness(
  state: OnboardingState,
  readiness: AgentReadinessReport,
): OnboardingState {
  return withAnswer(state, readiness, undefined)
}

export function recordReadinessFailure(
  state: OnboardingState,
  reason: AgentReadinessFailure,
): OnboardingState {
  return withAnswer(state, undefined, reason)
}

export function clearReadiness(state: OnboardingState): OnboardingState {
  return withAnswer(state, undefined, undefined)
}

export function agentReadiness(state: OnboardingState, id: AgentId): AgentReadiness {
  if (!agentChoice(id)?.supported) return "not-supported"
  return state.readiness?.[id] ?? "unknown"
}

export function isChoosable(state: OnboardingState, id: AgentId): boolean {
  const readiness = agentReadiness(state, id)
  return readiness === "ready" || (readiness === "unknown" && awaitsAnswer(state))
}

export function startAgentChoice(state: OnboardingState): OnboardingState {
  return state.step === "welcome" ? { ...state, step: "agent" } : state
}

export function chooseAgent(state: OnboardingState, id: AgentId): OnboardingState {
  if (state.step !== "agent" || !agentChoice(id)?.offeredAtSetup) return state
  return isChoosable(state, id) ? { ...state, agent: id } : state
}

export function confirmAgent(state: OnboardingState): OnboardingState {
  if (state.step !== "agent") return state
  return state.agent ? { ...state, step: "summon" } : state
}

export function pressSummon(state: OnboardingState, showing: boolean): OnboardingState {
  if (state.step !== "summon") return state
  const summon = showing ? "shown" : "hidden"
  const summonTaught = state.summonTaught === true || !showing
  if (state.summon === summon && state.summonTaught === summonTaught) return state
  return { ...state, summon, summonTaught }
}

function previousStep(step: OnboardingStep): OnboardingStep | undefined {
  if (step === "agent") return "welcome"
  if (step === "summon") return "agent"
  if (step === "linger") return "summon"
  return undefined
}

export function canGoBack(state: OnboardingState): boolean {
  return previousStep(state.step) !== undefined
}

export function goBack(state: OnboardingState): OnboardingState {
  const step = previousStep(state.step)
  if (!step) return state
  const kept = leaveSummon(state)
  return step === "summon"
    ? { ...kept, step, summonTaught: true }
    : keepChoosable({ ...kept, step })
}

export function dismissOnboarding(state: OnboardingState): OnboardingState {
  return state.step === "done" ? state : { step: "done", outcome: "dismissed" }
}

export function showLinger(state: OnboardingState, view: LingerView): OnboardingState {
  if (state.step !== "summon" || view.shown === "not-applicable") return state
  return {
    step: "linger",
    agent: state.agent,
    readiness: state.readiness,
    readinessFailure: state.readinessFailure,
    linger: view,
  }
}

export function recordLinger(state: OnboardingState, view: LingerView): OnboardingState {
  if (state.step !== "linger" || view.shown === "not-applicable") return state
  return { ...state, linger: view }
}

export function completeOnboarding(state: OnboardingState): OnboardingState {
  if (state.step !== "summon" && state.step !== "linger") return state
  return { step: "done", outcome: "completed", agent: state.agent }
}

export function isOnboarding(state: OnboardingState): boolean {
  return state.step !== "done"
}

export function isOnboardingCompleted(state: OnboardingState): boolean {
  return state.step === "done" && state.outcome === "completed"
}
