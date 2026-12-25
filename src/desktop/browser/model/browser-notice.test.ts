import { describe, expect, it } from "vitest"
import {
  firstNotice,
  noNotice,
  stepNotice,
  type BrowserNoticeEvent,
  type BrowserNoticeState,
} from "./browser-notice"

const events: BrowserNoticeEvent[] = [
  { kind: "said", message: "one" },
  { kind: "said", message: "two" },
  { kind: "passkeyAsked" },
  { kind: "passkeyRead" },
  { kind: "closed" },
  { kind: "moved" },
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
      expect(stepNotice(state, { kind: "said", message: "new" }).shown).toEqual({
        kind: "said",
        message: "new",
      })
      expect(stepNotice(state, { kind: "passkeyAsked" }).shown.kind).toBe("passkey")
    }
  })

  it("a closed notice stays closed however often the page is read", () => {
    for (const state of states) {
      const closed = stepNotice(state, { kind: "closed" })
      expect(closed.shown.kind).toBe("none")
      if (state.shown.kind === "passkey")
        expect(stepNotice(closed, { kind: "passkeyRead" })).toBe(closed)
    }
  })

  it("a read never replaces what was said after the passkey notice", () => {
    for (const state of states) {
      const told = stepNotice(stepNotice(state, { kind: "passkeyAsked" }), {
        kind: "said",
        message: "later",
      })
      expect(stepNotice(told, { kind: "passkeyRead" })).toBe(told)
    }
  })

  it("another page starts with nothing shown", () => {
    for (const state of states)
      expect(stepNotice(state, { kind: "moved" })).toEqual(noNotice)
  })

  it("starts with the reason the view opened with", () => {
    expect(firstNotice("")).toBe(noNotice)
    expect(firstNotice("Closed").shown).toEqual({ kind: "said", message: "Closed" })
  })
})
