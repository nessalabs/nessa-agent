import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  issueEnds,
  shareStep,
  unsharedSession,
  type ShareEvent,
  type ShareState,
} from "./app-session-share"

type View = "none" | "waiting" | "open"

interface World {
  readonly share: ShareState
  readonly views: Readonly<Record<string, View>>
  readonly secondOpen: boolean
  readonly staleActed: boolean
  readonly lastClosed: number
}

type Step = typeof shareStep

const holders = ["a", "b"] as const

const start: World = {
  share: unsharedSession,
  views: { a: "none", b: "none" },
  secondOpen: false,
  staleActed: false,
  lastClosed: 0,
}

function events(world: World): readonly ShareEvent[] {
  const { share } = world
  const epochs = [share.epoch, share.epoch - 1].filter((epoch) => epoch >= 0)
  return [
    ...holders.flatMap((holder) => [
      ...(share.phase !== "none" || share.epoch < 3
        ? [{ type: "want" as const, holder }]
        : []),
      { type: "release" as const, holder },
    ]),
    ...epochs.flatMap((epoch) => [
      { type: "opened" as const, epoch },
      { type: "refused" as const, epoch, ended: false },
      { type: "refused" as const, epoch, ended: true },
      { type: "dropped" as const, epoch },
      { type: "closed" as const, epoch, revoked: false },
    ]),
  ]
}

function advance(step: Step) {
  return (world: World, event: ShareEvent): World => {
    const before = world.share
    const [share, effects] = step(before, event)
    const views: Record<string, View> = { ...world.views }
    if (event.type === "want" && views[event.holder] === "none") {
      views[event.holder] = "waiting"
    }
    if (event.type === "release") views[event.holder] = "none"
    for (const effect of effects) {
      if (effect.kind !== "tell") continue
      const { type } = effect.news
      views[effect.holder] =
        type === "sessionOpened" ? "open" : type === "sessionDropped" ? "waiting" : "none"
    }
    const stale =
      event.type !== "want" && event.type !== "release" && event.epoch !== before.epoch
    return {
      share,
      views,
      secondOpen:
        world.secondOpen ||
        effects.some((effect) => effect.kind === "open" && before.phase !== "none"),
      staleActed: world.staleActed || (stale && (effects.length > 0 || share !== before)),
      lastClosed:
        event.type === "closed"
          ? Math.max(world.lastClosed, event.epoch)
          : world.lastClosed,
    }
  }
}

function told(world: World, holder: string): View {
  const { share } = world
  if (!share.holders.includes(holder)) return "none"
  return share.phase === "open" ? "open" : share.phase === "none" ? "none" : "waiting"
}

const invariants = [
  { name: "OneIssueAtATime", check: (world: World) => !world.secondOpen },
  {
    name: "OpenOnlyWhileHeld",
    check: (world: World) =>
      world.share.phase === "none" ||
      world.share.phase === "opening" ||
      world.share.holders.length > 0,
  },
  {
    name: "EveryHolderKnowsItsSession",
    check: (world: World) =>
      holders.every((holder) => world.views[holder] === told(world, holder)),
  },
  { name: "StaleNewsChangesNothing", check: (world: World) => !world.staleActed },
  {
    name: "NeverOpenOnAClosedClient",
    check: (world: World) =>
      world.share.phase !== "open" || world.lastClosed !== world.share.epoch,
  },
]

function check(step: Step) {
  return checkReachable<World, ShareEvent>({
    initial: start,
    actions: events,
    step: advance(step),
    key: (world) => JSON.stringify(world),
    invariants,
    maxStates: 200_000,
  })
}

describe("one app session per app in a window (PLUGIN-003, PLUGIN-015)", () => {
  it("holds every invariant in every reachable state", () => {
    const result = check(shareStep)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.ok).toBe(true)
    expect(result.visited).toBeGreaterThan(20)
  })

  const controls: readonly [string, string, Step][] = [
    [
      "a second frame issues its own credential",
      "OneIssueAtATime",
      (state, event) =>
        event.type === "want" &&
        state.phase === "opening" &&
        !state.holders.includes(event.holder)
          ? [
              {
                ...state,
                epoch: state.epoch + 1,
                holders: [...state.holders, event.holder],
              },
              [{ kind: "open", epoch: state.epoch + 1 }],
            ]
          : shareStep(state, event),
    ],
    [
      "the last frame leaves the session open",
      "OpenOnlyWhileHeld",
      (state, event) =>
        event.type === "release"
          ? [{ ...state, holders: state.holders.filter((h) => h !== event.holder) }, []]
          : shareStep(state, event),
    ],
    [
      "the last frame leaves a session that is reconnecting",
      "OpenOnlyWhileHeld",
      (state, event) =>
        event.type === "release" && state.phase === "reconnecting"
          ? [{ ...state, holders: state.holders.filter((h) => h !== event.holder) }, []]
          : shareStep(state, event),
    ],
    [
      "a frame is not told that its session dropped",
      "EveryHolderKnowsItsSession",
      (state, event) => {
        const [next, effects] = shareStep(state, event)
        return [next, event.type === "dropped" ? [] : effects]
      },
    ],
    [
      "a frame that asks of an open session is never told",
      "EveryHolderKnowsItsSession",
      (state, event) =>
        event.type === "want" && state.phase === "open"
          ? [{ ...state, holders: [...new Set([...state.holders, event.holder])] }, []]
          : shareStep(state, event),
    ],
    [
      "a superseded session's close ends the new one",
      "StaleNewsChangesNothing",
      (state, event) =>
        event.type === "closed" && state.phase === "open"
          ? shareStep(state, { ...event, epoch: state.epoch })
          : shareStep(state, event),
    ],
    [
      "a close heard while opening is ignored",
      "NeverOpenOnAClosedClient",
      (state, event) =>
        event.type === "closed" && state.phase === "opening"
          ? [state, []]
          : shareStep(state, event),
    ],
  ]

  it.each(controls)("catches a share where %s", (_name, invariant, step) => {
    const result = check(step)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe(invariant)
  })

  it("[PLUGIN-019|test|on-again-gives-it-back] ends the app only when it is gone, since what is turned off can be turned on again", () => {
    expect(issueEnds("plugin_not_installed")).toBe(true)
    expect(issueEnds("plugin_requests_nothing")).toBe(false)
    expect(issueEnds("busy")).toBe(false)
    expect(issueEnds(undefined)).toBe(false)
  })
})
