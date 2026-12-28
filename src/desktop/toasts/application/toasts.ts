import {
  deadlineOf,
  initialToasts,
  nextDeadline,
  toastsReducer,
  type Failure,
  type HoldReason,
  type ToastsEvent,
  type ToastsState,
} from "../model/toasts"

export interface ToastsPorts {
  readonly now: () => number
  readonly after: (ms: number, run: () => void) => () => void
}

export interface Toasts {
  raise(failure: Failure): void
  close(id: string): void
  resolve(key: string): void
  hold(reason: HoldReason): void
  release(reason: HoldReason): void
  state(): ToastsState
  subscribe(listener: (state: ToastsState) => void): () => void
}

export function createToasts(ports: ToastsPorts): Toasts {
  let state = initialToasts
  let cancel: (() => void) | null = null
  const listeners = new Set<(state: ToastsState) => void>()

  function schedule(): void {
    cancel?.()
    cancel = null
    const soonest = nextDeadline(state)
    if (!soonest) return
    const deadline = deadlineOf(soonest) ?? 0
    const { id, version } = soonest
    cancel = ports.after(Math.max(0, deadline - ports.now()), () => {
      cancel = null
      dispatch({ type: "expired", id, version, at: ports.now() })
    })
  }

  function dispatch(event: ToastsEvent): void {
    const next = toastsReducer(state, event)
    if (next !== state) {
      state = next
      for (const listener of listeners) listener(state)
    }
    schedule()
  }

  return {
    raise: (failure) => dispatch({ type: "raised", failure, at: ports.now() }),
    close: (id) => {
      const closed = state.toasts.find((toast) => toast.id === id)
      dispatch({ type: "closed", id })
      closed?.seen?.()
    },
    resolve: (key) => dispatch({ type: "resolved", key }),
    hold: (reason) => dispatch({ type: "held", reason, at: ports.now() }),
    release: (reason) => dispatch({ type: "released", reason, at: ports.now() }),
    state: () => state,
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}
