import { ago } from "../../model/when"
import type { OwnerAsk } from "./workspace-index"
import { isScreeningAsk, screeningLabel } from "./waiting-decisions"
import { clockTime, dayLabel } from "../../model/day-label"

export type DecisionWriter = "session" | "pill" | "voice" | "auto_pick" | "helper"

export type DecisionOutcome =
  | { readonly state: "waiting" }
  | {
      readonly state: "decided"
      readonly text: string
      readonly choice?: number
      readonly settledBy: DecisionWriter
      readonly atMs: number
    }
  | {
      readonly state: "returned"
      readonly reason: string
      readonly settledBy: DecisionWriter
      readonly atMs: number
    }
  | { readonly state: "replaced"; readonly atMs: number }
  | { readonly state: "withdrawn"; readonly atMs: number }

export interface Decision {
  readonly ask: OwnerAsk
  readonly askedAtMs: number
  readonly outcome: DecisionOutcome
  readonly autoPick?:
    { readonly state: "due"; readonly atMs: number } | { readonly state: "paused" }
  readonly canShowAnyway?: true
}

export type DecisionState = DecisionOutcome["state"] | "screening"

export function stateOf(decision: Pick<Decision, "ask" | "outcome">): DecisionState {
  return decision.outcome.state === "waiting" && isScreeningAsk(decision.ask)
    ? "screening"
    : decision.outcome.state
}

export function toDecide(decisions: readonly Decision[]): number {
  return decisions.filter((decision) => stateOf(decision) === "waiting").length
}

export type DecisionsFilter = "waiting" | "all" | "decided"

export function decisionsInOrder(decisions: readonly Decision[]): readonly Decision[] {
  return [
    ...decisions.filter((decision) => stateOf(decision) === "waiting"),
    ...decisions.filter((decision) => stateOf(decision) === "screening"),
    ...decisions.filter((decision) => decision.outcome.state !== "waiting"),
  ]
}

export function decisionsFiltered(
  decisions: readonly Decision[],
  filter: DecisionsFilter,
): readonly Decision[] {
  if (filter === "all") return decisions
  return decisions.filter((decision) =>
    filter === "waiting"
      ? stateOf(decision) === "waiting"
      : decision.outcome.state !== "waiting",
  )
}

export function filterFor(decision: Decision | undefined): DecisionsFilter {
  return decision && stateOf(decision) === "waiting" ? "waiting" : "all"
}

export function answerLabel(decision: Decision): string | undefined {
  const outcome = decision.outcome
  if (outcome.state !== "decided") return undefined
  const choice =
    outcome.choice === undefined ? undefined : decision.ask.choices[outcome.choice]
  return choice?.label ?? "Your own words"
}

export function decisionLine(decision: Decision, now: number): string {
  const outcome = decision.outcome
  switch (outcome.state) {
    case "waiting": {
      if (stateOf(decision) === "screening") return screeningLabel
      const pick = decision.autoPick
      if (pick?.state === "due")
        return `Waiting on you · auto-picks in ${left(pick.atMs, now)}`
      if (pick?.state === "paused") return "Waiting on you · auto-pick paused"
      return `Waiting on you · asked ${ago(decision.askedAtMs, now)}`
    }
    case "decided":
      return `${outcome.settledBy === "auto_pick" ? "Auto-picked " : ""}${answerLabel(decision)} · ${ago(outcome.atMs, now)}`
    case "returned":
      return `${stateLabel(decision)} · ${ago(outcome.atMs, now)}`
    case "replaced":
      return "Replaced by a newer question"
    case "withdrawn":
      return "Withdrawn · access ended"
  }
}

export const sentBackByHelper = "Sent back by the helper"

export function stateLabel(decision: Pick<Decision, "ask" | "outcome">): string {
  const outcome = decision.outcome
  switch (outcome.state) {
    case "waiting":
      return stateOf(decision) === "screening" ? screeningLabel : "Waiting on you"
    case "decided":
      return outcome.settledBy === "auto_pick" ? "Auto-picked" : "Decided"
    case "returned":
      return outcome.settledBy === "helper" ? sentBackByHelper : "Sent back"
    case "replaced":
      return "Replaced"
    case "withdrawn":
      return "Withdrawn"
  }
}

export function left(atMs: number, now: number): string {
  const seconds = Math.ceil(Math.max(0, atMs - now) / 1000)
  if (seconds >= 3600)
    return `${Math.floor(seconds / 3600)}h ${Math.floor((seconds % 3600) / 60)}m`
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`
}

export function decisionsByDay(
  decisions: readonly Decision[],
  now: number,
): readonly { readonly day: string; readonly decisions: readonly Decision[] }[] {
  const days = new Map<string, Decision[]>()
  for (const decision of decisions) {
    const day = dayLabel(decision.askedAtMs, now)
    const group = days.get(day)
    if (group) group.push(decision)
    else days.set(day, [decision])
  }
  return [...days].map(([day, grouped]) => ({ day, decisions: grouped }))
}

export function listLine(decision: Decision, now: number): string {
  const outcome = decision.outcome
  if (outcome.state !== "decided") return decisionLine(decision, now)
  return `${outcome.settledBy === "auto_pick" ? "Auto-picked " : ""}${answerLabel(decision)} · ${clockTime(outcome.atMs)}`
}

export function answeredHead(decision: Decision): string | undefined {
  const outcome = decision.outcome
  if (outcome.state !== "decided") return undefined
  if (outcome.settledBy === "auto_pick") return `Auto-picked ${answerLabel(decision)}`
  return outcome.choice === undefined
    ? "You answered in your own words"
    : `You chose ${answerLabel(decision)}`
}
