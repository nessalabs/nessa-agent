import type { WindowClient } from "@nessa/client/internal"

export type PanelSession = Pick<
  WindowClient,
  "agents" | "sessions" | "connection" | "chat" | "files" | "connectionState" | "close"
> & {
  readonly subscriptions: Pick<WindowClient["subscriptions"], "view">
}

/** One live transport per application instance, never a process-global service. */
export function createSessionHandle() {
  const listeners = new Set<() => void>()
  let client: PanelSession | null = null
  return {
    get: () => client,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    set: (next: PanelSession | null) => {
      if (client === next) return
      client = next
      for (const listener of listeners) listener()
    },
  }
}
