import { expect, it } from "vitest"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import { selectPaneClosable } from "../../../workspace/adapters/store/selectors"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import {
  fakeSource,
  settle,
  shownIn,
  testIndex,
  testStore,
} from "../../../workspace/testing"
import { generalSpaceOf, isGeneral } from "../../model/general-tabs"
import { stripTabs } from "../../model/page-panes"
import { projectLanding } from "./link-landing"
import { closeTab, parkSpace, selectTab, showProject } from "./project-tabs-commands"
import { selectHeldPages } from "./project-tabs-root"
import { placesActions, tabsOf } from "./places-slice"

const project = "desktop"
const space = generalSpaceOf("one")
const room = { width: 1400, height: 900, spare: 240 }

async function start(coordinator = false, across = room) {
  const base = testIndex()
  const store = testStore(
    fakeSource({
      ...base,
      channels: base.channels.map((channel) =>
        coordinator && channel.id === project
          ? { ...channel, coordinatorConversationId: "a", coordinatorOn: true }
          : channel,
      ),
    }),
    () => across,
  )
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(showProject(project))
  return store
}

type Store = Awaited<ReturnType<typeof start>>

const open = (store: Store, url: string) => {
  store.dispatch(placesActions.browserOpened({ project, url }))
  return tabsOf(store.getState().issues.places, project).front
}
const chat = (store: Store, sessionId: string) =>
  store.dispatch(workspaceActions.openSession({ sessionId }))
const beside = (store: Store, pageId: string) =>
  store.dispatch(workspaceActions.openedPageBeside({ pageId, room }))
const shown = (store: Store) => shownIn(store.getState().workspace.panes)
const front = (store: Store, at = project) =>
  tabsOf(store.getState().issues.places, at).front
const strip = (store: Store, at = project) =>
  stripTabs(
    tabsOf(store.getState().issues.places, at).tabs,
    selectHeldPages(store.getState()),
  ).map((tab) => tab.id)
const records = (store: Store, at = project) =>
  tabsOf(store.getState().issues.places, at).tabs.map((tab) => tab.id)
const paneOf = (store: Store, shows: string) => {
  const panes = panesOf(store.getState().workspace.panes!)
  return panes[shown(store).indexOf(shows)]!.key
}

it("[TABSPLIT-002|integration|page-in-front] draws a page in front in the panes and opens a chat beside it", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  expect(shown(store)).toEqual([`page ${page}`])
  expect(selectPaneClosable(store.getState(), paneOf(store, `page ${page}`))).toBe(false)
  store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
  expect(shown(store)).toEqual([`page ${page}`, "b"])
  expect(front(store)).toBe(page)
  const second = open(store, "https://two.test/")
  expect(shown(store)).toEqual([`page ${second}`])
  store.dispatch(selectTab(project, page))
  expect(shown(store)).toEqual([`page ${page}`, "b"])
})

it("[TABSPLIT-002|integration|page-beside] puts a page beside a chat and takes its tab out of the strip", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  chat(store, "b")
  beside(store, page)
  expect(shown(store)).toEqual(["b", `page ${page}`])
  expect(front(store)).toBe("chat:b")
  expect(strip(store)).toEqual(["chat:b"])
  expect(records(store)).toContain(page)
  store.dispatch(placesActions.allShown())
  store.dispatch(showProject(project))
  expect(shown(store)).toEqual(["b", `page ${page}`])
})

it("[TABSPLIT-002|integration|page-by-coordinator] keeps a page beside the coordinator and still gives a chat its own tab", async () => {
  const store = await start(true)
  const page = open(store, "https://one.test/")
  store.dispatch(selectTab(project, "lead"))
  beside(store, page)
  expect(shown(store)).toEqual(["a", `page ${page}`])
  expect(front(store)).toBe("lead")
  store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
  expect(shown(store)).toEqual(["b"])
  store.dispatch(selectTab(project, "lead"))
  expect(shown(store)).toEqual(["a", `page ${page}`])
  store.dispatch(selectTab(project, page))
  store.dispatch(workspaceActions.openedBeside({ sessionId: "a", room }))
  store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
  expect(shown(store)).toEqual(["b"])
})

