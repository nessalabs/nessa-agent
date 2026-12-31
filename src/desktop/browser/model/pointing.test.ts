import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  marksKept,
  notPointing,
  pickEdited,
  stepPointing,
  type Pointing,
  type PointingEvent,
} from "./pointing"

const quotes = ["a", "b"] as const
const pick = (quoteId: string) => ({ mark: `m-${quoteId}`, quoteId, x: 0, y: 0 })

const events: readonly PointingEvent[] = [
  { kind: "started", attempt: 1 },
  { kind: "started", attempt: 2 },
  { kind: "stopped" },
  { kind: "said", attempt: 1, message: "full" },
  { kind: "moved" },
  ...quotes.flatMap((quoteId): PointingEvent[] => [
    { kind: "picked", attempt: 1, pick: pick(quoteId) },
    { kind: "picked", attempt: 2, pick: pick(quoteId) },
    { kind: "edited", quoteId },
  ]),
]

const held = quotes.map((id) => ({ id }))

it("[PAGEPOINT-003|test|pointing-states] a box is open only for a pick, one at a time, and nothing is kept once it is off", () => {
  const result = checkReachable<Pointing, PointingEvent>({
    initial: notPointing,
    actions: events,
    step: stepPointing,
    invariants: [
      {
        name: "the box belongs to a pick",
        check: (state) =>
          state.kind === "off" ||
          state.editing === null ||
          state.picks.some(({ quoteId }) => quoteId === state.editing),
      },
      {
        name: "a pick is held once",
        check: (state) =>
          new Set(marksKept(state, held)).size === marksKept(state, held).length,
      },
      {
        name: "stopping forgets",
        check: (state, path) => path.at(-1)?.kind !== "stopped" || state === notPointing,
      },
      {
        name: "a pick of an earlier round changes nothing",
        check: (state) =>
          state.kind === "off" ||
          (["picked", "said"] as const).every((kind) => {
            const attempt = state.attempt + 1
            const late: PointingEvent =
              kind === "picked"
                ? { kind, attempt, pick: pick("a") }
                : { kind, attempt, message: "late" }
            return stepPointing(state, late) === state
          }),
      },
      {
        name: "a page that moved has no box",
        check: (state, path) =>
          path.at(-1)?.kind !== "moved" || pickEdited(state, held) === null,
      },
    ],
  })
  expect(result).toMatchObject({ ok: true, truncated: false })
  expect(result.visited).toBeGreaterThan(15)
})

it("[PAGEPOINT-003|test|pointing-states] a pick taken off the message loses its mark and its box", () => {
  const events: readonly PointingEvent[] = [
    { kind: "started", attempt: 1 },
    { kind: "picked", attempt: 1, pick: pick("a") },
    { kind: "picked", attempt: 1, pick: pick("b") },
  ]
  const state = events.reduce(stepPointing, notPointing)
  expect(marksKept(state, held)).toEqual(["m-a", "m-b"])
  expect(pickEdited(state, held)?.quoteId).toBe("b")
  expect(marksKept(state, [{ id: "a" }])).toEqual(["m-a"])
  expect(pickEdited(state, [{ id: "a" }])).toBeNull()
})
