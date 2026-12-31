export type Refusal = "unanswered" | "denied" | "not_offered"

export interface Latest<T> {
  readonly ask: number
  readonly question: string | null
  readonly isWaiting: boolean
  readonly shown: { readonly question: string; readonly value: T } | null
  readonly refused: Refusal | null
}

export type LatestEvent<T> =
  | { readonly kind: "asked"; readonly ask: number; readonly question: string }
  | { readonly kind: "answered"; readonly ask: number; readonly value: T }
  | { readonly kind: "refused"; readonly ask: number; readonly why: Refusal }

export const nothingAsked: Latest<never> = {
  ask: 0,
  question: null,
  isWaiting: false,
  shown: null,
  refused: null,
}

export function stepLatest<T>(state: Latest<T>, event: LatestEvent<T>): Latest<T> {
  if (event.kind === "asked")
    return event.ask > state.ask
      ? {
          ...state,
          ask: event.ask,
          question: event.question,
          isWaiting: true,
          refused: null,
        }
      : state
  const { question } = state
  if (event.ask !== state.ask || !state.isWaiting || question === null) return state
  if (event.kind === "answered")
    return {
      ...state,
      isWaiting: false,
      refused: null,
      shown: { question, value: event.value },
    }
  return {
    ...state,
    isWaiting: false,
    refused: event.why,
    shown: state.shown?.question === question ? state.shown : null,
  }
}
