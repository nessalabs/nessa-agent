import { describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../../workspace/application/question-flights"
import type { KeptText } from "../../../workspace/application/ports"
import { workspaceActions } from "../../../workspace"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  summary,
} from "../../../workspace/testing"
import { chatTabId, leadTab } from "../../model/project-tabs"
import { appSpaceOf } from "../../model/space"
import { keptTabsStorage } from "../storage/kept-tabs"
import { placesActions, selectHeldApps, tabsOf, type PlacesState } from "./places-slice"
import { selectTab } from "./project-tabs-commands"

const loose = "~general/one"

function disk(): KeptText & { text: string | null; writes: number } {
  return {
    text: null,
    writes: 0,
    read() {
      return this.text
    },
    write(text) {
      this.text = text
      this.writes += 1
    },
  }
}

let ids = 0
function start(openTabs: KeptText) {
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => `id-${++ids}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    openTabs,
  })
  listCatalog(store)
  const places = (): PlacesState => store.getState().issues.places
  const tabs = (place: string) => tabsOf(places(), place).tabs.map((tab) => tab.id)
  const openPage = (project: string, url: string, priv = false) => {
    store.dispatch(placesActions.projectShown({ project, draftId: `id-${++ids}` }))
    store.dispatch(placesActions.browserOpened({ project, url, private: priv }))
  }
  return { store, places, tabs, openPage }
}

async function started(openTabs: KeptText) {
  const window = start(openTabs)
  await window.store.dispatch(loadWorkspace())
  await settle()
  return window
}

describe("[PROJ-023|unit] tabs after Nessa starts again", () => {
  it("brings back tabs in a project and in Recents, private ones left out", async () => {
    const kept = disk()
    const before = await started(kept)
    before.openPage("desktop", "https://docs.test/")
    before.openPage("desktop", "https://secret.test/", true)
    before.openPage(loose, "https://shop.test/")

    const after = await started(kept)
    expect(kept.text).not.toContain("secret")
    expect(after.tabs("desktop")).toEqual(["web:1"])
    expect(after.tabs(loose)).toEqual(["web:3"])
    expect(after.places().shown).toEqual({ kind: "all" })

    after.openPage(loose, "https://new.test/")
    expect(after.tabs(loose)).toEqual(["web:3", "web:4"])
  })

  it("shows the tab that was in front when its place is opened", async () => {
    const kept = disk()
    const before = await started(kept)
    before.openPage("desktop", "https://1.test/")
    before.openPage("desktop", "https://2.test/")
    before.store.dispatch(selectTab("desktop", "web:1"))

    const after = await started(kept)
    after.store.dispatch(
      placesActions.projectShown({ project: "desktop", draftId: "fresh" }),
    )
    expect(tabsOf(after.places(), "desktop").front).toBe("web:1")
  })

  it("keeps a closed tab closed", async () => {
    const kept = disk()
    const before = await started(kept)
    before.openPage(loose, "https://shop.test/")
    before.store.dispatch(
      placesActions.tabClosed({ project: loose, tab: "web:1", draftId: "d" }),
    )
    expect((await started(kept)).places().projects).toEqual({})
  })

  it("never writes a private page's address, also while it stops being private", async () => {
    const kept = disk()
    const { store, openPage, places } = await started(kept)
    const written: string[] = []
    const write = kept.write.bind(kept)
    kept.write = (text) => {
      written.push(text)
      write(text)
    }
    openPage(loose, "https://secret.test/", true)
    openPage(loose, "https://shop.test/")
    store.dispatch(
      placesActions.browserPrivacy({ project: loose, tab: "web:1", private: false }),
    )
    expect(tabsOf(places(), loose).tabs[0]).toEqual({
      kind: "browser",
      id: "web:1",
      url: "",
      title: null,
    })
    expect(written.length).toBeGreaterThan(0)
    expect(written.join()).not.toContain("secret")
  })

  it("shows a chat or a project only once it is listed, and forgets none meanwhile", async () => {
    const kept = disk()
    kept.text = JSON.stringify({
      places: [
        {
          place: loose,
          front: 1,
          tabs: [
            { kind: "browser", id: "web:1", url: "https://shop.test/", title: "Shop" },
            { kind: "chat", sessionId: "late" },
            { kind: "chat", sessionId: "a" },
          ],
        },
        { place: "desktop", front: 0, tabs: [{ kind: "tasks" }] },
        { place: "unread", front: 0, tabs: [{ kind: "tasks" }] },
      ],
      parked: [{ place: "desktop", tab: { kind: "chat", sessionId: "d" } }],
    })
    const { store, tabs, places } = start(kept)
    expect(tabs(loose)).toEqual(["web:1"])
    expect(Object.keys(places().projects)).toEqual([loose])

    await store.dispatch(loadWorkspace())
    await settle()
    expect(tabs(loose)).toEqual(["web:1", chatTabId("a")])
    expect(tabs("desktop")).toEqual(["tasks"])
    expect(places().parking.parked.map(({ key }) => key)).toEqual(["desktop/chat:d"])
    expect(tabs("unread")).toEqual([])
    expect(kept.text).toContain("late")
    expect(kept.text).toContain("unread")

    store.dispatch(
      workspaceActions.updatesReceived({ sessions: [summary("late", "desktop", 900)] }),
    )
    expect(tabs(loose)).toEqual(["web:1", chatTabId("late"), chatTabId("a")])
    expect(tabsOf(places(), loose).front).toBe(chatTabId("late"))
  })

  it("does not take the front from a tab chosen meanwhile, or in the place on screen", async () => {
    const kept = disk()
    kept.text = JSON.stringify({
      places: [
        {
          place: loose,
          front: 1,
          tabs: [{ kind: "history" }, { kind: "chat", sessionId: "a" }],
        },
      ],
    })
    const { store, tabs, places } = start(kept)
    store.dispatch(placesActions.projectShown({ project: loose, draftId: "d" }))
    await store.dispatch(loadWorkspace())
    await settle()
    expect(tabs(loose)).toEqual(["history", chatTabId("a")])
    expect(tabsOf(places(), loose).front).toBe("history")
    expect(places().shown).toEqual({ kind: "project", project: loose })
  })

  it("keeps the tab chosen before the chat came back in front, also from elsewhere", async () => {
    const kept = disk()
    kept.text = JSON.stringify({
      places: [
        {
          place: loose,
          front: 2,
          tabs: [
            { kind: "history" },
            { kind: "bookmarks" },
            { kind: "chat", sessionId: "a" },
          ],
        },
      ],
    })
    const { store, tabs, places } = start(kept)
    store.dispatch(selectTab(loose, "history"))
    store.dispatch(placesActions.allShown())
    await store.dispatch(loadWorkspace())
    await settle()
    expect(tabs(loose)).toEqual(["history", "bookmarks", chatTabId("a")])
    expect(tabsOf(places(), loose).front).toBe("history")
  })

  it("does not open a chat twice that was opened elsewhere before its tab came back", async () => {
    const kept = disk()
    kept.text = JSON.stringify({
      places: [{ place: loose, front: 0, tabs: [{ kind: "chat", sessionId: "late" }] }],
    })
    const { store, tabs, places } = await started(kept)
    store.dispatch(placesActions.projectShown({ project: "desktop", draftId: "d" }))
    store.dispatch(placesActions.newTabAdded({ project: "desktop" }))
    store.dispatch(
      placesActions.newTabChosen({
        project: "desktop",
        tab: tabs("desktop")[0] ?? "",
        choice: { kind: "chat", sessionId: "late" },
        draftId: "d",
      }),
    )
    expect(tabs("desktop")).toEqual([chatTabId("late")])
    store.dispatch(
      workspaceActions.updatesReceived({ sessions: [summary("late", "desktop", 900)] }),
    )
    expect(tabs("desktop")).toEqual([chatTabId("late")])
    expect(tabs(loose)).toEqual([])
    expect(places().waiting).toEqual([])
  })

  it("keeps an app's place while its only tab waits, and closing a place ends its wait", async () => {
    const space = appSpaceOf("workflows")
    const kept = disk()
    kept.text = JSON.stringify({
      places: [
        { place: space, front: 0, tabs: [{ kind: "chat", sessionId: "late" }] },
        {
          place: loose,
          front: 0,
          tabs: [{ kind: "history" }, { kind: "chat", sessionId: "late too" }],
        },
      ],
    })
    const { store, places } = await started(kept)
    expect(selectHeldApps(store.getState())).toEqual([{ appId: "workflows", tabs: 1 }])
    store.dispatch(placesActions.appClosed({ appId: "workflows" }))
    store.dispatch(placesActions.spaceClosed({ space: loose }))
    expect(places().waiting).toEqual([])
    expect(kept.text).not.toContain("late")
  })

  it("writes only when the open tabs changed", async () => {
    const kept = disk()
    const { store, openPage } = await started(kept)
    openPage(loose, "https://shop.test/")
    const { writes } = kept
    store.dispatch(placesActions.projectShown({ project: "desktop", draftId: "d" }))
    store.dispatch(placesActions.leadShown({ project: "desktop", draftId: "d" }))
    expect(kept.writes).toBe(writes)
  })

  it("starts with no tabs, and goes on, when storage refuses", async () => {
    const warned = vi.spyOn(console, "warn").mockImplementation(() => undefined)
    const refuse = () => {
      throw new Error("full")
    }
    const { openPage, tabs } = await started(
      keptTabsStorage(() => ({ getItem: refuse, setItem: refuse })),
    )
    openPage(loose, "https://shop.test/")
    expect(tabs(loose)).toEqual(["web:1"])
    expect(tabs(leadTab)).toEqual([])
    expect(warned).toHaveBeenCalled()
    warned.mockRestore()
  })
})
