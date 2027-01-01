import {
  appRightsIncluded,
  appRightsStartOff,
  type PluginDesktopRequest,
  type PluginRight,
  type PluginSetupView,
  type PluginTrust,
} from "@nessa/client/internal"
import { describe, expect, expectTypeOf, it } from "vitest"
import { checkReachable, reachableStates } from "../../model/check-reachable"
import { FOLD_AFTER, askFacts, groupWords, namedAsk, sheetLayout } from "./ask-words"
import {
  closedSheet,
  GIVEN,
  offBeforeUpdate,
  trustWords,
  startsOff,
  setupIsLive,
  setupAnswer,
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
    capabilities: ["sessions.read"],
    desktop: ["notifications", "localCode"],
    place: "sidebar",
    trust: "local",
    tools: [],
  },
  {
    type: "open",
    seq: 2,
    appId: "notes",
    digest: "d",
    capabilities: ["issues.change", "sessions.read.everywhere"],
    desktop: [],
    place: undefined,
    trust: "blocked",
    tools: [],
  },
  {
    type: "open",
    seq: 3,
    appId: "notes",
    digest: "d",
    capabilities: ["sessions.change", "camera"],
    desktop: ["localCode"],
    place: undefined,
    trust: "local",
    tools: [],
  },
]
const updates: readonly SheetEvent[] = [
  {
    type: "openUpdate",
    seq: 4,
    appId: "notes",
    digest: "e",
    capabilities: ["sessions.read", "sessions.change"],
    desktop: ["notifications"],
    off: ["sessions.change", "notifications", "tray"],
    trust: "local",
    tools: [],
  },
  {
    type: "openUpdate",
    seq: 5,
    appId: "notes",
    digest: "e",
    capabilities: ["sessions.read"],
    desktop: [],
    off: [],
    trust: "blocked",
    tools: [],
  },
]
const events: readonly SheetEvent[] = [
  ...opens,
  ...updates,
  ...(
    [
      "sessions.read",
      "notifications",
      "localCode",
      "issues.change",
      "sessions.read.everywhere",
      "sessions.change",
    ] as const
  ).flatMap((name) => [
    { type: "turn" as const, name, on: false },
    { type: "turn" as const, name, on: true },
  ]),
  {
    type: "turnGroup",
    names: ["sessions.read", "sessions.change", "notifications"],
    on: false,
  },
  {
    type: "turnGroup",
    names: ["sessions.read", "sessions.change", "notifications"],
    on: true,
  },
  { type: "turnPlace", on: false },
  { type: "turnPlace", on: true },
  { type: "setUp" },
  { type: "cancel" },
]

