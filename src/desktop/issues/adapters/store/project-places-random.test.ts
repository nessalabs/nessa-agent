import { expect, it } from "vitest"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { loadWorkspace, openSession } from "../../../workspace/adapters/store/commands"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { paneItemOf, type PaneItem } from "../../../workspace/model/pane-item"
import type { TerminalEntry } from "../../../workspace/model/terminal"
import { fakeSource, settle, testIndex, testStore } from "../../../workspace/testing"
import { isGeneral } from "../../model/general-tabs"
import { canPark } from "../../model/parked-tabs"
import { chatTabId, leadTab, portable, terminalTabId } from "../../model/project-tabs"
import { hasHome, librarySpace } from "../../model/space"
import { issuesActions } from "./issues-store"
import { shownTab, tabsOf } from "./places-slice"
import {
  chooseInNewTab,
  closeTab,
  hideArtifactChat,
  newChatTab,
  openArtifactTab,
  openGeneralSpace,
  parkPane,
  parkSpace,
  selectTab,
  showArtifactChat,
  showLead,
  showProject,
  spinOffTab,
  unparkTab,
} from "./project-tabs-commands"
import { drawnConversation, tabKeyOf } from "./project-tabs-root"

const seeds = 300
const steps = 30
const projects = ["desktop", "gateway"] as const
const chats = ["a", "b", "c", "d"] as const
const terminals = [1, 2, 3].map((n) => `t_${n.toString(16).padStart(32, "0")}`)
const room = { width: 1400, height: 900, spare: 240 }
const lead = (project: string) => `lead-${project}`

const shell = (id: string): TerminalEntry => ({
  id,
  title: "zsh",
  kind: "shell",
  channelId: projects[terminals.indexOf(id) % projects.length] ?? projects[0],
  requestId: `req-${id}`,
  folder: "/tmp/p",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1000,
  state: "running",
})

function random(seed: number): (below: number) => number {
  let value = seed >>> 0
  return (below) => {
    value = (value + 0x6d2b79f5) >>> 0
    let mixed = value
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1)
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61)
    return ((mixed ^ (mixed >>> 14)) >>> 0) % below
  }
}

async function start() {
  const base = testIndex()
  const store = testStore(
    fakeSource({
      ...base,
      channels: base.channels.map((channel) =>
        projects.some((project) => project === channel.id)
          ? {
              ...channel,
              coordinatorConversationId: lead(channel.id),
              coordinatorOn: true,
            }
          : channel,
      ),
    }),
  )
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(
    workspaceActions.terminalsListed({
      terminals: Object.fromEntries(terminals.map((id) => [id, shell(id)])),
    }),
  )
  return store
}

type Store = Awaited<ReturnType<typeof start>>

function tabIdOfItem(item: PaneItem | null): string {
  if (item?.kind === "session") return chatTabId(item.sessionId)
  return item?.kind === "terminal" ? terminalTabId(item.terminalId) : ""
}

function keepsBeside(
  store: Store,
  gone: { readonly key: number; readonly item: string },
  panes: readonly { readonly key: number; readonly item: string }[],
  apart: readonly (readonly string[])[],
): void {
  const left = panes.filter((pane) => pane.key !== gone.key).map((pane) => pane.item)
  if (left.length === 0) return
  const { workspace } = store.getState()
  const drawn = workspace.panes ? panesOf(workspace.panes).map((pane) => pane.item) : []
  const kept = apart
    .map((split) => split.filter((item) => item !== gone.item))
    .filter((split) => left.some((item) => split.includes(item)))
  expect([left, ...kept]).toContainEqual(drawn)
  if (left.some((item) => !kept.flat().includes(item))) expect(drawn).toEqual(left)
}

function splitsApart(store: Store): readonly (readonly string[])[] {
  const { workspace, issues } = store.getState()
  const front = tabKeyOf(issues.places)
  return Object.entries(workspace.tabLayouts).flatMap(([key, layout]) =>
    key !== front && layout ? [panesOf(layout).map((pane) => pane.item)] : [],
  )
}

