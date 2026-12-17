import type { Decision } from "./decisions"

export type DecisionReadState = "reading" | "read" | "failed"

export interface HeldDecisions {
  readonly latest: number
  readonly shown: number
  readonly state: DecisionReadState
  readonly decisions?: readonly Decision[]
}

export function readAsked(held: HeldDecisions | undefined, read: number): HeldDecisions {
  return {
    latest: read,
    shown: held?.shown ?? 0,
    state: "reading",
    ...(held?.decisions ? { decisions: held.decisions } : {}),
  }
}

export function readAnswered(
  held: HeldDecisions,
  read: number,
  decisions: readonly Decision[],
): HeldDecisions {
  if (read <= held.shown) return held
  return {
    latest: held.latest,
    shown: read,
    state: read === held.latest ? "read" : held.state,
    decisions,
  }
}

export function readFailed(held: HeldDecisions, read: number): HeldDecisions {
  if (read !== held.latest) return held
  return { ...held, state: "failed" }
}
