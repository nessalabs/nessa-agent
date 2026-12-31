export interface SpokenMark {
  readonly at: number
  readonly revision: number | null
}

export function placeOfWords(
  { at, revision }: SpokenMark,
  now: { readonly text: string; readonly revision: number | null },
): number {
  return revision === now.revision ? at : now.text.length
}

export type ComposerSpeech =
  | { readonly phase: "speaking"; readonly mark: SpokenMark }
  | { readonly phase: "cancelled"; readonly mark: SpokenMark; readonly words: string }

const endsSentence = /[.!?…:]["'”’)\]]*\s*$/
const calendarNames =
  "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday|January|February|April|June|July|August|September|October|November|December"
const staysCapital = new RegExp(
  `^(?:(?:I|${calendarNames})\\b|\\S*\\p{Lu}\\S*\\p{Lu})`,
  "u",
)

function continuing(before: string, words: string): string {
  const inSentence = before.trim() !== "" && !endsSentence.test(before)
  if (!inSentence || before.endsWith("\n") || staysCapital.test(words)) return words
  const first = String.fromCodePoint(words.codePointAt(0) ?? 0)
  return `${first.toLowerCase()}${words.slice(first.length)}`
}

function continued(words: string, after: string): string {
  return /^[^\S\n]*[\p{Ll}\d,;.!?]/u.test(after) ? words.replace(/\.$/, "") : words
}

export interface SpokenParts {
  readonly before: string
  readonly words: string
  readonly after: string
}

export function spokenParts(text: string, at: number, heard: string): SpokenParts {
  const place = Math.max(0, Math.min(at, text.length))
  const before = text.slice(0, place)
  const after = text.slice(place)
  const words = heard.trim()
  if (words === "") return { before, words, after }
  const lead = before === "" || /\s$/.test(before) ? "" : " "
  const trail = after === "" || /^[\s,;.!?)]/.test(after) ? "" : " "
  return {
    before: `${before}${lead}`,
    words: continued(continuing(before, words), after),
    after: `${trail}${after}`,
  }
}

export function spokenInto(text: string, at: number, heard: string): string {
  const { before, words, after } = spokenParts(text, at, heard)
  return `${before}${words}${after}`
}

export function caretAfterWords(before: string, at: number, after: string): number {
  const rest = before.slice(at)
  return after.startsWith(before.slice(0, at)) && after.endsWith(rest)
    ? after.length - rest.length
    : after.length
}
