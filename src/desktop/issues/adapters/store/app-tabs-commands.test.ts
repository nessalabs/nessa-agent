import { describe, expect, it } from "vitest"
import {
  focusPane,
  followWorkspace,
  loadWorkspace,
  openAppView,
  openSession as openChat,
  showContent,
  openView,
  openWidget,
} from "../../../workspace/adapters/store/commands"
import type { ArtifactSource, TerminalSource } from "../../../workspace/application/ports"
import { TerminalOpenError } from "../../../workspace/model/terminal"
import { ArtifactRefused } from "../../../workspace/model/artifacts"
import type { FilePart } from "../../../workspace/model/transcript"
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
import type { AppTabAsked, TabOutcome } from "../../../installed-apps/model/app-tabs"
import { leadTab } from "../../model/project-tabs"
import { listedApps, placesEnded } from "../../model/app-places"
import { appSpaceOf } from "../../model/space"
import {
  answerAppOpenings,
  isAppInFront,
  openAppTab,
  openAppTabOnceReady,
  type ReadyTab,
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
  showArtifactChat,
  showProject,
  unparkTab,
} from "./project-tabs-commands"

const app = appSpaceOf("notes")
const url = "https://a.test/"
const ask = (over: Partial<AppTabAsked<ReadyTab>> = {}): AppTabAsked<ReadyTab> => ({
  appId: "notes",
  tab: { kind: "page", url },
  inView: { kind: "home" },
  ...over,
})

async function window(lead?: string, artifacts?: ArtifactSource) {
  const index = testIndex()
  const channels = index.channels.map((channel) =>
    lead !== undefined && channel.id === "desktop"
      ? { ...channel, coordinatorConversationId: lead, coordinatorOn: true }
      : channel,
  )
  const store = testStore(
    fakeSource({ ...index, channels }),
    undefined,
    undefined,
    artifacts,
  )
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(answerAppOpenings("notes", ["page", "session", "artifact"]))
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
    const chat = { kind: "session", sessionId: session } as const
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

  it("SIDECHAT-001: opens a side chat's artifact, and its chat for the side chat itself", async () => {
    const { store, places, session } = await window()
    const held = store.getState().workspace.sessions[session]!
    store.dispatch(
      workspaceActions.updatesReceived({
        sessions: [{ ...held, id: "side", sideOf: session }],
      }),
    )
    store.dispatch(showProject(app))
    const chat = { kind: "session", sessionId: "side" } as const
    expect(store.dispatch(openAppTab(ask({ tab: chat })))).toBe(true)
    expect(tabsOf(places(), app).front).toBe(`chat:${session}`)
    store.dispatch(placesActions.leadShown({ project: app, draftId: "d" }))
    const file = { kind: "file", artifactId: "a1", name: "Plan" } as unknown as FilePart
    const artifact = { kind: "artifact", gatewayId: "local", sessionId: "side", file }
    expect(store.dispatch(openAppTab(ask({ tab: artifact as ReadyTab })))).toBe(true)
    expect(tabsOf(places(), app).tabs).toContainEqual(
      expect.objectContaining({ kind: "artifact" }),
    )
    const front = () =>
      tabsOf(places(), app).tabs.find((tab) => tab.id === tabsOf(places(), app).front)
    const tab = tabsOf(places(), app).front
    store.dispatch(showArtifactChat(app, tab))
    expect(front()).toMatchObject({ kind: "artifact", chat: { shown: true } })
    store.dispatch(
      openWidget({
        widget: { plugin: "files", id: "readme" },
        place: "panel",
        origin: "side",
      }),
    )
    expect(tabsOf(places(), app).front).toBe(tab)
    store.dispatch(
      workspaceActions.sessionRemoved({ sessionId: "side", revision: 2, draftId: "d2" }),
    )
    expect(front()).toMatchObject({ kind: "artifact", chat: { shown: false } })
    store.dispatch(showProject("desktop"))
    store.dispatch(showProject(app))
    expect(store.getState().workspace.drafts).not.toHaveProperty("side")
  })

  it("says so when the chat is not loaded here", async () => {
    const { store, places } = await window()
    const before = places()
    const chat = { kind: "session", sessionId: "gone" } as const
    expect(store.dispatch(openAppTab(ask({ tab: chat })))).toBe(false)
    expect(places()).toBe(before)
  })
})

