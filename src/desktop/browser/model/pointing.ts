export interface PointedElement {
  readonly mark: string
  readonly quoteId: string
  readonly x: number
  readonly y: number
}

export type Pointing =
  | { readonly kind: "off" }
  | {
      readonly kind: "on"
      readonly attempt: number
      readonly picks: readonly PointedElement[]
      readonly editing: string | null
      readonly said: string | null
    }

export type PointingEvent =
  | { readonly kind: "started"; readonly attempt: number }
  | { readonly kind: "stopped" }
  | { readonly kind: "picked"; readonly attempt: number; readonly pick: PointedElement }
  | { readonly kind: "said"; readonly attempt: number; readonly message: string }
  | { readonly kind: "heard" }
  | { readonly kind: "edited"; readonly quoteId: string }
  | { readonly kind: "moved" }

export const notPointing: Pointing = { kind: "off" }

export function stepPointing(state: Pointing, event: PointingEvent): Pointing {
  if (event.kind === "stopped") return notPointing
  if (event.kind === "started")
    return state.kind === "on"
      ? state
      : { kind: "on", attempt: event.attempt, picks: [], editing: null, said: null }
  if (state.kind === "off") return state
  if ("attempt" in event && event.attempt !== state.attempt) return state
  switch (event.kind) {
    case "picked":
      return {
        ...state,
        picks: [
          ...state.picks.filter(({ quoteId }) => quoteId !== event.pick.quoteId),
          event.pick,
        ],
        editing: event.pick.quoteId,
        said: null,
      }
    case "said":
      return { ...state, said: event.message }
    case "heard":
      return { ...state, said: null }
    case "edited":
      return state.editing === event.quoteId ? { ...state, editing: null } : state
    case "moved":
      return state.editing === null ? state : { ...state, editing: null }
  }
}

export const marksKept = (
  state: Pointing,
  onMessage: readonly { readonly id: string }[],
): readonly string[] =>
  state.kind === "on"
    ? state.picks
        .filter(({ quoteId }) => onMessage.some(({ id }) => id === quoteId))
        .map(({ mark }) => mark)
    : []

export const pickEdited = (
  state: Pointing,
  onMessage: readonly { readonly id: string }[],
): PointedElement | null =>
  state.kind === "on" && onMessage.some(({ id }) => id === state.editing)
    ? (state.picks.find(({ quoteId }) => quoteId === state.editing) ?? null)
    : null
