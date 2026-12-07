import { describe, expect, it } from "vitest"
import type { Message } from "../../model/transcript"
import { growingRow, isUnread, newestUnread, rowGroup, shownRows } from "./unread-turns"

const said = (turn: number): Message => ({
  id: `in:${turn}`,
  role: "user",
  at: 0,
  turn,
  parts: [],
})
const reply = (turn: number): Message => ({
  id: `out:${turn}`,
  role: "agent",
  at: 0,
  turn,
  parts: [],
})
const note: Message = {
  id: "note",
  role: "note",
  at: 0,
  parts: [],
  note: { kind: "info", text: "n" },
} as never

describe("unread turns", () => {
  it("shows from the newest turn back to the newest unread place, and no further", () => {
    const messages = [said(2), reply(2), note, said(5), reply(5), said(6), reply(6)]
    const unread = {
      runs: [
        { from: 0, to: 2 },
        { from: 3, to: 5 },
      ],
      heads: [],
    }
    expect(newestUnread(unread)).toBe(4)
    expect(shownRows(messages, unread).map((row) => row.id)).toEqual([
      "in:5",
      "out:5",
      "in:6",
      "out:6",
    ])
  })

  it("keeps a turn whose head is unread, and hides what is older", () => {
    const messages = [said(2), reply(2), note, said(5), reply(5)]
    const unread = { runs: [{ from: 3, to: 5 }], heads: [5] }
    expect(newestUnread(unread)).toBe(5)
    const rows = shownRows(messages, unread)
    expect(rows.map((row) => row.id)).toEqual(["in:5", "out:5"])
    expect(rows.map(rowGroup)).toEqual(["5", "5"])
  })

  it("shows turns held from before a gap once the gap is read", () => {
    const messages = [said(2), reply(2), note, said(5), reply(5)]
    expect(shownRows(messages, { runs: [{ from: 0, to: 2 }], heads: [] })).toEqual(
      messages,
    )
  })

  it("leaves messages as they are when nothing is unread", () => {
    const messages = [said(0), reply(0)]
    expect(newestUnread(undefined)).toBeNull()
    expect(shownRows(messages, undefined)).toBe(messages)
    expect(shownRows(messages, { runs: [], heads: [] })).toBe(messages)
  })

  it("names the reply that grows when the next read is its head", () => {
    const unread = { runs: [{ from: 0, to: 3 }], heads: [3] }
    const rows = shownRows([said(3), reply(3)], unread)
    expect(isUnread(unread, 2)).toBe(true)
    expect(isUnread(unread, 4)).toBe(false)
    expect(growingRow(rows, unread, [1, 3])).toBe("out:3")
    expect(growingRow(rows, unread, [1, 2])).toBeNull()
    expect(growingRow(rows, unread, [7])).toBeNull()
  })
})
