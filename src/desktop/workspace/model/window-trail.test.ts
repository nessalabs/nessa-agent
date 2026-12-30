import { describe, expect, it } from "vitest"
import { checkReachable, reachableStates } from "../../model/check-reachable"
import {
  emptyTrail,
  nextTrail,
  reach,
  trailLimit,
  type PlaceStanding,
  type TrailDirection,
  type TrailPlace,
  type WindowTrail,
} from "./window-trail"

const names = ["a", "b", "c", "d"] as const
type Name = (typeof names)[number]
interface Place extends TrailPlace {
  readonly key: Name
}
const place = (key: Name): Place => ({ key })

interface World {
  readonly trail: WindowTrail<Place>
  readonly front: Name
  readonly beside: Name | null
  readonly gone: readonly Name[]
}

type Landing = "asked" | "refused" | Name

type Move =
  | { readonly kind: "open"; readonly to: Name }
  | { readonly kind: "split"; readonly to: Name }
  | { readonly kind: "focus" }
  | { readonly kind: "remove"; readonly name: Name }
  | { readonly kind: "restore"; readonly name: Name }
  | {
      readonly kind: "go"
      readonly direction: TrailDirection
      readonly landing: Landing
    }

const limit = 4

const standingIn =
  (world: World) =>
  ({ key }: Place): PlaceStanding =>
    world.gone.includes(key)
      ? "gone"
      : world.front === key || world.beside === key
        ? "here"
        : "away"

function settle(world: World): World {
  const current = world.trail.steps[world.trail.at]
  const beside = current !== undefined && standingIn(world)(current) === "here"
  return {
    ...world,
    trail: nextTrail(
      world.trail,
      { type: "settled", place: place(world.front), beside },
      limit,
    ),
  }
}

function step(world: World, move: Move): World | undefined {
  const { gone, front, beside } = world
  switch (move.kind) {
    case "open":
      return gone.includes(move.to)
        ? undefined
        : settle({ ...world, front: move.to, beside: null })
    case "split":
      return gone.includes(move.to) || move.to === front
        ? undefined
        : settle({ ...world, front: move.to, beside: front })
    case "focus":
      return beside === null
        ? undefined
        : settle({ ...world, front: beside, beside: front })
    case "remove":
      return front === move.name ||
        beside === move.name ||
        gone.includes(move.name) ||
        gone.length > 1
        ? undefined
        : { ...world, gone: [...gone, move.name].sort() }
    case "restore":
      return { ...world, gone: gone.filter((name) => name !== move.name) }
    case "go": {
      const to = reach(world.trail, move.direction, standingIn(world))
      if (to === null) return undefined
      const trail = nextTrail(world.trail, { type: "went", to }, limit)
      const landed =
        move.landing === "asked"
          ? trail.steps[to].key
          : move.landing === "refused"
            ? front
            : move.landing
      if (gone.includes(landed)) return undefined
      return settle({
        ...world,
        trail,
        front: landed,
        beside: landed === front ? beside : null,
      })
    }
  }
}

const moves: readonly Move[] = [
  { kind: "focus" },
  ...names.flatMap((name): Move[] => [
    { kind: "open", to: name },
    { kind: "split", to: name },
    { kind: "remove", name },
    { kind: "restore", name },
  ]),
  ...(["back", "forward"] as const).flatMap((direction) =>
    (["asked", "refused", ...names] as const).map((landing): Move => ({
      kind: "go",
      direction,
      landing,
    })),
  ),
]

const started = settle({ trail: emptyTrail, front: "a", beside: null, gone: [] })
const spec = { initial: started, actions: moves, step, maxStates: 200_000 }
const goes = (world: World, direction: TrailDirection) =>
  step(world, { kind: "go", direction, landing: "asked" })
const keys = (trail: WindowTrail<Place>) => trail.steps.map((each) => each.key).join("")

