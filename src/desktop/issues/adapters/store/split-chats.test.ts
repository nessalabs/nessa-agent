import { expect, it } from "vitest"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { DEFAULT_CHANNEL_ID } from "../../../workspace/model/gateway-id"
import {
  fakeSource,
  settle,
  shownIn,
  testIndex,
  testStore,
} from "../../../workspace/testing"
import { generalSpaceOf } from "../../model/general-tabs"
import { canParkPane, parkPane, showProject } from "./project-tabs-commands"
import { placesActions, tabsOf } from "./places-slice"

const space = generalSpaceOf("one")
const room = { width: 2400, height: 900, spare: 240 }
const chats = ["x", "y", "z"] as const

async function start(beside: readonly string[] = ["y", "z"], place = space, first = "x") {
  const base = testIndex()
  const channel = base.channels[0]!
  const session = base.sessions[0]!
  const store = testStore(
    fakeSource({
      ...base,
      channels: [
        ...base.channels.map((each) =>
          each.id === "desktop"
            ? { ...each, coordinatorConversationId: "a", coordinatorOn: true }
            : each,
        ),
        { ...channel, id: DEFAULT_CHANNEL_ID, name: "conversations" },
        ...["q", "r"].map((id) => ({ ...channel, id, name: id })),
      ],
      sessions: [
        ...base.sessions,
        ...chats.map((id) => ({
          ...session,
          id,
          title: id,
          channelId: DEFAULT_CHANNEL_ID,
        })),
        ...["q", "r"].map((id) => ({ ...session, id, title: id, channelId: id })),
      ],
    }),
    () => room,
  )
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(showProject(place))
  store.dispatch(placesActions.newTabAdded({ project: place }))
  store.dispatch(
    placesActions.newTabChosen({
      project: place,
      tab: tabs(store, place).front,
      choice: first === "a" ? { kind: "lead" } : { kind: "chat", sessionId: first },
      draftId: "d",
    }),
  )
  for (const sessionId of beside)
    store.dispatch(workspaceActions.openedBeside({ sessionId, room }))
  return store
}

type Store = Awaited<ReturnType<typeof start>>

const tabs = (store: Store, at = space) => tabsOf(store.getState().issues.places, at)
const ids = (store: Store, at = space) => tabs(store, at).tabs.map((tab) => tab.id)
const shown = (store: Store) => shownIn(store.getState().workspace.panes)
const place = (store: Store) => store.getState().issues.places.shown
const parked = (store: Store) =>
  store.getState().issues.places.parking.parked.map((each) => each.key)
const paneOf = (store: Store, id: string) =>
  panesOf(store.getState().workspace.panes!)[shown(store).indexOf(id)]!.key
const close = (store: Store, id: string) =>
  store.dispatch(workspaceActions.paneClosed({ pane: paneOf(store, id), draftId: "d2" }))

it.each(chats)(
  "[SPLITCHAT-001|integration|only-that-pane] closes %s and keeps the other two in their Recents entry",
  async (id) => {
    const store = await start()
    close(store, id)
    const left = chats.filter((each) => each !== id)
    expect(shown(store)).toEqual(left)
    expect(place(store)).toEqual({ kind: "project", project: space })
    expect(ids(store)).toHaveLength(1)
    expect(left.map((each) => `chat:${each}`)).toContain(ids(store)[0])
    expect(tabs(store).front).toBe(ids(store)[0])
  },
)

it("[SPLITCHAT-001|integration|tab-keeps-its-place] hands a project's tab on where it stood", async () => {
  const store = await start(["c"], "desktop", "b")
  store.dispatch(placesActions.taskTabOpened({ project: "desktop", issueId: "i1" }))
  close(store, "b")
  expect(shown(store)).toEqual(["c"])
  expect(ids(store, "desktop")).toEqual(["chat:c", "task:i1"])
  expect(tabs(store, "desktop").front).toBe("chat:c")
})

it("[SPLITCHAT-001|integration|parked-in-front] keeps the chat beside a parked one that closes", async () => {
  const store = await start([])
  store.dispatch(placesActions.tabParked({ project: space, tab: "chat:x" }))
  store.dispatch(placesActions.parkedShown({ key: `${space}/chat:x` }))
  store.dispatch(workspaceActions.openedBeside({ sessionId: "y", room }))
  close(store, "x")
  expect(shown(store)).toEqual(["y"])
  expect(parked(store)).toEqual([])
  expect(ids(store)).toEqual(["chat:y"])
})

