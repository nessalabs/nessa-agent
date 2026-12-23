import { expect, it } from "vitest"
import { changedRecord, withoutNumber } from "./kept-docs"

const at = { scope: "home", stream: "trip", key: "ana" }

it("[DOCAWAY-002|test|two-windows-two-numbers] keeps what a change leaves out, and holds a number once", () => {
  const first = changedRecord(at, undefined, { canWrite: true, numbers: [4, 5] })
  const second = changedRecord(at, first, { name: Uint8Array.of(1), numbers: [5, 6] })
  expect(second).toEqual({
    ...at,
    name: Uint8Array.of(1),
    canWrite: true,
    numbers: [4, 5, 6],
  })
  expect(withoutNumber(second)).toEqual([{ ...second, numbers: [5, 6] }, 4])
  expect(withoutNumber({ ...second, numbers: [] })[1]).toBeUndefined()
  expect(changedRecord(at, second, { canWrite: false }).canWrite).toBe(false)
})