describe("the window's trail", () => {
  it("[WINDOWTRAIL-001|test|every-state] keeps the place in front as its current step, in every state it can reach", () => {
    const result = checkReachable({
      ...spec,
      invariants: [
        {
          name: "the current step is what is in front",
          check: ({ trail, front }) => trail.steps[trail.at]?.key === front,
        },
        {
          name: "a move is settled",
          check: ({ trail }) => trail.from === null,
        },
        {
          name: "no step repeats the one before it",
          check: ({ trail: { steps } }) =>
            steps.every((each, index) => each.key !== steps[index - 1]?.key),
        },
        {
          name: "the trail is bounded",
          check: ({ trail }) => trail.steps.length > 0 && trail.steps.length <= limit,
        },
      ],
    })
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(5_000)
  })

  it("[WINDOWTRAIL-002|test|every-state] goes only to a place that exists and is not on screen, and changes no step on the way", () => {
    const wrong: string[] = []
    for (const { state } of reachableStates(spec).states)
      for (const direction of ["back", "forward"] as const) {
        const next = goes(state, direction)
        if (next === undefined) {
          const { steps, at } = state.trail
          const side = direction === "back" ? steps.slice(0, at) : steps.slice(at + 1)
          if (side.some((each) => standingIn(state)(each) === "away"))
            wrong.push(`${direction} is stuck in ${JSON.stringify(state)}`)
          continue
        }
        if (state.gone.includes(next.front) || next.front === state.front)
          wrong.push(`${direction} from ${JSON.stringify(state)}`)
        if (keys(next.trail) !== keys(state.trail))
          wrong.push(`${direction} rewrote ${JSON.stringify(state)}`)
      }
    expect(wrong).toEqual([])
  })

  it("[WINDOWTRAIL-002|test|returns] can always return to where it went back from", () => {
    const wrong: string[] = []
    for (const { state } of reachableStates(spec).states) {
      const back = goes(state, "back")
      if (back === undefined) continue
      let at: World | undefined = back
      const seen: Name[] = []
      while (at !== undefined && !seen.includes(state.front)) {
        at = goes(at, "forward")
        if (at) seen.push(at.front)
      }
      if (!seen.includes(state.front))
        wrong.push(`${JSON.stringify(state)} only saw ${seen.join("")}`)
    }
    expect(wrong).toEqual([])
  })

  it("[WINDOWTRAIL-001|test|new-step-cuts-forward] keeps what is behind and drops what was ahead when a new place opens", () => {
    const wrong: string[] = []
    for (const { state } of reachableStates(spec).states)
      for (const name of names) {
        if (state.gone.includes(name) || name === state.front) continue
        const opened = step({ ...state, beside: null }, { kind: "open", to: name })
        const expected = `${keys(state.trail).slice(0, state.trail.at + 1)}${name}`
        if (opened && keys(opened.trail) !== expected.slice(-limit))
          wrong.push(`${name} in ${JSON.stringify(state)}`)
      }
    expect(wrong).toEqual([])
  })

  it("[WINDOWTRAIL-003|test|refused-step] drops a step the window refused, so the button never sticks", () => {
    const wrong: string[] = []
    for (const { state } of reachableStates(spec).states)
      for (const direction of ["back", "forward"] as const) {
        const next = step(state, { kind: "go", direction, landing: "refused" })
        if (next && next.trail.steps.length >= state.trail.steps.length)
          wrong.push(`${direction} in ${JSON.stringify(state)}`)
      }
    expect(wrong).toEqual([])
  })

  it("[WINDOWTRAIL-003|test|two-moves-before-settling] counts two quick moves as one, from where the person was", () => {
    let trail: WindowTrail<Place> = emptyTrail
    for (const name of ["a", "b", "c"] as const)
      trail = nextTrail(trail, { type: "settled", place: place(name), beside: false })
    const twice = nextTrail(nextTrail(trail, { type: "went", to: 1 }), {
      type: "went",
      to: 0,
    })
    expect(twice).toMatchObject({ at: 0, from: 2 })
    expect(
      nextTrail(twice, { type: "settled", place: place("a"), beside: false }),
    ).toEqual({ ...trail, at: 0 })
  })

  it("[WINDOWTRAIL-001|test|nothing-in-front] writes nothing down while nothing is known to be in front", () => {
    expect(nextTrail(emptyTrail, { type: "settled", place: null, beside: false })).toBe(
      emptyTrail,
    )
    const trail: WindowTrail<Place> = {
      steps: [place("a"), place("b")],
      at: 1,
      from: null,
    }
    const went = nextTrail(trail, { type: "went", to: 0 })
    expect(nextTrail(went, { type: "settled", place: null, beside: false })).toEqual({
      ...trail,
      at: 0,
    })
  })

  it("[WINDOWTRAIL-001|test|bounded] holds the newest hundred steps", () => {
    let trail: WindowTrail<TrailPlace> = emptyTrail
    for (let index = 0; index < 250; index += 1)
      trail = nextTrail(trail, {
        type: "settled",
        place: { key: String(index) },
        beside: false,
      })
    expect(trail.steps).toHaveLength(trailLimit)
    expect(trail.steps[0].key).toBe("150")
    expect(trail.at).toBe(trailLimit - 1)
  })
})
