import { describe, expect, it } from "vitest"
import type { TerminalProtocolMessage } from "../../application/ports"
import type { TerminalEntry } from "../../model/terminal"
import { isTerminalId } from "../../model/gateway-id"
import { inMemoryTerminals } from "./in-memory-terminals"

const fit = { cols: 20, rows: 4 }

function rowText(message: TerminalProtocolMessage, y: number): string {
  const rows = message.rows as readonly {
    y: number
    cells: readonly (readonly [string])[]
  }[]
  return (rows.find((row) => row.y === y)?.cells ?? []).map((cell) => cell[0]).join("")
}

describe("inMemoryTerminals", () => {
  it("lists a shell it opens, under a terminal id, and answers a retried request with it", async () => {
    const source = inMemoryTerminals({ now: () => 5 })
    const lists: (readonly TerminalEntry[])[] = []
    source.follow((list) => lists.push(list))
    const opened = await source.open({ kind: "shell", channelId: "c" }, "req-1", fit)
    const again = await source.open({ kind: "shell", channelId: "c" }, "req-1", fit)
    expect(again).toBe(opened)
    expect(isTerminalId(opened.id)).toBe(true)
    expect(opened).toMatchObject({ kind: "shell", channelId: "c", state: "running" })
    expect(lists.map((list) => list.length)).toEqual([0, 1])
  })

  it("answers a retried request with its closed terminal and opens a new one for a new request", async () => {
    const source = inMemoryTerminals({ now: () => 5 })
    let listed: readonly TerminalEntry[] = []
    source.follow((list) => (listed = list))
    const first = await source.open({ kind: "shell" }, "req-1", fit)
    await source.close(first.id)
    const retried = await source.open({ kind: "shell" }, "req-1", fit)
    expect(retried.id).toBe(first.id)
    expect(listed).toEqual([])
    const fresh = await source.open({ kind: "shell" }, "req-2", fit)
    expect(fresh.id).not.toBe(first.id)
    expect(listed.map((each) => each.id)).toEqual([fresh.id])
  })

  it("draws the prompt and cursor on the first row, echoes typing, and ends on close", async () => {
    const source = inMemoryTerminals({ now: () => 5 })
    let listed: readonly TerminalEntry[] = []
    source.follow((list) => (listed = list))
    const { id } = await source.open({ kind: "shell" }, "req-1", fit)
    const view = source.view(id)
    const frames: TerminalProtocolMessage[] = []
    view.subscribe((message) => {
      if (message.type === "frame") frames.push(message)
    })
    view.fit(fit)
    expect(rowText(frames.at(-1)!, 0).trimEnd()).toBe("~/nessa %")
    expect(frames.at(-1)!.cursor).toEqual({ col: 10, row: 0, visible: true })
    view.input(new TextEncoder().encode("ls\r"))
    expect(rowText(frames.at(-1)!, 0).trimEnd()).toBe("~/nessa % ls")
    expect(frames.at(-1)!.cursor).toEqual({ col: 10, row: 1, visible: true })
    await source.close(id)
    expect(listed).toEqual([])
  })

  it("ends a Run at once with its command on screen and no prompt", async () => {
    const source = inMemoryTerminals({ now: () => 5 })
    const entry = await source.open(
      { kind: "run", conversationId: "s", command: "pnpm test" },
      "req-1",
      fit,
    )
    expect(entry).toMatchObject({ kind: "run", state: "exited", exitStatus: 0 })
    const frames: TerminalProtocolMessage[] = []
    const view = source.view(entry.id)
    view.subscribe((message) => {
      if (message.type === "frame") frames.push(message)
    })
    view.fit(fit)
    expect(rowText(frames.at(-1)!, 0).trimEnd()).toBe("~/nessa % pnpm test")
    expect(rowText(frames.at(-1)!, 1).trim()).toBe("")
    expect((frames.at(-1)!.cursor as { visible: boolean }).visible).toBe(false)
  })
})
