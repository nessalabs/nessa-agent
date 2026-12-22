import { describe, expect, it } from "vitest"
import {
  focusPane,
  followWorkspace,
  loadWorkspace,
  openAppView,
  openSession as openChat,
  showContent,
} from "../../../workspace/adapters/store/commands"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../../workspace/testing"
import { panesOf, type PaneLayout } from "../../../split-panes/model/pane-layout"
import { isGeneral } from "../../model/general-tabs"
import { openPageBeside, openTabFrom, projectLanding } from "./link-landing"
import { leadTab } from "../../model/project-tabs"
import { listedApps, placesEnded } from "../../model/app-places"
import { appSpaceOf } from "../../model/space"
import {
  answerAppOpenings,
  openAppTab,
  openAppTabOnceListed,
  type AppTabAsked,
} from "./app-tabs-commands"
import {
  placesActions,
  selectHeldApps,
  shownTab,
  tabsOf,
  type PlacesState,
} from "./places-slice"
import {
  chooseInNewTab,
  selectTab,
  showProject,
  unparkTab,
} from "./project-tabs-commands"

const app = appSpaceOf("notes")
const url = "https://a.test/"
const ask = (over: Partial<AppTabAsked> = {}): AppTabAsked => ({
  appId: "notes",
  tab: { kind: "page", url },
  inView: "home",
  ...over,
})

async function window(lead?: string) {
  const index = testIndex()
  const channels = index.channels.map((channel) =>
    lead !== undefined && channel.id === "desktop"
      ? { ...channel, coordinatorConversationId: lead, coordinatorOn: true }
      : channel,
  )
  const store = testStore(fakeSource({ ...index, channels }))
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(answerAppOpenings("notes", ["page", "chat"]))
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
    store.dispatch(answerAppOpenings("notes", ["page", "chat"]))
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

  it("stays behind while something else covers the app's page", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    store.dispatch(showContent({ content: "agents" }))
    store.dispatch(openAppTab(ask()))
    expect(store.getState().workspace.content).toBe("agents")
    expect(tabsOf(places(), app).front).toBe(leadTab)
  })

  it("leaves the pane the person works in focused", async () => {
    const { store } = await window()
    store.dispatch(showProject("gateway"))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    const panes = () => store.getState().workspace.panes
    const before = panes()
    expect(before?.focused).not.toBe(panesOf(before as PaneLayout)[0]?.key)
    store.dispatch(openAppTab(ask({ inView: null })))
    expect(panes()).toBe(before)
    store.dispatch(placesActions.appClosed({ appId: "notes" }))
    expect(panes()).toBe(before)
  })

  it("leaves a chat the person is reading where it is", async () => {
    const { store, places, session } = await window()
    store.dispatch(openChat({ sessionId: session }))
    const before = places()
    const chat = { kind: "chat", conversationId: session } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: null })))
    expect(places()).toBe(before)
  })
})

describe("[APPTAB-004|unit|beside-the-pane] an app's page in a pane", () => {
  it("keeps its page, and gets the tab in a pane beside it", async () => {
    const { store, places, session } = await window()
    store.dispatch(showProject("gateway"))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    const items = () =>
      panesOf(store.getState().workspace.panes as PaneLayout).map((pane) => pane.item)
    const page = "a:notes:home"
    expect(items()).toContain(page)
    const chat = { kind: "chat", conversationId: session } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: "pane" })))
    expect(items()).toEqual(expect.arrayContaining([page, `s:${session}`]))
    const before = items().length
    const again = panesOf(store.getState().workspace.panes as PaneLayout)
    store.dispatch(focusPane({ pane: again.find(({ item }) => item === page)?.key ?? 0 }))
    store.dispatch(openAppTab(ask({ inView: "pane" })))
    expect(items()).toHaveLength(before + 1)
    expect(items()).toContain(page)
    expect(places().shown).toEqual({ kind: "project", project: "gateway" })
    const opened = store.getState().workspace.panes
    store.dispatch(
      focusPane({
        pane: panesOf(opened as PaneLayout).find(({ item }) => item === page)?.key ?? 0,
      }),
    )
    store.dispatch(openAppTab(ask({ inView: "pane" })))
    expect(store.getState().workspace.panes).toEqual(opened)
  })

  it.each([
    ["the Agents overview is over it", showContent({ content: "agents" })],
    ["another pane has the keyboard", focusPane({ pane: 1 })],
  ])("opens behind when %s", async (_, away) => {
    const { store, places } = await window()
    store.dispatch(showProject("gateway"))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    store.dispatch(away)
    const { panes, content } = store.getState().workspace
    store.dispatch(openAppTab(ask({ inView: "pane" })))
    expect(store.getState().workspace).toMatchObject({ panes, content })
    expect(tabsOf(places(), app)).toMatchObject({ front: leadTab, tabs: [{ url }] })
  })

  it("leaves panes that belong to no tab as they are", async () => {
    const { store, places } = await window()
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    expect(places().shown).toEqual({ kind: "panes" })
    const { panes } = store.getState().workspace
    store.dispatch(openAppTab(ask({ inView: "pane" })))
    expect(store.getState().workspace.panes).toBe(panes)
    expect(tabsOf(places(), app)).toMatchObject({ front: leadTab, tabs: [{ url }] })
  })

  it("does not take a private page for the one it asked for", async () => {
    const { store, places } = await window()
    store.dispatch(showProject("gateway"))
    store.dispatch(openPageBeside({ url, private: true, sessionId: null }))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    store.dispatch(openAppTab(ask({ inView: "pane" })))
    const pages = Object.values(places().projects).flatMap(({ tabs }) =>
      tabs.filter((tab) => tab.kind === "browser" && tab.url === url),
    )
    expect(pages).toHaveLength(2)
  })

  it("comes to the front of the app's place where its project shows one chat at a time", async () => {
    const { store, places } = await window()
    store.dispatch(showProject("desktop"))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    const chat = { kind: "chat", conversationId: "b" } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: "pane" })))
    expect(places().shown).toEqual({ kind: "project", project: app })
    expect(tabsOf(places(), app).front).toBe("chat:b")
    store.dispatch(showProject("desktop"))
    expect(
      panesOf(store.getState().workspace.panes as PaneLayout).map(({ item }) => item),
    ).toContain("a:notes:home")
  })
})

