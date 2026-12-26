import { describe, expect, it } from "vitest"
import type { CloudKind } from "./cloud-box"
import {
  chatRoute,
  placeFailureWords,
  placeTransition,
  settledPlace,
  shownPlace,
  type Place,
  type PlaceEffect,
  type PlaceEvent,
  type PlaceSwitch,
} from "./project-place"

const none = [] as const
const two = [{ place: "This Mac", count: 2 }]

function run(events: readonly PlaceEvent[], from: PlaceSwitch = settledPlace) {
  const effects: PlaceEffect[] = []
  let state = from
  for (const event of events) {
    const next = placeTransition(state, event)
    state = next.state
    if (next.effect) effects.push(next.effect)
  }
  return { state, effects }
}

describe("project place", () => {
  it("[PROJPLACE-002|test|a-failure-names-its-cloud] names the cloud a switch stopped on", () => {
    for (const cause of ["signIn", "notConnected", "cloud", "box"] as const) {
      expect(placeFailureWords(cause, "Agent37")).toContain("Agent37")
      expect(placeFailureWords(cause, "Agent37")).not.toContain("Boat")
    }
    expect(placeFailureWords("cloud")).toBe("Nessa couldn’t connect to your cloud.")
  })

  it("goes to the cloud step by step when nothing works elsewhere", () => {
    const { state, effects } = run([
      { kind: "pick", target: "cloud", home: "here", working: none },
      { kind: "done", v: 1, step: "signIn" },
      { kind: "done", v: 1, step: "box" },
      { kind: "done", v: 1, step: "reach" },
      { kind: "done", v: 1, step: "twin" },
      { kind: "committed", v: 1, outcome: "ok", home: "cloud" },
    ])
    expect(effects.map((effect) => effect.step)).toEqual([
      "signIn",
      "box",
      "reach",
      "twin",
      "commit",
    ])
    expect(state).toEqual({ phase: "settled", v: 1 })
  })

  it("signs in to Boat first when it is signed out", () => {
    const { effects } = run([
      { kind: "pick", target: "cloud", home: "here", working: none },
    ])
    expect(effects).toEqual([{ step: "signIn", v: 1, target: "cloud" }])
  })

  it("asks first when sessions work elsewhere, and Cancel changes nothing", () => {
    const asked = run([{ kind: "pick", target: "cloud", home: "here", working: two }])
    expect(asked.state).toMatchObject({ phase: "confirming", working: two })
    expect(asked.effects).toEqual([])
    const cancelled = run([{ kind: "cancel" }], asked.state)
    expect(cancelled.state.phase).toBe("settled")
    expect(cancelled.effects).toEqual([])
  })

  it("starts once confirmed", () => {
    const { effects } = run([
      { kind: "pick", target: "cloud", home: "here", working: two },
      { kind: "confirm" },
    ])
    expect(effects).toEqual([{ step: "signIn", v: 1, target: "cloud" }])
  })

  it("goes back to the Mac with the commit alone", () => {
    const { effects } = run([
      { kind: "pick", target: "here", home: "cloud", working: none },
    ])
    expect(effects).toEqual([{ step: "commit", v: 1, target: "here" }])
  })

  it("drops a late answer from an older pick", () => {
    const { state, effects } = run([
      { kind: "pick", target: "cloud", home: "here", working: none },
      { kind: "pick", target: "here", home: "here", working: none },
      { kind: "done", v: 1, step: "box" },
    ])
    expect(state).toEqual({ phase: "settled", v: 2 })
    expect(effects).toHaveLength(1)
  })

  it("holds a pick made while a commit is out until that commit answers", () => {
    const { state, effects } = run([
      { kind: "pick", target: "here", home: "cloud", working: none },
      { kind: "pick", target: "cloud", home: "here", working: none },
    ])
    expect(effects).toHaveLength(1)
    expect(state).toMatchObject({ phase: "committing", queued: "cloud" })
    const after = run([{ kind: "committed", v: 1, outcome: "ok", home: "here" }], state)
    expect(after.effects).toEqual([{ step: "signIn", v: 2, target: "cloud" }])
  })

  it("keeps a pick of the home made while a commit is out, and goes back after it", () => {
    const { state } = run([
      { kind: "pick", target: "cloud", home: "here", working: none },
      { kind: "done", v: 1, step: "signIn" },
      { kind: "done", v: 1, step: "box" },
      { kind: "done", v: 1, step: "reach" },
      { kind: "done", v: 1, step: "twin" },
      // Still here as the window read it, but the commit can change that.
      { kind: "pick", target: "here", home: "here", working: none },
    ])
    expect(state).toMatchObject({ phase: "committing", target: "cloud", queued: "here" })
    const landed = run([{ kind: "committed", v: 1, outcome: "ok", home: "cloud" }], state)
    expect(landed.effects).toEqual([{ step: "commit", v: 2, target: "here" }])
    const refused = run(
      [{ kind: "committed", v: 1, outcome: "changed", home: "here" }],
      state,
    )
    expect(refused.state).toEqual({ phase: "settled", v: 2 })
    expect(refused.effects).toEqual([])
  })

  it("starts a queued pick when the commit's answer is not known", () => {
    const { state } = run([
      { kind: "pick", target: "here", home: "cloud", working: none },
      { kind: "pick", target: "cloud", home: "here", working: none },
    ])
    const lost = run(
      [{ kind: "committed", v: 1, outcome: "lost", home: undefined }],
      state,
    )
    expect(lost.effects).toEqual([{ step: "signIn", v: 2, target: "cloud" }])
  })

  it("fails on a refused commit and tries again from the start", () => {
    const failed = run([
      { kind: "pick", target: "here", home: "cloud", working: none },
      { kind: "committed", v: 1, outcome: "changed", home: "cloud" },
    ])
    expect(failed.state).toEqual({
      phase: "failed",
      v: 1,
      target: "here",
      cause: "changed",
    })
    const again = run([{ kind: "retry" }], failed.state)
    expect(again.effects).toEqual([{ step: "commit", v: 2, target: "here" }])
  })

  it("ticks where it is going while it goes, else the home", () => {
    expect(shownPlace(settledPlace, "here")).toBe("here")
    expect(
      shownPlace({ phase: "moving", v: 1, target: "cloud", step: "box" }, "here"),
    ).toBe("cloud")
    expect(
      shownPlace({ phase: "failed", v: 1, target: "cloud", cause: "box" }, "here"),
    ).toBe("here")
  })
})

