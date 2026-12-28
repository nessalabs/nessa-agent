export interface SubagentSelection {
  selected(sessionId: string): string | null
  choose(sessionId: string, subagentId: string | null): void
  subscribe(listener: () => void): () => void
}

export function createSubagentSelection(): SubagentSelection {
  const chosen = new Map<string, string>()
  const listeners = new Set<() => void>()

  return {
    selected(sessionId: string): string | null {
      return chosen.get(sessionId) ?? null
    },
    choose(sessionId: string, subagentId: string | null): void {
      if (subagentId === null) chosen.delete(sessionId)
      else chosen.set(sessionId, subagentId)
      for (const listener of listeners) listener()
    },
    subscribe(listener: () => void): () => void {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
  }
}
