import { describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../../workspace/application/question-flights"
import type { KeptText } from "../../../workspace/application/ports"
import { workspaceActions } from "../../../workspace"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  summary,
  testIndex,
} from "../../../workspace/testing"
import { chatTabId, leadTab } from "../../model/project-tabs"
import { keptTabsStorage } from "../storage/kept-tabs"
import { placesActions, tabsOf, type PlacesState } from "./places-slice"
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

const listedAs = (index: ReturnType<typeof testIndex>) => ({
  index,
  draftId: `id-${++ids}`,
  read: "later",
})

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

  it("drops a chat and a project that went away while Nessa was closed", async () => {
    const kept = disk()
    kept.text = JSON.stringify({
      places: [
        {
          place: "desktop",
          front: 0,
          tabs: [
            { kind: "chat", sessionId: "deleted" },
            { kind: "chat", sessionId: "a" },
          ],
        },
        { place: "removed", front: 0, tabs: [{ kind: "tasks" }] },
      ],
      parked: [{ place: "desktop", tab: { kind: "chat", sessionId: "deleted too" } }],
    })
    const { places, tabs } = await started(kept)
    expect(tabs("desktop")).toEqual([chatTabId("a")])
    expect(Object.keys(places().projects)).toEqual(["desktop"])
    expect(places().parking.parked).toEqual([])
  })

  it("waits for a computer that has not answered, then checks its tabs too", async () => {
    const [project, chat, gone] = ["p", "c", "x"].map((id) => qualifyEntityId("box", id))
    const kept = disk()
    kept.text = JSON.stringify({
      places: [
        {
          place: project,
          front: 0,
          tabs: [
            { kind: "chat", sessionId: chat },
            { kind: "chat", sessionId: gone },
          ],
        },
      ],
    })
    const { store, tabs } = await started(kept)
    expect(tabs(project)).toEqual([chatTabId(chat), chatTabId(gone)])
    store.dispatch(placesActions.projectShown({ project: "desktop", draftId: "d" }))
    expect(kept.text).toContain(project)

    const index = testIndex()
    store.dispatch(
      workspaceActions.indexLoaded(
        listedAs({
          ...index,
          channels: [
            ...index.channels,
            { id: project, name: "p", sectionId: "labs", private: false, topic: "" },
          ],
          sessions: [...index.sessions, summary(chat, project, 10)],
        }),
      ),
    )
    expect(tabs(project)).toEqual([chatTabId(chat)])

    store.dispatch(workspaceActions.indexLoaded(listedAs(testIndex())))
    expect(tabs(project)).toEqual([])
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
