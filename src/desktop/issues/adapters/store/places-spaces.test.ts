import { describe, expect, it } from "vitest"
import type { Action } from "@reduxjs/toolkit"
import { checkReachable } from "../../../model/check-reachable"
import { generalSpaceOf } from "../../model/general-tabs"
import { leadTab, type NewTabChoice } from "../../model/project-tabs"
import { appSpaceOf, librarySpace, mayOpen } from "../../model/space"
import {
  placesActions,
  placesReducer,
  projectsGone,
  tabsOf,
  type PlacesState,
} from "./places-slice"
import { drawnConversation } from "./project-tabs-root"

const project = "desktop"
const loose = generalSpaceOf("one")
const app = appSpaceOf("notes")
const spaces = [project, loose, librarySpace, app]
const draftId = "draft"

const choices: readonly NewTabChoice[] = [
  { kind: "tasks" },
  { kind: "chats" },
  { kind: "artifacts" },
  { kind: "chat", sessionId: "s" },
  { kind: "terminal", terminalId: "t" },
  { kind: "browser", url: "https://a.test" },
]

const openers = (space: string): readonly Action[] => [
  placesActions.newTabAdded({ project: space }),
  placesActions.browserOpened({ project: space, url: "https://a.test" }),
  placesActions.pageAdded({ project: space, url: "https://b.test", private: false }),
  placesActions.historyOpened({ project: space }),
  placesActions.taskOpened({ project: space, issueId: "i" }),
  placesActions.taskTabOpened({ project: space, issueId: "i" }),
]

const answers = [
  placesActions.appOpeningsAnswered({ appId: "notes", opens: [] }),
  placesActions.appOpeningsAnswered({ appId: "notes", opens: ["browser"] }),
  placesActions.appOpeningsAnswered({ appId: "notes", opens: ["chat"] }),
]

interface World {
  readonly places: PlacesState
  readonly strayed: boolean
  readonly refusedMoved: boolean
}

type Reduce = (state: PlacesState, action: Action) => PlacesState

const tabCount = (places: PlacesState) =>
  Object.values(places.projects).reduce((sum, { tabs }) => sum + tabs.length, 0) +
  places.parking.parked.length

function actionsIn(space: string, most: number) {
  return ({ places }: World): readonly Action[] => {
    const all = spaces.flatMap((each) =>
      tabsOf(places, each).tabs.map((tab) => ({ space: each, tab })),
    )
    const elsewhere = space === project ? librarySpace : project
    return [
      ...(tabCount(places) < most
        ? [
            ...openers(space),
            placesActions.browserOpened({ project, url: "https://p.test" }),
          ]
        : []),
      ...answers,
      ...all.flatMap(({ space: home, tab }) => [
        placesActions.tabSelected({ project: home, tab: tab.id, draftId }),
        placesActions.tabClosed({ project: home, tab: tab.id, draftId }),
        placesActions.tabParked({ project: home, tab: tab.id }),
        ...(tab.kind === "new"
          ? choices.map((choice) =>
              placesActions.newTabChosen({ project: home, tab: tab.id, choice, draftId }),
            )
          : []),
      ]),
      placesActions.spaceMerged({ from: elsewhere, into: space }),
      placesActions.spaceMerged({ from: space, into: elsewhere }),
      ...places.parking.parked.flatMap(({ key }) => [
        placesActions.parkedShown({ key }),
        placesActions.parkedUnparked({ project: space, key, draftId }),
      ]),
    ]
  }
}

function stepWith(reduce: Reduce) {
  return (world: World, action: Action): World => {
    const before = world.places
    const after = reduce(before, action)
    const strayed = spaces.some((space) => {
      const held = new Set(tabsOf(before, space).tabs.map((tab) => tab.id))
      return tabsOf(after, space).tabs.some(
        (tab) => !held.has(tab.id) && !mayOpen(space, tab.kind, before.apps),
      )
    })
    const settled = { ...after, parking: { ...after.parking, front: null } }
    const same =
      after.projects === before.projects &&
      after.shown === before.shown &&
      after.opened === before.opened &&
      settled.parking.parked === before.parking.parked
    return { places: after, strayed, refusedMoved: refused(before, action) && !same }
  }
}

function refused(places: PlacesState, action: Action): boolean {
  const kind = placesActions.newTabAdded.match(action)
    ? "new"
    : placesActions.browserOpened.match(action) || placesActions.pageAdded.match(action)
      ? "browser"
      : placesActions.historyOpened.match(action)
        ? "history"
        : placesActions.taskOpened.match(action)
          ? "tasks"
          : placesActions.taskTabOpened.match(action)
            ? "task"
            : placesActions.newTabChosen.match(action) &&
                action.payload.choice.kind !== "lead"
              ? action.payload.choice.kind
              : null
  if (kind === null) return false
  const { project: space } = (action as Action & { payload: { project: string } }).payload
  const arrives = !tabsOf(places, space).tabs.some((tab) => tab.kind === kind)
  return arrives && !mayOpen(space, kind, places.apps)
}

function start(): PlacesState {
  return spaces.reduce(
    (state, each) =>
      placesReducer(state, placesActions.projectShown({ project: each, draftId })),
    placesReducer(undefined, { type: "@@init" }),
  )
}

