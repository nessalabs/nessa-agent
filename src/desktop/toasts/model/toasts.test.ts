import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  deadlineOf,
  initialToasts,
  KEPT,
  nextDeadline,
  SHOWN_MS,
  toastsReducer,
  type Failure,
  type HoldReason,
  type ToastsEvent,
  type ToastsState,
} from "./toasts"

const devbox: Failure = {
  key: "ssh-host:devbox",
  title: "Couldn’t add devbox",
  details: "a",
}
const code: Failure = { key: "pairing:code", title: "Couldn’t open the code" }

const run = (events: readonly ToastsEvent[], from: ToastsState = initialToasts) =>
  events.reduce(toastsReducer, from)

describe("failure toasts", () => {
  it("shows the newest last and closes one by its id", () => {
    const state = run([
      { type: "raised", failure: devbox, at: 0 },
      { type: "raised", failure: code, at: 10 },
    ])
    expect(state.toasts.map((toast) => toast.key)).toEqual([devbox.key, code.key])
    expect(run([{ type: "closed", id: state.toasts[0].id }], state).toasts).toHaveLength(
      1,
    )
  })

  it("[TOAST-002|test|resolved-closes] closes the card of a failure that later succeeded, and nothing else", () => {
    const state = run([
      { type: "raised", failure: devbox, at: 0 },
      { type: "raised", failure: code, at: 10 },
    ])
    const after = run([{ type: "resolved", key: devbox.key }], state)
    expect(after.toasts.map((toast) => toast.key)).toEqual([code.key])
    expect(run([{ type: "resolved", key: "nothing" }], after)).toBe(after)
  })

  it("[TOAST-002|test|repeat-folds] folds the same failure into one toast, counts it and moves it to the front", () => {
    const state = run([
      { type: "raised", failure: devbox, at: 0 },
      { type: "raised", failure: code, at: 10 },
      { type: "raised", failure: { ...devbox, details: "b" }, at: 20 },
    ])
    expect(state.toasts.map((toast) => [toast.key, toast.repeats])).toEqual([
      [code.key, 0],
      [devbox.key, 1],
    ])
    expect(state.toasts[1]).toMatchObject({ details: "b", version: 2, since: 20 })
  })

  it("[TOAST-002|test|never-early] closes a toast when its time is up, never early and never for an older version", () => {
    const raised = run([{ type: "raised", failure: devbox, at: 0 }])
    const id = raised.toasts[0].id
    expect(
      run([{ type: "expired", id, version: 1, at: SHOWN_MS - 1 }], raised).toasts,
    ).toHaveLength(1)
    const bumped = run([{ type: "raised", failure: devbox, at: 5_000 }], raised)
    expect(
      run([{ type: "expired", id, version: 1, at: SHOWN_MS }], bumped).toasts,
    ).toHaveLength(1)
    expect(
      run([{ type: "expired", id, version: 2, at: 5_000 + SHOWN_MS }], bumped).toasts,
    ).toHaveLength(0)
  })

  it("[TOAST-002|test|held-stands-still] stops every countdown while held and resumes with the time left", () => {
    const state = run([
      { type: "raised", failure: devbox, at: 0 },
      { type: "held", reason: "pointer", at: 3_000 },
      { type: "held", reason: "hidden", at: 4_000 },
      { type: "released", reason: "pointer", at: 50_000 },
    ])
    expect(state.toasts[0]).toMatchObject({ leftMs: SHOWN_MS - 3_000, since: null })
    expect(nextDeadline(state)).toBeUndefined()
    const resumed = run([{ type: "released", reason: "hidden", at: 60_000 }], state)
    expect(deadlineOf(resumed.toasts[0])).toBe(60_000 + SHOWN_MS - 3_000)
  })

  it("keeps a held toast raised while held paused until released", () => {
    const state = run([
      { type: "held", reason: "pointer", at: 0 },
      { type: "raised", failure: devbox, at: 1 },
    ])
    expect(state.toasts[0]).toMatchObject({ since: null, leftMs: SHOWN_MS })
  })

  it("keeps only the newest few", () => {
    const events: ToastsEvent[] = Array.from({ length: KEPT + 2 }, (_, index) => ({
      type: "raised",
      failure: { key: `k${index}`, title: `t${index}` },
      at: index,
    }))
    expect(run(events).toasts.map((toast) => toast.key)).toEqual(
      Array.from({ length: KEPT }, (_, index) => `k${index + 2}`),
    )
  })

  it("[TOAST-002|test|not-pushed-out] keeps a card that has to be seen however many failures follow", () => {
    const raised = (key: string, seen?: () => void): ToastsEvent => ({
      type: "raised",
      failure: { key, title: key, ...(seen ? { seen } : {}) },
      at: 0,
    })
    const lost = Array.from({ length: KEPT + 1 }, (_, index) =>
      raised(`lost${index}`, () => {}),
    )
    const passing = Array.from({ length: KEPT + 1 }, (_, index) => raised(`k${index}`))
    expect(run([...lost, ...passing]).toasts.map((toast) => toast.key)).toEqual([
      ...lost.map((_, index) => `lost${index}`),
      ...passing.slice(1).map((_, index) => `k${index + 1}`),
    ])
  })
})

