import { describe, expect, it } from "vitest"
import {
  loadWorkspace,
  newSession,
  showContent,
} from "../../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../../workspace/testing"
import type { WorkspaceIndex } from "../../../workspace/model/workspace-index"
import type { FilePart } from "../../../workspace/model/transcript"
import { appSpaceOf } from "../../model/space"
import { answerAppOpenings, listApps, openAppTabOnceReady } from "./app-tabs-commands"
import { placesActions, tabsOf, type PlacesState } from "./places-slice"
import {
  askInNewChat,
  chooseInNewTab,
  newChatInNewTab,
  newChatTab,
  openArtifactTab,
  showArtifactChat,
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
  it("reads the projects when an app gains one", async () => {
    const { store, reads, places } = await window()
    store.dispatch(listApps(apps))
    expect(reads).toHaveLength(1)
    reads[0]?.("listed")
    await settle()
    expect(store.getState().workspace.channels.map(({ id }) => id)).toContain(own)
    store.dispatch(showProject(space))
    expect(await store.dispatch(newChatTab(space))).toBe("started")
    expect(reads).toHaveLength(1)
    expect(places().shown).toEqual({ kind: "project", project: space })
  })

  it("reads them again at the next listing when the read failed", async () => {
    const { store, reads } = await window()
    store.dispatch(listApps(apps))
    reads.shift()?.("failed")
    await settle()
    expect(reads).toHaveLength(0)
    store.dispatch(listApps([...apps]))
    expect(reads).toHaveLength(1)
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

  it.each([
    ["all tasks", placesActions.allShown()],
    ["the Agents overview", showContent({ content: "agents" })],
  ])(
    "[SPACE-008|unit|left-while-reading] starts none after going to %s",
    async (_, away) => {
      const { store, reads, chatsIn } = await inChats()
      const outcome = store.dispatch(newChatTab(space))
      store.dispatch(away as never)
      reads.shift()?.("listed")
      expect(await outcome).toBe("left")
      expect(chatsIn(own)).toBe(0)
    },
  )

  it.each([
    [
      "another project",
      showProject(elsewhere),
      (tab: string) => [
        showProject(space),
        placesActions.tabSelected({ project: space, tab, draftId: "d" }),
      ],
    ],
    [
      "the Agents overview",
      showContent({ content: "agents" }),
      () => [showContent({ content: "panes" })],
    ],
  ])(
    "[SPACE-008|unit|left-while-reading] starts none after going to %s and back",
    async (_, away, back) => {
      const { store, reads, places, chatsIn, newTab } = await inChats()
      const seen = () => [
        places().shown,
        tabsOf(places(), space).front,
        store.getState().workspace.content,
      ]
      const before = seen()
      const outcome = store.dispatch(newChatTab(space))
      store.dispatch(away as never)
      expect(seen()).not.toEqual(before)
      for (const step of back(newTab)) store.dispatch(step as never)
      expect(seen()).toEqual(before)
      reads.shift()?.("listed")
      expect(await outcome).toBe("left")
      expect(chatsIn(own)).toBe(0)
    },
  )

  it("starts none when the app is gone by the time the read answers", async () => {
    const { store, reads, places, chatsIn } = await inChats()
    const outcome = store.dispatch(newChatTab(space))
    store.dispatch(placesActions.appsListed({ apps: [] }))
    const before = places()
    reads.shift()?.("listed")
    expect(await outcome).toBe("refused")
    expect(chatsIn(own)).toBe(0)
    expect(places().shown).toEqual(before.shown)
  })

  it("[SPACE-008|unit|split-opens-nothing] opens no split in another project", async () => {
    const { store, drafts, places } = await inChats()
    const before = [drafts(), store.getState().workspace.panes, places()]
    store.dispatch(newSession({ beside: "right", channelId: own }))
    expect([drafts(), store.getState().workspace.panes, places()]).toEqual(before)
  })

  it.each(["listed", "failed"] as const)(
    "[SPACE-008|unit|chat-beside-an-artifact] shows a new chat beside an artifact only in its project, read %s",
    async (answer) => {
      const { store, reads, places, drafts } = await inChats()
      const file = { kind: "file", artifactId: "a1", name: "Plan" } as unknown as FilePart
      store.dispatch(openArtifactTab(space, { gatewayId: "local", file }))
      const tab = tabsOf(places(), space).front
      const outcome = store.dispatch(showArtifactChat(space, tab))
      reads.shift()?.(answer)
      expect(await outcome).toBe(answer === "listed" ? "started" : "unlisted")
      const at = tabsOf(places(), space).tabs.find(({ id }) => id === tab)
      if (at?.kind !== "artifact") throw new Error("no artifact tab")
      expect(at.chat.shown).toBe(answer === "listed")
      if (at.chat.shown)
        expect(drafts().find(({ id }) => id === at.chat.sessionId)?.channelId).toBe(own)
    },
  )

  it("shows a chat it holds beside an artifact without waiting for the project", async () => {
    const { store, reads, places } = await inChats()
    const sessionId = Object.keys(store.getState().workspace.sessions)[0] ?? ""
    const file = { kind: "file", artifactId: "a1", name: "Plan" } as unknown as FilePart
    store.dispatch(openArtifactTab(space, { gatewayId: "local", sessionId, file }))
    const tab = tabsOf(places(), space).front
    expect(await store.dispatch(showArtifactChat(space, tab))).toBe("started")
    expect(reads).toHaveLength(0)
    const at = tabsOf(places(), space).tabs.find(({ id }) => id === tab)
    expect(at).toMatchObject({ chat: { shown: true, sessionId } })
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
