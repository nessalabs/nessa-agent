import { describe, expect, it } from "vitest"
import { checkReachable, reachableStates } from "../../model/check-reachable"
import {
  closedSheet,
  FOLD_AFTER,
  setupAnswer,
  sheetLayout,
  sheetReducer,
  type SheetEvent,
  type SheetState,
} from "./setup-sheet"

const opens: readonly SheetEvent[] = [
  {
    type: "open",
    appId: "notes",
    digest: "d",
    asks: ["list", "notifications", "localCode"],
    place: "sidebar",
    trust: "local",
  },
  {
    type: "open",
    appId: "notes",
    digest: "d",
    asks: ["issues", "readOthers"],
    place: undefined,
    trust: "blocked",
  },
]
const events: readonly SheetEvent[] = [
  ...opens,
  ...["list", "notifications", "localCode", "issues", "readOthers", "camera"].flatMap(
    (name) => [
      { type: "turn" as const, name, on: false },
      { type: "turn" as const, name, on: true },
    ],
  ),
  { type: "turnPlace", on: false },
  { type: "turnPlace", on: true },
  { type: "setUp" },
  { type: "cancel" },
]

describe("setup sheet", () => {
  it("[PLUGIN-004|property|sheet-every-step] holds its rules from every reachable state", () => {
    const result = checkReachable<SheetState, SheetEvent>({
      initial: closedSheet,
      actions: events,
      step: sheetReducer,
      key: (state) => JSON.stringify({ ...state, seq: 0 }),
      invariants: [
        {
          name: "only what the app asks for is off",
          check: (state) =>
            state.kind !== "open" || state.off.every((name) => state.asks.includes(name)),
        },
        {
          name: "a place is on only when asked for",
          check: (state) =>
            state.kind !== "open" || state.place !== undefined || !state.placeOn,
        },
        {
          name: "a blocked app gives no answer",
          check: (state) =>
            state.kind !== "open" ||
            state.trust !== "blocked" ||
            setupAnswer(state) === undefined,
        },
        {
          name: "an answer grants only asks left on and narrows nothing it was not asked",
          check: (state) => {
            const answer = setupAnswer(state)
            if (state.kind !== "open" || !answer) return true
            return (
              answer.computer.every(
                (name) => state.asks.includes(name) && !state.off.includes(name),
              ) && answer.turnedOff.every((name) => state.off.includes(name))
            )
          },
        },
      ],
    })
    expect(result.ok, JSON.stringify(result.violation)).toBe(true)
    expect(result.truncated).toBe(false)
  })

  it("[PLUGIN-005|property|blocked-cannot-set-up] never lets a blocked app set up, and seq only grows", () => {
    const explored = reachableStates<SheetState, SheetEvent>({
      initial: closedSheet,
      actions: events,
      step: sheetReducer,
      maxDepth: 5,
    })
    const states = explored.states.map((node) => node.state)
    expect(states.some((state) => state.kind === "open" && state.off.length === 2)).toBe(
      true,
    )
    for (const state of states)
      for (const event of events) {
        const after = sheetReducer(state, event)
        expect(after.seq).toBeGreaterThanOrEqual(state.seq)
        if (event.type === "setUp" && state.kind === "open" && state.trust === "blocked")
          expect(after).toBe(state)
      }
  })

  it("[PLUGIN-004|unit|small-app-flat-list] lists five or fewer normal asks one line each", () => {
    const few = sheetLayout(["list", "read", "send", "tabs", "issues"])
    expect(few.normal).toEqual({
      kind: "flat",
      lines: expect.arrayContaining([expect.objectContaining({ name: "issues" })]),
    })
  })

  it("[PLUGIN-004|unit|critical-cards-always-open] keeps every critical ask its own card", () => {
    const layout = sheetLayout(["list", "readOthers", "github", "localCode"])
    expect(layout.critical.map((line) => line.name)).toEqual([
      "readOthers",
      "github",
      "localCode",
    ])
    expect(
      layout.normal.kind === "flat" && layout.normal.lines.map((line) => line.name),
    ).toEqual(["list"])
  })

  it("[PLUGIN-004|unit|big-app-grouped] folds normal asks past five and never folds critical ones", () => {
    const many = sheetLayout([
      "list",
      "read",
      "create",
      "send",
      "tabs",
      "issues",
      "notifications",
      "github",
    ])
    expect(many.normal.kind).toBe("groups")
    if (many.normal.kind === "groups") {
      expect(many.normal.groups.map((group) => group.name)).toEqual([
        "Its chats",
        "Its project",
        "This computer",
      ])
      expect(many.normal.groups.flatMap((group) => group.lines).length).toBeGreaterThan(
        FOLD_AFTER,
      )
    }
    expect(many.critical.map((line) => line.name)).toEqual(["github"])
  })

  it("[PLUGIN-007|unit|place-accepted] answers the pin and splits each answer by its owner", () => {
    let state = sheetReducer(closedSheet, opens[0])
    state = sheetReducer(state, { type: "turn", name: "list", on: false })
    state = sheetReducer(state, { type: "turn", name: "notifications", on: false })
    expect(setupAnswer(state)).toEqual({
      seq: 1,
      appId: "notes",
      computer: ["localCode"],
      turnedOff: ["list"],
      pin: true,
    })
    state = sheetReducer(state, { type: "turnPlace", on: false })
    expect(setupAnswer(state)?.pin).toBe(false)
    expect(sheetReducer(state, { type: "setUp" })).toEqual({ kind: "closed", seq: 1 })
  })
})
