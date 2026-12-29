import { describe, expect, it } from "vitest"
import type { Action } from "@reduxjs/toolkit"
import { checkReachable } from "../../../model/check-reachable"
import { generalSpaceOf } from "../../model/general-tabs"
import { leadTab, type ArrivingTab, type NewTabChoice } from "../../model/project-tabs"
import { appSpaceOf, appWasAllowed, librarySpace, mayOpen } from "../../model/space"
import {
  followed,
  frontsUnheld,
  placesActions,
  placesReducer,
  projectsGone,
  shownTab,
  tabsOf,
  type PlacesState,
} from "./places-slice"
import { channelOfDraft, drawnConversation } from "./project-tabs-root"
import {
  askInNewChat,
  newChatInNewTab,
  newChatTab,
  parkSpace,
  showProject,
} from "./project-tabs-commands"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { fakeSource, settle, testIndex, testStore } from "../../../workspace/testing"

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
  placesActions.bookmarksOpened({ project: space }),
  placesActions.taskOpened({ project: space, issueId: "i" }),
  placesActions.taskTabOpened({ project: space, issueId: "i" }),
  placesActions.newTaskAsked(),
  placesActions.splitToTab({ kind: "chat", project: space, lead: false, sessionId: "s" }),
]

const answers = [
  placesActions.appOpeningsAnswered({ appId: "notes", opens: [] }),
  placesActions.appOpeningsAnswered({ appId: "notes", opens: ["browser"] }),
  placesActions.appOpeningsAnswered({ appId: "notes", opens: ["chat"] }),
]

const asked = (tab: ArrivingTab, front: boolean) =>
  placesActions.appTabOpened({ appId: "notes", tab, front, draftId })

const page = { kind: "page", url: "https://a.test" } as const
const chat = { kind: "chat", sessionId: "s" } as const

const appOpeners = [
  asked(page, true),
  asked(page, false),
  asked(chat, true),
  asked(chat, false),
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
            ...(space === app ? appOpeners : []),
            placesActions.browserOpened({ project, url: "https://p.test" }),
          ]
        : []),
      ...(space === app ? [...answers, placesActions.appClosed({ appId: "notes" })] : []),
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
      placesActions.projectShown({ project: space, draftId }),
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
      const parked = before.parking.parked.filter((each) => each.project === space)
      const held = new Set(
        [...tabsOf(before, space).tabs, ...parked.map(({ tab }) => tab)].map(
          (tab) => tab.id,
        ),
      )
      return tabsOf(after, space).tabs.some(
        (tab) => !held.has(tab.id) && !mayOpen(space, tab.kind, before),
      )
    })
    return {
      places: after,
      strayed,
      refusedMoved: refused(before, action) && after !== before,
    }
  }
}

function refused(places: PlacesState, action: Action): boolean {
  if (placesActions.appTabOpened.match(action)) {
    const { tab } = action.payload
    const arrives = !tabsOf(places, app).tabs.some((each) =>
      tab.kind === "page"
        ? each.kind === "browser" && each.url === tab.url
        : tab.kind === "chat" && each.kind === "chat" && each.sessionId === tab.sessionId,
    )
    const kind = tab.kind === "page" ? "browser" : tab.kind
    return arrives && !appWasAllowed("notes", kind, places.apps)
  }
  if (placesActions.spaceMerged.match(action)) {
    const { from, into } = action.payload
    const { tabs } = tabsOf(places, from)
    return tabs.length > 0 && tabs.every((tab) => !mayOpen(into, tab.kind, places))
  }
  if (placesActions.parkedUnparked.match(action)) {
    const at = places.parking.parked.find(({ key }) => key === action.payload.key)
    if (!at) return false
    const stays = at.tab.kind === "chat" || at.tab.kind === "terminal"
    const into = stays ? at.project : action.payload.project
    const held = tabsOf(places, into).tabs.some(({ id }) => id === at.tab.id)
    return !held && into !== at.project && !mayOpen(into, at.tab.kind, places)
  }
  const kind = placesActions.newTabAdded.match(action)
    ? "new"
    : placesActions.browserOpened.match(action) || placesActions.pageAdded.match(action)
      ? "browser"
      : placesActions.historyOpened.match(action)
        ? "history"
        : placesActions.bookmarksOpened.match(action)
          ? "bookmarks"
          : placesActions.taskOpened.match(action)
            ? "tasks"
            : placesActions.taskTabOpened.match(action)
              ? "task"
              : placesActions.newTabChosen.match(action) &&
                  action.payload.choice.kind !== "lead"
                ? action.payload.choice.kind
                : placesActions.splitToTab.match(action)
                  ? "chat"
                  : null
  if (kind === null) return false
  const space = (action as Action & { payload: { project: string } }).payload.project
  const arrives = !tabsOf(places, space).tabs.some((tab) => tab.kind === kind)
  return arrives && !mayOpen(space, kind, places)
}