function keepsSplits(
  store: Store,
  before: readonly (readonly string[])[],
  closed: string,
): void {
  const { panes } = store.getState().workspace
  const now = [
    ...splitsApart(store),
    panes ? panesOf(panes).map((pane) => pane.item) : [],
  ]
  const lost = before
    .map((split) => split.filter((item) => item !== closed))
    .filter((split) => split.length > 1)
    .filter((split) => !now.some((held) => split.every((item) => held.includes(item))))
  expect(lost).toEqual([])
}

function step(store: Store, next: (below: number) => number): string {
  const { workspace, issues } = store.getState()
  const { places } = issues
  const one = <T>(all: readonly T[]): T | undefined => all[next(Math.max(all.length, 1))]
  const spaces = [
    ...new Set([...projects, librarySpace, ...Object.keys(places.projects)]),
  ]
  const shown = shownTab(places)
  const here = shown?.project ?? one(projects) ?? projects[0]
  const tab = one(tabsOf(places, here).tabs)
  const chat = one(chats.filter((id) => Object.hasOwn(workspace.sessions, id)))
  const terminalId = one(terminals.filter((id) => Object.hasOwn(workspace.terminals, id)))
  const loose = one(spaces.filter(isGeneral))
  const parked = one(
    places.parking.parked.filter((each) => each.project === shown?.project),
  )
  const project = one(projects) ?? projects[0]
  const n = next(3)

  const moves: Readonly<Record<string, () => unknown>> = {
    show: () => store.dispatch(showProject(one(spaces) ?? here)),
    home: () => hasHome(here) && store.dispatch(showLead(here)),
    all: () => store.dispatch(issuesActions.allShown()),
    loose: () => store.dispatch(openGeneralSpace()),
    newChat: () => store.dispatch(newChatTab(here)),
    newTab: () => {
      store.dispatch(issuesActions.newTabAdded({ project: here }))
      const { front } = tabsOf(store.getState().issues.places, here)
      const choice = one([
        { kind: "browser", url: `https://x${n}.test` } as const,
        { kind: "chats" } as const,
        { kind: "tasks" } as const,
        ...(chat ? [{ kind: "chat", sessionId: chat } as const] : []),
      ])
      if (choice) store.dispatch(chooseInNewTab(here, front, choice))
    },
    openChat: () => chat && store.dispatch(openSession({ sessionId: chat })),
    chatBeside: () =>
      chat && store.dispatch(workspaceActions.openedBeside({ sessionId: chat, room })),
    openTerminal: () =>
      terminalId && store.dispatch(workspaceActions.openTerminal({ terminalId })),
    terminalBeside: () =>
      terminalId &&
      store.dispatch(workspaceActions.openedTerminalBeside({ terminalId, room })),
    select: () => tab && store.dispatch(selectTab(here, tab.id)),
    close: () => tab && store.dispatch(closeTab(here, tab.id)),
    spinOff: () => tab && portable(tab) && store.dispatch(spinOffTab(here, tab.id)),
    park: () =>
      canPark(tab) &&
      store.dispatch(issuesActions.tabParked({ project: here, tab: tab.id })),
    showParked: () =>
      parked && store.dispatch(issuesActions.parkedShown({ key: parked.key })),
    unpark: () => parked && store.dispatch(unparkTab(here, parked.key)),
    merge: () =>
      loose && store.dispatch(issuesActions.spaceMerged({ from: loose, into: project })),
    parkSpace: () => loose && store.dispatch(parkSpace(loose, project)),
    closeSpace: () =>
      loose && store.dispatch(issuesActions.spaceClosed({ space: loose })),
    artifact: () =>
      store.dispatch(
        openArtifactTab(here, {
          gatewayId: "a",
          sessionId: chats[n] ?? chats[0],
          file: {
            kind: "file",
            artifactId: `a${n}`,
            version: 1,
            name: `f${n}.md`,
            digest: `a${n}`,
            mediaType: "text/markdown",
            size: 1,
          },
        }),
      ),
    artifactChat: () => {
      const front = shown?.tab
      if (front?.kind !== "artifact") return
      const toggled = front.chat.shown ? hideArtifactChat : showArtifactChat
      store.dispatch(toggled(here, front.id))
    },
    closePane: () => {
      const panes = workspace.panes ? panesOf(workspace.panes) : []
      const pane = one(panes)
      if (!pane) return
      const apart = splitsApart(store)
      store.dispatch(workspaceActions.paneClosed({ pane: pane.key, draftId: "last" }))
      if (panes.length > 1 && paneItemOf(pane.item)?.kind !== "page")
        keepsSplits(store, apart, pane.item)
      keepsBeside(store, pane, panes, apart)
    },
    parkPane: () => {
      const panes = workspace.panes ? panesOf(workspace.panes) : []
      const pane = one(panes)
      const apart = splitsApart(store)
      if (!pane || !store.dispatch(parkPane(pane.key))) return
      if (panes.length > 1 && paneItemOf(pane.item)?.kind !== "page")
        keepsSplits(store, apart, pane.item)
      keepsBeside(store, pane, panes, apart)
      const item = paneItemOf(pane.item)
      expect(
        store
          .getState()
          .issues.places.parking.parked.filter(
            ({ tab }) =>
              tab.id === (item?.kind === "page" ? item.pageId : tabIdOfItem(item)),
          ),
      ).toHaveLength(1)
    },
    deleteChat: () =>
      chat &&
      n === 0 &&
      store.dispatch(
        workspaceActions.sessionRemoved({
          sessionId: chat,
          revision: 99,
          draftId: `after-${chat}`,
        }),
      ),
    endTerminal: () => {
      if (!terminalId || n > 0) return
      const { [terminalId]: _, ...left } = workspace.terminals
      store.dispatch(workspaceActions.terminalsListed({ terminals: left }))
    },
  }
  const [name, move] = one(Object.entries(moves)) ?? ["none", () => undefined]
  move()
  return name
}