describe("[APPTAB-004|unit|one-tab-per-chat] a chat an app opened", () => {
  it("is found in the app's place from anywhere else in the window", async () => {
    const { store, places } = await window()
    const chat = { kind: "chat", conversationId: "c" } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: null })))
    store.dispatch(openChat({ sessionId: "c" }))
    expect(places().shown).toEqual({ kind: "project", project: app })
  })

  it("leaves the app's place when the person opens it in its project", async () => {
    const { store, places, session } = await window()
    const chat = { kind: "chat", conversationId: session } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: null })))
    store.dispatch(showProject("desktop"))
    store.dispatch(placesActions.newTabAdded({ project: "desktop" }))
    const { front } = tabsOf(places(), "desktop")
    store.dispatch(chooseInNewTab("desktop", front, { kind: "chat", sessionId: session }))
    expect(tabsOf(places(), app).tabs).toEqual([])
    expect(tabsOf(places(), "desktop").front).toBe(`chat:${session}`)
  })
})

describe("[APPTAB-004|unit|main-chat-stays] a project's main chat an app asks for", () => {
  const chat = { kind: "chat", conversationId: "c" } as const

  it("shows in its project, and never moves to the app's place", async () => {
    const { store, places } = await window("c")
    store.dispatch(showProject(app))
    store.dispatch(openAppTab(ask({ tab: chat })))
    expect(places().shown).toEqual({ kind: "project", project: "desktop" })
    expect(tabsOf(places(), "desktop").front).toBe(leadTab)
    expect(tabsOf(places(), app).tabs).toEqual([])
  })

  it("keeps the panes it was asked from for when the person returns", async () => {
    const { store, places } = await window("c")
    const items = () =>
      panesOf(store.getState().workspace.panes as PaneLayout).map(({ item }) => item)
    store.dispatch(showProject("desktop"))
    store.dispatch(openChat({ sessionId: "b" }))
    const project = shownTab(places())?.tab?.id ?? ""
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    expect(items()).toEqual(["s:b", "a:notes:home"])
    store.dispatch(openAppTab(ask({ tab: chat, inView: "pane" })))
    expect(places().shown).toEqual({ kind: "project", project: "desktop" })
    expect(tabsOf(places(), "desktop").front).toBe(leadTab)
    expect(items()).toEqual(["s:c"])
    store.dispatch(selectTab("desktop", project))
    expect(items()).toEqual(["s:b", "a:notes:home"])
  })

  it("changes nothing when the app's page is not in view", async () => {
    const { store, places } = await window("c")
    store.dispatch(showProject("gateway"))
    const before = places()
    store.dispatch(openAppTab(ask({ tab: chat, inView: null })))
    expect(places()).toBe(before)
  })
})

describe("[APPTAB-005|unit|link-after-the-session] a link opened in the app's place", () => {
  it("opens as a loose tab once the app may no longer open pages", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    store.dispatch(openAppTab(ask()))
    store.dispatch(answerAppOpenings("notes", []))
    const page = { url: "https://b.test/", private: false, sessionId: null }
    const tab = store.dispatch(projectLanding.open(page))
    const { shown } = places()
    expect(shown.kind === "project" && isGeneral(shown.project)).toBe(true)
    expect(shown.kind === "project" && tabsOf(places(), shown.project).tabs[0]?.id).toBe(
      tab,
    )
    expect(tabsOf(places(), app).tabs).toHaveLength(1)
  })

  it("opens there when a page already in the place asks for it too", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    store.dispatch(openAppTab(ask()))
    store.dispatch(answerAppOpenings("notes", []))
    store.dispatch(openTabFrom(app, { url: "https://b.test/" }))
    const { shown } = places()
    expect(shown.kind === "project" && isGeneral(shown.project)).toBe(true)
  })

  it("lets a parked tab come back", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    store.dispatch(openAppTab(ask()))
    const { front, tabs } = tabsOf(places(), app)
    store.dispatch(placesActions.tabParked({ project: app, tab: front }))
    store.dispatch(answerAppOpenings("notes", []))
    const key = places().parking.parked[0]?.key ?? ""
    store.dispatch(unparkTab(app, key))
    expect(tabsOf(places(), app)).toEqual({ tabs, front })
  })
})

describe("[APPTAB-004|unit|new-task] ⌘N in an app's place", () => {
  it("starts a task on the list of all of them", async () => {
    const { store, places } = await window()
    store.dispatch(showProject(app))
    store.dispatch(placesActions.newTaskAsked())
    expect(places()).toMatchObject({ creating: true, shown: { kind: "all" } })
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
