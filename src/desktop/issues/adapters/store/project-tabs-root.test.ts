import { describe, expect, it } from "vitest"
import { loadWorkspace, openSession } from "../../../workspace/adapters/store/commands"
import {
  selectFocusedSessionId,
  selectInFront,
  selectProjects,
} from "../../../workspace/adapters/store/selectors"
import { paneIds, paneShowingItem } from "../../../workspace/application/workspace-state"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { appItem, paneItemKey, terminalItem } from "../../../workspace/model/pane-item"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import type { TerminalEntry } from "../../../workspace/model/terminal"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../../workspace/testing"
import {
  leadTab,
  neighbourOf,
  terminalTabId,
  type NewTabChoice,
} from "../../model/project-tabs"
import { issuesActions } from "./issues-store"
import {
  chooseInNewTab,
  closeTab,
  newChatTab,
  peekChat,
  pickChat,
  selectTab,
  showLead,
  showProject,
} from "./project-tabs-commands"
import { openPages, pageProject, tabsOf, type PlacesState } from "./places-slice"
import { taskShown } from "../../ui/needs-you-link"
import { projectLanding } from "./link-landing"
import { isGeneral } from "../../model/general-tabs"
import { selectHeldPages, tabKeyOf } from "./project-tabs-root"
import { pagesOf, projectOfKey } from "../../model/page-panes"

function fromNewTab(
  store: {
    dispatch: (action: never) => unknown
    getState: () => { issues: { places: PlacesState } }
  },
  project: string,
  choice: NewTabChoice,
) {
  const dispatch = store.dispatch as (action: unknown) => unknown
  dispatch(issuesActions.newTabAdded({ project }))
  const tab = tabsOf(store.getState().issues.places, project).front
  dispatch(chooseInNewTab(project, tab, choice))
}
import { panesOf } from "../../../split-panes/model/pane-layout"

const projects = ["desktop", "gateway"] as const
const lead = (project: string) => `lead-${project}`
const termId = (n: number) => `t_${n.toString(16).padStart(32, "0")}`
const shell = (n: number, channelId: string, title = "zsh"): TerminalEntry => ({
  id: termId(n),
  title,
  kind: "shell",
  channelId,
  requestId: `req-${n}`,
  folder: "/tmp/project",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_000 + n,
  state: "running",
})

function random(seed: number) {
  let value = seed >>> 0
  return (n: number) => {
    value = (value + 0x6d2b79f5) >>> 0
    let t = value
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) % n
  }
}

async function start(
  extend: (index: ReturnType<typeof testIndex>) => ReturnType<typeof testIndex> = (
    index,
  ) => index,
) {
  const base = extend(testIndex())
  const index = {
    ...base,
    channels: base.channels.map((channel) =>
      projects.includes(channel.id as (typeof projects)[number])
        ? { ...channel, coordinatorConversationId: lead(channel.id), coordinatorOn: true }
        : channel,
    ),
  }
  const store = testStore(fakeSource(index))
  await store.dispatch(loadWorkspace())
  await settle()
  return store
}

type Store = Awaited<ReturnType<typeof start>>

function checkPages(store: Store, step: string) {
  const { workspace, issues } = store.getState()
  const front = tabKeyOf(issues.places)
  const layouts = Object.entries(workspace.tabLayouts).filter(([key]) => key !== front)
  const drawn = [workspace.panes, ...layouts.map(([, layout]) => layout)].flatMap(pagesOf)
  expect(new Set(drawn).size, `${step}: a page in two panes`).toBe(drawn.length)
  const open = openPages(issues.places)
  const parked = new Set(
    issues.places.parking.parked.flatMap(({ tab }) =>
      tab.kind === "browser" ? [tab.id] : [],
    ),
  )
  expect(
    drawn.filter((page) => !open.has(page) && !parked.has(page)),
    `${step}: a pane shows a page that is closed`,
  ).toEqual([])
  for (const [page, holder] of selectHeldPages(store.getState())) {
    expect(
      pageProject(issues.places, page),
      `${step}: ${page} is not in the project of ${holder}`,
    ).toBe(projectOfKey(holder))
    expect(
      Object.values(issues.places.projects).map((tabs) => tabs.front),
      `${step}: ${page} is in front and in ${holder}'s panes`,
    ).not.toContain(page)
  }
}