describe("[APPTAB-004|unit|opens-once-listed] a chat the window hasn't listed yet", () => {
  const chat = { kind: "session", sessionId: "new" } as const

  async function asked() {
    const source = fakeSource()
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    store.dispatch(followWorkspace())
    store.dispatch(answerAppOpenings("notes", ["page", "session"]))
    await settle()
    store.dispatch(showProject(app))
    const settled: boolean[] = []
    const timers: (() => void)[] = []
    const cancelled: true[] = []
    const stop = openAppTabOnceReady(
      store,
      () => ({ appId: "notes", tab: chat, inView: { kind: "home" } }),
      (_ms, run) => {
        timers.push(run)
        return () => cancelled.push(true)
      },
      ({ kind }) => settled.push(kind === "opened"),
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

describe("[APPTAB-004|unit|artifact-of-its-own] an artifact in one of the app's chats", () => {
  const artifactId = "a".repeat(32)
  const version = {
    artifactId,
    version: 2,
    name: "plan.md",
    digest: "d",
    mediaType: "text/markdown",
    size: 10,
    author: { kind: "agent", person: "you" },
    recordedAt: 1,
  } as const
  type Newest = ArtifactSource["newest"]
  const found: Newest = async () => ({
    version,
    named: false,
    edits: [],
    change: 1,
    editable: true,
  })
  const missing: Newest = async () => {
    throw new ArtifactRefused("not-found")
  }

  async function asked(newest: Newest) {
    const opened = await window(undefined, { newest } as ArtifactSource)
    const { store, places, session } = opened
    store.dispatch(showProject(app))
    const settled: boolean[] = []
    const timers: (() => void)[] = []
    const open = () =>
      openAppTabOnceReady(
        store,
        () => ({
          appId: "notes",
          tab: { kind: "artifact", sessionId: session, artifactId },
          inView: { kind: "home" },
        }),
        (_ms, run) => {
          timers.push(run)
          return () => {}
        },
        ({ kind }) => settled.push(kind === "opened"),
      )
    return { store, settled, timers, open, session, tabs: () => tabsOf(places(), app) }
  }

  it("opens in front of the app's page, once, read through its chat", async () => {
    const { store, settled, open, session, tabs } = await asked(found)
    open()
    await settle()
    expect(settled).toEqual([true])
    expect(tabs().tabs).toMatchObject([
      { kind: "artifact", sessionId: session, file: { artifactId, name: "plan.md" } },
    ])
    expect(tabs().front).toBe(tabs().tabs[0]?.id)
    store.dispatch(selectTab(app, leadTab))
    open()
    await settle()
    expect(tabs().tabs).toHaveLength(1)
    expect(tabs().front).toBe(tabs().tabs[0]?.id)
  })

  it("opens behind when the person has gone elsewhere meanwhile", async () => {
    const { store, open, tabs } = await asked(found)
    open()
    store.dispatch(showProject("desktop"))
    await settle()
    expect(tabs()).toMatchObject({ front: leadTab, tabs: [{ kind: "artifact" }] })
  })

  it("is refused when that chat holds no such artifact", async () => {
    const { settled, open, tabs } = await asked(missing)
    open()
    await settle()
    expect([settled, tabs().tabs]).toEqual([[false], []])
  })

  it("is refused once when it can't be read in time", async () => {
    let answer = () => {}
    const { settled, timers, open, tabs } = await asked(async (key) => {
      await new Promise<void>((resolve) => (answer = resolve))
      return found(key)
    })
    open()
    timers[0]?.()
    answer()
    await settle()
    expect([settled, tabs().tabs]).toEqual([[false], []])
  })

  it("opens nothing for an app that was not allowed it", async () => {
    const { store, open, tabs } = await asked(found)
    store.dispatch(answerAppOpenings("notes", ["page", "session"]))
    open()
    await settle()
    expect(tabs().tabs).toEqual([])
  })

  it("opens nothing once the app's page has gone", async () => {
    const { settled, open, tabs } = await asked(found)
    open()()
    await settle()
    expect([settled, tabs().tabs]).toEqual([[], []])
  })
})

describe("[APPTAB-006|unit|own-page-once-more] the app's own page in a tab", () => {
  const view = (at: string, title = "Faster start") =>
    ({ kind: "view", at, title }) as const
  const allowed = async () => {
    const opened = await window()
    opened.store.dispatch(answerAppOpenings("notes", ["page", "session", "view"]))
    opened.store.dispatch(showProject(app))
    return { ...opened, tabs: () => tabsOf(opened.places(), app) }
  }

  it("has one tab for each thing it shows, and takes the newest title", async () => {
    const { store, tabs } = await allowed()
    store.dispatch(openAppTab(ask({ tab: view("one") })))
    store.dispatch(selectTab(app, leadTab))
    store.dispatch(openAppTab(ask({ tab: view("two") })))
    store.dispatch(selectTab(app, leadTab))
    store.dispatch(openAppTab(ask({ tab: view("one", "Fast start") })))
    expect(tabs().tabs).toMatchObject([
      { kind: "view", appId: "notes", at: "one", title: "Fast start" },
      { kind: "view", appId: "notes", at: "two", title: "Faster start" },
    ])
    expect(tabs().front).toBe(tabs().tabs[0]?.id)
  })

  it("opens what a tab in front asks for in front, and what one behind asks for behind", async () => {
    const { store, tabs } = await allowed()
    store.dispatch(openAppTab(ask({ tab: view("one") })))
    const one = tabs().front
    store.dispatch(
      openAppTab(ask({ tab: view("two"), inView: { kind: "tab", at: "other" } })),
    )
    expect(tabs().front).toBe(one)
    const inFront = (at: string) =>
      store.dispatch(isAppInFront({ appId: "notes", inView: { kind: "tab", at } }))
    expect([inFront("one"), inFront("other")]).toEqual([true, false])
    store.dispatch(openAppTab(ask({ inView: { kind: "tab", at: "one" } })))
    expect(tabs().front).toBe(tabs().tabs[2]?.id)
  })

  it("can stand in any project, and what it asks for opens in the app's place", async () => {
    const { store, places } = await allowed()
    store.dispatch(showProject("gateway"))
    store.dispatch(placesActions.newTabAdded({ project: "gateway" }))
    store.dispatch(
      chooseInNewTab("gateway", tabsOf(places(), "gateway").front, {
        kind: "view",
        view: { appId: "notes", at: null, title: "Notes" },
      }),
    )
    expect(tabsOf(places(), "gateway").tabs).toMatchObject([{ kind: "view", at: null }])
    store.dispatch(openAppTab(ask({ inView: { kind: "tab", at: null } })))
    expect(places().shown).toEqual({ kind: "project", project: app })
    expect(tabsOf(places(), app).tabs).toMatchObject([{ kind: "browser", url }])
  })
})

describe("[APPTAB-007|unit|own-new-tab] what an app's own New tab asks for", () => {
  const project = "gateway"
  const every = [
    "page",
    "session",
    "view",
    "browser",
    "terminal",
    "artifacts",
    "sessions",
    "newSession",
  ] as const
  async function newTab() {
    const opened = await window()
    const { store, places } = opened
    store.dispatch(
      placesActions.appsListed({ apps: [{ appId: "notes", project, keepsChats: true }] }),
    )
    store.dispatch(answerAppOpenings("notes", every))
    store.dispatch(showProject(app))
    store.dispatch(openAppTab(ask()))
    store.dispatch(placesActions.newTabAdded({ project: app }))
    const tab = tabsOf(places(), app).front
    store.dispatch(openAppTab(ask({ tab: { kind: "artifacts" }, inView: null })))
    const from = (kind: ReadyTab) =>
      store.dispatch(openAppTab(ask({ tab: kind, inView: { kind: "newTab", tab } })))
    return { ...opened, tab, from, tabs: () => tabsOf(places(), app) }
  }

  it.each<[string, ReadyTab, object]>([
    ["an empty browser", { kind: "browser" }, { kind: "browser", url: "" }],
    ["its chats", { kind: "sessions" }, { kind: "chats" }],
    ["a terminal", { kind: "terminal", terminalId: "t" }, { kind: "terminal" }],
    ["its own page", { kind: "view", at: "a", title: "A" }, { kind: "view", at: "a" }],
  ])("takes the New tab's place with %s", async (_, asked, opened) => {
    const { from, tabs } = await newTab()
    from(asked)
    expect(tabs().tabs).toMatchObject([{ url }, opened, { kind: "artifacts" }])
    expect(tabs().front).toBe(tabs().tabs[1]?.id)
  })

  it("brings forward what is open already, and closes the New tab", async () => {
    const { from, tabs } = await newTab()
    from({ kind: "page", url })
    expect(tabs().tabs).toMatchObject([{ url }, { kind: "artifacts" }])
    expect(tabs().front).toBe(tabs().tabs[0]?.id)
  })

  it("starts a chat in the app's place", async () => {
    const { from, tabs, tab, places } = await newTab()
    from({ kind: "newSession" })
    expect(places().shown).toEqual({ kind: "project", project: app })
    expect(tabs().tabs.some(({ id }) => id === tab)).toBe(false)
    expect(tabs().tabs.find(({ id }) => id === tabs().front)?.kind).toBe("chat")
  })

  it.each(["desktop", null])(
    "starts a chat asked for from a pane in the app's place, over %s [new-chat-from-a-pane]",
    async (shown) => {
      const { store, places } = await window()
      store.dispatch(
        placesActions.appsListed({
          apps: [{ appId: "notes", project, keepsChats: true }],
        }),
      )
      store.dispatch(answerAppOpenings("notes", every))
      if (shown !== null) store.dispatch(showProject(shown))
      store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
      const items = () =>
        panesOf(store.getState().workspace.panes as PaneLayout).map(({ item }) => item)
      expect(items()).toContain("a:notes:home")
      store.dispatch(
        openAppTab(ask({ tab: { kind: "newSession" }, inView: { kind: "pane" } })),
      )
      expect(places().shown).toEqual({ kind: "project", project: app })
      const { tabs, front } = tabsOf(places(), app)
      expect(tabs.find(({ id }) => id === front)?.kind).toBe("chat")
      if (shown !== null) store.dispatch(showProject(shown))
      expect(items().includes("a:notes:home")).toBe(shown !== null)
    },
  )

  it("starts no chat once the person has gone elsewhere", async () => {
    const { store, from, tabs, places } = await newTab()
    store.dispatch(showProject("desktop"))
    const before = tabs()
    from({ kind: "newSession" })
    expect([tabs(), places().shown]).toEqual([
      before,
      { kind: "project", project: "desktop" },
    ])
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
    const chat = { kind: "session", sessionId: session } as const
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
    const chat = { kind: "session", sessionId: session } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: { kind: "pane" } })))
    expect(items()).toEqual(expect.arrayContaining([page, `s:${session}`]))
    const before = items().length
    const again = panesOf(store.getState().workspace.panes as PaneLayout)
    store.dispatch(focusPane({ pane: again.find(({ item }) => item === page)?.key ?? 0 }))
    store.dispatch(openAppTab(ask({ inView: { kind: "pane" } })))
    expect(items()).toHaveLength(before + 1)
    expect(items()).toContain(page)
    expect(places().shown).toEqual({ kind: "project", project: "gateway" })
    const opened = store.getState().workspace.panes
    store.dispatch(
      focusPane({
        pane: panesOf(opened as PaneLayout).find(({ item }) => item === page)?.key ?? 0,
      }),
    )
    store.dispatch(openAppTab(ask({ inView: { kind: "pane" } })))
    expect(store.getState().workspace.panes).toEqual(opened)
  })

  it.each([
    ["a page", "gateway", { kind: "page", url }],
    ["another chat", "gateway", { kind: "session", sessionId: "b" }],
    ["a new chat", "gateway", { kind: "newSession" }],
    ["a page over panes of no tab", null, { kind: "page", url }],
    [
      "the app's own view over panes of no tab",
      null,
      { kind: "view", at: "1", title: "One" },
    ],
  ] as const)(
    "[COMPANION-007|unit|opens-in-front] brings %s asked for in the big view to the front",
    async (_, project, tab) => {
      const { store, places, session } = await window()
      store.dispatch(
        answerAppOpenings("notes", ["page", "session", "view", "newSession"]),
      )
      store.dispatch(
        placesActions.appsListed({
          apps: [{ appId: "notes", project: "empty", keepsChats: true }],
        }),
      )
      if (project !== null) store.dispatch(showProject(project))
      else {
        store.dispatch(
          openAppView({ app: { appId: "notes", view: "home" }, beside: true }),
        )
        expect(places().shown).toEqual({ kind: "panes" })
      }
      const beside = { appId: "notes", view: "camera" }
      const asked = ask({ tab, inView: { kind: "focus", view: "camera" } })
      const opened = () => {
        const { panes } = store.getState().workspace
        return JSON.stringify([panes, places().shown, tabsOf(places(), app).front])
      }
      const before = opened()
      if (tab.kind === "newSession") {
        store.dispatch(openAppTab(asked))
        expect(opened()).toBe(before)
      }
      store.dispatch(
        openView({ kind: "companion", sessionId: session, companion: beside }),
      )
      store.dispatch(openAppTab(asked))
      expect(opened()).not.toBe(before)
      const inApp = project === null || tab.kind === "newSession"
      expect(places().shown).toEqual({
        kind: "project",
        project: inApp ? app : project,
      })
      const { tabs, front } = tabsOf(places(), app)
      expect(tabs.find(({ id }) => id === front)?.kind === "chat").toBe(
        tab.kind === "newSession",
      )
    },
  )

  it.each([
    ["the Agents overview is over it", showContent({ content: "agents" })],
    ["another pane has the keyboard", focusPane({ pane: 1 })],
  ])("opens behind when %s", async (_, away) => {
    const { store, places } = await window()
    store.dispatch(showProject("gateway"))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    store.dispatch(away)
    const { panes, content } = store.getState().workspace
    store.dispatch(openAppTab(ask({ inView: { kind: "pane" } })))
    expect(store.getState().workspace).toMatchObject({ panes, content })
    expect(tabsOf(places(), app)).toMatchObject({ front: leadTab, tabs: [{ url }] })
  })

  it("leaves panes that belong to no tab as they are", async () => {
    const { store, places } = await window()
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    expect(places().shown).toEqual({ kind: "panes" })
    const { panes } = store.getState().workspace
    store.dispatch(openAppTab(ask({ inView: { kind: "pane" } })))
    expect(store.getState().workspace.panes).toBe(panes)
    expect(tabsOf(places(), app)).toMatchObject({ front: leadTab, tabs: [{ url }] })
  })

  it("does not take a private page for the one it asked for", async () => {
    const { store, places } = await window()
    store.dispatch(showProject("gateway"))
    store.dispatch(openPageBeside({ url, private: true, sessionId: null }))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    store.dispatch(openAppTab(ask({ inView: { kind: "pane" } })))
    const pages = Object.values(places().projects).flatMap(({ tabs }) =>
      tabs.filter((tab) => tab.kind === "browser" && tab.url === url),
    )
    expect(pages).toHaveLength(2)
  })

  it("comes to the front of the app's place where its project shows one chat at a time", async () => {
    const { store, places } = await window()
    store.dispatch(showProject("desktop"))
    store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    const chat = { kind: "session", sessionId: "b" } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: { kind: "pane" } })))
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
    const chat = { kind: "session", sessionId: "c" } as const
    store.dispatch(openAppTab(ask({ tab: chat, inView: null })))
    store.dispatch(openChat({ sessionId: "c" }))
    expect(places().shown).toEqual({ kind: "project", project: app })
  })

  it("leaves the app's place when the person opens it in its project", async () => {
    const { store, places, session } = await window()
    const chat = { kind: "session", sessionId: session } as const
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
  const chat = { kind: "session", sessionId: "c" } as const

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
    store.dispatch(openAppTab(ask({ tab: chat, inView: { kind: "pane" } })))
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
  const notes = { pluginId: "notes", mountedSidebar: true }

  it("is listed while the app is pinned or has tabs, and ends with the app", () => {
    const held = [{ appId: "notes", tabs: 1 }]
    const unpinned = { pluginId: "notes", mountedSidebar: false }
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

describe("[APPTAB-007|unit|terminal-not-started] a terminal an app asks for", () => {
  async function asked(open: TerminalSource["open"], paneOver?: string | null) {
    const closed: string[] = []
    const store = testStore(fakeSource(), undefined, undefined, undefined, {
      ...({} as TerminalSource),
      follow: () => () => {},
      open,
      close: async (id) => void closed.push(id),
    })
    await store.dispatch(loadWorkspace())
    store.dispatch(
      placesActions.appsListed({
        apps: [{ appId: "notes", project: "gateway", keepsChats: true }],
      }),
    )
    store.dispatch(answerAppOpenings("notes", ["terminal"]))
    if (paneOver === undefined) {
      store.dispatch(showProject(app))
      store.dispatch(placesActions.newTabAdded({ project: app }))
    } else {
      if (paneOver !== null) store.dispatch(showProject(paneOver))
      store.dispatch(openAppView({ app: { appId: "notes", view: "home" }, beside: true }))
    }
    const places = () =>
      (store.getState() as unknown as { issues: { places: PlacesState } }).issues.places
    const tab = tabsOf(places(), app).front
    const outcomes: TabOutcome[] = []
    const timers: (() => void)[] = []
    const stop = openAppTabOnceReady(
      store,
      () => ({
        appId: "notes",
        tab: { kind: "terminal" },
        inView: paneOver === undefined ? { kind: "newTab", tab } : { kind: "pane" },
      }),
      (_ms, run) => {
        timers.push(run)
        return () => {}
      },
      (outcome) => outcomes.push(outcome),
    )
    return {
      outcomes,
      timers,
      stop,
      closed,
      tabs: () => tabsOf(places(), app).tabs,
      panes: () =>
        panesOf(store.getState().workspace.panes as PaneLayout).map(({ item }) => item),
    }
  }
  const entry = {
    id: "t1",
    title: "zsh",
    channelId: "gateway",
    startedAt: 0,
  } as unknown as Awaited<ReturnType<TerminalSource["open"]>>

  it("starts in the app's own project, in the New tab's place", async () => {
    const seen: unknown[] = []
    const { outcomes, tabs } = await asked(async (what) => {
      seen.push(what)
      return entry
    })
    await settle()
    expect(seen).toEqual([{ kind: "shell", channelId: "gateway" }])
    expect(outcomes).toEqual([{ kind: "opened" }])
    expect(tabs()).toMatchObject([{ kind: "terminal", terminalId: "t1" }])
  })

  it.each(["gateway", null])(
    "starts in a pane beside the app's page, over %s [beside-the-pane]",
    async (paneOver) => {
      const id = "t_0123456789abcdef0123456789abcdef"
      const { outcomes, panes, tabs } = await asked(
        async () => ({ ...entry, id }),
        paneOver,
      )
      const before = panes()
      await settle()
      expect(outcomes).toEqual([{ kind: "opened" }])
      expect(before).toContain("a:notes:home")
      expect(panes()).toHaveLength(before.length + 1)
      expect(panes()).toEqual(expect.arrayContaining(before))
      expect(tabs()).toMatchObject([{ kind: "terminal", terminalId: id }])
    },
  )

  it("says why it didn't start", async () => {
    const error = new TerminalOpenError("limit")
    const { outcomes, tabs } = await asked(async () => Promise.reject(error))
    await settle()
    expect(outcomes).toEqual([{ kind: "terminalFailed", error }])
    expect(tabs()).toMatchObject([{ kind: "new" }])
  })

  it.each(["its page went", "the time ran out"])(
    "is closed when it starts after %s [terminal-too-late]",
    async (why) => {
      let start: (terminal: typeof entry) => void = () => {}
      const { outcomes, timers, stop, closed, tabs } = await asked(
        () => new Promise((resolve) => (start = resolve)),
      )
      if (why === "its page went") stop()
      else for (const run of timers) run()
      start(entry)
      await settle()
      expect(closed).toEqual(["t1"])
      expect(tabs()).toMatchObject([{ kind: "new" }])
      expect(outcomes).toEqual(why === "its page went" ? [] : [{ kind: "notLoaded" }])
    },
  )
})
