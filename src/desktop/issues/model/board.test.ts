import { describe, expect, it } from "vitest"
import { boardFits, boardMove, syncText } from "./board"

const nessa = (status: Parameters<typeof boardMove>[0]["status"]) => ({
  status,
  mirror: false,
})

describe("the board's drag table", () => {
  it("maps each allowed move to its call", () => {
    expect(boardMove(nessa("backlog"), "todo")).toEqual({
      kind: "setStatus",
      action: "unpark",
    })
    expect(boardMove(nessa("todo"), "backlog")).toEqual({
      kind: "setStatus",
      action: "park",
    })
    expect(boardMove(nessa("todo"), "working")).toEqual({ kind: "pickThread" })
    expect(boardMove(nessa("backlog"), "working")).toEqual({ kind: "pickThread" })
    expect(boardMove(nessa("working"), "todo")).toEqual({
      kind: "handOff",
      threadId: null,
    })
    expect(boardMove(nessa("review"), "todo")).toEqual({
      kind: "handOff",
      threadId: null,
    })
    expect(boardMove(nessa("review"), "done")).toEqual({
      kind: "setStatus",
      action: "close",
    })
    expect(boardMove(nessa("done"), "todo")).toEqual({
      kind: "setStatus",
      action: "reopen",
    })
    expect(boardMove(nessa("canceled"), "todo")).toEqual({
      kind: "setStatus",
      action: "reopen",
    })
  })

  it("refuses the lead's moves and the ones that do not exist, with a reason", () => {
    expect(typeof boardMove(nessa("working"), "review")).toBe("string")
    expect(typeof boardMove(nessa("review"), "working")).toBe("string")
    expect(typeof boardMove(nessa("working"), "backlog")).toBe("string")
    expect(typeof boardMove(nessa("done"), "done")).toBe("string")
  })

  it("lets Nessa close a mirror but not reopen one GitHub closed", () => {
    expect(boardMove({ status: "working", mirror: true }, "done")).toEqual({
      kind: "setStatus",
      action: "close",
    })
    expect(
      typeof boardMove({ status: "done", mirror: true, closedAtSource: true }, "todo"),
    ).toBe("string")
    expect(boardMove({ status: "done", mirror: true }, "todo")).toEqual({
      kind: "setStatus",
      action: "reopen",
    })
  })

  it("falls back to the list below five columns' width", () => {
    expect(boardFits(967)).toBe(false)
    expect(boardFits(968)).toBe(true)
  })
})

describe("what the board says about GitHub syncs", () => {
  it("says a failed or long first sync, and nothing while syncs go well", () => {
    expect(syncText({ state: "idle", lastOutcome: "complete" })).toBeUndefined()
    expect(syncText({ state: "off" })).toBeUndefined()
    expect(syncText({ state: "idle", lastOutcome: "unauthorized" })).toMatch(/refused/)
    expect(syncText({ state: "idle", lastOutcome: "too_many_changes" })).toMatch(/again/)
    expect(
      syncText({ state: "syncing", lastOutcome: "paging", readSoFar: 1200 }),
    ).toMatch(/1,200 so far/)
  })
})
