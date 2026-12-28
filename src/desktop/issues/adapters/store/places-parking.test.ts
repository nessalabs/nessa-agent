import { describe, expect, it } from "vitest"
import { leadTab } from "../../model/project-tabs"
import { spacesOf } from "../../model/general-tabs"
import { canPark, heldBrowsers, parkingIn } from "../../model/parked-tabs"
import {
  defaultChannelOf,
  initialWorkspace,
} from "../../../workspace/application/workspace-state"
import { channelOfPlace } from "./project-tabs-root"
import {
  type PlacesState,
  placesActions,
  placesReducer,
  sessionsGone,
  sessionsRenamed,
  shownTab,
  tabsMovedBetween,
} from "./places-slice"

const withChats = (): PlacesState => {
  let state = placesReducer(undefined, { type: "init" })
  for (const [project, sessionId] of [
    ["p1", "a"],
    ["p1", "b"],
    ["p2", "c"],
  ] as const)
    state = placesReducer(
      state,
      placesActions.splitToTab({ kind: "chat", project, lead: false, sessionId }),
    )
  return placesReducer(state, placesActions.projectShown({ project: "p1", draftId: "d" }))
}

const tabIdOf = (state: PlacesState, project: string, sessionId: string): string => {
  const tab = state.projects[project]?.tabs.find(
    (each) => each.kind === "chat" && each.sessionId === sessionId,
  )
  if (!tab) throw new Error(`no chat ${sessionId} in ${project}`)
  return tab.id
}

const parkedKeyOf = (state: PlacesState, sessionId: string): string => {
  const entry = state.parking.parked.find(
    (each) => each.tab.kind === "chat" && each.tab.sessionId === sessionId,
  )
  if (!entry) throw new Error(`no parked ${sessionId}`)
  return entry.key
}

const park = (state: PlacesState, project: string, sessionId: string) =>
  placesReducer(
    state,
    placesActions.tabParked({ project, tab: tabIdOf(state, project, sessionId) }),
  )

const homes = (state: PlacesState, sessionId: string): number =>
  Object.values(state.projects).filter((tabs) =>
    tabs.tabs.some((tab) => tab.kind === "chat" && tab.sessionId === sessionId),
  ).length +
  state.parking.parked.filter(
    (each) => each.tab.kind === "chat" && each.tab.sessionId === sessionId,
  ).length

describe("parked tabs and the shown tab", () => {
  it("moves a parked tab out of the strip and keeps it in one place", () => {
    const state = park(withChats(), "p1", "a")
    expect(homes(state, "a")).toBe(1)
    expect(state.parking.parked.map((each) => each.project)).toEqual(["p1"])
    expect(shownTab(state)?.parked).toBeNull()
  })

  it("shows a parked tab in place under its own key", () => {
    const parked = park(withChats(), "p1", "a")
    const key = parkedKeyOf(parked, "a")
    const shown = placesReducer(parked, placesActions.parkedShown({ key }))
    expect(shownTab(shown)).toMatchObject({ project: "p1", key, tab: { sessionId: "a" } })
  })

  it("never shows a parked tab in another project", () => {
    const parked = park(withChats(), "p1", "a")
    const shown = placesReducer(
      parked,
      placesActions.parkedShown({ key: parkedKeyOf(parked, "a") }),
    )
    const elsewhere = park(shown, "p2", "c")
    expect(elsewhere.shown).toEqual({ kind: "project", project: "p2" })
    expect(shownTab(elsewhere)?.project).toBe("p2")
    expect(shownTab(elsewhere)?.parked).toBeNull()
  })

  it("hides the shown parked tab when another place is chosen", () => {
    const parked = park(withChats(), "p1", "a")
    const shown = placesReducer(
      parked,
      placesActions.parkedShown({ key: parkedKeyOf(parked, "a") }),
    )
    const chosen = placesReducer(
      shown,
      placesActions.tabSelected({
        project: "p1",
        draftId: "d",
        tab: tabIdOf(shown, "p1", "b"),
      }),
    )
    expect(chosen.parking.front).toBeNull()
    expect(shownTab(chosen)?.tab).toMatchObject({ sessionId: "b" })
  })

  it("sends an unparked chat back to its own project", () => {
    const parked = park(withChats(), "p1", "a")
    const home = placesReducer(
      parked,
      placesActions.projectShown({ project: "p2", draftId: "d" }),
    )
    const back = placesReducer(
      home,
      placesActions.parkedUnparked({
        project: "p2",
        draftId: "d",
        key: parkedKeyOf(home, "a"),
      }),
    )
    expect(homes(back, "a")).toBe(1)
    expect(back.shown).toEqual({ kind: "project", project: "p1" })
    expect(shownTab(back)?.tab).toMatchObject({ sessionId: "a" })
  })

  it("drops a parked chat that ended, and its shown front with it", () => {
    const parked = park(withChats(), "p1", "a")
    const shown = placesReducer(
      parked,
      placesActions.parkedShown({ key: parkedKeyOf(parked, "a") }),
    )
    const gone = sessionsGone(shown, new Set(["a"]))
    expect(homes(gone, "a")).toBe(0)
    expect(gone.parking).toEqual({ parked: [], front: null })
    expect(shownTab(gone)?.parked).toBeNull()
  })

  it("puts another tab in front when the front tab is parked", () => {
    const state = withChats()
    const front = state.projects.p1?.front ?? ""
    const parked = placesReducer(
      state,
      placesActions.tabParked({ project: "p1", tab: front }),
    )
    const next = parked.projects.p1
    expect(next?.front).not.toBe(front)
    expect(
      next?.tabs.some((tab) => tab.id === next.front) || next?.front === leadTab,
    ).toBe(true)
  })
})

