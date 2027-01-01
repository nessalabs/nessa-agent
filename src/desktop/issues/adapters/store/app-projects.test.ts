import { describe, expect, it, vi } from "vitest"
import { loadWorkspace, openSession } from "../../../workspace/adapters/store/commands"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../../workspace/testing"
import { leadTab } from "../../model/project-tabs"
import { appSpaceOf, type AppProjects } from "../../model/space"
import { listApps, openAppTab } from "./app-tabs-commands"
import { projectLanding } from "./link-landing"
import { placesActions, shownTab, tabsOf, type PlacesState } from "./places-slice"
import {
  chooseInNewTab,
  newChatInNewTab,
  newChatTab,
  pickChat,
  selectTab,
  showApp,
  showLead,
  showProject,
} from "./project-tabs-commands"
import { channelOfPlace, shownChannel } from "./project-tabs-root"

const own = "desktop"
const other = "gateway"
const space = appSpaceOf("workflows")
const claimed: AppProjects = [{ appId: "workflows", project: own, keepsChats: true }]

async function window({ lead }: { lead?: string } = {}) {
  const index = testIndex()
  const channels = index.channels.map((channel) =>
    lead !== undefined && channel.id === own
      ? { ...channel, coordinatorConversationId: lead, coordinatorOn: true }
      : channel,
  )
  const store = testStore(
    fakeSource({
      ...index,
      channels,
      sessions: [
        ...index.sessions,
        summary("mine", own, 800),
        summary("theirs", other, 700),
      ],
    }),
  )
  await store.dispatch(loadWorkspace())
  await settle()
  const root = () => store.getState() as unknown as Parameters<typeof shownChannel>[0]
  const places = (): PlacesState => root().issues.places
  const claim = (apps = claimed) => store.dispatch(placesActions.appsListed({ apps }))
  return { store, root, places, claim }
}

const kindsIn = (places: PlacesState, place: string) =>
  tabsOf(places, place).tabs.map((tab) => tab.kind)

describe("[SPACE-006|unit] an app's own project opens as the app", () => {
  it("shows the app for every way its project is asked for", async () => {
    const { store, places, claim } = await window({ lead: "mine" })
    claim()
    for (const show of [showProject(own), showLead(own), showProject(space)]) {
      store.dispatch(showProject(other))
      store.dispatch(show)
      expect(places().shown).toEqual({ kind: "project", project: space })
      expect(shownTab(places())?.tab).toBe(null)
    }
    expect(Object.keys(places().projects)).not.toContain(own)
  })

  it("opens its chats inside it, its main chat too, and others where they were", async () => {
    const { store, places, claim } = await window({ lead: "mine" })
    claim()
    store.dispatch(showProject(space))
    store.dispatch(openSession({ sessionId: "mine" }))
    expect(places().shown).toEqual({ kind: "project", project: space })
    expect(tabsOf(places(), space).front).toBe("chat:mine")
    store.dispatch(openSession({ sessionId: "theirs" }))
    expect(places().shown).toEqual({ kind: "project", project: other })
    expect(tabsOf(places(), space).tabs.map((tab) => tab.id)).toEqual(["chat:mine"])
  })

  it("[INSTAPP-003|unit] shows its page when it is opened from Settings, and keeps its tabs", async () => {
    const { store, places, claim } = await window({ lead: "mine" })
    claim()
    store.dispatch(openSession({ sessionId: "mine" }))
    store.dispatch(showProject(other))
    store.dispatch(showApp("workflows"))
    expect(places().shown).toEqual({ kind: "project", project: space })
    expect(tabsOf(places(), space).front).toBe(leadTab)
    expect(tabsOf(places(), space).tabs.map((tab) => tab.id)).toEqual(["chat:mine"])
  })

  it("starts its chats in its own project", async () => {
    const { store, root, places, claim } = await window()
    claim()
    store.dispatch(showProject(space))
    store.dispatch(newChatTab(space))
    const [first] = tabsOf(places(), space).tabs
    expect(first?.kind).toBe("chat")
    store.dispatch(placesActions.newTabAdded({ project: space }))
    store.dispatch(newChatInNewTab(space, tabsOf(places(), space).front))
    const drafts = Object.values(root().workspace.drafts)
    expect(drafts.length).toBeGreaterThan(0)
    expect(new Set(drafts.map((draft) => draft.channelId))).toEqual(new Set([own]))
    expect(new Set(kindsIn(places(), space))).toEqual(new Set(["chat"]))
    expect(shownChannel(root())).toBe(own)
    expect(channelOfPlace(root(), space)).toBe(own)
  })

  it("keeps its page behind its tabs, and never opens tasks there", async () => {
    const { store, places, claim } = await window()
    claim()
    store.dispatch(showProject(space))
    store.dispatch(placesActions.newTabAdded({ project: space }))
    const tab = tabsOf(places(), space).front
    const before = places()
    store.dispatch(chooseInNewTab(space, tab, { kind: "tasks" }))
    expect(places()).toBe(before)
    store.dispatch(selectTab(space, leadTab))
    store.dispatch(
      placesActions.tabClosed({ project: space, tab: leadTab, draftId: "d" }),
    )
    expect(shownTab(places())).toMatchObject({ project: space, tab: null })
    store.dispatch(placesActions.taskOpened({ project: own, issueId: "i" }))
    expect(places().shown).toEqual({ kind: "page", project: own, issueId: "i" })
  })

  it("opens its main chat as one more chat, picked or asked for by the app", async () => {
    const { store, places, claim } = await window({ lead: "mine" })
    claim()
    store.dispatch(showProject(space))
    store.dispatch(placesActions.newTabAdded({ project: space }))
    const picking = tabsOf(places(), space).front
    store.dispatch(chooseInNewTab(space, picking, { kind: "chats" }))
    store.dispatch(pickChat(own, "mine", true))
    expect(kindsIn(places(), space)).toContain("chat")
    store.dispatch(selectTab(space, leadTab))
    store.dispatch(
      openAppTab({
        appId: "workflows",
        inView: { kind: "home" },
        tab: { kind: "session", sessionId: "mine" },
      }),
    )
    expect(tabsOf(places(), space).front).toBe("chat:mine")
  })

  it("shows one of its tasks among all tasks, also when asked for in a new tab", async () => {
    const { store, places, claim } = await window()
    claim()
    store.dispatch(placesActions.taskTabOpened({ project: own, issueId: "i" }))
    expect(places().shown).toEqual({ kind: "page", project: own, issueId: "i" })
    expect(Object.keys(places().projects)).not.toContain(own)
    const tab = store.dispatch(
      projectLanding.open({ url: "https://a.test/", private: false, sessionId: null }),
    )
    expect(tab).not.toBeNull()
    expect(places().shown).toEqual({ kind: "project", project: space })
    expect(tabsOf(places(), space).front).toBe(tab)
  })

  it("leaves the project of an app that keeps no chats a project", async () => {
    const { store, places, claim } = await window()
    claim([{ appId: "workflows", project: own, keepsChats: false }])
    store.dispatch(openSession({ sessionId: "mine" }))
    expect(places().shown).toEqual({ kind: "project", project: own })
    expect(kindsIn(places(), own)).toEqual(["chat"])
  })
})

