import { describe, expect, it } from "vitest"
import { keptText, nothingKept, tabsKept, type OpenTabs } from "./kept-tabs"
import { parkedKey } from "./parked-tabs"
import { letIn } from "./waiting-tabs"
import {
  arrivingTab,
  leadTab,
  taskTabId,
  type BrowserTab,
  type ProjectTab,
} from "./project-tabs"

const page = (seq: number, more: Partial<BrowserTab> = {}): ProjectTab => ({
  kind: "browser",
  id: `web:${seq}`,
  url: `https://${seq}.test/`,
  title: `Page ${seq}`,
  ...more,
})
const plan = arrivingTab({
  kind: "artifact",
  artifact: {
    gatewayId: "local",
    sessionId: "a",
    file: {
      kind: "file",
      artifactId: "plan",
      version: 2,
      name: "plan.md",
      title: "Plan",
      digest: "d",
      mediaType: "text/markdown",
      size: 12,
    },
  },
})
const every: readonly ProjectTab[] = [
  { kind: "tasks", id: "tasks", page: "i1" },
  { kind: "task", id: taskTabId("i2"), issueId: "i2" },
  { kind: "chats", id: "chats", peek: null },
  { kind: "artifacts", id: "artifacts" },
  { kind: "handoffs", id: "handoffs" },
  { kind: "history", id: "history" },
  { kind: "bookmarks", id: "bookmarks" },
  arrivingTab({ kind: "chat", sessionId: "a" }),
  arrivingTab({ kind: "view", view: { appId: "workflows", at: "run 1", title: "Run" } }),
  plan,
  page(3),
]
const open = (more: Partial<OpenTabs>): OpenTabs => ({
  ...nothingKept,
  ...more,
})
const again = (tabs: OpenTabs) => tabsKept(keptText(tabs))
const allOf = ({ waiting, ...tabs }: OpenTabs) => ({
  ...letIn(tabs, waiting),
  waiting: [],
})