describe("one home per tab", () => {
  it("takes a parked chat off the pill when it opens in the strip again", () => {
    const parked = park(withChats(), "p1", "a")
    const reopened = placesReducer(
      parked,
      placesActions.splitToTab({
        kind: "chat",
        project: "p1",
        lead: false,
        sessionId: "a",
      }),
    )
    expect(homes(reopened, "a")).toBe(1)
    expect(reopened.parking.parked).toEqual([])
  })
})

describe("general spaces with parked tabs", () => {
  it("stay in Recents after their last tab is parked", () => {
    const space = "~general/one"
    let state = placesReducer(
      undefined,
      placesActions.splitToTab({
        kind: "chat",
        project: space,
        lead: false,
        sessionId: "g",
      }),
    )
    expect(spacesOf(state.projects, state.parking)).toEqual([space])
    state = placesReducer(
      state,
      placesActions.tabParked({ project: space, tab: tabIdOf(state, space, "g") }),
    )
    expect(state.projects[space]?.tabs).toEqual([])
    expect(spacesOf(state.projects, state.parking)).toEqual([space])
    state = placesReducer(
      state,
      placesActions.parkedClosed({ key: parkedKeyOf(state, "g") }),
    )
    expect(spacesOf(state.projects, state.parking)).toEqual([])
  })
})

describe("channelOfPlace", () => {
  it("sends a general space's work to the gateway's default channel", () => {
    const workspace = { ...initialWorkspace, activeGatewayId: "gw" }
    const root = {
      workspace,
      issues: { places: placesReducer(undefined, { type: "@@init" }) },
    }
    expect(channelOfPlace(root as never, "~general/one")).toBe(
      defaultChannelOf(workspace),
    )
    expect(channelOfPlace(root as never, "gw:desktop")).toBe("gw:desktop")
  })
})

describe("what can be parked", () => {
  it("parks only tabs that stand alone: chats, terminals and browsers", () => {
    const refused = [
      { kind: "tasks", id: "tasks", page: null },
      { kind: "chats", id: "chats", peek: null },
      { kind: "artifacts", id: "artifacts" },
      { kind: "history", id: "history" },
      { kind: "task", id: "t", issueId: "i" },
      { kind: "new", id: "n", query: "" },
    ] as const
    for (const tab of refused) expect(canPark(tab)).toBe(false)
    expect(canPark({ kind: "chat", id: "c", sessionId: "s" })).toBe(true)
    expect(canPark({ kind: "terminal", id: "t", terminalId: "x" })).toBe(true)
  })
})

