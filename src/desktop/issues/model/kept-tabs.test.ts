import { describe, expect, it } from "vitest"
import { keptText, nothingKept, tabsKept, type OpenTabs } from "./kept-tabs"
import { parkedKey } from "./parked-tabs"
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
  projects: {},
  parked: [],
  pinned: [],
  ...more,
})
const again = (tabs: OpenTabs) => tabsKept(keptText(tabs))

describe("[PROJ-023|unit] the tabs kept for the next start", () => {
  it("brings every kind of tab back in its order, with the same one in front", () => {
    const projects = { nessa: { tabs: every, front: "chat:a" } }
    expect(again(open({ projects })).projects).toEqual(projects)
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
    expect(tabsKept(text).projects).toEqual({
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
      again(open({ projects: { nessa: { tabs: [forwarded], front: "web:1" } } }))
        .projects,
    ).toEqual({ nessa: { tabs: [{ ...forwarded, url: cloud }], front: "web:1" } })
  })

  it("numbers new pages after the ones that came back", () => {
    const projects = { nessa: { tabs: [page(12), page(3)], front: "web:3" } }
    expect(again(open({ projects })).opened).toBe(12)
  })

  it("takes only what it understands from what is stored", () => {
    for (const text of [null, "", "{", "[]", "null", '{"places":3}'])
      expect(tabsKept(text)).toEqual(nothingKept)
    const text = JSON.stringify({
      places: [
        {
          place: "nessa",
          front: 9,
          tabs: [
            { kind: "browser", id: "web:1", url: "https://1.test/", title: "Page 1" },
            { kind: "browser", id: "web:1", url: "https://twice.test/" },
            { kind: "browser", id: "elsewhere", url: "https://2.test/" },
            { kind: "holodeck" },
            { kind: "chat" },
            null,
          ],
        },
        {
          place: "other",
          tabs: [{ kind: "browser", id: "web:1", url: "https://x.test/" }],
        },
      ],
      pinned: ["gone", 4],
    })
    expect(tabsKept(text)).toEqual({
      projects: {
        nessa: { tabs: [page(1)], front: leadTab },
        other: { tabs: [], front: leadTab },
      },
      parked: [],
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
        const { opened, ...tabs } = again(read)
        expect(tabsKept(keptText(tabs))).toEqual({ ...tabs, opened })
      }
  })
})
