const chosen = new Map<string, string>()
const listeners = new Set<() => void>()

export function selectedSubagent(sessionId: string): string | null {
  return chosen.get(sessionId) ?? null
}

export function chooseSubagent(sessionId: string, subagentId: string | null): void {
  if (subagentId === null) chosen.delete(sessionId)
  else chosen.set(sessionId, subagentId)
  for (const listener of listeners) listener()
}

export function subscribeSubagentChoice(listener: () => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function clearSubagentChoices(): void {
  chosen.clear()
}
