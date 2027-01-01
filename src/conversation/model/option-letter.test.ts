import { expect, it } from "vitest"
import { letterAt, optionLetter, optionNamed } from "./option-letter"

it("[PANELASK-017|test|a-letter-for-each-option] gives every option its own letter, and a number past Z", () => {
  const marks = Array.from({ length: 32 }, (_, index) => optionLetter(index))
  expect(marks.slice(0, 4)).toEqual(["A", "B", "C", "D"])
  expect(marks.slice(25, 28)).toEqual(["Z", "27", "28"])
  expect(new Set(marks).size).toBe(marks.length)
})

it("[PANELASK-017|test|only-a-letter-alone] reads one letter that an option has, and nothing else", () => {
  for (let index = 0; index < 26; index++)
    for (const typed of [optionLetter(index), ` ${optionLetter(index).toLowerCase()} `])
      expect(letterAt(typed, 26)).toBe(index)
  for (const typed of ["", " ", "AB", "A.", "1", "é", "D"])
    expect(letterAt(typed, 3)).toBe(-1)
  expect(optionNamed(["Beach", "Town"], "b")).toBe("Town")
  expect(optionNamed(["Beach", "Town"], "c")).toBeUndefined()
  expect(optionNamed([], "a")).toBeUndefined()
})