function drawnBy(store: Store): PaneItem | null {
  const drawn = drawnConversation(store.getState().issues.places)
  if (drawn === null) return null
  if (drawn.kind === "chat") return { kind: "session", sessionId: drawn.sessionId }
  if (drawn.kind === "terminal") return { kind: "terminal", terminalId: drawn.terminalId }
  if (drawn.kind === "page") return { kind: "page", pageId: drawn.pageId }
  return hasHome(drawn.project)
    ? { kind: "session", sessionId: lead(drawn.project) }
    : null
}

function broken(store: Store): readonly string[] {
  const { workspace, issues } = store.getState()
  const { projects: strips, parking } = issues.places
  const at = [
    ...Object.entries(strips).flatMap(([place, { tabs }]) =>
      tabs.map((tab) => ({ place, tab })),
    ),
    ...parking.parked.map(({ project, tab }) => ({ place: `parked in ${project}`, tab })),
  ]
  const single = at.filter(({ tab }) => portable(tab))
  const twice = single.filter(({ tab }) =>
    single.some((each) => each.tab !== tab && each.tab.id === tab.id),
  )
  const ended = at.filter(({ tab }) =>
    tab.kind === "terminal"
      ? !Object.hasOwn(workspace.terminals, tab.terminalId)
      : tab.kind === "chat" &&
        chats.some((id) => id === tab.sessionId) &&
        !Object.hasOwn(workspace.sessions, tab.sessionId),
  )
  const lost = Object.entries(strips).filter(
    ([, { tabs, front }]) => front !== leadTab && !tabs.some((tab) => tab.id === front),
  )
  const panes = workspace.panes ? panesOf(workspace.panes) : []
  const drawn = drawnBy(store)
  const items = panes.map((pane) => paneItemOf(pane.item))
  const undrawn =
    drawn !== null &&
    !items.some((item) => JSON.stringify(item) === JSON.stringify(drawn))
  return [
    ...twice.map(({ place, tab }) => `${tab.id} is also open in ${place}`),
    ...ended.map(({ place, tab }) => `${tab.id} ended and is still in ${place}`),
    ...lost.map(([place, { front }]) => `${place} shows ${front}, which is not open`),
    ...(undrawn
      ? [`the front tab is ${JSON.stringify(drawn)}, on screen ${JSON.stringify(items)}`]
      : []),
  ]
}

it("keeps each tab in one place and on screen when it is in front, over random runs", async () => {
  for (let seed = 1; seed <= seeds; seed += 1) {
    const store = await start()
    const next = random(seed)
    const done: string[] = []
    for (let each = 0; each < steps; each += 1) {
      done.push(step(store, next))
      expect(broken(store), `seed ${seed}: ${done.join(", ")}`).toEqual([])
    }
  }
}, 60_000)