function explore(space: string, reduce: Reduce) {
  return checkReachable<World, Action>({
    initial: { places: start(), strayed: false, refusedMoved: false },
    actions: actionsIn(space, 2),
    step: stepWith(reduce),
    key: ({ places, ...flags }) => {
      const names = new Map<string, number>()
      const text = JSON.stringify([places.projects, places.parking, places.shown])
      return JSON.stringify([
        text.replace(/(web|new):\d+/g, (id) => {
          if (!names.has(id)) names.set(id, names.size)
          return `${id.split(":")[0]}#${names.get(id)}`
        }),
        places.apps,
        flags,
      ])
    },
    maxStates: 60_000,
    invariants: [
      { name: "only what may open arrives", check: (world) => !world.strayed },
      { name: "a refused step changes nothing", check: (world) => !world.refusedMoved },
      {
        name: "no tab twice in a Space",
        check: ({ places }) =>
          spaces.every((each) => {
            const { tabs } = tabsOf(places, each)
            return new Set(tabs.map((tab) => tab.id)).size === tabs.length
          }),
      },
      {
        name: "the front is open or the home",
        check: ({ places }) =>
          spaces.every((each) => {
            const { tabs, front } = tabsOf(places, each)
            return front === leadTab || tabs.some((tab) => tab.id === front)
          }),
      },
    ],
  })
}

describe("[SPACE-002|property] [SPACE-003|property] every Space on one tab model", () => {
  it.each(spaces)("holds in every state reached in %s", (space) => {
    const result = explore(space, placesReducer)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(50)
  })

  it("catches a store that forgets what an app was allowed", () => {
    const lax: Reduce = (state, action) => ({
      ...placesReducer({ ...state, apps: { notes: ["browser", "terminal"] } }, action),
      apps: state.apps,
    })
    expect(explore(app, lax).violation?.invariant).toBe("only what may open arrives")
  })

  it("catches a refusal that still uses up a tab number", () => {
    const counting: Reduce = (state, action) => {
      const next = placesReducer(state, action)
      return next === state ? { ...state, opened: state.opened + 1 } : next
    }
    expect(explore(librarySpace, counting).violation?.invariant).toBe(
      "a refused step changes nothing",
    )
  })
})

describe("[SPACE-003|property] refused moves", () => {
  const reduce = (state: PlacesState, ...actions: readonly Action[]) =>
    actions.reduce(placesReducer, state)

  it("leaves a parked tab on its pill when the Space it is dropped on refuses it", () => {
    const parked = reduce(
      start(),
      placesActions.browserOpened({ project, url: "https://p.test" }),
      placesActions.tabParked({ project, tab: "web:1" }),
    )
    const { key } = parked.parking.parked[0]
    const drop = placesActions.parkedUnparked({ project: app, key, draftId })
    expect(reduce(parked, drop)).toBe(parked)
    const allowed = reduce(
      parked,
      placesActions.appOpeningsAnswered({ appId: "notes", opens: ["browser"] }),
      drop,
    )
    expect(allowed.parking.parked).toEqual([])
    expect(tabsOf(allowed, app).tabs.map((tab) => tab.id)).toEqual(["web:1"])
  })

  it("moves the tabs a Space takes and leaves the others with their front", () => {
    const mixed = reduce(
      start(),
      placesActions.browserOpened({ project, url: "https://p.test" }),
      placesActions.taskOpened({ project, issueId: "i" }),
    )
    const after = reduce(
      mixed,
      placesActions.spaceMerged({ from: project, into: librarySpace }),
    )
    expect(tabsOf(after, project)).toEqual({
      tabs: [{ kind: "tasks", id: "tasks", page: "i" }],
      front: "tasks",
    })
    expect(tabsOf(after, librarySpace)).toMatchObject({ front: "web:1" })
  })
})

describe("[SPACE-004|property] answers about an app", () => {
  it("uses the later answer and closes no tab", () => {
    const answered = (opens: readonly ("browser" | "chat")[]) =>
      placesActions.appOpeningsAnswered({ appId: "notes", opens })
    const open = [
      answered(["browser"]),
      placesActions.browserOpened({ project: app, url: "https://a.test" }),
      answered([]),
    ].reduce<PlacesState>(placesReducer, start())
    expect(tabsOf(open, app).tabs).toHaveLength(1)
    const again = placesReducer(
      open,
      placesActions.browserOpened({ project: app, url: "https://b.test" }),
    )
    expect(again).toBe(open)
  })
})

describe("[SPACE-001|property] homes in the store", () => {
  it("draws no chat for the Library's or an app's own page", () => {
    const at = (space: string) =>
      drawnConversation(
        placesReducer(start(), placesActions.projectShown({ project: space, draftId })),
      )
    expect(at(project)).toEqual({ kind: "lead", project })
    expect(at(librarySpace)).toBeNull()
    expect(at(app)).toBeNull()
  })

  it("keeps the Library and apps when projects go away", () => {
    const after = projectsGone(start(), new Set())
    expect(Object.keys(after.projects)).toEqual([loose, librarySpace, app])
  })
})
