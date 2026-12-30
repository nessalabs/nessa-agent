import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { firstLineOf } from "./first-line"

const cases = JSON.parse(
  readFileSync(
    new URL(
      "../../../../crates/nessa-artifacts/tests/fixtures/first-lines.json",
      import.meta.url,
    ),
    "utf8",
  ),
) as { markdown: string; line: string | null }[]

describe("a document's first line", () => {
  it.each(cases)(
    "[ARTSTORE-031|test|the-window-reads-it-as-the-store-does] $markdown",
    ({ markdown, line }) => {
      expect(firstLineOf(markdown) ?? null).toBe(line)
    },
  )

  it("[ARTSTORE-031|test|the-window-reads-it-as-the-store-does] reads only near the start, in whole lines, and at most 255 bytes", () => {
    const filler = `${"word\n".repeat(4000)}`
    expect(firstLineOf(`# First\n\n${filler}`)).toBe("First")
    expect(firstLineOf("x".repeat(16 * 1024 + 1))).toBeUndefined()
    expect(firstLineOf(`---\n${"a: b\n".repeat(4000)}---\nLate`)).toBeUndefined()
    expect(firstLineOf(`# ${"é".repeat(300)}`)).toBe("é".repeat(127))
  })
})
