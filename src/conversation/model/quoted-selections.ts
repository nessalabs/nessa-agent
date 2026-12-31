export interface QuotedPassage {
  readonly quote: string
  readonly comment: string
  readonly kind?: "element"
}

export interface QuotedSelection extends QuotedPassage {
  readonly id: string
  readonly pictureId?: string
}

export interface QuotedSelectionLimits {
  readonly quotes: number
  readonly quoteBytes: number
  readonly commentBytes: number
  readonly messageBytes: number
}

export const QUOTED_SELECTION_LIMITS: QuotedSelectionLimits = {
  quotes: 8,
  quoteBytes: 4000,
  commentBytes: 2000,
  messageBytes: 48 * 1024,
}

export type QuotedSelectionRefusal = "empty" | "too-many" | "too-long"

type PassageTag = "chat-quote" | "page-element"

const OPENINGS: ReadonlyMap<string, PassageTag> = new Map([
  ["<chat-quote>", "chat-quote"],
  ["<page-element>", "page-element"],
])
const CLIPPED = "…"

const encoder = new TextEncoder()
const bytesOf = (text: string) => encoder.encode(text).length

const lines = (text: string) => text.replace(/\r\n?|\u2028|\u2029/g, "\n")

export function quotableEnd(
  text: string,
  { quoteBytes }: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): string {
  const all = lines(text).trimEnd().split("\n")
  let room = quoteBytes + 1
  const fits = all.reduceRight((kept, line) => {
    room -= bytesOf(line) + 1
    return room < 0 ? kept : kept + 1
  }, 0)
  return all.slice(-Math.max(fits, 1)).join("\n")
}

export function quotedPassageOf(
  quote: string,
  comment: string,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
  kind?: QuotedPassage["kind"],
): QuotedPassage | null {
  const passage = clipped(lines(quote).trim(), limits.quoteBytes)
  if (passage === "") return null
  return {
    quote: passage,
    comment: clipped(lines(comment).trim(), limits.commentBytes),
    ...(kind ? { kind } : {}),
  }
}

export function quotedCommentFits(
  held: readonly QuotedSelection[],
  id: string,
  comment: string,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): boolean {
  const existing = held.find((quote) => quote.id === id)?.comment ?? ""
  const written = (said: string) =>
    bytesOf(
      quotedMessageText(
        held.map((quote) => (quote.id === id ? { ...quote, comment: said } : quote)),
        "",
      ),
    )
  return (
    written(clipped(lines(comment), limits.commentBytes)) <=
    Math.max(limits.messageBytes, written(existing))
  )
}

export function quotedComment(
  held: readonly QuotedSelection[],
  id: string,
  comment: string,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): string {
  return quotedCommentFits(held, id, comment, limits)
    ? clipped(lines(comment), limits.commentBytes)
    : (held.find((quote) => quote.id === id)?.comment ?? "")
}

function clipped(text: string, most: number): string {
  if (bytesOf(text) <= most) return text
  const room = most - bytesOf(CLIPPED)
  if (room <= 0) return ""
  let kept = ""
  let used = 0
  for (const char of text) {
    const size = bytesOf(char)
    if (used + size > room) break
    kept += char
    used += size
  }
  return `${kept.trimEnd()}${CLIPPED}`
}

export function quotedSelectionRefusal(
  held: readonly QuotedPassage[],
  offered: QuotedPassage | null,
  limits: QuotedSelectionLimits = QUOTED_SELECTION_LIMITS,
): QuotedSelectionRefusal | null {
  if (offered === null) return "empty"
  if (held.length >= limits.quotes) return "too-many"
  if (bytesOf(quotedMessageText([...held, offered], "")) > limits.messageBytes)
    return "too-long"
  return null
}

const unescaped = (line: string) => line.replace(/^\\+/, "")
const closes = (line: string, tag: PassageTag) => unescaped(line) === `</${tag}>`
const opens = (line: string) => OPENINGS.has(unescaped(line))

function block(passage: QuotedPassage): string {
  const tag: PassageTag = passage.kind === "element" ? "page-element" : "chat-quote"
  const quoted = passage.quote
    .split("\n")
    .map((line) => (line === "" ? ">" : `> ${line}`))
  const said = passage.comment.trim()
  const comment = said
    ? ["", ...said.split("\n").map((line) => (closes(line, tag) ? `\\${line}` : line))]
    : []
  return [`<${tag}>`, ...quoted, ...comment, `</${tag}>`].join("\n")
}

export function unquotedMessageText(text: string): string {
  const [first = "", ...rest] = text.split("\n")
  return opens(first) ? [`\\${first}`, ...rest].join("\n") : text
}

export function quotedMessageText(
  passages: readonly QuotedPassage[],
  text: string,
): string {
  const body = unquotedMessageText(text.trim())
  if (passages.length === 0) return body
  return [...passages.map(block), ...(body ? [body] : [])].join("\n\n")
}

export interface QuotedMessage {
  readonly passages: readonly QuotedPassage[]
  readonly text: string
}

const quoteLine = /^>(?: ([^]*))?$/

export function quotedMessageOf(message: string): QuotedMessage | null {
  const end = message.indexOf("\n")
  const opening = end === -1 ? message : message.slice(0, end)
  if (!opens(opening)) return null
  const all = message.split("\n")
  const passages: QuotedPassage[] = []
  let at = 0
  while (true) {
    const tag = OPENINGS.get(all[at])
    if (!tag) break
    const close = `</${tag}>`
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
      for (; line < all.length && all[line] !== close; line += 1) {
        const text = all[line]
        comment.push(closes(text, tag) ? text.slice(1) : text)
      }
      if (comment.length === 0) return null
    }
    if (all[line] !== close) return null
    passages.push({
      quote: quoted.join("\n"),
      comment: comment.join("\n"),
      ...(tag === "page-element" ? { kind: "element" as const } : {}),
    })
    at = line + 1
    if (at === all.length) break
    if (all[at] !== "") return null
    at += 1
    if (at === all.length) return null
  }
  const rest = all.slice(at)
  const [first = "", ...after] = rest
  const escaped = first.startsWith("\\") && opens(first)
  if (passages.length === 0 && !escaped) return null
  const text = escaped ? [first.slice(1), ...after].join("\n") : rest.join("\n")
  return { passages, text }
}

export function passageLine({ quote, kind }: QuotedPassage): string {
  return kind === "element" ? quote.split("\n")[0] : quote
}

export function quotedMessageLine(message: string): string {
  const quoted = quotedMessageOf(message)
  if (!quoted) return message
  if (quoted.text) return quoted.text
  const [first] = quoted.passages
  return first ? first.comment || passageLine(first) : ""
}
