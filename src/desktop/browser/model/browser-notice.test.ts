import { describe, expect, it } from "vitest"
import {
  firstNotice,
  noNotice,
  readsBehind,
  stepNotice,
  type BrowserNoticeEvent,
  type BrowserNoticeState,
} from "./browser-notice"

const events: BrowserNoticeEvent[] = [
  { kind: "said", message: "one" },
  { kind: "said", message: "two" },
  { kind: "closed" },
  { kind: "left" },
  { kind: "viewMade" },
  { kind: "viewHanded" },
  ...[0, 1, 2].map((asks): BrowserNoticeEvent => ({ kind: "passkeyAsked", asks })),
  ...[true, false].flatMap((moved) =>
    [undefined, 0, 1, 2].map((asks): BrowserNoticeEvent => ({
      kind: "read",
      moved,
      asks,
    })),
  ),
]

const read = (state: BrowserNoticeState, moved: boolean, asks?: number) =>
  stepNotice(state, { kind: "read", moved, asks })

function reachable(): BrowserNoticeState[] {
  const seen = new Map([[JSON.stringify(noNotice), noNotice]])
  const queue = [noNotice]
  for (let state = queue.pop(); state; state = queue.pop())
    for (const event of events) {
      const next = stepNotice(state, event)
      const name = JSON.stringify(next)
      if (seen.has(name)) continue
      seen.set(name, next)
      queue.push(next)
    }
  return [...seen.values()]
}

describe("BROWSERNOTICE-001", () => {
  const states = reachable()

  it("the newest notice is the one shown", () => {
    for (const state of states) {
      expect(stepNotice(state, { kind: "said", message: "new" }).shown).toEqual({
        kind: "said",
        message: "new",
      })
      expect(stepNotice(state, { kind: "passkeyAsked", asks: 9 }).shown.kind).toBe(
        "passkey",
      )
    }
  })

  it("one ask for a passkey is told once, whatever is read after it", () => {
    for (const state of states) {
      const told = stepNotice(state, { kind: "passkeyAsked", asks: 9 })
      let closed = stepNotice(told, { kind: "closed" })
      for (const moved of [false, true, true, false]) {
        closed = read(closed, moved, 9)
        expect(closed.shown.kind).toBe("none")
      }
    }
  })

  it("a read shows an ask whose event was missed, except one from before a handover", () => {
    const made = stepNotice(noNotice, { kind: "viewMade" })
    expect(read(made, false, 1).shown.kind).toBe("passkey")
    for (const state of states) {
      const handed = stepNotice(state, { kind: "viewHanded" })
      const first = read(handed, false, 3)
      expect(first.shown.kind).toBe("none")
      expect(read(first, false, 4).shown.kind).toBe("passkey")
    }
  })

  it("a notice outlives the reads that were behind it, and no later move", () => {
    for (const state of states) {
      let next = stepNotice(state, { kind: "said", message: "early" })
      for (let behind = 0; behind < readsBehind; behind++) {
        next = read(next, true)
        expect(next.shown.kind).toBe("said")
      }
      expect(read(next, false).shown.kind).toBe("said")
      expect(read(next, true).shown.kind).toBe("none")
      expect(stepNotice(next, { kind: "left" }).shown.kind).toBe("none")
    }
  })

  it("starts with the reason the view opened with", () => {
    expect(firstNotice("")).toBe(noNotice)
    expect(firstNotice("Closed").shown).toEqual({ kind: "said", message: "Closed" })
  })
})