it("[SPLITCHAT-002|integration|last-pane] closes the tab with its last pane", async () => {
  const store = await start([])
  close(store, "x")
  expect(ids(store)).toEqual([])
  expect(place(store)).toEqual({ kind: "project", project: space })
})

it.each(chats)(
  "[SPLITCHAT-005|integration|park-one] parks %s out of the split and keeps the rest",
  async (id) => {
    const store = await start()
    expect(store.dispatch(parkPane(paneOf(store, id)))).toBe(true)
    expect(shown(store)).toEqual(chats.filter((each) => each !== id))
    expect(parked(store)).toEqual([`${space}/chat:${id}`])
    expect(ids(store)).toHaveLength(1)
    expect(ids(store)).not.toContain(`chat:${id}`)
  },
)

it("[SPLITCHAT-005|integration|park-page] parks a page out of the split as the same page", async () => {
  const store = await start(["y"])
  store.dispatch(
    placesActions.pageAdded({ project: space, url: "https://one.test/", private: false }),
  )
  const page = tabs(store).tabs.find((tab) => tab.kind === "browser")!
  store.dispatch(workspaceActions.openedPageBeside({ pageId: page.id, room }))
  store.dispatch(parkPane(paneOf(store, `page ${page.id}`)))
  expect(shown(store)).toEqual(["x", "y"])
  expect(store.getState().issues.places.parking.parked).toEqual([
    { key: `${space}/${page.id}`, project: space, tab: page },
  ])
})

it("[SPLITCHAT-005|integration|alone] parks the tab itself when the chat stands alone", async () => {
  const store = await start([])
  store.dispatch(parkPane(paneOf(store, "x")))
  expect(ids(store)).toEqual([])
  expect(parked(store)).toEqual([`${space}/chat:x`])
})

it("[SPLITCHAT-005|integration|not-offered] offers no parking for the lead chat or an unsent one", async () => {
  const lead = await start(["x"], "desktop", "a")
  expect(shown(lead)).toEqual(["a", "x"])
  expect(lead.dispatch(canParkPane(paneOf(lead, "a")))).toBe(false)
  expect(lead.dispatch(canParkPane(paneOf(lead, "x")))).toBe(true)
  const unsent = await start([])
  unsent.dispatch(
    workspaceActions.draftCreated({
      draftId: "new",
      channelId: DEFAULT_CHANNEL_ID,
      restore: false,
      beside: "right",
      room,
    }),
  )
  expect(shown(unsent)).toEqual(["x", "new"])
  expect(unsent.dispatch(canParkPane(paneOf(unsent, "new")))).toBe(false)
})

const select = (store: Store, tab: string, at = space) =>
  store.dispatch(placesActions.tabSelected({ project: at, tab, draftId: "d3" }))
const open = (store: Store, sessionId: string, at: string) => {
  store.dispatch(showProject(at))
  store.dispatch(placesActions.newTabAdded({ project: at }))
  store.dispatch(
    placesActions.newTabChosen({
      project: at,
      tab: tabs(store, at).front,
      choice: { kind: "chat", sessionId },
      draftId: "d4",
    }),
  )
}
const beside = (store: Store, sessionId: string) =>
  store.dispatch(workspaceActions.openedBeside({ sessionId, room }))

it("[SPLITCHAT-001|integration|keeps-other-split] prefers a chat without a split of its own, and loses none", async () => {
  const store = await start(["b"], generalSpaceOf("two"), "y")
  open(store, "x", space)
  beside(store, "y")
  beside(store, "z")
  close(store, "x")
  expect(shown(store)).toEqual(["y", "z"])
  expect(ids(store)).toEqual(["chat:z"])
  close(store, "z")
  expect(shown(store)).toEqual(["y", "b"])
  expect(place(store)).toEqual({ kind: "project", project: generalSpaceOf("two") })
})

it("[SPLITCHAT-001|integration|lead-forgets-its-split] opens the lead alone after its pane was closed", async () => {
  const store = await start(["x", "y"], "desktop", "a")
  open(store, "b", "desktop")
  select(store, "lead", "desktop")
  expect(shown(store)).toEqual(["a", "x", "y"])
  close(store, "a")
  expect(shown(store)).toEqual(["x", "y"])
  select(store, "lead", "desktop")
  expect(shown(store)).toEqual(["a"])
})

