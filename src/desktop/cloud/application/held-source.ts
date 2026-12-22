import {
  heldReducer,
  heldView,
  maySend,
  nothingHeld,
  type HeldEvent,
  type HeldView,
} from "../model/held"
import { refusalOf } from "../model/refusal"

export interface HeldPorts<T, C> {
  readonly read: () => Promise<T>
  readonly change?: (requestId: string, change: C) => Promise<void>
  readonly follow?: (changed: () => void) => () => void
  readonly newId: () => string
}

export interface HeldSource<T, C> {
  readonly view: () => HeldView<T, C>
  readonly subscribe: (listener: () => void) => () => void
  readonly open: () => () => void
  readonly reread: () => void
  readonly send: (change: C) => boolean
  readonly retry: () => boolean
  readonly dismiss: () => void
}

export function heldSource<T, C>(ports: HeldPorts<T, C>): HeldSource<T, C> {
  let state = nothingHeld<T, C>()
  let isOpen = false
  const listeners = new Set<() => void>()
  const reread = () => {
    if (!isOpen) return
    take({ type: "ask" })
    const seq = state.read.asked
    void settled(ports.read).then(
      (value) => take({ type: "answer", seq, value }),
      (error: unknown) => take({ type: "fail", seq, error }),
    )
  }
  let shown = heldView(state, reread)

  function take(event: HeldEvent<T, C>): boolean {
    const next = heldReducer(state, event)
    if (next === state) return false
    state = next
    shown = heldView(state, reread)
    for (const listener of [...listeners]) listener()
    return true
  }

  function carry() {
    const { change } = state
    const send = ports.change
    if (change.kind !== "sending" || !send) return
    const { id } = change
    void settled(() => send(id, change.change)).then(
      () => {
        if (take({ type: "done", id })) reread()
      },
      (error: unknown) => {
        if (take({ type: "refuse", id, refusal: refusalOf(error) })) reread()
      },
    )
  }

  return {
    view: () => shown,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    open: () => {
      isOpen = true
      const unfollow = ports.follow?.(reread)
      reread()
      return () => {
        isOpen = false
        unfollow?.()
        take({ type: "close" })
      }
    },
    reread,
    send: (change) => {
      if (!isOpen || !ports.change || !maySend(state.change)) return false
      take({ type: "send", id: ports.newId(), change })
      carry()
      return true
    },
    retry: () => {
      if (!isOpen || !take({ type: "retry" })) return false
      carry()
      return true
    },
    dismiss: () => {
      if (take({ type: "dismiss" })) reread()
    },
  }
}

async function settled<V>(run: () => Promise<V>): Promise<V> {
  return run()
}