describe("setup sheet", () => {
  it("[PLUGIN-004|unit|asks-match-protocol] names every ask and trust the protocol names, and no other", () => {
    expectTypeOf<GatewayAsk>().toEqualTypeOf<PluginRight>()
    expectTypeOf<ComputerAsk>().toEqualTypeOf<PluginDesktopRequest>()
    expectTypeOf<Trust>().toEqualTypeOf<PluginTrust>()
    expect(GIVEN).toEqual(appRightsIncluded)
  })

  it("[PLUGIN-004|property|sheet-every-step] holds its rules from every reachable state", () => {
    const result = checkReachable<SheetState, SheetEvent>({
      initial: closedSheet,
      actions: events,
      step: sheetReducer,
      key: (state) => JSON.stringify({ ...state, seq: 0 }),
      invariants: [
        {
          name: "no right is on while one it gives is off",
          check: (state) =>
            state.kind !== "open" ||
            Object.entries(appRightsIncluded).every(
              ([name, gives]) =>
                !state.asks.includes(name as GatewayAsk) ||
                state.off.includes(name as GatewayAsk) ||
                !gives.some((given) => state.off.includes(given)),
            ),
        },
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
      "sessions.read",
      "sessions.change",
      "artifacts.change",
      "window.change",
      "issues.change",
    ])
    expect(few.normal).toEqual({
      kind: "flat",
      lines: expect.arrayContaining([expect.objectContaining({ name: "issues.change" })]),
    })
  })

  it("[PLUGIN-004|unit|critical-cards-always-open] keeps every critical ask its own card", () => {
    const layout = sheetLayout([
      "sessions.read",
      "issues.change.everywhere",
      "sessions.read.everywhere",
      "localCode",
    ])
    expect(layout.critical.map((line) => line.name)).toEqual([
      "issues.change.everywhere",
      "sessions.read.everywhere",
      "localCode",
    ])
    expect(
      layout.normal.kind === "flat" && layout.normal.lines.map((line) => line.name),
    ).toEqual(["sessions.read"])
  })

  it("[PLUGIN-004|unit|big-app-grouped] folds normal asks past five and never folds critical ones", () => {
    const many = sheetLayout([
      "sessions.read",
      "sessions.change",
      "issues.change",
      "artifacts.change",
      "window.change",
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
    state = sheetReducer(state, { type: "turn", name: "sessions.read", on: false })
    state = sheetReducer(state, { type: "turn", name: "notifications", on: false })
    expect(setupAnswer(state)).toEqual({
      seq: 1,
      appId: "notes",
      computer: ["localCode"],
      turnedOff: ["sessions.read"],
      pin: true,
    })
    state = sheetReducer(state, { type: "turnPlace", on: false })
    expect(setupAnswer(state)?.pin).toBe(false)
    expect(sheetReducer(state, { type: "setUp" })).toEqual({ kind: "closed", seq: 1 })
  })

  it("[PLUGIN-004|unit|unknown-ask-refused] names an ask it does not know and will not set the app up", () => {
    const state = sheetReducer(closedSheet, opens[2])
    expect(state.kind === "open" && state.asks).toEqual(["sessions.change", "localCode"])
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
      "A local app. Nessa hasn’t checked it.",
      "Blocked by your team",
    ])
  })

  it("[PLUGIN-005|unit|local-update-asks-again] opens with what the person left off, only what the version still asks", () => {
    const state = sheetReducer(closedSheet, updates[0]!)
    expect(state).toMatchObject({
      kind: "open",
      purpose: "update",
      asks: ["sessions.read", "sessions.change", "notifications"],
      off: ["sessions.change", "notifications"],
      place: undefined,
    })
    expect(setupAnswer(state)).toEqual({
      seq: 4,
      appId: "notes",
      computer: [],
      turnedOff: ["sessions.change"],
      pin: false,
    })
    expect(
      offBeforeUpdate(
        {
          turnedOff: ["sessions.change"],
        },
        { requested: ["notifications", "tray", "localCode"], granted: ["tray"] },
      ),
    ).toEqual(["sessions.change", "notifications", "localCode"])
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
      "sessions.read",
      "sessions.read.everywhere",
      "sessions.change.everywhere",
    ])
    expect(critical.map((line) => line.name)).toEqual([
      "sessions.read.everywhere",
      "sessions.change.everywhere",
    ])
    expect(critical[1]?.facts.detail).toMatch(/message .* full access to this computer/)
    expect(namedAsk("sessions.change.everywhere").caution).toBe(critical[1]?.facts.detail)
  })

  it("[APPCHATS-001|unit|off-until-allowed] opens off, set up or added by an update, and stays on once allowed", () => {
    const opened = sheetReducer(closedSheet, {
      type: "open",
      seq: 1,
      appId: "notes",
      digest: "d",
      capabilities: [
        "sessions.read",
        "sessions.read.everywhere",
        "sessions.change.everywhere",
      ],
      desktop: [],
      place: undefined,
      trust: "local",
      tools: [],
    })
    expect(setupAnswer(opened)?.turnedOff).toEqual([
      "sessions.read.everywhere",
      "sessions.change.everywhere",
    ])
    const allowed = sheetReducer(opened, {
      type: "turn",
      name: "sessions.change.everywhere",
      on: true,
    })
    expect(setupAnswer(allowed)?.turnedOff).toEqual([])

    const update = (turnedOff: readonly GatewayAsk[]) =>
      setupAnswer(
        sheetReducer(closedSheet, {
          type: "openUpdate",
          seq: 1,
          appId: "notes",
          digest: "e",
          capabilities: [
            "sessions.read",
            "sessions.change.everywhere",
            "sessions.change",
          ],
          desktop: [],
          off: offBeforeUpdate({ turnedOff }, { requested: [], granted: [] }),
          trust: "local",
          tools: [],
        }),
      )?.turnedOff
    expect(update(["sessions.change.everywhere"])).toEqual(["sessions.change.everywhere"])
    expect(update([])).toEqual([])
  })
})

