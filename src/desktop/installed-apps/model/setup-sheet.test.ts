import type {
  AppCapability,
  AppDesktopRequest,
  AppSetupView,
  AppTrust,
} from "@nessa/client"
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
    capabilities: ["list"],
    desktop: ["notifications", "localCode"],
    place: "sidebar",
    trust: "local",
  },
  {
    type: "open",
    seq: 2,
    appId: "notes",
    digest: "d",
    capabilities: ["issues", "readOthers"],
    desktop: [],
    place: undefined,
    trust: "blocked",
  },
  {
    type: "open",
    seq: 3,
    appId: "notes",
    digest: "d",
    capabilities: ["send", "camera"],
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
    capabilities: ["list", "send"],
    desktop: ["notifications"],
    off: ["send", "notifications", "tray"],
    trust: "local",
  },
  {
    type: "openUpdate",
    seq: 5,
    appId: "notes",
    digest: "e",
    capabilities: ["list"],
    desktop: [],
    off: [],
    trust: "blocked",
  },
]
const events: readonly SheetEvent[] = [
  ...opens,
  ...updates,
  ...(
    ["list", "notifications", "localCode", "issues", "readOthers", "send"] as const
  ).flatMap((name) => [
    { type: "turn" as const, name, on: false },
    { type: "turn" as const, name, on: true },
  ]),
  { type: "turnGroup", names: ["list", "send", "notifications"], on: false },
  { type: "turnGroup", names: ["list", "send", "notifications"], on: true },
  { type: "turnPlace", on: false },
  { type: "turnPlace", on: true },
  { type: "setUp" },
  { type: "cancel" },
]

describe("setup sheet", () => {
  it("[PLUGIN-004|unit|asks-match-protocol] names every ask and trust the protocol names, and no other", () => {
    expectTypeOf<GatewayAsk>().toEqualTypeOf<AppCapability>()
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
    const few = sheetLayout(["list", "read", "send", "tabs", "issues"])
    expect(few.normal).toEqual({
      kind: "flat",
      lines: expect.arrayContaining([expect.objectContaining({ name: "issues" })]),
    })
  })

  it("[PLUGIN-004|unit|critical-cards-always-open] keeps every critical ask its own card", () => {
    const layout = sheetLayout(["list", "allIssues", "readOthers", "github", "localCode"])
    expect(layout.critical.map((line) => line.name)).toEqual([
      "allIssues",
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

  it("[PLUGIN-004|unit|unknown-ask-refused] names an ask it does not know and will not set the app up", () => {
    const state = sheetReducer(closedSheet, opens[2])
    expect(state.kind === "open" && state.asks).toEqual(["send", "localCode"])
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
      asks: ["list", "send", "notifications"],
      off: ["send", "notifications"],
      place: undefined,
    })
    expect(setupAnswer(state)).toEqual({
      seq: 4,
      appId: "notes",
      computer: [],
      turnedOff: ["send"],
      pin: false,
    })
    expect(
      offBeforeUpdate(
        { turnedOff: ["send"], added: ["issues"] },
        { requested: ["notifications", "tray", "localCode"], granted: ["tray"] },
      ),
    ).toEqual(["send", "notifications", "localCode"])
  })

  it("[PLUGIN-005|unit|blocked-cannot-set-up] never answers a blocked version's update", () => {
    const state = sheetReducer(closedSheet, updates[1]!)
    expect(setupAnswer(state)).toBeUndefined()
    expect(sheetReducer(state, { type: "setUp" })).toBe(state)
  })
})

describe("full chat access", () => {
  it("[APPCHATS-001|unit|critical-cards] is a critical card of its own that says what it gives", () => {
    const { critical } = sheetLayout(["list", "readOthers", "allChats"])
    expect(critical.map((line) => line.name)).toEqual(["readOthers", "allChats"])
    expect(critical[1]?.facts.detail).toMatch(/message .* full access to this computer/)
    expect(namedAsk("allChats").caution).toBe(critical[1]?.facts.detail)
  })

  it("[APPCHATS-001|unit|off-until-allowed] opens off, set up or added by an update, and stays on once allowed", () => {
    const opened = sheetReducer(closedSheet, {
      type: "open",
      seq: 1,
      appId: "notes",
      digest: "d",
      capabilities: ["list", "readOthers", "allChats", "github"],
      desktop: [],
      place: undefined,
      trust: "local",
    })
    expect(setupAnswer(opened)?.turnedOff).toEqual(["readOthers", "allChats"])
    const allowed = sheetReducer(opened, { type: "turn", name: "allChats", on: true })
    expect(setupAnswer(allowed)?.turnedOff).toEqual(["readOthers"])

    const update = (added: readonly GatewayAsk[]) =>
      setupAnswer(
        sheetReducer(closedSheet, {
          type: "openUpdate",
          seq: 1,
          appId: "notes",
          digest: "e",
          capabilities: ["list", "allChats", "send"],
          desktop: [],
          off: offBeforeUpdate({ turnedOff: [], added }, { requested: [], granted: [] }),
          trust: "local",
        }),
      )?.turnedOff
    expect(update(["allChats", "send"])).toEqual(["allChats"])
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
