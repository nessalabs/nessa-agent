import type { BrowserAgentChanged } from "@nessa/client/internal"

export interface BrowserAgentListener {
  on(
    event: "window.agentTabsChanged",
    handler: (signal: BrowserAgentChanged) => void,
  ): () => void
  onConnectionStateChange(handler: (state: { status: string }) => void): () => void
}

export interface AgentTabs {
  hold(id: string): () => void
  active(id: string): boolean
  subscribe(listener: () => void): () => void
  applySignal(signal: BrowserAgentChanged): void
  clear(): void
  follow<C>(
    clients: (listener: (client: C) => void) => () => void,
    listen: (client: C, handler: (signal: BrowserAgentChanged) => void) => () => void,
    watch: (client: C, handler: (state: { status: string }) => void) => () => void,
  ): () => void
}

export function createAgentTabs(): AgentTabs {
  const counts = new Map<string, number>()
  const listeners = new Set<() => void>()
  const holds = new Map<string, () => void>()

  function emit(): void {
    for (const listener of listeners) listener()
  }

  function hold(id: string): () => void {
    counts.set(id, (counts.get(id) ?? 0) + 1)
    emit()
    let released = false
    return () => {
      if (released) return
      released = true
      const next = (counts.get(id) ?? 1) - 1
      if (next <= 0) counts.delete(id)
      else counts.set(id, next)
      emit()
    }
  }

  function active(id: string): boolean {
    return (counts.get(id) ?? 0) > 0
  }

  function subscribe(listener: () => void): () => void {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  }

  function applySignal(signal: BrowserAgentChanged): void {
    if (signal.reset) {
      for (const release of holds.values()) release()
      holds.clear()
      for (const tab of signal.tabs) {
        if (tab.length > 0) holds.set(tab, hold(tab))
      }
      return
    }
    const current = holds.get(signal.tab)
    if (signal.active) {
      if (!current) holds.set(signal.tab, hold(signal.tab))
      return
    }
    if (current) {
      current()
      holds.delete(signal.tab)
    }
  }

  function clear(): void {
    applySignal({ tab: "", active: false, reset: true, tabs: [] })
  }

  function follow<C>(
    clients: (listener: (client: C) => void) => () => void,
    listen: (client: C, handler: (signal: BrowserAgentChanged) => void) => () => void,
    watch: (client: C, handler: (state: { status: string }) => void) => () => void,
  ): () => void {
    let unsubscribe: (() => void) | undefined
    let unwatch: (() => void) | undefined
    const unfollow = clients((client) => {
      clear()
      unsubscribe?.()
      unwatch?.()
      unsubscribe = listen(client, (signal) => applySignal(signal))
      unwatch = watch(client, (state) => {
        if (state.status === "reconnecting" || state.status === "closed") clear()
      })
    })
    return () => {
      unfollow()
      unsubscribe?.()
      unwatch?.()
      clear()
    }
  }

  return { hold, active, subscribe, applySignal, clear, follow }
}
