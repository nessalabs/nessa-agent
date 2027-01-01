import { fuzzy } from "./fuzzy"

export interface AtWord {
  readonly from: number
  readonly to: number
  readonly query: string
}

export function atWordTyped(before: string, text: string): AtWord | undefined {
  const shorter = Math.min(before.length, text.length)
  let same = 0
  while (same < shorter && before[same] === text[same]) same++
  let after = 0
  while (
    after < shorter - same &&
    before[before.length - 1 - after] === text[text.length - 1 - after]
  )
    after++
  const caret = text.length - after
  let from = caret
  while (from > 0 && /\S/.test(text[from - 1])) from--
  let to = caret
  while (to < text.length && /\S/.test(text[to])) to++
  return text[from] === "@" ? { from, to, query: text.slice(from + 1, to) } : undefined
}

export function withAtWordAs(text: string, { from, to }: AtWord, words: string): string {
  const rest = text.slice(to)
  return `${text.slice(0, from)}${words}${rest === "" ? " " : rest}`
}

export interface AtChoice {
  readonly label: string
  readonly kind: string
}

function scoreFromAWordStart(query: string, label: string): number | undefined {
  let best: number | undefined
  for (const { index } of label.matchAll(/(?<![\p{L}\p{N}])[\p{L}\p{N}]/gu)) {
    const match = fuzzy(query, label.slice(index))
    if (match?.hits[0] === 0) best = Math.max(best ?? match.score, match.score)
  }
  return best
}

export function choicesFor<Choice extends AtChoice>(
  query: string,
  choices: readonly Choice[],
): readonly Choice[] {
  if (query === "") return choices
  const byLabel: { readonly choice: Choice; readonly score: number }[] = []
  const byKind: Choice[] = []
  for (const choice of choices) {
    const score = scoreFromAWordStart(query, choice.label)
    if (score !== undefined) byLabel.push({ choice, score })
    else if (scoreFromAWordStart(query, choice.kind) !== undefined) byKind.push(choice)
  }
  byLabel.sort((one, other) => other.score - one.score)
  return [...byLabel.map(({ choice }) => choice), ...byKind]
}
