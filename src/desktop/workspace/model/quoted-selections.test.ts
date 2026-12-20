import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import {
  quotedComment,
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
          for (const passages of [[], [one], [one, { quote: "x", comment: "" }]]) {
            const written = quotedMessageText(passages, text)
            expect(quotedMessageOf(written) ?? { passages: [], text: written }).toEqual({
              passages,
              text,
            })
            checked += 1
          }
        }
    expect(checked).toBeGreaterThan(10_000)
  })

  it("[QUOTE-001|test|format-round-trip] leaves words without passages as they were typed unless they open with the tag", () => {
    for (const text of candidates)
      if (!/^\\*<chat-quote>(\n|$)/.test(text.trim()))
        expect(quotedMessageText([], text)).toBe(text.trim())
    expect(quotedMessageText([], "<chat-quote>\n> hi\n</chat-quote>")).toBe(
      "\\<chat-quote>\n> hi\n</chat-quote>",
    )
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
  const limits = { quotes: 2, quoteBytes: 5, commentBytes: 4, messageBytes: 64 }

  it("[QUOTE-003|test|composer-quote-states] is the selection trimmed, refused when nothing is left, and clipped to its bound in UTF-8 bytes", () => {
    expect(quotedPassageOf("  \n ", "x", limits)).toBeNull()
    expect(quotedPassageOf(" ab\r\ncd ", " hi ", limits)).toEqual({
      quote: "ab\ncd",
      comment: "hi",
    })
    expect(quotedPassageOf("abcdefgh", "wxyz!", limits)).toEqual({
      quote: "ab…",
      comment: "w…",
    })
    expect(quotedPassageOf("😀😀😀", "", { ...limits, quoteBytes: 8 })!.quote).toBe("😀…")
  })

  it("[QUOTE-003|test|composer-quote-states] is refused past the most quotes or bytes a message carries", () => {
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
    expect(
      quotedSelectionRefusal(
        held.slice(0, 1),
        { quote: "c", comment: "" },
        { ...limits, messageBytes: 40 },
      ),
    ).toBe("too-long")
    expect(quotedSelectionRefusal([], null, limits)).toBe("empty")
  })

  it("[QUOTE-003|test|composer-quote-states] keeps an edited comment within what the message has room for", () => {
    const held = [
      { id: "1", quote: "a", comment: "" },
      { id: "2", quote: "b", comment: "" },
    ]
    const room = { ...limits, commentBytes: 100, messageBytes: 80 }
    const comment = quotedComment(held, "1", "x".repeat(100), room)
    const written = quotedMessageText(
      held.map((quote) => (quote.id === "1" ? { ...quote, comment } : quote)),
      "",
    )
    expect(new TextEncoder().encode(written).length).toBeLessThanOrEqual(80)
    expect(comment.endsWith("…")).toBe(true)
    expect(quotedComment(held, "1", " keep spaces ", room)).toBe(" keep spaces ")

    const escapes = quotedComment(held, "1", "</chat-quote>\n".repeat(10), room)
    expect(
      new TextEncoder().encode(
        quotedMessageText(
          held.map((quote) =>
            quote.id === "1" ? { ...quote, comment: escapes } : quote,
          ),
          "",
        ),
      ).length,
    ).toBeLessThanOrEqual(80)

    const over = [
      { id: "1", quote: "a", comment: "already long comment" },
      { id: "2", quote: "b", comment: "" },
    ]
    expect(
      quotedComment(over, "1", "already long comment!", { ...room, messageBytes: 40 }),
    ).toBe("already long comment")
  })
})

const shared = JSON.parse(
  readFileSync(
    new URL(
      "../../../../crates/nessa-protocol/tests/fixtures/quoted-message.json",
      import.meta.url,
    ),
    "utf8",
  ),
) as {
  cases: {
    text: string
    passages: QuotedPassage[] | null
    words: string | null
    line: string
  }[]
}

describe("the gateway's quoted messages", () => {
  it("[QUOTE-001|test|format-round-trip] reads each shared case as the gateway does", () => {
    expect(shared.cases.length).toBeGreaterThan(5)
    for (const case_ of shared.cases) {
      const read = quotedMessageOf(case_.text)
      expect(read?.passages ?? null).toEqual(case_.passages)
      expect(read?.text ?? null).toEqual(case_.words)
      expect(quotedMessageLine(case_.text)).toBe(case_.line)
    }
  })
})
