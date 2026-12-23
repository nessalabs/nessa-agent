import type { AppRight, AppDesktopRequest, AppSetupView, AppTrust } from "@nessa/client"
import { describe, expect, expectTypeOf, it } from "vitest"
import { checkReachable, reachableStates } from "../../model/check-reachable"
import {
  closedSheet,
  FOLD_AFTER,
  namedAsk,
  offBeforeUpdate,
  trustWords,
  setupIsLive,
  setupAnswer,
  sheetLayout,
  sheetReducer,
  type ComputerAsk,
  type GatewayAsk,
  type SheetEvent,
  type SetupStepName,
  type SheetState,
  type Trust,
} from "./setup-sheet"

const opens: readonly SheetEvent[] = [
  {
    type: "open",
    seq: 1,
    appId: "notes",
    digest: "d",
    capabilities: ["chats.read"],
    desktop: ["notifications", "localCode"],
    place: "sidebar",
    trust: "local",
  },
  {
    type: "open",
    seq: 2,
    appId: "notes",
    digest: "d",
    capabilities: ["issues.change", "chats.read.everywhere"],
    desktop: [],
    place: undefined,
    trust: "blocked",
  },
  {
    type: "open",
    seq: 3,
    appId: "notes",
    digest: "d",
    capabilities: ["chats.change", "camera"],
    desktop: ["localCode"],
    place: undefined,
    trust: "local",
  },
]
const updates: readonly SheetEvent[] = [
  {
    type: "openUpdate",
    seq: 4,
    appId: "notes",
    digest: "e",
    capabilities: ["chats.read", "chats.change"],
    desktop: ["notifications"],
    off: ["chats.change", "notifications", "tray"],
    trust: "local",
  },
  {
    type: "openUpdate",
    seq: 5,
    appId: "notes",
    digest: "e",
    capabilities: ["chats.read"],
    desktop: [],
    off: [],
    trust: "blocked",
  },
]
const events: readonly SheetEvent[] = [
  ...opens,
  ...updates,
  ...(
    [
      "chats.read",
      "notifications",
      "localCode",
      "issues.change",
      "chats.read.everywhere",
      "chats.change",
    ] as const
  ).flatMap((name) => [
    { type: "turn" as const, name, on: false },
    { type: "turn" as const, name, on: true },
  ]),
  {
    type: "turnGroup",
    names: ["chats.read", "chats.change", "notifications"],
    on: false,
  },
  { type: "turnGroup", names: ["chats.read", "chats.change", "notifications"], on: true },
  { type: "turnPlace", on: false },
  { type: "turnPlace", on: true },
  { type: "setUp" },
  { type: "cancel" },
]

describe("setup sheet", () => {
  it("[PLUGIN-004|unit|asks-match-protocol] names every ask and trust the protocol names, and no other", () => {
    expectTypeOf<GatewayAsk>().toEqualTypeOf<AppRight>()
    expectTypeOf<ComputerAsk>().toEqualTypeOf<AppDesktopRequest>()
    expectTypeOf<Trust>().toEqualTypeOf<AppTrust>()
  })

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
          name: "an update sheet offers no place and pins nothing",
          check: (state) =>
            state.kind !== "open" ||
            state.purpose !== "update" ||
            (state.place === undefined && setupAnswer(state)?.pin !== true),
        },
        {
          name: "a place is on only when asked for",
          check: (state) =>
            state.kind !== "open" || state.place !== undefined || !state.placeOn,
        },
        {
          name: "an ask Nessa does not know gives no answer",
          check: (state) =>
            state.kind !== "open" ||
            state.unknown.length === 0 ||
            setupAnswer(state) === undefined,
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
    const few = sheetLayout([
      "chats.read",
      "chats.change",
      "artifacts.change",
      "workspace.change",
      "issues.change",
    ])
    expect(few.normal).toEqual({
      kind: "flat",
      lines: expect.arrayContaining([expect.objectContaining({ name: "issues.change" })]),
    })
  })

  it("[PLUGIN-004|unit|critical-cards-always-open] keeps every critical ask its own card", () => {
    const layout = sheetLayout([
      "chats.read",
      "issues.change.everywhere",
      "chats.read.everywhere",
      "localCode",
    ])
    expect(layout.critical.map((line) => line.name)).toEqual([
      "issues.change.everywhere",
      "chats.read.everywhere",
      "localCode",
    ])
    expect(
      layout.normal.kind === "flat" && layout.normal.lines.map((line) => line.name),
    ).toEqual(["chats.read"])
  })

  it("[PLUGIN-004|unit|big-app-grouped] folds normal asks past five and never folds critical ones", () => {
    const many = sheetLayout([
      "chats.read",
      "chats.change",
      "issues.change",
      "artifacts.change",
      "workspace.change",
      "notifications",
      "issues.read.everywhere",
    ])
    expect(many.normal.kind).toBe("groups")
    if (many.normal.kind === "groups") {
      expect(many.normal.groups.map((group) => group.name)).toEqual([
        "Its chats",
        "Its project",
        "Nessa’s window",
        "This computer",
      ])
      expect(many.normal.groups.flatMap((group) => group.lines).length).toBeGreaterThan(
        FOLD_AFTER,
      )
    }
    expect(many.critical.map((line) => line.name)).toEqual(["issues.read.everywhere"])
  })

  it("[PLUGIN-007|unit|place-accepted] answers the pin and splits each answer by its owner", () => {
    let state = sheetReducer(closedSheet, opens[0])
    state = sheetReducer(state, { type: "turn", name: "chats.read", on: false })
    state = sheetReducer(state, { type: "turn", name: "notifications", on: false })
    expect(setupAnswer(state)).toEqual({
      seq: 1,
      appId: "notes",
      computer: ["localCode"],
      turnedOff: ["chats.read"],
      pin: true,
    })
    state = sheetReducer(state, { type: "turnPlace", on: false })
    expect(setupAnswer(state)?.pin).toBe(false)
    expect(sheetReducer(state, { type: "setUp" })).toEqual({ kind: "closed", seq: 1 })
  })

  it("[PLUGIN-004|unit|unknown-ask-refused] names an ask it does not know and will not set the app up", () => {
    const state = sheetReducer(closedSheet, opens[2])
    expect(state.kind === "open" && state.asks).toEqual(["chats.change", "localCode"])
    expect(state.kind === "open" && state.unknown).toEqual(["camera"])
    expect(setupAnswer(state)).toBeUndefined()
    expect(sheetReducer(state, { type: "setUp" })).toBe(state)
  })
})

