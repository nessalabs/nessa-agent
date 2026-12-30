import { describe, expect, it } from "vitest"
import { loadWorkspace } from "../../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../../workspace/testing"
import type { WorkspaceIndex } from "../../../workspace/model/workspace-index"
import { appSpaceOf } from "../../model/space"
import { answerAppOpenings, listApps, openAppTabOnceReady } from "./app-tabs-commands"
import { placesActions, tabsOf, type PlacesState } from "./places-slice"
import {
  askInNewChat,
  chooseInNewTab,
  newChatInNewTab,
  newChatTab,
  showProject,
  type ChatStart,
} from "./project-tabs-commands"

const own = "desktop"
const elsewhere = "gateway"
const space = appSpaceOf("planner")
const apps = [{ appId: "planner", project: own, keepsChats: true }]

const full = testIndex()
const lacking: WorkspaceIndex = {
  ...full,
  channels: full.channels.filter(({ id }) => id !== own),
  sessions: full.sessions.filter(({ channelId }) => channelId !== own),
}

type Answer = "listed" | "lacking" | "failed"

async function window() {
  const reads: ((answer: Answer) => void)[] = []
  let held = false
  const store = testStore({
    ...fakeSource(lacking),
    index: () =>
      held
        ? new Promise<WorkspaceIndex>((resolve, reject) =>
            reads.push((answer) =>
              answer === "failed"
                ? reject(new Error("no answer"))
                : resolve(answer === "listed" ? full : lacking),
            ),
          )
        : Promise.resolve(lacking),
  })
  await store.dispatch(loadWorkspace())
  await settle()
  held = true
  const places = (): PlacesState => store.getState().issues.places
  const drafts = () => Object.values(store.getState().workspace.drafts)
  const chatsIn = (project: string) =>
    drafts().filter(({ channelId }) => channelId === project).length
  return { store, reads, places, drafts, chatsIn }
}

async function inChats() {
  const opened = await window()
  const { store, reads, places } = opened
  store.dispatch(listApps(apps))
  expect(reads).toHaveLength(1)
  reads.shift()?.("lacking")
  await settle()
  store.dispatch(showProject(space))
  store.dispatch(placesActions.newTabAdded({ project: space }))
  const newTab = tabsOf(places(), space).front
  return { ...opened, newTab }
}

describe("[SPACE-008|property] a new chat in an app whose project was not read yet", () => {
  it("reads the projects once when an app gains one", async () => {
    const { store, reads, places } = await window()
    store.dispatch(listApps(apps))
    store.dispatch(listApps([...apps]))
    expect(reads).toHaveLength(1)
    reads[0]?.("listed")
    await settle()
    expect(store.getState().workspace.channels.map(({ id }) => id)).toContain(own)
    store.dispatch(showProject(space))
    expect(await store.dispatch(newChatTab(space))).toBe("started")
    expect(reads).toHaveLength(1)
    expect(places().shown).toEqual({ kind: "project", project: space })
  })

  it("does not read them for a project it has", async () => {
    const { store, reads } = await window()
    store.dispatch(listApps([{ ...apps[0]!, project: elsewhere }]))
    expect(reads).toHaveLength(0)
  })

  const ways = [
    ["the Chats tab", (_: string) => newChatTab(space)],
    ["the New tab", (tab: string) => newChatInNewTab(space, tab)],
    ["an ask", (tab: string) => askInNewChat(space, "hey", tab)],
  ] as const

  it.each(
    ways.flatMap(([name, start]) =>
      (["listed", "lacking", "failed"] as const).flatMap((answer) =>
        [false, true].map((leaves) => [name, answer, leaves, start] as const),
      ),
    ),
  )("from %s, read %s, left first: %s", async (name, answer, leaves, start) => {
    const { store, reads, places, drafts, chatsIn, newTab } = await inChats()
    if (name === "the Chats tab")
      store.dispatch(chooseInNewTab(space, newTab, { kind: "chats" }))
    const before = tabsOf(places(), space)
    const had = drafts().length
    const outcome = store.dispatch(start(newTab))
    expect(drafts()).toHaveLength(had)
    if (leaves) store.dispatch(showProject(elsewhere))
    reads.shift()?.(answer)
    const expected: ChatStart = leaves
      ? "left"
      : answer === "listed"
        ? "started"
        : "unlisted"
    expect(await outcome).toBe(expected)
    await settle()
    expect(places().shown).toEqual({
      kind: "project",
      project: leaves ? elsewhere : space,
    })
    if (expected === "started") {
      const { tabs, front } = tabsOf(places(), space)
      const tab = tabs.find(({ id }) => id === front)
      if (tab?.kind !== "chat") throw new Error(`${tab?.kind} is in front`)
      const { drafts: kept, sessions } = store.getState().workspace
      const chat = kept[tab.sessionId] ?? sessions[tab.sessionId]
      expect(chat?.channelId).toBe(own)
    } else {
      expect(chatsIn(own)).toBe(0)
      expect(tabsOf(places(), space)).toEqual(before)
    }
  })

  it("[SPACE-008|unit|asked-twice] starts one chat when asked twice", async () => {
    const { store, reads, chatsIn } = await inChats()
    const asked = [store.dispatch(newChatTab(space)), store.dispatch(newChatTab(space))]
    for (const answer of reads) answer("listed")
    expect((await Promise.all(asked)).sort()).toEqual(["left", "started"])
    expect(chatsIn(own)).toBe(1)
  })

  it("waits when the app itself asks, and gives up when the wait ends", async () => {
    for (const comes of [true, false]) {
      const { store, chatsIn, places } = await inChats()
      store.dispatch(answerAppOpenings("planner", ["newSession"]))
      store.dispatch(showProject(space))
      const front = tabsOf(places(), space).front
      const outcomes: string[] = []
      let expire = () => {}
      openAppTabOnceReady(
        store,
        () => ({
          appId: "planner",
          tab: { kind: "newSession" },
          inView: { kind: "newTab", tab: front },
        }),
        (_ms, run) => {
          expire = run
          return () => {}
        },
        ({ kind }) => outcomes.push(kind),
      )
      expect(outcomes).toEqual([])
      if (comes)
        store.dispatch({
          type: "workspace/indexLoaded",
          payload: { index: full, draftId: "d", read: "later" },
        } as never)
      else expire()
      await settle()
      expect(outcomes).toEqual([comes ? "opened" : "notLoaded"])
      expect(chatsIn(own)).toBe(comes ? 1 : 0)
    }
  })

  it("lists a chat of the app once its project is read", async () => {
    const { store, reads } = await window()
    store.dispatch(listApps(apps))
    reads[0]?.("listed")
    await settle()
    expect(
      Object.values(store.getState().workspace.sessions).some(
        ({ channelId }) => channelId === own,
      ),
    ).toBe(true)
  })
})
