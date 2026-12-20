export interface QuotedSelection {
  readonly id: string
  readonly quote: string
  readonly comment: string
}

export type QuotedPassage = Omit<QuotedSelection, "id">

export interface QuotedSelectionLimits {
  readonly quotes: number
  readonly quoteChars: number
  readonly commentChars: number
}

export const QUOTED_SELECTION_LIMITS: QuotedSelectionLimits = {
  quotes: 8,
  quoteChars: 4000,
  commentChars: 2000,
}

export type QuotedSelectionRefusal = "empty" | "too-many"

const OPEN = "<chat-quote>"
const CLOSE = "</chat-quote>"
const CLIPPED = "…"

const lines = (text: string) => text.replace(/\r\n?/g, "\n")

export function quotedPassageOf(
  quote: string,
  comment: string,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): QuotedPassage | null {
  const passage = clipped(lines(quote).trim(), limits.quoteChars)
  if (passage === "") return null
  return { quote: passage, comment: quotedComment(comment.trim(), limits) }
}

export function quotedComment(
  comment: string,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): string {
  return clipped(lines(comment), limits.commentChars)
}

function clipped(text: string, most: number): string {
  const chars = [...text]
  if (chars.length <= most) return text
  return `${chars
    .slice(0, most - 1)
    .join("")
    .trimEnd()}${CLIPPED}`
}

export function quotedSelectionRefusal(
  held: readonly QuotedSelection[],
  offered: QuotedPassage | null,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): QuotedSelectionRefusal | null {
  if (offered === null) return "empty"
  if (held.length >= limits.quotes) return "too-many"
  return null
}

const escapedClose = /^\\*<\/chat-quote>$/
const escapedOpen = /^\\*<chat-quote>$/

function block(passage: QuotedPassage): string {
  const quoted = passage.quote
    .split("\n")
    .map((line) => (line === "" ? ">" : `> ${line}`))
  const said = passage.comment.trim()
  const comment = said
    ? [
        "",
        ...said.split("\n").map((line) => (escapedClose.test(line) ? `\\${line}` : line)),
      ]
    : []
  return [OPEN, ...quoted, ...comment, CLOSE].join("\n")
}

function escapedBody(text: string): string {
  const [first = "", ...rest] = text.split("\n")
  return escapedOpen.test(first) ? [`\\${first}`, ...rest].join("\n") : text
}

export function quotedMessageText(
  passages: readonly QuotedPassage[],
  text: string,
): string {
  if (passages.length === 0) return text.trim()
  const body = escapedBody(text.trim())
  return [...passages.map(block), ...(body ? [body] : [])].join("\n\n")
}

export interface QuotedMessage {
  readonly passages: readonly QuotedPassage[]
  readonly text: string
}

const quoteLine = /^>(?: (.*))?$/

export function quotedMessageOf(message: string): QuotedMessage | null {
  const all = message.split("\n")
  const passages: QuotedPassage[] = []
  let at = 0
  while (all[at] === OPEN) {
    let line = at + 1
    const quoted: string[] = []
    for (; line < all.length; line += 1) {
      const match = quoteLine.exec(all[line])
      if (!match) break
      quoted.push(match[1] ?? "")
    }
    if (quoted.length === 0) return null
    const comment: string[] = []
    if (all[line] === "") {
      line += 1
      for (; line < all.length && all[line] !== CLOSE; line += 1) {
        const text = all[line]
        comment.push(escapedClose.test(text) ? text.slice(1) : text)
      }
      if (comment.length === 0) return null
    }
    if (all[line] !== CLOSE) return null
    passages.push({ quote: quoted.join("\n"), comment: comment.join("\n") })
    at = line + 1
    if (at === all.length) break
    if (all[at] !== "") return null
    at += 1
    if (at === all.length) return null
  }
  if (passages.length === 0) return null
  const rest = all.slice(at)
  const [first = "", ...after] = rest
  const text = escapedOpen.test(first)
    ? [first.slice(1), ...after].join("\n")
    : rest.join("\n")
  return { passages, text }
}

export function quotedMessageLine(message: string): string {
  const quoted = quotedMessageOf(message)
  if (!quoted) return message
  if (quoted.text) return quoted.text
  const first = quoted.passages[0]
  return first.comment || first.quote
}