const ownChats = placesActions.appsListed({
  apps: [{ appId: "notes", project: "notes-project", keepsChats: true }],
})

function start(first: Action = { type: "@@init" }): PlacesState {
  return spaces.reduce(
    (state, each) =>
      placesReducer(state, placesActions.projectShown({ project: each, draftId })),
    placesReducer(undefined, first),
  )
}

function explore(space: string, reduce: Reduce, first?: Action) {
  return checkReachable<World, Action>({
    initial: { places: start(first), strayed: false, refusedMoved: false },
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
      { name: "a chat has one tab in the window", check: chatOnce },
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

const chatOnce = ({ places }: World) => {
  const chats = spaces
    .flatMap((each) => tabsOf(places, each).tabs)
    .concat(places.parking.parked.map(({ tab }) => tab))
    .filter(({ kind }) => kind === "chat")
  return new Set(chats.map(({ id }) => id)).size === chats.length
}

describe("[SPACE-002|property] [SPACE-003|property] every Space on one tab model", () => {
  it.each(spaces)(
    "holds in every state reached in %s",
    (space) => {
      const result = explore(space, placesReducer)
      expect(result.violation).toBeUndefined()
      expect(result.truncated).toBe(false)
      expect(result.visited).toBeGreaterThan(1_000)
    },
    20_000,
  )

  it("[SPACE-006|property] holds in every state of an app that keeps chats", () => {
    const result = explore(app, placesReducer, ownChats)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1_000)
  }, 20_000)

  it("catches a store that forgets what an app was allowed", () => {
    const lax: Reduce = (state, action) => {
      const given = { ...state, apps: { notes: ["browser", "terminal"] as const } }
      const next = placesReducer(given, action)
      return next === given ? state : { ...next, apps: state.apps }
    }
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
    const showing = reduce(parked, placesActions.parkedShown({ key }))
    expect(reduce(showing, drop)).toBe(showing)
    const allowed = reduce(
      parked,
      placesActions.appOpeningsAnswered({ appId: "notes", opens: ["browser"] }),
      drop,
    )
    expect(allowed.parking.parked).toEqual([])
    expect(tabsOf(allowed, app).tabs.map((tab) => tab.id)).toEqual(["web:1"])
  })

  it("keeps a parked page on screen through a refused step and a new answer", () => {
    const showing = reduce(
      start(),
      placesActions.browserOpened({ project: librarySpace, url: "https://p.test" }),
      placesActions.tabParked({ project: librarySpace, tab: "web:1" }),
      placesActions.parkedShown({ key: `${librarySpace}/web:1` }),
    )
    expect(shownTab(showing)?.parked?.tab.id).toBe("web:1")
    for (const refusal of [
      placesActions.taskOpened({ project: librarySpace, issueId: "i" }),
      placesActions.splitToTab({
        kind: "terminal",
        project: librarySpace,
        terminalId: "t",
      }),
    ])
      expect(reduce(showing, refusal)).toBe(showing)
    const answered = reduce(
      showing,
      placesActions.appOpeningsAnswered({ appId: "notes", opens: ["chat"] }),
    )
    expect(shownTab(answered)?.parked?.tab.id).toBe("web:1")
    const closed = reduce(answered, placesActions.appClosed({ appId: "notes" }))
    expect(closed.apps).toEqual({})
    expect(shownTab(closed)?.parked?.tab.id).toBe("web:1")
  })

  it("keeps a parked page on screen when no tab may move in", () => {
    const showing = reduce(
      start(),
      placesActions.newTabAdded({ project }),
      placesActions.newTabChosen({
        project,
        tab: "new:1",
        choice: { kind: "terminal", terminalId: "t" },
        draftId,
      }),
      placesActions.browserOpened({ project: librarySpace, url: "https://p.test" }),
      placesActions.tabParked({ project: librarySpace, tab: "web:3" }),
      placesActions.parkedShown({ key: `${librarySpace}/web:3` }),
    )
    expect(shownTab(showing)?.parked?.tab.id).toBe("web:3")
    const [terminal] = tabsOf(showing, project).tabs
    expect(terminal.kind).toBe("terminal")
    for (const refusal of [
      placesActions.spaceMerged({ from: project, into: librarySpace }),
      placesActions.tabSpunOff({ project, tab: terminal.id, into: librarySpace }),
    ])
      expect(reduce(showing, refusal)).toBe(showing)
  })

  it("stays where it is when what has focus may not open there", () => {
    const at = { kind: "chat", project: app, lead: false, sessionId: "s" } as const
    const state = start()
    expect(followed(state, at)).toBe(state)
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

  it("shows the home, not the last tab, when the home is in front", () => {
    const atHome = [
      placesActions.historyOpened({ project: librarySpace }),
      placesActions.browserOpened({ project: librarySpace, url: "https://p.test" }),
      placesActions.leadShown({ project: librarySpace, draftId }),
    ].reduce<PlacesState>(placesReducer, start())
    expect(tabsOf(atHome, librarySpace).tabs).toHaveLength(2)
    expect(shownTab(atHome)).toMatchObject({ key: `${librarySpace}/lead`, tab: null })
    expect(frontsUnheld(atHome, new Map([["web:1", `${project}/lead`]]))).toBe(atHome)
  })

  it("keeps the Library and apps when projects go away", () => {
    const after = projectsGone(start(), new Set())
    expect(Object.keys(after.projects)).toEqual([loose, librarySpace, app])
  })
})

describe("[SPACE-003|property] a new chat in a Space", () => {
  async function shownIn(space: string) {
    const store = testStore(fakeSource(testIndex()))
    await store.dispatch(loadWorkspace())
    await settle()
    store.dispatch(showProject(space))
    return store
  }

  it("starts none where chats may not open", async () => {
    const store = await shownIn(app)
    store.dispatch(
      placesActions.appOpeningsAnswered({ appId: "notes", opens: ["browser"] }),
    )
    store.dispatch(placesActions.newTabAdded({ project: app }))
    const before = store.getState()
    const { front } = tabsOf(before.issues.places, app)
    store.dispatch(newChatTab(app))
    store.dispatch(askInNewChat(app, "hello", front))
    store.dispatch(askInNewChat(app, "hello"))
    store.dispatch(newChatInNewTab(app, front))
    expect(store.getState()).toBe(before)
  })

  it("opens it as a tab in the Library", async () => {
    const store = await shownIn(librarySpace)
    store.dispatch(newChatTab(librarySpace))
    const { places } = store.getState().issues
    expect(places.shown).toEqual({ kind: "project", project: librarySpace })
    expect(shownTab(places)?.tab?.kind).toBe("chat")
  })

  it.each([
    ["New chat", newChatInNewTab],
    ["an ask", (space: string, tab: string) => askInNewChat(space, "hello", tab)],
  ])("puts the chat of %s in the Library's own New tab", async (_, start) => {
    const store = await shownIn(librarySpace)
    store.dispatch(placesActions.newTabAdded({ project: librarySpace }))
    const { front } = tabsOf(store.getState().issues.places, librarySpace)
    store.dispatch(start(librarySpace, front))
    await settle()
    const { places } = store.getState().issues
    expect(places.shown).toEqual({ kind: "project", project: librarySpace })
    expect(tabsOf(places, librarySpace).tabs.map(({ kind }) => kind)).toEqual(["chat"])
    expect(shownTab(places)?.tab?.kind).toBe("chat")
  })

  it("parks nothing of its own when the tabs dropped on it are refused", async () => {
    const store = await shownIn(app)
    const sessionId = Object.keys(store.getState().workspace.sessions)[0]
    const answer = (opens: readonly "chat"[]) =>
      store.dispatch(placesActions.appOpeningsAnswered({ appId: "notes", opens }))
    answer(["chat"])
    store.dispatch(asked(chat, true))
    store.dispatch(showProject(loose))
    store.dispatch(placesActions.newTabAdded({ project: loose }))
    const { front } = tabsOf(store.getState().issues.places, loose)
    const choice = { kind: "chat", sessionId } as const
    store.dispatch(
      placesActions.newTabChosen({ project: loose, tab: front, choice, draftId }),
    )
    answer([])
    const before = store.getState().issues.places
    expect(tabsOf(before, app).tabs).toHaveLength(1)
    expect(tabsOf(before, loose).tabs).toHaveLength(1)
    store.dispatch(parkSpace(loose, app))
    expect(store.getState().issues.places).toBe(before)
  })

  it("keeps the Library's front tab when an app opens beside it", async () => {
    const store = await shownIn(librarySpace)
    store.dispatch(placesActions.historyOpened({ project: librarySpace }))
    store.dispatch(
      workspaceActions.openApp({
        app: { appId: "notes", view: "main" },
        room: { width: 1400, height: 900, spare: 240 },
        draftId,
      }),
    )
    expect(tabsOf(store.getState().issues.places, librarySpace).front).toBe("history")
  })
})

describe("[SPACE-005|property] where a new chat is filed", () => {
  it.each([loose, librarySpace])(
    "files a chat asked in %s with no project",
    async (at) => {
      const index = testIndex()
      const source = fakeSource({
        ...index,
        channels: [
          ...index.channels,
          {
            id: "gateway-conversations",
            name: "No project",
            sectionId: "labs",
            private: false,
            topic: "",
          },
        ],
      })
      const store = testStore(source)
      await store.dispatch(loadWorkspace())
      await settle()
      store.dispatch(showProject("gateway"))
      store.dispatch(showProject(at))
      store.dispatch(placesActions.newTabAdded({ project: at }))
      const { front } = tabsOf(store.getState().issues.places, at)
      store.dispatch(askInNewChat(at, "hello", front))
      await settle()
      const sent = source.calls.filter(([method]) => method === "send")
      expect(sent).toHaveLength(1)
      expect(sent[0][1]).toMatchObject({ start: { channelId: "gateway-conversations" } })
    },
  )

  it("makes a chat again on the computer it was started on", () => {
    const sessionId = "gw:box:s-1"
    const opened = [
      placesActions.newTabAdded({ project: librarySpace }),
      placesActions.newTabChosen({
        project: librarySpace,
        tab: "new:1",
        choice: { kind: "chat", sessionId },
        draftId,
      }),
    ].reduce<PlacesState>(placesReducer, start())
    const drawn = drawnConversation(opened)
    expect(drawn).toEqual({ kind: "chat", project: librarySpace, sessionId })
    expect(channelOfDraft(opened, librarySpace, sessionId)).toBe(
      "gw:box:gateway-conversations",
    )
    expect(channelOfDraft(opened, librarySpace, "s-1")).toBe("gateway-conversations")
    expect(channelOfDraft(opened, project, sessionId)).toBe(project)
  })
})
