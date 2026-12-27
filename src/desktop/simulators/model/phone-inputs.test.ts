import { expect, it } from "vitest"
import {
  inputOfKey,
  mostWaiting,
  typedAtOnce,
  typedPieces,
  withInput,
  type PhoneInput,
} from "./phone-inputs"

const typed = (text: string): PhoneInput => ({ kind: "type", text })
const plain = { altKey: false, ctrlKey: false, metaKey: false, isComposing: false }

it("[SIMVIEW-007|test|letters-together] letters that wait go together, never across a tap or past the limit", () => {
  const tap: PhoneInput = { kind: "tap", at: { x: 1, y: 2 } }
  const waiting = [typed("a"), typed("b"), tap, typed("c"), typed("d")].reduce(
    withInput,
    [] as readonly PhoneInput[],
  )
  expect(waiting).toEqual([typed("ab"), tap, typed("cd")])
  const full = [typed("x".repeat(typedAtOnce))]
  expect(withInput(full, typed("y"))).toHaveLength(2)
  const many = Array.from({ length: mostWaiting }, () => tap)
  expect(withInput(many, tap)).toBe(many)
})

it("[SIMVIEW-007|test|letters-together] knows letters, delete and return, and leaves shortcuts and Tab alone", () => {
  expect(inputOfKey({ ...plain, key: "é" })).toEqual(typed("é"))
  expect(inputOfKey({ ...plain, key: "Backspace" })).toMatchObject({ button: "delete" })
  expect(inputOfKey({ ...plain, key: "Enter" })).toMatchObject({ button: "return" })
  for (const key of ["Tab", "Escape", "F5", "constructor"])
    expect(inputOfKey({ ...plain, key })).toBeUndefined()
  expect(inputOfKey({ ...plain, key: "w", metaKey: true })).toBeUndefined()
  expect(inputOfKey({ ...plain, key: "w", ctrlKey: true })).toBeUndefined()
  expect(inputOfKey({ ...plain, key: "ˆ", isComposing: true })).toBeUndefined()
})

it("[SIMVIEW-007|test|pasted] a long pasted text goes in pieces that never split a letter", () => {
  const text = `${"a".repeat(typedAtOnce - 1)}😀${"b".repeat(5)}`
  const pieces = typedPieces(text)
  expect(pieces).toEqual([typed("a".repeat(typedAtOnce - 1)), typed("😀bbbbb")])
  expect(typedPieces("")).toEqual([])
})
