export function standingPicks(
  picked: ReadonlySet<string>,
  shown: readonly string[],
  list: { readonly isSame: boolean; readonly isWhole: boolean },
): readonly string[] {
  const here = new Set(shown.filter((id) => picked.has(id)))
  return [...(list.isSame && !list.isWhole ? new Set([...here, ...picked]) : here)]
}