it("[TABSPLIT-003|integration|close-pane] closes the page with its pane and keeps what was beside it", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  chat(store, "b")
  beside(store, page)
  store.dispatch(
    workspaceActions.paneClosed({ pane: paneOf(store, `page ${page}`), draftId: "d" }),
  )
  expect(shown(store)).toEqual(["b"])
  expect(records(store)).toEqual(["chat:b"])

  const second = open(store, "https://two.test/")
  store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
  store.dispatch(
    workspaceActions.paneClosed({ pane: paneOf(store, `page ${second}`), draftId: "d" }),
  )
  expect(shown(store)).toEqual(["b"])
  expect(front(store)).toBe("chat:b")
  expect(records(store)).toEqual(["chat:b"])
})

it("[TABSPLIT-003|integration|close-tab] closes a held page with the tab that holds it", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  const other = open(store, "https://two.test/")
  chat(store, "b")
  beside(store, page)
  store.dispatch(closeTab(project, "chat:b"))
  expect(records(store)).toEqual([other])
  expect(shown(store)).toEqual([`page ${other}`])
})

it("[TABSPLIT-003|integration|close-neighbour] hands the front to the tab that holds the next page", async () => {
  const store = await start()
  open(store, "https://zero.test/")
  chat(store, "b")
  const page = open(store, "https://one.test/")
  const last = open(store, "https://two.test/")
  store.dispatch(selectTab(project, "chat:b"))
  beside(store, page)
  store.dispatch(selectTab(project, last))
  store.dispatch(closeTab(project, last))
  expect(front(store)).toBe("chat:b")
  expect(shown(store)).toEqual(["b", `page ${page}`])
})

it("[TABSPLIT-003|integration|replaced] gives a page its own tab back when another thing takes its pane", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  chat(store, "b")
  beside(store, page)
  chat(store, "c")
  expect(shown(store)).toEqual(["b", "c"])
  expect(strip(store)).toContain(page)
})

it("[TABSPLIT-003|integration|open-as-tab] moves a page out to its own tab and leaves the rest", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  chat(store, "b")
  beside(store, page)
  store.dispatch(selectTab(project, page))
  expect(shown(store)).toEqual([`page ${page}`])
  expect(strip(store)).toEqual([page, "chat:b"])
  store.dispatch(selectTab(project, "chat:b"))
  expect(shown(store)).toEqual(["b"])
})

it("[TABSPLIT-003|integration|dropped] drops a page beside a pane or in its place", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  const second = open(store, "https://two.test/")
  chat(store, "b")
  const target = paneOf(store, "b")
  store.dispatch(
    workspaceActions.pageDropped({ pageId: page, target, zone: "left", room }),
  )
  expect(shown(store)).toEqual([`page ${page}`, "b"])
  store.dispatch(
    workspaceActions.pageDropped({
      pageId: second,
      target: paneOf(store, `page ${page}`),
      zone: "center",
      room,
    }),
  )
  expect(shown(store)).toEqual([`page ${second}`, "b"])
  expect(strip(store)).toEqual([page, "chat:b"])
})

it("[TABSPLIT-001|integration|holder-moves] takes a held page along when its tab leaves the project or parks", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  chat(store, "b")
  beside(store, page)
  store.dispatch(placesActions.tabSpunOff({ project, tab: "chat:b", into: space }))
  expect(records(store)).toEqual([])
  expect(records(store, space).sort()).toEqual(["chat:b", page].sort())
  expect(shown(store)).toEqual(["b", `page ${page}`])
  store.dispatch(parkSpace(space, project))
  const { parked } = store.getState().issues.places.parking
  expect(parked.map((each) => each.tab.id)).toEqual(["chat:b"])
  expect(selectHeldPages(store.getState()).get(page)).toBe(parked[0]!.key)
})

