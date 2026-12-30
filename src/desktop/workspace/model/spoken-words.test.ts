import { describe, expect, it } from "vitest"
import { caretAfterWords, spokenInto } from "./spoken-words"

describe("where spoken words land", () => {
  it.each([
    ["", 0, "Check the totals.", "Check the totals."],
    ["Open the report", 15, "And check totals.", "Open the report and check totals."],
    ["Open it. ", 9, "Check totals.", "Open it. Check totals."],
    ["Open the now", 9, "Report.", "Open the report now"],
    ["Open the report.", 8, "Big.", "Open the big report."],
    ["Fix it, please", 6, "Today.", "Fix it today, please"],
    ["First\n", 6, "Second line.", "First\nSecond line."],
    ["Ask", 3, "NASA about it.", "Ask NASA about it."],
    ["Then", 4, "I will go.", "Then I will go."],
    ["See you", 7, "Monday.", "See you Monday."],
    ["You", 3, "May go.", "You may go."],
    ["Ask", 3, "Sarah.", "Ask sarah."],
    ["Same", 4, "  ", "Same"],
    ["Short", 99, "Words.", "Short words."],
  ])("%j at %i hears %j", (text, at, heard, expected) => {
    expect(spokenInto(text, at, heard)).toBe(expected)
  })

  it("leaves the cursor behind the words", () => {
    const after = spokenInto("Open the now", 9, "Report.")
    expect(after.slice(0, caretAfterWords("Open the now", 9, after))).toBe(
      "Open the report ",
    )
    expect(caretAfterWords("a", 1, "a word")).toBe(6)
  })
})
