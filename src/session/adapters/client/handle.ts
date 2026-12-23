import type { WindowClient } from "@nessa/client/internal"

/** One live transport per application instance, never a process-global service. */
export function createSessionHandle() {
  const listeners = new Set<() => void>()
  let client: WindowClient | null = null
  return {
    get: () => client,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    set: (next: WindowClient | null) => {
      if (client === next) return
      client = next
      for (const listener of listeners) listener()
    },
  }
}