it("[SPLITCHAT-005|integration|carried-chat-only] parks nothing once the pane shows something else", async () => {
  const store = await start()
  expect(store.dispatch(parkPane(paneOf(store, "y"), "x"))).toBe(false)
  expect(shown(store)).toEqual(chats)
})

it("[SPLITCHAT-005|integration|keeps-focus] leaves the keyboard where it was when a chat with a tab of its own is parked", async () => {
  const store = await start(["d"], "desktop", "c")
  open(store, "b", "desktop")
  beside(store, "c")
  beside(store, "d")
  const focused = paneOf(store, "d")
  store.dispatch(workspaceActions.focusPane({ pane: focused }))
  expect(store.dispatch(parkPane(paneOf(store, "c")))).toBe(true)
  expect(shown(store)).toEqual(["b", "d"])
  expect(store.getState().workspace.panes!.focused).toBe(focused)
})

it("[SPLITCHAT-005|integration|foreign-chat] does not offer another project's chat for parking", async () => {
  const store = await start([], "desktop", "b")
  const other = Object.values(store.getState().workspace.sessions).find(
    (each) => !["desktop", DEFAULT_CHANNEL_ID].includes(each!.channelId),
  )!
  beside(store, other.id)
  expect(store.dispatch(canParkPane(paneOf(store, other.id)))).toBe(false)
})

const addPage = (store: Store, url: string, at: string) => {
  store.dispatch(placesActions.pageAdded({ project: at, url, private: false }))
  return tabs(store, at)
    .tabs.filter((tab) => tab.kind === "browser")
    .at(-1)!.id
}

it.each(["close", "park"] as const)(
  "[SPLITCHAT-001|integration|page-beside-page] keeps the page beside a page on %s",
  async (how) => {
    const store = await start([], "desktop", "c")
    const one = addPage(store, "https://one.test/", "desktop")
    select(store, one, "desktop")
    beside(store, "b")
    const two = addPage(store, "https://two.test/", "desktop")
    select(store, two, "desktop")
    store.dispatch(workspaceActions.openedPageBeside({ pageId: one, room }))
    expect(shown(store)).toEqual([`page ${two}`, `page ${one}`])
    if (how === "close") close(store, `page ${two}`)
    else store.dispatch(parkPane(paneOf(store, `page ${two}`)))
    expect(shown(store)).toEqual([`page ${one}`])
    expect(tabs(store, "desktop").front).toBe(one)
  },
)

it("[SPLITCHAT-001|integration|foreign-chats] keeps every other pane when another project's chat has a split of its own", async () => {
  const store = await start([], "desktop", "b")
  open(store, "q", "q")
  beside(store, "x")
  store.dispatch(showProject("desktop"))
  select(store, "chat:b", "desktop")
  beside(store, "r")
  beside(store, "q")
  close(store, "b")
  expect(shown(store)).toEqual(["r", "q"])
  expect(place(store)).toEqual({ kind: "project", project: "r" })
})

it("[SPLITCHAT-005|integration|lead-in-recents] parks no project's lead from Recents, nor makes it a tab there", async () => {
  const store = await start(["a"])
  expect(shown(store)).toEqual(["x", "a"])
  expect(store.dispatch(canParkPane(paneOf(store, "a")))).toBe(false)
  close(store, "x")
  expect(shown(store)).toEqual(["a"])
  expect(ids(store)).toEqual([])
  expect(place(store)).toEqual({ kind: "project", project: "desktop" })
})

it.each(["close", "park"] as const)(
  "[SPLITCHAT-005|integration|keyboard-in-saved-split] keeps the keyboard when %s brings a saved split back",
  async (how) => {
    const store = await start(["c"], "desktop", "b")
    store.dispatch(workspaceActions.focusPane({ pane: paneOf(store, "c") }))
    open(store, "x", "desktop")
    beside(store, "b")
    if (how === "close") close(store, "x")
    else store.dispatch(parkPane(paneOf(store, "x")))
    expect(shown(store)).toEqual(["b", "c"])
    expect(store.getState().workspace.panes!.focused).toBe(paneOf(store, "b"))
  },
)
