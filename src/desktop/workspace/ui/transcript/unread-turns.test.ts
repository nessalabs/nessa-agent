import { describe, expect, it } from "vitest"
import type { Message } from "../../model/transcript"
import { growingRow, isUnread, rowGroup, turnHeight, withUnread } from "./unread-turns"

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
  it("lays out a stand-in at each unread place, a head before its reply", () => {
    const rows = withUnread([said(2), reply(2), note, said(5), reply(5)], {
      runs: [
        { from: 0, to: 2 },
        { from: 3, to: 5 },
      ],
      heads: [5],
    })
    expect(rows.map((row) => row.id)).toEqual([
      "unread:0",
      "unread:1",
      "in:2",
      "out:2",
      "note",
      "unread:3",
      "unread:4",
      "in:5",
      "head:5",
      "out:5",
    ])
    expect(rows.map(rowGroup)).toEqual([
      "0",
      "1",
      "2",
      "2",
      undefined,
      "3",
      "4",
      "5",
      "5",
      "5",
    ])
  })

  it("leaves messages as they are when nothing is unread", () => {
    const messages = [said(0), reply(0)]
    expect(withUnread(messages, undefined)).toBe(messages)
    expect(withUnread(messages, { runs: [], heads: [] })).toBe(messages)
  })

  it("names the reply that grows when the next read is its head", () => {
    const unread = { runs: [{ from: 0, to: 3 }], heads: [3] }
    const rows = withUnread([said(3), reply(3)], unread)
    expect(isUnread(unread, 2)).toBe(true)
    expect(isUnread(unread, 4)).toBe(false)
    expect(growingRow(rows, unread, [1, 3])).toBe("out:3")
    expect(growingRow(rows, unread, [1, 2])).toBeNull()
    expect(growingRow(rows, unread, [7])).toBeNull()
  })

  it("guesses a turn's height from the rows listed and measured, stand-ins left out", () => {
    const listed = [0, 1, 2, 3].map(reply)
    const standIn = { id: "unread:4", role: "unread" as const, turn: 4, head: false }
    expect(turnHeight([...listed, standIn], new Map(), 24, 360)).toBe(360)
    const sizes = new Map([
      ["out:0", 100],
      ["out:1", 300],
      ["out:2", 100],
      ["out:3", 300],
      ["out:9", 9000],
      ["unread:4", 5000],
    ])
    expect(turnHeight([...listed, standIn], sizes, 24, 360)).toBe(424)
  })
  it("draws a head with no reply row of its own before the next turn", () => {
    const rows = withUnread([said(40), reply(40), said(42), reply(42)], {
      runs: [],
      heads: [41],
    })
    expect(rows.map((row) => row.id)).toEqual([
      "in:40",
      "out:40",
      "head:41",
      "in:42",
      "out:42",
    ])
  })
})
