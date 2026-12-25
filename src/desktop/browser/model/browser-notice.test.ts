import { describe, expect, it } from "vitest"
import {
  firstNotice,
  noNotice,
  stepNotice,
  type BrowserNoticeEvent,
  type BrowserNoticeState,
} from "./browser-notice"

const A = "https://a.test/"
const B = "https://b.test/"

const events: BrowserNoticeEvent[] = [
  { kind: "said", message: "typed" },
  { kind: "closed" },
  { kind: "moved", page: null },
  { kind: "viewMade" },
  { kind: "viewHanded" },
  ...[A, B].flatMap((page): BrowserNoticeEvent[] => [
    { kind: "said", message: "refused", page },
    { kind: "moved", page },
    ...[0, 1, 2].flatMap((asks): BrowserNoticeEvent[] => [
      { kind: "passkeyAsked", asks, page },
      { kind: "passkeyRead", asks, page },
    ]),
  ]),
]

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
      expect(stepNotice(state, { kind: "said", message: "new", page: B }).shown).toEqual({
        kind: "said",
        message: "new",
      })
      expect(
        stepNotice(state, { kind: "passkeyAsked", asks: 9, page: A }).shown.kind,
      ).toBe("passkey")
    }
  })

  it("one ask for a passkey is told once, whatever reads and pages follow", () => {
    for (const state of states) {
      const told = stepNotice(state, { kind: "passkeyAsked", asks: 9, page: A })
      const closed = stepNotice(told, { kind: "closed" })
      expect(closed.shown.kind).toBe("none")
      expect(stepNotice(closed, { kind: "passkeyRead", asks: 9, page: A })).toBe(closed)
      const later = stepNotice(told, { kind: "moved", page: B })
      expect(later.shown.kind).toBe("none")
      expect(stepNotice(later, { kind: "passkeyRead", asks: 9, page: B })).toBe(later)
    }
  })

  it("a read shows an ask whose event was missed, except one from before a handover", () => {
    const made = stepNotice(noNotice, { kind: "viewMade" })
    expect(stepNotice(made, { kind: "passkeyRead", asks: 1, page: A }).shown.kind).toBe(
      "passkey",
    )
    for (const state of states) {
      const handed = stepNotice(state, { kind: "viewHanded" })
      const read = stepNotice(handed, { kind: "passkeyRead", asks: 3, page: A })
      expect(read.shown.kind).toBe("none")
      expect(stepNotice(read, { kind: "passkeyRead", asks: 4, page: A }).shown.kind).toBe(
        "passkey",
      )
    }
  })

  it("moving clears another page's notice and keeps the new page's own", () => {
    for (const state of states) {
      const early = stepNotice(state, { kind: "said", message: "early", page: B })
      expect(stepNotice(early, { kind: "moved", page: B })).toBe(early)
      expect(stepNotice(early, { kind: "moved", page: A }).shown.kind).toBe("none")
      expect(stepNotice(early, { kind: "moved", page: null }).shown.kind).toBe("none")
    }
  })

  it("starts with the reason the view opened with", () => {
    expect(firstNotice("")).toBe(noNotice)
    expect(firstNotice("Closed").shown).toEqual({ kind: "said", message: "Closed" })
  })
})
