import { expect, it } from "vitest"
import {
  permissionsAfter,
  unaskedPermissions,
  type PermissionsEvent,
  type PermissionsReader,
} from "./app-permissions"

type Source = "here" | "elsewhere"

const read = (off: readonly ("sessions.change.everywhere" | "sessions.change")[]) =>
  ({
    kind: "read",
    requested: ["sessions.change", "sessions.change.everywhere"],
    off,
  }) as const

const play = (...events: readonly PermissionsEvent<Source>[]) =>
  events.reduce<PermissionsReader<Source>>(permissionsAfter, unaskedPermissions)

const opened = [
  { type: "asked", source: "here", ask: 1 },
  { type: "answered", ask: 1, reading: read(["sessions.change.everywhere"]) },
] as const

const change = {
  type: "change",
  source: "here",
  ask: 2,
  name: "sessions.change.everywhere",
} as const

it("[PLUGIN-019|test|page-shows-what-is-on] shows only the newest answer from the current gateway", () => {
  expect(play(...opened).reading).toEqual(read(["sessions.change.everywhere"]))
  const again = play(
    ...opened,
    { type: "asked", source: "here", ask: 2 },
    { type: "asked", source: "here", ask: 3 },
    { type: "answered", ask: 3, reading: read([]) },
    { type: "answered", ask: 2, reading: read(["sessions.change"]) },
  )
  expect(again.reading).toEqual(read([]))
  const moved = play(...opened, change, { type: "asked", source: "elsewhere", ask: 3 })
  expect(moved).toEqual({
    source: "elsewhere",
    ask: 3,
    reading: { kind: "reading" },
    waiting: true,
  })
  expect(permissionsAfter(moved, { type: "changed", ask: 2, off: [] })).toBe(moved)
})

it("[PLUGIN-019|test|one-change-at-a-time] admits one change, and shows it only once answered", () => {
  const changing = play(...opened, change)
  expect(changing.reading).toEqual(read(["sessions.change.everywhere"]))
  expect(changing.changing).toEqual({ ask: 2, name: "sessions.change.everywhere" })
  for (const late of [
    { ...change, ask: 3 },
    { ...change, ask: 3, name: "sessions.change" },
    { type: "asked", source: "here", ask: 3 },
    { type: "answered", ask: 1, reading: read([]) },
    { type: "changed", ask: 1, off: [] },
  ] as const)
    expect(permissionsAfter(changing, late)).toBe(changing)
  const changed = permissionsAfter(changing, { type: "changed", ask: 2, off: [] })
  expect(changed.reading).toEqual(read([]))
  expect(changed.changing).toBeUndefined()
})

it("[PLUGIN-019|test|failed-change-keeps-the-answer] keeps the last answer and says why until the next change", () => {
  const refused = play(...opened, change, { type: "refused", ask: 2, words: "No." })
  expect(refused.reading).toEqual(read(["sessions.change.everywhere"]))
  expect(refused.failed).toEqual({ name: "sessions.change.everywhere", words: "No." })
  const reread = [
    { type: "asked", source: "here", ask: 3 },
    { type: "answered", ask: 3, reading: read(["sessions.change.everywhere"]) },
  ] as const
  const after = reread.reduce<PermissionsReader<Source>>(permissionsAfter, refused)
  expect(after.failed).toEqual({ name: "sessions.change.everywhere", words: "No." })
  const unread = permissionsAfter(permissionsAfter(refused, reread[0]), {
    type: "answered",
    ask: 3,
    reading: { kind: "unread" },
  })
  expect(unread.reading).toEqual(read(["sessions.change.everywhere"]))
  expect(unread.failed).toEqual({ name: "sessions.change.everywhere", words: "No." })
  expect(permissionsAfter(after, { ...change, ask: 4 }).failed).toBeUndefined()
})

it("[PLUGIN-019|test|unread-is-not-off] changes nothing it could not read or was not asked for", () => {
  const unread = play(opened[0], {
    type: "answered",
    ask: 1,
    reading: { kind: "unread" },
  })
  expect(unread.reading).toEqual({ kind: "unread" })
  expect(permissionsAfter(unread, change)).toBe(unread)
  const again = permissionsAfter(unread, { type: "asked", source: "here", ask: 2 })
  expect([again.reading.kind, again.waiting]).toEqual(["unread", true])
  const shown = play(...opened)
  expect(permissionsAfter(shown, { ...change, name: "records.read" })).toBe(shown)
})
