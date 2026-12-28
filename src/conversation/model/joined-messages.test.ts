import { describe, expect, it } from "vitest"
import { answerRuns, joinedByTurn } from "./joined-messages"

const text = (offset: number, messageId?: string) => ({
  offset,
  kind: "text",
  ...(messageId === undefined ? {} : { messageId }),
})
const tool = (offset: number) => ({ offset, kind: "tool" })
const sent = (id: string, steeringOffset: number) => ({
  id,
  steeringTarget: "run",
  steeringOffset,
})
const drawn = (
  parts: readonly ReturnType<typeof text>[],
  joined: readonly ReturnType<typeof sent>[],
) =>
  answerRuns(parts, joined).map((run) => ({
    joined: run.joined.map((message) => message.id),
    parts: run.parts.map((part) => part.offset),
  }))

describe("[MIDTURN-009] where a message that joined an answer stands", () => {
  it("stands before the whole answer when it joined before the first part", () => {
    expect(drawn([tool(0), text(4)], [sent("a", 0)])).toEqual([
      { joined: [], parts: [] },
      { joined: ["a"], parts: [0, 4] },
    ])
  })

  it("stands between what was written before and after it", () => {
    expect(drawn([tool(0), tool(3), text(6)], [sent("a", 2), sent("b", 3)])).toEqual([
      { joined: [], parts: [0] },
      { joined: ["a", "b"], parts: [3, 6] },
    ])
  })

  it("stands last while nothing has been written after it", () => {
    expect(drawn([tool(0)], [sent("a", 5)])).toEqual([
      { joined: [], parts: [0] },
      { joined: ["a"], parts: [] },
    ])
  })

  it("[MIDTURN-009|test|joined-inside-a-named-message-stands-after-it] waits for the end of the agent message it arrived in the middle of", () => {
    expect(
      drawn([text(0, "one"), text(4, "one"), text(8, "two")], [sent("a", 4)]),
    ).toEqual([
      { joined: [], parts: [0, 4] },
      { joined: ["a"], parts: [8] },
    ])
  })

  it("cuts text whose message the agent did not name", () => {
    expect(drawn([text(0), text(4)], [sent("a", 4)])).toEqual([
      { joined: [], parts: [0] },
      { joined: ["a"], parts: [4] },
    ])
  })

  it("keeps every part and every message once and in order, wherever they joined", () => {
    const parts = [tool(0), text(1, "one"), text(3, "one"), tool(5), text(6)]
    for (let first = 0; first <= 8; first += 1)
      for (let second = first; second <= 8; second += 1) {
        const runs = drawn(parts, [sent("a", first), sent("b", second)])
        expect(runs.flatMap((run) => run.parts)).toEqual([0, 1, 3, 5, 6])
        expect(runs.flatMap((run) => run.joined)).toEqual(["a", "b"])
      }
  })

  it("groups by turn in the order they joined, and leaves out an unlisted turn", () => {
    const late = sent("late", 7)
    const early = sent("early", 2)
    const gone = { ...sent("gone", 0), steeringTarget: "left" }
    expect(joinedByTurn([late, gone, early], new Set(["run"]))).toEqual(
      new Map([["run", [early, late]]]),
    )
  })

  it("refuses a joined message with no place", () => {
    expect(() => joinedByTurn([{ steeringTarget: "run" }], new Set(["run"]))).toThrow(
      "no observation offset",
    )
  })
})
