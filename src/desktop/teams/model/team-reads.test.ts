import { describe, expect, it } from "vitest"
import {
  noRead,
  shownRead,
  teamReadReducer,
  type TeamRead,
  type TeamReadEvent,
} from "./team-reads"

function random(seed: number) {
  let state = seed >>> 0 || 1
  return () => {
    state ^= state << 13
    state ^= state >>> 17
    state ^= state << 5
    return (state >>> 0) / 0x100000000
  }
}

describe("a team read", () => {
  it("keeps what it read when reading it again fails, and says the reread failed until one answers", () => {
    const retry = () => {}
    let state = noRead<string>()
    state = teamReadReducer(state, { type: "ask", key: "a" })
    state = teamReadReducer(state, { type: "answer", seq: 1, value: "first" })
    expect(shownRead(state, retry)).toEqual({ kind: "read", value: "first" })
    state = teamReadReducer(state, { type: "ask", key: "a" })
    state = teamReadReducer(state, { type: "fail", seq: 2, error: "down" })
    expect(shownRead(state, retry)).toEqual({
      kind: "read",
      value: "first",
      stale: { error: "down", retry },
    })
    state = teamReadReducer(state, { type: "ask", key: "a" })
    state = teamReadReducer(state, { type: "answer", seq: 3, value: "second" })
    expect(shownRead(state, retry)).toEqual({ kind: "read", value: "second" })
  })

  it("drops an answer older than the one shown", () => {
    let state = noRead<string>()
    state = teamReadReducer(state, { type: "ask", key: "a" })
    state = teamReadReducer(state, { type: "ask", key: "a" })
    state = teamReadReducer(state, { type: "answer", seq: 2, value: "new" })
    state = teamReadReducer(state, { type: "answer", seq: 1, value: "old" })
    expect(state.value).toBe("new")
    state = teamReadReducer(state, { type: "fail", seq: 1, error: "old" })
    expect(state.failed).toBeUndefined()
  })

  it("always shows the newest answer that came, whatever order they come in", () => {
    for (let seed = 1; seed <= 300; seed++) {
      const next = random(seed)
      let state: TeamRead<number> = noRead()
      const pending: TeamReadEvent<number>[] = []
      let newestCame = 0
      for (let step = 0; step < 40; step++) {
        if (pending.length === 0 || next() < 0.4) {
          state = teamReadReducer(state, { type: "ask", key: "a" })
          const seq = state.asked
          pending.push(
            next() < 0.2
              ? { type: "fail", seq, error: seq }
              : { type: "answer", seq, value: seq * 10 },
          )
        } else {
          const at = Math.floor(next() * pending.length)
          const [event] = pending.splice(at, 1)
          state = teamReadReducer(state, event)
          if ("seq" in event) newestCame = Math.max(newestCame, event.seq)
          expect(state.shown, `seed ${seed}`).toBe(newestCame)
        }
      }
    }
  })

  it("never shows what was read for another key", () => {
    let state = noRead<string>()
    state = teamReadReducer(state, { type: "ask", key: "parent" })
    state = teamReadReducer(state, { type: "answer", seq: 1, value: "parent people" })
    state = teamReadReducer(state, { type: "ask", key: "parent" })
    state = teamReadReducer(state, { type: "ask", key: "child" })
    expect(state.value).toBeUndefined()
    state = teamReadReducer(state, {
      type: "answer",
      seq: 2,
      value: "late parent people",
    })
    expect(state.value).toBeUndefined()
    state = teamReadReducer(state, { type: "fail", seq: 3, error: "child failed" })
    expect(state.value).toBeUndefined()
    expect(state.failed).toBe("child failed")
  })

  it("shows only answers asked for the key it is on, whatever the order", () => {
    for (let seed = 1; seed <= 300; seed++) {
      const next = random(seed)
      let state: TeamRead<string> = noRead()
      const pending: { event: TeamReadEvent<string>; key: string }[] = []
      for (let step = 0; step < 40; step++) {
        const roll = next()
        if (pending.length === 0 || roll < 0.4) {
          const key = next() < 0.5 ? "a" : "b"
          state = teamReadReducer(state, { type: "ask", key })
          pending.push({ event: { type: "answer", seq: state.asked, value: key }, key })
        } else {
          const at = Math.floor(next() * pending.length)
          const [{ event }] = pending.splice(at, 1)
          state = teamReadReducer(state, event)
        }
        if (state.value !== undefined) expect(state.value, `seed ${seed}`).toBe(state.key)
      }
    }
  })
})