function check(store: Store, step: string) {
  const state = store.getState()
  const places = state.issues.places
  for (const project of Object.keys(places.projects)) {
    const tabs = tabsOf(places, project)
    const ids = tabs.tabs.map((tab) => tab.id)
    expect(new Set(ids).size, `${step}: a tab open twice in ${project}`).toBe(ids.length)
    expect(
      tabs.front === leadTab || ids.includes(tabs.front),
      `${step}: ${project}'s front ${tabs.front} is not open`,
    ).toBe(true)
  }
  checkPages(store, step)
  if (places.shown.kind !== "project") return
  const tabs = tabsOf(places, places.shown.project)
  const front = tabs.tabs.find((tab) => tab.id === tabs.front)
  const shownIds = paneIds(state.workspace.panes)
  if (tabs.front === leadTab)
    expect(shownIds, `${step}: the lead tab's chat is in no pane`).toContain(
      lead(places.shown.project),
    )
  if (front?.kind === "chat")
    expect(shownIds, `${step}: the chat tab's chat is in no pane`).toContain(
      front.sessionId,
    )
  if (front?.kind === "browser" && places.parking.front === null)
    expect(
      pagesOf(state.workspace.panes),
      `${step}: the page tab's page is in no pane`,
    ).toContain(front.id)
  if (front?.kind === "terminal")
    expect(
      state.workspace.panes
        ? paneShowingItem(state.workspace.panes, terminalItem(front.terminalId))
        : undefined,
      `${step}: the terminal tab's terminal is in no pane`,
    ).toBeDefined()
  if (front?.kind === "chats" && front.peek !== null)
    expect(shownIds, `${step}: the peeked chat is in no pane`).toContain(front.peek)
  for (const tabs of Object.values(places.projects))
    for (const tab of tabs.tabs)
      if (tab.kind === "chats" && tab.peek !== null)
        expect(
          Object.hasOwn(state.workspace.sessions, tab.peek),
          `${step}: a peek at a session that is gone`,
        ).toBe(true)
}

function movePages(
  store: Store,
  project: string,
  pick: (n: number) => number,
  move: number,
) {
  const room = { width: 1400, height: 900, spare: 240 }
  const places = store.getState().issues.places
  const pages = tabsOf(places, project).tabs.filter((tab) => tab.kind === "browser")
  const pageId = pages[pick(Math.max(1, pages.length))]?.id
  const panes = store.getState().workspace.panes
  if (move === 22)
    store.dispatch(issuesActions.browserOpened({ project, url: "https://example.com" }))
  else if (move === 23 && pageId)
    store.dispatch(workspaceActions.openedPageBeside({ pageId, room }))
  else if (move === 24 && pageId && panes)
    store.dispatch(
      workspaceActions.pageDropped({
        pageId,
        target: panes.focused,
        zone: (["left", "right", "center"] as const)[pick(3)] ?? "center",
        room,
      }),
    )
  else if (move === 25)
    store.dispatch(workspaceActions.closeInFront({ draftId: "fresh" } as never))
  else if (move === 26 && pageId) store.dispatch(selectTab(project, pageId))
  else if (move === 27) {
    const tab = tabsOf(places, project).front
    store.dispatch(issuesActions.tabParked({ project, tab }))
  }
}

