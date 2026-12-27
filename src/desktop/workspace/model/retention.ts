export const retention = {
  unshownConversations: 8,
  recentlyShown: 16,
  overviewConversations: 24,
  removals: 256,
} as const

export interface Removal {
  readonly sessionId: string
  readonly revision: number
}

export function keptConversations<T>(
  held: Readonly<Record<string, T>>,
  shown: ReadonlySet<string>,
  recency: (sessionId: string) => number,
  limit: number = retention.unshownConversations,
): Readonly<Record<string, T>> {
  const unshown = Object.keys(held).filter((id) => !shown.has(id))
  if (unshown.length <= limit) return held
  const dropped = new Set(
    unshown.sort((a, b) => recency(b) - recency(a) || (a < b ? -1 : 1)).slice(limit),
  )
  return Object.fromEntries(Object.entries(held).filter(([id]) => !dropped.has(id)))
}

export function removedAt(
  removals: readonly Removal[],
  sessionId: string,
): number | undefined {
  return removals.find((removal) => removal.sessionId === sessionId)?.revision
}

export function remembered(
  removals: readonly Removal[],
  removal: Removal,
  limit: number = retention.removals,
): readonly Removal[] {
  const earlier = removedAt(removals, removal.sessionId)
  const revision = Math.max(removal.revision, earlier ?? removal.revision)
  const rest = removals.filter((each) => each.sessionId !== removal.sessionId)
  return [...rest, { sessionId: removal.sessionId, revision }].slice(-limit)
}

export function forgotten(
  removals: readonly Removal[],
  sessionId: string,
): readonly Removal[] {
  return removedAt(removals, sessionId) === undefined
    ? removals
    : removals.filter((removal) => removal.sessionId !== sessionId)
}
