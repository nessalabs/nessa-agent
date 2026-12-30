import { describe, expect, it } from "vitest"
import type { ShortcutCommand } from "../ui/workspace-frame"
import {
  initialSidebarView,
  nextSidebarView,
  pageKey,
  pageOpening,
  pageStanding,
  sidebarPlaces,
  type PageKeyRole,
  type SidebarViewEvent,
  type SidebarViewState,
} from "./sidebar-view"

const chats = [
  null,
  { kind: "issue", id: "a" },
  { kind: "issue", id: "b" },
  { kind: "project", id: "a" },
  { kind: "project", id: "a", gatewayId: "guest:k.1" },
] as const
const apps = ["student-workspace", "notes"] as const
const published = { where: "published" } as const
const tripPage = { page: "trip" } as const
const states: SidebarViewState[] = [
  ...(["tasks", "places"] as const).flatMap((view) =>
    sidebarPlaces.map((place) => ({ view, place: place.id, shared: null, appId: null })),
  ),
  ...sidebarPlaces.flatMap((place) =>
    chats.map((shared) => ({
      view: "shared" as const,
      place: place.id,
      shared,
      appId: null,
    })),
  ),
  ...sidebarPlaces.flatMap((place) =>
    [undefined, published, tripPage].map((library) => ({
      view: "library" as const,
      place: place.id,
      shared: null,
      appId: null,
      ...(library ? { library } : {}),
    })),
  ),
  ...sidebarPlaces.flatMap((place) =>
    apps.map((appId) => ({
      view: "app" as const,
      place: place.id,
      shared: null,
      appId,
    })),
  ),
]
const events: SidebarViewEvent[] = [
  { type: "flip" },
  { type: "workspaceMoved" },
  ...sidebarPlaces.map((place) => ({ type: "pick" as const, place: place.id })),
  ...chats.map((open) => ({ type: "showShared" as const, open })),
  { type: "showLibrary" },
  { type: "showLibrary", at: published },
  { type: "showLibrary", at: tripPage },
  ...apps.map((appId) => ({ type: "showApp" as const, appId })),
  { type: "closeApp" },
  ...apps.map((appId) => ({ type: "appRemoved" as const, appId })),
]

function reachable(): SidebarViewState[] {
  const key = (state: SidebarViewState) =>
    `${state.view}/${state.place}/${JSON.stringify(state.shared)}/${state.appId ?? ""}/${JSON.stringify(state.library)}`
  const seen = new Map([[key(initialSidebarView), initialSidebarView]])
  const queue = [initialSidebarView]
  while (queue.length) {
    const state = queue.shift()!
    for (const event of events) {
      const next = nextSidebarView(state, event)
      if (!seen.has(key(next))) {
        seen.set(key(next), next)
        queue.push(next)
      }
    }
  }
  return [...seen.values()]
}

