import { describe, expect, it } from "vitest"
import {
  startedBy,
  withoutStartingMotion,
  type RunningAnimation,
} from "./motion-preference"

/** A stand-in animation: where it ends (Infinity for an endless one), and whether it was finished. */
function animation(end: number) {
  const made = {
    finished: false,
    effect: { getComputedTiming: () => ({ endTime: end }) },
    finish() {
      made.finished = true
    },
  }
  return made
}

type Fake = ReturnType<typeof animation>

/**
 * Every arrangement of four animations: each one running before the change
 * or not, after it or not, and ending on its own or endless. A change to the
 * motion setting must finish exactly the ones it started that end on their
 * own, and touch nothing else.
 */
describe("a change to the motion setting starts no motion", () => {
  const places = ["gone", "before only", "after only", "both"] as const
  const ends = [180, Infinity] as const
  const arrangements = (function* () {
    const one = places.flatMap((place) => ends.map((end) => ({ place, end })))
    for (const a of one)
      for (const b of one) for (const c of one) for (const d of one) yield [a, b, c, d]
  })()

  it("finishes exactly the animations the change started, every arrangement", () => {
    let checked = 0
    for (const arrangement of arrangements) {
      const made = arrangement.map(({ end }) => animation(end))
      const before = made.filter(
        (_, i) =>
          arrangement[i].place === "before only" || arrangement[i].place === "both",
      )
      const after = made.filter(
        (_, i) =>
          arrangement[i].place === "after only" || arrangement[i].place === "both",
      )
      let changed = 0
      let reads = 0
      const page = {
        getAnimations: (): Fake[] => {
          reads += 1
          // The first read is before the change, the second after it.
          expect(changed).toBe(reads === 1 ? 0 : 1)
          return reads === 1 ? before : after
        },
      }
      withoutStartingMotion(page, () => {
        changed += 1
      })
      expect(changed).toBe(1)
      made.forEach((each, i) => {
        const { place, end } = arrangement[i]
        expect(each.finished, `${place}, ending at ${end}`).toBe(
          place === "after only" && Number.isFinite(end),
        )
      })
      checked += 1
    }
    expect(checked).toBe((places.length * ends.length) ** 4)
  })

  it("makes the change where the page cannot list its animations", () => {
    let changed = 0
    withoutStartingMotion({}, () => {
      changed += 1
    })
    expect(changed).toBe(1)
  })

  it("leaves an animation with no effect, which cannot end, running", () => {
    const loose: RunningAnimation = { effect: null, finish: () => expect.unreachable() }
    expect(startedBy(new Set<RunningAnimation>(), [loose])).toEqual([])
  })
})
