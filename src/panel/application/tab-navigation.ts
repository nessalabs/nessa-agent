export function tabAfter(
  ids: readonly string[],
  selected: string,
  direction: -1 | 1,
): string | undefined {
  if (ids.length === 0) return undefined
  const at = ids.indexOf(selected)
  const from = at === -1 ? (direction === 1 ? -1 : 0) : at
  const next = (from + direction + ids.length) % ids.length
  return ids[next]
}

export function tabAt(ids: readonly string[], index: number): string | undefined {
  return ids[index]
}
