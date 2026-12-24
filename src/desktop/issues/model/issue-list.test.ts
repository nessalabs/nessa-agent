import { describe, expect, it } from "vitest"
import type { IssueStatusId } from "./board"
import {
  listOrder,
  listRows,
  matches,
  providerFields,
  tabCounts,
  type ListedIssue,
} from "./issue-list"

type Card = ListedIssue & { status: IssueStatusId; waiting?: boolean }

const card = (number: number, status: IssueStatusId, more: Partial<Card> = {}): Card => ({
  issueId: `iss_${number}`,
  number,
  title: `Issue ${number}`,
  labels: [],
  updatedAtMs: number,
  status,
  ...more,
})

const rows = (cards: Card[], tab: "active" | "backlog" | "done" | "all", query = "") =>
  listRows(cards, {
    tab,
    query,
    status: (each) => each.status,
    waiting: (each) => each.waiting === true,
  })

describe("the issue list", () => {
  it("puts issues waiting on the person first, out of their status group", () => {
    const listed = rows(
      [card(1, "working"), card(2, "working", { waiting: true }), card(3, "todo")],
      "active",
    )
    expect(
      listed.map((row) => (row.kind === "group" ? row.group : row.card.number)),
    ).toEqual(["waiting", 2, "working", 1, "todo", 3])
  })

  it("keeps a closed issue in Done even when its thread waits", () => {
    const listed = rows([card(1, "done", { waiting: true }), card(2, "canceled")], "done")
    expect(listed[0]).toMatchObject({ kind: "group", group: "done" })
    expect(listed[1]).toMatchObject({ kind: "issue", group: "done" })
  })

  it("drops the heading when the list holds one group", () => {
    const listed = rows([card(1, "todo"), card(2, "todo")], "active")
    expect(listed.map((row) => row.kind)).toEqual(["issue", "issue"])
  })

  it("shows only the tab's statuses, the newest change first", () => {
    const listed = rows(
      [card(1, "backlog"), card(2, "todo"), card(3, "todo", { updatedAtMs: 99 })],
      "active",
    )
    expect(listOrder(listed)).toEqual(["iss_3", "iss_2"])
  })

  it("marks the first and last row of each group", () => {
    const listed = rows([card(1, "todo"), card(2, "todo"), card(3, "todo")], "active")
    const issues = listed.filter((row) => row.kind === "issue")
    expect(issues.map((row) => [row.first, row.last])).toEqual([
      [true, false],
      [false, false],
      [false, true],
    ])
  })

  it("keeps structured workflow data out of the board and search", () => {
    const task = card(1, "todo", {
      number: undefined,
      labels: ["reliability"],
      native: '{"projectStatus":null}',
    })
    expect(providerFields(task)).toEqual(["reliability"])
    expect(matches(task, "Todo reliability")).toBe(true)
    expect(matches(task, "projectStatus")).toBe(false)
    expect(matches(task, "reliability")).toBe(true)
    expect(providerFields({ ...task, native: '["state"]' })).toEqual(["reliability"])
    expect(providerFields({ ...task, native: "[QA] Pending" })).toEqual([
      "[QA] Pending",
      "reliability",
    ])
  })

  it("matches every word against the title, labels and number", () => {
    const found = card(42, "todo", { title: "Fix the tray", labels: ["mac"] })
    expect(matches(found, "tray mac")).toBe(true)
    expect(matches(found, "#42")).toBe(true)
    expect(matches(found, "tray linux")).toBe(false)
    expect(matches(found, "  ")).toBe(true)
  })

  it("counts each tab", () => {
    expect(tabCounts(["todo", "working", "backlog", "done", "canceled"])).toEqual({
      active: 2,
      backlog: 1,
      done: 2,
      all: 5,
    })
  })
})