describe("project tabs against random runs", () => {
  it("keeps every tab once, the front tab open, and the drawn chat in front", async () => {
    for (let seed = 1; seed <= 40; seed += 1) {
      const store = await start()
      const pick = random(seed)
      for (let step = 0; step < 60; step += 1) {
        const project = projects[pick(projects.length)] as string
        const shown = store.getState().issues.places.shown
        const here = shown.kind === "project" ? shown.project : project
        const tabs = tabsOf(store.getState().issues.places, here).tabs
        const some = tabs.length ? tabs[pick(tabs.length)]?.id : undefined
        const move = pick(30)
        const name = `seed ${seed} step ${step} move ${move}`
        if (move === 0) store.dispatch(showProject(project))
        else if (move === 1) store.dispatch(showLead(project))
        else if (move === 2) fromNewTab(store, here, { kind: "tasks" })
        else if (move === 3)
          store.dispatch(
            issuesActions.taskTabOpened({ project: here, issueId: `i${pick(3)}` }),
          )
        else if (move === 4)
          store.dispatch(
            issuesActions.taskOpened({ project: here, issueId: `i${pick(3)}` }),
          )
        else if (move === 5) store.dispatch(issuesActions.backToList({ project: here }))
        else if (move === 6) fromNewTab(store, here, { kind: "browser", url: "" })
        else if (move === 7) store.dispatch(newChatTab(here))
        else if (move === 8 && some) store.dispatch(selectTab(here, some))
        else if (move === 9 && some) store.dispatch(closeTab(here, some))
        else if (move === 10)
          store.dispatch(openSession({ sessionId: "abcd"[pick(4)] as string }))
        else if (move === 11) store.dispatch(issuesActions.allShown())
        else if (move === 12) store.dispatch(issuesActions.newTaskAsked())
        else if (move === 13) fromNewTab(store, here, { kind: "chats" })
        else if (move === 20) store.dispatch(issuesActions.newTabAdded({ project: here }))
        else if (move === 21) {
          const sessionId = [lead(here), ..."abcd"][pick(5)] as string
          const front = tabsOf(store.getState().issues.places, here).front
          store.dispatch(chooseInNewTab(here, front, { kind: "chat", sessionId }))
        } else if (move === 14) {
          const before = tabsOf(store.getState().issues.places, here)
          const sessionId = [lead(here), ..."abcd"][pick(5)] as string
          const inTab = pick(2) === 1
          store.dispatch(pickChat(here, sessionId, inTab))
          const after = tabsOf(store.getState().issues.places, here)
          if (before.front === "chats" && inTab)
            expect(after.front, `${name}: Command-click moved the front`).toBe("chats")
          if (
            before.front === "chats" &&
            !inTab &&
            sessionId !== lead(here) &&
            !before.tabs.some((tab) => tab.id === `chat:${sessionId}`)
          )
            expect(
              after.tabs.map((tab) => tab.id),
              `${name}: the picked chat did not take the Chats tab's place`,
            ).toEqual(
              before.tabs.map((tab) =>
                tab.id === "chats" ? `chat:${sessionId}` : tab.id,
              ),
            )
        } else if (move === 15)
          store.dispatch(peekChat(here, [lead(here), ..."abcd"][pick(5)] as string))
        else if (move === 16) store.dispatch(peekChat(here, null))
        else if (move === 17)
          store.dispatch(
            workspaceActions.openedBeside({
              sessionId: "abcd"[pick(4)] as string,
              room: { width: 1400, height: 900, spare: 240 },
            }),
          )
        else if (move === 18) {
          const panes = store.getState().workspace.panes
          const keys = panes ? panesOf(panes).map((pane) => pane.key) : []
          const key = keys[pick(Math.max(1, keys.length))]
          if (key !== undefined) store.dispatch(workspaceActions.focusPane({ pane: key }))
        } else if (move === 19) {
          const panes = store.getState().workspace.panes
          const keys = panes ? panesOf(panes).map((pane) => pane.key) : []
          const key = keys[pick(Math.max(1, keys.length))]
          if (key !== undefined && keys.length > 1)
            store.dispatch(workspaceActions.paneClosed({ pane: key }))
        } else if (move === 28 || move === 29) {
          const app = { appId: "notes", view: ["main", "aside"][pick(2)] as string }
          store.dispatch(
            move === 28
              ? workspaceActions.openApp({
                  app,
                  room: { width: 1400, height: 900, spare: 240 },
                  draftId: "d",
                })
              : workspaceActions.openedAppBeside({
                  app,
                  room: { width: 1400, height: 900, spare: 240 },
                  draftId: "d",
                }),
          )
          const panes = store.getState().workspace.panes
          expect(
            panes && paneShowingItem(panes, appItem(app)),
            `${name}: the opened view is in no pane`,
          ).toBeTruthy()
        } else if (move >= 22) movePages(store, here, pick, move)
        check(store, name)
      }
    }
  })

  it("hands the front to the right neighbour, else the left, else the lead", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "tasks" })
    store.dispatch(issuesActions.taskTabOpened({ project: "desktop", issueId: "i1" }))
    store.dispatch(issuesActions.taskTabOpened({ project: "desktop", issueId: "i2" }))
    store.dispatch(selectTab("desktop", "task:i1"))
    const before = tabsOf(store.getState().issues.places, "desktop").tabs
    store.dispatch(closeTab("desktop", "task:i1"))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      neighbourOf(before, "task:i1"),
    )
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe("task:i2")
    store.dispatch(closeTab("desktop", "task:i2"))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe("tasks")
    store.dispatch(closeTab("desktop", "tasks"))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(leadTab)
    expect(selectFocusedSessionId(store.getState())).toBe(lead("desktop"))
  })

  it("follows a thread the workspace brings forward into its chat tab", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    const places = store.getState().issues.places
    expect(places.shown).toEqual({ kind: "project", project: "desktop" })
    expect(tabsOf(places, "desktop").front).toBe("chat:b")
  })

  it("keeps the tabs still while the drawn chat stays in a pane beside a split", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    store.dispatch(showLead("desktop"))
    const other = "d"
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(workspaceActions.openedBeside({ sessionId: other, room }))
    const panes = () => store.getState().workspace.panes
    expect(paneIds(panes())).toEqual(expect.arrayContaining([lead("desktop"), other]))
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "desktop",
    })
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(leadTab)
    for (const pane of panesOf(panes()!)) {
      store.dispatch(workspaceActions.focusPane({ pane: pane.key }))
      expect(store.getState().issues.places.shown).toEqual({
        kind: "project",
        project: "desktop",
      })
    }
    const leadPane = panesOf(panes()!).find((pane) => pane.item.includes(lead("desktop")))
    const besidePane = panesOf(panes()!).find((pane) => pane.item.includes(other))
    store.dispatch(workspaceActions.focusPane({ pane: besidePane!.key }))
    store.dispatch(workspaceActions.paneClosed({ pane: leadPane!.key }))
    expect(paneIds(panes())).toEqual([other])
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "gateway",
    })
    store.dispatch(showLead("desktop"))
    expect(paneIds(panes())).toEqual([lead("desktop")])
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    expect(paneIds(panes())).not.toContain(lead("desktop"))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe("chat:b")
  })

  it("follows Open thread into the chat tab when the pane already holds it", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    fromNewTab(store, "desktop", { kind: "tasks" })
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe("tasks")
    store.dispatch(openSession({ sessionId: "b" }))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe("chat:b")
    store.dispatch(issuesActions.allShown())
    store.dispatch(openSession({ sessionId: "b" }))
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "desktop",
    })
  })

  it("keeps one conversation behind the lead tab of a project with no lead", async () => {
    const store = await start()
    const project = store
      .getState()
      .workspace.channels.find((channel) => !projects.includes(channel.id as never))?.id
    expect(project).toBeDefined()
    const id = project as string
    store.dispatch(showProject(id))
    const drawn = selectFocusedSessionId(store.getState())
    const drafts = Object.keys(store.getState().workspace.drafts).length
    for (let round = 0; round < 3; round += 1) {
      fromNewTab(store, id, { kind: "tasks" })
      store.dispatch(selectTab(id, leadTab))
      store.dispatch(issuesActions.allShown())
      store.dispatch(showProject(id))
    }
    expect(selectFocusedSessionId(store.getState())).toBe(drawn)
    expect(Object.keys(store.getState().workspace.drafts).length).toBe(drafts)
  })

  it("asks for a new task on the list, never behind a held task page", async () => {
    const store = await start()
    store.dispatch(issuesActions.allPageShown({ project: "desktop", issueId: "i1" }))
    store.dispatch(issuesActions.newTaskAsked())
    expect(store.getState().issues.places.shown).toEqual({ kind: "all" })
    store.dispatch(showProject("desktop"))
    store.dispatch(issuesActions.taskOpened({ project: "desktop", issueId: "i1" }))
    store.dispatch(issuesActions.newTaskAsked())
    const tasks = tabsOf(store.getState().issues.places, "desktop")
    expect(tasks.front).toBe("tasks")
    expect(tasks.tabs.find((tab) => tab.kind === "tasks")).toMatchObject({ page: null })
  })

  it("keeps an unsent chat's tab, and opens its chat again when chosen", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    store.dispatch(newChatTab("desktop"))
    const chat = tabsOf(store.getState().issues.places, "desktop").front
    store.dispatch(selectTab("desktop", leadTab))
    expect(
      tabsOf(store.getState().issues.places, "desktop").tabs.map((tab) => tab.id),
    ).toContain(chat)
    store.dispatch(selectTab("desktop", chat))
    expect(`chat:${selectFocusedSessionId(store.getState())}`).toBe(chat)
  })

  it("turns the Chats tab into a picked chat, and brings an open one forward", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "tasks" })
    fromNewTab(store, "desktop", { kind: "chats" })
    fromNewTab(store, "desktop", { kind: "chats" })
    const tabs = () => tabsOf(store.getState().issues.places, "desktop")
    expect(tabs().tabs.map((tab) => tab.id)).toEqual(["tasks", "chats"])
    expect(tabs().front).toBe("chats")
    store.dispatch(pickChat("desktop", "a", false))
    expect(tabs().tabs.map((tab) => tab.id)).toEqual(["tasks", "chat:a"])
    expect(tabs().front).toBe("chat:a")
    expect(selectFocusedSessionId(store.getState())).toBe("a")
    fromNewTab(store, "desktop", { kind: "chats" })
    store.dispatch(pickChat("desktop", "a", false))
    expect(tabs().tabs.map((tab) => tab.id)).toEqual(["tasks", "chat:a", "chats"])
    expect(tabs().front).toBe("chat:a")
    store.dispatch(selectTab("desktop", "chats"))
    store.dispatch(pickChat("desktop", lead("desktop"), false))
    expect(tabs().front).toBe(leadTab)
    expect(selectFocusedSessionId(store.getState())).toBe(lead("desktop"))
  })

  it("opens a Command-clicked chat in a tab right of Chats, behind it", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "chats" })
    fromNewTab(store, "desktop", { kind: "tasks" })
    store.dispatch(selectTab("desktop", "chats"))
    const drawn = selectFocusedSessionId(store.getState())
    store.dispatch(pickChat("desktop", "b", true))
    const tabs = tabsOf(store.getState().issues.places, "desktop")
    expect(tabs.tabs.map((tab) => tab.id)).toEqual(["chats", "chat:b", "tasks"])
    expect(tabs.front).toBe("chats")
    expect(selectFocusedSessionId(store.getState())).toBe(drawn)
  })

  it("peeks at a chat over the list, steps, and opens it in the Chats tab's place", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "chats" })
    const tabs = () => tabsOf(store.getState().issues.places, "desktop")
    store.dispatch(peekChat("desktop", "a"))
    expect(tabs().tabs).toEqual([{ kind: "chats", id: "chats", peek: "a" }])
    expect(selectFocusedSessionId(store.getState())).toBe("a")
    store.dispatch(peekChat("desktop", "b"))
    expect(selectFocusedSessionId(store.getState())).toBe("b")
    store.dispatch(selectTab("desktop", leadTab))
    store.dispatch(selectTab("desktop", "chats"))
    expect(selectFocusedSessionId(store.getState())).toBe("b")
    store.dispatch(pickChat("desktop", "b", false))
    expect(tabs().tabs.map((tab) => tab.id)).toEqual(["chat:b"])
    expect(tabs().front).toBe("chat:b")
    fromNewTab(store, "desktop", { kind: "chats" })
    expect(tabs().tabs.find((tab) => tab.kind === "chats")).toMatchObject({ peek: null })
  })

  it("opens a project terminal as a project tab, restores it on select, and drops it when gone", async () => {
    const store = await start()
    store.dispatch(showProject("desktop"))
    const first = shell(1, "desktop", "dev")
    const second = shell(2, "desktop", "tests")
    store.dispatch(
      workspaceActions.terminalsListed({
        terminals: { [first.id]: first, [second.id]: second },
      }),
    )
    store.dispatch(workspaceActions.openTerminal({ terminalId: first.id }))
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "desktop",
    })
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      terminalTabId(first.id),
    )
    expect(selectInFront(store.getState())).toBe(paneItemKey(terminalItem(first.id)))
    check(store, "opened first terminal")

    store.dispatch(selectTab("desktop", leadTab))
    expect(selectFocusedSessionId(store.getState())).toBe(lead("desktop"))
    check(store, "switched back to lead")

    store.dispatch(selectTab("desktop", terminalTabId(first.id)))
    expect(selectInFront(store.getState())).toBe(paneItemKey(terminalItem(first.id)))
    check(store, "selected terminal tab")

    store.dispatch(workspaceActions.openTerminal({ terminalId: second.id }))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      terminalTabId(second.id),
    )
    check(store, "opened second terminal")

    store.dispatch(workspaceActions.terminalsListed({ terminals: { [first.id]: first } }))
    expect(
      tabsOf(store.getState().issues.places, "desktop").tabs.map((tab) => tab.id),
    ).toEqual([terminalTabId(first.id)])
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      terminalTabId(first.id),
    )
    expect(selectInFront(store.getState())).toBe(paneItemKey(terminalItem(first.id)))
    check(store, "dropped removed terminal tab")

    store.dispatch(workspaceActions.terminalsListed({ terminals: {} }))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(leadTab)
    expect(selectFocusedSessionId(store.getState())).toBe(lead("desktop"))
    check(store, "fell back to lead after last terminal gone")
  })

  it("opens a split from the coordinator as a tab of its own, and keeps chat and terminal side by side elsewhere", async () => {
    const store = await start()
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    store.dispatch(showLead("desktop"))
    const first = shell(1, "desktop", "dev")
    store.dispatch(workspaceActions.terminalsListed({ terminals: { [first.id]: first } }))

    store.dispatch(workspaceActions.openedTerminalBeside({ terminalId: first.id, room }))
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "desktop",
    })
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      terminalTabId(first.id),
    )
    const panes = store.getState().workspace.panes!
    expect(paneIds(panes)).not.toContain(lead("desktop"))
    expect(paneShowingItem(panes, terminalItem(first.id))).toBeDefined()
    check(store, "terminal beside lead opened as its own tab")
    store.dispatch(showLead("desktop"))
    expect(paneIds(store.getState().workspace.panes)).toEqual([lead("desktop")])

    fromNewTab(store, "desktop", { kind: "terminal", terminalId: first.id })
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      terminalTabId(first.id),
    )
    store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(
      terminalTabId(first.id),
    )
    const panesAfterChat = store.getState().workspace.panes!
    expect(paneShowingItem(panesAfterChat, terminalItem(first.id))).toBeDefined()
    expect(paneIds(panesAfterChat)).toContain("b")
    check(store, "chat opened beside terminal")
  })

  it("[APPPANE-002|unit|view-in-project-tab] keeps a view opened beside a chat in that tab, and one opened in place beside the coordinator", async () => {
    const store = await start()
    const app = { appId: "notes", view: "main" }
    const shownView = () =>
      paneShowingItem(store.getState().workspace.panes!, appItem(app)) !== undefined
    store.dispatch(showProject("desktop"))
    store.dispatch(showLead("desktop"))
    store.dispatch(
      workspaceActions.openedAppBeside({
        app,
        room: { width: 1400, height: 900, spare: 240 },
        draftId: "d",
      }),
    )
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "desktop",
    })
    expect(paneIds(store.getState().workspace.panes)).toContain(lead("desktop"))
    expect(shownView()).toBe(true)

    store.dispatch(showProject("gateway"))
    store.dispatch(showLead("gateway"))
    expect(shownView()).toBe(false)
    store.dispatch(showProject("desktop"))
    expect(shownView()).toBe(true)

    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("gateway"))
    fromNewTab(store, "gateway", { kind: "tasks" })
    store.dispatch(workspaceActions.openApp({ app, room, draftId: "d" }))
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "gateway",
    })
    expect(paneIds(store.getState().workspace.panes)).toContain(lead("gateway"))
    expect(shownView()).toBe(true)
    check(store, "app opened from a tab with no pane")
  })

  it("[APPREF-003|unit|here-in-a-project-tab] shows a chat opened in a view's place beside the tab's chat", async () => {
    const store = await start()
    const app = { appId: "side-chat", view: "aside" }
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "chat", sessionId: "a" })
    const { front } = tabsOf(store.getState().issues.places, "desktop")
    store.dispatch(workspaceActions.openedAppBeside({ app, room, draftId: "d" }))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    expect(tabsOf(store.getState().issues.places, "desktop").front).toBe(front)
    const { panes } = store.getState().workspace
    expect(paneIds(panes)).toEqual(["a", "b"])
    expect(panes && paneShowingItem(panes, appItem(app))).toBeUndefined()
    check(store, "a chat in a view's place")
  })

  it("keeps a tab's split when another way of changing the front tab opens a browser", async () => {
    const store = await start()
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    store.dispatch(showLead("desktop"))
    const first = shell(1, "desktop", "dev")
    store.dispatch(workspaceActions.terminalsListed({ terminals: { [first.id]: first } }))
    fromNewTab(store, "desktop", { kind: "terminal", terminalId: first.id })
    store.dispatch(workspaceActions.openedBeside({ sessionId: "b", room }))
    const split = paneIds(store.getState().workspace.panes)
    expect(split).toContain("b")

    store.dispatch(
      issuesActions.browserOpened({ project: "desktop", url: "https://example.com" }),
    )
    store.dispatch(
      issuesActions.tabSelected({
        project: "desktop",
        tab: terminalTabId(first.id),
        draftId: "d1",
      }),
    )
    expect(paneIds(store.getState().workspace.panes)).toEqual(split)
    check(store, "split kept across a browser opened")
  })
})

