import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import {
  appChangesAfter,
  chatsLine,
  noAppChanges,
  runningChange,
  type AppChange,
  type AppChanges,
  type AppChangesEvent,
} from "./app-changes"

interface Work {
  readonly seq: number
  readonly appId: string
  readonly over: boolean
}

interface World {
  readonly state: AppChanges
  readonly before: AppChanges
  readonly last?: AppChangesEvent
  readonly work: readonly Work[]
  readonly current?: number
}

const apps = ["notes", "maps"]
const changes: readonly AppChange[] = ["add", "open", "uninstall"]
const no = (words: string) => ({ words, installed: false })
const MOST_ASKS = 3

type After = typeof appChangesAfter

const invariants: readonly Invariant<World, AppChangesEvent>[] = [
  {
    name: "OneChangeAtATime",
    check: ({ state, current }) => state.running?.seq === current,
  },
  {
    name: "RefusalNamesItsApp",
    check: ({ state, last, work, before }) => {
      if (state.refused === undefined) return true
      if (last?.type !== "ended") return state.refused === before.refused
      if (state === before) return true
      return (
        last.refused !== undefined &&
        state.refused.words === last.refused.words &&
        state.refused.appId === work.find((each) => each.seq === last.seq)?.appId
      )
    },
  },
  {
    name: "LateAnswerChangesNothing",
    check: ({ state, before, last }) =>
      last?.type !== "ended" ||
      before.running?.seq === last.seq ||
      JSON.stringify(state) === JSON.stringify(before),
  },
  {
    name: "EveryEndIsCounted",
    check: ({ state, before }) =>
      state.ended - before.ended ===
      (before.running !== undefined && state.running === undefined ? 1 : 0),
  },
]

function check(after: After) {
  return checkReachable<World, AppChangesEvent>({
    initial: { state: noAppChanges, before: noAppChanges, work: [] },
    actions: ({ work }) => [
      ...(work.length < MOST_ASKS
        ? apps.flatMap((appId) =>
            changes.map((change) => ({ type: "ask" as const, appId, change })),
          )
        : []),
      ...work
        .filter((each) => !each.over)
        .flatMap(({ seq }) => [
          { type: "ended" as const, seq },
          { type: "ended" as const, seq, refused: no(`no ${seq}`) },
        ]),
      { type: "dismiss" },
      { type: "replaced" },
    ],
    step: (world, event) => {
      const state = after(world.state, event)
      const next = { state, before: world.state, last: event }
      if (event.type === "ask") {
        if (world.current !== undefined)
          return { ...next, work: world.work, current: world.current }
        const seq = world.work.length + 1
        return {
          ...next,
          work: [...world.work, { seq, appId: event.appId, over: false }],
          current: seq,
        }
      }
      if (event.type === "ended")
        return {
          ...next,
          work: world.work.map((each) =>
            each.seq === event.seq ? { ...each, over: true } : each,
          ),
          ...(world.current === event.seq || world.current === undefined
            ? {}
            : { current: world.current }),
        }
      if (event.type === "replaced") return { ...next, work: world.work }
      return {
        ...next,
        work: world.work,
        ...(world.current === undefined ? {} : { current: world.current }),
      }
    },
    invariants,
    maxStates: 50_000,
  })
}

describe("Changes to an installed app (PLUGIN-022)", () => {
  it("[PLUGIN-022|property|one-change-at-a-time] holds every invariant in every reachable state", () => {
    const result = check(appChangesAfter)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(500)
  })

  const controls: readonly [string, string, After][] = [
    [
      "a second change starts while one runs",
      "OneChangeAtATime",
      (state, event) =>
        event.type === "ask"
          ? appChangesAfter({ asked: state.asked, ended: state.ended }, event)
          : appChangesAfter(state, event),
    ],
    [
      "a refusal is kept against another app",
      "RefusalNamesItsApp",
      (state, event) => {
        const next = appChangesAfter(state, event)
        return next.refused && event.type === "ended" && next !== state
          ? { ...next, refused: { ...next.refused, appId: "maps" } }
          : next
      },
    ],
    [
      "an answer from a replaced gateway is said",
      "LateAnswerChangesNothing",
      (state, event) =>
        event.type === "ended" && state.running === undefined && event.refused
          ? { ...state, refused: { appId: "notes", change: "open", ...event.refused } }
          : appChangesAfter(state, event),
    ],
    [
      "a change that failed does not count as ended",
      "EveryEndIsCounted",
      (state, event) => {
        const next = appChangesAfter(state, event)
        return event.type === "ended" && event.refused !== undefined
          ? { ...next, ended: state.ended }
          : next
      },
    ],
  ]

  it.each(controls)("catches a model where %s", (_name, invariant, after) => {
    const result = check(after)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe(invariant)
  })

  it("[PLUGIN-022|unit|refusal-names-its-app] keeps a refusal until the next change or until it is dismissed", () => {
    const asked = appChangesAfter(noAppChanges, {
      type: "ask",
      appId: "notes",
      change: "stop",
      digest: "d",
    })
    expect(runningChange(asked, "notes")).toBe("stop")
    expect(runningChange(asked, "maps")).toBeUndefined()
    const refused = appChangesAfter(asked, { type: "ended", seq: 1, refused: no("No.") })
    expect(refused).toEqual({
      asked: 1,
      ended: 1,
      refused: { appId: "notes", change: "stop", digest: "d", ...no("No.") },
    })
    expect(appChangesAfter(refused, { type: "dismiss" })).toEqual({ asked: 1, ended: 1 })
    expect(
      appChangesAfter(refused, { type: "ask", appId: "maps", change: "open" }).refused,
    ).toBeUndefined()
  })

  it("[PLUGIN-022|unit|app-page-settles-it] says the chats an app keeps and runs, and nothing when it has none", () => {
    expect(chatsLine({})).toBeUndefined()
    expect(chatsLine({ conversations: 0, running: 0 })).toBeUndefined()
    expect(chatsLine({ conversations: 1, running: 0 })).toBe("1 chat")
    expect(chatsLine({ conversations: 3, running: 2 })).toBe("3 chats, 2 running")
  })
})
