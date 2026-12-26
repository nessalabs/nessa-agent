import type { ModelRef } from "./workspace-index"

export const workSteps = [
  "planning",
  "plan_review",
  "work",
  "work_review",
  "docs",
] as const
export type WorkStep = (typeof workSteps)[number]

export interface StepPick {
  readonly model: ModelRef
  readonly level?: string
}

export interface StepAgent {
  readonly step: WorkStep
  readonly suggested?: StepPick
  readonly picked?: StepPick
  readonly used?: StepPick
}

export interface StepChange {
  readonly steps: readonly WorkStep[]
  readonly pick?: StepPick
}

export type StepAgentsFailure = "invalid" | "not_allowed" | "unavailable"

export type StepAgentsState =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | {
      readonly kind: "read"
      readonly answered: readonly StepAgent[]
      readonly pending: readonly { readonly seq: number; readonly change: StepChange }[]
      readonly failure?: StepAgentsFailure
    }

export type StepAgentsEvent =
  | { readonly type: "asked" }
  | { readonly type: "answered"; readonly agents: readonly StepAgent[] }
  | { readonly type: "unanswered" }
  | { readonly type: "pick"; readonly seq: number; readonly change: StepChange }
  | {
      readonly type: "saved"
      readonly seq: number
      readonly agents: readonly StepAgent[]
    }
  | {
      readonly type: "refused"
      readonly seq: number
      readonly failure: StepAgentsFailure
    }

export const readingStepAgents: StepAgentsState = { kind: "reading" }

export function stepAgentsReducer(
  state: StepAgentsState,
  event: StepAgentsEvent,
): StepAgentsState {
  switch (event.type) {
    case "asked":
      return state.kind === "read" ? state : readingStepAgents
    case "unanswered":
      return state.kind === "reading" ? { kind: "unread" } : state
    case "answered":
      return state.kind === "read"
        ? { ...state, answered: event.agents }
        : { kind: "read", answered: event.agents, pending: [] }
    case "pick": {
      if (state.kind !== "read") return state
      const { seq, change } = event
      return {
        kind: "read",
        answered: state.answered,
        pending: [...state.pending, { seq, change }],
      }
    }
    case "saved":
    case "refused": {
      if (state.kind !== "read" || !state.pending.some(({ seq }) => seq === event.seq))
        return state
      const pending = state.pending.filter(({ seq }) => seq !== event.seq)
      return event.type === "saved"
        ? { ...state, pending, answered: event.agents }
        : { ...state, pending, failure: event.failure }
    }
  }
}

export function shownStepAgents(state: StepAgentsState): readonly StepAgent[] {
  if (state.kind !== "read") return []
  return state.pending.reduce<readonly StepAgent[]>(
    (agents, { change: { steps, pick } }) =>
      agents.map((agent) => {
        if (!steps.includes(agent.step)) return agent
        const { picked: _picked, used: _used, ...rest } = agent
        const used = pick ?? agent.suggested
        return { ...rest, ...(pick ? { picked: pick } : {}), ...(used ? { used } : {}) }
      }),
    state.answered,
  )
}

export function pickedSteps(agents: readonly StepAgent[]): readonly WorkStep[] {
  return agents.filter(({ picked }) => picked !== undefined).map(({ step }) => step)
}

export function suggestedProviders(agents: readonly StepAgent[]): readonly string[] {
  return [
    ...new Set(
      agents.flatMap(({ suggested }) => (suggested ? [suggested.model.provider] : [])),
    ),
  ]
}

export function restingSteps(agents: readonly StepAgent[]): readonly WorkStep[] {
  return agents
    .filter(({ picked, used }) => picked !== undefined && !samePick(picked, used))
    .map(({ step }) => step)
}

function samePick(one: StepPick, other: StepPick | undefined): boolean {
  return (
    one.model.provider === other?.model.provider &&
    one.model.modelId === other.model.modelId &&
    one.level === other.level
  )
}