describe("a split stays with its tab when the focused chat moves the page", () => {
  it("keeps the other pane in the old tab and shows the moved chat alone", async () => {
    const store = await start()
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    store.dispatch(workspaceActions.openedBeside({ sessionId: "c", room }))
    const split = paneIds(store.getState().workspace.panes)
    expect(split).toEqual(expect.arrayContaining(["b", "c"]))
    const showingB = panesOf(store.getState().workspace.panes!).find((pane) =>
      pane.item.includes("b"),
    )
    store.dispatch(workspaceActions.focusPane({ pane: showingB!.key }))
    await store.dispatch(openSession({ sessionId: "d" }))
    await settle()
    expect(store.getState().issues.places.shown).toEqual({
      kind: "project",
      project: "gateway",
    })
    expect(paneIds(store.getState().workspace.panes)).toEqual(["d"])
    check(store, "after the focused chat moved the page")
    store.dispatch(showProject("desktop"))
    expect(paneIds(store.getState().workspace.panes)).toEqual(
      expect.arrayContaining(["b", "c"]),
    )
  })
})

describe("a split stays with its tab when a chat outside projects takes its pane", () => {
  it("keeps the old tab's split and shows the outside chat alone", async () => {
    const store = await start((base) => ({
      ...base,
      channels: [
        ...base.channels,
        {
          id: "gateway-conversations",
          name: "No project",
          sectionId: "starred",
          private: false,
          topic: "",
        },
      ],
      sessions: [...base.sessions, summary("g", "gateway-conversations", 50)],
    }))
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    store.dispatch(workspaceActions.openedBeside({ sessionId: "c", room }))
    const showingB = panesOf(store.getState().workspace.panes!).find((pane) =>
      pane.item.includes("b"),
    )
    store.dispatch(workspaceActions.focusPane({ pane: showingB!.key }))
    await store.dispatch(openSession({ sessionId: "g" }))
    await settle()
    expect(paneIds(store.getState().workspace.panes)).toEqual(["g"])
    store.dispatch(showProject("desktop"))
    expect(paneIds(store.getState().workspace.panes)).toEqual(
      expect.arrayContaining(["b", "c"]),
    )
  })
})

