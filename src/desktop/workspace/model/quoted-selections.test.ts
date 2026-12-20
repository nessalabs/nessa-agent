import { describe, expect, it } from "vitest"
import {
  quotedMessageLine,
  quotedMessageOf,
  quotedMessageText,
  quotedPassageOf,
  quotedSelectionRefusal,
  type QuotedPassage,
} from "./quoted-selections"

const pieces = [
  "a",
  " ",
  ">",
  "> b",
  "<chat-quote>",
  "</chat-quote>",
  "\\</chat-quote>",
  "\\<chat-quote>",
  "",
]

function texts(depth: number): string[] {
  if (depth === 0) return [""]
  const shorter = texts(depth - 1)
  return [
    ...new Set([
      ...shorter,
      ...shorter.flatMap((text) =>
        pieces.map((piece) => (text ? `${text}\n${piece}` : piece)),
      ),
    ]),
  ]
}

const candidates = texts(2)
const normalized = (text: string) => quotedPassageOf(text, "")?.quote

describe("a quoted message", () => {
  it("[QUOTE-001|test|format-round-trip] reads back exactly the passages and words it was written from, for every small text", () => {
    const quotes = [
      ...new Set(candidates.map(normalized).filter((quote) => quote !== undefined)),
    ]
    const comments = [
      ...new Set(candidates.map((text) => quotedPassageOf("q", text)?.comment ?? "")),
    ]
    const bodies = [...new Set(candidates.map((text) => text.trim()))]
    let checked = 0
    for (const quote of quotes)
      for (const comment of comments)
        for (const text of bodies) {
          const one: QuotedPassage = { quote, comment }
          for (const passages of [[one], [one, { quote: "x", comment: "" }]]) {
            expect(quotedMessageOf(quotedMessageText(passages, text))).toEqual({
              passages,
              text,
            })
            checked += 1
          }
        }
    expect(checked).toBeGreaterThan(10_000)
  })

  it("[QUOTE-001|test|format-round-trip] leaves words without passages as they were typed", () => {
    for (const text of candidates) expect(quotedMessageText([], text)).toBe(text.trim())
    expect(quotedMessageOf("just words")).toBeNull()
    expect(quotedMessageOf("<chat-quote>\nnot a quote\n</chat-quote>")).toBeNull()
    expect(quotedMessageOf("<chat-quote>\n> open")).toBeNull()
  })

  it("[QUOTE-001|test|format-round-trip] is written so the agent reads each passage before its comment, then the message", () => {
    expect(
      quotedMessageText(
        [
          { quote: "first line\n\nthird", comment: "why?" },
          { quote: "plain", comment: "" },
        ],
        "Please fix both.",
      ),
    ).toBe(
      "<chat-quote>\n> first line\n>\n> third\n\nwhy?\n</chat-quote>\n\n<chat-quote>\n> plain\n</chat-quote>\n\nPlease fix both.",
    )
  })

  it("[QUOTE-001|test|format-round-trip] names itself in a line by its words, else its first comment, else its first passage", () => {
    expect(
      quotedMessageLine(quotedMessageText([{ quote: "q", comment: "c" }], "words")),
    ).toBe("words")
    expect(quotedMessageLine(quotedMessageText([{ quote: "q", comment: "c" }], ""))).toBe(
      "c",
    )
    expect(quotedMessageLine(quotedMessageText([{ quote: "q", comment: "" }], ""))).toBe(
      "q",
    )
    expect(quotedMessageLine("plain")).toBe("plain")
  })
})

describe("a quoted passage", () => {
  it("[QUOTE-003|test|composer-quote-states] is the selection trimmed, refused when nothing is left, and clipped to its bound", () => {
    const limits = { quotes: 2, quoteChars: 5, commentChars: 3 }
    expect(quotedPassageOf("  \n ", "x", limits)).toBeNull()
    expect(quotedPassageOf(" ab\r\ncd ", " hi ", limits)).toEqual({
      quote: "ab\ncd",
      comment: "hi",
    })
    expect(quotedPassageOf("abcdefgh", "wxyz", limits)).toEqual({
      quote: "abcd…",
      comment: "wx…",
    })
    expect([...quotedPassageOf("😀😀😀😀😀😀", "", limits)!.quote]).toHaveLength(5)
  })

  it("[QUOTE-003|test|composer-quote-states] is refused past the most a message carries", () => {
    const limits = { quotes: 2, quoteChars: 5, commentChars: 3 }
    const held = [
      { id: "1", quote: "a", comment: "" },
      { id: "2", quote: "b", comment: "" },
    ]
    expect(
      quotedSelectionRefusal(held.slice(0, 1), { quote: "c", comment: "" }, limits),
    ).toBeNull()
    expect(quotedSelectionRefusal(held, { quote: "c", comment: "" }, limits)).toBe(
      "too-many",
    )
    expect(quotedSelectionRefusal([], null, limits)).toBe("empty")
  })
})
