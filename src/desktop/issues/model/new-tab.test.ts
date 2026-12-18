import { describe, expect, it } from "vitest"
import type { TerminalEntry } from "../../workspace/model/terminal"
import { summary } from "../../workspace/testing"
import { newTabRows, searchUrl, siteOf } from "./new-tab"
import {
  addNewTab,
  dropTerminal,
  followTerminal,
  fromNewTab,
  leadTab,
  noTabs,
  terminalTabId,
  terminalTabs,
  type NewTabChoice,
  type ProjectTab,
  type ProjectTabs,
  typeInNewTab,
} from "./project-tabs"

const terminalId = (n: number) => `t_${n.toString(16).padStart(32, "0")}`

const shellEntry = (
  n: number,
  channelId: string,
  title: string,
  startedAtMs: number,
  kind: "shell" | "run" = "shell",
): TerminalEntry => ({
  id: terminalId(n),
  title,
  kind,
  channelId,
  requestId: `req-${n}`,
  folder: "/tmp/project",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs,
  state: "running",
})

describe("what the New tab's field reads as", () => {
  it("opens an address as a site and anything else as a search", () => {
    expect(siteOf("example.com")).toBe("https://example.com/")
    expect(siteOf("docs.rs/serde?x=1")).toBe("https://docs.rs/serde?x=1")
    expect(siteOf("localhost:1438/app")).toBe("http://localhost:1438/app")
    expect(siteOf("http://127.0.0.1:3000")).toBe("http://127.0.0.1:3000/")
    expect(siteOf("10.0.0.2:8080")).toBe("https://10.0.0.2:8080/")
    for (const words of ["hello india", "release notes", "nessa", "", "  ", "a.b c"])
      expect(siteOf(words)).toBeNull()
    expect(searchUrl(" hello india ")).toBe(
      "https://www.google.com/search?q=hello%20india",
    )
  })

  it("searches first, asks in a chat second, then lists the project's matching chats and shell terminals", () => {
    const sessions = [
      summary("a", "p", 3, "idle", { title: "Ship the release" }),
      summary("b", "other", 2, "idle", { title: "Release notes" }),
      summary("c", "p", 1, "idle", { title: "Lunch" }),
    ]
    const terminals = [
      shellEntry(1, "p", "release-runner", 200),
      shellEntry(2, "p", "Release shell", 300),
      shellEntry(3, "other", "release-other", 400),
      shellEntry(4, "p", "release-cmd", 500, "run"),
    ]
    expect(
      newTabRows(sessions, {
        channel: "p",
        lead: undefined,
        query: "release",
        models: [],
        terminals,
      }),
    ).toEqual([
      { kind: "search", query: "release", url: searchUrl("release") },
      { kind: "ask", query: "release" },
      { kind: "chat", sessionId: "a" },
      { kind: "terminal", terminalId: terminalId(2) },
      { kind: "terminal", terminalId: terminalId(1) },
    ])
    expect(
      newTabRows(sessions, {
        channel: "p",
        lead: undefined,
        query: "example.com",
        models: [],
        terminals,
      }),
    ).toEqual([
      { kind: "site", url: "https://example.com/" },
      { kind: "ask", query: "example.com" },
    ])
    expect(
      newTabRows(sessions, { channel: "p", lead: undefined, query: " ", models: [] }),
    ).toEqual([])
    expect(
      newTabRows(sessions, {
        channel: "p",
        lead: undefined,
        query: "https://user:pass@example.com",
        models: [],
      }),
    ).toEqual([])
    expect(
      newTabRows(sessions, {
        channel: "p",
        lead: undefined,
        query: "file:///etc/hosts",
        models: [],
      }),
    ).toEqual([])
  })
})

const tasks: ProjectTab = { kind: "tasks", id: "tasks", page: "i1" }
const chats: ProjectTab = { kind: "chats", id: "chats", peek: null }
const chatA: ProjectTab = { kind: "chat", id: "chat:a", sessionId: "a" }
const term1: ProjectTab = {
  kind: "terminal",
  id: terminalTabId(terminalId(1)),
  terminalId: terminalId(1),
}
const web: ProjectTab = { kind: "browser", id: "web:1", url: "", title: null }

