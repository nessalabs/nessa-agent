import { expect, it } from "vitest"
import { letterAt, optionLetter, optionNamed, shownLetter } from "./option-letter"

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
})

it("[PANELASK-017|test|a-label-before-a-letter] a letter that is an option's whole label means that option", () => {
  const named = (labels: string[], typed: string) =>
    optionNamed(
      labels.map((label) => ({ label })),
      typed,
    )?.label
  expect(named(["Beach", "Town"], "b")).toBe("Town")
  expect(named(["Beach", "Town"], "c")).toBeUndefined()
  expect(named([], "a")).toBeUndefined()
  for (const typed of ["C", " c "]) expect(named(["C", "B", "A"], typed)).toBe("C")
  expect(named(["C", "D"], "d")).toBe("D")
})

it("[PANELASK-017|test|a-letter-only-where-it-picks] an option shows its letter only when that letter picks it", () => {
  const letters = (...labels: string[]) => {
    const options = labels.map((label) => ({ label }))
    return options.map((_, index) => shownLetter(options, index))
  }
  expect(letters("Apple", "Banana")).toEqual(["A", "B"])
  expect(letters("B", "A", "Other")).toEqual([undefined, undefined, "C"])
  expect(letters("A", "B")).toEqual(["A", "B"])
  expect(letters(...Array.from({ length: 27 }, () => "x")).at(-1)).toBe("27")
})
