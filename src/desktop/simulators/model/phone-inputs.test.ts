import { expect, it } from "vitest"
import {
  inputOfKey,
  isRoomFor,
  mostWaiting,
  pastedPieces,
  withInput,
  type PhoneInput,
} from "./phone-inputs"

const typed = (text: string): PhoneInput => ({ kind: "type", text })
const limits = { keys: 5, textBytes: 30 }
const add = (waiting: readonly PhoneInput[], input: PhoneInput) =>
  withInput(waiting, input, limits)
const plain = { altKey: false, ctrlKey: false, metaKey: false, isComposing: false }

it("[SIMVIEW-007|test|letters-together] letters that wait go together, never across a tap or past the limit", () => {
  const tap: PhoneInput = {
    kind: "touch",
    touchId: "one",
    step: 0,
    at: { x: 1, y: 2 },
    isLifted: false,
  }
  const waiting = [typed("a"), typed("b"), tap, typed("c"), typed("d")].reduce(
    add,
    [] as readonly PhoneInput[],
  )
  expect(waiting).toEqual([typed("ab"), tap, typed("cd")])
  const full = [typed("x".repeat(limits.keys))]
  expect(add(full, typed("y"))).toHaveLength(2)
  const many = Array.from({ length: mostWaiting }, () => tap)
  expect(add(many, tap)).toBe(many)
})

it("[SIMVIEW-007|test|latest-place] a waiting finger goes to its latest place, and its start and its lifting are never dropped", () => {
  const finger = (touchId: string, step: number, isLifted = false): PhoneInput => ({
    kind: "touch",
    touchId,
    step,
    at: { x: step, y: step },
    isLifted,
  })
  const moves = [finger("a", 0), finger("a", 1), finger("a", 2), finger("a", 3, true)]
  const next = [finger("b", 0), finger("b", 1)]
  expect([...moves, ...next].reduce(add, [] as readonly PhoneInput[])).toEqual([
    finger("a", 0),
    finger("a", 3, true),
    finger("b", 0),
    finger("b", 1),
  ])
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
  const text = `${"a".repeat(9)}😀${"b".repeat(5)}`
  const pieces = pastedPieces(text, limits)
  expect(pieces).toEqual([
    { kind: "paste", text: "a".repeat(9) },
    { kind: "paste", text: "😀bbbbb" },
  ])
  expect(pastedPieces("", limits)).toEqual([])
})

it("[SIMVIEW-007|test|within-limits] never sends more than the server takes, and has no room for half a paste", () => {
  const pieces = pastedPieces("語".repeat(12), { textBytes: 16 })
  const bytes = pieces.map(
    (piece) => piece.kind === "paste" && new TextEncoder().encode(piece.text).length,
  )
  expect(bytes).toEqual([15, 15, 6])
  const waiting = Array.from({ length: mostWaiting - 1 }, () => typed("a"))
  expect(isRoomFor(waiting, 1)).toBe(true)
  expect(isRoomFor(waiting, 2)).toBe(false)
})

it("[SIMVIEW-014|test|latest-angle] keeps only the newest of the angles that wait", () => {
  const fold = (degrees: number): PhoneInput => ({ kind: "fold", degrees })
  const home: PhoneInput = { kind: "press", button: "home" }
  const waiting = [fold(10), fold(20), home, fold(30), fold(40)].reduce(
    add,
    [] as readonly PhoneInput[],
  )
  expect(waiting).toEqual([fold(20), home, fold(40)])
})
