import { describe, expect, it } from "vitest"
import { noRead, teamReadReducer, type TeamRead, type TeamReadEvent } from "./team-reads"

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
  it("drops an answer older than the one shown", () => {
    let state = noRead<string>()
    state = teamReadReducer(state, { type: "ask" })
    state = teamReadReducer(state, { type: "ask" })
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
          state = teamReadReducer(state, { type: "ask" })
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
})
