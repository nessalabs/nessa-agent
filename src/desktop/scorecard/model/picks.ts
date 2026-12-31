export function standingPicks(
  picked: ReadonlySet<string>,
  shown: readonly string[],
  list: { readonly isSame: boolean; readonly isWhole: boolean },
): readonly string[] {
  const here = shown.filter((id) => picked.has(id))
  if (!list.isSame || list.isWhole) return here
  const found = new Set(here)
  return [...here, ...[...picked].filter((id) => !found.has(id))]
}
