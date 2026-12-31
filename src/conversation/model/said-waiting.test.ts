import { expect, it } from "vitest"
import { isSaid, saidInOrder } from "./said-waiting"

const nothing = { text: "", attachments: [], files: [], uploads: [] }

it("[PANELSEND-005|test|own-notes-do-not-wait] a waiting message with nothing in it is Nessa's own note to the agent", () => {
  expect(isSaid(nothing)).toBe(false)
  expect(isSaid({ ...nothing, text: "ship it" })).toBe(true)
  for (const held of ["attachments", "files", "uploads"])
    expect(isSaid({ ...nothing, [held]: [{}] })).toBe(true)
})

it("[PANELSEND-005|test|own-notes-keep-their-place] moving messages leaves Nessa's own notes where they were", () => {
  const waiting = [
    { ...nothing, turnId: "a", text: "one" },
    { ...nothing, turnId: "note" },
    { ...nothing, turnId: "b", text: "two" },
  ]
  expect(saidInOrder(waiting, ["b", "a"])).toEqual(["b", "note", "a"])
})
