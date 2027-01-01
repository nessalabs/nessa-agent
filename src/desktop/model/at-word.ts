import { fuzzy, type FuzzyMatch } from "./fuzzy"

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
  const wasThere = same > from
  const isWritten = wasThere || text.slice(same, caret) === "@"
  return isWritten && text[from] === "@"
    ? { from, to, query: text.slice(from + 1, to) }
    : undefined
}

export function withAtWordAs(text: string, { from, to }: AtWord, words: string): string {
  const rest = text.slice(to)
  return `${text.slice(0, from)}${words}${rest === "" ? " " : rest}`
}

export interface AtChoice {
  readonly label: string
  readonly kind: string
}

export type Fitting<Choice> = Choice & { readonly hits: readonly number[] }

function fromAWordStart(query: string, label: string): FuzzyMatch | undefined {
  let best: FuzzyMatch | undefined
  for (const { index } of label.matchAll(/(?<![\p{L}\p{N}])[\p{L}\p{N}]/gu)) {
    const match = fuzzy(query, label.slice(index))
    if (match?.hits[0] === 0 && (!best || match.score > best.score))
      best = { score: match.score, hits: match.hits.map((hit) => hit + index) }
  }
  return best
}

export function choicesFor<Choice extends AtChoice>(
  query: string,
  choices: readonly Choice[],
): readonly Fitting<Choice>[] {
  const plain = (choice: Choice) => ({ ...choice, hits: [] })
  if (query === "") return choices.map(plain)
  const byLabel: { readonly choice: Choice; readonly match: FuzzyMatch }[] = []
  const byKind: Fitting<Choice>[] = []
  for (const choice of choices) {
    const match = fromAWordStart(query, choice.label)
    if (match) byLabel.push({ choice, match })
    else if (fromAWordStart(query, choice.kind)) byKind.push(plain(choice))
  }
  byLabel.sort((one, other) => other.match.score - one.match.score)
  return [
    ...byLabel.map(({ choice, match }) => ({ ...choice, hits: match.hits })),
    ...byKind,
  ]
}