describe("[PROJ-023|unit] the tabs kept for the next start", () => {
  it("brings every kind of tab back in its order, with the same one in front", () => {
    const projects = { nessa: { tabs: every, front: "chat:a" } }
    expect(allOf(again(open({ projects }))).projects).toEqual(projects)
  })

  it("brings places back in their order, with their pins and parked tabs", () => {
    const aside = page(7)
    const kept = open({
      projects: {
        "~general/b": { tabs: [page(1)], front: "web:1" },
        "~general/a": { tabs: [page(2)], front: "web:2" },
        "~general/c": { tabs: [], front: leadTab },
      },
      parked: [
        { key: parkedKey("~general/c", aside.id), project: "~general/c", tab: aside },
      ],
      pinned: ["~general/a"],
    })
    const back = again(kept)
    expect(Object.keys(back.projects)).toEqual(["~general/b", "~general/a", "~general/c"])
    expect(back).toEqual({ ...kept, opened: 7 })
  })

  it("never writes a private page, wherever it is open", () => {
    const secret = page(1, {
      private: true,
      url: "https://secret.test/",
      title: "Secret",
    })
    const text = keptText(
      open({
        projects: { nessa: { tabs: [secret, page(2)], front: secret.id } },
        parked: [{ key: parkedKey("nessa", "web:1"), project: "nessa", tab: secret }],
      }),
    )
    expect(text.toLowerCase()).not.toContain("secret")
    expect(allOf(tabsKept(text)).projects).toEqual({
      nessa: { tabs: [page(2)], front: "web:2" },
    })
  })

  it("leaves out what ends with the app: a terminal, a New tab, an empty browser", () => {
    const tabs: ProjectTab[] = [
      { kind: "terminal", id: "terminal:t", terminalId: "t" },
      { kind: "new", id: "new:4", query: "half" },
      page(5, { url: "", title: null }),
    ]
    expect(again(open({ projects: { nessa: { tabs, front: "new:4" } } }))).toEqual(
      nothingKept,
    )
  })

  it("keeps a page on another computer by that computer's own address", () => {
    const cloud = "http://localhost:5173/"
    const forwarded = page(1, { url: "http://127.0.0.1:49152/", origin: "s", cloud })
    expect(
      allOf(again(open({ projects: { nessa: { tabs: [forwarded], front: "web:1" } } })))
        .projects,
    ).toEqual({ nessa: { tabs: [{ ...forwarded, url: cloud }], front: "web:1" } })
  })

  it("numbers new pages after every page there was, also a closed one", () => {
    const projects = { nessa: { tabs: [page(12), page(3)], front: "web:3" } }
    expect(again(open({ projects })).opened).toBe(12)
    expect(again(open({ projects, opened: 20 })).opened).toBe(20)
  })

  it("holds back what needs a project or a chat, and keeps its spot", () => {
    const loose = "~general/one"
    const chat = arrivingTab({ kind: "chat", sessionId: "a" })
    const forwarded = page(4, { origin: "b", cloud: "http://localhost:3000/" })
    const projects = {
      [loose]: { tabs: [page(1), chat, forwarded, page(2)], front: "chat:a" },
      nessa: { tabs: [page(3)], front: leadTab },
    }
    const back = again(open({ projects }))
    expect(back.projects).toEqual({
      [loose]: { tabs: [page(1), page(2)], front: "web:2" },
    })
    expect(back.waiting.map(({ tab }) => tab.id)).toEqual(["chat:a", "web:4", "web:3"])
    expect(allOf(back).projects).toEqual({
      ...projects,
      [loose]: {
        ...projects[loose],
        tabs: [page(1), chat, { ...forwarded, url: "http://localhost:3000/" }, page(2)],
      },
    })
    expect(keptText(back)).toBe(keptText(allOf(back)))
  })

  it("keeps the newest 200 of the tabs that never found their chat", () => {
    const waiting = Array.from({ length: 250 }, (_, at) => ({
      place: "~general/one",
      tab: arrivingTab({ kind: "chat", sessionId: `s${at}` }),
      parked: false,
      behind: [],
      insteadOf: null,
    }))
    const kept = again(open({ waiting })).waiting.map(({ tab }) => tab.id)
    expect(kept).toHaveLength(200)
    expect(kept).toContain("chat:s249")
    expect(kept).not.toContain("chat:s49")
  })

  it("takes only what it understands from what is stored", () => {
    for (const text of [null, "", "{", "[]", "null", '{"places":3}'])
      expect(tabsKept(text)).toEqual(nothingKept)
    const text = JSON.stringify({
      places: [
        {
          place: "~general/a",
          front: 9,
          tabs: [
            { kind: "browser", id: "web:1", url: "https://1.test/", title: "Page 1" },
            { kind: "browser", id: "web:1", url: "https://twice.test/" },
            { kind: "browser", id: "elsewhere", url: "https://2.test/" },
            { kind: "holodeck" },
            { kind: "view", appId: "\ud800", title: "" },
            { kind: "chat" },
            null,
          ],
        },
        {
          place: "~general/b",
          tabs: [{ kind: "browser", id: "web:1", url: "https://x.test/" }],
        },
      ],
      pinned: ["gone", 4],
    })
    expect(tabsKept(text)).toEqual({
      projects: {
        "~general/a": { tabs: [page(1)], front: leadTab },
        "~general/b": { tabs: [], front: leadTab },
      },
      parked: [],
      waiting: [],
      pinned: [],
      opened: 1,
    })
  })

  it("never throws on damaged text, and what it reads it can write and read again", () => {
    const text = keptText(
      open({
        projects: { nessa: { tabs: every, front: "web:3" } },
        parked: [{ key: parkedKey("nessa", "web:9"), project: "nessa", tab: page(9) }],
        pinned: ["nessa"],
      }),
    )
    for (let at = 0; at < text.length; at++)
      for (const damage of ["", "0", '"', "null"]) {
        const read = tabsKept(text.slice(0, at) + damage + text.slice(at + 1))
        expect(again(again(read))).toEqual(again(read))
      }
  })
})