describe("a split stays with its tab across a page outside the project", () => {
  it("keeps the split when Tasks shows and the project comes back", async () => {
    const store = await start()
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    store.dispatch(workspaceActions.openedBeside({ sessionId: "c", room }))
    const split = paneIds(store.getState().workspace.panes)
    expect(split).toEqual(expect.arrayContaining(["b", "c"]))
    store.dispatch(issuesActions.allShown())
    store.dispatch(showProject("desktop"))
    expect(paneIds(store.getState().workspace.panes)).toEqual(split)
  })

  it("keeps an ended terminal's pane in a split it gives back", async () => {
    const store = await start()
    const room = { width: 1400, height: 900, spare: 240 }
    store.dispatch(showProject("desktop"))
    const first = shell(1, "desktop", "dev")
    store.dispatch(workspaceActions.terminalsListed({ terminals: { [first.id]: first } }))
    store.dispatch(workspaceActions.openSession({ sessionId: "b" }))
    store.dispatch(workspaceActions.openedTerminalBeside({ terminalId: first.id, room }))
    const split = store.getState().workspace.panes
    expect(split && paneShowingItem(split, terminalItem(first.id))).toBeDefined()
    store.dispatch(issuesActions.allShown())
    store.dispatch(workspaceActions.terminalsListed({ terminals: {} }))
    store.dispatch(showProject("desktop"))
    const back = store.getState().workspace.panes
    expect(back && paneShowingItem(back, terminalItem(first.id))).toBeDefined()
    expect(paneIds(back)).toContain("b")
  })
})

