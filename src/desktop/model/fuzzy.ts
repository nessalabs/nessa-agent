export interface FuzzyMatch {
  readonly score: number
  readonly hits: readonly number[]
}

export function fuzzy(query: string, text: string): FuzzyMatch | null {
  const needle = query.toLowerCase().replace(/\s+/g, "")
  if (!needle) return { score: 0, hits: [] }
  const haystack = text.toLowerCase()
  const hits: number[] = []
  let score = 0
  let last = -2
  let at = 0
  for (let index = 0; index < haystack.length && at < needle.length; index++) {
    if (haystack[index] !== needle[at]) continue
    const wordStart = index === 0 || /[\s\-#/_.:]/.test(haystack[index - 1])
    score += 1 + (index === last + 1 ? 3 : 0) + (wordStart ? 4 : 0)
    hits.push(index)
    last = index
    at++
  }
  if (at < needle.length) return null
  return { score: score - haystack.length * 0.02, hits }
}
