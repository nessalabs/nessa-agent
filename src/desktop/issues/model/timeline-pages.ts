export function joinedPages<T extends { readonly entryId: string }>(
  earlier: { readonly entries: readonly T[]; readonly boundary: string | undefined },
  newest: readonly T[],
): { readonly joined: boolean; readonly entries: readonly T[] } {
  const joined =
    earlier.boundary !== undefined &&
    newest.some((entry) => entry.entryId === earlier.boundary)
  if (!joined) return { joined, entries: newest }
  const seen = new Set(newest.map((entry) => entry.entryId))
  return {
    joined,
    entries: [...earlier.entries.filter((entry) => !seen.has(entry.entryId)), ...newest],
  }
}