describe("no project is no place of its own", () => {
  const noProject = "gateway-conversations"
  const withNoProject = () =>
    start((base) => ({
      ...base,
      channels: [
        {
          id: noProject,
          name: "No project",
          sectionId: "starred",
          private: false,
          topic: "",
        },
        ...base.channels,
      ],
    }))

  it("NOPROJECT-003: lists only the projects somebody made", async () => {
    const store = await withNoProject()
    const listed = selectProjects(store.getState()).map((each) => each.id)
    expect(listed).not.toContain(noProject)
    expect(listed).toHaveLength(store.getState().workspace.channels.length - 1)
  })

  it("NOPROJECT-003: opens a terminal of no project without a project place", async () => {
    const store = await withNoProject()
    store.dispatch(showProject("desktop"))
    const loose = shell(1, noProject, "dev")
    store.dispatch(workspaceActions.terminalsListed({ terminals: { [loose.id]: loose } }))
    store.dispatch(workspaceActions.openTerminal({ terminalId: loose.id }))
    expect(tabsOf(store.getState().issues.places, noProject).tabs).toEqual([])
    expect(store.getState().issues.places.shown).not.toEqual({
      kind: "project",
      project: noProject,
    })
  })

  it("NOPROJECT-004: keeps a task's page open when the projects are read again", async () => {
    const store = await withNoProject()
    store.dispatch(issuesActions.allPageShown({ project: noProject, issueId: "i-1" }))
    const { shown } = store.getState().issues.places
    await store.dispatch(loadWorkspace())
    expect(store.getState().issues.places.shown).toEqual(shown)
  })

  it("NOPROJECT-004: opens a link from a task's page as a loose tab", async () => {
    const store = await withNoProject()
    store.dispatch(issuesActions.allPageShown({ project: noProject, issueId: "i-1" }))
    store.dispatch(
      projectLanding.open({ url: "https://b.test/", private: false, sessionId: null }),
    )
    const { shown } = store.getState().issues.places
    expect(shown.kind === "project" && isGeneral(shown.project)).toBe(true)
  })

  it("NOPROJECT-004: opens a task from Decisions as a page, not as a project", async () => {
    const store = await withNoProject()
    store.dispatch(taskShown({ project: noProject, issueId: "i-1" }))
    await store.dispatch(loadWorkspace())
    expect(store.getState().issues.places.shown).toMatchObject({
      kind: "page",
      project: noProject,
      issueId: "i-1",
    })
  })
})

