export interface TeamRead<T> {
  readonly key: string | undefined
  readonly from: number
  readonly asked: number
  readonly shown: number
  readonly value: T | undefined
  readonly failed: unknown
}

export function noRead<T>(): TeamRead<T> {
  return {
    key: undefined,
    from: 0,
    asked: 0,
    shown: 0,
    value: undefined,
    failed: undefined,
  }
}

export type TeamReadEvent<T> =
  | { readonly type: "ask"; readonly key: string }
  | { readonly type: "answer"; readonly seq: number; readonly value: T }
  | { readonly type: "fail"; readonly seq: number; readonly error: unknown }

export function teamReadReducer<T>(
  state: TeamRead<T>,
  event: TeamReadEvent<T>,
): TeamRead<T> {
  switch (event.type) {
    case "ask": {
      const asked = state.asked + 1
      return event.key === state.key
        ? { ...state, asked }
        : {
            key: event.key,
            from: asked,
            asked,
            shown: state.shown,
            value: undefined,
            failed: undefined,
          }
    }
    case "answer":
      return event.seq > state.shown && event.seq >= state.from
        ? { ...state, shown: event.seq, value: event.value, failed: undefined }
        : state
    case "fail":
      return event.seq > state.shown && event.seq >= state.from
        ? { ...state, shown: event.seq, failed: event.error ?? new Error("failed") }
        : state
  }
}

export type Shown<T> =
  | { readonly kind: "reading" }
  | { readonly kind: "failed"; readonly error: unknown; readonly retry: () => void }
  | { readonly kind: "read"; readonly value: T; readonly stale?: ReadFailed }

export interface ReadFailed {
  readonly error: unknown
  readonly retry: () => void
}

export function shownRead<T>(read: TeamRead<T>, retry: () => void): Shown<T> {
  if (read.value !== undefined)
    return read.failed === undefined
      ? { kind: "read", value: read.value }
      : { kind: "read", value: read.value, stale: { error: read.failed, retry } }
  return read.failed === undefined
    ? { kind: "reading" }
    : { kind: "failed", error: read.failed, retry }
}
