export function backoffMs(
  limits: { readonly firstMs: number; readonly longestMs: number },
  pausesBefore: number,
  chance: number,
): number {
  const longest = Math.min(
    limits.longestMs,
    limits.firstMs * 2 ** Math.min(pausesBefore, 31),
  )
  return longest / 2 + (chance * longest) / 2
}
