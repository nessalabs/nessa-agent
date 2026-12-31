import { expect, it } from "vitest"
import {
  canAsk,
  hasWork,
  isAdded,
  isCombining,
  noWork,
  stepWork,
  type ChatWork,
  type WorkEvent,
  type WorkRefusal,
  type WorkState,
} from "./chat-work"

const notAdded: ChatWork = {
  into: "main",
  canAdd: true,
  canUndo: false,
  combining: false,
  unsolved: [],
}
const added: ChatWork = {
  into: "main",
  canAdd: false,
  canUndo: true,
  combining: false,
  unsolved: [],
}
const conflict: WorkRefusal = { why: "conflict", files: ["a.txt"], more: false }
const noAnswer: WorkRefusal = { why: "unconfirmed", files: [], more: false }
const after = (...events: WorkEvent[]): WorkState => events.reduce(stepWork, noWork)
const known = (work: ChatWork | null): WorkEvent[] => [
  { kind: "read", ticket: 1 },
  { kind: "told", ticket: 1, work },
]

it("[WORKCARD-002|test|newest-read-counts] keeps the newest answer in any order", () => {
  const asked = [
    { kind: "read", ticket: 1 },
    { kind: "read", ticket: 2 },
  ] as const
  const older = { kind: "told", ticket: 1, work: notAdded } as const
  const newer = { kind: "told", ticket: 2, work: added } as const
  expect(after(...asked, older, newer).work).toEqual(added)
  expect(after(...asked, newer, older).work).toEqual(added)
  expect(after(...asked, older).work).toBeNull()
})

it("[WORKCARD-002|test|one-change-at-a-time] takes one change, and only one that is possible", () => {
  const ready = after(...known(notAdded))
  expect(canAsk(ready, "undo")).toBe(false)
  expect(stepWork(ready, { kind: "asked", change: "undo" })).toBe(ready)
  const busy = stepWork(ready, { kind: "asked", change: "add" })
  expect(busy.doing).toBe("add")
  expect(canAsk(busy, "add")).toBe(false)
  expect(stepWork(busy, { kind: "asked", change: "add" })).toBe(busy)
  const done = stepWork(busy, { kind: "ended", answer: "settled" })
  expect(done.doing).toBeNull()
  expect(done.work).toEqual(notAdded)
})

it("[WORKCARD-003|test|goes-with-the-next-look] drops a refusal with the next change or look", () => {
  const refused = after(
    ...known(notAdded),
    { kind: "asked", change: "add" },
    { kind: "ended", answer: conflict },
  )
  expect(refused.refused).toEqual({ ...conflict, change: "add" })
  const readAgain = [
    { kind: "read", ticket: 2 },
    { kind: "told", ticket: 2, work: notAdded },
  ] as const
  expect(readAgain.reduce<WorkState>(stepWork, refused).refused).not.toBeNull()
  expect(stepWork(refused, { kind: "looked" }).refused).toBeNull()
  expect(stepWork(refused, { kind: "asked", change: "add" }).refused).toBeNull()
})

it("[WORKCARD-003|test|no-answer] says it isn't known until a read shows that it was made", () => {
  const unknown = after(
    ...known(notAdded),
    { kind: "asked", change: "add" },
    { kind: "ended", answer: noAnswer },
    { kind: "read", ticket: 2 },
  )
  const told = (work: ChatWork) => stepWork(unknown, { kind: "told", ticket: 2, work })
  expect(told(notAdded).refused?.why).toBe("unconfirmed")
  expect(told(added).refused).toBeNull()
})

it("[WORKCARD-001|test|nothing-to-do] has a card only for something to add or undo", () => {
  expect(hasWork(noWork)).toBe(false)
  expect(hasWork(after(...known(null)))).toBe(false)
  expect(
    hasWork(
      after(
        ...known({
          into: "main",
          canAdd: false,
          canUndo: false,
          combining: false,
          unsolved: [],
        }),
      ),
    ),
  ).toBe(false)
  expect(hasWork(after(...known(notAdded)))).toBe(true)
  expect(hasWork(after(...known(added)))).toBe(true)
})

it("[WORKCARD-003|test|a-read-fails] says it couldn't check only while the newest read has failed", () => {
  const shown = after(...known(notAdded), { kind: "read", ticket: 2 })
  expect(stepWork(shown, { kind: "unread", ticket: 1 })).toBe(shown)
  const unread = stepWork(shown, { kind: "unread", ticket: 2 })
  expect(unread.refused?.why).toBe("unread")
  expect(unread.work).toEqual(notAdded)
  const again = stepWork(unread, { kind: "read", ticket: 3 })
  expect(stepWork(again, { kind: "told", ticket: 3, work: notAdded }).refused).toBeNull()
  const busy = stepWork(shown, { kind: "asked", change: "add" })
  expect(stepWork(busy, { kind: "unread", ticket: 2 }).refused).toBeNull()
  const refused = stepWork(busy, { kind: "ended", answer: conflict })
  expect(stepWork(refused, { kind: "unread", ticket: 2 })).toEqual({
    ...refused,
    over: 2,
  })
  const first = after({ kind: "read", ticket: 1 }, { kind: "unread", ticket: 1 })
  expect(hasWork(first)).toBe(false)
  const neither = {
    into: "main",
    canAdd: false,
    canUndo: false,
    combining: false,
    unsolved: [],
  }
  const idle = after(...known(neither), { kind: "read", ticket: 2 })
  expect(hasWork(stepWork(idle, { kind: "unread", ticket: 2 }))).toBe(false)
})

it("[WORKCARD-002|test|newest-read-counts] is added only with an add to undo and nothing more to add", () => {
  const neither = {
    into: "main",
    canAdd: false,
    canUndo: false,
    combining: false,
    unsolved: [],
  }
  expect(isAdded(after(...known(added)))).toBe(true)
  expect(isAdded(after(...known(neither)))).toBe(false)
  expect(isAdded(after(...known({ ...added, canAdd: true })))).toBe(false)
})

it("[WORKCARD-006|unit|nothing-is-asked-meanwhile] asks nothing while both versions are combined", () => {
  const combining = after(...known({ ...notAdded, canUndo: true, combining: true }))
  expect(isCombining(combining)).toBe(true)
  expect(canAsk(combining, "add")).toBe(false)
  expect(canAsk(combining, "undo")).toBe(false)
  const open = after(...known({ ...notAdded, unsolved: ["a.txt"] }))
  expect(canAsk(open, "add")).toBe(true)
})