describe("a chat that moved to a cloud machine", () => {
  it("CHATMOVE-009: keeps its tab, in front and in its place", async () => {
    const index = testIndex()
    const source = fakeSource(index)
    let isMoved = false
    const there = qualifyEntityId("gw-box", "a")
    source.index = async () =>
      isMoved
        ? {
            ...index,
            sessions: index.sessions.map((each) =>
              each.id === "a" ? { ...each, id: there } : each,
            ),
            listedAs: { a: there },
          }
        : index
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "chats" })
    store.dispatch(pickChat("desktop", "a", false))
    const tabs = () => tabsOf(store.getState().issues.places, "desktop")
    const before = tabs().tabs.length
    isMoved = true
    await store.dispatch(loadWorkspace())
    await settle()
    expect(tabs().tabs).toHaveLength(before)
    expect(tabs().front).toBe(`chat:${there}`)
    expect(selectFocusedSessionId(store.getState())).toBe(there)
  })

  it("CHATMOVE-009: stays open over the list of chats", async () => {
    const index = testIndex()
    const source = fakeSource(index)
    const there = qualifyEntityId("gw-box", "a")
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    store.dispatch(showProject("desktop"))
    fromNewTab(store, "desktop", { kind: "chats" })
    store.dispatch(peekChat("desktop", "a"))
    source.index = async () => ({
      ...index,
      sessions: index.sessions.map((each) =>
        each.id === "a" ? { ...each, id: there } : each,
      ),
      listedAs: { a: there },
    })
    await store.dispatch(loadWorkspace())
    await settle()
    expect(tabsOf(store.getState().issues.places, "desktop").tabs).toEqual([
      { kind: "chats", id: "chats", peek: there },
    ])
  })
})