describe("an update that asks again", () => {
  it("[PLUGIN-005|unit|trust-tags] says each trust in its own words", () => {
    expect((["nessa", "team", "local", "blocked"] as const).map(trustWords)).toEqual([
      "Made by Nessa",
      "Approved by your team",
      "Local app · not checked by Nessa",
      "Blocked by your team",
    ])
  })

  it("[PLUGIN-005|unit|local-update-asks-again] opens with what the person left off, only what the version still asks", () => {
    const state = sheetReducer(closedSheet, updates[0]!)
    expect(state).toMatchObject({
      kind: "open",
      purpose: "update",
      asks: ["chats.read", "chats.change", "notifications"],
      off: ["chats.change", "notifications"],
      place: undefined,
    })
    expect(setupAnswer(state)).toEqual({
      seq: 4,
      appId: "notes",
      computer: [],
      turnedOff: ["chats.change"],
      pin: false,
    })
    expect(
      offBeforeUpdate(
        { turnedOff: ["chats.change"], added: ["issues.change"] },
        { requested: ["notifications", "tray", "localCode"], granted: ["tray"] },
      ),
    ).toEqual(["chats.change", "notifications", "localCode"])
  })

  it("[PLUGIN-005|unit|blocked-cannot-set-up] never answers a blocked version's update", () => {
    const state = sheetReducer(closedSheet, updates[1]!)
    expect(setupAnswer(state)).toBeUndefined()
    expect(sheetReducer(state, { type: "setUp" })).toBe(state)
  })
})

describe("full chat access", () => {
  it("[APPCHATS-001|unit|critical-cards] is a critical card of its own that says what it gives", () => {
    const { critical } = sheetLayout([
      "chats.read",
      "chats.read.everywhere",
      "chats.change.everywhere",
    ])
    expect(critical.map((line) => line.name)).toEqual([
      "chats.read.everywhere",
      "chats.change.everywhere",
    ])
    expect(critical[1]?.facts.detail).toMatch(/message .* full access to this computer/)
    expect(namedAsk("chats.change.everywhere").caution).toBe(critical[1]?.facts.detail)
  })

  it("[APPCHATS-001|unit|off-until-allowed] opens off, set up or added by an update, and stays on once allowed", () => {
    const opened = sheetReducer(closedSheet, {
      type: "open",
      seq: 1,
      appId: "notes",
      digest: "d",
      capabilities: ["chats.read", "chats.read.everywhere", "chats.change.everywhere"],
      desktop: [],
      place: undefined,
      trust: "local",
    })
    expect(setupAnswer(opened)?.turnedOff).toEqual([
      "chats.read.everywhere",
      "chats.change.everywhere",
    ])
    const allowed = sheetReducer(opened, {
      type: "turn",
      name: "chats.change.everywhere",
      on: true,
    })
    expect(setupAnswer(allowed)?.turnedOff).toEqual(["chats.read.everywhere"])

    const update = (added: readonly GatewayAsk[]) =>
      setupAnswer(
        sheetReducer(closedSheet, {
          type: "openUpdate",
          seq: 1,
          appId: "notes",
          digest: "e",
          capabilities: ["chats.read", "chats.change.everywhere", "chats.change"],
          desktop: [],
          off: offBeforeUpdate({ turnedOff: [], added }, { requested: [], granted: [] }),
          trust: "local",
        }),
      )?.turnedOff
    expect(update(["chats.change.everywhere", "chats.change"])).toEqual([
      "chats.change.everywhere",
    ])
    expect(update([])).toEqual([])
  })
})

describe("host grants", () => {
  it("are kept only for an install the gateway set up to live", () => {
    expectTypeOf<SetupStepName>().toEqualTypeOf<AppSetupView["step"]>()
    expect(setupIsLive({ step: "live" })).toBe(true)
    expect(setupIsLive(undefined)).toBe(true)
    for (const step of ["row", "project"] as const)
      expect(setupIsLive({ step })).toBe(false)
  })
})
