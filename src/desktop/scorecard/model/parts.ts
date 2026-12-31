import type { Part } from "./scorecard"

export interface Parts<T> {
  readonly first: Part<T>
  readonly items: readonly T[]
  readonly more: Part<T>["more"]
  readonly state: "idle" | "waiting" | "refused"
}

export type PartsEvent<T> =
  | { readonly kind: "began"; readonly first: Part<T> }
  | { readonly kind: "asked" }
  | {
      readonly kind: "answered"
      readonly first: Part<T>
      readonly cursor: string
      readonly part: Part<T>
    }
  | { readonly kind: "refused"; readonly first: Part<T>; readonly cursor: string }

export const beginParts = <T>(first: Part<T>): Parts<T> => ({
  first,
  items: first.items,
  more: first.more,
  state: "idle",
})

export function stepParts<T>(state: Parts<T>, event: PartsEvent<T>): Parts<T> {
  if (event.kind === "began")
    return event.first === state.first ? state : beginParts(event.first)
  if (event.kind === "asked")
    return state.more && state.state !== "waiting"
      ? { ...state, state: "waiting" }
      : state
  const isAwaited =
    state.state === "waiting" &&
    event.first === state.first &&
    event.cursor === state.more?.cursor
  if (!isAwaited) return state
  if (event.kind === "refused") return { ...state, state: "refused" }
  return {
    ...state,
    items: [...state.items, ...event.part.items],
    more: event.part.more,
    state: "idle",
  }
}