describe("rights by group", () => {
  it("[APPRIGHT-011|unit|change-is-critical] shows seeing agents as a line and changing them as a card that names what it gives", () => {
    const { critical, normal } = sheetLayout(["agents.read", "agents.change.everywhere"])
    expect(critical.map((line) => line.name)).toEqual(["agents.change.everywhere"])
    expect(critical[0]?.facts.detail).toMatch(/any program on this computer/)
    expect(critical[0]?.facts.detail).toMatch(/hooks approve actions without asking you/)
    expect(critical[0]?.facts.detail).toMatch(/restart the gateway, stopping all turns/)
    expect(normal).toMatchObject({ kind: "flat", lines: [{ name: "agents.read" }] })
  })

  it("[APPRIGHT-020|unit|change-is-critical] says that changing workflows also runs them and answers for the person", () => {
    const { critical } = sheetLayout(["workflows.change.everywhere"])
    expect(critical.map(({ facts }) => facts.label)).toEqual([
      "Change and run your workflows",
    ])
    expect(critical[0]?.facts.detail).toMatch(/answer their questions as you/)
  })

  it("[APPRIGHT-012|unit|own-is-not-everywhere] shows its own project as lines and all of them as cards that name what they give", () => {
    const { critical, normal } = sheetLayout([
      "projects.read",
      "projects.change",
      "projects.read.everywhere",
      "projects.change.everywhere",
    ])
    expect(critical.map((line) => line.name)).toEqual([
      "projects.read.everywhere",
      "projects.change.everywhere",
    ])
    expect(critical[0]?.facts.detail).toMatch(/what changed in their files/)
    expect(critical[1]?.facts.detail).toMatch(/any folder on this computer/)
    expect(JSON.stringify(normal)).toContain("projects.read")
  })

  it("[APPRIGHT-013|unit|one-card-off-at-first] shows everything as one card that names what stays closed", () => {
    const { critical } = sheetLayout(["sessions.change", "everything"])
    expect(critical.map((line) => line.name)).toEqual(["everything"])
    for (const said of [
      "any program on this computer",
      "agents that act without asking you",
      "now and later",
      "passwords, keys, sign-in, other plugins and its own permissions stay closed",
    ])
      expect(critical[0]?.facts.detail).toContain(said)
    const opened = sheetReducer(closedSheet, {
      type: "openUpdate",
      seq: 1,
      appId: "notes",
      digest: "e",
      capabilities: ["sessions.change", "everything"],
      desktop: [],
      off: ["everything"],
      trust: "local",
      tools: [],
    })
    const allowed = sheetReducer(opened, { type: "turn", name: "everything", on: true })
    expect(setupAnswer(allowed)?.turnedOff).toEqual([])
    const less = sheetReducer(allowed, {
      type: "turn",
      name: "sessions.change",
      on: false,
    })
    expect(setupAnswer(less)?.turnedOff).toEqual(["sessions.change", "everything"])
  })

  it("[APPRIGHT-004|unit|everywhere-critical] makes every right that reaches everywhere critical and off at first, and no other", () => {
    for (const name of Object.keys(appRightsIncluded) as PluginRight[]) {
      const everywhere = appRightsStartOff.includes(name)
      const facts = askFacts(name)
      expect([name, facts.critical, startsOff(name)]).toEqual([
        name,
        everywhere,
        everywhere,
      ])
    }
  })

  it("[APPRIGHT-004|unit|switches-agree] turns off what gives the right, and on what the right gives", () => {
    const opened = sheetReducer(closedSheet, {
      type: "openUpdate",
      seq: 1,
      appId: "notes",
      digest: "e",
      capabilities: ["sessions.read", "sessions.change", "sessions.change.everywhere"],
      desktop: [],
      off: [],
      trust: "local",
      tools: [],
    })
    const unread = sheetReducer(opened, {
      type: "turn",
      name: "sessions.read",
      on: false,
    })
    expect(setupAnswer(unread)?.turnedOff).toEqual([
      "sessions.read",
      "sessions.change",
      "sessions.change.everywhere",
    ])
    const changing = sheetReducer(unread, {
      type: "turn",
      name: "sessions.change",
      on: true,
    })
    expect(setupAnswer(changing)?.turnedOff).toEqual(["sessions.change.everywhere"])
  })

  it("[APPRIGHT-004|unit|switches-agree] draws a group whose rights disagree as their own rows, and leaves them so", () => {
    const capabilities: GatewayAsk[] = [
      "sessions.read",
      "sessions.change",
      "issues.change",
      "artifacts.change",
      "records.change",
      "window.change",
    ]
    const rows = (state: SheetState) => {
      if (state.kind !== "open") return []
      const { normal } = sheetLayout(state.asks, state.apart)
      if (normal.kind !== "groups") return []
      return normal.groups.map(({ lines }) => lines.map(({ name }) => name).join())
    }
    const project = "issues.change,artifacts.change,records.change"
    const opened = sheetReducer(closedSheet, {
      type: "openUpdate",
      seq: 1,
      appId: "notes",
      digest: "e",
      capabilities,
      desktop: [],
      off: ["sessions.change"],
      trust: "local",
      tools: [],
    })
    const apart = ["sessions.read", "sessions.change", project, "window.change"]
    expect(rows(opened)).toEqual(apart)
    const agreed = sheetReducer(opened, {
      type: "turn",
      name: "sessions.change",
      on: true,
    })
    expect(rows(agreed)).toEqual(apart)
    const off = sheetReducer(agreed, {
      type: "turnGroup",
      names: ["issues.change", "artifacts.change", "records.change"],
      on: false,
    })
    expect(rows(off)).toEqual(apart)
  })

  it("[APPRIGHT-004|unit|said-once] says a group's widest right and not what it includes", () => {
    const lines = (["sessions.read", "sessions.change"] as const).map((name) => ({
      name,
      facts: askFacts(name),
    }))
    expect(groupWords(lines)).toBe("Read, start and message its own chats")
    expect(groupWords(lines.slice(0, 1))).toBe("Read its own chats")
  })
})

describe("host grants", () => {
  it("are kept only for an install the gateway set up to live", () => {
    expectTypeOf<SetupStepName>().toEqualTypeOf<PluginSetupView["step"]>()
    expect(setupIsLive({ step: "live" })).toBe(true)
    expect(setupIsLive(undefined)).toBe(true)
    for (const step of ["row", "project"] as const)
      expect(setupIsLive({ step })).toBe(false)
  })
})