describe("[SPACE-006|unit] learning which project is an app's", () => {
  it("moves what was open there into the app, parked tabs too", async () => {
    const { store, places, claim } = await window()
    store.dispatch(showProject(own))
    store.dispatch(
      placesActions.splitToTab({
        kind: "chat",
        project: own,
        lead: false,
        sessionId: "mine",
      }),
    )
    store.dispatch(placesActions.browserOpened({ project: own, url: "https://a.test/" }))
    store.dispatch(placesActions.taskTabOpened({ project: own, issueId: "i" }))
    const page =
      tabsOf(places(), own).tabs.find((tab) => tab.kind === "browser")?.id ?? ""
    store.dispatch(placesActions.tabParked({ project: own, tab: page }))
    claim()
    expect(kindsIn(places(), space)).toEqual(["chat"])
    expect(places().parking.parked).toMatchObject([
      { key: `${space}/${page}`, project: space },
    ])
    expect(places().shown).toEqual({ kind: "project", project: space })
    expect(Object.keys(places().projects)).not.toContain(own)
    const settledAt = places()
    claim([...claimed])
    expect(places()).toBe(settledAt)
  })

  it("keeps the place shown when another one is in front", async () => {
    const { store, places, claim } = await window()
    store.dispatch(showProject(own))
    store.dispatch(
      placesActions.splitToTab({
        kind: "chat",
        project: own,
        lead: false,
        sessionId: "mine",
      }),
    )
    store.dispatch(showProject(other))
    claim()
    expect(places().shown).toEqual({ kind: "project", project: other })
    expect(kindsIn(places(), space)).toEqual(["chat"])
  })

  it("lets the app open only what it was allowed, whatever the person may", async () => {
    const { store, places, claim } = await window()
    claim()
    store.dispatch(showProject(space))
    const before = places()
    const ask = placesActions.appTabOpened({
      appId: "workflows",
      tab: { kind: "page", url: "https://a.test/" },
      front: true,
      draftId: "d",
    })
    store.dispatch(ask)
    expect(places()).toBe(before)
    store.dispatch(
      placesActions.appOpeningsAnswered({ appId: "workflows", opens: ["browser"] }),
    )
    store.dispatch(ask)
    expect(kindsIn(places(), space)).toEqual(["browser"])
  })
})

describe("[SPACE-007|unit] an app that is gone takes its project with it", () => {
  async function listed() {
    let index = testIndex()
    const read = vi.fn(async () => index)
    const store = testStore({ ...fakeSource(index), index: read })
    await store.dispatch(loadWorkspace())
    await settle()
    store.dispatch(listApps(claimed))
    await settle()
    return {
      store,
      read,
      removeProject: () => {
        index = {
          ...index,
          channels: index.channels.filter(({ id }) => id !== own),
          sessions: index.sessions.filter(({ channelId }) => channelId !== own),
        }
      },
      projects: () => store.getState().workspace.channels.map(({ id }) => id),
    }
  }

  it("reads the projects again once the app is no longer listed", async () => {
    const { store, removeProject, projects } = await listed()
    expect(projects()).toContain(own)
    removeProject()
    store.dispatch(listApps([]))
    await settle()
    expect(projects()).not.toContain(own)
    expect(projects()).toContain(other)
  })

  it("reads them when the app was installed again with a new project", async () => {
    const { store, removeProject, projects } = await listed()
    removeProject()
    store.dispatch(listApps([{ appId: "workflows", project: "new", keepsChats: true }]))
    await settle()
    expect(projects()).not.toContain(own)
  })

  it("does not read them again while every app is still there", async () => {
    const { store, read } = await listed()
    const before = read.mock.calls.length
    store.dispatch(listApps([...claimed]))
    store.dispatch(
      listApps([...claimed, { appId: "more", project: other, keepsChats: true }]),
    )
    await settle()
    expect(read).toHaveBeenCalledTimes(before)
  })
})
