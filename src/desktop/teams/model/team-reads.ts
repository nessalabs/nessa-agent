export interface TeamRead<T> {
  readonly asked: number
  readonly shown: number
  readonly value: T | undefined
  readonly failed: unknown
}

export function noRead<T>(): TeamRead<T> {
  return { asked: 0, shown: 0, value: undefined, failed: undefined }
}

export type TeamReadEvent<T> =
  | { readonly type: "ask" }
  | { readonly type: "answer"; readonly seq: number; readonly value: T }
  | { readonly type: "fail"; readonly seq: number; readonly error: unknown }

export function teamReadReducer<T>(
  state: TeamRead<T>,
  event: TeamReadEvent<T>,
): TeamRead<T> {
  switch (event.type) {
    case "ask":
      return { ...state, asked: state.asked + 1 }
    case "answer":
      return event.seq > state.shown
        ? { ...state, shown: event.seq, value: event.value, failed: undefined }
        : state
    case "fail":
      return event.seq > state.shown
        ? { ...state, shown: event.seq, failed: event.error ?? new Error("failed") }
        : state
  }
}