it("[LINKPOP-005|integration|beside-offered] offers beside for a chat or a page in front, never for a peek or a list", async () => {
  const store = await start()
  const offered = () => store.dispatch(projectLanding.beside!.offered())
  open(store, "https://one.test/")
  expect(offered()).toBe(true)
  store.dispatch(placesActions.newTabAdded({ project }))
  store.dispatch(
    placesActions.newTabChosen({
      project,
      tab: front(store),
      choice: { kind: "chats" },
      draftId: "d",
    }),
  )
  expect(offered()).toBe(false)
  store.dispatch(placesActions.chatPeeked({ project, sessionId: "b", draftId: "d" }))
  expect(shown(store)).toEqual(["b"])
  expect(offered()).toBe(false)
})

it("[LINKPOP-005|integration|landing] opens a kept page as a tab, beside, or in a new space", async () => {
  const store = await start()
  const link = { url: "https://one.test/", private: false, sessionId: null }
  const tab = store.dispatch(projectLanding.open(link))
  expect(front(store)).toBe(tab)
  chat(store, "b")
  const other = store.dispatch(
    projectLanding.beside!.open({ ...link, url: "https://two.test/", private: true }),
  )
  expect(shown(store)).toEqual(["b", `page ${other}`])
  expect(
    tabsOf(store.getState().issues.places, project).tabs.find(({ id }) => id === other),
  ).toMatchObject({ url: "https://two.test/", private: true })
  store.dispatch(placesActions.allShown())
  const away = store.dispatch(projectLanding.open(link))
  const { shown: at } = store.getState().issues.places
  expect(at.kind === "project" && isGeneral(at.project)).toBe(true)
  expect(shown(store)).toEqual([`page ${away}`])
})

it("[LINKPOP-004|integration|own-tab] keeps a link in a tab of its own even when that address is open", async () => {
  const store = await start()
  const first = open(store, "https://one.test/")
  const kept = store.dispatch(
    projectLanding.open({
      url: "https://one.test/",
      private: false,
      sessionId: "gateway:b",
    }),
  )
  expect(kept).not.toBe(first)
  expect(front(store)).toBe(kept)
  expect(tabsOf(store.getState().issues.places, project).tabs).toEqual([
    { kind: "browser", id: first, url: "https://one.test/", title: null },
    {
      kind: "browser",
      id: kept,
      url: "https://one.test/",
      title: null,
      origin: "gateway:b",
    },
  ])
})

it("[TABSPLIT-003|integration|close-parked-pane] closes a parked page with its own pane", async () => {
  const store = await start()
  const page = open(store, "https://one.test/")
  store.dispatch(placesActions.tabParked({ project, tab: page }))
  store.dispatch(placesActions.parkedShown({ key: `${project}/${page}` }))
  store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
  expect(shown(store)).toEqual([`page ${page}`, "b"])
  store.dispatch(
    workspaceActions.paneClosed({ pane: paneOf(store, `page ${page}`), draftId: "d" }),
  )
  expect(shown(store)).toEqual(["b"])
  expect(store.getState().issues.places.parking.parked).toEqual([])
  expect(Object.keys(store.getState().workspace.tabLayouts)).not.toContain(
    `${project}/${page}`,
  )
})

it("[LINKPOP-004|integration|no-room] leaves a parked page in front when the pop-up's page finds no room beside it", async () => {
  const store = await start(false, { width: 300, height: 200, spare: 0 })
  const page = open(store, "https://one.test/")
  chat(store, "b")
  store.dispatch(placesActions.tabParked({ project, tab: page }))
  const { parking } = store.getState().issues.places
  store.dispatch(placesActions.parkedShown({ key: parking.parked[0]!.key }))
  const before = store.getState().issues.places
  expect(before.parking.front).not.toBeNull()
  const pageId = store.dispatch(
    projectLanding.beside!.open({
      url: "https://two.test/",
      private: false,
      sessionId: null,
    }),
  )
  expect(pageId).toBeNull()
  expect(store.getState().issues.places.parking).toEqual(before.parking)
  expect(records(store)).toEqual(["chat:b"])
})
