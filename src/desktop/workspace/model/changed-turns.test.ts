import { expect, it } from "vitest"
import {
  noTurns,
  standingTurn,
  stepTurns,
  turnWith,
  type ChangedTurn,
  type TurnsEvent,
} from "./changed-turns"

const turn = (turnId: string, files: number | null): ChangedTurn => ({
  turnId,
  changed: files === null ? null : { files, additions: files, deletions: 0 },
  others: 0,
  isWhole: true,
})

it("[TURNCARD-005|test|newest-read-counts] keeps what the newest read said in every order of three reads", () => {
  const reads = [1, 2, 3]
  const events: TurnsEvent[] = reads.flatMap((ticket) => [
    { kind: "read" as const, ticket },
    {
      kind: "told" as const,
      ticket,
      told: { turns: [turn(`${ticket}`, ticket)], isKeeping: false },
    },
  ])
  let orders = 0
  const walk = (state: typeof noTurns, left: readonly TurnsEvent[]) => {
    if (left.length === 0) {
      orders += 1
      expect(state.turns.map((each) => each.turnId)).toEqual(["3"])
    }
    left.forEach((event, at) => {
      const asked = !left.some(
        (other) =>
          other !== event &&
          other.kind === "read" &&
          (event.kind === "read"
            ? other.ticket < event.ticket
            : other.ticket === event.ticket),
      )
      if (!asked) return
      const next = stepTurns(state, event)
      expect(next.applied).toBeLessThanOrEqual(next.issued)
      expect(next.applied).toBeGreaterThanOrEqual(state.applied)
      walk(
        next,
        left.filter((_, index) => index !== at),
      )
    })
  }
  walk(noTurns, events)
  expect(orders).toBe(15)
})

it("[TURNCARD-001|test|a-question-only-turn] stands on the last turn that changed a file", () => {
  expect(standingTurn([], ["one"])).toBeNull()
  expect(standingTurn([turn("one", 0)], ["one"])).toBeNull()
  expect(standingTurn([turn("one", 2), turn("two", 1)], ["two"])).toMatchObject({
    turn: { turnId: "two" },
    isEarlier: false,
  })
  expect(standingTurn([turn("one", 2), turn("two", 0)], ["two"])).toMatchObject({
    turn: { turnId: "one" },
    isEarlier: true,
  })
  expect(standingTurn([turn("one", 2), turn("two", null)], ["two"])).toBeNull()
  const leftOut = { ...turn("two", 0), isWhole: false }
  expect(standingTurn([turn("one", 2), leftOut], ["two"])).toBeNull()
})

it("[TURNCARD-001|test|not-listed-yet] never stands on an older turn when the latest is not listed", () => {
  const turns = [turn("one", 2), turn("two", 1)]
  expect(standingTurn(turns, ["three"])).toBeNull()
  expect(standingTurn(turns, [])).toBeNull()
  expect(standingTurn(turns, ["resumed", "two"])).not.toBeNull()
})

it("finds a turn by any of its ids", () => {
  const turns = [turn("one", 2), turn("two", null)]
  expect(turnWith(turns, ["zero", "one"])?.turnId).toBe("one")
  expect(turnWith(turns, ["zero"])).toBeUndefined()
})
