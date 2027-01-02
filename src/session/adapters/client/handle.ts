import type { WindowClient } from "@nessa/client/internal"

export type PanelSession = Pick<
  WindowClient,
  | "agents"
  | "artifacts"
  | "sessions"
  | "connection"
  | "chat"
  | "files"
  | "issues"
  | "messages"
  | "productSession"
  | "window"
  | "on"
  | "connectionState"
  | "close"
>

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
