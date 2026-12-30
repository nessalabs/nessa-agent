import { describe, expect, it } from "vitest"
import { spanOfAnchor } from "./artifact-anchor"
import { anchorNow, commentPlace, onlySpanOf } from "./comment-place"

const limits = { quoteBytes: 1024, anchorContextCharacters: 16 }
const saved = "# Trip\n\nWe fly at noon.\n\nBring shoes.\n"
const spanOf = (text: string, quote: string) => {
  const span = onlySpanOf(text, quote)
  if (!span) throw new Error(`"${quote}" is not once in the text`)
  return span
}

describe("where a comment's passage is", () => {
  it("[LIVEUI-007|test|comment-while-typing] is the saved version when that has the passage", () => {
    const source = `Ünderway\n\n${saved}`
    const place = commentPlace(source, saved, spanOf(source, "at noon"), limits)
    expect(place).toMatchObject({ in: "saved", anchor: { quote: "at noon" } })
    expect(place && saved.includes(place.anchor.prefix + place.anchor.quote)).toBe(true)
  })

  it("[LIVEUI-007|test|comment-while-typing] is not saved yet when it was just typed", () => {
    const source = saved.replace("noon.", "noon. We land at three.")
    expect(commentPlace(source, saved, spanOf(source, "at three"), limits)).toEqual({
      in: "unsaved",
      anchor: {
        quote: "at three",
        prefix: "t noon. We land ",
        suffix: ".\n\nBring shoes.\n",
      },
    })
  })

  it("[LIVEUI-007|test|comment-while-typing] is not saved yet when only the same words stand elsewhere in the saved version", () => {
    const source = `${saved}\nAnd once more, we all fly at noon, together.\n`
    const at = source.lastIndexOf("at noon")
    const place = commentPlace(source, saved, { start: at, end: at + 7 }, limits)
    expect(place?.in).toBe("unsaved")
  })

  it("[LIVEUI-007|test|comment-not-sent] is found again when words nearby changed, and not once it is gone", () => {
    const before = commentPlace(saved, saved, spanOf(saved, "at noon"), limits)
    if (!before) throw new Error("No place")
    const later = saved.replace("# Trip", "# Our trip to Lisbon")
    const now = anchorNow(later, before.anchor, limits)
    expect(now && spanOfAnchor(later, now)).toEqual(spanOf(later, "at noon"))
    expect(anchorNow("# Trip\n", before.anchor, limits)).toBeUndefined()
  })

  it("[LIVEUI-007|test|comment-while-typing] is not the saved copy when the same words were typed again at the edge", () => {
    const source = "Buy milk\n\nBuy milk"
    const place = commentPlace(source, "Buy milk", { start: 10, end: 18 }, limits)
    expect(place).toMatchObject({ in: "unsaved", anchor: { prefix: "Buy milk\n\n" } })
    expect(
      commentPlace("Buy milk", "Buy milk", { start: 0, end: 8 }, limits),
    ).toMatchObject({ in: "saved" })
  })

  it("[LIVEUI-007|test|comment-while-typing] is not the saved copy when all of it was typed again", () => {
    const once = `${"a".repeat(32)}Buy milk${"z".repeat(32)}`
    const place = commentPlace(
      `${once}\n\n${once}`,
      once,
      { start: 106, end: 114 },
      limits,
    )
    expect(place?.in).toBe("unsaved")
  })

  it("[LIVEUI-007|test|comment-not-sent] is not guessed between two copies that look the same", () => {
    const anchor = { quote: "Hello", prefix: "", suffix: "" }
    expect(anchorNow("Hello", anchor, limits)).toBeDefined()
    expect(anchorNow("Hello Hello", anchor, limits)).toBeUndefined()
  })

  it("is only known from its words alone when they stand once", () => {
    expect(onlySpanOf("é one", "one")).toEqual({ start: 3, end: 6 })
    expect(onlySpanOf("one one", "one")).toBeUndefined()
    expect(onlySpanOf("one", "")).toBeUndefined()
  })
})