describe("[PROJPLACE-002|test|one-cloud-per-switch-in-any-order] project place, in random orders", () => {
  /** mulberry32: a small seeded generator whose low bits are usable. */
  function random(seed: number) {
    let value = seed >>> 0
    return (n: number) => {
      value = (value + 0x6d2b79f5) >>> 0
      let t = value
      t = Math.imul(t ^ (t >>> 15), t | 1)
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      return ((t ^ (t >>> 14)) >>> 0) % n
    }
  }

  for (let seed = 1; seed <= 300; seed++) {
    it(`seed ${seed}`, () => {
      const pickAt = random(seed)
      const cloudNow = (): CloudKind => (pickAt(2) === 0 ? "boat" : "agent37")
      let state: PlaceSwitch = settledPlace
      let home: Place = "here"
      let lastCommitted: Place | undefined
      const out: PlaceEffect[] = []
      const pinned = new Map<number, CloudKind>()
      const keepsItsCloud = (effect: PlaceEffect) => {
        const cloud = effect.step === "signIn" ? undefined : pinned.get(effect.v)
        expect(effect.cloud).toBe(cloud)
      }
      for (let turn = 0; turn < 40; turn++) {
        const choice = pickAt(7)
        let event: PlaceEvent
        if (choice === 0 || out.length === 0) {
          const target: Place = pickAt(2) === 0 ? "here" : "cloud"
          event = {
            kind: "pick",
            target,
            home,
            working: pickAt(3) === 0 ? [{ place: "This Mac", count: 1 }] : [],
          }
        } else if (choice === 1) event = { kind: "confirm" }
        else if (choice === 2) event = { kind: "retry" }
        else {
          const at = pickAt(out.length)
          const job = out.splice(at, 1)[0] as PlaceEffect
          if (job.step === "commit") {
            const outcome = (["ok", "ok", "changed", "lost"] as const)[pickAt(4)]
            if (outcome === "ok" || (outcome === "lost" && pickAt(2) === 0)) {
              home = job.target
              lastCommitted = job.target
            }
            event = { kind: "committed", v: job.v, outcome, home }
          } else
            event =
              pickAt(4) === 0
                ? { kind: "failed", v: job.v, step: job.step, cause: "box" }
                : { kind: "done", v: job.v, step: job.step, cloud: cloudNow() }
        }
        if (
          event.kind === "done" &&
          event.step === "signIn" &&
          event.cloud &&
          state.phase === "moving" &&
          state.v === event.v
        )
          pinned.set(event.v, event.cloud)
        const before = state
        const next = placeTransition(state, event)
        state = next.state
        if (next.effect) {
          keepsItsCloud(next.effect)
          out.push(next.effect)
        }

        if (
          (event.kind === "done" || event.kind === "failed") &&
          (before.phase !== "moving" || before.v !== event.v)
        )
          expect(state).toBe(before)
        expect(out.filter((job) => job.step === "commit").length).toBeLessThanOrEqual(1)
        if (state.phase === "settled" && event.kind === "committed" && lastCommitted)
          expect(home).toBe(lastCommitted)
      }
      // LastPickWins: one last pick, then every answer comes back fine. The
      // home ends where that pick said, wherever the switch was.
      const last: Place = pickAt(2) === 0 ? "here" : "cloud"
      const step = (event: PlaceEvent) => {
        const next = placeTransition(state, event)
        state = next.state
        if (next.effect) out.push(next.effect)
      }
      step({ kind: "pick", target: last, home, working: [] })
      for (let guard = 0; out.length > 0 && guard < 50; guard++) {
        const job = out.shift() as PlaceEffect
        if (job.step === "commit") {
          home = job.target
          step({ kind: "committed", v: job.v, outcome: "ok", home })
        } else step({ kind: "done", v: job.v, step: job.step })
      }
      expect(state.phase).toBe("settled")
      expect(home).toBe(last)
    })
  }
})

describe("CHATMOVE-013: one chat's way to the cloud", () => {
  const moving = (step: "signIn" | "box" | "reach"): PlaceSwitch => ({
    phase: "moving",
    target: "cloud",
    step,
    v: 1,
  })

  it.each([
    ["signIn", "box"],
    ["box", "reach"],
    ["reach", "commit"],
  ] as const)("after %s comes %s: the project makes no copy", (step, next) => {
    const { effect } = placeTransition(
      moving(step),
      { kind: "done", v: 1, step },
      chatRoute,
    )
    expect(effect?.step).toBe(next)
  })

  it("keeps the server's own words for a refused move", () => {
    const { state } = placeTransition(
      { phase: "committing", target: "cloud", v: 1 },
      {
        kind: "committed",
        v: 1,
        outcome: "refused",
        home: "here",
        said: "It is working.",
      },
      chatRoute,
    )
    expect(state).toMatchObject({ phase: "failed", said: "It is working." })
  })
})
