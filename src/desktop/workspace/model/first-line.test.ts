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

  it.each([
    ">",
    "> ",
    "- ",
    "1. ",
    "[",
    "![",
    "](",
    "*a ",
    "**a",
    "_a_",
    "`",
    "~~",
    "<",
    "<a ",
    "&",
    "\\",
    "|",
    "[^a]: ",
    "<!--",
    "\t",
    "=\n",
    "- a\n  ",
    "[a]: b\n",
  ])(
    "[ARTSTORE-031|test|a-document-made-to-be-hard-to-read-is-recorded] reads a document full of %j",
    (part) => {
      const filler = part.repeat((16 * 1024) / part.length - 8)
      expect(firstLineOf(`# First\n\n${filler}`)).toBe("First")
      firstLineOf(`${filler}\n\n# Last`)
      firstLineOf(`# ${filler}`)
    },
  )

  it("[ARTSTORE-031|test|a-document-made-to-be-hard-to-read-is-recorded] keeps the line above text nested too deep, and past a long rule", () => {
    expect(firstLineOf(`# First\n${"> ".repeat(70)}deep\n`)).toBe("First")
    expect(firstLineOf(`# First\n${"[".repeat(2100)}`)).toBe("First")
    expect(firstLineOf(`${"- ".repeat(70)}\n\n# After\n`)).toBe("After")
  })
})
