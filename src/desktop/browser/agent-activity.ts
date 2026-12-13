export interface BrowserAgentSignal {
  tab: string
  active: boolean
  reset?: boolean
  tabs?: string[]
}

const counts = new Map<string, number>()
const listeners = new Set<() => void>()
const holds = new Map<string, () => void>()

function emit(): void {
  for (const listener of listeners) listener()
}

export function holdAgentTab(id: string): () => void {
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

export function agentTabActive(id: string): boolean {
  return (counts.get(id) ?? 0) > 0
}

export function subscribeAgentTabs(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function applyAgentSignal(signal: BrowserAgentSignal): void {
  if (signal.reset) {
    for (const release of holds.values()) release()
    holds.clear()
    for (const tab of signal.tabs ?? []) {
      if (tab.length > 0) holds.set(tab, holdAgentTab(tab))
    }
    return
  }
  const current = holds.get(signal.tab)
  if (signal.active) {
    if (!current) holds.set(signal.tab, holdAgentTab(signal.tab))
    return
  }
  if (current) {
    current()
    holds.delete(signal.tab)
  }
}

export function clearAgentTabs(): void {
  applyAgentSignal({ tab: "", active: false, reset: true })
}

export interface BrowserAgentListener {
  on(event: "browser.agent", handler: (signal: BrowserAgentSignal) => void): () => void
  onConnectionStateChange(handler: (state: { status: string }) => void): () => void
}

export function followAgentTabs<C>(
  clients: (listener: (client: C) => void) => () => void,
  listen: (client: C, handler: (signal: BrowserAgentSignal) => void) => () => void,
  watch: (client: C, handler: (state: { status: string }) => void) => () => void,
): () => void {
  let unsubscribe: (() => void) | undefined
  let unwatch: (() => void) | undefined
  const unfollow = clients((client) => {
    clearAgentTabs()
    unsubscribe?.()
    unwatch?.()
    unsubscribe = listen(client, (signal) => applyAgentSignal(signal))
    unwatch = watch(client, (state) => {
      if (state.status === "reconnecting" || state.status === "closed") clearAgentTabs()
    })
  })
  return () => {
    unfollow()
    unsubscribe?.()
    unwatch?.()
    clearAgentTabs()
  }
}