const starts: readonly ProjectTabs[] = [
  noTabs,
  { tabs: [tasks], front: "tasks" },
  { tabs: [chats, chatA, term1], front: leadTab },
  { tabs: [tasks, chats, chatA, term1, web], front: "chat:a" },
]

const choices: readonly NewTabChoice[] = [
  { kind: "lead" },
  { kind: "tasks" },
  { kind: "chats" },
  { kind: "chat", sessionId: "a" },
  { kind: "chat", sessionId: "b" },
  { kind: "terminal", terminalId: terminalId(1) },
  { kind: "terminal", terminalId: terminalId(2) },
  { kind: "browser", url: "" },
  { kind: "browser", url: "https://example.com/" },
]

const ids = (state: ProjectTabs) => state.tabs.map((tab) => tab.id)

describe("a New tab becomes what is chosen in it", () => {
  it("for every start and choice: no New tab left, nothing twice, the chosen tab in front", () => {
    for (const start of starts)
      for (const choice of choices) {
        const opened = addNewTab(start, 7)
        expect(opened.front).toBe("new:7")
        const at = ids(opened).indexOf("new:7")
        const after = fromNewTab(opened, "new:7", choice, 9)
        expect(ids(after)).not.toContain("new:7")
        expect(new Set(ids(after)).size).toBe(after.tabs.length)
        const want =
          choice.kind === "lead"
            ? leadTab
            : choice.kind === "chat"
              ? `chat:${choice.sessionId}`
              : choice.kind === "terminal"
                ? terminalTabId(choice.terminalId)
                : choice.kind === "browser"
                  ? "web:9"
                  : choice.kind
        expect(after.front).toBe(want)
        if (!ids(start).includes(want) && want !== leadTab)
          expect(ids(after)[at]).toBe(want)
        else expect(after.tabs.length).toBe(start.tabs.length)
        if (choice.kind === "tasks" && ids(start).includes("tasks"))
          expect(after.tabs.find((tab) => tab.id === "tasks")).toEqual(tasks)
      }
  })

  it("keeps what was typed in each New tab, and nothing else changes", () => {
    for (const start of starts) {
      const two = addNewTab(addNewTab(start, 7), 8)
      const typed = typeInNewTab(two, "new:7", "docs")
      expect(ids(typed)).toEqual(ids(two))
      expect(typed.front).toBe(two.front)
      for (const tab of typed.tabs) {
        const before = two.tabs.find((each) => each.id === tab.id)
        if (tab.id === "new:7")
          expect(tab).toEqual({ kind: "new", id: "new:7", query: "docs" })
        else expect(tab).toBe(before)
      }
      expect(typeInNewTab(typed, "new:7", "docs")).toBe(typed)
      for (const tab of ids(start)) expect(typeInNewTab(start, tab, "x")).toBe(start)
    }
  })

  it("leaves any tab that is not a New tab alone", () => {
    for (const start of starts)
      for (const tab of ids(start))
        for (const choice of choices)
          expect(fromNewTab(start, tab, choice, 9)).toBe(start)
  })

  it("follows, lists, and drops terminal tabs without duplicating", () => {
    const first = followTerminal(noTabs, terminalId(1))
    expect(first).toEqual({ tabs: [term1], front: term1.id })
    expect(followTerminal(first, terminalId(1))).toBe(first)
    const second = followTerminal(first, terminalId(2))
    expect(terminalTabs(second)).toEqual([terminalId(1), terminalId(2)])
    const dropped = dropTerminal(second, terminalId(2))
    expect(dropped.front).toBe(term1.id)
    expect(terminalTabs(dropped)).toEqual([terminalId(1)])
    expect(dropTerminal(dropped, terminalId(1))).toEqual(noTabs)
  })
})