describe("the sidebar's view, every state by every event", () => {
  it("opens on Tasks", () => {
    expect(initialSidebarView.view).toBe("tasks")
  })

  it("reaches every state, and only the declared ones", () => {
    expect(reachable()).toHaveLength(states.length)
  })

  for (const state of states)
    describe(`from ${state.view} on ${state.place} with ${JSON.stringify(state.shared)} app=${state.appId ?? "none"}`, () => {
      it("the mark flips the view and keeps the place", () => {
        const next = nextSidebarView(state, { type: "flip" })
        expect(next.view).toBe(state.view === "places" ? "tasks" : "places")
        expect(next.place).toBe(state.place)
        expect(next.shared).toBeNull()
        expect(next.appId).toBeNull()
        if (state.view === "tasks" || state.view === "places")
          expect(nextSidebarView(next, { type: "flip" })).toEqual(state)
      })

      it("the workspace moving shows Tasks, keeping the place", () => {
        const next = nextSidebarView(state, { type: "workspaceMoved" })
        expect(next).toEqual({
          view: "tasks",
          place: state.place,
          shared: null,
          appId: null,
        })
        if (state.view === "tasks") expect(next).toBe(state)
      })

      for (const place of sidebarPlaces)
        it(`picking ${place.name} shows it in Places`, () => {
          const next = nextSidebarView(state, { type: "pick", place: place.id })
          expect(next).toEqual({
            view: "places",
            place: place.id,
            shared: null,
            appId: null,
          })
          if (state.view === "places" && state.place === place.id)
            expect(next).toBe(state)
        })

      it("the Library's row opens the Library, keeping the place", () => {
        const next = nextSidebarView(state, { type: "showLibrary" })
        if (state.view === "library" && state.library?.page === undefined)
          expect(next).toBe(state)
        else
          expect(next).toEqual({
            view: "library",
            place: state.place,
            shared: null,
            appId: null,
          })
      })

      it("[LIBACT-008|test|opened-from-elsewhere] an opening lasts for its own visit", () => {
        const at = { where: "published" } as const
        const opened = nextSidebarView(state, { type: "showLibrary", at })
        expect(opened.library).toBe(at)
        const left = nextSidebarView(opened, { type: "workspaceMoved" })
        expect(nextSidebarView(left, { type: "showLibrary" }).library).toBeUndefined()
      })

      it("[PAGEUI-008|test|settings-place] a page's settings open in the Library and lead back to it", () => {
        const next = nextSidebarView(state, { type: "showLibrary", at: tripPage })
        expect(next).toEqual({
          view: "library",
          place: state.place,
          shared: null,
          appId: null,
          library: tripPage,
        })
        expect(nextSidebarView(next, { type: "showLibrary" })).not.toHaveProperty(
          "library",
        )
      })

      for (const appId of apps)
        it(`showApp opens ${appId}, keeping the place`, () => {
          const next = nextSidebarView(state, { type: "showApp", appId })
          expect(next).toEqual({
            view: "app",
            place: state.place,
            shared: null,
            appId,
          })
          if (state.view === "app" && state.appId === appId) expect(next).toBe(state)
        })

      it("closeApp returns to Tasks only from an open app", () => {
        const next = nextSidebarView(state, { type: "closeApp" })
        if (state.view === "app") {
          expect(next).toEqual({
            view: "tasks",
            place: state.place,
            shared: null,
            appId: null,
          })
        } else {
          expect(next).toBe(state)
        }
      })

      for (const appId of apps)
        it(`appRemoved(${appId}) closes only if that app is open`, () => {
          const next = nextSidebarView(state, { type: "appRemoved", appId })
          if (state.view === "app" && state.appId === appId) {
            expect(next).toEqual({
              view: "tasks",
              place: state.place,
              shared: null,
              appId: null,
            })
          } else {
            expect(next).toBe(state)
          }
        })

      for (const open of chats)
        it(`Shared with you opens ${JSON.stringify(open) ?? "its list"}`, () => {
          const next = nextSidebarView(state, { type: "showShared", open })
          expect(next).toEqual({
            view: "shared",
            place: state.place,
            shared: open,
            appId: null,
          })
          if (
            state.view !== "shared" ||
            JSON.stringify(state.shared) !== JSON.stringify(open)
          )
            return
          expect(next).toBe(state)
          const copy = open === null ? null : { ...open }
          expect(nextSidebarView(state, { type: "showShared", open: copy })).toBe(state)
        })
    })
})

describe("what a window key does while a page shows", () => {
  const expected = {
    toggleSidebar: "acts",
    goBack: "acts",
    goForward: "acts",
    togglePanel: "declined",
    toggleSessionList: "declined",
    switcher: "asks",
    openBeside: "asks",
    newSession: "leaves",
    newSessionBeside: "leaves",
    newTerminal: "leaves",
    splitRight: "leaves",
    splitDown: "leaves",
    closePane: "leaves",
    search: "leaves",
    focusPane1: "leaves",
    focusPane2: "leaves",
    focusPane3: "leaves",
    focusPane4: "leaves",
    focusPrevious: "leaves",
    focusNext: "leaves",
    moveLeft: "leaves",
    moveRight: "leaves",
    moveUp: "leaves",
    moveDown: "leaves",
    showOverview: "leaves",
    toggleChatDetails: "leaves",
  } as const satisfies Record<ShortcutCommand, PageKeyRole>
  const withList = { sessionList: true }

  for (const [command, role] of Object.entries(expected))
    it(`${command} ${role}`, () => {
      expect(pageKey(command, withList)).toBe(role)
    })

  it("an unknown name, or one off Object's prototype, acts on the chats", () => {
    expect(pageKey("constructor", withList)).toBe("leaves")
    expect(pageKey("toString", withList)).toBe("leaves")
  })

  it("search only asks where no session list shows, since there it opens the switcher", () => {
    expect(pageKey("search", { sessionList: false })).toBe("asks")
    expect(pageKey("search", withList)).toBe("leaves")
  })

  it("only the sidebar's key and the ways back and forward act on a page as they do anywhere", () => {
    expect(Object.entries(expected).filter(([, role]) => role === "acts")).toEqual([
      ["toggleSidebar", "acts"],
      ["goBack", "acts"],
      ["goForward", "acts"],
    ])
  })
})

it("[WINDOWTRAIL-002|test|app-taken-out] calls an app's page gone once the app is, and no other page", () => {
  const app = pageOpening({ ...initialSidebarView, view: "app", appId: "board" })!
  expect(pageStanding(app, ["board"])).toBe("away")
  expect(pageStanding(app, [])).toBe("gone")
  expect(pageStanding(app, undefined)).toBe("away")
  const library = pageOpening({ ...initialSidebarView, view: "library" })!
  expect(pageStanding(library, [])).toBe("away")
})