describe("parked tabs stay one copy", () => {
  it("drops the parked copy when the same chat moves into its project", () => {
    let state = placesReducer(
      undefined,
      placesActions.splitToTab({
        kind: "chat",
        project: "p",
        lead: false,
        sessionId: "s",
      }),
    )
    state = placesReducer(
      state,
      placesActions.tabParked({ project: "p", tab: tabIdOf(state, "p", "s") }),
    )
    state = placesReducer(
      state,
      placesActions.splitToTab({
        kind: "chat",
        project: "~general/one",
        lead: false,
        sessionId: "s",
      }),
    )
    state = tabsMovedBetween(state, "~general/one", "p", [
      tabIdOf(state, "~general/one", "s"),
    ])
    expect(state.projects.p?.tabs.map((tab) => tab.id)).toEqual(["chat:s"])
    expect(state.parking.parked).toEqual([])
  })

  it("renames a parked draft when its id is requalified", () => {
    let state = placesReducer(
      undefined,
      placesActions.splitToTab({
        kind: "chat",
        project: "p",
        lead: false,
        sessionId: "a:d",
      }),
    )
    state = placesReducer(
      state,
      placesActions.tabParked({ project: "p", tab: tabIdOf(state, "p", "a:d") }),
    )
    state = placesReducer(
      state,
      placesActions.parkedShown({ key: parkedKeyOf(state, "a:d") }),
    )
    state = sessionsRenamed(state, new Map([["a:d", "b:d"]]))
    expect(state.parking.parked.map((each) => each.key)).toEqual(["p/chat:b:d"])
    expect(state.parking.front).toBe("p/chat:b:d")
  })

  it("renames the chat hidden beside an artifact when its id is requalified", () => {
    const at = { project: "p", draftId: "a:d" }
    let state = placesReducer(
      undefined,
      placesActions.artifactOpened({
        ...at,
        artifact: {
          gatewayId: "a",
          sessionId: "a:gone",
          file: {
            kind: "file",
            artifactId: "a1",
            version: 1,
            name: "notes.md",
            digest: "a1",
            mediaType: "text/markdown",
            size: 1,
          },
        },
      }),
    )
    const tab = state.projects.p?.front ?? ""
    for (const action of [
      placesActions.artifactChatFate({
        project: "p",
        tab,
        sessionId: "a:gone",
        fate: "deleted",
      }),
      placesActions.artifactChatShown({ ...at, tab, held: false }),
      placesActions.artifactChatHidden({ ...at, tab }),
    ])
      state = placesReducer(state, action)
    state = sessionsRenamed(state, new Map([["a:d", "b:d"]]))
    expect(state.projects.p?.tabs).toMatchObject([
      { kind: "artifact", chat: { sessionId: "b:d", shown: false } },
    ])
  })

  it("keeps a terminal in one place wherever it is brought forward", () => {
    const opened = placesActions.splitToTab({
      kind: "terminal",
      project: "p",
      terminalId: "t",
    })
    const tab = "terminal:t"
    const loose = "~general/one"
    const spun = [
      opened,
      placesActions.tabSpunOff({ project: "p", tab, into: loose }),
    ].reduce(placesReducer, undefined as unknown as PlacesState)
    const parked = placesReducer(spun, placesActions.tabParked({ project: loose, tab }))
    for (const from of [spun, parked]) {
      const state = placesReducer(from, opened)
      expect(state.projects.p?.tabs.map((each) => each.id)).toEqual([tab])
      expect(state.projects[loose]?.tabs).toEqual([])
      expect(state.parking.parked).toEqual([])
    }
  })
})

describe("browsers agents can reach", () => {
  it("publishes parked browsers with the strip's, under their own tab ids", () => {
    let state = placesReducer(
      undefined,
      placesActions.projectShown({ project: "p", draftId: "d" }),
    )
    state = placesReducer(
      state,
      placesActions.browserOpened({ project: "p", url: "https://a.test" }),
    )
    state = placesReducer(
      state,
      placesActions.browserOpened({ project: "p", url: "https://b.test" }),
    )
    const [first, second] = state.projects.p?.tabs ?? []
    if (!first || !second) throw new Error("two browsers expected")
    state = placesReducer(state, placesActions.tabParked({ project: "p", tab: first.id }))
    const parking = parkingIn(state.parking, "p")
    expect(
      heldBrowsers(state.projects.p?.tabs ?? [], parking, first.id).map((each) => [
        each.id,
        each.front,
      ]),
    ).toEqual([
      [second.id, false],
      [first.id, true],
    ])
  })
})

describe("closing a Recents row", () => {
  const twoSpaces = () => {
    let state = placesReducer(
      undefined,
      placesActions.splitToTab({
        kind: "chat",
        project: "~general/a",
        lead: false,
        sessionId: "a",
      }),
    )
    state = placesReducer(
      state,
      placesActions.splitToTab({
        kind: "chat",
        project: "~general/b",
        lead: false,
        sessionId: "b",
      }),
    )
    return placesReducer(
      state,
      placesActions.projectShown({ project: "p", draftId: "d" }),
    )
  }

  it("keeps the shown place when the row is not shown", () => {
    const state = placesReducer(
      twoSpaces(),
      placesActions.spaceClosed({ space: "~general/a" }),
    )
    expect(state.shown).toEqual({ kind: "project", project: "p" })
    expect(spacesOf(state.projects, state.parking)).toEqual(["~general/b"])
  })

  it("moves to the next row when the shown row closes", () => {
    let state = placesReducer(
      twoSpaces(),
      placesActions.projectShown({ project: "~general/a", draftId: "d" }),
    )
    state = placesReducer(state, placesActions.spaceClosed({ space: "~general/a" }))
    expect(state.shown).toEqual({ kind: "project", project: "~general/b" })
  })
})
