import { expect, it } from "vitest"
import { openingOf } from "./long-message"

it("[LONGMSG-001|test|short-stays-whole] leaves a short message whole", () => {
  expect(openingOf("Measure the first run.")).toBeNull()
  expect(openingOf("a".repeat(600))).toBeNull()
  expect(openingOf(Array(8).fill("line").join("\n"))).toBeNull()
  expect(openingOf(`short${"\n".repeat(40)}`)).toBeNull()
})

it("[LONGMSG-001|test|first-paragraph] opens a long message with its first paragraph", () => {
  expect(openingOf(`You run it.\n\n## Goal\n${"word ".repeat(200)}`)).toBe(
    "You run it. …",
  )
  expect(openingOf(Array(9).fill("line").join("\n\n"))).toBe("line …")
})

it("[LONGMSG-001|test|cut-at-a-word] cuts a long first paragraph at a word", () => {
  const opening = openingOf("measure ".repeat(200)) ?? ""
  expect(opening).toMatch(/^(measure )+…$/)
  expect(opening.length).toBeLessThanOrEqual(282)
})

it("[LONGMSG-001|test|cut-at-a-word] never cuts a character in half", () => {
  expect(openingOf("🧪".repeat(400))).toBe(`${"🧪".repeat(280)} …`)
})