function mulberry32(seed: number) {
  let a = seed
  return () => {
    a |= 0
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

it("[TOAST-002|test|not-pushed-out] still tells whoever waits when the same failure comes again", () => {
  const seen = () => {}
  const state = run([
    { type: "raised", failure: { ...devbox, seen }, at: 0 },
    { type: "raised", failure: devbox, at: 1 },
  ])
  expect(state.toasts[0].seen).toBe(seen)
})

describe("failure toasts under any order of events", () => {
  it("[TOAST-002|test|any-order] hold the model's rules", () => {
    const keys = ["a", "b", "c"]
    const reasons: HoldReason[] = ["pointer", "focus", "hidden"]
    for (let seed = 1; seed <= 300; seed += 1) {
      const random = mulberry32(seed)
      const pick = <T>(items: readonly T[]) => items[Math.floor(random() * items.length)]
      let state = initialToasts
      let at = 0
      const issued: { id: string; version: number }[] = []
      for (let step = 0; step < 60; step += 1) {
        at += Math.floor(random() * 3_000)
        const roll = random()
        let event: ToastsEvent
        if (roll < 0.35) {
          const key = pick(keys)
          event = { type: "raised", failure: { key, title: key }, at }
        } else if (roll < 0.4 && state.toasts.length > 0) {
          event = { type: "closed", id: pick(state.toasts).id }
        } else if (roll < 0.45) {
          event = { type: "resolved", key: pick(keys) }
        } else if (roll < 0.6) {
          event = { type: "held", reason: pick(reasons), at }
        } else if (roll < 0.75) {
          event = { type: "released", reason: pick(reasons), at }
        } else if (issued.length > 0) {
          event = { type: "expired", ...pick(issued), at }
        } else continue
        const before = state
        state = toastsReducer(state, event)
        for (const toast of state.toasts)
          issued.push({ id: toast.id, version: toast.version })

        const seen = new Set(state.toasts.map((toast) => toast.key))
        if (seen.size !== state.toasts.length)
          throw new Error(`seed ${seed}: one key, two toasts`)
        if (state.toasts.length > KEPT) throw new Error(`seed ${seed}: more than kept`)
        const holding = state.holds.length > 0
        for (const toast of state.toasts) {
          if (holding !== (toast.since === null))
            throw new Error(
              `seed ${seed}: a countdown runs while held, or stops while free`,
            )
          if (toast.leftMs < 0 || toast.leftMs > SHOWN_MS)
            throw new Error(`seed ${seed}: time left out of range`)
        }
        if (event.type === "expired") {
          const target = before.toasts.find((toast) => toast.id === event.id)
          const gone = target && !state.toasts.some((toast) => toast.id === event.id)
          if (gone) {
            const deadline = deadlineOf(target)
            if (target.version !== event.version)
              throw new Error(
                `seed ${seed}: an older version's timer closed a newer toast`,
              )
            if (deadline === null || event.at < deadline)
              throw new Error(`seed ${seed}: closed before its time or while held`)
          }
        }
        if (event.type === "raised") {
          const front = state.toasts.at(-1)
          if (front?.key !== event.failure.key)
            throw new Error(`seed ${seed}: the raised failure is not in front`)
        }
      }
    }
    expect(true).toBe(true)
  })
})

interface TimedToasts {
  readonly toasts: ToastsState
  readonly now: number
}

type TimedToastAction = { readonly type: "tick" } | ToastsEvent

describe("failure toasts reachable state space", () => {
  it("verifies hold, timer, repeat folding, and stale-expiry safety across all reachable states", () => {
    const keys = ["a", "b"] as const
    const reasons: readonly HoldReason[] = ["pointer", "hidden"]
    const stepMs = SHOWN_MS / 2
    const maxNow = SHOWN_MS + stepMs
    const maxNextId = 3
    const maxRepeats = 1

    const result = checkReachable<TimedToasts, TimedToastAction>({
      initial: { toasts: initialToasts, now: 0 },
      maxStates: 8_000,
      actions: ({ toasts, now }) => {
        const next: TimedToastAction[] = []
        if (now < maxNow) next.push({ type: "tick" })
        for (const key of keys) {
          const existing = toasts.toasts.find((toast) => toast.key === key)
          if (existing ? existing.repeats < maxRepeats : toasts.nextId <= maxNextId) {
            next.push({ type: "raised", failure: { key, title: key }, at: now })
          }
          next.push({ type: "resolved", key })
        }
        for (const toast of toasts.toasts) {
          next.push({ type: "closed", id: toast.id })
          next.push({ type: "expired", id: toast.id, version: toast.version, at: now })
          if (toast.version > 1) {
            next.push({
              type: "expired",
              id: toast.id,
              version: toast.version - 1,
              at: now,
            })
          }
        }
        for (const reason of reasons) {
          next.push({ type: "held", reason, at: now })
          next.push({ type: "released", reason, at: now })
        }
        return next
      },
      step: ({ toasts, now }, action) => {
        if (action.type === "tick") return { toasts, now: now + stepMs }
        return { toasts: toastsReducer(toasts, action), now }
      },
      invariants: [
        {
          name: "bounded-kept",
          check: ({ toasts }) => toasts.toasts.length <= KEPT,
        },
        {
          name: "unique-keys-and-ids",
          check: ({ toasts }) =>
            new Set(toasts.toasts.map((toast) => toast.key)).size ===
              toasts.toasts.length &&
            new Set(toasts.toasts.map((toast) => toast.id)).size === toasts.toasts.length,
        },
        {
          name: "unique-holds",
          check: ({ toasts }) => new Set(toasts.holds).size === toasts.holds.length,
        },
        {
          name: "hold-timer-sync",
          check: ({ toasts }) =>
            toasts.toasts.every(
              (toast) => (toast.since === null) === toasts.holds.length > 0,
            ),
        },
        {
          name: "left-ms-in-bounds",
          check: ({ toasts }) =>
            toasts.toasts.every((toast) => toast.leftMs >= 0 && toast.leftMs <= SHOWN_MS),
        },
        {
          name: "version-matches-repeats",
          check: ({ toasts }) =>
            toasts.toasts.every((toast) => toast.version === toast.repeats + 1),
        },
        {
          name: "next-deadline-consistent",
          check: ({ toasts }) => {
            const soonest = nextDeadline(toasts)
            if (toasts.holds.length > 0 || toasts.toasts.length === 0) {
              return soonest === undefined
            }
            if (soonest === undefined) return false
            const soonestDeadline = deadlineOf(soonest)
            return (
              soonestDeadline !== null &&
              toasts.toasts.includes(soonest) &&
              toasts.toasts.every((toast) => {
                const deadline = deadlineOf(toast)
                return deadline !== null && soonestDeadline <= deadline
              })
            )
          },
        },
        {
          name: "repeat-folding-and-front-order",
          check: ({ toasts, now }) =>
            keys.every((key) => {
              const before = toasts.toasts.find((toast) => toast.key === key)
              const after = toastsReducer(toasts, {
                type: "raised",
                failure: { key, title: key },
                at: now,
              })
              const front = after.toasts.at(-1)
              if (!front || front.key !== key || after.toasts.length > KEPT) return false
              if (!before) return front.repeats === 0 && front.version === 1
              return (
                front.id === before.id &&
                front.repeats === before.repeats + 1 &&
                front.version === before.version + 1 &&
                front.leftMs === SHOWN_MS &&
                after.nextId === toasts.nextId
              )
            }),
        },
        {
          name: "expiry-safety",
          check: ({ toasts, now }) =>
            toasts.toasts.every((toast) => {
              const stale = toastsReducer(toasts, {
                type: "expired",
                id: toast.id,
                version: toast.version - 1,
                at: now + SHOWN_MS * 10,
              })
              if (stale !== toasts) return false
              const deadline = deadlineOf(toast)
              if (deadline === null) {
                return (
                  toastsReducer(toasts, {
                    type: "expired",
                    id: toast.id,
                    version: toast.version,
                    at: now + SHOWN_MS * 10,
                  }) === toasts
                )
              }
              const early = toastsReducer(toasts, {
                type: "expired",
                id: toast.id,
                version: toast.version,
                at: deadline - 1,
              })
              if (early !== toasts) return false
              const onTime = toastsReducer(toasts, {
                type: "expired",
                id: toast.id,
                version: toast.version,
                at: deadline,
              })
              return (
                onTime.toasts.length === toasts.toasts.length - 1 &&
                !onTime.toasts.some((each) => each.id === toast.id)
              )
            }),
        },
      ],
    })

    expect(result.ok).toBe(true)
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(200)
  })

  it("enforces bounded card count under eviction across six distinct keys", () => {
    const keys = ["k1", "k2", "k3", "k4", "k5", "k6"] as const
    let sawFullEviction = false

    const result = checkReachable<ToastsState, ToastsEvent>({
      initial: initialToasts,
      maxStates: 4_000,
      key: (state) =>
        JSON.stringify([
          state.nextId,
          state.toasts.map((toast) => [toast.key, toast.repeats]),
        ]),
      actions: (state) => {
        const next: ToastsEvent[] = []
        const freshKey = keys[state.nextId - 1]
        if (freshKey !== undefined) {
          next.push({
            type: "raised",
            failure: { key: freshKey, title: freshKey },
            at: 0,
          })
        }
        const oldest = state.toasts[0]
        if (oldest !== undefined) {
          if (oldest.repeats < 1) {
            next.push({
              type: "raised",
              failure: { key: oldest.key, title: oldest.key },
              at: 0,
            })
          }
          next.push({ type: "resolved", key: oldest.key })
        }
        return next
      },
      step: (state, event) => {
        const next = toastsReducer(state, event)
        if (state.toasts.length === KEPT && event.type === "raised") {
          const isNew = !state.toasts.some((toast) => toast.key === event.failure.key)
          if (isNew) {
            sawFullEviction = true
            const evicted = state.toasts[0]
            if (evicted && next.toasts.some((toast) => toast.key === evicted.key)) {
              throw new Error(`oldest toast ${evicted.key} was not evicted`)
            }
          }
        }
        return next
      },
      invariants: [
        {
          name: "bounded-kept-under-overflow",
          check: (state) => state.toasts.length <= KEPT,
        },
        {
          name: "unique-keys-under-overflow",
          check: (state) =>
            new Set(state.toasts.map((toast) => toast.key)).size === state.toasts.length,
        },
      ],
    })

    expect(result.ok).toBe(true)
    expect(result.truncated).toBe(false)
    expect(sawFullEviction).toBe(true)
    expect(result.visited).toBeGreaterThan(50)
  })
})
