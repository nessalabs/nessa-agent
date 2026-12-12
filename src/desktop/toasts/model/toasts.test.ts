import { describe, expect, it } from "vitest"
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
