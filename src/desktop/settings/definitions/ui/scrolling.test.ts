// @vitest-environment jsdom
import { expect, it } from "vitest"
import { rangesOf } from "./scrolling"

it("spec_defspage_005_words_are_found_beside_letters_that_grow_in_lower_case", () => {
  const found = (text: string, words: string) => {
    const root = document.createElement("p")
    root.textContent = text
    return rangesOf(root, words).map((range) => [range.startOffset, range.toString()])
  }
  expect(found("İstanbul and 😀 Ankara", "ankara")).toEqual([[16, "Ankara"]])
  expect(found("Aİ", "i̇")).toEqual([[1, "İ"]])
  expect(found("One, one", "ONE")).toEqual([
    [0, "One"],
    [5, "one"],
  ])
})
