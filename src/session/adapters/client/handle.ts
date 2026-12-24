import type { NessaClient } from "@nessa/client/internal"

export type PanelSession = Pick<
  NessaClient,
  "calls" | "chat" | "conversationList" | "files" | "connectionState" | "close"
> & {
  readonly agents: Pick<NessaClient["agents"], "follow">
  readonly subscriptions: Pick<NessaClient["subscriptions"], "view">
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
