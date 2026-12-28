import { expect, it } from "vitest"
import { newestRead } from "./newest-read"

it("takes reads in the order they were asked, and drops one overtaken by a later one", () => {
  const reads = newestRead()
  const [first, second, third] = [reads.ask(), reads.ask(), reads.ask()]
  expect(reads.take(first)).toBe(true)
  expect(reads.take(third)).toBe(true)
  expect(reads.take(second)).toBe(false)
  expect(reads.take(reads.ask())).toBe(true)
})
