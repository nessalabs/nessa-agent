import { describe, expect, it } from "vitest"
import {
  followWorkspace,
  loadWorkspace,
} from "../../../workspace/adapters/store/commands"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { fakeSource, settle, summary, testStore } from "../../../workspace/testing"
import { leadTab } from "../../model/project-tabs"
import { listedApps, placesEnded } from "../../model/app-places"
import { appSpaceOf } from "../../model/space"
import { openAppTab, openAppTabOnceListed, type AppTabAsked } from "./app-tabs-commands"
import { placesActions, selectHeldApps, tabsOf, type PlacesState } from "./places-slice"
import { selectTab, showProject } from "./project-tabs-commands"

const app = appSpaceOf("notes")
const url = "https://a.test/"
const ask = (over: Partial<AppTabAsked> = {}): AppTabAsked => ({
  appId: "notes",
  tab: { kind: "page", url },
  opens: ["page", "chat"],
  inView: "home",
  ...over,
})

async function window() {
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  await settle()
  const places = () =>
    (store.getState() as unknown as { issues: { places: PlacesState } }).issues.places
  const session = Object.keys(store.getState().workspace.sessions)[0] ?? ""
  return { store, places, session }
}

describe("[APPTAB-004|unit|opens-in-the-apps-place] a tab an app was allowed", () => {
  it("opens beside the app's page, in front of it, once", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    expect(store.dispatch(openAppTab(ask()))).toBe(true)
    store.dispatch(showProject(app))
    store.dispatch(placesActions.leadShown({ project: app, draftId: "d" }))
    store.dispatch(openAppTab(ask()))
    const { tabs, front } = tabsOf(places(), app)
    expect(tabs).toHaveLength(1)
    expect(tabs[0]).toMatchObject({ kind: "browser", url })
    expect(front).toBe(tabs[0]?.id)
    expect(places().shown).toEqual({ kind: "project", project: app })
  })

  it("shows the app's own chat there and keeps it there", async () => {
    const { store, places, session } = await window()
    store.dispatch(showProject(app))
    const chat = { kind: "chat", conversationId: session } as const
    expect(store.dispatch(openAppTab(ask({ tab: chat })))).toBe(true)
    expect(places().shown).toEqual({ kind: "project", project: app })
    expect(tabsOf(places(), app).front).toBe(`chat:${session}`)
    const pane = store.getState().workspace.panes
    expect(pane && JSON.stringify(pane)).toContain(session)
    store.dispatch(workspaceActions.focusPane({ pane: pane?.focused ?? 0 }))
    expect(places().shown).toEqual({ kind: "project", project: app })
    store.dispatch(selectTab(app, leadTab))
    expect(places().shown).toEqual({ kind: "project", project: app })
    expect(tabsOf(places(), app).front).toBe(leadTab)
  })

  it("says so when the chat is not loaded here", async () => {
    const { store, places } = await window()
    const before = places()
    const chat = { kind: "chat", conversationId: "gone" } as const
    expect(store.dispatch(openAppTab(ask({ tab: chat })))).toBe(false)
    expect(places()).toBe(before)
  })
})

describe("[APPTAB-004|unit|opens-once-listed] a chat the window hasn't listed yet", () => {
  const chat = { kind: "chat", conversationId: "new" } as const

  async function asked() {
    const source = fakeSource()
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    store.dispatch(followWorkspace())
    await settle()
    store.dispatch(showProject(app))
    const settled: boolean[] = []
    const timers: (() => void)[] = []
    const cancelled: true[] = []
    const stop = openAppTabOnceListed(
      store,
      () => ask({ tab: chat }),
      (_ms, run) => {
        timers.push(run)
        return () => cancelled.push(true)
      },
      (opened) => settled.push(opened),
    )
    const list = async () => {
      source.emit({ kind: "session", session: summary("new", "desktop", 900) })
      await settle()
    }
    const tabs = () =>
      tabsOf(
        (store.getState() as unknown as { issues: { places: PlacesState } }).issues
          .places,
        app,
      ).tabs.map((tab) => tab.id)
    return { settled, timers, cancelled, stop, list, tabs }
  }

  it("opens once, when it is listed", async () => {
    const { settled, cancelled, list, tabs } = await asked()
    expect([settled, tabs()]).toEqual([[], []])
    await list()
    expect([settled, tabs(), cancelled]).toEqual([[true], ["chat:new"], [true]])
    await list()
    expect(settled).toEqual([true])
  })

  it("is refused when it never is", async () => {
    const { settled, timers, list, tabs } = await asked()
    timers[0]?.()
    await list()
    expect([settled, tabs()]).toEqual([[false], []])
  })

  it("opens nothing once the app's page has gone", async () => {
    const { settled, stop, list, tabs } = await asked()
    stop()
    await list()
    expect([settled, tabs()]).toEqual([[], []])
  })
})

describe("[APPTAB-004|unit|opened-behind] an answer that comes late", () => {
  it("leaves the person where they went", async () => {
    const { store, places } = await window()
    store.dispatch(showProject("desktop"))
    store.dispatch(openAppTab(ask()))
    store.dispatch(openAppTab(ask({ inView: null })))
    expect(places().shown).toEqual({ kind: "project", project: "desktop" })
    expect(tabsOf(places(), app)).toMatchObject({ front: leadTab, tabs: [{ url }] })
  })

  it("comes to the front for a page beside a chat", async () => {
    const { store, places } = await window()
    store.dispatch(showProject("desktop"))
    store.dispatch(openAppTab(ask({ inView: "pane" })))
    expect(places().shown).toEqual({ kind: "project", project: app })
  })
})

describe("[APPTAB-005|unit|uninstall-closes-the-place] an app's place", () => {
  const notes = { appId: "notes", mountedSidebar: true }

  it("is listed while the app is pinned or has tabs, and ends with the app", () => {
    const held = [{ appId: "notes", tabs: 1 }]
    const unpinned = { appId: "notes", mountedSidebar: false }
    expect(listedApps([notes], [])).toEqual([notes])
    expect(listedApps([unpinned], held)).toEqual([unpinned])
    expect(listedApps([unpinned], [])).toEqual([])
    expect(placesEnded([notes], held)).toEqual([])
    expect(placesEnded([unpinned], [{ appId: "notes", tabs: 0 }])).toEqual(["notes"])
    expect(placesEnded([], held)).toEqual(["notes"])
  })

  it("closes with its tabs and what it may open", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    store.dispatch(openAppTab(ask()))
    const [tab] = tabsOf(places(), app).tabs
    store.dispatch(placesActions.tabParked({ project: app, tab: tab?.id ?? "" }))
    const held = selectHeldApps({ issues: { places: places() } })
    expect(held).toEqual([{ appId: "notes", tabs: 1 }])
    store.dispatch(placesActions.appClosed({ appId: "notes" }))
    expect(places()).toMatchObject({ shown: { kind: "all" }, projects: {}, apps: {} })
    expect(places().parking.parked).toEqual([])
    const closed = places()
    store.dispatch(placesActions.appClosed({ appId: "notes" }))
    expect(places()).toBe(closed)
  })
})
