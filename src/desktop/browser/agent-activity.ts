import type { ClientFollows } from "@nessa/client/internal"

export interface BrowserAgentFollowClient {
  readonly window: Pick<ClientFollows["window"], "followAgentTabs">
}

export interface AgentTabs {
  hold(id: string): () => void
  active(id: string): boolean
  subscribe(listener: () => void): () => void
  replace(tabs: readonly string[]): void
  clear(): void
  follow(
    clients: (listener: (client: BrowserAgentFollowClient) => void) => () => void,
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

  function replace(tabs: readonly string[]): void {
    for (const release of holds.values()) release()
    holds.clear()
    for (const tab of tabs) {
      if (tab.length > 0 && !holds.has(tab)) holds.set(tab, hold(tab))
    }
  }

  function clear(): void {
    replace([])
  }

  function follow(
    clients: (listener: (client: BrowserAgentFollowClient) => void) => () => void,
  ): () => void {
    let stopped = false
    let abort: AbortController | undefined
    const unfollow = clients((client) => {
      if (stopped) return
      abort?.abort()
      abort = undefined
      clear()
      if (stopped) return
      const controller = new AbortController()
      abort = controller
      void (async () => {
        try {
          const stream = client.window.followAgentTabs({
            signal: controller.signal,
            onState: (state) => {
              if (stopped || abort !== controller) return
              if (state === "waiting") clear()
            },
          })
          for await (const { changes } of stream) {
            if (stopped || abort !== controller) break
            const latest = changes.at(-1)
            if (latest) replace(latest.tabs)
          }
        } catch {
          return
        } finally {
          if (abort === controller && !stopped) clear()
        }
      })()
    })
    return () => {
      if (stopped) return
      stopped = true
      unfollow()
      abort?.abort()
      abort = undefined
      clear()
    }
  }

  return { hold, active, subscribe, replace, clear, follow }
}
