import { describe, expect, it } from "vitest"
import { checkReachable, reachableStates } from "./check-reachable"

interface CounterState {
  readonly count: number
  readonly locked: boolean
}

type CounterAction = "inc" | "dec" | "lock" | "unlock"

function stepCounter(state: CounterState, action: CounterAction): CounterState {
  if (action === "lock") return { ...state, locked: true }
  if (action === "unlock") return { ...state, locked: false }
  if (state.locked) return state
  if (action === "inc") return { ...state, count: Math.min(3, state.count + 1) }
  return { ...state, count: Math.max(0, state.count - 1) }
}

describe("reachableStates", () => {
  it("explores all reachable states with shortest paths", () => {
    const result = reachableStates<CounterState, CounterAction>({
      initial: { count: 0, locked: false },
      actions: ["inc", "dec", "lock", "unlock"],
      step: stepCounter,
    })

    expect(result.truncated).toBe(false)
    expect(result.visited).toBe(8)
    const target = result.states.find(
      (node) => node.state.count === 3 && node.state.locked,
    )
    expect(target?.depth).toBe(4)
    expect(target?.path).toEqual(["inc", "inc", "inc", "lock"])
  })

  it("supports state-dependent actions, undefined transitions, and maxStates", () => {
    const result = reachableStates<number, "next" | "skip">({
      initial: 0,
      actions: (state) => (state % 2 === 0 ? ["next", "skip"] : ["next"]),
      step: (state, action) => (action === "skip" ? undefined : state + 1),
      maxStates: 4,
    })

    expect(result.truncated).toBe(true)
    expect(result.visited).toBe(4)
    expect(result.states.map((node) => node.state)).toEqual([0, 1, 2, 3])
  })
})

describe("checkReachable", () => {
  it("passes when every reachable state satisfies all invariants", () => {
    const result = checkReachable<CounterState, CounterAction>({
      initial: { count: 0, locked: false },
      actions: ["inc", "dec", "lock", "unlock"],
      step: stepCounter,
      invariants: [
        { name: "count-in-bounds", check: (s) => s.count >= 0 && s.count <= 3 },
      ],
    })

    expect(result.ok).toBe(true)
    expect(result.visited).toBe(8)
    expect(result.truncated).toBe(false)
    expect(result.violation).toBeUndefined()
  })

  it("catches a broken invariant with a minimal path", () => {
    const brokenStep = (state: CounterState, action: CounterAction): CounterState => {
      if (action === "lock") return { ...state, locked: true }
      if (action === "unlock") return { ...state, locked: false }
      if (state.locked) return state
      if (action === "inc") return { ...state, count: state.count + 1 }
      return { ...state, count: Math.max(0, state.count - 1) }
    }

    const result = checkReachable<CounterState, CounterAction>({
      initial: { count: 0, locked: false },
      actions: ["inc", "dec", "lock", "unlock"],
      step: brokenStep,
      invariants: [
        {
          name: "count-never-exceeds-three",
          check: (s) => s.count <= 3,
        },
      ],
    })

    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe("count-never-exceeds-three")
    expect(result.violation?.depth).toBe(4)
    expect(result.violation?.path).toEqual(["inc", "inc", "inc", "inc"])
    expect(result.violation?.state).toEqual({ count: 4, locked: false })
  })

  it("reports an initial-state invariant violation at depth 0", () => {
    const result = checkReachable<number, "inc">({
      initial: -1,
      actions: ["inc"],
      step: (s) => s + 1,
      invariants: [{ name: "non-negative", check: (s) => s >= 0 }],
    })

    expect(result.ok).toBe(false)
    expect(result.visited).toBe(1)
    expect(result.violation).toEqual({
      invariant: "non-negative",
      state: -1,
      path: [],
      depth: 0,
    })
  })
})
