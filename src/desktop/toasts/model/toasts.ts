export interface ToastAction {
  readonly label: string
  readonly run: () => void
}

export interface Failure {
  readonly key: string
  readonly mark?: "device" | "timer"
  readonly title: string
  readonly body?: string
  readonly details?: string
  readonly copyLabel?: string
  readonly seen?: () => void
  readonly action?: ToastAction
}

export interface Toast extends Failure {
  readonly id: string
  readonly repeats: number
  readonly version: number
  readonly leftMs: number
  readonly since: number | null
}

export type HoldReason = "pointer" | "focus" | "hidden"

export interface ToastsState {
  readonly toasts: readonly Toast[]
  readonly holds: readonly HoldReason[]
  readonly nextId: number
}

export type ToastsEvent =
  | { readonly type: "raised"; readonly failure: Failure; readonly at: number }
  | { readonly type: "closed"; readonly id: string }
  | { readonly type: "resolved"; readonly key: string }
  | { readonly type: "held"; readonly reason: HoldReason; readonly at: number }
  | { readonly type: "released"; readonly reason: HoldReason; readonly at: number }
  | {
      readonly type: "expired"
      readonly id: string
      readonly version: number
      readonly at: number
    }

export const SHOWN_MS = 8_000
export const KEPT = 5
export const STACKED = 3

export const initialToasts: ToastsState = { toasts: [], holds: [], nextId: 1 }

function running(state: ToastsState): boolean {
  return state.holds.length === 0
}

function paused(toast: Toast, at: number): Toast {
  if (toast.since === null) return toast
  return { ...toast, leftMs: Math.max(0, toast.leftMs - (at - toast.since)), since: null }
}

function keptOf(toasts: readonly Toast[]): readonly Toast[] {
  const passing = toasts.filter(({ seen }) => seen === undefined)
  const dropped = new Set(passing.slice(0, Math.max(0, passing.length - KEPT)))
  return toasts.filter((toast) => !dropped.has(toast))
}

export function deadlineOf(toast: Toast): number | null {
  return toast.since === null || toast.seen !== undefined
    ? null
    : toast.since + toast.leftMs
}

export function toastsReducer(state: ToastsState, event: ToastsEvent): ToastsState {
  switch (event.type) {
    case "raised": {
      const since = running(state) ? event.at : null
      const same = state.toasts.find((toast) => toast.key === event.failure.key)
      const rest = state.toasts.filter((toast) => toast !== same)
      const raised: Toast = same
        ? {
            ...event.failure,
            ...(same.seen && !event.failure.seen ? { seen: same.seen } : {}),
            id: same.id,
            repeats: same.repeats + 1,
            version: same.version + 1,
            leftMs: SHOWN_MS,
            since,
          }
        : {
            ...event.failure,
            id: `toast-${state.nextId}`,
            repeats: 0,
            version: 1,
            leftMs: SHOWN_MS,
            since,
          }
      return {
        ...state,
        toasts: keptOf([...rest, raised]),
        nextId: same ? state.nextId : state.nextId + 1,
      }
    }
    case "closed": {
      if (!state.toasts.some((toast) => toast.id === event.id)) return state
      return { ...state, toasts: state.toasts.filter((toast) => toast.id !== event.id) }
    }
    case "resolved": {
      if (!state.toasts.some((toast) => toast.key === event.key)) return state
      return { ...state, toasts: state.toasts.filter((toast) => toast.key !== event.key) }
    }
    case "held": {
      if (state.holds.includes(event.reason)) return state
      return {
        ...state,
        holds: [...state.holds, event.reason],
        toasts: state.toasts.map((toast) => paused(toast, event.at)),
      }
    }
    case "released": {
      if (!state.holds.includes(event.reason)) return state
      const holds = state.holds.filter((reason) => reason !== event.reason)
      return {
        ...state,
        holds,
        toasts:
          holds.length === 0
            ? state.toasts.map((toast) => ({ ...toast, since: event.at }))
            : state.toasts,
      }
    }
    case "expired": {
      const toast = state.toasts.find((each) => each.id === event.id)
      if (!toast || toast.version !== event.version) return state
      const deadline = deadlineOf(toast)
      if (deadline === null || event.at < deadline) return state
      return { ...state, toasts: state.toasts.filter((each) => each !== toast) }
    }
  }
}

export function nextDeadline(state: ToastsState): Toast | undefined {
  let soonest: Toast | undefined
  for (const toast of state.toasts) {
    const deadline = deadlineOf(toast)
    if (deadline === null) continue
    if (!soonest || deadline < (deadlineOf(soonest) ?? Infinity)) soonest = toast
  }
  return soonest
}
